// Timing helpers shared by the sequencer, the piano roll, the MIDI writer and
// the studio panel. Keep them pure: every one of those surfaces must read a cell
// the same way, or a roll handle would move a note the engine does not hear.
import {
  MAX_VOICES,
  cellNotes,
  tempoAtRow,
  type AudioClip,
  type Cell,
  type NoteDuplicate,
  type Pattern,
  type Song,
  type Track,
} from './song';

/** The original clip channel, above the song's own tracks. */
export const CLIP_TRACK = 17;
/** Audio lanes occupy 18 and 19; `MAX_TRACK` in the host is 20. */
export const AUDIO_TRACK_BASE = 18;
export const MAX_AUDIO_TRACKS = 2;

export function clamp(v: number, lo: number, hi: number): number {
  return Math.max(lo, Math.min(hi, v));
}

export function integer(v: unknown, fallback = 0): number {
  const n = Number(v);
  return Number.isFinite(n) ? Math.round(n) : fallback;
}

/** A row's micro offset in ticks, inside the row. */
export function cellStartTicks(cell: Cell | null | undefined, speed: number): number {
  const s = Math.max(1, Math.round(speed));
  const at = Number(cell?.at);
  return Number.isFinite(at) ? clamp(at, 0, s - 1) : 0;
}

/** An explicit gate in ticks, or null when the tracker's sustain rule applies. */
export function cellLengthTicks(cell: Cell | null | undefined): number | null {
  const len = Number(cell?.len);
  return Number.isFinite(len) && len > 0 ? Math.max(1, Math.round(len)) : null;
}

/** The duplicator settings, cleaned to the ranges the engine implements. */
export function duplicateOf(cell: Cell | null | undefined): NoteDuplicate | null {
  const d = cell?.dup;
  if (!d) return null;
  const count = Math.round(clamp(Number(d.count) || 0, 0, 8));
  if (count <= 0) return null;
  return {
    count,
    time: Math.round(clamp(Number(d.time) || 0, 0, 4 * 64)),
    chance: clamp(Number(d.chance ?? 1), 0, 1),
    vel: clamp(Number(d.vel ?? 0.75), 0, 1),
    pitch: Math.round(clamp(Number(d.pitch) || 0, -128, 128)),
  };
}

/**
 * Swing delay in ticks. A tracker row is the sixteenth-note grid; every odd row
 * is late by a fraction of that row. 0.5 is a straight shuffle, 0.75 is as far
 * as this model goes, and even rows are never moved.
 */
export function swingTicks(song: Song, track: Track | undefined, row: number): number {
  if (row % 2 === 0) return 0;
  const amount = clamp(Number(track?.swing ?? song.swing ?? 0), 0, 0.75);
  if (amount <= 0) return 0;
  return amount * Math.max(1, song.speed) * 0.5;
}

/**
 * Voices a track needs to sound `targetCount` notes at `row` beside notes that
 * earlier explicit gates still hold there. The piano roll's chord adds and
 * held-bar writes use this to raise the track limit before the engine starts
 * the new notes, so the new voices do not steal the held ones. A target's own
 * gate is excluded (pass its note count); the result is clamped to MAX_VOICES.
 * A note-off or cut cell is skipped: counting an already released gate can only
 * ask for a spare voice, never for too few.
 */
export function voicesNeededAt(
  pat: Pattern,
  track: number,
  row: number,
  targetCount: number,
  song: Song,
): number {
  const speed = Math.max(1, song.speed);
  const target = pat.rows[row]?.[track];
  const start =
    row + (cellStartTicks(target, speed) + swingTicks(song, song.tracks[track], row)) / speed;
  let held = 0;
  for (let r = row - 1; r >= 0; r--) {
    const cell = pat.rows[r]?.[track];
    if (!cell || cell.note === null || cell.note < 0) continue;
    const len = cellLengthTicks(cell);
    if (len === null) continue;
    const at = r + (cellStartTicks(cell, speed) + swingTicks(song, song.tracks[track], r)) / speed;
    if (at + len / speed <= start) continue;
    held += cellNotes(cell).length;
  }
  return Math.min(MAX_VOICES, Math.max(0, Math.round(targetCount)) + held);
}

/** Seconds of one row at an absolute song row, through the tempo lane. */
export function rowSeconds(song: Song, absRow: number): number {
  return (2.5 / Math.max(20, Math.min(999, tempoAtRow(song, absRow)))) * Math.max(1, song.speed);
}

/** Seconds spanned by a run of rows, following tempo changes row by row. */
export function rowsSeconds(song: Song, startRow: number, rows: number): number {
  let seconds = 0;
  for (let i = 0; i < Math.max(0, rows); i++) seconds += rowSeconds(song, startRow + i);
  return seconds;
}

/** The audio channel a clip plays on. */
export function clipTrackOf(clip: AudioClip): number {
  // A clip from the first timeline implementation has no lane and keeps its
  // old channel; one with a lane gets a separate channel so fades crossfade.
  if (clip.track === undefined) return CLIP_TRACK;
  const lane = Math.round(Number(clip.track));
  return AUDIO_TRACK_BASE + clamp(Number.isFinite(lane) ? lane : 0, 0, MAX_AUDIO_TRACKS - 1);
}

/**
 * The clip envelope at an absolute row: a linear fade in, a linear fade out,
 * and the clip's own level. Rows outside the clip are silence.
 */
export function clipGainAt(clip: AudioClip, absRow: number): number {
  const start = Math.max(0, Math.round(clip.row));
  const length = Math.max(1, Math.round(clip.rows));
  if (absRow < start || absRow >= start + length) return 0;
  const base = clamp(Number(clip.gain ?? 0.9), 0, 1);
  const xf = clamp(Number(clip.crossfade ?? 0), 0, length);
  // A crossfade is an edge envelope; it is the fade length when the clip is
  // laid under the adjacent lane, not a second gain multiplier on top of it.
  const inRows = Math.max(clamp(Number(clip.fadeIn ?? 0), 0, length), xf);
  const outRows = Math.max(clamp(Number(clip.fadeOut ?? 0), 0, length), xf);
  let g = 1;
  if (inRows > 0 && absRow < start + inRows) g *= (absRow - start + 1) / (inRows + 1);
  if (outRows > 0 && absRow >= start + length - outRows) {
    g *= Math.max(0, start + length - absRow) / (outRows + 1);
  }
  return base * clamp(g, 0, 1);
}

/** Playback ratio for a clip's pitch and stretch, on top of the zone's ratio. */
export function clipRate(clip: AudioClip): number {
  const cents = clamp(Number(clip.pitch ?? 0), -4800, 4800);
  const stretch = clamp(Number(clip.stretch ?? 1), 0.125, 8);
  return Math.pow(2, cents / 1200) * stretch;
}

/** The clip's pitch factor alone: what PaulStretch reads its input at. The
 *  spectral stretch amount is the clip's PaulStretch settings, not clipRate. */
export function clipPitchRate(clip: AudioClip): number {
  const cents = clamp(Number(clip.pitch ?? 0), -4800, 4800);
  return Math.pow(2, cents / 1200);
}

/** A clip's sample offset in rows, used when chasing or trimming its head. */
export function clipOffsetRows(clip: AudioClip): number {
  return Math.max(0, Math.round(Number(clip.offset ?? 0)));
}

/**
 * A deterministic probability draw for a repeat. The engine, the MIDI writer
 * and the score must agree about whether an attack exists, so chance cannot be
 * `Math.random` behind one of them only.
 */
export function chanceAt(key: string, chance: number): boolean {
  if (chance >= 1) return true;
  if (chance <= 0) return false;
  let h = 0x811c9dc5;
  for (let i = 0; i < key.length; i++) {
    h ^= key.charCodeAt(i);
    h = Math.imul(h, 0x01000193);
  }
  return ((h >>> 0) % 10000) / 10000 < chance;
}

