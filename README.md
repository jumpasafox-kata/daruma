# Daruma

Daruma is a free and open-source microtonal tracker sequencer with any-EDO
tuning, a pattern grid, piano scroll, Chordomat, Snail Keys, built-in synth
and native CLAP plugin hosting. It builds for macOS, Linux and Windows.

The interface comes in English, Russian, Simplified Chinese, Spanish, French and
Arabic (right to left). Pick a language in Preferences → Language. The Help
sheet, Guide tutorial steps and native menu follow it. The translations are a
first pass and need native review.

Daruma is a human-and-machine collaboration. Rose directs the project, design
and product decisions. Buffy, the Freebuff coding agent (an AI), wrote most of
the implementation. AI systems make mistakes, so review the code and test the
app before you rely on it.

## License

Rose's original code and documentation are licensed under the GNU General
Public License, version 3 or any later version (`GPL-3.0-or-later`). See
`LICENSE`. Third-party material and exceptions keep their own terms; credits,
licenses and exceptions are in `CREDITS.md`.

The `com.roseaudio.daruma` app ID is a legacy identifier kept for compatibility.
"Rose Audio" is not a company.

## Releases and source

- **All builds (0.3.1 published):** [GitHub Releases](https://github.com/jumpasafox-kata/daruma/releases) has the 0.3.1 macOS, Windows and Linux builds, the 0.3.1 source archive, the keyboard map visual guide `Daruma-Keyboard-Map-0.3.1.pdf`, and the 0.3.1 `SHA256SUMS`. The `v0.3.0`, `v0.2.0` and `v0.1.0` GitHub Releases stay online with their own files and `SHA256SUMS`.
- Downloads and project page: <https://daruma-releases.vercel.app/>
- **Mirror builds with their own checksums:** The [Yandex Disk mirror](https://disk.yandex.ru/d/FoTy6WKyVnLP1A) carries earlier 0.1.0 macOS, Linux and source files (no Windows installer), with its own `SHA256SUMS`. The optional [Gumroad listing](https://strangeloops.gumroad.com/l/daruma) carries the 0.3.1 macOS DMG and the 0.3.1 source archive, with their own checksums on the listing page.
- Source archive: `daruma-0.3.1-source.tar.gz` is on GitHub Releases and the Gumroad listing; the 0.3.0, 0.2.0 and 0.1.0 source archives stay on their GitHub Releases. The Yandex Disk mirror carries an earlier 0.1.0 source archive with its own `SHA256SUMS`.

The reference folders `inspiration/` and `research/` are not part of Daruma.
They keep their own terms and are excluded from the source archive.

## Build

The build needs Bun, Rust, Tauri prerequisites and the platform packages listed
in `HANDOFF.md`.

```
bun install
bun run build       # type-check, checks and web build
bun run dev         # frontend on http://127.0.0.1:5177
bun run host:build  # Rust audio host
bun run app:build   # Tauri desktop app
bun run native:run  # native Rust app (Daruma Native)
```

## Native app and web app

Daruma ships in two forms:

- **Daruma Native** (`native-app/`): the native Rust desktop app, forked from
  the HTML interface. This first pass opens, edits and saves `.drmi` projects
  and plays them through `edo-host`. Build with `bun run native:build`; test with
  `bun run native:test`. See `docs/NATIVE_APP.md` for limits and keys.
- **Web app** (`dist/`): the HTML interface, still built and shipped as
  `daruma-web-<version>.tar.gz` (`bun run web:package`). The project page keeps
  working as a website.

Release assets add `daruma-native-<version>-{macos-arm64,linux-x86_64}.tar.gz`,
`daruma-native-<version>-windows-x86_64.zip` and `daruma-web-<version>.tar.gz`
next to the Tauri packages.

## Daruma in Blood

Version 0.4.0 adds `blood/`, Daruma's core written in the Blood language:
the tuning engine (EDO and loaded scales), Chordomat (17 chord shapes,
spelling, inversions, open spread, readouts, note lengths), Snail Keys (black
keys and the three-lap spiral), the `.drmi` song model, tracker timing
(swing, cell micro offsets, tempo lane), a 16-bit stereo WAV renderer and a
command-line tool. It reads the `.drmi` projects the web and native apps
write; `chord` patches one cell in the project JSON in place, keeping every
field the song model does not track (effects, sends, samples).

The renderer follows the app's host synth in a reduced form. Each note runs an
oscillator, the instrument's lowpass voice filter (`cutoff`, `res`), a 10 Hz DC
blocker, its enabled `filtermangler` insert stages (lowpass, bandpass,
highpass, notch or peak response, with keytrack, sweep LFO, filter envelope,
drive and mix), the ADSR envelope and track gain and pan. Mono sends tap the
voice after the track gain but before the instrument gain, pan and master
gain, and feed the four return buses (each with its own filter, gain and pan).
The master gain applies once to the dry mix and once to each return.

Every wave is a simplified stand-in for the app's Plaits voices, not
sample-exact: saw, square, pulse, triangle and sine are classic oscillators;
noise is deterministic white noise; fm is two-operator sine FM from `fmRatio`
and `fmIndex`; super is four detuned saws.

What it cannot do: kijambiya filter banks and their gates, sidechain ducking,
hosted plugins, the app's Plaits voice models, vector shapes, sample zones,
the modulation matrix, VCA groups, audio tracks and video, comb and ladder
filter types (they fall back to lowpass), and the output trim and limiter.
Those devices are ignored when reading a project. A `to_drmi` round trip drops
switched-off and unsupported insert devices (kijambiya, sidechain, scopes,
lissajous, plugins) and writes synced filter sweeps as fixed Hz values. The
GUIs and the audio host stay in TypeScript and Rust.

The Blood 0.0.27 toolchain is needed, with `blood` on `PATH`.

```
cd blood
blood test                                             # 45 tests
blood check && blood lint
blood build daruma.main -o ../daruma-blood
./daruma-blood tune 31                                 # one octave of 31-EDO
./daruma-blood chords --edo 31 --root 124              # Chordomat readouts
./daruma-blood spiral 12 --keys                        # Snail Keys
./daruma-blood demo song.drmi --edo 31                 # demo project
./daruma-blood chord song.drmi out.drmi --shape maj7 --pattern 0 --row 2 --track 1 --length 2
./daruma-blood inspect song.drmi                      # project summary
./daruma-blood render song.drmi song.wav --seconds 0   # 0 renders the whole order
```

From the repository root, `bun run blood:test`, `bun run blood:check`,
`bun run blood:run -- version` and `bun run blood:build` call the same tool.

The Blood build has its own app icon: the same one-eyed daruma in a red lacquer
shell, so it reads apart from the standard Daruma icon. `brand/tools/build.py`
writes `brand/DarumaBlood.icns`, `brand/DarumaBlood.ico` and
`brand/png/daruma-blood-icon-*.png`; `bun run app:icons` copies the `.ico` into
`blood/`, where `blood/package.blood` embeds it in the Windows executable.

On macOS, `sh scripts/install-blood-app.sh` (or `bun run blood:install`) builds
`daruma-blood`, installs `Daruma in Blood.app` to `/Applications` with the red
icon and a launcher that opens Terminal at the CLI usage and a shell prompt,
and copies `daruma-blood` to `~/.local/bin/daruma-blood`. Pass a folder to
install the app somewhere else, or set `BLOOD_CLI_DEST` for the CLI.

More detail is in `HANDOFF.md` and `docs/`.
