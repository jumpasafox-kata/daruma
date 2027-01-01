# Daruma mirrors and download hosts

Canonical download and checksums for the current 0.5.0 release: GitHub Releases
at <https://github.com/jumpasafox-kata/daruma/releases/tag/v0.5.0>. Every 0.5.0
mirror must hold files whose SHA-256 matches the 0.5.0 release `SHA256SUMS`.
Earlier releases are 0.3.1, 0.3.0, 0.2.0 and 0.1.0 copies with their own
`SHA256SUMS`; do not mix them with the 0.5.0 files or call them 0.5.0.

## Live now (2027-01-01)

| Host | Contents | Status | Notes |
| --- | --- | --- | --- |
| GitHub Releases | 0.5.0: 12 files (10 builds + source + `SHA256SUMS`), published 2027-01-01 on `v0.5.0` from commit `e4a0253` (tag object `7edbeba`). The 0.5.0 release holds the complete Daruma Tauri build, the experimental Daruma Rusty archives and the web archive; Daruma B-type's source is in its own repository. 0.3.1, 0.3.0, 0.2.0 and 0.1.0: older releases with their own files | Live, canonical | Public, no login. The v0.5.0 release is at <https://github.com/jumpasafox-kata/daruma/releases/tag/v0.5.0>. All 12 assets answered anonymous downloads and every GitHub API SHA-256 digest matches `SHA256SUMS` (11 files + `SHA256SUMS` self digest `1411d2476ca95aebc570a65c9b7b1692ecd042ab5498a8a6f6920b13bed33684`; checked 2027-01-01). The live v0.5.0 release notes link the hosted web app (<https://daruma-web-app.vercel.app/>) and the itch.io page, and match local `brand/dist/github/RELEASE_NOTES.md` (7,429 bytes local; live body 7,430 bytes with GitHub's trailing newline; checked 2027-01-01). Global CDN. |
| Yandex Disk | Earlier 0.1.0 builds: macOS, Linux and source files from the 0.1.0 cycle; no Windows installer; own `SHA256SUMS` | Live (0.1.0) | Public folder; can show a captcha; different builds from GitHub. Still 0.1.0; not updated to 0.5.0. |
| Gumroad | 0.5.0: macOS DMG (15,980,405 bytes) and 0.5.0 source archive (74,450,799 bytes); Daruma Trifecta 0.5.0 copy, cover and thumbnail; checksums on the listing | Live (0.5.0) | Optional listing; macOS-only storefront copy (Daruma Tauri). Updated to 0.5.0 on 2027-01-01; both Gumroad downloads matched the 0.5.0 SHA-256 values (`dda8077d…a05e546e` and `5c8e8c15…9835b822`), and the public page shows the Daruma Trifecta name, the Tauri-is-most-complete note, the experimental disclaimer, the three source links and the new sizes and checksums. The only cover (`05fd53a7fcdeb02f0b06d3146d24315c`) says "0.5.0 · 15 MB" and the thumbnail says "TRIFECTA · FREE · 0.5.0" (`https://public-files.gumroad.com/sjdzcnoxnq4vecg081yqh4i1qh6q`; checked 2027-01-01). On 2027-01-01 the listing copy was synced with the hosted web app link (<https://daruma-web-app.vercel.app/>); the public page shows it and still shows both checksums. Later on 2027-01-01 the copy gained the live itch.io page link (<https://catattakprotonme.itch.io/daruma>), synced with `bun scripts/gumroad-release.ts --sync`; the public page shows it. |
| Gitee | China mirror; earlier 0.1.0 files; no Windows installer | Private (0.1.0) | Public switch blocked until a phone number is bound; do not link. Not updated to 0.5.0. |
| Project page (Vercel) | Links only, no binaries | Live (0.5.0) | <https://daruma-releases.vercel.app/> shows Daruma Trifecta 0.5.0, the Tauri-is-most-complete note, the experimental Rusty/B-type disclaimer, the three source repos, the 12 `v0.5.0` GitHub assets, the Gumroad listing (0.5.0 macOS DMG and source), the Yandex 0.1.0 mirror and the hosted web app. It also links the itch.io page (copy and mirror card, all six language catalogs; latest live deployment `daruma-releases-fsyitrc15-strange-loops.vercel.app` (adds itch.io to page metadata); checked 2027-01-01). Updated from 0.3.1 on 2027-01-01. |
| Web app (Vercel) | 0.5.0 static web app (`daruma-web-0.5.0.tar.gz`) | Live (0.5.0) | <https://daruma-web-app.vercel.app/> serves the built Vite web app from the repo root (project `strange-loops/daruma-web-app`, Git-connected `main`, build `bun run build`, output `dist`). Browser UI loads; audio needs a local `edo-host` on port 8766 or 8767 (checked 2027-01-01). |
| itch.io | 0.5.0: 10 files — 9 executables (six Daruma Tauri desktop builds + three Daruma Rusty archives) and `SHA256SUMS`; web and source archives link to GitHub Releases v0.5.0 | Live (0.5.0) | <https://catattakprotonme.itch.io/daruma>. Public; no login. All 10 uploads downloaded anonymously and matched `SHA256SUMS` (`shasum -a 256 -c SHA256SUMS --ignore-missing`, exit 0; `SHA256SUMS` file SHA-256 `1411d247…33684`); live platform labels Windows (2), macOS (2), Linux (5), checksums none; 630×500 cover, 5 screenshots, comments, AI disclosure and 9 tags live; web (977,857 bytes) and source (74,450,799 bytes) direct links HTTP 200 (checked 2027-01-01). Linked from the live project page, 0.5.0 release notes and Gumroad listing; root README edit is local only (not committed or pushed). |

Daruma Trifecta 0.5.0 is published on GitHub Releases (`v0.5.0`, published
2027-01-01 from tag commit `e4a0253`, 12 assets including `daruma-0.5.0-source.tar.gz`
and `SHA256SUMS`). It ships the complete Daruma Tauri app, the experimental
Daruma Rusty (Rust) archives and the web archive. The experimental Daruma
B-type (Blood) source is at <https://github.com/jumpasafox-kata/darumaz>;
Daruma Rusty source is at <https://github.com/jumpasafox-kata/daruma-rusty>;
Daruma Tauri and the shared source are at
<https://github.com/jumpasafox-kata/daruma> (tag `v0.5.0`). The optional Gumroad
listing also carries the 0.5.0 macOS DMG and the 0.5.0 source archive with
their own checksums on the listing page (checked 2027-01-01). Earlier releases
stay online with their own files and `SHA256SUMS`. Yandex Disk and Gitee still
hold earlier 0.1.0 builds with their own checksums and stay labelled as 0.1.0.
The itch.io page carries 0.5.0 files that match the 0.5.0 release `SHA256SUMS`.

No live mirror is hosted or operated for Africa. GitHub Releases uses a global
CDN, but it is not an Africa-local mirror.

## Africa-friendly mirror options (not set up; need an account)

### Option A — Bunny.net Storage + CDN, Johannesburg (storage in Africa)

Best fit when "the mirror is in Africa" must be true.

- **Storage location:** Johannesburg, South Africa, on the Standard (HDD) tier
  only. Edge (SSD) zones use Frankfurt (DE) as their main region. See
  <https://bunny.net/docs/storage/replication>.
- **Delivery:** Bunny CDN lists points of presence in Africa and the Middle East,
  including Cape Town, Johannesburg, Lagos, Luanda, Nairobi and Rabat. See
  <https://bunny.net/cdn/content-delivery-africa-and-middle-east>.
- **Cost for 0.1.0:** the eight files total about 64.5 MB. Standard storage is
  $0.01/GB per region per month with a $1 monthly minimum. Standard-network CDN
  traffic in the Middle East and Africa is $0.06/GB; check the current rate in
  the dashboard. A 14-day trial is available. See
  <https://bunny.net/pricing/storage> and <https://bunny.net/pricing>.
- **Setup:** Rose opens the Bunny account in the browser
  (<https://dash.bunny.net/auth/register>; 14-day trial with $20 in credits and
  no payment card). Confirm the email, then sign in with the Bunny CLI
  (`bunny login`, which opens the browser). Create a Storage Zone with the
  **Standard (HDD)** tier and **Johannesburg (JH)** as the main region. Create a
  Pull Zone linked to that Storage Zone on the Standard tier. Check the Pull
  Zone before upload: the origin type is Storage Zone (the new zone), the tier
  is Standard, and the Middle East & Africa pricing zone is on. The Origin and
  Pricing & Routing pages in the dashboard and `bunny api GET /pullzone/<id>`
  show these. Upload the eight staged 0.1.0 release assets with
  `bunny storage files upload --zone <zone> --to <file> --checksum` (the direct
  HTTP API is `jh.storage.bunnycdn.com` with the storage zone password and a
  `Checksum` header). Download every file from the Pull Zone without login, run
  `shasum -a 256 -c SHA256SUMS`, then add the URL to the public docs and record
  the date, URL, files and checksum result here.
- **Progress (2026-12-23):** The eight 0.1.0 GitHub Release assets were staged
  in `brand/dist/bunny/` (ignored) and passed `shasum -a 256 -c SHA256SUMS`.
  Bunny CLI 0.25.0 was installed at `~/.local/bin/bunny`. No Bunny CLI login or
  storage zones exist yet; account sign-up, email confirmation and the browser
  login are the next step. Planned names: storage zone and Pull Zone
  `darumareleases` (`darumareleases.b-cdn.net`); if that name is taken, use
  `darumareleasesza` and record the real hostname here. No 0.5.0 mirror files are
  staged yet.
- **Why it fits:** no new domain is required, the files are stored in Africa,
  and the African delivery list is strong.

### Option B — Cloudflare R2 (free; African edge delivery, storage outside Africa)

Best fit when free hosting matters more than an African storage region.

- **Free tier:** 10 GB storage, 1 million Class A and 10 million Class B
  operations per month, and free egress. The 0.1.0 files (about 64.5 MB) fit
  easily. See <https://developers.cloudflare.com/r2/pricing/>.
- **Delivery:** Cloudflare lists 33 locations in Africa (December 2026),
  including Abidjan, Accra, Addis Ababa, Algiers, Cairo, Cape Town, Dakar, Dar
  es Salaam, Douala, Durban, Johannesburg, Kampala, Kigali, Kinshasa, Lagos,
  Luanda, Lusaka, Maputo, Mombasa, Nairobi, Tunis and Windhoek. See
  <https://www.cloudflare.com/network>.
- **Data location:** R2 bucket location hints are `wnam`, `enam`, `weur`, `eeur`,
  `apac` and `oc`; there is no Africa hint. Files are stored outside Africa and
  cached at the African edge. Treat R2 as edge delivery in Africa, not storage
  in Africa. See <https://developers.cloudflare.com/r2/buckets/data-location>.
- **Public URL:** a custom domain on Cloudflare is recommended for a public
  mirror. The `r2.dev` endpoint is rate-limited and is for development.
- **Setup:** Rose signs in to Cloudflare. Create an R2 bucket and a custom domain
  (or use `r2.dev` for a test). Upload the eight 0.1.0 release assets (seven
  build and source files plus `SHA256SUMS`). Verify every download and checksum,
  then record the URL here before adding it to public copy.
- **Check:** some Cloudflare accounts need a payment method to enable R2.
  Confirm at sign-up.

### Option C — itch.io (live 2027-01-01)

The itch.io page <https://catattakprotonme.itch.io/daruma> carries 10 0.5.0
files: the nine desktop/native archives and `SHA256SUMS`. The web and source
archives link to GitHub Releases v0.5.0. It is a storefront and download page,
not an Africa-local mirror. All 10 uploads were downloaded anonymously and
matched `SHA256SUMS`; see `brand/dist/itch/README.md`.

## Rules for every mirror

- Never publish a mirror URL before downloading every file without login and
  checking `shasum -a 256 -c SHA256SUMS` (or `sha256sum -c`).
- Upload `SHA256SUMS` with the files. For earlier 0.1.0 builds, label them
  clearly as 0.1.0 and keep their own checksum file; do not mix them with the
  current 0.5.0 GitHub files.
- Do not use anonymous paste sites or Catbox. Do not link Gitee until it is
  public and tested without login.
- Add the URL to root `README.md`, `brand/site/index.html`,
  `brand/dist/github/RELEASE_NOTES.md`, `brand/dist/itch/description.html` and
  `brand/dist/gumroad/description.html` only after verification, and keep the
  "earlier 0.1.0 builds" wording accurate.
- Record the date, URL, file list and checksum result in this file after upload.

## Next step for Rose

Create the Bunny account at <https://dash.bunny.net/auth/register> (free trial,
no payment card) and confirm the email. Then reply "account ready"; the next
step is a fresh `bunny login`, then create the storage zone and Pull Zone,
upload the eight staged 0.1.0 files, verify every Pull Zone download against
`SHA256SUMS`, and record the URL here and in the public copy. Option B
(Cloudflare R2) stays the fallback. No Africa-local mirror is live yet; the
0.5.0 release is on GitHub Releases, the optional Gumroad listing carries the
0.5.0 macOS DMG and 0.5.0 source archive, and the itch.io page carries 10 0.5.0
files.
