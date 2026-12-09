// A lightweight, relative CPU estimate for the load panel. This is not a
// promise about a particular machine: it is a stable comparison between the
// tracks in one song. Hosted plugins dominate the estimate, internal voices and
// insert devices follow, and frozen tracks are close to a plain audio clip.

import { chainOf } from './fx';
import { exclusiveTrackInstruments, trackInstrumentIds } from './freeze';
import {
  MAX_VOICES,
  cellNotes,
  trackVoices,
  type Instrument,
  type Song,
} from './song';

/** Estimated percent of one core at the panel's 100% mark. */
const PERCENT_PER_UNIT = 3.2;

const COST = {
  internalBase: 0.7,
  internalVoice: 0.6,
  sampleBase: 0.5,
  sampleVoice: 0.25,
  pluginBase: 6.0,
  pluginVoice: 1.1,
  filter: 0.55,
  pluginDevice: 4.5,
  kijambiya: 1.3,
  filtermangler: 0.45,
  sidechain: 0.2,
  scope: 0.05,
};

export interface TrackCpu {
  index: number;
  name: string;
  /** Estimated percent of one core, rounded to one decimal. */
  percent: number;
  peakVoices: number;
  plugins: number;
  devices: number;
  frozen: boolean;
  muted: boolean;
  detail: string;
}

export interface CpuReport {
  tracks: TrackCpu[];
  /** Sum of every track's estimate, not capped at 100. */
  total: number;
}

export interface Headroom {
  /** Master peak in dBFS, or -Infinity for silence. */
  db: number;
  /** Fill for a meter whose left edge is -54 dBFS. */
  percent: number;
  clip: boolean;
}

function clampInstrument(song: Song, index: number | undefined): Instrument | undefined {
  if (index === undefined || !Number.isFinite(index)) return undefined;
  return song.instruments[Math.max(0, Math.min(song.instruments.length - 1, Math.round(index)))];
}

/** The device count and chain cost for an instrument's active inserts. */
function chainCost(inst: Instrument | undefined): { cost: number; devices: number } {
  if (!inst) return { cost: 0, devices: 0 };
  let cost = 0;
  let devices = 0;
  for (const device of chainOf(inst)) {
    if (device.active === false || device.on === false) continue;
    devices++;
    switch (device.kind) {
      case 'plugin':
        cost += COST.pluginDevice;
        break;
      case 'filtermangler':
        cost += COST.filter;
        break;
      case 'kijambiya':
        cost += COST.kijambiya;
        break;
      case 'sidechain':
        cost += COST.sidechain;
        break;
      case 'scopes':
      case 'lissajous':
        cost += COST.scope;
        break;
      default:
        break;
    }
  }
  return { cost, devices };
}

/**
 * Estimate one track against the other tracks in this song. Only patterns the
 * order actually plays count; a pattern outside the order costs nothing.
 */
export function estimateTrackCpu(song: Song, index: number): TrackCpu {
  const track = song.tracks[index];
  const name = track?.name ?? `Track ${String(index + 1).padStart(2, '0')}`;
  if (!track) {
    return {
      index,
      name,
      percent: 0,
      peakVoices: 0,
      plugins: 0,
      devices: 0,
      frozen: false,
      muted: false,
      detail: 'missing',
    };
  }
  if (track.freeze) {
    // A shared instrument still renders for its other track, so say so rather
    // than claiming the whole chain is gone.
    const own = trackInstrumentIds(song, index);
    const exclusive = new Set(exclusiveTrackInstruments(song, index));
    const shared = own.some((id) => Boolean(song.instruments[id]) && !exclusive.has(id));
    return {
      index,
      name,
      percent: 0.2,
      peakVoices: 0,
      plugins: 0,
      devices: 0,
      frozen: true,
      muted: Boolean(track.freeze.wasMuted),
      detail: shared ? 'frozen audio · shared chain stays live' : 'frozen audio',
    };
  }

  const played = new Set<number>();
  for (const patIndex of song.order) {
    const pat = song.patterns[patIndex];
    if (!pat) continue;
    for (const row of pat.rows) {
      const cell = row[index];
      if (!cell || !cellNotes(cell).length) continue;
      const inst = track.inst ?? cell.inst ?? 0;
      played.add(inst);
    }
  }
  if (!played.size) played.add(track.inst ?? 0);

  let base = 0;
  let perVoice = 0;
  let plugins = 0;
  let devices = 0;
  let inserts = 0;
  for (const id of played) {
    const inst = clampInstrument(song, id);
    const plugin = Boolean(inst?.plugin);
    base += plugin ? COST.pluginBase : inst?.source === 'sample' ? COST.sampleBase : COST.internalBase;
    perVoice += plugin ? COST.pluginVoice : inst?.source === 'sample' ? COST.sampleVoice : COST.internalVoice;
    if (plugin) plugins++;
    const chain = chainCost(inst);
    devices += chain.devices;
    inserts += chain.cost;
  }

  // Count rows and voice peaks across the played order only. A track with a
  // four-note chord and one long note should not look the same as a busy line.
  let totalRows = 0;
  let activeRows = 0;
  let peak = 0;
  for (const patIndex of song.order) {
    const pat = song.patterns[patIndex];
    if (!pat) continue;
    for (const row of pat.rows) {
      totalRows++;
      const cell = row[index];
      const notes = cell ? cellNotes(cell).length : 0;
      if (notes > 0) {
        activeRows++;
        peak = Math.max(peak, Math.min(MAX_VOICES, notes));
      }
    }
  }
  const density = totalRows ? activeRows / totalRows : 0;
  // Charge for the voices a row actually sounds, capped by the track's limit.
  // Configured headroom is not load: a track set to four voices costs one voice
  // until a chord reaches it.
  const voices = Math.max(1, Math.min(peak, trackVoices(track)));
  const activity = totalRows ? Math.max(0.15, density) : 0.15;
  // A hosted chain keeps some cost even when the track is empty; an internal
  // voice only costs once a note is present.
  const idle = base > 0 ? 0.35 : 0;
  const active = base + perVoice * voices;
  const cost = (active * (idle + (1 - idle) * activity)) + inserts * (0.4 + 0.6 * activity);

  const percent = Math.min(100, Math.round(cost * PERCENT_PER_UNIT * 10) / 10);
  const detail: string[] = [];
  if (plugins) detail.push(`${plugins} hosted plugin${plugins === 1 ? '' : 's'}`);
  else if (played.size && [...played].some((id) => clampInstrument(song, id)?.source === 'sample')) {
    detail.push('sample');
  } else {
    detail.push('internal synth');
  }
  if (peak > 1) detail.push(`${peak} voices`);
  if (devices) detail.push(`${devices} insert${devices === 1 ? '' : 's'}`);
  if (track.mute) detail.push('muted');

  return {
    index,
    name,
    percent,
    peakVoices: peak,
    plugins,
    devices,
    frozen: false,
    muted: Boolean(track.mute),
    detail: detail.join(' · '),
  };
}

export function estimateCpu(song: Song): CpuReport {
  const tracks = song.tracks.map((_, index) => estimateTrackCpu(song, index));
  return {
    tracks,
    // The displayed total is exactly the sum of the rows. Audio-lane playback
    // is already represented by each frozen track's 0.2%.
    total: Math.round(tracks.reduce((sum, track) => sum + track.percent, 0) * 10) / 10,
  };
}

/** The real master peak, expressed as headroom below 0 dBFS. */
export function masterHeadroom(peak: number): Headroom {
  const value = Number.isFinite(peak) ? Math.max(0, peak) : 0;
  const db = value > 1e-5 ? 20 * Math.log10(value) : -Infinity;
  const dbForMeter = Number.isFinite(db) ? Math.max(-54, Math.min(0, db)) : -54;
  return {
    db,
    percent: ((dbForMeter + 54) / 54) * 100,
    clip: value >= 0.999,
  };
}
