// The insert chain after an instrument's sound source: a list of devices, in
// order, the way a DAW shows a track. The sound source itself is not in the list
// — it is always first and cannot be moved — so the chain only holds effects.
// Any device can appear more than once, and the chain really is a chain: each
// device's stages run in order after the one before it, except a kijambiya's
// three channels, which are one parallel bank at that place in the chain.
//
// Philtermangler is a real filter stage in the internal synth (type, cutoff and
// resonance), applied per voice after the oscillator's own filter. kijambiya is a
// triple filter gate modeled on Reason's Alligator: three parallel high, band
// and low channels, each with its own response, corner, resonance, amp envelope,
// filter envelope, drive, phaser, delay send, pan and level. They share a
// sixty-four-pattern player, a nine-wave tempo-locked LFO, a global delay, a
// dry/duck/master output stage and three manual gates. Both engines run the
// chain: the host reads it with each note, and its insert plugins are given the
// same stages so its own synth filters too. The chain is inert for an instrument
// whose audio comes from a hosted plugin, because that audio is rendered by the
// plugin and never reaches either engine's filters.
//
// Scopes is a display device: the triggered waveform and an XY figure of left
// against right, with a pad that sets both of their scales.

import type { Instrument } from './song';
import { cutoffValue } from './automation';
import { euclidMask } from './euclid';

export type FxKind = 'filtermangler' | 'kijambiya' | 'sidechain' | 'scopes' | 'lissajous' | 'plugin';

/**
 * The keys a sidechain can follow, as the engine numbers them: an instrument
 * channel's own output, then the four return buses, then the master. A key is
 * read from the block before, so a source either side of it in the tree works.
 */
export const KEY_NONE = -1;
export const KEY_RETURN_BASE = 16;
export const KEY_MASTER = KEY_RETURN_BASE + 4;

/** The key index of one return bus (0..3). */
export function keyOfReturn(index: number): number {
  return KEY_RETURN_BASE + Math.max(0, Math.min(3, index));
}
export type FilterType =
  | 'lowpass'
  | 'bandpass'
  | 'highpass'
  | 'notch'
  | 'peak'
  | 'comb+'
  | 'comb-'
  | 'ladder lowpass'
  | 'ladder highpass';

/** The filter types, in the order both engines number them. Notch and Peak are
 *  the state-variable filter's other two outputs: the band-reject and the bell.
 *  The four after them are the later additions — positive and negative feedback
 *  combs, and the ladder's two slopes — appended so every project written before
 *  them keeps the number it was saved with. */
export const FILTER_TYPES: FilterType[] = [
  'lowpass',
  'bandpass',
  'highpass',
  'notch',
  'peak',
  'comb+',
  'comb-',
  'ladder lowpass',
  'ladder highpass',
];

/** The sweep shapes, in the order both engines number them. */
export const LFO_WAVES: Array<{ name: string }> = [
  { name: 'Sine' },
  { name: 'Triangle' },
  { name: 'Saw up' },
  { name: 'Saw down' },
  { name: 'Square' },
  { name: 'Random' },
  { name: 'Random steps' },
  { name: 'Stairs' },
  { name: 'Pulse train' },
];

/** The clock multipliers a band's own gate can run at, against the device's
 *  step clock: a polyrhythm out of one pattern. */
export const BAND_DIVS: Array<{ label: string; mul: number }> = [
  { label: '½×', mul: 0.5 },
  { label: '1×', mul: 1 },
  { label: '1½×', mul: 1.5 },
  { label: '2×', mul: 2 },
  { label: '3×', mul: 3 },
  { label: '4×', mul: 4 },
];

/** One band of the kijambiya: its own response, place, ring, sweep, level, gate
 *  and amp envelope. Alligator gives each of its three channels exactly this. */
export interface BandSpec {
  type: FilterType;
  cutoff: number;
  res: number;
  /** Sweep depth in octaves at 1.0, either way. */
  mod: number;
  /** Level trim after this stage, so three narrow bands still have weight. */
  gain: number;
  /** The band's own filter switch: off passes the band through ungated by it but
   *  still gated, driven and enveloped. */
  on: boolean;
  /** Keytrack 0..2: how far this band's corner follows the note, so a band can
   *  stay on the same relation to the pitch as it moves. */
  track: number;
  /** Index into `BAND_DIVS`: how fast this band's gate runs against the device
   *  clock, which is what turns three bands into a polyrhythm. */
  div: number;
  /** Pattern length in steps, 1..16: the gate loops over this many steps, so a
   *  three-step pattern repeats inside the bar. */
  len: number;
  /** This band's own offset into the pattern, added to the device's Shift. */
  shift: number;
  /** Distortion into the band. */
  drive: number;
  /** This band's own gate: sixteen steps and how far a closed step drops. */
  steps: number;
  depth: number;
  /** Amplitude envelope, in seconds, run by this band's gate: attack, decay
   *  (0 holds at full, Alligator's infinite decay) and release. */
  envA: number;
  envD: number;
  envR: number;
  /** Where this channel sits in the stereo field, −1 left to 1 right. */
  pan: number;
  /** How much of this channel is sent to the device's delay (0..1). */
  send: number;
  /** How much of the channel's phaser is mixed in (0..1). */
  phaser: number;
  /** The channel's filter envelope: attack, decay and release in seconds, and
   *  how far it moves the corner (octaves at 1.0). Alligator has one per
   *  channel, separate from the amp envelope above. */
  fenvA: number;
  fenvD: number;
  fenvR: number;
  fenvAmt: number;
}

/** The nine hand-named gate figures: sixteen steps each, `true` = open. */
const NAMED_GATE_PATTERNS: Array<{ name: string; steps: boolean[] }> = [
  { name: 'Eighths', steps: [true, false, true, false, true, false, true, false, true, false, true, false, true, false, true, false] },
  { name: 'Offbeat', steps: [false, true, false, true, false, true, false, true, false, true, false, true, false, true, false, true] },
  { name: 'Four-floor', steps: [true, false, false, false, true, false, false, false, true, false, false, false, true, false, false, false] },
  { name: 'Two-four', steps: [true, true, false, false, true, true, false, false, true, true, false, false, true, true, false, false] },
  { name: 'Three+one', steps: [true, true, true, false, true, true, true, false, true, true, true, false, true, true, true, false] },
  { name: 'Six-two', steps: [true, true, true, true, true, true, false, false, true, true, true, true, true, true, false, false] },
  { name: 'Stutter', steps: [true, true, true, true, false, true, true, true, true, true, true, true, false, true, true, true] },
  { name: 'Half bar', steps: [true, true, true, true, true, true, true, true, false, false, false, false, false, false, false, false] },
  { name: 'Gapped', steps: [true, false, true, true, false, true, false, true, true, false, true, false, true, true, false, true] },
];

// Alligator's pattern player has sixty-four slots. The first nine are the named
// figures above; the rest are Euclidean figures across the same sixteen steps,
// skipping any figure whose mask duplicates one already in a slot. The name
// carries the pulses and rotation, so each slot is identifiable and the table
// really has sixty-four different patterns.
const GENERATED_GATE_PATTERNS: Array<{ name: string; steps: boolean[] }> = [];
const seenPatterns = new Set(NAMED_GATE_PATTERNS.map((p) => gateMask(p.steps)));
for (let i = 0; GENERATED_GATE_PATTERNS.length < 55; i++) {
  const pulses = 2 + (i % 7);
  const rotation = (i * 3) % 16;
  const steps = euclidMask(pulses, 16, rotation);
  const mask = gateMask(steps);
  if (mask === 0 || seenPatterns.has(mask)) continue;
  seenPatterns.add(mask);
  GENERATED_GATE_PATTERNS.push({ name: `E ${pulses}/16 · r${rotation}`, steps });
}

/** The gate patterns: sixteen steps each, `true` = open. */
export const GATE_PATTERNS = [...NAMED_GATE_PATTERNS, ...GENERATED_GATE_PATTERNS];

/** A pattern's steps as the 16-bit mask both engines run. */
export function gateMask(steps: readonly boolean[]): number {
  let mask = 0;
  for (let i = 0; i < 16; i++) if (steps[i]) mask |= 1 << i;
  return mask;
}

/** The patterns as masks, which is what a device stores. */
export const GATE_MASKS: number[] = GATE_PATTERNS.map((p) => gateMask(p.steps));

/**
 * What a sweep or a gate can lock to: one cycle per this many beats. Note values
 * rather than Hz, so the movement follows the song when its tempo moves.
 */
export const SYNC_RATES: Array<{ label: string; beats: number }> = [
  { label: '1/1', beats: 4 },
  { label: '1/2', beats: 2 },
  { label: '1/4', beats: 1 },
  { label: '1/8', beats: 0.5 },
  { label: '1/16', beats: 0.25 },
  { label: '1/32', beats: 0.125 },
];

/** A synced rate in Hz: one cycle per `beats` beats of the song. */
export function syncHz(bpm: number, sync: number): number {
  const at = Math.max(0, Math.min(SYNC_RATES.length - 1, Math.round(sync)));
  const beats = SYNC_RATES[at]!.beats;
  return Math.max(20, Math.min(999, bpm)) / 60 / beats;
}

/** The sync value whose rate is nearest a free Hz rate, for old projects. */
export function nearestSync(hz: number, bpm = 96): number {
  let best = 0;
  let bestGap = Infinity;
  for (let i = 0; i < SYNC_RATES.length; i++) {
    const gap = Math.abs(syncHz(bpm, i) - hz);
    if (gap < bestGap) {
      bestGap = gap;
      best = i;
    }
  }
  return best;
}

export interface FxDevice {
  kind: FxKind;
  /** Off keeps the device in the chain but lets the signal past it. */
  on: boolean;
  /**
   * In the signal path. False is not a bypass: the device leaves the chain
   * entirely — no stage of it runs, and a hosted plugin is unloaded from the
   * host, so it costs no CPU and cannot add its latency. The device keeps its
   * place, every one of its settings and the lanes that drive this instrument,
   * so it comes back exactly as it left. Absent means in the path, which is
   * what every project saved before this one was.
   */
  active?: boolean;
  /**
   * The patch a deactivated hosted effect was holding. Captured as it leaves the
   * chain and written back when it returns, so a device parked for a session
   * comes back on its own sound rather than on the plugin's defaults.
   */
  pluginState?: string;
  /** Philtermangler: which response, where it sits and how much it rings. */
  type: FilterType;
  cutoff: number;
  res: number;
  /** Philtermangler: how hard the filter is driven into its soft clip (0..1). */
  drive: number;
  /** Philtermangler: how much of the filtered signal is heard against the dry
   *  one. 1 is the whole filter, 0 lets the note past it. */
  mix: number;
  /** kijambiya: three bands, in the order they are chained. */
  bands: BandSpec[];
  /** kijambiya's pattern player: when off the gates rest unless a manual
   *  trigger is held; when on the band masks run from the shared clock. */
  patternOn: boolean;
  /** Transient manual gate bits (bit 0 = high band, bit 1 = band, bit 2 = low).
   *  A held trigger overrides that channel's pattern and is never saved. */
  manual: number;
  /** kijambiya's output stage: dry level, how hard the gates duck the dry
   *  signal, and the master level. */
  dry: number;
  dryPan: number;
  dryDuck: number;
  master: number;
  /** kijambiya's global phaser clock: rate in Hz and feedback 0..1. Each
   *  channel decides how much phaser it hears with `BandSpec.phaser`. */
  phaserRate: number;
  phaserFb: number;
  /** kijambiya's global delay: sync index (−1 = free `delayTime`), time in
   *  seconds when free, feedback, and the stereo position of the repeats. */
  delaySync: number;
  delayTime: number;
  delayFeedback: number;
  delayPan: number;
  /** Sidechain: which channel, return bus or master it keys from. `KEY_NONE`
   *  is a device switched on but not following anything. */
  key: number;
  /** Sidechain: the level the key has to pass before it ducks (linear), how far
   *  a key 6 dB over it pulls the channel down, and its two times in seconds.
   *  `duckDepth` rather than `depth`, which the gates already own. */
  thresh: number;
  duckDepth: number;
  attack: number;
  release: number;
  /** Philtermangler: keytrack 0..2, how far the corner follows the note. */
  track: number;
  /** Philtermangler's sweep depth, −1..1 (±2 octaves at full). It runs on the
   *  same `sweepSync` / `rate` / `lfoWave` clock the kijambiya's sweep uses. */
  mod: number;
  /** Philtermangler's filter envelope: attack and decay in seconds, sustain
   *  0..1, and how far it moves the corner, −1..1 (±2 octaves at full). */
  envA: number;
  envD: number;
  envS: number;
  envAmt: number;
  /** -1 runs the sweep at `rate` Hz, else one of the sync note values. */
  sweepSync: number;
  rate: number;
  /** 0 = the three bands sweep together, 1 = a third of a cycle apart. */
  spread: number;
  /** The gate as a 16-bit mask, how deep it cuts, and what it locks to. */
  steps: number;
  depth: number;
  gateSync: number;
  /** kijambiya gate: 0 cuts on its step, 1 ramps over ~90 ms like a pump. Kept
   *  for projects saved before the bands had their own amp envelopes, whose
   *  attack it becomes. */
  gateSmooth: number;
  /** kijambiya gate: how far the odd steps sit late, 0 straight to 0.6 shuffle. */
  gateSwing: number;
  /** Pattern offset in steps, ±16, the way Alligator's Shift moves a pattern. */
  gateShift: number;
  /** The sweep's shape: 0 sine, 1 triangle, 2 saw up, 3 saw down, 4 square,
   *  5 stepped random. */
  lfoWave: number;
  /** A hosted effect plugin: what the host loads for this insert. */
  pluginId?: string;
  pluginName?: string;
  /** This insert's own identity, stable across chain moves. Two instances of
   *  the same plugin have the same `pluginId`, so it cannot say which one a
   *  route drives or which slot currently holds which card. */
  uid?: string;
  /** Scopes: how much of the host's window is drawn, and the trace's gain.
   *  Both are what the card's pad sets; a project saved before the pad has
   *  neither and gets the defaults. */
  span?: number;
  traceGain?: number;
  /** Lissajous: where its ink sits on the colour grid — hue across, brightness
   *  up — and how it draws it. A project saved before the device has none of
   *  these and opens on the Phosphor preset. */
  hue?: number;
  level?: number;
  drawMode?: number;
  trail?: number;
  scale?: number;
  swapXY?: boolean;
  /** Lissajous: explicit ink and screen colours (#rrggbb). Missing means the
   *  colour grid for the ink and the theme's pattern background for the screen. */
  fg?: string;
  bg?: string;
  /** Lissajous: show the centre crosshair lines behind the figure. Default true. */
  crosshair?: boolean;
}

/* The scopes' scales. The host analyses a 512-sample window, so the pad's time
   axis runs from that whole window down to a few cycles of a high note. */
export const SCOPE_SPAN_MAX = 512;
export const SCOPE_SPAN_MIN = 16;
export const SCOPE_GAIN_MIN = 0.5;
export const SCOPE_GAIN_MAX = 8;

/** A scopes device's window length in samples. */
export function scopeSpan(dev: FxDevice): number {
  return Math.round(clamp(Number(dev.span), SCOPE_SPAN_MIN, SCOPE_SPAN_MAX, SCOPE_SPAN_MAX));
}

/** A scopes device's vertical gain. */
export function scopeGain(dev: FxDevice): number {
  return clamp(Number(dev.traceGain), SCOPE_GAIN_MIN, SCOPE_GAIN_MAX, 1);
}

export const FX_KINDS: Array<{ kind: FxKind; name: string }> = [
  { kind: 'filtermangler', name: 'Philtermangler' },
  { kind: 'kijambiya', name: 'kijambiya' },
  { kind: 'sidechain', name: 'Sidechain' },
  { kind: 'scopes', name: 'Oscilloscope' },
  { kind: 'lissajous', name: 'Lissajous' },
  { kind: 'plugin', name: 'Plugin…' },
];

export function fxName(kind: FxKind): string {
  return FX_KINDS.find((k) => k.kind === kind)?.name ?? kind;
}

/**
 * The presets sternmull's Oscilloscope 2.0 changes colour and drawing mode with.
 * Each one is a point on its colour grid — hue across, brightness up — plus the
 * way that colour is laid down and how long it stays.
 */
export const LISSAJOUS_PRESETS: Array<{
  name: string;
  values: { hue: number; level: number; drawMode: number; trail: number };
}> = [
  { name: 'Phosphor', values: { hue: 0.34, level: 0.72, drawMode: 2, trail: 0.5 } },
  { name: 'Amber CRT', values: { hue: 0.08, level: 0.74, drawMode: 0, trail: 0.25 } },
  { name: 'Ice', values: { hue: 0.56, level: 0.82, drawMode: 0, trail: 0.04 } },
  { name: 'Neon', values: { hue: 0.85, level: 0.8, drawMode: 2, trail: 0.65 } },
  { name: 'Ember', values: { hue: 0.02, level: 0.76, drawMode: 2, trail: 0.8 } },
  { name: 'Rainbow', values: { hue: 0.5, level: 0.76, drawMode: 3, trail: 0.35 } },
  { name: 'Dots', values: { hue: 0.2, level: 0.7, drawMode: 1, trail: 0.12 } },
  { name: 'Beam', values: { hue: 0.34, level: 0.82, drawMode: 4, trail: 0.58 } },
];

/** A stored #rrggbb colour in lower case, or undefined when it is not valid. */
export function hexColour(value: unknown): string | undefined {
  return typeof value === 'string' && /^#[0-9a-f]{6}$/i.test(value) ? value.toLowerCase() : undefined;
}

/** The fields lissajousFields reads: a device or a raw object from a project. */
export interface LissajousSource {
  hue?: unknown;
  level?: unknown;
  drawMode?: unknown;
  trail?: unknown;
  scale?: unknown;
  swapXY?: unknown;
  fg?: unknown;
  bg?: unknown;
  crosshair?: unknown;
}

export interface LissajousFields {
  hue: number;
  level: number;
  mode: number;
  trail: number;
  scale: number;
  swap: boolean;
  fg?: string;
  bg?: string;
  crosshair: boolean;
}

/** A lissajous device's colour, drawing mode and size, with the defaults a
 *  project saved before the device existed gets. */
export function lissajousFields(dev: LissajousSource): LissajousFields {
  return {
    hue: clamp(Number(dev.hue), 0, 1, LISSAJOUS_PRESETS[0]!.values.hue),
    level: clamp(Number(dev.level), 0, 1, LISSAJOUS_PRESETS[0]!.values.level),
    // Five modes: line, dots, glow, rainbow, beam.
    mode: Math.round(clamp(Number(dev.drawMode), 0, 4, LISSAJOUS_PRESETS[0]!.values.drawMode)),
    trail: clamp(Number(dev.trail), 0, 0.92, LISSAJOUS_PRESETS[0]!.values.trail),
    scale: clamp(Number(dev.scale), 0.2, 3, 1),
    swap: dev.swapXY === true,
    fg: hexColour(dev.fg),
    bg: hexColour(dev.bg),
    crosshair: dev.crosshair !== false,
  };
}

/** A band at its starting settings. */
export function makeBand(cutoff: number, type: FilterType = 'bandpass'): BandSpec {
  return {
    type,
    cutoff,
    res: 0.35,
    mod: 0.5,
    gain: 1.6,
    on: true,
    track: 0,
    div: 1,
    len: 16,
    shift: 0,
    drive: 0,
    steps: GATE_MASKS[1]!,
    depth: 1,
    // 2 ms on, hold, 30 ms off: a band that opens on its step and stays until
    // the gate closes, which is where Alligator starts too.
    envA: 0.002,
    envD: 0,
    envR: 0.03,
    pan: 0,
    send: 0,
    phaser: 0,
    fenvA: 0.002,
    fenvD: 0.25,
    fenvR: 0.12,
    fenvAmt: 0,
  };
}

/** A new device of the given kind, at its starting settings. */
export function makeDevice(kind: FxKind): FxDevice {
  return {
    kind,
    on: true,
    active: true,
    type: 'lowpass',
    cutoff: 1800,
    res: 0.25,
    drive: 0,
    mix: 1,
    track: 0,
    mod: 0,
    envA: 0.005,
    envD: 0.25,
    envS: 0.4,
    envAmt: 0,
    // The three fixed channel responses: high, band and low, in that order,
    // exactly as Alligator labels them. They remain editable, but a new device
    // opens on the Alligator layout rather than on three identical bandpasses.
    bands: [makeBand(180, 'highpass'), makeBand(900, 'bandpass'), makeBand(4200, 'lowpass')],
    patternOn: true,
    manual: 0,
    dry: 0,
    dryPan: 0,
    dryDuck: 0,
    master: 1,
    phaserRate: 0.5,
    phaserFb: 0.3,
    delaySync: 3,
    delayTime: 0.25,
    delayFeedback: 0.3,
    delayPan: 0,
    key: KEY_NONE,
    // −34 dB: a kick or a snare opens it, a pad trailing under it does not.
    thresh: 0.02,
    duckDepth: 0.8,
    attack: 0.004,
    release: 0.12,
    sweepSync: 3,
    rate: 3.2,
    spread: 0.66,
    steps: GATE_MASKS[1]!,
    depth: 1,
    gateSync: 4,
    gateSmooth: 0,
    gateSwing: 0,
    gateShift: 0,
    lfoWave: 0,
    span: SCOPE_SPAN_MAX,
    traceGain: 1,
    ...LISSAJOUS_PRESETS[0]!.values,
    scale: 1,
    swapXY: false,
    crosshair: true,
  };
}

let pluginUidSeq = 0;

/** A new identity for one insert. Only its uniqueness matters: a moved insert
 *  carries it along, and a new instance of the same plugin gets its own. */
function newPluginUid(): string {
  pluginUidSeq += 1;
  return `fx-${Date.now().toString(36)}-${pluginUidSeq.toString(36)}-${Math.random()
    .toString(36)
    .slice(2, 8)}`;
}

/** A chain insert hosting an Audio Unit effect. */
export function makePluginDevice(id: string, name: string): FxDevice {
  return { ...makeDevice('plugin'), pluginId: id, pluginName: name, uid: newPluginUid() };
}

/** What a track starts with: the scopes, so the dock is never empty. */
export function defaultChain(): FxDevice[] {
  return [makeDevice('scopes')];
}

function clamp(value: number, lo: number, hi: number, fallback: number): number {
  if (!Number.isFinite(value)) return fallback;
  return Math.max(lo, Math.min(hi, value));
}

/** Kinds older projects can hold, and what they are called now. */
function migrateKind(kind: unknown): FxKind | null {
  if (kind === 'autofilter') return 'filtermangler';
  // The device this replaced: same place in the chain, same engine stages.
  // Both names are the same device: `alligator` was its first label and
  // `idiamin` the second. A project saved under either opens on kijambiya.
  if (kind === 'alligator' || kind === 'idiamin') return 'kijambiya';
  if (
    kind === 'filtermangler' ||
    kind === 'kijambiya' ||
    kind === 'sidechain' ||
    kind === 'scopes' ||
    kind === 'lissajous' ||
    kind === 'plugin'
  ) {
    return kind;
  }
  return null;
}

/** A band read back from a project, or the fallback it was made with. */
function parseBand(raw: unknown, base: BandSpec): BandSpec {
  if (!raw || typeof raw !== 'object') return { ...base };
  const b = raw as Record<string, unknown>;
  return {
    type: FILTER_TYPES.includes(b.type as FilterType) ? (b.type as FilterType) : base.type,
    cutoff: clamp(Number(b.cutoff), 20, 20000, base.cutoff),
    res: clamp(Number(b.res), 0, 0.97, base.res),
    mod: clamp(Number(b.mod), -1, 1, base.mod),
    gain: clamp(Number(b.gain), 0, 4, base.gain),
    on: b.on !== false,
    track: clamp(Number(b.track), 0, 2, base.track),
    div: Math.round(clamp(Number(b.div), 0, BAND_DIVS.length - 1, base.div)),
    len: Math.round(clamp(Number(b.len), 1, 16, base.len)),
    shift: Math.round(clamp(Number(b.shift), -16, 16, base.shift)),
    drive: clamp(Number(b.drive), 0, 1, base.drive),
    steps: Math.round(clamp(Number(b.steps), 0, 0xffff, base.steps)),
    depth: clamp(Number(b.depth), 0, 1, base.depth),
    envA: clamp(Number(b.envA), 0, 2, base.envA),
    envD: clamp(Number(b.envD), 0, 4, base.envD),
    envR: clamp(Number(b.envR), 0, 4, base.envR),
    pan: clamp(Number(b.pan), -1, 1, base.pan),
    send: clamp(Number(b.send), 0, 1, base.send),
    phaser: clamp(Number(b.phaser), 0, 1, base.phaser),
    fenvA: clamp(Number(b.fenvA), 0, 2, base.fenvA),
    fenvD: clamp(Number(b.fenvD), 0, 4, base.fenvD),
    fenvR: clamp(Number(b.fenvR), 0, 4, base.fenvR),
    fenvAmt: clamp(Number(b.fenvAmt), -1, 1, base.fenvAmt),
  };
}

/**
 * A chain read back from a project file. Unknown kinds are dropped, numbers are
 * clamped, duplicates are kept, and anything that is not an array — an older
 * project, which has no chains at all — starts from the default chain.
 */
export function parseChain(raw: unknown): FxDevice[] {
  if (!Array.isArray(raw)) return defaultChain();
  const chain: FxDevice[] = [];
  for (const item of raw) {
    if (!item || typeof item !== 'object') continue;
    const o = item as Record<string, unknown>;
    const kind = migrateKind(o.kind);
    if (!kind) continue;
    const base = makeDevice(kind);
    const look = lissajousFields(o);
    // The device this came from held one resonance, one sweep depth and three
    // cutoffs; each band takes those numbers, so an old project sounds the same
    // through the new bands.
    const oldBands = Array.isArray(o.bands) ? (o.bands as unknown[]) : null;
    // An eight-step pattern becomes the same pattern twice; `pattern` was an
    // index into that old list.
    const legacyMask = (() => {
      const i = Number(o.pattern);
      const preset = Number.isInteger(i) ? GATE_MASKS[Math.max(0, Math.min(GATE_MASKS.length - 1, i))] : undefined;
      if (preset === undefined) return base.steps;
      return (preset & 0xff) | ((preset & 0xff) << 8);
    })();
    const oldSteps = Math.round(clamp(Number(o.steps), 0, 0xffff, legacyMask));
    const oldDepth = clamp(Number(o.depth), 0, 1, base.depth);
    // Before the bands had gates and envelopes of their own, one gate and one
    // smoothing setting belonged to the device: each band inherits both, the
    // smoothing as its attack.
    const oldSmooth = clamp(Number(o.gateSmooth), 0, 1, 0);
    const legacy = (i: number): BandSpec => {
      const spec = base.bands[i] ?? makeBand(900);
      return {
        type: spec.type,
        cutoff: clamp(Number(o[`cut${i + 1}`]), 20, 20000, spec.cutoff),
        res: clamp(Number(o.res), 0, 0.97, spec.res),
        mod: clamp(Number(o.mod), -1, 1, spec.mod),
        gain: clamp(Number(o.gain), 0, 4, spec.gain),
        on: true,
        track: 0,
        div: 1,
        len: 16,
        shift: 0,
        drive: 0,
        steps: oldSteps,
        depth: oldDepth,
        envA: 0.002 + oldSmooth * oldSmooth * 0.09,
        envD: 0,
        envR: 0.03,
        // Old kijambiya projects had three serial bands; the new device starts
        // them in parallel with the old types and levels untouched.
        pan: 0,
        send: 0,
        phaser: 0,
        fenvA: 0.002,
        fenvD: 0.25,
        fenvR: 0.12,
        fenvAmt: 0,
      };
    };
    const bands = [0, 1, 2].map((i) => parseBand(oldBands?.[i], legacy(i)));
    // A plugin insert with no plugin in it is not a device: it would sit in the
    // chain doing nothing, so it is dropped on the way in.
    const pluginId = typeof o.pluginId === 'string' ? o.pluginId : '';
    if (kind === 'plugin' && !pluginId) continue;
    chain.push({
      kind,
      on: o.on !== false,
      active: o.active !== false,
      pluginId: kind === 'plugin' ? pluginId : undefined,
      pluginName: kind === 'plugin' ? String(o.pluginName ?? '') : undefined,
      // A project saved before inserts had identities gets one on the way in;
      // new routes use it from then on. Old routes fall back to plugin id.
      uid:
        kind === 'plugin'
          ? typeof o.uid === 'string' && o.uid
            ? o.uid
            : newPluginUid()
          : undefined,
      pluginState: typeof o.pluginState === 'string' ? o.pluginState : undefined,
      type: FILTER_TYPES.includes(o.type as FilterType) ? (o.type as FilterType) : base.type,
      cutoff: clamp(Number(o.cutoff), 20, 20000, base.cutoff),
      res: clamp(Number(o.res), 0, 0.97, base.res),
      bands,
      patternOn: o.patternOn !== false,
      // A held manual trigger is performance state, not project state: a saved
      // file always opens with the channels released.
      manual: 0,
      dry: clamp(Number(o.dry), 0, 1, base.dry),
      dryPan: clamp(Number(o.dryPan), -1, 1, base.dryPan),
      dryDuck: clamp(Number(o.dryDuck), 0, 1, base.dryDuck),
      master: clamp(Number(o.master), 0, 1, base.master),
      phaserRate: clamp(Number(o.phaserRate), 0.02, 12, base.phaserRate),
      phaserFb: clamp(Number(o.phaserFb), 0, 0.95, base.phaserFb),
      delaySync: Math.round(clamp(Number(o.delaySync), -1, SYNC_RATES.length - 1, base.delaySync)),
      delayTime: clamp(Number(o.delayTime), 0.001, 2, base.delayTime),
      delayFeedback: clamp(Number(o.delayFeedback), 0, 0.95, base.delayFeedback),
      delayPan: clamp(Number(o.delayPan), -1, 1, base.delayPan),
      key: Math.round(clamp(Number(o.key), KEY_NONE, KEY_MASTER, base.key)),
      thresh: clamp(Number(o.thresh), 0.0005, 1, base.thresh),
      duckDepth: clamp(Number(o.duckDepth), 0, 1, base.duckDepth),
      attack: clamp(Number(o.attack), 0.0002, 2, base.attack),
      release: clamp(Number(o.release), 0.002, 8, base.release),
      sweepSync: Math.round(clamp(Number(o.sweepSync), -1, SYNC_RATES.length - 1, base.sweepSync)),
      rate: clamp(Number(o.rate), 0.05, 40, base.rate),
      spread: clamp(Number(o.spread), 0, 1, base.spread),
      drive: clamp(Number(o.drive), 0, 1, base.drive),
      mix: clamp(Number(o.mix), 0, 1, base.mix),
      track: clamp(Number(o.track), 0, 2, base.track),
      mod: clamp(Number(o.mod), -1, 1, base.mod),
      envA: clamp(Number(o.envA), 0, 2, base.envA),
      envD: clamp(Number(o.envD), 0, 4, base.envD),
      envS: clamp(Number(o.envS), 0, 1, base.envS),
      envAmt: clamp(Number(o.envAmt), -1, 1, base.envAmt),
      steps: oldSteps,
      depth: oldDepth,
      gateSmooth: oldSmooth,
      gateSwing: clamp(Number(o.gateSwing), 0, 0.6, base.gateSwing),
      gateShift: Math.round(clamp(Number(o.gateShift), -16, 16, base.gateShift)),
      lfoWave: Math.round(clamp(Number(o.lfoWave), 0, LFO_WAVES.length - 1, base.lfoWave)),
      gateSync: Math.round(
        clamp(Number(o.gateSync), 0, SYNC_RATES.length - 1, nearestSync(clamp(Number(o.rate), 0.05, 40, 3.2))),
      ),
      // Display-only devices keep their settings across save, load and undo.
      span: clamp(Number(o.span), SCOPE_SPAN_MIN, SCOPE_SPAN_MAX, base.span ?? SCOPE_SPAN_MAX),
      traceGain: clamp(Number(o.traceGain), SCOPE_GAIN_MIN, SCOPE_GAIN_MAX, base.traceGain ?? 1),
      hue: look.hue,
      level: look.level,
      drawMode: look.mode,
      trail: look.trail,
      scale: look.scale,
      swapXY: look.swap,
      fg: look.fg,
      bg: look.bg,
      crosshair: look.crosshair,
    });
  }
  return chain;
}

/** The chain an instrument actually has, without trusting it to exist. */
export function chainOf(inst: Instrument | undefined): FxDevice[] {
  if (!inst) return [];
  if (!Array.isArray(inst.fx)) inst.fx = defaultChain();
  return inst.fx;
}

/** Move one device within the chain. Returns false when it cannot move. */
export function moveDevice<T>(list: T[], from: number, to: number): boolean {
  if (from === to) return false;
  if (from < 0 || from >= list.length) return false;
  if (to < 0 || to >= list.length) return false;
  const [item] = list.splice(from, 1);
  if (item === undefined) return false;
  list.splice(to, 0, item);
  return true;
}

/** One filter stage as both engines run it. */
export interface FilterStage {
  /** 0 lowpass, 1 bandpass, 2 highpass. */
  t: number;
  fc: number;
  res: number;
  /** Sweep depth in octaves at 1.0, its rate in Hz, and its phase offset 0..1. */
  mod: number;
  rate: number;
  ph: number;
  /** Level trim after the stage, so three narrow bands do not vanish. */
  gain: number;
  /** Drive into the stage's own soft clip (0..1), then how wet it is (0..1). */
  drive: number;
  mix: number;
  /** The sweep's shape, as `LFO_WAVES` orders them. */
  wave: number;
  /** A bypassed stage keeps its gate, drive and level but not its filter. */
  bypass: boolean;
  /** Keytrack 0..2: the corner follows the note, 440 Hz being the 1:1 point. */
  track: number;
  /** A filter envelope on the corner, or null for none. */
  env: StageEnv | null;
  /** The band's own gate and amp envelope, or null for a plain stage. */
  gate: StageGate | null;
  /** Parallel group: consecutive stages with the same non-zero group are three
   *  channels of one kijambiya and run side by side. Zero is a serial stage. */
  group: number;
  /** Channel position in the group, −1 left to 1 right. */
  pan: number;
  /** Channel phaser amount, its rate in Hz and feedback 0..1. */
  phaser: number;
  phaserRate: number;
  phaserFb: number;
  /** How much of this channel feeds the device's global delay. */
  send: number;
  /** The bank's output stage, on its first channel: dry level, pan and ducking,
   *  the device master, and the global delay's time/feedback/pan. Keeping these
   *  on the bank means a kijambiya followed by another filter still has its
   *  dry path and master applied where the device sits. */
  bankLead: boolean;
  outDry: number;
  outDryPan: number;
  outDryDuck: number;
  outMaster: number;
  outDelayTime: number;
  outDelayFeedback: number;
  outDelayPan: number;
}

/** A per-note filter envelope: attack, decay, sustain and how far it moves the
 *  corner. The note's own release fades the sound, so it holds at sustain. */
export interface StageEnv {
  a: number;
  d: number;
  s: number;
  /** Release in seconds when the stage's gate closes; 0 holds. */
  r: number;
  /** Sweep in octaves at 1.0, either way. */
  amt: number;
}

/**
 * One band's gate and its amp envelope, with the clock it runs on: Alligator's
 * three gates all follow the device's rate, shuffle and shift, but each has its
 * own pattern, depth and envelope.
 */
export interface StageGate {
  /** Bit `n` set means step `n` is open, for the sixteen steps. */
  steps: number;
  /** How far a closed step drops, 0..1. */
  depth: number;
  /** Steps a second. */
  rate: number;
  /** How far the odd steps sit late, as a fraction of a step. */
  swing: number;
  /** Pattern offset in steps. */
  shift: number;
  /** Steps in the pattern, 1..16: the gate loops over this many. */
  len: number;
  /** Attack, decay (0 holds at full) and release, in seconds. */
  a: number;
  d: number;
  r: number;
}

/** The kijambiya's amplitude gate: sixteen steps at `rate` steps a second. */
export interface FilterGate {
  rate: number;
  depth: number;
  /** Bit `n` set means step `n` is open, for the sixteen steps. */
  steps: number;
  /** How soft a step edge is (0 hard 1.5 ms, 1 a ~90 ms ramp). */
  smooth: number;
  /** How far the odd steps sit late, as a fraction of a step. */
  swing: number;
}

export interface FilterChain {
  stages: FilterStage[];
  gate: FilterGate | null;
  /**
   * The chain's sidechain duck, when it has one switched on. It rides on the
   * chain rather than on a stage because it ducks the whole channel, not one
   * filter's pass through one voice; a chain carries at most one.
   */
  duck: DuckSpec | null;
}

/** What a sidechain device contributes to its chain. */
export interface DuckSpec {
  /** Index into the engine's key table: a channel, a return bus, or the master. */
  key: number;
  /** The level the key has to pass before the duck starts, linear 0..1. */
  threshold: number;
  /** How far a key 6 dB over the threshold pulls the channel down, 0..1. */
  depth: number;
  attack: number;
  release: number;
}

/**
 * A return bus's single filter, in the shape both engines read for a chain. The
 * type is the same order as the devices' (lowpass, bandpass, highpass, notch,
 * peak, combs and ladders), so a send can be a notched or bandpassed copy of the
 * song — or a combed one.
 */
export function returnChain(type: FilterType, cutoff: number, res: number): FilterChain {
  return {
    stages: [
      {
        t: Math.max(0, FILTER_TYPES.indexOf(type)),
        fc: Math.max(20, Math.min(20000, cutoff)),
        res: Math.max(0, Math.min(0.97, res)),
        mod: 0,
        rate: 0,
        ph: 0,
        gain: 1,
        drive: 0,
        mix: 1,
        wave: 0,
        bypass: false,
        track: 0,
        env: null,
        gate: null,
        group: 0,
        pan: 0,
        phaser: 0,
        phaserRate: 0,
        phaserFb: 0,
        send: 0,
        bankLead: false,
        outDry: 0,
        outDryPan: 0,
        outDryDuck: 0,
        outMaster: 1,
        outDelayTime: 0,
        outDelayFeedback: 0,
        outDelayPan: 0,
      },
    ],
    gate: null,
    duck: null,
  };
}

/** How many stages a chain may stack; past this the CPU cost is not worth it. */
const MAX_STAGES = 8;


/** Where the pad's axes sit for this instrument, or null without a filter. */
export interface PadPosition {
  cutoff: number;
  res: number;
}

/** The Philtermangler whose pad is on screen: the first one in the chain. */
export function firstFilter(inst: Instrument | undefined): FxDevice | null {
  return chainOf(inst).find((d) => d.kind === 'filtermangler') ?? null;
}

/**
 * The chain the engine should run for this instrument, in order: every enabled
 * device's stages, the first enabled gate, and the first sidechain pointed at a
 * key. A deactivated device is left out entirely — the same answer as a chain
 * that never had it. Null when nothing in the chain reaches the audio path.
 *
 * `pad` moves the first Philtermangler: that is how an automated pad reaches a
 * note and a note already sounding, without touching the stored knobs.
 */
export function filterChain(
  inst: Instrument | undefined,
  pad?: PadPosition | null,
  bpm = 96,
): FilterChain | null {
  const stages: FilterStage[] = [];
  let gate: FilterGate | null = null;
  let duck: DuckSpec | null = null;
  // A parallel bank is a run of adjacent stages with the same non-zero group.
  // The counter keeps two kijambiya devices from merging into one bank.
  let groupSeq = 0;
  let padTaken = !pad;
  for (const device of chainOf(inst)) {
    // A deactivated device is not in the chain at all: no stage of it is built,
    // so nothing of it runs on the audio thread.
    if (device.active === false) continue;
    if (!device.on) continue;
    if (device.kind === 'sidechain') {
      // One duck per chain: the first sidechain switched on and pointed at a key
      // is the one that counts, which is also why its place in the chain does
      // not change what it does. A device with no key is armed but inert.
      if (!duck && device.key >= 0) {
        duck = {
          key: Math.round(device.key),
          threshold: device.thresh,
          depth: device.duckDepth,
          attack: device.attack,
          release: device.release,
        };
      }
      continue;
    }
    if (device.kind === 'filtermangler') {
      const at = padTaken ? device : pad!;
      padTaken = true;
      stages.push({
        t: Math.max(0, FILTER_TYPES.indexOf(device.type)),
        fc: at.cutoff,
        res: at.res,
        // The same sweep and clock as the kijambiya's, on the one filter.
        mod: device.mod,
        rate: device.sweepSync < 0 ? device.rate : syncHz(bpm, device.sweepSync),
        ph: 0,
        gain: 1,
        drive: device.drive,
        mix: device.mix,
        wave: Math.max(0, Math.min(LFO_WAVES.length - 1, Math.round(device.lfoWave))),
        bypass: false,
        track: device.track,
        env: { a: device.envA, d: device.envD, s: device.envS, r: 0, amt: device.envAmt },
        gate: null,
        group: 0,
        pan: 0,
        phaser: 0,
        phaserRate: 0,
        phaserFb: 0,
        send: 0,
        bankLead: false,
        outDry: 0,
        outDryPan: 0,
        outDryDuck: 0,
        outMaster: 1,
        outDelayTime: 0,
        outDelayFeedback: 0,
        outDelayPan: 0,
      });
    } else if (device.kind === 'kijambiya') {
      // The three channels run side by side: same input, three responses, then
      // summed with their pan, level and effects. The group id is what tells
      // both engines to run these stages as a bank rather than in series.
      // Never keep a bank's first stage without its other two: a sliced bank is
      // not a thinner kijambiya, it is the wrong device. Drop the whole device
      // rather than cut a channel.
      if (stages.length + 3 > MAX_STAGES) break;
      const rate = device.sweepSync < 0 ? device.rate : syncHz(bpm, device.sweepSync);
      const gateRate = syncHz(bpm, device.gateSync);
      const group = ++groupSeq;
      const manual = Math.max(0, Math.min(7, Math.round(Number(device.manual) || 0)));
      const patternOn = device.patternOn !== false;
      // The output stage belongs to this bank, so it is applied after these
      // three channels and before whatever device follows them.
      const hasSend = device.bands.some((b) => b.send > 0);
      const delay = hasSend
        ? device.delaySync < 0
          ? Math.max(0.001, Math.min(2, device.delayTime))
          : Math.max(
              0.001,
              Math.min(2, (SYNC_RATES[device.delaySync]?.beats ?? 0.25) * (60 / Math.max(20, bpm))),
            )
        : 0;
      device.bands.forEach((band, i) => {
        const held = (manual & (1 << i)) !== 0;
        const steps = held ? 0xffff : patternOn ? band.steps & 0xffff : 0;
        stages.push({
          t: Math.max(0, FILTER_TYPES.indexOf(band.type)),
          fc: band.cutoff,
          res: band.res,
          mod: band.mod,
          rate,
          ph: (i * device.spread) / 3,
          gain: band.gain,
          drive: band.drive,
          mix: 1,
          wave: Math.max(0, Math.min(LFO_WAVES.length - 1, Math.round(device.lfoWave))),
          bypass: !band.on,
          track: band.track,
          env: {
            a: band.fenvA,
            d: band.fenvD,
            s: 0,
            r: band.fenvR,
            amt: band.fenvAmt,
          },
          // Each band has its own gate and envelope, as Alligator's three
          // channels do; they share the clock, the shuffle and the shift.
          gate: {
            steps,
            depth: band.depth,
            // The band's own clock multiplier, so one pattern can run at four
            // speeds across three bands.
            rate: gateRate * (BAND_DIVS[band.div]?.mul ?? 1),
            swing: device.gateSwing,
            shift: device.gateShift + band.shift,
            len: Math.max(1, Math.min(16, Math.round(band.len))),
            a: band.envA,
            d: band.envD,
            r: band.envR,
          },
          group,
          pan: band.pan,
          phaser: band.phaser,
          phaserRate: device.phaserRate,
          phaserFb: device.phaserFb,
          send: band.send,
          bankLead: i === 0,
          outDry: i === 0 ? device.dry : 0,
          outDryPan: i === 0 ? device.dryPan : 0,
          outDryDuck: i === 0 ? device.dryDuck : 0,
          outMaster: i === 0 ? device.master : 1,
          outDelayTime: i === 0 ? delay : 0,
          outDelayFeedback: i === 0 ? device.delayFeedback : 0,
          outDelayPan: i === 0 ? device.delayPan : 0,
        });
      });
    }
    if (stages.length >= MAX_STAGES) break;
  }
  if (stages.length === 0 && !gate && !duck) return null;
  return {
    stages: stages.slice(0, MAX_STAGES),
    gate,
    duck,
  };
}

/**
 * The magnitude of one filter at `hz`, for drawing the pad's curve: a two-pole
 * response with the resonance raising Q at the corner. The comb and ladder
 * shapes are drawn as their own responses rather than forced into that one.
 * It is a picture, not the DSP — both engines still run their own — but it moves
 * the way the ear does.
 */
export function filterMagnitude(
  type: FilterType,
  cutoff: number,
  res: number,
  hz: number,
): number {
  const r = Math.max(1e-4, hz) / Math.max(20, cutoff);
  const level = Math.max(0, Math.min(0.97, res));
  // A comb's teeth sit at multiples of its frequency; feedback decides how deep
  // the gaps between them are. The delay is 1/cutoff, so hz/cutoff is the phase
  // around that delay in cycles.
  if (type === 'comb+' || type === 'comb-') {
    const g = level;
    const cycle = Math.cos(2 * Math.PI * r);
    const sign = type === 'comb+' ? -2 * g : 2 * g;
    return 1 / Math.sqrt(1 + g * g + sign * cycle);
  }
  // A four-pole ladder falls at 24 dB/oct: the lowpass denominator is 1 + r^8,
  // and its highpass is the same slope with the numerator turned around. The
  // resonance lifts the corner as it does on the ladder itself.
  if (type === 'ladder lowpass' || type === 'ladder highpass') {
    const r4 = r * r * r * r;
    const bump = 1 + level * 8 * Math.exp(-(Math.log2(Math.max(1e-6, r)) ** 2) / 0.08);
    const den = Math.sqrt(1 + r4 * r4) || 1e-6;
    return (type === 'ladder highpass' ? r4 : 1) * bump / den;
  }
  const q = 0.6 + level * 18;
  const a = 1 - r * r;
  const b = r / q;
  const den = Math.sqrt(a * a + b * b) || 1e-6;
  if (type === 'highpass') return (r * r) / den;
  if (type === 'bandpass') return b / den;
  // The band-reject is the lowpass's own numerator reversed, and the bell is
  // unity plus the band: the other two ways this filter answers a corner.
  if (type === 'notch') return Math.abs(a) / den;
  if (type === 'peak') return 1 + b / den;
  return 1 / den;
}

/** The pad's x axis in Hz, for its gridlines and labels. */
export const PAD_MIN_HZ = 30;
export const PAD_MAX_HZ = 20000;

/** A frequency's place across the pad, 0..1, log as the axis is. */
export function padXOf(hz: number): number {
  return cutoffValue(hz);
}
