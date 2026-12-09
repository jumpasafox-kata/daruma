// Placement helpers for a frozen track. The render and decode live in main;
// these are the parts that decide where the audio goes and how long its clip is.

import { rowSeconds } from './timing';
import { cellNotes, clipVoice, type AudioClip, type Song } from './song';

/** The track a frozen clip belongs to, found by sample — never by its lane. */
export function frozenTrackForClip(song: Song, clip: Pick<AudioClip, 'sampleId'>): number {
  if (!clip.sampleId) return -1;
  return song.tracks.findIndex((track) => track.freeze?.sampleId === clip.sampleId);
}

/**
 * Move a freeze to the lane the clip is now on. This is the load-time repair
 * for a file saved before the lane selector was locked. It restores the old
 * lane, saves the new lane's own gain and mute, and marks the new lane as the
 * frozen source's channel. Returns false without changing anything when the
 * clip does not belong to the freeze or the target lane has another owner.
 */
export function adoptFrozenLane(song: Song, trackIndex: number, clip: AudioClip): boolean {
  const track = song.tracks[trackIndex];
  const frozen = track?.freeze;
  if (!track || !frozen || clip.sampleId !== frozen.sampleId) return false;
  const lanes = song.audioTracks ?? [];
  const next = Math.max(0, Math.min(lanes.length - 1, Math.round(clip.track ?? 0)));
  if (next === frozen.lane) return true;
  const nextLane = lanes[next];
  if (!nextLane) return false;
  if (nextLane.freezeOf !== undefined && nextLane.freezeOf !== trackIndex) return false;

  const oldLane = lanes[frozen.lane];
  if (oldLane) {
    oldLane.gain = Math.max(0, Math.min(1, frozen.laneGain));
    oldLane.mute = Boolean(frozen.laneMute);
    if (oldLane.freezeOf === trackIndex) delete oldLane.freezeOf;
  }
  frozen.lane = next;
  frozen.laneGain = nextLane.gain;
  frozen.laneMute = nextLane.mute;
  nextLane.gain = Math.max(0, Math.min(1, track.gain));
  nextLane.mute = false;
  nextLane.freezeOf = trackIndex;
  clip.track = next;
  return true;
}

/**
 * The first audio lane with no clips. A freeze clip covers the whole song, so
 * it cannot share a lane with an existing clip without masking it.
 */
export function chooseFreezeLane(song: Song): number | null {
  const lanes = song.audioTracks ?? [];
  const clips = song.clips ?? [];
  for (let lane = 0; lane < lanes.length; lane++) {
    if (!clips.some((clip) => Math.max(0, clip.track ?? 0) === lane)) return lane;
  }
  return null;
}

/**
 * How many rows the frozen audio runs for. The bounce carries a short tail, and
 * a tempo map means rows are not a fixed number of seconds.
 */
export function rowsForSeconds(song: Song, seconds: number): number {
  let rows = 0;
  let at = 0;
  const limit = 200_000;
  while (at < seconds && rows < limit) {
    at += rowSeconds(song, rows);
    rows++;
  }
  return Math.max(1, rows);
}

/** Every instrument this track can sound through, in the played order. */
export function trackInstrumentIds(song: Song, trackIndex: number): number[] {
  const track = song.tracks[trackIndex];
  if (!track) return [];
  const ids = new Set<number>();
  if (track.inst !== undefined) ids.add(Math.max(0, Math.round(track.inst)));
  for (const patIndex of song.order) {
    const pat = song.patterns[patIndex];
    if (!pat) continue;
    for (const row of pat.rows) {
      const cell = row[trackIndex];
      if (!cell || !cellNotes(cell).length) continue;
      ids.add(Math.max(0, Math.round(track.inst ?? cell.inst ?? 0)));
    }
  }
  return [...ids];
}

/**
 * Instruments used only by this track. Suspending one cannot silence another
 * track's notes, so a freeze can stop its plugin and inserts without changing
 * the rest of the song.
 */
export function exclusiveTrackInstruments(song: Song, trackIndex: number): number[] {
  const own = trackInstrumentIds(song, trackIndex);
  if (!own.length) return [];
  const shared = new Set<number>();
  song.tracks.forEach((_, index) => {
    if (index === trackIndex) return;
    for (const id of trackInstrumentIds(song, index)) shared.add(id);
  });
  // Audio clips borrow an instrument too. Suspending that instrument would
  // silence a clip that has nothing to do with this track.
  for (const clip of song.clips ?? []) {
    const voice = clipVoice(song, clip);
    if (voice) shared.add(voice.inst);
  }
  return own.filter((id) => !shared.has(id) && Boolean(song.instruments[id]));
}
