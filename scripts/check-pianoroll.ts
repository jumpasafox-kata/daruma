// The piano roll's head handle moves an event between rows, not just the
// micro-time inside one row. These are the placements that must stay stable:
// earlier, later, the previous/next event limits, swing, and the fixed tail.
import { relocateEvent } from '../src/pattern';
import { planStartPlacement } from '../src/pianoroll';
import { makePattern, type Pattern } from '../src/song';

let failed = 0;

function check(name: string, ok: boolean): void {
  if (ok) return;
  failed += 1;
  console.error(`pianoroll: ${name}`);
}

function close(a: number, b: number, epsilon = 1e-6): boolean {
  return Math.abs(a - b) <= epsilon;
}

function place(
  desired: number,
  minRow: number,
  maxRow: number,
  maxStart: number,
  speed = 6,
  swing: (row: number) => number = () => 0,
): ReturnType<typeof planStartPlacement> {
  return planStartPlacement(desired, minRow, maxRow, maxStart, speed, swing);
}

{
  const p = place(7.5, 0, 64, 63.833);
  check('earlier row', p.row === 7 && p.at === 3 && close(p.start, 7.5));
}
{
  const p = place(9.5, 0, 9, 17.833);
  check('later row', p.row === 9 && p.at === 3 && close(p.start, 9.5));
}
{
  // A long explicit gate must not let the head pass the next event at row 10.
  const p = place(11.5, 0, 9, 17.833);
  check('next event cap', p.row === 9 && p.start < 10 && p.at === 5);
}
{
  // The row after the previous event is the earliest placement.
  const p = place(7.5, 8, 64, 63.833);
  check('previous event floor', p.row === 8 && p.at === 0 && close(p.start, 8));
}
{
  // The target row's own swing is part of the actual start.
  const p = place(7.5, 0, 64, 63.833, 6, (row) => (row === 7 ? 1.5 : 0));
  check('swing', p.row === 7 && p.at === 2 && close(p.start, 7 + 1.5 / 6 + 2 / 6));
}
{
  // One tick is always preserved before the fixed tail.
  const p = place(10, 0, 64, 8.833);
  check('fixed tail', p.start <= 8.833 + 1e-6 && p.row === 8);
}
{
  // A later row whose swing would pass the tail backs off to the row before.
  const p = place(9.5, 0, 9, 9.1, 6, (row) => (row === 9 ? 1.5 : 0));
  check('swing at the tail', p.row === 8 && p.start <= 9.1 + 1e-6);
}

function eventPattern(): Pattern {
  return makePattern(1, 32, 'check');
}

{
  // An erased destination keeps lane values but is not an event; moving onto
  // it must work and the moving event's own values win.
  const pat = eventPattern();
  pat.rows[7]![0]!.inst = 5;
  pat.rows[8]![0]!.note = 0;
  pat.rows[8]![0]!.inst = 2;
  const dest = relocateEvent(pat, 8, 0, 7);
  check(
    'erased destination',
    dest === pat.rows[7]![0] && dest.note === 0 && dest.inst === 2 && pat.rows[8]![0]!.note === null,
  );
}
{
  // A lane value on an erased destination survives when the event has none.
  const pat = eventPattern();
  pat.rows[7]![0]!.inst = 5;
  pat.rows[8]![0]!.note = 0;
  const dest = relocateEvent(pat, 8, 0, 7);
  check('lane preservation', dest?.inst === 5);
}
{
  // A later move may not cross the next event.
  const pat = eventPattern();
  pat.rows[8]![0]!.note = 0;
  pat.rows[10]![0]!.note = 1;
  check('relocation next-event cap', relocateEvent(pat, 8, 0, 11) === null);
}
{
  // An earlier move may not overwrite or cross the previous event.
  const pat = eventPattern();
  pat.rows[7]![0]!.note = 1;
  pat.rows[8]![0]!.note = 0;
  check('relocation previous event', relocateEvent(pat, 8, 0, 7) === null);
}
{
  // Explicit timing without a note is not a free destination.
  const pat = eventPattern();
  pat.rows[7]![0]!.at = 1;
  pat.rows[8]![0]!.note = 0;
  check('relocation timing destination', relocateEvent(pat, 8, 0, 7) === null);
}
{
  // All voices of a chord move together; the source is cleared.
  const pat = eventPattern();
  pat.rows[8]![0]!.note = 0;
  pat.rows[8]![0]!.chord = [2, 3];
  const dest = relocateEvent(pat, 8, 0, 7);
  check(
    'relocation chord',
    dest?.note === 0 && dest.chord?.join(',') === '2,3' && pat.rows[8]![0]!.chord === undefined,
  );
}
{
  const pat = eventPattern();
  pat.rows[8]![0]!.note = 0;
  check('relocation same row', relocateEvent(pat, 8, 0, 8) === pat.rows[8]![0]);
}

if (failed > 0) {
  console.error(`pianoroll checks failed: ${failed}`);
  process.exit(1);
}
console.log('pianoroll checks pass');
