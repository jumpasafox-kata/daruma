import type { MeterState } from './sequencer';
import type { FilterChain } from './fx';
import type { AmpSpec, Instrument, ModMatrix, ReturnBus, Song, VoiceModel } from './song';

/**
 * The track controller and wheel notes play on: the first track above the
 * song's own sixteen, so an audition is never silenced by a song track's fader,
 * mute or solo, and never releases a note the song is holding.
 */
export const AUDITION_TRACK = 16;
/**
 * How many notes an audition can sound at once. A chord held from the wheel
 * takes one audition track per voice, because a note on a track releases the
 * note before it — which is what keeps a monophonic preview monophonic.
 */
export const AUDITION_VOICES = 4;

/** What the app talks to: the native plugin host, the only engine there is. */
export interface TrackerEngine {
  playing: boolean;
  onRow: ((order: number, row: number) => void) | null;
  onMeters: ((state: MeterState) => void) | null;
  onStop: (() => void) | null;
  play(song: Song, order: number, row: number): Promise<boolean>;
  stop(): void;
  sendSongState(song: Song): void;
  /** Sound a controller note straight away, outside the sequencer. */
  noteOn(hz: number, instIndex: number, inst: Instrument, vel: number): void;
  noteOff(instIndex: number): void;
  /**
   * Sound several notes at once — a chord heard from the wheel before it is
   * written. One audition track per note, so none of them releases another.
   */
  chordOn(hzs: readonly number[], instIndex: number, inst: Instrument, vel: number): void;
  /** Release every audition voice. */
  chordOff(instIndex: number): void;
  /**
   * Play or retrigger one audition voice on its own track, leaving the other
   * voices sounding. The on-screen piano keys use one voice per held key.
   */
  voiceOn(voice: number, hz: number, instIndex: number, inst: Instrument, vel: number): void;
  /** Release one audition voice without touching the others. */
  voiceOff(voice: number, instIndex: number): void;
  /**
   * A live edit of an instrument's insert chain. Notes already sounding on that
   * instrument are re-filtered where they are, rather than waiting for the next
   * note.
   */
  setChain(instIndex: number, chain: FilterChain | null, model?: VoiceModel, amp?: AmpSpec): void;
  /**
   * One track's fader, live: the notes the track is already holding are mixed
   * through the new value, on the internal synth and on a hosted plugin's audio.
   */
  setTrackMix(tr: number, gain: number): void;
  /**
   * An instrument's modulation matrix. The host reads it every block, so a
   * depth moved here reaches the note that is already sounding.
   */
  setMod(instIndex: number, mod: ModMatrix | undefined): void;
  /** One track's post-fader send into one return bus. */
  setSend(tr: number, ret: number, level: number): void;
  /** Put a track's fader under a VCA, or take it out with null. */
  setVca(tr: number, vca: number | null): void;
  /** A VCA's own fader, on top of the faders of its members. */
  setVcaGain(vca: number, gain: number): void;
  /** A return bus's level, pan and single filter. */
  setReturn(index: number, bus: ReturnBus): void;
  /** Send the modular audio graph, or null for the fixed mixer. */
  sendRoutes?(song: Song): void;
}
