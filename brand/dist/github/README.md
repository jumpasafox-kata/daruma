# GitHub Releases runbook

Current release: **0.5.0** (see the 0.5.0 release record below). The 0.3.1
sections later in this file are kept as history.

`.github/workflows/release.yml` publishes one GitHub Release when a version tag
such as `v0.3.1` is pushed. The repository must be public so anyone can download
the assets without signing in. The canonical URL, used in the launch copy, is
<https://github.com/jumpasafox-kata/daruma/releases>.

## What the workflow does

| Job | Runner | What it builds |
| --- | --- | --- |
| `preflight` | `ubuntu-24.04` | Runs `scripts/check-release-tree.py` (version consistency, required build inputs, no local-only files), then checks that the tag is `v<package.json version>`. |
| `linux` | calls `linux.yml` (`ubuntu-24.04` and `ubuntu-24.04-arm`) | `.deb` and `.flatpak` for x86_64 and aarch64, after the package checks and smoke tests. |
| `windows` | calls `windows.yml` (`windows-latest`) | NSIS installer, after the sidecar and shell tests. |
| `native` | calls `native-app.yml` (`macos-15`, `ubuntu-24.04`, `windows-latest`) | `daruma-native` archives for macOS arm64, Linux x86_64 and Windows x86_64, plus the `daruma-web` static-site archive. |
| `macos` | `macos-15-intel` | Universal DMG for Apple silicon and Intel, built with `LAYOUT=0 bun run app:dmg:unsigned:universal`. Checks `lipo -archs` on `daruma` and `edo-host`. |
| `release` | `ubuntu-24.04` | Downloads all artifacts, runs `scripts/assemble-github-release.py` (which also copies the tracked `brand/dist/github/Daruma-Keyboard-Map-<version>.pdf` when present), builds `daruma-<version>-source.tar.gz`, writes `SHA256SUMS`, and publishes the release with `gh`. An existing release is updated with `--clobber`; a draft is published with `--draft=false --latest`. |

Release assets for 0.3.1:

- `Daruma-0.3.1.dmg`
- `Daruma_0.3.1_x64-setup.exe`
- `Daruma_0.3.1_amd64.deb`, `Daruma_0.3.1_arm64.deb`
- `Daruma-0.3.1-x86_64.flatpak`, `Daruma-0.3.1-aarch64.flatpak`
- `daruma-native-0.3.1-macos-arm64.tar.gz`, `daruma-native-0.3.1-linux-x86_64.tar.gz`, `daruma-native-0.3.1-windows-x86_64.zip`
- `daruma-web-0.3.1.tar.gz`
- `daruma-0.3.1-source.tar.gz`
- `Daruma-Keyboard-Map-0.3.1.pdf` (keyboard map visual guide, tracked in `brand/dist/github/` and packed by `assemble-github-release.py`)
- `SHA256SUMS`

The v0.3.1 release is published on GitHub Releases with these 13 files: the 10
build files, `daruma-0.3.1-source.tar.gz`, `Daruma-Keyboard-Map-0.3.1.pdf`
(tracked in `brand/dist/github/` and packed by `scripts/assemble-github-release.py`)
and `SHA256SUMS`. The `v0.3.0`,
`v0.2.0` and `v0.1.0` releases stay online with their own files and
`SHA256SUMS`. The release body is `brand/dist/github/RELEASE_NOTES.md`, the
0.3.1 text. The workflow publishes with `GITHUB_TOKEN` (`contents: write` on
the `release` job). It reads the version from `package.json`, so no workflow
edit is needed for 0.3.1.

Push tags do not trigger `linux.yml` or `windows.yml` directly; both workflows
listen to branches only on `push`, and expose `workflow_call` for the release
workflow. This avoids duplicate builds and a concurrency clash.

## One-time GitHub sign-in (browser)

The local `gh` login for `jumpasafox-kata` was expired on 2026-12-22 and was
refreshed with the `workflow` scope. If it expires again, sign in before
creating a repository or pushing a tag.

1. Open <https://github.com/login> in the browser and sign in to
   `jumpasafox-kata`. Complete 2FA or a passkey in the browser if GitHub asks.
2. Run this in the terminal when ready:

   ```sh
   gh auth login --hostname github.com --git-protocol https --web --scopes workflow
   ```

   `gh` shows a one-time code and opens <https://github.com/login/device> in
   the browser. Enter the code there and click **Authorize GitHub CLI**. On the
   consent page, approve the **workflow** permission as well. The default login
   has only `repo`, `read:org`, and `gist`; the `workflow` scope is required
   because the first push adds `.github/workflows/*.yml`. Do not paste the
   code, password, or token into chat.
3. If GitHub asks for organization access, skip it. This account publishes
   under `jumpasafox-kata`. If `gh` already has a login without the scope, run
   `gh auth refresh --hostname github.com --scopes workflow` instead.
4. Wait for the terminal to say `Logged in as <username>`, then run
   `gh auth status`. It must not say the token is invalid. The repository can
   then be created and the release pushed.

## Repository and first release

The public repository is `jumpasafox-kata/daruma`. The signed-in account is not a
member of the `StrangeLoopsAudio` organization, so the release uses the personal
account fallback. The launch copy
lives in `README.md`, `brand/social/`, `brand/dist/gumroad/`, and the local
`brand/dist/gitee/` files. It uses
`https://github.com/jumpasafox-kata/daruma/releases`. If the repository lands
under a different owner, update those links before launch.

Release status: the 0.3.1 GitHub Release (`v0.3.1`) is live, published
2026-12-27 and rebuilt on 2026-12-28 from commit `8d0c8bd` (the native-style UI
redesign and PolyMetatron seed-scrollbar build; tag object `b5c22cf`), with the 13 files listed above,
including
`daruma-0.3.1-source.tar.gz`, `Daruma-Keyboard-Map-0.3.1.pdf` and
`SHA256SUMS`. The `v0.3.0`, `v0.2.0` and `v0.1.0` GitHub Releases stay online
with their own files and `SHA256SUMS`; all 0.1.0 assets were checked without
login on 2026-12-22. The Gumroad listing is published and carries the 0.3.1
macOS DMG (15,010,206 bytes) and the 0.3.1 source archive (64,523,597 bytes),
with the 0.3.1 copy, cover and thumbnail (checked 2026-12-28). The Yandex Disk mirror and the private Gitee
mirror carry earlier 0.1.0 files. `package.json`,
`src-tauri/tauri.conf.json`, `src-tauri/Cargo.toml`, `src-tauri/Cargo.lock`,
`native-app/Cargo.toml` and `native-app/Cargo.lock` are at 0.3.1, and
`brand/dist/github/RELEASE_NOTES.md` holds the release body. The Gitee mirror
stays private until the Gitee account binds a phone number; do not link it
until the repository is public and the files download without login. The
project page at <https://daruma-releases.vercel.app/> is live, shows Daruma
0.3.1 and links the v0.3.1 downloads from GitHub Releases for all builds, the
keyboard map guide and source (9 links), plus the earlier 0.1.0 Yandex Disk
mirror and the optional Gumroad listing. The live page labels the Yandex Disk
mirror as earlier 0.1.0 and the Gumroad listing as 0.3.1, and has no old Catbox
links (checked 2026-12-28; all six live i18n catalogs matched local and the old
local archive URLs returned 404). The mirror inventory and the Africa-friendly
mirror plan (Bunny.net Johannesburg or Cloudflare R2, neither live yet) are in
`brand/dist/MIRRORS.md`.

## 0.5.0 release record (published 2027-01-01)

Status: `v0.5.0` ("Daruma Trifecta 0.5.0") is published on GitHub Releases from
tag commit `e4a0253` (tag object `7edbeba`). The release workflow run
`53066265450` passed preflight, Linux packages and smokes, Windows, native
archives and the universal macOS DMG after the earlier run failed the Linux
smoke selector for the new "Daruma Tauri" window title. The release has 12
assets: `Daruma-0.5.0.dmg` (15,980,405 bytes, SHA-256
`dda8077de6e94d752fec77ee9f4cc626d4f3504f34f89074a58605b9a05e546e`),
`Daruma.Tauri_0.5.0_x64-setup.exe` (5,855,190 bytes),
`Daruma.Tauri_0.5.0_amd64.deb` (8,455,760 bytes),
`Daruma.Tauri_0.5.0_arm64.deb` (8,342,392 bytes),
`Daruma-0.5.0-x86_64.flatpak` (6,152,224 bytes),
`Daruma-0.5.0-aarch64.flatpak` (5,949,424 bytes),
`daruma-native-0.5.0-macos-arm64.tar.gz` (7,468,442 bytes),
`daruma-native-0.5.0-linux-x86_64.tar.gz` (11,789,619 bytes),
`daruma-native-0.5.0-windows-x86_64.zip` (6,027,161 bytes),
`daruma-web-0.5.0.tar.gz` (977,857 bytes),
`daruma-0.5.0-source.tar.gz` (74,450,799 bytes, SHA-256
`5c8e8c15a4180d5a7a035e482de27ccb15a737eb749aff71aea7d6cd9835b822`) and
`SHA256SUMS` (normalized to the release asset names, self digest
`1411d2476ca95aebc570a65c9b7b1692ecd042ab5498a8a6f6920b13bed33684`).
The release body is `brand/dist/github/RELEASE_NOTES.md`; the release title is
"Daruma Trifecta 0.5.0".

The source homes are separate public repositories: Daruma Tauri and shared code
at <https://github.com/jumpasafox-kata/daruma> (tag `v0.5.0` at `e4a0253`;
main carries the release and post-release records), experimental Daruma Rusty at
<https://github.com/jumpasafox-kata/daruma-rusty> (synced to `3ead165`), and
experimental Daruma B-type at <https://github.com/jumpasafox-kata/darumaz>
(synced to `0a0bca3`). The Rusty mirror builds standalone with
`sh scripts/build-native-app.sh`; the B-type mirror syncs `blood/` and `native/`
with `scripts/sync-darumaz.py`.

The live Gumroad listing <https://strangeloops.gumroad.com/l/daruma> is
renamed "Daruma Trifecta — Microtonal Tracker" and carries the 0.5.0 macOS DMG
(15,980,405 bytes, SHA-256
`dda8077de6e94d752fec77ee9f4cc626d4f3504f34f89074a58605b9a05e546e`) and
`daruma-0.5.0-source.tar.gz` (74,450,799 bytes, SHA-256
`5c8e8c15a4180d5a7a035e482de27ccb15a737eb749aff71aea7d6cd9835b822`).
Both Gumroad downloads matched those hashes. The live cover
`05fd53a7fcdeb02f0b06d3146d24315c` says "0.5.0 · 15 MB" and the thumbnail
(`https://public-files.gumroad.com/sjdzcnoxnq4vecg081yqh4i1qh6q`) says
"TRIFECTA · FREE · 0.5.0" (checked 2027-01-01). The copy names Daruma Tauri as
the most complete app, labels Daruma Rusty (Rust) and Daruma B-type (Blood) as
experimental experiments, and links all three source repositories. The listing
copy also links the live itch.io page (synced 2027-01-01).

The live itch.io page <https://catattakprotonme.itch.io/daruma> carries 10
0.5.0 files: the six Daruma Tauri desktop builds, the three Daruma Rusty
archives and `SHA256SUMS`. `daruma-web-0.5.0.tar.gz` and
`daruma-0.5.0-source.tar.gz` link to this GitHub Release. On 2027-01-01 all 10
uploads were downloaded anonymously and matched `SHA256SUMS`; the SHA-256 of
`SHA256SUMS` itself matches the value above. The page is linked from the live
project page, the 0.5.0 release notes (which match local `RELEASE_NOTES.md` at
7,429 bytes local; 7,430 bytes live with GitHub's trailing newline), the
Gumroad listing copy and the root README (README edit is local only). See `brand/dist/itch/README.md`.

## 0.3.1 release record (published 2026-12-27, rebuilt 2026-12-28)

Status: `v0.3.1` is published on GitHub Releases with the 13 files listed above.
The tag was last moved on 2026-12-28 to commit `8d0c8bd` (tag object
`b5c22cf`), which carries the native-style UI redesign plus the PolyMetatron
seed scrollbar, so the current 0.3.1 assets are the rebuilt ones described at
the end of this section. The earlier `v0.3.0`,
`v0.2.0` and `v0.1.0` releases stay online with their own files and
`SHA256SUMS`.

Originally, tag `v0.3.1` pointed to commit `f9c4ffe` (tag object `248c361`).
Release run `52070923781` succeeded on attempt 2. Attempt 1 built the web
archive, the native Linux and Windows apps, the Windows installer, the Linux
packages and the universal DMG, but GitHub cancelled the `Native app
(macos-arm64)` job after 15 minutes in the queue (no hosted macOS arm64 runner
available), so the publish job was skipped. `gh run rerun 52070923781 --failed`
re-ran that job and the publish job passed.

On 2026-12-27 all 12 assets answered anonymous range requests (HTTP 206) and
every GitHub API SHA-256 digest matched `SHA256SUMS` (`SHA256SUMS` itself
matched its API digest). The published `Daruma-0.3.1.dmg` (14,979,233 bytes,
SHA-256 `2f50315822a3529816ea8291818c77e20078713d424f361a1b6a45ecacd4bdd1`),
`daruma-native-0.3.1-macos-arm64.tar.gz` (6,319,403 bytes, SHA-256
`b8fab88b46c17b4fe6391fd18d48af214162055a1dd4dc26ef03dbae1648784e`) and
`daruma-0.3.1-source.tar.gz` (55,804,154 bytes, SHA-256
`9c7556c45679339bb37cde5a4fb90ba679492b403dff53f87a300c7ab35ffce0`) were
downloaded without login and matched `SHA256SUMS`. The DMG holds a universal
`Daruma.app` version 0.3.1 (x86_64 and arm64 `daruma` and `edo-host`) with
`Remove Quarantine.app` and `Read Me (Unsigned).txt`. The native archive holds
arm64 `daruma-native` and `edo-host`; the binary and `README.txt` carry the
Guide keyboard map and block transforms. The source archive holds
`native-app/src/app/keymap.rs` matching the tag, `LICENSE`, `CREDITS.md` and
`native/vendor/mi-plaits-dsp/Cargo.toml`, with `package.json` at 0.3.1. The
published release body matches `brand/dist/github/RELEASE_NOTES.md` apart from
the trailing newline GitHub adds. The project page at
<https://daruma-releases.vercel.app/> was deployed from `main` at `f9c4ffe`: it
shows Daruma 0.3.1 with 8 `v0.3.1` download links, no Catbox links, all six
live `i18n/*.json` catalogs matched local files, the 8 links answered
anonymously, and `/README.md`, `/.env.local` and the old local
`daruma-0.1.0-*.tar.gz` URLs returned 404 (checked 2026-12-27).

On 2026-12-28 the keyboard map visual guide `Daruma-Keyboard-Map-0.3.1.pdf`
(3,723,074 bytes, SHA-256
`ce6a2aad2b92a7a6c6052e1ab707cc763b374a6b13ddc5d1206713198eec7d48`; exported
from the chat artifact "Daruma Keyboard Map — Visual Guide" with its version
labels at 0.3.1) was added to the release and `SHA256SUMS` was rebuilt to
include it (self digest
`d73c4403671ab95281427e8f42ac78c7419d64d18896069a42745747270b6c6f`); the
release body was edited to the updated `RELEASE_NOTES.md`. All 13 assets'
GitHub API digests match `SHA256SUMS`, the PDF and updated `SHA256SUMS`
answered anonymous range requests (HTTP 206), the published body matches the
file apart from the trailing newline, and the project page (main at `d27ccf3`)
shows 9 `v0.3.1` download links with the Gumroad listing labelled 0.3.1
(checked 2026-12-28). On 2026-12-28 both 0.3.1 apps were also installed in
`/Applications` on the Mac from the verified release files and each started and
quit cleanly (see `HANDOFF.md`).

Earlier on 2026-12-28 the 0.3.1 release was rebuilt from the order-step fix
commit `28e66c1` (superseded by the native-style UI redesign rebuild at the end
of this section) (web `Alt+PageUp` / `Alt+PageDown` order stepping and the native
keymap fix) with tag `v0.3.1` moved to that commit (tag object `c18bbd3`).
`scripts/assemble-github-release.py` now copies the tracked
`brand/dist/github/Daruma-Keyboard-Map-<version>.pdf` into its upload folder,
so the workflow produces all 13 files. Release run `52253357120` cancelled
`Native app (macos-arm64)` on attempt 1 after 15 minutes in the queue;
`gh run rerun 52253357120 --failed` ran attempt 2. Deleting the remote tag
made GitHub turn the release into a draft, so the publish step's upload
(`--clobber`) replaced the assets but `gh release edit --latest` failed with
HTTP 422; the draft was published with `gh release edit v0.3.1 --draft=false
--latest --title "Daruma 0.3.1" --notes-file brand/dist/github/RELEASE_NOTES.md`
(republished 2026-12-28T08:30:56Z). The rebuilt `Daruma-0.3.1.dmg`
(14,979,818 bytes, SHA-256
`489aab185a98faf42bf447fb3a515ce47ab246d5a5814ce88816a58be664f174`),
`daruma-native-0.3.1-macos-arm64.tar.gz` (6,319,265 bytes, SHA-256
`1cd42af7fb7b70213615378adb1ad3e9b13dccee459f048814f93098c4ef1ffb`) and
`daruma-0.3.1-source.tar.gz` (59,074,450 bytes, SHA-256
`75d51f75914899d40bc87f3e1b825d8ca89cf749c3e7ede178a665d6382c5b02`) were
downloaded without login and matched `SHA256SUMS`; all 12 file digests match
the GitHub API digests, `SHA256SUMS` matches its own API digest
`084ac0310a17b9c078dfdd65741d429ba8db9ecb3dd11d33c7975cbbe09ebcf6`, all 13
assets answer anonymous range requests (HTTP 206), and the published body
matches `brand/dist/github/RELEASE_NOTES.md` apart from the trailing newline.
The DMG holds universal `Daruma.app` 0.3.1 with `Remove Quarantine.app` and
`Read Me (Unsigned).txt` and passes `codesign --verify --deep --strict`; the
native archive holds arm64 `daruma-native` and `edo-host` and
`daruma-native --help` runs; the source archive holds the fixes in
`src/main.ts` and `native-app/src/app.rs`, the updated release notes and the
guide PDF; the web archive's `assets/index-DXlakFfn.js` SHA-256
`d22715e25e81180b8e5bdd2dc25e413f7422ca50d22fd5360eaac3fb6cc2c384` matches the
local fixed build, and the CI tests on the tag passed
(`alt_page_keys_step_order_slots_like_the_guide_says`). The optional Gumroad
listing was also re-uploaded with the same new DMG and source archive and
displays the new sizes and checksums (checked 2026-12-28; see
`brand/dist/MIRRORS.md`). The source archive is the snapshot of tag `v0.3.1` at
commit `28e66c1`; it does not contain the later commits on `main` (the rebuild
record, the Gumroad checksum/script updates, and the draft-safe workflow fix),
so use the release page and the Gumroad listing for the current checksums.

An earlier rebuild on 2026-12-28 moved tag `v0.3.1` to commit `911007e`, which
adds the native-style UI redesign to Daruma and Daruma Native and keeps the
order-step fixes. It also points `scripts/plugin-editor-smoke.sh` at the
right-hand Instrument inspector's Sound tab using the live window geometry,
drops a duplicated Lissajous card append in `src/main.ts`, adds the redesign
to the release notes and Gumroad copy, and installs the `stable` Rust macOS
targets in `.github/workflows/native-app.yml` so the universal macOS
`edo-host` builds on the `macos-arm64` job. Tag `v0.3.1` moved to `911007e`
(new tag object `e1b7591`, force-pushed) and Release run `52293912306`
succeeded on attempt 1: both Linux packages passed the `.deb` and Flatpak
smoke tests (plugin editor open and close), `Native app (macos-arm64)` built,
the universal DMG passed its checks, and the publish step passed. Earlier runs
during the rebuild were cancelled or failed while the smoke click point and
CI target were fixed; the `macos-arm64` job was also cancelled after 15
minutes in the queue and restarted with `gh run rerun --failed`. The assets
from that rebuild were:

- `Daruma-0.3.1.dmg` (15,009,716 bytes, SHA-256
  `bc0e0813370c7d99d7b78c34d15efa8161ba1f5f6d4e63e1a04d33f31944a00f`): universal
  `Daruma.app` 0.3.1 (`daruma` and `edo-host` are x86_64 + arm64) with
  `Remove Quarantine.app` and `Read Me (Unsigned).txt`; it passes
  `codesign --verify --deep --strict` (ad-hoc signature).
- `daruma-native-0.3.1-macos-arm64.tar.gz` (7,350,877 bytes, SHA-256
  `001c521540f49f1f8e643d88d873e556d6adabace18094fe92e32678459233b4`): arm64
  `daruma-native` and a universal (x86_64 + arm64) `edo-host`;
  `daruma-native --help` runs.
- `daruma-0.3.1-source.tar.gz` (64,521,395 bytes, SHA-256
  `0ed2247655f191ed6c81324a7823c3c5ae9998362889b16c0e9fa14d878b02cd`): the tag
  `v0.3.1` snapshot at `911007e`, with `package.json` 0.3.1, the redesign in
  `src/main.ts`, the geometry-based smoke click, the `native-app.yml`
  stable-target step, `LICENSE`, `CREDITS.md` and `RELEASE_NOTES.md`.
- `daruma-web-0.3.1.tar.gz` (955,440 bytes, SHA-256
  `3062039dea77c1a946135e2dfce2f78736a3dd7974b788dc26643e3c75a4b705`):
  `assets/index-DuB6rqm7.js` (SHA-256
  `7dbb76910cfc861eb6e9d6269ff5c805fce334441ef938a0fb76fdf7799610ff`) and
  `assets/index-BGOCrT2B.css` (SHA-256
  `5dda8b43ebfe9ef4403017a7e77737c6b3b80453136916f27f7d44546b6e25f4`), the
  same as the local build of `911007e`. The DMG's `Daruma.app` binary also
  embeds the same asset names (`index-DuB6rqm7.js` and `index-BGOCrT2B.css`,
  seen with `strings`).

At that rebuild, all 13 assets' GitHub API digests matched `SHA256SUMS` (12
files; `SHA256SUMS` self digest
`3fe76922a3d72aa9ee92844ec600f9a7f1968ba4aea4560376c690efe58d0d4e`), all 13
assets answered anonymous range requests (HTTP 206), and the published body
matched `brand/dist/github/RELEASE_NOTES.md` exactly. The optional Gumroad
listing was re-uploaded with the same DMG and source archive and its public
page showed the sizes and checksums of that rebuild with no older values
(checked 2026-12-28; see `brand/dist/MIRRORS.md`). The source archive was the
snapshot of tag `v0.3.1` at `911007e`. That rebuild left
`/Applications/Daruma.app` at 0.2.0 and `/Applications/Daruma Native.app` at
the older 0.3.1 seed build; both were superseded by the rebuild below.

Latest rebuild with the PolyMetatron seed scrollbar (2026-12-28): commit
`ca85cbc` adds the seed scrollbar (`gen-seed-scroll`) to PolyMetatron in both
Daruma and Daruma Native, and commit `8d0c8bd` adds the seed scrollbar to the
0.3.1 release notes and Gumroad copy. Tag `v0.3.1` moved to `8d0c8bd` (new tag
object `b5c22cf`, force-pushed) and Release run `52390423856` succeeded on
attempt 1: both Linux packages passed the `.deb` and Flatpak smoke tests,
`Native app (macos-arm64)` built, the universal DMG passed its checks, and the
publish step passed. The current assets are:

- `Daruma-0.3.1.dmg` (15,010,206 bytes, SHA-256
  `2aa5f050f1bfd69ecc95b9c8fd753aa35d90b6a0cf7a8b0b67b183342af29ffb`): universal
  `Daruma.app` 0.3.1 (`daruma` and `edo-host` are x86_64 + arm64) with
  `Remove Quarantine.app` and `Read Me (Unsigned).txt`; it passes
  `codesign --verify --deep --strict` (ad-hoc signature). Its embedded web
  assets are `assets/index-D82WAMFR.js` and `assets/index-CKULKtXi.css`.
- `daruma-native-0.3.1-macos-arm64.tar.gz` (7,350,646 bytes, SHA-256
  `9f9623105f122397988aaea68c49e410d3e90f771c0dfc0765298d19460a3f9f`): arm64
  `daruma-native` and a universal (x86_64 + arm64) `edo-host`; the binary
  carries the seed hint (`Click or drag to change the seed`) and
  `daruma-native --help` runs.
- `daruma-0.3.1-source.tar.gz` (64,523,597 bytes, SHA-256
  `f13ee8136bbe5150b0c65defe0de52905bc2f9175979a30e716b4413cc739f8f`): the tag
  `v0.3.1` snapshot at `8d0c8bd`, with `package.json` 0.3.1, the seed scrollbar
  in the web and native apps, the release notes, `LICENSE`, `CREDITS.md` and
  `RELEASE_NOTES.md`.
- `daruma-web-0.3.1.tar.gz` (954,425 bytes, SHA-256
  `ce93a6f7f0fbc01c921cb04fb7ed97e62f8a23d0f0e3c8ba9103568d5f286f55`):
  `assets/index-D82WAMFR.js` (SHA-256
  `1a5158f6bd22e73df12e140127033965eedde5a2acc93699524ca3a84f32e49`) and
  `assets/index-CKULKtXi.css` (SHA-256
  `e3767fe72db8ea84708674b966d2f2717ed2e8e9eb5cec7f170efb2d638c0d92`), the
  same as the local build. The DMG's `Daruma.app` embeds the same asset names.

All 13 assets were downloaded without login; `shasum -a 256 -c SHA256SUMS`
passed, every GitHub API digest matches, and all 13 answered anonymous range
requests (HTTP 206). `SHA256SUMS` is 1,138 bytes with self digest
`b27ab9cd0fa111e860e58d0a573519f56fda5778bd2320f7f645236097e5557f`.
`Daruma-Keyboard-Map-0.3.1.pdf` did not change. The optional Gumroad listing
was re-uploaded with the same new DMG and source archive; both live downloads
matched the new SHA-256 values, and its public page shows the new sizes and
checksums with no old values (checked 2026-12-28; see
`brand/dist/MIRRORS.md`). Both installed Mac apps were refreshed from this
release (`/Applications/Daruma.app` from the DMG and
`/Applications/Daruma Native.app` from the native archive); both opened their
redesigned windows, showed the PolyMetatron seed scrollbar, and quit cleanly.
Not checked: dragging the seed scrollbar, audio output, and opening or saving
projects. The source archive is the snapshot of tag `v0.3.1` at `8d0c8bd`; it
does not contain this docs/checksum commit on `main`.

## 0.3.0 release record (published 2026-12-26)

Status: `v0.3.0` is published on GitHub Releases with its 12 files (the 10 build
files, `daruma-0.3.0-source.tar.gz` and `SHA256SUMS`).
The earlier `v0.2.0` and `v0.1.0` releases stay online with their own files.

Tag `v0.3.0` points to commit `0e3c6c9` (tag object `af2de81`). Release run
`51888972482` succeeded. Earlier attempts: run `51884229064` failed native
macOS unit tests because the test build made the menu bar on worker threads
(commit `d2de2ff` skips it under `cfg(test)`); run `51885351969` was cancelled
for a commit footer typo; run `51885388830` built every other job but the macOS
universal DMG job timed out twice waiting for a macOS arm64 hosted runner.
Commit `0e3c6c9` moves the DMG job to `macos-15-intel`; the universal build
compiles and joins both slices on either host architecture.

The source archive, build files and `SHA256SUMS` are on the release. On
2026-12-26 all 12 assets answered anonymous range requests, every GitHub API
SHA-256 digest matched `SHA256SUMS` (`SHA256SUMS` matched its own digest), and
the published Linux assets downloaded locally matched `SHA256SUMS`. The source
archive holds `LICENSE`, `CREDITS.md` and
`native/vendor/mi-plaits-dsp/Cargo.toml`. The workflow steps are the same as the
0.2.0 record below; replace the version where it names 0.2.0.

## 0.2.0 release record (published 2026-12-24)

Status: `v0.2.0` is published on GitHub Releases with its 12 files (the 10 build
files, `daruma-0.2.0-source.tar.gz` and `SHA256SUMS`). The earlier `v0.1.0`
release stays online with its 8 files. The steps below are
the record for this release and the checklist for the next version.

Run these steps from the repo root, in order. The 0.2.0 tag must point to a
commit that contains the localization code, the 0.2.0 version, the 0.2.0 notes
and the project page with its language switcher. Do not push a future tag until
the worktree checks and the build pass.

1. Check the local state and the version agreement:

   ```sh
   git status --short
   python3 scripts/check-release-tree.py --worktree
   bun run build
   ```

   `check-release-tree.py --worktree` checks that `package.json`,
   `src-tauri/tauri.conf.json`, `src-tauri/Cargo.toml` and
   `native-app/Cargo.toml` all say `0.2.0` and that every required build input
   exists. `bun run build` includes
   `scripts/check-i18n.py`. Both must pass.

2. Commit the release tree first. `.gitignore` keeps `.env`, release binaries,
   `target/`, `node_modules/`, `brand/dist/gitee/` and `roto-preview.png` out of
   git. Stage the release files, check, then commit:

   ```sh
   git add -A
   python3 scripts/check-release-tree.py
   git status --short
   git commit -m "Prepare Daruma 0.2.0 release"
   ```

   `check-release-tree.py` fails if a required build input is not staged or if
   a local-only file is staged. Use `git ls-files brand/dist/gitee` and
   `git ls-files roto-preview.png` only to confirm they are absent.

3. Push the tag first, wait for the release, then push `main`:

   ```sh
   git tag -a v0.2.0 -m "Daruma 0.2.0"
   git push origin v0.2.0
   # after the Release workflow succeeds and step 5 checks pass:
   git push origin main
   ```

   The tag must be `v0.2.0` (`v` plus the `package.json` version), or the
   `preflight` job fails. Pushing `main` deploys `brand/site/` through Vercel,
   and the project page in this commit links `v0.2.0` downloads. The `v0.2.0`
   release now exists, so those links resolve; for a future release, pushing
   `main` before its release exists leaves the new download links at 404 until
   CI finishes.

4. Watch the run and check the release:

   ```sh
   gh run list --workflow Release --limit 5
   gh run watch
   gh release view v0.2.0
   ```

   The `release` job uploads the 10 0.2.0 build files,
   `daruma-0.2.0-source.tar.gz` and `SHA256SUMS` (12 files), and publishes
   `brand/dist/github/RELEASE_NOTES.md` as the release body. The published
   `v0.2.0` release has all 12 assets (checked through the GitHub API on
   2026-12-25).

5. Verify without login, then update the mirrors and public copy. For the
   published 0.2.0 release, `brand/dist/MIRRORS.md` records the 0.2.0 files and
   the live project page shows the 0.2.0 downloads and labels the Yandex Disk and
   Gumroad mirrors as earlier 0.1.0 builds (checked 2026-12-25). Verification still requires
   that every 0.2.0 asset downloads without a GitHub login and `SHA256SUMS`
   matches (see the next section). The Yandex Disk mirror, the Gumroad listing
   and the private Gitee mirror still carry earlier 0.1.0 files with their own
   checksums. Keep their labels as "earlier 0.1.0 builds"; do not upload 0.2.0
   files there or call them 0.2.0 until they are replaced with matching
   `SHA256SUMS` and checked. Update `brand/dist/itch/` and `brand/dist/gumroad/`
   only after their own 0.2.0 files and checksums exist. Commit and push any
   further changes so the live page stays current.

6. Post the 0.2.0 language-update copy from `brand/social/language-update.md`
   only after step 5, once the live page shows 0.2.0. Ask a native speaker to
   check the draft translations first.

## Verify without login

Open the public repository in a private browser window and check:

1. The release page lists every asset above and the release notes.
2. Every asset downloads without a GitHub login.
3. `SHA256SUMS` matches the downloaded files:
   `shasum -a 256 -c SHA256SUMS` on macOS, or `sha256sum -c SHA256SUMS` on Linux.
4. The source archive opens and contains `LICENSE`, `CREDITS.md`, and
   `native/vendor/mi-plaits-dsp/Cargo.toml`.

The launch copy names GitHub Releases as the place for all builds, with Gumroad
as a published listing for the 0.3.1 macOS DMG and 0.3.1 source archive (the
optional listing has its own checksums on the listing page) and Gitee as a
private China mirror of earlier 0.1.0 files without Windows. Do not post or link the launch copy until the workflow succeeds and
every asset downloads without login. Do not link Gitee until the account binds
a phone number and the mirror is public. The project page at
<https://daruma-releases.vercel.app/> is deployed from `brand/site/` through
the Vercel project `strange-loops/daruma-releases`, which is Git-connected to
`jumpasafox-kata/daruma` (production branch `main`, Root Directory
`brand/site`). See `brand/site/README.md` for redeploy steps.

## Re-running and fixing failures

- To rebuild a released tag, move it locally and delete the remote tag before
  pushing it again; otherwise re-run the failed workflow from the Actions tab
  or with `gh run rerun <run-id>`. Deleting the remote tag makes GitHub turn
  the existing release into a draft. The publish step reads `isDraft` and
  edits a draft with `--draft=false --latest` after uploading with
  `--clobber`, so the draft is published again. Tag runs from before this
  workflow fix fail on `gh release edit ... --latest` with HTTP 422 ("Latest
  release cannot be draft or prerelease") after uploading the files; publish
  the draft with `gh release edit v<version> --draft=false --latest --title
  "Daruma <version>" --notes-file brand/dist/github/RELEASE_NOTES.md` (used
  for `v0.3.1` on 2026-12-28).
- The publish step is idempotent: if the release already exists, it uploads
  with `--clobber` and edits the title and notes. `assemble-github-release.py`
  adds `brand/dist/github/Daruma-Keyboard-Map-<version>.pdf` to the upload and
  `SHA256SUMS` when that tracked file is present.
- If `gh release create` fails with HTTP 403, check that the repository or
  organization allows `GITHUB_TOKEN` to write contents under
  **Settings → Actions → General → Workflow permissions**.
- If the macOS build fails because a Rust target is missing, check the
  **Install Rust 1.92.0** and **Install stable Rust for the sidecar cross build**
  steps. `scripts/sidecar.mjs` uses the `stable` toolchain, while
  `rust-toolchain.toml` pins 1.92.0 for the Tauri build.

## Local checks

```sh
python3 -m py_compile scripts/make-source-archive.py scripts/assemble-github-release.py scripts/check-release-tree.py
python3 scripts/check-release-tree.py --worktree
python3 scripts/make-source-archive.py /tmp/daruma-test-source.tar.gz HEAD
python3 scripts/assemble-github-release.py DOWNLOAD_DIR /tmp/daruma-upload
```

Run `python3 scripts/check-release-tree.py` without `--worktree` after staging
the release tree. The local source archive from `HEAD` contains `README.md`,
`LICENSE`, and `CREDITS.md` only after the release tree is committed.

`assemble-github-release.py` reads the version from `package.json` and expects
one `.dmg`, one Windows installer named `Daruma_0.3.1_x64-setup.exe`, two
`.deb`, and two `.flatpak` files in its downloads folder; it adds
`brand/dist/github/Daruma-Keyboard-Map-0.3.1.pdf` when present, builds
`daruma-0.3.1-source.tar.gz`, and writes `SHA256SUMS` covering all of them. The
real Windows installer can only be built on Windows or in the GitHub workflow.
