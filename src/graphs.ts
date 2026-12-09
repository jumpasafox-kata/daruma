// Curved controls for the instrument dock: envelopes you drag by the
// handle, LFOs that scroll at the rate they run, a knob that is a dial rather
// than a 120 px slider, and a few small plots that make a device's movement
// visible before it is heard.
//
// Everything here is drawn on a canvas with the theme's own colours, sizes
// itself to the card it is put in, and stops its animation loop when the card is
// taken out of the page — a rebuilt dock must not leave twelve silent rAF loops
// behind.

import { PLAITS_ENGINES, type VoiceModel } from './song';
import { WAVETABLE_B64 } from './wavetable-data';

/* ------------------------------------------------------------------ theme */

export interface GraphTheme {
  accent: string;
  accent2: string;
  line: string;
  well: string;
  text: string;
  dim: string;
  panel2: string;
}

/** The colours every graph draws with, read from the theme in force now. */
export function graphTheme(): GraphTheme {
  const s = getComputedStyle(document.documentElement);
  const read = (name: string, fallback: string): string => s.getPropertyValue(name).trim() || fallback;
  return {
    accent: read('--accent', '#f16a32'),
    accent2: read('--accent-2', '#42c1ea'),
    line: read('--line', '#2f2f2f'),
    well: read('--input-bg', '#212121'),
    text: read('--text', '#d7d7d7'),
    dim: read('--dim', '#999999'),
    panel2: read('--panel-2', '#383838'),
  };
}

/** A theme colour with an alpha, whatever form the theme handed over. */
export function alpha(color: string, a: number): string {
  const c = color.trim();
  const hex = /^#([0-9a-f]{3}|[0-9a-f]{6})$/i.exec(c);
  if (hex) {
    const body = hex[1]!.length === 3 ? hex[1]!.split('').map((ch) => ch + ch).join('') : hex[1]!;
    const n = parseInt(body, 16);
    return `rgba(${(n >> 16) & 255}, ${(n >> 8) & 255}, ${n & 255}, ${a})`;
  }
  const rgb = /^rgba?\(([^)]+)\)$/i.exec(c);
  if (rgb) {
    const parts = rgb[1]!.split(',').slice(0, 3).map((x) => x.trim());
    return `rgba(${parts.join(', ')}, ${a})`;
  }
  return c;
}

/** A colour turned towards a hue of its own, for the three sweep bands. */
function mix(a: string, b: string, t: number): string {
  const parse = (c: string): [number, number, number] => {
    const hex = /^#([0-9a-f]{3}|[0-9a-f]{6})$/i.exec(c.trim());
    if (hex) {
      const body = hex[1]!.length === 3 ? hex[1]!.split('').map((ch) => ch + ch).join('') : hex[1]!;
      const n = parseInt(body, 16);
      return [(n >> 16) & 255, (n >> 8) & 255, n & 255];
    }
    const rgb = /^rgba?\(([^)]+)\)$/i.exec(c.trim());
    if (rgb) {
      const p = rgb[1]!.split(',').map((x) => parseFloat(x));
      return [p[0] ?? 128, p[1] ?? 128, p[2] ?? 128];
    }
    return [128, 128, 128];
  };
  const [r1, g1, b1] = parse(a);
  const [r2, g2, b2] = parse(b);
  const f = Math.max(0, Math.min(1, t));
  const r = Math.round(r1 + (r2 - r1) * f);
  const g = Math.round(g1 + (g2 - g1) * f);
  const bl = Math.round(b1 + (b2 - b1) * f);
  return `rgb(${r}, ${g}, ${bl})`;
}

/* -------------------------------------------------------------------- axes */

/** A frequency's place across a logarithmic axis: 0 at `min`, 1 at `max`. */
export function logFrac(hz: number, min: number, max: number): number {
  return Math.log(Math.max(min, hz) / min) / Math.log(max / min);
}

/** `180 Hz` / `1.8k` / `18k`, short enough to sit in a graph's margin. */
export function hzShort(hz: number): string {
  if (hz >= 10000) return `${Math.round(hz / 1000)}k`;
  if (hz >= 1000) return `${(hz / 1000).toFixed(1)}k`;
  return `${Math.round(hz)}`;
}

/** Log-spaced frequency ticks; `major` marks the powers of ten. */
export function hzTicks(min: number, max: number): Array<{ hz: number; major: boolean }> {
  const out: Array<{ hz: number; major: boolean }> = [];
  for (let d = Math.floor(Math.log10(min)); d <= Math.ceil(Math.log10(max)); d++) {
    const decade = Math.pow(10, d);
    for (let m = 1; m < 10; m++) {
      const hz = m * decade;
      if (hz < min * 1.002 || hz > max * 0.998) continue;
      out.push({ hz, major: m === 1 });
    }
  }
  return out;
}

export interface ResponseGrid {
  hzMin: number;
  hzMax: number;
  dbMin: number;
  dbMax: number;
  /** Frequency labels along the floor. */
  hzLabels?: boolean;
  /** dB labels down the left; off where the vertical axis means something else. */
  dbLabels?: boolean;
}

/**
 * The graph paper under a filter response: a logarithmic frequency axis, a line
 * per fifth and a label per decade, and horizontal dB rails every 12 dB. The
 * decades are drawn heavier so the log scale reads at a glance.
 */
export function drawResponseGrid(
  g: CanvasRenderingContext2D,
  w: number,
  h: number,
  spec: ResponseGrid,
): void {
  const th = graphTheme();
  const xOf = (hz: number): number => logFrac(hz, spec.hzMin, spec.hzMax) * w;
  const yOf = (db: number): number => h - ((db - spec.dbMin) / (spec.dbMax - spec.dbMin)) * h;
  g.save();
  g.lineWidth = 1;
  for (const t of hzTicks(spec.hzMin, spec.hzMax)) {
    const x = Math.round(xOf(t.hz)) + 0.5;
    g.strokeStyle = alpha(th.line, t.major ? 0.95 : 0.42);
    g.beginPath();
    g.moveTo(x, 0);
    g.lineTo(x, h);
    g.stroke();
  }
  for (let db = Math.ceil(spec.dbMin / 12) * 12; db < spec.dbMax; db += 12) {
    const y = Math.round(yOf(db)) + 0.5;
    if (y < 3 || y > h - 2) continue;
    g.strokeStyle = alpha(th.line, db === 0 ? 0.95 : 0.42);
    g.beginPath();
    g.moveTo(0, y);
    g.lineTo(w, y);
    g.stroke();
  }
  g.font = '8px ui-monospace, monospace';
  if (spec.hzLabels !== false) {
    g.textBaseline = 'bottom';
    g.textAlign = 'left';
    for (const t of hzTicks(spec.hzMin, spec.hzMax)) {
      if (!t.major) continue;
      const x = xOf(t.hz);
      const label = hzShort(t.hz);
      const tw = g.measureText(label).width;
      if (x < 3 || x > w - tw - 5) continue;
      g.fillStyle = alpha(th.dim, 0.9);
      g.fillText(label, x + 2, h - 3);
    }
  }
  if (spec.dbLabels) {
    g.textBaseline = 'middle';
    g.textAlign = 'left';
    for (let db = Math.ceil(spec.dbMin / 12) * 12; db < spec.dbMax; db += 12) {
      if (db !== 0 && db % 24 !== 0) continue;
      const y = Math.round(yOf(db)) + 0.5;
      if (y < 7 || y > h - 7) continue;
      g.fillStyle = alpha(th.dim, 0.85);
      g.fillText(db === 0 ? '0' : `${db}`, 3, y + 1);
    }
  }
  g.restore();
}

/* ------------------------------------------------------------------ canvas */

/** A canvas at device resolution for its CSS size, with a cleared context. */
function surface(canvas: HTMLCanvasElement): { g: CanvasRenderingContext2D; w: number; h: number } | null {
  const w = canvas.clientWidth;
  const h = canvas.clientHeight;
  if (w < 8 || h < 8) return null;
  const dpr = Math.min(2, window.devicePixelRatio || 1);
  const pw = Math.round(w * dpr);
  const ph = Math.round(h * dpr);
  if (canvas.width !== pw || canvas.height !== ph) {
    canvas.width = pw;
    canvas.height = ph;
  }
  const g = canvas.getContext('2d');
  if (!g) return null;
  g.setTransform(dpr, 0, 0, dpr, 0, 0);
  g.clearRect(0, 0, w, h);
  return { g, w, h };
}

/** Run `step` every frame while the canvas is in the page and the tab visible. */
function animate(canvas: HTMLCanvasElement, step: (now: number) => void): () => void {
  let alive = true;
  let raf = 0;
  let last = 0;
  const tick = (now: number): void => {
    if (!alive) return;
    if (!canvas.isConnected) {
      alive = false;
      return;
    }
    if (document.hidden) {
      raf = requestAnimationFrame(tick);
      return;
    }
    // 40 fps is plenty for a lamp behind a knob and leaves the mixer room.
    if (now - last >= 24) {
      last = now;
      step(now);
    }
    raf = requestAnimationFrame(tick);
  };
  raf = requestAnimationFrame(tick);
  return () => {
    alive = false;
    cancelAnimationFrame(raf);
  };
}

/* ------------------------------------------------------------------- chips */

/** The little row of numbers under a curve: `A 5 ms`, `S 40 %`, … */
function chipRow(parent: HTMLElement, names: readonly string[]): HTMLElement[] {
  const row = document.createElement('div');
  row.className = 'curve-chips';
  const out: HTMLElement[] = [];
  for (const name of names) {
    const chip = document.createElement('span');
    chip.className = 'curve-chip';
    const key = document.createElement('i');
    key.textContent = name;
    const val = document.createElement('b');
    chip.append(key, val);
    row.appendChild(chip);
    out.push(val);
  }
  parent.appendChild(row);
  return out;
}

/** A pill row, for picking a shape the way a hardware panel would. */
export function pills(
  parent: HTMLElement,
  labels: readonly string[],
  active: number,
  onPick: (index: number) => void,
): { el: HTMLElement; set: (index: number) => void } {
  const row = document.createElement('div');
  row.className = 'pills';
  const buttons: HTMLButtonElement[] = [];
  labels.forEach((label, i) => {
    const b = document.createElement('button');
    b.type = 'button';
    b.className = 'pill';
    b.textContent = label;
    b.onclick = () => onPick(i);
    if (i === active) b.classList.add('on');
    buttons.push(b);
    row.appendChild(b);
  });
  parent.appendChild(row);
  return {
    el: row,
    set: (index: number): void => {
      buttons.forEach((b, i) => b.classList.toggle('on', i === index));
    },
  };
}

/* ------------------------------------------------------------------- ADSR */

export interface EnvSpec {
  a: number;
  d: number;
  s: number;
  r: number;
}

export interface EnvOptions {
  /** Ceilings in seconds, so a drag cannot ask for a two-minute attack. */
  maxA?: number;
  maxD?: number;
  maxR?: number;
  /** Name of the curve for the tooltip and the note under it. */
  title?: string;
  /** What the graph is about, printed small under the chips. */
  caption?: string;
  /** Called on every drag move, before the curve is redrawn. */
  onInput?: (which: 'a' | 'd' | 's' | 'r', value: number) => void;
  /** Called once when the pointer is lifted. */
  onCommit?: () => void;
  /**
   * The release is the note's own, not this envelope's: the curve holds at the
   * sustain to the right edge and there is no release handle. That is how a
   * filter envelope behaves — the voice's amp envelope is what lets the note go.
   */
  holdEnd?: boolean;
}

export interface EnvWidget {
  el: HTMLElement;
  paint: () => void;
  dispose: () => void;
}

/**
 * The envelope as its own control: the shape is the thing you drag. Handles sit
 * on the attack peak, the sustain corner and the release tail; the readout under
 * it is the same four numbers the sliders used to be, kept small.
 */
export function adsrWidget(parent: HTMLElement, spec: EnvSpec, opts: EnvOptions = {}): EnvWidget {
  const maxA = opts.maxA ?? 2;
  const maxD = opts.maxD ?? 4;
  const maxR = opts.maxR ?? 4;
  const el = document.createElement('div');
  el.className = 'curve';
  const canvas = document.createElement('canvas');
  canvas.className = 'curve-canvas env-canvas';
  canvas.tabIndex = 0;
  canvas.title = opts.title ?? 'drag the handles: attack, decay, sustain, release';
  el.appendChild(canvas);
  const values = chipRow(el, ['A', 'D', 'S', 'R']);
  // No release to read when the note owns it: the chip would name a number that
  // is not there.
  if (opts.holdEnd) el.querySelector('.curve-chips')?.lastElementChild?.remove();
  parent.appendChild(el);

  let layout = { pad: 8, w: 0, h: 0, x0: 0, envW: 0, holdW: 0 };
  let geo: Array<[number, number]> = [];
  let frozen: number | null = null;
  let drag: 'a' | 'd' | 's' | 'r' | null = null;
  let hover: 'a' | 'd' | 's' | 'r' | null = null;

  const clamp = (v: number, lo: number, hi: number): number => Math.max(lo, Math.min(hi, v));

  const timeText = (t: number): string =>
    t <= 0.0015 ? '0 ms' : t < 1 ? `${Math.round(t * 1000)} ms` : `${t.toFixed(2)} s`;

  const fmt = (): void => {
    values[0]!.textContent = timeText(spec.a);
    values[1]!.textContent = timeText(spec.d);
    values[2]!.textContent = `${Math.round(spec.s * 100)} %`;
    if (values[3]) values[3].textContent = timeText(spec.r);
  };

  const points = (w: number, h: number): Array<[number, number]> => {
    const pad = 7;
    const x0 = pad;
    const width = Math.max(20, w - pad * 2);
    const holdW = width * 0.22;
    const envW = width - holdW;
    const span = Math.max(0.004, spec.a + spec.d + spec.r);
    const xOf = (t: number): number => x0 + (t / span) * envW;
    const yOf = (v: number): number => h - pad - clamp(v, 0, 1) * (h - pad * 2);
    layout = { pad, w, h, x0, envW, holdW };
    // The curve is sampled rather than drawn as straight lines: the attack
    // leans in, the decay settles, the release falls away — the shape an ear
    // reads as an envelope, not a polygon.
    const out: Array<[number, number]> = [];
    const steps = 14;
    for (let i = 0; i <= steps; i++) {
      const t = i / steps;
      const e = t * t * (3 - 2 * t);
      out.push([x0 + (envW * (spec.a / span)) * t, yOf(e)]);
    }
    const dStart = xOf(spec.a);
    const dEnd = xOf(spec.a + spec.d);
    for (let i = 1; i <= steps; i++) {
      const t = i / steps;
      const v = spec.s + (1 - spec.s) * Math.exp(-4.2 * t);
      out.push([dStart + (dEnd - dStart) * t, yOf(v)]);
    }
    if (opts.holdEnd) {
      out.push([x0 + width, yOf(spec.s)]);
      return out;
    }
    out.push([dEnd + holdW, yOf(spec.s)]);
    const rStart = dEnd + holdW;
    for (let i = 1; i <= steps; i++) {
      const t = i / steps;
      const v = spec.s * Math.pow(1 - t, 1.7);
      out.push([rStart + (envW * (spec.r / span)) * t, yOf(v)]);
    }
    return out;
  };

  const handles = (w: number, h: number): Array<{ which: 'a' | 'd' | 's' | 'r'; x: number; y: number }> => {
    const pts = points(w, h);
    const pad = 7;
    const yOf = (v: number): number => h - pad - clamp(v, 0, 1) * (h - pad * 2);
    const span = Math.max(0.004, spec.a + spec.d + spec.r);
    const xOf = (t: number): number => pad + (t / span) * layout.envW;
    const attackPeak = pts[15] ?? [0, 0];
    const sustain = [xOf(spec.a + spec.d), yOf(spec.s)] as [number, number];
    const out: Array<{ which: 'a' | 'd' | 's' | 'r'; x: number; y: number }> = [
      { which: 'a', x: attackPeak[0]!, y: attackPeak[1]! },
      { which: 'd', x: sustain[0], y: sustain[1] },
      { which: 's', x: xOf(spec.a + spec.d) + layout.holdW * 0.5, y: yOf(spec.s) },
    ];
    if (!opts.holdEnd) out.push({ which: 'r', x: pts[pts.length - 1]?.[0] ?? 0, y: h - pad });
    return out;
  };

  const paintStatic = (): void => {
    const s = surface(canvas);
    if (!s) return;
    const { g, w, h } = s;
    const th = graphTheme();
    geo = points(w, h);

    // The well behind the curve, with a faint grid so the times can be judged.
    g.fillStyle = alpha(th.well, 0.55);
    g.fillRect(0, 0, w, h);
    g.strokeStyle = alpha(th.line, 0.8);
    g.lineWidth = 1;
    for (let i = 1; i < 4; i++) {
      const y = Math.round((h / 4) * i) + 0.5;
      g.beginPath();
      g.moveTo(0, y);
      g.lineTo(w, y);
      g.stroke();
    }

    // The curve's body: a vertical wash from the accent at the top down to
    // nothing at the floor, so the shape reads as a level, not a wire.
    g.beginPath();
    g.moveTo(geo[0]?.[0] ?? 0, h);
    for (const [x, y] of geo) g.lineTo(x, y);
    g.lineTo(geo[geo.length - 1]?.[0] ?? w, h);
    g.closePath();
    const fill = g.createLinearGradient(0, 0, 0, h);
    fill.addColorStop(0, alpha(th.accent, 0.38));
    fill.addColorStop(0.65, alpha(th.accent, 0.1));
    fill.addColorStop(1, alpha(th.accent, 0.02));
    g.fillStyle = fill;
    g.fill();

    // The line itself, with a glow that follows the theme's accent.
    g.beginPath();
    geo.forEach(([x, y], i) => (i === 0 ? g.moveTo(x, y) : g.lineTo(x, y)));
    g.strokeStyle = th.accent;
    g.lineWidth = 1.8;
    g.lineJoin = 'round';
    g.shadowColor = alpha(th.accent, 0.7);
    g.shadowBlur = 7;
    g.stroke();
    g.shadowBlur = 0;

    // Sustain as a dashed level line, and the hold stretch marked so the flat
    // part reads as a held note rather than a flat spot.
    const sustainY = Math.round(h - 7 - clamp(spec.s, 0, 1) * (h - 14)) + 0.5;
    g.strokeStyle = alpha(th.accent, 0.35);
    g.setLineDash([2, 3]);
    g.beginPath();
    g.moveTo(0, sustainY);
    g.lineTo(w, sustainY);
    g.stroke();
    g.setLineDash([]);

    // Handles: small rings, brighter while hovered or dragged.
    for (const hd of handles(w, h)) {
      const on = drag === hd.which || hover === hd.which;
      g.beginPath();
      g.arc(hd.x, hd.y, on ? 4.6 : 3.4, 0, Math.PI * 2);
      g.fillStyle = on ? th.accent : alpha(th.accent, 0.85);
      g.fill();
      g.strokeStyle = alpha(th.well, 0.9);
      g.lineWidth = 1.2;
      g.stroke();
    }
    fmt();
  };

  const whichAt = (x: number, y: number): 'a' | 'd' | 's' | 'r' | null => {
    let best: 'a' | 'd' | 's' | 'r' | null = null;
    let bestD = 16;
    for (const hd of handles(canvas.clientWidth, canvas.clientHeight)) {
      const d = Math.hypot(hd.x - x, hd.y - y);
      if (d < bestD) {
        bestD = d;
        best = hd.which;
      }
    }
    return best;
  };

  const local = (e: PointerEvent): [number, number] => {
    const r = canvas.getBoundingClientRect();
    return [e.clientX - r.left, e.clientY - r.top];
  };

  const apply = (x: number, y: number): void => {
    if (!drag) return;
    const { h } = layout;
    const span = frozen ?? Math.max(0.004, spec.a + spec.d + spec.r);
    const secondsPerPx = span / Math.max(20, layout.envW);
    if (drag === 'a') {
      const v = clamp((x - layout.x0) * secondsPerPx, 0, maxA);
      spec.a = v;
      opts.onInput?.('a', v);
    } else if (drag === 'd') {
      const aX = layout.x0 + (spec.a / span) * layout.envW;
      const v = clamp((x - aX) * secondsPerPx, 0, maxD);
      spec.d = v;
      opts.onInput?.('d', v);
    } else if (drag === 'r' && !opts.holdEnd) {
      const tail = layout.x0 + layout.envW + layout.holdW;
      const v = clamp((x - tail) * secondsPerPx, 0, maxR);
      spec.r = v;
      opts.onInput?.('r', v);
    } else {
      const pad = 7;
      const v = clamp(1 - (y - pad) / Math.max(1, h - pad * 2), 0, 1);
      spec.s = v;
      opts.onInput?.('s', v);
    }
    paintStatic();
  };

  canvas.addEventListener('pointerdown', (e) => {
    e.preventDefault();
    const [x, y] = local(e);
    const hit =
      whichAt(x, y) ??
      (x < layout.x0 + layout.envW * 0.4 ? 'a' : x > layout.x0 + layout.envW * 0.8 && !opts.holdEnd ? 'r' : 's');
    drag = hit;
    frozen = Math.max(0.004, spec.a + spec.d + spec.r);
    try {
      canvas.setPointerCapture(e.pointerId);
    } catch {
      // The pointer is followed through the events anyway.
    }
    apply(x, y);
  });
  canvas.addEventListener('pointermove', (e) => {
    const [x, y] = local(e);
    if (drag) {
      apply(x, y);
      return;
    }
    const hit = whichAt(x, y);
    if (hit !== hover) {
      hover = hit;
      canvas.style.cursor = hit ? 'grab' : 'default';
      paintStatic();
    }
  });
  const release = (): void => {
    if (!drag) return;
    drag = null;
    frozen = null;
    opts.onCommit?.();
    paintStatic();
  };
  canvas.addEventListener('pointerup', release);
  canvas.addEventListener('pointercancel', release);

  const resize = new ResizeObserver(() => paintStatic());
  resize.observe(canvas);
  requestAnimationFrame(() => requestAnimationFrame(paintStatic));

  return { el, paint: paintStatic, dispose: () => resize.disconnect() };
}

/* --------------------------------------------------------------- gate env */

/**
 * The kijambiya band's amp envelope: an attack, a decay that holds at full when it
 * is zero (Alligator's infinite decay) and a release. No sustain level, because
 * this envelope has none — what it has is a hold.
 */
export function gateEnvWidget(
  parent: HTMLElement,
  spec: { a: number; d: number; r: number },
  onChange: (which: 'a' | 'd' | 'r', value: number) => void,
  onCommit: () => void,
): EnvWidget {
  const el = document.createElement('div');
  el.className = 'curve';
  const canvas = document.createElement('canvas');
  canvas.className = 'curve-canvas gate-env-canvas';
  canvas.title = 'drag: attack, decay (or hold), release — this band’s own amp envelope';
  el.appendChild(canvas);
  const values = chipRow(el, ['A', 'D', 'R']);
  parent.appendChild(el);

  let drag: 'a' | 'd' | 'r' | null = null;
  let frozen = 1;
  const layout = { pad: 7, x0: 7, envW: 20, holdW: 10, h: 40 };

  const holdLevel = (): number => (spec.d <= 0.0015 ? 1 : 0.45);

  const remeasure = (w: number, h: number): void => {
    layout.pad = 7;
    layout.x0 = layout.pad;
    const width = Math.max(20, w - layout.pad * 2);
    layout.holdW = width * 0.3;
    layout.envW = width - layout.holdW;
    layout.h = h;
  };

  const fmt = (): void => {
    values[0]!.textContent = spec.a <= 0.0015 ? '0 ms' : `${Math.round(spec.a * 1000)} ms`;
    values[1]!.textContent = spec.d <= 0.0015 ? 'hold' : `${Math.round(spec.d * 1000)} ms`;
    values[2]!.textContent = spec.r <= 0.0015 ? '0 ms' : `${Math.round(spec.r * 1000)} ms`;
  };

  const spanNow = (): number => Math.max(0.004, spec.a + spec.d + spec.r);

  const handles = (): Array<{ which: 'a' | 'd' | 'r'; x: number; y: number }> => {
    const { pad, envW, h } = layout;
    const span = spanNow();
    const xOf = (t: number): number => layout.x0 + (t / span) * envW;
    const yOf = (v: number): number => h - pad - v * (h - pad * 2);
    return [
      { which: 'a', x: xOf(spec.a), y: yOf(1) },
      { which: 'd', x: xOf(spec.a + spec.d), y: yOf(holdLevel()) },
      { which: 'r', x: layout.x0 + envW + layout.holdW + (envW * spec.r) / span, y: yOf(0) },
    ];
  };

  const paint = (): void => {
    const s = surface(canvas);
    if (!s) return;
    const { g, w, h } = s;
    remeasure(w, h);
    const th = graphTheme();
    const { pad, x0, envW, holdW } = layout;
    const span = spanNow();
    const xOf = (t: number): number => x0 + (t / span) * envW;
    const yOf = (v: number): number => h - pad - v * (h - pad * 2);

    g.fillStyle = alpha(th.well, 0.55);
    g.fillRect(0, 0, w, h);

    const pts: Array<[number, number]> = [];
    const steps = 12;
    for (let i = 0; i <= steps; i++) {
      const t = i / steps;
      pts.push([x0 + envW * (spec.a / span) * t, yOf(t * t * (3 - 2 * t))]);
    }
    const dStart = xOf(spec.a);
    const dEnd = xOf(spec.a + spec.d);
    for (let i = 1; i <= steps; i++) {
      const t = i / steps;
      const level = spec.d <= 0.0015 ? 1 : 1 - (1 - holdLevel()) * (1 - Math.exp(-4 * t));
      pts.push([dStart + (dEnd - dStart) * t, yOf(level)]);
    }
    pts.push([dEnd + holdW, yOf(holdLevel())]);
    const rStart = dEnd + holdW;
    for (let i = 1; i <= steps; i++) {
      const t = i / steps;
      pts.push([rStart + envW * (spec.r / span) * t, yOf(holdLevel() * Math.pow(1 - t, 1.7))]);
    }

    g.beginPath();
    g.moveTo(pts[0]?.[0] ?? 0, h);
    for (const [x, y] of pts) g.lineTo(x, y);
    g.lineTo(pts[pts.length - 1]?.[0] ?? w, h);
    g.closePath();
    const fill = g.createLinearGradient(0, 0, 0, h);
    fill.addColorStop(0, alpha(th.accent2, 0.32));
    fill.addColorStop(1, alpha(th.accent2, 0.02));
    g.fillStyle = fill;
    g.fill();

    g.beginPath();
    pts.forEach(([x, y], i) => (i === 0 ? g.moveTo(x, y) : g.lineTo(x, y)));
    g.strokeStyle = th.accent2;
    g.lineWidth = 1.6;
    g.shadowColor = alpha(th.accent2, 0.6);
    g.shadowBlur = 6;
    g.stroke();
    g.shadowBlur = 0;

    if (spec.d <= 0.0015) {
      g.fillStyle = alpha(th.accent2, 0.75);
      g.font = '9px ui-monospace, monospace';
      g.fillText('HOLD', x0 + envW + 4, pad + 8);
    }

    for (const hd of handles()) {
      g.beginPath();
      g.arc(hd.x, hd.y, drag === hd.which ? 4.2 : 3, 0, Math.PI * 2);
      g.fillStyle = drag === hd.which ? th.accent2 : alpha(th.accent2, 0.8);
      g.fill();
    }
    fmt();
  };

  const local = (e: PointerEvent): [number, number] => {
    const r = canvas.getBoundingClientRect();
    return [e.clientX - r.left, e.clientY - r.top];
  };

  const apply = (x: number): void => {
    if (!drag) return;
    const secondsPerPx = frozen / Math.max(20, layout.envW);
    if (drag === 'a') {
      spec.a = Math.max(0, Math.min(0.5, (x - layout.x0) * secondsPerPx));
      onChange('a', spec.a);
    } else if (drag === 'd') {
      const aX = layout.x0 + (spec.a / frozen) * layout.envW;
      spec.d = Math.max(0, Math.min(2, (x - aX) * secondsPerPx));
      onChange('d', spec.d);
    } else {
      const tail = layout.x0 + layout.envW + layout.holdW;
      spec.r = Math.max(0, Math.min(2, (x - tail) * secondsPerPx));
      onChange('r', spec.r);
    }
    paint();
  };

  canvas.addEventListener('pointerdown', (e) => {
    e.preventDefault();
    const [x, y] = local(e);
    let best: 'a' | 'd' | 'r' = 'a';
    let bestD = Infinity;
    for (const hd of handles()) {
      const d = Math.hypot(hd.x - x, hd.y - y);
      if (d < bestD) {
        bestD = d;
        best = hd.which;
      }
    }
    drag = best;
    frozen = spanNow();
    try {
      canvas.setPointerCapture(e.pointerId);
    } catch {
      // Followed through the events anyway.
    }
    apply(x);
  });
  canvas.addEventListener('pointermove', (e) => {
    if (drag) apply(local(e)[0]);
  });
  const release = (): void => {
    if (!drag) return;
    drag = null;
    onCommit();
    paint();
  };
  canvas.addEventListener('pointerup', release);
  canvas.addEventListener('pointercancel', release);
  const resize = new ResizeObserver(() => paint());
  resize.observe(canvas);
  requestAnimationFrame(() => requestAnimationFrame(paint));

  return { el, paint, dispose: () => resize.disconnect() };
}

/* -------------------------------------------------------------------- LFO */

export type WaveShape =
  | 'sine'
  | 'triangle'
  | 'sawup'
  | 'sawdown'
  | 'square'
  | 'random'
  | 'randomsteps'
  | 'stairs'
  | 'pulse';

/** The nine sweep shapes both engines know, in the order `LFO_WAVES` lists them. */
export const WAVE_SHAPES: WaveShape[] = [
  'sine',
  'triangle',
  'sawup',
  'sawdown',
  'square',
  'random',
  'randomsteps',
  'stairs',
  'pulse',
];

/** One shape at phase `p` (0..1), −1..1. */
export function waveAt(shape: number, p: number): number {
  const ph = p - Math.floor(p);
  switch (WAVE_SHAPES[Math.max(0, Math.min(8, Math.round(shape)))] ?? 'sine') {
    case 'triangle':
      return 1 - 4 * Math.abs(ph - 0.5);
    case 'sawup':
      return ph * 2 - 1;
    case 'sawdown':
      return 1 - ph * 2;
    case 'square':
      return ph < 0.5 ? 1 : -1;
    case 'random': {
      // A stable step per cycle: the same figure every time this shape is drawn.
      const n = Math.floor(p);
      const h = Math.sin(n * 127.1 + 311.7) * 43758.5453;
      return (h - Math.floor(h)) * 2 - 1;
    }
    case 'randomsteps': {
      const n = Math.floor(ph * 16);
      const h = Math.sin(n * 37.719 + 19.19) * 17351.31;
      return (h - Math.floor(h)) * 2 - 1;
    }
    case 'stairs': {
      return (Math.floor(ph * 8) / 7) * 2 - 1;
    }
    case 'pulse':
      return ph < 0.12 ? 1 : -1;
    default:
      return Math.sin(ph * Math.PI * 2);
  }
}

export interface LfoSpec {
  shape: number;
  /** Bipolar depth, −1..1; 0 is a flat line. */
  depth: number;
  /** The rate the animation scrolls at, in Hz, or how to read it now. */
  hz: number | (() => number);
  /** Shape names as the device's list has them. */
  labels: readonly string[];
  onShape?: (index: number) => void;
  onDepth?: (depth: number) => void;
  onCommit?: () => void;
  caption?: string;
}

/**
 * The LFO as a scope: the shape scrolls at the rate it runs, so a slow sweep
 * looks slow. Dragging up and down sets the depth; the pill row sets the shape.
 */
export function lfoWidget(parent: HTMLElement, spec: LfoSpec): { el: HTMLElement; set: (spec: Partial<LfoSpec>) => void; dispose: () => void } {
  const el = document.createElement('div');
  el.className = 'curve';
  const canvas = document.createElement('canvas');
  canvas.className = 'curve-canvas lfo-canvas';
  canvas.title = 'drag up and down for depth · the trace scrolls at the sweep’s own rate';
  el.appendChild(canvas);
  const values = chipRow(el, ['DEPTH', 'RATE']);
  const pill = pills(el, spec.labels, spec.shape, (i) => {
    spec.shape = i;
    pill.set(i);
    spec.onShape?.(i);
    paint();
  });
  parent.appendChild(el);

  let phase = 0;
  let last = 0;
  let drag: { y: number; depth: number } | null = null;

  const paint = (): void => {
    const s = surface(canvas);
    if (!s) return;
    const { g, w, h } = s;
    const th = graphTheme();
    const mid = h / 2;
    const amp = (h / 2 - 5) * Math.max(-1, Math.min(1, spec.depth));
    g.fillStyle = alpha(th.well, 0.55);
    g.fillRect(0, 0, w, h);
    g.strokeStyle = alpha(th.line, 0.9);
    g.lineWidth = 1;
    g.beginPath();
    g.moveTo(0, Math.round(mid) + 0.5);
    g.lineTo(w, Math.round(mid) + 0.5);
    g.stroke();
    // The depth band: a pair of faint rails the trace moves between.
    if (Math.abs(spec.depth) > 0.01) {
      g.strokeStyle = alpha(th.accent, 0.18);
      g.setLineDash([3, 4]);
      for (const rail of [mid - amp, mid + amp]) {
        g.beginPath();
        g.moveTo(0, rail);
        g.lineTo(w, rail);
        g.stroke();
      }
      g.setLineDash([]);
    }
    const cycles = Math.max(1.5, Math.min(6, 3));
    if (Math.abs(spec.depth) < 0.02) {
      // Off is still a shape: draw where it would move, dashed, so the card is
      // not a black box before the depth is dragged.
      g.beginPath();
      for (let x = 0; x <= w; x += 2) {
        const p = (x / w) * cycles + phase;
        const y = mid - waveAt(spec.shape, p) * (h / 2 - 6) * 0.5;
        if (x === 0) g.moveTo(x, y);
        else g.lineTo(x, y);
      }
      g.setLineDash([4, 4]);
      g.strokeStyle = alpha(th.dim, 0.55);
      g.lineWidth = 1.3;
      g.stroke();
      g.setLineDash([]);
    }
    g.beginPath();
    for (let x = 0; x <= w; x += 2) {
      const p = (x / w) * cycles + phase;
      const y = mid - waveAt(spec.shape, p) * amp;
      if (x === 0) g.moveTo(x, y);
      else g.lineTo(x, y);
    }
    const stroke = g.createLinearGradient(0, 0, w, 0);
    stroke.addColorStop(0, alpha(th.accent, 0.55));
    stroke.addColorStop(0.5, th.accent);
    stroke.addColorStop(1, alpha(th.accent, 0.55));
    g.strokeStyle = stroke;
    g.lineWidth = 1.8;
    g.shadowColor = alpha(th.accent, 0.7);
    g.shadowBlur = 7;
    g.stroke();
    g.shadowBlur = 0;
    // A fill under the trace, so a square reads as a gate and a sine as a wave.
    g.lineTo(w, mid);
    g.lineTo(0, mid);
    g.closePath();
    g.fillStyle = alpha(th.accent, 0.1);
    g.fill();
    const hz = typeof spec.hz === 'function' ? spec.hz() : spec.hz;
    values[0]!.textContent = spec.depth === 0 ? 'off' : `${spec.depth > 0 ? '+' : ''}${(spec.depth * 2).toFixed(1)} oct`;
    values[1]!.textContent = hz < 1 ? `${hz.toFixed(2)} Hz` : `${hz.toFixed(1)} Hz`;
  };

  const step = (now: number): void => {
    const dt = last ? Math.min(0.1, (now - last) / 1000) : 0;
    last = now;
    const hz = typeof spec.hz === 'function' ? spec.hz() : spec.hz;
    phase -= dt * Math.max(0.02, Math.min(40, hz));
    paint();
  };

  const localY = (e: PointerEvent): number => {
    const r = canvas.getBoundingClientRect();
    return e.clientY - r.top;
  };
  canvas.addEventListener('pointerdown', (e) => {
    e.preventDefault();
    drag = { y: localY(e), depth: spec.depth };
    try {
      canvas.setPointerCapture(e.pointerId);
    } catch {
      // Followed through the events anyway.
    }
  });
  canvas.addEventListener('pointermove', (e) => {
    if (!drag) return;
    const h = Math.max(20, canvas.clientHeight);
    const dy = (drag.y - localY(e)) / (h / 2);
    spec.depth = Math.max(-1, Math.min(1, drag.depth + dy));
    spec.onDepth?.(spec.depth);
    paint();
  });
  const release = (): void => {
    if (!drag) return;
    drag = null;
    spec.onCommit?.();
  };
  canvas.addEventListener('pointerup', release);
  canvas.addEventListener('pointercancel', release);
  new ResizeObserver(() => paint()).observe(canvas);
  requestAnimationFrame(() => requestAnimationFrame(paint));
  const stop = animate(canvas, step);

  return {
    el,
    set: (next: Partial<LfoSpec>): void => {
      Object.assign(spec, next);
      pill.set(spec.shape);
      paint();
    },
    dispose: stop,
  };
}

/* ------------------------------------------------------------------- sweep */

export interface SweepBand {
  depth: number;
  hue: number;
}

/**
 * The kijambiya's sweep: one wave per band, offset by the spread, all scrolling at
 * the device's rate. Dragging sideways changes the spread — the one thing about
 * this picture a number could not say.
 */
export function sweepWidget(
  parent: HTMLElement,
  spec: { shape: number; hz: number | (() => number); spread: number; bands: SweepBand[] },
  onSpread: (spread: number) => void,
  onCommit: () => void,
): { el: HTMLElement; dispose: () => void } {
  const el = document.createElement('div');
  el.className = 'curve';
  const canvas = document.createElement('canvas');
  canvas.className = 'curve-canvas sweep-canvas';
  canvas.title = 'the three bands on one sweep · drag sideways for their spread';
  el.appendChild(canvas);
  const values = chipRow(el, ['SPREAD', 'RATE']);
  parent.appendChild(el);

  let phase = 0;
  let last = 0;
  let dragX: number | null = null;

  const paint = (): void => {
    const s = surface(canvas);
    if (!s) return;
    const { g, w, h } = s;
    const th = graphTheme();
    const mid = h / 2;
    g.fillStyle = alpha(th.well, 0.55);
    g.fillRect(0, 0, w, h);
    g.strokeStyle = alpha(th.line, 0.85);
    g.beginPath();
    g.moveTo(0, Math.round(mid) + 0.5);
    g.lineTo(w, Math.round(mid) + 0.5);
    g.stroke();
    const cycles = 2.2;
    spec.bands.forEach((band, i) => {
      const amp = (h / 2 - 6) * Math.max(-1, Math.min(1, band.depth));
      const offset = (i * spec.spread) / 3;
      const colour = mix(th.accent, th.accent2, band.hue);
      g.beginPath();
      for (let x = 0; x <= w; x += 2) {
        const p = (x / w) * cycles + phase + offset;
        const y = mid - waveAt(spec.shape, p) * amp;
        if (x === 0) g.moveTo(x, y);
        else g.lineTo(x, y);
      }
      g.strokeStyle = colour;
      g.globalAlpha = 0.45 + 0.25 * (2 - i);
      g.lineWidth = 1.6;
      g.shadowColor = alpha(colour, 0.6);
      g.shadowBlur = 5;
      g.stroke();
      g.shadowBlur = 0;
      g.globalAlpha = 1;
      // The band's lamp where its sweep is right now.
      const headPhase = phase + offset;
      const x = (((headPhase % 1) + 1) % 1) * w;
      const y = mid - waveAt(spec.shape, headPhase) * amp;
      g.beginPath();
      g.arc(x, y, 2.4, 0, Math.PI * 2);
      g.fillStyle = colour;
      g.fill();
    });
    const hz = typeof spec.hz === 'function' ? spec.hz() : spec.hz;
    values[0]!.textContent = spec.spread === 0 ? 'together' : `${Math.round(spec.spread * 120)}°`;
    values[1]!.textContent = hz < 1 ? `${hz.toFixed(2)} Hz` : `${hz.toFixed(1)} Hz`;
  };

  const step = (now: number): void => {
    const dt = last ? Math.min(0.1, (now - last) / 1000) : 0;
    last = now;
    const hz = typeof spec.hz === 'function' ? spec.hz() : spec.hz;
    phase -= dt * Math.max(0.02, Math.min(40, hz));
    paint();
  };

  canvas.addEventListener('pointerdown', (e) => {
    e.preventDefault();
    const r = canvas.getBoundingClientRect();
    dragX = e.clientX - r.left;
    try {
      canvas.setPointerCapture(e.pointerId);
    } catch {
      // Followed through the events anyway.
    }
  });
  canvas.addEventListener('pointermove', (e) => {
    if (dragX === null) return;
    const r = canvas.getBoundingClientRect();
    const f = Math.max(0, Math.min(1, (e.clientX - r.left) / Math.max(1, r.width)));
    spec.spread = f;
    onSpread(f);
    paint();
  });
  const release = (): void => {
    if (dragX === null) return;
    dragX = null;
    onCommit();
  };
  canvas.addEventListener('pointerup', release);
  canvas.addEventListener('pointercancel', release);
  new ResizeObserver(() => paint()).observe(canvas);
  requestAnimationFrame(() => requestAnimationFrame(paint));
  const stop = animate(canvas, step);
  return { el, dispose: stop };
}

/* -------------------------------------------------------------------- duck */

/**
 * A sidechain's response as a curve: the key's level across, the gain it takes
 * away up. Threshold and depth are dragged on it; the lamp walks the curve at the
 * pace a kick would arrive.
 */
export function duckWidget(
  parent: HTMLElement,
  spec: { thresh: number; depth: number; attack: number; release: number },
  onChange: (what: 'thresh' | 'depth', value: number) => void,
  onCommit: () => void,
): { el: HTMLElement; dispose: () => void } {
  const el = document.createElement('div');
  el.className = 'curve';
  const canvas = document.createElement('canvas');
  canvas.className = 'curve-canvas duck-canvas';
  canvas.title = 'the duck: key level across, gain taken away up · drag for threshold and depth';
  el.appendChild(canvas);
  const values = chipRow(el, ['THRESH', 'DEPTH']);
  parent.appendChild(el);

  let drag: 'thresh' | 'depth' | null = null;
  const paint = (): void => {
    const s = surface(canvas);
    if (!s) return;
    const { g, w, h } = s;
    const th = graphTheme();
    const pad = 7;
    g.fillStyle = alpha(th.well, 0.55);
    g.fillRect(0, 0, w, h);
    // The key level runs along the bottom, the duck it causes up the side.
    // The level axis is logarithmic in dB — a compressor's numbers are, and a
    // linear amplitude axis would put -30 dB a fifth of a pixel from the floor.
    const dbOf = (v: number): number => 20 * Math.log10(Math.max(0.001, v));
    const xOf = (v: number): number => pad + ((Math.max(-60, Math.min(0, dbOf(v))) + 60) / 60) * (w - pad * 2);
    const yOf = (v: number): number => h - pad - v * (h - pad * 2);
    g.strokeStyle = alpha(th.line, 0.9);
    g.beginPath();
    g.moveTo(pad, h - pad + 0.5);
    g.lineTo(w - pad, h - pad + 0.5);
    g.stroke();
    g.font = '8px ui-monospace, monospace';
    g.textBaseline = 'top';
    g.textAlign = 'left';
    for (let db = -60; db <= 0; db += 12) {
      const x = Math.round(xOf(Math.pow(10, db / 20))) + 0.5;
      g.strokeStyle = alpha(th.line, 0.55);
      g.beginPath();
      g.moveTo(x, pad);
      g.lineTo(x, h - pad);
      g.stroke();
      if (db % 24 === 0) {
        g.fillStyle = alpha(th.dim, 0.85);
        g.fillText(db === 0 ? '0 dB' : `${db}`, x + (db === 0 ? -14 : 2), 2);
      }
    }
    const t = Math.max(0.001, Math.min(1, spec.thresh));
    const dpt = Math.max(0, Math.min(1, spec.depth));
    // Threshold: where the duck starts.
    g.strokeStyle = alpha(th.accent2, 0.5);
    g.setLineDash([2, 3]);
    g.beginPath();
    g.moveTo(xOf(t), 0);
    g.lineTo(xOf(t), h - pad);
    g.stroke();
    g.setLineDash([]);
    // The curve: nothing below the threshold, rising to the full depth above it.
    g.beginPath();
    g.moveTo(xOf(0), yOf(0));
    g.lineTo(xOf(t), yOf(0));
    for (let i = 1; i <= 24; i++) {
      const v = t + ((1 - t) * i) / 24;
      const k = Math.min(1, (v - t) / Math.max(0.001, 1 - t));
      g.lineTo(xOf(v), yOf(dpt * Math.pow(k, 0.8)));
    }
    g.strokeStyle = th.accent;
    g.lineWidth = 1.8;
    g.shadowColor = alpha(th.accent, 0.6);
    g.shadowBlur = 6;
    g.stroke();
    g.shadowBlur = 0;
    g.lineTo(xOf(1), yOf(0));
    g.closePath();
    g.fillStyle = alpha(th.accent, 0.1);
    g.fill();
    // Handles: threshold on the floor, depth at the top right.
    for (const [x, y, on] of [
      [xOf(t), h - pad, drag === 'thresh'] as const,
      [w - pad, yOf(dpt), drag === 'depth'] as const,
    ]) {
      g.beginPath();
      g.arc(x, y, on ? 4.4 : 3.2, 0, Math.PI * 2);
      g.fillStyle = on ? th.accent2 : alpha(th.accent2, 0.85);
      g.fill();
    }
    const db = 20 * Math.log10(Math.max(0.0005, spec.thresh));
    values[0]!.textContent = `${db.toFixed(0)} dB`;
    values[1]!.textContent = dpt === 0 ? 'off' : `${Math.round(dpt * 100)} %`;
  };

  const local = (e: PointerEvent): [number, number] => {
    const r = canvas.getBoundingClientRect();
    return [e.clientX - r.left, e.clientY - r.top];
  };
  const apply = (x: number, y: number): void => {
    const w = Math.max(20, canvas.clientWidth) - 14;
    const h = Math.max(20, canvas.clientHeight) - 14;
    if (drag === 'thresh') {
      const f = Math.max(0, Math.min(1, (x - 7) / w));
      const db = -60 + f * 60;
      const t = Math.max(0.001, Math.min(1, Math.pow(10, db / 20)));
      spec.thresh = t;
      onChange('thresh', t);
    } else if (drag === 'depth') {
      const d = Math.max(0, Math.min(1, 1 - (y - 7) / h));
      spec.depth = d;
      onChange('depth', d);
    }
    paint();
  };
  canvas.addEventListener('pointerdown', (e) => {
    e.preventDefault();
    const [x, y] = local(e);
    const w = Math.max(20, canvas.clientWidth) - 14;
    const db = Math.max(-60, Math.min(0, 20 * Math.log10(Math.max(0.001, spec.thresh))));
    const t = (db + 60) / 60;
    drag = Math.abs(x - (7 + t * w)) < Math.abs(y - (canvas.clientHeight - 7 - spec.depth * (canvas.clientHeight - 14))) ? 'thresh' : 'depth';
    try {
      canvas.setPointerCapture(e.pointerId);
    } catch {
      // Followed through the events anyway.
    }
    apply(x, y);
  });
  canvas.addEventListener('pointermove', (e) => {
    if (!drag) return;
    const [x, y] = local(e);
    apply(x, y);
  });
  const release = (): void => {
    if (!drag) return;
    drag = null;
    onCommit();
    paint();
  };
  canvas.addEventListener('pointerup', release);
  canvas.addEventListener('pointercancel', release);
  const resize = new ResizeObserver(() => paint());
  resize.observe(canvas);
  requestAnimationFrame(() => requestAnimationFrame(paint));

  return { el, dispose: () => resize.disconnect() };
}

/* ------------------------------------------------------------------- knobs */

export interface KnobSpec {
  label: string;
  value: number;
  min: number;
  max: number;
  step?: number;
  fmt: (v: number) => string;
  onInput: (v: number) => void;
}

/**
 * A dial: an arc that fills as it turns and a pointer that is dragged up and
 * down. Three of them sit on one line where three sliders used to, which is how
 * a synth's macros read as a group rather than a list.
 */
export function knobRow(parent: HTMLElement, knobs: KnobSpec[]): HTMLElement {
  const row = document.createElement('div');
  row.className = 'knobs';
  for (const spec of knobs) {
    const box = document.createElement('div');
    box.className = 'knob';
    const canvas = document.createElement('canvas');
    canvas.className = 'knob-canvas';
    canvas.title = `${spec.label}: drag up and down`;
    const name = document.createElement('span');
    name.className = 'knob-label';
    name.textContent = spec.label;
    const read = document.createElement('span');
    read.className = 'knob-value';
    box.append(canvas, name, read);
    row.appendChild(box);

    const paint = (): void => {
      const s = surface(canvas);
      if (!s) return;
      const { g, w, h } = s;
      const th = graphTheme();
      const cx = w / 2;
      const cy = h / 2;
      const r = Math.min(w, h) / 2 - 3;
      const t = Math.max(0, Math.min(1, (spec.value - spec.min) / Math.max(1e-9, spec.max - spec.min)));
      const from = Math.PI * 0.75;
      const to = Math.PI * 2.25;
      g.beginPath();
      g.arc(cx, cy, r, from, to);
      g.strokeStyle = alpha(th.line, 1);
      g.lineWidth = 4;
      g.lineCap = 'round';
      g.stroke();
      const ang = from + (to - from) * t;
      const arc = g.createLinearGradient(0, 0, w, h);
      arc.addColorStop(0, th.accent2);
      arc.addColorStop(1, th.accent);
      g.beginPath();
      g.arc(cx, cy, r, from, ang);
      g.strokeStyle = arc;
      g.shadowColor = alpha(th.accent, 0.7);
      g.shadowBlur = 6;
      g.stroke();
      g.shadowBlur = 0;
      // The pointer: a bright spoke from the hub to the rim.
      g.beginPath();
      g.moveTo(cx + Math.cos(ang) * r * 0.35, cy + Math.sin(ang) * r * 0.35);
      g.lineTo(cx + Math.cos(ang) * (r - 1.5), cy + Math.sin(ang) * (r - 1.5));
      g.strokeStyle = th.text;
      g.lineWidth = 1.8;
      g.lineCap = 'round';
      g.stroke();
      read.textContent = spec.fmt(spec.value);
    };

    let drag: { y: number; value: number } | null = null;
    canvas.addEventListener('pointerdown', (e) => {
      e.preventDefault();
      drag = { y: e.clientY, value: spec.value };
      try {
        canvas.setPointerCapture(e.pointerId);
      } catch {
        // Followed through the events anyway.
      }
    });
    canvas.addEventListener('pointermove', (e) => {
      if (!drag) return;
      const span = spec.max - spec.min;
      const stepv = spec.step ?? span / 200;
      const v = Math.max(spec.min, Math.min(spec.max, drag.value + ((drag.y - e.clientY) / 120) * span));
      spec.value = Math.round(v / stepv) * stepv;
      spec.onInput(spec.value);
      paint();
    });
    const release = (): void => {
      drag = null;
    };
    canvas.addEventListener('pointerup', release);
    canvas.addEventListener('pointercancel', release);
    new ResizeObserver(() => paint()).observe(canvas);
    requestAnimationFrame(() => requestAnimationFrame(paint));
  }
  parent.appendChild(row);
  return row;
}

/* ---------------------------------------------------------------- voice face */

export interface VoiceFigure {
  paint: () => void;
  dispose: () => void;
}

/**
 * The engine's face in the Voice card. Each of Plaits' twenty-four engines gets
 * a figure rather than the same scope with a new label: the wavetable is a
 * perspective stack you can drag, the drums show their bodies, the additive
 * engine shows its partials, and the rest draw the thing their macros change.
 *
 * The figure is still until a macro changes; a display in a rack should not
 * pulse for its own entertainment. The screen is read-only except for the
 * wavetable: its drag maps across to MORPH and up to TIMBRE, the two axes of
 * the table itself.
 */
export function voiceWidget(
  parent: HTMLElement,
  getModel: () => VoiceModel,
  opts: {
    name: string;
    onScan?: (values: { morph: number; timbre: number }) => void;
  },
): VoiceFigure {
  const el = document.createElement('div');
  el.className = 'voice-screen';
  const canvas = document.createElement('canvas');
  canvas.setAttribute('role', 'img');
  canvas.setAttribute('aria-label', `${opts.name} engine figure`);
  el.appendChild(canvas);

  const tag = document.createElement('span');
  tag.className = 'voice-screen-tag';
  const read = document.createElement('span');
  read.className = 'voice-screen-read';
  const foot = document.createElement('span');
  foot.className = 'voice-screen-foot';
  const footLeft = document.createElement('b');
  const footRight = document.createElement('i');
  foot.append(footLeft, footRight);
  el.append(tag, read, foot);
  parent.appendChild(el);

  const pct = (v: number): string => `${Math.round(clampUnit(v) * 100)}%`;
  const setText = (node: HTMLElement, text: string): void => {
    if (node.textContent !== text) node.textContent = text;
  };
  read.setAttribute('aria-live', 'polite');

  // The figure paints on creation, on resize and when a macro changes. The
  // observer stops the work while the card is out of the dock.
  let shown = true;
  let lastLabel = '';

  const paint = (): void => {
    if (!shown) return;
    const s = surface(canvas);
    if (!s) return;
    const { g, w, h } = s;
    const th = graphTheme();
    const m = getModel();
    const engine = Math.max(0, Math.min(ENGINE_TAGS.length - 1, Math.round(m.engine)));
    const h1 = clampUnit(m.harmonics);
    const t2 = clampUnit(m.timbre);
    const t3 = clampUnit(m.morph);
    const box = plotBox(w, h);

    g.fillStyle = th.well;
    g.fillRect(0, 0, w, h);
    const vignette = g.createRadialGradient(w * 0.5, h * 0.44, 3, w * 0.5, h * 0.44, Math.max(w, h) * 0.72);
    vignette.addColorStop(0, alpha(th.panel2, 0.28));
    vignette.addColorStop(1, alpha('#000000', 0));
    g.fillStyle = vignette;
    g.fillRect(0, 0, w, h);

    if (engine !== 13) {
      g.strokeStyle = alpha(th.line, 0.6);
      g.lineWidth = 1;
      g.beginPath();
      g.moveTo(box.x, box.y + box.h / 2);
      g.lineTo(box.x + box.w, box.y + box.h / 2);
      g.stroke();
    }

    switch (engine) {
      case 0: {
        // Virtual analog VCF: the response behind the saw it is filtering.
        const cutoff = 0.06 + h1 * 0.86;
        const res = t2;
        trace(
          g,
          box,
          (p) => {
            const f = 0.01 + p * 0.99;
            const body = 1 / (1 + Math.pow(f / Math.max(0.02, cutoff), 4));
            const peak = Math.exp(-Math.pow((f - cutoff) / (0.025 + 0.07 * (1 - res)), 2));
            return Math.max(-1, Math.min(1, (body + peak * res * 1.8) * 2 - 1));
          },
          alpha(th.accent2, 0.55),
          1.2,
        );
        trace(g, box, (p) => (2 * (p - Math.floor(p + 0.5))) * (0.6 + 0.4 * t3), th.accent, 2.2, true);
        break;
      }
      case 1: {
        // Phase distortion: the phase bends, the pitch does not.
        const warp = 0.08 + t2 * 0.82;
        trace(g, box, (p) => Math.sin(p * Math.PI * 2), alpha(th.dim, 0.35), 1);
        trace(
          g,
          box,
          (p) => {
            const q = p + Math.sin(p * Math.PI * 2) * warp * 0.18;
            return Math.sin(q * Math.PI * 2);
          },
          th.accent,
          2.2,
          true,
        );
        break;
      }
      case 2:
      case 3:
      case 4: {
        // Six-op FM: a bank of operators under the wave they make.
        const bank = engine - 2;
        const ratios = [
          [1, 2, 3, 4, 5, 6],
          [1, 1.5, 2, 3, 4, 6],
          [1, 2, 2.5, 3, 4.5, 6],
        ][bank]!;
        const waveBox = { x: box.x, y: box.y, w: box.w, h: box.h * 0.62 };
        const opBox = { x: box.x, y: box.y + box.h * 0.72, w: box.w, h: box.h * 0.24 };
        trace(
          g,
          waveBox,
          (p) => Math.sin(p * Math.PI * 2 + h1 * 2.4 * Math.sin(p * Math.PI * 2 * ratios[1]!)) * 0.9,
          th.accent,
          1.8,
          true,
        );
        const levels = ratios.map((_, i) => 0.16 + 0.74 * Math.abs(Math.sin(i * 1.4 + t2 * 2.8)));
        bars(g, opBox, levels, th.accent2);
        break;
      }
      case 5: {
        // Wave terrain: a wire landscape and the line that reads it.
        const rows = 11;
        const cols = 20;
        for (let r = 0; r < rows; r++) {
          const z = r / (rows - 1);
          g.beginPath();
          for (let c = 0; c <= cols; c++) {
            const x = c / cols;
            const y =
              Math.sin(x * 6 + z * 3 + h1 * 4) * 0.55 +
              Math.cos(x * 3 - z * 5) * 0.45;
            const px = box.x + x * box.w;
            const py = box.y + box.h * 0.30 + z * box.h * 0.46 - y * box.h * 0.22 * (0.65 + t2);
            if (c === 0) g.moveTo(px, py);
            else g.lineTo(px, py);
          }
          g.strokeStyle = alpha(r % 2 ? th.accent2 : th.accent, 0.16 + 0.3 * (1 - z));
          g.lineWidth = 1;
          g.stroke();
        }
        const scan = box.x + box.w * (0.16 + t3 * 0.68);
        g.strokeStyle = alpha(th.accent, 0.8);
        g.lineWidth = 1.5;
        g.beginPath();
        g.moveTo(scan, box.y + box.h * 0.2);
        g.lineTo(scan, box.y + box.h * 0.86);
        g.stroke();
        break;
      }
      case 6: {
        // String machine: three players slightly apart, as an ensemble.
        for (let i = 0; i < 3; i++) {
          const detune = (i - 1) * (0.01 + h1 * 0.05);
          trace(
            g,
            box,
            (p) => Math.sin((p * (1 + detune) + i * 0.018) * Math.PI * 2),
            alpha(mix(th.accent2, th.accent, i / 2), i === 1 ? 0.95 : 0.5),
            i === 1 ? 2 : 1.1,
          );
        }
        break;
      }
      case 7: {
        // Chiptune: a pulse with a short arpeggio under it.
        const notes = [0, 4, 7, 12, 7, 4, 0, -5];
        const step = Math.min(notes.length - 1, Math.floor(h1 * notes.length));
        const freq = Math.pow(2, notes[step]! / 12);
        const duty = 0.14 + t2 * 0.46;
        trace(g, box, (p) => ((p * freq * 2) % 1 < duty ? 0.85 : -0.85), th.accent, 2.2, true);
        trace(g, box, (p) => ((p * freq * 4) % 1 < duty ? 0.4 : -0.4), alpha(th.accent2, 0.5), 1);
        break;
      }
      case 8: {
        // Classic waveforms: the saw and square crossfade.
        const saw = (p: number): number => 2 * (p - Math.floor(p + 0.5));
        const square = (p: number): number => (Math.sin(p * Math.PI * 2) >= 0 ? 1 : -1);
        trace(g, box, (p) => saw(p) * (1 - t3) + square(p) * t3, th.accent, 2.2, true);
        trace(g, box, (p) => Math.sin(p * Math.PI * 4) * 0.28, alpha(th.accent2, 0.5), 1);
        break;
      }
      case 9: {
        // Waveshaping: the fold is the picture.
        trace(g, box, (p) => Math.sin(p * Math.PI * 2), alpha(th.dim, 0.35), 1);
        const drive = 1 + h1 * 9;
        trace(
          g,
          box,
          (p) => {
            const x = Math.sin(p * Math.PI * 2) * drive;
            return Math.abs((((x + 1) % 4) + 4) % 4 - 2) - 1;
          },
          th.accent,
          2.2,
          true,
        );
        break;
      }
      case 10: {
        // Two-operator FM: carrier and modulator, in one trace.
        const ratio = FM2_RATIOS[Math.min(FM2_RATIOS.length - 1, Math.floor(h1 * FM2_RATIOS.length))]!;
        const index = 0.15 + t2 * 5.5;
        trace(g, box, (p) => Math.sin(p * Math.PI * 2 * ratio) * 0.3, alpha(th.accent2, 0.55), 1);
        trace(
          g,
          box,
          (p) => Math.sin(p * Math.PI * 2 + index * Math.sin(p * Math.PI * 2 * ratio)),
          th.accent,
          2.2,
          true,
        );
        break;
      }
      case 11: {
        // Granular formant: grains drift through three formant bands.
        for (let i = 0; i < 3; i++) {
          const y = box.y + box.h * (0.32 + i * 0.18);
          g.fillStyle = alpha(i === 1 ? th.accent : th.accent2, 0.10);
          g.fillRect(box.x, y - 4, box.w, 8);
        }
        for (let i = 0; i < 80; i++) {
          const seed = hash01(i * 3.7);
          const px = box.x + ((seed + t3 * 0.2) % 1) * box.w;
          const py = box.y + box.h * (0.2 + hash01(i * 5.1) * 0.62);
          g.fillStyle = alpha(i % 3 === 0 ? th.accent : th.accent2, 0.18 + hash01(i) * 0.55);
          g.beginPath();
          g.arc(px, py, 0.8 + hash01(i * 1.7) * 2, 0, Math.PI * 2);
          g.fill();
        }
        break;
      }
      case 12: {
        // Harmonic additive: the partials are the instrument.
        const count = 4 + Math.floor(t2 * 20);
        const values = Array.from({ length: count }, (_, i) =>
          Math.pow(1 / (i + 1), 1.35 - h1 * 0.8) * (0.45 + 0.55 * Math.abs(Math.sin(i * 0.55 + t2 * 2.4))),
        );
        const barBox = { x: box.x, y: box.y + box.h * 0.08, w: box.w, h: box.h * 0.78 };
        bars(g, barBox, values, th.accent);
        break;
      }
      case 13: {
        drawWavetable(g, box, h1, t2, t3, th);
        break;
      }
      case 14: {
        // Chord: four notes, strummed, over the interval that names them.
        const chord = CHORDS[Math.min(CHORDS.length - 1, Math.floor(h1 * CHORDS.length))]!;
        chord.notes.forEach((degree, i) => {
          const freq = Math.pow(2, degree / 12);
          const y = box.y + box.h * 0.24 + i * box.h * 0.14;
          const lane = { x: box.x, y, w: box.w, h: box.h * 0.26 };
          trace(
            g,
            lane,
            (p) => Math.sin((p * freq + i * 0.025) * Math.PI * 2) * (0.75 - i * 0.1),
            alpha(mix(th.accent2, th.accent, i / 3), 0.8),
            1.35,
          );
        });
        break;
      }
      case 15: {
        // Speech: a vowel's formants, plus the pulse that excites them.
        const formants = [
          [800, 1150, 2900],
          [400, 1600, 2700],
          [300, 2300, 3000],
          [450, 800, 2830],
          [325, 700, 2530],
        ];
        const vowel = Math.min(4, Math.floor(t3 * 5));
        const peaks = formants[vowel]!;
        const specBox = { x: box.x, y: box.y, w: box.w, h: box.h * 0.65 };
        trace(
          g,
          specBox,
          (p) => {
            let v = 0;
            for (const f of peaks) v += Math.exp(-Math.pow((p * 4000 - f) / (180 + t2 * 180), 2));
            return Math.min(1, v);
          },
          th.accent,
          2,
          true,
        );
        const pulseBox = { x: box.x, y: box.y + box.h * 0.72, w: box.w, h: box.h * 0.18 };
        trace(g, pulseBox, (p) => ((p * 14) % 1 < 0.12 ? 0.9 : -0.9), alpha(th.accent2, 0.7), 1);
        break;
      }
      case 16: {
        // Swarm: saws detuned around the note until they beat.
        const n = 14;
        for (let i = 0; i < n; i++) {
          const detune = (i / (n - 1) - 0.5) * (0.005 + h1 * 0.11);
          trace(
            g,
            box,
            (p) => {
              const x = (p * (1 + detune) + i * 0.009) % 1;
              return 2 * (x - Math.floor(x + 0.5));
            },
            alpha(mix(th.accent2, th.accent, i / (n - 1)), 0.28),
            0.85,
          );
        }
        break;
      }
      case 17: {
        // Filtered noise: bins under a moving corner.
        const cutoff = 0.08 + h1 * 0.84;
        const bins = 56;
        const values = Array.from({ length: bins }, (_, i) => {
          const f = i / (bins - 1);
          const shape = 1 / (1 + Math.pow(f / Math.max(0.03, cutoff), 4));
          return hash01(i * 7) * shape * (0.65 + 0.35 * t2);
        });
        bars(g, { x: box.x, y: box.y, w: box.w, h: box.h }, values, th.accent2);
        g.strokeStyle = alpha(th.accent, 0.8);
        g.lineWidth = 1.5;
        g.beginPath();
        for (let i = 0; i < bins; i++) {
          const x = box.x + (i / (bins - 1)) * box.w;
          const y = box.y + box.h * 0.9 - box.h * 0.8 * (1 / (1 + Math.pow((i / (bins - 1)) / Math.max(0.03, cutoff), 4)));
          if (i === 0) g.moveTo(x, y);
          else g.lineTo(x, y);
        }
        g.stroke();
        break;
      }
      case 18: {
        // Particle noise: a field of short lives.
        for (let i = 0; i < 100; i++) {
          const seed = hash01(i * 4.3);
          const px = box.x + ((seed + t3 * 0.2) % 1) * box.w;
          const py = box.y + hash01(i * 8.7) * box.h;
          const trail = 2 + hash01(i * 3.3) * 12 * (0.3 + h1);
          g.strokeStyle = alpha(i % 4 === 0 ? th.accent : th.accent2, 0.15 + hash01(i) * 0.5);
          g.lineWidth = 0.7 + hash01(i * 1.3) * 1.4;
          g.beginPath();
          g.moveTo(px - trail, py);
          g.lineTo(px, py);
          g.stroke();
        }
        break;
      }
      case 19: {
        // Inharmonic string: modes that do not line up, plucked again and again.
        trace(
          g,
          box,
          (p) => {
            let v = 0;
            for (let mode = 0; mode < 5; mode++) {
              v += Math.sin(p * Math.PI * 2 * (mode + 1) * (1 + mode * 0.015 * (1 + t2))) * Math.exp(-mode * 0.55);
            }
            return v * 0.55;
          },
          th.accent,
          2,
          true,
        );
        break;
      }
      case 20: {
        // Modal resonator: eight modes, struck and left to ring.
        const values = Array.from({ length: 8 }, (_, i) =>
          Math.pow(0.82, i) * (0.35 + 0.65 * Math.abs(Math.sin(i * 0.9 + h1 * 2.2))),
        );
        bars(g, { x: box.x, y: box.y, w: box.w, h: box.h }, values, th.accent);
        break;
      }
      case 21: {
        // Bass drum: a fast pitch drop and a body that decays.
        trace(g, box, (p) => Math.sin(p * Math.PI * 2 * 9) * Math.exp(-p * 4) * (0.5 + h1 * 0.5), th.accent, 2, true);
        break;
      }
      case 22: {
        // Snare: body and noise together.
        trace(
          g,
          box,
          (p) =>
            Math.sin(p * Math.PI * 2 * 7) * 0.45 +
            (hash01(Math.floor(p * 300)) * 2 - 1) * (0.3 + h1 * 0.55),
          th.accent,
          1.4,
        );
        break;
      }
      case 23: {
        // Hi-hat: a short metallic burst, repeated.
        trace(
          g,
          box,
          (p) =>
            Math.sin(p * Math.PI * 2 * 37) * 0.35 +
            (hash01(Math.floor(p * 320)) * 2 - 1) * 0.35,
          alpha(th.accent2, 0.9),
          1.25,
        );
        break;
      }
    }

    const reading = voiceReadout(engine, m);
    setText(tag, ENGINE_TAGS[engine] ?? opts.name.toUpperCase());
    setText(read, reading);
    setText(footLeft, `H ${pct(h1)} · T ${pct(t2)} · M ${pct(t3)}`);
    setText(footRight, engine === 13 && opts.onScan ? 'drag to scan' : '');
    const label = `${opts.name}. ${reading}${
      engine === 13 && opts.onScan ? '. Drag or use the arrow keys to scan the wavetable.' : ''
    }`;
    if (label !== lastLabel) {
      lastLabel = label;
      canvas.setAttribute('aria-label', label);
    }
  };

  canvas.title =
    'The voice’s engine figure. On the wavetable, drag across to scan MORPH and up or down to set TIMBRE.';
  const canScan = (): boolean => !!opts.onScan && Math.round(getModel().engine) === 13;
  canvas.tabIndex = canScan() ? 0 : -1;
  canvas.style.cursor = canScan() ? 'grab' : '';

  let raf = 0;
  const repaint = (): void => {
    cancelAnimationFrame(raf);
    raf = requestAnimationFrame(() => paint());
  };
  const onScreen = new IntersectionObserver((entries) => {
    shown = entries[0]?.isIntersecting ?? true;
    if (shown) repaint();
  });
  onScreen.observe(canvas);
  const onResize = new ResizeObserver(() => repaint());
  onResize.observe(canvas);
  const onWindowResize = (): void => repaint();
  window.addEventListener('resize', onWindowResize);
  repaint();

  let dragging = false;
  const scrub = (e: PointerEvent): void => {
    if (!opts.onScan) return;
    const r = canvas.getBoundingClientRect();
    const x = clampUnit((e.clientX - r.left) / Math.max(1, r.width));
    const y = clampUnit(1 - (e.clientY - r.top) / Math.max(1, r.height));
    const m = getModel();
    const morph = Math.round(x * 100) / 100;
    const timbre = Math.round(y * 100) / 100;
    if (Math.abs(morph - m.morph) > 0.004 || Math.abs(timbre - m.timbre) > 0.004) {
      opts.onScan({ morph, timbre });
    }
  };
  canvas.addEventListener('pointerdown', (e) => {
    if (!opts.onScan || Math.round(getModel().engine) !== 13) return;
    e.preventDefault();
    dragging = true;
    canvas.style.cursor = 'grabbing';
    try {
      canvas.setPointerCapture(e.pointerId);
    } catch {
      // The pointer still moves; capture is a convenience.
    }
    scrub(e);
  });
  canvas.addEventListener('pointermove', (e) => {
    if (dragging) scrub(e);
  });
  const release = (): void => {
    dragging = false;
    canvas.style.cursor = canScan() ? 'grab' : '';
  };
  canvas.addEventListener('pointerup', release);
  canvas.addEventListener('pointercancel', release);
  canvas.addEventListener('lostpointercapture', release);
  canvas.addEventListener('keydown', (e) => {
    if (!opts.onScan || Math.round(getModel().engine) !== 13) return;
    const m = getModel();
    const step = e.shiftKey ? 0.1 : 0.02;
    let morph = m.morph;
    let timbre = m.timbre;
    if (e.key === 'ArrowLeft') morph = clampUnit(morph - step);
    else if (e.key === 'ArrowRight') morph = clampUnit(morph + step);
    else if (e.key === 'ArrowUp') timbre = clampUnit(timbre + step);
    else if (e.key === 'ArrowDown') timbre = clampUnit(timbre - step);
    else return;
    e.preventDefault();
    opts.onScan({ morph, timbre });
  });

  return {
    paint: repaint,
    dispose: () => {
      cancelAnimationFrame(raf);
      onScreen.disconnect();
      onResize.disconnect();
      window.removeEventListener('resize', onWindowResize);
    },
  };
}

/** Short names, keyed by the engine list so a rename cannot reorder the tags. */
const ENGINE_SHORT: Record<string, string> = {
  'Virtual analog VCF': 'VA VCF',
  'Phase distortion': 'PHASE DIST',
  'Six-op FM (bank A)': '6-OP A',
  'Six-op FM (bank B)': '6-OP B',
  'Six-op FM (bank C)': '6-OP C',
  'Wave terrain': 'WAVE TERRAIN',
  'String machine': 'STRING MACHINE',
  Chiptune: 'CHIPTUNE',
  'Classic waveforms': 'CLASSIC',
  Waveshaping: 'WAVESHAPING',
  'Two-operator FM': '2-OP FM',
  'Granular formant': 'GRANULAR',
  'Harmonic additive': 'ADDITIVE',
  Wavetable: 'WAVETABLE',
  Chord: 'CHORD',
  Speech: 'SPEECH',
  'Swarm of saws': 'SWARM',
  'Filtered noise': 'FILTER NOISE',
  'Particle noise': 'PARTICLES',
  'Inharmonic string': 'INHARMONIC',
  'Modal resonator': 'MODAL',
  'Bass drum': 'BASS DRUM',
  'Snare drum': 'SNARE',
  'Hi-hat': 'HI-HAT',
};

const ENGINE_TAGS: readonly string[] = PLAITS_ENGINES.map(
  (name) => ENGINE_SHORT[name] ?? name.toUpperCase(),
);

const FM2_RATIOS: readonly number[] = [0.5, 1, 1.5, 2, 2.5, 3, 4, 5];

const CHORDS: ReadonlyArray<{ name: string; notes: readonly number[] }> = [
  { name: 'MAJOR', notes: [0, 4, 7, 12] },
  { name: 'MINOR', notes: [0, 3, 7, 12] },
  { name: 'SUS4', notes: [0, 5, 7, 12] },
  { name: 'DIM', notes: [0, 3, 6, 12] },
  { name: 'AUG', notes: [0, 4, 8, 12] },
  { name: 'MAJ7', notes: [0, 4, 7, 11] },
  { name: 'MIN7', notes: [0, 3, 7, 10] },
];

function clampUnit(v: number): number {
  return Number.isFinite(v) ? Math.max(0, Math.min(1, v)) : 0;
}

function hash01(n: number): number {
  const x = Math.sin(n * 127.1 + 311.7) * 43758.5453;
  return x - Math.floor(x);
}

interface PlotBox {
  x: number;
  y: number;
  w: number;
  h: number;
}

function plotBox(w: number, h: number): PlotBox {
  return { x: 13, y: 25, w: Math.max(20, w - 26), h: Math.max(20, h - 49) };
}

function trace(
  g: CanvasRenderingContext2D,
  box: PlotBox,
  sample: (p: number) => number,
  color: string | CanvasGradient,
  width = 1.5,
  filled = false,
): void {
  const center = box.y + box.h / 2;
  const amp = box.h * 0.42;
  const path = new Path2D();
  for (let i = 0; i <= 220; i++) {
    const p = i / 220;
    const y = center - Math.max(-1, Math.min(1, sample(p))) * amp;
    const x = box.x + p * box.w;
    if (i === 0) path.moveTo(x, y);
    else path.lineTo(x, y);
  }
  if (filled) {
    const fillPath = new Path2D(path);
    fillPath.lineTo(box.x + box.w, center);
    fillPath.lineTo(box.x, center);
    fillPath.closePath();
    const fill = g.createLinearGradient(0, box.y, 0, box.y + box.h);
    fill.addColorStop(0, alpha(typeof color === 'string' ? color : '#ffffff', 0.16));
    fill.addColorStop(1, alpha(typeof color === 'string' ? color : '#ffffff', 0.01));
    g.fillStyle = fill;
    g.fill(fillPath);
  }
  g.strokeStyle = color;
  g.lineWidth = width;
  g.lineJoin = 'round';
  g.lineCap = 'round';
  g.stroke(path);
}

function bars(
  g: CanvasRenderingContext2D,
  box: PlotBox,
  values: readonly number[],
  color: string,
): void {
  if (!values.length) return;
  const gap = values.length > 24 ? 1 : 2;
  const bw = Math.max(0.6, (box.w - gap * (values.length - 1)) / values.length);
  const base = box.y + box.h;
  values.forEach((v, i) => {
    const height = Math.max(1, clampUnit(v) * box.h);
    g.fillStyle = alpha(color, 0.22 + clampUnit(v) * 0.68);
    g.fillRect(box.x + i * (bw + gap), base - height, bw, height);
  });
}

/**
 * HARMONICS selects one of seven bank boundaries, and the DSP folds the upper
 * half back over the lower: z above 3 counts down from B instead of on. The
 * result is the two banks to blend and how far between them the macro sits.
 */
function wavetableBanks(harmonics: number): { b0: number; b1: number; zf: number } {
  const z = clampUnit(harmonics) * 6.9999;
  const z0 = Math.min(6, Math.floor(z));
  const z1 = z0 + 1;
  return {
    b0: z0 >= 4 ? 7 - z0 : z0,
    b1: z1 >= 4 ? 7 - z1 : z1,
    zf: z - z0,
  };
}

/**
 * The wavetable engine's actual frames. HARMONICS sweeps the four banks
 * forward and then the same four in reverse (the DSP folds z above 3), TIMBRE
 * is the row and MORPH the column. The stack is the current row across the
 * columns; the bright frame is the interpolated frame under MORPH.
 */
function drawWavetable(
  g: CanvasRenderingContext2D,
  box: PlotBox,
  h1: number,
  t2: number,
  t3: number,
  th: GraphTheme,
): void {
  const { b0: bank0, b1: bank1, zf } = wavetableBanks(h1);
  const x = clampUnit(t2) * 6.9999;
  const yNow = clampUnit(t3) * 6.9999;
  const waveAt = (y: number, p: number): number => {
    const a = readWave(bank0, x, y, p);
    const b = readWave(bank1, x, y, p);
    return a + (b - a) * zf;
  };

  // A shallow floor under the stack: enough to read as a room, not a grid.
  g.save();
  for (let i = 0; i < 7; i++) {
    const y = box.y + box.h * 0.58 + i * box.h * 0.052;
    g.strokeStyle = alpha(th.line, 0.35 - i * 0.035);
    g.lineWidth = 1;
    g.beginPath();
    g.moveTo(box.x, y);
    g.lineTo(box.x + box.w, y);
    g.stroke();
  }
  g.restore();

  // The stack recedes up and to the right; each frame is a slice of the table
  // at one MORPH column. The front frame is the largest and lowest, so the
  // eight columns read as depth rather than as one thick line.
  for (let i = 0; i < 8; i++) {
    const d = i / 7;
    const fw = box.w * (0.58 + 0.22 * d);
    const fh = box.h * (0.58 + 0.22 * d);
    const fx = box.x + (1 - d) * box.w * 0.22;
    const fy = box.y + d * box.h * 0.18;
    const color = alpha(mix(th.accent2, th.accent, d), 0.09 + 0.4 * d);
    const y = (i / 7) * 6.9999;
    wavetableFrame(g, fx, fy, fw, fh, (p) => waveAt(y, p), color, 0.75 + 0.85 * d, false, alpha(th.accent2, 0.018 + 0.03 * d));
  }

  // The frame under MORPH, at its own fractional depth, drawn last.
  const d = clampUnit(yNow / 6.9999);
  const fw = box.w * (0.58 + 0.22 * d);
  const fh = box.h * (0.58 + 0.22 * d);
  const fx = box.x + (1 - d) * box.w * 0.22;
  const fy = box.y + d * box.h * 0.18;
  const gradient = g.createLinearGradient(fx, fy, fx + fw, fy + fh);
  gradient.addColorStop(0, th.accent2);
  gradient.addColorStop(0.55, th.accent);
  gradient.addColorStop(1, mix(th.accent, '#ffffff', 0.35));

  // A faint pane around the current slice, with the phase quarters on it.
  g.save();
  g.strokeStyle = alpha(th.line, 0.5);
  g.lineWidth = 1;
  g.strokeRect(Math.round(fx) + 0.5, Math.round(fy) + 0.5, Math.round(fw), Math.round(fh));
  g.strokeStyle = alpha(th.line, 0.28);
  for (let q = 1; q < 4; q++) {
    const qx = Math.round(fx + (fw * q) / 4) + 0.5;
    g.beginPath();
    g.moveTo(qx, fy);
    g.lineTo(qx, fy + fh);
    g.stroke();
  }
  g.beginPath();
  g.moveTo(fx, fy + fh / 2);
  g.lineTo(fx + fw, fy + fh / 2);
  g.stroke();
  g.restore();

  wavetableFrame(g, fx, fy, fw, fh, (p) => waveAt(yNow, p), gradient, 2.1, true, alpha(th.accent, 0.055));

  // The four banks as a small stack of marks, so HARMONICS has a visible home.
  for (let b = 0; b < 4; b++) {
    const active = b === bank0 || (zf > 0.01 && b === bank1);
    g.fillStyle = active ? th.accent : alpha(th.dim, 0.3);
    g.fillRect(box.x, box.y + 4 + b * 7, active ? 7 : 4, 2);
  }
}

function wavetableFrame(
  g: CanvasRenderingContext2D,
  x: number,
  y: number,
  w: number,
  h: number,
  sample: (p: number) => number,
  color: string | CanvasGradient,
  width: number,
  strong = false,
  fillColor?: string,
): void {
  const center = y + h / 2;
  const amp = h * 0.4;
  const path = (): void => {
    g.beginPath();
    for (let i = 0; i <= 180; i++) {
      const p = i / 180;
      const px = x + p * w;
      const py = center - Math.max(-1, Math.min(1, sample(p))) * amp;
      if (i === 0) g.moveTo(px, py);
      else g.lineTo(px, py);
    }
  };
  path();
  if (strong) {
    g.save();
    g.shadowColor = typeof color === 'string' ? color : '#f16a32';
    g.shadowBlur = 16;
    g.strokeStyle = color;
    g.lineWidth = width;
    g.lineJoin = 'round';
    g.stroke();
    g.restore();
    g.lineTo(x + w, center);
    g.lineTo(x, center);
    g.closePath();
    const fill = g.createLinearGradient(0, y, 0, y + h);
    fill.addColorStop(0, alpha('#ffffff', 0.08));
    fill.addColorStop(1, alpha('#ffffff', 0));
    g.fillStyle = fill;
    g.fill();
  } else {
    if (fillColor) {
      g.lineTo(x + w, center);
      g.lineTo(x, center);
      g.closePath();
      g.fillStyle = fillColor;
      g.fill();
      path();
    }
    g.strokeStyle = color;
    g.lineWidth = width;
    g.lineJoin = 'round';
    g.stroke();
  }
}

/** The 192 frames of the vendored Plaits table, decoded once. */
let waveData: Int16Array | null = null;

function wavetableData(): Int16Array {
  if (!waveData) {
    const bin = atob(WAVETABLE_B64);
    const bytes = new Uint8Array(bin.length);
    for (let i = 0; i < bin.length; i++) bytes[i] = bin.charCodeAt(i);
    waveData = new Int16Array(bytes.buffer);
  }
  return waveData;
}

/** One 128-sample frame, with the same smooth tap the DSP uses between samples. */
function sampleWave(frame: number, p: number): number {
  const data = wavetableData();
  const base = ((((frame % 192) + 192) % 192) * 128);
  const pos = p * 128;
  const i = Math.floor(pos) % 128;
  const f = pos - Math.floor(pos);
  const y0 = data[base + ((i - 1 + 128) % 128)] / 32768;
  const y1 = data[base + i] / 32768;
  const y2 = data[base + ((i + 1) % 128)] / 32768;
  const y3 = data[base + ((i + 2) % 128)] / 32768;
  const a = -0.5 * y0 + 1.5 * y1 - 1.5 * y2 + 0.5 * y3;
  const b = y0 - 2.5 * y1 + 2 * y2 - 0.5 * y3;
  const c = -0.5 * y0 + 0.5 * y2;
  return ((a * f + b) * f + c) * f + y1;
}

/**
 * The engine's read of one frame. The whole sum is multiplied by 101 for bank
 * D, which is the semi-random permutation the DSP uses, then wrapped to 192.
 */
function readWave(bank: number, x: number, y: number, p: number): number {
  const x0 = Math.min(7, Math.floor(x));
  const x1 = Math.min(7, x0 + 1);
  const y0 = Math.min(7, Math.floor(y));
  const y1 = Math.min(7, y0 + 1);
  const xf = x - x0;
  const yf = y - y0;
  const r = bank === 3 ? 101 : 1;
  const a = sampleWave((x0 + y0 * 8 + bank * 64) * r, p);
  const b = sampleWave((x1 + y0 * 8 + bank * 64) * r, p);
  const c = sampleWave((x0 + y1 * 8 + bank * 64) * r, p);
  const d = sampleWave((x1 + y1 * 8 + bank * 64) * r, p);
  const ab = a + (b - a) * xf;
  const cd = c + (d - c) * xf;
  return ab + (cd - ab) * yf;
}

function voiceReadout(engine: number, m: VoiceModel): string {
  const p = (v: number | undefined): string => `${Math.round(clampUnit(v ?? 0) * 100)}%`;
  switch (engine) {
    case 0:
      return `CUTOFF ${p(m.harmonics)} · RES ${p(m.timbre)}`;
    case 1:
      return `WARP ${p(m.timbre)}`;
    case 2:
      return 'BANK A · 6 OPS';
    case 3:
      return 'BANK B · 6 OPS';
    case 4:
      return 'BANK C · 6 OPS';
    case 5:
      return `TERRAIN ${p(m.morph)}`;
    case 6:
      return `ENSEMBLE ${p(m.harmonics)}`;
    case 7:
      return `DUTY ${p(m.timbre)}`;
    case 8:
      return `${Math.round(clampUnit(m.morph) * 100)}% SQUARE`;
    case 9:
      return `FOLD ${p(m.harmonics)}`;
    case 10: {
      const ratio = FM2_RATIOS[Math.min(FM2_RATIOS.length - 1, Math.floor(clampUnit(m.harmonics) * FM2_RATIOS.length))]!;
      return `RATIO ${ratio.toFixed(1)} · INDEX ${p(m.timbre)}`;
    }
    case 11:
      return `FORMANT ${p(m.morph)}`;
    case 12:
      return `PARTIALS ${4 + Math.floor(clampUnit(m.timbre) * 20)}`;
    case 13: {
      const { b0, b1, zf } = wavetableBanks(m.harmonics);
      const first = 'ABCD'[b0];
      const second = 'ABCD'[b1];
      return `BANK ${first}${second !== first && zf > 0.01 ? `–${second}` : ''} · ROW ${Math.round(clampUnit(m.timbre) * 7) + 1}/8`;
    }
    case 14: {
      return `CHORD ${CHORDS[Math.min(CHORDS.length - 1, Math.floor(clampUnit(m.harmonics) * CHORDS.length))]!.name}`;
    }
    case 15: {
      const vowels = ['A', 'E', 'I', 'O', 'U'];
      return `VOWEL ${vowels[Math.min(4, Math.floor(clampUnit(m.morph) * 5))]}`;
    }
    case 16:
      return `DETUNE ${p(m.harmonics)}`;
    case 17:
      return `CUTOFF ${p(m.harmonics)}`;
    case 18:
      return `DENSITY ${p(m.harmonics)}`;
    case 19:
      return `INHARMONIC ${p(m.timbre)}`;
    case 20:
      return `MODES 8 · DECAY ${p(m.decay)}`;
    case 21:
      return `PITCH ${p(m.harmonics)} · DECAY ${p(m.decay)}`;
    case 22:
      return `NOISE ${p(m.harmonics)} · BODY ${p(m.timbre)}`;
    case 23:
      return `METAL ${p(m.harmonics)}`;
    default:
      return '';
  }
}
