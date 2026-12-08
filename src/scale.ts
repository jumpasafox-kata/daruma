// Scale explorer: what a tuning actually offers, one row per degree of the
// period. A row in the pattern holds a degree, so this table is the list of
// pitches that row can hold — the thing that decides whether the chord you want
// exists in the tuning at all. A 350¢ third on a seven-note scale is not a major
// third, and here it says so before any chord is written.

import { nearestJust, type JustRatio } from './chords';
import {
  MAQAM_DEGREES,
  MAQAMAT,
  NOTE_NAMES,
  centsOf,
  hzOf,
  noteLabel,
  octaveToDegree,
  type MaqamDegree,
  type Notation,
  type Tuning,
} from './tuning';

/** How close a degree has to be to a 12-TET pitch to be called that note. */
export const TET12_TOLERANCE_CENTS = 5;

/** The tolerance the notation columns use, so a name here matches the column. */
export const MAQAM_TOLERANCE_CENTS = 20;

/** One degree of the tuning, with every name that can be given to its pitch. */
export interface ScaleRow {
  /** Step within the period, 0 .. divisions-1. */
  step: number;
  /** The degree this row sounds, in the period being explored. */
  degree: number;
  /** The tuning's own label for that degree, in the requested notation. */
  label: string;
  /** Cents above the start of the period. */
  cents: number;
  hz: number;
  /** Nearest small whole-number ratio, and how far the tuning puts it off. */
  ratio: JustRatio;
  ratioGap: number;
  /** Nearest 12-TET pitch — there is always one — and the signed gap to it. */
  tet: { name: string; cents: number; gap: number };
  /** Nearest maqam degree, when the tuning names one at this pitch. */
  maqam: { degree: MaqamDegree; gap: number } | null;
}

function mod(x: number, m: number): number {
  return ((x % m) + m) % m;
}

/** Signed distance, taken the short way round one period of 12-TET. */
function shortest(d: number): number {
  return mod(d + 600, 1200) - 600;
}

/** Whether this tuning is one of the maqam presets, which name by position. */
export function isMaqamPreset(t: Tuning): boolean {
  return MAQAMAT.some((m) => t.name === `Maqam ${m.name}`);
}

/**
 * The maqam degree a pitch sits on, or null when it sits between two. The
 * tolerance is the notation's, so the explorer and the pattern column agree
 * about which pitches are named.
 */
function nearestMaqam(cents: number): { degree: MaqamDegree; gap: number } | null {
  let best: MaqamDegree | null = null;
  let bestGap = Infinity;
  for (const d of MAQAM_DEGREES) {
    const gap = shortest(cents - d.cents);
    if (Math.abs(gap) < Math.abs(bestGap)) {
      bestGap = gap;
      best = d;
    }
  }
  return best && Math.abs(bestGap) <= MAQAM_TOLERANCE_CENTS ? { degree: best, gap: bestGap } : null;
}

/**
 * Every degree of the tuning's period as a row of the explorer. A tuning may
 * have more notes than that (a long Scala file), so the table stops at 64 — the
 * same ceiling the I Ching column has, and more rows than a screen shows anyway.
 * The 12-TET comparison is by pitch class, so it holds for a tuning whose period
 * is not an octave (Bohlen–Pierce) as well as for one that is.
 */
export function scaleRows(t: Tuning, opts: { notation?: Notation; octave?: number } = {}): ScaleRow[] {
  const notation = opts.notation ?? 'names';
  const octave = opts.octave ?? 4;
  const count = Math.max(1, Math.min(t.divisions, 64));
  // A seven-note maqam scale names its degrees by position, the way the maqam
  // column does; every other tuning is matched by pitch, which is the honest
  // answer when a scale was never one of the maqams.
  const byPosition = isMaqamPreset(t) && t.divisions === MAQAM_DEGREES.length;
  const out: ScaleRow[] = [];
  for (let step = 0; step < count; step++) {
    const degree = octaveToDegree(t, octave) + step;
    const cents = centsOf(t, step);
    const ratio = nearestJust(cents);
    const pc = mod(cents, 1200);
    const tetIndex = Math.round(pc / 100) % 12;
    const tetCents = tetIndex * 100;
    const placed = byPosition ? MAQAM_DEGREES[step]! : null;
    out.push({
      step,
      degree,
      label: noteLabel(t, degree, notation),
      cents,
      hz: hzOf(t, degree),
      ratio,
      ratioGap: cents - ratio.cents,
      tet: { name: NOTE_NAMES[tetIndex] ?? 'C', cents: tetCents, gap: shortest(pc - tetCents) },
      maqam: placed
        ? { degree: placed, gap: shortest(cents - placed.cents) }
        : nearestMaqam(cents),
    });
  }
  return out;
}

/**
 * The 12-TET pitch classes this tuning has no degree for, within tolerance: the
 * notes a piece written here simply cannot play. Empty for 12-EDO and for any
 * tuning fine enough to have all twelve.
 */
export function missingTetNotes(rows: readonly ScaleRow[]): string[] {
  const missing: string[] = [];
  for (let i = 0; i < 12; i++) {
    const name = NOTE_NAMES[i]!;
    const found = rows.some(
      (r) => r.tet.cents === i * 100 && Math.abs(r.tet.gap) <= TET12_TOLERANCE_CENTS,
    );
    if (!found) missing.push(name);
  }
  return missing;
}
