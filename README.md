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

- **All builds (0.5.0 published):** [GitHub Releases](https://github.com/jumpasafox-kata/daruma/releases) has the 0.5.0 Daruma Tauri builds for macOS, Windows and Linux, the experimental Daruma Rusty archives, the web app archive, the 0.5.0 source archive and the 0.5.0 `SHA256SUMS`. Earlier releases stay online with their own files and `SHA256SUMS`.
- **Three apps:** Daruma Tauri is the most complete app. Daruma Rusty (Rust) and Daruma B-type (Blood) are experimental experiments; see their notes below.
- **Source of each app:** Daruma Tauri and the shared code: <https://github.com/jumpasafox-kata/daruma>; Daruma Rusty: <https://github.com/jumpasafox-kata/daruma-rusty>; Daruma B-type: <https://github.com/jumpasafox-kata/darumaz>.
- Web app (hosted): <https://daruma-web-app.vercel.app/>
- Project page and downloads: <https://daruma-releases.vercel.app/>
- **New storefront:** The [itch.io page](https://catattakprotonme.itch.io/daruma) carries the six 0.5.0 Daruma Tauri desktop builds, the three Daruma Rusty archives and `SHA256SUMS` (10 files). The web and source archives link to GitHub Releases.
- **Mirror builds with their own checksums:** The [Yandex Disk mirror](https://disk.yandex.ru/d/FoTy6WKyVnLP1A) carries earlier 0.1.0 macOS, Linux and source files (no Windows installer), with its own `SHA256SUMS`. The optional [Gumroad listing](https://strangeloops.gumroad.com/l/daruma) carries the 0.5.0 macOS DMG (Daruma Tauri) and the 0.5.0 source archive, with their own checksums on the listing page.
- Source archive: `daruma-0.5.0-source.tar.gz` is on GitHub Releases and the Gumroad listing; earlier source archives stay on their GitHub Releases. The Yandex Disk mirror carries an earlier 0.1.0 source archive with its own `SHA256SUMS`.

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
bun run app:build   # Daruma Tauri desktop app
bun run native:run  # native Rust app (Daruma Rusty)
```

## Desktop and web apps

Daruma ships these apps:

- **Daruma Tauri** (`src-tauri/`): the Tauri desktop app. It uses the HTML
  interface and runs the `edo-host` sidecar. Build it with `bun run app:build`;
  on macOS the bundle is `Daruma Tauri.app`.
- **Daruma Rusty** (`native-app/`, experimental): the native Rust desktop app,
  forked from the HTML interface. It opens, edits and saves `.drmi` projects
  and plays them through `edo-host`, with fewer features than Daruma Tauri.
  Build with `bun run native:build`; test with `bun run native:test`. The
  executable, settings IDs, and release archive names keep `daruma-native` for
  compatibility. See `docs/NATIVE_APP.md` for limits and keys, and the mirror
  note below.
- **Web app** (`dist/`): the HTML interface, hosted at
  <https://daruma-web-app.vercel.app/> and still built and shipped as
  `daruma-web-<version>.tar.gz` (`bun run web:package`). The hosted browser app
  edits projects; sound needs a local `edo-host` on port 8766 or 8767. The
  project page keeps working as a website.

All three native icons (Daruma Tauri, Daruma B-type and Daruma Rusty) use the larger
`ICON_BOX` (20, 20, 1004, 1004) and drop the loose ground shadow, so their
silhouettes read larger in the macOS Dock. Daruma Rusty's icon and start-screen
splash use a crab-shaped daruma doll to honour the tradition of rust: an
oxidised copper-orange iron carapace and claws, verdigris-green patina pincers,
arms and legs, a cream face plate, heavy iron brows and one ember-painted eye
(viewer's right), with the other socket left blank ivory. `brand/tools/build.py`
writes `brand/DarumaRusty.icns`, `brand/DarumaRusty.ico`,
`brand/daruma-rusty-icon.svg` and `brand/png/daruma-rusty-icon-*.png`.

Release assets add `daruma-native-<version>-{macos-arm64,linux-x86_64}.tar.gz`,
`daruma-native-<version>-windows-x86_64.zip` and `daruma-web-<version>.tar.gz`
next to the Daruma Tauri packages. The `com.roseaudio.daruma` app ID and the
`daruma-native` IDs stay unchanged for compatibility.

## Daruma Rusty (experimental)

**Daruma Rusty is experimental.** It is an early prototype with fewer features
than Daruma Tauri, and some parts are rough or incomplete. Use Daruma Tauri for
complete songs, plugins, samples and exports.

The Rusty code has one home: `native-app/` and `native/` in this repository.
The public repository <https://github.com/jumpasafox-kata/daruma-rusty> is a
generated mirror of it. Do not edit the mirror by hand. `bun run rusty:sync`
(`scripts/sync-daruma-rusty.py`) copies `native-app/`, `native/`, the native
build and install scripts, the Rusty icons, `docs/NATIVE_APP.md`, the license,
credits, example project and `packaging/daruma-rusty/` into a checkout of that
repository; `bun run rusty:sync:check` fails on any difference.

```
python3 scripts/sync-daruma-rusty.py ../daruma-rusty        # copy canonical files
python3 scripts/sync-daruma-rusty.py --check ../daruma-rusty # fail on drift
python3 scripts/sync-daruma-rusty.py --push ../daruma-rusty  # sync, commit, push
```

The scripts use a path argument, `DARUMA_RUSTY_REPO`, or the sibling
`../daruma-rusty` checkout. The mirror docs, example project and ignore file
live in `packaging/daruma-rusty/`.

## Daruma B-type (experimental)

**Daruma B-type is experimental.** It is an early prototype with fewer features
than Daruma Tauri, and some parts are rough or incomplete. Use Daruma Tauri for
complete songs, plugins, samples and exports.

Daruma B-type is the Blood-language port of Daruma: a native desktop app built with
Blood's `pkg/ui`, plus a command-line core. Its package and namespace are
`darumaz`.

The Blood code has one home: `blood/` in this repository. The public repository
<https://github.com/jumpasafox-kata/darumaz> is a generated mirror of it. Do not
edit the mirror by hand. `bun run blood:sync` (`scripts/sync-darumaz.py`) copies
`blood/`, the red icons from `brand/`, the shared installer, the example
project and `packaging/darumaz/` into a checkout of that repository;
`bun run blood:sync:check` fails on any difference. The package carries the
tuning engine, all 21 note notations, all 90 scales and 9 keyboard maps of the Sevish Tunings Pack
v1.1 (embedded as `.scl` and `.kbm` text), 22 EDO presets, 7 historic tuning
systems, 8 maqamat, Chordomat (17 chord shapes, spelling, inversions, open
spread, readouts, note lengths), Snail Keys (black keys and the three-lap
spiral), the `.drmi` song model with effect commands, pattern and order edits,
tracker timing (swing, cell micro offsets, tempo lane), a 16-bit stereo WAV
renderer and a bridge to Daruma's `edo-host` engine for full renders.

Daruma B-type opens a 1120 × 780 window with ten tabs: Pattern, Scroll, Arranger,
Mixer, Chords, Snail, Tuning, Sound, Rhythm and Studio. It carries all 79 Daruma
themes (12 Daruma palettes starting with Sumi, plus 67 Renoise themes); the
chosen theme is saved in `~/Daruma B-type.theme` and every tab, modal and canvas reads
its colours from it. The toolbar opens four windows over the tabs: Preferences
(theme picker, palette swatch, engine and host status, panel restore), Guide
(seven workflow steps with quick reference), Piano Keys (two octaves of the
current tuning with octave, velocity, shared REC and Length, Root controls,
Hold, Clear and Write held chord; click a key to write) and Export (project
summary, paths, engine and Save/Render/Play). Its side panels collapse:
Chordomat's Chord shapes, Tuning's Tuning library and Sound's instrument list
fold to slim strips at the left (one shared left-panel state), and Pattern's
Inspector, Scroll's Track instrument and Snail Keys' Key info fold to slim
strips at the right (one shared right-panel state). Each panel has a Hide button
and each strip has a button that restores the panel. The fold state is kept for
the session. The toolbar has Undo and Redo for song and Euclid edits (50 states);
opening a project or starting a new demo clears the history, and hover, tab and
selection changes do not create undo steps.

- **Pattern** (the tracker): pattern stepping, one name field, new and
  duplicated patterns, rows -/+4, add and drop order slot, track mute and solo, a
  row grid, cell selection, note stepping, clear, and quick effect-command
  presets (the cell shows codes such as `0F0`). The header shows the pattern
  number, row/track totals and seconds per row, with BPM and speed in the top
  bar. The left rail Order card holds the order slots with move up/down and
  remove. Block selection, clipboard and duplicate sit above the grid; transpose,
  shape, interpolation, glide and row insert/delete tools fold behind the More
  toggle so the grid has more room.
- **Scroll** (Piano Scroll): a vertical canvas piano roll of the current pattern,
  with time running top-to-bottom and pitch left-to-right. It has a clickable
  keyboard header, track chips, beat and octave guides, note and chord bars
  coloured by track (muted and non-soloed tracks grey out, other tracks stay
  faint), selection outlines, drag ghosts, row numbers and a scrollbar. Click an
  empty cell to write a note; drag empty cells to size its gate. Drag a bar to
  move it, drag its top edge to move its head or bottom edge to resize it,
  Option-click to add an attack, Shift-click or right-drag to erase (drag to
  sweep), and Cmd-click to toggle selection. The wheel
  scrolls rows, Shift-wheel shifts pitch by octave, Cmd-wheel zooms, and the
  scrollbar thumb scrolls rows. Delete removes selected notes, Option+Up/Down
  transposes, and Cmd+A selects all. Pattern/BPM/Speed/Swing/Note/FX/Clear
  controls sit above it, with the track's instrument panel on the right.
- **Arranger**: the order list with Pick, move left, move right and remove per
  slot, add current/drop last, BPM/Speed/Swing, an order timeline canvas with
  pattern blocks, clip lane, video lane and tempo markers, an audio clip list
  with gain controls, the tempo lane, and counts of lanes, clips and automation
  curves. The video lane starts at the project's `startRow` and extends for the
  clip's duration. Click the timeline or move the cursor to move the preview
  row; the video panel loads, relinks or removes the clip, moves its start row
  (±4 rows or to the cursor), trims its offset (±0.1 s), switches its reference
  audio and shows a low-resolution frame decoded with ffmpeg/ffprobe.
- **Mixer**: master fader, swing, per-track fader, pan, four post-fader sends
  A–D, mute, solo, VCA group assignment, voice count, a per-track swing
  override (or the song swing), and solo-safe; four return buses with gain,
  pan, cutoff and resonance; VCA group faders; and audio lane faders and
  mutes. Add instrument sits in the mixer header.
- **Sound**: instrument list with New, Duplicate and Remove and an inline
  rename field (one undo step for a rename, not one per keystroke); oscillator vs sample-zone source. A Wave / model window lists
  the 24 Plaits engines, all 15 vector figures and the eight legacy waves, and
  the Sound panel draws an engine figure for every engine (`voicefig.blood`: 24
  distinct figures, short engine tag, live readout and H/T/M footer; the
  wavetable figure scans Morph on X and Timbre on Y by dragging, and draws the
  real 192 x 128 Plaits frames from the generated `wavetable_data.blood`
  (Timbre across, Morph up and down, matching the native figure; dragging
  sets Morph on X and Timbre on Y). Vector voices show the native shape figure
  as one phase cycle sampled at a fixed clock from the formulas in
  `vectorfig.blood` (live clock motion and Butterfly's Whiny/Pitch phase gate
  are not animated in this preview) and the shape's parameter count (6 to 10), labels,
  ranges, steps and defaults; changing shape loads its defaults. Engine
  selection stores the Plaits model and clears a vector; a legacy wave clears
  both; model and vector edits save into the raw instrument and render in
  `edo-host`. The panel also has ADSR, cutoff, resonance, gain and pan, the
  model macros (harmonics, timbre, morph, aux, LPG decay, colour), legacy FM
  ratio and index, glide ticks, mono, readouts for inserts, sampler zones,
  plugin slots and modulation, and an inline pattern-automation editor. When a
  hosted plugin is assigned, the Sound tab becomes a Plugin sound-source card
  (plugin name/id, Plugin window, Parameters, Change plugin, Internal synth)
  with gain and pan; the instrument chip reads PLUGIN.
- **Rhythm**: the Euclid generator. Lines carry track, pulses, steps, rotation,
  note and velocity; seeded lines make a 5/8, 3/8 and 7/16 polyrhythm; figure and
  pattern previews update live; Fill pattern writes each line's onsets into its
  own track (replacing notes there, leaving other tracks alone).
- **Studio**: eight subtabs. Timing edits the selected cell's micro offset and
gate and lists timed cells; Audio records takes through `edo-host --capture`,
sets lane gain/mute and punch on/off/in/out (with row +/- and cursor buttons),
imports 16-bit PCM WAV files, and edits clip start, length, gain, pitch,
stretch, mode, grain, trim offset, fades, crossfade, sample and lane, plus
normalize, duplicate and remove; Load shows engine, host, paths and data counts;
Routing builds a patch graph from the mixer, lists its nodes and edges, edits
edge gain, and edits the track sends; Control lists saved MIDI bindings and the
control map; Tempo & groove edits base BPM, swing, tempo-lane points (add at
cursor, row, BPM, remove) and per-track swing; Duplicator describes the stack
and chase rules; Score shows the order, tempo marks and a per-track score
preview of the current pattern.
- **Chordomat**: a floating window with a 19-slot wheel of chord shapes as
  Lissajous signatures, a centre signature with glow, full readout (intervals,
  cents against near-just ratios, miss in cents, mood, voices, spelling),
  Root/Voice/Close-Open/Length controls, hover-to-audition, Hold, REC, click or
  Enter to write to the cursor cell, arrow-key stepping, Esc to close, and a
  chord library that saves voicings (including custom cents voicings), builds a
  progression with per-step root motion, saves progressions and writes them to
  the pattern: Write to pattern places each step on the next row from the
  cursor, and Add copies to order appends one copied pattern per step with its
  chord at row 0, like the Rust library. Chordomat, Snail Keys and
  Piano Keys share one REC flag, one root and Length, and the chord shape named
  by keys selected in the other two pickers lights a dashed ring on the wheel.
  While playing, REC records the rested chord, clicked key or held chord at the
  transport playhead and leaves the cursor alone; stopped REC does not record.
  FIT tiles Chordomat and Snail Keys inside the screen with the Rust app's
  side-by-side, stacked or opposite-edges rule. The Lissajous mark labels the
  titlebar, the WINDOWS button and the Pattern toolbar; the three picker buttons
  show only their icons, and each picker window shows its name in its titlebar.
  The CLI `chord` command takes `--length`.
- **Snail Keys**: the actual curved Archimedean spiral, drawn on a canvas with
  one piano-like key per degree of the current tuning. It shows up to three laps
  (an octave per lap), capped at 96 keys, so tunings with 32 or more keys per octave stop
  earlier. Dark keys are red-tinted, the root is bright red and
  amber dots mark each lap start.   Hovering a key outlines it and reads its note,
  degree, cents and frequency; clicking a key sets the shared root and writes a
  note, or toggles held keys while HOLD is on. Its panel carries REC, HOLD and
  FIT, Root and Length controls, held-chord naming with a signature and an open
  in Chordomat button, and keys lit from Chordomat and Piano Keys. While REC and
  playback run, resting on a key writes it at the playhead and clicking or
  pressing Shift+Return records held keys there; Return commits the held chord
  at the cursor. Origin buttons move the window along the spiral, and Previous
  key / Next key step the root for keyboard and screen-reader use. The Key info
  side panel can collapse to a slim Info strip.
- **Piano Keys**: two octaves of the tuning drawn as white and dark keys, with
  octave and velocity controls, shared Root and Length, REC and HOLD, Clear and
  Write held chord. Hovering lights a key; keys selected in Chordomat and Snail
  Keys are washed with accent, held keys are marked under the board, and the
  held chord is named with a button that opens its shape in Chordomat. Clicking
  writes at the cursor, or at the playhead when REC runs with playback; Hold
  clicks record the held chord at the playhead while playing and Write held
  chord commits it at the cursor.
- **Tuning**: 1..64 EDO, a 127-tuning library, a keyboard map selector and all
  21 notations (Names, Glyphs, Hex, I Ching, Maqam, Arabic, Farsi, Russian,
  Chinese, Japanese, Korean, French, Spanish, Inuktitut, Runic, Ogham, Old
  Hungarian, Coptic, Gothic, Sargam, Jianpu). The library has 22 EDO presets, 7
  historic systems (Bohlen–Pierce, Just, Pythagorean, Meantone, Werckmeister III,
  Kirnberger III, Vallotti), 8 maqamat and all 90 Sevish `.scl` scales grouped by
  the pack's four categories. The chosen notation is used in every note column.
  Repeated pitch entries in nine measured World Scales files (including
  Slendro's repeated root) are collapsed to one step, so no zero-width notes
  remain.

Open and Save use `~/Daruma B-type.drmi`. Render WAV and Play use `~/Daruma B-type.wav`.
Play starts macOS `afplay` in the background; Stop ends it. The command-line
core reads and writes the same `.drmi` projects the web and native apps use;
`from_drmi`/`to_drmi` and `chord` keep every field the Blood model does not edit
(samples, zones, clips, audio lanes, video, plugin slots and state, vector
shapes, Plaits models, modulation matrices, VCA data and extra fx), so opening
and saving a full Tauri project does not strip it.

Rendering and playback prefer `edo-host`, the native audio and plugin host
from Daruma. This repo and its standalone Daruma B-type mirror carry the host's
`native/` Rust source; `sh scripts/build-edo-host.sh` (or `sh build-edo-host.sh`
in the mirror) builds `native/target/release/edo-host` from source for the
current Mac, Intel or Apple Silicon. `Daruma B-type.app` builds and bundles
`edo-host` from source at install time, so full renders do not need a prebuilt
host binary or an installed Daruma Tauri app. The CLI can also use the host directly
with `render ... --engine host` (or `--host`). The host bridge writes the
host's script format and renders the full engine:

- **Synth voices**: saved Plaits engine plus harmonics, timbre, morph, aux,
decay and colour, with the waveform compatibility table for older projects;
  ADSR, Sound filter, insert filtermangler chains, sample-window LFO and the
  modulation matrix (five sources and routes).
- **Vector shapes**: the saved Sternmull shape number and all parameters.
- **Samples**: the whole sample bank (16-bit PCM converted to the host's f32
  format), zones with degree and velocity ranges, gain, tune, start/end,
  loops and PaulStretch settings.
- **Audio clips**: the timeline clip lane and the two audio lanes, with clip
  gain, fade in/out, crossfade, pitch, stretch, offset, granular mode and
  PaulStretch mode.
- **Plugins**: hosted AU, CLAP and VST3 instrument slots, including the saved
  `pluginState` preset when the bundled host supports it. The Sound tab shows a
  dedicated   plugin source card (Plugin window, Parameters, Change plugin,
  Internal synth, gain/pan) while a plugin is assigned; the Plugin manager
  scans AU/CLAP/VST3 through edo-host, lists only instrument plugins (effect
  plugins are excluded), shows maker, format, loaded marker and counts, has a
  name/maker/format filter and AU/CLAP/VST3/VST2/LADSPA format chips, and
  assigns or clears slots; the Parameter sheet loads and steps values, and
  Plugin editors opens native editor windows. The Instrument FX tab shows the
  hosted effect insert chain (up to four slots, in chain order): + Effect…
  opens the same browser in effect mode (effect plugins only, same filter),
  Add to FX chain fills the next free slot, and each slot card has ON/OFF
  (unload), Up/Down reorder, Bypass, Remove, Window and Params. The browser
  never adds a hidden row, and the add button fades when no row matches or the
  chain is full (4/4). Params opens
  the Parameter sheet for that insert: Reload parameters reads its list,
  Value -2% / +2% writes the new plugin state back to the insert's saved
  `pluginState`, and Open native editor targets the same insert. Hosted
  inserts save as `kind: plugin` devices in the instrument raw `fx` list, keep
  their position among filters and sidechain devices, and are sent to
  edo-host as `fxins`/`fxbypass` script messages.
- **Mix**: master, instrument gain/pan, track mute/solo, gain, polyphony,
  sends, four returns, audio lane faders and mutes, and VCA gains.

When `edo-host` is not found, Daruma B-type falls back to the Blood renderer. That
renderer is a reduced form: each note runs an oscillator, the instrument's
lowpass voice filter, a 10 Hz DC blocker, its enabled filtermangler stages,
the ADSR envelope and track gain and pan; sends feed the four return buses.
Every wave is a simplified stand-in for Plaits, not sample-exact.

Limits of the current Blood port:

- Video tracks are kept in the project, listed by `inspect`, drawn as a lane
  with a preview head in Arranger and editable there (load, relink, remove,
  start row, offset and reference audio switch) with a frame preview decoded
  through ffmpeg/ffprobe. The Blood window does not play video or its reference
  audio during transport.
- Tracker step effects (arpeggio, pitch slides, detune, vibrato, volume
  slides, A, fades and G–J filter/drive commands) are read, saved, editable
  and rendered by `edo-host` on its built-in synth, sampler and hosted-plugin
  voices; G–J filters and drive apply to the built-in synth. Pan (`6xx`), the
  sample-window commands (`7xx`/`8xx`/`9xx`/`Dxx`), and song flow (`Bxx` jumps,
  `Cxx` breaks and `Fxx` speed/tempo) are rendered by `edo-host` on notes,
  automation, timeline clips and tempo events; the Blood fallback renderer
  still ignores step effects.
- Only filtermangler insert stages and hosted effect inserts are bridged to
  the host; kijambiya filter banks and gates and sidechain ducking are kept in
  the project but not rendered. Hosted effect inserts load the plugin and its
  saved `pluginState` in edo-host renders; the Blood fallback renderer does
  not load hosted plugins. Track swing overrides, solo-safe, glide and mono
  are passed to `edo-host`; glide renders on its built-in and sampler voices and
  hosted plugins still keep their own portamento. The Blood fallback renders
  solo-safe and track swing, while glide and mono are host-only. Comb and ladder filter types fall
  back to lowpass in the Blood renderer. The saved audio patch graph is sent to
  `edo-host` when audio routing is on, and fader, send, volume, cutoff, filter
  cut and resonance automation curves are rendered; sample-window and loop
  automation lanes stay in the project (inline sample-window step commands are
  rendered).
- Audio lane takes record the default input through `edo-host --capture` on
  macOS (`--capture OUT.wav [--stop-file FILE] [--max-seconds N]`, up to ten
  minutes, mono 48 kHz 16-bit WAV) or import 16-bit PCM WAV files; punch on
  trims the captured take to the punch in/out rows and landing row, and starts
  playback at the cursor for the take. Other platforms can render and import
  but not capture yet.
- Still missing from the Blood window: sampler and keyboard-map editing beyond
  the tuning tab, track freeze and render-in-place, live MIDI-learn arming, the
  learnable shortcut editor, and chase playback (the chase switch is saved and
  editable, but notes still start independently). Follow, song/pattern loop
  toggles and live automation auto-record are not ported because Blood plays
  one-shot WAV renders. The
  eleven former Tauri windows live as modal pages in the Blood window with a
  Windows toolbar row; native plugin editors open as separate `edo-host`
  processes, and MIDI controller takes record through `edo-host --midi-take`.
  Save As has a typed file-name field and four folders instead of a native save
  dialog. Daruma Tauri and its host stay in TypeScript and Rust; Daruma B-type
  renders through `edo-host` when it is present and has its own Blood window
  with the same themes, tabs and main workflows.

The plain Blood renderer still works with no host installed. Effect commands
are read, saved and edited as data; step effects render only through `edo-host`.

The Blood 0.0.27 toolchain is needed, with `blood` on `PATH`, the Xcode
Command Line Tools (the `ui` package compiles native C and `edo-host` links
macOS frameworks), and Rust 1.92 or newer with `cargo` on `PATH` to build
`edo-host`.

```
sh scripts/build-edo-host.sh                           # edo-host for this Mac (Intel or Apple Silicon)
cd blood
blood test                                             # 101 tests
blood check && blood lint
python3 ../scripts/build-sevish-blood.py               # regenerate the 90-scale pack
python3 ../scripts/build-notations-blood.py            # regenerate notations and systems
blood build darumaz.gui.main -o ../darumaz             # native Daruma B-type window
blood build darumaz.main -o ../darumaz-cli             # command-line core
../darumaz-cli tune 31                                 # one octave of 31-EDO
../darumaz-cli tunings                                 # all 90 Sevish scales
../darumaz-cli tunings --category "World Scales"       # one pack category
../darumaz-cli kbms                                    # the 9 Sevish .kbm maps
../darumaz-cli tune --scale "10 ED3"                   # play a Sevish scale
../darumaz-cli tune --scale "Chopi Xylophone" --kbm "7 on white"
../darumaz-cli tune --scl myscale.scl                  # any Scala .scl file
../darumaz-cli tune --scale "10 ED3" --notation jianpu # any of the 21 notations
../darumaz-cli scl "Porcupine[7]" porc.scl             # export a scale as .scl
../darumaz-cli kbm "Chopi Xylophone" chopi.kbm         # export a map as .kbm
../darumaz-cli chords --edo 31 --root 124              # Chordomat readouts
../darumaz-cli spiral 12 --keys                        # Snail Keys
../darumaz-cli demo song.drmi --scale "10 EDphi"       # demo project in a scale
../darumaz-cli chord song.drmi out.drmi --shape maj7 --pattern 0 --row 2 --track 1 --length 2
../darumaz-cli inspect song.drmi                      # project summary
../darumaz-cli render song.drmi song.wav --seconds 0   # 0 renders the whole order
../darumaz-cli render song.drmi song.wav --engine host # full edo-host engine
../darumaz-cli render song.drmi stem.wav --track 1     # one track as a stem
```

From the repository root, `bun run blood:test`, `bun run blood:check`,
`bun run blood:run` (opens the window), `bun run blood:build` (native app) and
`bun run blood:cli` (command-line core) call the same tool.

The separate `darumaz` repository is a mirror of `blood/` and `native/`. It
has no committed host binary; it builds `edo-host` from source with
`build-edo-host.sh`. Run the sync script with the path to its checkout:

```
python3 scripts/sync-darumaz.py ../darumaz        # copy canonical files to the mirror
python3 scripts/sync-darumaz.py --check ../darumaz # fail if the mirror has drifted
python3 scripts/sync-darumaz.py --push ../darumaz  # sync, commit and push
```

`bun run blood:sync` and `bun run blood:sync:check` run the same scripts without
a path; they use `DARUMAZ_REPO` or the sibling `../darumaz` checkout. The mirror
docs, example project and ignore file live in `packaging/darumaz/`.

Daruma B-type uses its own redesigned app icon in a bold sumi-ink daruma print style:
a round red shell with a heavy ink outline, a cream face plate, thick arched
brows, a curled moustache, gold whisker fans and a brushed dream kanji (夢) on
the chest. The first eye is painted in ink on the doll's left (viewer's right)
and the viewer's-left socket stays blank ivory. It keeps the Daruma eye centres,
egg silhouette, finial, feet, macOS icon grid and no plate, so it reads apart
from the standard Daruma icon. `brand/tools/build.py` writes `brand/Darumaz.icns`,
`brand/Darumaz.ico` and `brand/png/darumaz-icon-*.png`; `bun run app:icons`
copies the `.ico` into `blood/`, where `blood/package.blood` embeds it in the
Windows executable.

The Blood window opens with a washi-paper splash screen in the same bold red
and ink style. A brush sweeps a sumi-ink pupil and inner ring into the
viewer's-right eye while the other socket stays blank ivory; the finished doll
holds for a moment, then the tracker opens. Click anywhere or press Esc, Space
or Enter to skip it. The second eye is not painted in the
splash or in the dialogs yet.

On macOS, `sh scripts/install-blood-app.sh` (or `bun run blood:install`) builds
the native window and CLI, builds `edo-host` from source for this Mac (Intel or
Apple Silicon), installs `Daruma B-type.app` to `/Applications` with the red icon
(`Darumaz.icns`) and the built host, and copies the CLI to
`~/.local/bin/darumaz`. It also copies `edo-host` to
`~/.local/share/darumaz/edo-host` so custom-folder installs find the host;
`DARUMAZ_HOST` sets an explicit host path. When
installing to `/Applications`, it removes the old `Daruma in Blood.app` and
`daruma-blood` CLI. Pass a folder to install the app somewhere else, or set
`DARUMAZ_CLI_DEST` for the CLI (the old `BLOOD_CLI_DEST` still works). In the
mirror the same script is `sh install.sh`. The bundle is ad-hoc signed for local
use.

More detail is in `HANDOFF.md` and `docs/`.
