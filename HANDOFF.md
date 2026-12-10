# Handoff — Daruma brand + distribution

State of the visual identity and shipping layer, for whoever picks this up next.
Everything below is on disk in this folder. The log records how it arrived; the
working tree is the current state.

## What this project is

Tauri v2 desktop app, `productName: Daruma`, identifier `com.roseaudio.daruma`
(`src-tauri/tauri.conf.json`). Frontend is TypeScript + Vite in `src/`, served on
127.0.0.1:5177 in dev. A Rust sidecar `native/` (binary `edo-host`) is named
`src-tauri/binaries/edo-host-<target-triple><.exe>` by `scripts/sidecar.mjs` and
bundled next to the app. Vite dev server, `bun run dev`.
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

## Distribution — signed and unsigned paths

**Signed builds.** `bundle.active: true`, `targets: ["app", "dmg"]`. `bun run app:build`
produces the Tauri DMG. This is the path to use if a Developer ID is ever configured;
the standalone builder's `SIGN=1` round trip also remains available.

**Unsigned builds (current release path).** `bun run app:dmg:unsigned:universal`
builds the universal (Intel + Apple silicon) `.app`; `bun run app:dmg:unsigned`
builds the native arm64 `.app`. Both call `scripts/make-unsigned-dmg.sh`, which
builds only the `.app`, then `brand/dist/make-dmg.sh` re-signs the staged app ad
hoc, stamps it, and wraps it with `Remove Quarantine.app` and
`Read Me (Unsigned).txt`. The helper checks the bundle ID and the build stamp, so
it refuses an older installed Daruma. Tauri leaves the app linker-signed; without
the staged re-sign, strict `codesign` verification fails. The image also gets a
`.sha256` sidecar.

**Universal build.** `bun run app:dmg:unsigned:universal` does the whole path. The
Homebrew `cargo`/`rustc` have no `x86_64` standard library, so the script puts
`$HOME/.cargo/bin` first; without that, `tauri build --target
universal-apple-darwin` fails with "can't find crate for `core`". Check both slices
with `lipo -archs` on `Contents/MacOS/daruma` and `edo-host`.

**Latest unsigned release.** `brand/dist/Daruma-0.1.0.dmg` (13 MB, sha256
`9c7608a0d82968150024759bb2206002263da6fdfe253acbf236dfe3e55d5705`), build stamp
`20261209192703-28819`, installed locally at `/Applications/Daruma.app`. The app
and the `edo-host` sidecar are universal (`x86_64` + `arm64`); the Intel slice ran
under Rosetta and started the host. It is ad-hoc signed, not notarized: `spctl`
rejects it, and this Mac opens it only because the installed copy has no quarantine
flag. Its frontend is the build that contains the Techno 01 tutorial.

The helper is ad-hoc signed and quarantined itself, so it needs one right-click
Open. It removes only `com.apple.quarantine`; it does not prove the app is safe.

**Platform scope.** Windows has both halves now: the sidecar builds and hosts CLAP
(editor windows included), and the Tauri shell launches it, keeps it alive, quits
it and packages the app. The Windows installer is unsigned. Linux has the platform
loader and paths but no output device or window host yet.

`native/platform/` (crate `daruma-platform`) holds the shared platform layer, and
builds for macOS, Linux and Windows:

- `dylib::Dso` — `dlopen` on Unix, `LoadLibraryExW(LOAD_WITH_ALTERED_SEARCH_PATH)`
  on Windows. The Unix flags are per-OS: macOS `RTLD_LOCAL` is `0x4`, and on glibc
  that value means `RTLD_NOLOAD`, so one shared constant would make every Linux load
  fail. `clap.rs` and `vst3.rs` both load through this type.
- `clap_paths` — the `clap/entry.h` directories per platform (`%COMMONPROGRAMFILES%\CLAP`
  and `%LOCALAPPDATA%\Programs\Common\CLAP` on Windows, `~/.clap`, `/usr/lib/clap`,
  `/usr/local/lib/clap`, `/usr/lib64/clap` on Linux, the two `Library` roots on
  macOS), plus `CLAP_PATH` split with the platform separator. Roots are walked four
  levels deep; a `.clap` entry is a plugin, not a folder to search. The platform is
  an argument, so tests on one OS check all three rule sets. `binary_in` resolves a
  macOS bundle's `Contents/MacOS` binary or a bare file on Windows/Linux.
- `gui::API` — `cocoa`, `win32` or `x11`, the name `clap.gui` is asked for. The
  sidecar no longer hard-codes `cocoa` in `attach_editor`.
- `win32::Window` — the Windows editor window host: a real `HWND` with the plugin
  sized client area, the `run` message loop, and a red-button close the host can see
  through `is_open`. The open flag is cleared in `WM_DESTROY`, not read from
  `IsWindow` alone, because Windows reuses handle values. Untested at runtime so far:
  it is type-checked, not run.

`native/` is a cargo workspace with `platform` as a member, so `cargo test` there
runs both suites (the platform tests, then the sidecar's) with one lock file and one
target directory. `edo-host --clap-paths` prints the roots the scan reads, including
`EDO_CLAP_DIRS`; `--clap-scan` prints them to stderr before the list.

On Linux, `attach_editor` refuses with a message until a window host exists. That is
deliberate: `gui::API` is `x11`, and an x11 `clap_window` carries a display and a
window, which the one-pointer struct cannot supply. Better a clear message than a
malformed pointer handed to a plugin.

### The Windows sidecar

Three modules finish the port, and all are `cfg(windows)`:

- `native/src/wasapi.rs` — shared-mode, event-driven WASAPI output. The stream asks
  for 48 kHz stereo float and sets `AUDCLNT_STREAMFLAGS_AUTOCONVERTPCM`, so Windows
  resamples to the device and the engine keeps one rate. The buffer is 20 ms and the
  render thread is its own MTA apartment: it creates the interfaces, renders, and
  releases them when `Stream::stop` joins it. A start that times out is stopped and
  joined, not left detached with the device open.
- `native/src/shell.rs` — the window shell. On macOS it re-exports `cocoa` and
  `editor`; on Windows it runs `daruma_platform::win32::run` on the main thread with
  a posted-job queue (an event wakes the loop, so `on_main` has no polling delay),
  sets per-monitor DPI awareness, and re-exports `editor_win`.
- `native/src/editor_win.rs` — one Win32 window per editor: created at the plugin's
  size, parented with `clap.gui`'s `win32` API, closed by its red button, and
  reported through `win32::is_alive`, whose flag is cleared in `WM_DESTROY`.

Windows hosts CLAP **in process** by default. A sandboxed plugin's editor cannot be
embedded, and an editor is the point of the port; `DARUMA_SANDBOX=1` opts back into
the out-of-process host, at the cost of the plugin window (the parameter sheet still
works). macOS keeps its sandbox-by-default rule and `DARUMA_INPROC=1`.

`main.rs` is one file for both platforms now: the CoreAudio callback and the WASAPI
thread call the same `render_block`, `scan_all` adds Audio Units and VST3 only on
macOS, and `instantiate_plugin` refuses anything but CLAP elsewhere. Audio Units and
VST3 are `cfg`-gated out of the Windows build, and the `Plugin` enum has no variants
for them there, so no match can accidentally reach one. The shared scan and parameter
types moved to `native/src/info.rs`.

Build it on Windows with `cargo build --release` in `native/`; the binary is
`edo-host.exe`. `.github/workflows/windows.yml` does this on `windows-latest` for
every change under `native/` once the repo is on a GitHub remote: it checks out the
`mi-plaits-dsp` submodule, links the sidecar, runs the platform tests (one opens a
real window), compiles the sidecar's test targets, and builds the Tauri shell. From
this Mac the whole sidecar can be type-checked but not linked (there is no MSVC
linker):

```
cd native
RUSTC="$(rustup which rustc)" cargo check --target x86_64-pc-windows-msvc
```

### The Windows app shell

`src-tauri` is one shell for both desktops, with the macOS-only parts behind `cfg`:

- Sidecar lookup follows the executable suffix, so the bundled host is
  `edo-host.exe` beside `daruma.exe`, and a `tauri dev` run falls back to
  `native/target/release/edo-host.exe`.
- The host is spawned with `CREATE_NO_WINDOW` (its console would otherwise sit
  behind the window) and logs to `%LOCALAPPDATA%\Daruma\logs\host.log` instead of
  `~/Library/Logs/Daruma`.
- `Child::kill` replaces SIGTERM on quit: Windows has no signal to send, and the
  system releases the WASAPI stream when the process ends.
- A crash does not leave the host behind. The shell passes its own process id
  (`--watch-parent --parent-pid`), the host opens that process with `SYNCHRONIZE`
  and waits on the handle, and a dead app signals it just like a clean exit. The
  IPC loop checks the flag every 40 ms and unwinds through the normal shutdown,
  so the stream and the plugins are released. Type-checked only so far: the
  first Windows run should end Daruma from Task Manager with an editor open and
  confirm `edo-host.exe` exits and 127.0.0.1:8767 is free.
- The Rosetta switch (`host_arch`) is macOS-only. The command still exists on
  Windows and returns an error, so the page needs no platform test to call it.
- The menu is one function for both; `show_all` is the only item Windows cannot
  create, so it is `cfg`'d out rather than failing the whole menu.
- File associations arrive as argv on Windows; real paths are queued in the same
  `OpenQueue` that macOS fills from Apple events.
- The window keeps native decorations. The page's custom traffic lights were
  always the macOS overlay's, and stay off on Windows.

`bun scripts/sidecar.mjs` builds the host and writes the name Tauri requires:
`src-tauri/binaries/edo-host-x86_64-pc-windows-msvc.exe` on an x64 host, with the
`.exe` the bundler also expects beside the app. Tauri's build script checks that
file at shell compile time, so a missing or misnamed sidecar fails the build, not
the first launch. The same script keeps the macOS universal build.

`src-tauri/tauri.windows.conf.json` overrides the bundle targets (`nsis`) and the
icon list (adding `icon.ico`), because the shared config's `dmg` target and `.icns`
are macOS-only. `icon.ico` comes from `brand/Daruma.ico`, which `build.py` packs
from the same one-eyed 1024 px art as the `.icns`; `sync-icons.sh` copies it.

The Windows window opens **maximized** with a 1480×920 restore size and a 1100×640
minimum. The shared window is Mac-sized, and 1480×920 does not fit a 1366×768
laptop; maximizing uses the work area whatever the screen is.

Build the installer on Windows with `bun run app:build:windows` (NSIS, unsigned).
It runs the sidecar sync, then `tauri build`, which reads the `nsis` target from the
Windows config. CI runs the same command and then the shell tests, so the installer
is built on every change.

Run `bun run app:sync-sidecar` before any `cargo` command in `src-tauri`: Tauri's
build script checks that the triple-suffixed sidecar for the target exists, and
refuses to compile the shell without it. `bun run app:dev:windows` does that sync
first; plain `bun run app:dev` works once the sidecar exists.

Still missing on Windows: signing, device selection and change handling,
single-instance file opens (a second launch starts a second app), VST3, and all of
Linux beyond the loader. Audio Units stay macOS-only.

Type-check the Windows half without a Windows machine:

```
rustup target add x86_64-pc-windows-msvc
cd native/platform
RUSTC="$(rustup which rustc)" cargo check --all-targets --target x86_64-pc-windows-msvc
```

A real plugin can confirm the editor API name without opening a window:

```
cd native
CLAP_LIVE_ID="clap:$HOME/Library/Audio/Plug-Ins/CLAP/Cathode.clap|com.roseaudio.cathode" \
  cargo test --release the_live_plugin_accepts_the_editor_api_name -- --nocapture
```

`RUSTC` is not optional when Homebrew's cargo is first on `PATH`: Homebrew's rustc and
the rustup toolchain that owns the target's `std` are different builds, and cargo then
reports “can't find crate for `std`”.

Measured with the real app, 0.1.0, unsigned:

| | Tauri DMG | `brand/dist` image |
|---|---|---|
| size | 9.3 MB (arm64) | 8.2 MB (arm64); 13 MB (universal) |
| contents | real app + `edo-host` sidecar | real app + sidecar + helper + read me |
| backdrop | `.background/dmg-background.tiff`, 660×420 @72 dpi + 1320×840 @144 dpi | 660×420 + @2x png pair |
| window | 660×420; app at 165·190, Applications at 495·190 | same numbers; icon size 96; helper at 70·80, read me at 540·80 |
| volume icon | derived from the app icon (`.VolumeIcon.icns`) | dedicated `DarumaVolume.icns` |
| `.drmi`/`.drma`/`.drbi` | the app's own `Info.plist`, doc icons via `bundle.resources` | the app's own `Info.plist` |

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

The image's plist is now redundant for registration: the app registers its own types wherever it is copied.

### The macOS host runs from a helper app

The shell copies the audio host into `~/Library/Application Support/Daruma/Daruma
Host.app` (bundle `com.roseaudio.daruma.host`, `LSUIElement`) and runs it from there.
A UI process started from inside `Daruma.app` takes the enclosing bundle's identity
in LaunchServices, so an in-bundle host registers as a second "Daruma". An
AppleScript quit then terminates the host alone; the shell never sees the event and
the supervisor starts the host again. The helper has its own id, so `tell application
"Daruma"` is the shell: its `Exit` handler stops the host and the app exits. A real
helper bundle also gives hosted AU editors the main bundle they expect. The host
leads its own process group and a stop signals the group, so scan probes and sandbox
helpers go with it; the listening socket is close-on-exec, so a probe cannot keep the
port bound. The helper's executable and `Info.plist` are replaced on every launch
under per-process names and renamed into place; a failed copy is logged and falls
back to the bundled host.

### Unsigned macOS releases

There is no Apple Developer ID. Signed releases still use Tauri's bundler. The
unsigned release path is **Distribution — signed and unsigned paths** above:

```
bun run app:dmg:unsigned:universal   # Intel + Apple silicon
bun run app:dmg:unsigned             # native arm64 only
```

Both build only the `.app`, then wrap it with `brand/dist/make-dmg.sh`. The staged
app is re-signed ad hoc and stamped with a per-build identifier. The image adds
`Remove Quarantine.app` and `Read Me (Unsigned).txt`. The helper is ad-hoc signed
and accepts only a `com.roseaudio.daruma` bundle carrying that build stamp, so it
refuses an older installed copy. It removes `com.apple.quarantine` from that app,
then opens it. It does not verify the source or make the app trustworthy; compare
the `.sha256` beside the image when sharing it.

The helper is itself unsigned and quarantined, so the user has to right-click it
and choose Open once (or use System Settings → Privacy & Security → Open Anyway).
That approval is unavoidable without a Developer ID. The image is not notarized.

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
