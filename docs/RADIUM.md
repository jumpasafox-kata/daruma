# Radium × Daruma — feature review

Reviewed 2026-12-07 against Radium's manual (GUI, editor, note text, pianoroll,
sequencer, seqtrack automation, audio seqblocks, mixer, instrument widget, note
duplicator and mouse pages) and Daruma's own manual and source. Updated
2026-12-23 after the modular-routing, MIDI take and clip-shaping pass.

## Verdict

Daruma is not yet a strict superset of Radium. It is the stronger microtonal
composer and the stronger visual instrument, but Radium still owns several
engine-level features that cannot be hand-waved away by a nicer panel. The
honest claim today is: **Daruma does more of what a microtonal tracker needs,
and does it more legibly; Radium does more of what a general-purpose audio
workstation needs.** The remaining gaps are architectural, not cosmetic.

## Where Daruma is stronger

| Area | Daruma | Radium |
| --- | --- | --- |
| Tuning | Any EDO, maqam, Scala, keyboard map or system tuning; root and period are song data | Microtonal support, but no comparable tuning editor or notation stack |
| Notation | Names, hex, braille, I Ching, runic, ogham, Old Hungarian, Coptic, Gothic, Sargam, Jianpu and more, side by side | One note spelling |
| Pitch tools | Snail Keys spiral keyboard, Chordomat, Lissajous row signatures, chord-aware poly tracks | Piano roll and note tracks |
| Piano Scroll | Vertical, tuning-wide, chord voices as stacked bars, track ghosts, multi-select erase/transpose | Piano roll with selection, group editing and drag-out lengths |
| Modulation | Five sources, matrix routes to pitch, filter, sample window, vector shape and plugin parameters | LFO/automation on controls, note duplicator |
| Mixer extras | Four VCAs, four return buses, post-fader sends, solo-safe | Modular mixer and mixer scenes |
| Song context | Reference video, chord names, tuning readouts | Timeline, markers, audio recording |
| Interface | Theme library, familiar-font toggle, built-in Guide/manual/keymap | Configurable colours and keybindings |
| Export | Microtonal MIDI with pitch bends, WAV, stems | MIDI, audio bounce, scripting/generative routes |

## Where Radium is still ahead

| Gap | Why it matters |
| --- | --- |
| **Tickless sequencing** | Radium notes can start and last off the row grid; Daruma is row-quantised. This is the largest musical difference. |
| **Modular mixer (per-track audio)** | Daruma now has free note edges between tracks and instruments and a modular audio graph over instrument channels, returns and the master. Radium still splits audio per sound object; Daruma's audio bus is one instrument channel, so two tracks sharing an instrument share its bus and inserts. |
| **Audio seqtrack automation** | Daruma clips have gain, fades, crossfade, pitch, tape-rate stretch, granular grain and punch recording, plus a post-MIDI-record window (quantize, monophonic, apply/discard). Independent pitch-preserving time stretch, grain jitter/ramp and per-clip automation lanes are still missing. |
| **Tempo automation and swing** | Radium automates tempo and has global and per-track swing; Daruma's tempo is a song-level value and its groove controls are per-device. |
| **MIDI learn and assignable keys** | Radium can learn a controller on almost any control and rebind menu entries/buttons; Daruma's shortcuts are fixed and its MIDI input is for notes. |
| **Note duplicator** | Radium plays up to seven voices per note with transpose, level, start, length, pan and probability; Daruma has poly tracks and chords, not a per-note duplicator. |
| **Scripting and hosts** | Radium embeds Pure Data and Faust and supports Python/Scheme scripting and CMN scores. Daruma has no scripting surface. |
| **Plugin breadth** | Radium supports AU, LADSPA, LV2, VST and VST3; Daruma supports AU, CLAP, VST3 and LADSPA effects (no LV2 yet). |
| **Scroll editing breadth** | Radium rubber-erases, copies/cuts and moves a multi-note selection as a group. Daruma's scroll derives length from the next event unless a gate is explicit, snaps drawn gates to ticks from the note head, keeps a moved bar's length up to the pattern end, drags either time edge to resize, and supports multi-select erase/transpose, but not group drag or copied selections. |

## Shared ground

Pattern/block sequencers, order/arranger timelines, automation curves, track
mixers with metering, plugin hosting, sample instruments, MIDI input/export,
microtonality, zooming and a keyboard-first editing model.

## Closed in this pass

- **Keyboard editing**: the pattern grid now has row insert/delete on the
  cursor track or all tracks, cell/block duplication, cut, note-column (voice)
  add/remove, track mute/solo, whole-row/track selection and edit-step
  shortcuts. Pattern and order editing also work from the keyboard: new pattern,
  duplicate pattern, add to order, remove the selected order slot, and previous /
  next order slot. The Renoise/Radium gap review and the Mac and PC keyboard maps
  are in [KEYBOARD.md](KEYBOARD.md); the same key list is in `docs/KEYMAP.md` and
  Guide → Keymap.
- **Modular routing**: the patch graph now carries two kinds of free
  connection. Note edges send a track's notes to any instrument or to another
  track (which forwards to that track's instrument); several edges fan the
  notes out, and each edge's level scales velocity. Audio edges connect
  instrument channels, return buses and the master; forward-only edges keep
  the graph acyclic. The Rust host renders the graph per block, the live song
  and offline bounces send the same edges, and Studio has add/remove controls
  for both kinds. The old faders and sends stay as the mixer view of the same
  nodes; a project without audio edges keeps the fixed mixer.
- **MIDI recording and post-record window**: arm `● MIDI rec`, play, and play
  notes. The take is held off the pattern until transport stops, then the
  Recorded MIDI take window opens. It lists the notes and offers Quantize to
  nearest row, Make monophonic (last note per row and track), Apply to pattern
  (one undo step) or Discard. Notes carry the pattern, row, track, degree,
  velocity and instrument they were played with.
- **Audio clip shaping**: clips carry gain, offset, pitch, stretch, fade in,
  fade out, crossfade, resample/granular mode and grain length in Studio.
  Fade ramps are drawn on the clip in the arranger, and clips gain Normalize
  gain and Duplicate after tools. Stretch is tape-rate (it moves pitch with
  speed, like Radium's pitch control); granular loops a grain-length window
  around the play position. Punch in/out already bounds audio takes.
- **LADSPA effects**: the Rust host scans LADSPA folders (`LADSPA_PATH`,
  `EDO_LADSPA_DIRS` and the platform folders), probes each library in a child
  process, and hosts effects as insert-chain entries beside CLAP, AU and VST3.
  Each control port is a parameter in the parameter sheet; there is no editor.
  Mono effects are fed the average of both channels and copy their output to
  both. Generators with no audio input are skipped because LADSPA has no note
  input. Build the test plugin with `sh scripts/ladspa-fixture.sh`; the fixture check runs
  in `cargo test` in `native/`.
- **Block Ops**: Reverse, Invert, Glissando and Humanize on the selected note
  cells, each one undo step, in the block bar and on `Alt+Shift+R/I/G/H`.
  Invert uses one pitch axis for the whole selection; automation curves are a
  separate lane and are not transformed.
- **Multi-note piano scroll selection**: `⌘`-click adds/removes notes; `Del`
  erases and `⌥↑/↓` transposes the selection (Shift transposes a period) as one
  undo step. Selected bars get a dashed ring.
- The comparison is explicit in this document rather than encoded as a claim
  the app cannot yet honour.

## Next parity work, in priority order

1. **Tickless notes**: micro-timed starts and explicit lengths end-to-end
   (file format, engine, roll handles, MIDI/WAV render). Everything else is
   smaller than this.
2. **Per-track audio buses**: split each track's audio before the instrument
   channel so audio edges can really connect tracks, with per-track inserts.
3. **Audio seqtrack extras**: independent pitch-preserving time stretch,
   grain jitter/ramp/overlap, and per-clip automation lanes.
4. **MIDI learn and keybinding editor**: assign a CC to a control and a
   shortcut to an action, saved with the song/app.
5. **Tempo automation and swing**: a tempo lane and global/per-track groove.
6. **Note duplicator and chase**: per-note voice stacks with chance/timing, and
   MIDI/sample chase.
7. **Scripting and score export**: a safe scripting host is a project of its
   own; CMN/PDF score export is the smaller first step.
