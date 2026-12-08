// The block transformations behind the editor's Ops menu. They work on a
// rectangle of cells; the caller owns the selection, the undo step and the
// redraw. Keeping them pure-ish (they mutate only the cells they are given)
// means the same rules can be exercised without a canvas.
import { cellNotes, type Cell } from './song';

/** A rectangle of cells: rows of tracks, in pattern order. */
export type Block = Cell[][];

/** One voice in one cell, as the piano roll's selection names it. */
export interface NoteRef {
  row: number;
  track: number;
  degree: number;
}

/** The velocity column's full scale, as the pattern stores it. */
const FULL_VOL = 0x40;

/**
 * Reverse the selected rows. Every cell field (note, chord, instrument,
 * volume, FX) moves with its row. Automation curves are a separate lane and
 * are deliberately left where they are.
 */
export function reverseBlock(block: Block): void {
  block.reverse();
}

/**
 * Reflect every note in the block around one pitch axis taken from the whole
 * selection. A chord spread over several tracks therefore inverts as one
 * voicing instead of each voice reflecting around a different centre. A block
 * with only one pitch has no axis and is left alone. The primary note stays
 * the primary note; its chord keeps its voice order.
 */
export function invertBlock(block: Block, maxDegree: number): number {
  let lo = Infinity;
  let hi = -Infinity;
  for (const row of block) {
    for (const cell of row) {
      for (const n of cellNotes(cell)) {
        if (!Number.isFinite(n) || n < 0) continue;
        lo = Math.min(lo, n);
        hi = Math.max(hi, n);
      }
    }
  }
  if (!(hi > lo)) return 0;

  // Reflecting around the midpoint is the only inversion that keeps every
  // note inside the range it found; the axis is the sum of the extremes.
  const axis = lo + hi;
  let changed = 0;
  for (const row of block) {
    for (const cell of row) {
      if (cell.note !== null && cell.note >= 0) {
        cell.note = reflect(cell.note, axis, maxDegree);
        changed++;
      }
      if (cell.chord) {
        cell.chord = cell.chord.map((n) => (n >= 0 ? reflect(n, axis, maxDegree) : n));
        changed += cell.chord.length;
      }
    }
  }
  return changed;
}

function reflect(degree: number, axis: number, maxDegree: number): number {
  return Math.max(0, Math.min(maxDegree, axis - degree));
}

/**
 * Transpose the selected voices of one cell, preserving which voice is primary.
 * The selection holds original degrees; every mapping is computed from those
 * before anything is written, so selecting a primary and a chord voice is
 * independent of the order the piano roll reports them in. A voice that lands
 * on a pitch already kept is dropped, and the first voice wins that collision.
 */
export function transposeVoices(
  cell: Cell,
  degrees: ReadonlySet<number>,
  delta: number,
  maxDegree: number,
): number {
  const voices = cellNotes(cell);
  if (delta === 0 || voices.length === 0) return 0;
  let changed = 0;
  const next: number[] = [];
  for (const voice of voices) {
    const selected = degrees.has(voice);
    const pitch = selected ? Math.max(0, Math.min(maxDegree, voice + delta)) : voice;
    if (selected && pitch !== voice) changed++;
    if (!next.includes(pitch)) next.push(pitch);
  }
  if (!changed) return 0;
  cell.note = next[0]!;
  cell.chord = next.length > 1 ? next.slice(1) : undefined;
  return changed;
}

/**
 * Transpose a batch of selected voices across pattern rows. This is the seam
 * between the piano roll's note references and the cell rule above: references
 * are grouped by cell first, so a primary and a chord voice in the same cell
 * are mapped together, and a stale reference is ignored without disturbing the
 * other cells.
 */
export function transposeNotesInRows(
  rows: Block,
  notes: readonly NoteRef[],
  delta: number,
  maxDegree: number,
): number {
  if (delta === 0) return 0;
  const byCell = new Map<Cell, Set<number>>();
  for (const n of notes) {
    const cell = rows[n.row]?.[n.track];
    if (!cell) continue;
    let degrees = byCell.get(cell);
    if (!degrees) {
      degrees = new Set<number>();
      byCell.set(cell, degrees);
    }
    degrees.add(n.degree);
  }
  let changed = 0;
  for (const [cell, degrees] of byCell) changed += transposeVoices(cell, degrees, delta, maxDegree);
  return changed;
}

/**
 * Fill the empty note slots between a track's first and last note in the block
 * with a straight line of degrees. Existing notes are landmarks and are never
 * replaced; gates and cells with a chord are skipped for the same reason.
 */
export function glissandoBlock(block: Block): number {
  let written = 0;
  const tracks = block.reduce((most, row) => Math.max(most, row.length), 0);
  for (let t = 0; t < tracks; t++) {
    const rows: number[] = [];
    for (let r = 0; r < block.length; r++) {
      const cell = block[r]?.[t];
      if (cell && cell.note !== null && cell.note >= 0) rows.push(r);
    }
    if (rows.length < 2) continue;
    const first = rows[0]!;
    const last = rows[rows.length - 1]!;
    const span = last - first;
    if (span < 2) continue;
    const a = block[first]![t]!.note!;
    const b = block[last]![t]!.note!;
    for (let r = first + 1; r < last; r++) {
      const cell = block[r]?.[t];
      if (!cell || cell.note !== null || (cell.chord && cell.chord.length > 0)) continue;
      cell.note = Math.round(a + ((b - a) * (r - first)) / span);
      written++;
    }
  }
  return written;
}

/**
 * Vary note velocities so a machine-straight block breathes. The jitter is
 * applied to the cell's volume, not to the note's sounding level, so the result
 * stays visible and editable in the number column. `random` is injectable for
 * a deterministic run.
 */
export function humanizeBlock(block: Block, random: () => number = Math.random): number {
  let changed = 0;
  for (const row of block) {
    for (const cell of row) {
      if (!cell || cell.note === null || cell.note < 0 || cell.vol === null) continue;
      const jitter = Math.round((random() * 2 - 1) * 12);
      const next = Math.max(0, Math.min(FULL_VOL, cell.vol + jitter));
      if (cell.vol !== next) {
        cell.vol = next;
        changed++;
      }
    }
  }
  return changed;
}
