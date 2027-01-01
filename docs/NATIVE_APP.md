# Daruma Rusty

Daruma Rusty is the native Rust desktop app, forked from the HTML interface. Its
executable is `daruma-native` (`native-app/`), separate from Daruma Tauri. The
macOS app bundle is `Daruma Rusty.app`, with its own crab-daruma icon
(`brand/DarumaRusty.icns`). The executable, settings IDs, and release archive
names keep `daruma-native` for compatibility. The HTML web app still
ships: `daruma-web-<version>.tar.gz` holds the static web build, and the project
page keeps working as a website.

## What it does

The window follows the HTML app's layout: a top transport bar, a left rail
(Tuning, Order / Pattern, Instruments, Song), the central workspace, and the
instrument inspector on the right. The side panels work like Reason panels:
click a left card header to fold that card to its header, click the arrow in
the PANELS strip to fold the left rail to a thin edge strip, and click the arrow
in the Instrument header to fold the right inspector the same way. Click a
folded strip to restore it. The View menu also has **Left Panels** and **Right
Panel** toggles. The layout is saved in settings. The default palette is the
Renoise-inspired charcoal and warm orange look; **Preferences** offers twelve
more Daruma palettes (eight dark: Sumi, Koyo, Rin, Matcha, Yoru, Ume, Tide,
Carbon; four light: Washi, Sakura, Sora, Kogane). A theme applies at once and is
saved.

At launch without a file the app opens on its start screen, which is also the
Daruma Rusty splash: a warm iron/parchment hero band with a large crab-daruma
mascot inside a rust halo and patina ring, the WELCOME TO / DARUMA RUSTY title,
**New project**, **Open project…** and a built-in **Techno 01** demo compiled
into the binary (the docs file is never written), plus a discard prompt when
the open song has unsaved edits. Click the mascot in the top bar to return to
it. Escape closes it. `--open FILE` skips the start screen.

- **Top bar**: the crab-daruma mascot (click for the start screen), Play / Stop,
  BPM, speed (ticks per row), current octave, step size, EDIT, FOLLOW, LOOP,
  PAT LOOP, master gain with a live master peak meter, Undo / Redo, Open, Save,
  Save As, Language, Guide and Prefs. The right side shows the current order and
  row, elapsed / total time, and a READY pill. **Language** opens a submenu
  with English, Русский, 简体中文, Español, Français and العربية; the chosen
  locale translates the interface immediately and is saved in settings. The
  Preferences window also has a Language picker. Native labels use the web
  app's embedded locale catalogues plus a small table for native-only labels;
  unknown or dynamic text stays in English. A system Unicode font is added as
  a fallback so Chinese, Arabic and Cyrillic glyphs render. egui 0.31 has no
  Arabic shaping or bidi reordering, so Arabic text uses isolated glyphs in
  left-to-right order.
- **Tuning**: editable tuning name and info line; collapsible groups for
  **Equal division** (EDO presets 5 to 64), **Temperament** (Bohlen–Pierce,
  Just (5-limit), Pythagorean, Meantone, Werckmeister III, Kirnberger III,
  Vallotti), **Maqam** (8 maqamat as seven-note scales in 50¢ steps) and
  **My tunings** (saved tuning bank: load, remove, New tuning…, Save current
  tuning…). The bank lives in settings and is shared across songs. The card
  edits divisions, period ratio, root Hz and the scale step grid, loads
  `.scl` scales and `.kbm` keyboard maps (with a clear-map button), opens
  the tuning editor with **Edit tuning…**, and opens the **Scale explorer…**.
  **First column** picks the spelling of the first note column from 21
  notations (names, Braille, hex, I Ching, maqam, Arabic, Farsi, Cyrillic,
  Chinese, Japanese, Korean, French, Spanish, Inuktitut, Runic, Ogham, Old
  Hungarian, Coptic, Gothic, Sargam and Jianpu); **More note columns** adds or
  removes extra spellings beside it, the old first spelling stays as a column
  when the first changes, and every track widens by the columns it reads. Six
  bundled Noto faces cover Runic, Ogham, Old Hungarian, Coptic, Gothic and the
  Braille Glyphs column (with I Ching trigrams) even without a system font. A scale shows as STEPS and its
  divisions box is read-only (edit the steps in the tuning editor); clicking an
  EDO preset returns to equal divisions. The modal tuning editor edits the
  name, type (Equal division / Scale steps), period ratio, root Hz and every
  scale step (cents and ratio with add / remove), validates `.kbm` fields and
  the key-to-degree map, and can Apply to song, Save to bank, or Export `.scl`
  / `.kbm`. Tuning switches, loads, applies and bank loads are undoable; MIDI
  keys left unmapped by a `.kbm` stay silent. A degree pad
  writes the chosen degree at the cursor, and the cursor degree shows its
  tracker name and frequency. A tuning change during playback reaches the host
  at once: notes still in its queue are re-pitched for the new preset, root,
  period or divisions, so the next note follows the tuning without pressing
  Play again. A note already sounding keeps its pitch until the next note.
- **Order / Pattern**: order slots with pattern colour bars and row counts, add
  / remove / move slot, new pattern, duplicate, row count and pattern name.
- **Instruments**: list of instruments with source tag, add / duplicate /
  remove, and live name edit. Selecting one drives the inspector. Adding or
  duplicating an instrument also adds a track that starts on it and widens
  every pattern, so the new track appears at once in Pattern, Piano Scroll and
  the Mixer. Its cells still choose their own instrument column. Removing an
  instrument remaps or clears its track default and route, like its pattern
  cells.
- **Pattern**: pattern picker, rows, New / Dup / Clear lane / row count buttons,
  and the tracker grid. Cells hold note, instrument, volume and FX; the
  selected field is highlighted. Clicking a cell selects row, track and field
  (note, instrument, volume or FX). A plain click starts a new block at that
  cell and `Shift`-click extends the block to it. `Shift` with the arrow keys
  extends a block selection from the clicked or cursor cell; `Shift+Home` / `Shift+End` reach the
  first / last row, `Cmd+A` selects the whole pattern, and `Alt+Shift+T` / `L` / `A`
  select the cursor track / row and collapse the selection back to the cursor.
  A block selection is tinted in the grid. `Cmd+C` copies it, `Cmd+X` cuts it
  (whole cells, timing included), `Cmd+V` pastes at the cursor (clipped at the
  pattern edges), and `Backspace` / `Delete` clears the whole block in one undo
  step. `Alt+↑` / `Alt+↓` transpose the block one degree (`Alt+Shift` moves one
  tuning period), `Alt+I` interpolates the volume or FX column between the
  block's ends, `Alt+[` / `Alt+]` shrink or expand its rows, and
  `Alt+Shift+R` / `I` / `G` / `H` reverse, invert, glissando or humanize the
  block; each works in one undo step. Typing tracker keys writes notes and
  advances; hex digits edit instrument and volume in two nibbles. The FX column
  works as in the HTML app: on an empty effect a key picks the command — digits
  `0`–`9`, letters `A`–`F` for 10–15 and `G`–`V` for 16–31 — then two hex digits
  shift into the value byte (for example `G`, `4`, `0` writes `G40`, low-pass at
  cutoff byte 0x40). With an effect already in the cell, hex digits edit its
  value; Backspace / Delete clears the FX field first, then the next effect can
  be typed. The status line names the effect (`Low-pass`, `Fade out` and so on)
  after each key, and each key is one undo step. **Clear lane** clears notes,
  instruments, volumes and FX on the track. Cells store the same
  `fx: { cmd, val }` shape as the HTML app, so songs open in both apps. Native
  playback runs 0xy arpeggio, 1xx / 2xx pitch slides, 4xy vibrato, 5xy volume
  slide, 6xx pan, 7xx–9xx and Dxx sample window, Axx volume, Bxx jump order,
  Cxx break row, Exx detune, Fxx speed / tempo, Gxx low-pass, Hxx high-pass,
  Ixx band-pass, Jxx drive and Lxx fade out. 3xx glide is stored, drawn and
  named like the HTML app, but native playback does not glide yet (the host
  voice has no portamento); the status line says so. Value effects hold until
  the next note on the track. The cursor moves between fields with Left / Right
  (note → instrument → volume → FX → next track) and between rows with the up /
  down arrow keys and Page Up / Page Down. The Guide (F1) lists every FX
  command and its value range (Guide → Shortcuts). Cells show one label per
  selected notation column: `C-3` / `C#4` in plain 12-EDO and zero-padded `step.octave` pairs
  (for example `17.1` in 31-EDO) in every other tuning, with a separator
  between columns and a short tag (`nms`, `brl`, `ich`, …) in the track head
  when more than one column is on. Hovering a note cell reads its label in the
  column under the pointer, its frequency, cents and ratio, and the chord
  written on that track. Beat, bar, cursor, playhead
  and per-track colours follow the palette, and the strip under each track name
  is a live meter fed by the host's peaks. The **Auto** picker in the Pattern
  toolbar opens one automation lane at the left edge of the grid, beside the
  row numbers: **Off**, the instrument
  lanes (Volume, Cutoff, Filter cut, Filter res, Sample start, Sample end, Loop
  in, Loop out) filed under the selected instrument, and the track lanes
  (Fader, Send A-D) filed under the track under the cursor. Click adds or moves
  a point at that row, drag slides its value, and Alt-click or right-click
  removes it; removing the last point drops the stored curve. Curves are stored
  on the pattern, so they save, duplicate and undo with it; shortening the
  pattern trims points past the new last row.
- **Chordomat**: `Cmd+K` or the signature icon-only button in the Pattern toolbar
  opens the floating chord wheel; its name is on the window titlebar. Snail Keys
  and Piano Keys toolbar buttons are also icon-only, with their names on their
  windows. Every shape is drawn as its Lissajous
  signature in the loaded tuning, with the selected or hovered figure enlarged
  in the centre. The centre figure is live: it eases into a new shape when the
  focus moves, and while the chord sounds it gains a slow, soft glow. It has no
  trace head or dots. HOLD keeps the hovered or chosen chord sounding after the
  pointer leaves, until HOLD is off or playback stops. See **Chordomat**
  below for the shapes, readout, writer controls and audition behaviour.
- **Chord library**: the `Chord library…` button in the Pattern card or
  Chordomat opens the shelf of saved voicings, root motions and progressions,
  kept outside the song in the app settings so it travels between projects.
  Saved progressions also appear as chips in the Order / Pattern card. See
  **Chord library and progressions** below for saving, suggestions and placing
  a phrase in the order.
- **Snail Keys**: `Cmd+J`, the Pattern menu or the spiral icon button in the
  Pattern toolbar opens the spiral keyboard: a spiral of every degree of the
  tuning, one octave per lap and three laps (up to 96 keys). Keys on the
  piano's black-key degrees are shorter and dark. The cursor row's written
  notes stay lit. Resting on a key for 220 ms auditions it through the cursor
  instrument; with HOLD off, clicking a key or pressing Shift+Enter writes it
  at the cursor, while `[` / `]` walk the spiral and `{` / `}` step an
  octave. Chordomat, Snail Keys and Piano Keys can stay open together:
  opening one does not close the others, clicking in any of their windows
  leaves the rest open, and each keeps its own position, Hold and readout.
  Opening the second picker fits Chordomat and Snail Keys inside the screen —
  side by side when it holds both, stacked when only height allows, else
  against opposite edges with Snail Keys a titlebar lower — and FIT in either
  readout fits them again. All three share the four audition voices, so
  auditioning or holding a sound in one turns the others' HOLD off so their
  switches match what sounds, and the window that lost HOLD shows a short note
  naming the picker that took the sound. They also share one REC switch: each
  picker's REC pill shows the same state, and toggling it in any window arms
  recording for all of them. While the picker windows are open together,
  each window lights what the others select: the chord Chordomat shows
  (hovered, held or chosen, with its inversion and voicing) lights its keys in
  Snail Keys and Piano Keys; keys held in Snail Keys or Piano Keys while Hold
  is on, else the hovered key, light in the other keyboard, and a held chord
  draws a dashed ring round the
  matching or nearest shape on Chordomat's wheel. With both pickers open, `[` / `]`
  and `{` / `}` walk Snail Keys, arrows walk Chordomat, and Return commits
  Snail Keys' held chord while its HOLD is on and picks the wheel's shape
  otherwise. Escape closes all open pickers.

  HOLD builds a chord from held keys, up to four together. With HOLD on,
  resting on a key past the dwell adds it to the held set; clicking a key or
  pressing Shift+Enter toggles it in or out instead of writing immediately.
  When two or more keys are held, the empty bottom-right space of the window
  shows a chord card: the held set's Lissajous signature, its shape name and
  mood when it matches a Chordomat shape (marked `≈` when near), or
  `unclassified` with the real intervals when it matches none. Every voice
  lists its interval above the lowest key and the nearest just ratio. The name
  on the card is a link back to Chordomat: clicking a named shape selects it
  in Chordomat (opening the wheel if it is closed), and clicking an
  unclassified chord's name opens the nearest shape. Return
  commits the held keys as one chord cell on the cursor track at the cursor
  row: the lowest key goes in the note column, the other voices stack in that
  track's pitch columns, the track's voice count rises to fit, and the cursor
  advances one row. Pattern, Piano Roll and the piano scroll show the chord at
  once. The held selection stays lit and sounding so it can be changed and
  committed again; Return with no held keys writes the hovered key. A LENGTH
  selector beside the readout is shared with Chordomat and sets the gate for
  clicked single notes and for committed held chords; Auto keeps the tracker
  rule, and the row choices write explicit ticks at the current speed, clamped
  at the pattern end. Every note and every chord voice stays on the selected
  track. Arrow keys and tracker typing still edit the pattern behind the
  window. REC writes whatever the hover rests on at the playhead while the
  transport runs, and with HOLD on it writes the whole held chord at the
  playhead each time the held set changes. `Cmd+J` or Escape closes it;
  closing with HOLD on leaves its keys sounding, and HOLD off or Stop releases
  them.
- **Piano Keys**: `Cmd+I`, the Pattern menu or the keyboard icon button in the
  Pattern toolbar opens Daruma's on-screen piano: two octaves of the tuning
  plus the top root, with black keys at the tuning's nearest piano cents and
  an overview strip of ten octaves above. Mouse mode plays with the pointer;
  Computer Keys mode plays Z–M and Q–U, with − and = stepping the shared
  octave. Repeat retriggers held keys once per row, Hold latches keys, Sustain
  keeps released keys ringing, Velocity and Velocity Variation set the
  loudness, and REC writes the held keys at the playhead (one note or one
  chord cell, Velocity in the volume column, the shared Length as the gate).
  Piano Keys stays open beside Chordomat and Snail Keys and shares the four
  audition voices with them; when another window takes the sound, Hold turns
  off and the footer names the picker that took it. While the picker windows
  are open together, keys held in Piano Keys while Hold is on, else the hovered
  key, light in Snail Keys; keys held in Snail Keys while Hold is on, else the
  hovered key, light here; and the chord Chordomat shows
  lights its keys on the board and the overview strip.
- **Euclidean generator**: `Cmd+E` or Pattern → Euclidean Generator… opens the
  Euclid tab of the shared rhythm window. Each line picks a track, pulses,
  steps, rotation, a note name or degree and a velocity; its preview shows the
  Bjorklund figure (up to 64 rows), the onset count for longer patterns and a
  warning when the note cannot be played in this tuning. Lines on the same
  track are marked `(shared!)` (lines past the last song track use the last
  track) and the first one wins on Fill. **Fill pattern** replaces every note
  on each line's track in one undo step and reports the placed notes and tracks
  per line; lines, like the notation settings, are remembered in app settings.
  `Cmd+G` switches to the PolyMetatron tab, Arrow Left / Right switch tabs, and
  Escape, Cancel, X or a click outside the window closes it.
- **PolyMetatron**: `Cmd+G`, Pattern → PolyMetatron… or its hexagon-and-pulse
  icon button in the Pattern toolbar opens the seeded six-voice generative
  minimal-techno tab. Seed (1–2147483646, typed or set with its scrollbar or
  dice button), bars 1–16, density 20–78%, evolution 0–100%, Generative intro,
  Breakbeats and Add to order drive a live preview of each voice's rhythm
  bars, pulses/length, clock division and the section summary (intro lead and
  kick entry, break bars, evolutions and mutations). **Write pattern** adds a
  new pattern named `Poly` plus the last four seed digits, fills the song's
  existing tracks with the matched kick / snare / hat / pad instruments (or the
  cursor instrument; voices past the last song track are skipped, as in the web
  app), selects it and appends it to the order when Add to order is on. The
  same seed always writes the same section; existing patterns are never
  overwritten.
- **Scale explorer**: the **Scale explorer…** button in the Tuning card or
  Pattern → Scale Explorer… lists every degree of the tuning with its chosen
  notation label, cents, nearest just ratio and gap, frequency, nearest 12-TET
  note and gap and maqam name where one applies. It reports whether all twelve
  12-TET notes are present within 5¢; clicking a row auditions that degree. The
  window is modal: Escape, Close, X or a click outside closes it.
- **Tuning editor menu**: Pattern → Tuning Editor… opens the same modal tuning
  editor as the card's Edit tuning… button, without scrolling the Tuning card.
- **Piano Scroll**: vertical scroll with time running down and the tuning running
  across, as in the tracker and the web app. Track chips pick the edited track;
  the keyboard strip previews a pitch; the gutter shows row numbers and the
  chord each row spells. Bars come from the cells themselves and stacked bars
  edit chords. Mouse gestures, keyboard actions and chord editing are described
  in **Piano scroll and chord editing** below.
- **Arranger**: order list with mini note-density dots, add / remove / move
  slot, Open in Pattern, LOOP SONG / PAT LOOP, and EDIT status. Clicking a slot
  opens its pattern.
- **Mixer**: master strip plus one strip per track with level fader, pan, Mute /
  Solo, four sends (A-D), VCA select and gain; horizontal scroll reaches the
  return and VCA strips. Every strip fills the height below the mixer header:
  its controls sit at the bottom and the fader and meter fill the space above.
  Strip meters show the real post-master and
  per-instrument peaks from the host's `pos` stream (scaled like the HTML
  meters with a smooth falloff); return strips follow the master peak because
  the host does not report return peaks separately. Gain, mute / solo, sends and
  VCA changes go to the host as live mix updates.
- **Studio**: hero statistics, audio clip list, lane assignment, timing summary
  and routing summary. Clips are the `clips` entries already stored in a
  project. A clip's mode can be Resample, Granular or PaulStretch. Choosing
  PaulStretch creates the default settings if needed and opens the full
  PaulStretch controls under the clip card; changing the mode sends the live
  `ps` message for that clip.
- **Instrument inspector**: Sound, FX, Mod and Sampler tabs. The Sampler tab
  opens a wider side panel of its own; the other tabs keep the narrow panel.
  - **Sound**: wave / model picker with three groups — 24 Plaits engines,
    fifteen **Vector figures** and the legacy waves. A vector figure (Kepler–
    Bouwkamp, Sincos, Line horizon, Nyquist–Shannon, Butterfly, Spore garden,
    Bubble raft, Tropic rings, Wirdo spirals, Boing ball, Radar sweep, Fractal
    spiral, Glyph writer, Starfield, Harmonic bloom) replaces the Plaits macros
    with its own sliders, shows a live figure screen fed by the host scope
    stream, is stored as `instrument.vector` and is sent to the host as the
    `vector` field of the chain message. Plaits voices show an engine figure
    above the macro sliders: every one of the 24 engines has its own drawing
    built from its macros (the VCF response behind the saw, the FM operator
    banks, additive partials, chord lanes, formants, the drum bodies and so on).
    The wavetable engine draws its real frames from the vendored table, and its
    screen is also a control: drag across it to set MORPH and up or down to set
    TIMBRE, with the bank and row in the readout. The other engine screens are
    read-only. Below either voice shape: amp ADSR with envelope drawing, filter cutoff /
    resonance with a response curve, output gain and pan. Edits are sent to the
    host as a live chain / mix update, so a sounding note follows them.
  - **FX**: insert chain with Filter (Philtermangler), Filter gate
    (kijambiya, the Alligator three-band gate), Sidechain duck, **Oscilloscope**
    and **Lissajous** display devices. The Philtermangler card starts with its
    response pad: log frequency across, −33..+27 dB up, the curve for the
    chosen type, and a ring at the cutoff and resonance. Dragging the pad moves
    both, as the knobs below do. **Filter gate** adds a kijambiya: pattern on,
    one of 64 gate patterns (nine named, 55 Euclidean) or Custom, resolution,
    shuffle and shift, HP / BP / LP manual gate buttons held while pressed, a
    sweep figure of the three bands' waves (drag sideways for SPREAD, with the
    rate readout), and one folded channel group per band with its filter, sweep
    depth, level, pan, phaser, delay send, keytrack, clock division, length,
    shift, drive, a click-and-drag sixteen-step gate strip, gate depth, amp
    envelope and filter envelope figures and sliders. Sweep, Phaser, Delay and
    Output groups follow. The host's synth runs the three bands in parallel
    with their gates, envelopes, phaser, send delay and output stage, in the
    same wire format the web app sends. Each card has an on / off
    pill, controls, move up / move down and remove. The Oscilloscope card draws
    the host's triggered waveform, the left/right XY figure and a drag pad that
    sets the window length (16–512 samples) and trace gain (0.5–8×), with the
    strongest spectral peak in Hz beside the readout. The Lissajous card draws
    the XY figure in five modes (Line, Dots, Glow, Rainbow, Beam) from the ink
    chosen on a colour grid (hue across, brightness up) or from the Foreground
    colour picker, on the theme screen or a chosen Background colour, with a
    Reset button back to the colour grid and theme. Rainbow mode keeps its own
    spectrum and disables the foreground picker. The eight device presets
    (Phosphor, Amber CRT, Ice, Neon, Ember, Rainbow, Dots, Beam), Scale, Trail,
    Swap and a Crosshair switch for the centre guide lines follow. The colours
    and crosshair are saved with the device. Both device states are stored in
    the FX device JSON. The
    display devices are saved with the song and ignored by the host's audio
    path. `+ Lissajous` and `+ Scope` add them; `+ Plugin...` opens the hosted
    plugin browser for effect inserts.
  - **Mod**: five modulation sources and the routing matrix between them.
    A route's **To** list includes **Plugin parameter**: the route then carries
    a parameter picker listing every writable parameter of the instrument's
    hosted plugin and of each active plugin insert (`Plugin · parameter`; two
    inserts of one plugin add `· insert N`). Parameter lists are read from the
    host with `t:"params"` when the tab opens, on destination or parameter
    change, and after a plugin change; older routes adopt a missing insert uid
    and a route with no parameter yet picks the first published one. Picking a
    parameter re-reads the list and records the current value as the route's
    base (`paramBase`) along with its range. Voice modulation stays in the
    synth; plugin-parameter routes are driven from the app while the transport
    runs: the same five source shapes (LFOs, envelope cycle, random hold, live
    note velocity) and `by` scaling are evaluated at transport time, several
    routes on one knob add, the result is clamped to the parameter range, and
    `t:"param"` writes go out at about 30 Hz with one outstanding write per
    knob and a 32 ms gap. Stopping the transport, removing or retargeting a
    route, deactivating an insert, or an undo while playing puts the knob back
    to its base (unless another route still drives it); loading a project while
    stopped also restores its stored bases after its plugins load. A parameter
    list read that gets no reply is dropped after 8 seconds so it can be asked
    again.
  - **Sampler**: the tab shows the instrument's zones as a Renoise-style
    sampler with a Bitwig-style keyzone map. It has four cards:
    - **Sample list**: one row per zone with sample name, key range, and PS
      and M badges. Select a zone, pick an instrument sample from the bank
      picker with **+ Add zone**, or **Load WAV…** to import a WAV file (PCM
      8/16/24/32-bit or float 32/64-bit, mono or stereo; only the first two
      channels are kept, clipped to −1…+1). An imported file joins the sample
      bank, becomes a zone on this instrument, and is sent live as an `smp`
      message.
    - **Waveform**: drawing of the selected zone's sample with the zone window
      in full colour and the part outside it dimmed, plus loop wash, selection
      wash, a peak / min-max column view, and draggable start, end, loop start
      and loop end markers. Readouts show selection length, rate, channels,
      length and peak. Destructive tools act on the selection (Trim, Fade in,
      Fade out) or the whole file (Normalize, Reverse, Mono, −3 dB, +3 dB).
      They change the stored sample audio, send it live to the host as `smp`,
      move every zone window and loop on that sample after a Trim, and keep
      their own Undo stack (song snapshots leave sample audio out). **Window ←
      sel**, **Loop ← sel** and **Whole file** set the window or loop from the
      selection or clear the window. **Slice** divides the selection (or whole
      file) into **Equal spans** (count 2–64) or **Detected attacks** (RMS-rise
      transient detector, sensitivity 0–1); **Slice to instrument** makes a
      new sampler with one zone per slice on consecutive degrees from the
      current octave, leaving the source instrument and sample unchanged.
    - **Keyzones & sample**: one lane per zone on a degree ruler, as many as
      the instrument has (a sliced instrument can have dozens). Click another
      lane to select its zone; click the selected zone's lane to set its root
      degree. Fields for Root, Lo, Hi, Vel lo, Vel hi, Gain and Tune (degrees
      and velocity layers in the project's tuning), loop on, loop in and loop
      out. Buttons: **Octave** (map one octave up from the root), **Full
      range**, **Distribute** (spread all zones evenly across the mapped
      5-octave range), **Dup zone**, **Vel layer** (copy as a second velocity
      layer, vel 0–63 and 64–127), **MUTE**, **Preview** and **Remove**. Zone
      edits are written to the project and reach the host with the next note;
      rapid edits on one zone merge into one undo step. **Preview** auditions
      the selected zone at its root degree even when it is muted or covered.
    - **PaulStretch**: built into the zone card. **Enable** toggles `zone.ps`;
      once enabled, the preset picker offers Stretch ×8, Ambient wash, Infinite
      pad, Metallic choir and Shorten, **Clear** removes the settings, and the full
      PaulStretch controls sit inline: Mode (Stretch, HyperStretch, Shorten),
      Stretch amount, Freeze, FFT size, Window, Onset, Spectral effects (pitch
      shift, octave mixer, frequency shift, harmonics, tonal / noise, spread,
      filter, compressor), Free envelopes (Stretch multiplier and Free filter
      curve editors with On, Smooth, Linear / Cosine, Reset, click to add a
      point, drag to move it, double-click to remove it) and Binaural beats
      (stereo mode, mono mix, beat frequency and curve). Every edit is written
      to the project and sent to the host as a live `ps` message keyed
      `zone:<index>`, so notes that already sound follow the change.
- **Guide and Preferences** windows cover shortcuts, mouse use, playback,
  editing and views. Preferences holds the Language picker, session and editing
  options, and the Appearance theme picker: a grid of 13 palette cards (Default
  plus the twelve Daruma palettes) that recolor cards, pattern grid, piano scroll,
  meters and controls immediately.

Other behaviour:

- Opens, edits and saves `.drmi` projects. Unknown song data is kept intact on
  save. Undo / Redo snapshots cover edits (the inline sample bank is kept out
  of snapshots). Destructive sample edits clear song Undo / Redo (their
  snapshots hold zone window frames for the old audio) and undo through the
  Sampler tab's own Undo button, which puts back the old audio and only the
  zone windows that the edit moved. Global Undo / Redo, opening a project and
  loading a snapshot clear the Sampler's undo stack.
- The Sampler tab imports WAV files from disk with the system file picker, so
  new samples can be created in the native app without the HTML app. The host
  sample voice supports only a forward loop; loop modes such as reverse or
  ping-pong, granular playback, round-robin groups and loop crossfades are not
  offered.
- Tuning readout and tuning-aware degree-to-pitch for any EDO or step tuning,
  including `.scl` / `.kbm` imports, the shared tuning bank and the tuning
  editor.
- Song and pattern playback through the `edo-host` audio process (WebSocket on
  `ws://127.0.0.1:8767`, or `8766` in development). Scheduled note events carry
  their host frame, so the native app needs no timer pump; `start` is sent
  before the notes so the host clock begins at its preroll. They also carry
  their tuning degree (and the sample root and tune for sample notes), so a
  `tuning` message re-pitches every queued note when the song's tuning changes. LOOP SONG and PAT
  LOOP repeat until stopped; a muted, solo-excluded or frozen track stays
  silent. The schedule is the native port of the web `Sequencer`: it walks one
  tick at a time at 48 kHz, so it follows the rows and order, the Studio tempo
  lane (tick length per row, tempo messages when the row tempo changes), global
  and per-track swing, and cell micro-time. Notes use their real lengths: an
  explicit `len` becomes a gate token and an off at the end of the gate (across
  tempo changes), `dup` repeats become extra attacks with their own offsets
  and levels, chords share one gate, and note-off / note-cut cells (`-1` / `-2`)
  release the sounding voice. Volume and FX come from the cells like the web
  app: volume column, A level, volume slides, fade out, pitch slides, arpeggio,
  vibrato, detune, pan, speed (`F` under `0x20`) and tempo (`F` from `0x20`),
  jump (`B`) and break (`C`), the G–J step filters (on a note's own chain, or a
  `tfilt` on the held voice), sample-window bytes and the instrument chain
  (with its sidechain duck and pad overrides). Timeline audio clips play on
  channels 17 (no lane), 18 and 19 (audio lanes), with offset, gain, fades,
  crossfade, pitch, stretch, granular slices, PaulStretch and the lane mute /
  frozen-source solo rules; each clip stops at its own gate and every clip
  channel closes at the last tick. Automation lanes ride the same frame-stamped
  schedule: mixer fader and send moves, held-note volume, note-on cutoff and
  pad-filter chains, and sample-window moves land on their rows, with timed
  `chain` and `win` updates applied by the host to the held voices.
- The app opens the WebSocket to the host when it starts, so the online
  status, live meters and scope stream work before the first Play. When no
  host is running it keeps the usual offline status message.
- Live meters: while the WebSocket is open the worker reads the host's ~35 ms
  `pos` messages and stores per-instrument peaks, the master peak and the
  connection state. The pattern track strips, mixer strips, top-bar master
  meter and the status bar (`edo-host · online / offline`) use them; new peaks
  jump up and silence decays smoothly.
- Live scope stream: the worker also asks the host for its scope stream
  (`{"t":"scope","on":true}`) whenever the socket opens, and decodes the
  host-analysed frames (`[wave i16][spec f32][xy i16]`, base64) into the newest
  window plus a 36-frame history for the trail look (over a second at the
  host's 35 ms scope interval). The Oscilloscope and Lissajous cards and the
  Sound card's vector figure read this shared window;
  all DSP (trigger, FFT, stereo deflection) stays in `native/src/scope.rs`.
- MIDI input: `edo-host` opens the machine's MIDI input ports and streams
  note and control-change events over the socket, tagged with the port name
  and value. The app asks for the open port list in its `hello` replies
  and offers the ports in Preferences → **MIDI input** (`All devices` or one
  controller); other ports are ignored. The host rescans the machine's ports
  every two seconds, so a controller plugged in, unplugged or reconnected
  updates the list without a restart. Incoming notes sound the current
  instrument on audition voice tracks and, while `EDIT` is armed, write at the
  cursor like typed notes. `● MIDI rec` arms recording: notes played while the
  transport runs are held in a take; stopping opens the **MIDI take** window
  with quantize and monophonic switches, the note list, and Apply / Discard
  buttons. Quantize starts on, as in the HTML window; applying writes the notes
  as one undo step. Notes record on the host's transport frame, so their row
  timing follows what was heard. Every connected window gets the same MIDI
  events.
- MIDI learn: the Studio page lists the continuous controls — master level,
  tempo, global swing, each track level, each return level, each instrument's
  cutoff and resonance, and each audio-lane level. Press **Learn**, move a knob
  on the controller, and the CC is saved in the song as `midiLearn`, in the
  same shape the HTML app uses (host events use channel 0, as in the HTML
  app); **Forget** removes the assignment. Matching CCs move the control and
  send the live host message, so held notes hear filter moves at once. Tempo
  and swing changes take effect on the next Play, because the native app sends
  the whole song schedule up front; audio-lane gain is saved in the song, like
  the Studio lane slider.
- Plugin hosting (AU, CLAP, VST3, VST2, LADSPA): `edo-host` scans, loads and runs
  every plugin; the native app talks to it over the same JSON socket as the
  browser app. `+ Plugin...` in the FX tab (up to four hosted inserts per
  instrument) and `Plugin instrument…` in the Sound tab open a browser with
  instrument/effect modes, a format filter (AU, CLAP, VST3, VST2, LADSPA) and a
  search field. An instrument can play through a hosted instrument plugin in
  place of the internal synth; a hosted effect sits in the insert chain and
  shows its own card with a power pill (unloads the plugin from the host while
  cleared), an   `On` bypass switch, `Plugin window` (the plugin's own editor),
  `Parameters` (a searchable sheet of sliders and values that writes to the
  host after a short settle time, with deferred re-reads for CLAP) and
  parameter destinations in the Mod tab (see instrument **Mod** above).
  Plugins that crash the host's load probe are remembered for the session and
  stay unloaded and are skipped by host sync. The song stores each   plugin id, insert slot order and saved `pluginState`; saving asks the host for current
  patches first (4 s timeout), deactivating or reordering an insert reads its
  patch before the slot is cleared, and undo snapshots strip patches while a
  patch cache (seeded from the opened song and refreshed on save, deactivate,
  chain moves, and before every undo or redo) restores captured patches across
  undo and redo; the host loader then uses that patch. Undo and redo read the
  live patches first (4 s timeout; a timeout or lost host cancels that undo or
  redo instead of restoring an older patch), so a knob move made in a plugin
  after the edit being undone is kept rather than replaced by an older saved
  patch. Opening another song clears the host's old
  plugins and sends the new song's chains at once. The host runs as a sidecar (`edo-host --serve --port 8767`);
  the app reconnects and resends its plugin state when the host comes up.
  Headless LADSPA checks remain: `--ladspa-paths`, `--ladspa-scan` and
  `--ladspa-probe FILE`; on Windows and under Wine the VST2 checks are
  `--vst2-paths`, `--vst2-scan` and `--vst2-probe FILE`.
  On Linux the shipped app carries a second host, `edo-host-wine.exe`, built
  for Windows. Engine settings offers **Use Windows plugins (Wine)** and
  **Use the Linux plugin host**; switching restarts the host, saves patches
  first and restores the session on the new host. The successful choice is
  saved in `${XDG_CONFIG_HOME:-~/.config}/daruma/host-backend` and used at the
  next launch; opening a project that uses VST2 plugins switches to Wine
  automatically and saves that choice. Wine must be installed
  (`sudo apt install wine`; the `.deb` recommends it). In Wine mode the host
  loads 64-bit Windows VST2 DLLs as `VST2` effects or `VST2i` instruments;
  Linux CLAP and LADSPA plugins are not loaded in that mode. VST2 folders are
  read from `DARUMA_VST2_PATH` / `VST_PATH` (`;` or `:` lists), the usual
  `%PROGRAMFILES%` VST folders, and under Wine `~/.vst`, `~/.vst2`,
  `~/.lxvst`, `/usr/lib/vst`, `/usr/local/lib/vst` and `/usr/lib/lxvst`
  (mapped to `Z:\...`). The Flatpak bundle carries the helper but no Wine
  runtime, so the switch reports that Wine is not installed there.
- Window size / position and editor settings (pattern, cursor, octave,
  instrument, language, theme, chord library, MIDI input) are saved across restarts through
  eframe storage (serde) in `app.ron` under the platform data folder
  (`eframe::storage_dir` for app id `daruma-native`).
- PaulStretch settings live in `zone.ps` for sampler zones and `clip.ps` for
  clips, with the same schema, defaults, ranges and curve rules as
  `src/paulstretch.ts`. Edits send `{"t":"ps","inst":…,"key":"zone:<i>"
  |"clip:<i>","ps":…}` to the host; `ps: null` turns the stretcher off for
  the tagged voices.

### Menu bar

On macOS the app installs a native menu bar that follows the desktop shell:

- **Daruma Rusty**: About Daruma Rusty (name, version and credits), Services,
  Hide, Hide Others, Show All and Quit Daruma Rusty.
- **File**: New (`Cmd+N`), Open… (`Cmd+O`), Save (`Cmd+S`), Save As…
  (`Cmd+Shift+S`) and Close Window (`Cmd+W`). New opens the start screen, where
  you start a new project, open a file or load the built-in demo. New and Open
  ask on the start screen before discarding unsaved edits.
- **Edit**: Undo (`Cmd+Z`), Redo (`Cmd+Shift+Z`), Cut (`Cmd+X`), Copy
  (`Cmd+C`), Paste (`Cmd+V`), Select All (`Cmd+A`), Clear Lane…
  (`Cmd+Backspace`) and Settings… (`Cmd+,`; the Preferences window). Cut,
  Copy, Paste, Select All and Undo / Redo act on the focused text field when
  one is active; with no text field, Cut, Copy, Paste and Select All act on the
  Pattern tab block selection and Undo / Redo edit the song.
- **View**: Pattern (`Cmd+1`), Piano Scroll (`Cmd+2`), Arranger (`Cmd+3`), Mixer
  (`Cmd+4`), Studio (`Cmd+5`), Start Screen, and the Language submenu
  (English, Русский, 简体中文, Español, Français, العربية). Picking a language
  relabels the whole menu bar at once.
- **Pattern**: Chordomat (`Cmd+K`), Chord Library…, Snail Keys
  (`Cmd+J`), Euclidean Generator… (`Cmd+E`), PolyMetatron… (`Cmd+G`), Tuning
  Editor…, Scale Explorer…, New Pattern, Duplicate Pattern, Add to Order,
  Remove from Order, Transpose Down an Octave and Transpose Up an Octave.
- **Song**: Follow Playhead, Loop Song and Loop Pattern.
- **Instrument**: Modulation Matrix (`Cmd+Alt+M`), Plugin Parameters…
  (`Cmd+Alt+P`), Test Note and Plugin Browser… (`Cmd+P`). Test Note plays the
  first unmuted sample zone's root for a sampler, or middle C in the current
  tuning otherwise.
- **Window**: Minimize, Zoom, Toggle Full Screen and Bring All to Front.
- **Help**: Guide (`F1`).

File, app, window and guide commands work while a text field or modal sheet is
open and typing; song and pattern commands wait until no dialog, floating tool
or text field owns the keyboard. On other platforms the menu is absent and
the in-window toolbar and shortcuts remain.

### Keyboard shortcuts

| Keys | Action |
| --- | --- |
| `Z S X D C V G B H N J M` | Lower-octave tracker notes |
| `Q 2 W 3 E R 5 T 6 Y 7 U` | Upper-octave tracker notes |
| `-` / `=` | Octave down / up |
| Arrows | Move cursor row / track; Left / Right select note, instrument, volume or FX |
| `Shift+Arrows` | Extend the block selection (Left / Right walk fields and cross tracks) |
| `Shift+Home` / `Shift+End` | Extend the selection to the first / last row |
| `Cmd+A` | Select the whole pattern |
| `Alt+Shift+T` / `Alt+Shift+L` / `Alt+Shift+A` | Select the cursor track / row (line); collapse the selection to the cursor |
| Page Up / Page Down | Move cursor 16 rows |
| Home / End | First / last row |
| Enter | Advance one row |
| Backspace / Delete | Clear the current field (FX included), or every cell of the selected block |
| `0` / `1` | Note cut / note off in the note field |
| `Cmd+C` / `Cmd+X` / `Cmd+V` | Copy / cut / paste the selected block; paste clips at the pattern edges |
| `Cmd+D` | Duplicate the cursor cell at the next edit step, or the selected block directly below (overwrites rows below; clips at the pattern end) |
| `Alt+↑` / `Alt+↓` | Transpose the selected block up / down one degree; notes clamp to the tuning range |
| `Alt+Shift+↑` / `Alt+Shift+↓` | Transpose the selected block up / down one tuning period |
| `Alt+I` | Interpolate volume or FX between the block's first and last rows (cursor in the volume or FX column; at least three rows) |
| `Alt+[` / `Alt+]` | Shrink / expand the selected block rows; the pattern keeps its length and the selection follows the scaled rows |
| `Alt+Shift+R` / `Alt+Shift+I` | Reverse the block rows / invert its notes around the block's pitch axis |
| `Alt+Shift+G` / `Alt+Shift+H` | Glissando fills empty rows between each track's first and last note / humanize varies note velocities |
| `Alt+Enter` / `Alt+Shift+Enter` | Insert an empty row at the cursor on the current track / all tracks |
| `Alt+Backspace` / `Alt+Shift+Backspace` (or `Delete`) | Delete the cursor row on the current track / all tracks |
| `Alt+Shift+Right` / `Alt+Shift+Left` | Add / remove a note column (voice) on the cursor track |
| `Alt+Shift+M` / `Alt+Shift+S` | Mute / solo the cursor track |
| `Alt+.` / `Alt+,` | Increase / decrease the edit step (0–16) |
| `Alt+Shift+N` / `Alt+Shift+D` | New pattern / duplicate the current pattern |
| `Alt+Shift+O` / `Alt+Shift+X` | Add the current pattern to the order / remove the selected order slot |
| `Alt+PageUp` / `Alt+PageDown` | Previous / next order slot (wraps at both ends) |
| `0-9`, `A-F` | Edit instrument / volume hex; in FX with an effect set, shift a value hex digit |
| `0-9`, `A-F`, `G-V` in empty FX | Pick the FX command: 0–9, 10–15, 16–31 |
| Space | Play / Stop |
| Escape | Stop playback, or close Guide / Preferences / Chordomat / chord library / Snail Keys / rhythm window / scale explorer |
| `Cmd+Z` / `Cmd+Shift+Z` / `Cmd+Y` | Undo / Redo |
| `Cmd+S` / `Cmd+Shift+S` | Save / Save As |
| `Cmd+O` | Open |
| `Cmd+1` .. `Cmd+5` | Pattern, Piano Scroll, Arranger, Mixer, Studio |
| `Cmd+K` | Open or close Chordomat (switches from the chord library to the wheel) |
| `Cmd+J` | Open or close Snail Keys |
| `Cmd+E` / `Cmd+G` | Open, switch or close the Euclid / PolyMetatron tab of the rhythm window |
| `[` / `]`, `{` / `}` | Snail Keys open: walk one key / one octave |
| `Shift+Enter` | Snail Keys open: write the hovered key at the cursor; with HOLD on, toggle it in the held chord |
| `Return` | Snail Keys open with HOLD on: commit the held keys as one chord cell and advance the row (the hovered key when none are held) |
| `HOLD` switch | Chordomat or Snail Keys open: hold the chosen chord or rested-on/clicked key(s) until toggled off or Stop; in Snail Keys, clicks toggle held keys and Return commits the held chord |
| `REC` switch | Chordomat, Snail Keys or Piano Keys open: one shared record switch; while the transport runs, write what the picker rests on or holds at the playhead |
| `Cmd+N` | Open the start screen to start a new project (asks before discarding unsaved edits) |
| `Cmd+,` | Open Settings (Preferences) |
| `Cmd+Backspace` | Clear the current track lane (note, instrument, volume and FX) |
| `Cmd+P` | Open the plugin browser for the current instrument |
| `Cmd+Alt+M` / `Cmd+Alt+P` | Modulation Matrix / Plugin Parameters |
| `F1` | Open the Guide |
| `Cmd+W` | Close the window |
| `Cmd+X` / `Cmd+C` / `Cmd+V` / `Cmd+A` | Cut / Copy / Paste / Select All in the focused text field, or the Pattern block selection when no text field is focused |

The shortcuts from `Cmd+N` onward, apart from `F1`, plus the Cut / Copy /
Paste / Select All items, are delivered by the native menu bar on macOS. `F1`
opens the Guide on every platform. Edit → Settings… holds the same options as
the Preferences window (macOS labels the item Settings…).

**Guide (F1).** The Guide window has two pages. **Keyboard map** draws the
Apple or PC keyboard with a base action on each key, a modifier legend and
shortcut cards, including block selection, clipboard, block transforms
(transpose, interpolate, shrink/expand, reverse, invert, glissando and
humanize), row insert/delete, pattern/order, Piano Scroll, Chordomat and Snail
Keys controls; the **Mac** / **PC** buttons switch layouts. **Shortcuts** holds the full text guide (tracker editing, FX
commands, Piano Scroll, Chords and views). `Esc` or **Close** closes the
window.

Add these scroll keys when a scroll selection is active:

| Keys | Action |
| --- | --- |
| `Delete` / `Backspace` | Erase the selected scroll notes |
| `Option+Up` / `Option+Down` | Transpose the selected scroll notes one degree up / down |
| `Shift+Option+Up` / `Shift+Option+Down` | Transpose the selected scroll notes one tuning period up / down |

`Cmd-click` means `Ctrl-click` on Linux and Windows when the native app is not
running under the macOS menu bar.

## Piano scroll and chord editing

The Piano Scroll (`Cmd+2`, or View → Piano Scroll) shows one pattern as a vertical
roll. Time runs down and the tuning runs across. The top strip holds the track
chips; below it the keyboard strip previews pitches. The left gutter shows row
numbers and names the chord that the row spells across all tracks. The active
track draws at full strength, and the other tracks stay faint behind it for
context. A note is a bar from its row to its explicit gate, the next event on
its track, or the pattern end. Cursor and playhead rows use tinted bands. The
header shows the row count, note count and a row-height zoom slider. Hovering
the grid shows the row, pitch name and cents in the gutter corner; hovering a
bar outlines it; hovering an empty cell draws a dashed aim box.

### Mouse controls

| Action | Result |
| --- | --- |
| Click an empty cell | Write a note at that row and pitch when the button is released. Keep holding and drag down before release to give it an explicit gate length. |
| Click an existing chord row on another pitch | Add that pitch as a new voice in the same cell. The bars stack and share the cell's one gate. |
| Click a bar | Audition its pitch and place the cursor on the clicked row and track. A click does not write or erase the bar. |
| Drag a bar | Move that voice to another row and pitch. A polyphonic destination cell with room takes the voice into its chord; a monophonic or full destination replaces its note. The moved voice keeps its source length as an explicit gate, clamped at the pattern end; a voice joining a chord shares that chord cell's timing. One undo step. |
| Drag the top edge of a bar | Move the note head. It can change the micro-time inside the row or cross into another empty row, stopping after the previous event and before the next event. The tail stays fixed. One undo step. |
| Drag the bottom edge of a bar | Set an explicit gate. The minimum is one tick; the head stays fixed. A short gate keeps a small grab reach below its tail. One undo step. |
| `Option`-click below a bar's head | Add an attack on that bar's pitch at the clicked row. On a single note the earlier gate is trimmed to the new attack; on a chord the whole chord bar keeps its current end and the attack is added below it, so the other chord voices do not shorten. |
| `Shift`-click, or press the right button and drag | Erase the bar voice or gate under the pointer. Right-drag paints the eraser across notes and gates; one drag is one undo step. |
| `Cmd`-click a bar | Add or remove that note in the selection. Clicking empty grid clears the selection. A normal click on a bar or empty cell also clears it. |
| `Delete` / `Backspace` | Erase the selected scroll notes in one undo step. |
| `Option+Up` / `Option+Down` | Transpose the selected scroll notes one degree; add `Shift` for one tuning period. One undo step. |
| Click a track chip | Make that track the edited track and clear the scroll selection. |
| Click the keyboard strip | Preview that pitch through the cursor instrument; it does not write. |
| Click the gutter | Move the cursor to that row. |
| Wheel | Scroll rows. `Shift`+wheel slides the pitch window by octaves. `Cmd`+wheel zooms rows around the pointer. |

If a cell holds a note outside the visible pitch window, the first click on
that row scrolls the pitch window to show it instead of writing a hidden new
voice. Clicking a bar whose start has micro-time still grabs the bar; clicking
the row below an ordinary bar writes a new note instead of grabbing the tail.

Leaving the Scroll tab, or changing the active track with the arrow keys, `Tab`
or a chip, clears the selection and drops a half-finished drag; leaving the tab
also stops a preview note. Playback follow and cursor focus wait while a mouse
press or drag is held, so the grid does not move under the pointer. With no
selection, `Delete` / `Backspace` in Edit mode erases the cursor cell and holds
the note before it at its current end; an empty cell adds no undo step.

Every scroll edit that adds, moves, resizes or removes events writes explicit
gates where needed to keep the notes before it at their current ends. This
includes monophonic tracks and full chords. Editing one note therefore does not
change the length of a neighboring bar. The same rule covers drag move, head
and tail resize, selection delete, right-drag erase, add note and an
`Option`-click attack, including a note between the attacked bar and the new
attack. A new note on the same pitch uses the normal next-event length and a
same-pitch attack retriggers the single-note bar. A drawn gate snaps to whole
ticks from the note's own start, a moved bar keeps its source length up to the
pattern end, and a note with no explicit gate stops at the next event's own
micro-timed or swung frame (including the first attack of a chord).

### Chord editing in the scroll

A chord cell stores one root note, extra voices in its `chord` list, and one
gate for the whole cell. The scroll draws every voice as its own bar at the same
start and end, so each voice can be clicked, auditioned, dragged, erased or
transposed separately.

- **Create a chord:** click an empty cell to set its root note, then click
  another pitch in that same row. Each added pitch joins the cell's chord and
  stacks another bar. Clicking a bar while `Cmd` is held selects that voice;
  `Delete` removes only the selected voices.
- **Voice limits:** adding more voices raises the track's voice count up to the
  app's voice limit so the chord plays. A monophonic instrument can still store
a chord cell, but only one note sounds until Mono is turned off in the
  instrument inspector.
- **Move a chord voice:** drag one stacked bar. Moving it to an empty row takes
  that voice out of the chord and keeps its drawn length; the remaining voices
  keep the original cell's event and end. Moving it onto another polyphonic
  cell with room adds it to that cell's chord. Moving it onto a monophonic or
  full cell replaces that cell's note and keeps the moved voice's length.
- **Erase a chord voice:** `Shift`-click or right-drag one stacked bar. Only
  that voice leaves the cell. When the last voice leaves, the event clears and
  the note before it keeps its end.
- **Resize and attack:** all voices in one chord cell share one start and one
  gate. Dragging either edge resizes the whole chord cell. `Option`-click below
  one chord voice adds a new attack below the chord and keeps the chord bar's
  current end; it cannot cut only one voice of the chord.
- **Transpose a selection:** `Cmd`-click the voices to change, then press
  `Option+Up` or `Option+Down` (`Shift` for one tuning period). Voices keep
  their places in the chord; if two voices land on the same pitch, the
  duplicate is dropped.
- **Read the chord name:** the gutter reads the notes on each row across all
tracks and names the shape it recognizes, such as `maj`, `min`, `maj7`, `sus4`
or `add9`. A `≈` before the name marks a shape that is close to the stored
  chord in this tuning but not exact.

### Chordomat

`Cmd+K` opens Chordomat, the chord wheel. It has 17 built-in shapes plus the
in-scale chord (`scl`) and an off slot. Each shape draws as a Lissajous figure
in the current tuning. Hover or arrow-key focus enlarges the figure in the
center and shows its intervals in cents, nearest just ratio, mood sentence and
whether the loaded tuning can spell it exactly. Resting on a shape for 220 ms
auditions it through `edo-host` with the current writer voicing, on audition
tracks 16–19 so it does not disturb song tracks or mute/solo state; moving to
another shape, the empty slot or off the ring releases the notes unless HOLD
is on. HOLD latches the hovered shape, else the selected shape, and keeps it
sounding after the pointer leaves, after a pick, or after the window closes;
turning HOLD off or pressing Stop releases it. REC is the shared record switch
(its pill sits beside HOLD and matches the REC pills in Snail Keys and Piano
Keys): while the transport runs, each shape the pointer or arrow keys rest on
long enough to sound is also written at the playhead on the selected track with
the current writer voicing and Length, keeping the cell's instrument, in one
undo step, without moving the cursor. Arming HOLD or picking a shape does not
record; only resting on a shape does, and nothing is written while the
transport is stopped. Sample instruments send the
same zone and PaulStretch payload as a written note. Arrow keys walk the ring
and audition the same way; `Enter` writes the focused shape; `Esc` closes the
wheel without releasing a held chord. While Snail Keys or Piano Keys are open,
the keys of the shape the wheel shows light in both, and a held chord in either
keyboard draws a dashed ring round its matching or nearest shape here.

Clicking a shape writes the whole chord into one cell on the selected track at
the cursor row:

- **Voice:** root position, 1st, 2nd or 3rd inversion.
- **Voicing:** close or open spread.
- **Length:** Auto, 1/2 row, or 1, 2, 4, 8 or 16 rows. Auto keeps the tracker
  rule (the note runs until the next event on its track); any other choice
  writes an explicit gate in ticks at the current song speed, clamped at the
  pattern end. The same Length selector appears in Snail Keys and is shared
  with it.

The chord's voices stack in that track's pitch columns, and the track's voice
count rises to fit, up to eight voices. Chordomat never spreads voices across
tracks: every voice stays on the selected track, and the other tracks are left
alone. Old saved start-track and layout fields are ignored.

A dashed shape cannot be spelled exactly in the current tuning; clicking it
writes the nearest degree for each voice and the readout gives the error in
cents. Writing keeps an occupied cell's existing instrument and is one undo
step.

### Chord library and progressions

The **Chord library…** button in the Pattern card or Chordomat opens the
saved voicings and progressions shelf. It is stored in app settings outside the
song, so it travels between projects; changes save immediately.

- **Save voicings:** name and save the current wheel shape with its inversion
  and spread. **Custom voicing** takes cent intervals above
  the root, lowest first (for example `0, 386.314, 701.955`), with optional
  inversion and spread. Saved voicings stay in My voicings.
- **Use a voicing:** `Use` loads a saved voicing into Chordomat's shape and
  writer controls. `+ Step` adds a voicing to the progression draft.
- **Build a progression:** add the current Chordomat chord or saved voicings, pick
  each step's root motion from the shared motions or a saved one, reorder or
  remove steps, and use the suggestions ranked by shared tones, root movement
  and spellability. The suggestion style can favor balanced motion, common
  tones or stepwise motion. Save useful root motions by name in My root
  motions.
- **Save and place progressions:** `Save progression` stores the draft. Saved
  progressions appear in My progressions and as chips beside the Order list;
  `Add to order` appends one copy of the current pattern per step to the song
  order. Each copy writes its chord at row 0 from the current root and the
  accumulated root motions, and writes the whole chord into one cell on the
  selected track, replacing old chord voices there and raising the track's
  voice count to fit. Each copy uses the shared Length (Auto clears any old
  gate from the cell). Other tracks are left alone, and old saved start tracks
  and layouts are ignored. The whole phrase is one undo step.
- **Close and switch:** `Esc` closes the library; `Cmd+K` switches from the
  library back to the chord wheel.

## Run

```
bun run host          # terminal 1: start edo-host
bun run native:run    # terminal 2: open Daruma Rusty on the start screen
bun run native:run -- --open "docs/Techno 01.drmi"
```

To install Daruma Rusty as the `Daruma Rusty.app` bundle for the current user:

```
sh scripts/install-native-app.sh                 # into /Applications
sh scripts/install-native-app.sh "$HOME/Applications"
```

The bundle holds `daruma-native`, `edo-host` and a small compiled Cocoa
launcher. The launcher receives Finder's open-document Apple Event for a
`.drmi` / `.drma` file (and `--open FILE` when run from a shell), starts
`edo-host` when no host is listening on port 8766 or 8767, opens the file
with `--open`, and stops the host it started when the app's last window
quits. A document opened this way sends its chains and hosted plugins to the
host as soon as the connection comes up, before Play. The bundle is ad-hoc
signed; macOS Gatekeeper still rejects it if it is copied to another Mac.

Daruma Rusty keeps one window, because `edo-host` holds one set of plugin
slots. Opening another `.drmi` while the app is running sends the file to the
open window instead of starting a second process: the song replaces the one
in that window (after the start screen asks before discarding unsaved edits),
the host's chains and plugins switch to the new song, and the window comes to
the front. Starting `daruma-native --open FILE` directly does the same; a
relative path is resolved from the caller's folder, and the second launch
exits at once. Only the first window ever talks to `edo-host`.

The packaged archive has `daruma-native` (`.exe` on Windows) and `edo-host`
next to each other. The Linux archive also has `edo-host-windows.exe`, the
Windows host; start it through Wine when you want Windows VST2 plugins
(`wine edo-host-windows.exe --serve --port 8767`), or install Wine and switch
the engine inside the packaged Linux app. Start `edo-host --serve` (or run `bun run host` from a
checkout) before the app starts; the app connects to it at startup. The app
retries the connection every second while the host is offline, so a host that
starts later or restarts while the app is open connects again on its own and
the open song's chains and plugins are sent again. The status bar reports the
problem once per outage and stays silent while the app retries. Without the host
the editor still opens and saves projects; the status bar says the host is not
reachable.

Headless check of a project file:

```
daruma-native --check path/to/song.drmi
daruma-native --ladspa-paths
daruma-native --ladspa-scan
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
(`libxkbcommon-dev`, `libwayland-dev`, `libx11-dev`). To include
`edo-host-windows.exe` it also needs `gcc-mingw-w64-x86-64` and the Rust
target `x86_64-pc-windows-gnu` (`rustup target add x86_64-pc-windows-gnu`).
