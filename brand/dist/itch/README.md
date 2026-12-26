# itch.io page copy — Daruma 0.1.0

This page copy is for the earlier 0.1.0 release. The current 0.2.0 release is on
GitHub Releases; do not label these files 0.2.0.

Copy and upload checklist for a free **Downloadable / Tools** page on itch.io.
The long description is in [description.html](description.html). It is ready to
paste into the page editor's HTML mode (`<>` button).

Status: copy and cover only. No itch.io account, page, or upload exists yet. Keep
the page as a draft until the uploads and checks below are done.

## Page fields

| Field | Value |
| --- | --- |
| Title | `Daruma` |
| Project URL | `daruma` (the page address will be `https://<account>.itch.io/daruma`) |
| Short description or tagline | `Free, open-source microtonal tracker sequencer with any-EDO tuning. macOS, Windows and Linux.` |
| Classification | `Tools` |
| Kind of project | `Downloadable` |
| Release status | `Released` |
| Pricing | `No payments` (all files are free; no payment box) |
| Genre | `No genre` |
| Tags | Up to 10. See [Tags](#tags) below. |
| Community | `Comments` (so users can report install problems on the page) |
| Visibility | Start with `Draft` or `Restricted`. Switch to `Public` only after the final checks. |
| Generative AI disclosure | `Yes`: tick **Code** and **Text & Dialog**. Rose directs the project; Buffy, an AI coding agent, wrote most of the implementation and copy. Leave Graphics and Sound off unless a generative model made those assets. |
| Custom noun | `tool` (if the Metadata tab shows this field) |

## Uploads (8 files)

Upload the **v0.1.0 files from the GitHub Release**, not the older local
`brand/dist/Daruma-0.1.0.dmg` (14,134,826 bytes, SHA-256 `9c7608a0...`) or the
Gitee/Yandex copies. Those are different builds with different checksums. The
page description lists the GitHub Release checksums, so the uploads must be
those exact files.

Download the eight assets from
<https://github.com/jumpasafox-kata/daruma/releases/tag/v0.1.0> into a scratch
folder, then check them before uploading:

```sh
shasum -a 256 -c SHA256SUMS
```

| Upload file | Download type | Platform | Bytes | SHA-256 |
| --- | --- | --- | ---: | --- |
| `Daruma_0.1.0_x64-setup.exe` | Executable | Windows | 5,142,729 | `3d87b89fa6a9f6fd44c7f93ffc343afa14bacaba942f8663262e28b8acaa0874` |
| `Daruma-0.1.0.dmg` | Executable | macOS | 14,402,373 | `bd1684bf260197bc330bacf1209fb814e9833371d5d30425a8ab58b89fb9b234` |
| `Daruma_0.1.0_amd64.deb` | Executable | Linux | 6,633,868 | `2984ad0dff0eb64710289e7073ba637d3ea55e2f848756d88216016aebce8a78` |
| `Daruma_0.1.0_arm64.deb` | Executable | Linux | 6,518,724 | `16a4037b78540a471fd02ad98dae064a33bd24454acc273038dcac2507b3ec9e` |
| `Daruma-0.1.0-x86_64.flatpak` | Executable | Linux | 4,826,912 | `fad596f4fb83abcff53f17a829fed0d3cc5419dc5bf8273214cc67e25c5bba13` |
| `Daruma-0.1.0-aarch64.flatpak` | Executable | Linux | 4,557,000 | `fadbd37ab6a25ab6f83b38445042aa8bac917925775b69f1afdf2cf6906f14b4` |
| `daruma-0.1.0-source.tar.gz` | Source code | none | 22,395,527 | `91ef31b40631d3f9067f08dbcf29725a040f76236a20be7b1b7db62dd6e4329f` |
| `SHA256SUMS` | Documentation or Instructions | none | 636 | (checksum list) |

- Do not tick a platform for `daruma-0.1.0-source.tar.gz` or `SHA256SUMS`.
  itch.io asks for a platform only on executable uploads.
- itch.io allows 10 files per page. This list uses 8.
- itch.io serves the uploaded files unchanged, so the SHA-256 values in the
  description and in `SHA256SUMS` stay valid. The GitHub Release `SHA256SUMS`
  is the source of truth: if an asset changes, update the upload table and
  `description.html` together.
- The Yandex Disk mirror has different builds with its own `SHA256SUMS`. The
  page copy tells readers that its checksum list covers the files on the itch.io
  page and the GitHub Release only.

## Tags

Pick up to 10. Suggested set:

`microtonal` · `xenharmonic` · `tracker` · `sequencer` · `music-production` ·
`synth` · `midi` · `open-source` · `experimental` · `music`

itch.io prefers tags from its suggested list. Do not add platform, classification,
price, or project-name tags such as `windows`, `macos`, `linux`, `tool`, `free`,
or `daruma`; the page metadata already covers them. Use the closest suggested tag
if one of these does not appear.

## Cover, screenshots, and trailer

- **Cover image:** `cover-630x500.png` (630×500, 315:250), built from the
  one-eyed idle icon by `python3 brand/tools/itch_art.py` (or `bun run itch:art`).
  It names macOS, Windows, and Linux. Do not use
  `brand/dist/gumroad/cover-1280x720.png`: it is 16:9 and says macOS only. The
  1:1 `brand/dist/gumroad/thumbnail-1024.png` has no platform text, but it still
  needs a 315:250 crop.
- **Screenshots:** itch.io recommends 3–5. These are real 0.1.0 captures
  (2880×1800) in `brand/tools/video/stills/`. That folder is not tracked in git
  yet, so copy or commit it before using this checklist from a clone:
  1. `techno-grid.png` — Techno 01 guide, pattern grid, and instrument panel.
  2. `wheel-maj.png` — Chord wheel in 31-EDO.
  3. `spiral-octave.png` — Spiral keyboard in 31-EDO.
  4. `chord-roll.png` — Roll view after writing a chord from the wheel.
  5. `grid-idle.png` — main window with the tuning panel and pattern grid.
- **Trailer / video:** optional. There is no launch trailer. Four rendered
  tutorial clips (16:9 and 9:16) and covers are in `brand/dist/video/` (ignored
  build output; rebuild with `bun run video:build`). Upload one to YouTube and
  link it if you want a video, or skip it.

## Paste the description

1. In **Create new project**, click the `<>` button in the **Description**
   toolbar to switch to HTML mode.
2. Paste all of [description.html](description.html). Stay in HTML mode after
   that: itch.io's rich text editor can rewrite markup and strip tags if you
   switch back.
3. Click **Save & view page** and read the preview. Check the headings, lists,
   code blocks, and links.
4. If you change the copy, edit `description.html` and paste it again so the
   stored page and the repository stay equal.

## Before you make the page public

- [ ] Page fields match the table above.
- [ ] All 8 uploads are attached with the right download type and platform:
      Windows (1), macOS (1), Linux (4), source code (1), documentation or
      instructions (1).
- [ ] `daruma-0.1.0-source.tar.gz` and `SHA256SUMS` have no platform selected.
- [ ] Cover is `brand/dist/itch/cover-630x500.png` (630×500, 315:250) and has
      no macOS-only text.
- [ ] 3–5 screenshots are attached.
- [ ] The description was pasted in HTML mode and the preview looks right.
- [ ] The unsigned-build warning and the per-system install steps are visible
      near the top of the description.
- [ ] Comments are on, so users can report install problems.
- [ ] Generative AI disclosure is set to Yes with Code and Text & Dialog.
- [ ] Save the page as a draft, open it in a private window, download every
      file, and run `shasum -a 256 -c SHA256SUMS`. Every line must end with `OK`.
- [ ] Then set Visibility to Public and save.
