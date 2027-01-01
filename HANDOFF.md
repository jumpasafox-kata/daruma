# Handoff — Daruma brand + distribution

State of the visual identity and shipping layer, for whoever picks this up next.
Everything below is on disk in this folder. The log records how it arrived; the
working tree is the current state.

## What this project is

Tauri v2 desktop app, **Daruma Tauri** (`productName: Daruma Tauri`), identifier
`com.roseaudio.daruma` (`src-tauri/tauri.conf.json`). The native Rust desktop
app in `native-app/` is **Daruma Rusty**. Legacy identifiers
(`com.roseaudio.daruma`, `com.roseaudio.daruma.native`), the `daruma` and
`daruma-native` executable names, and the native release archive slugs stay for
compatibility. Frontend is TypeScript + Vite in `src/`, served on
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

### The icons are laid out on the macOS grid

Without a plate the mascot is the whole icon, so it has to fill the shape box
the Dock expects. All three bundle icons (Daruma, Daruma B-type and Daruma Rusty) now
use `ICON_BOX = (20, 20, 1004, 1004)` — a 984 px box with only 20 px of canvas
margin. This is larger than the old 824-of-1024 macOS grid box because
transparent silhouettes read small beside full-bleed rounded-square Dock tiles.
`ART_BOX` (220, 144, 804, 888 — egg plus antenna) and `RUSTY_ART_BOX`
(36, 24, 988, 994 — the whole crab) give `icon_art()` its scale, and
`ICON_RAISE = 6.0` lifts the result slightly. The bundle icons drop the loose
ground contact shadow (`shadow=False`) so the art can sit close to the edge;
the window mascot and export marks keep their contact shadow. Measured alpha
boxes on the 1024 px PNGs: Daruma (123, 12)–(901, 1024), 76% × 99%; Daruma B-type
(117, 14)–(907, 1006), 77% × 97%; Daruma Rusty (47, 10)–(977, 994), 91% × 96%.
The Daruma solid body ends at y=1001; the faint last rows are soft filter
alpha from the original doll art. The marks are deliberately **not** on the
grid: the window mascot and the export sheets draw the doll at his own size.

### The Daruma B-type app icon

Daruma B-type (the Blood-language build, formerly named Daruma in Blood) has its own
redesigned app icon so it reads apart from Daruma, drawn from classic red daruma
toys and bold sumi-ink daruma prints: a round red shell with a heavy ink
outline, a cream face plate, thick arched brown ink brows, a curled moustache,
gold whisker fans on both lower sides, a brushed dream kanji (夢) on the chest
and a small gold finial. The first eye is painted in ink on the doll's left
(`cx="624"`, viewer's right), with an inner ink ring, a deep pupil and a star
glint; the viewer's-left socket (`cx="400"`) stays visibly blank ivory with a
recessed ring. Both eyes keep `r="112"` and their original centres. The egg silhouette, finial, feet, shared `ICON_BOX` grid and no-plate rule stay
shared with Daruma. In `build.py`, the `DARUMAZ` theme (`traditional`) selects
`darumaz_eye` and `darumaz_bot`; the standard Daruma icon and its measured
colours are unchanged, and `main()` asserts one blank socket, one painted eye
and both eye markers in `darumaz-icon.svg`. `darumaz_bot` still handles
`closed` (both ivory), `idle`/`playing` (first eye only) and `achieved` (both
painted) for later work; only the idle icon is generated now.

### The Daruma Rusty app icon and start screen

Daruma Rusty uses a crab-shaped daruma doll to honour the tradition of rust: an
oxidised copper-orange iron carapace and claws, verdigris-green patina pincers,
arms and four jointed legs per side, eye stalks, a cream daruma face plate,
heavy iron brows, a curled moustache and a patina crab mouth. The first eye is
painted in ember rust on the doll's left (the viewer's right, `cx=630`); the
viewer's-left socket (`cx=394`) stays blank ivory. `build.py` defines the
`RUSTY` theme, `RUSTY_BODY`, `RUSTY_ART_BOX`, `_limb`, `rusty_eye` and
`rusty_bot`, and writes `brand/daruma-rusty-icon.svg`, the 16–1024 PNG ladder
`brand/png/daruma-rusty-icon-*.png`, `brand/DarumaRusty.icns`,
`brand/DarumaRusty.ico` and `brand/daruma-rusty-preview.html` (hero, ladder and a
Dock strip with all three icons). `main()` asserts one blank socket and one
painted eye in the Rusty SVG. `scripts/install-native-app.sh` copies
`brand/DarumaRusty.icns` into `Daruma Rusty.app/Contents/Resources/icon.icns`;
the bundle icon has no plate.

The native start screen (`welcome_overlay` in `native-app/src/app/panels.rs`)
is also the Daruma Rusty splash. A warm iron/parchment hero band holds a large
218 pt crab painted by `native-app/src/app/rusty_art.rs` (the same design as
the icon, inside a rust halo with a patina ring and eight rivets), the
WELCOME TO / DARUMA RUSTY title and the three start cards below. The top-bar
mascot calls the same painter at 38 pt. Existing translations, Close/Esc and
the unsaved-discard behaviour are unchanged.

`build.py` writes `brand/darumaz-icon.svg`, the 16–1024 PNG ladder
`brand/png/darumaz-icon-*.png`, `brand/Darumaz.icns`,
`brand/Darumaz.ico` and `brand/darumaz-preview.html` (both icons side by
side). All three app icons share the larger `ICON_BOX` (20, 20, 1004, 1004) so
they fill the Dock tile. `sync-icons.sh` copies `Darumaz.ico` to `blood/darumaz.ico`, which
`blood/package.blood` names in its `windows` block for a Windows build to embed in
the executable. The mirror sync copies `brand/Darumaz.icns` and
`brand/Darumaz.ico` to the mirror's `assets/`; do not edit those copies. On macOS, `scripts/install-blood-app.sh` (`bun run blood:install`)
builds the native Blood window (`darumaz.gui.main`, using `pkg/ui`), installs
`Daruma B-type.app` to `/Applications` with `Darumaz.icns` and bundle id
`com.roseaudio.darumaz`, and copies the Blood CLI
(`darumaz.main`) to `~/.local/bin/darumaz`. It replaces the old
`Daruma in Blood.app` and `daruma-blood` CLI when installing to `/Applications`.
The old Cocoa/Terminal launcher is gone: the window is now a real native app,
so LaunchServices, Spotlight and the Dock see a normal app. The install script
needs the Xcode Command Line Tools because `pkg/ui` compiles native C. The
Windows executable has not been built here, so the embedded icon is checked on
the first Windows build.

The Blood window launches with a washi-paper splash screen (`draw_splash`,
`paint_splash_daruma` in `blood/gui.blood`). A 33 ms timer (`splash_tick`) runs
from the first window turn through a custom `ui.app.Runner` loop: over ticks 6–64
a gold-handled brush sweeps a sumi-ink pupil and inner ring into the
viewer's-right eye while the viewer's-left eye stays blank ivory; the finished
doll holds until tick 102 (about 3.4 s), then the tracker opens. Clicking
anywhere or pressing Esc, Space or Enter sends `SplashSkip`. The splash uses
only canvas strokes, discs and a small rounded-rect helper (no image widget),
draws the same red daruma, cream face plate, brows, moustache, gold whisker
fans and chest kanji as the icon at a 0.54 scale about the eye line, keeps the
same eye centres and radius as the icon, and does not paint a second eye; the
export and save dialogs are unchanged and still keep their second-eye behaviour
for a later pass.

Daruma B-type's Blood code has one home: `blood/` in this repository, and the
`edo-host` source has one home in `native/` here. The public repository
<https://github.com/jumpasafox-kata/darumaz> is a generated mirror, not a second
home. Edit this repository, then run `bun run blood:sync`
(`python3 scripts/sync-darumaz.py [--check|--push] [target]`) to copy `blood/`,
`native/` and `scripts/build-edo-host.sh` as `build-edo-host.sh`, the red icons
as `assets/Darumaz.icns` and `assets/Darumaz.ico`, the shared
`scripts/install-blood-app.sh` as `install.sh`, `examples/demo-31edo.drmi`, the
LICENSE and the mirror docs in `packaging/darumaz/` into a checkout of the
mirror. `bun run blood:sync:check` fails if the mirror has drifted. The mirror
does not commit an `edo-host` binary or need an installed Daruma Tauri app: it builds
`native/target/release/edo-host` from source with `sh build-edo-host.sh` on
Intel or Apple Silicon, and `install.sh` calls that script and bundles the
result. Building and installing from source needs Rust 1.92 or newer with
`cargo` on PATH, in addition to Blood and the Xcode Command Line Tools. The
installer also copies `edo-host` to `~/.local/share/darumaz/edo-host` for
custom-folder app and CLI use; `blood/host.blood` checks `DARUMAZ_HOST`, then
local source builds, then that per-user copy, then the app bundles. The
Blood window has ten tabs: Pattern, Scroll (vertical interactive canvas piano
roll: clickable keyboard header, track chips, beat/octave guides, note and chord
bars with faint inactive tracks, click/drag write and gate sizing, bar move and
edge resize (top moves the head, bottom sizes the gate), Option-click attack,
Shift-click erase and right-drag or Shift-drag sweep erase, Cmd-click multi-select,
wheel row scroll, Shift-wheel pitch octave, Cmd-wheel zoom, scrollbar, Delete,
Option+Up/Down transpose and Cmd+A; the same geometry and edit rules live in
`blood/scroll.blood`), Arranger (order list with
move/remove per slot, timeline canvas with clip/video/tempo lanes, clip gain
controls and tempo lane; video lane shows the clip block from `startRow` for
its duration with a preview head, plus video load/relink/remove, start row
(±4 or at cursor), offset (±0.1 s), reference audio switch and an ffmpeg frame
preview at the cursor or clicked row), Mixer (master, track
faders/pan/mute/solo, four sends, VCA assignment, voices, per-track swing
override, solo-safe, returns with gain/pan/cutoff/resonance, VCAs and audio
lanes), Chords, Snail, Tuning, Sound (instrument list with
New/Duplicate/Remove, oscillator vs sample source, eight legacy waves, 24
Plaits engines and seven macros, ADSR/filter/gain/pan, FM, glide and mono, 15
vector shapes with per-shape parameter counts (6–10), labels, ranges, steps
and defaults, readouts for inserts/zones/plugin/mod/automation), Rhythm
(Euclid lines with pulses, steps, rotation, note, velocity and fill pattern;
seeded 5/8, 3/8, 7/16 polyrhythm) and Studio (Timing, Audio, Load, Routing,
Control, Tempo & groove, Duplicator, Score). All 79 Daruma themes (12 Daruma,
67 Renoise) are in `blood/themes.blood`; the chosen theme saves in
`~/Daruma B-type.theme`. Four windows open from the toolbar: Preferences (theme
picker, palette swatch, engine/host status, side-panel restore), Guide (seven
workflow steps and a quick reference), Piano Keys (two tuning octaves, octave,
velocity, shared REC and Length, Root controls, Hold, Clear, Write held chord,
click to write) and Export (project summary, paths, Save/Render/Play). The
Chordomat window is a 904x660 floating picker: a 480x480 canvas wheel of 19
slots (17 shapes, empty `scl` scale chord, and no-chord slot) with slot and
centre Lissajous figures, HOLD, REC and FIT chips, full interval/ratio/mood
readout, Root/Voice/Voicing/Length controls, Save voicing and Library buttons.
Hovering a slot for 240 ms auditions a rendered one-chord clip via `edo-host` +
`afplay` (fallback Blood renderer); Hold latches the slot and replays a 6.5 s
clip; REC with playback records the rested chord at the transport playhead
(using song tempo/order through `pattern_playhead_at`) without moving the
cursor; click writes at the cursor and advances the row (undo snapshots cover
both); arrows step slots while Chordomat is the front picker; Enter writes; Esc
closes it when it is in front. The Chord library modal saves voicings (including
custom cents shapes with inversion and spread), builds progressions with 13
common per-step root motions (`chords.motion_choices`, `root_for_motion`,
`progression_roots`, ported from Rust), saves/loads/removes progressions and
writes them two ways: Write to pattern puts each step on the following rows from
the cursor on the selected track, and Add copies to order/Rust `place_progression`
appends one copied pattern per step (chord at row 0) and appends each copy to
the order. Both writes take one undo snapshot. `~/Daruma B-type.chords` uses v2 lines
`V|shape|root|inv|open|escapedLabel|cents`, `P|escapedName` and
`S|prog|shape|root|inv|open|escapedLabel|cents|motion` (labels keep UTF-8;
only `%`, `|`, CR and LF are percent-escaped); old
`shape|root|inversion|open|label` lines still load, and shape 18 is the `scl`
scale-chord sentinel while 19 marks custom cents.
The Instrument panel has its own `blood/voicefig.blood` module: short engine
tags, readouts, wavetable bank/row names, scan mapping, and canvas painters for
all 24 engine figures and all 15 vector figures (each inside the 256-stroke
budget, checked by unit tests). Engine 13 draws the real Plaits wavetable
frames from `blood/wavetable_data.blood`, generated by
`scripts/wavetable-data.py` (192 frames x 128 i16 samples; bank D uses the
native x101 frame permutation). `blood/vectorfig.blood` ports the fifteen
native vector shape formulas from `native/src/vector.rs`; the vector painter
samples one phase cycle at a fixed clock (0.42 s, drive 0.2) and joins the
points, so live clock motion and Butterfly's Whiny/Pitch phase gate are not
animated; Nyquist raises its point count with the scan rate inside the stroke
budget. Tests check wavetable sample values and default-frame parity for all
fifteen shapes against native output. The wavetable figure draws Timbre across
and Morph up/down (matching native `voicefig.rs`), while a drag on the figure
sets Morph from X and Timbre from Y. The Sound tab has a Wave / model window (modal
18) with 24 Plaits engines, 15 vector figures and 8 legacy waves; selecting an
engine stores its model and clears a vector, selecting a vector loads that
shape's defaults and keeps the stored model, and a legacy wave clears both
(`set_instrument_engine`, `set_instrument_vector_shape`,
`set_instrument_model_macro` in `song.blood`). The Sound tab draws the current
engine figure with engine tag, readout and H/T/M footer, or the vector figure
when a vector is stored; on engine 13 (wavetable) dragging across the figure
sets Morph (X) and Timbre (Y) with one undo snapshot per drag
(`VoiceScan`/`VoiceScanEnd`). The instrument header renames inline
(`set_instrument_name`); consecutive edits stay in one undo step until another
action, a different instrument, or a two-second pause opens a new one
(`apply_instrument_rename`). A hosted plugin switches the Sound tab to a Plugin
sound-source card (Plugin window, Parameters, Change plugin, Internal synth,
gain and pan) and the header chip reads PLUGIN.
The FX tab editors live in `song.blood` (`HostedInsert`, `hosted_inserts`,
`add_hosted_insert`, `remove_hosted_insert`, `move_hosted_insert`,
`set_hosted_insert_on`, `set_hosted_insert_active`, `set_hosted_insert_state`,
capped at `MAX_INSERT_PLUGINS = 4`). Insert devices are stored in the
instrument raw `fx` list as `kind: plugin` objects with `pluginId`,
`pluginName`, `uid`, `on` (bypass), `active` (loaded) and optional
`pluginState`; reorder swaps with the nearest hosted plugin device so filters
and sidechain devices keep their positions. The FX tab shows each slot card
with ON/OFF, Up, Down, Bypass, Remove, Window and Params. Params opens modal 11
in insert mode (`param_fx_slot = slot`): Reload parameters (`ParamReload`)
reads that insert's list, Value -2% / +2% writes the host state back through
`set_hosted_insert_state`, and Open native editor targets the insert
(`FxInsertEditor`). The sheet title names the FX slot and plugin; opening
modal 11 through `OpenModal` resets `param_fx_slot` to -1 for the instrument
target. The card
also has + Effect… which opens modal 10 in effect mode
(`plugin_mode = 1`) with effect-only filtering and Add to FX chain. Both
browser modes filter by name, maker and format (not plugin id) and have AU,
CLAP, VST3, VST2, LADSPA format chips (`plugin_matches_browser`); opening the
window resets the filter, format, selection and message for its mode.
`first_plugin_visible` returns `list.len()` when no row matches, so no hidden
row is selected or added. `PluginAssign` also checks visibility, the add
button fades when nothing matches or the chain is full, and `OpenPluginMode`
refuses to open effect mode at 4/4. `fx_msg` clears when the instrument or
project changes. Undo and Redo reload an open parameter sheet so its values
match the restored state. The host script emits `fxins` (with saved
state) and `fxbypass` messages for up to four active inserts, and
`native/src/main.rs` handles both in `run_message` so offline edo-host renders
load the chain.
The toolbar has Undo and Redo over the last 50 song and Euclid edits; opening a
project or starting a new demo clears the history, and non-editing messages
skip history.

Snail Keys and Piano Keys are connected to Chordomat through shared state in
`blood/gui.blood`: one `picker_rec` flag (REC writes only when armed and the
transport plays on the selected pattern; stopped REC writes nothing), one root,
one `chord_len`, and linked shape matching through `chords.held_chord_match`
(ported from Rust's max-voice, `class_distance` and 60/12-cent tolerance rules).
Snail Keys is the curved spiral on a canvas (up to three laps, capped at 96
keys), with clickable keys that set the shared root and write a note (or toggle
held keys while HOLD is on), hover dwell recording at the playhead with REC,
Shift+Return held-key toggle, Return commit at the cursor, amber lap-start dots,
Root/Length controls, a held-chord name + signature + open-in-Chordomat card
and keys lit from Chordomat and Piano Keys. Piano Keys draws two octaves with
hover marks, linked-key wash, held-chord markers/name/open-in-Chordomat card,
shared Root/Length/REC/HOLD controls, click-to-write at the cursor or playhead,
and Write held chord at the cursor. Keys selected in Snail Keys or Piano Keys
name the shape rung by Chordomat's dashed linked ring. Opening the second of
Chordomat and Snail Keys, or pressing FIT, tiles them with the ported Rust
`tile_picker_pair` rule (side by side, stacked, or opposite edges with Snail
Keys 44 px lower). Transport playback ticks every 40 ms and advances `play_row`
through the order with wall-clock time; pickers show the playhead target,
and REC writes read `Clock.now()` at the moment of the write and push undo
snapshots for both `ChordTick` and `SnailTick` writes.
Side panels fold like the main app: Chords shapes, Tuning
library and Sound instrument list on the left, Pattern Inspector, Scroll Track
instrument and Snail Key info on the right. The Tuning tab holds a
127-tuning library: 22 EDO presets, 7 historic
systems, 8 maqamat and all 90 scales and 9 keyboard maps of Sevish's Tunings
Pack v1.1, embedded as `.scl`/`.kbm` text and generated into `blood/sevish.blood`
by `scripts/build-sevish-blood.py`. All 21 Daruma notations and the historic
tuning systems come from `src/tuning.ts` via `scripts/build-notations-blood.py`.
Effect commands (`fx` on each cell) are read, saved and editable as presets in
Tracker, and `edo-host` renders arpeggio, pitch slides, detune, vibrato, volume
slides, A, fades and G–J filters/drive (filters/drive on the built-in synth).
Pan, sample-window and song-flow commands stay in the project, and the Blood
fallback renderer still ignores step effects. Full projects keep every
Tauri field across a save (samples, zones, clips, audio lanes, video, plugin
slots and state, vector shapes, Plaits models, modulation, VCA data and extra
fx), and Sound edits model/vector/source data in that raw tree. When `edo-host`
is found (built from source by `scripts/build-edo-host.sh` or the mirror's
`build-edo-host.sh` at `native/target/release`, or bundled in `Daruma B-type.app` by
`scripts/install-blood-app.sh`), Render WAV, Play and
`darumaz render --engine host` build a host script and render through
the real engine: Plaits voices, vector shapes, samples and zones, clips on
lanes 17/18/19, hosted AU/CLAP/VST3 plugins with saved state, modulation,
filtermangler inserts, returns and VCA gains. Without the host the Blood
renderer stays as the fallback. The former Tauri windows are modal pages in the Blood window with a
Windows toolbar row: tuning editor with Scala export and Drift list, Save As,
Help, MIDI take (record through `edo-host --midi-take`, import and export),
plugin manager, parameter sheet, PolyMetatron generator, chord library,
automation canvas (drag to draw, also inline in the Sound tab for the selected voice and pattern) and native plugin editors (separate
`edo-host --editor` windows). Audio lanes record the default input through
`edo-host --capture` (macOS HAL input AudioUnit, mono 16-bit WAV, stop file and
ten-minute cap), import 16-bit PCM WAV, punch-trim captured takes to the lane's
in/out rows (starting playback at the cursor), and edit clips (start, length,
gain, pitch, stretch, mode, grain, trim, fades, crossfade, sample, lane,
normalize, duplicate, remove) in the Blood
window; clip creation/trimming, duplicator stack editing, the chase switch, MIDI
import/export and SVG/PDF score export are also there. Studio Routing audio
edges, duplicator stacks and fader/send/volume/filter automation reach
`edo-host`. The Blood window now has editable title, pattern-name, Save As and transport
fields, a compact Pattern header and action rows, block selection/clipboard,
a folded More drawer for block transforms and row edits, the left rail Order
card with slot move/remove, and fixed keyboard shortcuts.
Still absent: live MIDI-learn arming, the learnable shortcut editor,
follow/loop toggles and live automation auto-record (playback is one-shot),
chase playback, and sample-window/loop automation rendering. Pattern automation curves render for
fader, send, volume, cutoff, filter cut and resonance. Video is kept, listed by `inspect` and drawn in Arranger
where it can be loaded, relinked, removed, moved, trimmed and previewed as a
frame through ffmpeg/ffprobe, but the Blood window does not play video or its
reference audio during transport; kijambiya/sidechain/plugin fx, audio routing and automation lanes
are not all rendered yet. Pattern automation curves are
preserved across save/load, copied by pattern duplicate, drawn and edited in
the Sound tab and Automation window, and rendered by edo-host. Track swing overrides, solo-safe,
glide and mono are passed to `edo-host`; glide renders on its built-in and sampler voices, while
hosted plugins keep their own portamento. The Blood fallback renders solo-safe and track swing,
while glide and mono are host-only. The `blood test` suite
has 111 tests. Nine World Scales
files list measured pitches twice; `parse_scl` and the generated catalogue
collapse equal steps to one entry (Slendro becomes its 5 distinct pitches).

## Source of truth

`brand/tools/build.py` is the single generator. The SVGs and PNGs are output — edit
the Python, not the SVG.

- `EGG`, `defs(theme)` — shell, gradients, filters (form light, inner occlusion,
  brushed bezel, lens caustics, contact shadow); `DARUMA` is the warm-neutral
  palette, `DARUMAZ` the bold sumi-ink red print one
- `eye(cx, cy, r, state, painted=True, theme=DARUMA)` — bezel and glass, then the
  enamel dome or the empty socket
- `bot(state, theme=DARUMA)` — body. States: `closed`, `idle`, `playing`, `achieved`
- `icon_svg`, `mark_svg`, `MONO` — app icon (the mark, sized for a bundle), mark, menu bar
- 47 PNGs at 16–1024: 40 Daruma (marks at 512 and 128, the 128 being the one the
  app copies into `public/`) and 7 `darumaz-icon-*` for the Daruma B-type app icon;
  `Daruma.icns`, `Daruma.ico`, `Darumaz.icns`, `Darumaz.ico`,
  `brand/daruma-preview.html`, `brand/darumaz-preview.html`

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
python3 brand/tools/build.py          # ~20 s: 47 PNGs, Daruma and Blood icns/ico, preview pages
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

**Unsigned 0.1.0 build on disk (earlier release).** `brand/dist/Daruma-0.1.0.dmg` (13 MB, sha256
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
it and packages the app. The Windows installer is unsigned. Linux now has the
sidecar's two missing pieces (PulseAudio output, which PipeWire serves through
`pipewire-pulse`, and an X11 editor-window host), plus a Tauri app and a tested
`.deb`. The Linux app was launched under Xvfb with a PulseAudio null sink on arm64:
it started its bundled host, and the test plugin opened a 420x280 editor. The
x86_64 package and sidecar are built and checked; the installed app also opened
a window and connected its sidecar headlessly, and its x86_64 test plugin opened
a 420x280 editor. The x86_64 Flatpak is built and passed the same window, sidecar,
48 kHz output and 420x280 plugin-editor smoke. Audio Units and VST3 remain macOS-only.
Linux also builds a Windows host (`edo-host-wine.exe`) and runs it under Wine to
load Windows VST2 DLLs; the Engine settings switch replaces the native host with
it. That Wine path is compiled and type-checked but was not run live on this Mac.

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
- `x11::Window` — the Linux editor window host. It creates one top-level X11 window
  per editor, serves events and posted jobs on the main thread, and clears the open
  flag on `WM_DELETE_WINDOW`/`DestroyNotify`. The client message is a `WM_PROTOCOLS`
  message with `WM_DELETE_WINDOW` in `data[0]`; the frame also carries min/max size
  hints so the window manager cannot resize it away from the plugin's pixels. On
  Wayland it runs through XWayland. The X11 unit test opens, resizes, sends a real
  window-manager close message and checks that the frame is gone when `DISPLAY` is
  set.

`native/` is a cargo workspace with `platform` as a member, so `cargo test` there
runs both suites (the platform tests, then the sidecar's) with one lock file and one
target directory. `edo-host --clap-paths` prints the roots the scan reads, including
`EDO_CLAP_DIRS`; `--clap-scan` prints them to stderr before the list.

On Linux, `attach_editor` hands `clap.gui` the host window's XID. CLAP 1.2's x11
member of `clap_window` is a one-word `unsigned long` window id, not a display and
window pair; the plugin opens its own display. The host window comes from
`native/platform/src/x11.rs`, and the editor wrapper is
`native/src/editor_linux.rs`. X11 is the plugin window API even on Wayland: the
session's XWayland server supplies the display.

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

Windows and Linux host CLAP **in process** by default. A sandboxed plugin's editor
cannot be embedded, and an editor is the point of the port; `DARUMA_SANDBOX=1` opts
back into the out-of-process host, at the cost of the plugin window (the parameter
sheet still works). macOS keeps its sandbox-by-default rule and `DARUMA_INPROC=1`.

`main.rs` is one file for all three platforms now: the CoreAudio callback, the
WASAPI thread and the PulseAudio thread call the same `render_block`. `scan_all`
adds Audio Units and VST3 only on macOS and VST2 (`native/src/vst2.rs`) only on
Windows; the Linux app runs that Windows host under Wine instead. Audio Units and
VST3 are `cfg`-gated out of the Windows and Linux builds, and the `Plugin` enum has
no variants for them there, so no match can accidentally reach one. VST2 is
`cfg`-gated to Windows and compiled for tests elsewhere. The shared scan and
parameter types moved to `native/src/info.rs`.

Linux Wine VST2 mode: `scripts/sidecar.mjs` cross-builds the Windows host with
`x86_64-pc-windows-gnu` (needs `gcc-mingw-w64-x86-64`) into
`src-tauri/binaries/edo-host-wine.exe-<linux-triple>`, which Tauri installs as
`/usr/bin/edo-host-wine.exe`; `src-tauri/tauri.linux.conf.json` lists it as an
external binary and recommends `wine`. `spawn_host` runs `wine` (or `wine64`) on
it with `DARUMA_WINE_HOST=1` and `DARUMA_LINUX_HOME=$HOME`, sets
`PR_SET_PDEATHSIG` so it stops with Daruma, and omits `--watch-parent` because a
Windows PID would not match the Linux parent. `host_arch` accepts `wine`/`native`
on Linux and saves a successful choice in `${XDG_CONFIG_HOME:-~/.config}/daruma/host-backend`;
`setup` reads it so the next launch starts the same host (and falls back to the
Linux host for that launch if Wine or the helper is gone). The page's Engine
settings shows the switch; hello sends `platform` and `backend`. Opening or
restoring a song whose instrument or live insert uses a `vst2:` plugin makes the
page switch the native Linux host to Wine before restoring the song, and that
choice is saved too. VST2 roots also cover the Linux VST folders through Wine's `Z:` drive;
Windows VST2 ABI, callback, parameters, chunks and editor attachment live in
`native/src/vst2.rs`. VST2 editor windows also get a 16 ms Win32 editor-thread
timer that calls `effEditIdle` and applies `audioMasterSizeWindow` resizes there,
without taking the audio gate. The timer uses a task-safe `Vst2EditorHandle`
(`Arc<Vst2Shared>` plus an effect mutex), so idle ticks do not need the engine
lock and stop cleanly before close or plugin drop.

### The Linux sidecar

- `native/src/pulse.rs` — PulseAudio output through `libpulse-simple`, loaded at
  runtime so a missing library gives a message rather than a linker failure. It asks
  for 48 kHz stereo float in 20 ms blocks; the server resamples to the device. A
  PipeWire desktop serves the same socket through `pipewire-pulse`; a Flatpak must
  expose it with `--socket=pulseaudio`.
- `native/src/editor_linux.rs` + `native/platform/src/x11.rs` — one X11 window per
  editor, parented through `clap.gui`'s `x11` API. The X11 loop owns the display and
  runs on the process main thread, so plugin GUI calls are on the thread CLAP calls
  main. A user close sets the liveness flag on `WM_DELETE_WINDOW`; the IPC thread
  detaches the GUI and then destroys the frame.
- `native/tests/fixtures/daruma-test-plugin.c` — a minimal CLAP instrument with an
  X11 editor, used for the end-to-end test. It is not built by Cargo and is not
  shipped; build it with `scripts/clap-fixture.sh`, which pins the CLAP 1.2.10
  headers.

The Linux host was tested in an aarch64 container with Rust 1.92, Xvfb and a
PulseAudio null sink. `cargo test` passed all 178 tests. The live run produced a
48 kHz float32 sink input and a 1.55 s 440 Hz note in the `--record` WAV. The test
plugin opened a 420x280 host window with a 420x280 X11 child, and both disappeared
on close. The container had no `/dev/snd`, so MIDI was unavailable, as expected.

The x86_64 sidecar was cross-built and run in an amd64 Debian 12 container. It
printed its help and CLAP roots and exited 0. The installed x86_64 app was also
launched under Xvfb with a PulseAudio null sink: it opened a window, connected
its sidecar and opened the 48 kHz output.

Reproduce the window half on a Linux machine with a display. The sidecar needs
`libx11-dev` and `libasound2-dev` at build time (midir uses ALSA for MIDI), and
`libpulse-simple` at runtime:

```
cc -shared -fPIC -I<clap>/include -o /tmp/plugins/daruma-test.clap \
  native/tests/fixtures/daruma-test-plugin.c -lX11
cd native && DISPLAY=:98 cargo test
```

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
  behind the window) and logs to `%LOCALAPPDATA%\Daruma Tauri\logs\host.log` instead of
  `~/Library/Logs/Daruma Tauri`.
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
single-instance file opens (a second launch starts a second app), and VST3. Audio
Units stay macOS-only.

### The Linux app shell

`src-tauri/tauri.linux.conf.json` gives Linux a native decorated, maximized window;
the shared macOS overlay titlebar is not used there. It replaces the macOS bundle
target with `deb`, uses the PNG icon set, drops the macOS `.icns` resources, sets
the Debian section to `sound`, declares the sidecar's runtime libraries
(`libpulse0`, `libx11-6`, `libasound2`), lists `binaries/edo-host` and
`binaries/edo-host-wine.exe` as external binaries, and recommends `wine`. Tauri
adds the WebKit and GTK dependencies. The Linux menu omits Hide and Hide Others,
which have no Linux equivalent.

`rust-toolchain.toml` pins Rust 1.92, the version the current Tauri 2.13 crates
require, and installs rustfmt and clippy. `bun run app:build:linux` syncs the icons
and sidecar and builds the `.deb`. The AppImage is not configured until it has a
tested build.

`bun run app:build:linux` completed the full frontend build, sidecar sync and
`.deb` build (6.22 MiB, no `.icns`). The extracted app launched its own `edo-host`;
the host reported `audio running: 48000 Hz (CLAP hosting, PulseAudio/PipeWire
output)`. Its plugin loader listed the test plugin; selecting it loaded the plugin,
and the instrument's **Plugin window** button opened a 420x280 X11 editor (parent
and child both 420x280). The `.deb` contains `usr/bin/daruma`, `usr/bin/edo-host`,
the desktop file and the icon set. Shell tests: 7 passed. Native tests: 178 passed.

`.github/workflows/linux.yml` builds and tests both architectures in one matrix:
the `ubuntu-24.04` job builds and smokes the x86_64 `.deb` and Flatpak, and the
`ubuntu-24.04-arm` job does the same for arm64. Each job builds with
`bun run app:build:linux`, then runs `bun run app:check:linux`. The check
(`scripts/check-linux-package.sh`) verifies the Debian fields, both ELF binaries,
the Windows host PE file and the `wine` recommendation, Tauri/WebKit and
ALSA/X11 linkage, the asset plugin, the desktop entry, the icons, and the
sidecar's `--help` and `--clap-paths`. The workflow then installs
the `.deb` and runs `bun run app:smoke:linux`, which starts Xvfb, openbox and a
PulseAudio null sink, launches `daruma`, and requires a Daruma window, `client
connected` in the host log, a 48 kHz sink input, and the fixture's 420x280
plugin editor. It next builds the Flatpak for the runner's architecture,
installs the bundle and runs `bun run app:smoke:flatpak` with the same checks
inside the sandbox. On Ubuntu 24.04 the workflow first lifts AppArmor's
unprivileged-user-namespace restriction so Flatpak's `bwrap` can start. Shell
and native tests run after it. The upload includes the `.deb` and the
`.flatpak`.

Both smokes now automate the plugin editor. `scripts/clap-fixture.sh` builds
`native/tests/fixtures/daruma-test-plugin.c` against CLAP 1.2.10's headers,
pinned to commit `195b42a004144fab0b3cf95e9c067187d15365b7` with a recorded
sha256 (`30f68830…b179cca`); the archive is cached in
`native/target/clap-headers` and by `actions/cache` on CI. The fixture is put on
`CLAP_PATH` for the `.deb`, and in `~/.cache/daruma-smoke/plugins` named with
`flatpak run --env=CLAP_PATH=` for the Flatpak, so neither test writes `~/.clap`.
`scripts/plugin-editor-smoke.sh` then takes the user's path: it waits out the
launch splash and the welcome sheet, opens the plugin browser with Ctrl+P, types
the exact name and presses Enter to load the row (the attempt repeats up to
three times, because a sandboxed first run can deliver the browser late), and
clicks the dock's **Plugin window** button. It requires `loaded 'Daruma Linux Test' into
instrument 0`, reads the frame id from `editor view: x11 window …`, and polls
`xwininfo` until the frame is 420x280 and `IsViewable`; the 48 kHz sink input
must still exist with the editor up. It closes the editor with the openbox
title-bar button and requires `editor closed by user`. Both smokes start openbox
for that title bar and close path, and CI installs it. The click points (the
dock button at 344,552 and the loader's search field at 690,458 on the
1600x1000 screen) are the points the x86_64 and arm64 runs measured. Measured
in the x86_64 container: `smoke-linux-app: PASS (window
4194307, sidecar connected, 48 kHz output, 420x280 plugin editor)` and
`smoke-flatpak-app: PASS (window 4194308, sidecar connected, 48 kHz output,
420x280 plugin editor)`. Measured in the native arm64 container:
`smoke-linux-app: PASS (window 4194307, sidecar connected, 48 kHz output,
420x280 plugin editor)` against `Daruma_0.1.0_arm64.deb`, and
`smoke-flatpak-app: PASS (window 4194308, sidecar connected, 48 kHz output,
420x280 plugin editor)` against `Daruma-0.1.0-aarch64.flatpak`. Each passed on
two consecutive runs. The arm64 container runs as root without
`CAP_SYS_ADMIN`, so its Flatpak run needs `podman exec --privileged` for bwrap
to create namespaces; that is a container limit, not an app requirement. The
Flatpak smoke now starts a command in the sandbox first, so that failure names
bwrap and CAP_SYS_ADMIN instead of an empty app log.

The x86_64 package was also cross-built on this arm64 Mac (Zig 0.13 and a
Debian 12 amd64 sysroot, with `--runner cargo-zigbuild`) to
`src-tauri/target/release/bundle/deb/Daruma_0.1.0_amd64.deb` (6.1 MiB, sha256
`2bfd9d74ad10225f633d161d0414a55bf6e7a080c9cb53bb9eedb1d220e9b6bc`). The check
passed on it inside an amd64 Debian 12 container, including the sidecar run.
The installed app opened a window, connected its sidecar and opened the 48 kHz
output there. In the same container I built the fixture plugin for x86_64 with
the official CLAP headers, put it in `~/.clap`, and ran the app under Xvfb with
openbox and a PulseAudio null sink. The **Plugins…** browser loaded “Daruma Linux
Test”, and the **Plugin window** button requested its editor. The host first
reported a 760x520 client while the frame settled, then its 3-second report and
`xwininfo` showed a 420x280 frame with a 420x280 child; the status line read
“Daruma Linux Test window open (420×280)”. No persistent application defect was exposed.
The workflow has not run in this checkout because there is no GitHub remote; the
local x86_64 and arm64 `.deb` and Flatpak smokes are the measured app results.

### The Linux Flatpak

`flatpak/com.roseaudio.daruma.yml` packs the same `.deb` binaries as a Flatpak
against `org.gnome.Platform//51`, which supplies GTK 3, WebKitGTK 4.1, X11,
PulseAudio and ALSA. The app gets `--share=ipc`, `--share=network`,
`--socket=x11`, `--socket=pulseaudio`, `--device=dri` and `--filesystem=home`.
X11 is deliberate because CLAP editors are X11 windows; Wayland desktops use
XWayland. A clean install without `--share=network` cannot connect the page to
the sidecar: the plugin loader says “No plugins scanned yet — the native host
is not connected” while the host logs `ws://127.0.0.1:8767` and listens. With
the permission the page connects and scans. The Flatpak sees CLAP plugins under
`~/.clap` only; the host's `/usr/lib/clap` paths are the runtime's directories,
so plugins installed for the desktop must be copied into the home folder.

`bun run app:build:flatpak` (`scripts/build-flatpak.sh`) stages `daruma`,
`edo-host`, `edo-host-wine.exe`, `libgsttauriasset.so` and the 512 px icon from the `.deb` and
`src-tauri/icons/icon.png`. It chooses the Flatpak architecture with
`FLATPAK_ARCH` or `flatpak --default-arch`, maps it to the Debian name (`amd64`
for `x86_64`, `arm64` for `aarch64`), and requires the matching `.deb` version
and architecture. `flatpak-builder` only builds for a host-compatible
architecture, so the x86_64 bundle is built on x86_64 (the CI runner), not
cross-built on this arm64 Mac. `FLATPAK_DEB` names a specific `.deb`;
`FLATPAK_BUILD_DIR`, `FLATPAK_STATE_DIR` and `FLATPAK_REPO` move the scratch
directories, and the state and build directories must share a filesystem.

The script builds with `flatpak-builder`, then finishes and exports with
Flatpak's own tools. The builder from Debian 12 (1.2.3) stops on GNOME 51's
missing `appstream-compose`; `flatpak build-finish` and `flatpak build-export`
do not need it, so `flatpak info` shows no Name or Summary. Build the `.deb`
first with `bun run app:build:linux`; the Flatpak script needs `flatpak`,
`flatpak-builder`, `eu-strip` (from `elfutils`) and `dpkg-deb`. The outputs are
`flatpak/Daruma-0.1.0-aarch64.flatpak` and
`flatpak/Daruma-0.1.0-x86_64.flatpak` (4.4 MiB each; 13.2 MiB and 12.5 MiB
installed). The x86_64 bundle's sha256 is
`434e1c4710abd55eb9b16f5a5854fbab30e37f50971232c7334037654647ffbb`.

Tested in the aarch64 container with Xvfb and a PulseAudio null sink: the
installed bundle started `/app/bin/edo-host`, the host reported 48 kHz stereo,
and PulseAudio showed a float32 48 kHz sink input. The UI listed “Daruma Linux
Test” from `~/.clap`, loaded it, and **Plugin window** opened a 420x280 X11
parent with a 420x280 child. The final bundle was reinstalled from the
`.flatpak` file and the path repeated. `flatpak info --show-permissions`
reports `shared=network;ipc` and the expected sockets, DRI device and home
access.

The x86_64 bundle was built and smoke-tested in an amd64 Debian 12 container:
window `2097153`, `client connected` in the host log, and a float32 48 kHz sink
input; the installed ref is `app/com.roseaudio.daruma/x86_64/stable` at 12.5 MiB.
The same installed bundle then ran under Xvfb with openbox and a temporary
sandbox home containing the x86_64 fixture in `~/.clap`. The **Plugins…** browser
loaded “Daruma Linux Test”; **Plugin window** opened a 420x280 frame with a
420x280 child. The host first reported a 760x520 client while openbox applied
the size, then `editor view 3s on ... client 420x280`; the status line read
“Daruma Linux Test window open (420×280)”. PulseAudio had a float32 48 kHz sink
input, and closing the frame logged `editor closed by user`. No persistent application
defect was exposed. That container runs under qemu-user on this arm64 Mac, which
cannot create user namespaces, so the local sandbox test used an arm64-native
`bwrap` and dropped the x86 seccomp filter to start the emulated app. The bundle
and app are x86_64; the CI runner is native x86_64 and uses the normal
bwrap/seccomp path. A first interrupted runtime
install left a zeroed `/sbin/ldconfig`; a clean reinstall fixed it before the
final pass.

Build and run the bundle with:

```
bun run app:build:linux
bun run app:build:flatpak
flatpak install --user flatpak/Daruma-0.1.0-x86_64.flatpak
flatpak run com.roseaudio.daruma
```

Use the architecture that matches the host; `app:build:flatpak` selects it. The
arm64 bundle has the same commands with `aarch64`.

The arm64 smokes use the same Xvfb `:98` screen and PulseAudio null sink as the
x86_64 ones, put the pinned fixture on `CLAP_PATH`, and set
`WEBKIT_DISABLE_COMPOSITING_MODE=1` plus `WEBKIT_DISABLE_DMABUF_RENDERER=1`
because there is no GPU. They load the fixture through the UI like the x86_64
runs; nothing writes `~/.clap`.

Still missing on Linux: the AppImage package, signing,
native Wayland editor embedding (XWayland is the supported path), native
PipeWire API (the PulseAudio protocol covers PipeWire), and audio-device
hotplug and reconnect.
VST3 stays macOS-only for now. The Flatpak is built locally but is not Flathub-ready: the
project license is proprietary, and the script skips AppStream composition.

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

The shell copies the audio host into `~/Library/Application Support/Daruma Tauri/Daruma Tauri
Host.app` (bundle `com.roseaudio.daruma.host`, `LSUIElement`) and runs it from there.
A UI process started from inside `Daruma Tauri.app` takes the enclosing bundle's identity
in LaunchServices, so an in-bundle host registers as a second "Daruma Tauri". An
AppleScript quit then terminates the host alone; the shell never sees the event and
the supervisor starts the host again. The helper has its own id, so `tell application
"Daruma Tauri"` is the shell: its `Exit` handler stops the host and the app exits. A real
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

### Intel-only plugins and the Rosetta host

On Apple silicon the audio host starts natively. Scans stay the same whichever
host runs: `native/src/arch.rs` reads a bundle's slices with `lipo -archs` and
runs its probe child as the slice the bundle carries — `/usr/bin/arch -x86_64`
under Rosetta for an Intel-only CLAP or VST3, the native `arch -arm64` for an
arm64-only bundle when the host is Rosetta — so the browser lists both kinds.
Loading an Intel-only plugin into the arm64 host fails in `dlopen` with an
architecture error. The host flags the `assign` reply (only on failure) and the
`fxins` reply with `intel: true`. The Tauri page then calls `host_arch intel`,
and `onHostRestarted` re-scans, restores the song and chains, and loads the
plugin on the Rosetta host. Daruma Rusty (`native-app/`) does the switch
itself: `host_proc.rs` stops the host by the `pid` in its `hello` reply and
starts it through `/usr/bin/arch -x86_64`; the link worker reconnects and
`sync_host_session` resends the session. `scripts/build-native-app.sh` builds
both slices and lipos `native/target/release/edo-host`, so the app bundle's host
is universal; the Rosetta probe needs that universal binary (`arch -x86_64` on
an arm64-only copy fails). An Intel-only AU still loads natively (macOS serves
it out of process) and uses the switch only for its editor, as before. Rosetta
must be installed; without it the switch refuses and the status line says so.
Measured on this Mac: Daruma Rusty `--open` with an instrument on LIRA-8's
Intel-only VST3 (`vst3:/Library/Audio/Plug-Ins/VST3/LIRA-8.vst3|…`) connected
to the arm64 host, the host failed with the wrong-architecture `dlopen` error,
the app started pid 19242 under Rosetta on 8766, the host log read
`loaded 'LIRA-8' into instrument 0`, and `vmmap` showed the Rosetta runtime.
The browser listed LIRA-8 VST3i beside the AU after the scan.

### Free Gumroad listing (0.3.1 live)

The free Gumroad listing, product ID `DX-SJOoTZgxFqtEwWcPtDQ==`, is saved in
`brand/dist/gumroad/product.json` (ignored). It started with the 0.1.0 release
on 2026-12-22. The build is unsigned (no Developer ID). The storefront art,
copy and downloaded source archive live in `brand/dist/gumroad/`:

```
python3 brand/tools/gumroad_art.py          # cover 1280x720 + square thumbnail 1024
bun run gumroad:dry                         # checks both file hashes/sizes, art and copy
bun scripts/gumroad-release.ts --replace-files # upload both files, replace the listing files, sync copy
bun scripts/gumroad-release.ts --attach-source # add the source archive, keep the DMG
bun scripts/gumroad-release.ts --sync       # sync description, summary and $0 price
bun scripts/gumroad-release.ts --publish    # sync, check assets, and publish
bun scripts/gumroad-release.ts --unpublish  # set the saved product back to draft
bun scripts/gumroad-release.ts              # creates a draft if no saved id
```

`GUMROAD_ACCESS_TOKEN` comes from Gumroad Settings → Advanced → Applications and
lives in `.env` (ignored). The listing was found already published on 2026-12-22
(0 sales) with old copy. It was set to draft, then published again on 2026-12-22
at the user's request before the GitHub Release went live. The public page is
<https://strangeloops.gumroad.com/l/daruma>. On 2026-12-22 the API reported
`published: true`, price 0, one cover, a thumbnail, and two 0.1.0 files: the
14,134,826-byte `Daruma-0.1.0.dmg` and the 22,395,527-byte
`daruma-0.1.0-source.tar.gz` (the GitHub Release asset, downloaded to
`brand/dist/gumroad/`, ignored). Gumroad's `files` parameter on
`PUT /v2/products/:id` is a full replacement: `--attach-source` keeps the DMG
by sending its existing file ID and adds the uploaded source archive URL.
`--sync` updates the description, summary and $0 price from
`brand/dist/gumroad/` and checks visible text and links, because Gumroad
reformats some HTML. `--publish` refuses when either file, the cover or the
thumbnail is missing, syncs the copy, then enables the product. Cover and
thumbnail are attached in the Gumroad editor, or through the covers/thumbnail
API with public URLs (as done on 2026-12-28; see below). For the original
0.1.0 upload the attached cover was pixel-identical to the 0.1.0
`cover-1280x720.png` at 1280x720 and the thumbnail was Gumroad's 600x600
version of `thumbnail-1024.png`; the attached DMG matched the local SHA-256 and
the source archive matched the GitHub Release SHA-256. Gumroad turns on
pay-what-you-want with a $0 minimum for a free product with no paid variants;
buyers can enter $0. The listing repeats the unsigned install steps and both
SHA-256 values. It points Windows, Linux, and checksums to GitHub Releases at
<https://github.com/jumpasafox-kata/daruma/releases> and lists the Yandex Disk
mirror. The copy was re-synced after the Gitee link was removed because the
Gitee mirror is still private.

The first 0.3.1 upload (2026-12-28): the script,
`brand/dist/gumroad/description.html`, `summary.txt`, cover and thumbnail then
targeted 0.3.1 with `Daruma-0.3.1.dmg` (14,979,233 bytes, SHA-256
`2f50315822a3529816ea8291818c77e20078713d424f361a1b6a45ecacd4bdd1`) and
`daruma-0.3.1-source.tar.gz` (55,804,154 bytes, SHA-256
`9c7556c45679339bb37cde5a4fb90ba679492b403dff53f87a300c7ab35ffce0`), saved at
the ignored paths `brand/dist/Daruma-0.3.1.dmg` and
`brand/dist/gumroad/daruma-0.3.1-source.tar.gz`; `product.json` holds the
listing ID. On 2026-12-28 `bun scripts/gumroad-release.ts --replace-files` ran
against the live product: it replaced the two 0.1.0 files with that 0.3.1 DMG
and source archive, checked that exactly those two files are attached, and
synced the 0.3.1 description, summary and $0 price. The public page
<https://strangeloops.gumroad.com/l/daruma> lists `Daruma-0.3.1.dmg` and
`daruma-0.3.1-source.tar.gz` and the 0.3.1 copy (checked 2026-12-28).

After the earlier order-step rebuild on 2026-12-28 (superseded below), `bun scripts/gumroad-release.ts
--replace-files` replaced the listing files again with the new
`Daruma-0.3.1.dmg` (14,979,818 bytes, SHA-256
`489aab185a98faf42bf447fb3a515ce47ab246d5a5814ce88816a58be664f174`) and
`daruma-0.3.1-source.tar.gz` (59,074,450 bytes, SHA-256
`75d51f75914899d40bc87f3e1b825d8ca89cf749c3e7ede178a665d6382c5b02`), and
synced the updated copy. The first call returned a Gumroad validation error
("Each files entry must reference an existing file by id ...") after the new
files were already attached; the second call saw the two new files and synced
the description, summary and $0 price. `scripts/gumroad-release.ts` now checks
the product after a failed PUT, so a replacement that applied continues to
the copy sync. The live product lists exactly those
two new files, direct downloads of both matched the new SHA-256 values, and
the public page shows the new sizes and checksums with no old ones (checked
2026-12-28).

The live cover and thumbnail were replaced through the API from the raw GitHub
URLs of the committed art at commit `d27ccf3`: `POST /products/:id/covers`
added the new cover, then `DELETE /products/:id/covers/:old_id` removed the old
0.1.0 cover and made the new cover main (`5d9579080f23d9fa9110128f32779ad8`),
and `POST /products/:id/thumbnail` set the new thumbnail
(`https://public-files.gumroad.com/1hvb9n0t5g71hwtslgpbpvjod8vp`). The live
cover now says "0.3.1 · 14 MB" and the thumbnail says "FREE · 0.3.1"
(downloaded from the public page and viewed on 2026-12-28). The live listing
was 0.1.0 before this; the 0.3.0 script/copy/art prep from 2026-12-27 was
skipped in favour of 0.3.1. The script does not upload the cover or thumbnail
through its own flow.


After the native-style UI redesign rebuild on 2026-12-28,
`bun scripts/gumroad-release.ts --replace-files` replaced the listing files
with the new `Daruma-0.3.1.dmg` (15,009,716 bytes, SHA-256
`bc0e0813370c7d99d7b78c34d15efa8161ba1f5f6d4e63e1a04d33f31944a00f`) and
`daruma-0.3.1-source.tar.gz` (64,521,395 bytes, SHA-256
`0ed2247655f191ed6c81324a7823c3c5ae9998362889b16c0e9fa14d878b02cd`), and
synced the updated copy (with the "Native-style UI redesign" bullet). Both
live Gumroad file downloads matched the new SHA-256 values, the API
description has the new sizes and checksums with no old ones, and the public
page <https://strangeloops.gumroad.com/l/daruma> shows `Daruma-0.3.1.dmg`
(15,009,716 bytes), `daruma-0.3.1-source.tar.gz` (64,521,395 bytes) and the new
checksums with no old values (checked 2026-12-28). The cover
(`5d9579080f23d9fa9110128f32779ad8`, "0.3.1 · 14 MB") and thumbnail
("FREE · 0.3.1") did not change; the new DMG is 14.31 MiB, so "14 MB" stays
correct. The script does not upload the cover or thumbnail through its own flow.

After the PolyMetatron seed-scrollbar rebuild on 2026-12-28, `bun scripts/gumroad-release.ts --replace-files` replaced the listing files again with the new `Daruma-0.3.1.dmg` (15,010,206 bytes, SHA-256 `2aa5f050f1bfd69ecc95b9c8fd753aa35d90b6a0cf7a8b0b67b183342af29ffb`) and `daruma-0.3.1-source.tar.gz` (64,523,597 bytes, SHA-256 `f13ee8136bbe5150b0c65defe0de52905bc2f9175979a30e716b4413cc739f8f`), and synced the updated copy with the "PolyMetatron seed scrollbar" bullet. Both live Gumroad downloads matched the new SHA-256 values, the API description has the new sizes and checksums with no old ones, and the public page <https://strangeloops.gumroad.com/l/daruma> shows only the new sizes and checksums (checked 2026-12-28). The cover (`5d9579080f23d9fa9110128f32779ad8`, "0.3.1 · 14 MB") and thumbnail ("FREE · 0.3.1") did not change; the new DMG is 14.31 MiB, so "14 MB" stays correct. The script does not upload the cover or thumbnail through its own flow.

### Daruma Trifecta 0.5.0 (2027-01-01)

Daruma Trifecta 0.5.0 is published on GitHub Releases at
<https://github.com/jumpasafox-kata/daruma/releases/tag/v0.5.0> (tag `v0.5.0`
at commit `e4a0253`, tag object `7edbeba`, release run `53066265450`). The 12
assets cover the complete Daruma Tauri app (macOS DMG, Windows installer, two
debs, two Flatpaks), the experimental Daruma Rusty archives for macOS arm64,
Linux x86_64 and Windows x86_64, the web archive, the source archive
(`daruma-0.5.0-source.tar.gz`, 74,450,799 bytes, SHA-256
`5c8e8c15a4180d5a7a035e482de27ccb15a737eb749aff71aea7d6cd9835b822`) and
`SHA256SUMS` (self digest
`1411d2476ca95aebc570a65c9b7b1692ecd042ab5498a8a6f6920b13bed33684`). The first
run failed both Linux smoke jobs because the window title changed to "Daruma
Tauri" while `scripts/plugin-editor-smoke.sh` searched for `^Daruma$`; the
selector now accepts `^Daruma( Tauri)?$`. `scripts/assemble-github-release.py`
now converts spaces in uploaded names to dots so `SHA256SUMS` matches the
GitHub asset names (`Daruma.Tauri_0.5.0_*`). All 12 GitHub asset digests match
`SHA256SUMS` (checked 2027-01-01).

The public source repositories are now:

- Daruma Tauri and shared source: <https://github.com/jumpasafox-kata/daruma>
  (tag `v0.5.0` at `e4a0253`; main carries the release and post-release records)
- Experimental Daruma Rusty (Rust): <https://github.com/jumpasafox-kata/daruma-rusty>
  (synced at `3ead165`; `scripts/sync-daruma-rusty.py`, templates in
  `packaging/daruma-rusty/`; standalone `sh scripts/build-native-app.sh`
  verified in a fresh clone, producing `daruma-native-0.5.0-macos-arm64.tar.gz`)
- Experimental Daruma B-type (Blood): <https://github.com/jumpasafox-kata/darumaz>
  (synced at `0a0bca3`; `scripts/sync-darumaz.py`, templates in
  `packaging/darumaz/`)

The live Gumroad listing <https://strangeloops.gumroad.com/l/daruma> was
renamed "Daruma Trifecta — Microtonal Tracker" and updated with
`bun scripts/gumroad-release.ts --replace-files` and
`--sync-art --art-base=https://raw.githubusercontent.com/jumpasafox-kata/daruma/e8604d6709b5fd8fa73b6dc7dddc9cd05a26149e/brand/dist/gumroad`.
It carries the 0.5.0 macOS DMG (15,980,405 bytes, SHA-256
`dda8077de6e94d752fec77ee9f4cc626d4f3504f34f89074a58605b9a05e546e`) and
`daruma-0.5.0-source.tar.gz` (74,450,799 bytes, SHA-256
`5c8e8c15a4180d5a7a035e482de27ccb15a737eb749aff71aea7d6cd9835b822`); both
Gumroad downloads matched those hashes. The live cover
`05fd53a7fcdeb02f0b06d3146d24315c` says "0.5.0 · 15 MB" and the thumbnail
(`https://public-files.gumroad.com/sjdzcnoxnq4vecg081yqh4i1qh6q`) says
"TRIFECTA · FREE · 0.5.0" (checked 2027-01-01). The copy names Daruma Tauri as
the most complete app, includes the disclaimer that Daruma Rusty (Rust) and
Daruma B-type (Blood) are experimental experiments, and links all three source
repositories. On 2027-01-01 the listing copy also gained the live itch.io page
link. `scripts/gumroad-release.ts` now reads the expected file sizes and
hashes from the local release files and checks that the listing copy repeats
them, and `--sync-art --art-base=URL` updates the cover and thumbnail from
public URLs. The project page was still labelled 0.3.1 at release time; it was
updated to Daruma Trifecta 0.5.0 and the web app was hosted on Vercel on
2027-01-01 (see "Project page and web app (Vercel, 0.5.0)" below).

### Project page and web app (Vercel, 0.5.0)

On 2027-01-01 the project page at <https://daruma-releases.vercel.app/> was
updated from Daruma 0.3.1 to Daruma Trifecta 0.5.0. The page now shows the
Tauri-is-most-complete note, the experimental Rusty/B-type disclaimer, the
three source repositories (`daruma`, `daruma-rusty`, `darumaz`), the optional
Gumroad listing with the 0.5.0 macOS DMG (Daruma Tauri) and 0.5.0 source
archive, the itch.io page (10 files: the six Daruma Tauri desktop builds, the
three Daruma Rusty archives and `SHA256SUMS`; web and source link to GitHub
Releases), the earlier 0.1.0 Yandex Disk mirror, and links all 12 `v0.5.0` GitHub
Release assets. It no longer links the 0.3.1 keyboard map PDF, because 0.5.0
has no PDF guide asset. The live page links the hosted web app at
<https://daruma-web-app.vercel.app/>. All six site language catalogs were
updated with the 0.5.0 labels and disclaimer.

The web app is deployed in Vercel project `strange-loops/daruma-web-app` at
<https://daruma-web-app.vercel.app/>. The first CLI deployment was
`daruma-web-1dtokhrvm-strange-loops.vercel.app`; the Git deployment from commit
`006cc87` is `daruma-web-of06yiw5l-strange-loops.vercel.app` (both 2027-01-01).
The project is Git-connected to `jumpasafox-kata/daruma` on production branch
`main`, with Root Directory `.`, framework Vite, install command `bun install`,
build command `bun run build` and Output Directory `dist`. The existing
`strange-loops/daruma-releases` project stays Git-connected with Root Directory
`brand/site`; the site update was pushed to `main` at `006cc87` and Vercel
deployed `daruma-releases-3qwfd1wk9-strange-loops.vercel.app` (6s); a later
docs-only commit redeployed the unchanged page as
`daruma-releases-9e5k7h0cl-strange-loops.vercel.app`. Pushing to `main` deploys
both projects. The hosted
web app is the static HTML interface; audio needs a local `edo-host` on port
8766 or 8767 (the live page connected to the local host and loaded the UI,
assets, fonts and 214 plugins; plugins found on 2027-01-01). Live checks on
2027-01-01: the page has 12 `v0.5.0` download links, no 0.3.1 text, no Catbox
links and no PDF guide link; all 12 assets answered anonymous range requests
(HTTP 206); all six live `i18n/*.json` catalogs matched local byte for byte;
`/README.md`, `/.env.local` and `/daruma-0.1.0-x86_64.tar.gz` returned 404. See
`brand/site/README.md` for deploy and check commands.

On 2027-01-01 the itch.io page link was added to the project page copy and
mirror cards in all six language catalogs. Vercel CLI deployments
`daruma-releases-rcmr6fl0q-strange-loops.vercel.app` and
`daruma-releases-fsyitrc15-strange-loops.vercel.app` (the latter also adds
itch.io to the page metadata; both Ready in 7s) aliased
<https://daruma-releases.vercel.app/>. Live checks: the page returned HTTP 200
with two itch.io links, 12 `v0.5.0` download links, an itch.io meta
description, and all six live `i18n/*.json` catalogs matched local byte for
byte.

On 2027-01-01 the hosted web app link (<https://daruma-web-app.vercel.app/>)
was added to the Gumroad listing copy and the 0.5.0 GitHub release notes so
they match the project page. The stale keyboard map guide reference was
removed from both. `bun scripts/gumroad-release.ts --sync` synced the live
Gumroad description; the public listing shows the hosted web app link and
still shows both checksums. `gh release edit v0.5.0 --notes-file
brand/dist/github/RELEASE_NOTES.md` updated the live release body; the body was
later expanded with the itch.io link to 7,429 bytes local (7,430 bytes live
with GitHub's trailing newline) and matches the local file. Both the hosted web
app and project page returned HTTP 200 (checked 2027-01-01).

### itch.io page (0.5.0, live 2027-01-01)

The page is live at <https://catattakprotonme.itch.io/daruma> in the existing
signed-in itch.io account (`catattak@proton.me`, profile
`catattakprotonme`). It is public, free (`No payments`), `Tools` /
`Downloadable` / `Released`, comments on, with the generative AI disclosure
(Code and Text & Dialog; shown publicly as `AI Assisted, Code, Text`) and
statement. The page has 9 tags: `microtonal`,
`xenharmonic`, `tracker`, `sequencer`, `music-production`, `midi`,
`open-source`, `experimental`, `music`.

The page carries 10 files: all six Daruma Tauri desktop builds, the three
Daruma Rusty experimental archives and `SHA256SUMS` (all 10 file slots;
Linux 5, macOS 2, Windows 2, checksums none). `daruma-web-0.5.0.tar.gz`
(977,857 bytes) and `daruma-0.5.0-source.tar.gz` (74,450,799 bytes) link to
GitHub Releases v0.5.0; both GitHub links and the release page returned HTTP
200. On 2027-01-01 all 10 uploads were downloaded without login and passed
`shasum -a 256 -c SHA256SUMS --ignore-missing` (exit 0); the SHA-256 of
`SHA256SUMS` itself is
`1411d2476ca95aebc570a65c9b7b1692ecd042ab5498a8a6f6920b13bed33684`. The tagline is
117 characters (the form limit is 120). The live page has the 630×500 cover
and five 0.5.0 screenshots, and no mojibake. The 0.1.0 copy was replaced.

The cover is `brand/dist/itch/cover-630x500.png` (630×500, 315:250; 131,532
bytes), built from the one-eyed idle icon with `python3
brand/tools/itch_art.py` (or `bun run itch:art`). The 10 upload files, copy and
checklist are recorded in `brand/dist/itch/README.md` and
`brand/dist/itch/description.html`. Do not upload the 16:9 Gumroad cover: it
says macOS only.

On 2027-01-01 the live page link was added to the root README, the project page
(copy and mirror card, all six languages), the 0.5.0 GitHub release notes and
the Gumroad listing copy. Live checks: the public project page returned HTTP
200 with two itch.io links and all six `i18n/*.json` catalogs matched local;
the public Gumroad page returned HTTP 200 and shows the itch.io URL; the live
GitHub release notes matched local `RELEASE_NOTES.md` (7,429 bytes local; 7,430
bytes live with GitHub's trailing newline; three itch.io links). The root
README edit is local and not committed or pushed.

### GitHub Releases (0.1.0)

The GitHub release is live at
<https://github.com/jumpasafox-kata/daruma/releases/tag/v0.1.0> (tag `v0.1.0`,
published 2026-12-22T21:48:16Z, not a draft or prerelease). The public
repository is `jumpasafox-kata/daruma` on the signed-in personal account because
that account is not a member of the `StrangeLoopsAudio` organization.
`brand/dist/github/README.md` has the runbook. The `gh` login was refreshed on
2026-12-22 with scopes `gist`, `read:org`, `repo`, and `workflow`; the
repository's `origin` remote uses the GitHub HTTPS URL.

- `.github/workflows/release.yml` runs on a `v*` tag, checks the release tree
  and version consistency with `scripts/check-release-tree.py`, checks that the
  tag equals `v` + `package.json` version, calls `linux.yml` and `windows.yml`
  through `workflow_call`, builds the universal DMG on `macos-15`, collects
  every artifact, and publishes with `GITHUB_TOKEN` (`actions: read` and
  `contents: write` on the release job). The release body is
  `brand/dist/github/RELEASE_NOTES.md`.
- `scripts/check-release-tree.py` requires the root docs, workflows, release
  scripts, platform configs and submodule file to be committed and rejects
  tracked `.env`, reference folders, build output, `brand/dist/gitee/` upload
  files and `roto-preview.png`. `.gitignore` also excludes the Gitee mirror
  uploads and scratch screenshot from `git add -A`.
- The 0.1.0 assets are `Daruma-0.1.0.dmg`, `Daruma_0.1.0_x64-setup.exe`,
  `Daruma_0.1.0_{amd64,arm64}.deb`,
  `Daruma-0.1.0-{x86_64,aarch64}.flatpak`, `daruma-0.1.0-source.tar.gz`, and
  `SHA256SUMS`.
- `scripts/make-source-archive.py` builds the clean source tarball from `git
  archive` plus the checked-out `mi-plaits-dsp` submodule.
  `scripts/assemble-github-release.py` flattens downloaded artifacts, checks the
  asset set, builds the source archive, and writes `SHA256SUMS`.
- Root `README.md`, `LICENSE`, and `CREDITS.md` were restored from the Gitee
  0.1.0 source archive so GitHub archives are complete; `README.md` now names
  [GitHub Releases](https://github.com/jumpasafox-kata/daruma/releases) as the
  place for all builds. `package.json` records `GPL-3.0-or-later` and the author.
- Launch and release copy in `brand/social/README.md`,
  `brand/social/calendar-and-posts.md`, `brand/dist/gumroad/`,
  `brand/dist/github/README.md`, root `README.md`, and the local
  `brand/dist/gitee/` README and notes name GitHub Releases as the place for
  all builds. Gumroad is a published optional listing with the earlier 0.1.0
  macOS DMG and 0.1.0 source archive. The Gitee mirror is a private China copy
  of the 0.1.0 files with no Windows file and has no public link.
  The Yandex Disk mirror is public and is listed in the release notes, Gumroad,
  and root README. The live project page (`daruma-releases.vercel.app`) is
  deployed from `brand/site/` by the Vercel project
  `strange-loops/daruma-releases`. That project is Git-connected to
  `jumpasafox-kata/daruma` (production branch `main`, Root Directory
  `brand/site`); `brand/site/README.md` owns the deploy rules. It links GitHub
  Releases for all builds, source and `SHA256SUMS`, lists the earlier 0.1.0
  Yandex Disk mirror (own `SHA256SUMS`) and the optional Gumroad listing (earlier
  0.1.0 macOS DMG and 0.1.0 source archive), and has no Catbox or old local
  archive links. On
  2026-12-23 the first Git deploy built from the repo root and served the app
  in place of the page; Root Directory was set to `brand/site` and commit
  `fb5069c` was redeployed, so the live page and assets match `brand/site/`
  again. All eight GitHub release asset URLs resolved (HTTP 200/206), and
  `/README.md`, `/.env.local`, the dotfiles and the old local archive URLs
  returned 404. Vercel CLI is signed in as `jumpasafox-7233`; this worktree has no
  `brand/site/.vercel/` link, so deploy with `--project daruma-releases` from a
  temporary `brand/site` staging folder (see `brand/site/README.md`). On
  2026-12-25 that path deployed the earlier 0.1.0 mirror labels. All copy uses
  the URL `https://github.com/jumpasafox-kata/daruma/releases`.
- `linux.yml` and `windows.yml` now trigger on branch pushes only and expose
  `workflow_call`, so tag pushes do not run duplicate standalone builds. Windows
  pins Rust 1.92.0 like Linux. The macOS job installs Rust 1.92.0 and `stable`
  (`scripts/sidecar.mjs` uses `rustup run stable`) with both Apple targets.
- `linux.yml` installs `elfutils` so `flatpak-builder` can run `eu-strip`. The
  first tag run (51171739499) failed on the Flatpak step because `eu-strip` was
  missing. Commit `0048cda` added `elfutils` to the workflow and the Flatpak
  script check, and tag `v0.1.0` was moved to that commit.

The Release workflow run 51175910135 succeeded on tag `v0.1.0` (commit
`0048cda`). Preflight, Linux x86_64 and arm64 `.deb` and Flatpak builds and
smoke tests, Windows installer and sidecar build and tests, the macOS universal
DMG, and release publish all passed. All eight release assets were downloaded
without login on 2026-12-22: each returned HTTP 200, every line in `SHA256SUMS`
matched, and `daruma-0.1.0-source.tar.gz` contains `LICENSE`, `CREDITS.md`, and
`native/vendor/mi-plaits-dsp/Cargo.toml`. The release notes match
`brand/dist/github/RELEASE_NOTES.md`, link the public source repository, and
link the Yandex Disk mirror. Earlier local checks (Python syntax, source
archive, artifact assembly, and `actionlint`) still apply. Not checked: running
the freshly built installers by hand.

### GitHub Releases (0.2.0)

The 0.2.0 language update is published at
<https://github.com/jumpasafox-kata/daruma/releases/tag/v0.2.0> (tag `v0.2.0`,
published 2026-12-24T23:07:37Z, not a draft or prerelease). The GitHub API lists
12 assets: the 10 build files in `brand/dist/github/README.md`,
`daruma-0.2.0-source.tar.gz` and `SHA256SUMS`. The release body is
`brand/dist/github/RELEASE_NOTES.md`. The earlier `v0.1.0` release stays online
with its 8 files and `SHA256SUMS`. Yandex Disk, Gumroad and the private Gitee
mirror still carry earlier 0.1.0 files with their own checksums; see
`brand/dist/MIRRORS.md`. The live project page at
<https://daruma-releases.vercel.app/> shows Daruma 0.2.0, 8 `v0.2.0` download
links, no Catbox links, and earlier 0.1.0 labels for the Yandex Disk and Gumroad
mirrors, including the top Yandex Disk button (checked 2026-12-25). It was
redeployed on 2026-12-25 with a Vercel CLI production deployment; all six live
`i18n/*.json` catalogs matched local. See `brand/site/README.md` for the
deployment record. Those site edits were committed and pushed to `main` on
2026-12-26 with the 0.3.0 release. Download and checksum verification of every
0.2.0 asset is not recorded here yet.

### GitHub Releases (0.3.0)

The 0.3.0 editing update is published at
<https://github.com/jumpasafox-kata/daruma/releases/tag/v0.3.0> (tag `v0.3.0`,
annotated tag object `af2de81`, commit `0e3c6c9`, published
2026-12-26T03:40:13Z, not a draft or prerelease). The GitHub API lists 12
assets: the 10 build files in `brand/dist/github/README.md`,
`daruma-0.3.0-source.tar.gz` and `SHA256SUMS`. The release body is
`brand/dist/github/RELEASE_NOTES.md` and matches the published body. The
`v0.2.0` and `v0.1.0` releases stay online with their 12 and 8 files.

Release run `51888972482` succeeded on commit `0e3c6c9`. Earlier attempts:
run `51884229064` failed native macOS unit tests (the test build made the muda
menu bar on worker threads); commit `d2de2ff` adds the `cfg(test)` guard. Run
`51885351969` was cancelled for a commit footer typo. Run `51885388830` on
`d2de2ff` built every other job, but the macOS universal DMG job timed out
twice waiting for a macOS arm64 hosted runner. Commit `0e3c6c9` moves the DMG
job to `macos-15-intel`; the universal build compiles and joins both slices on
either host architecture.

On 2026-12-26 all 12 release assets answered anonymous range requests (HTTP
206), every GitHub API SHA-256 digest matched `SHA256SUMS` (`SHA256SUMS` itself
matched its API digest), and the published source archive was checked to hold
`LICENSE`, `CREDITS.md` and `native/vendor/mi-plaits-dsp/Cargo.toml`. The
published `daruma-native-0.3.0-linux-x86_64.tar.gz`,
`Daruma_0.3.0_amd64.deb` and `Daruma-0.3.0-x86_64.flatpak` were downloaded and
matched `SHA256SUMS` (`907364b8707cc15680c5ac32446f2b24ee4aaf84dc59fb0154fba4fca91aae7a`,
`7192d4ad93dbd3ae0ef9fa88e5cac36f4443dec5f5353482eb20386d84c7b7fb`,
`411498d9a9a455c738bcfd950e29308c9e348aae61867ed8a1bac782b05cc266`).

Linux install (2026-12-26):

- Native app: the published `daruma-native-0.3.0-linux-x86_64.tar.gz` is
  extracted to `~/.local/opt/daruma-native-0.3.0/`, with `launch.sh` and
  `daruma.png` copied from the 0.2.0 install. Desktop entry:
  `~/.local/share/applications/daruma-native-0.3.0.desktop`. Symlinks
  `~/.local/bin/daruma-native` and `~/.local/bin/edo-host` point into the new
  directory. Installed hashes: `daruma-native`
  `b2552aed2748214823ebfbb0a58bd35f412134f3a13bf04aea30ba6e80bab73c`,
  `edo-host` `decaf91bb126a3b5f6804612c1261ebf554c7534fb302a5d0fd871461daca1ce`,
  `edo-host-windows.exe`
  `e332383f502ee4e4f139a1479454378c5ebba29027111a7de9e99931fc498594`. The
  0.2.0 directory stays in place.
- Tauri package: the published `Daruma_0.3.0_amd64.deb` is extracted with
  `dpkg-deb -x` to `~/.local/opt/daruma-0.3.0/`. Desktop entry:
  `~/.local/share/applications/daruma-0.3.0.desktop`. `~/.local/bin/daruma`
  points to `~/.local/opt/daruma-0.3.0/usr/bin/daruma`. Installed hashes:
  `daruma`
  `52c292fba0aab56f13c5c92fc877fbee64913d32bd7fc5c75bafb99777b5c65c`,
  `edo-host` `decaf91bb126a3b5f6804612c1261ebf554c7534fb302a5d0fd871461daca1ce`,
  `edo-host-wine.exe`
  `7b1a30a59c6d6d7907d7dad9d94b843cd69b671d691467bc7ec2da096521c04d`. The
  0.2.0 directory stays in place.
- Flatpak: user install `com.roseaudio.daruma` reinstalled from the published
  `Daruma-0.3.0-x86_64.flatpak` with `flatpak install --user -y --reinstall`.
  Deployment commit
  `2a21c772b79563bb855091cf0a30d1f748bff8dfee9c35129a885d8b9ad2e161`; installed
  hashes: `daruma`
  `75a6e783a470a1ef87d482b86e1f4caed8f95f278f07ea830a51fd97b21c9e29`,
  `edo-host` `164222827419f1a01d33cb7f38b9782ded909b612b2bc71a4af82d14628f5c1c`,
  `edo-host-wine.exe`
  `7b1a30a59c6d6d7907d7dad9d94b843cd69b671d691467bc7ec2da096521c04d`. The
  previous 0.1.0 deployment was replaced. `flatpak info --user` shows no
  `Version:` line for either build; the install used the 0.3.0 bundle.
- The apps were not launched; GUI behavior and sound are unverified.

Project page: `main` was pushed to `0e3c6c9` on 2026-12-26 and Vercel deployed
`brand/site` automatically. The live page <https://daruma-releases.vercel.app/>
shows Daruma 0.3.0 with 8 `v0.3.0` download links, no Catbox links, and earlier
0.1.0 labels for the Yandex Disk (including the top button) and Gumroad
mirrors. All six live `i18n/*.json` catalogs matched local files byte for byte;
`/README.md`, `/.env.local` and the old local `daruma-0.1.0-*.tar.gz` URLs
returned 404 (checked 2026-12-26). The post-release docs commit comes after
`0e3c6c9` on `main`.

Mac install: not done. The workspace sees only the Vercel MCP on the Mac; no
shell or computer control route is available from Linux. Install
`Daruma-0.3.0.dmg` (or `daruma-native-0.3.0-macos-arm64.tar.gz`) on the Mac when
it reconnects.

### GitHub Releases (0.3.1)

The 0.3.1 native update is published at
<https://github.com/jumpasafox-kata/daruma/releases/tag/v0.3.1> (tag `v0.3.1`,
now annotated tag object `b5c22cf` on commit `8d0c8bd`, republished in place
on 2026-12-28 (published timestamp 2026-12-28T08:30:56Z, not a draft or
prerelease; it was first published 2026-12-27T07:23:13Z from tag object
`248c361` on commit `f9c4ffe`). The
GitHub API lists 13 assets: the 10 build files in `brand/dist/github/README.md`,
`daruma-0.3.1-source.tar.gz`, `Daruma-Keyboard-Map-0.3.1.pdf` and
`SHA256SUMS`. The release body is `brand/dist/github/RELEASE_NOTES.md` and
matches the published body exactly. The
`v0.3.0`, `v0.2.0` and `v0.1.0` releases stay online with their 12, 12 and 8
files.

Release run `52070923781` succeeded on attempt 2 on commit `f9c4ffe`. Attempt
1 built the web archive, the native Linux and Windows apps, the Windows
installer, the Linux packages and the universal DMG, but GitHub cancelled the
`Native app (macos-arm64)` job after 15 minutes in the queue (no hosted macOS
arm64 runner available), so the publish job was skipped. `gh run rerun
52070923781 --failed` re-ran only that job, and the release job passed.

On 2026-12-27 all 12 release assets answered anonymous range requests (HTTP
206) and every GitHub API SHA-256 digest matched `SHA256SUMS` (`SHA256SUMS`
itself matched its API digest
`ddb4952002da3945f1d097f64a7295cd73d6f2a9a6877dd5e89c614bf341cce6`). The Mac
assets and source archive were downloaded without login and matched
`SHA256SUMS`:

- `Daruma-0.3.1.dmg` (14,979,233 bytes, SHA-256
  `2f50315822a3529816ea8291818c77e20078713d424f361a1b6a45ecacd4bdd1`) mounts a
  universal `Daruma.app` (x86_64 and arm64 `daruma` and `edo-host`) with
  `CFBundleShortVersionString` 0.3.1, `Remove Quarantine.app` and
  `Read Me (Unsigned).txt`.
- `daruma-native-0.3.1-macos-arm64.tar.gz` (6,319,403 bytes, SHA-256
  `b8fab88b46c17b4fe6391fd18d48af214162055a1dd4dc26ef03dbae1648784e`) holds
  arm64 `daruma-native` and `edo-host` and the 0.3.1 `README.txt`. The binary
  carries the Guide keyboard map (`Keyboard map`, `BLOCK TRANSFORMS` and the
  block transform rows) and the block selection/transform shortcuts;
  `daruma-native --help` runs.
- `daruma-0.3.1-source.tar.gz` (55,804,154 bytes, SHA-256
  `9c7556c45679339bb37cde5a4fb90ba679492b403dff53f87a300c7ab35ffce0`) holds
  `native-app/src/app/keymap.rs` with the same SHA-256 as the tag
  (`5b11658a99264c6f01dc921d563a8d64e75d9eda5277d0de04686ed71cb6015d`),
  `LICENSE`, `CREDITS.md`, `native/vendor/mi-plaits-dsp/Cargo.toml`, and
  `package.json` version 0.3.1.

On 2026-12-28 the keyboard map visual guide was added to the release:
`Daruma-Keyboard-Map-0.3.1.pdf` (3,723,074 bytes, SHA-256
`ce6a2aad2b92a7a6c6052e1ab707cc763b374a6b13ddc5d1206713198eec7d48`), exported
from the chat artifact "Daruma Keyboard Map — Visual Guide" with its version
labels at 0.3.1 (pages 1, 4 and 5 changed from 0.3.0). The PDF was uploaded to
`v0.3.1`, `SHA256SUMS` was rebuilt to include it (new self digest
`d73c4403671ab95281427e8f42ac78c7419d64d18896069a42745747270b6c6f`), and the
release body was updated from `brand/dist/github/RELEASE_NOTES.md`. All 13
assets' GitHub API digests match `SHA256SUMS`, the PDF and updated `SHA256SUMS`
answered anonymous range requests (HTTP 206), and the published body matches
the file (checked 2026-12-28).

Project page: `main` was pushed to `f9c4ffe` on 2026-12-27 and Vercel deployed
`brand/site` automatically. The live page <https://daruma-releases.vercel.app/>
shows Daruma 0.3.1 with 8 `v0.3.1` download links (all answered HTTP 206
without login), no Catbox links, and earlier 0.1.0 labels for the Yandex Disk
(including the top button) and Gumroad mirrors. All six live `i18n/*.json`
catalogs matched local files byte for byte; `/README.md`, `/.env.local` and the
old local `daruma-0.1.0-*.tar.gz` URLs returned 404 (checked 2026-12-27). The
post-release docs commit comes after `f9c4ffe` on `main`.

On 2026-12-28 `main` was pushed to `d27ccf3`; Vercel deployed `brand/site`
automatically. The live page shows Daruma 0.3.1 with 9 `v0.3.1` download links
(including `Daruma-Keyboard-Map-0.3.1.pdf`), the optional Gumroad listing
labelled 0.3.1, and the Yandex Disk mirror labelled earlier 0.1.0; no Catbox
links. All six live `i18n/*.json` catalogs match the local files byte for byte;
the 9 download links answer anonymous range requests and `/README.md`,
`/.env.local` and the old local `daruma-0.1.0-*.tar.gz` URLs return 404
(checked 2026-12-28).

Mac install of 0.3.1 (2026-12-28, refreshed after the seed-scrollbar rebuild):
the verified seed-scrollbar `Daruma-0.3.1.dmg` and
`daruma-native-0.3.1-macos-arm64.tar.gz` were downloaded from the release and
matched `SHA256SUMS`. `/Applications/Daruma.app` is 0.3.1 (universal; `daruma`
and `edo-host` are x86_64 + arm64), replaced from the new DMG with its
`index-D82WAMFR.js` and `index-CKULKtXi.css` assets embedded.
`/Applications/Daruma Native.app` is 0.3.1, rebundled from the new release
archive's `daruma-native` and `edo-host` with
`scripts/daruma-native-launcher.m`, the bundle icons and an ad-hoc signature.
Both apps launched from the new builds and quit cleanly through the app menu;
both showed the redesigned UI, and both opened the PolyMetatron generator with
the seed scrollbar. No app processes were left running. Not checked: dragging
the seed scrollbar, audio output, and loading or saving projects.

Earlier rebuild with the order-step fix (2026-12-28, superseded by the native-style UI redesign rebuild below): the web app
keydown handler in `src/main.ts` now steps order slots on plain Alt+PageUp /
Alt+PageDown (no Shift, as `docs/KEYMAP.md`, `docs/KEYBOARD.md` and the keyboard
map guide already said; Alt+Shift stays as an alias), and the native keymap fix
in `native-app/` from the previous turn went into the rebuilt Daruma Native
(`Daruma.app` does not contain `native-app`; its `edo-host` sidecar is
unchanged). `/Applications/Daruma.app` (0.3.1, universal) was built with
`RUSTUP_TOOLCHAIN=stable bun run tauri build --target
universal-apple-darwin --bundles app` and ad-hoc signed. Rust 1.92 from
`rust-toolchain.toml` cannot build the Tauri app on macOS 27.3.1: with
deployment target 12.0, dyld rejects its proc-macro dylibs (`mis-aligned
LINKEDIT string pool`) and rustc fails with E0463; Rust `stable` (1.100.0)
works. `/Applications/Daruma Native.app` (0.3.1, arm64) was rebuilt and
installed with `sh scripts/install-native-app.sh`. Checked in the running apps
with a second pattern in the order: Daruma went `Order 1/2 · pattern 01` →
`Order 2/2 · pattern 02` → `Order 1/2 · pattern 01` on Alt+PageDown / PageUp
(Alt+Shift+PageDown also stepped; plain PageDown moved the cursor to row 16
and left the order alone); Daruma Native switched `Order 1/2 · pattern 1` ↔
`Order 2/2 · pattern 2`. Both apps quit cleanly.

The order-step fixes and the `assemble-github-release.py` change that keeps
the keyboard map guide PDF in `SHA256SUMS` are in commit `28e66c1`. Tag
`v0.3.1` was moved to that commit (new tag object `c18bbd3`) and Release run
`52253357120` rebuilt all 13 assets. Attempt 1 cancelled the `Native app
(macos-arm64)` job after 15 minutes in the queue; `gh run rerun 52253357120
--failed` ran attempt 2. Deleting the remote tag made GitHub turn the release
into a draft, so the publish step uploaded the new files with `--clobber` but
its `--latest` edit failed with HTTP 422; the draft was published with `gh
release edit v0.3.1 --draft=false --latest --title "Daruma 0.3.1"
--notes-file brand/dist/github/RELEASE_NOTES.md` (republished
2026-12-28T08:30:56Z). The new release files are `Daruma-0.3.1.dmg`
(14,979,818 bytes, SHA-256
`489aab185a98faf42bf447fb3a515ce47ab246d5a5814ce88816a58be664f174`),
`daruma-native-0.3.1-macos-arm64.tar.gz` (6,319,265 bytes, SHA-256
`1cd42af7fb7b70213615378adb1ad3e9b13dccee459f048814f93098c4ef1ffb`) and
`daruma-0.3.1-source.tar.gz` (59,074,450 bytes, SHA-256
`75d51f75914899d40bc87f3e1b825d8ca89cf749c3e7ede178a665d6382c5b02`), with
`SHA256SUMS` self digest
`084ac0310a17b9c078dfdd65741d429ba8db9ecb3dd11d33c7975cbbe09ebcf6`. All 12
file digests match the GitHub API digests, all 13 assets answer anonymous
range requests (HTTP 206), and the release body matches
`brand/dist/github/RELEASE_NOTES.md`. Downloaded without login: the DMG holds
universal `Daruma.app` 0.3.1 (`daruma` and `edo-host` are x86_64 + arm64)
with `Remove Quarantine.app` and `Read Me (Unsigned).txt` and passes
`codesign --verify --deep --strict`; the native archive holds arm64
`daruma-native` and `edo-host` and `daruma-native --help` runs; the source
archive contains the fixes in `src/main.ts` and `native-app/src/app.rs`, the
updated `assemble-github-release.py` and `RELEASE_NOTES.md`, and the guide
PDF. The rebuilt `daruma-web-0.3.1.tar.gz` has `assets/index-DXlakFfn.js` with
SHA-256 `d22715e25e81180b8e5bdd2dc25e413f7422ca50d22fd5360eaac3fb6cc2c384`,
the same as the local fixed build in `dist/assets/`. The runbook record is in
`brand/dist/github/README.md`.

Earlier rebuild with the native-style UI redesign (2026-12-28, superseded by the seed-scrollbar rebuild below):
commit `911007e` adds the native-style UI redesign to Daruma and Daruma Native
while keeping the order-step fixes. It also points the Linux plugin-editor
smoke at the right-hand Instrument inspector's Sound tab using the live window
geometry (`scripts/plugin-editor-smoke.sh`), drops a duplicated Lissajous card
append in `src/main.ts`, mentions the redesign in the release notes and
Gumroad copy, and installs the `stable` Rust macOS targets in
`.github/workflows/native-app.yml` so the universal macOS `edo-host` builds on
the `macos-arm64` job. Tag `v0.3.1` was moved to `911007e` (new tag object
`e1b7591`, force-pushed) and Release run `52293912306` succeeded on attempt 1:
both Linux packages passed the `.deb` and Flatpak smoke tests (including the
plugin editor open and close), `Native app (macos-arm64)` built, the universal
DMG passed its checks, and the publish step passed. Earlier runs during this
rebuild were cancelled or failed while the smoke click point and the CI target
were fixed; the `macos-arm64` job was also cancelled after 15 minutes in the
queue and restarted with `gh run rerun --failed`. The assets from that rebuild were:

- `Daruma-0.3.1.dmg` (15,009,716 bytes, SHA-256
  `bc0e0813370c7d99d7b78c34d15efa8161ba1f5f6d4e63e1a04d33f31944a00f`): mounts
  universal `Daruma.app` 0.3.1 (`daruma` and `edo-host` are x86_64 + arm64)
  with `Remove Quarantine.app` and `Read Me (Unsigned).txt`; it passes
  `codesign --verify --deep --strict` (ad-hoc signature).
- `daruma-native-0.3.1-macos-arm64.tar.gz` (7,350,877 bytes, SHA-256
  `001c521540f49f1f8e643d88d873e556d6adabace18094fe92e32678459233b4`): holds
  arm64 `daruma-native` and a universal (x86_64 + arm64) `edo-host`, and
  `daruma-native --help` runs.
- `daruma-0.3.1-source.tar.gz` (64,521,395 bytes, SHA-256
  `0ed2247655f191ed6c81324a7823c3c5ae9998362889b16c0e9fa14d878b02cd`): the tag
  `v0.3.1` snapshot at `911007e`, with `package.json` 0.3.1, the redesign in
  `src/main.ts`, the geometry-based smoke click in
  `scripts/plugin-editor-smoke.sh`, the `native-app.yml` stable-target step,
  `LICENSE`, `CREDITS.md` and `RELEASE_NOTES.md`.
- `daruma-web-0.3.1.tar.gz` (955,440 bytes, SHA-256
  `3062039dea77c1a946135e2dfce2f78736a3dd7974b788dc26643e3c75a4b705`): holds
  `assets/index-DuB6rqm7.js` (SHA-256
  `7dbb76910cfc861eb6e9d6269ff5c805fce334441ef938a0fb76fdf7799610ff`) and
  `assets/index-BGOCrT2B.css` (SHA-256
  `5dda8b43ebfe9ef4403017a7e77737c6b3b80453136916f27f7d44546b6e25f4`), the
  same as the local build of `911007e`. The DMG's `Daruma.app` binary also
  embeds the same asset names (`index-DuB6rqm7.js` and `index-BGOCrT2B.css`,
  seen with `strings`).

At that rebuild, all 13 assets' GitHub API digests matched `SHA256SUMS` (12
files; `SHA256SUMS` self digest
`3fe76922a3d72aa9ee92844ec600f9a7f1968ba4aea4560376c690efe58d0d4e`), all 13
assets answered anonymous range requests (HTTP 206), and the published body
matched `brand/dist/github/RELEASE_NOTES.md` exactly. The optional Gumroad
listing was re-uploaded with the same DMG and source archive, and its public
page showed the sizes and checksums of that rebuild with no older values
(checked 2026-12-28; see `brand/dist/MIRRORS.md`). The source archive was the
snapshot of tag `v0.3.1` at `911007e`. That rebuild left
`/Applications/Daruma.app` at 0.2.0 and `/Applications/Daruma Native.app` at
the older 0.3.1 seed build; both were superseded by the seed-scrollbar rebuild
below.

Rebuild with the PolyMetatron seed scrollbar (2026-12-28, latest): commit
`ca85cbc` adds the seed scrollbar (`gen-seed-scroll`) to PolyMetatron in both
Daruma and Daruma Native; commit `8d0c8bd` adds the seed scrollbar to the 0.3.1
release notes and Gumroad copy. Tag `v0.3.1` moved to `8d0c8bd` (new tag object
`b5c22cf`, force-pushed) and Release run `52390423856` succeeded on attempt 1:
both Linux packages passed the `.deb` and Flatpak smoke tests, `Native app
(macos-arm64)` built, the universal DMG passed its checks, and the publish step
passed. The current assets are:

- `Daruma-0.3.1.dmg` (15,010,206 bytes, SHA-256
  `2aa5f050f1bfd69ecc95b9c8fd753aa35d90b6a0cf7a8b0b67b183342af29ffb`): mounts
  universal `Daruma.app` 0.3.1 (`daruma` and `edo-host` are x86_64 + arm64)
  with `Remove Quarantine.app` and `Read Me (Unsigned).txt`; it passes
  `codesign --verify --deep --strict` (ad-hoc signature). Its embedded web
  assets are `assets/index-D82WAMFR.js` and `assets/index-CKULKtXi.css`.
- `daruma-native-0.3.1-macos-arm64.tar.gz` (7,350,646 bytes, SHA-256
  `9f9623105f122397988aaea68c49e410d3e90f771c0dfc0765298d19460a3f9f`): holds
  arm64 `daruma-native` and a universal (x86_64 + arm64) `edo-host`; the
  binary carries the generator seed hint (`Click or drag to change the seed`)
  and `daruma-native --help` runs.
- `daruma-0.3.1-source.tar.gz` (64,523,597 bytes, SHA-256
  `f13ee8136bbe5150b0c65defe0de52905bc2f9175979a30e716b4413cc739f8f`): the tag
  `v0.3.1` snapshot at `8d0c8bd`, with `package.json` 0.3.1, the seed scrollbar
  in the web and native apps, the release notes, `LICENSE`, `CREDITS.md` and
  `RELEASE_NOTES.md`.
- `daruma-web-0.3.1.tar.gz` (954,425 bytes, SHA-256
  `ce93a6f7f0fbc01c921cb04fb7ed97e62f8a23d0f0e3c8ba9103568d5f286f55`): holds
  `assets/index-D82WAMFR.js` (SHA-256
  `1a5158f6bd22e73df12e140127033965eedde5a2acc93699524ca3a84f32e49`) and
  `assets/index-CKULKtXi.css` (SHA-256
  `e3767fe72db8ea84708674b966d2f2717ed2e8e9eb5cec7f170efb2d638c0d92`), the
  same as the local build. The DMG's `Daruma.app` embeds the same asset names.

All 13 assets were downloaded without login; `shasum -a 256 -c SHA256SUMS`
passed, every GitHub API digest matches, and all 13 answered anonymous range
requests (HTTP 206). `SHA256SUMS` is 1,138 bytes with self digest
`b27ab9cd0fa111e860e58d0a573519f56fda5778bd2320f7f645236097e5557f`.
`Daruma-Keyboard-Map-0.3.1.pdf` did not change. The optional Gumroad listing was
re-uploaded with the same new DMG and source archive; both live downloads
matched the new SHA-256 values, and its public page shows the new sizes and
checksums with no old values (checked 2026-12-28; see
`brand/dist/MIRRORS.md`). Both installed Mac apps were refreshed from this
release (`/Applications/Daruma.app` from the DMG and
`/Applications/Daruma Native.app` from the native archive); both opened their
redesigned windows, showed the PolyMetatron seed scrollbar, and quit cleanly.
Not checked: dragging the seed scrollbar, audio output, and opening or saving
projects. The source archive is the snapshot of tag `v0.3.1` at `8d0c8bd`; it
does not contain this docs/checksum commit on `main`.

### Gitee account

The Gitee account `jumpasafox` has two-factor authentication (2FA) enabled with
an authenticator app (TOTP). HTTPS Git push and pull no longer accept the
account password; use a Gitee Personal Access Token in place of the password.

The mirror repository is `jumpasafox/daruma-releases` with release `v0.1.0`.
It holds the eight mirror files and `SHA256SUMS` (no Windows installer). Local
checksums in `brand/dist/gitee/SHA256SUMS` pass. On 2026-12-22 the repository
README, release notes, and release body were updated to point to GitHub
Releases for all builds and to list the Yandex Disk mirror. The repository is
still private: Gitee rejected the public switch with HTTP 422 because the
account has no bound phone number. Bind a phone number in the Gitee account
settings, make the repository public, then verify that all eight files download
without login and that `SHA256SUMS` passes. Do not link the Gitee mirror in
public copy until then.

### Yandex Disk mirror (0.1.0)

The public folder <https://disk.yandex.ru/d/FoTy6WKyVnLP1A> holds the eight
mirror files and `SHA256SUMS` (no Windows installer). On 2026-12-22 all eight
files were downloaded through the Yandex public API and every SHA-256 matched
`SHA256SUMS`. The web page can show a captcha. It is listed in the GitHub
release notes, the Gumroad description, and the root README.

### Social launch kit (0.1.0)

The international account plan, handles, bios, and four-week calendar live in
`brand/social/README.md` and `brand/social/calendar-and-posts.md`. The profile
pictures, X/Bluesky/Mastodon banner, YouTube banner, and launch card are built
from the one-eyed idle icon by `python3 brand/tools/social_art.py` (or
`bun run social:art`) into `brand/dist/social/`. The kit uses
`@darumasequencer` on every platform and keeps one global account per platform
plus localized captions; do not use `@darumaaudio` or `daruma.audio`, which
belong to an audio design studio. The bios, posts, trailer script, reply
library, and Discord copy now list macOS, Windows and Linux on GitHub Releases,
with Gumroad as the optional macOS DMG and source archive listing. Accounts
have not been created yet,
so no social posts were published on 2026-12-22; sign-up and phone/email
verification need Rose in the browser. `brand/social/README.md` now has an
African social platforms and groups shortlist (Reddit, Facebook groups, TSA
Hub, Music In Africa, and others). Join the groups, read their rules, and ask
admins before posting a download link.

### Language-update promotion (0.2.0)

The promotion kit is in `brand/social/language-update.md`: announcement copy in
English, Russian, Simplified Chinese, Spanish, French and Arabic, a five-day
update sequence, hooks, carousel slides, a Short script and reply lines. It is
linked from `brand/social/calendar-and-posts.md` and `brand/social/README.md`.
`README.md` names the six interface languages, and the project page
(`brand/site/index.html`) has a "Six interface languages" strip, a new meta
description, and version text, archive links and six language catalogs that
now say `0.2.0`. The `v0.2.0` release is published on GitHub Releases, and the
live project page shows Daruma 0.2.0 with 8 `v0.2.0` download links, no Catbox
links, and earlier 0.1.0 labels for the Yandex Disk and Gumroad mirrors,
including the top Yandex Disk button (checked 2026-12-25). No social accounts
exist yet, so nothing was posted; posts still wait on native review of the draft
translations.

On 2026-12-23 Rose said to hold the social rollout (Discord first, then the
other platforms) until the `v0.2.0` release exists. The release now exists, so
that precondition is met; no accounts have been created and no posts have been
sent.

A readiness pass on 2026-12-23 fixed these gaps while the rollout waits: the
native-app CI job installs ALSA, XCB and OpenGL headers; the release-tree
check lists the native-app and localization inputs; the Flatpak metainfo lists
0.2.0; the release runbook lists the native and web assets; `social_art.py`
reads the version from `package.json` and rebuilds the banners and launch card
as 0.2.0; `language-update.md` has the real release link, localized short
posts, separate Discord and Telegram copy, and a RedNote post and shot list.
The release tree was committed and `v0.2.0` is published on GitHub Releases.

### Languages, social array and mirrors (0.2.0 update)

The 0.2.0 update adds the in-app language layer (`package.json`, `src-tauri/tauri.conf.json` and `src-tauri/Cargo.toml` now read 0.2.0; Preferences shows the version and calls it the Language update; the page reads the version through `vite.config.ts`).

The app interface now has an in-app language layer. Preferences → Language
switches the interface between English, Russian, Simplified Chinese
(`zh-Hans`), Spanish, French and Arabic; the choice is saved in `localStorage`
as `daruma.locale`, and with no saved choice the app follows
`navigator.languages`, then falls back to English. `src/i18n.ts` translates the
rendered DOM (text nodes plus `title`, `placeholder`, `aria-label` and
`aria-description`) from a source-keyed catalog: `src/locales/en.json` is the
English key list (1,930 strings) and `src/locales/{ru,zh,es,fr,ar}.json` hold
parallel translations of the same length and order. Arabic sets `dir="rtl"`.
`python3 scripts/i18n-catalog.py --write` rebuilds `en.json` from `index.html`
and `src/*.ts`; `python3 scripts/check-i18n.py` (`bun run check:i18n`, part of
`bun run build`) checks length, non-empty single-line strings and placeholder
parity. The translations are a first pass and need native review before a
release claim.

The native desktop menu follows the chosen language: `initI18n()` sends the
translated menu labels to the `set_menu_locale` command in
`src-tauri/src/main.rs`, which rebuilds the menu bar with `build_menu_with`.
Item ids stay the same, so `window.darumaMenu` routing is unchanged; a label
the page does not send stays English.

The Help sheet is translated as whole HTML blocks (`data-help`), so sentences
keep their inline `<kbd>`/`<code>` markup: `python3 scripts/i18n-help.py
--write` rebuilds `src/locales/help-en.json` (58 blocks) from `index.html`, and
`src/locales/help-{ru,zh,es,fr,ar}.json` hold the translations that
`src/i18n.ts` swaps in. The Guide tutorial steps (`src/demos.ts` and the Guided
sequence panel in `src/main.ts`) are translated through the main catalog; the
dynamically rendered keymap and notation legend inside the Help sheet follow
the same language.

Still English on purpose: the Workflow/Guide manual prose, `docs/MANUAL.md`,
canvas-drawn labels, print/score output, and data names (themes, tunings, instruments, samples, plugins, vector figures). The 21
notation views (Arabic, Farsi, Russian, Chinese, Japanese, Korean, French,
Spanish, Inuktitut and others) change note names only, not UI copy. The social
kit has short bios in English, Spanish, Brazilian Portuguese, Portuguese
(Portugal), Japanese, Simplified Chinese, German and French.
`brand/social/languages-and-locales.md` records the audit and adds locale
rules, priority tiers, separate French variants (`fr-FR`, West/Central Africa
with a `fr-SN` example, Maghreb with a `fr-MA` example), and draft bios for
Arabic, Kiswahili and Afrikaans. "African French" is not one locale; use
country tags and local reviewers.

`brand/social/README.md` now has the full platform array: Wave 1 (X,
Instagram, TikTok, YouTube, Bluesky, Mastodon, Discord), Wave 2 (Threads,
Facebook page, WhatsApp Channel, Telegram, SoundCloud, Bandcamp, founder Reddit
account, LinkedIn, GitHub), and Wave 3 regional and audio platforms (China,
CIS, Japan, Korea, India, and Africa: Kwai, Mdundo, Boomplay, Audiomack). No
social accounts exist yet. `brand/social/calendar-and-posts.md` has draft
launch captions for the French variants and other locales; native review is
still needed.

`brand/dist/MIRRORS.md` records the published 0.5.0 GitHub Release, the live
project page, the live 0.5.0 itch.io page, the Gumroad listing, and the earlier
0.1.0 mirrors (Yandex Disk and Gitee). It also lists the Bunny.net Johannesburg
upload prep for the eight 0.1.0 GitHub Release assets staged and verified in
`brand/dist/bunny/` (ignored; Bunny CLI 0.25.0 is at `~/.local/bin/bunny`; no
Bunny CLI login or zones exist yet), and the Cloudflare R2 fallback. No
Africa-local mirror is live yet; 0.5.0 is on GitHub Releases, the optional
Gumroad listing and the itch.io page (10 files; web and source link to GitHub
Releases).

### Tutorial videos (0.1.0)

The social tutorial videos are built by the motion-graphics engine in
`brand/tools/video/` (Pillow + ffmpeg; `bun run video:build` or
`python3 brand/tools/video/build.py all`). It renders four caption-driven episodes
(01 Hear the tuning, 02 Chord wheel, 03 Spiral keyboard, 04 Techno 01), each in
1080x1920 (9:16, for RedNote, Instagram Reels, YouTube Shorts) and 1920x1080
(16:9, for YouTube), plus a title-card cover per format, into `brand/dist/video/`
(ignored). Inputs live beside the engine: `stills/` (12 stills of the real 0.1.0 UI
at 2880x1800), `frames/` (31-EDO and 53-EDO playback loops, Spiral walk), and
`audio/` (four lossless FLAC beds cut from renders of the built-in demo songs,
about -16 LUFS, true peak <= -1.5 dBFS). Copy, crops and timings are in
`episodes.py`; the mascot is `brand/png/daruma-idle-512.png`. `capture.mjs`
re-captures stills and frames from the running frontend (needs `playwright-core`,
`bun run dev` and the audio host). Specs, commands and capture notes are in
`brand/tools/video/README.md`.

### Signing and notarization (implemented, never run)

`make-dmg.sh` has a full Developer ID path behind `SIGN=1`. Default is an unsigned
local build — no certificate, no network.

```
xcrun notarytool store-credentials daruma-notary \
  --apple-id you@example.com --team-id TEAMID --password <app-specific-password>

SIGN=1 SIGN_IDENTITY="Developer ID Application: Name (TEAMID)" \
  NOTARY_PROFILE="daruma-notary" \
  LAYOUT=1 ./brand/dist/make-dmg.sh "/path/to/Daruma Tauri.app" 1.0.0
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
  corner alpha if you touch rendering (all 47 PNGs currently measure 0 at the corners).
- `register_preview` serves one file, so the HTML sheets inline their images as base64.
  They are 170–700 KB as a result.
- `preview_screenshot` refuses to overwrite an existing PNG — delete first.
- `tauri build --bundles dmg` **deletes** `target/release/bundle/macos/Daruma Tauri.app`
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
