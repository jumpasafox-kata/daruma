# Techno with Daruma

Daruma is a tracker. Time runs down the rows, tracks run across. This guide takes you from one bar to a finished techno track at 132 BPM in C minor, using the built-in instruments. A microtonal variation is at the end.

The guide uses Daruma 0.1.0. Open the in-app Guide (F1) for the full manual and keymap.

Rows in Daruma count from 0. The first row of a pattern is row 0. A bar is 16 rows (0–15); a 64-row pattern is four bars. The arranger draws the same 16-row bars.

## What you will make

- A four-bar loop: kick, clap, hats, offbeat bass, and a short Cm stab.
- A 112-bar arrangement: intro, groove, drop, break, second drop, outro.
- A mixed WAV, plus stems if you want them.
- An optional 31-EDO version of the same idea.

The numbers are starting points. Change them until the groove works for you.

## 1. Set up

### Start a song

To hear the finished result first, load **Techno 01** from the Tutorial row. It is the four-bar loop and the 112-bar arrangement this guide builds.

If the Start sheet is open, choose **New project**. It makes an empty 12-EDO song.

If you have already passed the Start sheet, load **Tutorial 01 · The Grid** from the Tutorial row in the Song panel. It is already in 12-EDO and its tracks are named Kick, Snare, Hats, Bass, Lead, Pad, Bell and Your part. Save it under a new name before you change it.

Then press **New pat**. This makes a fresh 64-row pattern. Press **+** in the Order panel to add it to the song. The tutorial's old patterns stay in the song; remove their order slots with **−** when you no longer need them.

The tutorial starts with global swing at 8%. Before you write, open **Studio → Tempo & groove** and set **Swing %** to `0`, and set the Hats track's swing to `0`. You can add a little swing later.

Save now: **⌘S**, name it `Techno 01`.

### Set the grid

Set **BPM** to `132` in the top bar.

Leave **LPB** at `6`. Daruma's toolbar uses that name for the row speed. At the default setting the arranger draws a bar every 16 rows, so:

- one row = one 16th note;
- one bar = 16 rows;
- a 64-row pattern = 4 bars;
- a 16-bar section = four 4-bar order slots.

Set **Step** to `4` while you write the kick, clap and offbeat bass. The kick and bass land every four rows, so Step `4` walks the cursor from one to the next. Set **Step** to `2` for hats, and to `1` when you write hats on every row for swing. You can always move with the arrow keys.

Turn on **Pat loop** while you build the four bars. Turn on **Song loop** when you arrange.

### Track map

The instrument column decides the sound, not the track name. This map uses the tutorial's names. If you started from New project, rename the tracks or just follow the instrument numbers.

| Track | Use | Instrument | Note |
| --- | --- | --- | --- |
| 00 | Kick | `05` Kick | 36 (C3; try 24 for a deeper kick) |
| 01 | Clap | `06` Snare | 48 (C4) |
| 02 | Hats | `07` Hat | 60 (C5) |
| 03 | Bass | `00` Bass | 24 (C2) |
| 04 | Stab | `03` Pluck | C3, Eb3, G3 |
| 05 | Pad | `02` Pad | chords |
| 06 | Perc | `04` Bell | high notes |
| 07 | Extra | any | spare |

### How to type in a cell

Each track's row has four fields: **Note**, **Instrument**, **Volume**, **FX**. The left and right arrows move between fields. **Tab** changes track.

- **Note**: Set **OCT** first. The keys are laid out like a piano: `Z` is C, `S` is C#, `X` is D, `D` is Eb, `C` is E, `V` is F, `G` is F#, `B` is G, `H` is Ab, `N` is A, `J` is Bb, `M` is B. At OCT 3, `Z` writes C3 (degree 36). At OCT 2, `Z` writes C2 (24). At OCT 4, `Z` writes C4 (48). At OCT 5, `Z` writes C5 (60).
- For any other note, open the **Spiral** (⌘J) and click the key. It writes at the cursor and does not depend on the computer-key map.
- **Instrument**: Select the instrument in the instrument dock before you write; the note fills in its number. You can also move to the Instrument field and type the hex number (`05`, `06`, `07`).
- **Volume**: Move right to the Volume field and type hex. `40` is full, `20` is half, `10` is a quarter.
- **FX**: Move right to the FX field and type the command letter, then two hex digits. For example `J30` or `G80`.
- `0` and `1` in the Note field are note cut and note off.

**Clear…** wipes the lane under the cursor for the track. Put the cursor in the track's Note field, press **Clear…**, and choose **Clear all lanes** to empty the whole track.

## 2. The one-bar grid

This is the whole groove. Every line is one track, every column is one 16th note. The row numbers are the app's 0-based rows.

```text
row    00 01 02 03 04 05 06 07 08 09 10 11 12 13 14 15
beat    1  .  .  .  2  .  .  .  3  .  .  .  4  .  .  .
kick    X  .  .  .  X  .  .  .  X  .  .  .  X  .  .  .
clap    .  .  .  .  X  .  .  .  .  .  .  .  X  .  .  .
hat     X  .  X  .  X  .  X  .  X  .  X  .  X  .  X  .
bass    .  . C2  .  .  . C2  .  .  . Eb2 .  .  . G2  .
stab    .  .  .  .  .  . Cm  .  .  .  .  .  .  .  .  .
```

The kick is on every beat (four on the floor). The clap is on beats 2 and 4. The hats are 8th notes. The bass answers the kick on the "and" of each beat. The stab sits on the "and" of beat 2, once per bar.

### Write the kick

1. Select instrument `05` Kick.
2. Put the cursor on the Kick track, row 0, in the Note field.
3. Set OCT to `3` and Step to `4`.
4. Press `Z` four times. The first note lands on row 0; the cursor then moves to 4, 8 and 12. Each note is C3 (degree 36).
5. Go back to row 0. Move right to the Volume field and type `38`. Move down 4 rows and type `38` on the other three kicks.
6. Optional: move right to the FX field and type `J30` on each kick. This adds a little soft-clip drive.

Note 36 is C3. If you want more sub, try note 24 (C2) or 12 (C1). Shorten the Kick's Decay in the instrument panel if it overlaps the bass.

### Write the clap

1. Select instrument `06` Snare.
2. Put the cursor on row 4, set OCT to `4`, and press `Z`. That is C4 (degree 48).
3. Move to row 12 and press `Z`.
4. Set the Volume field to `2A` on both claps.
5. Put the cursor on one clap note and open **Studio → Duplicator**.
6. Set Repeats `2`, Time `2` ticks, Chance `100%`, Velocity `60%`, Pitch step `0`.
7. Apply the stack. Do the same on the other clap note.

The two extra attacks turn the snare into a short clap. At the default speed, 2 ticks is a small flam.

### Write the hats

1. Select instrument `07` Hat.
2. Put the cursor on row 0, set OCT to `5` and Step to `2`.
3. Press `Z` eight times: rows 0, 2, 4, 6, 8, 10, 12 and 14. These are 8th notes.
4. Set Volume `10` on all eight hats. Set `18` on the offbeats at rows 2, 6, 10 and 14.

The default Hat is a short closed hat. For an open hat, use a hat sample or plugin, or edit an unused instrument into a second hat with a longer decay. Do not try to stretch the closed hat with a long gate; its envelope is already short.

For a 16th-note swing, set Step to `1` and write hats on every row instead, set Volume `08`, and set the Hats track's swing to 8–12% in **Studio → Tempo & groove**. The odd 16ths sit late; the kick stays straight. Do not expect 8th hats on even rows to swing.

### Write the offbeat bass

1. Select instrument `00` Bass.
2. Put the cursor on row 2, set OCT to `2` and Step to `4`.
3. Press `Z` at row 2 (C2, 24). The cursor moves to row 6; press `Z` again (C2).
4. At row 10, press `D` (Eb2, 27).
5. At row 14, press `B` (G2, 31).
6. Set Volume `2A` on all four notes.
7. Put the cursor on each bass note and use **Studio → Timing**. Set Start to `0` and Length to `3` ticks, then **Set gate**. This makes a short, plucky bass.
8. Optional: move to the FX field and type `G80` on each note for a slightly darker low-pass.

The bass is on the offbeats so the kick owns the downbeats. That space is the groove.

### Write the stab

1. Select instrument `03` Pluck.
2. Open the **Roll** (⌘3).
3. Select the Lead track.
4. Go to row 6. Click three notes on that row: C3 (36), Eb3 (39) and G3 (43). That is a C minor triad.
5. Drag the bottom edge of the bars up to make a short gate, or select the cell and use **Studio → Timing → Length** `2` or `3` ticks, then **Set gate**.
6. Back in the Pattern view, set the cell's Volume to `1E`.

One stab per bar is plenty. In bar 2, try the same shape on Ab at row 26 or row 30: Ab2 (32), C3 (36), Eb3 (39). Leave the other bars empty.

You can also use the **Chord wheel** (⌘K) to explore shapes and write a chord at the cursor. The Roll is the direct way to place the three notes yourself.

### Hear the loop

Press **Space**. You should hear:

- a steady kick on every beat;
- a clap on 2 and 4;
- 8th hats;
- a short bass on the offbeats;
- one short Cm stab on the offbeat.

If something is missing, check the track's mute and solo in the Mixer, the instrument number in the note's column, and the master level.

## 3. Copy the bar to four bars

A 64-row pattern is four bars. The first bar is rows 0–15.

1. Click the cell at row 0, track 00.
2. Hold `Shift` and click the cell at row 15, track 07. The Block bar should read something like `rows 0–15 · 8 tracks`.
3. Press **⌘C**.
4. Click row 16, track 00. Press **⌘V**. Repeat at row 32 and row 48.

Now the pattern is four bars long. Make small changes so it does not repeat like a machine:

- Bar 2 (rows 16–31): change the bass at row 22 to Bb2 (OCT 2 + `J`, degree 34). Keep C2 at 18, Eb2 at 26 and G2 at 30.
- Bar 3 (rows 32–47): keep the first bar's bass.
- Bar 4 (rows 48–63): change the last bass note at row 62 to Bb2 (degree 34), and add a small fill in the last four rows.
- Fill: set Step to `2` and write snare notes at rows 60 and 62, or use the Duplicator on a snare at row 60 with Repeats 3, Time 6 for a roll down the last four rows. Keep the fill quiet.

You can also use **Ops → Humanize** on the hats to vary their velocities, or **Ops → Glissando** on a bass run.

Press **Pat loop** and listen to the four bars. This is the loop the rest of the track is built from.

## 4. Sidechain the bass to the kick

The kick and bass both live in the low end. Daruma can duck the bass every time the kick hits.

1. Select the Bass instrument in the instrument dock.
2. At the end of its device chain, press **+** and choose **Sidechain**.
3. Set **Key** to `05 Kick`.
4. Set **Attack** to about `5 ms`.
5. Set **Release** to about `120 ms`.
6. Drag the duck curve down until the bass ducks by about half when the kick hits. Start around 50–60% depth.

The key is an instrument, not a track. `05 Kick` means the Kick instrument, so every kick note on any track ducks the bass. This is what you want.

Play the loop. The bass should pulse with the kick instead of fighting it. If the pump is too obvious, reduce the depth or shorten the release. If the bass still sounds muddy, shorten its Length and lower its cutoff.

Add a lighter Sidechain to the Pad later, with the same key and about 30% depth.

## 5. Add space

Daruma's four return buses are filtered parallel paths, not reverbs. They are still useful: a low-pass return softens a stab, a high-pass return adds air to hats.

1. Open the Mixer and the **Returns A–D** fold.
2. Return A (call it Room): low-pass, cutoff `2500 Hz`, resonance `0.20`, gain `0.50`, pan `40`.
3. Return B (call it Air): high-pass, cutoff `1800 Hz`, resonance `0.15`, gain `0.45`, pan `60`.
4. Put the pattern cursor on the Lead track. In the Mixer strip that follows the cursor, set Send A to `30%`.
5. Put the cursor on the Pad track. Set Send A to `40%`.
6. Put the cursor on the Hats track. Set Send B to `15%`.
7. Keep the Kick and Bass sends at zero.

The strip in the Mixer follows the pattern cursor. If a send lands on the wrong track, move the cursor to the right track and set it again.

For echo, add **kijambiya** to the Stab instrument's chain. Open its **Delay** section, lock it to `1/8` or `1/16`, set Feedback to about `30%`, and raise the band's **Delay send**. The delay is fed by the channel sends inside kijambiya, so the send level decides how much echo you hear.

For reverb, add a reverb plugin to the instrument's chain with **+ → Plugin…**. The return buses cannot hold a plugin; a reverb goes on the instrument that needs it. A dry kick and bass are normal in techno, so you do not need reverb on everything.

## 6. Add percussion and movement

### Euclid for a hypnotic percussion line

1. Select instrument `04` Bell.
2. Press **⌘E**.
3. Add a line: Track `06` Bell, Pulses `5`, Steps `16`, Rotate `0`, Note `C5` (`60`), Volume `10`.
4. Press **Fill pattern**.

Euclid spreads 5 hits over 16 rows. It replaces the notes on the Bell track, so use it in a copied pattern if you want to keep the original. This is a good line for a low-volume blip that repeats against the 4/4 kick.

### PolyMetatron for a skeleton

PolyMetatron is a seeded six-voice rhythm engine for minimal techno. It is a fast way to get an idea when you are stuck.

1. Press **⌘G**.
2. Try Seed `7`, Bars `4`, Density `50`, Evolution `65`.
3. Leave **Generative intro** and **Breakbeats** on.
4. Press **Write pattern**. It writes a new pattern of 4 bars (64 rows) to tracks 0–5 and picks matched Kick, Snare, Hat, Pluck, Bell and Pad instruments.
5. Leave **Add to order** on if you want to hear it in the song.

The generator does not overwrite existing patterns. Use its pattern as a sketch, a break, or a remix. Edit the kick and bass to fit your loop.

### Automation

Automation is stored in the pattern. A curve in a four-bar pattern repeats every time that pattern plays.

For a filter sweep on the stab or pad:

1. Put the cursor on the track and select the instrument.
2. Choose **Auto → Cutoff** in the pattern toolbar.
3. Click a point at row 0, near `0.2`.
4. Click a point at row 63, near `0.8`.
5. Play the loop. The filter opens across the four bars.

Or use **Auto rec** (`Alt+R`): start the transport, arm Auto rec, move the instrument's Cutoff knob while the loop plays, then stop. The moves are written into the playing pattern at the playhead row.

For a send rise, choose the track's **Send A** lane and draw from `0.1` to `0.4`. For a fader drop, choose the track's **Fader** lane.

## 7. Arrange the track

The four-bar loop you just built is the full pattern. Call it **C**: it is the drop. Build the other patterns from it with **Dup** and **Clear…**. That way every section starts from a working loop.

The track is 112 bars, about 3:24 at 132 BPM.

| Section | Bars | Pattern | What plays |
| --- | --- | --- | --- |
| Intro | 16 | A × 4 | Kick and hats |
| Groove | 16 | B × 4 | Add clap and bass |
| Drop | 32 | C × 8 | Full groove plus stab |
| Break | 16 | D × 4 | Pad, hats and perc |
| Drop 2 | 16 | C × 4 | Full groove again |
| Outro | 16 | A × 4 | Strip back to kick and hats |

To make the patterns:

1. **C**: the full four-bar loop. It already has kick, clap, hats, bass and stab. Add the Euclid percussion if you want it.
2. **B**: select C and press **Dup**. Put the cursor on the Lead track, press **Clear…**, and choose **Clear all lanes**. Do the same for the Bell track if it has percussion. B is the groove: kick, clap, hats and bass.
3. **A**: select B and press **Dup**. Clear the Snare and Bass tracks all lanes. A is the intro: kick and hats.
4. **D**: select C and press **Dup**. Clear the Kick, Snare, Bass and Lead tracks all lanes. Keep the Hats and Bell. Select instrument `02` Pad, then add a long Pad chord at row 0: C3, Eb3 and G3 on the Pad track, with a long gate. D is the break.

**Clear…** wipes the lane under the cursor for the track. Put the cursor in the track's Note field, open Clear…, and choose **Clear all lanes** to empty all four lanes of that track. It asks first; `⌘Z` undoes it.

To fill the order:

1. Select A. Press **+** four times.
2. Select B. Press **+** four times.
3. Select C. Press **+** eight times.
4. Select D. Press **+** four times.
5. Select C. Press **+** four times.
6. Select A. Press **+** four times.

Open the **Arranger** (⌘2) to see the blocks.

### Builds and transitions

A four-bar filter curve repeats. For a one-way 16-bar build, make a copy of the pattern and draw a higher endpoint in the copy. Use the copy only in the build section. This is easier than trying to draw a 16-bar curve inside a four-bar pattern.

For the break, automate the Pad's cutoff from low to high, or open it by hand. For the drop, return to the dry, full pattern. A one-bar filter sweep before the drop is enough.

If you want a tempo move, open **Studio → Tempo & groove → Tempo lane**, put a point at the start of the build at 128 BPM and a point at the drop at 132 BPM. The WAV bounce and MIDI file follow the same lane. Keep the move small; techno is usually steady.

## 8. Mix

Open the Mixer. Put the pattern cursor on a track to show its strip. These are starting gains, not rules.

| Track | Gain | Pan | Send | Notes |
| --- | --- | --- | --- | --- |
| Kick | 0.90 | 50 | — | Short decay; `J30` if you want drive |
| Clap | 0.65 | 50 | A 10% | Duplicator flam |
| Hats | 0.50 | 58 | B 15% | 8ths; accents on the offbeats |
| Bass | 0.80 | 50 | — | Sidechain from `05 Kick` |
| Stab | 0.55 | 42 | A 30% | Short gate |
| Pad | 0.40 | 42 | A 40% | Long chord in the break |
| Perc | 0.45 | 62 | B 20% | Euclid line |
| Extra | 0.40 | 68 | A 30% | Spare |

- Put drums on **VCA 1** and tonal parts on **VCA 2**. Ride a VCA for a drop or a breakdown instead of moving every fader.
- Keep the kick and bass at pan 50. Check the mix in mono; the low end should not disappear.
- Leave the master at about `90`. Watch the OUT meter and leave headroom. If it clips, lower the track gains or the instrument gains, not just the master.
- The kick should be the loudest single element. The bass should be felt as much as heard. The hats and perc should sit behind the clap.
- Do not send the kick or bass to the returns. Keep the low end dry and tight.
- The returns are filters. If you want reverb, put a reverb plugin on the instrument. If you want echo, use kijambiya's delay or a delay plugin.

A useful check: play the track at low volume. If the groove still works quietly, the balance is close. Then check it on headphones and on a phone speaker.

## 9. Save and export

1. **⌘S** saves the project as a `.drmi` file.
2. **⇧⌘E** opens the Export sheet.
3. Choose a name and folder.
4. The sheet writes the project, a Standard MIDI file, and a WAV bounce.
5. Turn on **Stems** if you want one WAV per track. Stems close the sends, so use the full WAV for the finished mix and the stems for a remix or a DAW session.
6. The WAV bounce needs the native host. Daruma starts it; the sheet says if it is not connected.

The MIDI file carries the tuning as pitch bends, so a microtonal part survives into a DAW.

## 10. Make it microtonal: 31-EDO

Daruma's point is any-EDO tuning. The same track works in 31-EDO with a different color.

1. Open the **Tuning** panel.
2. Under **Equal division**, click `31`. The step is about 38.7 cents; the octave has 31 keys instead of 12.
3. Use the **Spiral** (⌘J) to play and write notes. Click a key, or use `[` and `]` to walk, `{` and `}` to jump an octave, and `Shift+Enter` to write the hovered key.
4. Use the **Chord wheel** (⌘K) to find near-just triads. The wheel draws each shape as its Lissajous figure in the loaded tuning, so a 31-EDO third looks and sounds different from a 12-EDO third.
5. Keep the drums simple. The kick, snare and hats are pitch-based too, so their note numbers now mean different degrees. Tune the kick by ear; try the same note and then a few steps lower.
6. Write a lead with adjacent degrees. The small steps create a slow drift that is hard to get in 12-EDO. Leave space between the notes so the tuning is heard.
7. Use the same arrangement and mix. The 31-EDO version can be a B-side or a break section.

The app opens on the 31-EDO demo **Thirty-One Steps**. **Tutorial 02 · 31 Steps of Color** is in the Tutorial row. Listen to both to hear how the chords and melodic runs use the finer grid.

## 11. Troubleshooting

| Problem | Check |
| --- | --- |
| No sound | Press Space; check the host status; check track mute and solo; press **Clear solos**; raise the master and the instrument gain; make sure the Note field has a note. |
| A pattern does not play | Add it to the Order with **+**; turn on Song loop; select the right pattern. |
| A note is an octave off | Check the **OCT** field, or write the note from the Spiral. |
| The block copy missed tracks | Click the first cell, then Shift-click the last cell. Check the Block bar before `⌘C`. |
| A chord sounds as one note | The instrument may have Mono on. Use a poly instrument such as Pluck or Pad, or turn Mono off. Also check the track's voice count. |
| Bass and kick fight | Sidechain the bass from `05 Kick`; shorten the bass Length; lower the bass cutoff; try a higher kick note. |
| Hats are harsh | Lower the hat volume; shorten the Hat decay; use a low-pass; use fewer 16ths. |
| Swing is not audible | Swing delays alternate 16ths. Use 16th hats, set the Hats track swing to 8–12%, and keep the kick on the beats. 8th hats on even rows do not move. |
| Automation does nothing | Check the Auto lane: instrument lanes and track lanes are different. Auto rec writes into the playing pattern, not the pattern you are editing while stopped. |
| Export is silent | The WAV bounce needs the native host. Check the export sheet and the status bar. |
| The tuning changed the melody | Note numbers are degrees of the current tuning. Set the Tuning panel back to 12-EDO, or rewrite the part with the Spiral. |
| The mix clips | Lower the track gains and the kick/bass levels; check the master; leave headroom. |
| I want reverb | The returns are filters, not reverbs. Add a reverb plugin to the instrument chain. For echo, use kijambiya's delay. |

## 12. Reference

### Shortcuts used here

| Keys | Action |
| --- | --- |
| Space | Play / stop |
| ⌘S / ⇧⌘S | Save / Save As |
| ⇧⌘E | Export |
| F1 | Guide: workflow, manual, keymap |
| ⌘1 / ⌘2 / ⌘3 | Pattern / Arranger / Roll |
| ⌘K | Chord wheel |
| ⌘J | Spiral keyboard |
| ⌘E / ⌘G | Euclid / PolyMetatron |
| Alt+R | Automation record |
| ⌘Z / ⇧⌘Z | Undo / redo |
| Tab | Next track |
| Click, then Shift-click | Select a block |
| Shift + arrows | Extend a block with the keyboard |
| ⌘C / ⌘V | Copy / paste |
| 0 / 1 | Note cut / note off |
| Alt+↑ / Alt+↓ | Transpose one degree |

### FX commands for techno

| Command | Use |
| --- | --- |
| `Gxx` | Low-pass at a cutoff. `G30` is dark, `G90` is open. Holds until the next note. |
| `Hxx` | High-pass. Good for a build or a thin break. |
| `Jxx` | Drive into the soft clip. `J30` on a kick or bass adds grit. |
| `Axx` | Set volume. `40` is 100%, `20` is 50%. |
| `6xx` | Pan. `00` is left, `80` is center, `FF` is right. |
| `1xx` / `2xx` | Pitch slide up / down, in cents per tick. |
| `3xx` | Glide to the next note, in ticks. |
| `Exx` | Detune around 80. A small value widens a lead. |
| `4xy` | Vibrato speed x, depth y. |

One FX command per cell. A value effect holds from its row until the next note on the track.

### Terms

- **Row**: one step in time. Rows count from 0. At the default speed, one row is a 16th note.
- **Pattern**: a block of rows with one cell per track per row.
- **Order**: the list of patterns that makes the song. One pattern can appear many times.
- **Instrument**: the sound source. The instrument column on a note chooses it.
- **Device / insert**: an effect in an instrument's chain, such as Sidechain or kijambiya.
- **Send / return**: a copy of a track sent through a return bus's filter and back into the mix. Not a reverb.
- **VCA**: a group fader that scales the tracks assigned to it.
- **Automation**: a curve for a control, stored in the pattern.
- **Sidechain**: a device that ducks one channel when another channel plays.
- **EDO**: equal divisions of the octave. 12-EDO is standard; 31-EDO is the microtonal color used here.
- **LPB**: the toolbar's row-speed field. Leave it at 6 for this guide; at 6 the arranger draws 16 rows to a bar.

### A final check

Play the track from the intro to the outro without stopping. If the energy rises and falls in the right places, the arrangement works. If a section feels empty, add one element, not five. If it feels crowded, remove one.

Then export the WAV, listen to it away from Daruma, and start the next track. The second one will be faster.
