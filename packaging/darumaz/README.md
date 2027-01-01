# Daruma B-type

Daruma B-type is the Blood-language port of Daruma, a microtonal tracker sequencer.
It is a native desktop app built with Blood's `pkg/ui`, plus a command-line
core. Its package and namespace are `darumaz`; its display name is Daruma B-type.

**Experimental.** Daruma B-type is an early prototype with fewer features than
Daruma Tauri, and some parts are rough or incomplete. Use
[Daruma Tauri](https://github.com/jumpasafox-kata/daruma) for complete songs,
plugins, samples and exports.

## Source of truth

The one home of Daruma B-type's Blood code is `blood/` in the main Daruma repository:
[jumpasafox-kata/daruma](https://github.com/jumpasafox-kata/daruma).

This repository is a generated mirror of that home. Do not edit files here by
hand. Edit `blood/`, `native/` (or the matching source) in the main repository,
then run `python3 scripts/sync-darumaz.py /path/to/darumaz` or
`bun run blood:sync` there. `bun run blood:sync:check` fails if this mirror
differs from the main repository. The sync script also copies the red icons
from `brand/tools/build.py` as `assets/Darumaz.icns` and
`assets/Darumaz.ico`, the Rust host source in `native/`, the host build script
as `build-edo-host.sh`, the shared installer as `install.sh`, the example
project, and these mirror docs.

## What it does

- **Tuning engine**: 1..64 EDO, Scala `.scl` import/export, Scala `.kbm`
  keyboard maps, all 90 scales and 9 keyboard maps of Sevish's Tunings Pack v1.1
  embedded as text, 22 EDO presets, 7 historic tuning systems, 8 maqamat and
  all 21 Daruma notations.
- **Chordomat**: 17 chord shapes, spelling, inversions, open spread, readouts
  and note lengths.
- **Snail Keys**: the curved spiral for the current tuning, with dark keys,
  hover readouts, clickable keys and origin stepping.
- **Tracker and song model**: pattern, order, scroll, mixer, clip, punch and
  automation editing in Daruma's `.drmi` projects. The model keeps fields the
  Blood editor does not change, including samples, zones, clips, audio lanes,
  video, plugin slots and state, vector shapes, Plaits models, modulation
  matrices, VCA data and extra fx.
- **Audio lanes**: record microphone takes through `edo-host --capture` (macOS,
  default input, mono 16-bit WAV), import 16-bit PCM WAV, use punch on/off and
  in/out rows to trim takes, and edit clips: start, length, gain, pitch,
  stretch, resample/granular/PaulStretch mode, grain, trim offset, fades,
  crossfade, sample, lane, normalize, duplicate and remove.
- **Full engine bridge**: `edo-host` builds from the synced `native/` Rust
  source with `sh build-edo-host.sh` on Intel or Apple Silicon Macs, and
  `install.sh` builds and bundles it in `Daruma B-type.app`. Render WAV, Play and
  `--engine host` then render with Daruma's native engine: Plaits voices, vector
  shapes, samples and zones, clips, hosted AU, CLAP and VST3 plugins with saved
  state, modulation, filtermangler inserts, returns, lane faders and VCA gains.
  MIDI import/export, MIDI take, score preview and SVG/PDF score export also
  work through the host and the window.
- **Fallback renderer**: 16-bit stereo WAV at 44.1 kHz when `edo-host` is not
  found, with a reduced synth: oscillator, lowpass voice filter, ADSR, track
  gain and pan, sends to four return buses and master gain.

The window is 1120 × 780 and has ten tabs: Pattern, Scroll, Arranger, Mixer,
Chords, Snail, Tuning, Sound, Rhythm and Studio. It carries all 79 Daruma
themes (12 Daruma palettes starting with Sumi, plus 67 Renoise themes); the
chosen theme is saved in `~/Daruma B-type.theme`. The toolbar opens Preferences,
Guide, Piano Keys and Export. The eleven former Tauri windows live as modal
pages in the Blood window with a Windows toolbar row; native plugin editors
open as separate `edo-host --editor` processes. Undo and Redo keep the last
50 song and Euclid edits. Side panels fold like the main app.

Daruma Tauri and the web UI stay in the main Daruma repository. `native/` is
mirrored here so Daruma B-type can build `edo-host` from source without an installed
Daruma Tauri app.

## Requirements

- macOS 11 or newer for the app bundle (the installer uses `codesign`,
  `plutil` and `ditto`).
- The Blood 0.0.27 toolchain, with `blood` on `PATH`.
- Xcode Command Line Tools, because the `ui` package compiles native C and
  `edo-host` links macOS frameworks.
- Rust 1.92 or newer, with `cargo` on `PATH`, to build `edo-host` from source.

`blood/package.lock` pins the Blood dependencies (`ui`, `ui.app` and their
transitive packages) to a commit of `anomalyco/blood`.

## Build and test

```
sh build-edo-host.sh                                   # edo-host for this Mac (Intel or Apple Silicon)
cd blood
blood check && blood lint
blood test
blood build darumaz.gui.main -o ../darumaz             # native Daruma B-type window
blood build darumaz.main -o ../darumaz-cli             # command-line core
```

`build-edo-host.sh` runs `cargo build --release --locked` on `native/Cargo.toml`
and writes `native/target/release/edo-host`. Run the window with `./darumaz`,
or the CLI with `./darumaz-cli help`. The CLI finds the built host at
`native/target/release/edo-host` when run from this repository; `DARUMAZ_HOST`
sets an explicit host path.

## Install on macOS

```
sh install.sh
```

The script builds the window and CLI, builds `edo-host` from source for this
Mac (Intel or Apple Silicon), installs `Daruma B-type.app` in `/Applications` with the
red icon (`Darumaz.icns`) and the built host, and copies the CLI to
`~/.local/bin/darumaz`. The bundle identifier is `com.roseaudio.darumaz`. The
bundle is ad-hoc signed for local use. It also copies `edo-host` to
`~/.local/share/darumaz/edo-host`, so the app and CLI find it when the app is
installed in a custom folder. Set `DARUMAZ_HOST=/path/to/edo-host` to use a
different host binary.

- `sh install.sh "$HOME/Applications"` installs the app in another folder.
- `DARUMAZ_CLI_DEST=/some/path sh install.sh` changes where the CLI goes
  (`BLOOD_CLI_DEST` still works as the old name).
- When installing into `/Applications`, the script removes the old
  `Daruma in Blood.app` bundle and the old `daruma-blood` CLI.

## Command-line examples

```
./darumaz-cli tune 31                                  # one octave of 31-EDO
./darumaz-cli tunings                                  # all 90 Sevish scales
./darumaz-cli tunings --category "World Scales"        # one pack category
./darumaz-cli kbms                                     # the 9 Sevish .kbm maps
./darumaz-cli tune --scale "10 ED3"                    # play a Sevish scale
./darumaz-cli tune --scale "Chopi Xylophone" --kbm "7 on white"
./darumaz-cli tune --scl myscale.scl                   # any Scala .scl file
./darumaz-cli tune --scale "10 ED3" --notation jianpu  # any of the 21 notations
./darumaz-cli scl "Porcupine[7]" porc.scl              # export a scale as .scl
./darumaz-cli kbm "Chopi Xylophone" chopi.kbm          # export a map as .kbm
./darumaz-cli chords --edo 31 --root 124               # Chordomat readouts
./darumaz-cli spiral 12 --keys                         # Snail Keys
./darumaz-cli demo song.drmi --edo 31                  # write a demo project
./darumaz-cli chord examples/demo-31edo.drmi out.drmi --shape maj7 --pattern 0 --row 2 --track 1 --length 2
./darumaz-cli inspect examples/demo-31edo.drmi        # project summary
./darumaz-cli render examples/demo-31edo.drmi song.wav --seconds 0
./darumaz-cli render examples/demo-31edo.drmi song.wav --engine host
./darumaz-cli render examples/demo-31edo.drmi stem.wav --track 1
```

`--seconds 0` renders the whole order. `examples/demo-31edo.drmi` is a small
31-EDO demo project made by the same Blood code.

## Layout

- `blood/`: the canonical Blood package, synced byte for byte from the main
  Daruma repository.
- `blood/gui.blood`: the native `pkg/ui` window and modal pages.
- `blood/main.blood`: the `darumaz` command-line tool.
- `blood/chords.blood`, `blood/tuning.blood`, `blood/sevish.blood`,
  `blood/notations.blood`, `blood/song.blood`, `blood/euclid.blood`,
  `blood/vector.blood`, `blood/host.blood`, `blood/render.blood`,
  `blood/generative.blood`, `blood/midi.blood`, `blood/score.blood`: core
  modules.
- `blood/themes.blood`: the generated 79-theme module.
- `blood/package.blood`, `blood/package.lock`: Blood package manifest and lock.
- `blood/darumaz.ico`: Windows executable icon named by `blood/package.blood`.
- `assets/Darumaz.icns`, `assets/Darumaz.ico`: the red Daruma B-type icon, copied from
  the main repository's `brand/` output. Do not edit these by hand.
- `native/`: Rust source for `edo-host`, copied from the main repository, with
  its `Cargo.toml`, `Cargo.lock`, platform layer and vendored `mi-plaits-dsp`.
- `build-edo-host.sh`: builds `native/target/release/edo-host` for the current
  Mac from source; copy of the main repository's `scripts/build-edo-host.sh`.
- `install.sh`: copy of the main repository's `scripts/install-blood-app.sh`.
- `examples/demo-31edo.drmi`: example project.

## License

GPL-3.0-or-later. See `LICENSE`. Daruma B-type is by Rose and Daruma contributors.
