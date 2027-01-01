// The on-screen piano keys: Daruma's own performance keyboard, in the shape of
// Reason's On-screen Piano Keys window. One key per degree of the loaded tuning,
// with dark keys at the tuning's nearest piano cents, so 12-EDO reads as a piano
// and 31-EDO shows its own steps. The keyboard plays through the selected
// instrument on up to four audition voices, one per held key, so releasing one
// key never cuts another. Mouse and computer keys play; Repeat retriggers held
// keys at the row rate; Hold latches keys; Sustain keeps released keys ringing;
// Velocity and Variation set the loudness; and REC writes what is held at the
// playhead while the transport runs, velocity included in the volume column.

import { AUDITION_VOICES } from './backend';
import { addFloatingTitlebar, type FloatingPanelFrame } from './floatingwindow';
import { NOTE_KEYS } from './pattern';
import { centsOf, noteName, type Tuning } from './tuning';

export type PianoMode = 'mouse' | 'keys';
export type VelocityVariation = 'none' | 'subtle' | 'wide';

/** Where a piano puts its five black keys, in cents above the octave's root. */
export const BLACK_CENTS = [100, 300, 600, 800, 1000] as const;
export const MAX_PIANO_OCTAVE = 9;
const OVERVIEW_OCTAVES = 10;
export const BOARD_W = 632;
export const BOARD_H = 190;
const OVER_WIDTH = 884;
const OVER_HEIGHT = 34;
const BLACK_RATIO = 0.62;
const WHITE = '#e7e3db';
const BLACK = '#191a1e';
const WHITE_LINE = '#b9b4aa';

/** The degree in one octave nearest each of a piano's five black keys. */
export function pianoBlackSteps(t: Tuning): Set<number> {
  const d = Math.max(1, Math.round(t.divisions));
  const darks = new Set<number>();
  for (const target of BLACK_CENTS) {
    let best = -1;
    let bestGap = 50;
    for (let off = 0; off < d; off++) {
      const gap = Math.abs(centsOf(t, off) - target);
      if (gap < bestGap) {
        bestGap = gap;
        best = off;
      }
    }
    if (best >= 0) darks.add(best);
  }
  return darks;
}

export interface PianoKey {
  degree: number;
  /** Step inside its tuning octave. */
  step: number;
  octave: number;
  black: boolean;
  /** For a white key its index among whites; for a black key how many whites precede it. */
  whiteIndex: number;
  x: number;
  y: number;
  w: number;
  h: number;
}

/**
 * Two octaves of the tuning plus the top octave's first key. Dark keys sit over
 * the boundary between the white keys, as on a piano. `baseOctave` is the
 * app-wide octave (0–9), so the window and the pattern editor share one octave.
 */
export function pianoLayout(
  t: Tuning,
  baseOctave: number,
  width = BOARD_W,
  height = BOARD_H,
): PianoKey[] {
  const d = Math.max(1, Math.round(t.divisions));
  const darks = pianoBlackSteps(t);
  const total = 2 * d + 1;
  const octave = Math.max(0, Math.min(MAX_PIANO_OCTAVE, Math.round(baseOctave)));
  const base = octave * d;
  let whites = 0;
  for (let i = 0; i < total; i++) {
    if (!darks.has(i % d)) whites++;
  }
  const whiteW = width / Math.max(1, whites);
  const blackW = Math.min(whiteW * BLACK_RATIO, 26);
  const blackH = height * BLACK_RATIO;
  const keys: PianoKey[] = [];
  let wi = 0;
  for (let i = 0; i < total; i++) {
    const degree = base + i;
    const step = i % d;
    const black = darks.has(step);
    const line = Math.floor(i / d);
    if (black) {
      const cx = wi * whiteW;
      keys.push({
        degree,
        step,
        octave: octave + line,
        black,
        whiteIndex: wi,
        x: cx - blackW / 2,
        y: 0,
        w: blackW,
        h: blackH,
      });
    } else {
      keys.push({
        degree,
        step,
        octave: octave + line,
        black,
        whiteIndex: wi,
        x: wi * whiteW,
        y: 0,
        w: whiteW,
        h: height,
      });
      wi++;
    }
  }
  return keys;
}

/** The key under a point in board units; black keys win over the whites beneath. */
export function pianoKeyAt(keys: readonly PianoKey[], x: number, y: number): PianoKey | null {
  for (const key of keys) {
    if (!key.black) continue;
    if (x >= key.x && x <= key.x + key.w && y >= key.y && y <= key.y + key.h) return key;
  }
  for (const key of keys) {
    if (key.black) continue;
    if (x >= key.x && x <= key.x + key.w && y >= key.y && y <= key.y + key.h) return key;
  }
  return null;
}

/** A velocity after the chosen variation, clamped to MIDI's 1..127. */
export function variedVelocity(
  base: number,
  variation: VelocityVariation,
  rand: () => number = Math.random,
): number {
  const spread = variation === 'wide' ? 25 : variation === 'subtle' ? 10 : 0;
  const offset = spread > 0 ? (rand() * 2 - 1) * spread : 0;
  return Math.max(1, Math.min(127, Math.round(base + offset)));
}

/** The computer-key caps over the first two octaves (Z-M, Q-U). */
const KEY_CAPS: string[] = Array.from({ length: 24 }, () => '');
for (const [key, off] of Object.entries(NOTE_KEYS)) {
  if (off >= 0 && off < 24) KEY_CAPS[off] = key.toUpperCase();
}

interface PianoVoice {
  slot: number;
  degree: number;
  vel: number;
  inst: number;
  down: boolean;
  latched: boolean;
  sustained: boolean;
  seq: number;
}

const VARIATION_OPTIONS: ReadonlyArray<{ value: VelocityVariation; label: string }> = [
  { value: 'none', label: 'None' },
  { value: 'subtle', label: 'Subtle' },
  { value: 'wide', label: 'Wide' },
];

function make<K extends keyof HTMLElementTagNameMap>(
  tag: K,
  cls: string,
  text?: string,
): HTMLElementTagNameMap[K] {
  const node = document.createElement(tag);
  node.className = cls;
  if (text !== undefined) node.textContent = text;
  return node;
}

function button(cls: string, text: string): HTMLButtonElement {
  const node = document.createElement('button');
  node.type = 'button';
  node.className = cls;
  node.textContent = text;
  return node;
}

export interface PianoKeysOptions {
  /** Shared app octave and its stepper (both clamp to 0..9). */
  octave: () => number;
  stepOctave: (delta: number) => void;
  /** Start or retrigger one voice; returns the instrument index, or null when silent. */
  voiceOn: (slot: number, degree: number, velocity: number) => number | null;
  voiceOff: (slot: number, instIndex: number) => void;
  /** The shared picker record switch. */
  record: () => boolean;
  setRecord: (on: boolean) => void;
  /** Write held degrees at the playhead with this velocity. */
  recordNotes: (degrees: number[], velocity: number) => void;
  /** One row in milliseconds, for Repeat. */
  rowMs: () => number;
  onOpen?: (open: boolean) => void;
  /** The linked selection changed in Chordomat or Snail Keys; refresh every picker. */
  linksChanged?: () => void;
}

export class PianoKeys {
  el: HTMLDivElement;
  private overview: HTMLCanvasElement;
  private octx: CanvasRenderingContext2D;
  private board: HTMLCanvasElement;
  private bctx: CanvasRenderingContext2D;
  private frame!: FloatingPanelFrame;
  private mode: PianoMode = 'mouse';
  private modeMouse!: HTMLButtonElement;
  private modeKeys!: HTMLButtonElement;
  private repeatBtn!: HTMLButtonElement;
  private holdBtn!: HTMLButtonElement;
  private sustainBtn!: HTMLButtonElement;
  private recBtn!: HTMLButtonElement;
  private repeatOn = false;
  private holdOn = false;
  private sustainOn = false;
  /** A short note in the footer, such as which picker took the shared voices. */
  private notice = '';
  private noticeTimer = 0;
  private velocity = 98;
  private variation: VelocityVariation = 'none';
  private velInput!: HTMLInputElement;
  private varSelect!: HTMLSelectElement;
  private octDown!: HTMLButtonElement;
  private octUp!: HTMLButtonElement;
  private octValue!: HTMLSpanElement;
  private noteReadout!: HTMLDivElement;
  private tuneReadout!: HTMLDivElement;
  private foot!: HTMLDivElement;
  private open = false;
  private shownOctave = 0;
  private laidFor: Tuning | null = null;
  private laidOctave = -1;
  private keys: PianoKey[] = [];
  private voices: Array<PianoVoice | null> = Array.from({ length: AUDITION_VOICES }, () => null);
  /** Physically held sources: pointer and keyboard key ids, mapped to their degree. */
  private sources = new Map<string, number>();
  private keyboardDown = new Map<string, number>();
  private pointerActive = false;
  private pointerId: number | null = null;
  private pointerDegree: number | null = null;
  private hover: number | null = null;
  /** Degrees selected in Chordomat or Snail Keys, drawn as linked keys. */
  private linked: number[] = [];
  private lastDegree: number | null = null;
  private seq = 0;
  private repeatTimer = 0;

  private onKeyDown = (e: KeyboardEvent) => {
    if (!this.open) return;
    // A sheet or the welcome owns the keyboard while it is open; Escape and
    // the note keys must reach it, not the piano behind it.
    if (document.querySelector('.modal:not(.hidden), .clear-ask, #welcome-modal')) return;
    const target = e.target as HTMLElement | null;
    if (e.key === 'Escape') {
      this.close();
      e.preventDefault();
      e.stopPropagation();
      return;
    }
    if (
      target &&
      (/^(INPUT|TEXTAREA|SELECT)$/.test(target.tagName) || target.isContentEditable)
    ) {
      return;
    }
    if (this.mode !== 'keys' || e.metaKey || e.ctrlKey || e.altKey || e.shiftKey) return;
    if (e.key === '-' || e.key === '_') {
      this.changeOctave(-1);
      e.preventDefault();
      e.stopPropagation();
      return;
    }
    if (e.key === '=' || e.key === '+') {
      this.changeOctave(1);
      e.preventDefault();
      e.stopPropagation();
      return;
    }
    const off = NOTE_KEYS[e.key.toLowerCase()];
    if (off === undefined) return;
    const keyId = e.code || `key:${e.key.toLowerCase()}`;
    if (e.repeat || this.keyboardDown.has(keyId)) {
      e.preventDefault();
      e.stopPropagation();
      return;
    }
    const t = this.tuning();
    const d = Math.max(1, Math.round(t.divisions));
    const degree = Math.max(0, Math.round(this.opts.octave())) * d + off;
    this.keyboardDown.set(keyId, degree);
    this.pressSource(`key:${keyId}`, degree);
    e.preventDefault();
    e.stopPropagation();
  };

  private onKeyUp = (e: KeyboardEvent) => {
    if (!this.open) return;
    const keyId = e.code || `key:${e.key.toLowerCase()}`;
    const degree = this.keyboardDown.get(keyId);
    if (degree === undefined) return;
    this.keyboardDown.delete(keyId);
    this.releaseSource(`key:${keyId}`);
    if (this.mode === 'keys') {
      e.preventDefault();
      e.stopPropagation();
    }
  };

  private onBlur = () => {
    if (!this.open) return;
    this.releaseKeyboardSources();
  };

  private onBoardDown = (e: PointerEvent) => {
    if (!this.open || e.button !== 0) return;
    if (document.activeElement instanceof HTMLElement) document.activeElement.blur();
    const key = this.keyAtEvent(e);
    if (!key) return;
    e.preventDefault();
    try {
      this.board.setPointerCapture(e.pointerId);
    } catch {
      // Without capture the pointer still ends over the board.
    }
    if (this.holdOn) {
      // Hold is a latch: a click toggles the key; dragging does not paint.
      this.pressSource('pointer', key.degree);
      return;
    }
    this.pointerActive = true;
    this.pointerId = e.pointerId;
    this.pointerDegree = key.degree;
    this.pressSource('pointer', key.degree);
  };

  private onBoardMove = (e: PointerEvent) => {
    if (!this.open) return;
    const key = this.keyAtEvent(e);
    const next = key ? key.degree : null;
    if (!this.pointerActive || e.pointerId !== this.pointerId) {
      if (next !== this.hover) {
        this.hover = next;
        this.draw();
      }
      return;
    }
    if (next === this.pointerDegree) return;
    const before = this.pointerDegree;
    if (before !== null) this.releaseSource('pointer');
    this.pointerDegree = next;
    if (next !== null) this.pressSource('pointer', next);
  };

  private onBoardUp = (e: PointerEvent) => {
    if (!this.pointerActive || e.pointerId !== this.pointerId) return;
    try {
      this.board.releasePointerCapture(e.pointerId);
    } catch {
      // Capture may already be gone.
    }
    this.pointerActive = false;
    this.pointerId = null;
    if (this.pointerDegree !== null) {
      this.pointerDegree = null;
      this.releaseSource('pointer');
    }
  };

  private onBoardLeave = () => {
    if (!this.open || this.pointerActive) return;
    if (this.hover !== null) {
      this.hover = null;
      this.draw();
    }
  };

  private onOverviewDown = (e: PointerEvent) => {
    if (!this.open || e.button !== 0) return;
    if (document.activeElement instanceof HTMLElement) document.activeElement.blur();
    const r = this.overview.getBoundingClientRect();
    const x = ((e.clientX - r.left) * OVER_WIDTH) / (r.width || OVER_WIDTH);
    e.preventDefault();
    if (x < 20) {
      this.changeOctave(-1);
      return;
    }
    if (x > OVER_WIDTH - 20) {
      this.changeOctave(1);
      return;
    }
    const t = this.tuning();
    const d = Math.max(1, Math.round(t.divisions));
    const span = (this.keys.length - 1) / d || 2;
    const frac = Math.max(0, Math.min(1, (x - 20) / (OVER_WIDTH - 40)));
    const oct = frac * OVERVIEW_OCTAVES;
    const target = Math.max(0, Math.min(MAX_PIANO_OCTAVE, Math.round(oct - span / 2)));
    const now = Math.max(0, Math.min(MAX_PIANO_OCTAVE, Math.round(this.opts.octave())));
    if (target !== now) {
      this.opts.stepOctave(target - now);
      this.refresh();
    }
  };

  constructor(
    private tuning: () => Tuning,
    private opts: PianoKeysOptions,
  ) {
    this.el = document.createElement('div');
    this.el.classList.add('chord-wheel', 'piano-keys', 'hidden');
    this.frame = addFloatingTitlebar(
      this.el,
      'Piano Keys',
      () => this.close(),
      'edo.pianokeys.position',
    );

    this.overview = document.createElement('canvas');
    this.overview.className = 'pk-overview';
    this.overview.width = OVER_WIDTH;
    this.overview.height = OVER_HEIGHT;
    const octx = this.overview.getContext('2d');
    if (!octx) throw new Error('canvas 2d unavailable');
    this.octx = octx;

    this.board = document.createElement('canvas');
    this.board.className = 'pk-board';
    this.board.width = BOARD_W;
    this.board.height = BOARD_H;
    const bctx = this.board.getContext('2d');
    if (!bctx) throw new Error('canvas 2d unavailable');
    this.bctx = bctx;

    const body = make('div', 'pk-body');
    body.append(this.overview);

    const modes = make('div', 'pk-modes');
    const tabs = make('div', 'pk-tabs');
    this.modeMouse = button('pk-mode', 'Mouse');
    this.modeMouse.classList.add('on');
    this.modeKeys = button('pk-mode', 'Computer Keys');
    this.modeMouse.title = 'Play with the mouse only; typing still edits the pattern';
    this.modeKeys.title = 'Play with Z–M and Q–U; − and = change octave';
    this.modeMouse.onclick = () => this.setMode('mouse');
    this.modeKeys.onclick = () => this.setMode('keys');
    tabs.append(this.modeMouse, this.modeKeys);
    this.recBtn = button('cw-rec', 'REC');
    this.recBtn.classList.add('pk-rec');
    this.recBtn.onclick = () => {
      this.opts.setRecord(!this.opts.record());
      this.syncRecord();
      this.recBtn.blur();
    };
    modes.append(tabs, this.recBtn);
    body.append(modes);

    const main = make('div', 'pk-main');
    const left = make('div', 'pk-side');
    left.classList.add('pk-left');
    this.repeatBtn = button('pk-toggle', 'Repeat');
    this.holdBtn = button('pk-toggle', 'Hold');
    this.sustainBtn = button('pk-toggle', 'Sustain');
    this.sustainBtn.classList.add('pk-sustain');
    this.repeatBtn.title = 'Retrigger held keys once per row at the song tempo';
    this.holdBtn.title = 'Latch pressed keys; press a latched key again to release it';
    this.sustainBtn.title = 'Keep released keys ringing like a sustain pedal; turn off to release';
    this.repeatBtn.onclick = () => this.setRepeat(!this.repeatOn);
    this.holdBtn.onclick = () => this.setHold(!this.holdOn);
    this.sustainBtn.onclick = () => this.setSustain(!this.sustainOn);
    left.append(this.repeatBtn, this.holdBtn, this.sustainBtn);

    const wrap = make('div', 'pk-board-wrap');
    wrap.append(this.board);

    const right = make('div', 'pk-side');
    right.classList.add('pk-right');
    const velField = make('label', 'pk-field');
    velField.append(make('span', 'pk-label', 'Velocity'));
    this.velInput = document.createElement('input');
    this.velInput.type = 'number';
    this.velInput.className = 'pk-vel';
    this.velInput.min = '1';
    this.velInput.max = '127';
    this.velInput.step = '1';
    this.velInput.value = String(this.velocity);
    this.velInput.title = 'Velocity of played and recorded notes (1–127)';
    this.velInput.onchange = () => {
      const v = Math.round(Number(this.velInput.value));
      this.velocity = Number.isFinite(v) ? Math.max(1, Math.min(127, v)) : 98;
      this.velInput.value = String(this.velocity);
    };
    velField.append(this.velInput);
    const varField = make('label', 'pk-field');
    varField.append(make('span', 'pk-label', 'Velocity Variation'));
    this.varSelect = document.createElement('select');
    this.varSelect.className = 'pk-var';
    for (const o of VARIATION_OPTIONS) this.varSelect.add(new Option(o.label, o.value));
    this.varSelect.value = this.variation;
    this.varSelect.title = 'Random spread added to Velocity on each press';
    this.varSelect.onchange = () => {
      const v = this.varSelect.value;
      this.variation = v === 'subtle' || v === 'wide' ? v : 'none';
    };
    varField.append(this.varSelect);
    right.append(velField, varField);
    main.append(left, wrap, right);
    body.append(main);

    const footer = make('div', 'pk-footer');
    const octaveBox = make('div', 'pk-oct');
    this.noteReadout = make('div', 'pk-note', 'C-0');
    octaveBox.append(make('span', 'pk-oct-label', 'Octave'));
    this.octDown = button('pk-step', '−');
    this.octDown.title = 'Octave down (-)';
    this.octUp = button('pk-step', '+');
    this.octUp.title = 'Octave up (=)';
    this.octValue = make('span', 'pk-oct-value', '0');
    this.octDown.onclick = () => this.changeOctave(-1);
    this.octUp.onclick = () => this.changeOctave(1);
    octaveBox.append(this.octDown, this.octValue, this.octUp);
    this.tuneReadout = make('div', 'pk-tune', '');
    footer.append(this.noteReadout, octaveBox, this.tuneReadout);
    body.append(footer);
    this.foot = make('div', 'pk-foot', '');
    body.append(this.foot);
    this.el.append(body);

    this.board.addEventListener('pointerdown', this.onBoardDown);
    this.board.addEventListener('pointermove', this.onBoardMove);
    this.board.addEventListener('pointerup', this.onBoardUp);
    this.board.addEventListener('pointercancel', this.onBoardUp);
    this.board.addEventListener('lostpointercapture', this.onBoardUp);
    this.board.addEventListener('pointerleave', this.onBoardLeave);
    this.overview.addEventListener('pointerdown', this.onOverviewDown);
  }

  mount(): void {
    document.body.appendChild(this.el);
    document.addEventListener('keydown', this.onKeyDown, true);
    document.addEventListener('keyup', this.onKeyUp, true);
    window.addEventListener('blur', this.onBlur);
  }

  /** Highlight keys selected in Chordomat or Snail Keys, in a linked style. */
  setLinked(degrees: number[]): void {
    const next = [...new Set(degrees.filter((d) => Number.isFinite(d) && d >= 0))].sort((a, b) => a - b);
    if (next.length === this.linked.length && next.every((d, i) => Math.abs(d - this.linked[i]!) < 1e-9)) return;
    this.linked = next;
    if (this.open) this.draw();
  }

  /** The keys this window selects for the other pickers: pressed or latched keys, else the hovered key. */
  selectedKeys(): number[] {
    if (!this.open) return [];
    const out: number[] = [];
    for (const v of this.voices) {
      if (v && (v.down || v.latched) && !out.some((d) => Math.abs(d - v.degree) < 1e-6)) out.push(v.degree);
    }
    if (out.length === 0 && this.hover !== null) out.push(this.hover);
    return out.sort((a, b) => a - b);
  }

  toggle(anchor: HTMLElement): void {
    if (this.open) {
      this.close();
      return;
    }
    this.el.classList.remove('hidden');
    this.open = true;
    this.opts.onOpen?.(true);
    this.frame.place(anchor);
    this.shownOctave = Math.max(0, Math.min(MAX_PIANO_OCTAVE, Math.round(this.opts.octave())));
    this.syncControls();
    this.draw();
  }

  get isOpen(): boolean {
    return this.open;
  }

  /**
   * Release every sound and turn the latches off; Stop or another picker calls this.
   * With `by`, a short note says which picker took the shared sound voices when
   * Hold was on, so the switch turning itself off is never a surprise.
   */
  hush(by?: string): void {
    const hadHold = this.holdOn;
    this.stopRepeat();
    this.keyboardDown.clear();
    this.pointerActive = false;
    this.pointerId = null;
    this.pointerDegree = null;
    this.sources.clear();
    this.releaseAllVoices();
    this.holdOn = false;
    this.sustainOn = false;
    this.repeatOn = false;
    this.hover = null;
    this.syncControls();
    if (by && hadHold) this.setNotice(`${by} took the sound \u2014 Hold is off`);
    else if (!by) this.clearNotice();
    this.draw();
  }

  /** Show a short note in the footer; it clears itself after four seconds. */
  private setNotice(text: string): void {
    window.clearTimeout(this.noticeTimer);
    this.notice = text;
    this.noticeTimer = window.setTimeout(() => {
      this.notice = '';
      if (this.open) this.draw();
    }, 4000);
  }

  private clearNotice(): void {
    window.clearTimeout(this.noticeTimer);
    this.notice = '';
  }

  /** Close the window; a latched Hold chord keeps sounding until Hold is off or Stop. */
  close(): void {
    if (!this.open) return;
    this.frame?.cancelDrag();
    this.stopRepeat();
    this.clearNotice();
    this.releaseKeyboardSources();
    this.releaseAllSources();
    this.pointerActive = false;
    this.pointerId = null;
    this.pointerDegree = null;
    if (!this.holdOn) {
      this.releaseAllVoices();
      this.sustainOn = false;
    }
    this.hover = null;
    this.open = false;
    this.el.classList.add('hidden');
    this.opts.onOpen?.(false);
    this.opts.linksChanged?.();
  }

  /** Follow the shared octave and tuning when the cursor or tuning moves. */
  refresh(): void {
    if (!this.open) return;
    const octave = Math.max(0, Math.min(MAX_PIANO_OCTAVE, Math.round(this.opts.octave())));
    if (octave !== this.shownOctave) {
      this.releaseKeyboardSources();
      this.releaseAllSources();
      this.shownOctave = octave;
    }
    this.syncControls();
    this.draw();
  }

  /** Point the record switch at the shared switch. */
  syncRecord(): void {
    const on = this.opts.record();
    this.recBtn.classList.toggle('on', on);
    this.recBtn.setAttribute('aria-pressed', on ? 'true' : 'false');
    this.recBtn.title = on
      ? 'Recording the keys you hold at the playhead — click to stop'
      : 'Record the keys you hold at the playhead while the transport runs';
  }

  private setMode(mode: PianoMode): void {
    if (this.mode === mode) {
      this.modeMouse.blur();
      return;
    }
    if (mode === 'mouse') this.releaseKeyboardSources();
    this.mode = mode;
    this.syncControls();
    this.draw();
    this.modeMouse.blur();
    this.modeKeys.blur();
  }

  private setRepeat(on: boolean): void {
    this.repeatOn = on;
    this.syncControls();
    this.syncRepeat();
    this.repeatBtn.blur();
  }

  private setHold(on: boolean): void {
    this.holdOn = on;
    if (on) this.clearNotice();
    if (!on) {
      for (const voice of this.voices) {
        if (!voice || !voice.latched) continue;
        voice.latched = false;
        if (!voice.down && !voice.sustained) this.releaseVoice(voice.slot);
      }
    }
    this.syncControls();
    this.syncRepeat();
    this.draw();
    this.holdBtn.blur();
  }

  private setSustain(on: boolean): void {
    this.sustainOn = on;
    if (!on) {
      for (const voice of this.voices) {
        if (!voice || !voice.sustained) continue;
        voice.sustained = false;
        if (!voice.down && !voice.latched) this.releaseVoice(voice.slot);
      }
    }
    this.syncControls();
    this.draw();
    this.sustainBtn.blur();
  }

  private changeOctave(delta: number): void {
    const before = Math.max(0, Math.min(MAX_PIANO_OCTAVE, Math.round(this.opts.octave())));
    this.opts.stepOctave(delta);
    this.refresh();
    const after = Math.max(0, Math.min(MAX_PIANO_OCTAVE, Math.round(this.opts.octave())));
    if (after !== before) this.releaseKeyboardSources();
    this.octDown.blur();
    this.octUp.blur();
  }

  private syncControls(): void {
    this.modeMouse.classList.toggle('on', this.mode === 'mouse');
    this.modeKeys.classList.toggle('on', this.mode === 'keys');
    this.modeMouse.setAttribute('aria-pressed', this.mode === 'mouse' ? 'true' : 'false');
    this.modeKeys.setAttribute('aria-pressed', this.mode === 'keys' ? 'true' : 'false');
    const toggles: Array<[HTMLButtonElement, boolean]> = [
      [this.repeatBtn, this.repeatOn],
      [this.holdBtn, this.holdOn],
      [this.sustainBtn, this.sustainOn],
    ];
    for (const [btn, on] of toggles) {
      btn.classList.toggle('on', on);
      btn.setAttribute('aria-pressed', on ? 'true' : 'false');
    }
    this.velInput.value = String(this.velocity);
    this.varSelect.value = this.variation;
    this.octValue.textContent = String(
      Math.max(0, Math.min(MAX_PIANO_OCTAVE, Math.round(this.opts.octave()))),
    );
    this.syncRecord();
  }

  private keyAtEvent(e: PointerEvent): PianoKey | null {
    const r = this.board.getBoundingClientRect();
    if (!r.width || !r.height) return null;
    const x = ((e.clientX - r.left) * BOARD_W) / r.width;
    const y = ((e.clientY - r.top) * BOARD_H) / r.height;
    if (x < 0 || x > BOARD_W || y < 0 || y > BOARD_H) return null;
    return pianoKeyAt(this.keys, x, y);
  }

  private ensureLayout(): void {
    const t = this.tuning();
    const octave = Math.max(0, Math.min(MAX_PIANO_OCTAVE, Math.round(this.opts.octave())));
    if (this.laidFor === t && this.laidOctave === octave && this.keys.length > 0) return;
    this.laidFor = t;
    this.laidOctave = octave;
    this.keys = pianoLayout(t, octave);
  }

  private sampleVelocity(): number {
    return variedVelocity(this.velocity, this.variation);
  }

  private findVoice(degree: number): PianoVoice | null {
    for (const voice of this.voices) {
      if (voice && Math.abs(voice.degree - degree) < 1e-6) return voice;
    }
    return null;
  }

  private pressSource(source: string, degree: number): void {
    if (!this.open) return;
    const t = this.tuning();
    if (!Number.isFinite(degree) || degree < 0) return;
    const base = Math.max(0, Math.min(MAX_PIANO_OCTAVE, Math.round(this.opts.octave())));
    const d = Math.max(1, Math.round(t.divisions));
    if (degree < base * d) return;
    const vel = this.sampleVelocity();
    this.lastDegree = degree;
    if (this.holdOn) {
      const existing = this.findVoice(degree);
      if (existing && existing.latched) {
        existing.latched = false;
        if (!existing.down && !existing.sustained) this.releaseVoice(existing.slot);
        this.afterChange();
        return;
      }
      if (existing) {
        existing.latched = true;
        existing.down = false;
        existing.sustained = false;
        this.retrigger(existing, vel);
      } else {
        this.startNew(degree, { down: false, latched: true, sustained: false }, vel);
      }
      this.recordNow(vel);
      this.afterChange();
      return;
    }
    const prev = this.sources.get(source);
    if (prev !== undefined && Math.abs(prev - degree) > 1e-9) this.releaseSource(source);
    this.sources.set(source, degree);
    this.startOrRetrigger(degree, vel);
    this.recordNow(vel);
    this.afterChange();
  }

  private releaseSource(source: string): void {
    const degree = this.sources.get(source);
    if (degree === undefined) return;
    this.sources.delete(source);
    for (const held of this.sources.values()) {
      if (Math.abs(held - degree) < 1e-6) return;
    }
    const voice = this.findVoice(degree);
    if (!voice) return;
    voice.down = false;
    if (!voice.latched) {
      if (this.sustainOn) voice.sustained = true;
      else if (!voice.sustained) this.releaseVoice(voice.slot);
    }
    this.afterChange();
  }

  private releaseKeyboardSources(): void {
    const ids = [...this.keyboardDown.keys()];
    this.keyboardDown.clear();
    for (const id of ids) this.releaseSource(`key:${id}`);
  }

  private releaseAllSources(): void {
    const sources = [...this.sources.keys()];
    this.keyboardDown.clear();
    for (const source of sources) this.releaseSource(source);
  }

  private startOrRetrigger(degree: number, vel: number): void {
    const existing = this.findVoice(degree);
    if (existing) {
      existing.down = true;
      existing.sustained = false;
      this.retrigger(existing, vel);
      return;
    }
    this.startNew(degree, { down: true, latched: false, sustained: false }, vel);
  }

  private startNew(
    degree: number,
    flags: { down: boolean; latched: boolean; sustained: boolean },
    vel: number,
  ): PianoVoice | null {
    const used = new Set<number>();
    let slot = -1;
    for (const voice of this.voices) if (voice) used.add(voice.slot);
    for (let i = 0; i < this.voices.length; i++) {
      if (!used.has(i)) {
        slot = i;
        break;
      }
    }
    if (slot < 0) {
      let oldest: PianoVoice | null = null;
      for (const voice of this.voices) {
        if (voice && (!oldest || voice.seq < oldest.seq)) oldest = voice;
      }
      if (!oldest) return null;
      slot = oldest.slot;
      this.opts.voiceOff(oldest.slot, oldest.inst);
      this.voices[slot] = null;
    }
    const inst = this.opts.voiceOn(slot, degree, vel);
    if (inst === null) return null;
    const voice: PianoVoice = {
      slot,
      degree,
      vel,
      inst,
      down: flags.down,
      latched: flags.latched,
      sustained: flags.sustained,
      seq: ++this.seq,
    };
    this.voices[slot] = voice;
    return voice;
  }

  private retrigger(voice: PianoVoice, vel: number): void {
    const inst = this.opts.voiceOn(voice.slot, voice.degree, vel);
    if (inst === null) {
      this.releaseVoice(voice.slot);
      return;
    }
    voice.inst = inst;
    voice.vel = vel;
    voice.seq = ++this.seq;
  }

  private releaseVoice(slot: number): void {
    const voice = this.voices[slot];
    if (!voice) return;
    this.voices[slot] = null;
    this.opts.voiceOff(voice.slot, voice.inst);
  }

  private releaseAllVoices(): void {
    for (let slot = 0; slot < this.voices.length; slot++) this.releaseVoice(slot);
  }

  private recordNow(velocity: number): void {
    if (!this.opts.record()) return;
    const degrees = this.voices
      .filter((v): v is PianoVoice => Boolean(v && (v.down || v.latched)))
      .map((v) => v.degree)
      .sort((a, b) => a - b);
    if (degrees.length > 0) this.opts.recordNotes(degrees, velocity);
  }

  private afterChange(): void {
    this.syncRepeat();
    this.draw();
  }

  private stopRepeat(): void {
    if (this.repeatTimer) {
      window.clearTimeout(this.repeatTimer);
      this.repeatTimer = 0;
    }
  }

  private syncRepeat(): void {
    this.stopRepeat();
    if (!this.open || !this.repeatOn) return;
    if (!this.voices.some((v) => v && (v.down || v.latched))) return;
    const interval = Math.max(50, Math.min(2000, this.opts.rowMs()));
    this.repeatTimer = window.setTimeout(() => {
      this.repeatTimer = 0;
      this.repeatTick();
    }, interval);
  }

  private repeatTick(): void {
    if (!this.open || !this.repeatOn) return;
    for (const voice of this.voices) {
      if (!voice || !(voice.down || voice.latched)) continue;
      this.retrigger(voice, this.sampleVelocity());
    }
    this.syncRepeat();
    this.draw();
  }

  private css(name: string, fallback: string): string {
    const value = getComputedStyle(this.el).getPropertyValue(name).trim();
    return value || fallback;
  }

  private keyLabel(t: Tuning, key: PianoKey): string {
    if (t.type === 'edo' && t.divisions === 12) {
      return noteName(t, key.degree).replace(/-?\d+$/, '');
    }
    return String(key.step);
  }

  private draw(): void {
    if (!this.el.isConnected) return;
    this.ensureLayout();
    const t = this.tuning();
    const d = Math.max(1, Math.round(t.divisions));
    const baseOctave = Math.max(0, Math.min(MAX_PIANO_OCTAVE, Math.round(this.opts.octave())));
    const base = baseOctave * d;
    const states = new Map<number, 'down' | 'latched' | 'sustained'>();
    for (const voice of this.voices) {
      if (!voice) continue;
      if (voice.down) states.set(voice.degree, 'down');
      else if (voice.latched) states.set(voice.degree, 'latched');
      else if (voice.sustained) states.set(voice.degree, 'sustained');
    }
    const accent = this.css('--accent', '#f16a32');
    const accent2 = this.css('--accent-2', '#42c1ea');
    const dim = this.css('--dim', '#888');
    const well = this.css('--well', '#15181d');
    const line = this.css('--line', '#333');

    // ------------------------------------------------------------ board
    const ctx = this.bctx;
    ctx.clearRect(0, 0, BOARD_W, BOARD_H);
    ctx.fillStyle = well;
    ctx.fillRect(0, 0, BOARD_W, BOARD_H);
    const drawKey = (key: PianoKey, active?: 'down' | 'latched' | 'sustained') => {
      const isHover = !active && this.hover !== null && Math.abs(this.hover - key.degree) < 1e-6;
      const isLinked = !active && this.linked.some((d) => Math.abs(d - key.degree) < 1e-6);
      let fill = key.black ? BLACK : WHITE;
      if (active === 'down') fill = accent;
      else if (active === 'latched') fill = accent2;
      else if (active === 'sustained') fill = key.black ? '#2d819f' : '#9edcf2';
      ctx.fillStyle = fill;
      ctx.fillRect(key.x, key.y, key.w, key.h);
      if (isLinked) {
        // A linked key keeps its key colour with a wash of the accent over it.
        ctx.globalAlpha = key.black ? 0.5 : 0.36;
        ctx.fillStyle = accent;
        ctx.fillRect(key.x, key.y, key.w, key.h);
        ctx.globalAlpha = 1;
      }
      ctx.strokeStyle = active ? '#101216' : isHover || isLinked ? accent : key.black ? BLACK : WHITE_LINE;
      ctx.lineWidth = active ? 1.5 : isHover || isLinked ? 2 : 1;
      ctx.strokeRect(key.x + 0.5, key.y + 0.5, Math.max(0, key.w - 1), Math.max(0, key.h - 1));

      const off = Math.round(key.degree - base);
      const cap = this.mode === 'keys' && off >= 0 && off < 24 ? KEY_CAPS[off] : '';
      const minLabelW = key.black ? 13 : 11;
      if (key.w < minLabelW) return;
      ctx.textAlign = 'center';
      ctx.textBaseline = 'alphabetic';
      const labelColor = active
        ? '#101216'
        : key.black
          ? '#e7e3db'
          : '#4d4a43';
      const y = key.y + key.h - (key.black ? 7 : key.w >= 38 ? 16 : 8);
      if (key.black) {
        let text = cap;
        if (!text && key.w >= 18) text = this.keyLabel(t, key);
        if (text) {
          const size = Math.max(7, Math.min(11, key.w * 0.52));
          ctx.font = `${cap ? '700 ' : ''}${size}px ui-monospace, Menlo, monospace`;
          ctx.fillStyle = labelColor;
          ctx.fillText(text, key.x + key.w / 2, y);
        }
        return;
      }
      const primary = cap || this.keyLabel(t, key);
      const size = cap
        ? Math.max(9, Math.min(15, key.w * 0.32))
        : Math.max(8, Math.min(13, key.w * 0.28));
      ctx.font = `${cap ? '700 ' : ''}${size}px ui-monospace, Menlo, monospace`;
      ctx.fillStyle = labelColor;
      ctx.fillText(primary, key.x + key.w / 2, y);
      if (cap && key.w >= 38 && (t.type !== 'edo' || t.divisions !== 12)) {
        ctx.font = `${Math.max(7, size * 0.68)}px ui-monospace, Menlo, monospace`;
        ctx.fillStyle = active ? '#101216' : '#77736a';
        ctx.fillText(String(key.step), key.x + key.w / 2, key.y + key.h - 4);
      }
      if (key.step === 0 && key.w >= 22 && !cap) {
        ctx.font = '8px ui-monospace, Menlo, monospace';
        ctx.fillStyle = active ? '#101216' : '#8a857b';
        ctx.fillText(`o${key.octave}`, key.x + key.w / 2, key.y + key.h - 4);
      }
    };
    for (const key of this.keys) if (!key.black) drawKey(key, states.get(key.degree));
    for (const key of this.keys) if (key.black) drawKey(key, states.get(key.degree));
    if (this.keys.length === 0) {
      ctx.fillStyle = dim;
      ctx.font = '12px ui-monospace, Menlo, monospace';
      ctx.textAlign = 'center';
      ctx.fillText('No tuning loaded', BOARD_W / 2, BOARD_H / 2);
    }

    // ---------------------------------------------------------- overview
    const oc = this.octx;
    oc.clearRect(0, 0, OVER_WIDTH, OVER_HEIGHT);
    const bandX = 20;
    const bandW = OVER_WIDTH - 40;
    const bandY = 4;
    const bandH = OVER_HEIGHT - 8;
    oc.fillStyle = well;
    oc.fillRect(bandX, bandY, bandW, bandH);
    oc.strokeStyle = line;
    oc.lineWidth = 1;
    oc.strokeRect(bandX + 0.5, bandY + 0.5, bandW - 1, bandH - 1);
    const totalDeg = OVERVIEW_OCTAVES * d;
    const stepW = bandW / totalDeg;
    const darks = pianoBlackSteps(t);
    oc.fillStyle = line;
    for (let oct = 0; oct < OVERVIEW_OCTAVES; oct++) {
      oc.fillRect(bandX + oct * d * stepW, bandY, 1, bandH);
      for (const step of darks) {
        const x = bandX + (oct * d + step) * stepW;
        oc.fillRect(x, bandY, Math.max(1, stepW), bandH * 0.56);
      }
    }
    oc.fillStyle = accent;
    for (const deg of this.linked) {
      const oct = Math.floor(deg / d);
      const step = ((deg % d) + d) % d;
      if (oct < 0 || oct >= OVERVIEW_OCTAVES) continue;
      const x = bandX + (oct * d + step) * stepW;
      oc.fillRect(x, bandY + 1, Math.max(1.5, stepW), bandH - 2);
    }
    oc.fillStyle = accent2;
    for (const deg of states.keys()) {
      const oct = Math.floor(deg / d);
      const step = ((deg % d) + d) % d;
      if (oct < 0 || oct >= OVERVIEW_OCTAVES) continue;
      const x = bandX + (oct * d + step) * stepW;
      oc.fillRect(x, bandY + 1, Math.max(1.5, stepW), bandH - 2);
    }
    const span = this.keys.length > 0 ? (this.keys.length - 1) / d : 2;
    const vx = bandX + (baseOctave / OVERVIEW_OCTAVES) * bandW;
    const vw = Math.max(4, (span / OVERVIEW_OCTAVES) * bandW);
    oc.fillStyle = accent;
    oc.globalAlpha = 0.2;
    oc.fillRect(vx, bandY, vw, bandH);
    oc.globalAlpha = 1;
    oc.strokeStyle = accent;
    oc.lineWidth = 1.5;
    oc.strokeRect(vx + 0.5, bandY + 0.5, Math.max(2, vw - 1), bandH - 1);
    const arrow = (dir: -1 | 1, color: string) => {
      const cx = dir < 0 ? 9 : OVER_WIDTH - 9;
      const cy = OVER_HEIGHT / 2;
      oc.beginPath();
      oc.moveTo(cx + dir * 4, cy);
      oc.lineTo(cx - dir * 4, cy - 6);
      oc.lineTo(cx - dir * 4, cy + 6);
      oc.closePath();
      oc.fillStyle = color;
      oc.fill();
    };
    arrow(-1, accent);
    arrow(1, accent);

    // ----------------------------------------------------------- readouts
    const shownDegree = this.hover !== null ? this.hover : (this.lastDegree ?? base);
    this.noteReadout.textContent = noteName(t, shownDegree);
    this.octValue.textContent = String(baseOctave);
    this.tuneReadout.textContent = `${t.name} · ${this.keys.length} keys`;
    this.foot.textContent =
      this.notice ||
      (this.mode === 'keys'
        ? 'Z–M lower octave · Q–U upper octave · − / = octave · Space plays · Esc closes'
        : 'Click or drag across keys to play · Mouse mode leaves typing to the pattern · Esc closes');
    this.foot.classList.toggle('pk-notice', Boolean(this.notice));
    this.opts.linksChanged?.();
  }
}
