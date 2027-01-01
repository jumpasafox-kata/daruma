// The path through Daruma, and the reference generated from it.
//
// The app's help sheet is a pile of facts. This is the other shape: the order a
// new song is actually made in — hear the tuning, write notes, shape a chord,
// walk the spiral, grow the arrangement, automate it, mix it and export it.
// The guide renders these steps; scripts/manual.ts renders the same records as
// Markdown, so the manual cannot drift away from the buttons it describes.

import { FX_REFERENCE_HEADING, FX_REFERENCE_INTRO, stepFxMarkdownTable } from './stepfx';

export type GuideActionId =
  | 'play'
  | 'pattern'
  | 'chord'
  | 'spiral'
  | 'new-pattern'
  | 'duplicate-pattern'
  | 'arranger'
  | 'automation'
  | 'auto-canvas'
  | 'auto-record'
  | 'export'
  | 'help';

export interface GuideAction {
  id: GuideActionId;
  label: string;
}

export interface WorkflowStep {
  id: string;
  title: string;
  lead: string;
  body: string[];
  keys: string[];
  actions: GuideAction[];
}

export interface KeymapRow {
  keys: string;
  action: string;
}

export interface KeymapGroup {
  title: string;
  rows: KeymapRow[];
}

export interface ManualSection {
  title: string;
  body: string[];
}

/**
 * The seven steps are deliberately a loop, not a feature list: each one leaves
 * the song in a state the next one can use. Chord and spiral sit together
 * because they answer the same question — what pitches go on this row — one
 * with shapes and one with a keyboard.
 */
export const WORKFLOW_STEPS: WorkflowStep[] = [
  {
    id: 'hear',
    title: 'Hear the tuning',
    lead: 'Start from sound, not from an empty grid.',
    body: [
      'Daruma opens on the 31-EDO demo. Press Space to start the transport and listen to the tuning before changing anything.',
      'The Song panel’s Tutorial row loads four songs to take apart: The Grid (patterns, order, tracks and a first chord), 31 Steps of Color (one-cell chords, micro-time, gates and echoes), Motion & Space (automation, sends, VCAs and tempo) and Techno 01 (the guide’s 132 BPM four-bar loop and its 112-bar arrangement). Each opens with a Guided sequence: what to listen for, the view to open, and one edit to try. The Open and Set up buttons put the view, pattern and cell in front of you. They are ordinary projects, so edit them freely and use Save As to keep a copy.',
      'Use the Tuning panel to choose an EDO, a maqam, a Scala file or a keyboard map. The note columns and the spiral are views of the same degrees, so every change of tuning is heard and seen everywhere at once.',
      'The row cursor in the pattern editor is the place notes will land. Move it with the arrow keys; when Follow is on, the editor follows the transport instead.',
    ],
    keys: ['Space', '↑ ↓ ← →', 'Home', 'End', 'PgUp', 'PgDn'],
    actions: [
      { id: 'play', label: 'Play / stop' },
      { id: 'pattern', label: 'Show pattern' },
    ],
  },
  {
    id: 'write',
    title: 'Write the first notes',
    lead: 'Type a phrase, then decide how fast the rows pass.',
    body: [
      'The four pattern columns are Note, Instrument (hex), Volume (hex) and FX. Put the cursor in the note column and use the computer-keyboard note map, or play a MIDI controller.',
      'Double-click an FX cell, press FX… in the Pattern toolbar, or press F1 in the FX column to open the searchable FX reference and picker. Choose a command, set its value or use an example, then press Enter or Insert to write it as one undo step; Esc cancels.',
      '0 writes a note cut and 1 writes a note off. Step in the transport sets how many rows the cursor advances after a written note; Step 0 keeps it in place.',
      'The Scroll view (⌘3) shows the same cells as bars: time runs down, the tuning across, and a bar lasts until the next event or gate on its track. Adding a note on another pitch gates the bars already sounding there at their current end, and every scroll edit that adds, moves or removes an event holds the notes before it at their current ends, so editing one note never changes the length of another. A drawn gate snaps to whole ticks from the note’s own start; moving a bar keeps its length, clamped at the pattern end; a note without an explicit gate stops at the next event’s micro-timed or swung frame. Click an empty cell to write, and drag before you let go to set the gate; a click on a bar only auditions it, a drag moves it, ⌥-click below its head adds an attack, and right-drag erases. The grid and the scroll are two readings of one pattern, not two songs.',
      'Enter moves on without writing. Tab changes track. Shift plus the arrows extends a block, and ⌘C / ⌘V copies it.',
      'The Ops menu under the pattern transforms the selected block: Reverse, Invert, Glissando and Humanize. They act on the rectangle, not just the cursor, and each is one undo step.',
    ],
    keys: ['Z–M / Q–P', '0', '1', 'Enter', 'Tab', 'Shift+arrows', '⌘C', '⌘V', 'Ops', 'FX…', 'F1'],
    actions: [
      { id: 'pattern', label: 'Back to the grid' },
      { id: 'help', label: 'Open key reference' },
    ],
  },
  {
    id: 'chord',
    title: 'Shape a chord',
    lead: 'Chordomat turns intervals into a row.',
    body: [
      'Open Chordomat with ⌘K or its signature icon button in the Pattern toolbar. Every shape is drawn as its Lissajous signature in the tuning that is loaded, so an interval that changes between 12-EDO and 31-EDO changes its figure too.',
      'Hovering a shape auditions it through the cursor’s instrument. Clicking writes the whole chord into one cell on the selected track, with its voices stacked in that track’s pitch columns, and raises the track’s voice count to fit; dragging a shape out of the ring lets you drop it on any row and track, again keeping every voice on that one track. Chordomat never spreads a chord across tracks: every voice stays on the one selected track.',
      'Both Chordomat and Snail Keys share a Length selector: Auto, 1/2 row, or 1, 2, 4, 8 or 16 rows. Auto keeps the tracker rule (the note runs until the next event on its track); any other choice writes an explicit gate in ticks at the current song speed, clamped at the pattern end. The choice is remembered with the chord writer.',
      'Its hold switch keeps the chosen or hovered shape sounding indefinitely: turn hold on to latch the chord you are resting on or have picked, and click hold off (or press Stop) to release it.',
      'Arm Chordomat’s rec switch and the shape you rest on is written at the playhead while the transport runs. The row’s notes light up in Snail Keys, including every voice of a chord.',
      'Chord library… saves the current shape with its inversion and spread as a named voicing, or takes a custom set of intervals in cents. Build a progression from saved voicings, set each step’s root motion and name a favourite motion for reuse, and use the gentle suggestions: they prefer common tones, a fifth or step in the bass, and shapes this tuning can spell exactly; the suggestion bias can lean toward common tones or stepwise motion. Saved progression chips sit beside the Order list; drag one into the order (or click it) to append a copied pattern for every step, with its chord written at row 0 on the selected track using the current Length.',
    ],
    keys: ['⌘K', '↑ ↓ ← →', 'Enter', 'Esc', 'rec', 'hold'],
    actions: [
      { id: 'chord', label: 'Open Chordomat' },
      { id: 'spiral', label: 'See it in Snail Keys' },
    ],
  },
  {
    id: 'spiral',
    title: 'Walk Snail Keys',
    lead: 'Snail Keys is the whole tuning as a keyboard that does not run out of room.',
    body: [
      'Open Snail Keys with ⌘J or its spiral icon button in the Pattern toolbar. One turn is one octave; each degree is a piano-like key, with the dark keys placed at the tuning’s nearest piano cents. The window follows the cursor’s octave, so a chord written high does not fall off the end.',
      'The sequence keeps the arrow and Page keys while Snail Keys is open. The spiral itself walks with [ and ], jumps an octave with { and }, and writes the hovered key with Shift+Enter. With Hold off, clicking a key writes it at the cursor and leaves Snail Keys open.',
      'Its hold switch builds a chord from held keys, up to four together. With Hold on, resting on a key past the dwell adds it to the held set, and clicking a key or pressing Shift+Enter toggles it in or out. When two or more keys are held, the empty bottom-right space of the window shows the held chord’s Lissajous signature, its shape name and mood when it matches a Chordomat shape, or “unclassified” with the real intervals when it does not. Every voice lists its interval above the lowest key and its nearest just ratio. The name on that card links back to Chordomat: click a named shape to select it in Chordomat, opening the wheel if it is closed, or click an unclassified chord’s name to open the nearest shape.',
      'Pressing Return with Hold on commits the held keys as one chord cell on the cursor track at the cursor row: the lowest key goes in the note column and the other voices stack in its pitch columns, raising the track’s voice count to fit. The cursor then advances one row, as a note write does, so the next chord lands on the next row. Pattern, Piano Roll and the scroll show the chord at once. The held selection stays lit and sounding, so a chord can be changed and committed again; Return with no held keys writes the hovered key, and Shift+Enter with Hold off still writes a single note. The Length selector beside the readout is shared with Chordomat and sets the gate for both clicked keys and committed held chords. Turn Hold off or press Stop to release the held sound.',
      'Its rec switch records the hovered key at the playhead, and with Hold on it records the whole held chord at the playhead each time the held set changes. The row’s notes — chord voices included — stay lit while you navigate the sequence, so Snail Keys is also a readout of the pattern.',
      'Chordomat, Snail Keys and Piano Keys can stay open together: opening one does not close the others, clicking in any of their windows leaves the rest open, and each keeps its own position, Hold and readout. Opening the second picker fits Chordomat and Snail Keys inside the screen — side by side, stacked, or against opposite edges — and the ⤢ button in either titlebar fits them again; the places are remembered. All three share the four audition voices, so auditioning or holding a sound in one turns the others’ Hold off so their switches match what sounds, and the window that lost Hold shows a short note naming the picker that took the sound. With both pickers open, [ ] { } always walk Snail Keys, arrows walk Chordomat, and Return commits Snail Keys’ held chord while its Hold is on and picks the wheel’s shape otherwise. While the picker windows are open together, each window lights what the others select: the chord Chordomat shows (hovered, held or chosen, with its inversion and voicing) lights its keys in Snail Keys and Piano Keys; keys held in Snail Keys or Piano Keys while Hold is on, else the hovered key, light in the other keyboard, and a held chord draws a dashed ring round the matching or nearest shape on Chordomat’s wheel.',
    ],
    keys: ['⌘J', '[', ']', '{', '}', 'Shift+Enter', 'Return', 'Esc', 'rec', 'hold'],
    actions: [
      { id: 'spiral', label: 'Open Snail Keys' },
      { id: 'chord', label: 'Open Chordomat' },
    ],
  },
  {
    id: 'grow',
    title: 'Grow the arrangement',
    lead: 'A pattern is a block; the order is the song.',
    body: [
      'Set the current pattern’s Rows in the Order panel. Growing adds empty rows and keeps the existing notes and automation; shortening removes the rows past the new end and trims their automation points.',
      'New pat makes a fresh 64-row pattern. Dup copies the selected pattern with its notes, instruments, volumes, effects and automation, so a variation starts from the section you already like.',
      'Use + and − in the Order panel to append or remove order slots. The Arranger shows the same order left to right, with automation curves and audio clips over the blocks; ⌘⌥V or View → Vertical Arranger turns time down so the lanes become columns.',
    ],
    keys: ['Rows', 'New pat', 'Dup', '+ / −', 'Arranger'],
    actions: [
      { id: 'new-pattern', label: 'New pattern' },
      { id: 'duplicate-pattern', label: 'Duplicate pattern' },
      { id: 'arranger', label: 'Open arranger' },
    ],
  },
  {
    id: 'automate',
    title: 'Automate the whole song',
    lead: 'Draw a curve, or record the control you are moving at the playhead.',
    body: [
      'Pick a lane in the Auto menu under the pattern: an instrument’s volume, filter axes or sample window, or a track’s fader and sends. Click the lane to add a point, drag it to move it, Alt-click or right-click to remove it.',
      'Auto rec (Alt+R) turns the control surface into a recorder. While the transport runs, moving a supported control writes its value on the playing row: instrument Gain and Cutoff, the first Philtermangler’s pad and cutoff/resonance, track faders and sends, and the sample window and loop controls all record.',
      'Each write lands in the pattern that is playing, merges into one undo step, and is visible in both the pattern lane and the whole-song Automation canvas. Stop the transport to stop writing; the curves remain editable by hand.',
    ],
    keys: ['Alt+R', 'Auto menu', 'Automation…', 'Alt-click'],
    actions: [
      { id: 'automation', label: 'Show Auto lane' },
      { id: 'auto-canvas', label: 'Open automation canvas' },
      { id: 'auto-record', label: 'Toggle Auto rec' },
    ],
  },
  {
    id: 'finish',
    title: 'Mix, save and export',
    lead: 'The last decision is what leaves the app.',
    body: [
      'The Mixer tab in the centre holds a strip for the master, every track and VCA, and the four return buses. Each track strip carries its fader, mute and solo, VCA group, voice count, sends and solo-safe. Solos, mutes and solo-safe are part of the song; Clear solos is there for the one left on in a track you cannot see.',
      'Save writes a .drmi project with the samples inside. Save As chooses a folder and name; the same base name is used by the export sheet.',
      'Export writes the project, a Standard MIDI file and a WAV bounce. The native host is required for the bounce; the sheet says so before anything is written.',
    ],
    keys: ['⌘S', 'Export', 'Space'],
    actions: [
      { id: 'export', label: 'Open export' },
      { id: 'help', label: 'Open key reference' },
    ],
  },
];

/**
 * The manual's reference half. The workflow teaches the path; these sections
 * are what a reader looks up after the first song.
 */
export const MANUAL_REFERENCE: ManualSection[] = [
  {
    title: 'Tuning and notation',
    body: [
      'A tuning is any EDO, a maqam, a Scala .scl scale, a keyboard map or a system tuning. The root and period are shown in the Tuning panel; the Scale explorer lists each degree with cents, nearest ratio, nearest 12-TET note and maqam name where one exists.',
      'Edit tuning… authors a scale or equal division in Daruma: steps can be entered in cents or as ratios, the period and root are editable, and a Scala .kbm keyboard map can be attached. Save to bank keeps it in My tunings for another song; Export .scl and Export .kbm write it for other software and hardware. Scala omits the implicit root and puts the period last, and the editor writes that form for you.',
      'The first note column uses the selected notation. The chips add other spellings beside it: note names, hex degrees, braille, I Ching hexagrams, the runic, ogham, Old Hungarian, Coptic and Gothic script alphabets, Sargam, Jianpu and the other named pitch systems. The pattern grid and the spiral read the same degree numbers underneath.',
      'A script column writes its glyphs in the script\u2019s order, one glyph per degree, then the period digit, and falls back to hex for a period longer than the table. Sargam and Jianpu name the twelve pitch positions like the other named tables, so they are fully readable in 12-EDO; in another tuning a step takes a name only within a third of a step and no more than 20 cents, otherwise it keeps its numeric label. Jianpu puts a slash before the period, so 1/1 is 1 one period up rather than eleven; the slash is the tracker separator, not Jianpu\u2019s duration dot. Old Hungarian runs right to left in text, but a pattern cell is a single glyph, so the column is not reversed.',
    ],
  },
  {
    title: 'Patterns, order and rows',
    body: [
      'A pattern has a name, a length in rows, one cell per track and row, and its own automation curves. Order slots point at patterns, so one pattern can appear several times in a song. The Arranger draws those occurrences as blocks on a timeline.',
      'Rows can be grown or shortened from the Order panel. Growing preserves notes and automation; shortening trims both to the new last row. Dup makes a deep copy of the selected pattern; + / − change the order slots around it.',
      'The pattern cursor is independent of the playhead. Follow keeps the editor on the pattern the transport is sounding; with it off you can edit one pattern while hearing another. Focus (Alt+F) hides the tuning and order rails so the pattern fills the window; the same button or key brings them back.',
      'Every panel header folds its panel. The Tuning rail shrinks to a tab, the right sections close under their headers, and the Instrument panel folds from its ▾. The folds are remembered between launches.',
      'The piano scroll (⌘3, Alt+P, or View → Piano Scroll) is another reading of those cells, not another store: time runs down, the tuning runs across, and a note becomes a bar from its row to the next event or gate on its track. Adding a note on another pitch gates the notes already sounding there at their current end, and every scroll edit that adds, moves or removes an event holds the notes before it at their current ends, so editing one note never changes the length of another; a new attack on the same pitch still retriggers it. Click an empty cell to write and drag before you let go to set the gate; a click on a bar only auditions it, a drag moves it, dragging either time edge resizes (the top moves the note head and can cross rows, the bottom sets the gate), and ⌥-click below a bar’s head adds an attack on its pitch. Right-dragging erases; the track chips pick the track, and the other tracks stay faint behind it for context. A newly written note stays put; press it again to drag it. A drawn gate snaps to whole ticks from the note’s own start; moving a bar keeps its length, clamped at the pattern end, and a note without an explicit gate ends at the next event’s own micro-timed or swung frame. New tracks start with four voices, and the scroll raises a track’s voice count when a chord needs more. A chord on an instrument with Mono on is stored, but only one note sounds until Mono is off.',
      'The block Ops menu is for the larger edits: Reverse turns the selected note cells around (automation is separate), Invert mirrors pitches around the block’s low/high axis, Glissando fills the empty rows between a track’s first and last note, and Humanize varies note velocities. ⌘-clicking bars in the scroll builds a selection that Del / ⌫ erases or ⌥↑/↓ transposes as one undo step.',
    ],
  },
  {
    title: 'Automation lanes',
    body: [
      'Automation is stored on the pattern as a set of (owner, target) curves. Instrument lanes use the selected instrument as the owner; track lanes use the track under the cursor. Each point is a row and a 0..1 value; values between points are interpolated and held outside them.',
      'The pattern lane is the precise editor: click adds or moves a point, drag slides it, Alt-click or right-click removes it. The Automation canvas shows every lane over the whole order and is the place to compare a sweep with the arrangement.',
      'Auto rec records a moved control while the transport runs. It writes into the playing pattern at the playing row, so the curve follows the music rather than the editor cursor.',
    ],
  },
  {
    title: 'Piano Keys',
    body: [
      'Piano Keys (⌘I or its keyboard icon button in the Pattern toolbar) opens Daruma’s on-screen piano window in the shape of Reason’s On-screen Piano Keys. The keyboard has one key per degree of the loaded tuning: two octaves plus the top root, with the dark keys placed at the tuning’s nearest piano cents, so 12-EDO reads as a piano and 31-EDO shows its own steps on the same keyboard. The overview strip above it shows ten octaves, highlights the keys sounding and marks the visible range; click the strip or its arrows to change octave.',
      'Mouse mode plays with the pointer: press a key, or drag across the keys for a glissando; typing still writes notes in the pattern behind the window. Computer Keys mode plays with Daruma’s note map, Z–M in the lower octave and Q–U in the upper octave, and − / = change octave. The window uses the app-wide octave and tuning, and plays the selected instrument on four audition voices, one per held key, so releasing one key never cuts another.',
      'Repeat retriggers the keys you hold once per row at the song tempo. Hold latches pressed keys, and pressing a latched key again releases it. Sustain keeps released keys ringing like a pedal until it is turned off. Velocity (1–127, default 98) sets the loudness and Velocity Variation adds None, Subtle (±10) or Wide (±25) random spread on each press. The shared REC switch records the keys you hold at the playhead while the transport runs, writing one note or one chord cell on the selected track with Velocity in the volume column and the shared note Length as the gate. Piano Keys stays open beside Chordomat and Snail Keys and shares the four audition voices with them: when another window takes the sound, Hold turns off and the footer says who took it.',
    ],
  },
  {
    title: 'PolyMetatron',
    body: [
      'Euclid (⌘E) and PolyMetatron (⌘G) are the two tabs of one rhythm window, opened by their Pattern toolbar buttons beside each other or by hotkey. PolyMetatron’s button carries its own hexagon-and-pulse icon. PolyMetatron is a seeded six-voice rhythm engine for minimal techno. Seed is the composition: the same seed, bars, density, evolution and toggles always produce the same hits. Type a seed for an exact value, or click and drag its scrollbar; the dice picks a new seed. Bars sets the section length; Density sets how many Euclidean pulses each auxiliary voice gets; Evolution controls bar-boundary mutations, voice entry and exit, pauses and short rests.',
      'Generative intro starts on one auxiliary voice and delays the kick by a Fibonacci-flavoured interval. Breakbeats exchanges the straight kick and snare figures for break variants and schedules fills. The preview draws each voice against 16-step bars. Write pattern creates a new pattern of bars × 16 rows, maps the six voices to tracks 0–5 and matched Kick / Snare / Hat / Pluck / Bell / Pad instruments, and can append it to the order; existing patterns are not overwritten.',
    ],
  },
  {
    title: 'Motion and modulation',
    body: [
      'Each instrument has a modulation matrix: five sources (two LFOs, an envelope, a random source and note velocity) and routes with source, destination, depth and an optional second source that scales the depth. The matrix opens in the instrument dock, not a sheet; ⌘⌥M brings it into view and leaves the pattern grid holding the keyboard.',
      'Routes reach pitch, volume, pan, filter cutoff and resonance, sends, the sample start and end, harmonics, timbre, morph, LFO 2 rate, all six vector-shape parameters, and a hosted plugin parameter. Shape destinations follow the loaded figure’s own control names, and move each voice independently.',
      'Plugin-parameter routes are applied by the host while the transport runs, from the same sources and depths, because a hosted plugin owns its parameters on the main thread. They return to the base value when the transport stops. Audio Units, VST3 controllers and CLAP’s clap.params extension publish their parameter lists; a CLAP value is delivered as a parameter event in the next process block.',
      'The matrix is part of the song: routes, plugin targets, ranges and base values are saved with the instrument. A missing plugin keeps its route and shows it as absent instead of silently retargeting it.',
    ],
  },
  {
    title: 'Instruments, effects and mixer',
    body: [
      'Each instrument has a Sound source, a Voice, and an ordered device chain of effects. Devices can repeat; the chain processes in order. The Voice is a Plaits engine or a vector figure, which draws its shape in stereo. The Voice card draws the engine: the wavetable is a perspective stack of its real frames at the current HARMONICS and TIMBRE, and dragging it across sets MORPH while dragging up sets TIMBRE. HARMONICS sweeps the four banks forward and back, TIMBRE picks the row and MORPH the column. The additive engine shows its partials, the drums their bodies, and the other engines show figures for the macros that shape them. Philtermangler provides the filter shapes and pad; kijambiya provides Alligator’s three parallel filtered channels and pattern player; Sidechain provides the ducking; and Scopes and Lissajous provide the figures.',
      'The Mixer tab in the centre holds a master strip, a strip for every track (fader, mute, solo, VCA group, voice count, sends and solo-safe), VCA groups and four return buses with their own filter, gain and pan. Track mute and solo decide audibility; the gate both engines use is the same one the mixer shows.',
      'The Load tab in Studio shows a CPU estimate per track and the real master headroom, and holds Freeze and Unfreeze for the selected track.',
      'A hosted plugin renders its own audio, so its internal controls are not part of the built-in chain. ⌘P opens the plugin browser; the plugin’s own editor can open as a separate window.',
      'A sample instrument’s zones are key ranges over the sample bank. Edit opens the waveform: select a range, then slice it in equal spans or at transients found by the RMS rise. Slice to instrument makes a new sampler whose consecutive degrees play the slices, starting at the current octave; the source sample and instrument stay unchanged.',
    ],
  },
  {
    title: 'Files and export',
    body: [
      'Projects save as .drmi (the primary document) or .drma (the legacy alias); sample banks use .drbi. A project carries its sample audio inside the document.',
      'File → New (⌘N) opens the start screen: start a new project, open a file, or load the built-in demo.',
      'Export can write the project, a MIDI file with pitch bends for the tuning, and a WAV bounce. Stems write one WAV per track. A bounce needs the native host; the sheet reports that before it starts.',
    ],
  },
];

export const KEYMAP_GROUPS: KeymapGroup[] = [
  {
    title: 'Transport and files',
    rows: [
      { keys: 'Space', action: 'Play / stop' },
      { keys: 'F1', action: 'Open the Guide; in the FX column, open the FX reference at the current command' },
      { keys: 'Esc', action: 'Stop; close the open sheet or picker' },
      { keys: '⌘N', action: 'Open the start screen to start a new project' },
      { keys: '⌘S', action: 'Save the project' },
      { keys: '⇧⌘S', action: 'Save As' },
      { keys: '⌘O', action: 'Open a project' },
      { keys: '⇧⌘E', action: 'Export' },
      { keys: '⌘P', action: 'Open the plugin browser' },
      { keys: '⌘Z / ⇧⌘Z', action: 'Undo / redo' },
      { keys: '?', action: 'Open the key reference' },
      { keys: '⌘,', action: 'Preferences' },
    ],
  },
  {
    title: 'View and modulation',
    rows: [
      { keys: '⌘1 / ⌘2 / ⌘3 / ⌘4', action: 'Pattern / arranger / vertical piano scroll / mixer' },
      { keys: 'Alt+F', action: 'Tracker focus: hide or show the tuning and order rails' },
      { keys: 'Alt+P', action: 'Open the piano scroll, or return to the pattern' },
      { keys: '⌘⌥V', action: 'Toggle the vertical arranger' },
      { keys: '0', action: 'Fit the whole song in the arranger' },
      { keys: '+ / −', action: 'Zoom the arranger' },
      { keys: '⌘⌥M', action: 'Bring the modulation matrix into view without leaving the grid' },
      { keys: 'Route source / dest', action: 'Move a parameter from an LFO, envelope, random source or velocity' },
    ],
  },
  {
    title: 'Pattern editing',
    rows: [
      { keys: '↑ ↓ ← →', action: 'Move the pattern cursor' },
      { keys: 'Shift + arrows', action: 'Extend the block selection' },
      { keys: 'Shift+Home / Shift+End', action: 'Extend the selection to the first / last row' },
      { keys: 'Alt+Shift+N / D', action: 'New pattern / duplicate the current pattern' },
      { keys: 'Alt+Shift+O / X', action: 'Add the current pattern to the order / remove the selected order slot (keep at least one)' },
      { keys: 'Alt+PageUp / PageDown', action: 'Previous / next order slot (wraps at both ends)' },
      { keys: 'Tab / Shift+Tab', action: 'Next / previous track' },
      { keys: 'PgUp / PgDn', action: 'Move 16 rows' },
      { keys: 'Home / End', action: 'First / last row' },
      { keys: 'Enter', action: 'Advance without writing' },
      { keys: '0 / 1', action: 'Note cut / note off in the note column' },
      { keys: 'Z–M, Q–P', action: 'Write the computer-keyboard note map' },
      { keys: 'Double-click FX cell / FX…', action: 'Open the FX picker for that cell or the cursor cell' },
      { keys: 'FX picker ↑ ↓ / ← →', action: 'Choose a command result; Enter, Insert or Use example writes it, Esc cancels' },
      { keys: '/', action: 'In the FX picker or FX reference, move to the search box' },
      { keys: 'Delete / Backspace', action: 'Clear the cursor field' },
      { keys: '⌘C / ⌘X / ⌘V', action: 'Copy / cut / paste the selected cells' },
      { keys: '⌘D', action: 'Duplicate the cell at the next edit step, or the selected block directly below (overwrites rows below; clips at the pattern end)' },
      { keys: '⌘A', action: 'Select the whole pattern' },
      { keys: 'Alt+Shift+T / L / A', action: 'Select the whole cursor track / row (line); collapse the selection' },
      { keys: 'Alt+Enter / Alt+Shift+Enter', action: 'Insert an empty row at the cursor on the current track / all tracks' },
      { keys: 'Alt+Backspace / Alt+Shift+Backspace', action: 'Delete the cursor row on the current track / all tracks (rows below move up)' },
      { keys: 'Alt+Shift+→ / ←', action: 'Add / remove a note column (voice) on the cursor track, 1–8' },
      { keys: 'Alt+Shift+M / S', action: 'Mute / solo the cursor track' },
      { keys: 'Alt+. / Alt+,', action: 'Increase / decrease the edit step (0–16)' },
      { keys: 'Alt+↑ / Alt+↓', action: 'Transpose the block by one degree (Shift: period)' },
      { keys: '⌘E / ⌘G', action: 'Open, switch or close the Euclid / PolyMetatron tab' },
      { keys: 'Alt+I', action: 'Interpolate volume and FX across the block' },
      { keys: 'Alt+[ / Alt+]', action: 'Shrink / expand the block' },
      { keys: 'Alt+Shift+R / I / G / H', action: 'Reverse / invert / glissando / humanize the selected note cells' },
    ],
  },
  {
    title: 'Chordomat, Snail Keys, Piano Keys and piano scroll',
    rows: [
      { keys: '⌘K', action: 'Open / close Chordomat' },
      { keys: '⌘3 / Alt+P', action: 'Open the vertical piano scroll, or return to the pattern' },
      { keys: 'Scroll click', action: 'Write a note in an empty cell' },
      { keys: 'Scroll drag after a click', action: 'Set the new note’s gate' },
      { keys: 'Scroll drag on a bar', action: 'Move the note to another row or pitch' },
      { keys: 'Scroll ⌥click', action: 'Add an attack on a bar’s pitch below its head' },
      { keys: 'Scroll right-drag / ⇧click', action: 'Erase notes (or a note-off gate) under the pointer' },
      { keys: 'Scroll ⌘click', action: 'Add or remove a note in the selection' },
      { keys: 'Scroll Del / ⌥↑↓', action: 'Erase or transpose the selected notes (Shift: one period)' },
      { keys: 'Scroll ⇧wheel / ⌘wheel', action: 'Slide the pitch window an octave / zoom the rows' },
      { keys: '⌘J', action: 'Open / close Snail Keys' },
      { keys: 'Chord ↑ ↓ ← →', action: 'Walk the shapes' },
      { keys: 'Chord Enter', action: 'Write the focused shape' },
      { keys: 'Spiral [ / ]', action: 'Walk one key' },
      { keys: 'Spiral { / }', action: 'Jump one octave' },
      { keys: 'Spiral Shift+Enter', action: 'Write the hovered key; with Hold on, toggle it in the held chord' },
      { keys: 'Spiral Return', action: 'With Hold on, commit the held keys as one chord cell and advance the row' },
      { keys: 'Spiral arrows / PgUp PgDn', action: 'Navigate the sequence while the spiral stays open' },
      { keys: 'Length selector', action: 'Chordomat or Snail Keys: choose Auto or a row length (1/2, 1, 2, 4, 8, 16 rows) for committed notes and chords; every voice stays on the selected track' },
      { keys: '⌘I', action: 'Open / close Piano Keys' },
      { keys: 'Piano Mouse / Computer Keys', action: 'Play with the pointer or with Z–M and Q–U; − / = change octave in Computer Keys mode' },
      { keys: 'Piano Repeat / Hold / Sustain', action: 'Retrigger held keys once per row / latch keys until pressed again / keep released keys ringing until Sustain is off' },
      { keys: 'Piano Velocity / Variation', action: 'Set loudness (1–127) and the random spread added on each press (None, Subtle, Wide)' },
      { keys: 'Piano REC', action: 'While the transport runs, write the held keys at the playhead as one note or chord cell, Velocity in the volume column' },
      { keys: 'rec switch', action: 'Write the hovered note or chord at the playhead' },
      { keys: 'hold switch', action: 'Hold the chosen chord or key(s) indefinitely; in Snail Keys, click toggles held keys and Return commits the held chord' },
    ],
  },
  {
    title: 'Automation and arrangement',
    rows: [
      { keys: 'Alt+R', action: 'Arm / disarm automation recording' },
      { keys: 'Auto menu', action: 'Choose the pattern lane' },
      { keys: 'Click lane', action: 'Add or move an automation point' },
      { keys: 'Alt-click / right-click', action: 'Remove an automation point' },
      { keys: 'Automation…', action: 'Open every lane over the whole order' },
      { keys: 'Arranger', action: 'Switch between pattern and timeline' },
      { keys: 'Rows', action: 'Set the current pattern length' },
      { keys: 'Dup', action: 'Duplicate the selected pattern and its automation' },
    ],
  },
];

/** A Markdown manual built from the same records the in-app guide renders. */
export function manualMarkdown(): string {
  const lines: string[] = [
    '# Daruma Manual',
    '',
    'Daruma is a microtonal tracker sequencer. This manual is generated from the same workflow and keymap records the in-app Guide uses.',
    '',
    '## The seven-step path',
    '',
  ];
  for (const [i, step] of WORKFLOW_STEPS.entries()) {
    lines.push(`### ${i + 1}. ${step.title}`, '', step.lead, '');
    for (const paragraph of step.body) lines.push(paragraph, '');
    if (step.keys.length > 0) lines.push(`**Keys:** ${step.keys.join(' · ')}`, '');
  }
  lines.push('## Reference', '');
  for (const section of MANUAL_REFERENCE) {
    lines.push(`### ${section.title}`, '');
    for (const paragraph of section.body) lines.push(paragraph, '');
  }
  lines.push('## Keymap', '');
  for (const group of KEYMAP_GROUPS) {
    lines.push(`### ${group.title}`, '', '| Keys | Action |', '| --- | --- |');
    for (const row of group.rows) lines.push(`| ${row.keys} | ${row.action} |`);
    lines.push('');
  }
  lines.push(
    '## Effect commands',
    '',
    `### ${FX_REFERENCE_HEADING}`,
    '',
    ...FX_REFERENCE_INTRO.map((line) => `- ${line}`),
    '',
    ...stepFxMarkdownTable(),
    '',
    'A step effect that sets a value — the pitch slides, vibrato, the volume slide, pan, the A volume, detune, the G–J filters and drive, and the L fade — holds from its row until the next note on the track. The note that follows ends it and returns the value to the note’s own or the instrument’s. Arpeggio, glide, the sample-window commands and the song commands stay on their row. A song saved before this rule keeps one-row effects; a new song holds them. The Song panel’s **Hold step effects** switch turns the rule on for an older song, and Undo turns it back. The `edo-host` renderer plays arpeggio, pitch slides, detune, vibrato, volume slides, A, fades and G–J filters/drive, pan, the sample-window commands, and song flow (B/C jumps and breaks, F speed and tempo); the Blood fallback renderer ignores step effects.',
    '',
    'In the app, the Guide’s **FX** tab shows the same records as a searchable reference. Double-click an FX cell, press **FX…** in the Pattern toolbar, or press F1 in the FX column to open it as a picker; the picker writes one effect at the cursor and closes, leaving one undo step. The FX column still accepts typed codes; K and M–V stay typeable and saved, report “Unused effect FX K” in the status line, and never appear in the picker.',
    '',
    '## The pattern grid',
    '',
    'Each row is a step in time. The first column is a note (a degree of the current tuning), then the instrument number, volume and effect command. The chord strip between the row numbers and the tracks draws the row’s Lissajous signature when its notes spell a shape.',
    '',
  );
  return `${lines.join('\n')}\n`;
}

/** The keymap as its own one-page Markdown file. */
export function keymapMarkdown(): string {
  const lines = [
    '# Daruma Keymap',
    '',
    'Keyboard maps: [Mac](../public/keyboard-map-mac.svg) · [PC](../public/keyboard-map-pc.svg). The gap review and the keyboard-editing notes are in [KEYBOARD.md](KEYBOARD.md).',
    '',
    '![Mac keyboard map](../public/keyboard-map-mac.svg)',
    '',
    '![PC keyboard map](../public/keyboard-map-pc.svg)',
    '',
  ];
  for (const group of KEYMAP_GROUPS) {
    lines.push(`## ${group.title}`, '', '| Keys | Action |', '| --- | --- |');
    for (const row of group.rows) lines.push(`| ${row.keys} | ${row.action} |`);
    lines.push('');
  }
  return `${lines.join('\n')}\n`;
}
