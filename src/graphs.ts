// Curved, animated controls for the instrument dock: envelopes you drag by the
// handle, LFOs that scroll at the rate they run, a knob that is a dial rather
// than a 120 px slider, and a few small plots that make a device's movement
// visible before it is heard.
//
// Everything here is drawn on a canvas with the theme's own colours, sizes
// itself to the card it is put in, and stops its animation loop when the card is
// taken out of the page — a rebuilt dock must not leave twelve silent rAF loops
// behind.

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

  const staticLayer = document.createElement('canvas');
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
    staticLayer.width = canvas.width;
    staticLayer.height = canvas.height;
    const sg = staticLayer.getContext('2d');
    if (!sg) return;
    sg.setTransform(g.getTransform());
    sg.clearRect(0, 0, w, h);

    // The well behind the curve, with a faint grid so the times can be judged.
    sg.fillStyle = alpha(th.well, 0.55);
    sg.fillRect(0, 0, w, h);
    sg.strokeStyle = alpha(th.line, 0.8);
    sg.lineWidth = 1;
    for (let i = 1; i < 4; i++) {
      const y = Math.round((h / 4) * i) + 0.5;
      sg.beginPath();
      sg.moveTo(0, y);
      sg.lineTo(w, y);
      sg.stroke();
    }

    // The curve's body: a vertical wash from the accent at the top down to
    // nothing at the floor, so the shape reads as a level, not a wire.
    sg.beginPath();
    sg.moveTo(geo[0]?.[0] ?? 0, h);
    for (const [x, y] of geo) sg.lineTo(x, y);
    sg.lineTo(geo[geo.length - 1]?.[0] ?? w, h);
    sg.closePath();
    const fill = sg.createLinearGradient(0, 0, 0, h);
    fill.addColorStop(0, alpha(th.accent, 0.38));
    fill.addColorStop(0.65, alpha(th.accent, 0.1));
    fill.addColorStop(1, alpha(th.accent, 0.02));
    sg.fillStyle = fill;
    sg.fill();

    // The line itself, with a glow that follows the theme's accent.
    sg.beginPath();
    geo.forEach(([x, y], i) => (i === 0 ? sg.moveTo(x, y) : sg.lineTo(x, y)));
    sg.strokeStyle = th.accent;
    sg.lineWidth = 1.8;
    sg.lineJoin = 'round';
    sg.shadowColor = alpha(th.accent, 0.7);
    sg.shadowBlur = 7;
    sg.stroke();
    sg.shadowBlur = 0;

    // Sustain as a dashed level line, and the hold stretch marked so the flat
    // part reads as a held note rather than a flat spot.
    const sustainY = Math.round(h - 7 - clamp(spec.s, 0, 1) * (h - 14)) + 0.5;
    sg.strokeStyle = alpha(th.accent, 0.35);
    sg.setLineDash([2, 3]);
    sg.beginPath();
    sg.moveTo(0, sustainY);
    sg.lineTo(w, sustainY);
    sg.stroke();
    sg.setLineDash([]);

    // Handles: small rings, brighter while hovered or dragged.
    for (const hd of handles(w, h)) {
      const on = drag === hd.which || hover === hd.which;
      sg.beginPath();
      sg.arc(hd.x, hd.y, on ? 4.6 : 3.4, 0, Math.PI * 2);
      sg.fillStyle = on ? th.accent : alpha(th.accent, 0.85);
      sg.fill();
      sg.strokeStyle = alpha(th.well, 0.9);
      sg.lineWidth = 1.2;
      sg.stroke();
    }
    fmt();
  };

  // The travelling lamp: a small dot along the curve, with a short trail, so a
  // card in the dock looks alive without needing audio to be running.
  const drawFrame = (now: number): void => {
    const ctx = canvas.getContext('2d');
    if (!ctx || !geo.length) return;
    const g = ctx;
    const w = canvas.clientWidth;
    const h = canvas.clientHeight;
    const dpr = Math.min(2, window.devicePixelRatio || 1);
    g.setTransform(dpr, 0, 0, dpr, 0, 0);
    g.clearRect(0, 0, w, h);
    g.drawImage(staticLayer, 0, 0, w, h);
    const th = graphTheme();
    const cycle = 2200;
    const t = ((now % cycle) / cycle) * (geo.length - 1);
    const i = Math.floor(t);
    const a = geo[i];
    const b = geo[Math.min(geo.length - 1, i + 1)];
    if (!a || !b) return;
    const f = t - i;
    const x = a[0] + (b[0] - a[0]) * f;
    const y = a[1] + (b[1] - a[1]) * f;
    for (let k = 0; k < 6; k++) {
      const back = Math.max(0, i - k);
      const p = geo[back];
      if (!p) continue;
      g.beginPath();
      g.arc(p[0], p[1], 1.6 + k * 0.5, 0, Math.PI * 2);
      g.fillStyle = alpha(k === 0 ? th.accent2 : th.accent, 0.16 - k * 0.02);
      g.fill();
    }
    g.beginPath();
    g.arc(x, y, 2.6, 0, Math.PI * 2);
    g.fillStyle = th.accent2;
    g.shadowColor = th.accent2;
    g.shadowBlur = 10;
    g.fill();
    g.shadowBlur = 0;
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

  new ResizeObserver(() => paintStatic()).observe(canvas);
  requestAnimationFrame(() => requestAnimationFrame(paintStatic));
  const stop = animate(canvas, drawFrame);

  return { el, paint: paintStatic, dispose: stop };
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
  new ResizeObserver(() => paint()).observe(canvas);
  requestAnimationFrame(() => requestAnimationFrame(paint));

  return { el, paint, dispose: () => {} };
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
  new ResizeObserver(() => paint()).observe(canvas);
  requestAnimationFrame(() => requestAnimationFrame(paint));

  return { el, dispose: () => {} };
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
