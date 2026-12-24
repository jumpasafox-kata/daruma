/**
 * The PaulStretch panel: one renderer for the sampler zone card (main.ts) and
 * the clip card (studio.ts). Plain DOM and inputs, like the rest of the tool.
 */
import {
  PS_BINAURAL_MODES,
  PS_MODES,
  PS_OCTAVE_LABELS,
  PS_WINDOWS,
  PS_WINDOW_SIZES,
  psStretchRange,
  type PaulStretch,
  type PsCurve,
} from './paulstretch';

type OnChange = (label: string) => void;

function el<K extends keyof HTMLElementTagNameMap>(tag: K, cls?: string, text?: string): HTMLElementTagNameMap[K] {
  const e = document.createElement(tag);
  if (cls) e.className = cls;
  if (text !== undefined) e.textContent = text;
  return e;
}

function clamp(v: number, lo: number, hi: number, fallback: number): number {
  return Number.isFinite(v) ? Math.max(lo, Math.min(hi, v)) : fallback;
}

function numRow(
  parent: HTMLElement,
  label: string,
  get: () => number,
  set: (v: number) => void,
  min: number,
  max: number,
  step: number,
  onChange: OnChange,
  changeLabel: string,
  title?: string,
): void {
  const row = el('label', 'ps-row');
  row.append(el('span', 'ps-label', label));
  const input = el('input', 'ps-num');
  input.type = 'number';
  input.min = String(min);
  input.max = String(max);
  input.step = String(step);
  input.value = String(get());
  if (title) input.title = title;
  input.onchange = () => {
    const v = clamp(Number(input.value), min, max, get());
    set(v);
    input.value = String(get());
    onChange(changeLabel);
  };
  row.append(input);
  parent.append(row);
}

function chkRow(
  parent: HTMLElement,
  label: string,
  get: () => boolean,
  set: (v: boolean) => void,
  onChange: OnChange,
  changeLabel: string,
): void {
  const row = el('label', 'ps-check');
  const box = el('input');
  box.type = 'checkbox';
  box.checked = get();
  box.onchange = () => {
    set(box.checked);
    onChange(changeLabel);
  };
  row.append(box, el('span', undefined, label));
  parent.append(row);
}

function selRow(
  parent: HTMLElement,
  label: string,
  options: readonly string[],
  get: () => number,
  set: (v: number) => void,
  onChange: OnChange,
  changeLabel: string,
  rebuild?: () => void,
): void {
  const row = el('label', 'ps-row');
  row.append(el('span', 'ps-label', label));
  const sel = el('select', 'ps-select');
  options.forEach((name, i) => {
    const opt = el('option', undefined, name);
    opt.value = String(i);
    if (get() === i) opt.selected = true;
    sel.append(opt);
  });
  sel.onchange = () => {
    set(Number(sel.value));
    onChange(changeLabel);
    rebuild?.();
  };
  row.append(sel);
  parent.append(row);
}

function sortPoints(points: [number, number][]): [number, number][] {
  return points.slice().sort((a, b) => a[0] - b[0]);
}

function curveAt(points: [number, number][], x: number, cosine: boolean): number {
  const pts = sortPoints(points);
  if (!pts.length) return 0.5;
  if (pts.length === 1) return pts[0][1];
  let p1 = 0;
  let p2 = 1;
  while (x > pts[p2]![0] && p2 < pts.length - 1) {
    p1 = p2;
    p2 += 1;
  }
  const a = pts[p1]!;
  const b = pts[p2]!;
  const dx = b[0] - a[0];
  let t = dx > 1e-6 ? clamp((x - a[0]) / dx, 0, 1, 0) : 0;
  if (cosine) t = (1 - Math.cos(t * Math.PI)) * 0.5;
  return a[1] * (1 - t) + b[1] * t;
}

function curveEditor(
  parent: HTMLElement,
  title: string,
  curve: PsCurve,
  hint: string,
  fallback: [number, number][],
  onChange: OnChange,
): void {
  const wrap = el('div', 'ps-curve-wrap');
  wrap.append(el('div', 'ps-curve-title', title));
  const head = el('div', 'ps-curve-head');
  const en = el('label', 'ps-check');
  const box = el('input');
  box.type = 'checkbox';
  box.checked = curve.enabled;
  box.onchange = () => {
    curve.enabled = box.checked;
    onChange('PaulStretch curve');
  };
  en.append(box, el('span', undefined, 'On'));
  head.append(en);
  const smoothLabel = el('label', 'ps-inline', 'Smooth');
  const smooth = el('input', 'ps-num');
  smooth.type = 'number';
  smooth.min = '0';
  smooth.max = '1';
  smooth.step = '0.05';
  smooth.value = String(curve.smooth);
  smooth.onchange = () => {
    curve.smooth = clamp(Number(smooth.value), 0, 1, curve.smooth);
    smooth.value = String(curve.smooth);
    onChange('PaulStretch curve');
  };
  smoothLabel.append(smooth);
  head.append(smoothLabel);
  const interp = el('select', 'ps-select');
  ['Linear', 'Cosine'].forEach((name, i) => {
    const opt = el('option', undefined, name);
    opt.value = String(i);
    if ((curve.cosine ? 1 : 0) === i) opt.selected = true;
    interp.append(opt);
  });
  interp.onchange = () => {
    curve.cosine = interp.value === '1';
    onChange('PaulStretch curve');
  };
  head.append(interp);
  const reset = el('button', 'ps-mini', 'Reset');
  reset.type = 'button';
  reset.onclick = () => {
    curve.points = fallback.map(([x, y]) => [x, y] as [number, number]);
    onChange('PaulStretch curve');
    redraw();
  };
  head.append(reset);
  wrap.append(head);

  const ns = 'http://www.w3.org/2000/svg';
  // The plot sits inside a small padding so the end points at x = 0 and x = 1
  // are whole circles that can be grabbed. The viewBox stretches to the
  // element, so pointer positions and drawn points share one coordinate system
  // at every panel width (a centred, letterboxed viewBox offsets them).
  const PAD = 4;
  const PLOT_W = 200;
  const PLOT_H = 50;
  const VIEW_W = PLOT_W + PAD * 2;
  const VIEW_H = PLOT_H + PAD * 2;
  const svg = document.createElementNS(ns, 'svg') as SVGSVGElement;
  svg.setAttribute('viewBox', `0 0 ${VIEW_W} ${VIEW_H}`);
  svg.setAttribute('preserveAspectRatio', 'none');
  svg.setAttribute('class', 'ps-curve');
  svg.setAttribute('role', 'img');
  svg.setAttribute('aria-label', title);
  const px = (x: number): number => PAD + x * PLOT_W;
  const py = (y: number): number => PAD + (1 - y) * PLOT_H;
  let drag: number | null = null;
  const at = (ev: PointerEvent): { x: number; y: number } => {
    const r = svg.getBoundingClientRect();
    if (r.width <= 0 || r.height <= 0) return { x: 0.5, y: 0.5 };
    const x = (((ev.clientX - r.left) / r.width) * VIEW_W - PAD) / PLOT_W;
    const y = 1 - ((((ev.clientY - r.top) / r.height) * VIEW_H - PAD) / PLOT_H);
    return {
      x: clamp(x, 0, 1, 0.5),
      y: clamp(y, 0, 1, 0.5),
    };
  };
  const redraw = (): void => {
    svg.replaceChildren();
    const mid = document.createElementNS(ns, 'line');
    mid.setAttribute('x1', String(px(0)));
    mid.setAttribute('x2', String(px(1)));
    mid.setAttribute('y1', String(py(0.5)));
    mid.setAttribute('y2', String(py(0.5)));
    mid.setAttribute('class', 'ps-curve-mid');
    svg.append(mid);
    const pts = sortPoints(curve.points);
    let d = '';
    for (let i = 0; i <= 40; i++) {
      const x = i / 40;
      const y = curveAt(pts, x, curve.cosine);
      d += `${i ? 'L' : 'M'}${px(x).toFixed(2)} ${py(y).toFixed(2)} `;
    }
    const path = document.createElementNS(ns, 'path');
    path.setAttribute('d', d);
    path.setAttribute('class', 'ps-curve-line');
    svg.append(path);
    curve.points.forEach((p, index) => {
      const c = document.createElementNS(ns, 'circle');
      c.setAttribute('cx', String(px(p[0])));
      c.setAttribute('cy', String(py(p[1])));
      c.setAttribute('r', '2.2');
      c.setAttribute('class', 'ps-curve-pt');
      c.addEventListener('pointerdown', (ev: PointerEvent) => {
        ev.preventDefault();
        ev.stopPropagation();
        drag = index;
        try {
          svg.setPointerCapture(ev.pointerId);
        } catch {
          /* pointer capture is best effort */
        }
      });
      c.addEventListener('dblclick', (ev: MouseEvent) => {
        ev.preventDefault();
        ev.stopPropagation();
        if (curve.points.length > 1) curve.points.splice(index, 1);
        else curve.points = fallback.map(([x, y]) => [x, y] as [number, number]);
        onChange('PaulStretch curve');
        redraw();
      });
      svg.append(c);
    });
  };
  svg.addEventListener('pointerdown', (ev: PointerEvent) => {
    if (drag !== null) return;
    ev.preventDefault();
    const p = at(ev);
    curve.points.push([p.x, p.y]);
    drag = curve.points.length - 1;
    try {
      svg.setPointerCapture(ev.pointerId);
    } catch {
      /* pointer capture is best effort */
    }
    onChange('PaulStretch curve');
    redraw();
  });
  svg.addEventListener('pointermove', (ev: PointerEvent) => {
    if (drag === null) return;
    const pt = curve.points[drag];
    if (!pt) return;
    const p = at(ev);
    pt[0] = p.x;
    pt[1] = p.y;
    redraw();
  });
  const endDrag = (ev: PointerEvent): void => {
    if (drag === null) return;
    drag = null;
    curve.points = sortPoints(curve.points);
    try {
      svg.releasePointerCapture(ev.pointerId);
    } catch {
      /* pointer capture is best effort */
    }
    onChange('PaulStretch curve');
    redraw();
  };
  svg.addEventListener('pointerup', endDrag);
  svg.addEventListener('pointercancel', endDrag);
  wrap.append(svg);
  wrap.append(el('div', 'ps-hint', hint));
  parent.append(wrap);
  redraw();
}

/**
 * Render all PaulStretch controls into `parent`. `onChange` runs after each
 * edit so the caller can mark the song dirty / redraw. The panel edits `ps`
 * in place, so pass a copy when the original must stay untouched.
 */
export function renderPaulStretchControls(parent: HTMLElement, ps: PaulStretch, onChange: OnChange): void {
  const box = el('div', 'ps-controls');
  parent.append(box);

  const build = (): void => {
    box.replaceChildren();
    const basic = el('div', 'ps-grid');

    // Mode and amount use their own row so a mode change can rebuild the
    // amount's limits without touching the other controls.
    const modeRow = el('label', 'ps-row');
    modeRow.append(el('span', 'ps-label', 'Mode'));
    const modeSel = el('select', 'ps-select');
    PS_MODES.forEach((name, i) => {
      const opt = el('option', undefined, name);
      opt.value = String(i);
      if (ps.mode === i) opt.selected = true;
      modeSel.append(opt);
    });
    modeSel.onchange = () => {
      ps.mode = Number(modeSel.value);
      const range = psStretchRange(ps.mode);
      if (ps.stretch < range.min || ps.stretch > range.max) {
        ps.stretch = ps.mode === 2 ? 0.5 : 8;
      }
      onChange('PaulStretch mode');
      build();
    };
    modeRow.append(modeSel);
    basic.append(modeRow);

    const range = psStretchRange(ps.mode);
    numRow(
      basic,
      range.label,
      () => ps.stretch,
      (v) => (ps.stretch = v),
      range.min,
      range.max,
      range.step,
      onChange,
      'PaulStretch stretch',
      ps.mode === 1
        ? 'HyperStretch: up to 1e18 times longer (a sampler note holds until released)'
        : ps.mode === 2
          ? 'Shorten: below 1 makes the sound shorter'
          : 'Stretch: up to 10,000 times longer',
    );
    chkRow(basic, 'Freeze', () => ps.freeze, (v) => (ps.freeze = v), onChange, 'PaulStretch freeze');
    selRow(
      basic,
      'FFT size',
      PS_WINDOW_SIZES.map((n) => String(n)),
      () => Math.max(0, PS_WINDOW_SIZES.indexOf(ps.windowSize as (typeof PS_WINDOW_SIZES)[number])),
      (i) => (ps.windowSize = PS_WINDOW_SIZES[i] ?? 4096),
      onChange,
      'PaulStretch FFT size',
    );
    selRow(basic, 'Window', PS_WINDOWS, () => ps.window, (i) => (ps.window = i), onChange, 'PaulStretch window');
    numRow(
      basic,
      'Onset',
      () => ps.onset,
      (v) => (ps.onset = v),
      0,
      0.999,
      0.01,
      onChange,
      'PaulStretch onset',
      'Onset sensitivity: 0 off; higher keeps attacks',
    );
    box.append(basic);

    const fx = el('details', 'ps-sec');
    fx.open = false;
    fx.append(el('summary', undefined, 'Spectral effects'));
    const fg = el('div', 'ps-grid');
    fx.append(fg);

    chkRow(fg, 'Pitch shift', () => ps.pitchOn, (v) => (ps.pitchOn = v), onChange, 'PaulStretch pitch');
    numRow(fg, 'Pitch', () => ps.pitchCents, (v) => (ps.pitchCents = v), -7200, 7200, 1, onChange, 'PaulStretch pitch', 'cents');
    chkRow(fg, 'Octave mixer', () => ps.octaveOn, (v) => (ps.octaveOn = v), onChange, 'PaulStretch octave');
    PS_OCTAVE_LABELS.forEach((name, i) => {
      numRow(fg, name, () => ps.octave[i] ?? 0, (v) => (ps.octave[i] = v), -4, 4, 0.01, onChange, 'PaulStretch octave');
    });
    chkRow(fg, 'Frequency shift', () => ps.freqShiftOn, (v) => (ps.freqShiftOn = v), onChange, 'PaulStretch freq shift');
    numRow(fg, 'Shift', () => ps.freqShift, (v) => (ps.freqShift = v), -24000, 24000, 1, onChange, 'PaulStretch freq shift', 'Hz');
    chkRow(fg, 'Harmonics', () => ps.harmonicsOn, (v) => (ps.harmonicsOn = v), onChange, 'PaulStretch harmonics');
    numRow(fg, 'Fundamental', () => ps.harmonics.freq, (v) => (ps.harmonics.freq = v), 10, 12000, 1, onChange, 'PaulStretch harmonics', 'Hz');
    numRow(fg, 'Bandwidth', () => ps.harmonics.bandwidth, (v) => (ps.harmonics.bandwidth = v), 0, 4800, 1, onChange, 'PaulStretch harmonics', 'cents');
    numRow(fg, 'Count', () => ps.harmonics.count, (v) => (ps.harmonics.count = Math.round(v)), 1, 100, 1, onChange, 'PaulStretch harmonics');
    chkRow(fg, 'Gaussian peaks', () => ps.harmonics.gauss, (v) => (ps.harmonics.gauss = v), onChange, 'PaulStretch harmonics');
    chkRow(fg, 'Tonal / noise', () => ps.tonalOn, (v) => (ps.tonalOn = v), onChange, 'PaulStretch tonal');
    numRow(fg, 'Preserve', () => ps.tonal.preserve, (v) => (ps.tonal.preserve = v), -2, 2, 0.01, onChange, 'PaulStretch tonal', '>= 0 keeps tonal, < 0 keeps noise');
    numRow(fg, 'Bandwidth', () => ps.tonal.bandwidth, (v) => (ps.tonal.bandwidth = v), 0, 2, 0.01, onChange, 'PaulStretch tonal');
    chkRow(fg, 'Spread', () => ps.spreadOn, (v) => (ps.spreadOn = v), onChange, 'PaulStretch spread');
    numRow(fg, 'Spread', () => ps.spread, (v) => (ps.spread = v), 0, 2, 0.01, onChange, 'PaulStretch spread', 'bandwidth');
    chkRow(fg, 'Filter', () => ps.filterOn, (v) => (ps.filterOn = v), onChange, 'PaulStretch filter');
    numRow(fg, 'Low', () => ps.filter.low, (v) => (ps.filter.low = v), 0, 24000, 1, onChange, 'PaulStretch filter', 'Hz');
    numRow(fg, 'High', () => ps.filter.high, (v) => (ps.filter.high = v), 0, 24000, 1, onChange, 'PaulStretch filter', 'Hz');
    numRow(fg, 'High damp', () => ps.filter.hdamp, (v) => (ps.filter.hdamp = v), 0, 2, 0.01, onChange, 'PaulStretch filter');
    chkRow(fg, 'Stop band', () => ps.filter.stop, (v) => (ps.filter.stop = v), onChange, 'PaulStretch filter');
    chkRow(fg, 'Compressor', () => ps.compOn, (v) => (ps.compOn = v), onChange, 'PaulStretch compressor');
    numRow(fg, 'Power', () => ps.compPower, (v) => (ps.compPower = v), -4, 4, 0.01, onChange, 'PaulStretch compressor');
    box.append(fx);

    const env = el('details', 'ps-sec');
    env.open = false;
    env.append(el('summary', undefined, 'Free envelopes'));
    curveEditor(
      env,
      'Stretch multiplier',
      ps.stretchCurve,
      'x: input position · y: 0.5 = ×1, 0 = ×0.25, 1 = ×4',
      [
        [0, 0.5],
        [1, 0.5],
      ],
      onChange,
    );
    curveEditor(
      env,
      'Free filter',
      ps.freeFilter,
      'x: log frequency 20 Hz–Nyquist · y: 0.5 = 0 dB, edges ±36 dB',
      [
        [0, 0.5],
        [1, 0.5],
      ],
      onChange,
    );
    box.append(env);

    const bb = el('details', 'ps-sec');
    bb.open = false;
    bb.append(el('summary', undefined, 'Binaural beats'));
    const bg = el('div', 'ps-grid');
    bb.append(bg);
    chkRow(bg, 'Binaural beats', () => ps.binauralOn, (v) => (ps.binauralOn = v), onChange, 'PaulStretch binaural');
    selRow(bg, 'Stereo mode', PS_BINAURAL_MODES, () => ps.binauralMode, (i) => (ps.binauralMode = i), onChange, 'PaulStretch binaural');
    numRow(bg, 'Mono mix', () => ps.binauralMono, (v) => (ps.binauralMono = v), 0, 1, 0.01, onChange, 'PaulStretch binaural');
    numRow(bg, 'Beats', () => ps.binauralHz, (v) => (ps.binauralHz = v), 0, 2000, 0.1, onChange, 'PaulStretch binaural', 'Hz, used when the curve is off');
    curveEditor(
      bb,
      'Beat frequency curve',
      ps.binauralCurve,
      'x: input position · y: 0–60 Hz',
      [
        [0, 10 / 60],
        [1, 10 / 60],
      ],
      onChange,
    );
    box.append(bb);
  };

  build();
}
