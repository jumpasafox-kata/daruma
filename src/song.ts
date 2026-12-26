import type { AutoCurve } from './automation';
import { defaultChain, type FilterType, type FxDevice } from './fx';
import { C0_HZ, edoTuning, type Tuning } from './tuning';
import type { PaulStretch } from './paulstretch';

/** Note sentinels stored in cell.note. */
export const NOTE_OFF = -1;
export const NOTE_CUT = -2;

export interface Cell {
  /** Integer degree in the song tuning, or NOTE_OFF / NOTE_CUT, or null. */
  note: number | null;
  /**
   * The cell's other notes, as degrees: a chord on one track instead of one note
   * per track. `note` stays the cell's first voice, so a mono track and every
   * song written before this read exactly as they did. Never holds a sentinel.
   */
  chord?: number[];
  /** How many tracks a monophonic chord writer filled, including this one. */
  voiceSpan?: number;
  inst: number | null;
  /** 0..64 */
  vol: number | null;
  /** Effect command 0–1F with a byte argument; G–V draw as letters. */
  fx: { cmd: number; val: number } | null;
  /**
   * Micro-time, in ticks from the start of the row. A row is `song.speed`
   * ticks long, so a value below speed moves the attack inside its row without
   * moving the row itself. Omitted is exactly on the row, which is what every
   * song written before this field is.
   */
  at?: number;
  /**
   * The note's gate in ticks, when it is shorter (or longer) than the track's
   * next event. Omitted keeps the tracker rule: the note runs until the next
   * note, off or cut on its track.
   */
  len?: number;
  /**
   * A note duplicator: extra attacks of this cell's notes, each with its own
   * delay, chance, level and pitch offset. The first attack is the cell itself.
   */
  dup?: NoteDuplicate;
}

/** A repeat stack written by the note duplicator. Times are ticks. */
export interface NoteDuplicate {
  /** Extra attacks after the cell's own note, 0..8. */
  count: number;
  /** Ticks between attacks. */
  time: number;
  /** Probability each extra attack fires, 0..1. */
  chance: number;
  /** Level of each extra attack, 0..1 (the first attack keeps the cell volume). */
  vel: number;
  /** Pitch offset per attack, in degrees. */
  pitch: number;
}

export interface Pattern {
  name: string;
  lines: number;
  /** rows[line][track] */
  rows: Cell[][];
  /** Curves drawn in the automation lane, one per instrument and target. */
  automation?: AutoCurve[];
}

export interface Track {
  name: string;
  /** A note-route destination from the patch graph: when set, this track's
   *  notes play that instrument instead of the cell's instrument column. */
  inst?: number;
  /** Editor hint for a track that starts on an instrument; cells still choose
   *  their own instrument column. */
  defaultInst?: number;
  /** 0..0.75 delay of every odd row, overriding the song's global swing. */
  swing?: number;
  /** How many notes this track sounds at once: 1 is a classic tracker track,
   *  2..MAX_VOICES let one cell hold a chord. Absent means 1. */
  voices?: number;
  gain: number;
  pan: number;
  mute: boolean;
  solo: boolean;
  /** Stays audible when another track is soloed: Ardour's solo-safe. */
  soloSafe?: boolean;
  /** Which VCA scales this track's fader, or null for none. */
  vca?: number | null;
  /** Post-fader send level into each return bus, by return number, 0..1. */
  sends?: number[];
  /** The committed audio for this track, when it is frozen. */
  freeze?: TrackFreeze;
}

/** A track committed to audio: where its clip lives and how to undo the freeze. */
export interface TrackFreeze {
  /** Empty audio lane that holds the whole-song clip. */
  lane: number;
  sampleId: string;
  /** The clean sampler instrument the clip plays through. */
  instrument: number;
  row: number;
  rows: number;
  laneGain: number;
  laneMute: boolean;
  wasMuted: boolean;
  /** Instruments this track had to itself while frozen; their gain is zeroed
   *  so a hosted plugin or insert chain stops costing CPU until unfreeze. */
  suspended?: Array<{ instrument: number; gain: number }>;
}

/** How many return buses and VCA groups a song has. */
export const MAX_RETURN = 4;
export const MAX_VCA = 4;

/**
 * A return bus: the summed sends of every track, through one filter and panned
 * back into the mix — a parallel path for the song.
 */
export interface ReturnBus {
  name: string;
  gain: number;
  pan: number;
  type: FilterType;
  cutoff: number;
  res: number;
}

/** A VCA group: a fader that scales the faders of the tracks assigned to it. */
export interface Vca {
  name: string;
  gain: number;
}

/**
 * The gate both engines use for a track: a mute wins, and when anything is
 * soloed only the soloed tracks (and the solo-safe ones) are heard.
 */
export function trackAudible(track: Track, anySolo: boolean): boolean {
  // A frozen source never plays its notes beside the clip that replaced them,
  // even if its mute button was toggled after the freeze.
  if (track.freeze || track.mute) return false;
  return anySolo ? Boolean(track.solo || track.soloSafe) : true;
}

/**
 * A frozen lane follows the source track's solo state, but not the mute the
 * freeze itself placed on the source. Its saved mute is the one that counts.
 */
export function frozenLaneAudible(track: Track, anySolo: boolean): boolean {
  const muted = track.freeze ? track.freeze.wasMuted : track.mute;
  if (muted) return false;
  return anySolo ? Boolean(track.solo || track.soloSafe) : true;
}

export type Wave = 'sine' | 'saw' | 'square' | 'triangle' | 'pulse' | 'noise' | 'fm' | 'super';

/**
 * A recorded sound, held once for the whole song and referenced by zones. The
 * audio is Float32 per channel: one array for mono, two for stereo.
 */
export interface SampleData {
  name: string;
  /** Frames per second it was recorded at; playback resamples from this. */
  rate: number;
  pcm: Float32Array[];
}

/** One key range of an instrument: the sample that sounds for degrees lo..hi. */
export interface Zone {
  sampleId: string;
  /** Lowest and highest degree this zone answers, inclusive. */
  lo: number;
  hi: number;
  /** The degree at which the sample plays back at its recorded pitch. */
  root: number;
  /** Silent, without losing its place: a muted zone is skipped when a note looks
   *  for its sample, so the note falls through to the next zone over it — or to
   *  silence. Nothing is deleted and its gain stays where it was. */
  mute: boolean;
  /** Level trim in dB, read when a note starts. */
  gain: number;
  /** Fine tune in cents, added to the playback ratio, so a zone can be beaten
   *  into tune against the others. */
  tune: number;
  /** The velocities this zone answers, 0..127. Two zones over the same degrees
   *  with different ranges are how a soft layer and a hard layer are stacked. */
  velLo: number;
  velHi: number;
  /** The first frame played, and one past the last (0 = the file's end). A
   *  window, not a bake: a lane, a command byte or the sample's own LFO can move
   *  either edge while the note is sounding. */
  start: number;
  end: number;
  /** Loop points in frames of the sample; ignored unless `on`. */
  loop: { on: boolean; start: number; end: number };
  /** PaulStretch settings for notes that land on this zone; absent is the
   *  ordinary sample read head. */
  ps?: PaulStretch;
}

/** A sample window's own LFO: the instrument-wide scan over start, end or the
 *  loop. Stored on the instrument, because it applies to whichever zone a note
 *  lands on. */
export interface SmpLfo {
  /** 0..7, as `LFO_WAVES` orders them. */
  wave: number;
  /** Cycles per second. */
  rate: number;
  /** Travel, 0..1 of the buffer, either side of the edge it moves. */
  depth: number;
  /** 0 start, 1 end, 2 loop start, 3 loop end, 4 the whole window. */
  dest: number;
}

/** The window's LFO destinations, as the card lists them. */
export const SMP_LFO_DESTS = ['Start', 'End', 'Loop in', 'Loop out', 'Window'] as const;

export function defaultSmpLfo(): SmpLfo {
  return { wave: 0, rate: 0.5, depth: 0.25, dest: 4 };
}

/** A stereo or mono audio lane on the linear timeline. */
export interface AudioTrack {
  name: string;
  gain: number;
  mute: boolean;
  /** Set on a lane that carries a frozen track, so solo follows the source. */
  freezeOf?: number;
  /** Absolute rows: recording only lands between these when punch is on. */
  punch: boolean;
  punchIn: number;
  punchOut: number;
}

/**
 * A clip on the linear timeline: a recorded sample placed at a row of the song,
 * independent of any track or pattern cell. It sounds through the instrument
 * whose zone names the sample, so a clip is mixed, panned and filtered exactly
 * like that instrument. The optional fields are the audio-seqtrack controls;
 * absent values reproduce the first clip implementation exactly.
 */
export interface AudioClip {
  /** The id of a sample in `song.samples`. */
  sampleId: string;
  /** The first row it sounds, counted from the top of the order. */
  row: number;
  /** How many rows it sounds for. */
  rows: number;
  /** 0..1 level on top of the zone's own trim. */
  gain: number;
  /** Audio lane index; 0 is the original clip lane. */
  track?: number;
  /** Rows trimmed from the head of the sample. */
  offset?: number;
  /** Fade-in and fade-out lengths, in rows. */
  fadeIn?: number;
  fadeOut?: number;
  /** Edge crossfade length, in rows, when this clip overlaps the other lane. */
  crossfade?: number;
  /** Pitch offset in cents (a sampler-rate change, not a transpose). */
  pitch?: number;
  /** Playback stretch, 1 = the recorded rate. */
  stretch?: number;
  /** Resample keeps the tape relationship; granular exposes the grain cloud;
   *  paulstretch runs the clip through the spectral stretcher. */
  mode?: 'resample' | 'granular' | 'paulstretch';
  /** Grain length in ms for the granular mode. */
  grain?: number;
  /** PaulStretch settings for the clip; used when mode is paulstretch. */
  ps?: PaulStretch;
}

/** The instrument and degree a clip plays at: the first unmuted zone naming its
 *  sample. Null when nothing in the song can play it. */
export function clipVoice(song: Song, clip: AudioClip): { inst: number; root: number } | null {
  for (let i = 0; i < song.instruments.length; i++) {
    const zone = song.instruments[i]?.zones?.find((z) => z.sampleId === clip.sampleId && !z.mute);
    if (zone) return { inst: i, root: zone.root };
  }
  return null;
}

/** Every row the order plays, in total: the timeline's length. */
export function songRows(song: Song): number {
  let at = 0;
  for (const index of song.order) {
    const pat = song.patterns[index];
    at += Math.max(1, pat?.lines ?? 64);
  }
  return at;
}

/** Where one order slot starts, in rows from the top. */
export function orderStartRow(song: Song, order: number): number {
  let at = 0;
  for (let i = 0; i < order && i < song.order.length; i++) {
    const pat = song.patterns[song.order[i]!];
    at += Math.max(1, pat?.lines ?? 64);
  }
  return at;
}

/** The five modulator slots every instrument has, in matrix order. */
export const MOD_SOURCES = ['LFO 1', 'LFO 2', 'Envelope', 'Random', 'Velocity'] as const;

/**
 * What a route can move, in the host's wire order. Keep in step with the `MOD_*`
 * constants in `native/src/synth.rs`: the index is what crosses the socket.
 */
export const MOD_DESTS = [
  'Filter cutoff',
  'Filter resonance',
  'Level',
  'Send A',
  'Send B',
  'Send C',
  'Send D',
  'Sample start',
  'Sample end',
  'LFO 2 rate',
  'Harmonics',
  'Timbre',
  'Morph',
  'Vector shape 1',
  'Vector shape 2',
  'Vector shape 3',
  'Vector shape 4',
  'Vector shape 5',
  'Vector shape 6',
  'Plugin parameter',
] as const;

/** The first of the six vector-shape destination slots. The labels in the
 *  matrix follow the loaded figure's own controls; these indices are the wire
 *  order and never move. */
export const MOD_VECTOR_SHAPE = 13;
/** The plugin-parameter destination. Its route also carries the target
 *  parameter, which is why it is one destination rather than one per knob. */
export const MOD_PLUGIN_PARAM = MOD_VECTOR_SHAPE + 6;

export interface ModSource {
  /** The slot's job: 0 LFO 1, 1 LFO 2, 2 envelope, 3 random, 4 velocity. */
  kind: number;
  /** LFO shape, as `LFO_WAVES` orders them. */
  wave: number;
  /** Cycles per second: the LFO's rate, or how often the random hold steps. */
  rate: number;
  /** The source's own envelope, in seconds and 0..1. */
  a: number;
  d: number;
  s: number;
  r: number;
  /** 0..1 smoothing of the random hold. */
  smooth: number;
  /** Swings -1..1 around zero, or 0..1 up from it. */
  bipolar: boolean;
}

export interface ModRoute {
  /** Index into `mod.sources`, or -1 for no source. */
  src: number;
  /** Index into `MOD_DESTS`. */
  dest: number;
  /** -1..1, in the destination's own units. */
  amount: number;
  /** A second source that scales `amount`, or -1: a modulator of a modulator. */
  by: number;
  /** For the plugin-parameter destination: the insert slot the plugin lives
   *  in, or undefined for the instrument's own plugin. */
  fx?: number;
  /** The plugin the route was pointed at, so reordering the chain does not
   *  silently move the route to a different effect in the same slot. */
  fxPlugin?: string;
  /** The one insert instance this route follows. A plugin type can be in two
   *  slots at once, and only the instance id survives a reorder. */
  fxUid?: string;
  /** For the plugin-parameter destination: the host parameter id. */
  param?: number;
  /** A label kept with the route, so a project still names the parameter after
   *  the plugin is unloaded. */
  paramName?: string;
  /** The parameter's range and the value the route is relative to. Stored with
   *  the route so a reload can keep moving the same control. */
  paramMin?: number;
  paramMax?: number;
  paramBase?: number;
}

/** An instrument's modulation matrix: sources, and routes between them and the
 *  parameters. Stored with the song, so a patch sounds the same on load. */
export interface ModMatrix {
  sources: ModSource[];
  routes: ModRoute[];
}

export const MAX_MOD_ROUTES = 24;

export function defaultMod(): ModMatrix {
  const lfo = (kind: number, rate: number): ModSource => ({
    kind,
    wave: 0,
    rate,
    a: 0.01,
    d: 0.3,
    s: 0.4,
    r: 0.4,
    smooth: 0.3,
    bipolar: true,
  });
  return {
    sources: [
      lfo(0, 2),
      lfo(1, 0.4),
      { kind: 2, wave: 0, rate: 1, a: 0.01, d: 0.35, s: 0.3, r: 0.4, smooth: 0, bipolar: false },
      { kind: 3, wave: 0, rate: 6, a: 0.01, d: 0.3, s: 0.4, r: 0.4, smooth: 0.35, bipolar: true },
      { kind: 4, wave: 0, rate: 1, a: 0.01, d: 0.3, s: 0.4, r: 0.4, smooth: 0, bipolar: false },
    ],
    routes: [],
  };
}

function clampNum(v: unknown, lo: number, hi: number, fallback: number): number {
  const n = Number(v);
  if (!Number.isFinite(n)) return fallback;
  return Math.max(lo, Math.min(hi, n));
}

/** A matrix from a file or a new instrument, every field in range and all five
 *  source slots present, so the UI never has to guess. */
export function normalizeMod(mod?: Partial<ModMatrix> | null): ModMatrix {
  const base = defaultMod();
  const srcs = Array.isArray(mod?.sources) ? mod!.sources : [];
  const sources = base.sources.map((b, i) => {
    const s = srcs[i];
    if (!s) return b;
    return {
      // The slot's job is its position: a file cannot move LFO 1 to slot 3.
      kind: i,
      wave: Math.round(clampNum(s.wave, 0, 7, b.wave)),
      rate: clampNum(s.rate, 0.01, 40, b.rate),
      a: clampNum(s.a, 0.001, 8, b.a),
      d: clampNum(s.d, 0.001, 8, b.d),
      s: clampNum(s.s, 0, 1, b.s),
      r: clampNum(s.r, 0.001, 8, b.r),
      smooth: clampNum(s.smooth, 0, 1, b.smooth),
      bipolar: Boolean(s.bipolar ?? b.bipolar),
    };
  });
  const routes: ModRoute[] = [];
  for (const r of Array.isArray(mod?.routes) ? mod!.routes : []) {
    if (!r) continue;
    const src = Math.round(clampNum(r.src, -1, MOD_SOURCES.length - 1, -1));
    const dest = Math.round(clampNum(r.dest, 0, MOD_DESTS.length - 1, 0));
    const route: ModRoute = {
      src,
      dest,
      amount: clampNum(r.amount, -1, 1, 0),
      by: Math.round(clampNum(r.by, -1, MOD_SOURCES.length - 1, -1)),
    };
    if (r.fx !== undefined) route.fx = Math.round(clampNum(r.fx, 0, 15, 0));
    if (r.param !== undefined) {
      route.param = Math.round(clampNum(r.param, 0, 1_000_000_000, 0));
      if (typeof r.fxPlugin === 'string') route.fxPlugin = r.fxPlugin.slice(0, 200);
      if (typeof r.fxUid === 'string') route.fxUid = r.fxUid.slice(0, 200);
      if (typeof r.paramName === 'string') route.paramName = r.paramName.slice(0, 200);
      if (r.paramMin !== undefined) route.paramMin = clampNum(r.paramMin, -1e12, 1e12, 0);
      if (r.paramMax !== undefined) route.paramMax = clampNum(r.paramMax, -1e12, 1e12, 1);
      if (r.paramBase !== undefined) route.paramBase = clampNum(r.paramBase, -1e12, 1e12, 0);
    }
    routes.push(route);
    if (routes.length >= MAX_MOD_ROUTES) break;
  }
  return { sources, routes };
}

export interface Instrument {
  name: string;
  /**
   * The old waveform name. It no longer picks the voice directly: it is what a
   * song written before the Model control asks for, and what its card shows
   * until a model is stored. New instruments carry `model` and leave it at saw.
   */
  wave: Wave;
  /** The Plaits voice this instrument plays, when the song stores one. */
  model?: VoiceModel;
  /** A native Sternmull vector source. When present it replaces the Plaits
   *  voice; its shape parameters are stored with the song. */
  vector?: VectorModel;
  attack: number;
  decay: number;
  sustain: number;
  release: number;
  /** 0..1 of Nyquist-ish range, in Hz */
  cutoff: number;
  res: number;
  fmRatio: number;
  fmIndex: number;
  gain: number;
  pan: number;
  /** Portamento time in ticks for FX 3 (0 = instant). */
  glide: number;
  mono: boolean;
  /** Native plugin id when this instrument plays a hosted plugin. */
  plugin?: string;
  /** Opaque plugin state (base64) captured from the plugin when saving. */
  pluginState?: string;
  /** Insert devices after the sound source, in order. */
  fx?: FxDevice[];
  /** What makes the sound: the internal oscillator, or zones of samples. */
  source?: 'osc' | 'sample';
  /** The scan over the sample window, when the instrument has one. */
  smpLfo?: SmpLfo;
  /** Key ranges, in the order they were added. Empty means nothing sounds. */
  zones?: Zone[];
  /** True on the private sampler that plays frozen clips. It is a role, not a
   *  name, so a user instrument called “Frozen audio” cannot receive the zones. */
  frozen?: boolean;
  /** What modulates this instrument: its sources and their routes. Absent means
   *  nothing is routed, which is what every older song is. */
  mod?: ModMatrix;
}

/**
 * A voice: which of Mutable Instruments' Plaits engines plays, and its three
 * macro controls (HARMONICS, TIMBRE and MORPH on the module). This is what the
 * host is sent with an instrument's chain, and the song stores it, so a project
 * sounds the same whatever the app's own defaults are.
 *
 * The indices are the vendored port's own — `NUM_ENGINES`, in the order
 * `voice.rs` dispatches them. That order is not the hardware's: 8 is the pair of
 * classic waveforms, 10 the two-operator FM pair, 16 the swarm of saws and 17
 * the noise engine.
 */
export interface VoiceModel {
  engine: number;
  harmonics: number;
  timbre: number;
  morph: number;
  /** How much of Plaits' second (AUX) output is heard, 0..1. Older songs have
   *  none: the main output is the voice they were written with. */
  aux?: number;
  /** The module's low-pass gate: its decay time and colour, both 0..1. The
   *  defaults are the port's own, so an old voice is unchanged. */
  decay?: number;
  colour?: number;
}

/**
 * Plaits' twenty-four engines, named as the voice list shows them, in the order
 * the port dispatches them. Six-op FM appears three times because the module
 * picks one of three sysex banks by engine number.
 */
export const PLAITS_ENGINES: readonly string[] = [
  'Virtual analog VCF',
  'Phase distortion',
  'Six-op FM (bank A)',
  'Six-op FM (bank B)',
  'Six-op FM (bank C)',
  'Wave terrain',
  'String machine',
  'Chiptune',
  'Classic waveforms',
  'Waveshaping',
  'Two-operator FM',
  'Granular formant',
  'Harmonic additive',
  'Wavetable',
  'Chord',
  'Speech',
  'Swarm of saws',
  'Filtered noise',
  'Particle noise',
  'Inharmonic string',
  'Modal resonator',
  'Bass drum',
  'Snare drum',
  'Hi-hat',
];

/**
 * The voice a new instrument starts on: the classic pair with MORPH at 0.66,
 * which is its sawtooth — one pitch, nothing beating, the plainest sound the
 * synth makes. TIMBRE is that engine's width, zero so its square side stays out.
 *
 * HARMONICS is its detune, and the *middle* is unison: the engine reads 0.5 as
 * no detune and 0.0 as the lowest interval, which drops the second oscillator a
 * fourth and pulls a sub-octave out of the sync oscillator — at 110 Hz the
 * loudest partial then sits at 55 Hz, 13 dB over the fundamental. 0.5 is one
 * pitch, which is what a tracker voice wants and what keeps bass clean.
 */
export const DEFAULT_VOICE: VoiceModel = {
  engine: 8,
  harmonics: 0.5,
  timbre: 0,
  morph: 0.66,
  aux: 0,
  decay: 0.5,
  colour: 0.5,
};

/** Keep a model from a file or the UI inside the engines and macros that exist. */
export function clampVoice(m: VoiceModel): VoiceModel {
  const unit = (v: number, fallback: number) =>
    Number.isFinite(v) ? Math.min(1, Math.max(0, v)) : fallback;
  const engine = Number.isFinite(m.engine)
    ? Math.min(PLAITS_ENGINES.length - 1, Math.max(0, Math.round(m.engine)))
    : DEFAULT_VOICE.engine;
  return {
    engine,
    harmonics: unit(m.harmonics, DEFAULT_VOICE.harmonics),
    timbre: unit(m.timbre, DEFAULT_VOICE.timbre),
    morph: unit(m.morph, DEFAULT_VOICE.morph),
    aux: unit(m.aux ?? DEFAULT_VOICE.aux!, DEFAULT_VOICE.aux!),
    decay: unit(m.decay ?? DEFAULT_VOICE.decay!, DEFAULT_VOICE.decay!),
    colour: unit(m.colour ?? DEFAULT_VOICE.colour!, DEFAULT_VOICE.colour!),
  };
}

/** An engine by number, as the instrument card names it. */
export function voiceModelName(m: VoiceModel): string {
  return PLAITS_ENGINES[clampVoice(m).engine] ?? `engine ${m.engine}`;
}

/**
 * A native Sternmull-inspired vector source. `shape` selects a figure and
 * `params` are in that shape's own units. The first five figures read Sternmull
 * devices closely; the later ten are creative reinterpretations of the rest of
 * the device family, and Harmonic bloom is an original bank inspired by sincos
 * 4001. Later figures append entries here rather than changing the numbering.
 */
export interface VectorModel {
  shape: number;
  params: number[];
}

export interface VectorParamSpec {
  label: string;
  min: number;
  max: number;
  step: number;
  def: number;
  fmt: (v: number) => string;
  /** A sentence shown as this control's tooltip when its label and reading
   *  need more context than a slider row can carry. */
  help?: string;
}

/** How the Voice card's live figure draws a shape: its ink, trail and zoom. */
export interface VectorScopeStyle {
  hue: number;
  trail: number;
  scale: number;
  mode: number;
}

export interface VectorShapeSpec {
  name: string;
  params: VectorParamSpec[];
  scope: VectorScopeStyle;
  /** A plain-language note shown beside this figure's controls when the port
   *  deliberately differs from the Max patcher. */
  hint?: string;
  /** A derived reading shown with the controls, for values that depend on more
   *  than one parameter. */
  readout?: (params: number[]) => string;
}

const pct = (v: number): string => `${Math.round(v * 100)}%`;
const fixed = (v: number): string => v.toFixed(2);
const count = (v: number): string => `${Math.round(v)}`;
/** The Nyquist–Shannon adapter: both sides clamp the patcher product at 48. */
export const NYQUIST_DIVISOR = 5;
export const NYQUIST_MAX_SCAN = 48;

/** The shapes the native host knows how to render. */
export const VECTOR_SHAPES: VectorShapeSpec[] = [
  {
    name: 'Kepler–Bouwkamp',
    scope: { hue: 0.34, trail: 0.58, scale: 1, mode: 4 },
    params: [
      { label: 'First', min: 3, max: 12, step: 1, def: 3, fmt: count },
      { label: 'Count', min: 1, max: 12, step: 1, def: 7, fmt: count },
      { label: 'Circles', min: 0, max: 0.95, step: 0.01, def: 0.15, fmt: pct },
      { label: 'Zoom', min: 0.02, max: 0.98, step: 0.01, def: 0.5, fmt: pct },
      { label: 'Rotate', min: -1, max: 1, step: 0.01, def: 0, fmt: fixed },
      { label: 'Triangle', min: 0, max: 1, step: 0.01, def: 0.5, fmt: pct },
    ],
  },
  {
    // The sincos demo's six shape controls, in the port's wire order: point and
    // phase, the two triangle legs, rotation, then zoom. `pitch` and `slew` are
    // the Max device's control-rate utilities (transpose and smoothing); the
    // tracker note is the pitch here and a host edit is already immediate.
    name: 'Sincos',
    scope: { hue: 0.52, trail: 0.7, scale: 0.9, mode: 4 },
    params: [
      { label: 'Point', min: 0, max: 1, step: 0.01, def: 0.5, fmt: pct },
      { label: 'Catheti', min: 0, max: 1, step: 0.01, def: 0.5, fmt: pct },
      { label: 'Hypotenuse', min: 0, max: 1, step: 0.01, def: 0.5, fmt: pct },
      { label: 'Rotate', min: 0, max: 1, step: 0.01, def: 0.25, fmt: pct },
      { label: 'Zoom', min: 0, max: 1, step: 0.01, def: 0.5, fmt: pct },
      { label: 'Phase', min: 0, max: 1, step: 0.01, def: 0.25, fmt: pct },
    ],
  },
  {
    // Line horizon's seven controls: its six shape dials plus Shape, the edge
    // clip on the sunrise. Drive is the transport-locked ramp the synth advances
    // from the song tempo. The tracker note is the oscillator pitch here.
    name: 'Line horizon',
    scope: { hue: 0.08, trail: 0.52, scale: 0.95, mode: 4 },
    params: [
      { label: 'Density', min: 1, max: 12, step: 1, def: 5, fmt: count },
      { label: 'Triangle', min: 0.02, max: 0.98, step: 0.01, def: 0.5, fmt: pct },
      { label: 'Bow', min: 0, max: 1, step: 0.01, def: 0.45, fmt: pct },
      { label: 'Split', min: 0, max: 1, step: 0.01, def: 0.75, fmt: pct },
      { label: 'Squeeze', min: 0, max: 1, step: 0.01, def: 0.55, fmt: pct },
      { label: 'Sunrise', min: 0, max: 1, step: 0.01, def: 0.3, fmt: pct },
      { label: 'Shape', min: 0, max: 1, step: 0.01, def: 0.88, fmt: pct },
    ],
  },
  {
    // Nyquist–Shannon's six device controls: its frequency and pitch dials, the
    // sample count, the sample-dot blend, the analytic phase and the triangle's
    // skew. The saved positions come from its `unpack 9.5 20 0.2 0 5 0 100`:
    // frequency 9.5, sampling rate 20, dots 0.2, phase 0, pitch 5, artifact 0.
    // Frequency and Pitch are the patcher's scan-rate dials, not Hz or tuning;
    // the tracker note still sets the voice's actual pitch. The port's /5 adapter
    // keeps the source-derived 9.5 and 5 at their saved positions.
    name: 'Nyquist–Shannon',
    scope: { hue: 0.72, trail: 0.38, scale: 0.92, mode: 4 },
    hint:
      'Frequency and Pitch are scan-rate dials, not Hz or tuning. The patcher multiplies them to its scan rate; the port divides by five because the tracker note already supplies the base rate, then caps the result at 48 scans per note like the device. The readout below shows the effective rate.',
    readout: (p) => {
      const raw = (p[0]! * p[1]!) / NYQUIST_DIVISOR;
      const scans = Math.min(NYQUIST_MAX_SCAN, raw);
      const capped = raw > NYQUIST_MAX_SCAN ? ' (capped)' : '';
      return `Effective scan rate: ${p[0]!.toFixed(1)} × ${p[1]!.toFixed(1)} ÷ ${NYQUIST_DIVISOR} = ${scans.toFixed(2)} scans/note${capped}`;
    },
    params: [
      {
        label: 'Scan freq',
        min: 0,
        max: 100,
        step: 0.1,
        def: 9.5,
        fmt: (v) => `${v.toFixed(1)} ×`,
        help:
          'The patcher’s frequency dial, not a frequency in Hz. Frequency × Pitch is the scan rate; the port divides that product by five because the note already supplies the base rate, and caps it at 48 scans per note.',
      },
      {
        label: 'Pitch ×',
        min: 0,
        max: 100,
        step: 0.1,
        def: 5,
        fmt: (v) => `${v.toFixed(1)}×`,
        help:
          'The patcher’s scan-rate multiplier, not oscillator tuning. The tracker note sets the voice’s pitch; this scales the figure’s scan rate with Frequency.',
      },
      { label: 'Samples', min: 1, max: 100, step: 1, def: 20, fmt: count },
      { label: 'Dots', min: 0, max: 1, step: 0.01, def: 0.2, fmt: pct },
      { label: 'Phase', min: 0, max: 1, step: 0.01, def: 0, fmt: pct },
      { label: 'Artifact', min: 0, max: 1, step: 0.01, def: 0, fmt: pct },
    ],
  },
  {
    // Butterfly's three harmonic levels, its slow rotation and its Whiny phase
    // gate. Round drives the fifth-power sine, Fly the twelve-times cosine and
    // Flower the forty-eight-times fringe, as in the Max patcher. Pitch is the
    // patcher's pitch dial as a gate amount; the tracker note still sets the
    // oscillator's pitch. Twelve is the port's compatibility default; the
    // patcher loads its pitch dial at 0.5, which the player can dial in here.
    name: 'Butterfly',
    scope: { hue: 0.88, trail: 0.62, scale: 0.9, mode: 4 },
    hint:
      'Whiny is approximated as a phase freeze with a continuous rectified-cosine speed, rather than the patcher’s on/off frequency gate. The note already sets the voice’s pitch, so that multiply is not duplicated. Pitch runs −12..12, as in the patcher; negative values freeze, and 12 is the port’s compatibility default while the patcher loads 0.5. Whiny 0 stays open here. Pitch is a panel control, not a matrix destination; both stereo channels share the frozen phase.',
    params: [
      { label: 'Round', min: 0, max: 1, step: 0.01, def: 0.5, fmt: pct },
      { label: 'Fly', min: 0, max: 1, step: 0.01, def: 0.5, fmt: pct },
      { label: 'Flower', min: 0, max: 1, step: 0.01, def: 0.5, fmt: pct },
      { label: 'Speed', min: 0, max: 10, step: 0.01, def: 0.5, fmt: (v) => `${v.toFixed(2)} Hz` },
      { label: 'Flutter', min: 0, max: 1, step: 0.01, def: 0.03, fmt: pct },
      { label: 'Whiny', min: 0, max: 10, step: 0.01, def: 0.5, fmt: (v) => `${v.toFixed(2)} Hz` },
      { label: 'Pitch', min: -12, max: 12, step: 0.01, def: 12, fmt: (v) => v.toFixed(1) },
    ],
  },
  // The ten figures below are creative reinterpretations inspired by Sternmull's
  // other devices. They keep the device ideas (spore staircases, bubbles, rings,
  // spirals, bouncing balls, radar, glyph strokes, stars, a harmonic bank) and
  // are original Rust geometry rather than Max patcher translations. The first
  // six controls of each are the modulation matrix's shape destinations.
  {
    name: 'Spore garden',
    scope: { hue: 0.12, trail: 0.55, scale: 0.95, mode: 4 },
    hint:
      'Inspired by Sternmull’s mushrooms: a creative reinterpretation, not a patcher translation. Grow, Width, Cap and Stem shape each mushroom glyph; Count sets the row; Spread turns it into a staircase; Wobble and Speed sway it; Sharp sharpens the cap and Kick adds a bounce at each cell.',
    params: [
      { label: 'Grow', min: 0, max: 1, step: 0.01, def: 0.5, fmt: pct },
      { label: 'Count', min: 1, max: 12, step: 1, def: 5, fmt: count },
      { label: 'Width', min: 0.02, max: 1, step: 0.01, def: 0.45, fmt: pct },
      { label: 'Cap', min: 0, max: 1, step: 0.01, def: 0.6, fmt: pct },
      { label: 'Stem', min: 0, max: 1, step: 0.01, def: 0.5, fmt: pct },
      { label: 'Spread', min: 0, max: 1, step: 0.01, def: 0.5, fmt: pct },
      { label: 'Wobble', min: 0, max: 1, step: 0.01, def: 0.3, fmt: pct },
      { label: 'Speed', min: 0, max: 4, step: 0.01, def: 0.5, fmt: (v) => `${v.toFixed(2)} Hz` },
      { label: 'Sharp', min: 0, max: 1, step: 0.01, def: 0.5, fmt: pct },
      { label: 'Kick', min: 0, max: 1, step: 0.01, def: 0.2, fmt: pct },
    ],
  },
  {
    name: 'Bubble raft',
    scope: { hue: 0.58, trail: 0.66, scale: 0.9, mode: 4 },
    hint:
      'Inspired by Sternmull’s blubb: a creative reinterpretation, not a patcher translation. Bubbles rise and pop from a fixed hash, so every bounce repeats. Size and Density set the raft, Rate and Rise its motion, Wobble and Swirl bend each bubble, and Bright and Scatter colour the ring.',
    params: [
      { label: 'Size', min: 0.05, max: 1, step: 0.01, def: 0.4, fmt: pct },
      { label: 'Rate', min: 0.1, max: 8, step: 0.01, def: 1.5, fmt: (v) => `${v.toFixed(2)} Hz` },
      { label: 'Density', min: 1, max: 10, step: 1, def: 4, fmt: count },
      { label: 'Rise', min: 0, max: 1, step: 0.01, def: 0.5, fmt: pct },
      { label: 'Wobble', min: 0, max: 1, step: 0.01, def: 0.4, fmt: pct },
      { label: 'Swirl', min: 0, max: 1, step: 0.01, def: 0.3, fmt: pct },
      { label: 'Bright', min: 0, max: 1, step: 0.01, def: 0.5, fmt: pct },
      { label: 'Scatter', min: 0, max: 1, step: 0.01, def: 0.4, fmt: pct },
    ],
  },
  {
    name: 'Tropic rings',
    scope: { hue: 0.95, trail: 0.58, scale: 0.92, mode: 4 },
    hint:
      'Inspired by Sternmull’s trop: a creative reinterpretation, not a patcher translation. Rings stacks circles that shrink and speed up; Radius sets their size; Count sets the turns; Twist and Spread colour the stack; Orbit, Pulse and Spin move it.',
    params: [
      { label: 'Rings', min: 1, max: 8, step: 1, def: 4, fmt: count },
      { label: 'Count', min: 1, max: 12, step: 1, def: 5, fmt: count },
      { label: 'Radius', min: 0.1, max: 1, step: 0.01, def: 0.6, fmt: pct },
      { label: 'Twist', min: 0, max: 1, step: 0.01, def: 0.3, fmt: pct },
      { label: 'Orbit', min: 0, max: 2, step: 0.01, def: 0.7, fmt: fixed },
      { label: 'Spread', min: 0, max: 1, step: 0.01, def: 0.5, fmt: pct },
      { label: 'Pulse', min: 0, max: 1, step: 0.01, def: 0.3, fmt: pct },
      { label: 'Spin', min: -1, max: 1, step: 0.01, def: 0.2, fmt: fixed },
    ],
  },
  {
    name: 'Wirdo spirals',
    scope: { hue: 0.78, trail: 0.7, scale: 0.9, mode: 4 },
    hint:
      'Inspired by Sternmull’s wirdo spirals: a creative reinterpretation, not a patcher translation. Arms sets the arm count, Twist the turns, Curl the outward growth, Skew a sideways bend, Warp a ripple, Echo a second arm, Zoom the size and Spin the wall-clock turn.',
    params: [
      { label: 'Arms', min: 1, max: 8, step: 1, def: 3, fmt: count },
      { label: 'Twist', min: 0.5, max: 12, step: 0.01, def: 3, fmt: fixed },
      { label: 'Curl', min: 0, max: 1, step: 0.01, def: 0.5, fmt: pct },
      { label: 'Skew', min: -1, max: 1, step: 0.01, def: 0.2, fmt: fixed },
      { label: 'Warp', min: 0, max: 1, step: 0.01, def: 0.4, fmt: pct },
      { label: 'Echo', min: 0, max: 1, step: 0.01, def: 0.3, fmt: pct },
      { label: 'Zoom', min: 0.1, max: 1, step: 0.01, def: 0.7, fmt: pct },
      { label: 'Spin', min: -2, max: 2, step: 0.01, def: 0.5, fmt: fixed },
    ],
  },
  {
    name: 'Boing ball',
    scope: { hue: 0.03, trail: 0.44, scale: 0.92, mode: 4 },
    hint:
      'Inspired by Sternmull’s Boing: a creative reinterpretation, not a patcher translation. A ball bounces on a floor and travels along a lissajous path. Bounce, Gravity and Drop shape the arc, Squash and Elastic shape the impact, and Damping, Ratio and Spin move the path.',
    params: [
      { label: 'Bounce', min: 1, max: 8, step: 1, def: 3, fmt: count },
      { label: 'Drop', min: 0, max: 1, step: 0.01, def: 0.5, fmt: pct },
      { label: 'Elastic', min: 0, max: 1, step: 0.01, def: 0.4, fmt: pct },
      { label: 'Ratio', min: 1, max: 8, step: 0.01, def: 2.5, fmt: fixed },
      { label: 'Squash', min: 0, max: 1, step: 0.01, def: 0.4, fmt: pct },
      { label: 'Spin', min: 0, max: 1, step: 0.01, def: 0.3, fmt: pct },
      { label: 'Damping', min: 0, max: 1, step: 0.01, def: 0.3, fmt: pct },
      { label: 'Gravity', min: 0, max: 1, step: 0.01, def: 0.5, fmt: pct },
    ],
  },
  {
    name: 'Radar sweep',
    scope: { hue: 0.42, trail: 0.5, scale: 0.95, mode: 4 },
    hint:
      'Inspired by Sternmull’s radar: a creative reinterpretation, not a patcher translation. A rotating beam carries range rings and a tunnel blip. Sweep, Rings, Tunnels and Pulse set the motion; Beam, Trail, Spread, Fade, Kick and Spin shape what the beam shows.',
    params: [
      { label: 'Sweep', min: 0.1, max: 6, step: 0.01, def: 1.2, fmt: (v) => `${v.toFixed(2)} Hz` },
      { label: 'Rings', min: 1, max: 8, step: 1, def: 4, fmt: count },
      { label: 'Tunnels', min: 1, max: 8, step: 1, def: 3, fmt: count },
      { label: 'Beam', min: 0, max: 1, step: 0.01, def: 0.7, fmt: pct },
      { label: 'Trail', min: 0, max: 1, step: 0.01, def: 0.5, fmt: pct },
      { label: 'Spread', min: 0, max: 1, step: 0.01, def: 0.5, fmt: pct },
      { label: 'Pulse', min: 0, max: 1, step: 0.01, def: 0.4, fmt: pct },
      { label: 'Fade', min: 0, max: 1, step: 0.01, def: 0.5, fmt: pct },
      { label: 'Kick', min: 0, max: 1, step: 0.01, def: 0.2, fmt: pct },
      { label: 'Spin', min: -1, max: 1, step: 0.01, def: 0.2, fmt: fixed },
    ],
  },
  {
    name: 'Fractal spiral',
    scope: { hue: 0.66, trail: 0.64, scale: 0.9, mode: 4 },
    hint:
      'Inspired by Sternmull’s fractal spiral 1.8: a creative reinterpretation, not a patcher translation. Depth stacks turning arms, Twist sets their turns, Scale and Rotate shrink and turn each level, Branches fans them out, and Drift, Echo, Warp and Spin move the whole figure.',
    params: [
      { label: 'Depth', min: 1, max: 5, step: 1, def: 3, fmt: count },
      { label: 'Twist', min: 0.25, max: 8, step: 0.01, def: 2, fmt: fixed },
      { label: 'Scale', min: 0.2, max: 0.9, step: 0.01, def: 0.55, fmt: pct },
      { label: 'Rotate', min: 0, max: 1, step: 0.01, def: 0.35, fmt: pct },
      { label: 'Branches', min: 1, max: 4, step: 1, def: 2, fmt: count },
      { label: 'Drift', min: 0, max: 1, step: 0.01, def: 0.3, fmt: pct },
      { label: 'Echo', min: 0, max: 1, step: 0.01, def: 0.4, fmt: pct },
      { label: 'Warp', min: 0, max: 1, step: 0.01, def: 0.3, fmt: pct },
      { label: 'Spin', min: -1, max: 1, step: 0.01, def: 0.2, fmt: fixed },
    ],
  },
  {
    name: 'Glyph writer',
    scope: { hue: 0.18, trail: 0.7, scale: 0.92, mode: 4 },
    hint:
      'Inspired by Sternmull’s text device: a creative reinterpretation, not a patcher translation. A pen walks six short abstract strokes; it writes figures, not readable text. Glyph picks the stroke, Repeat and Space lay out copies, Size and Slant shape the pen, and Jitter, Weight and Echo colour it.',
    params: [
      { label: 'Glyph', min: 0, max: 5, step: 1, def: 0, fmt: count },
      { label: 'Size', min: 0.2, max: 1, step: 0.01, def: 0.7, fmt: pct },
      { label: 'Slant', min: -1, max: 1, step: 0.01, def: 0.25, fmt: fixed },
      { label: 'Space', min: 0.1, max: 1, step: 0.01, def: 0.5, fmt: pct },
      { label: 'Repeat', min: 1, max: 6, step: 1, def: 3, fmt: count },
      { label: 'Jitter', min: 0, max: 1, step: 0.01, def: 0.1, fmt: pct },
      { label: 'Weight', min: 0, max: 1, step: 0.01, def: 0.5, fmt: pct },
      { label: 'Echo', min: 0, max: 1, step: 0.01, def: 0.2, fmt: pct },
    ],
  },
  {
    name: 'Starfield',
    scope: { hue: 0.62, trail: 0.78, scale: 0.95, mode: 4 },
    hint:
      'Inspired by Sternmull’s starfield simulation: a creative reinterpretation, not a patcher translation. A fixed hash scatters the stars, so the field repeats instead of using a random stream. Stars, Speed, Spread and Depth set the drift; Warp, Twinkle, Spin and Jitter colour it.',
    params: [
      { label: 'Stars', min: 4, max: 64, step: 1, def: 24, fmt: count },
      { label: 'Speed', min: 0.1, max: 6, step: 0.01, def: 1.2, fmt: (v) => `${v.toFixed(2)} Hz` },
      { label: 'Spread', min: 0.2, max: 1, step: 0.01, def: 0.7, fmt: pct },
      { label: 'Depth', min: 0, max: 1, step: 0.01, def: 0.5, fmt: pct },
      { label: 'Warp', min: 0, max: 1, step: 0.01, def: 0.3, fmt: pct },
      { label: 'Twinkle', min: 0, max: 1, step: 0.01, def: 0.4, fmt: pct },
      { label: 'Spin', min: -1, max: 1, step: 0.01, def: 0.1, fmt: fixed },
      { label: 'Jitter', min: 0, max: 1, step: 0.01, def: 0.3, fmt: pct },
    ],
  },
  {
    name: 'Harmonic bloom',
    scope: { hue: 0.3, trail: 0.5, scale: 0.92, mode: 4 },
    hint:
      'An original eight-partial stereo bank inspired by the idea of Sternmull’s sincos 4001, not a port of its graph. Spread and Fine detune the partials, Odd/Even and Tilt balance them, Phase and Shimmer move them, and Stereo, Focus and Bloom set the figure.',
    params: [
      { label: 'Spread', min: 0, max: 1, step: 0.01, def: 0.4, fmt: pct },
      { label: 'Fine', min: 0, max: 1, step: 0.01, def: 0.5, fmt: pct },
      { label: 'Odd', min: 0, max: 1, step: 0.01, def: 0.6, fmt: pct },
      { label: 'Even', min: 0, max: 1, step: 0.01, def: 0.4, fmt: pct },
      { label: 'Tilt', min: 0, max: 1, step: 0.01, def: 0.5, fmt: pct },
      { label: 'Phase', min: 0, max: 1, step: 0.01, def: 0.25, fmt: pct },
      { label: 'Shimmer', min: 0, max: 1, step: 0.01, def: 0.2, fmt: pct },
      { label: 'Stereo', min: 0, max: 1, step: 0.01, def: 0.5, fmt: pct },
      { label: 'Focus', min: 0, max: 1, step: 0.01, def: 0.5, fmt: pct },
      { label: 'Bloom', min: 0, max: 1, step: 0.01, def: 0.3, fmt: pct },
    ],
  },
];

export function defaultVector(shape = 0): VectorModel {
  const at = Math.max(0, Math.min(VECTOR_SHAPES.length - 1, Math.round(shape)));
  return { shape: at, params: VECTOR_SHAPES[at]!.params.map((p) => p.def) };
}

/** Keep a vector source from a file or the UI inside the shapes and ranges that
 *  exist. An unknown shape falls back to the first port instead of leaving a
 *  silent instrument in the session. */
export function clampVector(m: VectorModel): VectorModel {
  const shape = Math.max(0, Math.min(VECTOR_SHAPES.length - 1, Math.round(Number(m.shape) || 0)));
  const spec = VECTOR_SHAPES[shape]!;
  const params = spec.params.map((p, i) => {
    const n = Number(m.params?.[i]);
    return Number.isFinite(n) ? Math.max(p.min, Math.min(p.max, n)) : p.def;
  });
  return { shape, params };
}

export function vectorName(m: VectorModel): string {
  return VECTOR_SHAPES[m.shape]?.name ?? 'Vector';
}

/**
 * The voice this instrument plays: the model the song stores, or — for a song
 * written before the Model control existed — the one its waveform name implies.
 */
export function voiceModel(inst: Instrument): VoiceModel {
  return inst.model ? clampVoice(inst.model) : waveVoice(inst);
}

/**
 * The waveform map, kept only for songs that have no model of their own.
 *
 * This is a compatibility table, not a translation. The waveforms no longer
 * decide what plays, and they could not: eight names cannot describe twenty-four
 * engines, which is why sine and noise had to share one. It stays so an older
 * project sounds as it did, and it is what the Model controls show on such an
 * instrument until one of them is touched.
 *
 * The macros were measured against the host's own bounce — a note at 220 Hz,
 * the first eight harmonics of the steady part:
 *
 *   8  harm 0.5, tim 0, morph 0.33  → soft and odd-led      (triangle)
 *   8  harm 0.5, tim 0, morph 0.66  → 1, ½, ⅓, ¼ …          (saw)
 *   0  harm 0.5, tim 1, morph 0.5   → 1, 0, ⅓, 0, ⅕ …       (square)
 *   8  harm 0.5, tim 0, morph 0.90  → 1, 0.9, 0.78 …         (narrow pulse)
 *  13  0, 0, 0                     → one partial           (sine)
 *  10  harm = ratio, tim = index    → FM sidebands
 *   6  harm 0, centre               → the string ensemble   (super)
 *
 * The pad used to ask for engine 16, the granular cloud: eight saw grains at
 * *random* pitches. Only 24% of its output sat on the played note at C3 (12% at
 * C4), the rest smeared between the harmonics, and a held chord through it read
 * as a buzz rather than a chord. Engine 6 is the string machine — four detuned
 * oscillators through an ensemble — and its HARMONICS picks a chord, so 0 keeps
 * all four on the note (99% of the energy on the harmonics, nothing a fifth
 * away). Measured through the host's own bounce at 130.81 and 261.63 Hz.
 *
 * In the classic engine HARMONICS is the detune of its second oscillator, and
 * 0.5 is unison — 0 is the *widest* detune, not the narrowest, and it sounds an
 * octave-ish sub. Every classic entry here therefore sits at 0.5: a tracker voice
 * is one pitch, not a beating pair, and a bass note must not grow a second
 * oscillator underneath it. `native/src/plaits.rs` has a test that fails if one
 * does.
 */
export function waveVoice(inst: Instrument): VoiceModel {
  const clamp = (v: number) => Math.min(1, Math.max(0, Number.isFinite(v) ? v : 0));
  switch (inst.wave) {
    case 'sine':
      // The wavetable engine's first cell is one partial: measured at 220 Hz its
      // second harmonic sits 107 dB down. Engine 17 is *filtered noise*, which is
      // what this asked for until it was measured — a “sine” kick was a noise
      // burst.
      return { engine: 13, harmonics: 0, timbre: 0, morph: 0 };
    case 'triangle':
      return { engine: 8, harmonics: 0.5, timbre: 0, morph: 0.33 };
    case 'square':
      return { engine: 0, harmonics: 0.5, timbre: 1, morph: 0.5 };
    case 'pulse':
      return { engine: 8, harmonics: 0.5, timbre: 0, morph: 0.9 };
    case 'noise':
      // Filtered noise: HARMONICS is the response, TIMBRE the clock and MORPH the
      // resonance. A band-pass at the top of the clock is the broadest hiss the
      // engine makes (energy out to 6 kHz); at MORPH 0 it does not ring on the
      // note, which is what made the snare and hat a pitched "bwoo".
      return { engine: 17, harmonics: 1, timbre: 1, morph: 0 };
    case 'fm':
      // HARMONICS is the ratio and TIMBRE the index, as on the module.
      return { engine: 10, harmonics: clamp(inst.fmRatio / 8), timbre: clamp(inst.fmIndex), morph: 0 };
    case 'super':
      // The string ensemble, not the granular cloud (see above): a pad has to
      // carry the chord it was written as, and eight randomly pitched grains do
      // not. HARMONICS is the engine's chord selector here, so 0 is one pitch;
      // TIMBRE is its chorus and MORPH its waveform, both at their centre.
      return { engine: 6, harmonics: 0, timbre: 0.5, morph: 0.5 };
    case 'saw':
    default:
      return { engine: 8, harmonics: 0.5, timbre: 0, morph: 0.66 };
  }
}


/**
 * The Sound card's envelope and voice filter, as the host takes them. They travel
 * on the same chain message as the insert chain and the voice, because they are
 * the same instrument: the host's synth owns one envelope and one filter per
 * instrument, and a knob move has to reach the note that is already sounding.
 */
export interface AmpSpec {
  a: number;
  d: number;
  s: number;
  r: number;
  cutoff: number;
  res: number;
}

export function ampSpec(inst: Instrument): AmpSpec {
  return {
    a: inst.attack,
    d: inst.decay,
    s: inst.sustain,
    r: inst.release,
    cutoff: inst.cutoff,
    res: inst.res,
  };
}

/**
 * A reference video laid against the song. The file stays where it is; the
 * project keeps only its path, so a project file never grows by a film.
 */
export interface VideoTrack {
  /** Absolute path on this machine, empty for a browser-only preview. */
  path: string;
  /** File name, shown when the path is long or the file has moved. */
  name: string;
  /** Absolute row where the picture starts. */
  startRow: number;
  /** Seconds into the file at `startRow`; negative advances the picture. */
  offset: number;
  /** Play the file's own audio with the song; reference only, not bounced. */
  audio: boolean;
}

export interface TempoPoint {
  /** Absolute row from the top of the order. */
  row: number;
  bpm: number;
}

/** A node in the routing graph. Audio nodes are the song's tracks, returns and
 * master; instrument nodes are where those tracks' note events go. The mixer is
 * this graph built from the song, not a second signal path beside it. */
export interface PatchNode {
  id: string;
  kind: 'track' | 'audio' | 'return' | 'master' | 'instrument';
  index: number;
  name: string;
}

/** A send from a track to a return, a track or return into the master, a
 *  track's note events into an instrument or another track, or an audio edge
 *  between instrument channels, returns and the master. */
export interface PatchEdge {
  from: string;
  to: string;
  /** 0..1 send level; for note edges it scales note velocity. */
  gain: number;
  /** `audio` edges replace the fixed mixer routing; `note` edges add free note
   *  connections. Absent edges are the original fader/send/single-destination
   *  controls. */
  kind?: 'audio' | 'note';
}

export interface PatchGraph {
  nodes: PatchNode[];
  edges: PatchEdge[];
  /** True when `audio` edges replace the fixed instrument/return routing. */
  audioRouted?: boolean;
}

/** One CC-to-control assignment, saved with the song. */
export interface MidiLearnBinding {
  /** CC number 0..127. */
  cc: number;
  /** MIDI channel 0..15, or -1 for omni. */
  channel: number;
  /** Stable control id, e.g. `master`, `track:2:gain`, `inst:1:cutoff`. */
  target: string;
  label?: string;
}

export interface Song {
  title: string;
  bpm: number;
  /** Ticks per row (LPB). */
  speed: number;
  /** Global swing, 0..0.75 of a row on every odd row. */
  swing?: number;
  /** Tempo automation over the whole order, in absolute rows. */
  tempoLane?: TempoPoint[];
  /** Re-trigger notes that were already sounding when the transport starts. */
  chase?: boolean;
  /** Audio lanes for clips, recording and punch. */
  audioTracks?: AudioTrack[];
  /** The routing graph. Absent is the song's existing mixer, unchanged. */
  patch?: PatchGraph;
  /** CC assignments saved with the song. */
  midiLearn?: MidiLearnBinding[];
  /**
   * The step-effect rule this song plays by: true holds a value effect from its
   * row until the next note, false gives every effect the one row it had before
   * 0.3.0. Absent in a file written before the rule is false, so an old song
   * opens and sounds as it was saved.
   */
  fxHold?: boolean;
  tuning: Tuning;
  tracks: Track[];
  instruments: Instrument[];
  patterns: Pattern[];
  /** Pattern indices played in sequence. */
  order: number[];
  loopSong: boolean;
  loopPattern: boolean;
  masterGain: number;
  /** The return buses, always `MAX_RETURN` of them. */
  returns?: ReturnBus[];
  /** The VCA groups, always `MAX_VCA` of them. */
  vcas?: Vca[];
  /** Recorded sounds keyed by id, shared by every zone that names them. */
  samples?: Record<string, SampleData>;
  /** Audition clips placed on the linear timeline, in rows from the top. */
  clips?: AudioClip[];
  /** The reference video the arranger lane shows, if there is one. */
  video?: VideoTrack | null;
}

/** Four clean returns: a lowpass wide open is a straight parallel copy. */
export function defaultReturns(): ReturnBus[] {
  return ['A', 'B', 'C', 'D'].map((name) => ({
    name,
    gain: 0.85,
    pan: 0.5,
    type: 'lowpass' as FilterType,
    cutoff: 20000,
    res: 0.1,
  }));
}

export function defaultVcas(): Vca[] {
  return [0, 1, 2, 3].map((i) => ({ name: `VCA ${i + 1}`, gain: 1 }));
}

export const WAVES: Wave[] = ['sine', 'saw', 'square', 'triangle', 'pulse', 'noise', 'fm', 'super'];

/** The most notes one track can sound at once. */
export const MAX_VOICES = 8;

/** Voice count a new track starts with: enough for a chord, not the full eight. */
export const DEFAULT_TRACK_VOICES = 4;

/** A track's voice count, clamped. The sequencer and the host both read this. */
export function trackVoices(track: Track | undefined | null): number {
  const raw = Math.floor(Number(track?.voices ?? 1));
  if (!Number.isFinite(raw)) return 1;
  return Math.max(1, Math.min(MAX_VOICES, raw));
}

/**
 * Every note a cell sounds, its first voice first. A cell whose note is a
 * sentinel (off, cut) or empty sounds nothing; the chord never carries one.
 */
export function cellNotes(cell: Cell | undefined | null): number[] {
  if (!cell || cell.note === null || cell.note < 0) return [];
  const out: number[] = [cell.note];
  for (const n of cell.chord ?? []) {
    if (Number.isInteger(n) && n >= 0 && !out.includes(n)) out.push(n);
  }
  return out;
}

/**
 * Add a note to a cell as another voice. The first note becomes the primary
 * note; later notes join the chord. A track whose voice limit is too low is
 * raised to fit, up to MAX_VOICES, so the piano roll never has to replace an
 * existing note just to add one. A cell already at the limit is left alone.
 */
export function addCellNote(
  cell: Cell,
  track: Track | undefined,
  degree: number,
): 'added' | 'present' | 'full' {
  const note = Math.round(degree);
  const notes = cellNotes(cell);
  if (notes.includes(note)) return 'present';
  if (notes.length >= MAX_VOICES) return 'full';
  if (notes.length === 0) {
    cell.note = note;
    cell.chord = undefined;
  } else {
    if (track && notes.length >= trackVoices(track)) {
      track.voices = Math.min(MAX_VOICES, notes.length + 1);
    }
    cell.chord = [...(cell.chord ?? []), note];
  }
  return 'added';
}

/** Put a chord in one cell, sliced to `voices` notes. Returns how many landed. */
export function setCellNotes(cell: Cell, notes: readonly number[], voices: number): number {
  const keep = notes.filter((n) => Number.isInteger(n) && n >= 0).slice(0, Math.max(1, voices));
  if (keep.length === 0) {
    cell.note = null;
    cell.chord = undefined;
    return 0;
  }
  cell.note = keep[0]!;
  cell.chord = keep.length > 1 ? keep.slice(1) : undefined;
  return keep.length;
}

export function emptyCell(): Cell {
  return { note: null, inst: null, vol: null, fx: null };
}

/**
 * Read one cell from a saved song or an undo snapshot. Empty values must stay
 * empty: `Number(null)` is 0, so a plain numeric cast would turn every blank
 * cell into a note, an instrument and a level.
 */
export function normaliseCell(raw: unknown, lines: number, speed: number): Cell {
  const c = (raw ?? {}) as Partial<Cell>;
  const n = (v: unknown): number | null => {
    if (v === null || v === undefined || v === '') return null;
    const x = Number(v);
    return Number.isInteger(x) ? x : null;
  };
  const note = n(c.note);
  const rawChord = Array.isArray(c.chord) ? (c.chord as unknown[]) : null;
  const chord = rawChord
    ? rawChord
        .map((v) => (v === null || v === undefined || v === '' ? NaN : Number(v)))
        .filter((v) => Number.isInteger(v) && v >= 0)
    : undefined;
  const fx = c.fx && Number.isFinite(c.fx.cmd) && Number.isFinite(c.fx.val)
    ? { cmd: Math.max(0, Math.min(31, Math.round(c.fx.cmd))), val: Math.max(0, Math.min(255, Math.round(c.fx.val))) }
    : null;
  const at = Number(c.at);
  const len = Number(c.len);
  const dup = c.dup
    ? {
        count: Math.max(0, Math.min(8, Math.round(Number(c.dup.count) || 0))),
        time: Math.max(0, Math.min(256, Math.round(Number(c.dup.time) || 0))),
        chance: Math.max(0, Math.min(1, Number(c.dup.chance ?? 1))),
        vel: Math.max(0, Math.min(1, Number(c.dup.vel ?? 0.75))),
        pitch: Math.round(Math.max(-128, Math.min(128, Number(c.dup.pitch) || 0))),
      }
    : undefined;
  const out: Cell = {
    note,
    chord: chord && chord.length ? chord : undefined,
    inst: n(c.inst),
    vol: n(c.vol),
    fx,
  };
  if (Number.isFinite(at) && at > 0) {
    out.at = Math.max(0, Math.min(Math.max(1, Math.round(speed)) - 1, Math.round(at)));
  }
  if (Number.isFinite(len) && len > 0) out.len = Math.max(1, Math.min(lines * 64, Math.round(len)));
  if (dup && dup.count > 0) out.dup = dup;
  return out;
}

export function cloneCell(c: Cell): Cell {
  return {
    note: c.note,
    chord: c.chord ? [...c.chord] : undefined,
    voiceSpan: c.voiceSpan,
    inst: c.inst,
    vol: c.vol,
    fx: c.fx ? { cmd: c.fx.cmd, val: c.fx.val } : null,
    at: c.at,
    len: c.len,
    dup: c.dup ? { ...c.dup } : undefined,
  };
}

export function makePattern(tracks: number, lines = 64, name = 'Pattern'): Pattern {
  const rows: Cell[][] = [];
  for (let r = 0; r < lines; r++) {
    const row: Cell[] = [];
    for (let t = 0; t < tracks; t++) row.push(emptyCell());
    rows.push(row);
  }
  return { name, lines, rows };
}

export function defaultInstrument(): Instrument {
  return {
    name: 'Init',
    wave: 'saw',
    // A new instrument is the plainest voice there is, stored explicitly so it
    // cannot drift when the waveform map changes or goes away.
    model: { ...DEFAULT_VOICE },
    attack: 0.004,
    decay: 0.2,
    sustain: 0.6,
    release: 0.15,
    cutoff: 4200,
    res: 0.15,
    fmRatio: 2,
    fmIndex: 0.5,
    gain: 0.4,
    pan: 0.5,
    glide: 0,
    mono: false,
    fx: defaultChain(),
    source: 'osc',
    zones: [],
    // An instrument starts with the sources in place and nothing routed: the
    // matrix is visible before it is used.
    mod: defaultMod(),
  };
}

function inst(name: string, over: Partial<Instrument>): Instrument {
  // The shipped set keeps its waveform and no model of its own, so each voice is
  // still the one its name has always played — the fallback, on purpose.
  return { ...defaultInstrument(), model: undefined, name, ...over };
}

export function defaultInstruments(): Instrument[] {
  return [
    inst('Bass', {
      wave: 'saw',
      attack: 0.004,
      decay: 0.18,
      sustain: 0.45,
      release: 0.1,
      cutoff: 900,
      res: 0.3,
      gain: 0.55,
      mono: true,
    }),
    inst('Lead', {
      wave: 'square',
      attack: 0.008,
      decay: 0.12,
      sustain: 0.7,
      release: 0.18,
      cutoff: 5200,
      res: 0.2,
      gain: 0.3,
    }),
    inst('Pad', {
      wave: 'super',
      attack: 0.4,
      decay: 0.7,
      sustain: 0.85,
      release: 1.4,
      cutoff: 2400,
      res: 0.1,
      gain: 0.24,
    }),
    inst('Pluck', {
      wave: 'triangle',
      attack: 0.002,
      decay: 0.26,
      sustain: 0.0,
      release: 0.18,
      cutoff: 3600,
      res: 0.2,
      gain: 0.5,
    }),
    inst('Bell', {
      wave: 'fm',
      attack: 0.002,
      decay: 0.9,
      sustain: 0.08,
      release: 0.9,
      fmRatio: 3.5,
      fmIndex: 0.7,
      cutoff: 9000,
      gain: 0.3,
    }),
    inst('Kick', {
      wave: 'sine',
      attack: 0.001,
      decay: 0.13,
      sustain: 0.0,
      release: 0.08,
      cutoff: 700,
      gain: 0.95,
      mono: true,
    }),
    inst('Snare', {
      wave: 'noise',
      attack: 0.001,
      decay: 0.14,
      sustain: 0.0,
      release: 0.1,
      cutoff: 7000,
      gain: 0.45,
      mono: true,
    }),
    inst('Hat', {
      wave: 'noise',
      attack: 0.001,
      decay: 0.035,
      sustain: 0.0,
      release: 0.04,
      cutoff: 14000,
      gain: 0.28,
      mono: true,
    }),
  ];
}

/**
 * A track's number as the app shows it: two hex digits from 00, the same base
 * and the same spelling as the instrument list and the instrument column, so
 * track 03 is the one whose notes default to instrument 03.
 */
export function trackNum(index: number): string {
  return index.toString(16).toUpperCase().padStart(2, '0');
}

/** What a track is called until it is named something else. */
export function trackName(index: number): string {
  return `Track ${trackNum(index)}`;
}

const TRACK_NAMES = Array.from({ length: 8 }, (_, i) => trackName(i));

/**
 * The song behind “New project”: one empty 64-row pattern in 12-EDO, with the
 * instruments, tracks and returns already named. It deliberately has no notes;
 * the 12-EDO demo below is a different song and must not leak into a new one.
 * The line count is a parameter so the demo songs can start from a shorter
 * pattern without building this one only to throw it away.
 */
export function blankSong(lines = 64): Song {
  const tracks: Track[] = TRACK_NAMES.map((name) => ({
    name,
    // A new track is polyphonic. The mixer can still bring it back to one
    // voice, but the piano roll can build a chord without a detour.
    voices: DEFAULT_TRACK_VOICES,
    gain: 0.85,
    pan: 0.5,
    mute: false,
    solo: false,
    soloSafe: false,
    vca: null,
    sends: [0, 0, 0, 0],
  }));
  const patterns = [makePattern(tracks.length, lines, 'Pattern 00')];
  return {
    title: 'Untitled',
    bpm: 125,
    speed: 6,
    swing: 0,
    tempoLane: [],
    chase: true,
    // New songs play the step-effect rule the release brought: a value holds
    // until the next note. A file without this flag keeps its one-row effects.
    fxHold: true,
    audioTracks: [
      { name: 'Audio 1', gain: 0.9, mute: false, punch: false, punchIn: 0, punchOut: 64 },
      { name: 'Audio 2', gain: 0.9, mute: false, punch: false, punchIn: 0, punchOut: 64 },
    ],
    tuning: edoTuning(12, { rootHz: C0_HZ }),
    tracks,
    instruments: defaultInstruments(),
    patterns,
    order: [0],
    loopSong: true,
    loopPattern: false,
    masterGain: 0.9,
    returns: defaultReturns(),
    vcas: defaultVcas(),
    samples: {},
    video: null,
  };
}

/** True when the song names a Windows VST2 plugin, as an instrument or a live insert. */
export function songUsesVst2(song: Song): boolean {
  return song.instruments.some((inst) => {
    if (inst.plugin?.startsWith('vst2:')) return true;
    return (inst.fx ?? []).some(
      (device) =>
        device.kind === 'plugin' && Boolean(device.pluginId?.startsWith('vst2:')),
    );
  });
}

/** The 12-EDO demo: the blank song with a short pentatonic arrangement in it. */
export function defaultSong(): Song {
  const song = blankSong();
  // The demo is an arrangement, not a blank sheet: a second pattern and four
  // order steps, so the loop has somewhere to go.
  song.patterns.push(makePattern(song.tracks.length, 64, 'Pattern 01'));
  song.order = [0, 0, 1, 0];
  const p0 = song.patterns[0]!;

  // A short demo: minor pentatonic degrees, which stay musical in every EDO
  // because the interval set is expressed in steps of whatever tuning is loaded.
  const bassLine: Array<[number, number]> = [
    [0, 24],
    [8, 24],
    [16, 27],
    [24, 24],
    [32, 31],
    [40, 24],
    [48, 29],
    [56, 27],
  ];
  for (const [row, deg] of bassLine) {
    p0.rows[row]![0] = { note: deg, inst: 0, vol: null, fx: null };
  }
  // The melody is the Lead voice. It used to be played by the Pad, whose 0.4 s
  // attack and 1.4 s release are longer than the gap between notes, so every
  // note smeared into the next and the pattern read as one long chord.
  const lead: Array<[number, number]> = [
    [0, 48],
    [4, 51],
    [8, 55],
    [12, 58],
    [16, 60],
    [24, 55],
    [32, 63],
    [40, 58],
    [48, 51],
    [56, 55],
  ];
  for (const [row, deg] of lead) {
    p0.rows[row]![1] = { note: deg, inst: 1, vol: null, fx: null };
  }
  // Pad: a held triad per chord rather than a bare C4 every half bar. The bass
  // moves C · Eb · C · G · C · F · Eb under it, so Cm carries the first three
  // bars and Fm takes over at row 48 (the melody's Eb there makes it Fm7).
  const chords: Array<[number, number[]]> = [
    [0, [48, 51, 55]],
    [32, [48, 51, 55]],
    [48, [53, 56, 60]],
  ];
  for (const [row, voicing] of chords) {
    for (const [i, deg] of voicing.entries()) {
      p0.rows[row]![2 + i] = { note: deg, inst: 2, vol: 22 - i * 4, fx: null };
    }
  }
  for (let row = 2; row < 64; row += 4) {
    p0.rows[row]![7] = { note: 60, inst: 7, vol: 22, fx: null };
  }
  for (let row = 0; row < 64; row += 16) {
    p0.rows[row]![6] = { note: 48, inst: 6, vol: 30, fx: null };
  }
  p0.rows[0]![5] = { note: 36, inst: 5, vol: 40, fx: null };
  p0.rows[32]![5] = { note: 36, inst: 5, vol: 40, fx: null };

  // Pattern 01 is the B section: the same band on a Cm–Ab–Eb–Bb turn, so the
  // second order slot is music instead of 64 silent rows.
  const p1 = song.patterns[1]!;
  p1.name = 'B · Cm–Ab–Eb–Bb';
  const bRoots = [24, 24, 20, 20, 27, 27, 22, 22];
  for (let bar = 0; bar < 8; bar++) {
    const row = bar * 8;
    const root = bRoots[bar]!;
    p1.rows[row]![0] = { note: root, inst: 0, vol: 30, fx: null };
    p1.rows[row + 4]![0] = { note: root + 7, inst: 0, vol: 22, fx: null };
    p1.rows[row + 6]![0] = { note: root + 12, inst: 0, vol: 24, fx: null };
  }
  const bLead: Array<[number, number]> = [
    [0, 60],
    [2, 63],
    [4, 67],
    [6, 63],
    [8, 60],
    [10, 58],
    [12, 55],
    [14, 58],
    [16, 56],
    [18, 60],
    [20, 63],
    [22, 60],
    [24, 56],
    [26, 55],
    [28, 51],
    [30, 55],
    [32, 58],
    [34, 63],
    [36, 67],
    [38, 70],
    [40, 63],
    [42, 67],
    [44, 70],
    [46, 67],
    [48, 65],
    [50, 62],
    [52, 58],
    [54, 62],
    [56, 65],
    [58, 63],
    [60, 58],
    [62, 55],
  ];
  for (const [row, deg] of bLead) {
    p1.rows[row]![1] = { note: deg, inst: 1, vol: 24, fx: null };
  }
  const bChords: Array<[number, number[]]> = [
    [0, [48, 51, 55]],
    [16, [44, 48, 51]],
    [32, [51, 55, 58]],
    [48, [46, 50, 53]],
  ];
  for (const [row, voicing] of bChords) {
    for (const [i, deg] of voicing.entries()) {
      p1.rows[row]![2 + i] = { note: deg, inst: 2, vol: 20 - i * 4, fx: null };
    }
  }
  for (let row = 0; row < 64; row += 16) {
    p1.rows[row]![5] = { note: 36, inst: 5, vol: 40, fx: null };
  }
  for (let row = 8; row < 64; row += 16) {
    p1.rows[row]![6] = { note: 48, inst: 6, vol: 30, fx: null };
  }
  for (let row = 2; row < 64; row += 4) {
    p1.rows[row]![7] = { note: 60, inst: 7, vol: row % 8 === 2 ? 22 : 16, fx: null };
  }

  return song;
}

/** A tempo lane's value at an absolute row. Points are step changes, which is
 *  exactly what a MIDI conductor can write: playback, WAV, MIDI and score agree
 *  on a row-by-row basis instead of silently ramping only in the app. */
export function tempoAtRow(song: Song, absRow: number): number {
  const bpm = Math.max(20, Math.min(999, Number(song.bpm) || 125));
  const lane = (song.tempoLane ?? [])
    .filter((p) => p && Number.isFinite(p.row) && Number.isFinite(p.bpm))
    .map((p) => ({ row: Math.max(0, p.row), bpm: Math.max(20, Math.min(999, p.bpm)) }))
    .sort((a, b) => a.row - b.row);
  let out = bpm;
  for (const point of lane) {
    if (point.row > absRow) break;
    out = point.bpm;
  }
  return out;
}

/** Seconds one row lasts at the song's nominal tempo. */
export function rowDuration(song: Song): number {
  return (2.5 / Math.max(1, song.bpm)) * Math.max(1, song.speed);
}

export function songDurationSeconds(song: Song): number {
  // The order is walked row by row so the tempo lane can change the length of
  // the song, the same length the transport and the bounce use.
  let abs = 0;
  let seconds = 0;
  for (const ord of song.order) {
    const pat = song.patterns[ord];
    if (!pat) continue;
    for (let row = 0; row < pat.lines; row++) {
      seconds += (2.5 / Math.max(20, Math.min(999, tempoAtRow(song, abs + row)))) * Math.max(1, song.speed);
    }
    abs += pat.lines;
  }
  return seconds;
}
