// Automation curves: one value per row, per instrument and target.
//
// The curve lives on the pattern, so it saves with the project and undoes with
// the snapshot like any other edit. The sequencer samples it once per row and
// the pattern view draws the same numbers in its lane, so what the lane shows is
// what the engines play — including in the native bounce, which runs the same
// sequencer.

import type { Pattern } from './song';

export type AutoTarget =
  | 'gain'
  | 'cutoff'
  | 'fcut'
  | 'fres'
  | 'tvol'
  | 'tsnd0'
  | 'tsnd1'
  | 'tsnd2'
  | 'tsnd3'
  | 'sstart'
  | 'send'
  | 'sloop0'
  | 'sloop1';

/**
 * Every lane, in the order the picker lists them. Instrument lanes act on the
 * selected instrument; track lanes act on the track under the cursor, so a fader
 * or a send is drawn per track, at the value the mixer strip would set.
 */
export const AUTO_TARGETS: Array<{
  id: AutoTarget;
  label: string;
  group: 'instrument' | 'track';
}> = [
  { id: 'gain', label: 'Volume', group: 'instrument' },
  { id: 'cutoff', label: 'Cutoff', group: 'instrument' },
  // The Philtermangler's pad: its two axes are lanes of their own, so a sweep
  // can move across the pad rather than only along one axis.
  { id: 'fcut', label: 'Filter cut', group: 'instrument' },
  { id: 'fres', label: 'Filter res', group: 'instrument' },
  // A sample's window, all four edges: what a sample instrument reads, moved on
  // every row the curve moves. The lanes are fractions of the buffer, so one
  // curve steers every zone the instrument holds.
  { id: 'sstart', label: 'Sample start', group: 'instrument' },
  { id: 'send', label: 'Sample end', group: 'instrument' },
  { id: 'sloop0', label: 'Loop in', group: 'instrument' },
  { id: 'sloop1', label: 'Loop out', group: 'instrument' },
  { id: 'tvol', label: 'Fader', group: 'track' },
  { id: 'tsnd0', label: 'Send A', group: 'track' },
  { id: 'tsnd1', label: 'Send B', group: 'track' },
  { id: 'tsnd2', label: 'Send C', group: 'track' },
  { id: 'tsnd3', label: 'Send D', group: 'track' },
];

const TARGETS: AutoTarget[] = AUTO_TARGETS.map((t) => t.id);

/**
 * True for the mixer lanes, whose curve belongs to a track rather than to an
 * instrument. The lane strip asks this to know which number to file an edit
 * under: the cursor's track, or the current instrument.
 */
export function isTrackTarget(target: AutoTarget): boolean {
  return target === 'tvol' || target.startsWith('tsnd');
}

/**
 * Which edge of a sample window a lane drives, or null for every other lane. The
 * lane's 0..1 is the position in the buffer, the same number the engine and the
 * sample LFO speak.
 */
export function windowFieldOf(
  target: AutoTarget,
): 'start' | 'end' | 'loopStart' | 'loopEnd' | null {
  switch (target) {
    case 'sstart':
      return 'start';
    case 'send':
      return 'end';
    case 'sloop0':
      return 'loopStart';
    case 'sloop1':
      return 'loopEnd';
    default:
      return null;
  }
}

/** Which return a send lane drives, or null for every other lane. */
export function sendIndexOf(target: AutoTarget): number | null {
  if (!target.startsWith('tsnd')) return null;
  const index = Number(target.slice(4));
  return Number.isInteger(index) && index >= 0 ? index : null;
}

export interface AutoPoint {
  row: number;
  /** 0..1: unity gain, or the top of the cutoff range. */
  value: number;
}

export interface AutoCurve {
  /** The lane's owner: an instrument index, or the track for a mixer lane. */
  inst: number;
  target: AutoTarget;
  points: AutoPoint[];
}

export const CUTOFF_MIN = 30;
export const CUTOFF_MAX = 20000;

/**
 * 0..1 to Hz, logarithmically: a straight line in the lane then sweeps by ear
 * rather than spending most of its travel in the top octave.
 */
export function cutoffOf(value: number): number {
  const v = Math.max(0, Math.min(1, value));
  return CUTOFF_MIN * Math.pow(CUTOFF_MAX / CUTOFF_MIN, v);
}

/** Hz to 0..1, the inverse, for drawing a cutoff that was set by hand. */
export function cutoffValue(hz: number): number {
  const h = Math.max(CUTOFF_MIN, Math.min(CUTOFF_MAX, hz));
  return Math.log(h / CUTOFF_MIN) / Math.log(CUTOFF_MAX / CUTOFF_MIN);
}

/** The top of the resonance axis, matching what the filter will take. */
export const RES_MAX = 0.97;

/** 0..1 to the filter's resonance: a straight fraction of its range. */
export function resOf(value: number): number {
  return Math.max(0, Math.min(1, value)) * RES_MAX;
}

/** Resonance to 0..1, the inverse, for drawing a pad that was set by hand. */
export function resValue(res: number): number {
  return Math.max(0, Math.min(RES_MAX, res)) / RES_MAX;
}

/**
 * The two pad axes as the pad stores them: x across cutoff, log as above, y up
 * to resonance. The lanes hold these same 0..1 numbers, so a curve drawn in a
 * lane is the same travel the handle makes.
 */
export function padToFilter(x: number, y: number): { cutoff: number; res: number } {
  return { cutoff: cutoffOf(x), res: resOf(y) };
}

/** Where a filter sits on the pad. */
export function filterToPad(cutoff: number, res: number): { x: number; y: number } {
  return { x: cutoffValue(cutoff), y: resValue(res) };
}

/** The curve for one lane, or null when nothing has been drawn on it. */
export function curveOf(
  pattern: Pattern | undefined,
  inst: number,
  target: AutoTarget,
): AutoCurve | null {
  return pattern?.automation?.find((c) => c.inst === inst && c.target === target) ?? null;
}

/** The curve for a lane, created on demand so an edit has somewhere to land. */
export function curveFor(pattern: Pattern, inst: number, target: AutoTarget): AutoCurve {
  pattern.automation ??= [];
  let curve = pattern.automation.find((c) => c.inst === inst && c.target === target);
  if (!curve) {
    curve = { inst, target, points: [] };
    pattern.automation.push(curve);
  }
  return curve;
}

/** Drop lanes with no points left, so deleting the last point removes the lane. */
export function pruneAutomation(pattern: Pattern): void {
  const kept = (pattern.automation ?? []).filter((c) => c.points.length > 0);
  if (kept.length === 0) delete pattern.automation;
  else pattern.automation = kept;
}

/**
 * The value the curve holds at `row`: straight between points, and the nearest
 * point's value outside them. Null when the lane is empty, so a lane that was
 * never drawn changes nothing at all.
 */
export function valueAt(curve: AutoCurve, row: number): number | null {
  const points = curve.points;
  if (points.length === 0) return null;
  const first = points[0]!;
  if (row <= first.row) return first.value;
  const last = points[points.length - 1]!;
  if (row >= last.row) return last.value;
  for (let i = 1; i < points.length; i++) {
    const b = points[i]!;
    if (row > b.row) continue;
    const a = points[i - 1]!;
    const span = b.row - a.row;
    return span <= 0 ? b.value : a.value + ((b.value - a.value) * (row - a.row)) / span;
  }
  return last.value;
}

/** What a loaded project's curves look like once they are trustworthy. */
export function normaliseCurves(raw: unknown, lines: number): AutoCurve[] | undefined {
  if (!Array.isArray(raw)) return undefined;
  const out: AutoCurve[] = [];
  for (const entry of raw) {
    const c = entry as Partial<AutoCurve> | null;
    if (!c || !TARGETS.includes(c.target as AutoTarget)) continue;
    const inst = Number(c.inst);
    if (!Number.isInteger(inst) || inst < 0) continue;
    const byRow = new Map<number, number>();
    for (const p of Array.isArray(c.points) ? c.points : []) {
      const row = Math.round(Number((p as AutoPoint).row));
      const value = Number((p as AutoPoint).value);
      if (!Number.isFinite(row) || !Number.isFinite(value)) continue;
      byRow.set(Math.max(0, Math.min(lines - 1, row)), Math.max(0, Math.min(1, value)));
    }
    const points = [...byRow]
      .map(([row, value]) => ({ row, value }))
      .sort((a, b) => a.row - b.row);
    if (points.length > 0) out.push({ inst, target: c.target as AutoTarget, points });
  }
  return out.length > 0 ? out : undefined;
}
