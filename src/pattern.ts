import {
  curveFor,
  curveOf,
  isTrackTarget,
  pruneAutomation,
  valueAt,
  type AutoTarget,
} from './automation';
import {
  chordRuns,
  rowChord,
  rowSignature,
  noteLengthTicks,
  scaleChord,
  SCALE_CHORD_ID,
  voicedCents,
  writeChordCell,
  writeChordDegrees,
  type ChordShape,
  type ChordWrite,
  type RowChord,
} from './chords';
import {
  MAX_VOICES,
  NOTE_CUT,
  NOTE_OFF,
  addCellNote,
  cellNotes,
  cloneCell,
  emptyCell,
  trackVoices,
  type Cell,
  type Pattern,
  type Song,
} from './song';
import { patternPalette } from './theme';
import { voicesNeededAt } from './timing';
import {
  glissandoBlock as fillGlissando,
  humanizeBlock as humanizeVelocity,
  invertBlock as invertPitches,
  reverseBlock as reverseRows,
  transposeNotesInRows,
  type NoteRef,
} from './blockops';
import { fxCode, parseFxCode, stepFxInfo } from './stepfx';
import { cellLengthTicks, cellStartTicks, swingTicks } from './timing';
import { degreeInfo, noteColumns, noteLabel, type Notation, type Tuning } from './tuning';

// The grid's own face is the system monospace; the readable-font toggle can
// put OpenDyslexic Mono in front of it (see setFont). The fallbacks stay in the
// stack because that face has no braille, which braille notation draws.
// The Arabic face draws the Arabic and Persian note names, Euphemia draws
// Inuktitut syllabics, and the Noto script faces draw the runic, ogham, Old
// Hungarian, Coptic and Gothic columns. All are named after the monospace faces
// so a glyph they cover is taken from them rather than from whatever the system
// picks. The files are bundled (public/fonts), so this works offline.
const MONO_STACK =
  'ui-monospace, "SF Mono", Menlo, Consolas, monospace, "Noto Naskh Arabic", "Euphemia UCAS", "Noto Sans Runic", "Noto Sans Ogham", "Noto Sans Old Hungarian", "Noto Sans Coptic", "Noto Sans Gothic"';
const FONT_SIZE = 14;
const LINE_H = 19;

/** Tag for each notation, written in the track head above its column. */
const NOTE_TAGS: Record<Notation, string> = {
  names: 'nms',
  glyph: 'brl',
  hex: 'hex',
  trigram: 'ich',
  maqam: 'mqm',
  arabic: 'ara',
  farsi: 'per',
  cyrillic: 'cyr',
  chinese: 'chn',
  japanese: 'jpn',
  korean: 'kor',
  french: 'fra',
  spanish: 'spa',
  inuit: 'iku',
  runic: 'run',
  ogham: 'ogm',
  oldhungarian: 'rov',
  coptic: 'cop',
  gothic: 'got',
  sargam: 'sar',
  jianpu: 'jpu',
};

/** A sample character for each bundled script face. */
const SCRIPT_FACES: ReadonlyArray<readonly [string, string]> = [
  ['Noto Sans Runic', '\u16A0'],
  ['Noto Sans Ogham', '\u1681'],
  ['Noto Sans Old Hungarian', '\u{10C80}'],
  ['Noto Sans Coptic', '\u2C80'],
  ['Noto Sans Gothic', '\u{10330}'],
];

export interface PatternHost {
  song: Song;
  patternIndex: number;
  octave: number;
  step: number;
  currentInstrument: number;
  /** How pitches are written in the first note column. */
  notation: Notation;
  /** Every note column to draw, first column first. */
  notations: Notation[];
  /** Chord written under every new note, or null for single notes. */
  chord: ChordShape | null;
  /** Inversion, spread and note length the chord writer uses. */
  chordWrite: ChordWrite;
  /** Which lane the automation strip shows, or null when it is closed. */
  autoTarget: AutoTarget | null;
  /** An automation edit landed: commit it, so it undoes and saves. */
  onAutomationChanged(): void;
  /** A short message for the status bar (block operations report here). */
  onStatus(msg: string): void;
  onEdited(): void;
  onCursor(): void;
  /** Open the FX picker for one cell from the FX… button, F1 or a double-click. */
  onFxPicker?(row: number, track: number): void;
  /** A chord write raised one track's voice count, so the mixer and host follow. */
  onTrackVoices?(track: number, voices: number): void;
  /** The edit step changed from the keyboard, so the toolbar input follows. */
  setStep?(step: number): void;
}

export const NOTE_KEYS: Record<string, number> = {
  z: 0,
  s: 1,
  x: 2,
  d: 3,
  c: 4,
  v: 5,
  g: 6,
  b: 7,
  h: 8,
  n: 9,
  j: 10,
  m: 11,
  q: 12,
  '2': 13,
  w: 14,
  '3': 15,
  e: 16,
  r: 17,
  '5': 18,
  t: 19,
  '6': 20,
  y: 21,
  '7': 22,
  u: 23,
};

interface Selection {
  r0: number;
  r1: number;
  t0: number;
  t1: number;
}

/** The four lanes of one track's row, in the order the grid draws them. */
const LANE_NAMES = ['note', 'instrument', 'volume', 'FX'] as const;
const LANE_FIELDS = ['note', 'inst', 'vol', 'fx'] as const;
type Lane = 0 | 1 | 2 | 3;

/** Nothing in a cell worth keeping, so a clear did not remove anything. */
/**
 * Move one cell's event to another row, without writing its timing yet. The
 * destination must be free of notes and of explicit timing. A destination that
 * only kept lane values from an erased note is visually empty and is allowed;
 * those values stay unless the moving event brings its own. The source is
 * cleared so this is a move, not a copy. Returns the destination cell, or null
 * when the move would overwrite or reorder events.
 */
export function relocateEvent(
  pat: Pattern,
  row: number,
  track: number,
  atRow: number,
): Cell | null {
  const source = pat.rows[row]?.[track];
  if (!source || (source.note === null && !(source.chord && source.chord.length))) return null;
  if (atRow < 0 || atRow >= pat.rows.length) return null;
  if (atRow === row) return source;
  // Never cross another event on this track. The pointer planner caps the
  // target to this same rule; the host repeats it so a caller cannot move the
  // sequence.
  if (atRow > row) {
    for (let r = row + 1; r <= atRow; r++) {
      const between = pat.rows[r]?.[track];
      if (between && between.note !== null) return null;
    }
  } else {
    for (let r = atRow; r < row; r++) {
      const between = pat.rows[r]?.[track];
      if (between && between.note !== null) return null;
    }
  }
  const target = pat.rows[atRow]?.[track];
  if (!target) return null;
  const empty =
    target.note === null &&
    !(target.chord && target.chord.length) &&
    target.at === undefined &&
    target.len === undefined &&
    target.dup === undefined;
  if (!empty) return null;
  target.note = source.note;
  target.chord = source.chord;
  target.inst = source.inst ?? target.inst;
  target.vol = source.vol ?? target.vol;
  target.fx = source.fx ?? target.fx;
  target.dup = source.dup;
  source.note = null;
  source.chord = undefined;
  source.inst = null;
  source.vol = null;
  source.fx = null;
  delete source.at;
  delete source.len;
  delete source.dup;
  return target;
}

/** The exact place a row's event starts, including micro-time and swing. */
export function startOfRow(pat: Pattern, track: number, row: number, speed: number, song: Song): number {
  const cell = pat.rows[row]?.[track];
  return row + (cellStartTicks(cell, speed) + swingTicks(song, song.tracks[track], row)) / speed;
}

/**
 * The end of one event's bar: its explicit gate, or the next event on its
 * track, or the pattern end. The search starts at the row after the event, not
 * after its fractional start; `start + 1` skipped the row right below a
 * micro-timed note.
 */
export function barEndAt(pat: Pattern, track: number, row: number, song: Song): number {
  const speed = Math.max(1, song.speed);
  const start = startOfRow(pat, track, row, speed, song);
  const len = cellLengthTicks(pat.rows[row]?.[track]);
  if (len !== null) return start + len / speed;
  for (let r = row + 1; r < pat.lines; r++) {
    const next = pat.rows[r]?.[track];
    if (next && next.note !== null) return startOfRow(pat, track, r, speed, song);
  }
  return pat.lines;
}

/** An explicit gate that pins one cell's end, and the track it belongs to. */
export interface GateHold {
  row: number;
  track: number;
  len: number;
}

/** A cell's own gate that pins its current bar end, if it has notes and no
 * explicit gate yet. A chord cell shares one end, so an attack on one voice
 * uses this to keep the other voices' bar from being shortened. */
export function barGateAt(
  pat: Pattern | null,
  track: number,
  row: number,
  song: Song,
): { row: number; len: number } | null {
  if (!pat) return null;
  const cell = pat.rows[row]?.[track];
  if (!cell || cellNotes(cell).length === 0) return null;
  if (cellLengthTicks(cell) !== null) return null;
  const speed = Math.max(1, song.speed);
  const start = startOfRow(pat, track, row, speed, song);
  const end = barEndAt(pat, track, row, song);
  const len = Math.round((end - start) * speed);
  if (len < 1) return null;
  return { row, len };
}

/**
 * The gate that keeps the last sounding note before `row` at its current end.
 * `skipRow` ignores one row, so a relocation can ask about its destination
 * without counting the event that is leaving the source. Every roll edit asks
 * this before it moves an event boundary, so a new, moved, erased or resized
 * note never changes the length of its neighbours.
 */
export function gateBeforeRow(
  pat: Pattern | null,
  track: number,
  row: number,
  song: Song,
  skipRow = -1,
): { row: number; len: number } | null {
  if (!pat || row <= 0) return null;
  let source = -1;
  for (let r = row - 1; r >= 0; r--) {
    if (r === skipRow) continue;
    const cell = pat.rows[r]?.[track];
    if (cell && cell.note !== null) {
      source = r;
      break;
    }
  }
  if (source < 0) return null;
  return barGateAt(pat, track, source, song);
}

/**
 * The explicit gate that keeps the last note before `row` at its current end
 * when a new note is written there. A cell that already sounds a note is a
 * chord add or retrigger, which keeps the event boundary itself. A mono
 * instrument or a full chord no longer exempts the bar above: the roll keeps
 * every note's drawn length independent of its neighbours.
 */
export function gateBeforeAdd(
  pat: Pattern | null,
  track: number,
  row: number,
  song: Song,
): { row: number; len: number } | null {
  if (!pat) return null;
  const target = pat.rows[row]?.[track];
  if (target && cellNotes(target).length > 0) return null;
  return gateBeforeRow(pat, track, row, song);
}

/**
 * Trim the source bar's explicit gate to the new attack's start when an
 * Option-click retriggers the same pitch. Without this, a bar held by
 * `gateBeforeAdd` would keep sounding over the retrigger that replaced it.
 */
export function retriggerGate(
  pat: Pattern | null,
  track: number,
  sourceRow: number,
  row: number,
  song: Song,
): { row: number; len: number } | null {
  if (!pat || row <= sourceRow) return null;
  const source = pat.rows[sourceRow]?.[track];
  const oldLen = cellLengthTicks(source);
  if (!source || cellNotes(source).length === 0 || oldLen === null) return null;
  const speed = Math.max(1, song.speed);
  const start = startOfRow(pat, track, sourceRow, speed, song);
  const target = startOfRow(pat, track, row, speed, song);
  const len = Math.max(1, Math.round((target - start) * speed));
  return len < oldLen ? { row: sourceRow, len } : null;
}

/**
 * Write a gate and return the undo for it. A refused note write calls the undo
 * so a click that changed nothing leaves no timing behind.
 */
export function pinGate(cell: Cell, len: number): () => void {
  const old = cell.len;
  cell.len = len;
  return () => {
    if (old === undefined) delete cell.len;
    else cell.len = old;
  };
}

/** Apply gate holds to their cells and return one undo that restores them. */
export function pinHolds(pat: Pattern | null, holds: readonly GateHold[]): () => void {
  if (!pat) return () => {};
  const restore: Array<() => void> = [];
  for (const hold of holds) {
    const cell = pat.rows[hold.row]?.[hold.track];
    if (cell) restore.push(pinGate(cell, hold.len));
  }
  return () => {
    for (let i = restore.length - 1; i >= 0; i--) restore[i]!();
  };
}

/** Gates that keep the surviving notes before erased voices at their ends. */
export function eraseHolds(
  pat: Pattern | null,
  notes: ReadonlyArray<{ row: number; track: number; degree: number }>,
  song: Song,
): GateHold[] {
  if (!pat || notes.length === 0) return [];
  const cells = new Map<string, { row: number; track: number; degrees: Set<number> }>();
  for (const note of notes) {
    const key = `${note.track}:${note.row}`;
    let group = cells.get(key);
    if (!group) {
      group = { row: note.row, track: note.track, degrees: new Set<number>() };
      cells.set(key, group);
    }
    group.degrees.add(note.degree);
  }
  const out: GateHold[] = [];
  for (const group of cells.values()) {
    const sounding = cellNotes(pat.rows[group.row]?.[group.track]);
    if (sounding.length === 0) continue;
    const hit = sounding.filter((n) => group.degrees.has(n));
    if (hit.length === 0 || hit.length !== sounding.length) continue;
    const hold = gateBeforeRow(pat, group.track, group.row, song);
    if (!hold) continue;
    if (out.some((h) => h.row === hold.row && h.track === group.track)) continue;
    out.push({ row: hold.row, track: group.track, len: hold.len });
  }
  return out;
}

/** Gates that keep the surviving notes around a move at their current ends. */
export function moveHolds(
  pat: Pattern | null,
  from: { row: number; track: number; degree: number },
  to: { row: number; track: number; degree: number },
  song: Song,
): GateHold[] {
  if (!pat || (from.row === to.row && from.track === to.track)) return [];
  const fromNotes = cellNotes(pat.rows[from.row]?.[from.track]);
  if (!fromNotes.includes(from.degree)) return [];
  const sourceEmpties = fromNotes.length === 1;
  const targetNotes = cellNotes(pat.rows[to.row]?.[to.track]);
  const duplicate = targetNotes.includes(to.degree);
  const voices = trackVoices(song.tracks[to.track]);
  // A full chord cell is replaced by the moved voice, so its start may change
  // and the note before it needs a gate to keep its current end.
  const destChanges = !duplicate && (targetNotes.length === 0 || targetNotes.length >= voices);
  const out: GateHold[] = [];
  const add = (hold: { row: number; len: number } | null, track: number): void => {
    if (!hold) return;
    if (out.some((h) => h.row === hold.row && h.track === track)) return;
    out.push({ row: hold.row, track, len: hold.len });
  };
  if (sourceEmpties) add(gateBeforeRow(pat, from.track, from.row, song), from.track);
  if (destChanges) {
    const skip = sourceEmpties && from.track === to.track ? from.row : -1;
    add(gateBeforeRow(pat, to.track, to.row, song, skip), to.track);
  }
  return out;
}

/** What a move will do to its destination cell, before the pattern changes. */
export interface MoveProjection {
  /** True when the voice joins an existing chord cell and shares its timing. */
  joins: boolean;
  /** The explicit gate on a replaced or fresh cell, clamped to the pattern. */
  len?: number;
  /** The end of the bar the drop draws, in fractional rows. */
  end: number;
}

/**
 * Project a drag-move without changing the pattern: whether it joins a chord,
 * the gate it carries, and the bar end it will have there. The move itself and
 * its drag ghost both use this, so preview and drop cannot disagree about a
 * destination's micro-time, swing or pattern-end clamp.
 */
export function projectMove(
  pat: Pattern | null,
  song: Song,
  from: { row: number; track: number; degree: number },
  to: { row: number; track: number; degree: number },
): MoveProjection | null {
  if (!pat) return null;
  const fromCell = pat.rows[from.row]?.[from.track];
  const toCell = pat.rows[to.row]?.[to.track];
  if (!fromCell || !toCell) return null;
  const target = cellNotes(toCell);
  const voices = trackVoices(song.tracks[to.track]);
  const rootValid = toCell.note !== null && toCell.note >= 0;
  if (target.length > 0 && rootValid && target.length < voices) {
    return { joins: true, end: barEndAt(pat, to.track, to.row, song) };
  }
  if (target.includes(to.degree)) {
    return { joins: true, end: barEndAt(pat, to.track, to.row, song) };
  }
  const speed = Math.max(1, song.speed);
  const destSwing = swingTicks(song, song.tracks[to.track], to.row);
  const destStart = to.row + (cellStartTicks(fromCell, speed) + destSwing) / speed;
  const rawLen =
    cellLengthTicks(fromCell) ??
    barGateAt(pat, from.track, from.row, song)?.len ??
    Math.max(
      1,
      Math.round(
        (barEndAt(pat, from.track, from.row, song) -
          startOfRow(pat, from.track, from.row, speed, song)) *
          speed,
      ),
    );
  const room = Math.max(1, Math.floor((pat.lines - destStart) * speed + 1e-9));
  const len = Math.min(Math.max(1, rawLen), room);
  return { joins: false, len, end: destStart + len / speed };
}

/** Gates that keep the note before a head resize or relocation at its end. */
export function startResizeHolds(
  pat: Pattern | null,
  row: number,
  track: number,
  toRow: number,
  song: Song,
): GateHold[] {
  if (!pat) return [];
  const out: GateHold[] = [];
  const add = (hold: { row: number; len: number } | null): void => {
    if (!hold) return;
    if (out.some((h) => h.row === hold.row && h.track === track)) return;
    out.push({ row: hold.row, track, len: hold.len });
  };
  if (toRow !== row) {
    add(gateBeforeRow(pat, track, row, song));
    add(gateBeforeRow(pat, track, toRow, song, row));
  } else {
    add(gateBeforeRow(pat, track, row, song));
  }
  return out;
}

function isBlank(cell: Cell): boolean {
  return cell.note === null && cell.inst === null && cell.vol === null && !cell.fx;
}

/** True when a cell holds anything a cut or copy must keep, including gate/attack data. */
function hasCellData(cell: Cell): boolean {
  return !isBlank(cell) || cell.at !== undefined || cell.len !== undefined || cell.dup !== undefined;
}

export class PatternView {
  cursor = { row: 0, track: 0, col: 0 };
  private ctx: CanvasRenderingContext2D;
  private host: PatternHost;
  private anchor: { row: number; track: number } | null = null;
  private scroll = 0;
  private lineH = LINE_H;
  private fontFamily = MONO_STACK;
  private charW = 7;
  private numW = 40;
  /** The chord strip between the row numbers and the first track. */
  private chordW = 18;
  /** The automation lane, right after the chord strip. */
  private autoW = 34;
  /** The row being dragged in the lane, or null when the pointer is elsewhere. */
  private autoDragRow: number | null = null;
  private noteW = 30;
  private noteCols: Array<{ notation: Notation; chars: number; w: number }> = [];
  private instW = 21;
  private volW = 21;
  private fxW = 28;
  private trackW = 100;
  private playRow: number | null = null;
  /** The cell a shape dragged out of the chord wheel would land on, if any. */
  private chordDrop: { row: number; track: number } | null = null;
  private dpr = 1;
  private headEls: Array<{ el: HTMLElement; meter: HTMLElement }> = [];
  private clipboard: Cell[][] | null = null;
  private tip: HTMLDivElement | null = null;
  private hoverKey = '';
  ro: ResizeObserver | null = null;
  /**
   * Called whenever this view repaints, so another reading of the same song —
   * the piano roll — can follow it while it is the visible surface. It runs
   * before the grid's own paint, and even when the grid is hidden and this
   * returns early, because the other canvas may be the one on screen.
   */
  onDraw: (() => void) | null = null;

  /** Where the first track starts: past the numbers, chord strip and lane. */
  private get leftW(): number {
    return this.numW + this.chordW + this.autoW;
  }

  /** The automation lane's left edge. */
  private get laneX(): number {
    return this.numW + this.chordW;
  }

  constructor(
    private canvas: HTMLCanvasElement,
    private heads: HTMLElement,
    host: PatternHost,
  ) {
    this.host = host;
    const ctx = canvas.getContext('2d');
    if (!ctx) throw new Error('canvas 2d unavailable');
    this.ctx = ctx;
    this.resize();
    this.ro = new ResizeObserver(() => {
      this.resize();
      this.draw();
    });
    this.ro.observe(canvas.parentElement ?? canvas);
    if (typeof document !== 'undefined' && document.body) {
      this.tip = document.createElement('div');
      this.tip.className = 'cell-tip hidden';
      document.body.appendChild(this.tip);
    }
    // Script columns are canvas text, and the first layout can run before a face
    // is ready. Load only the five small script subsets and redraw when they
    // arrive; a missing face leaves the fallback and is reported, not hidden.
    if (typeof document !== 'undefined' && document.fonts) {
      void Promise.all(
        SCRIPT_FACES.map(([family, sample]) =>
          document.fonts.load(`${FONT_SIZE}px "${family}"`, sample),
        ),
      )
        .then(() => this.draw())
        .catch((err: unknown) => console.warn('script font failed to load', err));
    }
    canvas.addEventListener('mousedown', (e) => this.onMouseDown(e));
    canvas.addEventListener('dblclick', (e) => this.onDoubleClick(e));
    canvas.addEventListener('mousemove', (e) => this.onMouseMove(e));
    window.addEventListener('mouseup', () => {
      if (this.autoDragRow === null) return;
      this.autoDragRow = null;
      this.host.onAutomationChanged();
    });
    canvas.addEventListener('mouseleave', () => this.hideTip());
    canvas.addEventListener('wheel', (e) => this.onWheel(e), { passive: false });
    canvas.addEventListener('contextmenu', (e) => e.preventDefault());
  }

  private get pattern() {
    return this.host.song.patterns[this.host.patternIndex];
  }

  private get tracks(): number {
    return this.host.song.tracks.length;
  }

  resize(): void {
    this.dpr = window.devicePixelRatio || 1;
    const w = this.canvas.clientWidth;
    const h = this.canvas.clientHeight;
    if (w === 0 || h === 0) return;
    this.canvas.width = Math.round(w * this.dpr);
    this.canvas.height = Math.round(h * this.dpr);
    this.layout();
  }

  private get font(): string {
    return `${FONT_SIZE}px ${this.fontFamily}`;
  }

  /**
   * Switch the grid to another face, or back to the default monospace with
   * null. Column widths are measured from the new face, so a wider font gives
   * wider tracks rather than overlapping text.
   */
  setFont(family: string | null): void {
    this.fontFamily = family ? `"${family}", ${MONO_STACK}` : MONO_STACK;
    this.layout();
    this.draw();
  }

  private layout(): void {
    this.ctx.font = this.font;
    const measured = this.ctx.measureText('0').width;
    this.charW = measured > 0 ? measured : 7.2;
    // One column per selected notation; the note block is their total, so the
    // track grows a column wider for every spelling that is switched on.
    this.noteCols = noteColumns(this.host.song.tuning, this.notations()).map((c) => ({
      ...c,
      w: Math.round(this.charW * (c.chars + 1)),
    }));
    this.numW = Math.round(this.charW * 3 + 18);
    // Wide enough for a five-character name ("~sus4") at the strip's smaller
    // face, which is what the strip shows whenever a row's chord is recognised.
    this.chordW = Math.round(this.charW * 3.6) + 8;
    this.noteW = this.noteCols.reduce((sum, c) => sum + c.w, 0);
    this.instW = Math.round(this.charW * 3);
    this.volW = Math.round(this.charW * 3);
    this.fxW = Math.round(this.charW * 4);
    this.trackW = 6 + this.noteW + this.instW + this.volW + this.fxW;
    this.buildHeads();
  }

  /** The note columns the host asked for, or the primary one on its own. */
  private notations(): Notation[] {
    const list = this.host.notations;
    return list && list.length > 0 ? list : [this.host.notation];
  }

  /** The first note column's spelling, for pitch labels outside the grid. */
  primaryNoteLabel(degree: number): string {
    return noteLabel(this.host.song.tuning, degree, this.noteCols[0]?.notation ?? this.host.notation);
  }

  /** Which note column an x inside a track falls in. */
  private notationAt(x: number, track: number): Notation {
    const rel = x - (this.leftW + track * this.trackW) - 6;
    let acc = 0;
    for (const c of this.noteCols) {
      if (rel < acc + c.w) return c.notation;
      acc += c.w;
    }
    return this.noteCols[0]?.notation ?? this.host.notation;
  }

  private buildHeads(): void {
    const tracks = this.host.song.tracks;
    while (this.headEls.length > tracks.length) {
      const last = this.headEls.pop();
      last?.el.remove();
    }
    for (let i = this.headEls.length; i < tracks.length; i++) {
      const el = document.createElement('div');
      el.className = 'thead';
      el.innerHTML = `<div class="tname"></div><div class="tsub"></div><div class="tbtns"><button data-role="mute" title="Mute">M</button><button data-role="solo" title="Solo">S</button></div><div class="tmeter"><i></i></div>`;
      this.heads.appendChild(el);
      const meter = el.querySelector('.tmeter i') as HTMLElement;
      el.addEventListener('mousedown', (e) => {
        const target = e.target as HTMLElement;
        const role = target.dataset?.role;
        if (role === 'mute') {
          const track = tracks[i]!;
          // A frozen track's mute button mutes its committed clip; the source
          // notes are already suppressed and never come back until unfreeze.
          if (track.freeze) track.freeze.wasMuted = !track.freeze.wasMuted;
          else track.mute = !track.mute;
          this.refreshHeads();
          this.host.onEdited();
          return;
        }
        if (role === 'solo') {
          tracks[i]!.solo = !tracks[i]!.solo;
          this.refreshHeads();
          this.host.onEdited();
          return;
        }
        this.cursor.track = i;
        this.anchor = { row: this.cursor.row, track: i };
        this.draw();
        this.host.onCursor();
        this.canvas.focus();
      });
      this.headEls.push({ el, meter });
    }
    this.refreshHeads();
  }

  refreshHeads(): void {
    const tracks = this.host.song.tracks;
    this.heads.style.paddingLeft = `${this.leftW}px`;
    this.headEls.forEach(({ el }, i) => {
      const t = tracks[i];
      if (!t) return;
      el.style.width = `${this.trackW}px`;
      const name = el.querySelector('.tname') as HTMLElement;
      name.dataset.noI18n = '';
      name.textContent = t.name;
      // A fader at the bottom reads like a mute: the track is in the song but
      // nothing it holds is heard.
      name.classList.toggle('muted', t.freeze ? Boolean(t.freeze.wasMuted) : t.mute || t.gain <= 0.001);
      // Which spelling each note column is, in the order the grid draws them.
      const sub = el.querySelector('.tsub') as HTMLElement;
      sub.textContent = this.noteCols.map((c) => NOTE_TAGS[c.notation]).join(' · ');
      const mute = el.querySelector('[data-role="mute"]') as HTMLElement;
      const solo = el.querySelector('[data-role="solo"]') as HTMLElement;
      mute.classList.toggle('on', t.freeze ? Boolean(t.freeze.wasMuted) : t.mute);
      mute.title = t.freeze
        ? 'Frozen: mute the audio clip, not the suppressed source notes'
        : 'Mute';
      solo.classList.toggle('on', t.solo);
      el.classList.toggle('sel', i === this.cursor.track);
    });
  }

  setPattern(index: number): void {
    this.host.patternIndex = index;
    this.cursor.row = Math.min(this.cursor.row, (this.pattern?.lines ?? 1) - 1);
    this.scroll = 0;
    this.draw();
  }

  /**
   * Put the cursor on a row and track — what a click in another view does. The
   * anchor follows, so a block started there is one cell rather than a stretch
   * from wherever the cursor used to be.
   */
  placeCursor(row: number, track: number, col = 0): void {
    const pat = this.pattern;
    if (!pat) return;
    this.cursor = {
      row: Math.max(0, Math.min(pat.lines - 1, Math.round(row))),
      track: Math.max(0, Math.min(this.tracks - 1, Math.round(track))),
      col: Math.max(0, Math.min(3, Math.round(col))),
    };
    this.anchor = { row: this.cursor.row, track: this.cursor.track };
    this.ensureVisible(this.cursor.row);
    this.draw();
    this.host.onCursor();
  }

  setPlayRow(row: number | null): void {
    if (row === this.playRow) return;
    this.playRow = row;
    if (row !== null) this.ensureVisible(row, true);
    this.draw();
  }

  /** The row the transport is sounding, or null while it is stopped. */
  get playingRow(): number | null {
    return this.playRow;
  }

  setMeters(peaks: Float32Array | null): void {
    if (!peaks) {
      this.headEls.forEach((h) => (h.meter.style.width = '0%'));
      return;
    }
    this.headEls.forEach((h, i) => {
      const v = peaks[i] ?? 0;
      h.meter.style.width = `${Math.min(100, v * 190).toFixed(1)}%`;
    });
  }

  private ensureVisible(row: number, center = false): void {
    const h = this.canvas.clientHeight;
    const visible = Math.max(1, Math.floor(h / this.lineH));
    if (center) {
      this.scroll = Math.max(0, row - Math.floor(visible / 2));
    } else if (row < this.scroll) {
      this.scroll = row;
    } else if (row >= this.scroll + visible) {
      this.scroll = row - visible + 1;
    }
    const lines = this.pattern?.lines ?? 64;
    this.scroll = Math.max(0, Math.min(this.scroll, Math.max(0, lines - 1)));
  }

  private colX(col: number): number {
    switch (col) {
      case 0:
        return 6;
      case 1:
        return 6 + this.noteW;
      case 2:
        return 6 + this.noteW + this.instW;
      default:
        return 6 + this.noteW + this.instW + this.volW;
    }
  }

  private colW(col: number): number {
    switch (col) {
      case 0:
        return this.noteW;
      case 1:
        return this.instW;
      case 2:
        return this.volW;
      default:
        return this.fxW;
    }
  }

  private colAt(x: number, track: number): number {
    const rel = x - (this.leftW + track * this.trackW);
    for (let c = 0; c < 4; c++) {
      const x0 = this.colX(c);
      if (rel < x0 + this.colW(c)) return c;
    }
    return 3;
  }

  private selection(): Selection | null {
    if (!this.anchor) return null;
    return {
      r0: Math.min(this.anchor.row, this.cursor.row),
      r1: Math.max(this.anchor.row, this.cursor.row),
      t0: Math.min(this.anchor.track, this.cursor.track),
      t1: Math.max(this.anchor.track, this.cursor.track),
    };
  }

  private onMouseDown(e: MouseEvent): void {
    const pat = this.pattern;
    if (!pat) return;
    this.canvas.focus();
    const rect = this.canvas.getBoundingClientRect();
    const x = e.clientX - rect.left;
    const y = e.clientY - rect.top;
    const row = Math.max(0, Math.min(pat.lines - 1, this.scroll + Math.floor(y / this.lineH)));
    if (this.host.autoTarget && x >= this.laneX && x < this.laneX + this.autoW) {
      this.editLane(e, row, x);
      return;
    }
    const track = Math.max(0, Math.min(this.tracks - 1, Math.floor((x - this.leftW) / this.trackW)));
    const col = this.colAt(x, track);
    this.cursor = { row, track, col };
    if (e.shiftKey) {
      if (!this.anchor) this.anchor = { row, track };
    } else {
      this.anchor = { row, track };
    }
    this.draw();
    this.host.onCursor();
  }

  /** Double-clicking an FX cell opens the picker for that cell. */
  private onDoubleClick(e: MouseEvent): void {
    const pat = this.pattern;
    if (!pat) return;
    const rect = this.canvas.getBoundingClientRect();
    const x = e.clientX - rect.left;
    const y = e.clientY - rect.top;
    if (this.host.autoTarget && x >= this.laneX && x < this.laneX + this.autoW) return;
    if (x < this.leftW || x >= this.leftW + this.tracks * this.trackW) return;
    const row = this.scroll + Math.floor(y / this.lineH);
    if (row < 0 || row >= pat.lines) return;
    const track = Math.max(0, Math.min(this.tracks - 1, Math.floor((x - this.leftW) / this.trackW)));
    if (this.colAt(x, track) !== 3) return;
    this.cursor = { row, track, col: 3 };
    this.anchor = { row, track };
    this.ensureVisible(row);
    this.draw();
    this.host.onCursor();
    this.host.onFxPicker?.(row, track);
  }

  /**
   * Pitch readout for the cell under the pointer. The tip is fixed to the
   * window so the pattern holder needs no positioning of its own, and it only
   * rebuilds its text when the pointer crosses into a different cell.
   */
  private onMouseMove(e: MouseEvent): void {
    const pat = this.pattern;
    if (!pat || !this.tip) return;
    const rect = this.canvas.getBoundingClientRect();
    const x = e.clientX - rect.left;
    const y = e.clientY - rect.top;
    if (this.autoDragRow !== null) {
      this.dragLane(x);
      return;
    }
    const row = this.scroll + Math.floor(y / this.lineH);
    const track = Math.floor((x - this.leftW) / this.trackW);
    if (x < this.leftW || row < 0 || row >= pat.lines || track < 0 || track >= this.tracks) {
      this.hideTip();
      return;
    }
    const cell = pat.rows[row]?.[track];
    if (!cell || cell.note === null || cell.note < 0) {
      this.hideTip();
      return;
    }
    // The column under the pointer decides which spelling the readout names.
    const notation = this.notationAt(x, track);
    const key = `${row}:${track}:${notation}`;
    if (key !== this.hoverKey) {
      this.hoverKey = key;
      const extra = cell.chord?.length ?? 0;
      this.tip.textContent =
        degreeInfo(this.host.song.tuning, cell.note, notation) +
        (extra > 0
          ? `\nchord of ${cellNotes(cell).length} on this track: ${cellNotes(cell)
              .map((n) => noteLabel(this.host.song.tuning, n, notation))
              .join(' ')}`
          : '');
    }
    const pad = 14;
    const w = this.tip.offsetWidth || 200;
    const h = this.tip.offsetHeight || 24;
    const left = Math.min(e.clientX + pad, window.innerWidth - w - 8);
    let top = e.clientY + 18;
    if (top + h > window.innerHeight - 4) top = e.clientY - h - 12;
    this.tip.style.left = `${Math.max(4, left)}px`;
    this.tip.style.top = `${Math.max(4, top)}px`;
    this.tip.classList.remove('hidden');
  }

  private hideTip(): void {
    this.hoverKey = '';
    this.tip?.classList.add('hidden');
  }

  private onWheel(e: WheelEvent): void {
    e.preventDefault();
    this.hideTip();
    const pat = this.pattern;
    if (!pat) return;
    const dir = e.deltaY > 0 ? 1 : -1;
    const amount = Math.max(1, Math.round(Math.abs(e.deltaY) / this.lineH)) * dir;
    this.scroll = Math.max(0, Math.min(Math.max(0, pat.lines - 1), this.scroll + amount));
    this.draw();
  }

  setScrollToCursor(): void {
    this.ensureVisible(this.cursor.row);
    this.draw();
  }

  draw(): void {
    this.onDraw?.();
    const pat = this.pattern;
    const { ctx } = this;
    const w = this.canvas.clientWidth;
    const h = this.canvas.clientHeight;
    if (w === 0 || h === 0) return;
    const P = patternPalette();
    ctx.setTransform(this.dpr, 0, 0, this.dpr, 0, 0);
    ctx.fillStyle = P.bg;
    ctx.fillRect(0, 0, w, h);
    ctx.font = this.font;
    ctx.textBaseline = 'middle';

    if (!pat) return;
    const tuning = this.host.song.tuning;
    const sel = this.selection();
    const visible = Math.ceil(h / this.lineH) + 1;

    for (let i = 0; i < visible; i++) {
      const row = this.scroll + i;
      if (row >= pat.lines) break;
      const y = i * this.lineH;
      const mid = y + this.lineH / 2;

      let bg = P.bg;
      if (row % 16 === 0) bg = P.row16;
      else if (row % 4 === 0) bg = P.row4;
      if (row === this.playRow) bg = P.playBg;
      ctx.fillStyle = bg;
      ctx.fillRect(0, y, w, this.lineH);

      if (row % 4 === 0) {
        ctx.fillStyle = P.sep;
        ctx.fillRect(0, y, w, 1);
      }

      if (sel && row >= sel.r0 && row <= sel.r1) {
        const x0 = this.leftW + sel.t0 * this.trackW;
        const x1 = this.leftW + (sel.t1 + 1) * this.trackW;
        ctx.fillStyle = P.sel;
        ctx.fillRect(x0, y, x1 - x0, this.lineH);
      }

      ctx.fillStyle = row === this.playRow ? P.cursor : row % 4 === 0 ? P.num4 : P.num;
      ctx.fillText(String(row).padStart(3, ' '), 8, mid);

      const cells = pat.rows[row] ?? [];
      const notes = cells.map((c) => c?.note ?? -1);
      // The strip names what the row spells when it matches a shape, and draws
      // the raw figure when it does not: reading the chord back was the part the
      // wheel could not do for you. A row can hold a bass and a pad, so it is
      // split into runs on one instrument and the first one that names a shape
      // is the row's chord.
      const spelled = this.rowChord(tuning, cells);
      const stripColor = row === this.playRow ? P.cursor : P.num4;
      if (spelled) {
        this.chordLabel(spelled, stripColor, mid);
      } else {
        const signature = rowSignature(tuning, notes, 96);
        if (signature) this.chordGlyph(signature, row === this.playRow ? P.cursor : P.inst, mid);
      }
      for (let tr = 0; tr < this.tracks; tr++) {
        const cell = cells[tr] ?? emptyCell();
        const x = this.leftW + tr * this.trackW + 6;

        ctx.fillStyle =
          cell.note === null
            ? P.empty
            : cell.note === NOTE_OFF
              ? P.off
              : cell.note === NOTE_CUT
                ? P.cut
                : row === this.playRow
                  ? P.playFg
                  : P.note;
        // One label per selected notation, each in its own column.
        let nx = x;
        for (const col of this.noteCols) {
          ctx.fillText(
            cell.note === null ? '-'.repeat(col.chars) : noteLabel(tuning, cell.note, col.notation),
            nx,
            mid,
          );
          nx += col.w;
        }

        // A cell holding more than its first note marks it at the cell edge, so a
        // chord on one track reads as one thing rather than a lone note.
        if (cell.chord && cell.chord.length > 0) {
          ctx.fillStyle = row === this.playRow ? P.playFg : P.note;
          ctx.fillRect(x - 5, mid - 5, 2, 10);
        }

        ctx.fillStyle = cell.inst === null ? P.empty : P.inst;
        ctx.fillText(
          cell.inst === null ? '..' : cell.inst.toString(16).toUpperCase().padStart(2, '0'),
          x + this.noteW,
          mid,
        );

        ctx.fillStyle = cell.vol === null ? P.empty : P.vol;
        ctx.fillText(
          cell.vol === null ? '..' : cell.vol.toString(16).toUpperCase().padStart(2, '0'),
          x + this.noteW + this.instW,
          mid,
        );

        const fxText = cell.fx
          ? `${fxCode(cell.fx.cmd)}${cell.fx.val.toString(16).toUpperCase().padStart(2, '0')}`
          : '---';
        ctx.fillStyle = cell.fx ? P.fx : P.empty;
        ctx.fillText(fxText, x + this.noteW + this.instW + this.volW, mid);
      }
    }

    // track separators, and the right edge of the chord strip
    ctx.fillStyle = P.grid;
    ctx.fillRect(this.numW + this.chordW - 1, 0, 1, h);
    for (let tr = 1; tr <= this.tracks; tr++) {
      const x = this.leftW + tr * this.trackW;
      if (x < w) ctx.fillRect(x - 1, 0, 1, h);
    }

    // Boundaries between the note columns, so two spellings read as two
    // columns rather than as one long label.
    if (this.noteCols.length > 1) {
      ctx.fillStyle = P.sep;
      for (let tr = 0; tr < this.tracks; tr++) {
        let acc = this.leftW + tr * this.trackW + 6;
        for (let i = 0; i < this.noteCols.length - 1; i++) {
          acc += this.noteCols[i]!.w;
          if (acc < w) ctx.fillRect(acc - 1, 0, 1, h);
        }
      }
    }

    this.drawLane(ctx, P, h);

    // cursor
    const cy = (this.cursor.row - this.scroll) * this.lineH;
    if (cy >= -this.lineH && cy < h) {
      const cx = this.leftW + this.cursor.track * this.trackW + this.colX(this.cursor.col);
      ctx.strokeStyle = P.cursor;
      ctx.lineWidth = 1;
      ctx.strokeRect(cx + 0.5, cy + 0.5, this.colW(this.cursor.col) - 1, this.lineH - 1);
      ctx.fillStyle = P.cursorBg;
      ctx.fillRect(cx + 1, cy + 1, this.colW(this.cursor.col) - 2, this.lineH - 2);
    }

    if (sel && (sel.r0 !== sel.r1 || sel.t0 !== sel.t1)) {
      const x0 = this.leftW + sel.t0 * this.trackW;
      const x1 = this.leftW + (sel.t1 + 1) * this.trackW;
      const y0 = (sel.r0 - this.scroll) * this.lineH;
      const y1 = (sel.r1 - this.scroll + 1) * this.lineH;
      ctx.strokeStyle = P.selLine;
      ctx.strokeRect(x0 + 0.5, y0 + 0.5, x1 - x0 - 1, y1 - y0 - 1);
    }

    // Where a shape dragged out of the chord wheel would land: the whole cell,
    // not just the note column, because the drop sets the chord's bass.
    const drop = this.chordDrop;
    if (drop) {
      const dy = (drop.row - this.scroll) * this.lineH;
      if (dy >= -this.lineH && dy < h) {
        const dx = this.leftW + drop.track * this.trackW;
        ctx.fillStyle = P.cursorBg;
        ctx.fillRect(dx, dy, this.trackW - 1, this.lineH);
        ctx.strokeStyle = P.cursor;
        ctx.lineWidth = 1;
        ctx.setLineDash([3, 2]);
        ctx.strokeRect(dx + 0.5, dy + 0.5, this.trackW - 2, this.lineH - 1);
        ctx.setLineDash([]);
      }
    }
  }

  /** What the pointer's x position means inside the lane. */
  private laneValue(x: number): number {
    const inner = Math.max(1, this.autoW - 6);
    return Math.max(0, Math.min(1, (x - this.laneX - 3) / inner));
  }

  /**
   * Which number the open lane is filed under. An instrument lane belongs to the
   * instrument the notes default to; a mixer lane belongs to the track under the
   * cursor, so moving right through the grid walks the tracks' faders.
   */
  private laneSlot(): number {
    const target = this.host.autoTarget;
    return target && isTrackTarget(target) ? this.cursor.track : this.host.currentInstrument;
  }

  /**
   * The automation lane: the curve the engines will play, sampled per row, with
   * its points drawn as handles. Click adds or moves a point, a drag slides it,
   * Alt-click or right-click takes it away.
   */
  private drawLane(
    ctx: CanvasRenderingContext2D,
    P: ReturnType<typeof patternPalette>,
    h: number,
  ): void {
    const target = this.host.autoTarget;
    const pat = this.pattern;
    if (!target || !pat) return;
    const x = this.laneX;
    const w = this.autoW;
    ctx.fillStyle = P.row4;
    ctx.fillRect(x, 0, w, h);
    ctx.fillStyle = P.grid;
    ctx.fillRect(x + w - 1, 0, 1, h);

    const curve = curveOf(pat, this.laneSlot(), target);
    if (!curve || curve.points.length === 0) return;
    const inner = Math.max(1, w - 6);
    const px = (v: number): number => x + 3 + v * inner;
    const py = (row: number): number => (row - this.scroll) * this.lineH + this.lineH / 2;

    const visible = Math.ceil(h / this.lineH) + 1;
    ctx.strokeStyle = P.inst;
    ctx.lineWidth = 1.5;
    ctx.beginPath();
    let started = false;
    for (let i = 0; i <= visible; i++) {
      const row = this.scroll + i;
      if (row >= pat.lines) break;
      const v = valueAt(curve, row);
      if (v === null) continue;
      if (started) ctx.lineTo(px(v), py(row));
      else {
        ctx.moveTo(px(v), py(row));
        started = true;
      }
    }
    if (started) ctx.stroke();

    ctx.fillStyle = P.cursor;
    for (const p of curve.points) {
      if (p.row < this.scroll || p.row > this.scroll + visible) continue;
      ctx.beginPath();
      ctx.arc(px(p.value), py(p.row), 2.5, 0, Math.PI * 2);
      ctx.fill();
    }
  }

  /** Add, move or remove a point at the row the pointer is on. */
  private editLane(e: MouseEvent, row: number, x: number): void {
    const pat = this.pattern;
    const target = this.host.autoTarget;
    if (!pat || !target) return;
    const curve = curveFor(pat, this.laneSlot(), target);
    const at = curve.points.findIndex((p) => p.row === row);
    if (e.button === 2 || (e.altKey && at >= 0)) {
      if (at >= 0) curve.points.splice(at, 1);
      pruneAutomation(pat);
      this.autoDragRow = null;
      this.host.onAutomationChanged();
      this.draw();
      return;
    }
    const value = this.laneValue(x);
    if (at >= 0) curve.points[at]!.value = value;
    else curve.points.push({ row, value });
    curve.points.sort((a, b) => a.row - b.row);
    this.autoDragRow = row;
    this.host.onAutomationChanged();
    this.draw();
  }

  /** Slide the point the drag started on. */
  private dragLane(x: number): void {
    const pat = this.pattern;
    const target = this.host.autoTarget;
    if (!pat || !target || this.autoDragRow === null) return;
    const curve = curveFor(pat, this.laneSlot(), target);
    const point = curve.points.find((p) => p.row === this.autoDragRow);
    if (!point) return;
    point.value = this.laneValue(x);
    this.host.onAutomationChanged();
    this.draw();
  }

  /**
   * The chord strip: the row's Lissajous signature when its notes spell one of
   * the shapes, drawn small enough to read as a glyph beside the row number.
   */
  /** The chord a row spells, taking the run of notes that names a shape. */
  private rowChord(tuning: Tuning, cells: ReadonlyArray<Cell | undefined>): RowChord | null {
    let near: RowChord | null = null;
    for (const run of chordRuns(cells)) {
      if (run.notes.length < 2) continue;
      const found = rowChord(tuning, run.notes);
      if (!found) continue;
      if (found.exact) return found;
      near ??= found;
    }
    return near;
  }

  /**
   * The name a row's chord goes by, in the strip: the shape's own short name when
   * its ratios match within the spelling tolerance, and the same name marked
   * approximate when it only comes close — `≈` in front and a dashed rule under
   * it, so a near miss reads as one even in a face without the glyph.
   */
  private chordLabel(chord: RowChord, color: string, mid: number): void {
    const { ctx } = this;
    const font = ctx.font;
    const align = ctx.textAlign;
    ctx.font = `${Math.max(7, Math.round(FONT_SIZE * 0.68))}px ${this.fontFamily}`;
    ctx.textAlign = 'center';
    ctx.fillStyle = color;
    // A near miss is quieter than a name in every theme, whatever the palette's
    // luminance order: same ink, less of it, plus the ≈ and the dashed rule.
    ctx.globalAlpha = chord.exact ? 1 : 0.6;
    const text = `${chord.exact ? '' : '\u2248'}${chord.name}`;
    const cx = this.numW + this.chordW / 2;
    ctx.fillText(text, cx, mid);
    if (!chord.exact) {
      const half = Math.min(this.chordW / 2 - 2, ctx.measureText(text).width / 2 + 1);
      const y = Math.round(mid + 6) + 0.5;
      ctx.strokeStyle = color;
      ctx.lineWidth = 1;
      ctx.setLineDash([2, 2]);
      ctx.beginPath();
      ctx.moveTo(Math.round(cx - half), y);
      ctx.lineTo(Math.round(cx + half), y);
      ctx.stroke();
      ctx.setLineDash([]);
    }
    ctx.globalAlpha = 1;
    ctx.font = font;
    ctx.textAlign = align;
  }

  private chordGlyph(points: Array<[number, number]>, color: string, mid: number): void {
    const { ctx } = this;
    const half = Math.min(this.chordW - 6, this.lineH - 7) / 2;
    const cx = this.numW + this.chordW / 2;
    ctx.beginPath();
    points.forEach(([px, py], i) => {
      const x = cx + px * half;
      const y = mid + py * half;
      if (i === 0) ctx.moveTo(x, y);
      else ctx.lineTo(x, y);
    });
    ctx.strokeStyle = color;
    ctx.lineWidth = 1;
    ctx.stroke();
  }

  private cellNow(): Cell | null {
    const pat = this.pattern;
    if (!pat) return null;
    const row = pat.rows[this.cursor.row];
    if (!row) return null;
    const cell = row[this.cursor.track];
    if (!cell) return null;
    return cell;
  }

  private advance(): void {
    const pat = this.pattern;
    if (!pat) return;
    const step = Math.max(0, this.host.step);
    this.cursor.row = Math.min(pat.lines - 1, this.cursor.row + step);
    this.anchor = { row: this.cursor.row, track: this.cursor.track };
    this.ensureVisible(this.cursor.row);
  }

  handleKey(e: KeyboardEvent): boolean {
    const pat = this.pattern;
    if (!pat) return false;
    const mod = e.ctrlKey || e.metaKey;
    const key = e.key;
    const code = e.code;

    // Row, note-column, mix, selection and edit-step keys all sit under Alt.
    // They are matched by physical code as well as key because macOS turns
    // Option+Shift+letter into an accented character of its own.
    if (e.altKey && (code === 'Enter' || key === 'Enter')) {
      this.editRow(e.shiftKey ? 'insert-all' : 'insert-track');
      return true;
    }
    if (e.altKey && (code === 'Backspace' || key === 'Backspace' || code === 'Delete' || key === 'Delete')) {
      this.editRow(e.shiftKey ? 'delete-all' : 'delete-track');
      return true;
    }
    if (e.altKey && (code === 'Period' || key === '.' || key === '>')) {
      this.stepBy(1);
      return true;
    }
    if (e.altKey && (code === 'Comma' || key === ',' || key === '<')) {
      this.stepBy(-1);
      return true;
    }
    if (e.altKey && e.shiftKey) {
      const k = key.toLowerCase();
      if (key === 'ArrowRight' || code === 'ArrowRight') {
        this.changeNoteColumns(1);
        return true;
      }
      if (key === 'ArrowLeft' || code === 'ArrowLeft') {
        this.changeNoteColumns(-1);
        return true;
      }
      if (code === 'KeyM' || k === 'm') {
        this.toggleTrackMix('mute');
        return true;
      }
      if (code === 'KeyS' || k === 's') {
        this.toggleTrackMix('solo');
        return true;
      }
      if (code === 'KeyT' || k === 't') {
        this.selectTrack();
        return true;
      }
      if (code === 'KeyL' || k === 'l') {
        this.selectRow();
        return true;
      }
      if (code === 'KeyA' || k === 'a') {
        this.collapseSelection();
        return true;
      }
    }

    // Alt+arrow nudges the block by whole degrees of the current tuning.
    if (e.altKey && (key === 'ArrowUp' || key === 'ArrowDown')) {
      const dir = key === 'ArrowUp' ? 1 : -1;
      if (e.shiftKey) this.transposePeriodBlock(dir);
      else this.transposeBlock(dir);
      return true;
    }
    // The Ops menu's four transforms, with the Shift qualifier so they do not
    // collide with the existing Alt+I interpolation and Alt+arrow transpose.
    // macOS turns Option+Shift+letter into a typographic character (‰, ˆ, ˝,
    // Ó), so the physical code is the only portable identity for the key.
    if (e.altKey && e.shiftKey) {
      const k = key.toLowerCase();
      if (code === 'KeyR' || k === 'r') {
        this.reverseBlock();
        return true;
      }
      if (code === 'KeyI' || k === 'i') {
        this.invertBlock();
        return true;
      }
      if (code === 'KeyG' || k === 'g') {
        this.glissandoBlock();
        return true;
      }
      if (code === 'KeyH' || k === 'h') {
        this.humanizeBlock();
        return true;
      }
    }
    if (e.altKey && (code === 'KeyI' || key === 'i' || key === 'I')) {
      this.interpolateBlock();
      return true;
    }
    if (e.altKey && (code === 'BracketLeft' || key === '[' || key === '{')) {
      this.shrinkBlock();
      return true;
    }
    if (e.altKey && (code === 'BracketRight' || key === ']' || key === '}')) {
      this.expandBlock();
      return true;
    }

    if (mod) {
      if (key === 'c' || key === 'C') {
        this.copy();
        return true;
      }
      if (key === 'v' || key === 'V') {
        this.paste();
        return true;
      }
      if (key === 'x' || key === 'X') {
        this.cut();
        return true;
      }
      if (key === 'd' || key === 'D') {
        this.duplicate();
        return true;
      }
      if (key === 'a' || key === 'A') {
        this.anchor = { row: 0, track: 0 };
        this.cursor = { row: pat.lines - 1, track: this.tracks - 1, col: this.cursor.col };
        this.ensureVisible(this.cursor.row);
        this.draw();
        this.host.onCursor();
        return true;
      }
    }

    const move = (dr: number, dt = 0, dc = 0) => {
      this.cursor.row = Math.max(0, Math.min(pat.lines - 1, this.cursor.row + dr));
      if (dt) {
        this.cursor.track = (this.cursor.track + dt + this.tracks) % this.tracks;
      }
      if (dc) {
        let col = this.cursor.col + dc;
        if (col < 0) {
          this.cursor.track = (this.cursor.track - 1 + this.tracks) % this.tracks;
          col = 3;
        } else if (col > 3) {
          this.cursor.track = (this.cursor.track + 1) % this.tracks;
          col = 0;
        }
        this.cursor.col = col;
      }
      if (!e.shiftKey) this.anchor = { row: this.cursor.row, track: this.cursor.track };
      this.ensureVisible(this.cursor.row);
      this.draw();
      this.host.onCursor();
    };

    switch (key) {
      case 'ArrowUp':
        move(-1);
        return true;
      case 'ArrowDown':
        move(1);
        return true;
      case 'ArrowLeft':
        move(0, 0, -1);
        return true;
      case 'ArrowRight':
        move(0, 0, 1);
        return true;
      case 'PageUp':
        move(-16);
        return true;
      case 'PageDown':
        move(16);
        return true;
      case 'Home':
        this.cursor.row = 0;
        if (!e.shiftKey) this.anchor = { row: 0, track: this.cursor.track };
        this.ensureVisible(0);
        this.draw();
        this.host.onCursor();
        return true;
      case 'End':
        this.cursor.row = pat.lines - 1;
        if (!e.shiftKey) this.anchor = { row: this.cursor.row, track: this.cursor.track };
        this.ensureVisible(this.cursor.row);
        this.draw();
        this.host.onCursor();
        return true;
      case 'Tab':
        move(0, e.shiftKey ? -1 : 1);
        return true;
      case 'Enter':
        this.advance();
        this.draw();
        this.host.onCursor();
        return true;
      case 'Delete':
      case 'Backspace':
        this.clear();
        return true;
      default:
        break;
    }

    const cell = this.cellNow();
    if (!cell) return false;

    if (this.cursor.col === 0) {
      if (key === '0') {
        cell.note = NOTE_CUT;
        cell.chord = undefined;
        this.afterEdit();
        this.advance();
        this.draw();
        this.host.onCursor();
        return true;
      }
      if (key === '1') {
        cell.note = NOTE_OFF;
        cell.chord = undefined;
        this.afterEdit();
        this.advance();
        this.draw();
        this.host.onCursor();
        return true;
      }
      const off = NOTE_KEYS[key.toLowerCase()];
      if (off !== undefined && !e.shiftKey) {
        const degree = this.host.octave * this.host.song.tuning.divisions + off;
        cell.note = degree;
        cell.chord = undefined;
        if (cell.inst === null) cell.inst = this.host.currentInstrument;
        this.spreadChord(this.cursor.row, this.cursor.track, degree);
        this.afterEdit();
        this.advance();
        this.draw();
        this.host.onCursor();
        return true;
      }
    }

    // A new step effect can start with its letter: G–V are the commands beyond
    // the original hex table. The two digits after it are still hex.
    if (this.cursor.col === 3 && !cell.fx) {
      const code = parseFxCode(key);
      if (code !== null) {
        cell.fx = { cmd: code, val: 0 };
        this.afterEdit();
        this.draw();
        if (!stepFxInfo(code)) this.host.onStatus(`Unused effect FX ${fxCode(code)}`);
        return true;
      }
    }
    const hex = parseInt(key, 16);
    if (!Number.isNaN(hex) && key.length === 1) {
      if (this.cursor.col === 1) {
        const prev = cell.inst ?? 0;
        cell.inst = ((prev << 4) | hex) & 0xff;
        this.afterEdit();
        this.draw();
        return true;
      }
      if (this.cursor.col === 2) {
        const prev = cell.vol ?? 0;
        cell.vol = Math.min(0x40, (prev << 4) | hex);
        this.afterEdit();
        this.draw();
        return true;
      }
      if (this.cursor.col === 3) {
        if (!cell.fx) {
          cell.fx = { cmd: hex & 0xf, val: 0 };
        } else {
          cell.fx = { cmd: cell.fx.cmd, val: ((cell.fx.val << 4) | hex) & 0xff };
        }
        this.afterEdit();
        this.draw();
        return true;
      }
    }

    return false;
  }

  /**
   * Write a note at the cursor and move on, exactly as a note key does.
   * `len` gives it the chosen note length in ticks; `null` means Auto (remove
   * any old gate), and omitting `len` leaves the cell's gate alone as typing does.
   */
  insertNote(degree: number, len?: number | null): void {
    const cell = this.cellNow();
    if (!cell) return;
    const row = this.cursor.row;
    const track = this.cursor.track;
    cell.note = degree;
    cell.chord = undefined;
    if (len === null) delete cell.len;
    else if (len !== undefined) {
      const gate = this.gateFor(row, len);
      if (gate !== undefined) cell.len = gate;
    }
    if (cell.inst === null) cell.inst = this.host.currentInstrument;
    this.spreadChord(row, track, degree);
    this.afterEdit();
    this.advance();
    this.draw();
    this.host.onCursor();
  }

  /**
   * Write the chosen chord at the cursor, replacing the notes on the tracks it
   * covers. The root is the note under the cursor when there is one, so picking
   * a chord on a written note harmonises that note instead of jumping octaves;
   * on an empty cell the chord starts at the current octave's root. Returns how
   * many voices were written, so the caller can say what happened.
   */
  /**
   * The degree a chord picked at the cursor is built on: the note already under
   * the cursor, or the octave the editor is set to when that cell is empty.
   */
  chordRoot(): number {
    const cell = this.pattern?.rows[this.cursor.row]?.[this.cursor.track];
    const here = cell?.note ?? null;
    return here !== null && here >= 0 ? here : this.host.octave * this.host.song.tuning.divisions;
  }

  /**
   * Every note written on the cursor's row, across tracks and all the voices of
   * a chord cell. The spiral uses it to light the whole row, not only the one
   * note its cursor happens to sit on.
   */
  rowNotes(): number[] {
    const line = this.pattern?.rows[this.cursor.row];
    if (!line) return [];
    const out: number[] = [];
    for (const cell of line) {
      for (const note of cellNotes(cell)) {
        if (!out.includes(note)) out.push(note);
      }
    }
    return out;
  }

  /**
   * The chosen shape as it applies to `root` in the tuning that is loaded now.
   * The in-scale chord is not a constant: it is the scale's own third, fifth and
   * seventh over that root, so it is rebuilt here rather than trusted from the
   * moment it was picked — change the scale and the chord follows it.
   */
  private chordAt(root: number): ChordShape | null {
    const chosen = this.host.chord;
    if (!chosen) return null;
    if (chosen.id !== SCALE_CHORD_ID) return chosen;
    // Null when the loaded scale cannot stack a chord: writing the shape it had
    // in the previous tuning would be exactly the silent wrongness the wheel
    // now warns about.
    return scaleChord(this.host.song.tuning, root);
  }

  /**
   * Write a whole chord into one cell of the selected track, in the writer's
   * inversion and voicing, and raise that track's voice count to hold every
   * voice (up to MAX_VOICES). The chord stays on that track, in stacked pitch
   * columns, and the tracks after it are left alone.
   */
  private gateFor(row: number, ticks: number | undefined): number | undefined {
    if (ticks === undefined) return undefined;
    const speed = Math.max(1, this.host.song.speed);
    const lines = this.pattern?.lines ?? row + 1;
    const room = Math.max(1, (lines - row) * speed);
    return Math.max(1, Math.min(Math.max(1, Math.round(ticks)), Math.round(room)));
  }

  private chordGate(row: number): number | undefined {
    return this.gateFor(
      row,
      noteLengthTicks(this.host.chordWrite.length, this.host.song.speed),
    );
  }

  private raiseTrackVoices(track: number, written: number): void {
    const data = this.host.song.tracks[track];
    if (!data) return;
    const had = trackVoices(data);
    if (written > had) {
      data.voices = Math.min(MAX_VOICES, written);
      this.host.onTrackVoices?.(track, trackVoices(data));
    }
  }

  private writeChordOnTrack(
    line: Cell[],
    track: number,
    root: number,
    shape: ChordShape,
    row: number,
  ): { written: number; voices: number } {
    if (track < 0 || track >= this.host.song.tracks.length) return { written: 0, voices: 0 };
    const t = this.host.song.tuning;
    const voices = voicedCents(t, root, shape, this.host.chordWrite).length;
    if (voices === 0) return { written: 0, voices: 0 };
    const written = writeChordCell(
      line,
      track,
      root,
      shape,
      t,
      this.host.currentInstrument,
      this.host.chordWrite,
      MAX_VOICES,
      this.chordGate(row),
    );
    if (written > 0) this.raiseTrackVoices(track, written);
    return { written, voices };
  }

  /**
   * Write the chosen chord at the cursor on the selected track. The root is the
   * note under the cursor (or the editor's octave).
   */
  writeChordHere(): { written: number; tracks: number[]; voices: number } {
    const line = this.pattern?.rows[this.cursor.row];
    if (!line || !this.host.chord) return { written: 0, tracks: [], voices: 0 };
    const track = Math.max(0, Math.min(this.host.song.tracks.length - 1, this.cursor.track));
    if (!this.host.song.tracks[track]) return { written: 0, tracks: [], voices: 0 };
    const root = this.chordRoot();
    const shape = this.chordAt(root);
    if (!shape) return { written: 0, tracks: [track], voices: 0 };
    const { written, voices } = this.writeChordOnTrack(
      line,
      track,
      root,
      shape,
      this.cursor.row,
    );
    if (written === 0) return { written: 0, tracks: [track], voices };
    this.afterEdit();
    this.draw();
    this.host.onCursor();
    return { written, tracks: [track], voices };
  }

  /**
   * Write held Snail Keys degrees as one chord in the cursor cell. The keys
   * keep their own order, the cell keeps its instrument, and the track's voice
   * count rises to fit the chord (up to MAX_VOICES). The cursor then advances
   * like a note write, so the next chord can land on the next row.
   */
  writeHeldChord(degrees: number[]): { written: number; tracks: number[]; voices: number } {
    const row = this.cursor.row;
    const line = this.pattern?.rows[row];
    if (!line || this.host.song.tracks.length === 0) {
      return { written: 0, tracks: [], voices: 0 };
    }
    const track = Math.max(0, Math.min(this.host.song.tracks.length - 1, this.cursor.track));
    if (!this.host.song.tracks[track]) return { written: 0, tracks: [], voices: 0 };
    const notes = [
      ...new Set(degrees.filter((d) => Number.isFinite(d) && d >= 0)),
    ].sort((a, b) => a - b);
    if (notes.length === 0) return { written: 0, tracks: [track], voices: 0 };
    const written = writeChordDegrees(
      line,
      track,
      notes,
      this.host.currentInstrument,
      MAX_VOICES,
      this.chordGate(row),
    );
    if (written === 0) return { written: 0, tracks: [track], voices: notes.length };
    this.raiseTrackVoices(track, written);
    this.afterEdit();
    this.advance();
    this.draw();
    this.host.onCursor();
    return { written, tracks: [track], voices: notes.length };
  }

  /**
   * Write a chord on a row other than the cursor's, still on the selected
   * track. The pickers' record button uses it: what the pointer rested on is
   * written where the transport is, so sweeping the ring while the song plays
   * builds the pattern in time.
   */
  recordChordAt(row: number, shape: ChordShape, root: number): { written: number; voices: number } {
    const line = this.pattern?.rows[row];
    if (!line) return { written: 0, voices: 0 };
    const track = Math.max(0, Math.min(this.host.song.tracks.length - 1, this.cursor.track));
    if (!this.host.song.tracks[track]) return { written: 0, voices: 0 };
    const { written, voices } = this.writeChordOnTrack(line, track, root, shape, row);
    if (written === 0) return { written: 0, voices };
    this.afterEdit();
    this.draw();
    return { written, voices };
  }

  /**
   * Write one note on any row and track without moving the cursor: a click in
   * the piano roll. The cell keeps its instrument, volume and effect. A click
   * adds to the cell's chord rather than replacing it. If the track's voice
   * limit is too low for the new note, the piano roll raises the limit to fit,
   * up to MAX_VOICES; only a cell already at that limit keeps its old notes.
   * `len` gives the new note an explicit gate, as a drag after the click draws
   * it; a plain click leaves the tracker's next-event length.
   */
  writeNoteAt(row: number, track: number, degree: number, len?: number): boolean {
    const cell = this.pattern?.rows[row]?.[track];
    if (!cell || !Number.isFinite(degree) || degree < 0) return false;
    const hadNotes = cellNotes(cell).length > 0;
    const result = addCellNote(cell, this.host.song.tracks[track], degree);
    if (result !== 'added') return result === 'present';
    if (cell.inst === null) cell.inst = this.host.currentInstrument;
    // A cell that held only a gate has no timing of its own: the new note must
    // not inherit the gate's length and become a bar of the wrong size.
    if (!hadNotes) {
      delete cell.at;
      delete cell.len;
      delete cell.dup;
    }
    if (len !== undefined) cell.len = Math.max(1, Math.round(len));
    // Keep every voice the cell and the earlier held bars need together. A
    // chord added below a held note raises the limit by both counts; a plain
    // add below a bar the piano roll just pinned raises it to two. The write
    // owns the mutation, so its undo snapshot carries the old limit back.
    const song = this.host.song;
    const tr = song.tracks[track];
    if (tr && this.pattern) {
      const needed = voicesNeededAt(this.pattern, track, row, cellNotes(cell).length, song);
      if (needed > trackVoices(tr)) tr.voices = needed;
    }
    this.afterEdit();
    this.draw();
    return true;
  }

  /**
   * Remove one voice from a cell without committing. A primary note hands over
   * to the next chord voice; the cell's instrument and levels are left alone,
   * because erasing a note is not erasing the lane.
   */
  private detachNote(row: number, track: number, degree: number): boolean {
    const cell = this.pattern?.rows[row]?.[track];
    if (!cell) return false;
    let changed = false;
    if (cell.note === degree) {
      const chord = cell.chord ? [...cell.chord] : [];
      cell.note = chord.length > 0 ? chord.shift()! : null;
      cell.chord = chord.length > 0 ? chord : undefined;
      changed = true;
    } else if (cell.chord) {
      const chord = [...cell.chord];
      const at = chord.indexOf(degree);
      if (at < 0) return false;
      chord.splice(at, 1);
      cell.chord = chord.length > 0 ? chord : undefined;
      changed = true;
    }
    if (changed && cellNotes(cell).length === 0) {
      // A gate belongs to the notes that sound it. When the last voice leaves,
      // the old micro-time must not survive as an invisible property of an
      // empty cell (and reappear on the next note typed there).
      delete cell.at;
      delete cell.len;
      delete cell.dup;
    }
    return changed;
  }

  /**
   * Erase one note, or every note and gate in the cell when no degree is named.
   * The piano roll's rubber passes a degree; clearing a note-off passes none.
   */
  removeNoteAt(row: number, track: number, degree?: number): boolean {
    const pat = this.pattern;
    const cell = pat?.rows[row]?.[track];
    if (!pat || !cell) return false;
    let changed = false;
    if (degree === undefined) {
      if (
        cell.note !== null ||
        (cell.chord && cell.chord.length > 0) ||
        cell.at !== undefined ||
        cell.len !== undefined ||
        cell.dup !== undefined
      ) {
        cell.note = null;
        cell.chord = undefined;
        delete cell.at;
        delete cell.len;
        delete cell.dup;
        changed = true;
      }
    } else {
      const holds = eraseHolds(pat, [{ row, track, degree }], this.host.song);
      const restore = pinHolds(pat, holds);
      changed = this.detachNote(row, track, degree);
      if (!changed) {
        restore();
        return false;
      }
    }
    if (!changed) return false;
    this.afterEdit();
    this.draw();
    return true;
  }

  /**
   * Erase several voices as one undo step: the piano roll's selection. A voice
   * that is already gone is skipped, so a stale selection cannot resurrect it.
   */
  removeNotesAt(notes: Array<{ row: number; track: number; degree: number }>): number {
    const pat = this.pattern;
    if (!pat) return 0;
    const holds = eraseHolds(pat, notes, this.host.song);
    const restore = pinHolds(pat, holds);
    let removed = 0;
    for (const n of notes) {
      if (this.detachNote(n.row, n.track, n.degree)) removed++;
    }
    if (!removed) {
      restore();
      return 0;
    }
    this.afterEdit();
    this.draw();
    return removed;
  }

  /**
   * Transpose several voices as one undo step. Chord voices keep their place in
   * the chord; if a transposition lands on another voice in the same cell, the
   * duplicate is dropped so a bar is never drawn twice for one pitch. The
   * selected degrees are collected per cell first, so transposing the primary
   * and a chord voice together cannot depend on the order they arrive in.
   */
  transposeNotesAt(notes: NoteRef[], delta: number): number {
    const pat = this.pattern;
    if (!pat || delta === 0) return 0;
    const max = this.host.song.tuning.divisions * 12;
    const changed = transposeNotesInRows(pat.rows, notes, delta, max);
    if (changed) {
      this.afterEdit();
      this.draw();
    }
    return changed;
  }

  /**
   * Move one voice to another row and degree, keeping its cell's instrument,
   * volume and effect. On a polyphonic destination the voice joins the chord;
   * on a monophonic one it replaces what was there. One undo step for the move,
   * not one for the erase and one for the write.
   */
  moveNoteAt(
    fromRow: number,
    fromTrack: number,
    fromDegree: number,
    toRow: number,
    toTrack: number,
    toDegree: number,
  ): boolean {
    const pat = this.pattern;
    const from = pat?.rows[fromRow]?.[fromTrack];
    const to = pat?.rows[toRow]?.[toTrack];
    if (!pat || !from || !to || !Number.isFinite(toDegree) || toDegree < 0) return false;
    if (!cellNotes(from).includes(fromDegree)) return false;
    const sameCell = fromRow === toRow && fromTrack === toTrack;
    if (sameCell) {
      if (fromDegree === toDegree) return false;
      if (cellNotes(from).includes(toDegree)) this.detachNote(fromRow, fromTrack, fromDegree);
      else if (from.note === fromDegree) from.note = Math.round(toDegree);
      else if (from.chord) {
        const at = from.chord.indexOf(fromDegree);
        if (at < 0) return false;
        from.chord[at] = Math.round(toDegree);
      }
      this.afterEdit();
      this.draw();
      return true;
    }
    const target = cellNotes(to);
    if (target.includes(toDegree)) {
      // The destination already sounds this pitch, so the move only lifts the
      // voice from where it was; a duplicate voice would draw as one bar.
      const holds = moveHolds(
        pat,
        { row: fromRow, track: fromTrack, degree: fromDegree },
        { row: toRow, track: toTrack, degree: toDegree },
        this.host.song,
      );
      const restore = pinHolds(pat, holds);
      if (!this.detachNote(fromRow, fromTrack, fromDegree)) {
        restore();
        return false;
      }
      this.afterEdit();
      this.draw();
      return true;
    }
    const inst = to.inst ?? from.inst ?? this.host.currentInstrument;
    // A move carries the duration with it. Capture timing before applying any
    // hold or detaching, because an empty source cell is cleared as the last
    // voice leaves and a hold on a chord cell must not be copied to the
    // destination. An untagged source becomes an explicit gate of its current
    // drawn length, so dropping a bar somewhere else does not resize it to the
    // destination's next event. A full chord cell is replaced, not joined, so
    // it takes the moved voice's timing and keeps the source length too.
    const timing = { at: from.at, len: from.len, dup: from.dup };
    const projected = projectMove(
      pat,
      this.host.song,
      { row: fromRow, track: fromTrack, degree: fromDegree },
      { row: toRow, track: toTrack, degree: toDegree },
    );
    if (!projected) return false;
    const joins = projected.joins;
    const holds = moveHolds(
      pat,
      { row: fromRow, track: fromTrack, degree: fromDegree },
      { row: toRow, track: toTrack, degree: toDegree },
      this.host.song,
    );
    const restore = pinHolds(pat, holds);
    if (!this.detachNote(fromRow, fromTrack, fromDegree)) {
      restore();
      return false;
    }
    if (!joins) {
      to.at = timing.at;
      to.len = projected.len;
      to.dup = timing.dup;
      // An empty cell, a monophonic one already sounding, or a full chord:
      // the moved note becomes the cell's note, as typing over it would be. A
      // drag can always land somewhere, and one undo puts the old note back.
      to.note = Math.round(toDegree);
      to.chord = undefined;
      to.voiceSpan = undefined;
    } else {
      to.chord = [...(to.chord ?? []), Math.round(toDegree)];
    }
    if (to.inst === null) to.inst = inst;
    this.afterEdit();
    this.draw();
    return true;
  }

  /**
   * Write one degree on a row other than the cursor's, on the cursor's track and
   * without moving the cursor: the spiral keys' record button while the
   * transport runs.
   */
  recordNoteAt(row: number, degree: number, len?: number | null): boolean {
    const cell = this.pattern?.rows[row]?.[this.cursor.track];
    if (!cell) return false;
    cell.note = degree;
    cell.chord = undefined;
    if (len === null) delete cell.len;
    else if (len !== undefined) {
      const gate = this.gateFor(row, len);
      if (gate !== undefined) cell.len = gate;
    }
    if (cell.inst === null) cell.inst = this.host.currentInstrument;
    this.afterEdit();
    this.draw();
    return true;
  }

  /**
   * Write held degrees on a row other than the cursor's, on the cursor's track
   * and without moving the cursor: the on-screen piano keys' record switch
   * while the transport runs. One degree writes a plain note; two or more write
   * one chord cell. `velocity` (1..127) sets the cell's volume column, so the
   * piano's velocity reaches playback. `len` is the shared note length in ticks;
   * undefined or null keeps Auto and clears any old gate.
   */
  recordHeldNotesAt(
    row: number,
    degrees: number[],
    len?: number | null,
    velocity?: number,
  ): { written: number; voices: number } {
    const line = this.pattern?.rows[row];
    if (!line) return { written: 0, voices: 0 };
    const track = Math.max(0, Math.min(this.host.song.tracks.length - 1, this.cursor.track));
    if (!this.host.song.tracks[track]) return { written: 0, voices: 0 };
    const notes = [
      ...new Set(degrees.filter((d) => Number.isFinite(d) && d >= 0)),
    ].sort((a, b) => a - b);
    if (notes.length === 0) return { written: 0, voices: 0 };
    const gate = len === null || len === undefined ? undefined : this.gateFor(row, len);
    const written = writeChordDegrees(
      line,
      track,
      notes,
      this.host.currentInstrument,
      MAX_VOICES,
      gate,
    );
    if (written === 0) return { written: 0, voices: notes.length };
    const cell = line[track];
    if (cell && velocity !== undefined && Number.isFinite(velocity)) {
      cell.vol = Math.max(0, Math.min(64, Math.round((velocity / 127) * 64)));
    }
    this.raiseTrackVoices(track, written);
    this.afterEdit();
    this.draw();
    return { written, voices: notes.length };
  }

  /** The cell a client point falls on — where a chord dragged out of the wheel
   * would land. Null when the point is not over a row and track. */
  cellAtPoint(clientX: number, clientY: number): { row: number; track: number } | null {
    const pat = this.pattern;
    if (!pat) return null;
    const rect = this.canvas.getBoundingClientRect();
    const x = clientX - rect.left;
    const y = clientY - rect.top;
    if (x < this.leftW || x >= this.leftW + this.tracks * this.trackW) return null;
    if (y < 0 || y >= rect.height) return null;
    const track = Math.floor((x - this.leftW) / this.trackW);
    const row = this.scroll + Math.floor(y / this.lineH);
    if (track < 0 || track >= this.tracks || row < 0 || row >= pat.lines) return null;
    return { row, track };
  }

  /** Draw, or clear, the target a dragged shape would be written to. */
  setChordDrop(target: { row: number; track: number } | null): void {
    const same =
      (!this.chordDrop && !target) ||
      (!!this.chordDrop &&
        !!target &&
        this.chordDrop.row === target.row &&
        this.chordDrop.track === target.track);
    if (same) return;
    this.chordDrop = target;
    this.draw();
  }

  /**
   * Write a shape dragged out of the wheel at the cell it was let go on: the row
   * is the chord's row and the track it lands on is its bass, so a drag places a
   * chord anywhere in the song instead of only at the cursor. Null when the drop
   * missed the grid.
   */
  dropChord(
    shape: ChordShape,
    clientX: number,
    clientY: number,
  ): { row: number; track: number; written: number; tracks: number[]; voices: number } | null {
    const target = this.cellAtPoint(clientX, clientY);
    const pat = this.pattern;
    if (!target || !pat) {
      this.setChordDrop(null);
      return null;
    }
    this.setChordDrop(null);
    const line = pat.rows[target.row];
    if (!line) return null;
    const t = this.host.song.tuning;
    const cell = line[target.track];
    const here = cell?.note ?? null;
    const root = here !== null && here >= 0 ? here : this.host.octave * t.divisions;
    // The in-scale shape is rebuilt where it lands: it is the scale over that
    // root, not the chord it happened to be over the cursor.
    const at = shape.id === SCALE_CHORD_ID ? scaleChord(t, root) : shape;
    const tracks = [target.track];
    if (!at) return { ...target, written: 0, tracks, voices: 0 };
    const { written, voices } = this.writeChordOnTrack(
      line,
      target.track,
      root,
      at,
      target.row,
    );
    if (written === 0) return { ...target, written: 0, tracks, voices };
    // The cursor follows the drop, so the next typed note lands where the chord
    // was placed rather than somewhere the pointer never went.
    this.cursor = { row: target.row, track: target.track, col: this.cursor.col };
    this.anchor = { row: target.row, track: target.track };
    this.ensureVisible(target.row);
    this.afterEdit();
    this.draw();
    this.host.onCursor();
    return { ...target, written, tracks, voices };
  }

  /**
   * What a clear would touch: the lane under the cursor of the track under the
   * cursor, named so the ask can read it back to the user. Clearing is no longer
   * a whole-pattern action, because one click that empties eight tracks is a
   * click you regret.
   */
  clearTarget(): {
    pattern: string;
    track: number;
    trackName: string;
    lane: Lane;
    laneName: string;
    rows: number;
  } | null {
    const pat = this.pattern;
    const track = this.host.song.tracks[this.cursor.track];
    if (!pat || !track) return null;
    const lane = Math.max(0, Math.min(3, this.cursor.col)) as Lane;
    return {
      pattern: pat.name || `Pattern ${this.host.patternIndex + 1}`,
      track: this.cursor.track,
      trackName: track.name,
      lane,
      laneName: LANE_NAMES[lane],
      rows: pat.rows.length,
    };
  }

  /**
   * Wipe one lane of the cursor's track, or every lane of it, as one undo step.
   * Returns how many cells actually held something, so an already-empty lane
   * reports instead of leaving an undo step behind.
   */
  clearLane(lane: Lane | 'all'): number {
    const pat = this.pattern;
    const track = this.host.song.tracks[this.cursor.track];
    const t = this.cursor.track;
    if (!pat || !track) return 0;
    let wiped = 0;
    for (const row of pat.rows) {
      const cell = row[t];
      if (!cell) continue;
      if (lane === 'all') {
        if (!isBlank(cell)) wiped++;
        row[t] = emptyCell();
        continue;
      }
      if (cell[LANE_FIELDS[lane]] === null) continue;
      cell[LANE_FIELDS[lane]] = null;
      wiped++;
    }
    const what = lane === 'all' ? 'every lane' : `the ${LANE_NAMES[lane]} lane`;
    if (wiped === 0) {
      this.host.onStatus(`${track.name} is already empty in ${what}`);
      return 0;
    }
    this.afterEdit();
    this.draw();
    this.host.onCursor();
    this.host.onStatus(`Cleared ${what} of ${track.name} — ⌘Z to undo`);
    return wiped;
  }

  /**
   * Write the chosen chord where a root was typed: the whole chord goes into
   * that row's cell on the same track, raising the track's voice count to fit.
   */
  private spreadChord(row: number, track: number, root: number): void {
    const shape = this.chordAt(root);
    const line = this.pattern?.rows[row];
    if (!shape || !line) return;
    this.writeChordOnTrack(line, track, root, shape, row);
  }

  /* ------------------------------------------------------------ block edits */

  /** Rows and tracks the block covers, for the toolbar's label. */
  blockInfo(): { from: number; to: number; rows: number; tracks: number } | null {
    const sel = this.selection();
    if (!sel) return null;
    return { from: sel.r0, to: sel.r1, rows: sel.r1 - sel.r0 + 1, tracks: sel.t1 - sel.t0 + 1 };
  }

  /** Move every note in the block by `delta` degrees of the current tuning. */
  transposeBlock(delta: number): void {
    if (delta === 0) return;
    const rows = this.blockInfo()?.rows ?? 1;
    this.transpose(delta);
    this.host.onCursor();
    this.host.onStatus(`Transposed ${rows} row(s) by ${delta > 0 ? '+' : ''}${delta} degree(s)`);
  }

  /** Move the block by whole periods (an octave in an octave-period tuning). */
  transposePeriodBlock(direction: number): void {
    this.transposeBlock(direction * this.host.song.tuning.divisions);
  }

  /**
   * Move every note in the pattern by whole octaves, as the native toolbar's
   * - Oct / + Oct buttons do. The cursor and block selection stay where they
   * were; the whole grid is the selection for the one edit.
   */
  transposeOctave(direction: number): void {
    const pat = this.pattern;
    if (!pat || direction === 0) return;
    const sel: Selection = {
      r0: 0,
      r1: pat.lines - 1,
      t0: 0,
      t1: Math.max(0, this.tracks - 1),
    };
    const moved = this.transposeRange(sel, direction * this.host.song.tuning.divisions);
    if (moved === 0) {
      this.host.onStatus('No notes to transpose');
      return;
    }
    this.host.onCursor();
    this.host.onStatus(
      direction > 0
        ? 'Transposed the pattern up one octave'
        : 'Transposed the pattern down one octave',
    );
  }

  /**
   * Fill the block's volume or FX argument linearly between its first and last
   * rows, per track. Only the column the cursor sits in is touched, so the
   * other columns keep whatever they held.
   */
  interpolateBlock(): void {
    const sel = this.selection();
    const pat = this.pattern;
    const col = this.cursor.col;
    if (!sel || !pat) return;
    if (col !== 2 && col !== 3) {
      this.host.onStatus('Interpolate: put the cursor in the volume or FX column');
      return;
    }
    const n = sel.r1 - sel.r0;
    if (n < 2) {
      this.host.onStatus('Interpolate: select at least three rows');
      return;
    }
    let touched = 0;
    for (let t = sel.t0; t <= sel.t1; t++) {
      const cellAt = (r: number): Cell | undefined => pat.rows[r]?.[t];
      const first = cellAt(sel.r0);
      const last = cellAt(sel.r1);
      if (!first || !last) continue;
      const a = col === 2 ? first.vol : (first.fx?.val ?? null);
      const b = col === 2 ? last.vol : (last.fx?.val ?? null);
      if (a === null || b === null) continue;
      const cmd = first.fx?.cmd ?? 0;
      for (let i = 1; i < n; i++) {
        const cell = cellAt(sel.r0 + i);
        if (!cell) continue;
        const value = Math.round(a + ((b - a) * i) / n);
        if (col === 2) {
          cell.vol = Math.max(0, Math.min(0x40, value));
        } else {
          if (!cell.fx) cell.fx = { cmd, val: 0 };
          cell.fx.val = Math.max(0, Math.min(0xff, value));
        }
        touched++;
      }
    }
    this.afterEdit();
    this.draw();
    this.host.onStatus(
      touched
        ? `Interpolated ${touched} ${col === 2 ? 'volume' : 'FX'} cell(s) over ${n + 1} rows`
        : 'Interpolate: the block ends need a value in this column',
    );
  }

  /** Halve the block: keep every other row and pull the rest up. */
  shrinkBlock(): void {
    this.scaleBlock(false);
  }

  /** Double the block: every row is copied once, pushing the rest down. */
  expandBlock(): void {
    this.scaleBlock(true);
  }

  /** A copy of the selected rectangle, with the selection's bounds. */
  private blockSlice(): { r0: number; r1: number; t0: number; t1: number; block: Cell[][] } | null {
    const sel = this.selection();
    const pat = this.pattern;
    if (!sel || !pat) return null;
    const block: Cell[][] = [];
    for (let r = sel.r0; r <= sel.r1; r++) {
      const row: Cell[] = [];
      for (let t = sel.t0; t <= sel.t1; t++) row.push(pat.rows[r]?.[t] ?? emptyCell());
      block.push(row);
    }
    return { ...sel, block };
  }

  /** Put a transformed rectangle back and commit it as one undo step. */
  private writeBlock(slice: { r0: number; t0: number; block: Cell[][] }): void {
    const pat = this.pattern;
    if (!pat) return;
    for (let r = 0; r < slice.block.length; r++) {
      const row = pat.rows[slice.r0 + r];
      if (!row) continue;
      for (let t = 0; t < slice.block[r]!.length; t++) row[slice.t0 + t] = slice.block[r]![t]!;
    }
    this.afterEdit();
    this.draw();
    this.host.onCursor();
  }

  private noBlock(op: string): void {
    this.host.onStatus(`${op}: click a cell to start a block`);
  }

  /** Retrograde the block: its last row becomes its first, cell fields intact. */
  reverseBlock(): void {
    const slice = this.blockSlice();
    if (!slice) return this.noBlock('Reverse');
    const rows = slice.r1 - slice.r0 + 1;
    if (rows < 2) {
      this.host.onStatus('Reverse: select at least two rows');
      return;
    }
    reverseRows(slice.block);
    this.writeBlock(slice);
    const tracks = slice.t1 - slice.t0 + 1;
    this.host.onStatus(`Reversed ${rows} row(s) across ${tracks} track${tracks === 1 ? '' : 's'}`);
  }

  /** Mirror the block's notes around one pitch axis taken from the whole block. */
  invertBlock(): void {
    const slice = this.blockSlice();
    if (!slice) return this.noBlock('Invert');
    const changed = invertPitches(slice.block, this.host.song.tuning.divisions * 12);
    if (!changed) {
      this.host.onStatus('Invert: the block needs notes at two or more pitches');
      return;
    }
    this.writeBlock(slice);
    this.host.onStatus(`Inverted ${changed} note(s) around the block's pitch axis`);
  }

  /** Fill empty rows between a track's first and last note with a line. */
  glissandoBlock(): void {
    const slice = this.blockSlice();
    if (!slice) return this.noBlock('Glissando');
    const written = fillGlissando(slice.block);
    if (!written) {
      this.host.onStatus('Glissando: put a note at each end of a track in the block');
      return;
    }
    this.writeBlock(slice);
    this.host.onStatus(`Glissando filled ${written} empty row(s) between notes`);
  }

  /** Vary the velocity of every note in the block. */
  humanizeBlock(): void {
    const slice = this.blockSlice();
    if (!slice) return this.noBlock('Humanize');
    const changed = humanizeVelocity(slice.block);
    if (!changed) {
      this.host.onStatus('Humanize: no note velocities changed in the block');
      return;
    }
    this.writeBlock(slice);
    this.host.onStatus(`Humanized ${changed} note(s) — ⌘Z to undo`);
  }

  /**
   * Rescale the selected rows in place. The pattern keeps its length, so rows
   * pushed past the end are dropped; the status bar says how many.
   */
  private scaleBlock(expand: boolean): void {
    const sel = this.selection();
    const pat = this.pattern;
    if (!sel || !pat) return;
    const lines = pat.lines;
    const rows = sel.r1 - sel.r0 + 1;
    const before = pat.rows.slice(0, sel.r0);
    const block = pat.rows.slice(sel.r0, sel.r1 + 1).map((row) => row.map(cloneCell));
    const after = pat.rows.slice(sel.r1 + 1).map((row) => row.map(cloneCell));

    const scaled: Cell[][] = [];
    if (expand) {
      // Each row is written twice; the cells themselves are cloned so the two
      // copies never share an object.
      for (const row of block) {
        scaled.push(row.map(cloneCell));
        scaled.push(row.map(cloneCell));
      }
    } else {
      for (let i = 0; i < block.length; i += 2) scaled.push(block[i]!);
    }

    const merged = [...before, ...scaled, ...after];
    const kept = merged.slice(0, lines);
    const lost = Math.max(0, merged.length - lines);
    while (kept.length < lines) kept.push(Array.from({ length: this.tracks }, () => emptyCell()));
    pat.rows = kept;

    this.anchor = { row: sel.r0, track: sel.t0 };
    this.cursor.row = Math.min(sel.r0 + Math.max(0, scaled.length - 1), lines - 1);
    this.afterEdit();
    this.draw();
    this.host.onCursor();
    const verb = expand ? 'Expanded' : 'Shrank';
    const tail = lost ? `, ${lost} row(s) fell off the end` : '';
    this.host.onStatus(`${verb} ${rows} row(s) into ${scaled.length}${tail}`);
  }

  private transpose(delta: number): void {
    const sel = this.selection();
    if (!sel) return;
    this.transposeRange(sel, delta);
  }

  /** Shift the notes inside `sel` by `delta` degrees; returns how many moved. */
  private transposeRange(sel: Selection, delta: number): number {
    const pat = this.pattern;
    if (!pat) return 0;
    const max = this.host.song.tuning.divisions * 12;
    let moved = 0;
    for (let r = sel.r0; r <= sel.r1; r++) {
      const row = pat.rows[r];
      if (!row) continue;
      for (let t = sel.t0; t <= sel.t1; t++) {
        const cell = row[t];
        if (!cell || cell.note === null) continue;
        if (cell.note < 0) continue;
        cell.note = Math.max(0, Math.min(max, cell.note + delta));
        if (cell.chord) {
          cell.chord = cell.chord.map((n) => Math.max(0, Math.min(max, n + delta)));
        }
        moved++;
      }
    }
    if (moved === 0) return 0;
    this.afterEdit();
    this.draw();
    return moved;
  }

  private clear(): void {
    const sel = this.selection();
    const pat = this.pattern;
    if (!sel || !pat) return;
    const single = sel.r0 === sel.r1 && sel.t0 === sel.t1;
    for (let r = sel.r0; r <= sel.r1; r++) {
      const row = pat.rows[r];
      if (!row) continue;
      for (let t = sel.t0; t <= sel.t1; t++) {
        const cell = row[t];
        if (!cell) continue;
        if (single) {
          if (this.cursor.col === 0) {
            cell.note = null;
            cell.chord = undefined;
          }
          else if (this.cursor.col === 1) cell.inst = null;
          else if (this.cursor.col === 2) cell.vol = null;
          else cell.fx = null;
        } else {
          row[t] = emptyCell();
        }
      }
    }
    this.afterEdit();
    this.draw();
  }

  private selectedCells(): Cell[][] | null {
    const sel = this.selection();
    const pat = this.pattern;
    if (!sel || !pat) return null;
    const block: Cell[][] = [];
    for (let r = sel.r0; r <= sel.r1; r++) {
      const line: Cell[] = [];
      for (let t = sel.t0; t <= sel.t1; t++) {
        line.push(cloneCell(pat.rows[r]?.[t] ?? emptyCell()));
      }
      block.push(line);
    }
    return block;
  }

  private copy(): void {
    const block = this.selectedCells();
    if (!block) return;
    this.clipboard = block;
    const rows = block.length;
    const tracks = block[0]?.length ?? 0;
    this.host.onStatus(`Copied ${rows} × ${tracks} block`);
  }

  /** Cut copies the whole selected cells, then blanks them in one undo step. */
  private cut(): void {
    const block = this.selectedCells();
    const sel = this.selection();
    const pat = this.pattern;
    if (!block || !sel || !pat) return;
    let cleared = 0;
    for (let r = sel.r0; r <= sel.r1; r++) {
      const row = pat.rows[r];
      if (!row) continue;
      for (let t = sel.t0; t <= sel.t1; t++) {
        if (row[t] && hasCellData(row[t]!)) cleared++;
      }
    }
    if (cleared === 0) {
      this.host.onStatus('Nothing to cut in the selection');
      return;
    }
    this.clipboard = block;
    for (let r = sel.r0; r <= sel.r1; r++) {
      const row = pat.rows[r];
      if (!row) continue;
      for (let t = sel.t0; t <= sel.t1; t++) row[t] = emptyCell();
    }
    this.afterEdit();
    this.draw();
    this.host.onStatus(`Cut ${cleared} cell(s)`);
  }

  /**
   * Insert or delete a row at the cursor. The pattern keeps its length: rows
   * past the end fall off, and the freed end is blank. A single track shifts
   * only its own cell column; all-tracks shifts whole rows.
   */
  private editRow(mode: 'insert-track' | 'insert-all' | 'delete-track' | 'delete-all'): void {
    const pat = this.pattern;
    if (!pat) return;
    const lines = pat.rows.length;
    const row = Math.max(0, Math.min(lines - 1, this.cursor.row));
    const track = Math.max(0, Math.min(this.tracks - 1, this.cursor.track));
    const insert = mode === 'insert-track' || mode === 'insert-all';
    const all = mode === 'insert-all' || mode === 'delete-all';
    let changed = false;
    if (all) {
      outer: for (let r = row; r < lines; r++) {
        for (let t = 0; t < this.tracks; t++) {
          const cell = pat.rows[r]?.[t];
          if (cell && !isBlank(cell)) {
            changed = true;
            break outer;
          }
        }
      }
      if (changed) {
        if (insert) {
          for (let r = lines - 1; r > row; r--) {
            pat.rows[r] = pat.rows[r - 1]!.map((cell) => cloneCell(cell));
          }
          pat.rows[row] = Array.from({ length: this.tracks }, () => emptyCell());
        } else {
          for (let r = row; r < lines - 1; r++) {
            pat.rows[r] = pat.rows[r + 1]!.map((cell) => cloneCell(cell));
          }
          pat.rows[lines - 1] = Array.from({ length: this.tracks }, () => emptyCell());
        }
      }
    } else {
      for (let r = row; r < lines; r++) {
        const cell = pat.rows[r]?.[track];
        if (cell && !isBlank(cell)) {
          changed = true;
          break;
        }
      }
      if (changed) {
        if (insert) {
          for (let r = lines - 1; r > row; r--) {
            pat.rows[r]![track] = cloneCell(pat.rows[r - 1]?.[track] ?? emptyCell());
          }
          pat.rows[row]![track] = emptyCell();
        } else {
          for (let r = row; r < lines - 1; r++) {
            pat.rows[r]![track] = cloneCell(pat.rows[r + 1]?.[track] ?? emptyCell());
          }
          pat.rows[lines - 1]![track] = emptyCell();
        }
      }
    }
    if (!changed) {
      this.host.onStatus(insert ? 'Insert row: nothing below to move' : 'Delete row: the rows below are already empty');
      return;
    }
    this.cursor.row = row;
    this.cursor.track = track;
    this.anchor = { row, track };
    this.afterEdit();
    this.ensureVisible(row);
    this.draw();
    this.host.onCursor();
    if (insert) {
      this.host.onStatus(all ? `Inserted empty row at row ${row} on all tracks` : `Inserted empty row at row ${row} on track ${track + 1}`);
    } else {
      this.host.onStatus(all ? `Deleted row ${row} on all tracks` : `Deleted row ${row} on track ${track + 1}`);
    }
  }

  /**
   * Duplicate the selected cell at the next edit step, or the selected block
   * directly below itself. The whole cell is cloned, timing and chord included.
   */
  private duplicate(): void {
    const sel = this.selection();
    const pat = this.pattern;
    if (!sel || !pat) return;
    const lines = pat.rows.length;
    const rows = sel.r1 - sel.r0 + 1;
    const tracks = sel.t1 - sel.t0 + 1;
    if (rows === 1 && tracks === 1) {
      const source = pat.rows[sel.r0]?.[sel.t0];
      const step = Math.max(1, Math.max(0, Math.round(this.host.step)));
      const target = Math.min(lines - 1, sel.r0 + step);
      if (!source || !hasCellData(source)) {
        this.host.onStatus('Duplicate: the cell is empty');
        return;
      }
      if (target <= sel.r0) {
        this.host.onStatus('Duplicate: no room below the cursor row');
        return;
      }
      const replaced = Boolean(pat.rows[target]?.[sel.t0] && hasCellData(pat.rows[target]![sel.t0]!));
      pat.rows[target]![sel.t0] = cloneCell(source);
      this.cursor = { row: target, track: sel.t0, col: this.cursor.col };
      this.anchor = { row: target, track: sel.t0 };
      this.ensureVisible(target);
      this.afterEdit();
      this.draw();
      this.host.onCursor();
      this.host.onStatus(replaced ? `Duplicated cell to row ${target} (overwrites)` : `Duplicated cell to row ${target}`);
      return;
    }
    const start = sel.r1 + 1;
    if (start >= lines) {
      this.host.onStatus('Duplicate: the selection ends at the last row');
      return;
    }
    const block = this.selectedCells();
    if (!block || !block.some((line) => line.some((cell) => hasCellData(cell)))) {
      this.host.onStatus('Duplicate: the block is empty');
      return;
    }
    let written = 0;
    for (let r = 0; r < block.length; r++) {
      const dst = start + r;
      if (dst >= lines) break;
      for (let t = 0; t < block[r]!.length; t++) {
        pat.rows[dst]![sel.t0 + t] = cloneCell(block[r]![t]!);
      }
      written++;
    }
    if (written === 0) {
      this.host.onStatus('Duplicate: the selection ends at the last row');
      return;
    }
    const clipped = block.length - written;
    this.anchor = { row: start, track: sel.t0 };
    this.cursor = { row: start + written - 1, track: sel.t1, col: this.cursor.col };
    this.ensureVisible(this.cursor.row);
    this.afterEdit();
    this.draw();
    this.host.onCursor();
    this.host.onStatus(
      clipped > 0
        ? `Duplicated ${written} row(s) at row ${start} — ${clipped} row(s) clipped at the pattern end`
        : `Duplicated ${written} row(s) at row ${start}`,
    );
  }

  /** Add or remove one note column (voice) on the cursor track. */
  private changeNoteColumns(delta: number): void {
    const track = this.cursor.track;
    const data = this.host.song.tracks[track];
    if (!data) return;
    const before = trackVoices(data);
    const next = Math.max(1, Math.min(MAX_VOICES, before + delta));
    const label = `Track ${String(track + 1).padStart(2, '0')}`;
    if (next === before) {
      this.host.onStatus(`${label}: already at ${next} note column(s)`);
      return;
    }
    data.voices = next;
    this.host.onTrackVoices?.(track, next);
    this.host.onEdited();
    this.host.onStatus(`${label}: ${next} note column(s)`);
  }

  /** Mute or solo the cursor track from the grid. */
  private toggleTrackMix(kind: 'mute' | 'solo'): void {
    const track = this.cursor.track;
    const t = this.host.song.tracks[track];
    if (!t) return;
    const label = `Track ${String(track + 1).padStart(2, '0')}`;
    if (kind === 'mute') {
      if (t.freeze) t.freeze.wasMuted = !t.freeze.wasMuted;
      else t.mute = !t.mute;
      const muted = t.freeze ? Boolean(t.freeze.wasMuted) : Boolean(t.mute);
      this.refreshHeads();
      this.host.onEdited();
      this.host.onStatus(muted ? `${label}: muted` : `${label}: unmuted`);
    } else {
      t.solo = !t.solo;
      this.refreshHeads();
      this.host.onEdited();
      this.host.onStatus(t.solo ? `${label}: solo on` : `${label}: solo off`);
    }
  }

  private selectTrack(): void {
    const pat = this.pattern;
    if (!pat) return;
    this.anchor = { row: 0, track: this.cursor.track };
    this.cursor.row = pat.lines - 1;
    this.ensureVisible(this.cursor.row);
    this.draw();
    this.host.onCursor();
    this.host.onStatus(`Selected track ${this.cursor.track + 1}`);
  }

  private selectRow(): void {
    const pat = this.pattern;
    if (!pat) return;
    this.anchor = { row: this.cursor.row, track: 0 };
    this.cursor.track = this.tracks - 1;
    this.draw();
    this.host.onCursor();
    this.host.onStatus(`Selected row ${this.cursor.row}`);
  }

  private collapseSelection(): void {
    this.anchor = { row: this.cursor.row, track: this.cursor.track };
    this.draw();
    this.host.onCursor();
    this.host.onStatus('Selection cleared');
  }

  private stepBy(delta: number): void {
    if (!this.host.setStep) return;
    const next = Math.max(0, Math.min(16, this.host.step + delta));
    this.host.setStep(next);
    this.host.onStatus(`Edit step ${next}`);
  }

  private paste(): void {
    const pat = this.pattern;
    if (!pat || !this.clipboard) return;
    for (let r = 0; r < this.clipboard.length; r++) {
      const targetRow = pat.rows[this.cursor.row + r];
      if (!targetRow) break;
      for (let t = 0; t < this.clipboard[r]!.length; t++) {
        const targetTrack = this.cursor.track + t;
        if (targetTrack >= this.tracks) break;
        targetRow[targetTrack] = cloneCell(this.clipboard[r]![t]!);
      }
    }
    this.afterEdit();
    this.draw();
  }

  private afterEdit(): void {
    this.host.onEdited();
  }
}
