# Daruma Rusty

Daruma Rusty is the experimental native Rust desktop app for the Daruma
microtonal tracker. Its executable is `daruma-native` (`native-app/`), separate
from Daruma Tauri. The macOS app bundle is `Daruma Rusty.app`, with its own
crab-daruma icon (`brand/DarumaRusty.icns`). The executable, settings IDs, and
archive names keep `daruma-native` for compatibility.

**Experimental.** Daruma Rusty is an early prototype. It has fewer features
than Daruma Tauri, and some parts are rough or incomplete. Use
[Daruma Tauri](https://github.com/jumpasafox-kata/daruma) for complete songs,
plugins, samples and exports.

This repository is a generated source mirror of `native-app/`, `native/` and
the native build files from the main repository,
[jumpasafox-kata/daruma](https://github.com/jumpasafox-kata/daruma). Do not edit
it here. Edit the files in the main repository, then run
`python3 scripts/sync-daruma-rusty.py /path/to/daruma-rusty` (or
`bun run rusty:sync`). `bun run rusty:sync:check` fails if this mirror differs
from the main repository.

## What it does

Daruma Rusty follows the HTML app's layout: a top transport bar, a left rail
(Tuning, Order / Pattern, Instruments, Song), the central workspace, and the
instrument inspector on the right. The side panels fold. Preferences offers
twelve Daruma palettes, and the interface is translated into six languages.

At launch without a file the app opens its start screen: a crab-daruma hero
band, **New project** (opens the start screen from File → New too), **Open
project…** and a built-in **Techno 01** demo, plus a discard prompt when the
open song has unsaved edits.

It has the tracker grid, block selection and transforms, Piano Scroll, Chordomat,
Snail Keys, Piano Keys, tuning editor and notation columns, Arranger, Mixer,
instrument editor, MIDI take, PolyMetatron/Euclid, and audio through `edo-host`.
It is a native egui app; see `docs/NATIVE_APP.md` for the full layout, keys and
remaining limits.

## Requirements

- Rust 1.92 or newer with `cargo` on `PATH`.
- On macOS: Xcode Command Line Tools. `build-native-app.sh` builds the
  `edo-host` sidecar as a universal binary with the `stable` toolchain.
- On Linux: the ALSA, X11, XCB, xkbcommon, Wayland and OpenGL development
  packages needed by eframe and `edo-host`.

## Build and run

```
sh scripts/build-edo-host.sh                 # edo-host for this machine
cargo run --release --manifest-path native-app/Cargo.toml
```

`scripts/build-native-app.sh` builds `daruma-native`, `edo-host` and the
`daruma-native-<version>-<os>-<arch>` archive under `brand/dist/native/`.

## Install on macOS

```
sh scripts/install-native-app.sh
sh scripts/install-native-app.sh "$HOME/Applications"
```

The installer builds the app, bundles `edo-host` and the project-file icon,
and installs `Daruma Rusty.app` in `/Applications` by default. The bundle is
ad-hoc signed for local use.

## Layout

- `native-app/`: the Rust desktop app (`daruma-native`).
- `native/`: the `edo-host` audio host source and the shared platform crate.
- `scripts/build-edo-host.sh`, `scripts/build-native-app.sh`,
  `scripts/install-native-app.sh`, `scripts/daruma-native-launcher.m`: build
  and install helpers.
- `docs/NATIVE_APP.md`: feature guide, keyboard shortcuts and limits. `docs/Techno 01.drmi` is the built-in demo song.
- `index.html`, `src/locales/` and `src/wavetable-data.ts`: shared compile-time inputs copied from the main repository; the native app embeds them.
- `brand/DarumaRusty.icns`, `brand/DarumaRusty.ico`,
  `brand/dist/DarumaProject.icns`: app and project icons copied from `brand/`
  output. Do not edit them here.
- `examples/demo-31edo.drmi`: a small 31-EDO demo project.

## License

GPL-3.0-or-later. See `LICENSE` and `CREDITS.md`.
