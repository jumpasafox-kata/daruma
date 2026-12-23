# Daruma Native

`daruma-native` is the native Rust desktop app, forked from the HTML interface.
It is its own binary (`native-app/`), separate from the Tauri webview app. The
HTML web app still ships: `daruma-web-<version>.tar.gz` holds the static web
build, and the project page keeps working as a website.

## What it does today (first native pass)

- Opens, edits and saves `.drmi` projects. Unknown song data is kept intact on
  save.
- Pattern grid: note, instrument and volume cells, with pattern selector.
- Computer-keyboard tracker notes: `Z S X D C V G B H N J M` (lower octave) and
  `Q 2 W 3 E R 5 T 6 Y 7 U` (upper octave). Arrow keys move, Enter advances a
  row, Backspace/Delete clears the cell, `-`/`=` change the octave.
- Tuning readout and tuning-aware degree-to-pitch for any EDO or step tuning.
- Song playback and tempo/speed edits through the `edo-host` audio process
  (WebSocket on `ws://127.0.0.1:8767`, or `8766` in development). Scheduled
  note events carry their host frame, so the native app needs no timer pump.
- Instruments, mixer channels, insert chains, sample management, LADSPA
  browsing and the other HTML panels are **not** in the native UI yet. Use the
  HTML app for them.

## Run

```
bun run host          # terminal 1: start edo-host
bun run native:run    # terminal 2: open Daruma Native
bun run native:run -- --open "docs/Techno 01.drmi"
```

The packaged archive has `daruma-native` (`.exe` on Windows) and `edo-host`
next to each other. Start `edo-host --serve` (or run `bun run host` from a
checkout) before pressing Play. Without the host the editor still opens and
saves projects; the status bar says the host is not reachable.

Headless check of a project file:

```
daruma-native --check path/to/song.drmi
```

## Build and package

```
bun run native:test       # unit tests in native-app/
bun run native:build      # release binary + edo-host -> brand/dist/native/
bun run web:package       # dist/ -> brand/dist/web/daruma-web-<version>.tar.gz
```

Release archives (built by `.github/workflows/native-app.yml`):

- `daruma-native-<version>-macos-arm64.tar.gz`
- `daruma-native-<version>-linux-x86_64.tar.gz`
- `daruma-native-<version>-windows-x86_64.zip`
- `daruma-web-<version>.tar.gz` (static web app; unpack and serve)

The native app links no GTK or system webview: it draws with `eframe`/`egui`.
On Linux the build needs the usual windowing development headers
(`libxkbcommon-dev`, `libwayland-dev`, `libx11-dev`).
