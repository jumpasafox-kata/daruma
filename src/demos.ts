// Songs to open the instrument with.
//
// The tuning demos are 64-row loops built from the intervals that make each
// tuning worth having: 31-EDO's near-just thirds, and 53-EDO's finer grid with
// near-just 5/4 and 3/2 plus comma-sized runs. The tutorial songs
// are complete little arrangements, each one foregrounding a different part of
// the app: pattern/order basics, chord and micro-time color, then automation,
// sends, VCAs and tempo.

import type { AutoTarget } from './automation';
import { makeDevice } from './fx';
import { blankSong, defaultSong, makePattern, type Cell, type Pattern, type Song, type Track } from './song';
import { edoTuning } from './tuning';

function cell(
  note: number,
  inst: number,
  vol: number | null = null,
  extra: Partial<Cell> = {},
): Cell {
  return { note, inst, vol, fx: null, ...extra };
}

function place(
  p: Pattern,
  row: number,
  track: number,
  note: number,
  inst: number,
  vol: number | null = null,
  extra: Partial<Cell> = {},
): void {
  if (!p.rows[row] || !p.rows[row]![track]) return;
  p.rows[row]![track] = cell(note, inst, vol, extra);
}

/** An empty song with eight tracks and one pattern: 32 rows for a tutorial
 *  exercise, 64 for the tuning demos. */
function blank(lines = 32): Song {
  return blankSong(lines);
}

/** One cell holding a chord, the way the chord strip and voice count read it. */
function chord(p: Pattern, row: number, track: number, notes: number[], inst: number, vol: number): void {
  const [first, ...rest] = notes;
  if (first === undefined) return;
  place(p, row, track, first, inst, vol, rest.length > 0 ? { chord: rest } : {});
}

function nameTrack(s: Song, index: number, name: string, over: Partial<Track> = {}): void {
  const track = s.tracks[index];
  if (!track) return;
  track.name = name;
  Object.assign(track, over);
}

function auto(p: Pattern, inst: number, target: AutoTarget, points: Array<{ row: number; value: number }>): void {
  (p.automation ??= []).push({ inst, target, points });
}

/** Put a Philtermangler in the pad's insert chain so a filter lane has a target. */
function filteredPad(s: Song): void {
  const pad = s.instruments[2];
  if (!pad) return;
  const filter = makeDevice('filtermangler');
  filter.type = 'lowpass';
  filter.cutoff = 900;
  filter.res = 0.34;
  filter.mix = 0.82;
  filter.envAmt = 0.16;
  pad.fx = [filter, ...(pad.fx ?? [])];
}

/** The shared kick, snare, hats and bass foundation in 12-EDO. */
function drumsAndBass(p: Pattern, roots: readonly number[]): void {
  for (let phrase = 0; phrase < 4; phrase++) {
    const r = phrase * 8;
    const root = roots[phrase]!;
    place(p, r, 0, 36, 5, 40);
    place(p, r + 4, 1, 48, 6, 26);
    for (let h = 0; h < 8; h += 2) place(p, r + h, 2, 60, 7, h === 0 ? 18 : 12);
    place(p, r, 3, root, 0, 34);
    place(p, r + 4, 3, root + 7, 0, 24);
    place(p, r + 6, 3, root + 12, 0, 20);
  }
}

/**
 * 31-EDO: 38.7 cent steps, so 5/4 lands on degree 10 (387.1¢) and 3/2 on 18
 * (696.8¢). An eight-bar minor loop in C with a pentatonic lead over it, and a
 * pad voiced on those near-just thirds.
 */
export function demo31(): Song {
  const s = blank(64);
  s.title = 'Thirty-One Steps';
  s.bpm = 96;
  s.speed = 6;
  s.tuning = edoTuning(31);
  const p = s.patterns[0]!;

  // C2, Ab1, Eb2, Bb1 — a i–VI–III–VII loop, a bar each. Written as semitones
  // from C0 and rounded to the nearest 31-EDO step: degree 54 is A natural, not
  // the Ab the VI needs, and A natural over a C minor loop is the wrong chord.
  const roots = [24, 20, 27, 22].map((semi) => Math.round((semi * 31) / 12));
  // Chord qualities of that loop in C minor: i and III are minor, VI and VII
  // major. In 31-EDO the minor third is 8 steps (310¢), the major third 10
  // (387¢) — the near-just thirds this tuning is here for.
  const thirds = [8, 10, 8, 10];
  for (let bar = 0; bar < 4; bar++) {
    const r = bar * 8;
    const root = roots[bar]!;

    // Bass: root, fifth, octave, fifth.
    place(p, r + 0, 0, root, 0, 34);
    place(p, r + 2, 0, root + 18, 0, 24);
    place(p, r + 4, 0, root + 31, 0, 28);
    place(p, r + 6, 0, root + 18, 0, 22);

    // Pad: root, minor third, fifth, voiced a period up on three tracks.
    place(p, r + 0, 2, root + 31, 2, 14);
    place(p, r + 0, 3, root + 31 + thirds[bar]!, 2, 12);
    place(p, r + 0, 4, root + 31 + 18, 2, 11);

    // Lead: minor pentatonic above the bar's root (0, 8, 13, 18, 25 steps).
    const lead = root + 62;
    place(p, r + 1, 1, lead + 18, 1, 30);
    place(p, r + 3, 1, lead + 25, 1, 26);
    place(p, r + 5, 1, lead + 31, 1, 30);
    place(p, r + 7, 1, lead + 13, 1, 24);
  }

  // Second half: the same loop developed. The lead answers a period up, the
  // bass climbs to the near-just third, and the pad opens an octave higher.
  for (let bar = 4; bar < 8; bar++) {
    const r = bar * 8;
    const root = roots[bar % 4]!;

    place(p, r + 0, 0, root, 0, 34);
    place(p, r + 2, 0, root + 18, 0, 26);
    place(p, r + 4, 0, root + 31, 0, 30);
    place(p, r + 6, 0, root + 31 + thirds[bar % 4]!, 0, 24);

    place(p, r + 0, 2, root + 62, 2, 13);
    place(p, r + 0, 3, root + 62 + thirds[bar % 4]!, 2, 11);
    place(p, r + 0, 4, root + 62 + 18, 2, 10);

    // Bar 7 is the run below, so only bars 4-6 get the answered phrase.
    if (bar < 7) {
      const lead = root + 93;
      place(p, r + 1, 1, lead + 18, 1, 28);
      place(p, r + 3, 1, lead + 25, 1, 24);
      place(p, r + 5, 1, lead + 30, 1, 27);
      place(p, r + 6, 1, lead + 25, 1, 23);
    }
  }

  // The last bar is an eight-step descent through the raw 31-EDO grid, so the
  // small steps the tuning exists for are heard as a scale, not a chord.
  for (let i = 0; i < 8; i++) {
    place(p, 56 + i, 1, roots[0]! + 93 + 25 - i, 1, 18 + i);
  }

  // Percussion, tuned by pitch alone so it works in any division. The last bar
  // adds a snare fill under the descending lead.
  for (let r = 0; r < 64; r += 8) place(p, r, 5, 36, 5, 42);
  for (let r = 4; r < 64; r += 8) place(p, r, 6, 48, 6, 30);
  for (let r = 0; r < 64; r += 2) place(p, r, 7, 60, 7, 18);
  for (let i = 0; i < 4; i++) place(p, 60 + i, 6, 48 + i, 6, 26 + i);
  return s;
}

/**
 * 53-EDO: 22.6 cent steps, with 5/4 on degree 17 and 3/2 on 31. Slower and
 * more harmonic than the 31 demo, with a comma-sized run ending each half to
 * make the fine grid audible.
 */
export function demo53(): Song {
  const s = blank(64);
  s.title = 'Fifty-Three Steps';
  s.bpm = 84;
  s.speed = 8;
  s.tuning = edoTuning(53);
  const p = s.patterns[0]!;

  // C2 for the whole loop, with the fifth lifting the second half of each
  // four-bar phrase.
  place(p, 0, 0, 106, 0, 36);
  place(p, 4, 0, 106, 0, 26);
  place(p, 8, 0, 106, 0, 34);
  place(p, 12, 0, 137, 0, 26); // 3/2 below the octave
  place(p, 16, 0, 106, 0, 36);
  place(p, 20, 0, 106, 0, 26);
  place(p, 24, 0, 106, 0, 34);
  place(p, 28, 0, 137, 0, 26);

  // Pad: a just minor triad, 6/5 and 3/2, held across each half.
  for (const r of [0, 16]) {
    place(p, r, 2, 159, 2, 15); // C3
    place(p, r, 3, 159 + 14, 2, 13); // 6/5
    place(p, r, 4, 159 + 31, 2, 12); // 3/2
  }

  // Lead walks near-just intervals from C4: 9/8, 5/4, 3/2, 7/4.
  const c4 = 212;
  place(p, 0, 1, c4, 1, 30);
  place(p, 3, 1, c4 + 9, 1, 26);
  place(p, 6, 1, c4 + 17, 1, 28);
  place(p, 9, 1, c4 + 31, 1, 30);
  place(p, 12, 1, c4 + 43, 1, 26);
  place(p, 15, 1, c4 + 31, 3, 28);
  place(p, 18, 1, c4 + 17, 3, 24);
  place(p, 21, 1, c4 + 14, 3, 24);
  place(p, 24, 1, c4 + 9, 3, 22);

  // The comma run: six single steps, 22.6 cents each, ending the first half.
  for (let i = 0; i < 6; i++) {
    place(p, 26 + i, 1, c4 + i, 4, 20);
  }

  // Second half: the same pedal, the pad turned into a just major triad (5/4
  // on step 17, 3/2 on 31), and the lead answered an octave up.
  for (const [row, note, vol] of [
    [32, 106, 36],
    [36, 106, 26],
    [40, 106, 34],
    [44, 137, 26],
    [48, 106, 36],
    [52, 106, 26],
    [56, 106, 34],
    [60, 137, 26],
  ] as const) {
    place(p, row, 0, note, 0, vol);
  }
  for (const r of [32, 48]) {
    place(p, r, 2, 159, 2, 15); // C3
    place(p, r, 3, 159 + 17, 2, 13); // 5/4
    place(p, r, 4, 159 + 31, 2, 12); // 3/2
  }

  const c5 = c4 + 53;
  const answer: Array<[number, number, number, number]> = [
    [32, c5, 1, 30],
    [35, c5 + 9, 1, 26],
    [38, c5 + 17, 1, 28],
    [41, c5 + 31, 1, 30],
    [44, c5 + 43, 1, 26],
    [47, c5 + 31, 3, 28],
    [50, c5 + 39, 3, 24], // 5/3
    [53, c5 + 17, 3, 24],
  ];
  for (const [row, note, inst, vol] of answer) place(p, row, 1, note, inst, vol);

  // The second half closes with another comma run, this one descending to C5.
  for (let i = 0; i < 6; i++) place(p, 58 + i, 1, c5 + 5 - i, 4, 18 + i);

  place(p, 8, 6, 48, 6, 26);
  place(p, 24, 6, 48, 6, 26);
  place(p, 40, 6, 48, 6, 26);
  place(p, 56, 6, 48, 6, 26);
  place(p, 0, 5, 36, 5, 40);
  place(p, 16, 5, 36, 5, 40);
  place(p, 32, 5, 36, 5, 40);
  place(p, 48, 5, 36, 5, 40);
  for (let r = 0; r < 64; r += 4) place(p, r, 7, 60, 7, 16);
  // A quiet eighth-note shaker fills the second half between the hats.
  for (let r = 2; r < 32; r += 4) place(p, 32 + r, 7, 60, 7, 10);
  return s;
}

/**
 * Tutorial 01: a 32-row 12-EDO loop. Pattern A is only drums and bass;
 * pattern B adds one chord cell and a lead, so the difference between the two
 * readings of the same tracks is audible rather than described.
 */
function tutorialGrid(): Song {
  const s = blank();
  s.bpm = 104;
  s.speed = 6;
  s.swing = 0.08;

  nameTrack(s, 0, 'Kick', { gain: 0.9, pan: 0.5 });
  nameTrack(s, 1, 'Snare', { gain: 0.72, pan: 0.5 });
  nameTrack(s, 2, 'Hats', { gain: 0.55, pan: 0.58, swing: 0.12 });
  nameTrack(s, 3, 'Bass', { gain: 0.82, pan: 0.46 });
  nameTrack(s, 4, 'Lead', { gain: 0.55, pan: 0.58 });
  nameTrack(s, 5, 'Pad', { gain: 0.5, pan: 0.44, voices: 4 });
  nameTrack(s, 6, 'Bell', { gain: 0.4, pan: 0.66 });
  nameTrack(s, 7, 'Your part · empty', { gain: 0.8, pan: 0.5 });

  const roots = [24, 20, 27, 22];
  const p0 = s.patterns[0]!;
  p0.name = 'A · kick, hats and bass';
  drumsAndBass(p0, roots);

  const p1 = makePattern(s.tracks.length, 32, 'B · add chords and lead');
  s.patterns.push(p1);
  s.order = [0, 0, 1, 0];
  drumsAndBass(p1, roots);

  // Pad: a held triad per bar, written as one cell instead of one track per
  // voice. The chord strip draws the shape above the row.
  const chords = [
    [48, 51, 55],
    [44, 48, 51],
    [51, 55, 58],
    [46, 50, 53],
  ];
  for (let bar = 0; bar < 4; bar++) chord(p1, bar * 8, 5, chords[bar]!, 2, 18);

  // Lead: a pentatonic answer that rises in the third bar and settles on the
  // fourth. Explicit volumes make the line read against the pad.
  const lead: Array<[number, number, number]> = [
    [0, 55, 25],
    [2, 58, 23],
    [4, 60, 27],
    [6, 58, 22],
    [8, 55, 24],
    [10, 53, 22],
    [12, 51, 25],
    [14, 53, 21],
    [16, 55, 25],
    [18, 58, 23],
    [20, 63, 28],
    [22, 60, 24],
    [24, 58, 23],
    [26, 55, 22],
    [28, 53, 24],
    [30, 51, 21],
  ];
  for (const [row, note, vol] of lead) place(p1, row, 4, note, 1, vol);

  // One quiet bell at the end of each bar marks the form without filling it in.
  for (const [bar, note] of [63, 67, 70, 67].entries()) place(p1, bar * 8 + 7, 6, note, 4, 16);
  return s;
}

/**
 * Tutorial 02: 31-EDO colour. The pad is one cell per chord, the pluck places
 * attacks inside the row with `at` and closes them early with `len`, and the
 * bell repeats with the note duplicator. Pattern B opens with a run of single
 * 31-EDO steps, which is the point of the finer grid.
 */
function tutorialColor(): Song {
  const s = blank();
  s.bpm = 88;
  s.speed = 6;
  s.swing = 0.05;
  s.tuning = edoTuning(31);

  nameTrack(s, 0, 'Bass', { gain: 0.82, pan: 0.48 });
  nameTrack(s, 1, 'Chords', { gain: 0.58, pan: 0.42, voices: 4 });
  nameTrack(s, 2, 'Pluck', { gain: 0.52, pan: 0.62 });
  nameTrack(s, 3, 'Bell', { gain: 0.4, pan: 0.68, voices: 3 });
  nameTrack(s, 4, 'Kick', { gain: 0.9, pan: 0.5 });
  nameTrack(s, 5, 'Hats', { gain: 0.5, pan: 0.56, swing: 0.16 });
  nameTrack(s, 6, 'Your part · empty', { gain: 0.8, pan: 0.5 });
  nameTrack(s, 7, 'Snare', { gain: 0.42, pan: 0.54 });

  // C2, Ab1, Eb2, Bb1 as semitones, then rounded to the 31-EDO grid exactly
  // as the tuning demo does. A chord sits one period above its bass root, so
  // the progression really is Cm–Ab–Eb–Bb, not four arbitrary low degrees.
  const roots = [24, 20, 27, 22].map((semi) => Math.round((semi * 31) / 12));
  const thirds = [8, 10, 10, 10];
  const voicings = roots.map((root, bar) => [root + 31, root + 31 + thirds[bar]!, root + 49]);
  const shape = thirds.map((third) => [0, third, 18, 25]);

  const foundation = (p: Pattern): void => {
    for (let bar = 0; bar < 4; bar++) {
      const r = bar * 8;
      const root = roots[bar]!;
      place(p, r, 4, 36, 5, 40);
      place(p, r + 4, 4, 36, 5, 26);
      place(p, r + 4, 7, 48, 6, 18);
      for (let h = 0; h < 8; h += 2) place(p, r + h, 5, 60, 7, h === 0 ? 16 : 10);
      place(p, r, 0, root, 0, 33);
      place(p, r + 4, 0, root + 18, 0, 24);
      place(p, r + 6, 0, root + 31, 0, 20);
      chord(p, r, 1, voicings[bar]!, 2, 15);
    }
  };

  const arp = (p: Pattern, firstBar = 0): void => {
    for (let bar = firstBar; bar < 4; bar++) {
      const r = bar * 8;
      const base = voicings[bar]![0]! + 31;
      for (let i = 0; i < 4; i++) {
        place(p, r + 1 + i * 2, 2, base + shape[bar]![i]!, 3, 23, {
          at: 1 + (i % 3),
          len: 2,
        });
      }
    }
  };

  const p0 = s.patterns[0]!;
  p0.name = 'A · one-cell triads';
  foundation(p0);
  arp(p0);
  for (const [row, note] of [
    [6, voicings[0]![0]! + 31],
    [22, voicings[1]![0]! + 31],
    [30, voicings[2]![0]! + 31],
  ] as const) {
    place(p0, row, 3, note, 4, 16, {
      at: 1,
      len: 3,
      dup: { count: 2, time: 3, chance: 0.7, vel: 0.55, pitch: 0 },
    });
  }

  const p1 = makePattern(s.tracks.length, 32, 'B · 31-step run');
  s.patterns.push(p1);
  s.order = [0, 1, 0, 1];
  foundation(p1);
  // Eight adjacent 31-EDO steps: 38.7 cents each, the fine grid made audible.
  const runStart = voicings[0]![0]! + 31;
  for (let i = 0; i < 8; i++) {
    place(p1, i, 2, runStart + i, 3, 20, { at: i % 2, len: 2 });
  }
  arp(p1, 1);
  place(p1, 12, 3, voicings[0]![0]! + 31, 4, 16, {
    at: 1,
    len: 3,
    dup: { count: 2, time: 3, chance: 0.7, vel: 0.55, pitch: 0 },
  });
  place(p1, 28, 3, voicings[2]![0]! + 31, 4, 16, {
    at: 1,
    len: 3,
    dup: { count: 2, time: 3, chance: 0.7, vel: 0.55, pitch: 0 },
  });
  return s;
}

/**
 * Tutorial 03: the same 12-EDO material after the mixer is opened up. The pad
 * has a filter, a fader lane and a send lane; the lead and bell have their own
 * send levels; the drums and tonal tracks sit on two VCAs. The order is long
 * enough for a tempo lane to move across it.
 */
function tutorialMotion(): Song {
  const s = blank();
  s.bpm = 90;
  s.speed = 6;
  s.swing = 0.1;
  filteredPad(s);

  nameTrack(s, 0, 'Kick', { gain: 0.9, pan: 0.5, vca: 0 });
  nameTrack(s, 1, 'Snare', { gain: 0.72, pan: 0.5, vca: 0 });
  nameTrack(s, 2, 'Hats', { gain: 0.55, pan: 0.58, swing: 0.18, vca: 0 });
  nameTrack(s, 3, 'Bass', { gain: 0.84, pan: 0.46 });
  nameTrack(s, 4, 'Pluck', { gain: 0.58, pan: 0.6, vca: 1 });
  nameTrack(s, 5, 'Pad', {
    gain: 0.62,
    pan: 0.42,
    voices: 4,
    sends: [0.55, 0, 0, 0],
    vca: 1,
  });
  nameTrack(s, 6, 'Lead', { gain: 0.52, pan: 0.6, sends: [0, 0.25, 0, 0], vca: 1 });
  nameTrack(s, 7, 'Bell', { gain: 0.4, pan: 0.7, voices: 3, sends: [0.4, 0, 0, 0], vca: 1 });

  if (s.vcas) {
    s.vcas[0]!.name = 'Drums';
    s.vcas[0]!.gain = 0.92;
    s.vcas[1]!.name = 'Tone';
    s.vcas[1]!.gain = 0.9;
  }
  if (s.returns) {
    s.returns[0]!.name = 'Room';
    s.returns[0]!.gain = 0.55;
    s.returns[0]!.pan = 0.34;
    s.returns[0]!.cutoff = 2600;
    s.returns[0]!.res = 0.24;
    s.returns[1]!.name = 'Air';
    s.returns[1]!.gain = 0.44;
    s.returns[1]!.pan = 0.68;
    s.returns[1]!.type = 'highpass';
    s.returns[1]!.cutoff = 1800;
    s.returns[1]!.res = 0.16;
  }

  const roots = [24, 20, 27, 22];
  const triads = [
    [48, 51, 55],
    [44, 48, 51],
    [51, 55, 58],
    [46, 50, 53],
  ];
  const sevenths = [
    [48, 51, 55, 58],
    [44, 48, 51, 55],
    [51, 55, 58, 62],
    [46, 50, 53, 57],
  ];

  const p0 = s.patterns[0]!;
  p0.name = 'A · filter sweep';
  drumsAndBass(p0, roots);
  for (let bar = 0; bar < 4; bar++) {
    const r = bar * 8;
    chord(p0, r, 5, triads[bar]!, 2, 17);
    for (let i = 0; i < 4; i++) place(p0, r + 1 + i * 2, 4, [60, 63, 67, 70][i]!, 3, 20, { len: 2 });
  }
  // The pad's filter is a held-note lane; the fader and the pluck's cutoff are
  // instrument lanes and affect the next attack as well as a sounding note.
  auto(p0, 2, 'fcut', [
    { row: 0, value: 0.22 },
    { row: 16, value: 0.46 },
    { row: 31, value: 0.68 },
  ]);
  auto(p0, 5, 'tvol', [
    { row: 0, value: 0.5 },
    { row: 31, value: 0.8 },
  ]);
  auto(p0, 3, 'cutoff', [
    { row: 0, value: 0.35 },
    { row: 16, value: 0.65 },
    { row: 31, value: 0.4 },
  ]);

  const p1 = makePattern(s.tracks.length, 32, 'B · sends and lead');
  s.patterns.push(p1);
  s.order = [0, 1, 0, 1];
  drumsAndBass(p1, roots);
  for (let bar = 0; bar < 4; bar++) chord(p1, bar * 8, 5, sevenths[bar]!, 2, 17);

  const lead: Array<[number, number]> = [
    [0, 60],
    [2, 63],
    [4, 67],
    [6, 65],
    [8, 67],
    [10, 70],
    [12, 72],
    [14, 70],
    [16, 67],
    [18, 65],
    [20, 63],
    [22, 60],
    [24, 63],
    [26, 67],
    [28, 70],
    [30, 67],
  ];
  for (const [row, note] of lead) place(p1, row, 6, note, 1, 24);
  for (const [row, note] of [
    [12, 84],
    [28, 87],
  ] as const) {
    place(p1, row, 7, note, 4, 16, {
      at: 1,
      len: 3,
      dup: { count: 2, time: 3, chance: 0.65, vel: 0.55, pitch: 0 },
    });
  }

  // Pattern B opens the sends and lifts the lead's tone; pattern A repeats the
  // same arrangement with the drier, darker curve.
  auto(p1, 2, 'fcut', [
    { row: 0, value: 0.3 },
    { row: 31, value: 0.8 },
  ]);
  auto(p1, 5, 'tsnd0', [
    { row: 0, value: 0.16 },
    { row: 31, value: 0.72 },
  ]);
  auto(p1, 7, 'tsnd0', [
    { row: 0, value: 0.08 },
    { row: 24, value: 0.6 },
  ]);
  auto(p1, 6, 'cutoff', [
    { row: 0, value: 0.3 },
    { row: 31, value: 0.8 },
  ]);

  // Absolute rows, so the tempo moves across all four order slots and returns
  // to 90 when the song loops.
  s.tempoLane = [
    { row: 0, bpm: 90 },
    { row: 32, bpm: 94 },
    { row: 64, bpm: 98 },
    { row: 96, bpm: 92 },
  ];
  return s;
}

export type TutorialKind = 'tutorial-grid' | 'tutorial-color' | 'tutorial-motion';

/** The view a guided step opens, in the same vocabulary the app uses. */
export type TutorialView = 'pattern' | 'arranger' | 'roll' | 'studio' | 'mixer';

/** The cell and lane a tutorial's edit step puts under the cursor. */
export interface TutorialFocus {
  pattern: number;
  row: number;
  track: number;
  /** Open this automation lane with the cell. */
  auto?: AutoTarget;
}

/** A short path through one tutorial: hear it, see it, then change it. */
export interface TutorialGuide {
  listen: string;
  view: string;
  edit: string;
  openView: TutorialView;
  editView: TutorialView;
  /** Put this cell under the cursor before opening the view. */
  openFocus?: TutorialFocus;
  focus: TutorialFocus;
}

export interface TutorialInfo {
  kind: TutorialKind;
  /** Short chip label in the Song panel. */
  label: string;
  title: string;
  /** One line for the button tooltip and the load status. */
  note: string;
  guide: TutorialGuide;
}

export const TUTORIALS: readonly TutorialInfo[] = [
  {
    kind: 'tutorial-grid',
    label: '1 · Grid',
    title: 'Tutorial 01 · The Grid',
    note: 'patterns, order, named tracks, a first chord and a lead',
    guide: {
      listen: 'A is drums and bass; B adds pad and lead.',
      view: 'Arranger: the form is A A B A.',
      edit: 'Roll: drag the Pad’s top voice up one degree.',
      openView: 'arranger',
      editView: 'roll',
      focus: { pattern: 1, row: 0, track: 5 },
    },
  },
  {
    kind: 'tutorial-color',
    label: '2 · Color',
    title: 'Tutorial 02 · 31 Steps of Color',
    note: 'near-just chords in one cell, micro-time, gates and note echoes; open Roll (⌘3) and Studio',
    guide: {
      listen: 'A is near-just Cm–Ab–Eb–Bb; B walks eight 38.7¢ steps.',
      view: 'Roll for the gates; Studio for Start and Length.',
      edit: 'Pluck cell 2: set Start to 3 in Studio.',
      openView: 'roll',
      editView: 'studio',
      openFocus: { pattern: 0, row: 1, track: 2 },
      focus: { pattern: 0, row: 1, track: 2 },
    },
  },
  {
    kind: 'tutorial-motion',
    label: '3 · Motion',
    title: 'Tutorial 03 · Motion & Space',
    note: 'filter, fader and send automation, returns, VCAs and tempo; open Automation and the Mixer',
    guide: {
      listen: 'A sweeps the pad filter; B adds the lead and send.',
      view: 'Mixer: Drums and Tone VCAs; Automation: the lanes.',
      edit: 'Pad + Auto → Filter cut: raise the row-16 point.',
      openView: 'mixer',
      editView: 'pattern',
      focus: { pattern: 0, row: 0, track: 5, auto: 'fcut' },
    },
  },
];

export function tutorialFor(kind: DemoKind): TutorialInfo | undefined {
  return TUTORIALS.find((tutorial) => tutorial.kind === kind);
}

export type DemoKind = '12' | '31' | '53' | TutorialKind;

export function demoFor(kind: DemoKind): Song {
  if (kind === '31') return demo31();
  if (kind === '53') return demo53();
  if (kind === '12') return defaultSong();
  const song = kind === 'tutorial-grid' ? tutorialGrid() : kind === 'tutorial-color' ? tutorialColor() : tutorialMotion();
  // The catalogue owns the title, so the button, the active chip, the welcome
  // action and the song itself cannot drift apart.
  const tutorial = tutorialFor(kind);
  if (tutorial) song.title = tutorial.title;
  return song;
}
