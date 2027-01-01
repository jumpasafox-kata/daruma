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

import { heldChordReadout, type ChordLength } from './chords';
import { CHORD_LENGTH_OPTIONS, chordLengthLabel } from './chordwheel';
import { addFloatingTitlebar, type FloatingPanelFrame } from './floatingwindow';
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
    held: HTMLDivElement;
    heldName: HTMLButtonElement;
    notice: HTMLDivElement;
    heldMood: HTMLDivElement;
    heldCents: HTMLDivElement;
    heldText: HTMLDivElement;
    heldWrites: HTMLDivElement;
    heldPath: SVGPathElement;
    lengthSelect: HTMLSelectElement;
  };
  private foot!: HTMLDivElement;
  /** A held key just toggled off, so resting on it cannot add it straight back. */
  private holdHoldoff = -1;
  /** The record button: what the pointer rests on is written at the playhead. */
  private rec!: HTMLButtonElement;
  /** The hold switch: keys rested on or clicked stay sounding until it is off. */
  private holdBtn!: HTMLButtonElement;
  private holdOn = false;
  /** Degrees latched by Hold, oldest first, at most one per audition voice. */
  private held: number[] = [];
  /** A short note in the panel, such as who took the shared sound voices. */
  private notice = '';
  private noticeTimer = 0;
  /** The shape the held-chord name opens in Chordomat, when there is one. */
  private heldLinkId: string | null = null;
  /** Degrees selected in Chordomat or Piano Keys, drawn as linked keys. */
  private linked: number[] = [];
  private keys: SpiralKey[] = [];
  private hover = -1;
  /** Dwell timer for the audition, and the key already sounding. */
  private auditionTimer = 0;
  private auditioned = -1;
  private open = false;
  private frame!: FloatingPanelFrame;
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
    if (t instanceof Element) {
      // Chordomat and Piano Keys can stay open beside the spiral: clicks in
      // their windows and on any picker button must not close the spiral.
      if (t.closest('.chord-wheel')) return;
      if (t.closest('#btn-chord, #btn-spiral, #btn-piano')) return;
      // The pattern is how the sequence is navigated, so clicking it must not
      // dismiss the spiral. The toolbar button, Escape, or ⌘J still closes it.
      if (t.closest('#pattern-wrap')) return;
    }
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
      if (e.key === 'Enter' && e.repeat) {
        e.preventDefault();
        e.stopPropagation();
        return;
      }
      if (e.key === 'Enter' && e.shiftKey && this.hover >= 0) {
        const key = this.keys[this.hover];
        if (key) {
          e.preventDefault();
          e.stopPropagation();
          if (this.holdOn) {
            window.clearTimeout(this.auditionTimer);
            this.toggleHeld(key.degree, this.hover);
          } else {
            this.take(key.degree);
          }
        }
        return;
      }
      if (e.key === 'Enter' && !e.shiftKey && this.holdOn) {
        // Hold turns clicks and rests into a chord selection; Return is the
        // commit, writing the held keys together as one cell in the pattern.
        e.preventDefault();
        e.stopPropagation();
        this.commitHeld();
        return;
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
    this.holdHoldoff = -1;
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
      /** Sound the latched keys together, and optionally record the newest one. */
      auditionHeld: (degrees: number[], fresh: number | null) => void;
      auditionStop: () => void;
      /** Write one degree at the cursor; false when it could not be written. */
      write: (degree: number) => boolean;
      /** Write the held keys together as one chord cell; false when it failed. */
      writeChord: (degrees: number[]) => boolean;
      /** Report panel open state so the toolbar button can stay lit. */
      onOpen?: (open: boolean) => void;
      /** Every note written on the cursor row, across all tracks and voices. */
      notes: () => number[];
      /** The shared note length for committed notes and chords. */
      length: () => ChordLength;
      setLength: (length: ChordLength) => void;
      /** Whether hovering writes at the playhead, and the switch for it. */
      record: () => boolean;
      setRecord: (on: boolean) => void;
      /** Write the held keys together at the playhead while the transport runs. */
      recordHeld?: (degrees: number[]) => void;
      /** Show a shape in Chordomat without writing it, opening the wheel if needed. */
      showInChordomat?: (id: string) => void;
      /** Fit Chordomat and Snail Keys inside the screen. */
      fit: () => void;
      /** The linked selection changed in Chordomat or Piano Keys; refresh every picker. */
      linksChanged?: () => void;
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
    // The bottom-right card: the selected chord's Lissajous figure and its
    // Chordomat-style readout, shown only while two or more keys are held.
    const held = document.createElement('div');
    held.className = 'cw-held hidden';
    held.setAttribute('aria-live', 'polite');
    const heldHead = document.createElement('div');
    heldHead.className = 'cw-held-head';
    const heldTag = document.createElement('span');
    heldTag.className = 'cw-held-tag';
    heldTag.textContent = 'held chord';
    const heldName = document.createElement('button');
    heldName.type = 'button';
    heldName.className = 'cw-held-name cw-held-link';
    heldName.onclick = (e) => {
      e.stopPropagation();
      if (this.heldLinkId) this.opts.showInChordomat?.(this.heldLinkId);
    };
    heldHead.append(heldTag, heldName);
    const heldMain = document.createElement('div');
    heldMain.className = 'cw-held-main';
    const heldSigSvg = document.createElementNS('http://www.w3.org/2000/svg', 'svg') as SVGSVGElement;
    heldSigSvg.setAttribute('viewBox', '0 0 100 100');
    heldSigSvg.setAttribute('class', 'cw-held-sig');
    heldSigSvg.setAttribute('aria-hidden', 'true');
    const heldPath = document.createElementNS('http://www.w3.org/2000/svg', 'path') as SVGPathElement;
    heldPath.setAttribute('class', 'cw-held-path');
    heldSigSvg.appendChild(heldPath);
    const heldSide = document.createElement('div');
    heldSide.className = 'cw-held-side';
    const heldMood = document.createElement('div');
    heldMood.className = 'cw-held-mood';
    const heldCents = document.createElement('div');
    heldCents.className = 'cw-held-cents';
    heldSide.append(heldMood, heldCents);
    heldMain.append(heldSigSvg, heldSide);
    const heldText = document.createElement('div');
    heldText.className = 'cw-held-text';
    const heldWrites = document.createElement('div');
    heldWrites.className = 'cw-held-writes';
    held.append(heldHead, heldMain, heldText, heldWrites);
    const lengthBox = document.createElement('div');
    lengthBox.className = 'cw-write';
    lengthBox.classList.add('single');
    const lengthField = document.createElement('div');
    lengthField.className = 'cw-field';
    const lengthCap = document.createElement('label');
    lengthCap.textContent = 'Length';
    const lengthSelect = document.createElement('select');
    for (const o of CHORD_LENGTH_OPTIONS) lengthSelect.add(new Option(o.label, o.value));
    lengthSelect.title =
      'Note length for written notes and committed chords: Auto keeps the tracker rule until the next note on the track; rows use the current speed.';
    lengthSelect.addEventListener('change', () => {
      this.opts.setLength(lengthSelect.value as ChordLength);
      this.syncWrite();
      this.draw();
    });
    lengthField.append(lengthCap, lengthSelect);
    lengthBox.append(lengthField);
    const bottom = document.createElement('div');
    bottom.className = 'cw-bottom';
    bottom.append(held, tune);
    // The same record switch the wheel has, in the same place: arming it plays
    // the pattern from the spiral as the transport runs.
    const head = document.createElement('div');
    head.className = 'cw-head';
    const notice = document.createElement('div');
    notice.className = 'cw-notice hidden';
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
    // The hold switch beside rec: keys rested on or clicked stay sounding, up
    // to four together, until hold is turned off.
    const holdBtn = document.createElement('button');
    holdBtn.type = 'button';
    holdBtn.className = 'cw-rec';
    holdBtn.classList.add('cw-hold');
    holdBtn.textContent = 'hold';
    holdBtn.onclick = (e) => {
      e.stopPropagation();
      this.setHold(!this.holdOn);
    };
    this.holdBtn = holdBtn;
    const switches = document.createElement('div');
    switches.className = 'cw-switches';
    switches.append(holdBtn, rec);
    head.append(root, switches);

    aside.append(head, notice, name, cents, step, text, writes, lengthBox, bottom);
    this.info = {
      root, name, cents, step, text, writes, tune, notice,
      held, heldName, heldMood, heldCents, heldText, heldWrites, heldPath, lengthSelect,
    };

    const body = document.createElement('div');
    body.className = 'cw-body';
    body.append(this.canvas, aside);
    const foot = document.createElement('div');
    foot.className = 'cw-foot';
    this.foot = foot;
    this.el.append(body, foot);
    this.frame = addFloatingTitlebar(
      this.el,
      'Snail Keys',
      () => this.close(),
      'edo.spiral.position',
      { fit: () => this.opts.fit() },
    );

    const hoverAt = (e: PointerEvent | MouseEvent): void => {
      const next = this.keyAt(e);
      if (next === this.hover) return;
      this.hover = next;
      this.holdHoldoff = -1;
      this.draw();
      this.auditionKey(next);
    };

    this.canvas.addEventListener('pointermove', hoverAt);
    this.canvas.addEventListener('pointerdown', (e) => {
      e.preventDefault();
      const slot = this.keyAt(e);
      const key = this.keys[slot];
      if (!key) return;
      window.clearTimeout(this.auditionTimer);
      if (this.holdOn) {
        // Hold is selection mode: a click adds or removes the key from the
        // held chord, and Return commits the whole selection.
        this.hover = slot;
        this.toggleHeld(key.degree, slot);
        return;
      }
      this.stopAudition();
      this.take(key.degree);
    });
    this.canvas.addEventListener('pointerleave', () => {
      this.auditionKey(-1);
      this.holdHoldoff = -1;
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
    if (this.holdOn) {
      const key = this.keys[slot];
      if (!key || slot === this.holdHoldoff) return;
      if (this.held.some((d) => Math.abs(d - key.degree) < 1e-9)) return;
      this.auditionTimer = window.setTimeout(() => {
        // The held set writes as one chord when REC is on, so no single-note
        // hover record is passed here.
        if (this.holdOn) this.holdDegree(key.degree, null);
      }, 220);
      return;
    }
    if (slot === this.auditioned) return;
    this.stopAudition();
    const key = this.keys[slot];
    if (!key) return;
    this.auditionTimer = window.setTimeout(() => {
      this.auditioned = slot;
      this.opts.audition(key.degree);
    }, 220);
  }

  /** Add one degree to the held set; past four, the oldest gives way. */
  private holdDegree(degree: number, fresh: number | null): void {
    if (!this.holdOn) return;
    if (!this.held.some((d) => Math.abs(d - degree) < 1e-9)) {
      this.held.push(degree);
      if (this.held.length > 4) this.held.shift();
    }
    this.opts.auditionHeld([...this.held], fresh);
    this.recordHeldNow();
    this.draw();
  }

  /** Add or remove one key in the held chord selection. */
  private toggleHeld(degree: number, slot: number): void {
    if (!this.holdOn) return;
    const at = this.held.findIndex((d) => Math.abs(d - degree) < 1e-9);
    if (at >= 0) {
      this.held.splice(at, 1);
      this.holdHoldoff = slot;
    } else {
      this.holdHoldoff = -1;
      this.held.push(degree);
      if (this.held.length > 4) this.held.shift();
    }
    if (this.held.length === 0) this.opts.auditionStop();
    else this.opts.auditionHeld([...this.held], null);
    this.recordHeldNow();
    this.draw();
  }

  /** With REC armed and the transport running, write the held keys as one chord cell. */
  private recordHeldNow(): void {
    if (!this.holdOn || !this.opts.record() || this.held.length === 0) return;
    const degrees = [...this.held].sort((a, b) => a - b);
    this.opts.recordHeld?.(degrees);
  }

  /** Return commits the held selection, or the hovered key when none is held. */
  private commitHeld(): void {
    const notes =
      this.held.length > 0
        ? [...this.held]
        : this.hover >= 0 && this.keys[this.hover]
          ? [this.keys[this.hover]!.degree]
          : [];
    if (notes.length === 0) return;
    if (!this.opts.writeChord(notes)) return;
    this.syncRange();
    this.draw();
  }

  /** Arm or drop Hold. Arming latches the hovered key, else the cursor's degree. */
  private setHold(on: boolean): void {
    if (on === this.holdOn) return;
    this.holdOn = on;
    this.holdHoldoff = -1;
    if (on) this.clearNotice();
    window.clearTimeout(this.auditionTimer);
    if (!on) {
      this.held = [];
      if (this.auditioned >= 0) this.auditioned = -1;
      this.opts.auditionStop();
      this.syncHold();
      this.draw();
      // Resume the hover preview wherever the pointer rests.
      if (this.hover >= 0) this.auditionKey(this.hover);
      return;
    }
    // Stop a single preview and latch the hovered key, else the cursor's degree.
    if (this.auditioned >= 0) {
      this.auditioned = -1;
      this.opts.auditionStop();
    }
    const key = this.keys[this.hover];
    const seed = key ? key.degree : Math.max(0, this.current());
    this.held = [seed];
    this.opts.auditionHeld([...this.held], null);
    this.syncHold();
    this.draw();
  }

  /** Highlight keys selected in Chordomat or Piano Keys, in a linked style. */
  setLinked(degrees: number[]): void {
    const next = [...new Set(degrees.filter((d) => Number.isFinite(d) && d >= 0))].sort((a, b) => a - b);
    if (next.length === this.linked.length && next.every((d, i) => Math.abs(d - this.linked[i]!) < 1e-9)) return;
    this.linked = next;
    if (this.open) this.refresh();
  }

  /** The keys this window selects for the other pickers: held keys, else the hovered key. */
  selectedKeys(): number[] {
    if (!this.open) return [];
    if (this.holdOn) return [...new Set(this.held)];
    const key = this.layout()[this.hover];
    return key ? [key.degree] : [];
  }

  /**
   * Release every held key and turn Hold off; Stop or another picker calls this.
   * With `by`, a short note says which picker took the shared sound voices
   * when Hold was on, so the switch turning itself off is never a surprise.
   */
  hush(by?: string): void {
    const hadHold = this.holdOn;
    const had = this.holdOn || this.auditioned >= 0 || this.held.length > 0;
    this.holdOn = false;
    this.held = [];
    this.holdHoldoff = -1;
    window.clearTimeout(this.auditionTimer);
    this.auditioned = -1;
    if (had) this.opts.auditionStop();
    this.syncHold();
    if (by && hadHold) this.setNotice(`${by} took the sound \u2014 Hold is off`);
    else if (!by) this.clearNotice();
    if (had) this.draw();
  }

  /** Show a short note under the switches; it clears itself after four seconds. */
  private setNotice(text: string): void {
    window.clearTimeout(this.noticeTimer);
    this.notice = text;
    this.syncNotice();
    this.noticeTimer = window.setTimeout(() => {
      this.notice = '';
      this.syncNotice();
    }, 4000);
  }

  private clearNotice(): void {
    window.clearTimeout(this.noticeTimer);
    this.notice = '';
    this.syncNotice();
  }

  private syncNotice(): void {
    this.info.notice.textContent = this.notice;
    this.info.notice.classList.toggle('hidden', !this.notice);
  }

  /** The panel's rectangle in the viewport, for fitting the two pickers. */
  frameRect(): { left: number; top: number; width: number; height: number } {
    return this.frame.rect();
  }

  /** Move the panel and remember the place. */
  moveTo(left: number, top: number): void {
    this.frame.moveTo(left, top);
  }

  /** Keep the shared Length selector in step with Chordomat. */
  syncWrite(): void {
    this.info.lengthSelect.value = this.opts.length() ?? 'auto';
  }

  /** Point the hold switch at the latch. */
  private syncHold(): void {
    this.holdBtn.classList.toggle('on', this.holdOn);
    this.holdBtn.setAttribute('aria-pressed', this.holdOn ? 'true' : 'false');
    this.holdBtn.title = this.holdOn
      ? 'Holding selected keys — click keys to toggle them, Return writes the held chord, click hold to release'
      : 'Hold keys you rest on or click: they keep sounding and build a chord (up to four); Return writes the held chord at the cursor';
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
    this.el.classList.remove('hidden');
    this.open = true;
    this.opts.onOpen?.(true);
    this.frame.place(anchor);
    this.hover = -1;
    this.holdHoldoff = -1;
    // Start where the cursor is, so walking the spiral starts from the note the
    // song is on rather than from degree zero.
    this.syncRange();
    const here = Math.max(0, this.current());
    const at = this.layout().findIndex((k) => k.degree === here);
    this.hover = at >= 0 ? at : -1;
    this.shownHere = here;
    this.syncRecord();
    this.syncHold();
    this.syncWrite();
    this.draw();
  }

  /** Keep an open spiral in step with the row the sequence cursor moved to. */
  refresh(): void {
    if (!this.open) return;
    const before = this.origin;
    const beforeKeys = this.layout();
    const hovered = this.hover >= 0 ? (beforeKeys[this.hover]?.degree ?? null) : null;
    this.syncRange();
    // Follow the sequence cursor when it lands on a new degree. When a linked
    // key moves the window instead, re-find the hovered degree in the new keys
    // rather than jumping to the cursor; an edit that only changes the row's
    // notes leaves the hover alone.
    const here = Math.max(0, this.current());
    const keys = this.layout();
    if (here !== this.shownHere) {
      const at = keys.findIndex((k) => k.degree === here);
      this.hover = at >= 0 ? at : -1;
      this.shownHere = here;
    } else if (this.origin !== before) {
      this.hover = hovered === null ? -1 : keys.findIndex((k) => Math.abs(k.degree - hovered) < 1e-9);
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
    const held = this.holdOn ? this.held.filter((n) => Number.isFinite(n) && n >= 0) : [];
    const linked = this.linked.filter((n) => Number.isFinite(n) && n >= 0);
    const all = [here, ...notes, ...held, ...linked];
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

  /** Point the record button at the shared switch; Chordomat and Piano Keys share it. */
  syncRecord(): void {
    const on = this.opts.record();
    this.rec.classList.toggle('on', on);
    this.rec.setAttribute('aria-pressed', on ? 'true' : 'false');
    this.rec.title = on
      ? 'Recording the hovered key or held chord at the playhead — click to stop'
      : 'Record the hovered key or held chord at the playhead while the transport runs';
  }

  close(): void {
    this.frame?.cancelDrag();
    window.clearTimeout(this.auditionTimer);
    this.clearNotice();
    // Hold is a latch: closing the panel leaves its keys sounding so they can
    // carry on while the spiral is out of the way. Without Hold, closing
    // releases the preview as before.
    if (!this.holdOn) this.stopAudition();
    if (!this.open) return;
    this.open = false;
    this.el.classList.add('hidden');
    this.opts.onOpen?.(false);
    this.opts.linksChanged?.();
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
      text.textContent = this.holdOn
        ? rowNotes.size
          ? 'the lit keys are the notes written on this row; rest on or click keys to add them to the held chord, then Return writes it at the cursor.'
          : 'rest on or click keys to add them to the held chord, then Return writes it at the cursor.'
        : rowNotes.size
          ? 'the lit keys are the notes written on this row; rest on a key to hear it, click to write it at the cursor.'
          : 'rest on a key to hear it, click to write it at the cursor.';
      writes.textContent = this.holdOn
        ? 'held keys make one chord cell · Return commits it to Pattern and Piano Roll'
        : rowNotes.size
          ? 'the row stays lit while the sequence cursor moves'
          : 'the spiral laps once per octave';
      tune.textContent = `${t.name} · ${this.keys.length} keys over ${octaves} octave${octaves === 1 ? '' : 's'}`;
      return;
    }
    const here = Math.max(0, at);
    const chosen = focus.degree === here;
    const inRow = rowNotes.has(focus.degree);
    const isLinked = this.linked.some((d) => Math.abs(d - focus.degree) < 1e-9);
    root.textContent = chosen ? 'at the cursor' : inRow ? 'in this row' : isLinked ? 'linked key' : 'under the pointer';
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
    writes.textContent = this.holdOn
      ? 'click or Shift+Enter toggles this key in the held chord · Return writes the chord at the cursor'
      : `click or Shift+Enter writes it at the cursor · ⌘Z undoes it`;
    tune.textContent = `${t.name} · ${this.keys.length} keys over ${octaves} octave${octaves === 1 ? '' : 's'}`;
  }

  /** Show the held keys as a Chordomat-style card in the bottom-right space. */
  private showHeldInfo(t: Tuning): void {
    const { held, heldName, heldMood, heldCents, heldText, heldWrites, heldPath } = this.info;
    const readout = this.holdOn ? heldChordReadout(t, this.held) : null;
    if (!readout) {
      held.classList.add('hidden');
      heldPath.setAttribute('d', '');
      this.heldLinkId = null;
      return;
    }
    held.classList.remove('hidden');
    const approx = Boolean(readout.shape && !readout.exact);
    held.classList.toggle('approx', approx);
    heldPath.setAttribute(
      'd',
      readout.signature
        .map(([x, y], i) => `${i === 0 ? 'M' : 'L'}${(50 + x * 42).toFixed(2)} ${(50 + y * 42).toFixed(2)}`)
        .join(' '),
    );
    // The name is the bridge back to Chordomat: a classified chord opens its
    // own shape there, and an unclassified one opens the nearest shape.
    const link = readout.shape ?? readout.nearest;
    this.heldLinkId = link && this.opts.showInChordomat ? link.id : null;
    heldName.textContent = readout.shape
      ? `${readout.exact ? '' : '≈'}${readout.name}`
      : 'unclassified';
    heldName.disabled = !this.heldLinkId;
    heldName.title = !link
      ? ''
      : readout.shape
        ? `Show ${link.name} in Chordomat`
        : `Open the nearest shape, ${link.name}, in Chordomat`;
    heldMood.textContent = readout.shape
      ? `${readout.shape.mood.label}${approx ? ` · ${Math.round(readout.worst)}\u00a2 off` : ''}`
      : 'Custom';
    heldCents.replaceChildren();
    for (const voice of readout.intervals) {
      const row = document.createElement('div');
      row.className = approx ? 'cw-voice off' : 'cw-voice';
      const plays = document.createElement('span');
      plays.className = 'cw-plays';
      plays.textContent = `${voice.cents >= 0 ? '+' : ''}${voice.cents.toFixed(0)}\u00a2`;
      const just = document.createElement('span');
      just.className = 'cw-just';
      just.textContent = `${voice.just.n}/${voice.just.d} ${voice.just.cents.toFixed(0)}\u00a2`;
      row.append(plays, just);
      heldCents.appendChild(row);
    }
    heldText.textContent = readout.shape
      ? readout.shape.mood.text
      : 'These held keys do not spell a named shape — the figure is drawn from the pitches you hold.';
    heldWrites.textContent = `Return writes ${readout.notes.length} voice${readout.notes.length === 1 ? '' : 's'} at the cursor · ${chordLengthLabel(this.opts.length())}${this.heldLinkId ? ' · click the name for Chordomat' : ''}`;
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
      const isHeld = this.holdOn && this.held.some((d) => Math.abs(d - k.degree) < 1e-9);
      const isLinked = this.linked.some((d) => Math.abs(d - k.degree) < 1e-9);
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
      ctx.fillStyle = isHover ? accent : isHeld || isSequenced ? accent2 : k.black ? black : white;
      ctx.fill();
      if (isLinked && !isHover && !isHeld && !isSequenced) {
        // A linked key keeps its key colour with a wash of the accent over it.
        ctx.globalAlpha = k.black ? 0.5 : 0.36;
        ctx.fillStyle = accent;
        ctx.fill();
        ctx.globalAlpha = 1;
      }
      ctx.strokeStyle = isHover || isHeld || isSequenced || isHere || isLinked ? accent : k.black ? black : '#b9b4aa';
      ctx.lineWidth = isHere || isHover || isHeld || isSequenced || isLinked ? 2 : 1;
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
    const held = this.holdOn ? ` · ${this.held.length} held` : '';
    const lit = count > 0 ? ` · ${count} sequenced key${count === 1 ? '' : 's'} lit` : '';
    const linkedCount = this.linked.filter((d) => keys.some((k) => Math.abs(k.degree - d) < 1e-9)).length;
    const linked = linkedCount > 0 ? ` · ${linkedCount} linked` : '';
    const holdHint = this.holdOn
      ? 'click toggles keys · Return writes the held chord'
      : 'click or Shift+Enter writes';
    this.foot.textContent = focus
      ? `octave to a lap · ${octaves} lap${octaves === 1 ? '' : 's'} shown${lit}${held}${linked} · ${holdHint} · [ ] walk, { } octave`
      : `rest on a key to hear it${lit}${held}${linked} · [ ] walk the spiral, { } an octave · ${holdHint} · arrows move the sequence, Esc closes`;
    this.syncWrite();
    this.showInfo(focus, here);
    this.showHeldInfo(t);
    this.opts.linksChanged?.();
  }
}
