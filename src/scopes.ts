// Two views of what is actually coming out of the engine: the waveform, and
// left against right. They are the pair RyanRitchie's Oscilloscope puts on
// screen for Max for Live, and the pad under them sets both of their scales the
// way that device's XY pad does — time base across, level up and down.
//
// All of the analysis is the host's (`native/src/scope.rs`): it sends a trace
// already triggered on a rising crossing, and the stereo pairs of the same
// window. Nothing here computes anything — this file only draws, so the scopes
// show what the engine measured and not what the browser guessed.

import { scopeColors } from './theme';
import { SCOPE_GAIN_MAX, SCOPE_GAIN_MIN, SCOPE_SPAN_MAX, SCOPE_SPAN_MIN } from './fx';

/**
 * One analysed window from the host. Both views are drawn from this, so they
 * stay in step: `wave` is a mono trace starting on a rising zero crossing, `xy`
 * holds left/right pairs, and `spec` is the spectrum of the same window (the
 * host still sends it; the sonogram that used to draw it is gone).
 */
export interface ScopeFrame {
  sr: number;
  wave: Float32Array;
  spec: Float32Array;
  xy: Float32Array;
}

/** What the pad sets: how much of the host's window is drawn, and the gain. */
export interface ScopeScales {
  span: number;
  gain: number;
}

/** Views redraw at this rate — a scope does not need the display's refresh. */
const FRAME_MS = 33;

function clampNumber(v: number, lo: number, hi: number): number {
  return Math.max(lo, Math.min(hi, Number.isFinite(v) ? v : lo));
}

/** Where a window length sits across the pad: the whole window at the left
 *  edge, the narrowest one at the right. */
export function spanFraction(span: number): number {
  const s = clampNumber(span, SCOPE_SPAN_MIN, SCOPE_SPAN_MAX);
  return Math.log(SCOPE_SPAN_MAX / s) / Math.log(SCOPE_SPAN_MAX / SCOPE_SPAN_MIN);
}

/** The window length a point that far across the pad asks for. */
export function spanOf(fx: number): number {
  const t = clampNumber(fx, 0, 1);
  return Math.round(SCOPE_SPAN_MAX * Math.pow(SCOPE_SPAN_MIN / SCOPE_SPAN_MAX, t));
}

/** Gain runs from the bottom of the pad (0.5×) to the top (8×), so pushing up
 *  magnifies the trace. */
export function gainFraction(gain: number): number {
  const g = clampNumber(gain, SCOPE_GAIN_MIN, SCOPE_GAIN_MAX);
  return 1 - Math.log(g / SCOPE_GAIN_MIN) / Math.log(SCOPE_GAIN_MAX / SCOPE_GAIN_MIN);
}

/** The gain a point that far down the pad asks for. */
export function gainOf(fy: number): number {
  const t = 1 - clampNumber(fy, 0, 1);
  return SCOPE_GAIN_MIN * Math.pow(SCOPE_GAIN_MAX / SCOPE_GAIN_MIN, t);
}

/* -------------------------------------------------------------------- view */

export class Scopes {
  private wave: CanvasRenderingContext2D;
  private xy: CanvasRenderingContext2D;
  private pad: CanvasRenderingContext2D;
  private frame: ScopeFrame | null = null;
  private lastDraw = 0;
  private dpr = 1;
  /** Kept so it is not collected: a dropped observer stops reporting sizes. */
  private ro: ResizeObserver;

  constructor(
    private waveCanvas: HTMLCanvasElement,
    private xyCanvas: HTMLCanvasElement,
    private padCanvas: HTMLCanvasElement,
    private scales: () => ScopeScales,
  ) {
    const wave = waveCanvas.getContext('2d');
    const xy = xyCanvas.getContext('2d');
    const pad = padCanvas.getContext('2d');
    if (!wave || !xy || !pad) throw new Error('canvas 2d unavailable');
    this.wave = wave;
    this.xy = xy;
    this.pad = pad;
    this.resize();
    this.ro = new ResizeObserver(() => {
      this.resize();
      this.draw(true);
    });
    this.ro.observe(waveCanvas.parentElement ?? waveCanvas);
  }

  /** New audio to show. Called as often as the source has it. */
  push(frame: ScopeFrame): void {
    this.frame = frame;
  }

  private resize(): void {
    this.dpr = window.devicePixelRatio || 1;
    for (const c of [this.waveCanvas, this.xyCanvas, this.padCanvas]) {
      const w = c.clientWidth;
      const h = c.clientHeight;
      if (w === 0 || h === 0) continue;
      c.width = Math.round(w * this.dpr);
      c.height = Math.round(h * this.dpr);
    }
    for (const ctx of [this.wave, this.xy, this.pad]) {
      ctx.setTransform(this.dpr, 0, 0, this.dpr, 0, 0);
    }
  }

  draw(force = false): void {
    const now = performance.now();
    if (!force && now - this.lastDraw < FRAME_MS) return;
    this.lastDraw = now;
    const f = this.frame;
    if (!f || f.wave.length === 0) {
      this.clearIdle();
      this.drawPad();
      return;
    }
    this.drawWave(f);
    this.drawXY(f);
    this.drawPad();
  }

  /** The pad on its own, for a drag that changes the scales between frames. */
  drawPad(): void {
    const ctx = this.pad;
    const c = scopeColors();
    const w = ctx.canvas.width / this.dpr;
    const h = ctx.canvas.height / this.dpr;
    if (w <= 0 || h <= 0) return;
    ctx.fillStyle = c.bg;
    ctx.fillRect(0, 0, w, h);

    // The field says which way the axes go without a word of text: the tint runs
    // from the wide, quiet end (bottom left) to the narrow, loud one.
    ctx.globalAlpha = 0.18;
    const field = ctx.createLinearGradient(0, h, w, 0);
    field.addColorStop(0, c.ok);
    field.addColorStop(1, c.accent);
    ctx.fillStyle = field;
    ctx.fillRect(0, 0, w, h);
    ctx.globalAlpha = 1;

    // Thirds, so the pad reads as a grid rather than a swatch.
    ctx.strokeStyle = c.grid;
    ctx.lineWidth = 1;
    ctx.beginPath();
    for (let i = 1; i < 3; i++) {
      const x = Math.round((w * i) / 3) + 0.5;
      const y = Math.round((h * i) / 3) + 0.5;
      ctx.moveTo(x, 0);
      ctx.lineTo(x, h);
      ctx.moveTo(0, y);
      ctx.lineTo(w, y);
    }
    ctx.stroke();

    const s = this.scales();
    const px = spanFraction(s.span) * (w - 8) + 4;
    const py = gainFraction(s.gain) * (h - 8) + 4;
    ctx.strokeStyle = c.grid;
    ctx.beginPath();
    ctx.moveTo(Math.round(px) + 0.5, 0);
    ctx.lineTo(Math.round(px) + 0.5, h);
    ctx.moveTo(0, Math.round(py) + 0.5);
    ctx.lineTo(w, Math.round(py) + 0.5);
    ctx.stroke();

    ctx.fillStyle = c.accent;
    ctx.beginPath();
    ctx.arc(px, py, 3.2, 0, Math.PI * 2);
    ctx.fill();
  }

  /** No frames: the screens keep their frames, so an idle scope looks like a
   *  scope waiting rather than an empty box. */
  private clearIdle(): void {
    for (const ctx of [this.wave, this.xy]) this.grid(ctx);
  }

  /** The frame both screens are drawn on: quarters, the centre one brighter. */
  private grid(ctx: CanvasRenderingContext2D): void {
    const c = scopeColors();
    const w = ctx.canvas.width / this.dpr;
    const h = ctx.canvas.height / this.dpr;
    ctx.fillStyle = c.bg;
    ctx.fillRect(0, 0, w, h);
    ctx.strokeStyle = c.grid;
    ctx.lineWidth = 1;
    ctx.beginPath();
    for (const y of [h * 0.25, h * 0.5, h * 0.75]) {
      ctx.moveTo(0, Math.round(y) + 0.5);
      ctx.lineTo(w, Math.round(y) + 0.5);
    }
    for (const x of [w * 0.25, w * 0.5, w * 0.75]) {
      ctx.moveTo(Math.round(x) + 0.5, 0);
      ctx.lineTo(Math.round(x) + 0.5, h);
    }
    ctx.stroke();
  }

  private drawWave(f: ScopeFrame): void {
    const ctx = this.wave;
    const c = scopeColors();
    const w = ctx.canvas.width / this.dpr;
    const h = ctx.canvas.height / this.dpr;
    // A frame at every gain: quarters both ways, the centre one brighter.
    this.grid(ctx);

    // Already triggered by the host, so a steady tone stands still and nothing
    // here has to hunt for it. The window is however much of the trace the pad
    // asks for; the amplitude is the pad's other axis.
    const src = f.wave;
    const { span, gain } = this.scales();
    const n = Math.max(2, Math.min(src.length, Math.round(span)));
    const mid = h / 2;
    const amp = (h / 2 - 3) * gain;
    ctx.strokeStyle = c.accent2;
    ctx.lineWidth = 1.4;
    ctx.beginPath();
    for (let i = 0; i < n; i++) {
      const s = src[Math.floor((i * src.length) / n)] ?? 0;
      const x = (i / (n - 1)) * w;
      // A hot trace rides its own box instead of drawing over the card.
      const y = Math.max(1, Math.min(h - 1, mid - Math.max(-1, Math.min(1, s)) * amp));
      if (i === 0) ctx.moveTo(x, y);
      else ctx.lineTo(x, y);
    }
    ctx.stroke();
  }

  private drawXY(f: ScopeFrame): void {
    const ctx = this.xy;
    const c = scopeColors();
    const w = ctx.canvas.width / this.dpr;
    const h = ctx.canvas.height / this.dpr;
    // A translucent wipe leaves a short trail, so a steady figure stays bright
    // and a changing one smears instead of flickering.
    ctx.fillStyle = c.bg;
    ctx.globalAlpha = 0.36;
    ctx.fillRect(0, 0, w, h);
    ctx.globalAlpha = 1;

    const cx = w / 2;
    const cy = h / 2;
    const base = Math.min(w, h) / 2 - 3;
    const { span, gain } = this.scales();
    const r = base * gain;

    // Crosshair and the circle the figure sits in at unity gain.
    ctx.strokeStyle = c.grid;
    ctx.lineWidth = 1;
    ctx.beginPath();
    ctx.moveTo(Math.round(cx) + 0.5, 0);
    ctx.lineTo(Math.round(cx) + 0.5, h);
    ctx.moveTo(0, Math.round(cy) + 0.5);
    ctx.lineTo(w, Math.round(cy) + 0.5);
    ctx.stroke();
    ctx.beginPath();
    ctx.arc(cx, cy, base, 0, Math.PI * 2);
    ctx.stroke();

    const pairs = Math.min(Math.floor(f.xy.length / 2), Math.round(span));
    if (pairs === 0) return;
    ctx.strokeStyle = c.accent;
    ctx.lineWidth = 1.2;
    ctx.beginPath();
    for (let i = 0; i < pairs; i++) {
      const l = f.xy[i * 2] ?? 0;
      const rr = f.xy[i * 2 + 1] ?? 0;
      // Not clamped: a magnified figure runs past the box and is cut by the
      // canvas edge, the way a scope's trace is, instead of smearing along it.
      const x = cx + rr * r;
      const y = cy - l * r;
      if (i === 0) ctx.moveTo(x, y);
      else ctx.lineTo(x, y);
    }
    ctx.stroke();
  }
}

/* ----------------------------------------- a lissajous oscilloscope */

/**
 * sternmull's Oscilloscope 2.0 for Max for Live is a lissajous display: one
 * channel deflects the beam horizontally and the other vertically, and its
 * presets change the colour and the drawing mode. This is that device — the
 * figure, the colour grid its ink comes from, every drawing mode and the presets
 * that set colour and mode together.
 */
export interface LissajousState {
  /** Where the handle sits on the colour grid: across is the hue, up is the
   *  brightness. */
  hue: number;
  level: number;
  /** 0 line, 1 dots, 2 glow, 3 rainbow, 4 beam — see `LISSAJOUS_MODES`. */
  mode: number;
  /** How much of the last frame is left standing: 0 clears it, 0.9 barely fades. */
  trail: number;
  /** The figure's size against its box. */
  scale: number;
  /** Left drives the horizontal axis unless this swaps the two. */
  swap: boolean;
  /** Explicit ink colour (#rrggbb). Absent uses the colour grid's hue and level. */
  fg?: string;
  /** Explicit screen colour (#rrggbb). Absent uses the theme's pattern background. */
  bg?: string;
  /** Show the centre crosshair lines behind the figure. Default true. */
  crosshair?: boolean;
  /** A device that is off keeps its screen and drops its trace. */
  on: boolean;
}

export const LISSAJOUS_MODES: string[] = ['Line', 'Dots', 'Glow', 'Rainbow', 'Beam'];

/** A hue and a brightness as #rrggbb: the trace's ink from the colour grid. */
export function traceColour(hue: number, level: number): string {
  const h = (((hue % 1) + 1) % 1);
  const s = 0.92;
  const l = 0.1 + Math.max(0, Math.min(1, level)) * 0.48;
  const q = l < 0.5 ? l * (1 + s) : l + s - l * s;
  const p = 2 * l - q;
  const channel = (t: number): number => {
    const u = ((t % 1) + 1) % 1;
    const v =
      u < 1 / 6
        ? p + (q - p) * 6 * u
        : u < 0.5
          ? q
          : u < 2 / 3
            ? p + (q - p) * (2 / 3 - u) * 6
            : p;
    return Math.round(Math.max(0, Math.min(1, v)) * 255);
  };
  return `#${[channel(h + 1 / 3), channel(h), channel(h - 1 / 3)]
    .map((v) => v.toString(16).padStart(2, '0'))
    .join('')}`;
}

/** The colour grid: hue across, brightness up, and the handle where the device's
 *  colour sits. The whole palette of that device is this one picture. */
export function paintColourGrid(canvas: HTMLCanvasElement, st: { hue: number; level: number }): void {
  const dpr = Math.min(2, window.devicePixelRatio || 1);
  const w = canvas.clientWidth;
  const h = canvas.clientHeight;
  if (w < 2 || h < 2) return;
  canvas.width = Math.round(w * dpr);
  canvas.height = Math.round(h * dpr);
  const ctx = canvas.getContext('2d');
  if (!ctx) return;
  ctx.setTransform(dpr, 0, 0, dpr, 0, 0);
  // A column every two pixels: each a hue running bright at the top to dark at
  // the bottom, so the grid reads as colour and as level at once.
  const step = 2;
  for (let x = 0; x < w; x += step) {
    const hue = Math.round((x / w) * 360);
    const g = ctx.createLinearGradient(0, 0, 0, h);
    g.addColorStop(0, `hsl(${hue} 92% 62%)`);
    g.addColorStop(0.6, `hsl(${hue} 92% 32%)`);
    g.addColorStop(1, `hsl(${hue} 92% 9%)`);
    ctx.fillStyle = g;
    ctx.fillRect(x, 0, step, h);
  }
  const px = Math.max(5, Math.min(w - 5, st.hue * (w - 10) + 5));
  const py = Math.max(5, Math.min(h - 5, (1 - st.level) * (h - 10) + 5));
  ctx.strokeStyle = 'rgba(0, 0, 0, 0.55)';
  ctx.lineWidth = 1;
  ctx.beginPath();
  ctx.arc(px, py, 5.8, 0, Math.PI * 2);
  ctx.stroke();
  ctx.strokeStyle = 'rgba(255, 255, 255, 0.9)';
  ctx.lineWidth = 1.5;
  ctx.beginPath();
  ctx.arc(px, py, 4.6, 0, Math.PI * 2);
  ctx.stroke();
}

export class Lissajous {
  private ctx: CanvasRenderingContext2D;
  private frame: ScopeFrame | null = null;
  private lastDraw = 0;
  private dpr = 1;
  /** A changed screen colour or guide must not leave the old picture behind. */
  private opaqueNext = true;
  private lastBg: string | null = null;
  private lastCrosshair: boolean | null = null;
  private ro: ResizeObserver;

  constructor(
    private canvas: HTMLCanvasElement,
    private state: () => LissajousState,
  ) {
    const ctx = canvas.getContext('2d');
    if (!ctx) throw new Error('canvas 2d unavailable');
    this.ctx = ctx;
    this.resize();
    this.ro = new ResizeObserver(() => {
      this.resize();
      this.draw(true);
    });
    this.ro.observe(canvas.parentElement ?? canvas);
  }

  /** The card is rebuilt on every render, so its observer goes with it. */
  dispose(): void {
    this.ro.disconnect();
  }

  push(frame: ScopeFrame): void {
    this.frame = frame;
  }

  private resize(): void {
    this.dpr = Math.min(2, window.devicePixelRatio || 1);
    const w = this.canvas.clientWidth;
    const h = this.canvas.clientHeight;
    if (w > 0 && h > 0) {
      this.canvas.width = Math.round(w * this.dpr);
      this.canvas.height = Math.round(h * this.dpr);
      this.opaqueNext = true;
    }
    this.ctx.setTransform(this.dpr, 0, 0, this.dpr, 0, 0);
  }

  draw(force = false): void {
    const now = performance.now();
    if (!force && now - this.lastDraw < FRAME_MS) return;
    this.lastDraw = now;
    const ctx = this.ctx;
    const st = this.state();
    const c = scopeColors();
    const w = this.canvas.clientWidth;
    const h = this.canvas.clientHeight;
    if (w <= 0 || h <= 0) return;

    const bg = st.bg || c.bg;
    const crosshair = st.crosshair !== false;
    const ink = st.fg || traceColour(st.hue, st.level);
    if (bg !== this.lastBg || crosshair !== this.lastCrosshair) {
      this.lastBg = bg;
      this.lastCrosshair = crosshair;
      this.opaqueNext = true;
    }
    // The wipe is the persistence: a long trail leaves the last figures behind.
    // A fresh canvas, a new background or a new guide state starts clean.
    ctx.fillStyle = bg;
    ctx.globalAlpha = this.opaqueNext ? 1 : Math.max(0.06, 1 - Math.min(0.92, st.trail));
    ctx.fillRect(0, 0, w, h);
    this.opaqueNext = false;
    ctx.globalAlpha = 1;

    const cx = w / 2;
    const cy = h / 2;
    const r = (Math.min(w, h) / 2 - 4) * Math.max(0.2, st.scale);
    // The frame, faint enough that a bright trace reads over it. A custom
    // screen or ink gets a guide in the ink colour so it remains readable.
    const custom = Boolean(st.fg || st.bg);
    ctx.strokeStyle = custom ? ink : c.grid;
    ctx.globalAlpha = custom ? 0.3 : 0.5;
    ctx.lineWidth = 1;
    if (crosshair) {
      ctx.beginPath();
      ctx.moveTo(Math.round(cx) + 0.5, 0);
      ctx.lineTo(Math.round(cx) + 0.5, h);
      ctx.moveTo(0, Math.round(cy) + 0.5);
      ctx.lineTo(w, Math.round(cy) + 0.5);
      ctx.stroke();
    }
    ctx.beginPath();
    ctx.arc(cx, cy, Math.min(w, h) / 2 - 4, 0, Math.PI * 2);
    ctx.stroke();
    ctx.globalAlpha = 1;

    const f = this.frame;
    if (!st.on || !f || f.xy.length < 4) return;
    const pairs = Math.min(Math.floor(f.xy.length / 2), 1024);
    const left = (i: number): number => f.xy[i * 2] ?? 0;
    const right = (i: number): number => f.xy[i * 2 + 1] ?? 0;
    // One channel across, the other up: left across and right up, as that device
    // wires its two inputs, unless the swap is on.
    const px = (i: number): number => cx + (st.swap ? right(i) : left(i)) * r;
    const py = (i: number): number => cy - (st.swap ? left(i) : right(i)) * r;

    if (st.mode === 1) {
      // Dots: the figure as a cloud of phosphor points.
      ctx.fillStyle = ink;
      for (let i = 0; i < pairs; i++) {
        ctx.beginPath();
        ctx.arc(px(i), py(i), 1.4, 0, Math.PI * 2);
        ctx.fill();
      }
      return;
    }

    if (st.mode === 3) {
      // Rainbow: the same path in arcs, each with its own hue.
      const arcs = 32;
      const per = Math.max(2, Math.ceil(pairs / arcs));
      ctx.lineWidth = 1.4;
      ctx.lineJoin = 'round';
      for (let a = 0; a < arcs; a++) {
        const from = a * per;
        if (from >= pairs) break;
        const to = Math.min(pairs, from + per + 1);
        ctx.strokeStyle = `hsl(${Math.round((a / arcs) * 360)} 92% ${Math.round(12 + st.level * 44)}%)`;
        ctx.beginPath();
        for (let i = from; i < to; i++) {
          if (i === from) ctx.moveTo(px(i), py(i));
          else ctx.lineTo(px(i), py(i));
        }
        ctx.stroke();
      }
      return;
    }

    if (st.mode === 4) {
      // Beam: the phosphor is a spot with a soft halo, not a hairline. Three
      // additive passes give the thin core, the hot shoulder and the halo; the
      // wipe above is the persistence that lets a moving figure leave a ghost.
      ctx.globalCompositeOperation = 'lighter';
      ctx.lineJoin = 'round';
      ctx.lineCap = 'round';
      const passes: Array<[number, number]> = [
        [4.2, 0.1],
        [2.0, 0.24],
        [0.85, 0.95],
      ];
      for (const [width, alpha] of passes) {
        ctx.strokeStyle = ink;
        ctx.globalAlpha = alpha;
        ctx.lineWidth = width;
        ctx.beginPath();
        for (let i = 0; i < pairs; i++) {
          if (i === 0) ctx.moveTo(px(i), py(i));
          else ctx.lineTo(px(i), py(i));
        }
        ctx.stroke();
      }
      // The live spot sits on the newest sample, the way a scope's beam does.
      const last = pairs - 1;
      ctx.globalAlpha = 1;
      ctx.fillStyle = ink;
      ctx.beginPath();
      ctx.arc(px(last), py(last), 1.7, 0, Math.PI * 2);
      ctx.fill();
      ctx.globalAlpha = 1;
      ctx.globalCompositeOperation = 'source-over';
      return;
    }

    // Line and Glow share one path; glow adds the bloom the presets use.
    ctx.strokeStyle = ink;
    ctx.lineWidth = st.mode === 2 ? 1.6 : 1.3;
    ctx.lineJoin = 'round';
    if (st.mode === 2) {
      ctx.globalCompositeOperation = 'lighter';
      ctx.shadowColor = ink;
      ctx.shadowBlur = 12;
    }
    ctx.beginPath();
    for (let i = 0; i < pairs; i++) {
      if (i === 0) ctx.moveTo(px(i), py(i));
      else ctx.lineTo(px(i), py(i));
    }
    ctx.stroke();
    if (st.mode === 2) {
      ctx.shadowBlur = 0;
      ctx.globalCompositeOperation = 'source-over';
    }
  }
}
