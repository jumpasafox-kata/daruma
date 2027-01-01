# Daruma Keymap

Keyboard maps: [Mac](../public/keyboard-map-mac.svg) · [PC](../public/keyboard-map-pc.svg). The gap review and the keyboard-editing notes are in [KEYBOARD.md](KEYBOARD.md).

![Mac keyboard map](../public/keyboard-map-mac.svg)

![PC keyboard map](../public/keyboard-map-pc.svg)

## Transport and files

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

## View and modulation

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

## Pattern editing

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

## Chordomat, Snail Keys, Piano Keys and piano scroll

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

## Automation and arrangement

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

