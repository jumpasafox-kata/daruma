// Chord shapes for the pattern editor.
//
// A shape is a list of intervals written as fractions of one period, which is
// the only way a chord can mean the same thing in 12-EDO and in 31-EDO: 4/12 of
// an octave is a major third in both, and 31 equal steps put it on degree 10.
// Helio's chord tool does the same job from a scale's in-scale keys; fractions
// of the period also work for degrees a 12-tone scale would never name.

import type { Cell } from './song';
import { centsOf, type Tuning } from './tuning';

/**
 * How a shape feels, in one word and one sentence. The word is what the wheel
 * shows under the pointer; the sentence says what in the intervals makes it so,
 * so the description stays true when a tuning moves the cents around.
 */
export interface ChordMood {
  label: string;
  text: string;
}

export interface ChordShape {
  id: string;
  name: string;
  /**
   * Each voice, as a fraction of one period, measured from the root. This is how
   * a 12-tone shape means the same thing in every division; a shape whose
   * interval no fraction of a period can name uses `cents` instead.
   */
  steps?: number[];
  /**
   * Each voice in absolute cents from the root: a ratio (5/4 is 386.3¢) or an
   * interval that only exists in some tunings (a neutral third at 350¢). Cents do
   * not depend on the period, so these shapes also speak on a tritave.
   */
  cents?: number[];
  mood: ChordMood;
}

export const CHORDS: ChordShape[] = [
  {
    id: 'maj',
    name: 'maj',
    steps: [0, 4 / 12, 7 / 12],
    mood: { label: 'Open', text: 'Bright and settled: the fifth holds the third up, and nothing in it wants to move.' },
  },
  {
    id: 'min',
    name: 'min',
    steps: [0, 3 / 12, 7 / 12],
    mood: { label: 'Wistful', text: 'The same frame as major with the third lowered a step — tender rather than sad.' },
  },
  {
    id: '5',
    name: '5',
    steps: [0, 7 / 12],
    mood: { label: 'Hollow', text: 'Root and fifth with no third: open enough to lean either way, so it feels like space.' },
  },
  {
    id: 'sus2',
    name: 'sus2',
    steps: [0, 2 / 12, 7 / 12],
    mood: { label: 'Floating', text: 'A second stands where the third would be, so the chord hangs without landing.' },
  },
  {
    id: 'sus4',
    name: 'sus4',
    steps: [0, 5 / 12, 7 / 12],
    mood: { label: 'Poised', text: 'The fourth leans forward over the fifth, waiting to fall to the third.' },
  },
  {
    id: 'maj6',
    name: '6',
    steps: [0, 4 / 12, 7 / 12, 9 / 12],
    mood: { label: 'Sunny', text: 'A major triad with a sixth on top — warm, a little nostalgic, never heavy.' },
  },
  {
    id: 'min6',
    name: 'm6',
    steps: [0, 3 / 12, 7 / 12, 9 / 12],
    mood: { label: 'Smoky', text: 'The major sixth over a minor third: cool and cinematic, sad without complaining.' },
  },
  {
    id: 'maj7',
    name: 'maj7',
    steps: [0, 4 / 12, 7 / 12, 11 / 12],
    mood: { label: 'Dreamy', text: 'The seventh sits a step under the octave, close enough to ache: sweet and unresolved.' },
  },
  {
    id: 'dom7',
    name: '7',
    steps: [0, 4 / 12, 7 / 12, 10 / 12],
    mood: { label: 'Restless', text: 'The flat seventh makes a hinge of it — the chord is already on its way somewhere.' },
  },
  {
    id: 'min7',
    name: 'm7',
    steps: [0, 3 / 12, 7 / 12, 10 / 12],
    mood: { label: 'Mellow', text: 'Minor with the edge taken off: soft, inward, in no hurry to resolve.' },
  },
  {
    id: 'add9',
    name: 'add9',
    steps: [0, 4 / 12, 7 / 12, 14 / 12],
    mood: { label: 'Wide-eyed', text: 'A ninth dropped into a major triad, opening the top of it out like a held breath.' },
  },
  {
    id: 'dim',
    name: 'dim',
    steps: [0, 3 / 12, 6 / 12],
    mood: { label: 'Uneasy', text: 'Two minor thirds, a tritone between the outer voices: a knot that never sits still.' },
  },
  {
    id: 'aug',
    name: 'aug',
    steps: [0, 4 / 12, 8 / 12],
    mood: { label: 'Suspended', text: 'Two major thirds widen past the octave, so the chord tilts and the floor goes soft.' },
  },

  // Shapes written in cents rather than as fractions of a period: the intervals
  // a 12-tone grid has no name for. On a scale that offers them — 31-EDO's 350¢
  // step, or any maqam — these are the shapes that fit, where a 12-ET major or
  // minor triad is a warning.
  {
    id: 'n3',
    name: 'n3',
    cents: [0, 350, 700],
    mood: {
      label: 'Between',
      text: 'A third halfway between minor and major: the chord leans neither way, which is where Rast and Bayati live.',
    },
  },
  {
    id: 'justmaj',
    name: 'JM',
    // 1/1 5/4 3/2, the ratios a choir settles on.
    cents: [0, 386.314, 701.955],
    mood: {
      label: 'Pure',
      text: '5/4 over 3/2 with no beating in it: the chord most tunings are measured against.',
    },
  },
  {
    id: 'justmin',
    name: 'Jm',
    // 1/1 6/5 3/2.
    cents: [0, 315.641, 701.955],
    mood: {
      label: 'Velvet',
      text: '6/5 under a pure fifth: darker than a 12-EDO minor triad and smoother than any of them.',
    },
  },
  {
    id: 'harm7',
    name: 'h7',
    // 1/1 5/4 3/2 7/4 — the barbershop seventh, 31¢ under a minor seventh.
    cents: [0, 386.314, 701.955, 968.826],
    mood: {
      label: 'Bluesy',
      text: 'The seventh is 7/4, a septimal interval: flat enough to growl, and the chord blues and barbershop share.',
    },
  },
];

/** The id of the shape built from the loaded scale rather than from a list. */
export const SCALE_CHORD_ID = 'scale';

export function chordById(id: string): ChordShape | null {
  return CHORDS.find((c) => c.id === id) ?? null;
}

/**
 * How far a voice may sit from the interval its shape asks for before the shape
 * counts as unspellable in this tuning. 25¢ is a quarter of a semitone: every
 * named third, fifth and seventh a usable scale offers lands well inside it
 * (31-EDO's major third is 12.9¢ off), while a degree standing in for another
 * interval class — a neutral third at 350¢ in the major third's 400¢ slot — is
 * 50¢ out and nowhere near it.
 */
export const SPELL_TOLERANCE_CENTS = 25;

/** One voice of a shape, on the degree this tuning actually plays for it. */
export interface ChordVoice {
  /** The degree the voice lands on. */
  degree: number;
  /** Cents above the root, as the tuning plays it. */
  cents: number;
  /** Cents above the root the shape asks for. */
  want: number;
  /** `cents - want`: negative is flat of the interval the shape names. */
  delta: number;
  /** Within `SPELL_TOLERANCE_CENTS` of that interval. */
  exact: boolean;
}

/** Cents from the root for each voice of a shape, in this tuning. */
function shapeCents(shape: ChordShape, t: Tuning): number[] {
  if (shape.cents) return shape.cents;
  return (shape.steps ?? [0]).map((s) => s * t.periodCents);
}

/**
 * The degree nearest an interval, and how far off it is. Degrees are indices,
 * not cents: on a scale that spaces them unevenly the index count can point at a
 * degree a long way from the interval, so the search is in cents. On a tie the
 * higher degree wins, which is what `Math.round` did in an equal division.
 */
function nearestDegree(t: Tuning, root: number, offset: number): { degree: number; delta: number } {
  const target = centsOf(t, root) + offset;
  // A voice can sit past one period (a ninth, or an in-scale seventh over a
  // root near the top of the scale), so the search covers the periods it spans.
  const reach = Math.ceil(Math.abs(offset) / t.periodCents) + 1;
  let best = root;
  let bestDelta = Infinity;
  for (let i = 0; i <= reach * t.divisions; i++) {
    const degree = root + i;
    const delta = Math.abs(centsOf(t, degree) - target);
    if (delta <= bestDelta) {
      bestDelta = delta;
      best = degree;
    }
  }
  return { degree: best, delta: centsOf(t, best) - target };
}

/**
 * Each voice of a shape on the degrees of this tuning, with how far the tuning's
 * pitch sits from the interval the shape names. A shape whose third lands on a
 * neutral third is still written — the nearest degree is the only answer — but
 * this is what lets the wheel say so before it is written, instead of leaving a
 * voice that is quietly the wrong interval.
 */
export function chordSpelling(t: Tuning, root: number, shape: ChordShape): ChordVoice[] {
  const base = centsOf(t, root);
  const out: ChordVoice[] = [];
  for (const want of shapeCents(shape, t)) {
    const { degree, delta } = nearestDegree(t, root, want);
    // Two intervals can land on one degree on a coarse scale; keep the first, as
    // the degrees always have.
    if (out.some((v) => v.degree === degree)) continue;
    out.push({
      degree,
      cents: centsOf(t, degree) - base,
      want,
      delta,
      exact: Math.abs(delta) <= SPELL_TOLERANCE_CENTS,
    });
  }
  return out;
}

/**
 * A chord built on `root` from the scale's own steps: the note two degrees up,
 * four degrees up, and six for the seventh. This is how a maqam harmonises — the
 * chord's third is whatever the scale calls a third, 350¢ and all — so it is the
 * shape that fits a sparse scale, where a 12-ET major triad lands 50¢ away and
 * the wheel has to warn about it.
 *
 * Returns null when the scale does not stack into a chord. A chromatic scale's
 * every-other-note stack is a cluster rather than a triad — 0, 200, 400 — so the
 * shape is only offered where the skipped-step intervals land in the bands a
 * third, a fifth and a seventh occupy.
 */
export function scaleChord(t: Tuning, root: number): ChordShape | null {
  const at = (steps: number): number => centsOf(t, root + steps) - centsOf(t, root);
  const third = at(2);
  const fifth = at(4);
  const seventh = at(6);
  if (third < 250 || third > 500) return null;
  if (fifth < 600 || fifth > 800) return null;
  const cents = [0, third, fifth];
  if (seventh >= 850 && seventh <= 1250) cents.push(seventh);
  return {
    id: SCALE_CHORD_ID,
    name: 'in-scale',
    cents,
    mood: {
      label: 'Native',
      text: 'Built from this scale\u2019s own steps instead of a 12-tone grid: the third is whatever the scale calls a third, so the chord belongs to the tuning.',
    },
  };
}

/**
 * Degrees of a chord in this tuning. Every voice is measured from the root and
 * placed on its own, so intervals never accumulate rounding error.
 *
 * This is `chordSpelling` without the tuning detail: to know whether a degree
 * really is the interval the shape names, ask `chordSpelling`.
 */
export function chordDegrees(t: Tuning, root: number, shape: ChordShape): number[] {
  return chordSpelling(t, root, shape).map((v) => v.degree);
}

/**
 * The frequency ratio of each voice against the root, as this tuning plays it.
 * In 12-EDO a major third is 1.2599; on a just scale it is 1.25; in 31-EDO it is
 * 2^(387.1/1200) — which is what makes the wheel's figures tuning-specific.
 */
export function chordRatios(t: Tuning, root: number, shape: ChordShape): number[] {
  const base = centsOf(t, root);
  return chordDegrees(t, root, shape).map((d) => Math.pow(2, (centsOf(t, d) - base) / 1200));
}

/**
 * The signature of whatever a row actually holds: its lowest note is the root
 * and every other voice's ratio against it draws the figure. A row that spells
 * one of the shapes draws exactly the wheel's figure for that shape, and a row
 * that spells something else (an added seventh, two notes a hair apart) still
 * gets a figure of its own rather than no mark at all.
 */
/**
 * A plain ratio and the interval it measures, in cents. The pair is the point:
 * the gap between them says whether a tuning's third is the just one.
 */
export interface JustRatio {
  n: number;
  d: number;
  cents: number;
}

/**
 * The ratios worth naming: the 5-limit intervals every tuning is measured
 * against, the 7th-harmonic seventh, and 11/9 — the neutral third, which is what
 * a sparse scale's 350¢ third actually is closest to.
 */
const JUST_RATIOS: ReadonlyArray<readonly [number, number]> = [
  [1, 1],
  [16, 15],
  [9, 8],
  [7, 6],
  [6, 5],
  [5, 4],
  [4, 3],
  [7, 5],
  [11, 9],
  [11, 8],
  [45, 32],
  [3, 2],
  [8, 5],
  [5, 3],
  [7, 4],
  [9, 5],
  [15, 8],
];

function gcd(a: number, b: number): number {
  return b === 0 ? a : gcd(b, a % b);
}

/**
 * The just ratio nearest an interval, and what that ratio measures. A 31-EDO
 * third comes back as 5/4 at 386¢ — which is why it sounds like a major third —
 * and a 350¢ neutral third as 11/9 at 347¢, which is why it does not.
 */
export function nearestJust(cents: number): JustRatio {
  let best: JustRatio = { n: 1, d: 1, cents: 0 };
  let bestGap = Infinity;
  for (const [n, d] of JUST_RATIOS) {
    // Two octaves up, so a ninth (1400¢) can name 9/4 rather than nothing.
    for (let oct = 0; oct <= 2; oct++) {
      const g = gcd(n * 2 ** oct, d);
      // Reduced, so an octave above 9/8 reads 9/4 and not 18/8.
      const num = (n * 2 ** oct) / g;
      const den = d / g;
      const c = 1200 * Math.log2(num / den);
      const gap = Math.abs(c - cents);
      // On an even tie the simpler ratio wins: 5/4, not 10/8.
      const simpler = num + den < best.n + best.d;
      if (gap < bestGap - 0.01 || (gap <= bestGap + 0.01 && simpler)) {
        best = { n: num, d: den, cents: c };
        bestGap = gap;
      }
    }
  }
  return best;
}

/** The intervals a shape asks for, in cents, before the tuning gets a say. */
export function shapeIntervals(shape: ChordShape, t: Tuning): number[] {
  return shapeCents(shape, t);
}

/**
 * How far a row's ratios may sit from a shape and still be called that shape,
 * with a `~` in front. 60¢ is over a quarter tone: a major third that a sparse
 * scale plays at 350¢ is 50¢ off and still recognisably the chord, while the
 * next shape along is a whole step away.
 */
export const NEAR_TOLERANCE_CENTS = 60;

/** What a row spells: the shape its notes match, and how closely. */
export interface RowChord {
  id: string;
  /** The shape's own short name, as the wheel uses it. */
  name: string;
  /** The largest interval miss, in cents. */
  worst: number;
  /** Every voice inside `SPELL_TOLERANCE_CENTS` of the shape. */
  exact: boolean;
}

/** Dedupe pitch classes and wrap them into one period, ascending. */
function pitchClasses(cents: readonly number[], period: number): number[] {
  const out: number[] = [];
  for (const c of cents) {
    const v = ((c % period) + period) % period;
    // A voice a period above another is the same pitch class: keep one.
    if (out.some((o) => Math.abs(o - v) < 6 || period - Math.abs(o - v) < 6)) continue;
    out.push(v);
  }
  return out.sort((a, b) => a - b);
}

/**
 * A later shape only replaces an earlier one when it is this much closer. The
 * list runs from the plainest names to the pure-ratio ones, so a tie goes to the
 * plain name: a 31-EDO third is both `maj` (12.9¢ off) and `JM` (7.7¢ off), and
 * 12 is wide enough to keep `maj` there while a truly just third — 13.7¢ from
 * `maj`, exact as `JM` — still reads `JM`.
 */
const TIE_CENTS = 12;

/**
 * The gap between two sets of pitch classes, whatever bass each is written on.
 * An inverted triad read from its lowest note is not the shape's interval list —
 * E above C reads 0·300·800 — so each class of the row is tried as the root and
 * the closest turn wins. That is what makes an inversion or an open voicing read
 * as the chord it came from.
 */
function classDistance(row: readonly number[], shape: readonly number[], period: number): number {
  if (row.length !== shape.length) return Infinity;
  let best = Infinity;
  for (const root of row) {
    const anchored = row.map((c) => (((c - root) % period) + period) % period).sort((a, b) => a - b);
    best = Math.min(best, centsApart(anchored, shape, period, true));
  }
  return best;
}

/** The largest gap between two interval lists, or Infinity when they differ in size. */
function centsApart(a: readonly number[], b: readonly number[], period: number, circular: boolean): number {
  if (a.length !== b.length) return Infinity;
  let worst = 0;
  for (let i = 0; i < a.length; i++) {
    let d = Math.abs(a[i]! - b[i]!);
    if (circular) d = Math.min(d, period - d);
    worst = Math.max(worst, d);
  }
  return worst;
}

/**
 * Runs of neighbouring tracks holding notes on one instrument: how a chord is
 * laid out, and what a row has to be split into before any of it can be named.
 * A bass beside a pad, or a kick on the next track, is not a chord voice.
 */
export function chordRuns(
  cells: ReadonlyArray<{ note: number | null; inst?: number | null } | undefined>,
): Array<{ from: number; notes: number[] }> {
  const runs: Array<{ from: number; notes: number[] }> = [];
  let from = -1;
  let inst: number | null = null;
  let notes: number[] = [];
  const close = (): void => {
    if (from >= 0) runs.push({ from, notes });
    from = -1;
    notes = [];
  };
  for (let i = 0; i < cells.length; i++) {
    const cell = cells[i];
    const note = cell?.note ?? null;
    const here = cell?.inst ?? null;
    if (note !== null && note >= 0) {
      if (from >= 0 && here !== inst) close();
      if (from < 0) {
        from = i;
        inst = here;
      }
      notes.push(note);
    } else {
      close();
    }
  }
  close();
  return runs;
}

/**
 * What chord a row actually spells, read back from its notes alone — the wheel
 * writes degrees, so this is how a row answers "what did I put there?" after it.
 *
 * The notes as voiced are tried first, so a ninth reads as `add9` rather than as
 * the triad it contains; when no shape fits them as written, their pitch classes
 * are tried, which is what names an inversion or an open voicing as the chord it
 * came from. Within `SPELL_TOLERANCE_CENTS` the shape is named outright; within
 * `NEAR_TOLERANCE_CENTS` it is named with `exact: false`.
 */
export function rowChord(t: Tuning, degrees: readonly number[]): RowChord | null {
  const notes = [...new Set(degrees.filter((d) => d >= 0))].sort((a, b) => a - b);
  if (notes.length < 2) return null;
  const base = centsOf(t, notes[0]!);
  const intervals = notes.map((d) => centsOf(t, d) - base);
  const classes = pitchClasses(intervals, t.periodCents);
  type Hit = { shape: ChordShape; worst: number };
  const take = (best: Hit | null, shape: ChordShape, worst: number): Hit | null =>
    worst <= NEAR_TOLERANCE_CENTS && worst < (best?.worst ?? Infinity) - TIE_CENTS ? { shape, worst } : best;
  let asVoiced: Hit | null = null;
  // The bass as the root: Cm7 and E♭6 hold the same pitch classes, and this is
  // what says which of them the row is — the note at the bottom decides.
  let fromBass: Hit | null = null;
  // Any chord tone as the root, which is how an inversion gets its name back.
  let fromTone: Hit | null = null;
  for (const shape of CHORDS) {
    const want = shapeCents(shape, t);
    const wantClasses = pitchClasses(want, t.periodCents);
    asVoiced = take(asVoiced, shape, centsApart(intervals, want, t.periodCents, false));
    fromBass = take(fromBass, shape, centsApart(classes, wantClasses, t.periodCents, true));
    fromTone = take(fromTone, shape, classDistance(classes, wantClasses, t.periodCents));
  }
  const hit = asVoiced ?? fromBass ?? fromTone;
  if (!hit) return null;
  return {
    id: hit.shape.id,
    name: hit.shape.name,
    worst: hit.worst,
    exact: hit.worst <= SPELL_TOLERANCE_CENTS,
  };
}

export function rowSignature(
  t: Tuning,
  degrees: readonly number[],
  samples = 240,
): Array<[number, number]> | null {
  const notes = [...new Set(degrees.filter((d) => d >= 0))].sort((a, b) => a - b);
  if (notes.length < 2) return null;
  const base = centsOf(t, notes[0]!);
  const ratios = notes.map((d) => Math.pow(2, (centsOf(t, d) - base) / 1200));
  return figure(ratios, samples);
}

/** What Snail Keys says about a held set of keys: its drawn figure, the shape
 *  it spells when it spells one, and every interval as the tuning plays it. */
export interface HeldChordReadout {
  /** Lowest first, deduplicated degrees. */
  notes: number[];
  /** The matching Chordomat shape, or null when the keys are unclassified. */
  shape: ChordShape | null;
  /** The nearest Chordomat shape when the keys are unclassified, else null. */
  nearest: ChordShape | null;
  /** The shape's short name, or `unclassified`. */
  name: string;
  /** Every voice inside the spelling tolerance of the matched shape. */
  exact: boolean;
  /** Largest miss from the matched shape, 0 when unclassified. */
  worst: number;
  signature: Array<[number, number]>;
  /** Each held key's interval above the lowest key, with its nearest just ratio. */
  intervals: Array<{ cents: number; just: JustRatio }>;
}

export function heldChordReadout(
  t: Tuning,
  degrees: readonly number[],
  samples = 96,
): HeldChordReadout | null {
  const notes = [
    ...new Set(
      degrees.filter((d) => Number.isFinite(d) && d >= 0).map((d) => Math.round(d * 1e9) / 1e9),
    ),
  ].sort((a, b) => a - b);
  if (notes.length < 2) return null;
  const signature = rowSignature(t, notes, samples);
  if (!signature) return null;
  const hit = rowChord(t, notes);
  const shape = hit ? chordById(hit.id) : null;
  const base = centsOf(t, notes[0]!);
  const intervals = notes.map((degree) => {
    const cents = centsOf(t, degree) - base;
    return { cents, just: nearestJust(cents) };
  });
  return {
    notes,
    shape,
    nearest: shape ? null : (nearestChordShape(t, notes)?.shape ?? null),
    name: shape?.name ?? 'unclassified',
    exact: shape ? Boolean(hit?.exact) : false,
    worst: hit?.worst ?? 0,
    signature,
    intervals,
  };
}

/**
 * The Chordomat shape closest to a set of notes, whatever the distance: the
 * fallback when held keys classify as no shape. The match tries the notes as
 * voiced and their pitch classes from the bass or any tone; a shape with a
 * different voice count is measured by the mean distance from each held class
 * to its nearest class in the shape, so two held keys still lean toward one.
 */
export function nearestChordShape(
  t: Tuning,
  degrees: readonly number[],
): { shape: ChordShape; worst: number } | null {
  const notes = [...new Set(degrees.filter((d) => d >= 0))].sort((a, b) => a - b);
  if (notes.length < 2) return null;
  const period = t.periodCents;
  const base = centsOf(t, notes[0]!);
  const intervals = notes.map((d) => centsOf(t, d) - base);
  const classes = pitchClasses(intervals, period);
  const reachOne = (from: readonly number[], to: readonly number[]): number => {
    if (from.length === 0 || to.length === 0) return 0;
    let sum = 0;
    for (const c of from) {
      let best = Infinity;
      for (const o of to) {
        const d = Math.abs(c - o);
        best = Math.min(best, d, period - d);
      }
      sum += best;
    }
    return sum / from.length;
  };
  let best: { shape: ChordShape; worst: number } | null = null;
  for (const shape of CHORDS) {
    const want = shapeCents(shape, t);
    const wantClasses = pitchClasses(want, period);
    const worst = Math.min(
      centsApart(intervals, want, period, false),
      centsApart(classes, wantClasses, period, true),
      classDistance(classes, wantClasses, period),
      Math.max(reachOne(classes, wantClasses), reachOne(wantClasses, classes)),
    );
    if (!best || worst < best.worst) best = { shape, worst };
  }
  return best;
}

/**
 * How a shape is written, as opposed to what it is: which voice sits lowest,
 * whether the chord is stacked close or opened out, and where the writer may put
 * it. None of that is in a degree list — the same voices are maj in root
 * position, a first inversion with the third in the bass, or a chord spread over
 * an octave — so it travels beside the shape instead of inside it.
 */
export type ChordSpread = 'close' | 'open';

/** The gate written with a committed note or chord, in pattern rows. */
export type ChordLength = 'auto' | 'half' | '1' | '2' | '4' | '8' | '16';

export const CHORD_LENGTHS: readonly ChordLength[] = [
  'auto',
  'half',
  '1',
  '2',
  '4',
  '8',
  '16',
];

export interface ChordWrite {
  /** Which voice sits lowest: 0 is root position, 1 the first inversion. */
  inversion: number;
  spread: ChordSpread;
  /** The note length committed by Chordomat and Snail Keys. `auto` keeps the
   *  tracker rule (until the next event on the track); the rest are rows. */
  length: ChordLength;
  /** Saved-voicing compatibility fields. The chord writer now always uses the
   *  selected track and stacks every voice in one cell, so it ignores these. */
  start: number | null;
  step: 1 | 2;
}

export const DEFAULT_WRITE: ChordWrite = {
  inversion: 0,
  spread: 'close',
  length: 'auto',
  start: null,
  step: 1,
};

/** Accept an unknown stored length, falling back to Auto. */
export function normaliseChordLength(value: unknown): ChordLength {
  return CHORD_LENGTHS.includes(value as ChordLength) ? (value as ChordLength) : 'auto';
}

/**
 * The explicit gate in ticks for a chosen note length. `auto` returns
 * undefined: the tracker rule lets the note run to the next event on its track.
 */
export function noteLengthTicks(length: ChordLength | undefined, speed: number): number | undefined {
  if (!length || length === 'auto') return undefined;
  const rows = length === 'half' ? 0.5 : Number(length);
  if (!Number.isFinite(rows) || rows <= 0) return undefined;
  return Math.max(1, Math.round(rows * Math.max(1, speed)));
}

/**
 * The shape's voices in cents with the inversion and spread applied, ascending.
 *
 * An inversion lifts the voices below the new bass by a period and turns the
 * stack, so [0, 4, 7] inverts to [4, 7, 12]; an open voicing then lifts the
 * second voice a period, so a triad spans [0, 7, 16] instead of [0, 4, 7]. An
 * inversion past the last voice is the same chord a period up, so a "third
 * inversion" of a triad is root position an octave higher rather than nothing.
 */
export function voiceShape(cents: readonly number[], period: number, write: ChordWrite): number[] {
  const n = cents.length;
  if (n === 0) return [];
  const raw = Math.round(write.inversion);
  const turn = ((raw % n) + n) % n;
  const octave = Math.floor(raw / n) * period;
  const turned = cents.map((c, i) => (i < turn ? c + period : c));
  const out = turned.slice(turn).concat(turned.slice(0, turn));
  out.sort((a, b) => a - b);
  if (write.spread === 'open' && n > 1) {
    out[1] = out[1]! + period;
    out.sort((a, b) => a - b);
  }
  return out.map((c) => c + octave);
}

/** The same, for a shape built on `root` in the tuning that is loaded now. */
export function voicedCents(t: Tuning, root: number, shape: ChordShape, write: ChordWrite): number[] {
  return voiceShape(
    chordSpelling(t, root, shape).map((v) => v.want),
    t.periodCents,
    write,
  );
}

/**
 * Write a whole chord into one cell of one track: the root in `note`, the rest
 * of the voices in `chord`, capped at `voices`. The chord lives on the selected
 * track in stacked pitch columns, and every other track stays untouched. The
 * caller raises the track's voice count to fit.
 *
 * `len` is the explicit gate in ticks. Omitted means Auto: the old gate is
 * removed so the tracker rule (until the next event on the track) applies.
 */
export function writeChordCell(
  row: Array<{ note: number | null; chord?: number[]; voiceSpan?: number; len?: number; inst: number | null }>,
  track: number,
  root: number,
  shape: ChordShape,
  t: Tuning,
  inst: number,
  write: ChordWrite,
  voices: number,
  len?: number,
): number {
  const cell = row[track];
  if (!cell) return 0;
  const degrees = voiceDegrees(t, root, voicedCents(t, root, shape, write));
  const keep = Math.max(1, Math.min(voices, degrees.length));
  cell.note = degrees[0]!;
  cell.chord = keep > 1 ? degrees.slice(1, keep) : undefined;
  cell.voiceSpan = undefined;
  if (len === undefined) delete cell.len;
  else cell.len = Math.max(1, Math.round(len));
  if (cell.inst === null) cell.inst = inst;
  return keep;
}

/**
 * Write a held set of Snail Keys degrees into one cell of one track: the
 * lowest key in `note`, the rest in `chord`, capped at `voices`. The keys keep
 * their own pitch order and voicing — no inversion or spread is applied. The
 * cell keeps its instrument when it already has one, and its chord is replaced.
 * `len` sets the explicit gate in ticks; omitted removes the old gate (Auto).
 */
export function writeChordDegrees(
  row: Array<{ note: number | null; chord?: number[]; voiceSpan?: number; len?: number; inst: number | null }>,
  track: number,
  degrees: readonly number[],
  inst: number,
  voices: number,
  len?: number,
): number {
  const cell = row[track];
  if (!cell) return 0;
  const notes = [
    ...new Set(degrees.filter((d) => Number.isFinite(d) && d >= 0)),
  ].sort((a, b) => a - b);
  if (notes.length === 0) return 0;
  const keep = Math.max(1, Math.min(voices, notes.length));
  cell.note = notes[0]!;
  cell.chord = keep > 1 ? notes.slice(1, keep) : undefined;
  cell.voiceSpan = undefined;
  if (len === undefined) delete cell.len;
  else cell.len = Math.max(1, Math.round(len));
  if (cell.inst === null) cell.inst = inst;
  return keep;
}

/**
 * Everything the wheel says about a shape: its name, its intervals as the tuning
 * actually plays them, and how it feels. Pure, so the readout can be checked
 * without a canvas.
 */
export interface ChordReadout {
  name: string;
  /** Cents above the root for each voice, in order. */
  cents: number[];
  /** `+387¢ +697¢`, as the wheel prints it; an off voice carries its miss. */
  intervals: string;
  /** The voices on this tuning's degrees, with what each one misses by. */
  voices: ChordVoice[];
  /** True when every voice is within `SPELL_TOLERANCE_CENTS` of its interval. */
  exact: boolean;
  /** Cents of the worst miss, 0 when the shape is exact. */
  worst: number;
  mood: ChordMood;
}

export function chordReadout(t: Tuning, shape: ChordShape, root = 0): ChordReadout {
  const voices = chordSpelling(t, root, shape);
  const worst = voices.reduce((m, v) => Math.max(m, Math.abs(v.delta)), 0);
  return {
    name: shape.name,
    cents: voices.map((v) => v.cents),
    intervals: voices
      .slice(1)
      .map((v) => {
        const got = `+${Math.round(v.cents)}\u00a2`;
        if (v.exact) return got;
        const miss = Math.round(Math.abs(v.delta));
        return `${got} (${v.delta < 0 ? '\u2212' : '+'}${miss}\u00a2)`;
      })
      .join(' '),
    voices,
    exact: voices.every((v) => v.exact),
    worst,
    mood: shape.mood,
  };
}

/**
 * The chord's Lissajous signature: the root's phase against the mean of all its
 * voices, over two cycles of the root, normalised so every figure fills the box
 * it is drawn in. Two shapes with the same intervals draw the same figure; two
 * shapes that differ by a third or a fifth draw visibly different ones.
 */
export function chordSignature(
  t: Tuning,
  root: number,
  shape: ChordShape,
  samples = 240,
): Array<[number, number]> {
  return figure(chordRatios(t, root, shape), samples);
}

/** One figure, scaled so every set of ratios fills the box it is drawn in. */
function figure(ratios: readonly number[], samples: number): Array<[number, number]> {
  const n = Math.max(1, ratios.length);
  const raw = Array.from({ length: samples + 1 }, (_, i) => {
    const u = (i / samples) * 2;
    let y = 0;
    for (const r of ratios) y += Math.sin(2 * Math.PI * r * u);
    return [Math.sin(2 * Math.PI * u), y / n] as [number, number];
  });
  let peak = 0;
  for (const [, y] of raw) peak = Math.max(peak, Math.abs(y));
  const scale = peak > 0 ? 1 / peak : 1;
  return raw.map(([x, y]) => [x, y * scale] as [number, number]);
}

/**
 * A row whose notes no longer sit at the intervals they had. Degrees are
 * indices, so a tuning change moves every pitch underneath a written chord
 * without touching a cell: 0·4·7 is a major triad in 12-EDO and root, fourth,
 * fifth on a seven-note scale. This is that change, found after the fact.
 *
 * A chord is read as a run of neighbouring tracks holding notes, as older songs
 * laid them out; a single note has no intervals to keep and is skipped, and so
 * is any voice more than `SPELL_TOLERANCE_CENTS` from what it was.
 */
export interface RowDrift {
  row: number;
  /** First track of the run: the chord's root. */
  from: number;
  /** The degree that run is built on, unchanged by the tuning. */
  root: number;
  /** Each voice's interval above the root in the tuning that was loaded. */
  intervals: number[];
  /** The largest interval change any voice made, in cents. */
  worst: number;
}

export function rowDrifts(
  rows: ReadonlyArray<ReadonlyArray<Cell | undefined>>,
  before: Tuning,
  after: Tuning,
): RowDrift[] {
  const out: RowDrift[] = [];
  for (let row = 0; row < rows.length; row++) {
    const line = rows[row];
    if (!line) continue;
    let start = -1;
    // A chord is written on one instrument, and a bass next to a pad on the
    // neighbouring track is not its second voice: break the run when the
    // instrument changes.
    let runInst: number | null = null;
    const close = (end: number): void => {
      const from = start;
      start = -1;
      runInst = null;
      if (from < 0 || end - from < 1) return;
      const root = line[from]?.note;
      if (root === null || root === undefined || root < 0) return;
      const oldBase = centsOf(before, root);
      const newBase = centsOf(after, root);
      const intervals: number[] = [];
      let worst = 0;
      for (let tr = from; tr <= end; tr++) {
        const degree = line[tr]?.note;
        if (degree === null || degree === undefined || degree < 0) continue;
        const was = centsOf(before, degree) - oldBase;
        intervals.push(was);
        worst = Math.max(worst, Math.abs(centsOf(after, degree) - newBase - was));
      }
      if (intervals.length >= 2 && worst > SPELL_TOLERANCE_CENTS) {
        out.push({ row, from, root, intervals, worst });
      }
    };
    for (let tr = 0; tr < line.length; tr++) {
      const cell = line[tr];
      const note = cell?.note ?? null;
      const inst = cell?.inst ?? null;
      if (note !== null && note >= 0) {
        if (start >= 0 && inst !== runInst) {
          close(tr - 1);
        }
        if (start < 0) {
          start = tr;
          runInst = inst;
        }
      } else {
        close(tr - 1);
      }
    }
    close(line.length - 1);
  }
  return out;
}

/**
 * The degrees that put these intervals back on a tuning's nearest steps, one
 * degree per voice so a re-voiced chord keeps the number of notes it had. The
 * root's own interval is 0 and lands back on the root.
 */
export function voiceDegrees(t: Tuning, root: number, intervals: readonly number[]): number[] {
  return intervals.map((cents) => nearestDegree(t, root, cents).degree);
}
