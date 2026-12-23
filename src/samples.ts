// The sample bank: recorded audio, its project-file form, key zones, and the
// destructive edits the sample editor makes.
//
// A song carries its samples inline so a project file stays one file that can
// be sent to someone else. The bank lives at song.samples and zones point at it
// by id, so two zones (or two instruments) can share one buffer.

import { defaultInstrument, type Instrument, type SampleData, type Zone } from './song';
import { normalisePaulStretch } from './paulstretch';

/** A sample as it appears in a project file: 16-bit PCM, channels interleaved. */
export interface SampleJSON {
  name: string;
  rate: number;
  channels: number;
  /** Base64 of signed 16-bit little-endian frames. */
  data: string;
}

/** Base64 in bounded chunks: spreading a multi-megabyte array into
 *  String.fromCharCode overflows the call stack. The chunk is a multiple of
 *  three, so only the final chunk can end in padding; padding between chunks
 *  would make the joined string invalid to decode. */
const CHUNK = 0x8000 - (0x8000 % 3);

export function bytesToBase64(bytes: Uint8Array): string {
  let out = '';
  for (let i = 0; i < bytes.length; i += CHUNK) {
    out += btoa(String.fromCharCode(...bytes.subarray(i, i + CHUNK)));
  }
  return out;
}

export function base64ToBytes(b64: string): Uint8Array {
  // Older saves joined independently padded chunks. Padding at the end of one
  // chunk is legal there, but not in the middle of the joined string; split on
  // each padding run and decode the chunks separately so those files still
  // load. Current encoders use a chunk size with no interior padding.
  const chunks: string[] = [];
  let start = 0;
  for (let i = 0; i < b64.length; i++) {
    if (b64[i] !== '=') continue;
    while (i + 1 < b64.length && b64[i + 1] === '=') i++;
    chunks.push(b64.slice(start, i + 1));
    start = i + 1;
  }
  if (start < b64.length) chunks.push(b64.slice(start));
  if (chunks.length === 0) chunks.push(b64);
  const parts: Uint8Array[] = [];
  let total = 0;
  for (const chunk of chunks) {
    if (!chunk) continue;
    const bin = atob(chunk);
    const out = new Uint8Array(bin.length);
    for (let i = 0; i < bin.length; i++) out[i] = bin.charCodeAt(i);
    parts.push(out);
    total += out.length;
  }
  const bytes = new Uint8Array(total);
  let at = 0;
  for (const part of parts) {
    bytes.set(part, at);
    at += part.length;
  }
  return bytes;
}

export function channelsOf(s: SampleData): number {
  return Math.max(1, s.pcm.length);
}

export function sampleFrames(s: SampleData): number {
  let n = 0;
  for (const ch of s.pcm) n = Math.max(n, ch.length);
  return n;
}

/** Loudest absolute sample value across every channel (0..~1). */
export function samplePeak(s: SampleData): number {
  let peak = 0;
  for (const ch of s.pcm) {
    for (let i = 0; i < ch.length; i++) {
      const v = ch[i]! < 0 ? -ch[i]! : ch[i]!;
      if (v > peak) peak = v;
    }
  }
  return peak;
}

export function sampleToJSON(s: SampleData): SampleJSON {
  const channels = channelsOf(s);
  const frames = sampleFrames(s);
  const bytes = new Uint8Array(frames * channels * 2);
  let o = 0;
  for (let i = 0; i < frames; i++) {
    for (let c = 0; c < channels; c++) {
      const v = Math.max(-1, Math.min(1, s.pcm[c]?.[i] ?? 0));
      const q = v < 0 ? Math.round(v * 0x8000) : Math.round(v * 0x7fff);
      bytes[o++] = q & 0xff;
      bytes[o++] = (q >> 8) & 0xff;
    }
  }
  return { name: s.name, rate: Math.round(s.rate), channels, data: bytesToBase64(bytes) };
}

export function sampleFromJSON(raw: unknown): SampleData | null {
  const j = raw as Partial<SampleJSON> | null;
  if (!j || typeof j.data !== 'string') return null;
  const channels = Math.max(1, Math.min(2, Math.round(j.channels ?? 1)));
  const bytes = base64ToBytes(j.data);
  const frames = Math.floor(bytes.length / (2 * channels));
  if (frames <= 0) return null;
  const pcm: Float32Array[] = [];
  for (let c = 0; c < channels; c++) pcm.push(new Float32Array(frames));
  let o = 0;
  for (let i = 0; i < frames; i++) {
    for (let c = 0; c < channels; c++) {
      const lo = bytes[o++]!;
      const hi = bytes[o++]!;
      let v = (lo | (hi << 8)) << 16 >> 16;
      pcm[c]![i] = v < 0 ? v / 0x8000 : v / 0x7fff;
    }
  }
  return {
    name: typeof j.name === 'string' ? j.name : 'Sample',
    rate: Math.max(1000, Math.min(384000, Math.round(j.rate ?? 44100))),
    pcm,
  };
}

/** The bank as a project file holds it. */
export function encodeBank(bank: Record<string, SampleData> | undefined): Record<string, SampleJSON> {
  const out: Record<string, SampleJSON> = {};
  for (const [id, s] of Object.entries(bank ?? {})) out[id] = sampleToJSON(s);
  return out;
}

/**
 * A bank from anything a project file (or an older project) might hold: the
 * in-memory form with Float32 channels, the JSON form, or nothing at all.
 */
export function normaliseBank(raw: unknown): Record<string, SampleData> {
  const out: Record<string, SampleData> = {};
  if (!raw || typeof raw !== 'object') return out;
  for (const [id, value] of Object.entries(raw as Record<string, unknown>)) {
    const v = value as Partial<SampleData> & Partial<SampleJSON>;
    if (Array.isArray(v.pcm) && v.pcm.length) {
      const pcm = v.pcm.filter((c): c is Float32Array => c instanceof Float32Array).slice(0, 2);
      if (!pcm.length) continue;
      out[id] = {
        name: typeof v.name === 'string' ? v.name : id,
        rate: Math.max(1000, Math.min(384000, Math.round(v.rate ?? 44100))),
        pcm,
      };
    } else {
      const s = sampleFromJSON(value);
      if (s) out[id] = s;
    }
  }
  return out;
}

let idCounter = 0;

/** A fresh bank key, unique within the session and unlikely across projects. */
export function newSampleId(): string {
  idCounter += 1;
  return `s${idCounter.toString(36)}${Date.now().toString(36).slice(-4)}`;
}

/** A zone that answers every degree and every velocity, at unity gain. */
export function makeZone(sampleId: string, root = 24, lo = 0, hi = 127): Zone {
  return {
    sampleId,
    lo,
    hi,
    root,
    start: 0,
    end: 0,
    mute: false,
    gain: 0,
    tune: 0,
    velLo: 0,
    velHi: 127,
    loop: { on: false, start: 0, end: 0 },
  };
}

/** A zone's level trim as the engine takes it: linear, from its dB. */
export function zoneGain(zone: Zone): number {
  return Math.pow(10, Math.max(-60, Math.min(12, zone.gain || 0)) / 20);
}

/** The ratio a note plays a zone's sample at: its pitch, then the zone's tune. */
export function zoneRatio(zone: Zone, hz: number, rootHz: number): number {
  const tune = Math.max(-2400, Math.min(2400, zone.tune || 0));
  return (hz / Math.max(1e-6, rootHz)) * Math.pow(2, tune / 1200);
}

/**
 * The window the engine reads, as fractions of the sample: the form a lane, a
 * command byte and the LFO all speak. A zone's `end` of 0 means the file's end,
 * and so does a loop that was never set.
 */
export interface SampleWindow {
  start: number;
  end: number;
  loop: boolean;
  loopStart: number;
  loopEnd: number;
}

export function zoneWindow(zone: Zone, sample: SampleData | undefined): SampleWindow {
  const frames = sample ? sampleFrames(sample) : 0;
  if (frames <= 0) return { start: 0, end: 1, loop: false, loopStart: 0, loopEnd: 1 };
  const frac = (v: number, fallback: number): number => {
    if (!(v > 0)) return fallback;
    return Math.max(0, Math.min(1, v / frames));
  };
  const start = frac(zone.start, 0);
  const end = Math.max(start + 0.0005, frac(zone.end, 1));
  return {
    start,
    end,
    loop: zone.loop.on,
    loopStart: frac(zone.loop.start, start),
    loopEnd: Math.max(start + 0.0005, frac(zone.loop.end, end)),
  };
}

function wholeNumber(v: unknown, fallback: number): number {
  const n = Math.round(Number(v));
  return Number.isFinite(n) ? n : fallback;
}

function clampNumber(v: unknown, lo: number, hi: number, fallback: number): number {
  const n = Number(v);
  return Number.isFinite(n) ? Math.max(lo, Math.min(hi, n)) : fallback;
}

/** Zones from whatever a project file holds, dropping anything malformed. */
export function normaliseZones(raw: unknown): Zone[] {
  if (!Array.isArray(raw)) return [];
  const out: Zone[] = [];
  for (const z of raw) {
    if (!z || typeof z !== 'object') continue;
    const v = z as Partial<Zone>;
    if (typeof v.sampleId !== 'string' || !v.sampleId) continue;
    out.push({
      sampleId: v.sampleId,
      lo: wholeNumber(v.lo, 0),
      hi: wholeNumber(v.hi, 127),
      root: wholeNumber(v.root, 0),
      mute: !!v.mute,
      gain: clampNumber(v.gain, -60, 12, 0),
      tune: clampNumber(v.tune, -2400, 2400, 0),
      velLo: clampNumber(v.velLo, 0, 127, 0),
      velHi: clampNumber(v.velHi, 0, 127, 127),
      start: Math.max(0, wholeNumber(v.start, 0)),
      end: Math.max(0, wholeNumber(v.end, 0)),
      loop: {
        on: !!v.loop?.on,
        start: Math.max(0, wholeNumber(v.loop?.start, 0)),
        end: Math.max(0, wholeNumber(v.loop?.end, 0)),
      },
      ...(v.ps ? { ps: normalisePaulStretch(v.ps) } : {}),
    });
  }
  return out;
}

/**
 * The zone that should sound a degree at this velocity, or null when nothing
 * covers it. A muted zone and one whose velocity range does not include the
 * note are both skipped, which is what lets zones stack: the next zone over the
 * same degrees answers instead, and silence when there is none.
 */
export function zoneFor(inst: Instrument, degree: number, vel = 127): Zone | null {
  for (const z of inst.zones ?? []) {
    if (!zoneAnswers(z, degree, vel)) continue;
    return z;
  }
  return null;
}

/** Whether a zone sounds this degree at this velocity at all. */
export function zoneAnswers(zone: Zone, degree: number, vel: number): boolean {
  if (zone.mute) return false;
  const lo = Math.min(zone.lo, zone.hi);
  const hi = Math.max(zone.lo, zone.hi);
  if (degree < lo || degree > hi) return false;
  const vlo = Math.min(zone.velLo ?? 0, zone.velHi ?? 127);
  const vhi = Math.max(zone.velLo ?? 0, zone.velHi ?? 127);
  return vel >= vlo && vel <= vhi;
}

/**
 * The zone closest to a degree, for a preview with no degree of its own. `vel`
 * is accepted so a caller can pass the velocity it is about to play at; the
 * nearest zone answers either way, since a preview is a way of hearing a zone
 * rather than a note in the song.
 */
export function nearestZone(inst: Instrument, degree: number, _vel = 127): Zone | null {
  let best: Zone | null = null;
  let bestDist = Infinity;
  for (const z of inst.zones ?? []) {
    if (z.mute) continue;
    const lo = Math.min(z.lo, z.hi);
    const hi = Math.max(z.lo, z.hi);
    const dist = degree < lo ? lo - degree : degree > hi ? degree - hi : 0;
    if (dist < bestDist) {
      bestDist = dist;
      best = z;
    }
  }
  // A preview at a velocity no zone answers still plays the nearest zone, so a
  // soft-only layer can be heard from the list without arming it. Only a muted
  // zone is left out, because mute is a decision about the whole zone.
  return best;
}

/** An AudioBuffer from a decode, as a bank entry. */
export function sampleFromAudioBuffer(name: string, buffer: AudioBuffer): SampleData {
  const pcm: Float32Array[] = [];
  const channels = Math.min(2, Math.max(1, buffer.numberOfChannels));
  for (let c = 0; c < channels; c++) pcm.push(new Float32Array(buffer.getChannelData(c)));
  return { name, rate: buffer.sampleRate, pcm };
}

/* --------------------------------------------------------------- editing */

function cloneChannels(s: SampleData): Float32Array[] {
  return s.pcm.map((c) => new Float32Array(c));
}

/** The part of a sample between two frame positions, as a new sample. */
export function sliceSample(s: SampleData, start: number, end: number): SampleData {
  const frames = sampleFrames(s);
  const a = Math.max(0, Math.min(frames, Math.round(Math.min(start, end))));
  const b = Math.max(0, Math.min(frames, Math.round(Math.max(start, end))));
  if (b - a < 1) return { ...s, pcm: cloneChannels(s) };
  return { ...s, pcm: s.pcm.map((c) => c.slice(a, b)) };
}

/* --------------------------------------------------------------- slicing */

/** How a sample editor divides a range: equal spans, or at detected hits. */
export type SliceMode = 'equal' | 'transient';

/** One playable span of a sample. The frames index the original buffer. */
export interface SliceSpan {
  start: number;
  end: number;
}

function sampleMonoAt(sample: SampleData, frame: number): number {
  let sum = 0;
  for (const ch of sample.pcm) sum += ch[frame] ?? 0;
  return sample.pcm.length ? sum / sample.pcm.length : 0;
}

/**
 * Find attack points in a sample range. The detector follows the rise of a
 * short-window RMS envelope in decibels, keeps local peaks above a threshold
 * that adapts to the nearby rises, and moves each hit back to the quietest
 * frame just before it. Working in decibels is what lets a quiet hat and a
 * loud kick both count as hits; a linear detector mostly finds the loud one.
 *
 * The first point is always `start`. Sensitivity is 0..1, where a higher value
 * finds more hits. The result is sorted and at least 50 ms apart.
 */
export function detectTransients(
  sample: SampleData,
  start: number,
  end: number,
  sensitivity: number,
): number[] {
  const frames = sampleFrames(sample);
  const from = Math.max(0, Math.min(frames, Math.round(Math.min(start, end))));
  const to = Math.max(from, Math.min(frames, Math.round(Math.max(start, end))));
  if (to - from < 2) return [from];

  const rate = Math.max(1, sample.rate);
  const window = Math.max(16, Math.round(rate / 200)); // about 5 ms
  if (to - from < window * 3) return [from];
  const hop = Math.max(1, Math.floor(window / 2));
  const count = Math.floor((to - from - window) / hop) + 1;

  // One log-energy value per window, then the positive rise between values.
  const energy = new Float32Array(count);
  for (let w = 0; w < count; w++) {
    const at = from + w * hop;
    let sum = 0;
    for (let i = at; i < at + window; i++) {
      const v = sampleMonoAt(sample, i);
      sum += v * v;
    }
    const rms = Math.sqrt(sum / window);
    energy[w] = 20 * Math.log10(Math.max(rms, 1e-6));
  }
  const rise = new Float32Array(count);
  for (let i = 1; i < count; i++) rise[i] = Math.max(0, energy[i]! - energy[i - 1]!);

  const sens = Math.max(0, Math.min(1, sensitivity));
  const quiet = (1 - sens) * (1 - sens);
  const localFactor = 1 + 3 * quiet;
  const floorDb = 1 + 12 * quiet;
  const localHalf = Math.max(2, Math.round(rate / 10 / hop));
  const minGap = Math.max(1, Math.round(rate / 20));

  const points = [from];
  let last = from;
  for (let i = 1; i < count - 1; i++) {
    const value = rise[i]!;
    if (value < floorDb) continue;
    // Keep the crest of a rise, not every window along its slope.
    if (value < rise[i - 1]! || value < rise[i + 1]!) continue;

    let localSum = 0;
    let localCount = 0;
    const lo = Math.max(0, i - localHalf);
    const hi = Math.min(count - 1, i + localHalf);
    for (let j = lo; j <= hi; j++) {
      localSum += rise[j]!;
      localCount += 1;
    }
    if (value < (localSum / Math.max(1, localCount)) * localFactor) continue;

    const hit = from + i * hop;
    if (hit <= last + minGap || hit >= to) continue;

    // Start in the dip before the attack, not halfway up it.
    let onset = hit;
    let quietest = Infinity;
    const searchFrom = Math.max(last + 1, hit - window, from);
    const step = Math.max(1, Math.floor(window / 32));
    for (let f = searchFrom; f <= hit; f += step) {
      const amp = Math.abs(sampleMonoAt(sample, f));
      if (amp < quietest) {
        quietest = amp;
        onset = f;
      }
    }
    if (onset <= last + Math.floor(minGap / 2)) continue;
    points.push(onset);
    last = onset;
    if (points.length >= 128) break;
  }
  return points;
}

/**
 * Divide a sample range into playable spans. Equal mode uses `count`; transient
 * mode ignores it and follows the detected attacks. The spans cover the range
 * exactly, with no gaps and no overlaps.
 */
export function planSlices(
  sample: SampleData,
  start: number,
  end: number,
  mode: SliceMode,
  count = 8,
  sensitivity = 0.5,
): SliceSpan[] {
  const frames = sampleFrames(sample);
  const from = Math.max(0, Math.min(frames, Math.round(Math.min(start, end))));
  const to = Math.max(from, Math.min(frames, Math.round(Math.max(start, end))));
  if (to - from < 2) return [];

  let bounds: number[];
  if (mode === 'transient') {
    bounds = detectTransients(sample, from, to, sensitivity);
    bounds.push(to);
  } else {
    const n = Math.max(2, Math.min(64, Math.round(count) || 8));
    bounds = [from];
    for (let i = 1; i < n; i++) bounds.push(from + Math.round(((to - from) * i) / n));
    bounds.push(to);
  }

  // Detection can return a point at the range edge. Keep the order and drop
  // duplicates, so a zero-length slice never reaches the zone table.
  const points: number[] = [];
  for (const raw of bounds) {
    const f = Math.max(from, Math.min(to, Math.round(raw)));
    if (points.length === 0 || f > points[points.length - 1]!) points.push(f);
  }
  if (points[0] !== from) points.unshift(from);
  if (points[points.length - 1] !== to) points.push(to);

  const spans: SliceSpan[] = [];
  for (let i = 0; i + 1 < points.length; i++) {
    const a = points[i]!;
    const b = points[i + 1]!;
    if (b > a) spans.push({ start: a, end: b });
  }
  return spans;
}

/**
 * Make a playable instrument from a sample's slices. Every zone points at the
 * same buffer, so the audio is stored once; only the window differs. Each slice
 * gets its own degree, and its root is that degree, so every key plays its span
 * at the sample's recorded pitch. `firstDegree` is the degree of the first
 * slice; pass the octave base the keyboard is on to make the slices playable at
 * once.
 */
export function sliceInstrument(
  sampleId: string,
  sampleName: string,
  spans: readonly SliceSpan[],
  firstDegree: number,
): Instrument {
  const first = Math.max(0, Math.round(Number.isFinite(firstDegree) ? firstDegree : 0));
  return {
    ...defaultInstrument(),
    name: `${sampleName.trim() || 'Sample'} slices`,
    source: 'sample',
    plugin: undefined,
    pluginState: undefined,
    mono: false,
    gain: 0.6,
    zones: spans.map((span, i) => {
      const degree = first + i;
      const zone = makeZone(sampleId, degree, degree, degree);
      zone.start = span.start;
      zone.end = span.end;
      zone.loop = { on: false, start: 0, end: 0 };
      return zone;
    }),
  };
}

/** Fade a range to silence (`dir` 1) or up from it (-1), linear. */
export function fadeSample(s: SampleData, start: number, end: number, dir: 1 | -1): SampleData {
  const frames = sampleFrames(s);
  const a = Math.max(0, Math.min(frames, Math.round(Math.min(start, end))));
  const b = Math.max(0, Math.min(frames, Math.round(Math.max(start, end))));
  const pcm = cloneChannels(s);
  const n = b - a;
  if (n < 2) return { ...s, pcm };
  for (const ch of pcm) {
    for (let i = 0; i < n; i++) {
      const w = dir === 1 ? 1 - i / (n - 1) : i / (n - 1);
      ch[a + i] = (ch[a + i] ?? 0) * w;
    }
  }
  return { ...s, pcm };
}

/** Scale the whole sample by a gain in decibels. */
export function gainSample(s: SampleData, db: number): SampleData {
  const g = Math.pow(10, db / 20);
  const pcm = cloneChannels(s);
  for (const ch of pcm) {
    for (let i = 0; i < ch.length; i++) ch[i] = Math.max(-1, Math.min(1, (ch[i] ?? 0) * g));
  }
  return { ...s, pcm };
}

/** Bring the loudest peak to 0.99. */
export function normalizeSample(s: SampleData): SampleData {
  const peak = samplePeak(s);
  if (peak <= 1e-6) return { ...s, pcm: cloneChannels(s) };
  return gainSample(s, 20 * Math.log10(0.99 / peak));
}

export function reverseSample(s: SampleData): SampleData {
  return { ...s, pcm: s.pcm.map((c) => c.slice().reverse()) };
}

/** Mix the channels down to one, for a sample that should not be stereo. */
export function mixToMono(s: SampleData): SampleData {
  if (s.pcm.length < 2) return { ...s, pcm: cloneChannels(s) };
  const frames = sampleFrames(s);
  const mono = new Float32Array(frames);
  for (let i = 0; i < frames; i++) {
    let sum = 0;
    for (const ch of s.pcm) sum += ch[i] ?? 0;
    mono[i] = sum / s.pcm.length;
  }
  return { ...s, pcm: [mono] };
}

/** Rename is an edit like any other: the editor hands back a new object. */
export function renameSample(s: SampleData, name: string): SampleData {
  return { ...s, name };
}
