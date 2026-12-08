// Scala .kbm keyboard mappings: which key plays which degree.
//
// A .scl file says what the scale is; a .kbm says where it sits on a
// keyboard. Without one, a scale is assumed to repeat from its root on every
// keyboard period, which is rarely the layout the scale was written for.

import { centsOf, type Tuning } from './tuning';

export interface Kbm {
  /** Where the mapping came from, for the tuning panel. */
  name: string;
  /** Keys in one repeat of the map, i.e. the scale's size. */
  size: number;
  /** Playable MIDI range. */
  first: number;
  last: number;
  /** Key that plays degree 0 of the map. */
  middle: number;
  /** Key that sounds at refHz (-1 when the file gives no reference). */
  refNote: number;
  /** Reference frequency in Hz (0 leaves the scale's root alone). */
  refHz: number;
  /** Degrees the map moves over one keyboard period. */
  octave: number;
  /** Degree for each key of the repeat; -1 marks a key that plays nothing. */
  map: number[];
}

/** Parse a Scala keyboard mapping file. */
export function parseKbm(text: string, filename = 'mapping.kbm'): Kbm {
  const body: string[] = [];
  for (const line of text.split(/\r?\n/)) {
    const clean = line.replace(/!.*$/, '').trim();
    if (clean) body.push(clean);
  }
  if (body.length < 7) throw new Error('Not a Scala keyboard mapping: too short');

  const int = (i: number, fallback: number): number => {
    const v = parseInt(body[i] ?? '', 10);
    return Number.isFinite(v) ? v : fallback;
  };

  const size = Math.max(1, int(0, 12));
  const first = int(1, 0);
  const last = int(2, 127);
  const middle = int(3, 60);
  const refNote = int(4, -1);
  const hz = parseFloat((body[5] ?? '').replace(',', '.'));
  const refHz = Number.isFinite(hz) && hz > 0 ? hz : 0;
  const octave = Math.max(1, int(6, size));

  const map: number[] = [];
  for (let i = 0; i < size; i++) {
    const line = body[7 + i];
    if (line === undefined) break;
    const v = parseInt(line, 10);
    map.push(Number.isFinite(v) ? v : -1);
  }
  // A file with no entries is the plain "each key in order" mapping.
  if (map.length === 0) for (let i = 0; i < size; i++) map.push(i);

  return {
    name: filename,
    size,
    first,
    last: last >= first ? last : 127,
    middle,
    refNote,
    refHz,
    octave,
    map,
  };
}

/** Degree a MIDI key plays, or null when that key is unmapped. */
export function noteToDegree(t: Tuning, note: number): number | null {
  const k = t.kbm;
  if (!k) return defaultDegree(t, note);
  if (note < k.first || note > k.last) return null;
  const rel = note - k.middle;
  const rep = Math.floor(rel / k.size);
  const i = rel - rep * k.size;
  const d = k.map[i];
  if (d === undefined || d < 0) return null;
  // A map is written relative to its middle key, so that key has to land where
  // an unmapped keyboard would have put it, or the whole scale changes octave.
  return defaultDegree(t, k.middle) + d + rep * k.octave;
}

/**
 * Without a map: MIDI C-1 (key 0) is the tuning root and each key sits as far
 * above it as an equal twelve-tone key would. That keeps concert pitch where it
 * belongs and keeps pitch height sane at 31 or 53 steps per octave.
 */
function defaultDegree(t: Tuning, note: number): number {
  const perOctave = t.divisions * (1200 / t.periodCents);
  return Math.max(0, Math.round(((note - 12) * perOctave) / 12));
}

/** Attach a map, moving the root so its reference key sounds at its frequency. */
export function withKbm(t: Tuning, kbm: Kbm): Tuning {
  const next: Tuning = { ...t, kbm };
  if (kbm.refHz > 0 && kbm.refNote >= 0) {
    const deg = noteToDegree(next, kbm.refNote);
    if (deg !== null) next.rootHz = kbm.refHz / Math.pow(2, centsOf(next, deg) / 1200);
  }
  return next;
}

export function kbmSummary(k: Kbm): string {
  const ref =
    k.refHz > 0 && k.refNote >= 0 ? `${k.refHz.toFixed(2)} Hz on key ${k.refNote}` : 'scale root';
  return `${k.name} · ${k.size}-key map · ${ref}`;
}
