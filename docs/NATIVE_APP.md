# Daruma Native

`daruma-native` is the native Rust desktop app, forked from the HTML interface.
It is its own binary (`native-app/`), separate from the Tauri webview app. The
HTML web app still ships: `daruma-web-<version>.tar.gz` holds the static web
build, and the project page keeps working as a website.

## What it does

The window follows the HTML app's layout: a top transport bar, a left rail
(Tuning, Order / Pattern, Instruments, Song), the central workspace, and the
instrument inspector on the right. The default palette is the Renoise-inspired
charcoal and warm orange look; **Preferences** offers twelve more Daruma
palettes (eight dark: Sumi, Koyo, Rin, Matcha, Yoru, Ume, Tide, Carbon; four
light: Washi, Sakura, Sora, Kogane). A theme applies at once and is saved.

At launch without a file the app opens on a start screen: a mascot hero, **New
project**, **Open project…** and a built-in **Techno 01** demo compiled into the
binary (the docs file is never written), plus a discard prompt when the open
song has unsaved edits. Click the mascot in the top bar to return to it.
Escape closes it. `--open FILE` skips the start screen.

- **Top bar**: the Daruma mascot (click for the start screen), Play / Stop,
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
  `.scl` scales and `.kbm` keyboard maps (with a clear-map button), and opens
  the tuning editor with **Edit tuning…**. A scale shows as STEPS and its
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
  remove, and live name edit. Selecting one drives the inspector.
- **Pattern**: pattern picker, rows, New / Dup / Clear lane / row count buttons,
  and the tracker grid. Cells hold note, instrument and volume; the selected
  field is highlighted. Clicking a cell selects row and track; typing tracker
  keys writes notes, hex digits edit instrument / volume, and the cursor moves
  with the arrow keys and Page Up / Page Down. Cells show tracker note names:
  `C-3` / `C#4` in plain 12-EDO and zero-padded `step.octave` pairs (for
  example `17.1` in 31-EDO) in every other tuning. Beat, bar, cursor, playhead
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
- **Chord wheel**: `Cmd+K` (or the `Chord -` button in the Pattern toolbar)
  opens a floating wheel of 17 chord shapes plus the in-scale chord and off.
  Every shape is drawn as its Lissajous signature in the loaded tuning, with the
  selected or hovered figure enlarged in the centre. The centre figure is live:
  it reshapes into a new shape when the focus moves, and while the chord sounds
  (hover audition) a bright trace head runs around the figure with a fading,
  level-following glow; in silence the whole figure stays visible. The readout names the
  chord, each voice in cents with the nearest just ratio, its mood sentence, and
  whether the tuning can spell it (dashed slots cannot and write the nearest
  degree). Click a shape to write the chord at the cursor, one voice per track,
  using the Voice (inversion), Voicing (close / open), Tracks and Layout
  (stacked / every other) controls. Arrow keys walk the ring and Enter picks.
  Resting the pointer on a shape for 220 ms auditions it through `edo-host`
  with the current writer voicing, on audition tracks 16–19 so it never
  disturbs song tracks or mute/solo state; moving to another shape, the empty
  slot, or off the ring releases the notes. Sample instruments send the same
  zone and PaulStretch payload as a written note; the sample bank, chain and
  modulation matrix are sent first if the host has not seen the project yet.
  Arrow-key walking auditions the same way.
- **Chord library**: the `Chord library…` button in the Order / Pattern card
  or in the chord wheel opens a shelf of saved voicings and progressions, kept
  outside the song in the app settings so it travels between projects and is
  written as soon as the shelf changes. It saves named voicings from the
  current wheel shape (or custom cents intervals) with their inversion, spread,
  start and step, and custom voicings appear in the wheel and toolbar by name.
  `Use` loads a saved voicing into the wheel and chord writer. The progression
  draft adds voicings or suggestions ranked by common tones and root motion
  (Common, Balanced or Stepwise), sets each step's root motion, and saves
  named root motions and progressions. `Save progression` stores the draft;
  saved progressions appear as chips in the Order / Pattern card and in the
  library's My progressions list. `Add to order` (in the library or on a chip)
  appends one copy of the current pattern per step to the order, writes each
  step's chord at row 0 from the current root and accumulated motions, clears
  the old chord there, writes polyphonic tracks as one chord cell (all of its
  voices play back) and uses the saved track layout for monophonic tracks, and
  is undone in one step by `Cmd+Z`. `Cmd+K` switches from the library back to the wheel; Escape closes
  it.
- **Piano Roll**: vertical roll with time running down and the tuning running
  across, as in the tracker and the web app. Track chips pick the edited track;
  the keyboard strip previews a pitch; the gutter shows row numbers and the
  chord each row spells. Bars come from the cells themselves: a note lasts to
  the next event on its track, or to its explicit gate. Click empty grid to
  write a note (drag on to set its gate); drag a bar to move it in time and
  pitch; drag either time edge to resize the gate or move the head across rows;
  Option-click below a head adds an attack; Shift-click or right-drag erases;
  Cmd-click selects notes, then Delete erases and Option-Up/Down transposes
  them. The wheel scrolls rows, Shift-wheel slides the pitch window, and
  Cmd-wheel zooms rows around the pointer. The zoom slider sets row height;
  playhead and cursor rows own matching bands.
- **Arranger**: order list with mini note-density dots, add / remove / move
  slot, Open in Pattern, LOOP SONG / PAT LOOP, and EDIT status. Clicking a slot
  opens its pattern.
- **Mixer**: master strip plus one strip per track with level fader, pan, Mute /
  Solo, four sends (A-D), VCA select and gain; horizontal scroll reaches the
  return and VCA strips. Strip meters show the real post-master and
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
- **Instrument inspector**: Sound, FX, Mod and Zones tabs.
  - **Sound**: wave / model picker with three groups — 24 Plaits engines,
    fifteen **Vector figures** and the legacy waves. A vector figure (Kepler–
    Bouwkamp, Sincos, Line horizon, Nyquist–Shannon, Butterfly, Spore garden,
    Bubble raft, Tropic rings, Wirdo spirals, Boing ball, Radar sweep, Fractal
    spiral, Glyph writer, Starfield, Harmonic bloom) replaces the Plaits macros
    with its own sliders, shows a live figure screen fed by the host scope
    stream, is stored as `instrument.vector` and is sent to the host as the
    `vector` field of the chain message. Plaits voices show macro sliders.
    Below either voice shape: amp ADSR with envelope drawing, filter cutoff /
    resonance with a response curve, output gain and pan. Edits are sent to the
    host as a live chain / mix update, so a sounding note follows them.
  - **FX**: insert chain with Filter (Philtermangler), Sidechain duck,
    **Oscilloscope** and **Lissajous** display devices. Each card has an on / off
    pill, controls, move up / move down and remove. The Oscilloscope card draws
    the host's triggered waveform, the left/right XY figure and a drag pad that
    sets the window length (16–512 samples) and trace gain (0.5–8×), with the
    strongest spectral peak in Hz beside the readout. The Lissajous card draws
    the XY figure in five modes (Line, Dots, Glow, Rainbow, Beam) from the ink
    chosen on a colour grid (hue across, brightness up), with the eight device
    presets (Phosphor, Amber CRT, Ice, Neon, Ember, Rainbow, Dots, Beam), Scale,
    Trail and Swap. Both device states are stored in the FX device JSON. The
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
  - **Zones**: sample picker from the project's inline sample bank and the
    sampler zone list (key low / high, root degree, gain, pan, tune, loop,
    mute). Samples stored inline by the HTML app are listed; creating new
    samples from audio files is still done in the HTML app. Each zone has a
    **PaulStretch** pill that opens its spectral stretch panel: Mode (Stretch,
    HyperStretch, Shorten), Stretch amount, Freeze, FFT size, Window, Onset,
    Spectral effects (pitch shift, octave mixer, frequency shift, harmonics,
    tonal / noise, spread, filter, compressor), Free envelopes (Stretch
    multiplier and Free filter curve editors with On, Smooth, Linear / Cosine,
    Reset, click to add a point, drag to move it, double-click to remove it) and
    Binaural beats (stereo mode, mono mix, beat frequency and curve). Opening
    the panel stores the default settings on the zone; **Clear PaulStretch**
    removes them and closes the panel. Every edit is written to the project and
    sent to the host as a live `ps` message keyed `zone:<index>`, so notes that
    already sound follow the change.
- **Guide and Preferences** windows cover shortcuts, mouse use, playback,
  editing and views. Preferences holds the Language picker, session and editing
  options, and the Appearance theme picker: a grid of 13 palette cards (Default
  plus the twelve Daruma palettes) that recolor cards, pattern grid, piano roll,
  meters and controls immediately.

Other behaviour:

- Opens, edits and saves `.drmi` projects. Unknown song data is kept intact on
  save. Undo / Redo snapshots cover edits (the inline sample bank is kept out
  of snapshots).
- Tuning readout and tuning-aware degree-to-pitch for any EDO or step tuning,
  including `.scl` / `.kbm` imports, the shared tuning bank and the tuning
  editor.
- Song and pattern playback through the `edo-host` audio process (WebSocket on
  `ws://127.0.0.1:8767`, or `8766` in development). Scheduled note events carry
  their host frame, so the native app needs no timer pump; `start` is sent
  before the notes so the host clock begins at its preroll. They also carry
  their tuning degree (and the sample root and tune for sample notes), so a
  `tuning` message re-pitches every queued note when the song's tuning changes. LOOP SONG and PAT
  LOOP repeat until stopped. Automation lanes ride the same frame-stamped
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
  window plus a three-frame history for the trail look. The Oscilloscope and
  Lissajous cards and the Sound card's vector figure read this shared window;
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
- Plugin hosting (AU, CLAP, VST3, LADSPA): `edo-host` scans, loads and runs
  every plugin; the native app talks to it over the same JSON socket as the
  browser app. `+ Plugin...` in the FX tab (up to four hosted inserts per
  instrument) and `Plugin instrument…` in the Sound tab open a browser with
  instrument/effect modes, a format filter (AU, CLAP, VST3, LADSPA) and a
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
  `--ladspa-probe FILE`.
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

- **Daruma Native**: About Daruma (name, version and credits), Services,
  Hide, Hide Others, Show All and Quit Daruma.
- **File**: New Project (`Cmd+N`), Open… (`Cmd+O`), Save (`Cmd+S`), Save As…
  (`Cmd+Shift+S`) and Close Window (`Cmd+W`). New Project and Open ask on the
  start screen before discarding unsaved edits.
- **Edit**: Undo (`Cmd+Z`), Redo (`Cmd+Shift+Z`), Cut (`Cmd+X`), Copy
  (`Cmd+C`), Paste (`Cmd+V`), Select All (`Cmd+A`), Clear Lane…
  (`Cmd+Backspace`) and Settings… (`Cmd+,`; the Preferences window). Cut,
  Copy, Paste, Select All and Undo / Redo act on the focused text field when
  one is active; otherwise Undo / Redo edit the song.
- **View**: Pattern (`Cmd+1`), Piano Roll (`Cmd+2`), Arranger (`Cmd+3`), Mixer
  (`Cmd+4`), Studio (`Cmd+5`), Start Screen, and the Language submenu
  (English, Русский, 简体中文, Español, Français, العربية). Picking a language
  relabels the whole menu bar at once.
- **Pattern**: Chord Wheel (`Cmd+K`), Chord Library…, New Pattern, Duplicate
  Pattern, Add to Order, Remove from Order, Transpose Down an Octave and
  Transpose Up an Octave.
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
| Arrows | Move cursor row / track; Left / Right select note, instrument or volume |
| Page Up / Page Down | Move cursor 16 rows |
| Home / End | First / last row |
| Enter | Advance one row |
| Backspace / Delete | Clear cell or digit |
| `0` / `1` | Note cut / note off in the note field |
| `0-9`, `A-F` | Edit instrument / volume hex |
| Space | Play / Stop |
| Escape | Stop playback, or close Guide / Preferences / chord wheel / chord library |
| `Cmd+Z` / `Cmd+Shift+Z` / `Cmd+Y` | Undo / Redo |
| `Cmd+S` / `Cmd+Shift+S` | Save / Save As |
| `Cmd+O` | Open |
| `Cmd+1` .. `Cmd+5` | Pattern, Piano Roll, Arranger, Mixer, Studio |
| `Cmd+K` | Open or close the chord wheel (switches from the chord library to the wheel) |
| `Cmd+N` | New project (asks before discarding unsaved edits) |
| `Cmd+,` | Open Settings (Preferences) |
| `Cmd+Backspace` | Clear the current track lane |
| `Cmd+P` | Open the plugin browser for the current instrument |
| `Cmd+Alt+M` / `Cmd+Alt+P` | Modulation Matrix / Plugin Parameters |
| `F1` | Open the Guide |
| `Cmd+W` | Close the window |
| `Cmd+X` / `Cmd+C` / `Cmd+V` / `Cmd+A` | Cut / Copy / Paste / Select All in the focused text field |

The shortcuts from `Cmd+N` onward, plus the Cut / Copy / Paste / Select All
items, are delivered by the native menu bar on macOS. Edit → Settings… holds
the same options as the Preferences window (macOS labels the item Settings…).

## Run

```
bun run host          # terminal 1: start edo-host
bun run native:run    # terminal 2: open Daruma Native on the start screen
bun run native:run -- --open "docs/Techno 01.drmi"
```

To install Daruma Native as an app bundle for the current user:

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

The packaged archive has `daruma-native` (`.exe` on Windows) and `edo-host`
next to each other. Start `edo-host --serve` (or run `bun run host` from a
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
(`libxkbcommon-dev`, `libwayland-dev`, `libx11-dev`).
