// The piano roll's head handle moves an event between rows, not just the
// micro-time inside one row. These are the placements that must stay stable:
// earlier, later, the previous/next event limits, swing, and the fixed tail.
import {
  barEndAt,
  barGateAt,
  eraseHolds,
  gateBeforeAdd,
  gateBeforeRow,
  moveHolds,
  pinGate,
  pinHolds,
  projectMove,
  relocateEvent,
  retriggerGate,
  startResizeHolds,
} from '../src/pattern';
import { Sequencer, type Msg } from '../src/sequencer';
import { voicesNeededAt } from '../src/timing';
import {
  attackRowOnClick,
  barAtPoint,
  dragScrollRow,
  drawArmed,
  drawnEnd,
  movePreviewSpan,
  planStartPlacement,
  timeEdgeAt,
  type Bar,
} from '../src/pianoroll';
import { PatternView } from '../src/pattern';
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
  type Song,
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
  // The length snaps to ticks from the head itself, so a fractional start keeps
  // the exact gate the drag preview showed instead of drifting to absolute ticks.
  check('a fractional head snaps relative to itself', close(drawnEnd(2.4, 4.1, 6, 32), 2.4 + 10 / 6));
  check('a snapped fractional head lands on a whole tick length', close((drawnEnd(2.4, 4.1, 6, 32) - 2.4) * 6, 10));
  {
    const start = 0.4 / 6;
    const end = drawnEnd(start, 99, 6, 32);
    check('a fractional tail drag clamps at the pattern end', end <= 32 && close((end - start) * 6, 191));
  }
  // A shaky click keeps the tracker's default; a deliberate drag arms it.
  check('a shaky draw is still a click', !drawArmed(100, 106));
  check('a deliberate draw arms', drawArmed(100, 120));
}

{
  // Moving a bar in the scroll carries its source length as an explicit gate,
  // clamped by the room from its new row to the pattern end.
  const makeView = (pat: Pattern, configure?: (song: ReturnType<typeof blankSong>) => void): PatternView => {
    const song = blankSong();
    song.speed = 6;
    song.patterns = [pat];
    configure?.(song);
    const view = Object.create(PatternView.prototype) as PatternView & { host: unknown };
    (view as unknown as { host: unknown }).host = {
      song,
      patternIndex: 0,
      currentInstrument: 0,
      onEdited: () => {},
      onCursor: () => {},
      onStatus: () => {},
    };
    (view as unknown as { draw: () => void }).draw = () => {};
    return view;
  };
  const pat = makePattern(1, 32, 'move-length');
  pat.rows[8]![0]!.note = 0;
  pat.rows[16]![0]!.note = 4;
  const view = makeView(pat);
  check('moving an untagged bar succeeds', view.moveNoteAt(8, 0, 0, 0, 0, 0));
  check('the moved bar keeps its source length', pat.rows[0]![0]!.len === 48);
  check('the moved bar has its old pitch', pat.rows[0]![0]!.note === 0);
  check('the source row is empty after the move', pat.rows[8]![0]!.note === null);
  const clampPat = makePattern(1, 32, 'move-clamp');
  clampPat.rows[24]![0]!.note = 0;
  const clampView = makeView(clampPat);
  check('moving the last bar succeeds', clampView.moveNoteAt(24, 0, 0, 30, 0, 0));
  check('the moved last bar stops at the pattern end', clampPat.rows[30]![0]!.len === 12);

  // A full polyphonic destination is replaced, not joined: the moved voice
  // keeps its source length instead of inheriting the destination's old gate.
  const fullPat = makePattern(2, 32, 'move-full');
  fullPat.rows[8]![0]!.note = 0;
  fullPat.rows[16]![0]!.note = 2;
  fullPat.rows[4]![1]!.note = 10;
  fullPat.rows[4]![1]!.chord = [12];
  fullPat.rows[4]![1]!.len = 5;
  const fullView = makeView(fullPat, (song) => {
    song.tracks[1]!.voices = 2;
  });
  check('moving onto a full polyphonic cell succeeds', fullView.moveNoteAt(8, 0, 0, 4, 1, 20));
  check(
    'the moved voice replaces the chord and keeps its source length',
    fullPat.rows[4]![1]!.note === 20 &&
      fullPat.rows[4]![1]!.chord === undefined &&
      fullPat.rows[4]![1]!.len === 48,
  );

  // The carry clamp counts the destination row's swing and micro-time, and
  // the drag projection reports the same end the drop commits.
  const swingPat = makePattern(1, 32, 'move-swing');
  swingPat.rows[0]![0]!.note = 0;
  swingPat.rows[0]![0]!.len = 24;
  const swingView = makeView(swingPat, (song) => {
    song.tracks[0]!.swing = 0.5;
  });
  const swingSong = (swingView as unknown as { host: { song: ReturnType<typeof blankSong> } }).host.song;
  const swingProjection = projectMove(
    swingPat,
    swingSong,
    { row: 0, track: 0, degree: 0 },
    { row: 31, track: 0, degree: 4 },
  );
  check(
    'a swung last-row drop clamps the dragged bar at the pattern end',
    swingProjection?.joins === false &&
      swingProjection.len === 4 &&
      close(swingProjection.end, 31 + 1.5 / 6 + 4 / 6) &&
      swingProjection.end <= 32 + 1e-9,
  );
  check('moving a long bar to a swung last row succeeds', swingView.moveNoteAt(0, 0, 0, 31, 0, 4));
  check(
    'the moved bar ends where the ghost projected',
    swingPat.rows[31]![0]!.len === 4 &&
      close(barEndAt(swingPat, 0, 31, swingSong), swingProjection!.end) &&
      barEndAt(swingPat, 0, 31, swingSong) <= 32 + 1e-9,
  );
  // Scrollbar dragging moves by pointer distance, so pressing a rounded thumb
  // on a very tall pattern never jumps to the next row.
  check('a scrollbar press keeps its row', dragScrollRow(1, 0, 595, 993) === 1);
  check('a scrollbar drag follows the pointer', dragScrollRow(10, 20, 100, 50) === 20);
  check('a scrollbar drag clamps at the top', dragScrollRow(2, -100, 100, 50) === 0);
  check('a scrollbar drag clamps at the bottom', dragScrollRow(48, 500, 100, 50) === 50);
  check('a scrollbar without travel stays at zero', dragScrollRow(9, 20, 0, 50) === 0);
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
  const heldChord = gateBeforeAdd(chorded, 0, 8, song);
  check('a held chord keeps every voice', heldChord?.len === 48);
  const target = makePattern(1, 32, 'gate-target');
  target.rows[4]![0]!.note = 0;
  target.rows[8]![0]!.note = 4;
  check('a chord add is not held', gateBeforeAdd(target, 0, 8, song) === null);
  const gated = makePattern(1, 32, 'gate-target');
  gated.rows[4]![0]!.note = 0;
  gated.rows[8]![0]!.note = -1;
  const overGate = gateBeforeAdd(gated, 0, 8, song);
  check('replacing a note-off holds the bar above', overGate?.row === 4 && overGate.len === 24);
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
  check(
    'a mono instrument still holds the bar above',
    gateBeforeAdd(monoSource, 0, 8, monoInst)?.row === 4 &&
      gateBeforeAdd(monoSource, 0, 8, monoInst)?.len === 48,
  );
  monoSource.rows[4]![0]!.inst = null;
  monoInst.tracks[0]!.inst = 0;
  check(
    'a mono track route still holds the bar above',
    gateBeforeAdd(monoSource, 0, 8, monoInst)?.len === 48,
  );
  const mono = blankSong();
  mono.speed = 6;
  mono.tracks[0]!.voices = 1;
  const one = makePattern(1, 32, 'gate-mono');
  one.rows[4]![0]!.note = 0;
  one.rows[12]![0]!.note = 4;
  check('a one-voice track still holds the bar above', gateBeforeAdd(one, 0, 8, mono)?.len === 48);
  const full = blankSong();
  full.speed = 6;
  full.tracks[0]!.voices = 2;
  const chord = makePattern(1, 32, 'gate-full');
  chord.rows[4]![0]!.note = 0;
  chord.rows[4]![0]!.chord = [4];
  chord.rows[12]![0]!.note = 8;
  check('a full source chord still holds the bar above', gateBeforeAdd(chord, 0, 8, full)?.len === 48);
  check('a chord at the track voice limit is still held', gateBeforeAdd(chord, 0, 8, full)?.len === 48);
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
  // Every roll edit that moves or removes an event boundary keeps the note
  // before it at its current end, so editing one note never changes another.
  const song = blankSong();
  song.speed = 6;
  const chain = makePattern(1, 32, 'edit-holds');
  chain.rows[4]![0]!.note = 0;
  chain.rows[8]![0]!.note = 4;
  const beforeErase = gateBeforeRow(chain, 0, 8, song);
  check(
    'the bar before an erased event keeps its end',
    beforeErase?.row === 4 && beforeErase.len === 24,
  );
  const skipped = gateBeforeRow(chain, 0, 12, song, 8);
  check('a skipped row does not hide the previous note', skipped?.row === 4 && skipped.len === 24);

  const erased = eraseHolds(chain, [{ row: 8, track: 0, degree: 4 }], song);
  check(
    'erasing a note holds the note before it',
    erased.length === 1 && erased[0]!.row === 4 && erased[0]!.track === 0 && erased[0]!.len === 24,
  );
  const chordRow = makePattern(1, 32, 'erase-chord');
  chordRow.rows[4]![0]!.note = 0;
  chordRow.rows[8]![0]!.note = 4;
  chordRow.rows[8]![0]!.chord = [7];
  check(
    'erasing one chord voice does not change the bar above',
    eraseHolds(chordRow, [{ row: 8, track: 0, degree: 4 }], song).length === 0,
  );
  const chordErase = eraseHolds(
    chordRow,
    [
      { row: 8, track: 0, degree: 4 },
      { row: 8, track: 0, degree: 7 },
    ],
    song,
  );
  check(
    'erasing the last chord voice holds the bar above',
    chordErase.length === 1 && chordErase[0]!.row === 4 && chordErase[0]!.len === 24,
  );
  const restoreErase = pinHolds(chain, erased);
  check('a hold pins the previous gate', chain.rows[4]![0]!.len === 24);
  restoreErase();
  check('restoring a hold clears the gate', chain.rows[4]![0]!.len === undefined);

  const moving = makePattern(1, 32, 'move-holds');
  moving.rows[4]![0]!.note = 0;
  moving.rows[8]![0]!.note = 4;
  const movedDown = moveHolds(
    moving,
    { row: 8, track: 0, degree: 4 },
    { row: 12, track: 0, degree: 4 },
    song,
  );
  check(
    'moving the next note down holds the bar above',
    movedDown.length === 1 && movedDown[0]!.row === 4 && movedDown[0]!.len === 24,
  );
  check(
    'a pitch-only move does not need a hold',
    moveHolds(moving, { row: 8, track: 0, degree: 4 }, { row: 8, track: 0, degree: 5 }, song).length === 0,
  );
  const movedUp = moveHolds(
    moving,
    { row: 8, track: 0, degree: 4 },
    { row: 2, track: 0, degree: 4 },
    song,
  );
  check(
    'moving before the bar above keeps the bar',
    movedUp.length === 1 && movedUp[0]!.row === 4 && movedUp[0]!.len === 24,
  );
  const movingChord = makePattern(1, 32, 'move-chord');
  movingChord.rows[4]![0]!.note = 0;
  movingChord.rows[4]![0]!.chord = [4];
  const chordMove = moveHolds(
    movingChord,
    { row: 4, track: 0, degree: 4 },
    { row: 16, track: 0, degree: 4 },
    song,
  );
  check(
    'moving a chord voice later holds the remaining voices',
    chordMove.length === 1 && chordMove[0]!.row === 4 && chordMove[0]!.len === 168,
  );

  const resized = makePattern(1, 32, 'resize-holds');
  resized.rows[4]![0]!.note = 0;
  resized.rows[8]![0]!.note = 4;
  const timed = startResizeHolds(resized, 8, 0, 8, song);
  check(
    'a micro-time head resize holds the bar above',
    timed.length === 1 && timed[0]!.row === 4 && timed[0]!.len === 24,
  );
  const relocated = startResizeHolds(resized, 8, 0, 12, song);
  check(
    'a relocated head holds the bar above',
    relocated.length === 1 && relocated[0]!.row === 4 && relocated[0]!.len === 24,
  );

  // An attack on one voice of a chord must not cut the other voices' bar.
  const chordSource = makePattern(1, 32, 'attack-chord');
  chordSource.rows[1]![0]!.note = 0;
  chordSource.rows[1]![0]!.chord = [4];
  const chordGate = barGateAt(chordSource, 0, 1, song);
  check(
    'an attack on a chord holds the whole chord bar',
    chordGate?.row === 1 && chordGate.len === 186,
  );
  pinGate(chordSource.rows[1]![0]!, chordGate!.len);
  chordSource.rows[4]![0]!.note = 0;
  check('the chord bar keeps its end after the attack', barEndAt(chordSource, 0, 1, song) === 32);
  check('the attack bar starts on its own row', barEndAt(chordSource, 0, 4, song) === 32);
  chordSource.rows[1]![0]!.len = 60;
  check('an explicit chord gate needs no extra hold', barGateAt(chordSource, 0, 1, song) === null);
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
  // The drag ghost must show the bar that the drop really produces: a carried
  // explicit gate, the destination's timing when joining a chord, and the next
  // event after the new row when a chord leaves its old row sounding.
  const song = blankSong(32);
  song.speed = 6;
  const pat = makePattern(1, 32, 'move-preview');
  pat.rows[4]![0]!.note = 4;
  pat.rows[4]![0]!.len = 24;
  pat.rows[20]![0]!.note = 9;
  const gated = movePreviewSpan(pat, 0, 4, 4, 10, song);
  check('move preview carries an explicit gate', gated?.start === 10 && close(gated.end, 14));
  delete pat.rows[4]![0]!.len;
  const plain = movePreviewSpan(pat, 0, 4, 4, 10, song);
  check('move preview uses the next event without a gate', plain?.start === 10 && close(plain.end, 20));
  pat.rows[4]![0]!.at = 3;
  pat.rows[4]![0]!.len = 12;
  const timed = movePreviewSpan(pat, 0, 4, 4, 10, song);
  check('move preview carries micro-time', timed !== null && close(timed.start, 10.5) && close(timed.end, 12.5));

  const chordSong = blankSong(32);
  chordSong.speed = 6;
  chordSong.tracks[0]!.voices = 2;
  const chord = makePattern(1, 32, 'move-join');
  chord.rows[4]![0]!.note = 4;
  chord.rows[10]![0]!.note = 2;
  chord.rows[10]![0]!.chord = [3];
  chord.rows[10]![0]!.len = 12;
  const join = movePreviewSpan(chord, 0, 4, 4, 10, chordSong);
  check('move preview joining a chord keeps its timing', join?.start === 10 && close(join.end, 12));
  chord.rows[10]![0]!.chord = [4];
  const dup = movePreviewSpan(chord, 0, 4, 4, 10, chordSong);
  check('move preview onto an existing pitch keeps its bar', dup?.start === 10 && close(dup.end, 12));

  const monoSong = blankSong(32);
  monoSong.speed = 6;
  monoSong.tracks[0]!.voices = 1;
  const monoPat = makePattern(1, 32, 'move-mono');
  monoPat.rows[4]![0]!.note = 4;
  monoPat.rows[4]![0]!.len = 24;
  monoPat.rows[10]![0]!.note = 2;
  monoPat.rows[10]![0]!.len = 12;
  const mono = movePreviewSpan(monoPat, 0, 4, 4, 10, monoSong);
  check('move preview replaces a mono destination and takes its gate', mono?.start === 10 && close(mono.end, 14));

  const early = makePattern(1, 32, 'move-early');
  early.rows[6]![0]!.note = 2;
  early.rows[10]![0]!.note = 0;
  early.rows[20]![0]!.note = 9;
  const earlier = movePreviewSpan(early, 0, 10, 0, 4, song);
  check('move preview skips an emptied source row', earlier?.start === 4 && close(earlier.end, 6));
  early.rows[10]![0]!.chord = [4];
  early.rows[6]![0] = emptyCell();
  const kept = movePreviewSpan(early, 0, 10, 0, 4, song);
  check('move preview keeps a source row that still sounds', kept?.start === 4 && close(kept.end, 10));
  check('move preview ignores a missing voice', movePreviewSpan(early, 0, 10, 7, 4, song) === null);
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

{
  // Voice fit: a held source and a target chord (or a single note) count
  // together, so the write path raises the track limit before playback.
  const song = blankSong(32);
  song.speed = 6;
  const pat = makePattern(1, 32, 'voices-needed');
  pat.rows[4]![0]!.note = 0;
  pat.rows[4]![0]!.len = 48; // ends at row 12
  check('a held source asks for a second voice', voicesNeededAt(pat, 0, 8, 1, song) === 2);
  check('a chord added under a held source counts both', voicesNeededAt(pat, 0, 8, 2, song) === 3);
  pat.rows[4]![0]!.chord = [4];
  check('a held chord plus a target chord counts every voice', voicesNeededAt(pat, 0, 8, 2, song) === 4);
  check('a gate ending on the row adds no voice', voicesNeededAt(pat, 0, 12, 1, song) === 1);
  check('a gate ending before the row adds no voice', voicesNeededAt(pat, 0, 20, 1, song) === 1);
  const full = makePattern(1, 32, 'voices-full');
  full.rows[0]![0]!.note = 0;
  full.rows[0]![0]!.len = 600;
  check('voices clamp at MAX_VOICES', voicesNeededAt(full, 0, 8, 8, song) === MAX_VOICES);
}

/** Every message from the first `rows` rows, grouped by the row that emitted it. */
function walkSeq(song: Song, rows: number): Array<{ row: number; frame: number; msgs: Msg[] }> {
  const seq = new Sequencer(song, 0, 0, 48_000, { loopSong: false, loopPattern: false });
  const out: Array<{ row: number; frame: number; msgs: Msg[] }> = [];
  for (let i = 0; i < rows * Math.max(1, song.speed) + 12; i++) {
    const step = seq.next();
    if (!step) break;
    if (step.rowStart) out.push({ row: step.rowStart.row, frame: step.frame, msgs: [] });
    out.at(-1)?.msgs.push(...step.msgs);
    if (step.rowStart && step.rowStart.row >= rows - 1) break;
  }
  return out;
}

{
  // A held chord keeps playing under the new note and under a chord added
  // later. The early chord cleanup releases only the previous ungated cell's
  // own gate tokens, never the older held gate.
  const song = blankSong(32);
  song.speed = 6;
  song.chase = false;
  const pat = song.patterns[0]!;
  pat.rows[0]![0]!.note = 0;
  pat.rows[0]![0]!.chord = [4];
  pat.rows[0]![0]!.len = 96; // rows 0 to 16
  pat.rows[4]![0]!.note = 7;
  pat.rows[8]![0]!.note = 11;
  pat.rows[8]![0]!.chord = [9];
  const walked = walkSeq(song, 20);
  const row = (n: number) => walked.find((w) => w.row === n)?.msgs ?? [];
  const ons = row(0).filter((m) => m.t === 'on' && m.tr === 0);
  const sourceGate = Number(ons[0]?.gate ?? 0);
  check('a held chord starts on one positive gate', ons.length === 2 && sourceGate > 0 && ons.every((m) => m.gate === sourceGate));
  check('a held chord is not cut at the next single note', row(4).every((m) => m.t !== 'off' || m.tr !== 0));
  const row8Offs = row(8).filter((m) => m.t === 'off' && m.tr === 0);
  const row4Gate = Number(row(4).find((m) => m.t === 'on' && m.tr === 0)?.gate ?? 0);
  check(
    'a chord add clears the previous ungated note by its own gate only',
    row8Offs.length === 1 && row8Offs[0]?.gate === row4Gate && row4Gate !== 0 && row4Gate !== sourceGate,
  );
  check('a held chord is not cut at a new chord', !row8Offs.some((m) => m.gate === sourceGate || m.gate === 0));
  const sourceOffs = walked.flatMap((w) => w.msgs).filter((m) => m.t === 'off' && m.tr === 0 && m.gate === sourceGate);
  const row16Frame = walked.find((w) => w.row === 16)?.frame;
  check('the held chord keeps its one scheduled gate off', sourceOffs.length === 1);
  check(
    'the held chord ends on its original end row',
    row16Frame !== undefined && sourceOffs[0]?.at === row16Frame,
  );
}

if (failed > 0) {
  console.error(`pianoroll checks failed: ${failed}`);
  process.exit(1);
}
console.log('pianoroll checks pass');
