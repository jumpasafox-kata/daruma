import { cutoffOf, resOf, sendIndexOf, valueAt, windowFieldOf } from './automation';
import {
  MAX_RETURN,
  NOTE_CUT,
  NOTE_OFF,
  cellNotes,
  clipVoice,
  orderStartRow,
  tempoAtRow,
  trackAudible,
  frozenLaneAudible,
  type AudioClip,
  type Instrument,
  type ReturnBus,
  type SampleData,
  type Song,
  type Wave,
  type Zone,
} from './song';
import { filterChain, firstFilter, returnChain, type FilterChain, type FilterStage, type PadPosition } from './fx';
import { fadeTicks, holdsUntilNextNote, stepFilterStage, volumeLevel, zeroIsValue } from './stepfx';
import {
  AUDIO_TRACK_BASE,
  CLIP_TRACK,
  MAX_AUDIO_TRACKS,
  cellLengthTicks,
  cellStartTicks,
  chanceAt,
  clipGainAt,
  clipOffsetRows,
  clipPitchRate,
  clipRate,
  clipTrackOf,
  duplicateOf,
  rowSeconds,
  rowsSeconds,
  swingTicks,
} from './timing';
import { noteDestinations } from './routing';
import { nearestZone, zoneFor, zoneGain, zoneRatio, zoneWindow, type SampleWindow } from './samples';
import { defaultPaulStretch, normalisePaulStretch, type PaulStretch } from './paulstretch';
import { centsOf, hzOf, type Tuning } from './tuning';

/**
 * The song's schedule, as plain messages: the sequencer walks it tick by tick
 * and the native host plays what comes out. Nothing here knows how a voice is
 * built — that is the host's job, and the browser no longer has one of its own.
 */
export type Msg = Record<string, unknown> & { t: string };

function sampleOf(
  bank: Record<string, SampleData> | undefined,
  zone: Zone,
): SampleData | undefined {
  return bank?.[zone.sampleId];
}

const WAVE_INDEX: Record<Wave, number> = {
  sine: 0,
  saw: 1,
  square: 2,
  triangle: 3,
  pulse: 4,
  noise: 5,
  fm: 6,
  super: 7,
};

/** A note-on: instrument parameters plus the pitch to play. */
function voiceMsg(
  tr: number,
  instIndex: number,
  inst: Instrument,
  hz: number,
  vol: number,
  glideFrames: number,
  tuning: Tuning,
  degree: number | null,
  bpm = 96,
  samples?: Record<string, SampleData>,
  window: SampleWindow | null = null,
  rateScale = 1,
  psOverride?: PaulStretch | null,
  psKeyOverride?: string | null,
): Msg {
  // An instrument made of samples carries the one its zone picks for this
  // note: which buffer, how much faster to walk it than it was recorded, and the
  // window it reads. A window from a lane or a command wins over the zone's own,
  // so a note starting under a drawn curve begins exactly where the curve is.
  let sample: Record<string, unknown> | null = null;
  let sampleRoot: number | undefined;
  let sampleTune: number | undefined;
  if (inst.source === 'sample') {
    // The zone the note's degree and velocity fall in: a muted zone and one
    // outside the velocity range are skipped, so a note falls through to the
    // next zone over it — or to silence.
    const vel127 = Math.round(Math.max(0, Math.min(1, vol)) * 127);
    const zone = degree === null ? nearestZone(inst, 0, vel127) : zoneFor(inst, degree, vel127);
    if (zone) {
      sampleRoot = zone.root;
      sampleTune = zone.tune;
      const win: SampleWindow = window ?? zoneWindow(zone, sampleOf(samples, zone));
      sample = {
        id: zone.sampleId,
        ratio: zoneRatio(zone, hz, hzOf(tuning, zone.root)) * Math.max(0.01, rateScale),
        gain: zoneGain(zone),
        start: win.start,
        end: win.end,
        loop: win.loop,
        loopStart: win.loopStart,
        loopEnd: win.loopEnd,
      };
      // PaulStretch travels with the sample payload: a clip override wins over
      // the zone's own settings. `undefined` inherits the zone, `null` forces
      // the ordinary read head (a resample or granular clip on a PS zone).
      const ps = psOverride === undefined ? (zone.ps ?? null) : psOverride;
      if (ps) sample.ps = ps;
      // The tag names this zone for live PaulStretch edits. A clip passes its
      // own tag when it overrides the settings.
      const zoneIndex = inst.zones?.indexOf(zone) ?? -1;
      const psKey =
        psKeyOverride !== undefined ? psKeyOverride : zoneIndex >= 0 ? `zone:${zoneIndex}` : null;
      if (psKey) sample.psKey = psKey;
    }
  }
  return {
    t: 'on',
    tr,
    inst: instIndex,
    hz,
    vol,
    glide: glideFrames,
    // The degree (and zone root and tune for a sample) lets the host re-pitch
    // a scheduled note when the song's tuning changes before it plays.
    ...(degree === null ? {} : { deg: degree }),
    ...(sampleRoot === undefined ? {} : { sampleRoot, sampleTune }),
    p: {
      wave: WAVE_INDEX[inst.wave],
      src: inst.source === 'sample' ? 1 : 0,
      sample,
      a: inst.attack,
      d: inst.decay,
      s: inst.sustain,
      r: inst.release,
      cutoff: inst.cutoff,
      res: inst.res,
      fmRatio: Math.max(0.01, inst.fmRatio),
      fmIndex: inst.fmIndex,
      gain: inst.gain,
      mono: inst.mono,
      // The insert chain, which the worklet runs stage by stage after the voice.
      filt: filterChain(inst, null, bpm),
    },
  };
}

interface ChanState {
  degree: number | null;
  hz: number;
  vol: number;
  inst: number;
  /** The instrument actually holding this track's note, which is not `inst`
   *  when a cell switched instrument while a note was still sounding. */
  soundingInst: number;
  pan: number;
  fxCmd: number;
  fxVal: number;
  slideCents: number;
  detune: number;
  vibSpeed: number;
  vibDepth: number;
  glideTicks: number;
  /** The A effect: 1 is the note's own level, up to 2 for 200%. */
  fxVol: number;
  /** A fade-out in progress: ticks left and the level it takes each tick. */
  fadeLeft: number;
  fadeStep: number;
  /** This row's effect, for the ones that never hold (arpeggio, glide). */
  rowCmd: number;
  rowVal: number;
  /** True when the last note cell on this track had no explicit gate, so its
   *  voices end at the next event on the track rather than carrying on. */
  untagged: boolean;
  /** The gate token the track's current attack was scheduled with. */
  gate: number;
}

function newChan(): ChanState {
  return {
    degree: null,
    hz: 0,
    vol: 0.8,
    inst: 0,
    soundingInst: 0,
    pan: 0.5,
    fxCmd: -1,
    fxVal: 0,
    slideCents: 0,
    detune: 0,
    vibSpeed: 0,
    vibDepth: 0,
    glideTicks: 0,
    fxVol: 1,
    fadeLeft: 0,
    fadeStep: 0,
    rowCmd: -1,
    rowVal: 0,
    untagged: false,
    gate: 0,
  };
}

export { CLIP_TRACK, AUDIO_TRACK_BASE, MAX_AUDIO_TRACKS };

/** One clip lane's playback state: a lane can hold a clip while another fades. */
interface ClipChan {
  active: AudioClip | null;
  level: number;
  gate: number;
}

export interface SeqOptions {
  loopSong: boolean;
  loopPattern: boolean;
}

export interface SeqStep {
  frame: number;
  msgs: Msg[];
  rowStart?: { order: number; row: number; bpm: number };
}

/** Walks the song one tick at a time and emits scheduled messages. */
export class Sequencer {
  frame = 0;
  tick = 0;
  order: number;
  row: number;
  private chan: ChanState[];
  /** Voice state per clip channel: 17 is the original lane, 18/19 audio lanes. */
  private clipVoices = new Map<number, ChanState>();
  /** Cutoff a lane has set for an instrument, until the lane changes it again. */
  private cutoffs = new Map<number, number>();
  /** The Philtermangler pad as its two lanes have driven it, per instrument. */
  private pads = new Map<number, PadPosition>();
  private padDirty = new Set<number>();
  /** What each instrument's pad was last sent, so a still lane sends nothing. */
  private sentPads = new Map<number, PadPosition>();
  private pendingJump: number | null = null;
  private pendingBreak: number | null = null;
  private done = false;
  /** What each mixer lane last sent, so a still curve sends nothing per row. */
  private sentLanes = new Map<string, number>();
  /** The sample window each instrument's lanes and commands have left behind,
   *  as fractions of the buffer. Kept here so a note that starts later on the row
   *  begins where the lanes have taken it. */
  private windows = new Map<number, SampleWindow>();
  /** The micro-timed gate token counter. A future off with an older token is
   *  ignored by the host, so an explicit length cannot cut a later note. */
  private nextGate = 1;
  /** One playback state per clip channel, independent of the pattern channels. */
  private clipChans = new Map<number, ClipChan>();
  /** The tempo that applies to the row being generated; `next` advances it. */
  private rowBpm = 125;
  /** Chase runs once, before the first row of a start. */
  private chased = false;
  /** What each instrument's window was last sent, so a still window is silent. */
  private sentWindows = new Map<number, string>();
  /** Instruments whose window moved on this row and still need the message. */
  private windowDirty = new Set<number>();

  constructor(
    public song: Song,
    order: number,
    row: number,
    public sr: number,
    private opts: SeqOptions,
  ) {
    this.order = Math.max(0, Math.min(order, Math.max(0, song.order.length - 1)));
    this.row = row;
    const n = Math.max(1, song.tracks.length);
    this.chan = [];
    for (let i = 0; i < n; i++) this.chan.push(newChan());
    this.chooseRowTempo();
  }

  get finished(): boolean {
    return this.done;
  }

  /**
   * Follow a replacement song while keeping the current position. Undo, redo and
   * project load install a fresh object; without this the running sequencer
   * would keep playing the old curves and pattern lengths.
   */
  retarget(song: Song): void {
    this.song = song;
    this.opts.loopSong = song.loopSong;
    this.opts.loopPattern = song.loopPattern;
    const lastOrder = Math.max(0, song.order.length - 1);
    if (this.order > lastOrder) this.order = lastOrder;
  }

  private get pattern() {
    const ord = this.song.order[this.order];
    if (ord === undefined) return undefined;
    return this.song.patterns[ord];
  }

  /**
   * A transport that starts in the middle of a held note should hear it, not
   * wait for the next attack. This is the tracker version of MIDI chase: the
   * last event before the start row is replayed, with its remaining gate, and
   * audio clips start from the row they were dropped on instead of the top.
   */
  private chase(frame: number, msgs: Msg[]): void {
    if (this.song.chase === false) return;
    if (this.order === 0 && this.row === 0) return;
    const speed = Math.max(1, this.song.speed);
    const currentAbs = this.absRow();
    for (let tr = 0; tr < this.chan.length; tr++) {
      const ch = this.chan[tr]!;
      // Look back through the current pattern, then through the pattern before
      // it when the transport starts on row zero. A chase that only saw the
      // current pattern began in silence at every order boundary.
      let startRow = -1;
      let startAbs = -1;
      let startPattern = this.pattern;
      if (!startPattern) continue;
      let from = this.row - 1;
      let slot = this.order;
      let looped = 0;
      while (looped++ < Math.max(1, this.song.order.length)) {
        const candidate = this.song.patterns[this.song.order[slot] ?? 0];
        if (!candidate) break;
        for (let r = from; r >= 0; r--) {
          const cell = candidate.rows[r]?.[tr];
          if (!cell || cell.note === null) continue;
          if (cell.note === NOTE_OFF || cell.note === NOTE_CUT) {
            from = -1;
            break;
          }
          if (cellNotes(cell).length > 0) {
            startRow = r;
            startAbs = orderStartRow(this.song, slot) + r;
            startPattern = candidate;
            break;
          }
        }
        if (startRow >= 0 || from < 0 || slot === 0) break;
        // The row before the top of this pattern is the end of the previous one.
        slot--;
        const prev = this.song.patterns[this.song.order[slot] ?? 0];
        from = (prev?.lines ?? 1) - 1;
        if (from < 0) break;
      }
      if (startRow < 0 || startAbs < 0) continue;
      const cell = startPattern.rows[startRow]![tr]!;
      const notes = cellNotes(cell);
      if (notes.length === 0) continue;
      const startTicks = cellStartTicks(cell, speed);
      const len = cellLengthTicks(cell);
      const elapsed = (currentAbs - startAbs) * speed - startTicks;
      if (len !== null && elapsed >= len) continue;
      const instIndex = this.song.tracks[tr]?.inst ?? cell.inst ?? ch.inst;
      const inst = this.song.instruments[instIndex];
      if (!inst) continue;
      ch.inst = instIndex;
      ch.soundingInst = instIndex;
      ch.vol = cell.vol === null || cell.vol === undefined ? ch.vol : Math.max(0, Math.min(1, cell.vol / 64));
      // Every attack gets a gate token, including a sustained one: the next
      // event then releases exactly this cell's voices without touching an
      // earlier explicit gate that is still overlapping it.
      const gate = this.nextGate++;
      for (const degree of notes) {
        const msg = this.noteOnMsg(tr, ch, degree, 0);
        msg.at = frame;
        msg.gate = gate;
        msgs.push(msg);
      }
      if (len !== null) {
        const remainingTicks = Math.max(1, len - elapsed);
        msgs.push({
          t: 'off',
          tr,
          inst: instIndex,
          gate,
          at: frame + this.framesForTicks(currentAbs, 0, remainingTicks),
        });
      }
      ch.gate = gate;
      ch.untagged = len === null;
      ch.slideCents = 0;
    }
  }

  /**
   * Sample every lane on this row. Volume goes out as the same `vol` message the
   * volume column sends, so both engines follow it on notes already sounding;
   * cutoff is kept here and stamped onto the note-ons that follow.
   */
  private applyAutomation(msgs: Msg[]): void {
    const curves = this.pattern?.automation;
    if (!curves || curves.length === 0) return;
    for (const curve of curves) {
      const v = valueAt(curve, this.row);
      if (v === null) continue;
      // Mixer lanes: a track's fader and its sends, sent as the very messages the
      // mixer strips send, so a drawn lane and a dragged fader are one path
      // through both engines. The curve is filed under the track, not an
      // instrument.
      const send = sendIndexOf(curve.target);
      if (curve.target === 'tvol' || send !== null) {
        const tr = curve.inst;
        const track = this.song.tracks[tr];
        if (!track) continue;
        const level = Math.max(0, Math.min(1, v));
        if (curve.target === 'tvol') {
          // A muted or solo-excluded track stays silent whatever its lane says,
          // which is the same gate the mixer's fader writes through. The solo
          // state is read on the row rather than once when playback began, so a
          // solo clicked mid-play takes the lane with it and clearing it hands
          // the lane back.
          const anySolo = this.song.tracks.some((x) => x.solo);
          const gain = trackAudible(track, anySolo) ? level : 0;
          if (this.laneUnchanged('tvol', tr, gain)) continue;
          msgs.push({ t: 'gain', tr, v: gain });
        } else {
          if (this.laneUnchanged(`tsnd${send}`, tr, level)) continue;
          msgs.push({ t: 'snd', tr, ret: send, level });
        }
        continue;
      }
      if (curve.target === 'cutoff') {
        this.cutoffs.set(curve.inst, cutoffOf(v));
        continue;
      }
      // A sample window's four edges: the same message the card's numbers and a
      // command byte send, so a drawn lane, a typed command and a drag all take
      // one path into the host.
      const field = windowFieldOf(curve.target);
      if (field) {
        const w = this.windowOf(curve.inst);
        if (!w) continue;
        w[field] = Math.max(0, Math.min(1, v));
        this.windowDirty.add(curve.inst);
        continue;
      }
      // The pad's two axes: kept here and, unlike a note's cutoff, sent on every
      // row the lane moves, so a held note sweeps with the curve.
      if (curve.target === 'fcut' || curve.target === 'fres') {
        const pad = this.padOf(curve.inst);
        if (curve.target === 'fcut') pad.cutoff = cutoffOf(v);
        else pad.res = resOf(v);
        this.padDirty.add(curve.inst);
        continue;
      }
      const level = Math.max(0, Math.min(1, v));
      const hold = this.song.fxHold !== false;
      // Only tracks already holding a note of this instrument: every channel
      // starts on instrument 0, so matching `ch.inst` would turn the lane into a
      // fader for the whole mixer. A note that starts later in the row picks the
      // value up in `doRow`, where its own cell is read.
      for (let tr = 0; tr < this.chan.length; tr++) {
        const ch = this.chan[tr]!;
        // A channel that has never played holds `soundingInst` 0 by default, so
        // the note it is actually holding is what says the lane applies.
        if (ch.degree === null || ch.soundingInst !== curve.inst) continue;
        // The lane waits while a volume step effect holds the track: A, the
        // volume slide and the fade are the last word until the next note. The
        // next note reads the lane again in `doRow`, so its value is not lost.
        if (hold && (ch.fxCmd === 0x5 || ch.fxCmd === 0xa || ch.fxCmd === 0x15)) continue;
        ch.vol = level;
        msgs.push({ t: 'vol', tr, inst: curve.inst, v: this.levelOf(ch) });
      }
    }
    for (const inst of this.padDirty) {
      const pad = this.padOf(inst);
      const sent = this.sentPads.get(inst);
      if (
        sent &&
        Math.abs(sent.cutoff - pad.cutoff) < 0.25 &&
        Math.abs(sent.res - pad.res) < 0.002
      ) {
        continue;
      }
      const chain = filterChain(this.song.instruments[inst], pad, this.rowBpm);
      if (!chain) continue;
      this.sentPads.set(inst, { ...pad });
      msgs.push({ t: 'filt', inst, f: chain });
    }
    this.padDirty.clear();
    for (const inst of this.windowDirty) this.pushWindow(inst, msgs);
    this.windowDirty.clear();
  }

  /**
   * The pad an instrument's lanes drive. An axis with no lane holds the device's
   * own knob, so automating one axis leaves the other where it was set.
   */
  private padOf(inst: number): PadPosition {
    let pad = this.pads.get(inst);
    if (!pad) {
      const dev = firstFilter(this.song.instruments[inst]);
      pad = { cutoff: dev?.cutoff ?? 1800, res: dev?.res ?? 0.25 };
      this.pads.set(inst, pad);
    }
    return pad;
  }

  /**
   * The window an instrument's sample voices read, as its lanes and commands have
   * left it. Seeded from the zone the first note would pick: every position is a
   * fraction of the buffer, so a command moves the same way in whichever zone the
   * note lands on.
   */
  private windowOf(inst: number): SampleWindow | null {
    const cached = this.windows.get(inst);
    if (cached) return cached;
    const instrument = this.song.instruments[inst];
    const zone = instrument?.zones?.[0];
    if (!instrument || !zone) return null;
    const win = zoneWindow(zone, this.song.samples?.[zone.sampleId]);
    this.windows.set(inst, win);
    return win;
  }

  /** Send a window move for one instrument, unless it already holds these numbers. */
  private pushWindow(inst: number, msgs: Msg[]): void {
    const w = this.windows.get(inst);
    if (!w) return;
    const key = [w.start, w.end, w.loopStart, w.loopEnd, w.loop ? 1 : 0]
      .map((n) => n.toFixed(4))
      .join(',');
    if (this.sentWindows.get(inst) === key) return;
    this.sentWindows.set(inst, key);
    msgs.push({
      t: 'win',
      inst,
      start: w.start,
      end: w.end,
      loop: w.loop,
      loopStart: w.loopStart,
      loopEnd: w.loopEnd,
    });
  }

  /** True when a mixer lane already holds this value, so the row sends nothing. */
  private laneUnchanged(target: string, slot: number, value: number): boolean {
    const key = `${target}:${slot}`;
    const was = this.sentLanes.get(key);
    if (was !== undefined && Math.abs(was - value) < 0.002) return true;
    this.sentLanes.set(key, value);
    return false;
  }

  /** The volume lane's value for an instrument on this row, if it has one. */
  private gainAt(inst: number): number | null {
    const curves = this.pattern?.automation;
    if (!curves) return null;
    for (const curve of curves) {
      if (curve.target !== 'gain' || curve.inst !== inst) continue;
      const v = valueAt(curve, this.row);
      if (v !== null) return Math.max(0, Math.min(1, v));
    }
    return null;
  }

  private absRow(): number {
    return orderStartRow(this.song, this.order) + this.row;
  }

  /** Frames in one tick on the row currently being generated. */
  private tickFrames(): number {
    const bpm = Math.max(20, Math.min(999, this.rowBpm));
    return Math.max(1, Math.round((2.5 / bpm) * this.sr));
  }

  /**
   * Frames spanned by a run of ticks from an absolute row and an offset. A
   * tracker gate can cross a tempo-lane point, so a single row's tick length is
   * not enough: sum the tempo map row by row, exactly the way playback does.
   */
  private framesForTicks(absRow: number, atTicks: number, ticks: number): number {
    const speed = Math.max(1, this.song.speed);
    const start = Math.max(0, atTicks);
    let row = Math.max(0, absRow) + Math.floor(start / speed);
    let offset = start % speed;
    let left = Math.max(0, ticks);
    let seconds = 0;
    while (left > 0) {
      const inRow = Math.max(1, speed - offset);
      const take = Math.min(left, inRow);
      seconds += (take / speed) * rowSeconds(this.song, row);
      left -= take;
      row++;
      offset = 0;
    }
    return Math.round(seconds * this.sr);
  }

  /** Put the next row's tempo in place before its notes are measured. */
  private chooseRowTempo(): void {
    this.rowBpm = tempoAtRow(this.song, this.absRow());
  }

  /**
   * A repeat's chance. FNV-1a over the cell and attack, so a render is
   * reproducible and sounds the same as the arrangement it came from; a plain
   * Math.random would make the WAV and MIDI disagree.
   */
  private noteOnMsg(
    tr: number,
    ch: ChanState,
    degree: number,
    glideFrames: number,
    rateScale = 1,
    volume = ch.vol,
    windowOverride: SampleWindow | null = null,
    stepStage: FilterStage | null = null,
    ps?: PaulStretch | null,
    psKey?: string | null,
  ): Msg {
    const inst = this.song.instruments[ch.inst] ?? this.song.instruments[0];
    const hz = hzOf(this.song.tuning, degree);
    ch.degree = degree;
    ch.hz = hz;
    if (!inst) {
      return { t: 'cut', tr };
    }
    const cut = this.cutoffs.get(ch.inst);
    // A pad lane makes the note start where its curve is, not at the knob.
    const pad = this.padDirty.has(ch.inst) || this.pads.has(ch.inst) ? this.padOf(ch.inst) : null;
    // A window a lane or a command has moved: the note starts inside it, which is
    // also what a held note is already reading by then.
    const win = windowOverride ?? this.windows.get(ch.inst) ?? null;
    const samples = this.song.samples;
    if (cut === undefined && !pad && !stepStage) {
      return voiceMsg(
        tr,
        ch.inst,
        inst,
        hz,
        volume,
        glideFrames,
        this.song.tuning,
        degree,
        this.rowBpm,
        samples,
        win,
        rateScale,
        ps,
        psKey,
      );
    }
    // A cutoff lane becomes a lowpass at the head of the note's insert chain,
    // which is the filter both engines share: the worklet and the native host run
    // the same stages. The instrument's own cutoff opens up so the lane is the
    // one filter on the note rather than a second one under it.
    const chain = filterChain(inst, pad, this.rowBpm);
    const msg = voiceMsg(
      tr,
      ch.inst,
      { ...inst, cutoff: cut === undefined ? inst.cutoff : 20000 },
      hz,
      volume,
      glideFrames,
      this.song.tuning,
      degree,
      this.rowBpm,
      samples,
      win,
      rateScale,
      ps,
      psKey,
    );
    const p = msg.p as { filt?: FilterChain | null } | undefined;
    if (p) {
      const lane =
        cut === undefined
          ? []
          : [
              {
                t: 0,
                fc: cut,
                res: 0,
                mod: 0,
                rate: 0,
                ph: 0,
                gain: 1,
                drive: 0,
                mix: 1,
                wave: 0,
                bypass: false,
                // An automation lane moves the corner and nothing else.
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
            ];
      const step = stepStage ? [stepStage] : [];
      p.filt = {
        stages: [...step, ...lane, ...(chain?.stages ?? [])],
        gate: chain?.gate ?? null,
        // The chain's sidechain travels with it, so the note that starts under
        // a ducked channel ducks from its first block.
        duck: chain?.duck ?? null,
      };
    }
    return msg;
  }

  private levelOf(ch: ChanState): number {
    return Math.max(0, Math.min(2, ch.vol * ch.fxVol));
  }

  private pitchCents(ch: ChanState): number {
    let cents = ch.slideCents + ch.detune;
    // Arpeggio shapes its own row only, so it reads the row's command, not the
    // held one: a slide that keeps going does not turn into a warble.
    if (ch.rowCmd === 0 && ch.degree !== null) {
      const hi = (ch.rowVal >> 4) & 0xf;
      const lo = ch.rowVal & 0xf;
      const phase = this.tick % 3;
      const off = phase === 0 ? 0 : phase === 1 ? hi : lo;
      if (off !== 0) {
        cents += centsOf(this.song.tuning, ch.degree + off) - centsOf(this.song.tuning, ch.degree);
      }
    }
    return cents;
  }

  private doRow(frame: number, msgs: Msg[]): void {
    const pat = this.pattern;
    if (!pat) return;
    const row = pat.rows[this.row];
    if (!row) return;

    // Lanes first: a volume lane sets the level the row's notes start at, the
    // same path the volume column takes, so held notes follow it too.
    this.applyAutomation(msgs);
    // Clips are placed by absolute row, so they play wherever the order takes
    // them — including after a jump or a loop.
    this.doClips(msgs);

    for (let tr = 0; tr < this.chan.length; tr++) {
      const cell = row[tr];
      if (!cell) continue;
      const ch = this.chan[tr]!;

      if (cell.inst !== null) ch.inst = cell.inst;
      // A note route in the patch graph replaces the cell's instrument choice;
      // absent means the cell keeps choosing, as every older song does.
      const route = this.song.tracks[tr]?.inst;
      if (route !== undefined) ch.inst = Math.max(0, Math.min(this.song.instruments.length - 1, route));

      const hold = this.song.fxHold !== false;
      const startsNote = cell.note !== null && cell.note >= 0;
      // A new note ends whatever the column held; the row's own effect then
      // starts the next hold, exactly as SuperTracker's rule says.
      if (hold && startsNote) {
        ch.fxCmd = -1;
        ch.fxVal = 0;
      }
      let cmd = -1;
      let val = 0;
      if (cell.fx) {
        cmd = Math.max(0, Math.min(31, Math.round(cell.fx.cmd)));
        val = cell.fx.val & 0xff;
        if (val === 0 && cmd === ch.fxCmd && !zeroIsValue(cmd)) val = ch.fxVal;
        if (hold) {
          if (holdsUntilNextNote(cmd)) {
            ch.fxCmd = cmd;
            ch.fxVal = val;
          } else {
            ch.fxCmd = -1;
            ch.fxVal = 0;
          }
        } else {
          ch.fxCmd = cmd;
          ch.fxVal = val;
        }
      } else if (!hold || !holdsUntilNextNote(ch.fxCmd)) {
        ch.fxCmd = -1;
        ch.fxVal = 0;
      }
      ch.rowCmd = cmd;
      ch.rowVal = val;

      if (cell.vol !== null) {
        // The volume column is an absolute level, so it ends a held A, volume
        // slide or fade: the user has overridden the effect's value. A on this
        // same row still applies below, from the new level.
        if (cmd !== 0xa) ch.fxVol = 1;
        if (cmd !== 0xa && cmd !== 0x5 && cmd !== 0x15) {
          if (ch.fxCmd === 0x5 || ch.fxCmd === 0xa || ch.fxCmd === 0x15) ch.fxCmd = -1;
        }
        if (cmd !== 0x15) {
          ch.fadeLeft = 0;
          ch.fadeStep = 0;
        }
        ch.vol = Math.max(0, Math.min(1, cell.vol / 64));
        msgs.push({ t: 'vol', tr, inst: ch.soundingInst, v: this.levelOf(ch) });
      }
      // A new effect in the column replaces a fade; only L itself leaves one
      // running. A row with no effect lets the fade finish.
      if (cell.fx && cmd !== 0x15 && ch.fadeLeft > 0) {
        ch.fadeLeft = 0;
        ch.fadeStep = 0;
      }

      if (cmd === 6) {
        ch.pan = Math.max(0, Math.min(1, val / 255));
        msgs.push({ t: 'pan', tr, inst: ch.inst, v: ch.pan });
      } else if (cell.inst !== null) {
        const inst = this.song.instruments[ch.inst];
        if (inst) {
          ch.pan = inst.pan;
          msgs.push({ t: 'pan', tr, inst: ch.inst, v: ch.pan });
        }
      }

      // The A effect on a note's own row is stamped at the attack, not at the
      // row start: a micro-timed or swung note starts later, and its note-on
      // resets the level, so an earlier volume message would be thrown away.
      let fxAt = frame;
      if (cell.note !== null) {
        if (cell.note === NOTE_OFF || cell.note === NOTE_CUT) {
          const at =
            frame +
            (cellStartTicks(cell, this.song.speed) + swingTicks(this.song, this.song.tracks[tr], this.row)) *
              this.tickFrames();
          msgs.push({
            t: cell.note === NOTE_CUT ? 'cut' : 'off',
            tr,
            inst: ch.soundingInst,
            gate: ch.gate,
            at,
          });
          if (cell.note === NOTE_CUT) ch.degree = null;
          ch.gate = 0;
          ch.untagged = false;
        } else {
          const inst = this.song.instruments[ch.inst];
          // The new note returns every value effect to its own: pitch, vibrato,
          // the A level, a running fade and the pan. The row's own effect is
          // applied below, after the note, so a command on the note row shapes
          // that note rather than the one before it.
          const wasPitched = ch.slideCents !== 0 || ch.detune !== 0;
          const wasVibrato = ch.vibSpeed !== 0 || ch.vibDepth !== 0;
          // A fade and the A level are new effects: a new note ends them in
          // either rule, because an old song never had them to hold.
          ch.fxVol = 1;
          ch.fadeLeft = 0;
          ch.fadeStep = 0;
          // A on the note's own row shapes this attack from the start, not only
          // as a live level after it; a ratchet then keeps the level on every
          // hit. The A switch below sends the same level at the attack frame.
          if (cmd === 0xa) {
            if (hold) ch.fxVol = volumeLevel(val);
            else ch.vol = volumeLevel(val);
          }
          if (hold) {
            ch.slideCents = 0;
            ch.detune = 0;
            if (wasVibrato) {
              ch.vibSpeed = 0;
              ch.vibDepth = 0;
              msgs.push({ t: 'vib', tr, inst: ch.soundingInst, speed: 0, depth: 0 });
            }
            if (wasPitched) {
              msgs.push({ t: 'pitch', tr, inst: ch.soundingInst, cents: 0 });
            }
            const ownPan = inst?.pan;
            if (cmd !== 6 && ownPan !== undefined && Math.abs(ch.pan - ownPan) > 1e-6) {
              ch.pan = ownPan;
              msgs.push({ t: 'pan', tr, inst: ch.inst, v: ch.pan });
            }
          }
          // A filter or drive on this row is part of the attack it starts.
          const stepStage = cell.fx ? stepFilterStage(cmd, val) : null;
          // A volume lane is the last word on the level a note starts at.
          const lane = this.gainAt(ch.inst);
          if (lane !== null) ch.vol = lane;
          const tickFrames = this.tickFrames();
          let glideFrames = 0;
          if (cmd === 3 && val > 0) glideFrames = val * tickFrames;
          else if (cmd === 3) glideFrames = (inst?.glide ?? 0) * tickFrames;
          else if (inst && inst.glide > 0) glideFrames = inst.glide * tickFrames;
          const notes = cellNotes(cell);
          if (notes.length === 0) continue;
          // The cell's own micro-time and swing, then any duplicated attacks.
          // An explicit `len` becomes a note-off event sent ahead with a gate
          // token; a later attack changes the token, so the older off is ignored
          // by the host instead of cutting the new note.
          const speed = Math.max(1, this.song.speed);
          const at = cellStartTicks(cell, speed) + swingTicks(this.song, this.song.tracks[tr], this.row);
          const len = cellLengthTicks(cell);
          const dup = duplicateOf(cell);
          const attacks = [{ at, by: 0, vel: 1, chance: 1 }];
          if (dup) {
            for (let i = 1; i <= dup.count; i++) {
              attacks.push({
                at: at + i * dup.time,
                by: i * dup.pitch,
                vel: Math.pow(dup.vel, i),
                chance: dup.chance,
              });
            }
          }
          // A note with no explicit gate lasts to the next event on its track.
          // Release the previous such cell at the new attack's own frame, which
          // includes its micro-time and swing, so the sounding length agrees
          // with the bar the roll draws. An explicit gate schedules its own off
          // and is left to overlap this event as drawn.
          if (ch.untagged) {
            msgs.push({
              t: 'off',
              tr,
              inst: ch.soundingInst,
              gate: ch.gate,
              at: frame + this.framesForTicks(this.absRow(), 0, at),
            });
          }
          // One token per untagged cell, shared by its voices and duplicated
          // attacks, so the next event or a note-off releases all of them.
          const cellGate = len === null ? this.nextGate++ : 0;
          for (const attack of attacks) {
            const startFrame = frame + this.framesForTicks(this.absRow(), 0, attack.at);
            if (attack === attacks[0]) fxAt = startFrame;
            // The draw key is the absolute song row plus the attack's tick
            // offset from that row. MIDI and the score use the same contract,
            // so a chance stack cannot sound one way here and another there.
            if (
              attack.chance < 1 &&
              !chanceAt(`${this.absRow()}:${tr}:${Math.round(attack.at)}:${attack.by}`, attack.chance)
            ) {
              continue;
            }
            const gate = len === null ? cellGate : this.nextGate++;
            for (const degree of notes) {
              const msg = this.noteOnMsg(
                tr,
                ch,
                Math.max(0, degree + attack.by),
                glideFrames,
                1,
                this.levelOf(ch) * attack.vel,
                null,
                stepStage,
              );
              msg.at = startFrame;
              msg.gate = gate;
              msgs.push(msg);
            }
            if (len !== null) {
              // The gate runs through the tempo map, not just this row's tempo:
              // a note held across a tempo point ends when it is heard to end.
              const endFrame = startFrame + this.framesForTicks(this.absRow(), attack.at, len);
              msgs.push({
                t: 'off',
                tr,
                inst: ch.inst,
                gate,
                at: endFrame,
              });
            }
            ch.gate = gate;
          }
          ch.untagged = len === null;
          ch.soundingInst = ch.inst;
          ch.slideCents = 0;
        }
      }

      if (cell.fx) {
        switch (cmd) {
          case 0x5:
            // The slide replaces the A level and any running fade. Fold the
            // level the voice has now into the note's own base, so the next
            // note keeps where the slide took it.
            ch.vol = Math.max(0, Math.min(1, ch.vol * ch.fxVol));
            ch.fxVol = 1;
            break;
          case 0xa:
            // The upper half of the byte asks for up to 200% of the note's own
            // level. An older song keeps the 0–100% it was written with.
            if (hold) ch.fxVol = volumeLevel(val);
            else ch.vol = volumeLevel(val);
            msgs.push({ t: 'vol', tr, inst: ch.soundingInst, v: this.levelOf(ch), at: fxAt });
            break;
          case 0xb:
            this.pendingJump = Math.max(0, Math.min(this.song.order.length - 1, val));
            break;
          case 0xc:
            this.pendingBreak = val;
            break;
          case 0xe: {
            ch.detune = val - 128;
            msgs.push({ t: 'pitch', tr, inst: ch.soundingInst, cents: this.pitchCents(ch) });
            break;
          }
          case 0xf:
            if (val > 0 && val < 0x20) this.song.speed = val;
            else if (val >= 0x20) this.song.bpm = val;
            break;
          // A filter or drive on a row with no note reaches the voices already
          // sounding on the track. The chain is the instrument's own plus this
          // row's stage, so the step effect is one more device at its head.
          case 0x10:
          case 0x11:
          case 0x12:
          case 0x13: {
            if (!startsNote) {
              const stage = stepFilterStage(cmd, val);
              const inst = this.song.instruments[ch.soundingInst];
              const pad = inst && this.pads.has(ch.soundingInst) ? this.padOf(ch.soundingInst) : null;
              const chain = inst ? filterChain(inst, pad, this.rowBpm) : null;
              if (stage) {
                msgs.push({
                  t: 'tfilt',
                  trk: tr,
                  inst: ch.soundingInst,
                  at: frame,
                  filt: {
                    stages: [stage, ...(chain?.stages ?? [])],
                    gate: chain?.gate ?? null,
                    duck: chain?.duck ?? null,
                  },
                });
              }
            }
            break;
          }
          // Fade out: the level walks to silence in a straight line over the
          // byte's ticks. 0 takes one row, which is the shortest a tracker asks
          // for; the fade ends with the next note like every value effect.
          case 0x15: {
            const ticks = fadeTicks(val, Math.max(1, this.song.speed));
            ch.fadeLeft = ticks;
            ch.fadeStep = ch.fxVol / ticks;
            break;
          }
          // The sample window, one byte per edge: 09 start (the offset every
          // tracker has), 07 end, 08 loop in, 0D loop out. Each is a position in
          // the buffer, so the same number means the same place in every zone.
          case 0x7:
          case 0x8:
          case 0x9:
          case 0xd: {
            const which =
              cmd === 0x9
                ? 'start'
                : cmd === 0x7
                  ? 'end'
                  : cmd === 0x8
                    ? 'loopStart'
                    : 'loopEnd';
            // The instrument to move is the one actually sounding on this track,
            // which is not `ch.inst` when the cell switched under a held note.
            const target = ch.degree !== null ? ch.soundingInst : ch.inst;
            const w = this.windowOf(target);
            if (w) {
              w[which] = Math.max(0, Math.min(1, val / 255));
              this.pushWindow(target, msgs);
            }
            break;
          }
          default:
            break;
        }
      }
    }
  }

  private clipState(track: number): ClipChan {
    let state = this.clipChans.get(track);
    if (!state) {
      state = { active: null, level: -1, gate: 0 };
      this.clipChans.set(track, state);
    }
    return state;
  }

  private clipVoice(track: number): ChanState {
    let voice = this.clipVoices.get(track);
    if (!voice) {
      voice = newChan();
      this.clipVoices.set(track, voice);
    }
    return voice;
  }

  /** A clip's sample window trimmed at its head, in fractions of the buffer. */
  private clipWindow(clip: AudioClip, elapsedRows = 0): SampleWindow | null {
    const offsetRows = clipOffsetRows(clip) + Math.max(0, elapsedRows);
    const sample = this.song.samples?.[clip.sampleId];
    if (!sample || !sample.pcm[0]?.length) return null;
    const frames = sample.pcm[0].length;
    const bufferSeconds = frames / sample.rate;
    if (bufferSeconds <= 0) return null;
    const at = rowsSeconds(this.song, this.absRow() - offsetRows, offsetRows) / bufferSeconds;
    if (clip.mode === 'granular') {
      // Granular is a frozen grain around the play position: the window loops a
      // slice whose width is the Grain control in milliseconds. The clip's rate
      // still tunes and stretches the slice, so it is an audible grain cloud,
      // not a second copy of the resample path.
      const width = Math.max(0.004, Math.min(0.5, (clip.grain ?? 60) / 1000 / bufferSeconds));
      const center = Math.max(0, Math.min(1, at));
      const start = Math.max(0, Math.min(1 - width, center - width / 2));
      return {
        start,
        end: start + width,
        loop: true,
        loopStart: start,
        loopEnd: start + width,
      };
    }
    if (offsetRows <= 0) return null;
    return {
      start: Math.max(0, Math.min(1, at)),
      end: 1,
      loop: false,
      loopStart: 0,
      loopEnd: 1,
    };
  }

  /**
   * The timeline's audio clips. A clip is its own channel, so two lanes can
   * overlap and crossfade; its envelope is sampled every row, which is also how
   * the fade handles are heard without a second envelope object in the song.
   */
  private doClips(msgs: Msg[]): void {
    const clips = this.song.clips;
    if (!clips || clips.length === 0) return;
    const abs = this.absRow();
    const byTrack = new Map<number, AudioClip>();
    for (const clip of clips) {
      if (abs < clip.row || abs >= clip.row + Math.max(1, clip.rows)) continue;
      // Later clips win on one lane; the lanes are there to overlap.
      byTrack.set(clipTrackOf(clip), clip);
    }
    const tracks = new Set<number>([...this.clipChans.keys(), ...byTrack.keys()]);
    for (const tr of tracks) {
      const state = this.clipState(tr);
      const clip = byTrack.get(tr) ?? null;
      const voice = this.clipVoice(tr);
      if (!clip) {
        if (state.active) {
          msgs.push({ t: 'off', tr, inst: voice.soundingInst, gate: state.gate });
          state.active = null;
          state.gate = 0;
          state.level = -1;
        }
        continue;
      }
      const sampleVoice = clipVoice(this.song, clip);
      if (!sampleVoice) continue;
      const level = clipGainAt(clip, abs);
      const track = this.song.audioTracks?.[Math.max(0, (clip.track ?? 0))];
      const frozenSource = track?.freezeOf !== undefined ? this.song.tracks[track.freezeOf] : undefined;
      const anySolo = this.song.tracks.some((t) => t.solo);
      const muted = Boolean(track?.mute) || Boolean(frozenSource && !frozenLaneAudible(frozenSource, anySolo));
      // The lane fader lives on the host's channel strip; the clip envelope is
      // the only level applied here, so a lane at 50% is not attenuated twice.
      const laneLevel = muted ? 0 : level;
      // The first row of the clip starts the attack. A chase starts it at the
      // row the transport was dropped on, still inside the clip's envelope.
      if (!state.active || state.active !== clip) {
        if (state.active) msgs.push({ t: 'off', tr, inst: voice.soundingInst, gate: state.gate });
        voice.inst = sampleVoice.inst;
        voice.soundingInst = sampleVoice.inst;
        voice.vol = laneLevel;
        const gate = ++this.nextGate;
        const win = this.clipWindow(clip, abs - clip.row);
        // A PaulStretch clip reads its input at the pitch rate only; how long
        // it stretches is the clip's PaulStretch amount, not clipRate's tape
        // stretch. Without its own settings it inherits the zone's.
        let ps: PaulStretch | null = null;
        let rate = clipRate(clip);
        if (clip.mode === 'paulstretch') {
          const zone = this.song.instruments[sampleVoice.inst]?.zones?.find(
            (z) => z.sampleId === clip.sampleId && !z.mute,
          );
          ps = normalisePaulStretch(clip.ps ?? zone?.ps ?? defaultPaulStretch());
          rate = clipPitchRate(clip);
        }
        const clipIndex = clips.indexOf(clip);
        const psKey = clipIndex >= 0 ? `clip:${clipIndex}` : null;
        const msg = this.noteOnMsg(tr, voice, sampleVoice.root, 0, rate, laneLevel, win, null, ps, psKey);
        msg.at = this.frame;
        msg.gate = gate;
        msgs.push(msg);
        // The clip ends with an explicit gate, so a later lane event cannot
        // release it and a clip that runs past the song still stops cleanly.
        const endRow = Math.max(abs + 1, clip.row + Math.max(1, clip.rows));
        const endFrame =
          this.frame + this.framesForTicks(abs, 0, Math.max(0, endRow - abs) * Math.max(1, this.song.speed));
        msgs.push({ t: 'off', tr, inst: sampleVoice.inst, gate, at: endFrame });
        state.active = clip;
        state.gate = gate;
        state.level = laneLevel;
      } else if (Math.abs(state.level - laneLevel) > 0.002) {
        voice.vol = laneLevel;
        msgs.push({ t: 'vol', tr, inst: voice.soundingInst, v: laneLevel, at: this.frame });
        state.level = laneLevel;
      }
    }
  }

  private doTick(msgs: Msg[]): void {
    for (let tr = 0; tr < this.chan.length; tr++) {
      const ch = this.chan[tr]!;
      // A value effect that holds runs every tick, across the empty rows after
      // its own. The row's effect is separate: arpeggio and the vibrato write
      // belong to the step that asked for them.
      switch (ch.fxCmd) {
        case 0x1:
          ch.slideCents += ch.fxVal;
          msgs.push({ t: 'pitch', tr, inst: ch.soundingInst, cents: this.pitchCents(ch) });
          break;
        case 0x2:
          ch.slideCents -= ch.fxVal;
          msgs.push({ t: 'pitch', tr, inst: ch.soundingInst, cents: this.pitchCents(ch) });
          break;
        case 0x5:
          if (this.tick > 0) {
            const up = (ch.fxVal >> 4) & 0xf;
            const down = ch.fxVal & 0xf;
            ch.vol = Math.max(0, Math.min(1, ch.vol + (up - down) / 48));
            msgs.push({ t: 'vol', tr, inst: ch.soundingInst, v: this.levelOf(ch) });
          }
          break;
        default:
          break;
      }
      if (ch.rowCmd === 0 && ch.rowVal !== 0) {
        msgs.push({ t: 'pitch', tr, inst: ch.soundingInst, cents: this.pitchCents(ch) });
      }
      if (ch.rowCmd === 0x4) {
        const speed = ((ch.rowVal >> 4) & 0xf) * 0.9 + 0.4;
        const depth = (ch.rowVal & 0xf) * 9;
        ch.vibSpeed = speed;
        ch.vibDepth = depth;
        msgs.push({ t: 'vib', tr, inst: ch.soundingInst, speed, depth });
      }
      // A fade is a straight line to silence, one step a tick. It holds until
      // the next note like every value effect; reaching zero is the end of it.
      if (ch.fadeLeft > 0) {
        ch.fadeLeft -= 1;
        ch.fxVol = ch.fadeLeft > 0 ? Math.max(0, ch.fxVol - ch.fadeStep) : 0;
        msgs.push({ t: 'vol', tr, inst: ch.soundingInst, v: this.levelOf(ch) });
      }
      if (ch.fxCmd !== 0x4 && (ch.vibSpeed !== 0 || ch.vibDepth !== 0)) {
        ch.vibSpeed = 0;
        ch.vibDepth = 0;
        msgs.push({ t: 'vib', tr, inst: ch.soundingInst, speed: 0, depth: 0 });
      }
    }
  }

  /**
   * Free note connections: when a track has note edges in the patch graph,
   * each of its note messages is copied to every destination instrument with
   * the edge level as a velocity/volume scale. A track with no note edges is
   * untouched and keeps the cell or track instrument.
   */
  private applyNoteRoutes(msgs: Msg[]): Msg[] {
    const noteTypes = new Set(['on', 'off', 'cut', 'vol', 'pitch', 'vib', 'tfilt']);
    let any = false;
    for (const tr of this.song.tracks.keys()) {
      if (noteDestinations(this.song, tr) !== null) {
        any = true;
        break;
      }
    }
    if (!any) return msgs;
    const out: Msg[] = [];
    for (const m of msgs) {
      if (!noteTypes.has(m.t)) {
        out.push(m);
        continue;
      }
      const tr = Number(m.tr ?? m.trk ?? -1);
      if (!Number.isInteger(tr) || tr < 0 || tr >= this.song.tracks.length) {
        out.push(m);
        continue;
      }
      const dests = noteDestinations(this.song, tr);
      if (dests === null) {
        out.push(m);
        continue;
      }
      for (const dest of dests) {
        const copy: Msg = { ...m, inst: dest.inst };
        if (copy.t === 'on') copy.vol = Number(copy.vol ?? 1) * dest.gain;
        else if (copy.t === 'vol') copy.v = Number(copy.v ?? 1) * dest.gain;
        out.push(copy);
      }
    }
    return out;
  }

  next(): SeqStep | null {
    if (this.done) return null;
    const frame = this.frame;
    const msgs: Msg[] = [];
    let rowStart: { order: number; row: number; bpm: number } | undefined;

    if (this.tick === 0) {
      this.chooseRowTempo();
      if (!this.chased) {
        this.chased = true;
        this.chase(frame, msgs);
      }
      rowStart = { order: this.order, row: this.row, bpm: this.rowBpm };
      this.doRow(frame, msgs);
    }
    this.doTick(msgs);

    this.frame += this.tickFrames();
    this.tick++;
    const speed = Math.max(1, this.song.speed);
    if (this.tick >= speed) {
      this.tick = 0;
      this.row++;
      const pat = this.pattern;
      const lines = pat ? pat.lines : 64;
      if (this.row >= lines) {
        this.row = this.pendingBreak ?? 0;
        this.pendingBreak = null;
        if (this.pendingJump !== null) {
          this.order = this.pendingJump;
          this.pendingJump = null;
        } else if (this.opts.loopPattern) {
          // stay on this pattern
        } else {
          this.order++;
        }
        if (this.order >= this.song.order.length) {
          if (this.opts.loopSong) {
            // The loop point ends whatever a clip had started at the song's end.
            for (const [tr, voice] of this.clipVoices) {
              msgs.push({ t: 'off', tr, inst: voice.soundingInst, gate: this.clipState(tr).gate });
              this.clipState(tr).active = null;
              this.clipState(tr).gate = 0;
            }
            this.order = 0;
          }
          else {
            this.done = true;
            // A clip that ends with the song still gets its release, so a long
            // sample does not keep ringing past the last row.
            for (const [tr, voice] of this.clipVoices) {
              msgs.push({ t: 'off', tr, inst: voice.soundingInst, gate: this.clipState(tr).gate });
              this.clipState(tr).active = null;
              this.clipState(tr).gate = 0;
            }
          }
        }
      }
    }

    return { frame, msgs: this.applyNoteRoutes(msgs), rowStart };
  }
}

/**
 * The one return-bus message both engines parse: its level, its pan, and the
 * single filter stage its sends run through.
 */
export function returnMessage(index: number, bus: ReturnBus): Msg {
  return {
    t: 'ret',
    ret: index,
    gain: bus.gain,
    pan: bus.pan,
    f: returnChain(bus.type, bus.cutoff, bus.res),
  };
}

/**
 * The whole mixer as messages: master, every track's fader, pan, VCA and sends,
 * the VCA faders and the return buses. `onlyTrack` renders one stem: that track
 * alone, with its sends closed so the stem is its own channel.
 */
export function setupMessages(song: Song, onlyTrack?: number): Msg[] {
  const msgs: Msg[] = [{ t: 'master', v: song.masterGain }];
  const anySolo = song.tracks.some((t) => t.solo);
  song.tracks.forEach((t, i) => {
    const audible = onlyTrack === undefined ? trackAudible(t, anySolo) : i === onlyTrack;
    msgs.push({ t: 'gain', tr: i, v: audible ? t.gain : 0 });
    msgs.push({ t: 'pan', tr: i, v: t.pan });
    msgs.push({ t: 'vca', tr: i, vca: t.vca ?? null });
    for (let ret = 0; ret < MAX_RETURN; ret++) {
      const level = onlyTrack === undefined ? (t.sends?.[ret] ?? 0) : 0;
      msgs.push({ t: 'snd', tr: i, ret, level });
    }
  });
  for (const [i, v] of (song.vcas ?? []).entries()) {
    msgs.push({ t: 'vcag', vca: i, gain: v.gain });
  }
  for (const [i, bus] of (song.returns ?? []).entries()) {
    msgs.push(returnMessage(i, bus));
  }
  return msgs;
}

/** What the meter row paints, as the host reports it after every block. */
export interface MeterState {
  peaks: Float32Array;
  master: number;
}

