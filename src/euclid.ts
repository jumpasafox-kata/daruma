/**
 * Euclidean rhythms and polyrhythms, as plain numbers. A tracker only needs to
 * know which rows carry an onset, so nothing here knows about cells or songs.
 *
 * Bjorklund's algorithm spreads `pulses` onsets over `steps` as evenly as it
 * can, which is how the aksak rhythms of Balkan, Turkish and Indian music fall
 * out of a pair of numbers: E(3,8) is x..x..x. and E(5,8) is x.x.x.xx. Two lines
 * with different `steps` over the same rows make a polyrhythm, and the same
 * `steps` with different `pulses` a polymetric one.
 */

/** One line of a Euclidean or polyrhythmic fill. */
import type { Cell } from './song';

export interface EuclidLine {
  pulses: number;
  steps: number;
  rotation: number;
}

/**
 * The velocity a line writes: 0.8 of full scale, which is the level the engine
 * plays a cell at when the cell carries no volume of its own. Written down
 * explicitly so a generated line is as loud as it was before lines had a
 * velocity field.
 */
export const EUCLID_DEFAULT_VOL = 51;

/**
 * A line as the generator panel shows it: the figure, the track it writes into,
 * the pitch its onsets take and how loud they are. The panel remembers these
 * between launches.
 */
export interface EuclidUILine {
  track: number;
  pulses: number;
  steps: number;
  rotate: number;
  note: string;
  /** Velocity written into every onset, 1–64 (the pattern shows it in hex). */
  vol: number;
}

/** One remembered line, or null when the stored shape is not usable at all. */
function readLine(value: unknown): EuclidUILine | null {
  if (!value || typeof value !== 'object') return null;
  const o = value as Record<string, unknown>;
  const numbers = [o.track, o.pulses, o.steps, o.rotate].map(Number);
  if (!numbers.every((n) => Number.isFinite(n))) return null;
  const [track, pulses, steps, rotate] = numbers as [number, number, number, number];
  if (steps < 1) return null;
  const vol = Number(o.vol);
  return {
    track: Math.max(0, Math.round(track)),
    pulses: Math.max(0, Math.round(pulses)),
    steps: Math.min(4096, Math.round(steps)),
    rotate: Math.round(rotate),
    note: typeof o.note === 'string' ? o.note : '0',
    // Lines stored before the velocity field existed come back at the default
    // level rather than at silence.
    vol: Number.isFinite(vol) ? Math.max(1, Math.min(64, Math.round(vol))) : EUCLID_DEFAULT_VOL,
  };
}

/**
 * Lines read back from storage. `null` means nothing was remembered — a first
 * run, or unreadable storage — so the caller can seed its starting pair; an
 * empty array is a panel the user emptied, which stays empty.
 */
export function parseEuclidLines(raw: string | null): EuclidUILine[] | null {
  if (raw === null) return null;
  let parsed: unknown;
  try {
    parsed = JSON.parse(raw);
  } catch {
    return null;
  }
  if (!Array.isArray(parsed)) return null;
  const lines: EuclidUILine[] = [];
  for (const item of parsed) {
    const line = readLine(item);
    if (line) lines.push(line);
  }
  return lines;
}

/** The lines as they are stored: just what the panel needs to rebuild itself. */
export function serializeEuclidLines(lines: readonly EuclidUILine[]): string {
  return JSON.stringify(
    lines.map((l) => ({
      track: l.track,
      pulses: l.pulses,
      steps: l.steps,
      rotate: l.rotate,
      note: l.note,
      vol: l.vol,
    })),
  );
}

function clampInt(value: number, lo: number, hi: number): number {
  if (!Number.isFinite(value)) return lo;
  return Math.max(lo, Math.min(hi, Math.round(value)));
}

/**
 * Bjorklund's distribution: one flag per step, true where an onset sits.
 * `rotation` moves the whole figure later by that many steps, wrapping.
 */
export function euclidMask(pulses: number, steps: number, rotation = 0): boolean[] {
  const n = clampInt(steps, 1, 4096);
  const k = clampInt(pulses, 0, n);
  if (k === 0) return new Array<boolean>(n).fill(false);
  if (k === n) return new Array<boolean>(n).fill(true);

  // Split the beats into groups of pulses, then split the remainders again,
  // until only the two groups that cannot be split further are left.
  let divisor = n - k;
  const counts: number[] = [];
  const remainders: number[] = [k];
  let level = 0;
  for (;;) {
    counts.push(Math.floor(divisor / remainders[level]!));
    remainders.push(divisor % remainders[level]!);
    divisor = remainders[level]!;
    level++;
    if (remainders[level]! <= 1) break;
  }
  counts.push(divisor);

  const built: boolean[] = [];
  const build = (lvl: number): void => {
    if (lvl === -1) built.push(false);
    else if (lvl === -2) built.push(true);
    else {
      for (let i = 0; i < counts[lvl]!; i++) build(lvl - 1);
      if (remainders[lvl] !== 0) build(lvl - 2);
    }
  };
  build(level);

  // The groups come out starting with a rest; the rhythm reads from its first
  // onset, so rotate to that one and then apply the caller's rotation.
  const first = built.indexOf(true);
  let out = first > 0 ? built.slice(first).concat(built.slice(0, first)) : built.slice();
  while (out.length < n) out.push(false);
  out = out.slice(0, n);
  const r = ((clampInt(rotation, -4096, 4096) % n) + n) % n;
  if (r === 0) return out;
  return out.map((_, i) => out[(i - r + n) % n]!);
}

/** Onset indices of the same rhythm, ascending. */
export function euclidOnsets(pulses: number, steps: number, rotation = 0): number[] {
  const mask = euclidMask(pulses, steps, rotation);
  const out: number[] = [];
  mask.forEach((on, i) => {
    if (on) out.push(i);
  });
  return out;
}

/**
 * The pattern rows a rhythm lands on: `steps` is the length of the figure in
 * rows, and it repeats from the top of the pattern, so E(3,8) over 16 rows is
 * two bars of x..x..x. Lines with different `steps` over the same rows are the
 * polyrhythm. A figure longer than the pattern simply stops at its end.
 */
export function euclidRows(pulses: number, steps: number, rotation: number, rows: number): number[] {
  const length = clampInt(rows, 1, 4096);
  const n = clampInt(steps, 1, 4096);
  const mask = euclidMask(pulses, n, rotation);
  const out: number[] = [];
  for (let row = 0; row < length; row++) {
    if (mask[row % n]) out.push(row);
  }
  return out;
}

/** Every line drawn over the same rows, for a preview of the whole fill. */
export function polyrhythmMasks(layers: readonly EuclidLine[], rows: number): boolean[][] {
  const length = clampInt(rows, 1, 4096);
  return layers.map((layer) => {
    const mask = new Array<boolean>(length).fill(false);
    for (const row of euclidRows(layer.pulses, layer.steps, layer.rotation, length)) mask[row] = true;
    return mask;
  });
}

/** One line as it is written into a pattern: where, what pitch, which instrument. */
export interface EuclidFill extends EuclidLine {
  track: number;
  /** Degree in the song's tuning. */
  note: number;
  inst: number;
  /** Velocity 0–64 for every onset; left out, the cell keeps the level it had. */
  vol?: number;
}

/**
 * Write lines into a pattern's rows and return how many notes were placed. Each
 * line replaces the notes on its own track — onsets get the pitch, every other
 * row is cleared — so running a generator twice never leaves the first one
 * behind. A second line on the same track is ignored, and other tracks are
 * never touched.
 */
export function fillEuclidRows(rows: Cell[][], fills: readonly EuclidFill[]): number {
  const height = rows.length;
  const used = new Set<number>();
  let written = 0;
  for (const fill of fills) {
    if (used.has(fill.track)) continue;
    used.add(fill.track);
    const onsets = new Set(euclidRows(fill.pulses, fill.steps, fill.rotation, height));
    for (let r = 0; r < height; r++) {
      const cell = rows[r]?.[fill.track];
      if (!cell) continue;
      if (onsets.has(r)) {
        cell.note = fill.note;
        cell.inst = fill.inst;
        if (fill.vol !== undefined) cell.vol = Math.max(0, Math.min(64, Math.round(fill.vol)));
        written++;
      } else if (cell.note !== null) {
        cell.note = null;
      }
    }
  }
  return written;
}

/** A rhythm written out for a preview line, one character per row. */
export function rhythmText(mask: readonly boolean[], on = '\u25cf', off = '\u00b7'): string {
  return mask.map((hit) => (hit ? on : off)).join('');
}
