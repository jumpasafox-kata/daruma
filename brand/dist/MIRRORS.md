# Daruma mirrors and download hosts

Canonical download and checksums: GitHub Releases at
<https://github.com/jumpasafox-kata/daruma/releases>. Every mirror must hold files
whose SHA-256 matches the GitHub Release `SHA256SUMS`. Label what each mirror
has: an earlier build with a different `SHA256SUMS` is not interchangeable with
the current release.

## Live now (2026-12-23)

| Host | Contents | Status | Notes |
| --- | --- | --- | --- |
| GitHub Releases | 0.1.0: 8 files (6 builds + source + `SHA256SUMS`). 0.2.0: prepared, not yet published | Live, canonical | Public, no login; all 0.1.0 assets checked 2026-12-22. Global CDN. |
| Yandex Disk | Earlier macOS, Linux and source files from the 0.1.0 cycle; no Windows installer; own `SHA256SUMS` | Live | Public folder; can show a captcha; different builds from GitHub. Not updated to 0.2.0. |
| Gumroad | Earlier macOS DMG and 0.1.0 source archive; checksums on the listing | Live | Optional listing; macOS-only storefront copy. Not updated to 0.2.0. |
| Gitee | China mirror; no Windows installer | Private | Public switch blocked until a phone number is bound; do not link. |
| Project page (Vercel) | Links only, no binaries | Live | <https://daruma-releases.vercel.app/>. The repo copy links 0.2.0 downloads and goes live on the next `main` push; `v0.2.0` links return 404 until the release exists. |
| itch.io | Planned page + 8 release files | Not created | Copy and cover are ready in `brand/dist/itch/` for 0.1.0. |

The 0.2.0 language update is prepared in the repo at version 0.2.0. When the
`v0.2.0` GitHub Release is published, GitHub Releases becomes the only host for
the 0.2.0 builds and `daruma-0.2.0-source.tar.gz`. Yandex Disk and Gumroad stay
labeled as earlier 0.1.0 builds with their own checksums until new files are
uploaded, checked against a matching `SHA256SUMS`, and recorded here.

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
  show these. Upload the eight staged release assets with
  `bunny storage files upload --zone <zone> --to <file> --checksum` (the direct
  HTTP API is `jh.storage.bunnycdn.com` with the storage zone password and a
  `Checksum` header). Download every file from the Pull Zone without login, run
  `shasum -a 256 -c SHA256SUMS`, then add the URL to the public docs and record
  the date, URL, files and checksum result here.
- **Progress (2026-12-23):** The eight GitHub Release assets are staged in
  `brand/dist/bunny/` (ignored) and pass `shasum -a 256 -c SHA256SUMS`. Bunny
  CLI 0.25.0 is installed at `~/.local/bin/bunny`. No Bunny CLI login or storage
  zones exist yet; account sign-up, email confirmation and the browser login
  are the next step. Planned names: storage zone and Pull Zone `darumareleases`
  (`darumareleases.b-cdn.net`); if that name is taken, use `darumareleasesza`
  and record the real hostname here.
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
  (or use `r2.dev` for a test). Upload the eight release assets (seven build and
  source files plus `SHA256SUMS`). Verify every download and checksum, then
  record the URL here
  before adding it to public copy.
- **Check:** some Cloudflare accounts need a payment method to enable R2.
  Confirm at sign-up.

### Option C — Add itch.io as a download host

The planned itch.io page can carry the same eight files. It is a storefront and
download page, not an Africa-local mirror. Finish the page copy and uploads
first; see `brand/dist/itch/README.md`.

## Rules for every mirror

- Never publish a mirror URL before downloading every file without login and
  checking `shasum -a 256 -c SHA256SUMS` (or `sha256sum -c`).
- Upload `SHA256SUMS` with the files. For earlier builds, label them clearly and
  keep their own checksum file; do not mix them with current GitHub files.
- Do not use anonymous paste sites or Catbox. Do not link Gitee until it is
  public and tested without login.
- Add the URL to root `README.md`, `brand/site/index.html`,
  `brand/dist/github/RELEASE_NOTES.md`, `brand/dist/itch/description.html` and
  `brand/dist/gumroad/description.html` only after verification, and keep the
  "earlier builds" wording accurate.
- Record the date, URL, file list and checksum result in this file after upload.

## Next step for Rose

Create the Bunny account at <https://dash.bunny.net/auth/register> (free trial,
no payment card) and confirm the email. Then reply "account ready"; the next
step is a fresh `bunny login`, then create the storage zone and Pull Zone,
upload the eight staged files, verify every Pull Zone download against
`SHA256SUMS`, and record the URL here and in the public copy. Option B
(Cloudflare R2) stays the fallback. No new mirror is live yet.
