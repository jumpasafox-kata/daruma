# Radium × Daruma — feature review

Reviewed 2026-12-07 against Radium's manual (GUI, editor, note text, pianoroll,
sequencer, seqtrack automation, audio seqblocks, mixer, instrument widget, note
duplicator and mouse pages) and Daruma's own manual and source.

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
| Pitch tools | Spiral keyboard, chord wheel, Lissajous row signatures, chord-aware poly tracks | Piano roll and note tracks |
| Piano roll | Vertical, tuning-wide, chord voices as stacked bars, track ghosts, multi-select erase/transpose | Piano roll with selection, group editing and drag-out lengths |
| Modulation | Five sources, matrix routes to pitch, filter, sample window, vector shape and plugin parameters | LFO/automation on controls, note duplicator |
| Mixer extras | Four VCAs, four return buses, post-fader sends, solo-safe | Modular mixer and mixer scenes |
| Song context | Reference video, chord names, tuning readouts | Timeline, markers, audio recording |
| Interface | Theme library, familiar-font toggle, built-in Guide/manual/keymap | Configurable colours and keybindings |
| Export | Microtonal MIDI with pitch bends, WAV, stems | MIDI, audio bounce, scripting/generative routes |

## Where Radium is still ahead

| Gap | Why it matters |
| --- | --- |
| **Tickless sequencing** | Radium notes can start and last off the row grid; Daruma is row-quantised. This is the largest musical difference. |
| **Modular mixer** | Radium routes audio and note events between arbitrary sound objects; Daruma has a fixed track → VCA/return graph. |
| **Audio recording and audio seqtracks** | Radium records into seqtracks with punch in/out; its audio blocks have gain, fades/crossfades, pitch, resampling, granular and stretch automation. Daruma imports/edits samples and places clips, but does not record or shape clips that way. |
| **Tempo automation and swing** | Radium automates tempo and has global and per-track swing; Daruma's tempo is a song-level value and its groove controls are per-device. |
| **MIDI learn and assignable keys** | Radium can learn a controller on almost any control and rebind menu entries/buttons; Daruma's shortcuts are fixed and its MIDI input is for notes. |
| **Note duplicator** | Radium plays up to seven voices per note with transpose, level, start, length, pan and probability; Daruma has poly tracks and chords, not a per-note duplicator. |
| **Scripting and hosts** | Radium embeds Pure Data and Faust and supports Python/Scheme scripting and CMN scores. Daruma has no scripting surface. |
| **Plugin breadth** | Radium supports AU, LADSPA, LV2, VST and VST3; Daruma supports AU, CLAP and VST3. |
| **Roll editing breadth** | Radium rubber-erases, copies/cuts and moves a multi-note selection as a group. Daruma's roll derives length from the next event unless a gate is explicit, drags either time edge to resize, and supports multi-select erase/transpose, but not group drag or copied selections. |

## Shared ground

Pattern/block sequencers, order/arranger timelines, automation curves, track
mixers with metering, plugin hosting, sample instruments, MIDI input/export,
microtonality, zooming and a keyboard-first editing model.

## Closed in this pass

- **Block Ops**: Reverse, Invert, Glissando and Humanize on the selected note
  cells, each one undo step, in the block bar and on `Alt+Shift+R/I/G/H`.
  Invert uses one pitch axis for the whole selection; automation curves are a
  separate lane and are not transformed.
- **Multi-note piano roll selection**: `⌘`-click adds/removes notes; `Del`
  erases and `⌥↑/↓` transposes the selection (Shift transposes a period) as one
  undo step. Selected bars get a dashed ring.
- The comparison is explicit in this document rather than encoded as a claim
  the app cannot yet honour.

## Next parity work, in priority order

1. **Tickless notes**: micro-timed starts and explicit lengths end-to-end
   (file format, engine, roll handles, MIDI/WAV render). Everything else is
   smaller than this.
2. **Audio seqtracks**: record, punch, gain/fades/crossfades, pitch and
   stretch/granular controls on clips.
3. **Modular routing**: a patch graph for audio and note events, with the
   existing mixer as one possible graph.
4. **MIDI learn and keybinding editor**: assign a CC to a control and a
   shortcut to an action, saved with the song/app.
5. **Tempo automation and swing**: a tempo lane and global/per-track groove.
6. **Note duplicator and chase**: per-note voice stacks with chance/timing, and
   MIDI/sample chase.
7. **Scripting and score export**: a safe scripting host is a project of its
   own; CMN/PDF score export is the smaller first step.
