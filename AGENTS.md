# Daruma

Tauri v2 desktop app — microtonal tracker sequencer with any-EDO tuning. Frontend is
TypeScript + Vite in `src/`, Rust sidecar in `native/`, config in
`src-tauri/tauri.conf.json` (`com.roseaudio.daruma`). Brand system and shipping
scripts live in `brand/`.

**Read `HANDOFF.md` before touching `brand/`.** It carries the full state, the measured
colours, the distribution decision still to be made, and the conventions that bit us.

## Hard rules

- **Mascot rule.** The first eye is `cx="624"` with `r=112` — the doll's *own left*
  eye, the one on your **right** as it faces you.
  - **idle / playing** — that one eye painted; the other socket stays visible and
    empty. This is the mascot in the window and the **app icon** (`Daruma.icns`,
    `src-tauri/icons/*`).
  - **achieved** — both painted, the second (`cx="400"`) only on a **successful
    write** — never on dialog open, never on failure — until the export sheet closes.
  - **closed** — both sockets blank at `cx="400"` and `cx="624"`, tick dark: how a
    daruma is bought. Kept as art; nothing ships it as the face of the app.
  The single-eye and achieved states were swapped once and corrected; do not flip the
  first eye back to `cx="400"`. The empty socket is part of the face in every state:
  it is a recess in the shell, not a second pale eye, and it stays when the first eye
  is painted.
- All states share `r=112` at the same centres, so painting an eye is purely additive:
  a painted eye must not shift or resize, and an empty socket must sit exactly where
  its painted twin would.
- **No plate anywhere.** The icon used to sit on a white rounded tile; it is now the
  doll alone on transparency, like the marks (`src/assets/*.svg`,
  `public/daruma-*.png`), copied by `bun run app:icons`. Never put a background or
  rounded tile behind the doll.
- **The Dock follows the sheet.** A write that lands paints the second eye in the
  Dock as well as on the sheet: `paintAchieved()` calls the `dock_face` command, which
  sets `daruma-icon-achieved-1024.png` on NSApp until the sheet closes and
  `resetMark()` puts the one-eyed face back. The art is `include_bytes!`-baked from
  `brand/png/daruma-icon-{idle,achieved}-1024.png`, so the Dock cannot disagree with
  Finder, and `src-tauri`'s `dock_tests` fails if either file stops being the 1024 px
  icon art. Tauri 2 has no app-icon setter of its own — the command makes the same
  AppKit call Tauri makes for the development icon, on the main thread.
- **The icons are laid out on the macOS grid, enlarged for the Dock.** With no plate,
  each mascot fills the shape box himself. All three bundle icons (Daruma, Daruma B-type,
  Daruma Rusty) use `ICON_BOX = (20, 20, 1004, 1004)` — a 984 px box with 20 px of
  canvas margin — because the older 824-of-1024 box looked small beside full-bleed
  Dock tiles. `icon_art()` maps each theme's silhouette (`ART_BOX` for Daruma and
  Daruma B-type, `RUSTY_ART_BOX` for the crab) into that box, applies `ICON_RAISE = 6.0`,
  and drops the loose ground shadow (`shadow=False`) only for bundle icons. Change
  the artwork's geometry and the theme's art box has to follow — the layout is
  measured from the artwork, not eyeballed. The marks are **not** on this grid and
  must not be: they are drawn at their own size in the window and the sheets.
- `brand/tools/build.py` is the only source of truth for the artwork. Edit the Python,
  never the generated SVGs or PNGs.
- `inspiration/` is Iconfactory freeware (Amora etc.), reference only. **Never ship
  those images.**
- `build.py main()` deletes every PNG in `brand/png/` before writing. Distribution art
  belongs in `brand/dist/png/`.

## Rebuild order

```
python3 brand/tools/build.py        # must run first: 40 PNGs, icns, preview page
python3 brand/tools/distribution.py # doc icons, DMG backdrop, volume icon, Info.plist
python3 brand/tools/second_eye.py
python3 brand/tools/compare.py
LAYOUT=0 ./brand/dist/make-dmg.sh brand/dist/demo/Daruma.app 0.1.0
bun run app:icons                   # bundle icon (one-eyed) + marks into src/assets and public/
```

## Colour targets (measured — don't re-derive)

Daruma mid-shell `220·217·211` (R−B **+9**) against Amora's Trash Full `227·228·230`
(R−B −3). Deliberately warm-neutral: not cream, not dead neutral. Shadows stay neutral,
never brown. `compare.py` reprints these numbers.

## Known gaps

- Icons are wired: `bun run app:icons` copies the brand art into `src-tauri/icons/`
  and `app:build` runs it first. Run it yourself after regenerating the artwork;
  those files are copies, never originals.
- `.drmi` (primary) and `.drma` (legacy alias) share `com.daruma.project`;
  `.drbi` (`com.daruma.bank`) is declared in
  `bundle.fileAssociations` **and** spelled out in `src-tauri/Info.plist`. On macOS the
  plist wins — Tauri replaces its generated `CFBundleDocumentTypes` /
  `UTExportedTypeDeclarations` with the file's keys, and that is the only place
  `CFBundleTypeIconFile` / `UTTypeIconFile` can live. `bundle.resources` copies
  `brand/dist/Daruma{Project,Bank}.icns` to `Contents/Resources/`. Keep both files in
  step; the plist is what Finder reads.
- Entitlements exist (`src-tauri/Daruma.entitlements`, audio input) and are wired via
  `bundle.macOS.entitlements`, with `NSMicrophoneUsageDescription` in
  `src-tauri/Info.plist`. They are only applied to a real signature; an unsigned build
  stays linker-signed.
- Two DMG paths exist — Tauri's `targets: ["app","dmg"]` and `brand/dist/make-dmg.sh`.
  They are reconciled: Tauri's ships (backdrop and icon positions in
  `bundle.macOS.dmg`, UTIs in `fileAssociations`); `make-dmg.sh` is the fallback with
  the dedicated volume icon and the `SIGN=1` notarization path.
- The DMG backdrop is `brand/dist/png/dmg-background.tiff`, a multi-representation
  TIFF (660×420 @72 dpi + 1320×840 @144 dpi) that `distribution.py` builds with
  `tiffutil -cathidpicheck`. Finder never scales a background, so this single file is
  what keeps the window sharp on Retina without changing its point size.
- Signing/notarization in `make-dmg.sh` (`SIGN=1`) is implemented but has never been
  executed; no certificate has been used.
- **Git.** The history starts at the initial import and now includes the Windows
  port checkpoint; `HANDOFF.md` carries the current state.

## Gotchas

- `qlmanage` honours SVG filters but flattens alpha; `sips` keeps alpha but drops
  filters. `build.py` renders twice and solves alpha from both passes. Check corner
  alpha if you touch rendering.
- The HTML sheets inline their images as base64 so each preview is a single file.
- `preview_screenshot` fails if the target PNG already exists — delete it first.
- A failed `--bundles dmg` run leaves the interstitial image mounted
  (`/Volumes/dmg.XXXXXX`); the next build then dies with `couldn't unmount "disk4"
  - Resource busy`. Detach that volume and rebuild.
- A key in `src-tauri/Info.plist` **replaces** Tauri's generated value for that key;
  arrays are not concatenated. That is why the document types can carry icons without
  duplicating themselves, and why the plist copy must be complete (extensions, content
  types, role, rank), not a fragment.
