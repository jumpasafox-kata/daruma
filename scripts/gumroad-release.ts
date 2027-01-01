#!/usr/bin/env bun
/**
 * Create, sync, and publish the free Daruma Trifecta 0.5.0 Gumroad listing with
 * the macOS DMG (Daruma Tauri, the complete app) and the 0.5.0 source archive.
 *
 *   bun scripts/gumroad-release.ts --dry-run
 *   bun scripts/gumroad-release.ts                  # create a draft if no saved id
 *   bun scripts/gumroad-release.ts --replace-files  # upload the DMG and source, replace the listing files, then sync copy
 *   bun scripts/gumroad-release.ts --sync           # sync name, copy and $0 price
 *   bun scripts/gumroad-release.ts --attach-source  # add the source archive, keep the DMG
 *   bun scripts/gumroad-release.ts --sync-art --art-base URL  # set cover and thumbnail from public URLs
 *   bun scripts/gumroad-release.ts --publish        # sync, check assets, and publish
 *   bun scripts/gumroad-release.ts --unpublish      # set the saved product to draft
 *   bun scripts/gumroad-release.ts --force          # make a new draft, replacing the saved id
 *
 * The create run saves the product id in brand/dist/gumroad/product.json (ignored),
 * so a rerun does not make a second product. The cover and thumbnail from
 * brand/dist/gumroad/ are attached in the Gumroad editor or with --sync-art from
 * public URLs (raw GitHub art at a committed revision). The source archive is the
 * GitHub Release asset, downloaded to brand/dist/gumroad/daruma-0.5.0-source.tar.gz
 * (ignored). The access token comes from GUMROAD_ACCESS_TOKEN (Bun loads .env).
 * See HANDOFF.md for the release notes.
 */
import { createHash } from "node:crypto";
import { mkdir, readFile, stat, writeFile } from "node:fs/promises";
import path from "node:path";
import { fileURLToPath } from "node:url";

const ROOT = path.resolve(path.dirname(fileURLToPath(import.meta.url)), "..");
const VERSION = "0.5.0";
const DMG = path.join(ROOT, `brand/dist/Daruma-${VERSION}.dmg`);
const SOURCE = path.join(ROOT, `brand/dist/gumroad/daruma-${VERSION}-source.tar.gz`);
const DESCRIPTION = path.join(ROOT, "brand/dist/gumroad/description.html");
const SUMMARY = path.join(ROOT, "brand/dist/gumroad/summary.txt");
const COVER = path.join(ROOT, "brand/dist/gumroad/cover-1280x720.png");
const THUMB = path.join(ROOT, "brand/dist/gumroad/thumbnail-1024.png");
const ART_SCRIPT = path.join(ROOT, "brand/tools/gumroad_art.py");
const STATE = path.join(ROOT, "brand/dist/gumroad/product.json");
const API = "https://api.gumroad.com/v2";
// Filled from the release files in main(); the listing copy must repeat the
// exact SHA-256 values of the DMG and source archive that are uploaded.
let DMG_SHA = "";
let DMG_SIZE = 0;
let SOURCE_SHA = "";
let SOURCE_SIZE = 0;
const DMG_URL = `https://github.com/jumpasafox-kata/daruma/releases/download/v${VERSION}/Daruma-${VERSION}.dmg`;
const SOURCE_URL = `https://github.com/jumpasafox-kata/daruma/releases/download/v${VERSION}/daruma-${VERSION}-source.tar.gz`;
const PRODUCT_NAME = "Daruma Trifecta — Microtonal Tracker";
const TAGS = ["microtonal", "tracker", "music production", "macOS", "any EDO", "sequencer", "Rust", "Blood"];

type Fields = Record<string, string | string[]> | Array<[string, string]>;

const args = process.argv.slice(2);
const has = (flag: string): boolean => args.includes(flag);
const arg = (name: string): string | undefined => {
  const inline = args.find((a) => a.startsWith(`${name}=`));
  if (inline) return inline.slice(name.length + 1);
  const i = args.indexOf(name);
  return i >= 0 ? args[i + 1] : undefined;
};

const dryRun = has("--dry-run");
const publish = has("--publish");
const sync = has("--sync");
const attachSource = has("--attach-source");
const replaceFiles = has("--replace-files");
const syncArt = has("--sync-art");
const unpublish = has("--unpublish");
const force = has("--force");
if ([dryRun, publish, sync, attachSource, replaceFiles, syncArt, unpublish].filter(Boolean).length > 1) {
  fail("Use only one of --dry-run, --sync, --replace-files, --attach-source, --sync-art, --publish, or --unpublish.");
}
if (force && (publish || sync || attachSource || replaceFiles || syncArt || unpublish)) {
  fail("--force only applies when creating a new product.");
}
const productId = arg("--product-id");
const artBase = arg("--art-base")?.replace(/\/$/, "");
const token = process.env.GUMROAD_ACCESS_TOKEN?.trim();

function fail(message: string): never {
  console.error(message);
  process.exit(1);
}

const TOKEN_HELP = `Missing GUMROAD_ACCESS_TOKEN.

1. Create or open your Gumroad account and confirm your email.
2. Open Settings -> Advanced -> Applications.
3. Create an application (redirect URI http://127.0.0.1) and generate an access token.
4. Copy .env.example to .env.
5. Put the token in .env as GUMROAD_ACCESS_TOKEN=...
6. Run this script again.

Gumroad may save the product as a draft until your email is confirmed and a payout
method is set. Add a payout method if Gumroad asks; free products do not pay out.

Do not commit .env or paste the token in chat.`;

function describeProduct(product: any): void {
  console.log(`Product ID: ${product.id}`);
  console.log(`Name: ${product.name}`);
  console.log(`Price: ${product.formatted_price ?? "free"}`);
  console.log(`Pay what you want: ${product.customizable_price ? "yes" : "no"}`);
  console.log(`Published: ${product.published}`);
  console.log(`URL: ${product.short_url ?? "(not public yet)"}`);
}

function fileBaseName(url: unknown): string {
  if (typeof url !== "string" || !url) return "(unknown)";
  try {
    return decodeURIComponent(new URL(url).pathname.split("/").pop() ?? "") || "(unknown)";
  } catch {
    return "(unknown)";
  }
}

function describeFiles(files: unknown): void {
  if (!Array.isArray(files) || files.length === 0) {
    console.log("Files: none");
    return;
  }
  console.log(`Files (${files.length}):`);
  for (const file of files) {
    console.log(`  ${file?.name ?? fileBaseName(file?.url)} (${file?.size} bytes)`);
  }
}

async function readPngSize(file: string): Promise<{ width: number; height: number }> {
  const head = (await readFile(file)).subarray(0, 24);
  const signature = head.subarray(0, 8).toString("hex");
  const chunk = head.subarray(12, 16).toString("ascii");
  if (head.length < 24 || signature !== "89504e470d0a1a0a" || chunk !== "IHDR") {
    fail(`Not a valid PNG: ${path.relative(ROOT, file)}`);
  }
  return { width: head.readUInt32BE(16), height: head.readUInt32BE(20) };
}

function findDmg(files: unknown): any | undefined {
  if (!Array.isArray(files)) return undefined;
  return files.find(
    (file) => file?.size === DMG_SIZE && (!file?.name || file?.name === path.basename(DMG)),
  );
}

function findSource(files: unknown): any | undefined {
  if (!Array.isArray(files)) return undefined;
  return files.find(
    (file) =>
      file?.size === SOURCE_SIZE &&
      (file?.name === path.basename(SOURCE) || fileBaseName(file?.url) === path.basename(SOURCE)),
  );
}

function hasExactReleaseFiles(files: unknown): boolean {
  return (
    Array.isArray(files) &&
    files.length === 2 &&
    Boolean(findDmg(files) && findSource(files))
  );
}

function notePwyw(product: any): void {
  if (product.customizable_price) {
    console.log("Note: Gumroad enables pay-what-you-want on a $0 product with no paid variants. Buyers can enter $0.");
  }
}

function decodeEntities(text: string): string {
  return text
    .replace(/&rarr;/g, "→")
    .replace(/&mdash;/g, "—")
    .replace(/&ndash;/g, "–")
    .replace(/&nbsp;/g, " ")
    .replace(/&quot;/g, '"')
    .replace(/&#39;|&apos;/g, "'")
    .replace(/&lt;/g, "<")
    .replace(/&gt;/g, ">")
    .replace(/&amp;/g, "&");
}

function visibleText(html: string): string {
  return decodeEntities(html.replace(/<[^>]*>/g, " ")).replace(/\s+/g, " ").trim();
}

function htmlLinks(html: string): string[] {
  return [...html.matchAll(/href="([^"]*)"/g)].map((match) => decodeEntities(match[1])).sort();
}

async function request(endpoint: string, fields: Fields = {}, method = "POST"): Promise<any> {
  if (!token) fail(TOKEN_HELP);
  const params = new URLSearchParams();
  if (Array.isArray(fields)) {
    for (const [key, value] of fields) params.append(key, value);
  } else {
    for (const [key, value] of Object.entries(fields)) {
      for (const item of Array.isArray(value) ? value : [value]) params.append(key, item);
    }
  }
  params.set("access_token", token);

  let url = `${API}${endpoint}`;
  const init: RequestInit = { method };
  if (method === "GET") {
    url += `?${params.toString()}`;
  } else {
    init.body = params;
  }

  const res = await fetch(url, init);
  const text = await res.text();
  let data: any;
  try {
    data = JSON.parse(text);
  } catch {
    fail(`Gumroad returned a non-JSON response (${res.status}): ${text.slice(0, 200)}`);
  }
  if (!res.ok || data.success === false) {
    // Throw instead of exiting so callers such as --replace-files can catch
    // Gumroad's known post-apply validation error and verify the file list.
    throw new Error(`Gumroad ${endpoint}: ${data.message ?? data.error ?? text.slice(0, 300)}`);
  }
  return data;
}

async function getProduct(id: string): Promise<any> {
  const data = await request(`/products/${encodeURIComponent(id)}`, {}, "GET");
  return data.product;
}

async function waitForFiles(id: string, ok: (product: any) => boolean): Promise<any | null> {
  for (let attempt = 0; attempt < 6; attempt++) {
    const product = await getProduct(id);
    if (ok(product)) return product;
    await new Promise((resolve) => setTimeout(resolve, 2000));
  }
  return null;
}

async function verifyFiles(id: string): Promise<any> {
  const product = await waitForFiles(id, (next) => Boolean(findDmg(next.files) && findSource(next.files)));
  if (!product) {
    fail(
      `Product ${id} does not have both ${path.basename(DMG)} (${DMG_SIZE} bytes) and ` +
        `${path.basename(SOURCE)} (${SOURCE_SIZE} bytes) attached. ` +
        "Run --replace-files to replace the listing files with the current build, or --attach-source to add the source archive. Do not publish the product until both files are attached.",
    );
  }
  return product;
}

async function uploadFile(filePath: string, bytes: Uint8Array): Promise<string> {
  console.log(`Uploading ${path.basename(filePath)}...`);
  const presign = await request("/files/presign", {
    filename: path.basename(filePath),
    file_size: String(bytes.length),
  });
  const parts: Array<{ part_number: number; presigned_url: string }> = presign.parts ?? [];
  if (parts.length === 0) fail("Gumroad did not return any upload parts.");
  parts.sort((a, b) => a.part_number - b.part_number);

  const chunkSize = 100 * 1024 * 1024;
  const etags: string[] = [];
  for (const part of parts) {
    const start = (part.part_number - 1) * chunkSize;
    const chunk = bytes.subarray(start, Math.min(start + chunkSize, bytes.length));
    const put = await fetch(part.presigned_url, { method: "PUT", body: chunk });
    if (!put.ok) {
      fail(`Upload part ${part.part_number} failed: ${put.status} ${(await put.text()).slice(0, 200)}`);
    }
    const etag = put.headers.get("etag");
    if (!etag) fail(`Upload part ${part.part_number} returned no ETag.`);
    etags.push(etag);
  }

  const complete: Array<[string, string]> = [
    ["upload_id", presign.upload_id],
    ["key", presign.key],
  ];
  for (let i = 0; i < parts.length; i++) {
    complete.push(["parts[][part_number]", String(parts[i].part_number)]);
    complete.push(["parts[][etag]", etags[i]]);
  }
  const completed = await request("/files/complete", complete);
  if (!completed.file_url) fail("Gumroad did not return a file URL.");
  return completed.file_url;
}

async function syncListing(id: string, description: string, summaryText: string): Promise<any> {
  // Gumroad reformats HTML (decodes entities and adds whitespace in lists), so
  // compare the visible text and links rather than the raw HTML string.
  await request(`/products/${encodeURIComponent(id)}`, {
    name: PRODUCT_NAME,
    description,
    custom_summary: summaryText,
    price: "0",
  }, "PUT");
  const updated = await getProduct(id);
  if (updated.name !== PRODUCT_NAME) {
    fail(`Gumroad did not rename product ${id} to "${PRODUCT_NAME}" (got "${updated.name}").`);
  }
  const remoteDescription = updated.description ?? "";
  const textMatches = visibleText(remoteDescription) === visibleText(description);
  const linksMatch = JSON.stringify(htmlLinks(remoteDescription)) === JSON.stringify(htmlLinks(description));
  if (!textMatches || !linksMatch) {
    fail(`Gumroad did not save the description for product ${id} (text match: ${textMatches}, links match: ${linksMatch}).`);
  }
  if (updated.custom_summary !== summaryText) {
    fail(`Gumroad did not save the summary for product ${id}.`);
  }
  if (Number(updated.price) !== 0) {
    fail(`Gumroad did not save the $0 price for product ${id} (price=${updated.price}).`);
  }
  console.log("Listing copy and $0 price synced.");
  return updated;
}

async function readState(): Promise<{ id?: string; short_url?: string } | null> {
  try {
    return JSON.parse(await readFile(STATE, "utf8"));
  } catch {
    return null;
  }
}

async function writeState(product: any): Promise<void> {
  await mkdir(path.dirname(STATE), { recursive: true });
  const state = {
    id: product.id,
    short_url: product.short_url ?? null,
    saved_at: new Date().toISOString(),
  };
  await writeFile(STATE, `${JSON.stringify(state, null, 2)}\n`);
}

async function main(): Promise<void> {
  if (has("--help")) {
    console.log("bun scripts/gumroad-release.ts [--dry-run] [--sync] [--replace-files] [--attach-source] [--publish] [--unpublish] [--force] [--product-id=ID]");
    return;
  }

  const [dmg, description, summary] = await Promise.all([
    readFile(DMG).catch(() =>
      fail(
        `Missing ${path.relative(ROOT, DMG)}. Download it first:\n` +
          `  curl -L -o ${path.relative(ROOT, DMG)} ${DMG_URL}`,
      ),
    ),
    readFile(DESCRIPTION, "utf8"),
    readFile(SUMMARY, "utf8"),
  ]);
  const source = await readFile(SOURCE).catch(() =>
    fail(
      `Missing ${path.relative(ROOT, SOURCE)}. Download it first:\n` +
        `  curl -L -o ${path.relative(ROOT, SOURCE)} ${SOURCE_URL}`,
    ),
  );

  const sha = createHash("sha256").update(dmg).digest("hex");
  const sourceSha = createHash("sha256").update(source).digest("hex");
  DMG_SIZE = dmg.length;
  DMG_SHA = sha;
  SOURCE_SIZE = source.length;
  SOURCE_SHA = sourceSha;
  for (const [label, file, width, height] of [
    ["cover", COVER, 1280, 720],
    ["thumbnail", THUMB, 1024, 1024],
  ] as const) {
    try {
      const info = await stat(file);
      if (!info.isFile() || info.size === 0) fail(`Missing or empty ${label}: ${file}`);
    } catch {
      fail(`Missing ${label}: ${file}. Run: python3 brand/tools/gumroad_art.py`);
    }
    const size = await readPngSize(file);
    if (size.width !== width || size.height !== height) {
      fail(`${label} is ${size.width}x${size.height}; expected ${width}x${height}. Run: python3 brand/tools/gumroad_art.py`);
    }
  }
  const artScript = await readFile(ART_SCRIPT, "utf8").catch(() => "");
  if (!artScript.includes(`VERSION = "${VERSION}"`)) {
    fail(`brand/tools/gumroad_art.py does not set VERSION = "${VERSION}". Update the Gumroad art first.`);
  }
  for (const needle of [
    `Daruma-${VERSION}.dmg`,
    `daruma-${VERSION}-source.tar.gz`,
    sha,
    sourceSha,
    dmg.length.toLocaleString("en-US"),
    source.length.toLocaleString("en-US"),
  ]) {
    if (!description.includes(needle)) {
      fail(`brand/dist/gumroad/description.html does not mention ${needle}. Update the listing copy for ${VERSION} first.`);
    }
  }
  if (!summary.includes(VERSION)) {
    fail(`brand/dist/gumroad/summary.txt does not mention ${VERSION}. Update the listing copy first.`);
  }

  const saved = await readState();
  const targetId = productId ?? saved?.id;

  if (replaceFiles) {
    if (!token) fail(TOKEN_HELP);
    if (!targetId) fail("No saved draft. Run the create command first, or pass --product-id=ID.");
    const product = await getProduct(targetId);
    if (hasExactReleaseFiles(product.files)) {
      console.log(`${path.basename(DMG)} and ${path.basename(SOURCE)} are already attached.`);
    } else {
      const previous: any[] = Array.isArray(product.files) ? product.files : [];
      const previousIds = previous
        .map((file: any) => (typeof file?.id === "string" && file.id ? file.id : null))
        .filter((id: string | null): id is string => Boolean(id));
      console.log(`Uploading the ${VERSION} files to product ${targetId} and replacing the current files...`);
      const dmgUrl = await uploadFile(DMG, dmg);
      const sourceUrl = await uploadFile(SOURCE, source);
      // PUT /products/:id replaces the whole files list. Send the new DMG and
      // source URLs, one object each, and no old file ids, so the old files
      // are removed from the product. Gumroad has been seen applying the new
      // list and still returning a validation error ("Each files entry must
      // reference an existing file by id ..."); check the product before
      // treating the replacement as failed.
      let putError: unknown = null;
      try {
        await request(`/products/${encodeURIComponent(targetId)}`, [
          ["files[][url]", dmgUrl],
          ["files[][url]", sourceUrl],
        ], "PUT");
      } catch (error) {
        putError = error;
      }
      const verified = await waitForFiles(targetId, (next) => hasExactReleaseFiles(next.files));
      if (!verified) {
        // A PUT that replaced the list with the wrong set would leave the live
        // listing without its files. Put the old files back before stopping.
        if (previousIds.length === previous.length && previousIds.length > 0) {
          try {
            await request(
              `/products/${encodeURIComponent(targetId)}`,
              previousIds.map((id): [string, string] => ["files[][id]", id]),
              "PUT",
            );
            console.error(`Restored the previous ${previousIds.length} file(s) on product ${targetId}.`);
          } catch (error) {
            console.error(
              `Could not restore the previous files on product ${targetId}: ` +
                `${error instanceof Error ? error.message : String(error)}`,
            );
          }
        } else {
          console.error("The previous files have no saved ids; check the file list in the Gumroad editor.");
        }
        fail(
          `Product ${targetId} does not list exactly ${path.basename(DMG)} (${DMG_SIZE} bytes) and ` +
            `${path.basename(SOURCE)} (${SOURCE_SIZE} bytes) after the upload` +
            `${putError instanceof Error ? ` (PUT error: ${putError.message})` : ""}. ` +
            "Check the files in the Gumroad editor before you publish.",
        );
      }
      if (putError) {
        console.log("Gumroad returned an error after applying the new files; the replacement succeeded.");
      }
      console.log(`${path.basename(DMG)} and ${path.basename(SOURCE)} attached. The old files were replaced.`);
      describeFiles(verified.files);
    }
    const synced = await syncListing(targetId, description, summary.trim());
    notePwyw(synced);
    describeProduct(synced);
    console.log("Cover and thumbnail: the local art in brand/dist/gumroad/ says " + VERSION + ". Set them with --sync-art --art-base=<raw GitHub art URL> or upload cover-1280x720.png and thumbnail-1024.png in the Gumroad editor.");
    if (!synced.published) {
      console.log("Publish when the cover and thumbnail are ready:\n  bun scripts/gumroad-release.ts --publish");
    }
    return;
  }

  if (attachSource) {
    if (!token) fail(TOKEN_HELP);
    if (!targetId) fail("No saved draft. Run the create command first, or pass --product-id=ID.");
    const product = await getProduct(targetId);
    if (!findDmg(product.files)) {
      fail(`Product ${targetId} does not have ${path.basename(DMG)} (${DMG_SIZE} bytes) attached. Refusing to change the files.`);
    }
    if (findSource(product.files)) {
      console.log(`${path.basename(SOURCE)} is already attached.`);
      describeFiles(product.files);
      return;
    }
    const existing: any[] = Array.isArray(product.files) ? product.files : [];
    for (const file of existing) {
      if (!file?.id) fail(`Product ${targetId} has a file without an id. Refusing to replace the file list.`);
    }
    const fileUrl = await uploadFile(SOURCE, source);
    // PUT /products/:id replaces the whole files list, and form encoding merges
    // files[][id] and files[][url] into one object unless the last object
    // already has that key. Send each existing file as an id + raw S3 URL pair,
    // then the new source URL. The GET product API returns a time-signed URL,
    // so convert its path back to the stored raw S3 URL. If that conversion is
    // not possible, fall back to id-only entries: an id-only object keeps a
    // file unchanged, and a leading empty id starts a new object for the source.
    const rawBase = fileUrl.match(/^(https?:\/\/[^/]+\/[^/]+\/)attachments\/([^/]+)\//);
    const fields: Array<[string, string]> = [];
    let canSendRaw = Boolean(rawBase);
    for (const file of existing) {
      fields.push(["files[][id]", file.id]);
      try {
        const pathname = new URL(String(file.url)).pathname.replace(/^\//, "");
        const raw =
          rawBase && pathname.startsWith(`attachments/${rawBase[2]}/`) ? `${rawBase[1]}${pathname}` : null;
        if (raw) fields.push(["files[][url]", raw]);
        else canSendRaw = false;
      } catch {
        canSendRaw = false;
      }
    }
    if (canSendRaw) {
      fields.push(["files[][url]", fileUrl]);
    } else {
      fields.length = 0;
      for (const file of existing) fields.push(["files[][id]", file.id]);
      fields.push(["files[][id]", ""]);
      fields.push(["files[][url]", fileUrl]);
    }
    await request(`/products/${encodeURIComponent(targetId)}`, fields, "PUT");
    const verified = await verifyFiles(targetId);
    console.log(`${path.basename(SOURCE)} attached. Existing files were kept.`);
    describeProduct(verified);
    describeFiles(verified.files);
    return;
  }

  if (syncArt) {
    if (!token) fail(TOKEN_HELP);
    if (!targetId) fail("No saved draft. Run the create command first, or pass --product-id=ID.");
    if (!artBase) fail("Pass --art-base=https://raw.githubusercontent.com/jumpasafox-kata/daruma/<commit>/brand/dist/gumroad with --sync-art.");
    const before = await getProduct(targetId);
    const oldCoverIds = new Set<string>(
      (Array.isArray(before.covers) ? before.covers : [])
        .map((cover: any) => cover?.id)
        .filter((id: unknown): id is string => typeof id === "string" && Boolean(id)),
    );
    await request(`/products/${encodeURIComponent(targetId)}/covers`, {
      url: `${artBase}/${path.basename(COVER)}`,
    });
    const withNewCover = await getProduct(targetId);
    const covers: any[] = Array.isArray(withNewCover.covers) ? withNewCover.covers : [];
    const added = covers.filter((cover: any) => !oldCoverIds.has(cover?.id));
    if (added.length !== 1) fail(`Gumroad added ${added.length} new cover(s) instead of 1.`);
    for (const cover of covers) {
      if (cover?.id && !added.some((item: any) => item?.id === cover.id)) {
        await request(`/products/${encodeURIComponent(targetId)}/covers/${encodeURIComponent(cover.id)}`, {}, "DELETE");
      }
    }
    await request(`/products/${encodeURIComponent(targetId)}/thumbnail`, {
      url: `${artBase}/${path.basename(THUMB)}`,
    });
    const after = await getProduct(targetId);
    if (!Array.isArray(after.covers) || after.covers.length === 0) {
      fail(`Product ${targetId} has no cover after --sync-art.`);
    }
    if (!after.thumbnail_url) fail(`Product ${targetId} has no thumbnail after --sync-art.`);
    console.log(`Cover updated (${after.covers.length} cover(s)); thumbnail: ${after.thumbnail_url}`);
    describeProduct(after);
    return;
  }

  if (publish) {
    if (!token) fail(TOKEN_HELP);
    if (!targetId) fail("No saved draft. Run the create command first, or pass --product-id=ID.");
    const product = await verifyFiles(targetId);
    notePwyw(product);
    if (!Array.isArray(product.covers) || product.covers.length === 0) {
      fail(`No cover on product ${targetId}. Add ${path.relative(ROOT, COVER)} in the Gumroad editor, then run this again.`);
    }
    if (!product.thumbnail_url) {
      fail(`No thumbnail on product ${targetId}. Add ${path.relative(ROOT, THUMB)} in the Gumroad editor, then run this again.`);
    }
    const synced = await syncListing(targetId, description, summary.trim());
    const wasPublished = Boolean(synced.published);
    const result = wasPublished
      ? synced
      : (await request(`/products/${encodeURIComponent(targetId)}/enable`, {}, "PUT")).product;
    if (!result?.published) fail(`Product ${targetId} is still not published.`);
    console.log(wasPublished ? "Already published." : "Published.");
    describeProduct(result);
    return;
  }

  if (sync) {
    if (!token) fail(TOKEN_HELP);
    if (!targetId) fail("No saved draft. Run the create command first, or pass --product-id=ID.");
    await verifyFiles(targetId);
    const updated = await syncListing(targetId, description, summary.trim());
    notePwyw(updated);
    describeProduct(updated);
    return;
  }

  if (unpublish) {
    if (!token) fail(TOKEN_HELP);
    if (!targetId) fail("No saved product. Run the create command first, or pass --product-id=ID.");
    const before = await getProduct(targetId);
    if (!before.published) {
      console.log("Already an unpublished draft.");
      describeProduct(before);
      return;
    }
    await request(`/products/${encodeURIComponent(targetId)}/disable`, {}, "PUT");
    const after = await getProduct(targetId);
    if (after.published) fail(`Gumroad did not set product ${targetId} to draft.`);
    console.log("Set to draft (unpublished).");
    describeProduct(after);
    return;
  }

  if (dryRun) {
    console.log("Dry run: no Gumroad calls.");
    console.log(`DMG: ${path.relative(ROOT, DMG)} (${dmg.length} bytes, sha256 ${sha})`);
    console.log(`Source: ${path.relative(ROOT, SOURCE)} (${source.length} bytes, sha256 ${sourceSha})`);
    console.log(`Cover: ${path.relative(ROOT, COVER)}`);
    console.log(`Thumbnail: ${path.relative(ROOT, THUMB)}`);
    console.log(`Version: ${VERSION}; product: ${PRODUCT_NAME}; price 0; ${TAGS.length} tags; description ${description.length} bytes`);
    if (saved?.id) console.log(`Saved product: ${saved.id} (use --replace-files to upload these files to it)`);
    console.log("Ready. Run without --dry-run when GUMROAD_ACCESS_TOKEN is set.");
    return;
  }

  if (saved?.id && !force) {
    console.log(`A Gumroad product is already recorded: ${saved.id}`);
    console.log(`Replace the listing files, sync the copy, or publish:\n  bun scripts/gumroad-release.ts --replace-files\n  bun scripts/gumroad-release.ts --sync\n  bun scripts/gumroad-release.ts --publish`);
    console.log("Use --force only if you want a second product.");
    return;
  }

  if (!token) fail(TOKEN_HELP);
  const dmgUrl = await uploadFile(DMG, dmg);
  const sourceUrl = await uploadFile(SOURCE, source);
  console.log("Files uploaded. Creating the draft...");

  const created = await request("/products", {
    name: PRODUCT_NAME,
    price: "0",
    native_type: "digital",
    draft: "true",
    custom_permalink: "daruma",
    description,
    custom_summary: summary.trim(),
    refund_period: "none",
    "tags[]": TAGS,
    "files[][url]": [dmgUrl, sourceUrl],
  });
  const product = created.product;
  if (!product?.id) fail("Gumroad did not return a product ID.");
  await writeState(product);
  let verified = await verifyFiles(product.id);
  if (verified.published) {
    console.warn("Gumroad published the new product despite draft=true. Setting it back to draft.");
    await request(`/products/${encodeURIComponent(product.id)}/disable`, {}, "PUT");
    verified = await verifyFiles(product.id);
    if (verified.published) fail(`Gumroad did not set product ${product.id} to draft.`);
  }
  notePwyw(verified);
  console.log("Draft created.");
  describeProduct(verified);
  describeFiles(verified.files);
  if (created.warning) console.log(`Gumroad warning: ${created.warning}`);

  console.log("\nAdd these in the Gumroad product editor before publishing:");
  console.log(`  Cover: ${path.relative(ROOT, COVER)}`);
  console.log(`  Thumbnail: ${path.relative(ROOT, THUMB)}`);
  console.log("The cover and thumbnail API endpoints need public URLs.");
  console.log(`\nReview: https://app.gumroad.com/products`);
  console.log("Publish after the cover and thumbnail are added:\n  bun scripts/gumroad-release.ts --publish");
}

await main().catch((error) => {
  fail(error instanceof Error ? error.message : String(error));
});
