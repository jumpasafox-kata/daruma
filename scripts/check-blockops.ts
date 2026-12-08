// The block transforms and the chord-safe voice transpose are pure cell
// operations, and their edge cases are data mistakes the type checker cannot
// see: a primary voice swapped with a chord voice, an inversion axis taken per
// track, a glissando that overwrites a landmark. These assertions pin those.
// Run with `bun run check:blockops`; `bun run build` runs it before the build.

import {
  glissandoBlock,
  humanizeBlock,
  invertBlock,
  reverseBlock,
  transposeNotesInRows,
  transposeVoices,
} from '../src/blockops.ts';
import { emptyCell, type Cell } from '../src/song.ts';

let failures = 0;

function check(name: string, got: unknown, want: unknown): void {
  if (got === want) return;
  failures++;
  console.error(`FAIL ${name}: ${JSON.stringify(got)} != ${JSON.stringify(want)}`);
}

function cell(note: number | null, chord?: number[], vol: number | null = null): Cell {
  const c = emptyCell();
  c.note = note;
  if (chord) c.chord = chord;
  c.vol = vol;
  return c;
}

// Reverse moves whole rows: the note and its volume stay together, and the
// selected rows swap ends.
{
  const block = [
    [cell(10, undefined, 40), cell(30, undefined, 10)],
    [cell(20, undefined, 50), cell(40, undefined, 20)],
  ];
  reverseBlock(block);
  check('reverse first note', block[0]?.[0]?.note, 20);
  check('reverse first volume', block[0]?.[0]?.vol, 50);
  check('reverse last note', block[1]?.[1]?.note, 30);
  check('reverse keeps cell count', block.length, 2);
}

// Invert takes one axis for the whole block (10..40 -> axis 50), not one per
// track. The primary of a chord stays the primary.
{
  const block = [
    [cell(10, [20]), cell(30)],
    [cell(20), cell(40)],
  ];
  const changed = invertBlock(block, 500);
  check('invert count', changed, 5);
  check('invert chord primary', block[0]?.[0]?.note, 40);
  check('invert chord voice', block[0]?.[0]?.chord?.[0], 30);
  check('invert two-track low', block[1]?.[0]?.note, 30);
  check('invert two-track high', block[0]?.[1]?.note, 20);
  check('invert two-track last', block[1]?.[1]?.note, 10);
}

// A block on one pitch has no axis; a silent block has nothing to do.
{
  const same = [[cell(10), cell(10)]];
  check('invert one pitch', invertBlock(same, 500), 0);
  check('invert one pitch unchanged', same[0]?.[0]?.note, 10);
  check('invert empty', invertBlock([[cell(null)]], 500), 0);
}

// Glissando interpolates around whole rows and leaves a chord, a gate and an
// existing note alone.
{
  const block = [
    [cell(10)],
    [cell(null)],
    [cell(null)],
    [cell(null)],
    [cell(20)],
  ];
  check('glissando fills between', glissandoBlock(block), 3);
  check('glissando first', block[1]?.[0]?.note, 13);
  check('glissando middle', block[2]?.[0]?.note, 15);
  check('glissando last', block[3]?.[0]?.note, 18);
}
{
  const block = [
    [cell(10)],
    [cell(null)],
    [cell(null, [30])],
    [cell(null)],
    [cell(20)],
  ];
  check('glissando skips a chord', glissandoBlock(block), 2);
  check('glissando chord untouched', block[2]?.[0]?.note, null);
  check('glissando chord content', block[2]?.[0]?.chord?.[0], 30);
}

// Humanize is deterministic when a random source is injected; only cells that
// already carry a volume are touched, and the result stays in 0..64.
{
  const block = [[cell(10, undefined, 32), cell(20, undefined, 64), cell(30)]];
  check('humanize up count', humanizeBlock(block, () => 1), 1);
  check('humanize up', block[0]?.[0]?.vol, 44);
  check('humanize clamps full', block[0]?.[1]?.vol, 64);
  check('humanize leaves null volume', block[0]?.[2]?.vol, null);
}
{
  const block = [[cell(10, undefined, 32), cell(20, undefined, 64)]];
  check('humanize down count', humanizeBlock(block, () => 0), 2);
  check('humanize down', block[0]?.[0]?.vol, 20);
  check('humanize down full', block[0]?.[1]?.vol, 52);
}
{
  const block = [[cell(10, undefined, 32)]];
  check('humanize zero', humanizeBlock(block, () => 0.5), 0);
  check('humanize zero unchanged', block[0]?.[0]?.vol, 32);
}

// The chord-transpose regression: selecting a primary and a chord voice in
// either order must map both from their original pitches. Primary stays
// primary; deduping never steals the chord's role from the root.
{
  const chord = cell(0, [10]);
  check('transpose chord count', transposeVoices(chord, new Set([0, 10]), 10, 500), 2);
  check('transpose chord primary', chord.note, 10);
  check('transpose chord voice', chord.chord?.[0], 20);
}
{
  const chord = cell(0, [10]);
  check('transpose reversed selection', transposeVoices(chord, new Set([10, 0]), 10, 500), 2);
  check('transpose reversed primary', chord.note, 10);
  check('transpose reversed chord', chord.chord?.[0], 20);
}
{
  const chord = cell(0, [10]);
  check('transpose primary only', transposeVoices(chord, new Set([0]), 10, 500), 1);
  check('transpose collision primary', chord.note, 10);
  check('transpose collision drops duplicate', chord.chord, undefined);
}
{
  const chord = cell(0, [10]);
  check('transpose chord only', transposeVoices(chord, new Set([10]), 5, 500), 1);
  check('transpose keeps primary', chord.note, 0);
  check('transpose moves chord', chord.chord?.[0], 15);
}
{
  const edge = cell(499, [500]);
  check('transpose clamps', transposeVoices(edge, new Set([499, 500]), 10, 500), 1);
  check('transpose clamp primary', edge.note, 500);
  check('transpose clamp dedupes', edge.chord, undefined);
}
{
  // A note already at the ceiling is not a transpose; no undo step and no
  // "Transposed +1" message should be produced for it.
  const ceiling = cell(500);
  check('transpose ceiling no-op', transposeVoices(ceiling, new Set([500]), 1, 500), 0);
  check('transpose ceiling unchanged', ceiling.note, 500);
}
{
  const untouched = cell(10, [20]);
  check('transpose unselected', transposeVoices(untouched, new Set([30]), 5, 500), 0);
  check('transpose unselected primary', untouched.note, 10);
  check('transpose unselected chord', untouched.chord?.[0], 20);
}

// The batch seam used by PatternView: references are grouped per cell, stale
// references are ignored, and a primary plus its chord voice map together.
{
  const rows = [[cell(0, [10])], [cell(null)]];
  const notes = [
    { row: 0, track: 0, degree: 0 },
    { row: 0, track: 0, degree: 10 },
    { row: 1, track: 0, degree: 0 },
    { row: 99, track: 0, degree: 0 },
  ];
  check('batch transpose count', transposeNotesInRows(rows, notes, 10, 500), 2);
  check('batch transpose primary', rows[0]?.[0]?.note, 10);
  check('batch transpose chord', rows[0]?.[0]?.chord?.[0], 20);
}
{
  const rows = [[cell(500)]];
  check(
    'batch transpose ceiling no-op',
    transposeNotesInRows(rows, [{ row: 0, track: 0, degree: 500 }], 1, 500),
    0,
  );
  check('batch transpose ceiling unchanged', rows[0]?.[0]?.note, 500);
}

if (failures > 0) {
  console.error(`\n${failures} block operation check(s) failed.`);
  process.exit(1);
}
console.log('block operation checks pass');
