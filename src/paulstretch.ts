/**
 * PaulStretch settings, shared by zones (the sampler's instrument settings) and
 * clips. The native host runs the spectral engine; these types are only the
 * shape that travels to it and that the project file keeps.
 */
export interface PsCurve {
  enabled: boolean;
  /** 0..1, how much the curve is smoothed between points. */
  smooth: number;
  /** false linear, true cosine between points. */
  cosine: boolean;
  /** x and y in 0..1; y means something different for each curve. */
  points: [number, number][];
}

export interface PaulStretch {
  /** Stretch ratio: 1 = input rate, >1 stretches, <1 shortens. */
  stretch: number;
  /** 0 Stretch, 1 HyperStretch, 2 Shorten. */
  mode: number;
  /** Half the FFT size, in samples. */
  windowSize: number;
  /** 0 Rectangular, 1 Hamming, 2 Hann, 3 Blackman, 4 Blackman-Harris. */
  window: number;
  onset: number;
  freeze: boolean;
  pitchOn: boolean;
  pitchCents: number;
  octaveOn: boolean;
  /** Levels at -2, -1, 0, +1, +1.5 and +2 octaves. */
  octave: number[];
  freqShiftOn: boolean;
  freqShift: number;
  harmonicsOn: boolean;
  harmonics: { freq: number; bandwidth: number; count: number; gauss: boolean };
  tonalOn: boolean;
  tonal: { preserve: number; bandwidth: number };
  spreadOn: boolean;
  spread: number;
  filterOn: boolean;
  filter: { low: number; high: number; hdamp: number; stop: boolean };
  compOn: boolean;
  compPower: number;
  /** y 0..1 maps to -36..+36 dB over log frequency 20 Hz..Nyquist. */
  freeFilter: PsCurve;
  /** Stretch multiplier over input position; y 0.5 is x1, 0 is x0.25, 1 is x4. */
  stretchCurve: PsCurve;
  binauralOn: boolean;
  /** 0 Left/Right, 1 Right/Left, 2 Symmetric. */
  binauralMode: number;
  binauralMono: number;
  /** Beat frequency in Hz when the curve is off. */
  binauralHz: number;
  /** Beat frequency over input position; y 0..1 maps to 0..60 Hz. */
  binauralCurve: PsCurve;
}

export const PS_WINDOWS = [
  'Rectangular',
  'Hamming',
  'Hann',
  'Blackman',
  'Blackman-Harris',
] as const;

export const PS_WINDOW_SIZES = [64, 128, 256, 512, 1024, 2048, 4096, 8192, 16384, 32768] as const;

export const PS_MODES = ['Stretch', 'HyperStretch', 'Shorten'] as const;

export const PS_OCTAVE_LABELS = ['−2 oct', '−1 oct', '0', '+1 oct', '+1½ oct', '+2 oct'] as const;

export const PS_BINAURAL_MODES = ['Left/Right', 'Right/Left', 'Symmetric'] as const;

function curve(enabled: boolean, points: [number, number][]): PsCurve {
  return { enabled, smooth: 0, cosine: false, points };
}

export function defaultPaulStretch(): PaulStretch {
  return {
    stretch: 8,
    mode: 0,
    windowSize: 4096,
    window: 2,
    onset: 0,
    freeze: false,
    pitchOn: false,
    pitchCents: 0,
    octaveOn: false,
    octave: [0, 0, 1, 0, 0, 0],
    freqShiftOn: false,
    freqShift: 0,
    harmonicsOn: false,
    harmonics: { freq: 100, bandwidth: 20, count: 1, gauss: false },
    tonalOn: false,
    tonal: { preserve: 0, bandwidth: 0.5 },
    spreadOn: false,
    spread: 0.5,
    filterOn: false,
    filter: { low: 20, high: 20000, hdamp: 0, stop: false },
    compOn: false,
    compPower: 0.5,
    freeFilter: curve(false, [
      [0, 0.5],
      [1, 0.5],
    ]),
    stretchCurve: curve(false, [
      [0, 0.5],
      [1, 0.5],
    ]),
    binauralOn: false,
    binauralMode: 0,
    binauralMono: 0.5,
    binauralHz: 10,
    binauralCurve: curve(false, [
      [0, 10 / 60],
      [1, 10 / 60],
    ]),
  };
}

/** The range a mode offers for the Stretch amount. */
export function psStretchRange(mode: number): { min: number; max: number; step: number; label: string } {
  if (mode === 2) return { min: 0.01, max: 1, step: 0.01, label: 'Input length' };
  if (mode === 1) return { min: 1, max: 1e18, step: 1, label: 'Times longer' };
  return { min: 1, max: 10000, step: 0.1, label: 'Times longer' };
}

function num(v: unknown, lo: number, hi: number, fallback: number): number {
  const n = Number(v);
  if (!Number.isFinite(n)) return fallback;
  return Math.max(lo, Math.min(hi, n));
}

function clampCurve(raw: unknown, fallbackY: number): PsCurve {
  const d = curve(false, [
    [0, fallbackY],
    [1, fallbackY],
  ]);
  if (!raw || typeof raw !== 'object') return d;
  const v = raw as Partial<PsCurve>;
  d.enabled = !!v.enabled;
  d.smooth = num(v.smooth, 0, 1, 0);
  d.cosine = !!v.cosine;
  if (Array.isArray(v.points)) {
    const pts: [number, number][] = [];
    for (const p of v.points.slice(0, 64)) {
      if (!Array.isArray(p) || p.length < 2) continue;
      const x = Number(p[0]);
      const y = Number(p[1]);
      if (Number.isFinite(x) && Number.isFinite(y)) pts.push([num(x, 0, 1, 0), num(y, 0, 1, 0.5)]);
    }
    if (pts.length) d.points = pts;
  }
  return d;
}

/**
 * Whatever a project file (or a partial edit) holds, as complete settings.
 * Missing fields fall back to the PaulStretch GUI's starting values.
 */
export function normalisePaulStretch(raw: unknown): PaulStretch {
  const d = defaultPaulStretch();
  if (!raw || typeof raw !== 'object') return d;
  const v = raw as Partial<PaulStretch> & Record<string, unknown>;
  d.mode = Math.round(num(v.mode, 0, 2, d.mode));
  const range = psStretchRange(d.mode);
  d.stretch = num(v.stretch, range.min, range.max, d.mode === 2 ? 0.5 : 8);
  const ws = Math.round(Math.log2(num(v.windowSize, 64, 32768, d.windowSize)));
  d.windowSize = Math.pow(2, Math.max(6, Math.min(15, ws)));
  d.window = Math.round(num(v.window, 0, 4, d.window));
  d.onset = num(v.onset, 0, 0.999, d.onset);
  d.freeze = !!v.freeze;
  d.pitchOn = !!v.pitchOn;
  d.pitchCents = num(v.pitchCents, -7200, 7200, d.pitchCents);
  d.octaveOn = !!v.octaveOn;
  const oct = Array.isArray(v.octave) ? v.octave : [];
  d.octave = d.octave.map((fallback, i) => num(oct[i], -4, 4, fallback));
  d.freqShiftOn = !!v.freqShiftOn;
  d.freqShift = num(v.freqShift, -24000, 24000, d.freqShift);
  d.harmonicsOn = !!v.harmonicsOn;
  const h = (v.harmonics ?? {}) as Partial<PaulStretch['harmonics']>;
  d.harmonics = {
    freq: num(h.freq, 10, 12000, d.harmonics.freq),
    bandwidth: num(h.bandwidth, 0, 4800, d.harmonics.bandwidth),
    count: Math.round(num(h.count, 1, 100, d.harmonics.count)),
    gauss: !!h.gauss,
  };
  d.tonalOn = !!v.tonalOn;
  const t = (v.tonal ?? {}) as Partial<PaulStretch['tonal']>;
  d.tonal = {
    preserve: num(t.preserve, -2, 2, d.tonal.preserve),
    bandwidth: num(t.bandwidth, 0, 2, d.tonal.bandwidth),
  };
  d.spreadOn = !!v.spreadOn;
  d.spread = num(v.spread, 0, 2, d.spread);
  d.filterOn = !!v.filterOn;
  const f = (v.filter ?? {}) as Partial<PaulStretch['filter']>;
  d.filter = {
    low: num(f.low, 0, 24000, d.filter.low),
    high: num(f.high, 0, 24000, d.filter.high),
    hdamp: num(f.hdamp, 0, 2, d.filter.hdamp),
    stop: !!f.stop,
  };
  d.compOn = !!v.compOn;
  d.compPower = num(v.compPower, -4, 4, d.compPower);
  d.freeFilter = clampCurve(v.freeFilter, 0.5);
  d.stretchCurve = clampCurve(v.stretchCurve, 0.5);
  d.binauralOn = !!v.binauralOn;
  d.binauralMode = Math.round(num(v.binauralMode, 0, 2, d.binauralMode));
  d.binauralMono = num(v.binauralMono, 0, 1, d.binauralMono);
  d.binauralHz = num(v.binauralHz, 0, 2000, d.binauralHz);
  d.binauralCurve = clampCurve(v.binauralCurve, 10 / 60);
  return d;
}

/** A copy safe to edit without touching the song's stored settings. */
export function clonePaulStretch(ps: PaulStretch): PaulStretch {
  return normalisePaulStretch(JSON.parse(JSON.stringify(ps)) as unknown);
}
