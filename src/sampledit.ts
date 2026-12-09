// A minimal sample editor: look at the waveform, pick a range, and trim, fade,
// normalise, reverse, mono or gain it, plus set the loop points.
//
// Edits are destructive and each one hands back a new SampleData object, which
// is what tells the engine to resend the buffer to the worklet. The editor
// keeps its own small undo stack: sample audio is not part of the song history
// (see the snapshot filter in main.ts), so Cmd+Z here is the editor's own.

import {
  fadeSample,
  gainSample,
  mixToMono,
  normalizeSample,
  planSlices,
  reverseSample,
  sampleFrames,
  samplePeak,
  sliceSample,
  type SliceMode,
  type SliceSpan,
} from './samples';
import type { SampleData, Zone } from './song';

export interface SampleEditorOptions {
  /** The sample to edit. Never mutated: each edit replaces it. */
  sample: SampleData;
  /** The zone whose loop points the editor shows and sets. */
  zone?: Zone;
  /** Called with a new sample after every edit. */
  onApply: (sample: SampleData) => void;
  /** Called when the loop points change. */
  onLoop?: (start: number, end: number, on: boolean) => void;
  /** Called when the window — the frames the zone plays — changes. */
  onWindow?: (start: number, end: number) => void;
  /** Play a preview through the instrument that owns the zone. */
  onPreview?: () => void;
  /** Make a playable instrument from these spans, one zone per slice. */
  onSlice?: (spans: SliceSpan[], mode: SliceMode) => void;
}

interface Selection {
  a: number;
  b: number;
}

const MAX_UNDO = 24;

export class SampleEditor {
  private root: HTMLElement | null = null;
  private canvas: HTMLCanvasElement | null = null;
  private info: HTMLElement | null = null;
  private undo: SampleData[] = [];
  private sample: SampleData;
  private sel: Selection;
  private opts: SampleEditorOptions;
  private dragFrom: number | null = null;
  private loopOn: boolean;
  private loopStart: number;
  private loopEnd: number;
  /** The frames the zone plays. Both edges are live parameters: the engine reads
   *  them as fractions of the buffer and a lane or the scan can move them. */
  private winStart: number;
  private winEnd: number;
  private sliceMode: SliceMode = 'equal';
  private sliceCount = 8;
  private sliceSens = 0.5;
  private sliceInfo: HTMLElement | null = null;
  private sliceSpans: SliceSpan[] = [];
  private sliceCacheKey = '';

  constructor(opts: SampleEditorOptions) {
    this.opts = opts;
    this.sample = opts.sample;
    const frames = sampleFrames(this.sample);
    this.sel = { a: 0, b: frames };
    this.loopOn = !!opts.zone?.loop.on;
    this.loopStart = opts.zone?.loop.start ?? 0;
    this.loopEnd = opts.zone?.loop.end || frames;
    this.winStart = opts.zone?.start ?? 0;
    this.winEnd = opts.zone?.end || frames;
  }

  get open(): boolean {
    return this.root !== null;
  }

  /** Bring the window up, or refresh it if it is already open. */
  show(): void {
    if (this.root) {
      this.render();
      return;
    }
    const modal = document.createElement('div');
    modal.className = 'modal sample-editor';
    const box = document.createElement('div');
    box.className = 'modal-box sample-box';
    const close = document.createElement('button');
    close.className = 'modal-close';
    close.textContent = '×';
    close.onclick = () => this.close();

    const title = document.createElement('h2');
    title.textContent = 'Sample';

    const canvas = document.createElement('canvas');
    canvas.className = 'sample-wave';
    canvas.onpointerdown = (e) => {
      const frame = this.frameAt(e);
      this.dragFrom = frame;
      this.sel = { a: frame, b: frame };
      canvas.setPointerCapture(e.pointerId);
      this.render();
    };
    canvas.onpointermove = (e) => {
      if (this.dragFrom === null) return;
      this.sel = { a: this.dragFrom, b: this.frameAt(e) };
      this.render();
    };
    canvas.onpointerup = (e) => {
      if (this.dragFrom === null) return;
      this.sel = { a: this.dragFrom, b: this.frameAt(e) };
      this.dragFrom = null;
      canvas.releasePointerCapture(e.pointerId);
      this.render();
    };

    const info = document.createElement('div');
    info.className = 'sample-info';

    const tools = document.createElement('div');
    tools.className = 'sample-tools';
    tools.append(
      this.tool('Preview', () => this.opts.onPreview?.()),
      this.tool('Trim', () => this.edit('trim', (s) => sliceSample(s, this.lo, this.hi))),
      this.tool('Fade in', () => this.edit('fade in', (s) => fadeSample(s, this.lo, this.hi, -1))),
      this.tool('Fade out', () => this.edit('fade out', (s) => fadeSample(s, this.lo, this.hi, 1))),
      this.tool('Normalize', () => this.edit('normalize', (s) => normalizeSample(s))),
      this.tool('Reverse', () => this.edit('reverse', (s) => reverseSample(s))),
      this.tool('Mono', () => this.edit('mono', (s) => mixToMono(s))),
      this.tool('-3 dB', () => this.edit('gain', (s) => gainSample(s, -3))),
      this.tool('+3 dB', () => this.edit('gain', (s) => gainSample(s, 3))),
      this.tool('Undo', () => this.undoLast()),
      this.tool('All', () => {
        this.sel = { a: 0, b: sampleFrames(this.sample) };
        this.render();
      }),
    );

    const loop = document.createElement('div');
    loop.className = 'sample-loop';
    const loopBox = document.createElement('input');
    loopBox.type = 'checkbox';
    loopBox.checked = this.loopOn;
    loopBox.onchange = () => {
      this.loopOn = loopBox.checked;
      this.opts.onLoop?.(this.loopStart, this.loopEnd, this.loopOn);
      this.render();
    };
    const loopLabel = document.createElement('label');
    loopLabel.className = 'sample-loop-on';
    loopLabel.append(loopBox, document.createTextNode(' Loop'));
    const fromSel = this.tool('Loop from selection', () => {
      const frames = sampleFrames(this.sample);
      this.loopStart = Math.max(0, Math.min(frames - 1, this.lo));
      this.loopEnd = Math.max(this.loopStart + 1, Math.min(frames, this.hi));
      this.loopOn = true;
      loopBox.checked = true;
      this.opts.onLoop?.(this.loopStart, this.loopEnd, true);
      this.render();
    });
    const loopInfo = document.createElement('span');
    loopInfo.className = 'dim sample-loop-info';
    loop.append(loopLabel, fromSel, loopInfo);

    // Slicing turns one sample into an instrument whose keys play consecutive
    // spans. Equal is a grid; transients follow the hits in the audio.
    const slice = document.createElement('div');
    slice.className = 'sample-slice';
    const sliceTitle = document.createElement('span');
    sliceTitle.className = 'sample-section-title';
    sliceTitle.textContent = 'Slice';
    const modeLabel = document.createElement('label');
    modeLabel.className = 'sample-slice-field';
    modeLabel.append(document.createTextNode('Mode'));
    const modeSel = document.createElement('select');
    for (const [value, text] of [
      ['equal', 'Equal'],
      ['transient', 'Transients'],
    ] as const) {
      const o = document.createElement('option');
      o.value = value;
      o.textContent = text;
      modeSel.appendChild(o);
    }
    modeSel.value = this.sliceMode;
    modeLabel.appendChild(modeSel);

    const countLabel = document.createElement('label');
    countLabel.className = 'sample-slice-field';
    countLabel.append(document.createTextNode('Count'));
    const countInput = document.createElement('input');
    countInput.type = 'number';
    countInput.min = '2';
    countInput.max = '64';
    countInput.step = '1';
    countInput.value = String(this.sliceCount);
    countLabel.appendChild(countInput);

    const sensLabel = document.createElement('label');
    sensLabel.className = 'sample-slice-field';
    sensLabel.append(document.createTextNode('Sensitivity'));
    const sensInput = document.createElement('input');
    sensInput.type = 'range';
    sensInput.min = '0';
    sensInput.max = '100';
    sensInput.step = '1';
    sensInput.value = String(Math.round(this.sliceSens * 100));
    sensLabel.appendChild(sensInput);

    const sliceButton = this.tool('Slice to instrument', () => {
      const spans = this.currentSlices();
      if (spans.length < 2) {
        this.setSliceInfo('No attack found — lower the sensitivity or use Equal slices');
        return;
      }
      this.opts.onSlice?.(spans, this.sliceMode);
      this.close();
    });
    sliceButton.title = 'Create a new sample instrument with one zone per slice, mapped to consecutive degrees';
    const sliceReadout = document.createElement('span');
    sliceReadout.className = 'dim sample-slice-info';
    this.sliceInfo = sliceReadout;

    const syncSliceFields = (): void => {
      countLabel.hidden = this.sliceMode !== 'equal';
      sensLabel.hidden = this.sliceMode !== 'transient';
      this.sliceCacheKey = '';
      this.render();
    };
    modeSel.onchange = () => {
      this.sliceMode = modeSel.value === 'transient' ? 'transient' : 'equal';
      syncSliceFields();
    };
    countInput.onchange = () => {
      this.sliceCount = Math.max(2, Math.min(64, Math.round(Number(countInput.value) || 8)));
      countInput.value = String(this.sliceCount);
      syncSliceFields();
    };
    sensInput.oninput = () => {
      this.sliceSens = Math.max(0, Math.min(1, Number(sensInput.value) / 100));
      this.sliceCacheKey = '';
      this.render();
    };
    syncSliceFields();
    slice.append(sliceTitle, modeLabel, countLabel, sensLabel, sliceButton, sliceReadout);

    // The window: which part of the file a note plays at all. Two edges, and
    // both are modulation destinations, so they are set here rather than by
    // trimming the audio.
    const win = document.createElement('div');
    win.className = 'sample-loop';
    const winInfo = document.createElement('span');
    winInfo.className = 'dim sample-loop-info';
    win.append(
      document.createTextNode('Window '),
      this.tool('Start ← sel', () => {
        this.winStart = this.lo;
        this.clampWindow();
        this.opts.onWindow?.(this.winStart, this.winEnd);
        this.render();
      }),
      this.tool('End ← sel', () => {
        this.winEnd = this.hi;
        this.clampWindow();
        this.opts.onWindow?.(this.winStart, this.winEnd);
        this.render();
      }),
      this.tool('Whole file', () => {
        this.winStart = 0;
        this.winEnd = sampleFrames(this.sample);
        this.opts.onWindow?.(this.winStart, this.winEnd);
        this.render();
      }),
      winInfo,
    );
    this.winText = winInfo;

    box.append(close, title, canvas, info, tools, slice, win, loop);
    modal.appendChild(box);
    modal.onpointerdown = (e) => {
      if (e.target === modal) this.close();
    };
    document.body.appendChild(modal);
    this.root = modal;
    this.canvas = canvas;
    this.info = info;
    this.infoText = loopInfo;
    this.render();
    // The canvas only knows its width once it is in the layout.
    requestAnimationFrame(() => this.render());
  }

  private infoText: HTMLElement | null = null;
  private winText: HTMLElement | null = null;

  close(): void {
    this.root?.remove();
    this.root = null;
    this.canvas = null;
    this.info = null;
    this.infoText = null;
    this.winText = null;
    this.sliceInfo = null;
    this.sliceSpans = [];
    this.sliceCacheKey = '';
  }

  /** Replace the sample with the result of one edit, and keep the old one. */
  private edit(label: string, fn: (s: SampleData) => SampleData): void {
    if (this.lo === this.hi && label !== 'normalize' && label !== 'reverse' && label !== 'mono' && label !== 'gain') {
      return;
    }
    this.undo.push(this.sample);
    if (this.undo.length > MAX_UNDO) this.undo.shift();
    const next = fn(this.sample);
    this.sample = next;
    this.sliceCacheKey = '';
    // Keep the selection across the edit (clamped to the new length), so an
    // edit can be followed by another one on the same range — normalize then
    // trim, for instance.
    const frames = sampleFrames(next);
    this.sel = { a: Math.min(this.sel.a, frames), b: Math.min(this.sel.b, frames) };
    this.clampLoop();
    this.clampWindow();
    this.opts.onApply(next);
    this.opts.onLoop?.(this.loopStart, this.loopEnd, this.loopOn);
    this.opts.onWindow?.(this.winStart, this.winEnd);
    this.render(label);
  }

  private undoLast(): void {
    const prev = this.undo.pop();
    if (!prev) return;
    this.sample = prev;
    this.sliceCacheKey = '';
    const frames = sampleFrames(prev);
    this.sel = { a: Math.min(this.sel.a, frames), b: Math.min(this.sel.b, frames) };
    this.clampLoop();
    this.clampWindow();
    this.opts.onApply(prev);
    this.opts.onLoop?.(this.loopStart, this.loopEnd, this.loopOn);
    this.opts.onWindow?.(this.winStart, this.winEnd);
    this.render('undo');
  }

  private clampLoop(): void {
    const frames = sampleFrames(this.sample);
    this.loopStart = Math.max(0, Math.min(frames - 1, this.loopStart));
    this.loopEnd = Math.max(this.loopStart + 1, Math.min(frames, this.loopEnd));
  }

  private clampWindow(): void {
    const frames = sampleFrames(this.sample);
    this.winStart = Math.max(0, Math.min(frames - 1, Math.round(this.winStart)));
    this.winEnd = Math.max(this.winStart + 1, Math.min(frames, Math.round(this.winEnd)));
  }

  private get lo(): number {
    return Math.max(0, Math.min(Math.round(this.sel.a), Math.round(this.sel.b)));
  }

  private get hi(): number {
    const frames = sampleFrames(this.sample);
    return Math.min(frames, Math.max(Math.round(this.sel.a), Math.round(this.sel.b)));
  }

  /** The current selection's slices, cached until the range or settings move. */
  private currentSlices(): SliceSpan[] {
    const key = `${this.sliceMode}:${this.sliceCount}:${this.sliceSens.toFixed(3)}:${this.lo}:${this.hi}`;
    if (key === this.sliceCacheKey) return this.sliceSpans;
    this.sliceCacheKey = key;
    this.sliceSpans = planSlices(
      this.sample,
      this.lo,
      this.hi,
      this.sliceMode,
      this.sliceCount,
      this.sliceSens,
    );
    return this.sliceSpans;
  }

  private setSliceInfo(text: string): void {
    if (this.sliceInfo) this.sliceInfo.textContent = text;
  }

  private frameAt(e: PointerEvent): number {
    const canvas = this.canvas;
    if (!canvas) return 0;
    const rect = canvas.getBoundingClientRect();
    const frames = sampleFrames(this.sample);
    const x = Math.max(0, Math.min(rect.width, e.clientX - rect.left));
    return Math.round((x / Math.max(1, rect.width)) * frames);
  }

  private tool(text: string, onclick: () => void): HTMLButtonElement {
    const b = document.createElement('button');
    b.className = 'preset';
    b.textContent = text;
    b.onclick = onclick;
    return b;
  }

  /** Redraw the waveform, selection and loop markers, and the numbers. */
  private render(label?: string): void {
    const canvas = this.canvas;
    const info = this.info;
    if (!canvas || !info) return;
    const frames = sampleFrames(this.sample);
    const dpr = window.devicePixelRatio || 1;
    const w = canvas.clientWidth || 640;
    const h = canvas.clientHeight || 160;
    canvas.width = Math.max(1, Math.round(w * dpr));
    canvas.height = Math.max(1, Math.round(h * dpr));
    const g = canvas.getContext('2d');
    if (!g) return;
    g.setTransform(dpr, 0, 0, dpr, 0, 0);
    g.clearRect(0, 0, w, h);
    g.fillStyle = 'rgba(0,0,0,0.35)';
    g.fillRect(0, 0, w, h);

    // Selection wash, so a trim target is visible before the edit.
    const sx = (this.lo / Math.max(1, frames)) * w;
    const ex = (this.hi / Math.max(1, frames)) * w;
    g.fillStyle = 'rgba(120,200,255,0.16)';
    g.fillRect(sx, 0, ex - sx, h);

    g.strokeStyle = 'rgba(255,255,255,0.18)';
    g.beginPath();
    g.moveTo(0, h / 2);
    g.lineTo(w, h / 2);
    g.stroke();

    // One min/max column per pixel.
    const chans = this.sample.pcm;
    g.strokeStyle = '#8fd6ff';
    g.beginPath();
    for (let x = 0; x < w; x++) {
      const a = Math.floor((x / w) * frames);
      const b = Math.max(a + 1, Math.floor(((x + 1) / w) * frames));
      let lo = 1;
      let hi = -1;
      for (const ch of chans) {
        for (let i = a; i < b && i < ch.length; i++) {
          const v = ch[i]!;
          if (v < lo) lo = v;
          if (v > hi) hi = v;
        }
      }
      if (lo > hi) continue;
      g.moveTo(x + 0.5, h / 2 - hi * (h / 2));
      g.lineTo(x + 0.5, h / 2 - lo * (h / 2));
    }
    g.stroke();

    // The window's edges, in a colour of their own so they are not read as loop
    // points: these two decide whether a frame is heard at all.
    g.strokeStyle = '#7ee0a2';
    for (const f of [this.winStart, this.winEnd]) {
      const x = (f / Math.max(1, frames)) * w;
      g.beginPath();
      g.moveTo(x, 0);
      g.lineTo(x, h);
      g.stroke();
    }

    // Slice boundaries, and a light wash on every other span so the division
    // is readable even when the waveform is dense. While a selection drag is in
    // progress the old spans stay visible; detection runs on release.
    if (this.dragFrom === null) {
      const spans = this.currentSlices();
      g.fillStyle = 'rgba(237,113,68,0.07)';
      spans.forEach((span, i) => {
        if (i % 2 === 0) return;
        const a = (span.start / Math.max(1, frames)) * w;
        const b = (span.end / Math.max(1, frames)) * w;
        g.fillRect(a, 0, b - a, h);
      });
      g.save();
      g.setLineDash([3, 3]);
      g.strokeStyle = 'rgba(237,113,68,0.8)';
      for (const span of spans.slice(1)) {
        const x = (span.start / Math.max(1, frames)) * w;
        g.beginPath();
        g.moveTo(x, 0);
        g.lineTo(x, h);
        g.stroke();
      }
      g.restore();
      this.setSliceInfo(
        `${spans.length} ${this.sliceMode === 'transient' ? 'transient' : 'equal'} slice${
          spans.length === 1 ? '' : 's'
        }`,
      );
    } else {
      this.setSliceInfo('release to find slices');
    }

    // Loop points.
    if (this.loopOn) {
      g.strokeStyle = '#ffb74d';
      for (const f of [this.loopStart, this.loopEnd]) {
        const x = (f / Math.max(1, frames)) * w;
        g.beginPath();
        g.moveTo(x, 0);
        g.lineTo(x, h);
        g.stroke();
      }
    }

    const peak = samplePeak(this.sample);
    const selFrames = Math.max(0, this.hi - this.lo);
    const parts = [
      `${frames} frames`,
      `${this.sample.rate} Hz`,
      `${chans.length === 2 ? 'stereo' : 'mono'}`,
      `${(frames / this.sample.rate).toFixed(2)} s`,
      `peak ${peak.toFixed(3)}`,
      `selection ${selFrames} frames`,
    ];
    if (label) parts.push(label);
    info.textContent = parts.join(' · ');
    if (this.infoText) {
      this.infoText.textContent = this.loopOn
        ? `loop ${this.loopStart}–${this.loopEnd}`
        : 'loop off';
    }
    if (this.winText) {
      this.winText.textContent = `${this.winStart}–${this.winEnd} · ${
        this.winEnd - this.winStart
      } frames`;
    }
  }
}
