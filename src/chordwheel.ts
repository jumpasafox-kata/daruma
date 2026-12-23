// The chord wheel: every shape drawn as its Lissajous signature, with how it
// feels written beside it.
//
// A chord is a set of frequency ratios against its root, and a Lissajous figure
// is what two periodic motions that are in a ratio draw when they are plotted
// against each other. So the figure is the chord: maj and min differ by their
// third, dim and aug by their fifth, and a 31-EDO third (387¢) draws a slightly
// different figure from a 12-EDO one (400¢) because the tuning really does play
// a different ratio. The wheel puts one figure per shape on a ring; the centre
// shows the shape under the pointer at a size you can read, and the panel beside
// it names the chord, its intervals in this tuning, and its mood.

import {
  CHORDS,
  chordById,
  chordReadout,
  chordSignature,
  chordSpelling,
  nearestJust,
  SCALE_CHORD_ID,
  type ChordShape,
  type ChordWrite,
} from './chords';
import { trackNum } from './song';
import { noteName, type Tuning } from './tuning';

const SIZE = 480;
const CENTER = SIZE / 2;
const RING = 202;
const SLOT = 31;
/**
 * Slot 0 is "off"; then the fixed shapes, then the one built from the loaded
 * scale, clockwise from the top. The ring is sized so that shape does not
 * overlap its neighbour: 2π·182 / (13 + 2) is 60 at this slot diameter of 58.
 */
const SLOTS = CHORDS.length + 2;

/** A shape as it applies to one root: the wheel draws every slot at that root. */
export interface ResolvedChord {
  shape: ChordShape;
  root: number;
}

interface Slot {
  id: string | null;
  label: string;
  cx: number;
  cy: number;
}

export class ChordWheel {
  el: HTMLDivElement;
  private canvas: HTMLCanvasElement;
  private ctx: CanvasRenderingContext2D;
  private info: {
    root: HTMLDivElement;
    name: HTMLDivElement;
    cents: HTMLDivElement;
    mood: HTMLDivElement;
    text: HTMLDivElement;
    writes: HTMLDivElement;
    tune: HTMLDivElement;
  };
  /** The four writer controls, kept so their values can be synced on open. */
  private writes!: {
    inversion: HTMLSelectElement;
    spread: HTMLSelectElement;
    start: HTMLSelectElement;
    layout: HTMLSelectElement;
  };
  private slots: Slot[] = [];
  private foot!: HTMLDivElement;
  /** The record button: what the pointer rests on is written at the playhead. */
  private rec!: HTMLButtonElement;
  private hover = -1;
  /** Dwell timer for the audition, and the slot already sounding. */
  private auditionTimer = 0;
  private auditioned = -1;
  /** A shape being dragged out of the ring, and the ghost that follows the pointer. */
  private drag: { chord: ResolvedChord; ghost: HTMLDivElement } | null = null;
  /** The slot a pointer went down on, until it either clicks or drags. */
  private press: { slot: number; pointer: number; x: number; y: number } | null = null;
  private open = false;
  private onOutside = (e: MouseEvent) => {
    if (!this.open) return;
    const t = e.target as Node | null;
    if (t && (this.el.contains(t) || t === this.anchor)) return;
    this.close();
  };
  private onKey = (e: KeyboardEvent) => {
    if (!this.open) return;
    if (e.key === 'Escape') {
      // Escape abandons a drag; the ring stays open for another try.
      if (this.drag) this.endDrag();
      else this.close();
      e.stopPropagation();
      return;
    }
    if (e.key === 'ArrowRight' || e.key === 'ArrowDown') {
      this.stepHover(1);
      e.preventDefault();
      e.stopPropagation();
      return;
    }
    if (e.key === 'ArrowLeft' || e.key === 'ArrowUp') {
      this.stepHover(-1);
      e.preventDefault();
      e.stopPropagation();
      return;
    }
    if (e.key === 'Enter' && this.hover >= 0) {
      const slot = this.slots[this.hover];
      if (!slot) return;
      this.stopAudition();
      this.onPick(slot.id);
      this.close();
      e.preventDefault();
      e.stopPropagation();
    }
  };

  /** Walk the ring with the arrow keys, auditioning whatever the hover lands on. */
  private stepHover(step: number): void {
    const n = this.slots.length;
    const from = this.hover >= 0 ? this.hover : 0;
    const next = (((from + step) % n) + n) % n;
    this.hover = next;
    this.draw();
    this.auditionSlot(next);
  }
  private anchor: HTMLElement | null = null;

  constructor(
    private tuning: () => Tuning,
    private current: () => ChordShape | null,
    private onPick: (id: string | null) => void,
    /** The shape an id stands for right now, and the root it would be built on. */
    private resolve: (id: string) => ResolvedChord | null,
    /** How a click writes: inversion, spread, and the tracks it may take. */
    private opts: {
      write: () => ChordWrite;
      setWrite: (w: ChordWrite) => void;
      /** How many tracks the song has, for the track picker. */
      tracks: () => number;
      /** Sound a shape where the pointer rests, before it is picked. */
      audition: (chord: ResolvedChord) => void;
      auditionStop: () => void;
      /** A shape being dragged out of the ring: where it would land, or null. */
      dragOver: (chord: ResolvedChord | null, clientX: number, clientY: number) => void;
      /** The shape was let go: write it where it landed. */
      drop: (chord: ResolvedChord, clientX: number, clientY: number) => boolean;
      /** Whether hovering writes at the playhead, and the switch for it. */
      record: () => boolean;
      setRecord: (on: boolean) => void;
      /** Open the saved voicings and progressions panel. */
      openLibrary: () => void;
    },
  ) {
    this.el = document.createElement('div');
    this.el.className = 'chord-wheel hidden';
    this.canvas = document.createElement('canvas');
    this.canvas.className = 'cw-canvas';
    this.canvas.width = SIZE;
    this.canvas.height = SIZE;
    const ctx = this.canvas.getContext('2d');
    if (!ctx) throw new Error('canvas 2d unavailable');
    this.ctx = ctx;

    // The readout beside the ring: name, intervals, mood and one sentence about
    // why it feels that way. It is built once and only its text changes, so the
    // wheel can redraw on every pointer move without rebuilding the DOM.
    const aside = document.createElement('div');
    aside.className = 'cw-info';
    const root = document.createElement('div');
    root.className = 'cw-root';
    const name = document.createElement('div');
    name.className = 'cw-name';
    const cents = document.createElement('div');
    cents.className = 'cw-cents';
    const mood = document.createElement('div');
    mood.className = 'cw-mood';
    const text = document.createElement('div');
    text.className = 'cw-text';
    const writes = document.createElement('div');
    writes.className = 'cw-writes';
    const tune = document.createElement('div');
    tune.className = 'cw-tune';

    // How the next click writes the shape. The wheel chooses the chord; these
    // choose the voicing and the tracks, which a shape cannot decide alone —
    // root position on the tracks after the cursor was the only option before.
    const writeBox = document.createElement('div');
    writeBox.className = 'cw-write';
    const inversion = this.field(
      'Voice',
      [
        { value: '0', text: 'Root position' },
        { value: '1', text: '1st inversion' },
        { value: '2', text: '2nd inversion' },
        { value: '3', text: '3rd inversion' },
      ],
      (v) => this.setWrite({ inversion: Number(v) }),
    );
    const spread = this.field(
      'Voicing',
      [
        { value: 'close', text: 'Close' },
        { value: 'open', text: 'Open' },
      ],
      (v) => this.setWrite({ spread: v === 'open' ? 'open' : 'close' }),
    );
    const start = this.field('Tracks', [], (v) => this.setWrite({ start: v === '' ? null : Number(v) }));
    const layout = this.field(
      'Layout',
      [
        { value: '1', text: 'Stacked' },
        { value: '2', text: 'Every other' },
      ],
      (v) => this.setWrite({ step: v === '2' ? 2 : 1 }),
    );
    const library = document.createElement('button');
    library.type = 'button';
    library.className = 'preset wide';
    library.textContent = 'Chord library…';
    library.title = 'Save voicings and progressions; drag a saved progression from Order into the song';
    library.onclick = (e) => {
      e.stopPropagation();
      this.opts.openLibrary();
    };
    writeBox.append(inversion, spread, start, layout, library);
    this.writes = {
      inversion: inversion.querySelector('select')!,
      spread: spread.querySelector('select')!,
      start: start.querySelector('select')!,
      layout: layout.querySelector('select')!,
    };

    // The record switch sits beside the readout's caption: arming it turns the
    // ring into an instrument that plays the pattern in time instead of only
    // previewing shapes.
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

    aside.append(head, name, cents, mood, text, writeBox, writes, tune);
    this.info = { root, name, cents, mood, text, writes, tune };

    const body = document.createElement('div');
    body.className = 'cw-body';
    body.append(this.canvas, aside);
    const foot = document.createElement('div');
    foot.className = 'cw-foot';
    this.foot = foot;
    this.el.append(body, foot);

    const ids: Array<string | null> = [null, ...CHORDS.map((c) => c.id), SCALE_CHORD_ID];
    this.slots = ids.map((id, i) => {
      const angle = -Math.PI / 2 + (i * Math.PI * 2) / SLOTS;
      return {
        id,
        label: id === SCALE_CHORD_ID ? 'scl' : id ? (chordById(id)?.name ?? id) : '—',
        cx: CENTER + Math.cos(angle) * RING,
        cy: CENTER + Math.sin(angle) * RING,
      };
    });

    const hoverAt = (e: PointerEvent | MouseEvent): void => {
      const next = this.slotAt(e);
      if (next === this.hover) return;
      this.hover = next;
      this.draw();
      this.auditionSlot(next);
    };

    // A press either clicks a shape or lifts it out of the ring: the ghost only
    // appears once the pointer has moved, so a click is still a click.
    this.canvas.addEventListener('pointerdown', (e) => {
      e.preventDefault();
      const slot = this.slotAt(e);
      if (slot < 0 || !this.slots[slot]?.id) return;
      this.press = { slot, pointer: e.pointerId, x: e.clientX, y: e.clientY };
      try {
        this.canvas.setPointerCapture(e.pointerId);
      } catch {
        // Without capture the drag still ends on pointerup over the canvas.
      }
    });

    this.canvas.addEventListener('pointermove', (e) => {
      if (this.press) {
        const moved = Math.hypot(e.clientX - this.press.x, e.clientY - this.press.y);
        if (!this.drag && moved > 5) this.startDrag(e.clientX, e.clientY);
        if (this.drag) {
          this.moveDrag(e.clientX, e.clientY);
          return;
        }
      }
      hoverAt(e);
    });

    const settle = (e: PointerEvent, clicked: boolean): void => {
      const press = this.press;
      this.press = null;
      try {
        this.canvas.releasePointerCapture(e.pointerId);
      } catch {
        // Nothing was captured; nothing to hand back.
      }
      if (this.drag) {
        const { chord } = this.drag;
        this.endDrag();
        if (clicked && this.opts.drop(chord, e.clientX, e.clientY)) this.close();
        return;
      }
      if (!clicked || !press) return;
      const slot = this.slots[press.slot];
      if (!slot) return;
      this.stopAudition();
      this.onPick(slot.id);
      this.close();
    };

    this.canvas.addEventListener('pointerup', (e) => settle(e, true));
    this.canvas.addEventListener('pointercancel', (e) => settle(e, false));
    this.canvas.addEventListener('pointerleave', () => {
      if (this.drag) return;
      this.stopAudition();
      if (this.hover !== -1) {
        this.hover = -1;
        this.draw();
      }
    });
  }

  /**
   * Sound the shape under the pointer once it has rested there. Resting is the
   * gesture because the wheel is swept: an audition on every passing slot would
   * be a smear of notes, but stopping on one is exactly "let me hear this".
   */
  private auditionSlot(slot: number): void {
    window.clearTimeout(this.auditionTimer);
    if (slot === this.auditioned) return;
    this.stopAudition();
    const id = this.slots[slot]?.id ?? null;
    if (!id) return;
    this.auditionTimer = window.setTimeout(() => {
      const resolved = this.resolve(id);
      if (!resolved) return;
      this.auditioned = slot;
      this.opts.audition(resolved);
    }, 220);
  }

  private stopAudition(): void {
    window.clearTimeout(this.auditionTimer);
    if (this.auditioned < 0) return;
    this.auditioned = -1;
    this.opts.auditionStop();
  }

  /** Lift the shape under the press out of the ring and hang it on the pointer. */
  private startDrag(x: number, y: number): void {
    const slot = this.slots[this.press?.slot ?? -1];
    const resolved = slot?.id ? this.resolve(slot.id) : null;
    if (!resolved) return;
    this.stopAudition();
    const ghost = document.createElement('div');
    ghost.className = 'cw-drag';
    const name = document.createElement('b');
    name.dataset.noI18n = '';
    name.textContent = resolved.shape.name;
    const pitch = document.createElement('span');
    pitch.textContent = noteName(this.tuning(), resolved.root);
    ghost.append(name, pitch);
    document.body.appendChild(ghost);
    this.drag = { chord: resolved, ghost };
    this.el.classList.add('dragging');
    this.moveDrag(x, y);
  }

  private moveDrag(x: number, y: number): void {
    const drag = this.drag;
    if (!drag) return;
    drag.ghost.style.left = `${x + 14}px`;
    drag.ghost.style.top = `${y + 14}px`;
    this.opts.dragOver(drag.chord, x, y);
  }

  /** Let the ghost go, and take the drop target's highlight with it. */
  private endDrag(): void {
    const drag = this.drag;
    if (!drag) return;
    drag.ghost.remove();
    this.drag = null;
    this.el.classList.remove('dragging');
    this.opts.dragOver(null, 0, 0);
  }

  /** One labelled control of the writer, from its options. */
  private field(
    label: string,
    options: Array<{ value: string; text: string }>,
    onChange: (value: string) => void,
  ): HTMLDivElement {
    const row = document.createElement('div');
    row.className = 'cw-field';
    const cap = document.createElement('label');
    cap.textContent = label;
    const select = document.createElement('select');
    for (const o of options) select.add(new Option(o.text, o.value));
    select.addEventListener('change', () => onChange(select.value));
    row.append(cap, select);
    return row;
  }

  private setWrite(patch: Partial<ChordWrite>): void {
    this.opts.setWrite({ ...this.opts.write(), ...patch });
    this.syncWrite();
    this.draw();
  }

  /** Point the controls at what the writer is set to; rebuild the track list. */
  private syncWrite(): void {
    const w = this.opts.write();
    const { inversion, spread, start, layout } = this.writes;
    inversion.value = String(Math.max(0, Math.round(w.inversion)));
    spread.value = w.spread;
    layout.value = String(w.step);
    const count = Math.max(1, this.opts.tracks());
    if (start.options.length !== count + 1) {
      start.innerHTML = '';
      start.add(new Option('From cursor', ''));
      for (let i = 0; i < count; i++) start.add(new Option(`Track ${trackNum(i)}`, String(i)));
    }
    // A saved start on a track this song no longer has falls back to the cursor.
    const wanted = w.start === null ? '' : String(w.start);
    start.value = wanted;
    if (start.value !== wanted) start.value = '';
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
    this.syncWrite();
    this.syncRecord();
    this.draw();
  }

  /** Point the record button at the shared switch; the spiral shares it. */
  private syncRecord(): void {
    const on = this.opts.record();
    this.rec.classList.toggle('on', on);
    this.rec.setAttribute('aria-pressed', on ? 'true' : 'false');
    this.rec.title = on
      ? 'Recording the hovered shape at the playhead — click to stop'
      : 'Record the hovered shape at the playhead while the transport runs';
  }

  close(): void {
    this.endDrag();
    this.press = null;
    this.stopAudition();
    if (!this.open) return;
    this.open = false;
    this.el.classList.add('hidden');
  }

  get isOpen(): boolean {
    return this.open;
  }

  /** Which slot a pointer event is over, or -1. */
  private slotAt(e: MouseEvent): number {
    const r = this.canvas.getBoundingClientRect();
    const x = ((e.clientX - r.left) * SIZE) / (r.width || SIZE);
    const y = ((e.clientY - r.top) * SIZE) / (r.height || SIZE);
    let best = -1;
    let bestGap = SLOT + 8;
    this.slots.forEach((s, i) => {
      const gap = Math.hypot(x - s.cx, y - s.cy);
      if (gap < bestGap) {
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

  /** How many voices of a shape miss their interval, built on `root`. */
  private misses(t: Tuning, shape: ChordShape, root: number): number {
    return chordSpelling(t, root, shape).filter((v) => !v.exact).length;
  }

  /**
   * One figure, scaled into a box of the given half-size. `dashed` marks a shape
   * the tuning cannot spell: the figure is still drawn — it is what will play —
   * but a broken outline says its intervals are not the ones the shape names.
   */
  private figure(
    points: Array<[number, number]>,
    cx: number,
    cy: number,
    half: number,
    color: string,
    width: number,
    dashed = false,
  ): void {
    const { ctx } = this;
    ctx.beginPath();
    points.forEach(([x, y], i) => {
      const px = cx + x * half;
      const py = cy + y * half;
      if (i === 0) ctx.moveTo(px, py);
      else ctx.lineTo(px, py);
    });
    ctx.setLineDash(dashed ? [3.5, 2.5] : []);
    ctx.strokeStyle = color;
    ctx.lineWidth = width;
    ctx.lineJoin = 'round';
    ctx.lineCap = 'round';
    ctx.stroke();
    ctx.setLineDash([]);
  }

  /** The text half of the panel, for a shape built on `builtOn`. */
  private showInfo(focus: ChordShape | null, builtOn = 0): void {
    const t = this.tuning();
    const chosen = focus && focus.id === (this.current()?.id ?? null);
    const { root, name, cents, mood, text, writes, tune } = this.info;
    root.textContent = focus
      ? `${chosen ? 'chosen shape' : 'under the pointer'} \u00b7 root ${noteName(t, builtOn)}`
      : '';
    if (!focus) {
      name.textContent = 'no chord';
      cents.textContent = '';
      mood.textContent = '';
      text.textContent = 'hover a shape to see its intervals in this tuning and how it feels.';
      writes.textContent = '';
      tune.dataset.noI18n = '';
      tune.textContent = t.name;
      return;
    }
    const readout = chordReadout(t, focus, builtOn);
    name.dataset.noI18n = '';
    name.textContent = focus.name;
    // One row per voice: what the tuning plays, and the just ratio nearest it.
    // A 350¢ third sitting next to 11/9 (347¢) instead of 5/4 (386¢) is the
    // whole story of a sparse scale, in a glance.
    cents.replaceChildren();
    for (const voice of readout.voices) {
      const row = document.createElement('div');
      row.className = voice.exact ? 'cw-voice' : 'cw-voice off';
      const plays = document.createElement('span');
      plays.className = 'cw-plays';
      plays.textContent = `${voice.cents >= 0 ? '+' : ''}${voice.cents.toFixed(0)}\u00a2`;
      const just = nearestJust(voice.cents);
      const ratio = document.createElement('span');
      ratio.className = 'cw-just';
      ratio.textContent = `${just.n}/${just.d} ${just.cents.toFixed(0)}\u00a2`;
      row.append(plays, ratio);
      cents.appendChild(row);
    }
    mood.textContent = readout.mood.label;
    text.textContent = readout.mood.text;
    // What a click or a drop would lay down, in the writer's own words: the
    // voicing is chosen up here, so the panel has to say it back.
    const w = this.opts.write();
    const count = readout.voices.length;
    const inversion = ['root position', '1st inversion', '2nd inversion', '3rd inversion'][
      Math.max(0, Math.min(3, Math.round(w.inversion)))
    ]!;
    writes.textContent = `${count} voice${count === 1 ? '' : 's'} \u00b7 ${inversion} \u00b7 ${w.spread} \u00b7 ${w.start === null ? 'from the cursor' : `from track ${trackNum(w.start)}`}`;
    // A voice that is not its interval is printed with the miss beside it; the
    // footnote says the shape cannot be spelled here rather than leaving the
    // intervals to look like the shape the name promises.
    tune.textContent = readout.exact
      ? `${t.name} · ${readout.cents.length} voices`
      : `${t.name} · cannot be spelled here: ${Math.round(readout.worst)}\u00a2 off`;
  }

  draw(): void {
    const { ctx } = this;
    const t = this.tuning();
    const accent = this.css('--accent', '#f16a32');
    const text = this.css('--text', '#ddd');
    const dim = this.css('--dim', '#888');
    const line = this.css('--line', '#333');
    const well = this.css('--well', '#1a1a1a');
    const panel = this.css('--panel-2', '#222');

    ctx.clearRect(0, 0, SIZE, SIZE);
    ctx.fillStyle = panel;
    ctx.fillRect(0, 0, SIZE, SIZE);

    const selected = this.current()?.id ?? null;

    // Every slot resolved once per draw: what the shape is at the cursor's root,
    // and whether this tuning can spell it there. Unspellable slots and figures
    // are dashed, so a shape that would write a voice a quarter-tone off its
    // interval is visible on the wheel instead of only in the result.
    const shapes = new Map<string, ResolvedChord | null>();
    for (const id of [...CHORDS.map((c) => c.id), SCALE_CHORD_ID]) shapes.set(id, this.resolve(id));
    const broken = (id: string): boolean => {
      const r = shapes.get(id);
      return !!r && this.misses(t, r.shape, r.root) > 0;
    };
    const unspellable = new Set([...shapes.keys()].filter((id) => broken(id)));

    this.slots.forEach((slot, i) => {
      const isSel = slot.id === selected;
      const isHover = i === this.hover;
      const shape = slot.id ? (shapes.get(slot.id)?.shape ?? null) : null;
      const isBroken = slot.id !== null && unspellable.has(slot.id);
      ctx.beginPath();
      ctx.arc(slot.cx, slot.cy, SLOT, 0, Math.PI * 2);
      ctx.fillStyle = isSel ? accent : isHover ? well : 'rgba(0,0,0,0.25)';
      ctx.fill();
      ctx.setLineDash(isBroken ? [3, 3] : []);
      ctx.strokeStyle = isSel ? accent : isHover ? accent : line;
      ctx.lineWidth = isSel ? 2 : 1;
      ctx.stroke();
      ctx.setLineDash([]);

      if (shape) {
        const points = chordSignature(t, shapes.get(slot.id!)!.root, shape);
        this.figure(points, slot.cx, slot.cy - 5, 15, isSel ? panel : text, 1.1, isBroken);
      } else if (slot.id) {
        // The in-scale slot when the scale does not stack into a chord: a cross,
        // the same shape the pattern uses for "not there".
        ctx.fillStyle = dim;
        ctx.font = '13px ui-monospace, Menlo, monospace';
        ctx.textAlign = 'center';
        ctx.textBaseline = 'middle';
        ctx.fillText('\u00d7', slot.cx, slot.cy - 4);
      } else {
        // "off": a dash, the same mark the pattern uses for an empty cell.
        ctx.fillStyle = isSel ? panel : dim;
        ctx.font = '14px ui-monospace, Menlo, monospace';
        ctx.textAlign = 'center';
        ctx.textBaseline = 'middle';
        ctx.fillText('—', slot.cx, slot.cy - 3);
      }

      ctx.fillStyle = isSel ? panel : isHover ? text : dim;
      ctx.font = '11px ui-monospace, Menlo, monospace';
      ctx.textAlign = 'center';
      ctx.textBaseline = 'middle';
      ctx.fillText(slot.label, slot.cx, slot.cy + 17);
    });

    // Centre: the figure of the shape under the pointer, or of the chosen one.
    const focusId = this.slots[this.hover]?.id ?? selected;
    const focus = focusId ? (shapes.get(focusId)?.shape ?? null) : null;
    const fixed = [...CHORDS.map((c) => c.id)].filter((id) => broken(id)).length;
    const canScale = shapes.get(SCALE_CHORD_ID) !== null;
    this.foot.textContent =
      fixed === 0
        ? 'click a shape to write it at the cursor, or drag one onto a pattern row — ⌘Z undoes it'
        : `${fixed} of ${CHORDS.length} shapes cannot be spelled in ${t.name} at this root — dashed ones write the nearest degree${canScale ? '; scl is built from the scale' : ''} — a drag still places one on any row`;
    if (focus) {
      const points = chordSignature(t, shapes.get(focusId!)!.root, focus);
      this.figure(points, CENTER, CENTER, 68, accent, 1.7, broken(focus.id));
    } else {
      ctx.fillStyle = dim;
      ctx.font = '11px ui-monospace, Menlo, monospace';
      ctx.textAlign = 'center';
      ctx.textBaseline = 'middle';
      ctx.fillText('no chord', CENTER, CENTER);
    }
    this.showInfo(focus, focusId ? (shapes.get(focusId)?.root ?? 0) : 0);
  }
}

export type { ChordShape };
