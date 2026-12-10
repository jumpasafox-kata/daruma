# Daruma Manual

Daruma is a microtonal tracker sequencer. This manual is generated from the same workflow and keymap records the in-app Guide uses.

## The seven-step path

### 1. Hear the tuning

Start from sound, not from an empty grid.

Daruma opens on the 31-EDO demo. Press Space to start the transport and listen to the tuning before changing anything.

The Song panel’s Tutorial row loads four songs to take apart: The Grid (patterns, order, tracks and a first chord), 31 Steps of Color (one-cell chords, micro-time, gates and echoes), Motion & Space (automation, sends, VCAs and tempo) and Techno 01 (the guide’s 132 BPM four-bar loop and its 112-bar arrangement). Each opens with a Guided sequence: what to listen for, the view to open, and one edit to try. The Open and Set up buttons put the view, pattern and cell in front of you. They are ordinary projects, so edit them freely and use Save As to keep a copy.

Use the Tuning panel to choose an EDO, a maqam, a Scala file or a keyboard map. The note columns and the spiral are views of the same degrees, so every change of tuning is heard and seen everywhere at once.

The row cursor in the pattern editor is the place notes will land. Move it with the arrow keys; when Follow is on, the editor follows the transport instead.

**Keys:** Space · ↑ ↓ ← → · Home · End · PgUp · PgDn

### 2. Write the first notes

Type a phrase, then decide how fast the rows pass.

The four pattern columns are Note, Instrument (hex), Volume (hex) and FX. Put the cursor in the note column and use the computer-keyboard note map, or play a MIDI controller.

0 writes a note cut and 1 writes a note off. Step in the transport sets how many rows the cursor advances after a written note; Step 0 keeps it in place.

The Roll view (⌘3) shows the same cells as bars: time runs down, the tuning across, and a bar lasts until the next event or gate on its track. Adding a note on another pitch gates the bars already sounding there at their current end when the track has a free polyphonic voice, so the new voice does not shorten them. Click an empty cell to write, and drag before you let go to set the gate; a click on a bar only auditions it, a drag moves it, ⌥-click below its head adds an attack, and right-drag erases. The grid and the roll are two readings of one pattern, not two songs.

Enter moves on without writing. Tab changes track. Shift plus the arrows extends a block, and ⌘C / ⌘V copies it.

The Ops menu under the pattern transforms the selected block: Reverse, Invert, Glissando and Humanize. They act on the rectangle, not just the cursor, and each is one undo step.

**Keys:** Z–M / Q–P · 0 · 1 · Enter · Tab · Shift+arrows · ⌘C · ⌘V · Ops

### 3. Shape a chord

The chord wheel turns intervals into a row.

Open the Chord wheel (⌘K). Every shape is drawn as its Lissajous signature in the tuning that is loaded, so an interval that changes between 12-EDO and 31-EDO changes its figure too.

Hovering a shape auditions it through the cursor’s instrument. Clicking writes the chord at the cursor; dragging a shape out of the ring lets you drop it on any row and track.

Arm the wheel’s rec switch and the shape you rest on is written at the playhead while the transport runs. The row’s notes light up in the spiral, including every voice of a chord.

Chord library… saves the current shape with its inversion and spread as a named voicing, or takes a custom set of intervals in cents. Build a progression from saved voicings, set each step’s root motion and name a favourite motion for reuse, and use the gentle suggestions: they prefer common tones, a fifth or step in the bass, and shapes this tuning can spell exactly; the suggestion bias can lean toward common tones or stepwise motion. Saved progression chips sit beside the Order list; drag one into the order (or click it) to append a copied pattern for every step, with its chord written at row 0.

**Keys:** ⌘K · ↑ ↓ ← → · Enter · Esc · rec

### 4. Walk the spiral

The whole tuning as a keyboard that does not run out of room.

Open the Spiral (⌘J). One turn is one octave; each degree is a piano-like key, with the dark keys placed at the tuning’s nearest piano cents. The window follows the cursor’s octave, so a chord written high does not fall off the end.

The sequence keeps the arrow and Page keys while the spiral is open. The spiral itself walks with [ and ], jumps an octave with { and }, and writes the hovered key with Shift+Enter. Clicking a key writes it at the cursor and leaves the spiral open.

Its rec switch records the hovered key at the playhead. The row’s notes — chord voices included — stay lit while you navigate the sequence, so the spiral is also a readout of the pattern.

**Keys:** ⌘J · [ · ] · { · } · Shift+Enter · Esc · rec

### 5. Grow the arrangement

A pattern is a block; the order is the song.

Set the current pattern’s Rows in the Order panel. Growing adds empty rows and keeps the existing notes and automation; shortening removes the rows past the new end and trims their automation points.

New pat makes a fresh 64-row pattern. Dup copies the selected pattern with its notes, instruments, volumes, effects and automation, so a variation starts from the section you already like.

Use + and − in the Order panel to append or remove order slots. The Arranger shows the same order left to right, with automation curves and audio clips over the blocks; ⌘⌥V or View → Vertical Arranger turns time down so the lanes become columns.

**Keys:** Rows · New pat · Dup · + / − · Arranger

### 6. Automate the whole song

Draw a curve, or record the control you are moving at the playhead.

Pick a lane in the Auto menu under the pattern: an instrument’s volume, filter axes or sample window, or a track’s fader and sends. Click the lane to add a point, drag it to move it, Alt-click or right-click to remove it.

Auto rec (Alt+R) turns the control surface into a recorder. While the transport runs, moving a supported control writes its value on the playing row: instrument Gain and Cutoff, the first Philtermangler’s pad and cutoff/resonance, track faders and sends, and the sample window and loop controls all record.

Each write lands in the pattern that is playing, merges into one undo step, and is visible in both the pattern lane and the whole-song Automation canvas. Stop the transport to stop writing; the curves remain editable by hand.

**Keys:** Alt+R · Auto menu · Automation… · Alt-click

### 7. Mix, save and export

The last decision is what leaves the app.

The Mixer panel holds a fader for every track and VCA, the selected track’s strip and four return buses. Solos, mutes and solo-safe are part of the song; Clear solos is there for the one left on in a track you cannot see.

Save writes a .drmi project with the samples inside. Save As chooses a folder and name; the same base name is used by the export sheet.

Export writes the project, a Standard MIDI file and a WAV bounce. The native host is required for the bounce; the sheet says so before anything is written.

**Keys:** ⌘S · Export · Space

## Reference

### Tuning and notation

A tuning is any EDO, a maqam, a Scala .scl scale, a keyboard map or a system tuning. The root and period are shown in the Tuning panel; the Scale explorer lists each degree with cents, nearest ratio, nearest 12-TET note and maqam name where one exists.

Edit tuning… authors a scale or equal division in Daruma: steps can be entered in cents or as ratios, the period and root are editable, and a Scala .kbm keyboard map can be attached. Save to bank keeps it in My tunings for another song; Export .scl and Export .kbm write it for other software and hardware. Scala omits the implicit root and puts the period last, and the editor writes that form for you.

The first note column uses the selected notation. The chips add other spellings beside it: note names, hex degrees, braille, I Ching hexagrams, the runic, ogham, Old Hungarian, Coptic and Gothic script alphabets, Sargam, Jianpu and the other named pitch systems. The pattern grid and the spiral read the same degree numbers underneath.

A script column writes its glyphs in the script’s order, one glyph per degree, then the period digit, and falls back to hex for a period longer than the table. Sargam and Jianpu name the twelve pitch positions like the other named tables, so they are fully readable in 12-EDO; in another tuning a step takes a name only within a third of a step and no more than 20 cents, otherwise it keeps its numeric label. Jianpu puts a slash before the period, so 1/1 is 1 one period up rather than eleven; the slash is the tracker separator, not Jianpu’s duration dot. Old Hungarian runs right to left in text, but a pattern cell is a single glyph, so the column is not reversed.

### Patterns, order and rows

A pattern has a name, a length in rows, one cell per track and row, and its own automation curves. Order slots point at patterns, so one pattern can appear several times in a song. The Arranger draws those occurrences as blocks on a timeline.

Rows can be grown or shortened from the Order panel. Growing preserves notes and automation; shortening trims both to the new last row. Dup makes a deep copy of the selected pattern; + / − change the order slots around it.

The pattern cursor is independent of the playhead. Follow keeps the editor on the pattern the transport is sounding; with it off you can edit one pattern while hearing another. Focus (Alt+F) hides the tuning and order rails so the pattern fills the window; the same button or key brings them back.

Every panel header folds its panel. The Tuning rail shrinks to a tab, the right sections close under their headers, and the Instrument panel folds from its ▾. The folds are remembered between launches.

The piano roll (⌘3, Alt+P, or View → Piano Roll) is another reading of those cells, not another store: time runs down, the tuning runs across, and a note becomes a bar from its row to the next event or gate on its track. Adding a note on another pitch gates the notes already sounding there at their current end when the track has a free polyphonic voice, so the new attack does not shorten them; a new attack on the same pitch still retriggers it. Click an empty cell to write and drag before you let go to set the gate; a click on a bar only auditions it, a drag moves it, dragging either time edge resizes (the top moves the note head and can cross rows, the bottom sets the gate), and ⌥-click below a bar’s head adds an attack on its pitch. Right-dragging erases; the track chips pick the track, and the other tracks stay faint behind it for context. A newly written note stays put; press it again to drag it. New tracks start with four voices, and the roll raises a track’s voice count when a chord needs more. A chord on an instrument with Mono on is stored, but only one note sounds until Mono is off.

The block Ops menu is for the larger edits: Reverse turns the selected note cells around (automation is separate), Invert mirrors pitches around the block’s low/high axis, Glissando fills the empty rows between a track’s first and last note, and Humanize varies note velocities. ⌘-clicking bars in the roll builds a selection that Del / ⌫ erases or ⌥↑/↓ transposes as one undo step.

### Automation lanes

Automation is stored on the pattern as a set of (owner, target) curves. Instrument lanes use the selected instrument as the owner; track lanes use the track under the cursor. Each point is a row and a 0..1 value; values between points are interpolated and held outside them.

The pattern lane is the precise editor: click adds or moves a point, drag slides it, Alt-click or right-click removes it. The Automation canvas shows every lane over the whole order and is the place to compare a sweep with the arrangement.

Auto rec records a moved control while the transport runs. It writes into the playing pattern at the playing row, so the curve follows the music rather than the editor cursor.

### PolyMetatron

Euclid (⌘E) and PolyMetatron (⌘G) are the two tabs of one rhythm window, opened by the two buttons beside each other. PolyMetatron is a seeded six-voice rhythm engine for minimal techno. Seed is the composition: the same seed, bars, density, evolution and toggles always produce the same hits. Bars sets the section length; Density sets how many Euclidean pulses each auxiliary voice gets; Evolution controls bar-boundary mutations, voice entry and exit, pauses and short rests.

Generative intro starts on one auxiliary voice and delays the kick by a Fibonacci-flavoured interval. Breakbeats exchanges the straight kick and snare figures for break variants and schedules fills. The preview draws each voice against 16-step bars. Write pattern creates a new pattern of bars × 16 rows, maps the six voices to tracks 0–5 and matched Kick / Snare / Hat / Pluck / Bell / Pad instruments, and can append it to the order; existing patterns are not overwritten.

### Motion and modulation

Each instrument has a modulation matrix: five sources (two LFOs, an envelope, a random source and note velocity) and routes with source, destination, depth and an optional second source that scales the depth. The matrix opens in the instrument dock, not a sheet; ⌘⌥M brings it into view and leaves the pattern grid holding the keyboard.

Routes reach pitch, volume, pan, filter cutoff and resonance, sends, the sample start and end, harmonics, timbre, morph, LFO 2 rate, all six vector-shape parameters, and a hosted plugin parameter. Shape destinations follow the loaded figure’s own control names, and move each voice independently.

Plugin-parameter routes are applied by the host while the transport runs, from the same sources and depths, because a hosted plugin owns its parameters on the main thread. They return to the base value when the transport stops. Audio Units, VST3 controllers and CLAP’s clap.params extension publish their parameter lists; a CLAP value is delivered as a parameter event in the next process block.

The matrix is part of the song: routes, plugin targets, ranges and base values are saved with the instrument. A missing plugin keeps its route and shows it as absent instead of silently retargeting it.

### Instruments, effects and mixer

Each instrument has a Sound source, a Voice, and an ordered device chain of effects. Devices can repeat; the chain processes in order. The Voice is a Plaits engine or a vector figure, which draws its shape in stereo. The Voice card draws the engine: the wavetable is a perspective stack of its real frames at the current HARMONICS and TIMBRE, and dragging it across sets MORPH while dragging up sets TIMBRE. HARMONICS sweeps the four banks forward and back, TIMBRE picks the row and MORPH the column. The additive engine shows its partials, the drums their bodies, and the other engines show figures for the macros that shape them. Philtermangler provides the filter shapes and pad; kijambiya provides Alligator’s three parallel filtered channels and pattern player; Sidechain provides the ducking; and Scopes and Lissajous provide the figures.

The Mixer has track faders, VCA groups, a selected-track strip with sends, and four return buses with their own filter, gain and pan. Track mute and solo decide audibility; the gate both engines use is the same one the mixer shows.

A hosted plugin renders its own audio, so its internal controls are not part of the built-in chain. ⌘P opens the plugin browser; the plugin’s own editor can open as a separate window.

A sample instrument’s zones are key ranges over the sample bank. Edit opens the waveform: select a range, then slice it in equal spans or at transients found by the RMS rise. Slice to instrument makes a new sampler whose consecutive degrees play the slices, starting at the current octave; the source sample and instrument stay unchanged.

### Files and export

Projects save as .drmi (the primary document) or .drma (the legacy alias); sample banks use .drbi. A project carries its sample audio inside the document.

Export can write the project, a MIDI file with pitch bends for the tuning, and a WAV bounce. Stems write one WAV per track. A bounce needs the native host; the sheet reports that before it starts.

## Keymap

### Transport and files

| Keys | Action |
| --- | --- |
| Space | Play / stop |
| F1 | Open the Guide (workflow, manual and keymap) |
| Esc | Stop; close the open sheet or picker |
| ⌘S | Save the project |
| ⇧⌘S | Save As |
| ⌘O | Open a project |
| ⇧⌘E | Export |
| ⌘P | Open the plugin browser |
| ⌘Z / ⇧⌘Z | Undo / redo |
| ? | Open the key reference |
| ⌘, | Preferences |

### View and modulation

| Keys | Action |
| --- | --- |
| ⌘1 / ⌘2 / ⌘3 | Pattern / arranger / vertical piano roll |
| Alt+F | Tracker focus: hide or show the tuning and order rails |
| Alt+P | Open the piano roll, or return to the pattern |
| ⌘⌥V | Toggle the vertical arranger |
| 0 | Fit the whole song in the arranger |
| + / − | Zoom the arranger |
| ⌘⌥M | Bring the modulation matrix into view without leaving the grid |
| Route source / dest | Move a parameter from an LFO, envelope, random source or velocity |

### Pattern editing

| Keys | Action |
| --- | --- |
| ↑ ↓ ← → | Move the pattern cursor |
| Shift + arrows | Extend the block selection |
| Tab / Shift+Tab | Next / previous track |
| PgUp / PgDn | Move 16 rows |
| Home / End | First / last row |
| Enter | Advance without writing |
| 0 / 1 | Note cut / note off in the note column |
| Z–M, Q–P | Write the computer-keyboard note map |
| Delete / Backspace | Clear the cursor field |
| ⌘C / ⌘V | Copy / paste the block |
| Alt+↑ / Alt+↓ | Transpose the block by one degree (Shift: period) |
| ⌘E / ⌘G | Open, switch or close the Euclid / PolyMetatron tab |
| Alt+I | Interpolate volume and FX across the block |
| Alt+[ / Alt+] | Shrink / expand the block |
| Alt+Shift+R / I / G / H | Reverse / invert / glissando / humanize the selected note cells |

### Chord wheel, spiral and piano roll

| Keys | Action |
| --- | --- |
| ⌘K | Open / close the chord wheel |
| ⌘3 / Alt+P | Open the vertical piano roll, or return to the pattern |
| Roll click | Write a note in an empty cell |
| Roll drag after a click | Set the new note’s gate |
| Roll drag on a bar | Move the note to another row or pitch |
| Roll ⌥click | Add an attack on a bar’s pitch below its head |
| Roll right-drag / ⇧click | Erase notes (or a note-off gate) under the pointer |
| Roll ⌘click | Add or remove a note in the selection |
| Roll Del / ⌥↑↓ | Erase or transpose the selected notes (Shift: one period) |
| Roll ⇧wheel / ⌘wheel | Slide the pitch window an octave / zoom the rows |
| ⌘J | Open / close the spiral keyboard |
| Chord ↑ ↓ ← → | Walk the shapes |
| Chord Enter | Write the focused shape |
| Spiral [ / ] | Walk one key |
| Spiral { / } | Jump one octave |
| Spiral Shift+Enter | Write the hovered key |
| Spiral arrows / PgUp PgDn | Navigate the sequence while the spiral stays open |
| rec switch | Write the hovered note or chord at the playhead |

### Automation and arrangement

| Keys | Action |
| --- | --- |
| Alt+R | Arm / disarm automation recording |
| Auto menu | Choose the pattern lane |
| Click lane | Add or move an automation point |
| Alt-click / right-click | Remove an automation point |
| Automation… | Open every lane over the whole order |
| Arranger | Switch between pattern and timeline |
| Rows | Set the current pattern length |
| Dup | Duplicate the selected pattern and its automation |

## Effect commands

| Command | Action |
| --- | --- |
| `0xy` | Arpeggio +x/+y degrees |
| `1xx` | Pitch slide up (cents/tick) |
| `2xx` | Pitch slide down (cents/tick) |
| `3xx` | Portamento (xx ticks) |
| `4xy` | Vibrato speed x, depth y |
| `5xy` | Volume slide up x / down y |
| `6xx` | Panning (00–FF) |
| `7xx` | Sample end (position 00–FF) |
| `8xx` | Loop start (position 00–FF) |
| `9xx` | Sample start (position 00–FF) |
| `Dxx` | Loop end (position 00–FF) |
| `Axx` | Set volume (00–40 = 0–100%, 41–80 = 100–200%) |
| `Exx` | Detune ±cents |
| `Bxx` | Jump order |
| `Cxx` | Break row |
| `Fxx` | Set speed / tempo |
| `Gxx` | Low-pass at a cutoff (20 Hz–20 kHz) |
| `Hxx` | High-pass at a cutoff (20 Hz–20 kHz) |
| `Ixx` | Band-pass at a cutoff (20 Hz–20 kHz) |
| `Jxx` | Drive into the soft clip (00–FF) |
| `Lxx` | Fade out over xx ticks (0 = one row) |

A step effect that sets a value — the pitch slides, vibrato, the volume slide, pan, the A volume, detune, the G–J filters and drive, and the L fade — holds from its row until the next note on the track. The note that follows ends it and returns the value to the note’s own or the instrument’s. Arpeggio, glide, the sample-window commands and the song commands stay on their row. A song saved before this rule keeps one-row effects; a new song holds them. The Song panel’s **Hold step effects** switch turns the rule on for an older song, and Undo turns it back.

## The pattern grid

Each row is a step in time. The first column is a note (a degree of the current tuning), then the instrument number, volume and effect command. The chord strip between the row numbers and the tracks draws the row’s Lissajous signature when its notes spell a shape.

