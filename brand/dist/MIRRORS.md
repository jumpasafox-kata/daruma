# Daruma mirrors and download hosts

Canonical download and checksums for the current 0.3.1 release: GitHub Releases
at <https://github.com/jumpasafox-kata/daruma/releases/tag/v0.3.1>. Every 0.3.1
mirror must hold files whose SHA-256 matches the 0.3.1 release `SHA256SUMS`.
Earlier releases are 0.3.0, 0.2.0 and 0.1.0 copies with their own `SHA256SUMS`;
do not mix them with the 0.3.1 files or call them 0.3.1.

## Live now (2026-12-28)

| Host | Contents | Status | Notes |
| --- | --- | --- | --- |
| GitHub Releases | 0.3.1: 13 files (10 builds + source + keyboard map guide PDF + `SHA256SUMS`), published 2026-12-27 and rebuilt 2026-12-28 on `v0.3.1` from commit `8d0c8bd` (native-style UI redesign + PolyMetatron seed scrollbar; tag object `b5c22cf`). 0.3.0, 0.2.0 and 0.1.0: 12, 12 and 8 files on the earlier `v0.3.0`, `v0.2.0` and `v0.1.0` releases | Live, canonical | Public, no login. The v0.3.1 release is at <https://github.com/jumpasafox-kata/daruma/releases/tag/v0.3.1>; the 0.3.0, 0.2.0 and 0.1.0 releases stay online. All 13 rebuilt assets answered anonymous range requests (HTTP 206) and every GitHub API SHA-256 digest matches `SHA256SUMS` (12 files; `SHA256SUMS` self digest `b27ab9cd0fa111e860e58d0a573519f56fda5778bd2320f7f645236097e5557f`; checked 2026-12-28); all 0.1.0 assets were checked 2026-12-22. Global CDN. |
| Yandex Disk | Earlier 0.1.0 builds: macOS, Linux and source files from the 0.1.0 cycle; no Windows installer; own `SHA256SUMS` | Live (0.1.0) | Public folder; can show a captcha; different builds from GitHub. Still 0.1.0; not updated to 0.3.1. |
| Gumroad | 0.3.1: rebuild macOS DMG (15,010,206 bytes) and 0.3.1 source archive (64,523,597 bytes); 0.3.1 copy, cover and thumbnail; checksums on the listing | Live (0.3.1) | Optional listing; macOS-only storefront copy. Updated to 0.3.1 on 2026-12-28, then re-uploaded three times on 2026-12-28; the latest files are the PolyMetatron seed-scrollbar rebuild (tag `v0.3.1` at `8d0c8bd`). Both Gumroad downloads matched the new SHA-256 values (`2aa5f050…29ffb` and `f13ee813…39f8f`), and the public page shows only the new sizes and checksums. The public page lists `Daruma-0.3.1.dmg` and `daruma-0.3.1-source.tar.gz`; the only cover (`5d9579080f23d9fa9110128f32779ad8`) says "0.3.1 · 14 MB" (the new DMG is 14.31 MiB) and the thumbnail says "FREE · 0.3.1" (checked 2026-12-28). |
| Gitee | China mirror; earlier 0.1.0 files; no Windows installer | Private (0.1.0) | Public switch blocked until a phone number is bound; do not link. Not updated to 0.3.1. |
| Project page (Vercel) | Links only, no binaries | Live | <https://daruma-releases.vercel.app/> shows Daruma 0.3.1 and links the 0.3.1 downloads, including `Daruma-Keyboard-Map-0.3.1.pdf` (9 download links checked 2026-12-28); labels the Gumroad mirror as 0.3.1 and the Yandex Disk mirror as earlier 0.1.0; no Catbox links. |
| itch.io | Planned page + 0.1.0 release files (8 files) | Not created | Copy and cover are ready in `brand/dist/itch/` for the earlier 0.1.0 builds; not 0.3.1. |

The 0.3.1 native update is published on GitHub Releases (`v0.3.1`, published
2026-12-27 and rebuilt 2026-12-28 from commit `8d0c8bd` with the native-style
UI redesign and the PolyMetatron seed scrollbar, 13 assets including `daruma-0.3.1-source.tar.gz`,
`Daruma-Keyboard-Map-0.3.1.pdf` and `SHA256SUMS`). The optional Gumroad listing
also carries the rebuilt 0.3.1 macOS DMG and the rebuilt 0.3.1 source archive
with their own checksums on the listing page (checked 2026-12-28). The 0.3.0, 0.2.0 and 0.1.0
releases stay online with their own files and `SHA256SUMS`. Yandex Disk and
Gitee still hold earlier 0.1.0 builds with their own checksums, and the planned
itch.io page is also for the 0.1.0 files. They stay labelled as 0.1.0 until new
files are uploaded, checked against a matching `SHA256SUMS`, and recorded here.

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
  `darumareleasesza` and record the real hostname here. No 0.3.1 mirror files are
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

### Option C — Add itch.io as a download host

The planned itch.io page can carry the same eight 0.1.0 files. It is a storefront
and download page, not an Africa-local mirror. Finish the page copy and uploads
first; see `brand/dist/itch/README.md`.

## Rules for every mirror

- Never publish a mirror URL before downloading every file without login and
  checking `shasum -a 256 -c SHA256SUMS` (or `sha256sum -c`).
- Upload `SHA256SUMS` with the files. For earlier 0.1.0 builds, label them
  clearly as 0.1.0 and keep their own checksum file; do not mix them with the
  current 0.3.1 GitHub files.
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
(Cloudflare R2) stays the fallback. No new mirror is live yet; the 0.3.1 release
is on GitHub Releases, and the optional Gumroad listing also carries the 0.3.1
macOS DMG and 0.3.1 source archive.
