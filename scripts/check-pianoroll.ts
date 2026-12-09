// The piano roll's head handle moves an event between rows, not just the
// micro-time inside one row. These are the placements that must stay stable:
// earlier, later, the previous/next event limits, swing, and the fixed tail.
import { relocateEvent } from '../src/pattern';
import {
  attackRowOnClick,
  barAtPoint,
  barEndAt,
  drawArmed,
  drawnEnd,
  gateBeforeAdd,
  pinGate,
  planStartPlacement,
  retriggerGate,
  timeEdgeAt,
  type Bar,
} from '../src/pianoroll';
import {
  DEFAULT_TRACK_VOICES,
  MAX_VOICES,
  addCellNote,
  blankSong,
  cellNotes,
  emptyCell,
  makePattern,
  normaliseCell,
  trackVoices,
  type Pattern,
} from '../src/song';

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

{
  // Undo and load both run every cell through normaliseCell. A blank cell must
  // stay blank; Number(null) is 0, which used to make every empty row sound C-0.
  const empty = normaliseCell(emptyCell(), 64, 6);
  check(
    'empty cell values stay empty',
    empty.note === null && empty.inst === null && empty.vol === null && empty.fx === null,
  );
  const zero = normaliseCell({ note: 0, inst: 0, vol: 0, fx: null }, 64, 6);
  check('zero is still a real note and a real level', zero.note === 0 && zero.inst === 0 && zero.vol === 0);
  const chord = normaliseCell({ note: 0, chord: [4, null, 7], inst: null, vol: null, fx: null }, 64, 6);
  check('empty chord entries are dropped', chord.chord?.join(',') === '4,7');
  const roundTrip = normaliseCell(JSON.parse(JSON.stringify(emptyCell())), 64, 6);
  check('a JSON empty cell stays empty', roundTrip.note === null && roundTrip.inst === null && roundTrip.vol === null);
}

{
  // A new project can build a chord in the roll without first changing a
  // mixer setting, but it does not reserve the full eight voices per track.
  const blank = blankSong();
  check(
    'new tracks start polyphonic',
    DEFAULT_TRACK_VOICES > 1 &&
      DEFAULT_TRACK_VOICES <= MAX_VOICES &&
      blank.tracks.every((track) => trackVoices(track) === DEFAULT_TRACK_VOICES),
  );
}

{
  // Option-click below a bar's head adds a new attack; a click on the head
  // does not write a duplicate event in the same cell.
  check('an option-click below a head adds', attackRowOnClick(8, 10) === 10);
  check('a head click does not add', attackRowOnClick(8, 8) === null);
}

{
  // The time handles live inside the bar. A click on the row above a head, or
  // below a full-height tail, must fall through to that empty cell and write a
  // note there instead of resizing the neighbour.
  const bar: Bar = { track: 0, degree: 0, row: 4, start: 4, end: 5 };
  check('a click above a head is a cell click', timeEdgeAt(bar, 3.9, 20) === null);
  check('the head handle is inside the bar', timeEdgeAt(bar, 4.1, 20) === 'start');
  check('the middle of a bar is a move', timeEdgeAt(bar, 4.5, 20) === null);
  check('the tail handle is inside the bar', timeEdgeAt(bar, 4.9, 20) === 'end');
  check('a click below a full bar is a cell click', timeEdgeAt(bar, 5.15, 20) === null);
  // A one-tick bar has no body to spare, so its tail can be grabbed just below.
  const tick: Bar = { track: 0, degree: 0, row: 4, start: 4, end: 4 + 1 / 6 };
  check('a one-tick head is grabbable', timeEdgeAt(tick, 4.02, 20) === 'start');
  check('a one-tick tail is grabbable below', timeEdgeAt(tick, 4 + 1 / 6 + 0.05, 20) === 'end');
  // A longer bar below the minimum height still does not reach into the cell.
  check('a short bar stops at its tail', timeEdgeAt({ ...tick, end: 4 + 2 / 6 }, 4.45, 20) === null);
}

{
  // A draw after an empty-cell click can shorten or lengthen the new note. It
  // snaps to a tick, keeps at least one tick, and stops at the pattern end.
  check('a drawn gate snaps to a tick', close(drawnEnd(4, 6.1, 6, 32), 6 + 1 / 6));
  check('a drawn gate shortens the default', drawnEnd(4, 6, 6, 32) === 6);
  check('a drawn gate keeps one tick', close(drawnEnd(4, 2, 6, 32), 4 + 1 / 6));
  check('a drawn gate stops at the pattern end', drawnEnd(4, 99, 6, 32) === 32);
  // A shaky click keeps the tracker's default; a deliberate drag arms it.
  check('a shaky draw is still a click', !drawArmed(100, 106));
  check('a deliberate draw arms', drawArmed(100, 120));
}

{
  // Adding a note on another pitch must not turn the last note before it into a
  // shorter one. The old end becomes an explicit gate; the new note is then a
  // new event. A same-pitch add (target cell already an event) keeps the
  // tracker's retrigger and is not held.
  const song = blankSong();
  song.speed = 6;
  const pat = makePattern(1, 32, 'gate-before-add');
  pat.rows[4]![0]!.note = 0;
  pat.rows[12]![0]!.note = 4;
  const held = gateBeforeAdd(pat, 0, 8, song);
  check('an added note holds the bar above', held?.row === 4 && held.len === 48);
  check(
    'a note with a gate is already held',
    (() => {
      pat.rows[4]![0]!.len = 48;
      const none = gateBeforeAdd(pat, 0, 8, song);
      delete pat.rows[4]![0]!.len;
      return none === null;
    })(),
  );
  check(
    'the pattern end is a held end',
    (() => {
      const open = makePattern(1, 32, 'gate-open');
      open.rows[4]![0]!.note = 0;
      const end = gateBeforeAdd(open, 0, 8, song);
      return end?.row === 4 && end.len === 168;
    })(),
  );
  check(
    'a micro-timed note keeps its exact end',
    (() => {
      const timed = makePattern(1, 32, 'gate-timed');
      timed.rows[4]![0]!.note = 0;
      timed.rows[4]![0]!.at = 3;
      timed.rows[12]![0]!.note = 4;
      const end = gateBeforeAdd(timed, 0, 8, song);
      return end?.row === 4 && end.len === 45;
    })(),
  );
  const chorded = makePattern(1, 32, 'gate-chord');
  chorded.rows[4]![0]!.note = 0;
  chorded.rows[4]![0]!.chord = [4];
  chorded.rows[12]![0]!.note = 8;
  check('a held chord keeps every voice', gateBeforeAdd(chorded, 0, 8, song)?.len === 48);
  const target = makePattern(1, 32, 'gate-target');
  target.rows[4]![0]!.note = 0;
  target.rows[8]![0]!.note = 4;
  check('a chord add is not held', gateBeforeAdd(target, 0, 8, song) === null);
  const gated = makePattern(1, 32, 'gate-target');
  gated.rows[4]![0]!.note = 0;
  gated.rows[8]![0]!.note = -1;
  check('a note-off target is not held', gateBeforeAdd(gated, 0, 8, song) === null);
  const retrigger = makePattern(1, 32, 'retrigger');
  retrigger.rows[4]![0]!.note = 0;
  retrigger.rows[4]![0]!.len = 48;
  retrigger.rows[8]![0]!.note = 4;
  check('a same-pitch retrigger trims the held gate', retriggerGate(retrigger, 0, 4, 8, song)?.len === 24);
  const monoInst = blankSong();
  monoInst.speed = 6;
  monoInst.instruments[0]!.mono = true;
  const monoSource = makePattern(1, 32, 'gate-mono-instrument');
  monoSource.rows[4]![0]!.note = 0;
  monoSource.rows[4]![0]!.inst = 0;
  monoSource.rows[12]![0]!.note = 4;
  check('a mono instrument is not held', gateBeforeAdd(monoSource, 0, 8, monoInst) === null);
  monoSource.rows[4]![0]!.inst = null;
  monoInst.tracks[0]!.inst = 0;
  check('a mono track route is not held', gateBeforeAdd(monoSource, 0, 8, monoInst) === null);
  const mono = blankSong();
  mono.speed = 6;
  mono.tracks[0]!.voices = 1;
  const one = makePattern(1, 32, 'gate-mono');
  one.rows[4]![0]!.note = 0;
  one.rows[12]![0]!.note = 4;
  check('a mono track is not held', gateBeforeAdd(one, 0, 8, mono) === null);
  const full = blankSong();
  full.speed = 6;
  full.tracks[0]!.voices = 2;
  const chord = makePattern(1, 32, 'gate-full');
  chord.rows[4]![0]!.note = 0;
  chord.rows[4]![0]!.chord = [4];
  chord.rows[12]![0]!.note = 8;
  check('a full source chord is not held', gateBeforeAdd(chord, 0, 8, full) === null);
  const gateCell = emptyCell();
  gateCell.note = 0;
  const undoGate = pinGate(gateCell, 48);
  check('a pin writes its gate', gateCell.len === 48);
  undoGate();
  check('a refused write restores an empty gate', gateCell.len === undefined);
  gateCell.len = 12;
  const undoOld = pinGate(gateCell, 48);
  undoOld();
  check('a refused write restores an old gate', gateCell.len === 12);
  const micro = makePattern(1, 32, 'bar-end');
  micro.rows[4]![0]!.note = 0;
  micro.rows[4]![0]!.at = 3;
  micro.rows[5]![0]!.note = 4;
  check('a micro-timed bar stops on the next row', barEndAt(micro, 0, 4, song) === 5);
  check(
    'a short gate is already clear of the retrigger',
    (() => {
      retrigger.rows[4]![0]!.len = 12;
      return retriggerGate(retrigger, 0, 4, 8, song) === null;
    })(),
  );
  check(
    'a note without a gate is not trimmed',
    (() => {
      delete retrigger.rows[4]![0]!.len;
      return retriggerGate(retrigger, 0, 4, 8, song) === null;
    })(),
  );
}

{
  // A long explicit gate overlaps the next note. The later note owns the shared
  // rows, so its head is not mistaken for the earlier bar's body.
  const bars: Bar[] = [
    { track: 0, degree: 4, row: 0, start: 0, end: 12 },
    { track: 0, degree: 4, row: 8, start: 8, end: 20 },
  ];
  check('the later bar owns an overlap', barAtPoint(bars, 0, 4, 10)?.row === 8);
  check('the earlier bar still owns its head', barAtPoint(bars, 0, 4, 0)?.row === 0);
  check('the overlap stops at the later tail', barAtPoint(bars, 0, 4, 20) === null);
}

{
  // A monophonic track grows to take the new voice. This is the case that used
  // to replace the old note when a chord was clicked into one cell.
  const song = blankSong();
  const track = song.tracks[0]!;
  track.voices = 1;
  const cell = emptyCell();
  cell.note = 0;
  check('a second note joins the chord', addCellNote(cell, track, 4) === 'added');
  check('the first note stays', cell.note === 0 && cell.chord?.join(',') === '4');
  check('the track grows to two voices', trackVoices(track) === 2);
  check('the same note is not doubled', addCellNote(cell, track, 4) === 'present' && cellNotes(cell).join(',') === '0,4');
}

{
  // At the engine limit the cell refuses another voice instead of overwriting
  // one of the notes already there.
  const song = blankSong();
  const track = song.tracks[0]!;
  track.voices = MAX_VOICES;
  const cell = emptyCell();
  cell.note = 0;
  cell.chord = [1, 2, 3, 4, 5, 6, 7];
  const before = cellNotes(cell).join(',');
  check('a full cell refuses a new note', addCellNote(cell, track, 8) === 'full');
  check('a full cell keeps every voice', cellNotes(cell).join(',') === before);
  check('a full cell keeps its voice limit', trackVoices(track) === MAX_VOICES);
}

if (failed > 0) {
  console.error(`pianoroll checks failed: ${failed}`);
  process.exit(1);
}
console.log('pianoroll checks pass');
