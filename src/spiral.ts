// The spiral keyboard: one piano key per degree of the tuning, wound outward on
// an Archimedean spiral with an octave to a turn.
//
// A piano's keyboard is a row, so it runs out of room: one octave of twelve keys
// and it starts again. A 31-EDO octave has 31 keys and a 53-EDO one has 53, and
// laid out in a row they run off the edge of anything. Wound into a spiral the
// whole tuning fits at a readable size: the octave comes round again one turn
// out, and the degrees inside it stay neighbours the way they are neighbours in
// the tuning. The keys keep a piano's look — the degrees that would be black keys
// are shorter and dark — so the octave is still read at a glance.
//
// It behaves the way the chord wheel does, because choosing a note and choosing a
// chord should not be two different gestures: rest on a key and it is auditioned
// through the cursor's instrument, click it and it is written at the cursor.

import { centsOf, noteName, type Tuning } from './tuning';

const SIZE = 480;
const CENTER = SIZE / 2;
/** Radius of the first degree and of the last: the spiral widens as it climbs. */
const R0 = 64;
const R1 = 214;
/**
 * A key is laid along the spiral, not across it: its long side follows the path
 * so ninety-four of them can share three laps without overlapping. The radial
 * depth is fixed and small, and a black key is shallower and sits further out,
 * the way a real black key is shorter and set back.
 */
const KEY_THICK = 17;
const BLACK_THICK = 11;
const KEY_LONGEST = 34;
/** Degrees shown: three octaves, or as many as still read at this size. */
const TURNS = 3;
const MAX_KEYS = 96;
/**
 * Where a piano puts its five black keys, in cents above the octave's root. A
 * tuning's own black keys are the degrees nearest these five, so 12-EDO gets
 * 1/3/6/8/10 and 31-EDO gets its own five instead of a pattern borrowed from a
 * twelve-key octave, which bunched them into runs of three.
 */
const BLACK_CENTS = [100, 300, 600, 800, 1000];

interface SpiralKey {
  degree: number;
  x: number;
  y: number;
  /** Where the key sits on the spiral, for drawing it along the radius. */
  angle: number;
  /** Half the distance to its neighbours, across the spiral. */
  half: number;
  black: boolean;
  /** The first degree of a turn: an octave, marked so the laps can be counted. */
  turn: boolean;
}

export class SpiralKeyboard {
  el: HTMLDivElement;
  private canvas: HTMLCanvasElement;
  private ctx: CanvasRenderingContext2D;
  private info: {
    root: HTMLDivElement;
    name: HTMLDivElement;
    cents: HTMLDivElement;
    step: HTMLDivElement;
    text: HTMLDivElement;
    writes: HTMLDivElement;
    tune: HTMLDivElement;
  };
  private foot!: HTMLDivElement;
  /** The record button: what the pointer rests on is written at the playhead. */
  private rec!: HTMLButtonElement;
  private keys: SpiralKey[] = [];
  private hover = -1;
  /** Dwell timer for the audition, and the key already sounding. */
  private auditionTimer = 0;
  private auditioned = -1;
  private open = false;
  private anchor: HTMLElement | null = null;
  /** The tuning the keys were laid out for, so a scale change re-lays them. */
  private laidFor: Tuning | null = null;
  /** Lowest degree in the current window; it moves to keep the row's notes in view. */
  private origin = 0;
  private laidOrigin = -1;
  /** The cursor degree the hover was last placed on. */
  private shownHere = -1;

  private onOutside = (e: MouseEvent) => {
    if (!this.open) return;
    const t = e.target as Node | null;
    if (t && (this.el.contains(t) || t === this.anchor)) return;
    // The pattern is how the sequence is navigated, so clicking it must not
    // dismiss the spiral. The toolbar button, Escape, or ⌘J still closes it.
    if (t instanceof Element && t.closest('#pattern-wrap')) return;
    this.close();
  };

  private onKey = (e: KeyboardEvent) => {
    if (!this.open) return;
    const target = e.target as HTMLElement | null;
    if (target && /^(INPUT|TEXTAREA|SELECT)$/.test(target.tagName)) return;
    if (e.key === 'Escape') {
      this.close();
      e.stopPropagation();
      return;
    }
    // Arrows, Page Up/Down and Enter belong to the sequence while the spiral is
    // open. The spiral walks with the brackets so the window can stay up while
    // the cursor moves through the pattern and its highlights follow the row.
    if (!e.metaKey && !e.ctrlKey && !e.altKey) {
      if (e.key === '[' || e.key === ']') {
        this.stepHover(e.key === ']' ? 1 : -1);
        e.preventDefault();
        e.stopPropagation();
        return;
      }
      if (e.key === '{' || e.key === '}') {
        const d = Math.max(1, this.tuning().divisions);
        this.stepHover(e.key === '}' ? d : -d);
        e.preventDefault();
        e.stopPropagation();
        return;
      }
      if (e.key === 'Enter' && e.shiftKey && this.hover >= 0) {
        const key = this.keys[this.hover];
        if (key) this.take(key.degree);
        e.preventDefault();
        e.stopPropagation();
      }
    }
  };

  /** Walk the spiral with the arrow keys, auditioning whatever the hover lands on. */
  private stepHover(step: number): void {
    const n = this.keys.length;
    if (!n) return;
    const from = this.hover >= 0 ? this.hover : 0;
    const next = Math.max(0, Math.min(n - 1, from + step));
    this.hover = next;
    this.draw();
    this.auditionKey(next);
  }

  constructor(
    /** The tuning whose degrees are the keys. */
    private tuning: () => Tuning,
    /** The degree the cursor sits on, marked so the spiral has a place in the song. */
    private current: () => number,
    private opts: {
      /** Sound one degree, then stop it. */
      audition: (degree: number) => void;
      auditionStop: () => void;
      /** Write one degree at the cursor; false when it could not be written. */
      write: (degree: number) => boolean;
      /** Every note written on the cursor row, across all tracks and voices. */
      notes: () => number[];
      /** Whether hovering writes at the playhead, and the switch for it. */
      record: () => boolean;
      setRecord: (on: boolean) => void;
    },
  ) {
    this.el = document.createElement('div');
    // The chrome — panel, canvas size, foot — is the wheel's: the two pickers are
    // the same surface with different things inside, and sharing it keeps them
    // the same size and the same readout beside them.
    this.el.className = 'chord-wheel spiral-keys hidden';
    this.canvas = document.createElement('canvas');
    this.canvas.className = 'cw-canvas';
    this.canvas.width = SIZE;
    this.canvas.height = SIZE;
    const ctx = this.canvas.getContext('2d');
    if (!ctx) throw new Error('canvas 2d unavailable');
    this.ctx = ctx;

    const aside = document.createElement('div');
    aside.className = 'cw-info';
    const root = document.createElement('div');
    root.className = 'cw-root';
    const name = document.createElement('div');
    name.className = 'cw-name';
    const cents = document.createElement('div');
    cents.className = 'cw-cents';
    const step = document.createElement('div');
    step.className = 'cw-mood';
    const text = document.createElement('div');
    text.className = 'cw-text';
    const writes = document.createElement('div');
    writes.className = 'cw-writes';
    const tune = document.createElement('div');
    tune.className = 'cw-tune';
    // The same record switch the wheel has, in the same place: arming it plays
    // the pattern from the spiral as the transport runs.
    const head = document.createElement('div');
    head.className = 'cw-head';
    const rec = document.createElement('button');
    rec.type = 'button';
    rec.className = 'cw-rec';
    rec.textContent = 'rec';
    rec.onclick = (e) => {
      e.stopPropagation();
      this.opts.setRecord(!this.opts.record());
      this.syncRecord();
      this.draw();
    };
    this.rec = rec;
    head.append(root, rec);

    aside.append(head, name, cents, step, text, writes, tune);
    this.info = { root, name, cents, step, text, writes, tune };

    const body = document.createElement('div');
    body.className = 'cw-body';
    body.append(this.canvas, aside);
    const foot = document.createElement('div');
    foot.className = 'cw-foot';
    this.foot = foot;
    this.el.append(body, foot);

    const hoverAt = (e: PointerEvent | MouseEvent): void => {
      const next = this.keyAt(e);
      if (next === this.hover) return;
      this.hover = next;
      this.draw();
      this.auditionKey(next);
    };

    this.canvas.addEventListener('pointermove', hoverAt);
    this.canvas.addEventListener('pointerdown', (e) => {
      e.preventDefault();
      const slot = this.keyAt(e);
      const key = this.keys[slot];
      if (!key) return;
      this.stopAudition();
      this.take(key.degree);
    });
    this.canvas.addEventListener('pointerleave', () => {
      this.stopAudition();
      if (this.hover !== -1) {
        this.hover = -1;
        this.draw();
      }
    });
  }

  /** One key, chosen: heard until the pointer leaves, written on a click. */
  private take(degree: number): void {
    // The spiral stays up after a write: writing a chord one key at a time and
    // watching the row light up is the point of leaving it open.
    if (!this.opts.write(degree)) return;
    this.syncRange();
    this.draw();
  }

  /**
   * Sound the key under the pointer once it has rested there — the same gesture
   * the wheel uses. Resting is the point: sweeping across the spiral would be a
   * smear of notes, but stopping on one is "let me hear this degree".
   */
  private auditionKey(slot: number): void {
    window.clearTimeout(this.auditionTimer);
    if (slot === this.auditioned) return;
    this.stopAudition();
    const key = this.keys[slot];
    if (!key) return;
    this.auditionTimer = window.setTimeout(() => {
      this.auditioned = slot;
      this.opts.audition(key.degree);
    }, 220);
  }

  private stopAudition(): void {
    window.clearTimeout(this.auditionTimer);
    if (this.auditioned < 0) return;
    this.auditioned = -1;
    this.opts.auditionStop();
  }

  mount(): void {
    document.body.appendChild(this.el);
    document.addEventListener('mousedown', this.onOutside, true);
    document.addEventListener('keydown', this.onKey, true);
  }

  toggle(anchor: HTMLElement): void {
    if (this.open) {
      this.close();
      return;
    }
    this.anchor = anchor;
    const r = anchor.getBoundingClientRect();
    this.el.classList.remove('hidden');
    this.open = true;
    const w = this.el.offsetWidth || SIZE + 8;
    const h = this.el.offsetHeight || SIZE + 40;
    const left = Math.max(8, Math.min(r.left, window.innerWidth - w - 8));
    const top = Math.max(8, Math.min(r.bottom + 6, window.innerHeight - h - 8));
    this.el.style.left = `${left}px`;
    this.el.style.top = `${top}px`;
    this.hover = -1;
    // Start where the cursor is, so walking the spiral starts from the note the
    // song is on rather than from degree zero.
    this.syncRange();
    const here = Math.max(0, this.current());
    const at = this.layout().findIndex((k) => k.degree === here);
    this.hover = at >= 0 ? at : -1;
    this.shownHere = here;
    this.syncRecord();
    this.draw();
  }

  /** Keep an open spiral in step with the row the sequence cursor moved to. */
  refresh(): void {
    if (!this.open) return;
    const before = this.origin;
    this.syncRange();
    // Follow the sequence cursor when it lands on a new degree, but leave a key
    // the pointer is resting on alone when an edit only changes the row's notes.
    // A moved window re-indexes the keys, so the hover has to be re-found too.
    const here = Math.max(0, this.current());
    if (here !== this.shownHere || this.origin !== before) {
      const at = this.layout().findIndex((k) => k.degree === here);
      this.hover = at >= 0 ? at : -1;
      this.shownHere = here;
    }
    this.draw();
  }

  /**
   * Move the three-lap window so the cursor's row — its root and every chord or
   * stacked voice on it — is inside the keys. Without this, a chord written at
   * octave four sat past the end of a window that always began at degree zero,
   * and the open spiral looked blank.
   */
  private syncRange(): void {
    const t = this.tuning();
    const d = Math.max(1, t.divisions);
    const here = Math.max(0, this.current());
    const notes = this.opts.notes().filter((n) => Number.isFinite(n) && n >= 0);
    const all = [here, ...notes];
    const min = Math.min(...all);
    const max = Math.max(...all);
    const room = Math.max(1, Math.min(TURNS * d + 1, MAX_KEYS) - 1);
    if (this.origin <= min && max <= this.origin + room) return;
    this.origin = Math.max(0, Math.floor(min / d) * d);
    if (max > this.origin + room) {
      // Start on the next octave boundary, not the one below: rounding down can
      // leave the highest chord voice just past the last key when a row spans
      // more than the three laps the canvas can hold.
      this.origin = Math.max(0, Math.ceil((max - room) / d) * d);
    }
  }

  /** Point the record button at the shared switch; the wheel shares it. */
  private syncRecord(): void {
    const on = this.opts.record();
    this.rec.classList.toggle('on', on);
    this.rec.setAttribute('aria-pressed', on ? 'true' : 'false');
    this.rec.title = on
      ? 'Recording the hovered key at the playhead — click to stop'
      : 'Record the hovered key at the playhead while the transport runs';
  }

  close(): void {
    this.stopAudition();
    if (!this.open) return;
    this.open = false;
    this.el.classList.add('hidden');
  }

  get isOpen(): boolean {
    return this.open;
  }

  /**
   * One key per degree, an octave to a turn. The angle is the degree's place in
   * the octave, so an octave is exactly one lap and the spiral is the tuning.
   */
  private layout(): SpiralKey[] {
    const t = this.tuning();
    if (this.laidFor === t && this.laidOrigin === this.origin) return this.keys;
    const d = Math.max(1, t.divisions);
    const n = Math.max(2, Math.min(TURNS * d + 1, MAX_KEYS));
    // One degree per black key, the nearest to each of the five piano cents. A
    // tuning sparse enough to have nothing within a quarter tone keeps none, and
    // then every key is long: five darks would be a lie about its octave.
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
    const keys: SpiralKey[] = [];
    for (let i = 0; i < n; i++) {
      const frac = i / (n - 1);
      const r = R0 + (R1 - R0) * frac;
      const angle = -Math.PI / 2 + (i / d) * Math.PI * 2;
      // What one more degree takes up along the spiral at this radius: keys there
      // are only this wide, so the inner laps are fine and the outer ones open.
      const gap = (r * Math.PI * 2) / d;
      const degree = this.origin + i;
      keys.push({
        degree,
        x: CENTER + Math.cos(angle) * r,
        y: CENTER + Math.sin(angle) * r,
        angle,
        half: Math.max(3.2, Math.min(KEY_LONGEST / 2, gap * 0.43)),
        black: darks.has(degree % d),
        turn: degree % d === 0,
      });
    }
    this.keys = keys;
    this.laidFor = t;
    this.laidOrigin = this.origin;
    return keys;
  }

  /** Which key a pointer event is over, or -1. */
  private keyAt(e: MouseEvent): number {
    this.layout();
    const r = this.canvas.getBoundingClientRect();
    const x = ((e.clientX - r.left) * SIZE) / (r.width || SIZE);
    const y = ((e.clientY - r.top) * SIZE) / (r.height || SIZE);
    let best = -1;
    let bestGap = Infinity;
    this.keys.forEach((k, i) => {
      const gap = Math.hypot(x - k.x, y - k.y);
      const reach = Math.max(KEY_THICK, k.half + 3);
      if (gap <= reach && gap < bestGap) {
        bestGap = gap;
        best = i;
      }
    });
    return best;
  }

  private css(name: string, fallback: string): string {
    const v = getComputedStyle(document.body).getPropertyValue(name).trim();
    return v || fallback;
  }

  /** A rounded rectangle in the canvas's current frame. */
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

  /** The readout beside the spiral, for the key under the pointer. */
  private showInfo(focus: SpiralKey | null, at: number): void {
    const t = this.tuning();
    const { root, name, cents, step, text, writes, tune } = this.info;
    const octaves = Math.max(1, Math.ceil((this.keys.length - 1) / t.divisions));
    const rowNotes = new Set(this.opts.notes().filter((n) => Number.isFinite(n) && n >= 0));
    if (!focus) {
      // Nothing hovered: the readout falls back to the note the cursor is on, so
      // the panel still says where in the song the spiral is pointing.
      const here = Math.max(0, at);
      root.textContent =
        rowNotes.size > 1
          ? `${rowNotes.size} notes in this row`
          : rowNotes.size === 1
            ? 'one note in this row'
            : 'no key under the pointer';
      name.textContent = noteName(t, here);
      cents.textContent = `at the cursor · ${centsOf(t, here).toFixed(1)}\u00a2 above the root`;
      step.textContent = '';
      text.textContent = rowNotes.size
        ? 'the lit keys are the notes written on this row; rest on a key to hear it, click to write it at the cursor.'
        : 'rest on a key to hear it, click to write it at the cursor.';
      writes.textContent = rowNotes.size
        ? 'the row stays lit while the sequence cursor moves'
        : 'the spiral laps once per octave';
      tune.textContent = `${t.name} · ${this.keys.length} keys over ${octaves} octave${octaves === 1 ? '' : 's'}`;
      return;
    }
    const here = Math.max(0, at);
    const chosen = focus.degree === here;
    const inRow = rowNotes.has(focus.degree);
    root.textContent = chosen ? 'at the cursor' : inRow ? 'in this row' : 'under the pointer';
    const octave = Math.floor(focus.degree / t.divisions);
    const inOctave = focus.degree % t.divisions;
    name.textContent = noteName(t, focus.degree);
    cents.textContent = `${centsOf(t, focus.degree) >= 0 ? '+' : ''}${centsOf(t, focus.degree).toFixed(1)}\u00a2 above the root · octave ${octave}, step ${inOctave}`;
    // The interval from the note the cursor is on, which is what a player is
    // actually hearing when they reach for the next key out.
    if (chosen) {
      step.textContent = 'same degree as the cursor';
    } else {
      const delta = centsOf(t, focus.degree) - centsOf(t, here);
      const dir = delta >= 0 ? '+' : '\u2212';
      step.textContent = `${dir}${Math.abs(delta).toFixed(1)}\u00a2 from ${noteName(t, here)}`;
    }
    text.textContent = focus.black
      ? 'one of the degrees a piano would put on a black key — the other key colour, the same tuning.'
      : 'a degree on a white key here; the spiral laps once per octave, so the key a turn out is the same degree an octave higher.';
    writes.textContent = `click or Shift+Enter writes it at the cursor · ⌘Z undoes it`;
    tune.textContent = `${t.name} · ${this.keys.length} keys over ${octaves} octave${octaves === 1 ? '' : 's'}`;
  }

  draw(): void {
    this.syncRange();
    const keys = this.layout();
    const sequenced = new Set(this.opts.notes().filter((n) => Number.isFinite(n) && n >= 0));
    const { ctx } = this;
    const t = this.tuning();
    const accent = this.css('--accent', '#f16a32');
    const accent2 = this.css('--accent-2', '#e9a05f');
    const dim = this.css('--dim', '#888');
    const line = this.css('--line', '#333');
    const panel = this.css('--panel-2', '#222');
    const white = '#e7e3db';
    const black = '#191a1e';

    ctx.clearRect(0, 0, SIZE, SIZE);
    ctx.fillStyle = panel;
    ctx.fillRect(0, 0, SIZE, SIZE);

    // The path the keys sit on, so the spiral is legible even where the keys are
    // too small to touch: it is the tuning's shape, not decoration.
    ctx.beginPath();
    for (let i = 0; i <= 240; i++) {
      const frac = i / 240;
      const r = R0 + (R1 - R0) * frac;
      const a = -Math.PI / 2 + frac * TURNS * Math.PI * 2;
      const x = CENTER + Math.cos(a) * r;
      const y = CENTER + Math.sin(a) * r;
      if (i === 0) ctx.moveTo(x, y);
      else ctx.lineTo(x, y);
    }
    ctx.strokeStyle = line;
    ctx.lineWidth = 1;
    ctx.stroke();

    // The divisions count in the middle: how many keys one lap is.
    ctx.fillStyle = dim;
    ctx.font = '11px ui-monospace, Menlo, monospace';
    ctx.textAlign = 'center';
    ctx.textBaseline = 'middle';
    ctx.fillText(String(t.divisions), CENTER, CENTER);

    const here = Math.max(0, this.current());

    keys.forEach((k, i) => {
      const isHover = i === this.hover;
      const isHere = k.degree === here;
      const isSequenced = sequenced.has(k.degree);
      const thick = k.black ? BLACK_THICK : KEY_THICK;
      ctx.save();
      ctx.translate(k.x, k.y);
      ctx.rotate(k.angle);
      // Local x runs outward along the radius and local y along the spiral, so
      // the key lies along the path. The black keys sit a step further out — the
      // back of the keyboard — and are shallower than the white ones.
      const x0 = k.black ? 1.5 : -thick / 2;
      this.roundRect(x0, -k.half, thick, k.half * 2, Math.min(3.2, k.half * 0.7, thick / 2));
      // A row's chord is lit in the second accent, so every voice of it reads at
      // once without hiding the key under the pointer.
      ctx.fillStyle = isHover ? accent : isSequenced ? accent2 : k.black ? black : white;
      ctx.fill();
      ctx.strokeStyle = isHover || isSequenced || isHere ? accent : k.black ? black : '#b9b4aa';
      ctx.lineWidth = isHere || isHover || isSequenced ? 2 : 1;
      ctx.stroke();
      ctx.restore();

      if (k.turn) {
        // An octave starts here: a mark on the inner end, and its number when the
        // key is wide enough to carry one.
        const inner = Math.hypot(k.x - CENTER, k.y - CENTER) - KEY_THICK / 2 - 8;
        const ix = CENTER + Math.cos(k.angle) * inner;
        const iy = CENTER + Math.sin(k.angle) * inner;
        ctx.beginPath();
        ctx.arc(ix, iy, 1.8, 0, Math.PI * 2);
        ctx.fillStyle = accent2;
        ctx.fill();
        if (k.half > 8) {
          ctx.save();
          ctx.translate(ix, iy);
          ctx.rotate(k.angle);
          ctx.fillStyle = dim;
          ctx.font = '9px ui-monospace, Menlo, monospace';
          ctx.textAlign = 'center';
          ctx.textBaseline = 'middle';
          ctx.fillText(String(k.degree / t.divisions), -9, 0);
          ctx.restore();
        }
      }
    });

    const focus = keys[this.hover] ?? null;
    const octaves = Math.max(1, Math.ceil((keys.length - 1) / t.divisions));
    const count = sequenced.size;
    const lit = count > 0 ? ` · ${count} sequenced key${count === 1 ? '' : 's'} lit` : '';
    this.foot.textContent = focus
      ? `octave to a lap · ${octaves} lap${octaves === 1 ? '' : 's'} shown${lit} · click or Shift+Enter writes · [ ] walk, { } octave`
      : `rest on a key to hear it${lit} · [ ] walk the spiral, { } an octave, Shift+Enter writes · arrows move the sequence, Esc closes`;
    this.showInfo(focus, here);
  }
}
