#!/usr/bin/env bun
/**
 * Create, sync, and publish the free Daruma 0.1.0 Gumroad listing and DMG.
 *
 *   bun scripts/gumroad-release.ts --dry-run
 *   bun scripts/gumroad-release.ts                 # create a draft if no saved id
 *   bun scripts/gumroad-release.ts --sync          # sync copy and $0 price
 *   bun scripts/gumroad-release.ts --publish       # sync, check assets, and publish
 *   bun scripts/gumroad-release.ts --unpublish     # set the saved product to draft
 *   bun scripts/gumroad-release.ts --force         # make a new draft, replacing the saved id
 *
 * The create run saves the product id in brand/dist/gumroad/product.json (ignored),
 * so a rerun does not make a second product. The cover and thumbnail from
 * brand/dist/gumroad/ are attached in the Gumroad editor (or with the covers and
 * thumbnail API endpoints from public URLs). The access token comes from
 * GUMROAD_ACCESS_TOKEN (Bun loads .env). See HANDOFF.md for the release notes.
 */
import { createHash } from "node:crypto";
import { mkdir, readFile, stat, writeFile } from "node:fs/promises";
import path from "node:path";
import { fileURLToPath } from "node:url";

const ROOT = path.resolve(path.dirname(fileURLToPath(import.meta.url)), "..");
const DMG = path.join(ROOT, "brand/dist/Daruma-0.1.0.dmg");
const DESCRIPTION = path.join(ROOT, "brand/dist/gumroad/description.html");
const SUMMARY = path.join(ROOT, "brand/dist/gumroad/summary.txt");
const COVER = path.join(ROOT, "brand/dist/gumroad/cover-1280x720.png");
const THUMB = path.join(ROOT, "brand/dist/gumroad/thumbnail-1024.png");
const STATE = path.join(ROOT, "brand/dist/gumroad/product.json");
const API = "https://api.gumroad.com/v2";
const EXPECTED_SHA = "9c7608a0d82968150024759bb2206002263da6fdfe253acbf236dfe3e55d5705";
const EXPECTED_SIZE = 14_134_826;
const PRODUCT_NAME = "Daruma — Microtonal Tracker";
const TAGS = ["microtonal", "tracker", "music production", "macOS", "any EDO", "sequencer"];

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
const unpublish = has("--unpublish");
const force = has("--force");
if ([dryRun, publish, sync, unpublish].filter(Boolean).length > 1) {
  fail("Use only one of --dry-run, --sync, --publish, or --unpublish.");
}
if (force && (publish || sync || unpublish)) {
  fail("--force only applies when creating a new product.");
}
const productId = arg("--product-id");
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
  return files.find((file) => file?.size === EXPECTED_SIZE && (!file?.name || file?.name === path.basename(DMG)));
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

async function request(
  endpoint: string,
  fields: Record<string, string | string[]> = {},
  method = "POST",
): Promise<any> {
  if (!token) fail(TOKEN_HELP);
  const params = new URLSearchParams();
  for (const [key, value] of Object.entries(fields)) {
    for (const item of Array.isArray(value) ? value : [value]) params.append(key, item);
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
    fail(`Gumroad ${endpoint}: ${data.message ?? data.error ?? text.slice(0, 300)}`);
  }
  return data;
}

async function getProduct(id: string): Promise<any> {
  const data = await request(`/products/${encodeURIComponent(id)}`, {}, "GET");
  return data.product;
}

async function verifyDmg(id: string): Promise<any> {
  let last: any = null;
  for (let attempt = 0; attempt < 6; attempt++) {
    last = await getProduct(id);
    if (findDmg(last.files)) return last;
    await new Promise((resolve) => setTimeout(resolve, 2000));
  }
  fail(`Product ${id} was saved, but ${path.basename(DMG)} (${EXPECTED_SIZE} bytes) is not attached. Check the Gumroad draft; do not publish it.`);
}

async function syncListing(id: string, description: string, summaryText: string): Promise<any> {
  // Gumroad reformats HTML (decodes entities and adds whitespace in lists), so
  // compare the visible text and links rather than the raw HTML string.
  await request(`/products/${encodeURIComponent(id)}`, {
    description,
    custom_summary: summaryText,
    price: "0",
  }, "PUT");
  const updated = await getProduct(id);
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
    console.log("bun scripts/gumroad-release.ts [--dry-run] [--sync] [--publish] [--unpublish] [--force] [--product-id=ID]");
    return;
  }

  const [dmg, description, summary] = await Promise.all([
    readFile(DMG),
    readFile(DESCRIPTION, "utf8"),
    readFile(SUMMARY, "utf8"),
  ]);
  const sha = createHash("sha256").update(dmg).digest("hex");
  if (dmg.length !== EXPECTED_SIZE) {
    fail(`DMG size changed: ${dmg.length} bytes (expected ${EXPECTED_SIZE}). Update the script and description if this is the new build.`);
  }
  if (sha !== EXPECTED_SHA) {
    fail(`DMG SHA-256 changed: ${sha} (expected ${EXPECTED_SHA}). Update the script and description if this is the new build.`);
  }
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

  const saved = await readState();
  const targetId = productId ?? saved?.id;

  if (publish) {
    if (!token) fail(TOKEN_HELP);
    if (!targetId) fail("No saved draft. Run the create command first, or pass --product-id=ID.");
    const product = await verifyDmg(targetId);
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
    await verifyDmg(targetId);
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
    console.log(`File: ${path.relative(ROOT, DMG)} (${dmg.length} bytes, sha256 ${sha})`);
    console.log(`Cover: ${path.relative(ROOT, COVER)}`);
    console.log(`Thumbnail: ${path.relative(ROOT, THUMB)}`);
    console.log(`Product: ${PRODUCT_NAME}; price 0; ${TAGS.length} tags; description ${description.length} bytes`);
    console.log("Ready. Run without --dry-run when GUMROAD_ACCESS_TOKEN is set.");
    return;
  }

  if (saved?.id && !force) {
    console.log(`A Gumroad product is already recorded: ${saved.id}`);
    console.log(`Sync the copy or publish:\n  bun scripts/gumroad-release.ts --sync\n  bun scripts/gumroad-release.ts --publish`);
    console.log("Use --force only if you want a second product.");
    return;
  }

  if (!token) fail(TOKEN_HELP);
  console.log("Uploading the DMG...");
  const presign = await request("/files/presign", {
    filename: path.basename(DMG),
    file_size: String(dmg.length),
  });
  const parts: Array<{ part_number: number; presigned_url: string }> = presign.parts ?? [];
  if (parts.length === 0) fail("Gumroad did not return any upload parts.");
  parts.sort((a, b) => a.part_number - b.part_number);

  const chunkSize = 100 * 1024 * 1024;
  const etags: string[] = [];
  for (const part of parts) {
    const start = (part.part_number - 1) * chunkSize;
    const chunk = dmg.subarray(start, Math.min(start + chunkSize, dmg.length));
    const put = await fetch(part.presigned_url, { method: "PUT", body: chunk });
    if (!put.ok) {
      fail(`Upload part ${part.part_number} failed: ${put.status} ${(await put.text()).slice(0, 200)}`);
    }
    const etag = put.headers.get("etag");
    if (!etag) fail(`Upload part ${part.part_number} returned no ETag.`);
    etags.push(etag);
  }

  const completed = await request("/files/complete", {
    upload_id: presign.upload_id,
    key: presign.key,
    "parts[][part_number]": parts.map((part) => String(part.part_number)),
    "parts[][etag]": etags,
  });
  if (!completed.file_url) fail("Gumroad did not return a file URL.");
  console.log("File uploaded. Creating the draft...");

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
    "files[][url]": completed.file_url,
  });
  const product = created.product;
  if (!product?.id) fail("Gumroad did not return a product ID.");
  await writeState(product);
  let verified = await verifyDmg(product.id);
  if (verified.published) {
    console.warn("Gumroad published the new product despite draft=true. Setting it back to draft.");
    await request(`/products/${encodeURIComponent(product.id)}/disable`, {}, "PUT");
    verified = await verifyDmg(product.id);
    if (verified.published) fail(`Gumroad did not set product ${product.id} to draft.`);
  }
  notePwyw(verified);
  console.log("Draft created.");
  describeProduct(verified);
  if (created.warning) console.log(`Gumroad warning: ${created.warning}`);

  console.log("\nAdd these in the Gumroad product editor before publishing:");
  console.log(`  Cover: ${path.relative(ROOT, COVER)}`);
  console.log(`  Thumbnail: ${path.relative(ROOT, THUMB)}`);
  console.log("The cover and thumbnail API endpoints need public URLs.");
  console.log(`\nReview: https://app.gumroad.com/products`);
  console.log("Publish after the cover and thumbnail are added:\n  bun scripts/gumroad-release.ts --publish");
}

await main();
