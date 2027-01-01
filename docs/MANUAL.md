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

Double-click an FX cell, press FX… in the Pattern toolbar, or press F1 in the FX column to open the searchable FX reference and picker. Choose a command, set its value or use an example, then press Enter or Insert to write it as one undo step; Esc cancels.

0 writes a note cut and 1 writes a note off. Step in the transport sets how many rows the cursor advances after a written note; Step 0 keeps it in place.

The Scroll view (⌘3) shows the same cells as bars: time runs down, the tuning across, and a bar lasts until the next event or gate on its track. Adding a note on another pitch gates the bars already sounding there at their current end, and every scroll edit that adds, moves or removes an event holds the notes before it at their current ends, so editing one note never changes the length of another. A drawn gate snaps to whole ticks from the note’s own start; moving a bar keeps its length, clamped at the pattern end; a note without an explicit gate stops at the next event’s micro-timed or swung frame. Click an empty cell to write, and drag before you let go to set the gate; a click on a bar only auditions it, a drag moves it, ⌥-click below its head adds an attack, and right-drag erases. The grid and the scroll are two readings of one pattern, not two songs.

Enter moves on without writing. Tab changes track. Shift plus the arrows extends a block, and ⌘C / ⌘V copies it.

The Ops menu under the pattern transforms the selected block: Reverse, Invert, Glissando and Humanize. They act on the rectangle, not just the cursor, and each is one undo step.

**Keys:** Z–M / Q–P · 0 · 1 · Enter · Tab · Shift+arrows · ⌘C · ⌘V · Ops · FX… · F1

### 3. Shape a chord

Chordomat turns intervals into a row.

Open Chordomat with ⌘K or its signature icon button in the Pattern toolbar. Every shape is drawn as its Lissajous signature in the tuning that is loaded, so an interval that changes between 12-EDO and 31-EDO changes its figure too.

Hovering a shape auditions it through the cursor’s instrument. Clicking writes the whole chord into one cell on the selected track, with its voices stacked in that track’s pitch columns, and raises the track’s voice count to fit; dragging a shape out of the ring lets you drop it on any row and track, again keeping every voice on that one track. Chordomat never spreads a chord across tracks: every voice stays on the one selected track.

Both Chordomat and Snail Keys share a Length selector: Auto, 1/2 row, or 1, 2, 4, 8 or 16 rows. Auto keeps the tracker rule (the note runs until the next event on its track); any other choice writes an explicit gate in ticks at the current song speed, clamped at the pattern end. The choice is remembered with the chord writer.

Its hold switch keeps the chosen or hovered shape sounding indefinitely: turn hold on to latch the chord you are resting on or have picked, and click hold off (or press Stop) to release it.

Arm Chordomat’s rec switch and the shape you rest on is written at the playhead while the transport runs. The row’s notes light up in Snail Keys, including every voice of a chord.

Chord library… saves the current shape with its inversion and spread as a named voicing, or takes a custom set of intervals in cents. Build a progression from saved voicings, set each step’s root motion and name a favourite motion for reuse, and use the gentle suggestions: they prefer common tones, a fifth or step in the bass, and shapes this tuning can spell exactly; the suggestion bias can lean toward common tones or stepwise motion. Saved progression chips sit beside the Order list; drag one into the order (or click it) to append a copied pattern for every step, with its chord written at row 0 on the selected track using the current Length.

**Keys:** ⌘K · ↑ ↓ ← → · Enter · Esc · rec · hold

### 4. Walk Snail Keys

Snail Keys is the whole tuning as a keyboard that does not run out of room.

Open Snail Keys with ⌘J or its spiral icon button in the Pattern toolbar. One turn is one octave; each degree is a piano-like key, with the dark keys placed at the tuning’s nearest piano cents. The window follows the cursor’s octave, so a chord written high does not fall off the end.

The sequence keeps the arrow and Page keys while Snail Keys is open. The spiral itself walks with [ and ], jumps an octave with { and }, and writes the hovered key with Shift+Enter. With Hold off, clicking a key writes it at the cursor and leaves Snail Keys open.

Its hold switch builds a chord from held keys, up to four together. With Hold on, resting on a key past the dwell adds it to the held set, and clicking a key or pressing Shift+Enter toggles it in or out. When two or more keys are held, the empty bottom-right space of the window shows the held chord’s Lissajous signature, its shape name and mood when it matches a Chordomat shape, or “unclassified” with the real intervals when it does not. Every voice lists its interval above the lowest key and its nearest just ratio. The name on that card links back to Chordomat: click a named shape to select it in Chordomat, opening the wheel if it is closed, or click an unclassified chord’s name to open the nearest shape.

Pressing Return with Hold on commits the held keys as one chord cell on the cursor track at the cursor row: the lowest key goes in the note column and the other voices stack in its pitch columns, raising the track’s voice count to fit. The cursor then advances one row, as a note write does, so the next chord lands on the next row. Pattern, Piano Roll and the scroll show the chord at once. The held selection stays lit and sounding, so a chord can be changed and committed again; Return with no held keys writes the hovered key, and Shift+Enter with Hold off still writes a single note. The Length selector beside the readout is shared with Chordomat and sets the gate for both clicked keys and committed held chords. Turn Hold off or press Stop to release the held sound.

Its rec switch records the hovered key at the playhead, and with Hold on it records the whole held chord at the playhead each time the held set changes. The row’s notes — chord voices included — stay lit while you navigate the sequence, so Snail Keys is also a readout of the pattern.

Chordomat, Snail Keys and Piano Keys can stay open together: opening one does not close the others, clicking in any of their windows leaves the rest open, and each keeps its own position, Hold and readout. Opening the second picker fits Chordomat and Snail Keys inside the screen — side by side, stacked, or against opposite edges — and the ⤢ button in either titlebar fits them again; the places are remembered. All three share the four audition voices, so auditioning or holding a sound in one turns the others’ Hold off so their switches match what sounds, and the window that lost Hold shows a short note naming the picker that took the sound. With both pickers open, [ ] { } always walk Snail Keys, arrows walk Chordomat, and Return commits Snail Keys’ held chord while its Hold is on and picks the wheel’s shape otherwise. While the picker windows are open together, each window lights what the others select: the chord Chordomat shows (hovered, held or chosen, with its inversion and voicing) lights its keys in Snail Keys and Piano Keys; keys held in Snail Keys or Piano Keys while Hold is on, else the hovered key, light in the other keyboard, and a held chord draws a dashed ring round the matching or nearest shape on Chordomat’s wheel.

**Keys:** ⌘J · [ · ] · { · } · Shift+Enter · Return · Esc · rec · hold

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

The Mixer tab in the centre holds a strip for the master, every track and VCA, and the four return buses. Each track strip carries its fader, mute and solo, VCA group, voice count, sends and solo-safe. Solos, mutes and solo-safe are part of the song; Clear solos is there for the one left on in a track you cannot see.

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

The piano scroll (⌘3, Alt+P, or View → Piano Scroll) is another reading of those cells, not another store: time runs down, the tuning runs across, and a note becomes a bar from its row to the next event or gate on its track. Adding a note on another pitch gates the notes already sounding there at their current end, and every scroll edit that adds, moves or removes an event holds the notes before it at their current ends, so editing one note never changes the length of another; a new attack on the same pitch still retriggers it. Click an empty cell to write and drag before you let go to set the gate; a click on a bar only auditions it, a drag moves it, dragging either time edge resizes (the top moves the note head and can cross rows, the bottom sets the gate), and ⌥-click below a bar’s head adds an attack on its pitch. Right-dragging erases; the track chips pick the track, and the other tracks stay faint behind it for context. A newly written note stays put; press it again to drag it. A drawn gate snaps to whole ticks from the note’s own start; moving a bar keeps its length, clamped at the pattern end, and a note without an explicit gate ends at the next event’s own micro-timed or swung frame. New tracks start with four voices, and the scroll raises a track’s voice count when a chord needs more. A chord on an instrument with Mono on is stored, but only one note sounds until Mono is off.

The block Ops menu is for the larger edits: Reverse turns the selected note cells around (automation is separate), Invert mirrors pitches around the block’s low/high axis, Glissando fills the empty rows between a track’s first and last note, and Humanize varies note velocities. ⌘-clicking bars in the scroll builds a selection that Del / ⌫ erases or ⌥↑/↓ transposes as one undo step.

### Automation lanes

Automation is stored on the pattern as a set of (owner, target) curves. Instrument lanes use the selected instrument as the owner; track lanes use the track under the cursor. Each point is a row and a 0..1 value; values between points are interpolated and held outside them.

The pattern lane is the precise editor: click adds or moves a point, drag slides it, Alt-click or right-click removes it. The Automation canvas shows every lane over the whole order and is the place to compare a sweep with the arrangement.

Auto rec records a moved control while the transport runs. It writes into the playing pattern at the playing row, so the curve follows the music rather than the editor cursor.

### Piano Keys

Piano Keys (⌘I or its keyboard icon button in the Pattern toolbar) opens Daruma’s on-screen piano window in the shape of Reason’s On-screen Piano Keys. The keyboard has one key per degree of the loaded tuning: two octaves plus the top root, with the dark keys placed at the tuning’s nearest piano cents, so 12-EDO reads as a piano and 31-EDO shows its own steps on the same keyboard. The overview strip above it shows ten octaves, highlights the keys sounding and marks the visible range; click the strip or its arrows to change octave.

Mouse mode plays with the pointer: press a key, or drag across the keys for a glissando; typing still writes notes in the pattern behind the window. Computer Keys mode plays with Daruma’s note map, Z–M in the lower octave and Q–U in the upper octave, and − / = change octave. The window uses the app-wide octave and tuning, and plays the selected instrument on four audition voices, one per held key, so releasing one key never cuts another.

Repeat retriggers the keys you hold once per row at the song tempo. Hold latches pressed keys, and pressing a latched key again releases it. Sustain keeps released keys ringing like a pedal until it is turned off. Velocity (1–127, default 98) sets the loudness and Velocity Variation adds None, Subtle (±10) or Wide (±25) random spread on each press. The shared REC switch records the keys you hold at the playhead while the transport runs, writing one note or one chord cell on the selected track with Velocity in the volume column and the shared note Length as the gate. Piano Keys stays open beside Chordomat and Snail Keys and shares the four audition voices with them: when another window takes the sound, Hold turns off and the footer says who took it.

### PolyMetatron

Euclid (⌘E) and PolyMetatron (⌘G) are the two tabs of one rhythm window, opened by their Pattern toolbar buttons beside each other or by hotkey. PolyMetatron’s button carries its own hexagon-and-pulse icon. PolyMetatron is a seeded six-voice rhythm engine for minimal techno. Seed is the composition: the same seed, bars, density, evolution and toggles always produce the same hits. Type a seed for an exact value, or click and drag its scrollbar; the dice picks a new seed. Bars sets the section length; Density sets how many Euclidean pulses each auxiliary voice gets; Evolution controls bar-boundary mutations, voice entry and exit, pauses and short rests.

Generative intro starts on one auxiliary voice and delays the kick by a Fibonacci-flavoured interval. Breakbeats exchanges the straight kick and snare figures for break variants and schedules fills. The preview draws each voice against 16-step bars. Write pattern creates a new pattern of bars × 16 rows, maps the six voices to tracks 0–5 and matched Kick / Snare / Hat / Pluck / Bell / Pad instruments, and can append it to the order; existing patterns are not overwritten.

### Motion and modulation

Each instrument has a modulation matrix: five sources (two LFOs, an envelope, a random source and note velocity) and routes with source, destination, depth and an optional second source that scales the depth. The matrix opens in the instrument dock, not a sheet; ⌘⌥M brings it into view and leaves the pattern grid holding the keyboard.

Routes reach pitch, volume, pan, filter cutoff and resonance, sends, the sample start and end, harmonics, timbre, morph, LFO 2 rate, all six vector-shape parameters, and a hosted plugin parameter. Shape destinations follow the loaded figure’s own control names, and move each voice independently.

Plugin-parameter routes are applied by the host while the transport runs, from the same sources and depths, because a hosted plugin owns its parameters on the main thread. They return to the base value when the transport stops. Audio Units, VST3 controllers and CLAP’s clap.params extension publish their parameter lists; a CLAP value is delivered as a parameter event in the next process block.

The matrix is part of the song: routes, plugin targets, ranges and base values are saved with the instrument. A missing plugin keeps its route and shows it as absent instead of silently retargeting it.

### Instruments, effects and mixer

Each instrument has a Sound source, a Voice, and an ordered device chain of effects. Devices can repeat; the chain processes in order. The Voice is a Plaits engine or a vector figure, which draws its shape in stereo. The Voice card draws the engine: the wavetable is a perspective stack of its real frames at the current HARMONICS and TIMBRE, and dragging it across sets MORPH while dragging up sets TIMBRE. HARMONICS sweeps the four banks forward and back, TIMBRE picks the row and MORPH the column. The additive engine shows its partials, the drums their bodies, and the other engines show figures for the macros that shape them. Philtermangler provides the filter shapes and pad; kijambiya provides Alligator’s three parallel filtered channels and pattern player; Sidechain provides the ducking; and Scopes and Lissajous provide the figures.

The Mixer tab in the centre holds a master strip, a strip for every track (fader, mute, solo, VCA group, voice count, sends and solo-safe), VCA groups and four return buses with their own filter, gain and pan. Track mute and solo decide audibility; the gate both engines use is the same one the mixer shows.

The Load tab in Studio shows a CPU estimate per track and the real master headroom, and holds Freeze and Unfreeze for the selected track.

A hosted plugin renders its own audio, so its internal controls are not part of the built-in chain. ⌘P opens the plugin browser; the plugin’s own editor can open as a separate window.

A sample instrument’s zones are key ranges over the sample bank. Edit opens the waveform: select a range, then slice it in equal spans or at transients found by the RMS rise. Slice to instrument makes a new sampler whose consecutive degrees play the slices, starting at the current octave; the source sample and instrument stay unchanged.

### Files and export

Projects save as .drmi (the primary document) or .drma (the legacy alias); sample banks use .drbi. A project carries its sample audio inside the document.

File → New (⌘N) opens the start screen: start a new project, open a file, or load the built-in demo.

Export can write the project, a MIDI file with pitch bends for the tuning, and a WAV bounce. Stems write one WAV per track. A bounce needs the native host; the sheet reports that before it starts.

## Keymap

### Transport and files

| Keys | Action |
| --- | --- |
| Space | Play / stop |
| F1 | Open the Guide; in the FX column, open the FX reference at the current command |
| Esc | Stop; close the open sheet or picker |
| ⌘N | Open the start screen to start a new project |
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
| ⌘1 / ⌘2 / ⌘3 / ⌘4 | Pattern / arranger / vertical piano scroll / mixer |
| Alt+F | Tracker focus: hide or show the tuning and order rails |
| Alt+P | Open the piano scroll, or return to the pattern |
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
| Shift+Home / Shift+End | Extend the selection to the first / last row |
| Alt+Shift+N / D | New pattern / duplicate the current pattern |
| Alt+Shift+O / X | Add the current pattern to the order / remove the selected order slot (keep at least one) |
| Alt+PageUp / PageDown | Previous / next order slot (wraps at both ends) |
| Tab / Shift+Tab | Next / previous track |
| PgUp / PgDn | Move 16 rows |
| Home / End | First / last row |
| Enter | Advance without writing |
| 0 / 1 | Note cut / note off in the note column |
| Z–M, Q–P | Write the computer-keyboard note map |
| Double-click FX cell / FX… | Open the FX picker for that cell or the cursor cell |
| FX picker ↑ ↓ / ← → | Choose a command result; Enter, Insert or Use example writes it, Esc cancels |
| / | In the FX picker or FX reference, move to the search box |
| Delete / Backspace | Clear the cursor field |
| ⌘C / ⌘X / ⌘V | Copy / cut / paste the selected cells |
| ⌘D | Duplicate the cell at the next edit step, or the selected block directly below (overwrites rows below; clips at the pattern end) |
| ⌘A | Select the whole pattern |
| Alt+Shift+T / L / A | Select the whole cursor track / row (line); collapse the selection |
| Alt+Enter / Alt+Shift+Enter | Insert an empty row at the cursor on the current track / all tracks |
| Alt+Backspace / Alt+Shift+Backspace | Delete the cursor row on the current track / all tracks (rows below move up) |
| Alt+Shift+→ / ← | Add / remove a note column (voice) on the cursor track, 1–8 |
| Alt+Shift+M / S | Mute / solo the cursor track |
| Alt+. / Alt+, | Increase / decrease the edit step (0–16) |
| Alt+↑ / Alt+↓ | Transpose the block by one degree (Shift: period) |
| ⌘E / ⌘G | Open, switch or close the Euclid / PolyMetatron tab |
| Alt+I | Interpolate volume and FX across the block |
| Alt+[ / Alt+] | Shrink / expand the block |
| Alt+Shift+R / I / G / H | Reverse / invert / glissando / humanize the selected note cells |

### Chordomat, Snail Keys, Piano Keys and piano scroll

| Keys | Action |
| --- | --- |
| ⌘K | Open / close Chordomat |
| ⌘3 / Alt+P | Open the vertical piano scroll, or return to the pattern |
| Scroll click | Write a note in an empty cell |
| Scroll drag after a click | Set the new note’s gate |
| Scroll drag on a bar | Move the note to another row or pitch |
| Scroll ⌥click | Add an attack on a bar’s pitch below its head |
| Scroll right-drag / ⇧click | Erase notes (or a note-off gate) under the pointer |
| Scroll ⌘click | Add or remove a note in the selection |
| Scroll Del / ⌥↑↓ | Erase or transpose the selected notes (Shift: one period) |
| Scroll ⇧wheel / ⌘wheel | Slide the pitch window an octave / zoom the rows |
| ⌘J | Open / close Snail Keys |
| Chord ↑ ↓ ← → | Walk the shapes |
| Chord Enter | Write the focused shape |
| Spiral [ / ] | Walk one key |
| Spiral { / } | Jump one octave |
| Spiral Shift+Enter | Write the hovered key; with Hold on, toggle it in the held chord |
| Spiral Return | With Hold on, commit the held keys as one chord cell and advance the row |
| Spiral arrows / PgUp PgDn | Navigate the sequence while the spiral stays open |
| Length selector | Chordomat or Snail Keys: choose Auto or a row length (1/2, 1, 2, 4, 8, 16 rows) for committed notes and chords; every voice stays on the selected track |
| ⌘I | Open / close Piano Keys |
| Piano Mouse / Computer Keys | Play with the pointer or with Z–M and Q–U; − / = change octave in Computer Keys mode |
| Piano Repeat / Hold / Sustain | Retrigger held keys once per row / latch keys until pressed again / keep released keys ringing until Sustain is off |
| Piano Velocity / Variation | Set loudness (1–127) and the random spread added on each press (None, Subtle, Wide) |
| Piano REC | While the transport runs, write the held keys at the playhead as one note or chord cell, Velocity in the volume column |
| rec switch | Write the hovered note or chord at the playhead |
| hold switch | Hold the chosen chord or key(s) indefinitely; in Snail Keys, click toggles held keys and Return commits the held chord |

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

### Reading an FX code

- Cxx means one command character and two hex digits. Commands G–L are codes 16–21 (K is reserved).
- xy splits the byte into high and low nibbles: x is the high nibble and y is the low nibble.
- Fxx: 01–1F sets speed in ticks per row; 20–FF sets tempo in BPM. Here 20 is hex, or 32 in decimal.
- Hold rule: with Hold step effects on, value effects last until the next note. Old songs without fxHold use one-row effects until the switch is turned on.
- 00 can mean “repeat the held byte”, a real value (silence, 20 Hz, one-row fade) or “do nothing”. Each entry states its own meaning.
- One FX command fits in a cell. Bxx and Cxx act at pattern end and can be placed on different tracks or rows.
- K and M–V are reserved: the FX column stores them, but they have no playback and the picker never offers them.

| Code | Command | Value and range | Example | Timing |
| --- | --- | --- | --- | --- |
| `0xy` | Arpeggio | x, y: degree offsets 0–F each | `037`: root, +3 degrees, +7 degrees over three ticks; `05C`: root, +5 degrees, +12 degrees over three ticks | Row only |
| `1xx` | Pitch slide up | 00–FF cents per tick | `110`: +16 cents per tick; `1FF`: +255 cents per tick (maximum) | Holds |
| `2xx` | Pitch slide down | 00–FF cents per tick | `220`: −32 cents per tick; `2FF`: −255 cents per tick (maximum) | Holds |
| `3xx` | Glide | 00–FF ticks to target note; 00 uses instrument Glide | `310`: 16-tick glide from the previous note; `300`: use the instrument's Glide time | Note start |
| `4xy` | Vibrato | x: speed 0–F; y: depth 0–F | `448`: speed 4, depth 8; `4FF`: maximum speed and depth | Holds |
| `5xy` | Volume slide | x: up 0–F; y: down 0–F | `504`: down 4/48 ≈ 8.3% of full level per tick; `540`: up 4/48 ≈ 8.3% of full level per tick | Holds |
| `6xx` | Pan | 00 left, 80 centre, FF right | `680`: centre; `600`: left; `6FF`: right | Holds |
| `7xx` | Sample end | 00–FF = 0–100% of buffer | `7C0`: end at 75% of the buffer; `7FF`: end at 100% of the buffer | Window state |
| `8xx` | Loop start | 00–FF = 0–100% of buffer | `880`: loop start near 50%; does not enable looping; `800`: loop start at 0% of the buffer | Window state |
| `9xx` | Sample start | 00–FF = 0–100% of buffer | `980`: start at 50% of the buffer; `9FF`: start at 100% of the buffer | Window state |
| `Axx` | Volume | 00 silence, 40 100%, 80 200%; above 80 clamps | `A40`: 100% of the note level; `A80`: 200% of the note level; `A00`: silence | Holds |
| `Bxx` | Jump order | 00–FF zero-based order slot | `B02`: jump to order slot 2 at pattern end; `B00`: jump to order slot 0 at pattern end | Pattern end |
| `Cxx` | Break row | 00–FF zero-based row | `C10`: continue at row 16 of the next pattern; `C00`: continue at row 0 of the next pattern | Pattern end |
| `Dxx` | Loop end | 00–FF = 0–100% of buffer | `DC0`: loop end at 75% of the buffer; `DFF`: loop end at 100% of the buffer | Window state |
| `Exx` | Detune | 00–FF = −128 to +127 cents; 80 is 0 | `E88`: +8 cents; `E78`: −8 cents; `E80`: 0 cents (no detune) | Holds |
| `Fxx` | Speed / tempo | 01–1F speed 1–31 ticks/row; 20–FF tempo 32–255 BPM | `F06`: speed 6 ticks per row; `F84`: tempo 132 BPM | When read |
| `Gxx` | Low-pass | 00–FF cutoff, 20 Hz–20 kHz exponential | `G40`: ≈ 113 Hz; `G80`: ≈ 641 Hz; `GFF`: 20 kHz | Holds |
| `Hxx` | High-pass | 00–FF cutoff, 20 Hz–20 kHz exponential | `H80`: ≈ 641 Hz; `HFF`: 20 kHz | Holds |
| `Ixx` | Band-pass | 00–FF cutoff, 20 Hz–20 kHz exponential | `I80`: ≈ 641 Hz; `IFF`: 20 kHz | Holds |
| `Jxx` | Drive | 00–FF = 0–100% into soft clip | `J80`: ≈ 50% drive; `JFF`: 100% drive (full soft clip) | Holds |
| `Lxx` | Fade out | 00–FF ticks to silence; 00 = one row | `L10`: 16-tick fade to silence; `L00`: one-row fade (uses the current speed); `LFF`: 255-tick fade to silence | Holds until silent |

A step effect that sets a value — the pitch slides, vibrato, the volume slide, pan, the A volume, detune, the G–J filters and drive, and the L fade — holds from its row until the next note on the track. The note that follows ends it and returns the value to the note’s own or the instrument’s. Arpeggio, glide, the sample-window commands and the song commands stay on their row. A song saved before this rule keeps one-row effects; a new song holds them. The Song panel’s **Hold step effects** switch turns the rule on for an older song, and Undo turns it back. The `edo-host` renderer plays arpeggio, pitch slides, detune, vibrato, volume slides, A, fades and G–J filters/drive, pan, the sample-window commands, and song flow (B/C jumps and breaks, F speed and tempo); the Blood fallback renderer ignores step effects.

In the app, the Guide’s **FX** tab shows the same records as a searchable reference. Double-click an FX cell, press **FX…** in the Pattern toolbar, or press F1 in the FX column to open it as a picker; the picker writes one effect at the cursor and closes, leaving one undo step. The FX column still accepts typed codes; K and M–V stay typeable and saved, report “Unused effect FX K” in the status line, and never appear in the picker.

## The pattern grid

Each row is a step in time. The first column is a note (a degree of the current tuning), then the instrument number, volume and effect command. The chord strip between the row numbers and the tracks draws the row’s Lissajous signature when its notes spell a shape.

