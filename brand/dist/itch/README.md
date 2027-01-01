# itch.io page — Daruma Trifecta 0.5.0

Status: LIVE at <https://catattakprotonme.itch.io/daruma> (public; created
2027-01-01 in the signed-in itch.io account `catattak@proton.me`, profile
`catattakprotonme`). The page carries the 10 files listed below;
`daruma-web-0.5.0.tar.gz`, `daruma-0.5.0-source.tar.gz` and every other 0.5.0
file link to GitHub Releases. The earlier 0.1.0 copy and checklist are replaced
by this 0.5.0 file. The page is linked from the live project page, the 0.5.0
GitHub release notes and the Gumroad listing copy; the root README link is
local only (not committed or pushed).

The live page description is [description.html](description.html), pasted in
the page editor's HTML mode (`<>` button).

## Page fields

| Field | Value |
| --- | --- |
| Title | `Daruma Trifecta` |
| Project URL | `daruma` (the page is `https://catattakprotonme.itch.io/daruma`) |
| Short description or tagline | `Free, open-source microtonal tracker family. Tauri is complete; Rusty and B-type experimental. macOS, Windows, Linux.` (117 characters; limit 120) |
| Classification | `Tools` |
| Kind of project | `Downloadable` |
| Release status | `Released` |
| Pricing | `No payments` (all files are free; no payment box) |
| Genre | `No genre` |
| Tags | 9 live tags. See [Tags](#tags) below. |
| Community | `Comments` (so users can report install problems on the page) |
| Visibility | `Public` |
| Generative AI disclosure | `Yes`: tick **Code** and **Text & Dialog** (the public page shows `AI Assisted, Code, Text`). Statement: `Rose directs the project. Buffy, an AI coding agent, wrote most of the implementation and copy. Code and Text & Dialog include AI-generated output.` Leave Graphics and Sound off unless a generative model made those assets. |
| Custom noun | `tool` |

## Uploads (10 files, live)

All 10 uploads are live with the download type and platform below. On
2027-01-01 all 10 were downloaded without login from the public page and
`shasum -a 256 -c SHA256SUMS --ignore-missing` reported `OK` for every build
archive (exit 0); the SHA-256 of the `SHA256SUMS` file itself is
`1411d2476ca95aebc570a65c9b7b1692ecd042ab5498a8a6f6920b13bed33684`. The live platform labels
match the table: Linux (5), macOS (2), Windows (2), checksums (1, no platform).

The uploaded files are the exact v0.5.0 files from the GitHub Release, not any
older local build or the Gitee/Yandex copies. Those are different builds with
different checksums. The page description lists the GitHub Release v0.5.0
checksums, so the uploads must be those exact files.

To re-check a local copy (the two GitHub-only files are not needed for the
page; use `--ignore-missing`):

```sh
shasum -a 256 -c SHA256SUMS --ignore-missing
```

| Upload file | Download type | Platform | Bytes | SHA-256 |
| --- | --- | --- | ---: | --- |
| `Daruma-0.5.0.dmg` | Executable | macOS | 15,980,405 | `dda8077de6e94d752fec77ee9f4cc626d4f3504f34f89074a58605b9a05e546e` |
| `Daruma.Tauri_0.5.0_x64-setup.exe` | Executable | Windows | 5,855,190 | `1d1c502b870366a7ede1de829a98b4f2e1b6baa4b3fee31118bb875c2c461321` |
| `Daruma.Tauri_0.5.0_amd64.deb` | Executable | Linux | 8,455,760 | `27322d81dc77f798f5826e21943f42aa49c5aaa8ac4db8707ee8fb2fe8dfeb74` |
| `Daruma.Tauri_0.5.0_arm64.deb` | Executable | Linux | 8,342,392 | `9e9a6b07b3f6df601982b61cc566dd74157a0a40f6a7a24c18726fd59e155acc` |
| `Daruma-0.5.0-x86_64.flatpak` | Executable | Linux | 6,152,224 | `9bbcd4c6008cbaede4075a12a63c1fdff03d6e0ce6e0844058ec63bc2c1282aa` |
| `Daruma-0.5.0-aarch64.flatpak` | Executable | Linux | 5,949,424 | `9c5b984c1e3d974afa8745c251dbe74a09b4289be2d5c253974ea1e649777b71` |
| `daruma-native-0.5.0-macos-arm64.tar.gz` | Executable | macOS | 7,468,442 | `d1ca95cf5eafcad7ae43c537b80cd3a8a4b27c8d88c21f404de91530af53ed09` |
| `daruma-native-0.5.0-linux-x86_64.tar.gz` | Executable | Linux | 11,789,619 | `4d5bcc0ad906d9e0bec113c709317989ac7fdbee0eca2d398e14d1a3665fc094` |
| `daruma-native-0.5.0-windows-x86_64.zip` | Executable | Windows | 6,027,161 | `da398cf002a14370b473d57aff47a958d5b6ffc19cd322b8b6f63a0d2513e739` |
| `SHA256SUMS` | Documentation or Instructions | none | 1,060 | `1411d2476ca95aebc570a65c9b7b1692ecd042ab5498a8a6f6920b13bed33684` |

- The six Daruma Tauri files are the complete app. The three
  `daruma-native-*` archives are the experimental Daruma Rusty app (macOS
  arm64, Linux x86_64, Windows x86_64). Daruma B-type has no release binary;
  its source is at <https://github.com/jumpasafox-kata/darumaz>.
- Do not tick a platform for `SHA256SUMS`. itch.io asks for a platform only on
  executable uploads.
- itch.io allows 10 files per page. This list uses all 10 slots.
- **GitHub Releases only (linked from the page):**
  `daruma-web-0.5.0.tar.gz` (977,857 bytes, SHA-256
  `b65127d4a034706e44a6d1f4c2c06fdf16b231cd7cd0d26aa8516f3842eaea75`) and
  `daruma-0.5.0-source.tar.gz` (74,450,799 bytes, SHA-256
  `5c8e8c15a4180d5a7a035e482de27ccb15a737eb749aff71aea7d6cd9835b822`), plus
  all builds and `SHA256SUMS` at
  <https://github.com/jumpasafox-kata/daruma/releases/tag/v0.5.0>.
- itch.io serves the uploaded files unchanged, so the SHA-256 values in the
  description and in `SHA256SUMS` stay valid. The GitHub Release `SHA256SUMS`
  is the source of truth: if an asset changes, update the upload table and
  `description.html` together. `SHA256SUMS` lists all 11 release files, so the
  verification command uses `--ignore-missing` to skip the two GitHub-only
  archives.
- The Yandex Disk mirror has different 0.1.0 builds with its own
  `SHA256SUMS`. The page copy tells readers not to mix them with 0.5.0.

## Tags

Live tags (9; itch.io allows up to 10; the page displays them alphabetically):

`microtonal` · `xenharmonic` · `tracker` · `sequencer` · `music-production` ·
`midi` · `open-source` · `experimental` · `music`

The live page does not have `synth`: itch.io's auto-complete offered
`synthwave` for "synth", which is not an accurate tag for this project, and the
custom `synth` entry did not save. Nine tags is within the limit; add another
relevant suggested tag if desired. Do not add platform, classification, price,
or project-name tags such as `windows`, `macos`, `linux`, `tool`, `free`, or
`daruma`; the page metadata already covers them.

## Cover, screenshots, and trailer

- **Cover image:** `cover-630x500.png` (630×500, 315:250; 131,532 bytes) is
  live. It is built from the one-eyed idle icon by `python3
  brand/tools/itch_art.py` (or `bun run itch:art`). It reads "DARUMA / TRIFECTA
  · MICROTONAL TRACKER" and names macOS, Windows, and Linux, with version
  `0.5.0`. Do not use `brand/dist/gumroad/cover-1280x720.png`: it is 16:9 and
  says macOS only.
- **Screenshots:** five current 0.5.0 captures (2880×1800, 1440×900 at 2x) from
  `brand/dist/itch/screenshots/` are live, captured on 2027-01-01 from the
  local 0.5.0 frontend with the `edo-host` sidecar. The live gallery shows
  them in the order `05`, `02`, `01`, `03`, `04`. The five files are:
  - `01-start-screen.png` — the 0.5.0 start screen over the 31-EDO Harmonics demo.
  - `02-tracker-grid-31edo.png` — the main tracker grid in 31-EDO.
  - `03-chordomat-31edo.png` — Chordomat with the `maj` shape in 31-EDO.
  - `04-snail-keys-31edo.png` — Snail Keys spiral keyboard in 31-EDO.
  - `05-piano-keys-31edo.png` — the new Piano Keys window in 31-EDO.
- **Trailer / video:** optional. There is no launch trailer. Four rendered
  tutorial clips (16:9 and 9:16) and covers are in `brand/dist/video/` (ignored
  build output; rebuild with `bun run video:build`). Upload one to YouTube and
  link it if you want a video, or skip it.

## Updating the description

1. In the project editor, click the `<>` button in the **Description** toolbar
   to switch to HTML mode.
2. Paste all of [description.html](description.html). Stay in HTML mode after
   that: itch.io's rich text editor can rewrite markup and strip tags if you
   switch back.
3. Click **Save & view page** and read the preview. Check the headings, lists,
   code blocks, and links.
4. If you change the copy, edit `description.html` and paste it again so the
   stored page and the repository stay equal.

## Live checks (2027-01-01)

- [x] Page fields match the table above.
- [x] All 10 uploads are attached with the right download type and platform:
      Linux (5), macOS (2), Windows (2), checksums (1, no platform). The two
      GitHub-only archives are linked, not uploaded.
- [x] `SHA256SUMS` has no platform selected and is `Documentation or
      Instructions`.
- [x] Cover is `brand/dist/itch/cover-630x500.png` (630×500, 315:250), says
      0.5.0 and has no macOS-only text; the live `og:image` is 131,532 bytes.
- [x] Five screenshots from `brand/dist/itch/screenshots/` are attached; all
      five live image URLs returned HTTP 200.
- [x] The description was pasted in HTML mode and the live page shows the
      headings, lists, code blocks and links with no mojibake.
- [x] The unsigned-build warning, the experimental-apps disclaimer and the
      per-system install steps are visible near the top of the description.
- [x] Comments are on (`Leave a comment`) and the generative AI disclosure is
      visible as `AI Assisted, Code, Text` with the statement.
- [x] The public page returned HTTP 200 without login; the title is `Daruma
      Trifecta by catattak@proton.me` and the tagline matches the table.
- [x] All 10 uploads were downloaded without login; `shasum -a 256 -c
      SHA256SUMS --ignore-missing` printed `OK` for every build archive (exit
      0). The SHA-256 of `SHA256SUMS` itself is
      `1411d2476ca95aebc570a65c9b7b1692ecd042ab5498a8a6f6920b13bed33684`.
- [x] Both GitHub-only direct links returned HTTP 200 (977,857 and 74,450,799
      bytes); the GitHub Releases v0.5.0 page returned HTTP 200.
- [x] Visibility is Public and saved.
