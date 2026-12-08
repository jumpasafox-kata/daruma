# Handoff — Daruma brand + distribution

State of the visual identity and shipping layer, for whoever picks this up next.
Everything below is on disk in this folder. Nothing is committed: **this project has
no git repository** (`git status` exits 128), so there is no history to consult and
no diff to review. Read the files.

## What this project is

Tauri v2 desktop app, `productName: Daruma`, identifier `com.roseaudio.daruma`
(`src-tauri/tauri.conf.json`). Frontend is TypeScript + Vite in `src/`, served on
127.0.0.1:5177 in dev. A Rust sidecar `native/` (binary `edo-host`) is bundled as
`src-tauri/binaries/edo-host-<target>`. Vite dev server, `bun run dev`.
Description: *microtonal tracker sequencer with any-EDO tuning*.

The brand work in `brand/` is independent of the app source and does not import it.

## The mascot rule (this was wrong once — don't flip it back)

Daruma Bot is a daruma. The tradition: one eye when the goal is set, the second when
it is achieved.

**The first eye is the doll's own left eye — the one on your RIGHT as it faces you.**
"Left eye first" refers to the doll's left, not the viewer's. Shorinzan Darumaji
(Takasaki, where the custom started) says to paint the eye on your right while making
the wish; daruma.jp and nippon.com say the same. A minority of regions and makers do
the reverse and there is no absolute canon, but the dominant convention is the doll's
left.

In art terms: `cx="624"` is the goal eye, `cx="400"` is the achievement eye, in a
1024×1024 viewbox. An earlier revision had this swapped (single eye at 420, the doll's
right) and was corrected.

Second eye behaviour: painted **only on a successful write**, never on dialog open and
never on failure, and it stays painted until the export sheet closes. `brand/daruma-second-eye.html`
documents this; `brand/tools/second_eye.py` generates that page.

### One eye until the second is painted

The sockets are always there; the state carries the paint.

| state | `cx=400` | `cx=624` | where it is used |
|---|---|---|---|
| `idle` | empty socket | painted | the window's mascot while stopped, and the **app icon** — `Daruma.icns`, `src-tauri/icons/*` |
| `playing` | empty socket | painted, wider glow, full tick | the mascot while the transport runs |
| `achieved` | painted | painted | export and save dialogs, on a successful write |
| `closed` | blank socket | blank socket, tick dark | art only: how a daruma is bought |

`eye(cx, cy, r, state, painted=True)` draws the bezel and lens either way and puts
either the enamelled dome or the empty socket inside it. The one-eyed states keep the
empty socket visible: a daruma with one eye painted still has two eye sockets, and the
recess is part of the face. Only the paint changes between states.

There is **no plate behind the doll anywhere** — the icon used to sit on a white
rounded tile and now sits on transparency, like the marks.

### The icon is laid out on the macOS grid

Without a plate the doll is the whole icon, so he has to fill the shape box the
system's drawings fill: 824 of the 1024 canvas, centred, 100 px of margin for a
shadow. `ART_BOX` (220, 144, 804, 888 — egg plus antenna, *not* the contact shadow)
and `ICON_BOX` (100, 100, 924, 924) give `icon_art()` its scale, and `ICON_RAISE`
lifts the result 14 px so the shadow under the feet still fits. Measured on
the 1024 icon: silhouette 80.8% of the canvas tall (the grid box exactly), width
63.5%, shadow ending 16 px above the bottom edge. Laid out at its natural size the
doll was 744 px — 73% — which is why he read small in the Dock.

The marks are deliberately **not** on the grid: the window's mascot and the export
sheets draw the doll at his own size.

## Source of truth

`brand/tools/build.py` is the single generator. The SVGs and PNGs are output — edit
the Python, not the SVG.

- `EGG`, `DEFS` — shell, gradients, filters (form light, inner occlusion, brushed
  bezel, lens caustics, contact shadow)
- `eye(cx, cy, r, state, painted=True)` — bezel and glass, then the enamel dome or the
  empty socket
- `bot(state)` — body. States: `closed`, `idle`, `playing`, `achieved`
- `icon_svg`, `mark_svg`, `MONO` — app icon (the mark, sized for a bundle), mark, menu bar
- 40 PNGs at 16–1024 (marks at 512 and 128, the 128 being the one the app
  copies into `public/`), `Daruma.icns`, `brand/daruma-preview.html`

Geometry invariants, verified by measuring red lens centres in the exported PNGs
(idle `311`, achieved `199 + 311` at 512 px):

- every state shares `r=112` at the same two centres, so an eye is pixel identical
  whether painted or blank — purely additive, no shift, no resize, and an empty socket
  sits exactly where its painted twin would
- the two lenses meet exactly at the centre seam
- the red playhead tick sits at the **left** end of the grille, mirrored against the
  eye so the mark does not read right-heavy

`build.py main()` deletes every `.png` in `brand/png/` before writing. Distribution
art therefore lives in `brand/dist/png/` — keep it there.

## Colour (already measured; don't re-derive)

Reference is Amora by David Lanham / Iconfactory, `inspiration/icons-png/amra/`
(freeware, **reference only, do not ship these assets**). Trash Full is the depth
reference. Amora's shell measures neutral (R−B ≈ −3).

Daruma is set deliberately **warm-neutral**, not cream and not dead neutral:

| | RGB | R−B |
|---|---|---|
| Daruma mid-shell | 220 · 217 · 211 | +9 |
| Trash Full (Amora) | 227 · 228 · 230 | −3 |
| Daruma lit shoulder (150–250, 200–330 at 512) | 249 · 248 · 244 | +5 |

`compare.py` prints the mid-shell row every run — use those numbers, they are
reproducible. Since the empty socket was added to the art the same row reads
`219 · 216 · 210` (R−B +9): the sample now catches the upper-left socket's shadowed
rim, not a change to the shell. Highlights stay warm rather than running to neutral white. Shadows are
neutral, not brown — a brown shadow is what made the shell read as dirty plastic. `brand/tools/compare.py` regenerates
`brand/daruma-vs-amora.html`, a 128/64/32/16 px comparison beside Amora icons with the
measured swatches.

## Rebuild order

```
python3 brand/tools/build.py          # ~20 s: 36 PNGs, icns, preview page
python3 brand/tools/distribution.py   # doc icons, DMG backdrop, volume icns, Info.plist
python3 brand/tools/second_eye.py     # rule page
python3 brand/tools/compare.py        # Amora comparison
LAYOUT=0 ./brand/dist/make-dmg.sh brand/dist/demo/Daruma.app 0.1.0
```

`build.py` must run before `distribution.py` (the volume icon and page embed its PNGs).

## Distribution — two paths, not yet reconciled

**1. Tauri's own bundler.** `bundle.active: true`, `targets: ["app", "dmg"]`. This is
what `bun run app:build` produces, and it is the real shipping path once the app is
wired.

**2. `brand/dist/make-dmg.sh`.** A standalone, brand-controlled image built around any
`.app`: custom 660×420 backdrop (rendered at @2x because Quick Look letterboxes a
660×420 sheet inside a square window and squashes it), volume icon, `Applications`
symlink, custom `Info.plist` carrying the UTIs. Produces `brand/dist/Daruma-0.1.0.dmg`
(4.4 MB, UDZO, built and mounted — contents verified).

These overlap. Decide which one ships; if it's Tauri's, the plist and backdrop need to
move into Tauri config rather than living in `brand/dist/`.

### Decision: Tauri's bundler ships

Settled once the app was wired. `bun run app:build` (brand icons, then `tauri build`)
is the shipping path; everything the standalone image existed to supply now lives in
Tauri config — the UTIs in `bundle.fileAssociations`, the usage string in
`src-tauri/Info.plist`, the backdrop and icon positions in `bundle.macOS.dmg`.
`make-dmg.sh` stays in the tree as the brand-controlled fallback and as the only path
carrying a dedicated volume icon and the full `SIGN=1` notarization round trip, but it
is no longer the route that ships.

Measured with the real app, 0.1.0, arm64, unsigned:

| | Tauri DMG | `brand/dist` image |
|---|---|---|
| size | 6.10 MB | 4.4 MB (placeholder app) |
| contents | real 9.1 MB bundle + `edo-host` sidecar | stub app |
| backdrop | `.background/dmg-background.tiff`, 660×420 @72 dpi + 1320×840 @144 dpi | 660×420 + @2x png pair |
| window | 660×420; app at 165·190, Applications at 495·190 | same numbers |
| volume icon | derived from the app icon (`.VolumeIcon.icns`) | dedicated `DarumaVolume.icns` |
| `.drmi`/`.drma`/`.drbi` | the app's own `Info.plist`, doc icons via `bundle.resources` | the image's `Info.plist`, icons from `brand/dist` |

**Retina backdrop.** Finder draws a DMG background at its natural *point* size and
never scales it, so a lone 660×420 sheet is soft on Retina and a lone 1320×840 one is
drawn twice too big. The answer is one multi-representation TIFF:
`distribution.py` runs `tiffutil -cathidpicheck dmg-background.png
dmg-background@2x.png -out dmg-background.tiff` (72 dpi for 1x, 144 dpi for 2x) and
`bundle.macOS.dmg.background` points at that file. Verified in the mounted image:
`.background/dmg-background.tiff` with ``Image Width: 660 · 420, Resolution: 72`` and
``1320 · 840, Resolution: 144``, `.DS_Store` aliasing it as the window background, and
`NSImage` reading it back as **660×420 points with 2 representations** — which is what
makes Finder pick the 1320 px rendition on a Retina screen.

The image's plist is now redundant for registration: the app registers its own types
wherever it is copied.

### Signing and notarization (implemented, never run)

`make-dmg.sh` has a full Developer ID path behind `SIGN=1`. Default is an unsigned
local build — no certificate, no network.

```
xcrun notarytool store-credentials daruma-notary \
  --apple-id you@example.com --team-id TEAMID --password <app-specific-password>

SIGN=1 SIGN_IDENTITY="Developer ID Application: Name (TEAMID)" \
  NOTARY_PROFILE="daruma-notary" \
  LAYOUT=1 ./brand/dist/make-dmg.sh /path/to/Daruma.app 1.0.0
```

Order: sign nested code (frameworks, dylibs, XPC, nested `.app`) then the bundle with
`--options runtime --timestamp`; build; sign the `.dmg`; `notarytool submit --wait`;
`stapler staple` + `validate`; `spctl --assess`. A non-`Accepted` status dumps the
notary log and exits non-zero. Preflight refuses before staging if the identity is not
in the keychain or no notary credentials are set.

Verified without a certificate: `bash -n`, unsigned build still works, both refusal
messages, the JSON status handler, nested-code enumeration with spaces in the path.
**Not verified: an actual signature, notarization round trip or staple.** The image
that exists was built from a placeholder app, so notarizing it would notarize a stub.

## Wiring still to do in the app

- [x] **Icons are wired.** `bun run app:icons` (`brand/tools/sync-icons.sh`) copies
      `daruma-icon-idle-32/128/256` and `brand/Daruma.icns` into `src-tauri/icons/`
      (32x32, 128x128, 128x128@2x, icon.icns), and `app:build` runs it before
      `tauri build`. The copies stay destinations only — build.py remains the source.
      Verified: the built bundle's `Contents/Resources/icon.icns` hash equals
      `brand/Daruma.icns` (`48f05dcf…`).
- [x] **File types are registered.** `bundle.fileAssociations` in
      `src-tauri/tauri.conf.json` declares `.drmi` and `.drma` (legacy) (`com.daruma.project`) and `.drbi`
      (`com.daruma.bank`), role Editor, rank Owner, mime types, conforming to
      `public.data` + `public.content`. Verified in the built `Info.plist`:
      `CFBundleDocumentTypes` for both extensions and `UTExportedTypeDeclarations`
      with `UTTypeTagSpecification` (extension + mime type). `brand/dist/Info.plist`
      is no longer needed for registration; keep it only for the make-dmg.sh path.
      **Doc icons attached.** `fileAssociations` has no icon field, so the two type
      declarations are also spelled out in `src-tauri/Info.plist`, where
      `CFBundleTypeIconFile` / `UTTypeIconFile` exist. A key in that file replaces
      Tauri's generated value (arrays are not concatenated), so there are still two
      entries, not four — and the plist entry is the one Finder reads. The artwork is
      copied by `bundle.resources` from `brand/dist/Daruma{Project,Bank}.icns` into
      `Contents/Resources/`. Verified in the built bundle: 2 doc types both carrying
      `CFBundleTypeIconFile`, 2 UTIs both carrying `UTTypeIconFile`, and both 1024 px
      `.icns` files present in `Contents/Resources`.
- [x] **Entitlements and the usage string exist.** `src-tauri/Daruma.entitlements`
      (`com.apple.security.device.audio-input`) is wired through
      `bundle.macOS.entitlements`; `src-tauri/Info.plist` is merged by Tauri and adds
      `NSMicrophoneUsageDescription`. Verified applied **only with an identity**: with
      no certificate the bundle stays linker-signed/adhoc and
      `codesign -d --entitlements :-` prints nothing, so the entitlement reaches a real
      signature the day one is configured.
- [ ] **No code signing identity configured in Tauri.** Tauri has its own
      `iOS`/`macOS` signing settings that would bypass `make-dmg.sh` entirely.
      `bundle.macOS.entitlements` is already in place for the day one exists.

## Known rough edges in the art

- Doc icons at 16 px are faint, though legible.
- The bank file icon's red tick still reads slightly like a progress bar.
- `brand/distribution.png`, `brand/vs-amora.png`, `brand/second-eye.png` are saved
  screenshots of the three HTML sheets; regenerate them if the art changes.

## Conventions that bit us

- `qlmanage` honours SVG filters but flattens alpha; `sips` keeps alpha but drops
  filters. `render()` in `build.py` renders twice (white and black) and solves alpha
  from the two. Every export had fully opaque corners until this was fixed — check
  corner alpha if you touch rendering (all 36 PNGs currently measure 0 at the corners).
- `register_preview` serves one file, so the HTML sheets inline their images as base64.
  They are 170–700 KB as a result.
- `preview_screenshot` refuses to overwrite an existing PNG — delete first.
- `tauri build --bundles dmg` **deletes** `target/release/bundle/macos/Daruma.app`
  when it finishes ("Cleaning …"). Copy the app out of the mounted DMG, or build
  `--bundles app` for the copy you keep in `/Applications`.
- Patch scripts using a heredoc with nested triple quotes broke silently once
  (`SyntaxError`, nothing applied). Use the file edit tools for `build.py` and
  `distribution.py`.

### The Dock face follows the app

The Dock shows the one-eyed face while a goal is open and both eyes once a write
has landed, then back to one eye when the sheet closes. `paintDock()` in
`src/main.ts` calls the `dock_face` command from `paintAchieved()` and from
`resetMark()`; the Rust side paints `DOCK_ACHIEVED`/`DOCK_IDLE` — the 1024 px
`brand/png/daruma-icon-{achieved,idle}-1024.png`, `include_bytes!`-baked — onto
NSApp with `setApplicationIconImage`, on the main thread. Tauri 2.13 has no
`AppHandle::set_icon`; a window's `set_icon` is a window icon and on macOS does not
touch the Dock, which is why the AppKit call is made directly. The bundle icon is
the one-eyed face, so a launch always starts there.
