// The vertical piano scroll: time runs down, the tuning runs across, and every
// note a tracker cell writes is a bar whose length is what the sequence makes
// it — from its row to the next note or gate on that track.
//
// A horizontal piano scroll reads like a score: time to the right, pitch up the
// page. A tracker reads time down the page, and Radium's piano scroll keeps that
// direction: bars grow downward, the keyboard is a strip across the top, and a
// row of the roll is the row the tracker is on. That is the whole point of the
// view here — the grid and the roll are two readings of one pattern, not two
// places to write different music. A note written here is the same cell the
// pattern draws; a chord written by the wheel lands here as stacked bars; the
// spiral's written note appears at its pitch. Nothing is stored twice.
//
// The columns of the roll are degrees, not twelve piano keys: in 31-EDO an
// octave is 31 columns and the octave line falls where it does in the tuning.
// The dark keys are the degrees nearest a piano's five black-key cents, the
// same rule the spiral uses, so the two keyboards agree about the tuning.
//
// Gestures follow FL Studio's piano scroll, read down the page: click an empty
// cell to write a note, and keep dragging after the click to set its gate; a
// press on a bar picks it up, so a plain click only auditions it and a drag
// moves it in pitch and time. Drag with the right button (or shift-click) to
// erase. Both time edges are handles: the top moves the note's start, crossing
// into earlier or later rows when there is room, and the bottom gives it an
// explicit gate instead of the tracker's next-event length. The handles stay on
// the bar, so the row beside a note still writes instead of grabbing a handle;
// a short gate keeps a little reach below its tail. Option-click below a bar's
// head writes an attack on its pitch. A resize always writes at least one
// tick; the Studio's Clear timing button restores the next-event length. Every
// edit that adds, moves or removes an event holds the notes before it at their
// current length, so one note's edit never changes its neighbours' bars; a new
// attack on the same pitch still retriggers it, and on a chord the chord bar
// keeps its current end while the attack is added below it.

import { rowChord, type RowChord } from './chords';
import {
  barEndAt,
  barGateAt,
  gateBeforeAdd,
  gateBeforeRow,
  pinGate,
  projectMove,
  retriggerGate,
  startOfRow,
  type PatternView,
} from './pattern';
import { cellNotes, trackNum, trackVoices, type Cell, type Pattern, type Song } from './song';
import { cellLengthTicks, cellStartTicks, swingTicks } from './timing';
import { patternPalette } from './theme';
import { centsOf, noteName, type Tuning } from './tuning';

/** The track chips above the keyboard. */
const CHIP_H = 27;
/** The keyboard strip: one column per degree, dark keys short. */
const KEY_H = 31;
/** Row numbers and the row's chord name, as in the pattern's left edge. */
const GUTTER = 88;
/** Narrowest comfortable key; the span grows in whole octaves to fit. */
const MIN_KEY_W = 21;
const MIN_ROW_H = 11;
const MAX_ROW_H = 38;
const ROW_H = 20;
/** A key is dark when its cents are within this of a piano black key. */
const BLACK_CENTS = [100, 300, 600, 800, 1000];
const BLACK_REACH = 50;
/** How far inside a bar's time edge a pointer still grabs the handle. */
const EDGE_REACH = 5;
/** A short bar may be grabbed this far past its tail, never a full bar. */
const TAIL_REACH = 2;
/** Pixels a move must travel before it counts as a drag, not a shaky click.
 *  Six leaves room for trackpad drift without making a deliberate drag wait. */
const MOVE_DEADZONE = 6;
/** Fraction of one tick a resize may ignore; one tick must always get through. */
const RESIZE_TICK_DEADZONE = 0.6;

const MONO = 'ui-monospace, "SF Mono", Menlo, Consolas, monospace';
const IVORY = '#e7e3db';
const EBONY = '#191a1e';

export interface PianoRollHost {
  song(): Song;
  pattern(): Pattern | null;
  /** The slot the roll is showing, so a new pattern can re-anchor. */
  patternIndex(): number;
  /** The pattern's first note column, for the roll's pitch labels. */
  primaryNoteLabel(degree: number): string;
  view(): PatternView;
  /** The octave the tracker writes in, used to place an empty pattern. */
  octave(): number;
  /** Write one note, joining the cell's chord where a voice is free. `len`
   *  gives the new note an explicit gate in ticks, as a drag after the click
   *  does; both land in one undo step. */
  write(row: number, track: number, degree: number, len?: number): boolean;
  /** Erase a voice, or the cell's notes and gates when no degree is named. */
  erase(row: number, track: number, degree?: number): boolean;
  /** Erase several voices as one undo step. */
  eraseMany(notes: Array<{ row: number; track: number; degree: number }>): number;
  /** Transpose several voices as one undo step. */
  transposeMany(notes: Array<{ row: number; track: number; degree: number }>, delta: number): number;
  /** Move one voice, keeping the cell's instrument and levels. */
  move(
    from: { row: number; track: number; degree: number },
    to: { row: number; track: number; degree: number },
  ): boolean;
  /** Set a cell's micro-time and explicit length, both in ticks; null length
   *  returns the cell to the tracker's sustain rule. When `atRow` differs from
   *  `row`, the whole event moves to that row before the timing is written. */
  setTiming(
    row: number,
    track: number,
    atTicks: number,
    lenTicks: number | null,
    atRow?: number,
  ): boolean;
  audition(degree: number): void;
  placeCursor(row: number, track: number): void;
  status(msg: string): void;
}

/** One sounding note, from its row up to — not including — its end row. */
export interface Bar {
  track: number;
  degree: number;
  /** The cell row, always an integer. */
  row: number;
  /** First and last sounding rows, fractional with micro-time. */
  start: number;
  end: number;
}

interface Chip {
  track: number;
  x: number;
  w: number;
}

interface MoveDrag {
  kind: 'move';
  fromRow: number;
  track: number;
  degree: number;
  /** Rows between the grabbed point and the bar's top. */
  offset: number;
  toRow: number;
  toDegree: number;
  /** The bar's source length in rows, kept when it lands on a fresh cell. */
  length: number;
  /** The grab point, so a shaky click does not become a one-row move. */
  anchorX: number;
  anchorY: number;
  moved: boolean;
}

interface EraseDrag {
  kind: 'erase';
  /** Cells already wiped by this drag, so one pass is one erase each. */
  done: Set<string>;
}

interface ScrollDrag {
  kind: 'scroll';
  /** Pointer y at the press, so thumb drags move by delta and never jump. */
  anchorY: number;
  /** First row when the press began. */
  startScroll: number;
  /** Thumb travel in pixels and greatest first row the window can show. */
  travel: number;
  maxScroll: number;
}

interface ResizeDrag {
  kind: 'resize';
  row: number;
  track: number;
  degree: number;
  /** The edge being dragged: the note head or the tail. */
  edge: 'start' | 'end';
  /** The row the note head will actually live on after a start resize. */
  toRow: number;
  /** Preview span in fractional rows; the other edge stays fixed. */
  start: number;
  end: number;
  /** Where the gesture began, for the small dead zone before a resize. */
  anchorY: number;
  /** The untouched span, so a drag that returns to it writes nothing. */
  baseStart: number;
  baseEnd: number;
  moved: boolean;
}

interface DrawDrag {
  kind: 'draw';
  row: number;
  track: number;
  degree: number;
  /** The note's exact start, in rows, with the row's swing included. */
  start: number;
  /** Preview end in rows: the next event until the pointer drags a gate. */
  end: number;
  /** The untouched default end, so a drag back to it writes no gate. */
  baseEnd: number;
  anchorY: number;
  moved: boolean;
}

type Drag = MoveDrag | EraseDrag | ScrollDrag | ResizeDrag | DrawDrag;

function clamp(n: number, lo: number, hi: number): number {
  return Math.max(lo, Math.min(hi, n));
}

export interface StartPlacement {
  /** The integer row the event will live on. */
  row: number;
  /** Micro-start ticks inside that row. */
  at: number;
  /** The actual fractional start, including the row's swing. */
  start: number;
}

/** The row a click writes as a new attack, or null when it is the bar's head. */
export function attackRowOnClick(barRow: number, row: number): number | null {
  return row > barRow ? row : null;
}

/**
 * The bar under a point on one pitch. An explicit gate can run past the next
 * event, so two bars can overlap; the later bar owns the shared rows. That way
 * a click on a newer note's head cannot grab the older note's body.
 */
export function barAtPoint(
  bars: readonly Bar[],
  track: number,
  degree: number,
  row: number,
): Bar | null {
  let hit: Bar | null = null;
  for (const bar of bars) {
    if (bar.track !== track || bar.degree !== degree || row < bar.start || row >= bar.end) continue;
    if (!hit || bar.start > hit.start) hit = bar;
  }
  return hit;
}

/**
 * Which time edge of a bar a fractional row is on. The reach stays inside the
 * bar: a click on the row above a head, or below a full-height tail, is a click
 * on that cell, not a handle. Only a short bar (one tick at a low zoom) may be
 * grabbed just past its tail, where no usable body is left.
 */
export function timeEdgeAt(
  bar: Pick<Bar, 'start' | 'end'>,
  atRow: number,
  rowHeight: number,
): 'start' | 'end' | null {
  const rh = Math.max(0.1, rowHeight);
  const height = Math.max(0, (bar.end - bar.start) * rh);
  // Keep a middle even on a one-tick bar: two half-height zones would meet in
  // the centre and the bar could only ever be resized.
  const inside = Math.min(EDGE_REACH, height * 0.3, Math.max(0.1, (height - 1) / 2));
  const belowHead = (atRow - bar.start) * rh;
  const aboveTail = (bar.end - atRow) * rh;
  if (atRow >= bar.start && atRow <= bar.end) {
    if (Math.min(belowHead, aboveTail) > inside) return null;
    return belowHead <= aboveTail ? 'start' : 'end';
  }
  if (atRow > bar.end && (atRow - bar.end) * rh <= (height < 8 ? TAIL_REACH : 0)) return 'end';
  return null;
}

/**
 * The end a new note takes when the pointer is dragged after the empty-cell
 * click, in fractional rows. It snaps to the speed's ticks, stops at the
 * pattern end, and never comes closer than one tick to the head.
 */
export function drawnEnd(start: number, pointer: number, speed: number, lines: number): number {
  const s = Math.max(1, speed);
  // Snap the length itself to whole ticks from the note's own start, not to an
  // absolute row tick. A swung or micro-timed head then gets the exact gate the
  // preview draws, with no half-tick drift on release.
  const maxLen = Math.max(1, Math.floor((lines - start) * s + 1e-9));
  const len = Math.max(1, Math.min(maxLen, Math.round((pointer - start) * s)));
  return start + len / s;
}

/**
 * A gate drag arms only after a deliberate drag. A shaky empty-cell click
 * keeps the tracker's next-event length instead of becoming a one-tick blip;
 * tick-level lengths stay on the tail handle.
 */
const DRAW_DEADZONE = 14;
export function drawArmed(anchorY: number, y: number): boolean {
  return Math.abs(y - anchorY) >= DRAW_DEADZONE;
}

/**
 * Place a note head at `desired` rows, letting the event move between rows.
 * `minRow` is just after the previous event, `maxRow` just before the next,
 * and `maxStart` is one tick before the fixed tail. The search is deliberately
 * pure: the pointer path and the host have to agree with the engine.
 */
export function planStartPlacement(
  desired: number,
  minRow: number,
  maxRow: number,
  maxStart: number,
  speed: number,
  swingAtRow: (row: number) => number,
): StartPlacement {
  const s = Math.max(1, speed);
  const lo = Math.max(0, Math.floor(minRow));
  const hi = Math.max(lo, Math.floor(maxRow));
  const swing = (row: number): number => Math.max(0, swingAtRow(row)) / s;
  let row = clamp(Math.floor(desired + 1e-9), lo, hi);
  // A row's swing delays its earliest start. If that would put the head past
  // the tail, back up until the row has room for at least one tick.
  while (row > lo && row + swing(row) > maxStart + 1e-9) row -= 1;
  let at = clamp(Math.round((desired - row - swing(row)) * s), 0, s - 1);
  let start = row + swing(row) + at / s;
  if (start > maxStart + 1e-9) {
    at = clamp(Math.floor((maxStart - row - swing(row)) * s), 0, s - 1);
    start = row + swing(row) + at / s;
  }
  return { row, at, start };
}

/**
 * Where a moved voice's bar will start and end if it is dropped on `toRow`.
 * This mirrors `moveNoteAt`: an empty destination (or a monophonic track)
 * takes the source cell's timing; a voice joining a chord keeps the
 * destination cell's timing; a pitch the destination already sounds only
 * leaves the old cell. The drag ghost reads this so its outline is the bar
 * that will really appear after the drop, not a shorter next-event guess.
 */
export function movePreviewSpan(
  pat: Pattern | null,
  track: number,
  fromRow: number,
  fromDegree: number,
  toRow: number,
  song: Song,
): { start: number; end: number } | null {
  if (!pat) return null;
  if (fromRow < 0 || fromRow >= pat.rows.length || toRow < 0 || toRow >= pat.rows.length) {
    return null;
  }
  const tr = song.tracks[track];
  const fromCell = pat.rows[fromRow]?.[track];
  if (!tr || !fromCell) return null;
  const degree = Math.round(fromDegree);
  if (!cellNotes(fromCell).includes(degree)) return null;
  const speed = Math.max(1, song.speed);
  const toCell = pat.rows[toRow]?.[track];
  const target = cellNotes(toCell);
  const destSpan = () => ({
    start: startOfRow(pat, track, toRow, speed, song),
    end: barEndAt(pat, track, toRow, song),
  });
  // Same cell, or a destination that already has this voice: the bar keeps
  // the destination cell's timing. So does a voice joining a chord on a
  // polyphonic track.
  if (toRow === fromRow || target.includes(degree)) return destSpan();
  if (target.length > 0 && trackVoices(tr) !== 1) return destSpan();
  const start =
    toRow + (cellStartTicks(fromCell, speed) + swingTicks(song, tr, toRow)) / speed;
  const len = cellLengthTicks(fromCell);
  if (len !== null) return { start, end: start + len / speed };
  // A destination without a gate runs to the next event after `toRow`,
  // skipping the old row when this move empties it.
  const skip = cellNotes(fromCell).length === 1 ? fromRow : -1;
  let end = pat.lines;
  for (let r = toRow + 1; r < pat.lines; r++) {
    if (r === skip) continue;
    const cell = pat.rows[r]?.[track];
    if (cell && cell.note !== null) {
      end = startOfRow(pat, track, r, speed, song);
      break;
    }
  }
  return { start, end };
}

/**
 * First row for a scrollbar drag that has moved `deltaY` pixels from the
 * press. Using the distance from the press, not the rounded thumb position,
 * keeps a plain press on the thumb on the same row even on very tall patterns.
 */
export function dragScrollRow(
  startScroll: number,
  deltaY: number,
  travel: number,
  maxScroll: number,
): number {
  if (travel <= 0 || maxScroll <= 0) return 0;
  const next = startScroll + Math.round((deltaY / travel) * maxScroll);
  return clamp(next, 0, maxScroll);
}

export class PianoRoll {
  private ctx: CanvasRenderingContext2D;
  private dpr = 1;
  private rowH = ROW_H;
  /** First row of the pattern shown at the top of the grid. */
  private scrollRow = 0;
  /** Lowest degree shown, kept on an octave boundary of the tuning. */
  private origin = 0;
  /** How many degrees the pitch axis shows: whole octaves, at least one. */
  private span = 0;
  private chips: Chip[] = [];
  private hover: { row: number; track: number; degree: number } | null = null;
  /** Pointer position in canvas pixels, for hover and cursor refresh. */
  private lastPointer: { x: number; y: number } | null = null;
  /** Notes picked with ⌘/Ctrl-click, keyed track:start:degree. */
  private selected = new Set<string>();
  private drag: Drag | null = null;
  /** One status hint per resize gesture when the cell row limits the top edge. */
  private edgeHinted = false;
  private pointerId: number | null = null;
  /** Whether this pointer was actually captured, so a failed capture is not
   *  mistaken for a lost one and does not cancel the gesture. */
  private captured = false;
  /** The cursor row/track the pitch window was last placed for. */
  private focusKey = '';
  /** The notes on that row when the window was last placed, so a typed note
   *  is followed but a manual pitch scroll is not undone on the next paint. */
  private focusNotes = '';
  /** Anchor an empty row to the editor's octave on the next paint. */
  private anchorNext = false;
  /** Wheel travel not yet spent on a row, a zoom step or an octave. */
  private wheelPx = 0;
  private zoomPx = 0;
  private pitchPx = 0;
  /** The last cursor row, so a wheel scroll is not undone by every paint. */
  private cursorRowKey = '';
  /** The first show may place an empty row on the editor's octave. */
  private everShown = false;
  private lastPattern: Pattern | null = null;
  private lastPatternIndex = -1;
  /** Tuning identity by the values that affect the axis, not object identity. */
  private tuningKey = '';
  /** The five degrees this tuning counts as dark, nearest each piano cent. */
  private darkOffsets: Set<number> | null = null;
  private darkTuning: Tuning | null = null;
  private ro: ResizeObserver | null = null;
  private ac = new AbortController();

  constructor(
    private canvas: HTMLCanvasElement,
    private host: PianoRollHost,
  ) {
    const ctx = canvas.getContext('2d');
    if (!ctx) throw new Error('canvas 2d unavailable');
    this.ctx = ctx;
    const signal = this.ac.signal;
    canvas.addEventListener('pointerdown', (e) => this.onPointerDown(e), { signal });
    canvas.addEventListener('pointermove', (e) => this.onPointerMove(e), { signal });
    canvas.addEventListener('pointerup', (e) => this.onPointerUp(e), { signal });
    canvas.addEventListener(
      'pointercancel',
      (e) => {
        if (this.drag && this.pointerId !== null && e.pointerId !== this.pointerId) return;
        // Drop the gesture and repaint at once: leaving the old drag preview
        // on the canvas made a cancelled drag look half done.
        this.endDrag();
        this.syncPointer();
        this.draw();
      },
      { signal },
    );
    canvas.addEventListener(
      'lostpointercapture',
      () => {
        if (this.captured) {
          this.endDrag();
          this.syncPointer();
          this.draw();
        }
        this.captured = false;
      },
      { signal },
    );
    canvas.addEventListener(
      'pointerleave',
      () => {
        if (this.drag) return;
        this.lastPointer = null;
        if (!this.hover) return;
        this.hover = null;
        this.draw();
      },
      { signal },
    );
    canvas.addEventListener('wheel', (e) => this.onWheel(e), { passive: false, signal });
    canvas.addEventListener('contextmenu', (e) => e.preventDefault(), { signal });
    canvas.addEventListener('keydown', (e) => this.onKeyDown(e), { signal });
    this.ro = new ResizeObserver(() => {
      this.resize();
      this.draw();
    });
    this.ro.observe(canvas.parentElement ?? canvas);
    this.resize();
  }

  /** Shown by the view switch: place the window, then paint. */
  show(): void {
    // The first visit puts an empty row on the octave the editor writes in;
    // later visits keep the window where the user left it.
    this.cursorRowKey = '';
    this.anchorNext = !this.everShown;
    this.everShown = true;
    this.hover = null;
    this.lastPointer = null;
    this.selected.clear();
    this.resize();
    this.draw();
  }

  /** Drop listeners and the size observer when the view goes away. */
  dispose(): void {
    this.ro?.disconnect();
    this.ro = null;
    this.ac.abort();
  }

  /** Hidden by the view switch: drop a gesture rather than leave it half done. */
  hide(): void {
    this.endDrag();
    this.hover = null;
    this.lastPointer = null;
    this.selected.clear();
  }

  resize(): void {
    this.dpr = window.devicePixelRatio || 1;
    const w = this.canvas.clientWidth;
    const h = this.canvas.clientHeight;
    if (w === 0 || h === 0) return;
    this.canvas.width = Math.round(w * this.dpr);
    this.canvas.height = Math.round(h * this.dpr);
    this.syncSpan(w);
  }

  /* ------------------------------------------------------------- geometry */

  private get gridTop(): number {
    return CHIP_H + KEY_H;
  }

  private get pitchW(): number {
    return Math.max(1, this.canvas.clientWidth - GUTTER);
  }

  private get keyW(): number {
    return this.pitchW / Math.max(1, this.span);
  }

  private get lines(): number {
    return Math.max(1, this.host.pattern()?.lines ?? 1);
  }

  private get visibleRows(): number {
    return Math.max(1, Math.ceil((this.canvas.clientHeight - this.gridTop) / this.rowH));
  }

  private rowY(row: number): number {
    return this.gridTop + (row - this.scrollRow) * this.rowH;
  }

  /**
   * Fit as many whole octaves as read comfortably. Four octaves of 12-EDO fit
   * the same width one octave of 53-EDO does; the axis is the tuning, so the
   * span has to be a multiple of its divisions.
   */
  private syncSpan(w: number): void {
    const d = Math.max(1, this.host.song().tuning.divisions);
    const avail = Math.max(80, w - GUTTER);
    const octaves = clamp(Math.floor(avail / (MIN_KEY_W * d)), 1, 4);
    const span = d * octaves;
    if (span === this.span) return;
    // Keep the middle of the window where it was, snapped to an octave, so a
    // tuning change or a resize does not throw the music off the screen.
    const center = this.origin + this.span / 2;
    this.span = span;
    this.origin = Math.max(0, Math.round((center - span / 2) / d) * d);
  }

  /** Keep the pitch window on an octave boundary of the loaded tuning. */
  private alignOrigin(t: Tuning): void {
    const d = Math.max(1, t.divisions);
    this.origin = Math.max(0, Math.round(this.origin / d) * d);
  }

  /**
   * Move the pitch window so the cursor row's notes are in it. The pattern
   * cursor has no pitch of its own; the notes on its row are what it points
   * at, and a chord written high should not fall off the right edge.
   */
  private followPitch(force = false): void {
    const view = this.host.view();
    const key = `${view.cursor.row}:${view.cursor.track}`;
    const pat = this.host.pattern();
    const cell = pat?.rows[view.cursor.row]?.[view.cursor.track];
    const notes = cellNotes(cell);
    // Follow a moved cursor or a changed note, not every paint: a manual
    // Shift+wheel across the tuning must stay where it was put.
    const noteKey = notes.join(',');
    const moved = force || key !== this.focusKey || noteKey !== this.focusNotes;
    this.focusKey = key;
    this.focusNotes = noteKey;
    if (notes.length > 0) {
      if (moved) this.ensurePitchVisible(notes);
      return;
    }
    if (moved && force) this.anchorToOctave();
  }

  /** With nothing under the cursor, show the octave the editor writes in. */
  private anchorToOctave(): void {
    const t = this.host.song().tuning;
    const d = Math.max(1, t.divisions);
    const octaves = Math.max(1, Math.round(this.span / d));
    const octave = Math.max(0, this.host.octave());
    this.origin = Math.max(0, (octave - Math.floor((octaves - 1) / 2)) * d);
  }

  private ensurePitchVisible(degrees: readonly number[]): void {
    const notes = degrees.filter((d) => Number.isFinite(d) && d >= 0);
    if (notes.length === 0 || this.span <= 0) return;
    const t = this.host.song().tuning;
    const d = Math.max(1, t.divisions);
    const min = Math.min(...notes);
    const max = Math.max(...notes);
    if (min >= this.origin && max < this.origin + this.span) return;
    // Put the lowest note's octave at the left edge. A row is read from its
    // bass up, and the window is at least one octave wide, so the lowest voice
    // can never fall outside it; a chord wider than the window shows its bass
    // and keeps climbing off the edge, which is the honest reading.
    this.origin = Math.max(0, Math.floor(min / d) * d);
  }

  /** Keep a row in view. While playing, a jump lands it in the middle. */
  private ensureRow(row: number, center: boolean): void {
    const visible = this.visibleRows;
    const max = Math.max(0, this.lines - 1);
    const r = clamp(row, 0, max);
    if (center) {
      if (r < this.scrollRow || r >= this.scrollRow + visible) {
        this.scrollRow = clamp(r - Math.floor(visible / 2), 0, Math.max(0, this.lines - visible));
      }
      return;
    }
    if (r < this.scrollRow) this.scrollRow = r;
    else if (r >= this.scrollRow + visible) this.scrollRow = r - visible + 1;
    this.scrollRow = clamp(this.scrollRow, 0, max);
  }

  private degreeAt(x: number): number | null {
    if (this.span <= 0) return null;
    const i = Math.floor((x - GUTTER) / this.keyW);
    if (i < 0 || i >= this.span) return null;
    return this.origin + i;
  }

  private rowAt(y: number): number | null {
    if (y < this.gridTop) return null;
    const row = Math.floor((y - this.gridTop) / this.rowH) + this.scrollRow;
    if (row < 0 || row >= this.lines) return null;
    return row;
  }

  /** The pointer as a fractional row, so a resize edge can follow it smoothly. */
  private rowAtExact(y: number): number | null {
    if (y < this.gridTop) return null;
    const row = (y - this.gridTop) / this.rowH + this.scrollRow;
    if (row < 0 || row > this.lines) return null;
    return row;
  }

  private degreeX(degree: number): number {
    return GUTTER + (degree - this.origin) * this.keyW;
  }

  /** The scroll track and thumb shared by painting and pointer hit tests. */
  private scrollMetrics(h = this.canvas.clientHeight): {
    top: number;
    trackH: number;
    thumbH: number;
    travel: number;
    thumbY: number;
    max: number;
  } | null {
    if (this.lines <= this.visibleRows) return null;
    const top = this.gridTop + 3;
    const trackH = h - this.gridTop - 6;
    if (trackH <= 0) return null;
    const max = Math.max(1, this.lines - this.visibleRows);
    const thumbH = Math.min(
      trackH,
      Math.max(12, Math.round((trackH * this.visibleRows) / this.lines)),
    );
    const travel = Math.max(0, trackH - thumbH);
    const thumbY = top + Math.round(travel * (Math.min(this.scrollRow, max) / max));
    return { top, trackH, thumbH, travel, thumbY, max };
  }

  /** The scroll track under a point, or null when it is not shown or hit. */
  private scrollbarAt(x: number, y: number) {
    const w = this.canvas.clientWidth;
    const h = this.canvas.clientHeight;
    const m = this.scrollMetrics(h);
    if (!m) return null;
    if (x < w - 7 || x > w || y < m.top || y > h - 3) return null;
    return m;
  }

  /** Move the window by the pointer's travel since the scrollbar press. */
  private scrollToThumb(d: ScrollDrag, y: number): boolean {
    const row = dragScrollRow(d.startScroll, y - d.anchorY, d.travel, d.maxScroll);
    if (row === this.scrollRow) return false;
    this.scrollRow = row;
    return true;
  }

  /** The grid cell under a canvas point, or null outside the note grid. */
  private hoverAt(x: number, y: number): { row: number; track: number; degree: number } | null {
    const w = this.canvas.clientWidth;
    const h = this.canvas.clientHeight;
    if (x < 0 || y < 0 || x > w || y > h) return null;
    if (y < this.gridTop || x < GUTTER) return null;
    if (this.scrollbarAt(x, y)) return null;
    const row = this.rowAt(y);
    const degree = this.degreeAt(x);
    if (row === null || degree === null) return null;
    return { row, track: this.host.view().cursor.track, degree };
  }

  /** Refresh the hover aim and cursor icon for the last pointer position. */
  private syncPointer(): void {
    const p = this.lastPointer;
    if (!p) return;
    const { x, y } = p;
    const w = this.canvas.clientWidth;
    const h = this.canvas.clientHeight;
    if (x < 0 || y < 0 || x > w || y > h) {
      this.hover = null;
      this.canvas.style.cursor = 'crosshair';
      return;
    }
    if (y < this.gridTop) {
      this.hover = null;
      this.canvas.style.cursor = 'pointer';
      return;
    }
    if (this.scrollbarAt(x, y)) {
      this.hover = null;
      this.canvas.style.cursor = 'pointer';
      return;
    }
    this.hover = this.hoverAt(x, y);
    if (x < GUTTER) {
      this.canvas.style.cursor = 'crosshair';
      return;
    }
    const nearEdge = this.edgeBarAt(x, y) !== null;
    const overBar = nearEdge ? false : this.barAt(x, y) !== null;
    this.canvas.style.cursor = nearEdge ? 'ns-resize' : overBar ? 'grab' : 'crosshair';
  }

  /**
   * The five dark keys of this tuning, as the spiral places them: one degree
   * per piano black key, the nearest, never a run of neighbours. A tuning too
   * sparse to come within a quarter tone of one keeps four, or fewer.
   */
  private darks(t: Tuning): Set<number> {
    if (this.darkTuning === t && this.darkOffsets) return this.darkOffsets;
    const d = Math.max(1, t.divisions);
    const set = new Set<number>();
    for (const target of BLACK_CENTS) {
      let best = -1;
      let bestGap = BLACK_REACH;
      for (let off = 0; off < d; off++) {
        const gap = Math.abs(centsOf(t, off) - target);
        if (gap < bestGap) {
          bestGap = gap;
          best = off;
        }
      }
      if (best >= 0) set.add(best);
    }
    this.darkOffsets = set;
    this.darkTuning = t;
    return set;
  }

  private isDark(t: Tuning, degree: number): boolean {
    const d = Math.max(1, t.divisions);
    return this.darks(t).has(((degree % d) + d) % d);
  }

  /* -------------------------------------------------------------- drawing */

  draw(): void {
    const w = this.canvas.clientWidth;
    const h = this.canvas.clientHeight;
    if (w === 0 || h === 0) return;

    const song = this.host.song();
    const t = song.tuning;
    const pat = this.host.pattern();
    const view = this.host.view();
    const P = patternPalette();
    const css = (name: string, fallback: string): string => {
      const v = getComputedStyle(document.body).getPropertyValue(name).trim();
      return v || fallback;
    };
    const accent = css('--accent', '#f16a32');

    // A new pattern or tuning re-lays the axis. A pattern object is replaced
    // by every undo, so identity is the slot plus the tuning's values; an undo
    // of the same pattern keeps the row and pitch windows where they were.
    const tuningKey = `${t.name}|${t.divisions}|${t.type}`;
    const tuningChanged = tuningKey !== this.tuningKey;
    const patternIndex = this.host.patternIndex();
    const patternChanged = patternIndex !== this.lastPatternIndex;
    if (patternChanged || tuningChanged) {
      this.lastPattern = pat;
      this.lastPatternIndex = patternIndex;
      this.tuningKey = tuningKey;
      this.focusKey = '';
      this.focusNotes = '';
      this.cursorRowKey = '';
      this.selected.clear();
      this.anchorNext = this.anchorNext || patternChanged || tuningChanged;
      this.origin = Math.max(0, Math.round(this.origin / Math.max(1, t.divisions)) * t.divisions);
    } else if (pat !== this.lastPattern) {
      // The same slot was replaced (undo/redo). Keep the windows; the note
      // check in followPitch follows only if the cursor's notes really changed.
      // A selection may name a note that undo has just removed.
      this.selected.clear();
      this.lastPattern = pat;
    }
    this.syncSpan(w);
    const cursorRow = view.cursor.row;
    const cursorRowChanged = String(cursorRow) !== this.cursorRowKey;
    this.cursorRowKey = String(cursorRow);
    const play = view.playingRow;
    // Never let play-follow scroll under a held gesture: moving the rows
    // between pointer events made a drop land far from the pointer and the
    // ghost. Cursor-follow still runs, so an off-view drop scrolls into view.
    if (!this.drag && play !== null) {
      this.ensureRow(play, true);
    } else if (cursorRowChanged || this.anchorNext) {
      this.ensureRow(cursorRow, false);
    }
    this.scrollRow = clamp(this.scrollRow, 0, Math.max(0, this.lines - this.visibleRows));
    const forceFollow = this.anchorNext;
    this.anchorNext = false;
    this.followPitch(forceFollow);
    // Keep the hover readout, dashed empty-cell aim and cursor icon on the
    // cell really under the pointer after a wheel, zoom or play shift.
    if (!this.drag && this.lastPointer) this.syncPointer();

    const { ctx } = this;
    ctx.setTransform(this.dpr, 0, 0, this.dpr, 0, 0);
    ctx.fillStyle = P.bg;
    ctx.fillRect(0, 0, w, h);
    ctx.textBaseline = 'middle';

    const lines = this.lines;
    const first = this.scrollRow;
    const last = Math.min(lines, first + this.visibleRows);
    const kw = this.keyW;

    // Rows first: the tracker's beat bands still orient the eye when pitch is
    // across instead of down.
    for (let row = first; row <= last; row++) {
      const y = this.rowY(row);
      if (row < lines) {
        let bg = P.bg;
        if (row % 16 === 0) bg = P.row16;
        else if (row % 4 === 0) bg = P.row4;
        ctx.fillStyle = bg;
        ctx.fillRect(0, y, w, this.rowH);
      }
      if (row % 4 === 0) {
        ctx.fillStyle = P.sep;
        ctx.fillRect(0, y, w, 1);
      }
      if (row % 16 === 0) {
        ctx.fillStyle = P.grid;
        ctx.fillRect(0, y, w, 1);
      }
    }

    // The black-key columns carry the keyboard's shape down the grid, so a
    // pitch can be found without reading its name.
    ctx.save();
    ctx.beginPath();
    ctx.rect(GUTTER, this.gridTop, w - GUTTER, h - this.gridTop);
    ctx.clip();
    for (let i = 0; i < this.span; i++) {
      const degree = this.origin + i;
      if (!this.isDark(t, degree)) continue;
      ctx.fillStyle = 'rgba(0,0,0,0.14)';
      ctx.fillRect(GUTTER + i * kw, this.gridTop, kw, h - this.gridTop);
    }
    ctx.restore();

    // Pitch grid: one line per degree, heavier at an octave, so the tuning's
    // period is the strongest division on the page.
    for (let i = 0; i <= this.span; i++) {
      const degree = this.origin + i;
      const x = GUTTER + i * kw;
      const root = degree % Math.max(1, t.divisions) === 0;
      ctx.fillStyle = root ? P.cursor : P.grid;
      ctx.globalAlpha = root ? 0.5 : 0.55;
      ctx.fillRect(Math.round(x), this.gridTop, root ? 1.5 : 1, h - this.gridTop);
      ctx.globalAlpha = 1;
    }

    // The cursor's own row, then the transport's, as bands under the notes.
    const cursor = view.cursor.row;
    if (cursor >= first && cursor < last) {
      ctx.fillStyle = P.cursorBg;
      ctx.globalAlpha = 0.9;
      ctx.fillRect(GUTTER, this.rowY(cursor), w - GUTTER, this.rowH);
      ctx.globalAlpha = 1;
    }
    if (play !== null && play >= first && play < last + 1) {
      ctx.fillStyle = P.playBg;
      ctx.globalAlpha = 0.22;
      ctx.fillRect(GUTTER, this.rowY(play), w - GUTTER, this.rowH);
      ctx.globalAlpha = 1;
    }

    const bars = this.bars(pat);
    const barHeight = (bar: Bar): { y0: number; y1: number; x: number } => {
      const top = Math.max(bar.start, first);
      const bottom = Math.min(bar.end, last + 1);
      const y0 = Math.max(this.gridTop, this.rowY(top));
      const y1 = Math.min(h, this.rowY(bottom));
      return { y0, y1, x: this.degreeX(bar.degree) };
    };
    const paint = (bar: Bar, active: boolean): void => {
      const { y0, y1, x } = barHeight(bar);
      if (y1 - y0 < 1 || x + kw < GUTTER || x > w) return;
      const bx = Math.max(GUTTER, x) + 1;
      const bw = Math.max(2, Math.min(x + kw, w) - bx - 1);
      const bh = Math.max(2, y1 - y0 - 1);
      ctx.save();
      if (active) {
        // The play-row pair is the one the palette guarantees to contrast:
        // a strong fill with a foreground chosen to sit on it. A bar filled
        // with the cursor colour would disappear into a light theme.
        ctx.fillStyle = P.playBg;
      } else {
        // Context, not the melody: quiet, but enough to line a bass up with a
        // lead on the same row.
        ctx.globalAlpha = 0.22;
        ctx.fillStyle = P.inst;
      }
      this.roundRect(bx, y0 + 0.5, bw, bh, Math.min(3, bw / 2, bh / 2));
      ctx.fill();
      ctx.globalAlpha = 1;
      // The head says where the note starts; the body fading down its length is
      // the duration, the way Radium's blocks read at a glance.
      if (active && bh > 3) {
        ctx.fillStyle = 'rgba(255,255,255,0.38)';
        ctx.fillRect(bx + 1, y0 + 1, bw - 2, 2);
        const fade = ctx.createLinearGradient(0, y0 + 2, 0, y1);
        fade.addColorStop(0, 'rgba(0,0,0,0)');
        fade.addColorStop(1, 'rgba(0,0,0,0.34)');
        ctx.fillStyle = fade;
        ctx.fillRect(bx + 1, y0 + 2, bw - 2, bh - 3);
        // Both time edges are handles: the top moves the note head (its event
        // row and micro-start), the bottom writes its gate. The line is the
        // affordance; the hit zone is a few pixels wide around it.
        ctx.fillStyle = 'rgba(255,255,255,0.72)';
        ctx.fillRect(bx + 2, y0 + 1.5, Math.max(2, bw - 4), 1.5);
        ctx.fillRect(bx + 2, y1 - 3, Math.max(2, bw - 4), 1.5);
      } else if (active) {
        // A one-tick gate is only a few pixels tall. Draw its marks on the
        // actual edges so the affordance agrees with the small hit band.
        ctx.fillStyle = 'rgba(255,255,255,0.72)';
        ctx.fillRect(bx + 2, y0, Math.max(2, bw - 4), 1);
        ctx.fillRect(bx + 2, y1 - 1, Math.max(2, bw - 4), 1);
      }
      ctx.restore();
      // The pitch at the note's head, as Radium labels its bars. A one-row note
      // is still tall enough to carry it at the default row height.
      // A narrow bar carries its step alone; the full name needs the width of
      // a one-octave tuning's column. The octave stays in the corner readout.
      const d = Math.max(1, t.divisions);
      const step = ((bar.degree % d) + d) % d;
      const stepText = String(step).padStart(String(d - 1).length, '0');
      const compact = bw < 20;
      const need = compact ? 12 : 18;
      if (active && bar.start >= first && bw >= need && bh >= 11) {
        ctx.font = `${compact ? 7 : bw >= 30 ? 9 : 8}px ${MONO}`;
        ctx.fillStyle = P.playFg;
        ctx.textAlign = 'center';
        ctx.save();
        ctx.beginPath();
        ctx.rect(bx, y0 + 1, bw, bh - 2);
        ctx.clip();
        ctx.fillText(compact ? stepText : this.host.primaryNoteLabel(bar.degree), bx + bw / 2, y0 + 7);
        ctx.restore();
      }
    };

    // The other tracks are context: their notes are drawn faintly behind the
    // track being edited, so a bass and a lead can be lined up without one
    // hiding the other.
    for (const bar of bars) if (bar.track !== view.cursor.track) paint(bar, false);
    for (const bar of bars) if (bar.track === view.cursor.track) paint(bar, true);

    // The draw preview shows the new note before the release, so the length
    // follows the pointer instead of appearing only after the write.
    if (this.drag?.kind === 'draw') {
      const d = this.drag;
      const x = Math.max(GUTTER, this.degreeX(d.degree)) + 1;
      const y0 = Math.max(this.gridTop, this.rowY(d.start));
      const y1 = Math.min(h, this.rowY(d.end));
      if (y1 - y0 >= 1) {
        ctx.save();
        ctx.beginPath();
        ctx.rect(GUTTER, this.gridTop, w - GUTTER, h - this.gridTop);
        ctx.clip();
        ctx.strokeStyle = P.cursor;
        ctx.lineWidth = 2;
        ctx.setLineDash([4, 3]);
        this.roundRect(x + 0.5, y0 + 0.5, Math.max(2, Math.min(kw - 2, w - x)), Math.max(2, y1 - y0 - 1), 3);
        ctx.stroke();
        ctx.setLineDash([]);
        ctx.restore();
      }
    }

    // The resize preview follows the pointer before the gate is written, so a
    // dragged edge reads as a length edit rather than a bar that snaps later.
    if (this.drag?.kind === 'resize' && this.drag.moved) {
      const d = this.drag;
      const x = Math.max(GUTTER, this.degreeX(d.degree)) + 1;
      const y0 = Math.max(this.gridTop, this.rowY(d.start));
      const y1 = Math.min(h, this.rowY(d.end));
      if (y1 - y0 >= 1) {
        ctx.save();
        ctx.beginPath();
        ctx.rect(GUTTER, this.gridTop, w - GUTTER, h - this.gridTop);
        ctx.clip();
        ctx.strokeStyle = P.cursor;
        ctx.lineWidth = 2;
        ctx.setLineDash([4, 3]);
        this.roundRect(x + 0.5, y0 + 0.5, Math.max(2, Math.min(kw - 2, w - x)), Math.max(2, y1 - y0 - 1), 3);
        ctx.stroke();
        ctx.setLineDash([]);
        ctx.restore();
      }
    }

    // A dashed ring, not a fill, so a selected bar still reads as a bar. The
    // selection is the active track's only; the ghosts stay context.
    if (this.selected.size > 0) {
      ctx.save();
      ctx.strokeStyle = P.cursor;
      ctx.lineWidth = 2;
      ctx.setLineDash([3, 2]);
      for (const bar of bars) {
        if (!this.selected.has(this.noteKey(bar.row, bar.track, bar.degree))) continue;
        const { y0, y1, x } = barHeight(bar);
        if (y1 - y0 < 1 || x + kw < GUTTER || x > w) continue;
        const bx = Math.max(GUTTER, x) + 1;
        const bw2 = Math.max(2, Math.min(x + kw, w) - bx - 1);
        ctx.strokeRect(bx - 0.5, y0 + 0.5, bw2 + 1, Math.max(2, y1 - y0 - 1));
      }
      ctx.restore();
    }

    // Frames: every voice sounding on the cursor's row, and the bar under the
    // pointer, outlined so the note the next edit touches is unmistakable.
    ctx.save();
    ctx.beginPath();
    ctx.rect(GUTTER, this.gridTop, w - GUTTER, h - this.gridTop);
    ctx.clip();
    for (const bar of bars) {
      if (bar.track !== view.cursor.track) continue;
      const { y0, y1, x } = barHeight(bar);
      if (y1 - y0 < 1 || x + kw < GUTTER) continue;
      const onCursorRow = bar.start <= cursor && cursor < bar.end;
      const hovered =
        this.hover !== null && this.hover.degree === bar.degree && this.hover.row >= bar.start && this.hover.row < bar.end;
      if (!onCursorRow && !hovered) continue;
      const bx = Math.max(GUTTER, x) + 0.5;
      const bw = Math.max(2, Math.min(x + kw, w) - bx - 1);
      ctx.strokeStyle = P.playFg;
      ctx.lineWidth = hovered ? 2 : 1;
      this.roundRect(bx, y0 + 0.5, bw, Math.max(2, y1 - y0 - 1), 3);
      ctx.stroke();
    }
    // An empty cell under the pointer gets the same aim, at cell size.
    if (this.hover && !this.drag) {
      const overBar = bars.some(
        (b) =>
          b.track === view.cursor.track &&
          b.degree === this.hover!.degree &&
          this.hover!.row >= b.start &&
          this.hover!.row < b.end,
      );
      if (!overBar) {
        const x = this.degreeX(this.hover.degree);
        if (x + kw > GUTTER && x < w) {
          ctx.strokeStyle = P.cursor;
          ctx.globalAlpha = 0.7;
          ctx.setLineDash([2, 2]);
          ctx.strokeRect(
            Math.max(GUTTER, x) + 0.5,
            this.rowY(this.hover.row) + 0.5,
            Math.max(1, Math.min(x + kw, w) - Math.max(GUTTER, x) - 1),
            this.rowH - 1,
          );
          ctx.setLineDash([]);
          ctx.globalAlpha = 1;
        }
      }
    }
    ctx.restore();

    // A dragged note: the bar stays where it is until the drop, and a ghost
    // shows the pitch, row and real length it will take, including a carried
    // explicit gate or the destination cell's own timing.
    if (this.drag?.kind === 'move' && this.drag.moved) {
      const d = this.drag;
      const x = this.degreeX(d.toDegree);
      const y0 = this.rowY(d.toRow);
      // Moving a bar keeps its length: the drop becomes an explicit gate of the
      // source bar's size, clamped to the pattern end from the destination's
      // own start and swing. A voice dropped into a free chord cell instead
      // shares that chord cell's end. Project the same move the model will
      // apply so the ghost cannot disagree with the drop.
      const projected = pat
        ? projectMove(
            pat,
            song,
            { row: d.fromRow, track: d.track, degree: d.degree },
            { row: d.toRow, track: d.track, degree: d.toDegree },
          )
        : null;
      const end = projected?.end ?? Math.min(pat?.lines ?? d.toRow + d.length, d.toRow + d.length);
      const height = Math.max(1, Math.min(end, last + 1) - d.toRow) * this.rowH;
      ctx.save();
      ctx.beginPath();
      ctx.rect(GUTTER, this.gridTop, w - GUTTER, h - this.gridTop);
      ctx.clip();
      ctx.strokeStyle = P.cursor;
      ctx.lineWidth = 2;
      ctx.setLineDash([4, 3]);
      this.roundRect(Math.max(GUTTER, x) + 1, Math.max(this.gridTop, y0) + 0.5, Math.max(2, kw - 2), Math.max(2, height - 1), 3);
      ctx.stroke();
      ctx.setLineDash([]);
      ctx.restore();
    }

    if (play !== null && play >= first && play < last) {
      ctx.fillStyle = P.cursor;
      ctx.fillRect(GUTTER, this.rowY(play), w - GUTTER, 1.5);
    }

    this.paintScroll(P, w, h);
    this.paintGutter(P, t, pat, accent, h, first, last);
    this.paintKeyboard(P, t, w);
    this.paintChips(P, song, view.cursor.track, w);
    this.paintCorner(P, accent, t, pat, view.cursor.track);
  }

  /** A thin position mark when the pattern is taller than the window. */
  private paintScroll(P: ReturnType<typeof patternPalette>, w: number, h: number): void {
    const m = this.scrollMetrics(h);
    if (!m) return;
    const { ctx } = this;
    ctx.fillStyle = P.grid;
    ctx.globalAlpha = 0.35;
    ctx.fillRect(w - 3, m.top, 2, m.trackH);
    ctx.fillStyle = P.cursor;
    ctx.globalAlpha = 0.8;
    ctx.fillRect(w - 3, m.thumbY, 2, m.thumbH);
    ctx.globalAlpha = 1;
  }

  /** Row numbers and the chord each row spells, in the pattern's order. */
  private paintGutter(
    P: ReturnType<typeof patternPalette>,
    t: Tuning,
    pat: Pattern | null,
    accent: string,
    h: number,
    first: number,
    last: number,
  ): void {
    const { ctx } = this;
    ctx.fillStyle = P.grid;
    ctx.fillRect(GUTTER - 1, 0, 1, h);
    const view = this.host.view();

    for (let row = first; row < last; row++) {
      const y = this.rowY(row);
      if (row >= this.lines) break;
      const cellNotesHere = pat?.rows[row];
      ctx.font = `11px ${MONO}`;
      ctx.textAlign = 'right';
      ctx.fillStyle =
        row === view.cursor.row
          ? P.cursor
          : row === view.playingRow
            ? P.cursor
            : row % 4 === 0
              ? P.num4
              : P.num;
      ctx.fillText(String(row).padStart(3, ' '), 34, y + this.rowH / 2);
      if (!cellNotesHere) continue;
      const chord = this.rowChord(t, cellNotesHere);
      if (!chord) continue;
      ctx.font = '9px ' + MONO;
      ctx.textAlign = 'left';
      ctx.fillStyle = accent;
      ctx.globalAlpha = chord.exact ? 0.95 : 0.6;
      const label = ` ${chord.exact ? '' : '\u2248'}${chord.name}`;
      ctx.fillText(this.fit(label, 46), 36, y + this.rowH / 2);
      ctx.globalAlpha = 1;
    }
  }

  /** The row's shape across every track and voice, as the chord strip reads it. */
  private rowChord(t: Tuning, cells: ReadonlyArray<Cell | undefined>): RowChord | null {
    const notes: number[] = [];
    for (const cell of cells) {
      for (const note of cellNotes(cell)) if (!notes.includes(note)) notes.push(note);
    }
    return notes.length >= 2 ? rowChord(t, notes) : null;
  }

  private paintKeyboard(P: ReturnType<typeof patternPalette>, t: Tuning, w: number): void {
    const { ctx } = this;
    const kw = this.keyW;
    ctx.fillStyle = P.row16;
    ctx.fillRect(0, CHIP_H, w, KEY_H);
    for (let i = 0; i < this.span; i++) {
      const degree = this.origin + i;
      const x = GUTTER + i * kw;
      if (x > w) break;
      const dark = this.isDark(t, degree);
      const root = degree % Math.max(1, t.divisions) === 0;
      const bw = Math.max(1, Math.min(kw, w - x));
      // Every degree is a white key first; a dark degree is a shorter key laid
      // on top, inset so the white key still shows at its sides, the way a
      // black key sits between its neighbours rather than covering one.
      ctx.fillStyle = IVORY;
      ctx.fillRect(x, CHIP_H, bw, KEY_H);
      if (dark) {
        const inset = Math.min(2.5, Math.max(1, kw * 0.1));
        const keyW = Math.max(2, bw - inset * 2);
        ctx.fillStyle = EBONY;
        this.roundRect(x + inset, CHIP_H, keyW, KEY_H * 0.64, 2);
        ctx.fill();
        ctx.fillStyle = 'rgba(255,255,255,0.12)';
        ctx.fillRect(x + inset, CHIP_H, keyW, 1);
        ctx.fillStyle = 'rgba(0,0,0,0.45)';
        ctx.fillRect(x + inset, CHIP_H + Math.round(KEY_H * 0.64), keyW, 1);
      }
      ctx.fillStyle = 'rgba(0,0,0,0.32)';
      ctx.fillRect(Math.round(x), CHIP_H, 1, KEY_H);
      if (root) {
        // The keyboard is ivory in every theme, so its mark is a dark ink
        // rather than an accent that may be paler than the key.
        ctx.fillStyle = '#2c2c30';
        ctx.fillRect(x, CHIP_H + KEY_H - 3, Math.max(1, bw - 1), 3);
      }
      const d = Math.max(1, t.divisions);
      const step = ((degree % d) + d) % d;
      const stepText = String(step).padStart(String(d - 1).length, '0');
      // At a readable width every key is named — the full name on an octave
      // root in a microtonal tuning, every note name in 12-EDO. When a whole
      // octave must fit a narrow strip (53-EDO), the compact step goes on every
      // key that can carry it and the full name is left to the corner readout.
      const compact = kw < 20;
      if (compact && kw < 11) continue;
      const named = t.type === 'edo' && d === 12;
      const label = compact ? stepText : named || root ? noteName(t, degree) : stepText;
      const size = compact ? Math.max(6, Math.min(8, Math.floor(kw * 0.55))) : kw >= 30 ? 9 : 8;
      ctx.font = `${root ? 'bold ' : ''}${size}px ${MONO}`;
      ctx.textAlign = 'center';
      ctx.fillStyle = dark ? '#d8d3c8' : root ? '#111114' : '#45443f';
      ctx.save();
      ctx.beginPath();
      ctx.rect(x, CHIP_H, bw, KEY_H);
      ctx.clip();
      ctx.fillText(label, x + bw / 2, CHIP_H + (dark ? KEY_H * 0.64 - 7 : KEY_H - 8));
      ctx.restore();
    }
    ctx.fillStyle = P.grid;
    ctx.fillRect(0, CHIP_H + KEY_H - 1, w, 1);
  }

  /** The track chips: one click picks the track the roll edits. */
  private paintChips(P: ReturnType<typeof patternPalette>, song: Song, active: number, w: number): void {
    const { ctx } = this;
    ctx.fillStyle = P.row16;
    ctx.fillRect(0, 0, w, CHIP_H);
    ctx.fillStyle = P.grid;
    ctx.fillRect(0, CHIP_H - 1, w, 1);
    const tracks = song.tracks;
    const gap = 4;
    const count = Math.max(1, tracks.length);
    const chipW = Math.max(18, (w - gap * (count + 1)) / count);
    this.chips = [];
    let x = gap;
    for (let i = 0; i < tracks.length; i++) {
      if (x + chipW > w) break;
      const track = tracks[i]!;
      const on = i === active;
      ctx.fillStyle = on ? P.playBg : P.row4;
      this.roundRect(x, 3, chipW, CHIP_H - 8, 4);
      ctx.fill();
      if (!on) {
        ctx.strokeStyle = P.sep;
        ctx.lineWidth = 1;
        this.roundRect(x + 0.5, 3.5, chipW - 1, CHIP_H - 9, 4);
        ctx.stroke();
      }
      const muted = track.mute || track.gain <= 0.001;
      ctx.globalAlpha = muted ? 0.55 : 1;
      ctx.fillStyle = on ? P.playFg : P.num4;
      ctx.font = `10px ${MONO}`;
      ctx.textAlign = 'left';
      const label = chipW > 54 ? `${trackNum(i)} ${track.name}` : trackNum(i);
      ctx.fillText(this.fit(label, chipW - 12), x + 6, CHIP_H / 2 - 1);
      ctx.globalAlpha = 1;
      if (track.solo && chipW > 70) {
        ctx.fillStyle = on ? P.playFg : P.inst;
        ctx.font = `bold 8px ${MONO}`;
        ctx.textAlign = 'right';
        ctx.fillText('S', x + chipW - 6, CHIP_H / 2 - 1);
      } else if (muted && chipW > 70) {
        ctx.fillStyle = on ? P.playFg : P.cut;
        ctx.font = `bold 8px ${MONO}`;
        ctx.textAlign = 'right';
        ctx.fillText('M', x + chipW - 6, CHIP_H / 2 - 1);
      }
      this.chips.push({ track: i, x, w: chipW });
      x += chipW + gap;
    }
  }

  /** The corner readout: the pitch under the pointer, or the pattern's name. */
  private paintCorner(
    P: ReturnType<typeof patternPalette>,
    accent: string,
    t: Tuning,
    pat: Pattern | null,
    active: number,
  ): void {
    const dim = getComputedStyle(document.body).getPropertyValue('--dim').trim() || '#888';
    const { ctx } = this;
    ctx.fillStyle = P.row16;
    ctx.fillRect(0, CHIP_H, GUTTER, KEY_H);
    ctx.fillStyle = P.grid;
    ctx.fillRect(0, CHIP_H, GUTTER, 1);
    ctx.fillRect(GUTTER - 1, CHIP_H, 1, KEY_H);
    if (this.hover) {
      ctx.textAlign = 'left';
      ctx.fillStyle = P.note;
      ctx.font = `bold 11px ${MONO}`;
      ctx.fillText(this.host.primaryNoteLabel(this.hover.degree), 7, CHIP_H + 11);
      ctx.fillStyle = dim;
      ctx.font = `8px ${MONO}`;
      const cents = centsOf(t, this.hover.degree);
      ctx.fillText(
        `row ${this.hover.row} \u00b7 ${cents >= 0 ? '+' : '\u2212'}${Math.abs(cents).toFixed(0)}\u00a2`,
        7,
        CHIP_H + 23,
      );
    } else {
      ctx.textAlign = 'left';
      ctx.fillStyle = accent;
      ctx.font = `bold 9px ${MONO}`;
      ctx.fillText('SCROLL', 7, CHIP_H + 10);
      ctx.fillStyle = dim;
      ctx.font = `8px ${MONO}`;
      const name = pat?.name || 'no pattern';
      ctx.fillText(this.fit(`${trackNum(active)} ${name}`, GUTTER - 14), 7, CHIP_H + 22);
    }
  }

  /** Truncate to a pixel width, with an ellipsis. */
  private fit(text: string, max: number): string {
    const { ctx } = this;
    if (max <= 0) return '';
    if (ctx.measureText(text).width <= max) return text;
    let s = text;
    while (s.length > 1 && ctx.measureText(`${s}\u2026`).width > max) s = s.slice(0, -1);
    return `${s}\u2026`;
  }

  private roundRect(x: number, y: number, w: number, h: number, radius: number): void {
    const { ctx } = this;
    const r = Math.max(0, Math.min(radius, w / 2, h / 2));
    ctx.beginPath();
    ctx.moveTo(x + r, y);
    ctx.lineTo(x + w - r, y);
    ctx.arcTo(x + w, y, x + w, y + r, r);
    ctx.lineTo(x + w, y + h - r);
    ctx.arcTo(x + w, y + h, x + w - r, y + h, r);
    ctx.lineTo(x + r, y + h);
    ctx.arcTo(x, y + h, x, y + h - r, r);
    ctx.lineTo(x, y + r);
    ctx.arcTo(x, y, x + r, y, r);
    ctx.closePath();
  }

  /* --------------------------------------------------------------- notes */

  /**
   * Every sounding bar in and above the window. A tracker note lasts until the
   * next event on its track, so its length is read from the cells rather than
   * stored; a gate (note off, note cut) ends it exactly as the engine does.
   */
  private bars(pat: Pattern | null): Bar[] {
    if (!pat) return [];
    const song = this.host.song();
    const tracks = song.tracks.length;
    const first = this.scrollRow;
    const last = Math.min(pat.lines, first + this.visibleRows + 1);
    const out: Bar[] = [];
    const rows = pat.rows;
    const notesAt = (row: number, track: number): number[] => cellNotes(rows[row]?.[track]);
    const speed = Math.max(1, song.speed);

    for (let track = 0; track < tracks; track++) {
      // A note that began before the window may still be sounding at its top.
      let start = -1;
      for (let r = first; r >= 0; r--) {
        const cell = rows[r]?.[track];
        if (!cell) continue;
        if (cell.note !== null && cell.note < 0) break;
        if (notesAt(r, track).length > 0) {
          start = r;
          break;
        }
      }
      if (start < 0) start = first;
      for (let r = start; r < last; r++) {
        const cell = rows[r]?.[track];
        const notes = notesAt(r, track);
        if (!cell || notes.length === 0) continue;
        const startAt = startOfRow(pat, track, r, speed, song);
        const end = barEndAt(pat, track, r, song);
        if (end <= first) continue;
        for (const degree of notes) {
          out.push({ track, degree, row: r, start: startAt, end });
        }
      }
    }
    return out;
  }

  /** Earliest row a note head may move to: just after the previous event on
   *  this track. Moving it before that event would turn the old note into a
   *  shorter one and leave two attacks out of order. */
  private startRowFloor(pat: Pattern | null, row: number, track: number): number {
    if (!pat) return row;
    for (let r = row - 1; r >= 0; r--) {
      const cell = pat.rows[r]?.[track];
      if (cell && cell.note !== null) return r + 1;
    }
    return 0;
  }

  /** The next row on this track that starts an event, or the pattern end. */
  private nextEventRow(pat: Pattern | null, row: number, track: number): number {
    if (!pat) return row + 1;
    for (let r = row + 1; r < pat.lines; r++) {
      const cell = pat.rows[r]?.[track];
      if (cell && cell.note !== null) return r;
    }
    return pat.lines;
  }

  /**
   * Notes in a drop's destination that a full cell would replace unseen. A
   * free polyphonic cell takes the moved voice alongside them, and the source
   * cell keeps its other voices, so neither of those is a replacement.
   */
  private hiddenDrop(d: MoveDrag, to: { row: number; track: number; degree: number }): number[] {
    if (to.row === d.fromRow && to.track === d.track) return [];
    const target = cellNotes(this.host.pattern()?.rows[to.row]?.[to.track]);
    if (target.length === 0 || target.includes(to.degree)) return [];
    const voices = trackVoices(this.host.song().tracks[to.track]);
    if (target.length < voices) return [];
    return target.filter((n) => n < this.origin || n >= this.origin + this.span);
  }

  /** The active track's bar under a point, or null.
   *
   * The row is deliberately fractional: a cell's `at` and `len` make bars that
   * begin and end between rows, so rounding the pointer to the cell row would
   * make the head of a micro-timed note (and every one-tick note) unclickable.
   */
  private barAt(x: number, y: number, knownBars?: Bar[]): Bar | null {
    const pat = this.host.pattern();
    const row = this.rowAtExact(y);
    const degree = this.degreeAt(x);
    if (!pat || row === null || degree === null) return null;
    const track = this.host.view().cursor.track;
    return barAtPoint(knownBars ?? this.bars(pat), track, degree, row);
  }

  /**
   * A bar whose time edge is under the point. This is separate from `barAt`:
   * the end row is exclusive for occupancy (a click there can write the next
   * note), but the visible endpoint still has to be grabbable as the tail.
   */
  private edgeBarAt(x: number, y: number): { bar: Bar; edge: 'start' | 'end' } | null {
    const pat = this.host.pattern();
    const degree = this.degreeAt(x);
    if (!pat || degree === null) return null;
    const track = this.host.view().cursor.track;
    // When one bar ends on the row the next begins, both edges sit under the
    // same pixel. The bar whose body is under the pointer owns that shared
    // boundary; otherwise the upper bar's tail always won and the lower bar's
    // head could never be dragged.
    const bars = this.bars(pat);
    const under = this.barAt(x, y, bars);
    if (under) {
      // The bar whose body is under the pointer owns its own edges. A hidden
      // end edge inside another bar must not become a resize target.
      const edge = this.edgeAt(under, y);
      return edge ? { bar: under, edge } : null;
    }
    let fallback: { bar: Bar; edge: 'start' | 'end' } | null = null;
    for (const bar of bars) {
      if (bar.track !== track || bar.degree !== degree) continue;
      const edge = this.edgeAt(bar, y);
      if (edge) {
        fallback ??= { bar, edge };
        break;
      }
    }
    return fallback;
  }

  /**
   * Which time edge of `bar` the pointer is over, if any. The reach shrinks
   * with short bars so a low zoom or a one-tick gate still leaves a middle to
   * grab for moving it.
   */
  private edgeAt(bar: Bar, y: number): 'start' | 'end' | null {
    const row = this.rowAtExact(y);
    if (row === null) return null;
    return timeEdgeAt(bar, row, this.rowH);
  }

  private chipAt(x: number, y: number): Chip | null {
    if (y >= CHIP_H) return null;
    return this.chips.find((c) => x >= c.x && x < c.x + c.w) ?? null;
  }

  private noteKey(row: number, track: number, degree: number): string {
    return `${track}:${row}:${degree}`;
  }

  private selectedNotes(): Array<{ row: number; track: number; degree: number }> {
    return [...this.selected].map((key) => {
      const [track, row, degree] = key.split(':').map(Number);
      return { track: track!, row: row!, degree: degree! };
    });
  }

  private selectionStatus(): void {
    const n = this.selected.size;
    this.host.status(
      n
        ? `${n} note${n === 1 ? '' : 's'} selected — Del erases · ⌥↑/↓ transposes`
        : 'Selection cleared',
    );
  }

  /** Say what a write added, and when it had to raise the track's voice limit. */
  private announceAdded(
    row: number,
    track: number,
    degree: number,
    notesBefore: number,
    voicesBefore: number,
    held = false,
    gate?: number,
  ): void {
    const cell = this.host.pattern()?.rows[row]?.[track];
    const notes = cellNotes(cell);
    if (notes.length <= notesBefore) return;
    const song = this.host.song();
    const voicesAfter = trackVoices(song.tracks[track]);
    const note = noteName(song.tuning, degree);
    const inst = Number.isInteger(cell?.inst) ? song.instruments[cell!.inst!] : undefined;
    const mono = notes.length > 1 && inst?.mono;
    const voices =
      voicesAfter > voicesBefore ? ` · track now plays ${voicesAfter} voices` : '';
    const warning = mono ? ` · ${inst!.name} is mono, so only one note sounds` : '';
    const heldText = held ? ' · held the notes above' : '';
    const gateText = gate === undefined ? '' : ` · gate ${gate} tick${gate === 1 ? '' : 's'}`;
    this.host.status(`Added ${note} at row ${row}${gateText}${voices}${warning}${heldText} — ⌘Z to undo`);
  }

  /**
   * Write an attack on a sounding bar's pitch at a row below its head: the
   * modifier click. A same-pitch attack retriggers a single-note bar, so an
   * explicit gate from an earlier hold is trimmed to the new attack's start
   * first. A chord cell shares one gate across its voices, so attacking one
   * voice keeps the whole chord bar at its current end instead of shortening
   * the other voices with it.
   */
  private addAttack(bar: Bar, row: number): void {
    const pat = this.host.pattern();
    const song = this.host.song();
    const cell = pat?.rows[row]?.[bar.track];
    if (!pat || !cell || row <= bar.row) return;
    if (cellNotes(cell).includes(bar.degree)) {
      this.host.status(`${noteName(song.tuning, bar.degree)} already sounds at row ${row}`);
      return;
    }
    const notesBefore = cellNotes(cell).length;
    const voicesBefore = trackVoices(song.tracks[bar.track]);
    const source = pat.rows[bar.row]?.[bar.track];
    const chord = cellNotes(source).length > 1;
    const pin = chord
      ? barGateAt(pat, bar.track, bar.row, song)
      : retriggerGate(pat, bar.track, bar.row, row, song);
    // An intermediate note between the bar and the new attack keeps its end:
    // the attack is a new event and would otherwise shorten that note.
    const extraRaw = notesBefore === 0 ? gateBeforeRow(pat, bar.track, row, song, bar.row) : null;
    const extra = extraRaw && extraRaw.row > bar.row ? extraRaw : null;
    const restores: Array<() => void> = [];
    if (pin && source) restores.push(pinGate(source, pin.len));
    const extraCell = extra ? pat.rows[extra.row]?.[bar.track] : undefined;
    if (extra && extraCell) restores.push(pinGate(extraCell, extra.len));
    const restore = (): void => {
      for (const undo of restores.reverse()) undo();
    };
    if (!this.host.write(row, bar.track, bar.degree)) {
      restore();
      this.host.status('That cell already holds the most notes it can');
      return;
    }
    this.host.placeCursor(row, bar.track);
    this.host.audition(bar.degree);
    this.ensurePitchVisible([bar.degree]);
    this.announceAdded(
      row,
      bar.track,
      bar.degree,
      notesBefore,
      voicesBefore,
      (chord && pin !== null) || extra !== null,
    );
  }

  /** Commit the note a draw gesture drafted, with the gate the drag drew. */
  private finishDraw(drag: DrawDrag): void {
    const pat = this.host.pattern();
    if (!pat) return;
    const song = this.host.song();
    const speed = Math.max(1, song.speed);
    const len =
      drag.moved && Math.abs(drag.end - drag.baseEnd) > 0.001
        ? Math.max(1, Math.round((drag.end - drag.start) * speed))
        : undefined;
    const cell = pat.rows[drag.row]?.[drag.track];
    const notesBefore = cellNotes(cell).length;
    const voicesBefore = trackVoices(song.tracks[drag.track]);
    // A new note on another pitch is a new voice, not a shorter version of the
    // note above it. Hold the sounding cell at its current end first; if the
    // write refuses, put its old gate back so the click changes nothing.
    const held = gateBeforeAdd(pat, drag.track, drag.row, song);
    const heldCell = held ? pat.rows[held.row]?.[drag.track] : undefined;
    const restore = held && heldCell ? pinGate(heldCell, held.len) : null;
    this.host.placeCursor(drag.row, drag.track);
    // The write raises the track's voice limit for the held notes and the new
    // note together, and its undo snapshot carries the old limit back.
    const wrote = this.host.write(drag.row, drag.track, drag.degree, len);
    const added = cellNotes(pat.rows[drag.row]?.[drag.track]).length > notesBefore;
    if (wrote && added) {
      this.host.audition(drag.degree);
      this.ensurePitchVisible([drag.degree]);
      this.announceAdded(drag.row, drag.track, drag.degree, notesBefore, voicesBefore, held !== null, len);
      return;
    }
    // The write added nothing, so the hold it was paired with must not stay.
    restore?.();
    if (!wrote) this.host.status('That cell already holds the most notes it can');
  }

  /** Delete and Alt+arrow belong to the selection, not the hidden grid. */
  private onKeyDown(e: KeyboardEvent): void {
    if (this.selected.size === 0) return;
    if (e.key === 'Delete' || e.key === 'Backspace') {
      e.preventDefault();
      e.stopPropagation();
      const n = this.host.eraseMany(this.selectedNotes());
      this.selected.clear();
      this.host.status(
        n
          ? `Erased ${n} selected note${n === 1 ? '' : 's'} — ⌘Z to undo`
          : 'Nothing to erase in the selection',
      );
      this.draw();
      return;
    }
    if (e.altKey && (e.key === 'ArrowUp' || e.key === 'ArrowDown')) {
      e.preventDefault();
      e.stopPropagation();
      const d = Math.max(1, this.host.song().tuning.divisions);
      const delta = (e.key === 'ArrowUp' ? 1 : -1) * (e.shiftKey ? d : 1);
      const n = this.host.transposeMany(this.selectedNotes(), delta);
      this.selected.clear();
      this.host.status(
        n
          ? `Transposed ${n} selected note${n === 1 ? '' : 's'} ${delta > 0 ? '+' : ''}${delta} — ⌘Z to undo`
          : `No selected note can move ${delta > 0 ? 'up' : 'down'} at the tuning's edge`,
      );
      this.draw();
    }
  }

  /* ------------------------------------------------------------- gestures */

  private onPointerDown(e: PointerEvent): void {
    const rect = this.canvas.getBoundingClientRect();
    const x = e.clientX - rect.left;
    const y = e.clientY - rect.top;
    this.canvas.focus({ preventScroll: true });
    this.lastPointer = { x, y };
    // A second pointer during a held gesture (another touch or mouse button)
    // belongs to that gesture; it must not replace the drag underneath it.
    if (this.drag) return;
    if (y < CHIP_H) {
      const chip = this.chipAt(x, y);
      if (chip) {
        const view = this.host.view();
        this.host.placeCursor(view.cursor.row, chip.track);
        this.focusKey = '';
        this.selected.clear();
        this.draw();
      }
      return;
    }
    if (y < this.gridTop) {
      // The keyboard is a reference and a preview, the same gesture the spiral
      // has: clicking a key sounds it without writing.
      const degree = x >= GUTTER ? this.degreeAt(x) : null;
      if (degree !== null) this.host.audition(degree);
      return;
    }
    if (x < GUTTER) {
      const row = this.rowAt(y);
      if (row !== null) this.host.placeCursor(row, this.host.view().cursor.track);
      return;
    }
    // The scroll indicator is a control, not a pitch column. Clicking or
    // dragging it scrolls the window instead of writing a note underneath it.
    const scroll = this.scrollbarAt(x, y);
    if (scroll) {
      if (e.button === 0) {
        const onThumb = y >= scroll.thumbY && y <= scroll.thumbY + scroll.thumbH;
        // A thumb press keeps the current row. A press on the track jumps so
        // the thumb centres under the pointer, then the drag moves by delta.
        let startScroll = this.scrollRow;
        if (!onThumb && scroll.travel > 0) {
          const thumbTop = clamp(y - scroll.thumbH / 2, scroll.top, scroll.top + scroll.travel);
          startScroll = clamp(
            Math.round(((thumbTop - scroll.top) / scroll.travel) * scroll.max),
            0,
            scroll.max,
          );
        }
        this.drag = {
          kind: 'scroll',
          anchorY: y,
          startScroll,
          travel: scroll.travel,
          maxScroll: scroll.max,
        };
        this.scrollRow = startScroll;
        this.hover = null;
        this.capture(e);
        this.canvas.style.cursor = 'grabbing';
        this.draw();
      }
      return;
    }
    const row = this.rowAt(y);
    const degree = this.degreeAt(x);
    if (row === null || degree === null) return;

    if (e.button === 2) {
      const hadSelection = this.selected.size > 0;
      this.selected.clear();
      this.drag = { kind: 'erase', done: new Set() };
      this.eraseAt(x, y);
      if (hadSelection) this.draw();
      this.capture(e);
      this.canvas.style.cursor = 'not-allowed';
      return;
    }
    if (e.button !== 0) return;

    // Do not look four pixels above the pointer for a bar: that made a click
    // on the row below a note grab the note's tail and move it. The edge zones
    // are the only tolerance and they stay inside the bar, so the row beside a
    // note still writes. `barAt` reads the pointer's fractional row, so a
    // micro-timed head is still clickable.
    const hit = this.barAt(x, y);
    const edgeHit = this.edgeBarAt(x, y);
    if ((e.metaKey || e.ctrlKey) && !e.shiftKey && !e.altKey) {
      const target = hit ?? edgeHit?.bar ?? null;
      if (target) {
        const key = this.noteKey(target.row, target.track, target.degree);
        if (this.selected.has(key)) this.selected.delete(key);
        else this.selected.add(key);
        this.selectionStatus();
      } else if (this.selected.size > 0) {
        this.selected.clear();
        this.selectionStatus();
      }
      this.draw();
      return;
    }
    // A normal click is a write or a move, not a selection gesture; a selection
    // only edits through the key commands, so this cannot surprise the click.
    if (this.selected.size > 0) this.selected.clear();
    if (e.shiftKey) {
      // A modifier-click erases, whether the cell holds a note or a gate. On an
      // empty cell it does nothing; it never writes.
      const target = hit ?? edgeHit?.bar ?? null;
      if (target) {
        if (this.host.erase(target.row, target.track, target.degree)) {
          this.host.status(`Erased ${noteName(this.host.song().tuning, target.degree)} — ⌘Z to undo`);
        }
      } else {
        const track = this.host.view().cursor.track;
        const cell = this.host.pattern()?.rows[row]?.[track];
        if (cell && cell.note !== null && cell.note < 0 && this.host.erase(row, track)) {
          this.host.status(`Erased the gate at row ${row} — ⌘Z to undo`);
        }
      }
      this.draw();
      return;
    }
    // Option-click below a sounding bar's head writes an attack on its pitch.
    // It is the way to add a note where a bar already covers every row, so a
    // plain click on the bar itself can stay a pick-up and never writes.
    const attack = hit ? attackRowOnClick(hit.row, row) : null;
    if (e.altKey && hit && attack !== null) {
      this.addAttack(hit, attack);
      this.draw();
      return;
    }
    if (edgeHit) {
      // Both time edges are resize handles. Dragging the top moves the note
      // head (and its cell, when it crosses a row), the bottom changes its
      // gate; the other edge stays fixed. The middle of the bar still moves
      // the note.
      const { bar, edge } = edgeHit;
      const speed = Math.max(1, this.host.song().speed);
      this.edgeHinted = false;
      this.drag = {
        kind: 'resize',
        edge,
        row: bar.row,
        track: bar.track,
        degree: bar.degree,
        toRow: bar.row,
        start: bar.start,
        end: Math.max(bar.start + 1 / speed, bar.end),
        anchorY: y,
        baseStart: bar.start,
        baseEnd: bar.end,
        moved: false,
      };
      this.capture(e);
      this.canvas.style.cursor = 'ns-resize';
      this.draw();
      return;
    }
    if (hit) {
      // Set the drag before the cursor update: placing the cursor repaints the
      // roll, and a live play-follow would otherwise scroll the rows between
      // the press and the first pointer move.
      this.drag = {
        kind: 'move',
        fromRow: hit.row,
        track: hit.track,
        degree: hit.degree,
        offset: Math.max(0, Math.round(row - hit.start)),
        toRow: hit.row,
        toDegree: hit.degree,
        length: Math.max(hit.end - hit.start, 1 / Math.max(1, this.host.song().speed)),
        anchorX: x,
        anchorY: y,
        moved: false,
      };
      this.host.placeCursor(row, hit.track);
      this.host.audition(hit.degree);
      this.capture(e);
      this.canvas.style.cursor = 'grabbing';
      this.draw();
      return;
    }

    // A cell can hold a voice this pitch window does not show. Writing here
    // would replace it without a bar ever being seen, so show the cell first
    // and let the next click choose a visible bar or an empty pitch.
    const pat = this.host.pattern();
    const track = this.host.view().cursor.track;
    const cell = pat?.rows[row]?.[track];
    const hidden = cellNotes(cell).filter((n) => n < this.origin || n >= this.origin + this.span);
    if (hidden.length > 0) {
      this.ensurePitchVisible(hidden);
      const t = this.host.song().tuning;
      this.host.status(
        `A note here is outside the window — showing ${hidden.map((n) => noteName(t, n)).join(', ')}`,
      );
      this.draw();
      return;
    }

    if (!pat) return;
    const existing = cellNotes(cell);
    if (existing.includes(degree)) {
      // The cell's note may start a fraction of a row below the press, so the
      // pointer can sit above its drawn head. A second event here is a no-op;
      // show the cell rather than preview a note that will never land.
      this.host.placeCursor(row, track);
      this.host.status(
        `${noteName(this.host.song().tuning, degree)} already starts on row ${row}`,
      );
      this.draw();
      return;
    }
    // Draft the note on the press and show it at the tracker's length. A drag
    // before the release sets its gate, the way FL Studio's draw tool draws a
    // note's length. The write waits for the release, so a cancel or a lost
    // pointer leaves nothing behind, and the held note above and the new gate
    // are one undo step.
    const song = this.host.song();
    const speed = Math.max(1, song.speed);
    // A gate cell carries an old micro-time that the write clears, so a fresh
    // note starts on the row. A cell with notes keeps their timing.
    const start =
      existing.length > 0
        ? startOfRow(pat, track, row, speed, song)
        : row + swingTicks(song, song.tracks[track], row) / speed;
    // A cell that already holds notes shares their timing, so a chord add
    // previews the bar it will actually join. An empty cell (or a gate cell)
    // starts fresh at the next event.
    const next = this.nextEventRow(pat, row, track);
    const end = Math.min(
      pat.lines,
      existing.length > 0
        ? barEndAt(pat, track, row, song)
        : next >= pat.lines
          ? pat.lines
          : startOfRow(pat, track, next, speed, song),
    );
    this.drag = {
      kind: 'draw',
      row,
      track,
      degree,
      start,
      end: Math.max(start + 1 / speed, end),
      baseEnd: Math.max(start + 1 / speed, end),
      anchorY: y,
      moved: false,
    };
    // As with a picked-up bar, place the cursor after the drag exists so its
    // repaint cannot let play-follow scroll the grid under the new gesture.
    this.host.placeCursor(row, track);
    this.capture(e);
    this.canvas.style.cursor = 'crosshair';
    this.draw();
  }

  private onPointerMove(e: PointerEvent): void {
    const rect = this.canvas.getBoundingClientRect();
    const x = e.clientX - rect.left;
    const y = e.clientY - rect.top;
    if (this.drag && this.pointerId !== null && e.pointerId !== this.pointerId) return;
    this.lastPointer = { x, y };
    if (this.drag?.kind === 'scroll') {
      if (this.scrollToThumb(this.drag, y)) this.draw();
      return;
    }
    if (this.drag?.kind === 'draw') {
      const drag = this.drag;
      if (!drag.moved && !drawArmed(drag.anchorY, y)) return;
      const exact = this.rowAtExact(y);
      if (exact === null) return;
      const end = drawnEnd(drag.start, exact, this.host.song().speed, this.lines);
      if (Math.abs(end - drag.end) > 0.001) {
        drag.end = end;
        drag.moved = true;
        this.canvas.style.cursor = 'ns-resize';
        this.draw();
      }
      return;
    }
    if (this.drag?.kind === 'move') {
      if (!this.drag.moved && Math.hypot(x - this.drag.anchorX, y - this.drag.anchorY) < MOVE_DEADZONE) return;
      const row = this.rowAt(y);
      const degree = this.degreeAt(x);
      if (row === null || degree === null) return;
      const toRow = Math.max(0, row - this.drag.offset);
      if (toRow !== this.drag.toRow || degree !== this.drag.toDegree) {
        this.drag.toRow = toRow;
        this.drag.toDegree = degree;
        this.drag.moved = true;
        this.host.audition(degree);
        this.draw();
      }
      return;
    }
    if (this.drag?.kind === 'resize') {
      const drag = this.drag;
      // A tick-scaled dead zone keeps a click that lands on the handle from
      // writing a one-tick edit before the pointer has really moved.
      const exact = this.rowAtExact(y);
      if (exact === null) return;
      const song = this.host.song();
      const speed = Math.max(1, song.speed);
      const tick = 1 / speed;
      // One tick must always be reachable, even at the minimum row height and
      // the fastest speed; the old fixed threshold made fine edits impossible.
      const deadzone = Math.min(3, Math.max(0.25, (this.rowH / speed) * RESIZE_TICK_DEADZONE));
      if (!drag.moved && Math.abs(y - drag.anchorY) < deadzone) return;
      if (drag.edge === 'end') {
        // Snap the length itself to whole ticks from the bar's start and clamp
        // it at the pattern end, the same way a drawn gate snaps. Snapping the
        // pointer to an absolute row tick left a fractional head with a
        // different committed length and could push the end past the pattern.
        const end = drawnEnd(drag.start, exact, speed, this.lines);
        if (Math.abs(end - drag.end) > 0.001) {
          drag.end = end;
          drag.moved = true;
          this.draw();
        }
        return;
      }
      const snapped = Math.round(exact * speed) / speed;

      const pat = this.host.pattern();
      const minRow = this.startRowFloor(pat, drag.row, drag.track);
      const nextRow = this.nextEventRow(pat, drag.row, drag.track);
      const maxStart = drag.end - tick;
      // A head dragged later may not overtake the next event on the track, even
      // when an explicit gate makes this bar visually longer than that event.
      const maxRow = Math.max(minRow, Math.min(Math.floor(maxStart + 1e-9), nextRow - 1));
      const placed = planStartPlacement(
        snapped,
        minRow,
        maxRow,
        maxStart,
        speed,
        (row) => swingTicks(song, song.tracks[drag.track], row),
      );
      if (Math.abs(placed.start - drag.start) > 0.001 || placed.row !== drag.toRow) {
        drag.start = placed.start;
        drag.toRow = placed.row;
        drag.moved = true;
        this.draw();
      }
      if (!this.edgeHinted && snapped < minRow - 1e-9) {
        this.edgeHinted = true;
        this.host.status('Start stops after the previous event on this track');
      } else if (!this.edgeHinted && snapped >= nextRow - 1e-9) {
        this.edgeHinted = true;
        this.host.status('Start stops before the next event on this track');
      } else if (!this.edgeHinted && snapped > maxStart + 1e-9) {
        this.edgeHinted = true;
        this.host.status("Start cannot pass the note's end");
      }
      return;
    }
    if (this.drag?.kind === 'erase') {
      this.eraseAt(x, y);
      return;
    }
    const before = this.hover;
    this.syncPointer();
    const after = this.hover;
    if (before === after) return;
    if (
      before &&
      after &&
      before.row === after.row &&
      before.degree === after.degree &&
      before.track === after.track
    ) {
      return;
    }
    this.draw();
  }

  private barClickStatus(degree: number, eventRow: number): void {
    const note = noteName(this.host.song().tuning, degree);
    this.host.status(`${note} at row ${eventRow} — drag moves · ⌥-click adds an attack`);
  }

  /** End a pointer gesture and put the hover aim, cursor and canvas in step. */
  private finishGesture(e?: PointerEvent): void {
    if (e) this.release(e);
    this.endDrag();
    this.syncPointer();
    this.draw();
  }

  private onPointerUp(e: PointerEvent): void {
    const rect = this.canvas.getBoundingClientRect();
    this.lastPointer = { x: e.clientX - rect.left, y: e.clientY - rect.top };
    if (this.drag && this.pointerId !== null && e.pointerId !== this.pointerId) return;
    const drag = this.drag;
    if (!drag) {
      this.syncPointer();
      return;
    }
    if (drag.kind === 'draw') {
      this.finishDraw(drag);
      this.finishGesture(e);
      return;
    }
    if (drag.kind === 'scroll') {
      this.finishGesture(e);
      return;
    }
    if (drag.kind === 'resize') {
      if (!drag.moved) {
        // A click that lands on a handle is still a click on the bar: it
        // auditions, places the cursor and says what the bar is. It used to
        // vanish without feedback unless the pointer moved first.
        const clickRow = this.rowAt(drag.anchorY) ?? drag.row;
        this.host.placeCursor(clickRow, drag.track);
        this.host.audition(drag.degree);
        this.barClickStatus(drag.degree, drag.row);
        this.finishGesture(e);
        return;
      }
      const speed = Math.max(1, this.host.song().speed);
      const toRow = drag.toRow;
      const swing = swingTicks(this.host.song(), this.host.song().tracks[drag.track], toRow) / speed;
      const at = Math.max(
        0,
        Math.min(speed - 1, Math.round((drag.start - toRow - swing) * speed)),
      );
      const len = Math.max(1, Math.round((drag.end - drag.start) * speed));
      // A gesture that comes back to where it started is a click, not an edit.
      // Without this, merely grabbing a handle and letting go could turn a
      // next-event sustain into an explicit gate.
      const unchanged =
        drag.edge === 'start'
          ? toRow === drag.row && Math.abs(drag.start - drag.baseStart) < 0.001
          : Math.abs(drag.end - drag.baseEnd) < 0.001;
      if (!unchanged) {
        if (this.host.setTiming(drag.row, drag.track, at, len, toRow)) {
          const where =
            toRow !== drag.row
              ? `row ${toRow}${at === 0 ? '' : ` +${at} tick${at === 1 ? '' : 's'}`}`
              : at === 0
                ? 'on the row'
                : `+${at} tick${at === 1 ? '' : 's'}`;
          this.host.status(
            drag.edge === 'start'
              ? `Start ${where} · gate ${len} tick${len === 1 ? '' : 's'} — ⌘Z to undo`
              : `Gate ${len} tick${len === 1 ? '' : 's'} · ${where} — ⌘Z to undo`,
          );
        } else if (drag.edge === 'start' && toRow !== drag.row) {
          this.host.status('Could not move the start to that row — it is occupied');
        }
      }
      this.finishGesture(e);
      return;
    }
    if (drag.kind === 'move') {
      if (!drag.moved) {
        // A click only auditions the bar and places the cursor; it does not
        // write a second attack under the bar. Option-click is the attack
        // gesture.
        this.barClickStatus(drag.degree, drag.fromRow);
        this.finishGesture(e);
        return;
      }
      const to = { row: drag.toRow, track: drag.track, degree: drag.toDegree };
      if (to.row === drag.fromRow && to.track === drag.track && to.degree === drag.degree) {
        // The drag came back to the cell it started from: no edit, but say so.
        this.host.placeCursor(this.rowAt(drag.anchorY) ?? drag.fromRow, drag.track);
        this.barClickStatus(drag.degree, drag.fromRow);
        this.finishGesture(e);
        return;
      }
      const hidden = this.hiddenDrop(drag, to);
      if (hidden.length > 0) {
        this.ensurePitchVisible(hidden);
        const t = this.host.song().tuning;
        this.host.status(
          `A note at the drop is outside the window — showing ${hidden.map((n) => noteName(t, n)).join(', ')}`,
        );
        this.finishGesture(e);
        return;
      }
      const pat = this.host.pattern();
      const alreadyThere = cellNotes(pat?.rows[to.row]?.[to.track]).includes(to.degree);
      if (this.host.move({ row: drag.fromRow, track: drag.track, degree: drag.degree }, to)) {
        this.host.placeCursor(to.row, to.track);
        this.ensurePitchVisible([to.degree]);
        const t = this.host.song().tuning;
        this.host.status(
          alreadyThere
            ? `${noteName(t, drag.degree)} was already at row ${to.row} — removed the duplicate at row ${drag.fromRow} — ⌘Z to undo`
            : `Moved ${noteName(t, drag.degree)} → ${noteName(t, to.degree)} at row ${to.row} — ⌘Z to undo`,
        );
      }
    }
    this.finishGesture(e);
  }

  private eraseAt(x: number, y: number): void {
    const pat = this.host.pattern();
    if (!pat || !this.drag || this.drag.kind !== 'erase') return;
    const row = this.rowAt(y);
    const degree = this.degreeAt(x);
    if (row === null) return;
    const track = this.host.view().cursor.track;
    const hit = degree === null ? null : this.barAt(x, y) ?? this.edgeBarAt(x, y)?.bar ?? null;
    if (hit) {
      const key = `${hit.track}:${hit.row}:${hit.degree}`;
      if (this.drag.done.has(key)) return;
      this.drag.done.add(key);
      if (this.host.erase(hit.row, hit.track, hit.degree)) {
        const note = noteName(this.host.song().tuning, hit.degree);
        this.host.status(`Erased ${note} — ⌘Z to undo`);
      }
    } else {
      // A gate under the rubber is cleared too: erasing the note-off lets the
      // previous note run on, which is a real edit and one undo step.
      const cell = pat.rows[row]?.[track];
      if (!cell || cell.note === null || cell.note >= 0) return;
      const key = `${track}:${row}:gate`;
      if (this.drag.done.has(key)) return;
      this.drag.done.add(key);
      if (this.host.erase(row, track)) {
        this.host.status(`Erased the gate at row ${row} — ⌘Z to undo`);
      }
    }
    this.draw();
  }

  private capture(e: PointerEvent): void {
    this.pointerId = e.pointerId;
    this.captured = false;
    try {
      this.canvas.setPointerCapture(e.pointerId);
      // A pointer that is not really down (a synthetic event, say) can take the
      // capture and drop it at once; only a capture that stuck belongs to the
      // gesture, and only losing that one cancels it.
      this.captured = this.canvas.hasPointerCapture(e.pointerId);
    } catch {
      // No capture: pointermove still arrives while the button is held, and the
      // next pointerup clears the drag.
      this.captured = false;
    }
  }

  private release(e: PointerEvent): void {
    this.captured = false;
    if (this.pointerId !== null) {
      try {
        if (this.canvas.hasPointerCapture(e.pointerId)) this.canvas.releasePointerCapture(e.pointerId);
      } catch {
        // already released
      }
    }
    this.pointerId = null;
  }

  private endDrag(): void {
    this.drag = null;
    this.edgeHinted = false;
    this.pointerId = null;
    this.captured = false;
    this.canvas.style.cursor = 'crosshair';
  }

  private onWheel(e: WheelEvent): void {
    e.preventDefault();
    // A scroll during a drag would move the rows under the stored gesture
    // coordinates and make the preview and drop jump to another time.
    if (this.drag) return;
    const t = this.host.song().tuning;
    const d = Math.max(1, t.divisions);
    if (e.metaKey || e.ctrlKey) {
      // A trackpad sends many small deltas. Spend them a step at a time, or one
      // pinch slams the row height to its limit.
      if (this.zoomPx !== 0 && Math.sign(e.deltaY) !== Math.sign(this.zoomPx)) this.zoomPx = 0;
      this.zoomPx += e.deltaY;
      const steps = Math.trunc(this.zoomPx / 40);
      if (steps === 0) return;
      this.zoomPx -= steps * 40;
      // Vertical zoom, around the pointer's row.
      const rect = this.canvas.getBoundingClientRect();
      const y = Math.max(0, e.clientY - rect.top - this.gridTop);
      const at = this.scrollRow + y / this.rowH;
      const next = clamp(this.rowH - steps * 2, MIN_ROW_H, MAX_ROW_H);
      if (next !== this.rowH) {
        this.rowH = next;
        this.scrollRow = Math.max(0, Math.round(at - y / next));
      }
    } else if (e.shiftKey || Math.abs(e.deltaX) > Math.abs(e.deltaY)) {
      // Across the tuning, a whole octave at a time, so the keyboard's roots
      // stay where the keyboard draws them. A trackpad slide accumulates to an
      // octave instead of flipping one for every tiny event.
      const dx = e.shiftKey ? e.deltaY || e.deltaX : e.deltaX;
      if (dx === 0) return;
      if (this.pitchPx !== 0 && Math.sign(dx) !== Math.sign(this.pitchPx)) this.pitchPx = 0;
      this.pitchPx += dx;
      const steps = Math.trunc(this.pitchPx / 80);
      if (steps === 0) return;
      this.pitchPx -= steps * 80;
      this.origin = Math.max(0, this.origin + steps * d);
      this.alignOrigin(t);
    } else {
      if (e.deltaY === 0) return;
      // Tiny trackpad deltas add up to a row; a wheel notch still moves several.
      if (this.wheelPx !== 0 && Math.sign(e.deltaY) !== Math.sign(this.wheelPx)) this.wheelPx = 0;
      this.wheelPx += e.deltaY;
      const steps = Math.trunc(this.wheelPx / this.rowH);
      if (steps === 0) return;
      this.wheelPx -= steps * this.rowH;
      this.scrollRow = clamp(this.scrollRow + steps, 0, Math.max(0, this.lines - this.visibleRows));
    }
    this.draw();
  }
}
