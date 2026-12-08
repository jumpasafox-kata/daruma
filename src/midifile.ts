// Standard MIDI Files, tuning-aware.
//
// Daruma stores every note as a degree of whatever tuning is loaded, so a 31-EDO
// line has no direct MIDI note number. Export writes each note as the nearest
// 12-EDO semitone plus the remainder in cents as a pitch bend on that note's
// channel; import does the reverse: read the sounding pitch (note number plus
// bend), then land on the nearest degree of the *current* song tuning. A 12-EDO
// file imported into a 31-EDO song therefore becomes 31-EDO degrees on the same
// pitches, not 31 unrelated semitones.
//
// One tracker track owns one MIDI channel, which is what lets a track carry its
// own bend. Bend range is declared as ±2 semitones (RPN 0) at the start of every
// channel. That is deliberately *not* framed as MPE: MPE reserves channel 1 as a
// master channel that must not play notes, and here every channel may. A DAW
// that understands plain per-channel bends plays the file as written; notes that
// overlap on one channel share that channel's bend.

import { NOTE_CUT, NOTE_OFF, cellNotes, trackNum, type Song, type TempoPoint } from './song';
import { cellLengthTicks, cellStartTicks, chanceAt, duplicateOf, swingTicks } from './timing';
import { degreeNearHz, hzOf, type Tuning } from './tuning';

/** Pulses per quarter note in every file this module writes. */
export const PPQ = 480;
/** Declared pitch bend range, in cents (±2 semitones). */
export const BEND_CENTS = 200;
const MAX_CHANNELS = 16;

/* --------------------------------------------------------------- writing */

class Writer {
  bytes: number[] = [];

  u8(v: number): void {
    this.bytes.push(v & 0xff);
  }

  u16(v: number): void {
    this.u8(v >> 8);
    this.u8(v);
  }

  u32(v: number): void {
    this.u8(v >>> 24);
    this.u8(v >>> 16);
    this.u8(v >>> 8);
    this.u8(v);
  }

  /** A MIDI variable-length quantity: 7 bits per byte, high bit = continue. */
  vlq(v: number): void {
    let n = Math.max(0, Math.floor(v));
    const out = [n & 0x7f];
    n = Math.floor(n / 128);
    while (n > 0) {
      out.unshift((n & 0x7f) | 0x80);
      n = Math.floor(n / 128);
    }
    for (const b of out) this.bytes.push(b);
  }

  ascii(s: string): void {
    for (let i = 0; i < s.length; i++) this.u8(s.charCodeAt(i));
  }
}

interface TimedEvent {
  tick: number;
  /** Same-tick ordering: 0 setup, 1 note off, 2 controllers, 3 note on. */
  rank: number;
  bytes: number[];
}

function channelEvent(status: number, data1: number, data2: number): number[] {
  return [status & 0xff, data1 & 0x7f, data2 & 0x7f];
}

function bendBytes(channel: number, value: number): number[] {
  const v = Math.max(0, Math.min(16383, Math.round(value)));
  return [0xe0 | (channel & 0x0f), v & 0x7f, (v >> 7) & 0x7f];
}

/** The 12-EDO note nearest a frequency, and how many cents sharp it is. */
export function nearestSemitone(hz: number): { note: number; cents: number } {
  const exact = 69 + 12 * Math.log2(Math.max(1e-6, hz) / 440);
  const note = Math.max(0, Math.min(127, Math.round(exact)));
  const hzOfNote = 440 * Math.pow(2, (note - 69) / 12);
  return { note, cents: 1200 * Math.log2(Math.max(1e-6, hz) / hzOfNote) };
}

/** One track's sounding note, in absolute MIDI ticks. */
interface Span {
  start: number;
  end: number;
  note: number;
  cents: number;
  velocity: number;
}

/** Serialise one MTrk chunk body with delta times. */
function trackChunk(events: TimedEvent[]): number[] {
  const sorted = events
    .map((e, i) => ({ e, i }))
    .sort((a, b) => a.e.tick - b.e.tick || a.e.rank - b.e.rank || a.i - b.i)
    .map((x) => x.e);
  const out: number[] = [];
  let last = 0;
  const push = (v: number) => out.push(v & 0xff);
  const vlq = (v: number) => {
    let n = Math.max(0, Math.floor(v));
    const buf = [n & 0x7f];
    n = Math.floor(n / 128);
    while (n > 0) {
      buf.unshift((n & 0x7f) | 0x80);
      n = Math.floor(n / 128);
    }
    for (const b of buf) push(b);
  };
  for (const ev of sorted) {
    vlq(ev.tick - last);
    last = ev.tick;
    for (const b of ev.bytes) push(b);
  }
  // End of track.
  vlq(0);
  push(0xff);
  push(0x2f);
  push(0x00);
  return out;
}

function textMeta(kind: number, text: string): number[] {
  const bytes = [...text].slice(0, 120).map((c) => (c.charCodeAt(0) < 0x80 ? c.charCodeAt(0) : 0x3f));
  return [0xff, kind, bytes.length, ...bytes];
}

/**
 * A Standard MIDI File of the whole song: a conductor track with tempo and
 * time signature, then one track per song track, each on its own channel.
 * Deterministic: the same song always produces the same bytes.
 */
export function encodeMidi(song: Song, opts: { path?: string } = {}): Uint8Array {
  // `path` is accepted for callers that name the file they are about to write;
  // the bytes never depend on it, so the same song always encodes identically.
  void opts.path;
  const bpm = Math.max(20, Math.min(999, song.bpm));
  const speed = Math.max(1, Math.round(song.speed));
  const ticksPerRow = Math.max(1, Math.round((speed * PPQ) / 24));
  const ticksPerTick = ticksPerRow / speed;

  // Flatten the order list into one timeline of rows, so pattern repeats and
  // jumps come out as the song actually plays.
  const timeline: Array<{ pattern: number; row: number }> = [];
  const order = song.order.length ? song.order : [0];
  for (const ord of order) {
    const pat = song.patterns[Math.max(0, Math.min(song.patterns.length - 1, ord | 0))];
    if (!pat) continue;
    for (let r = 0; r < pat.lines; r++) timeline.push({ pattern: ord | 0, row: r });
  }
  const totalRows = timeline.length;
  const channels = Math.min(MAX_CHANNELS, Math.max(1, song.tracks.length));

  const chunks: number[][] = [];

  /* Conductor: tempo and 4/4, the two things a type-1 file must state. */
  const conductor: TimedEvent[] = [];
  conductor.push({ tick: 0, rank: 0, bytes: textMeta(0x03, 'Daruma') });
  const usPerQuarter = Math.round(60000000 / bpm);
  conductor.push({
    tick: 0,
    rank: 0,
    bytes: [
      0xff,
      0x51,
      0x03,
      (usPerQuarter >> 16) & 0xff,
      (usPerQuarter >> 8) & 0xff,
      usPerQuarter & 0xff,
    ],
  });
  // The tempo lane is a conductor map, not a property of one track. A point
  // is written at the row it names, so a DAW follows the same tempo the
  // sequencer and the WAV bounce hear.
  for (const point of (song.tempoLane ?? []).slice().sort((a, b) => a.row - b.row)) {
    const us = Math.round(60000000 / Math.max(20, Math.min(999, point.bpm)));
    if (point.row < 0 || us === usPerQuarter) continue;
    conductor.push({
      tick: point.row * ticksPerRow,
      rank: 0,
      bytes: [0xff, 0x51, 0x03, (us >> 16) & 0xff, (us >> 8) & 0xff, us & 0xff],
    });
  }
  conductor.push({ tick: 0, rank: 0, bytes: [0xff, 0x58, 0x04, 0x04, 0x02, 0x18, 0x08] });
  chunks.push(trackChunk(conductor));

  for (let ch = 0; ch < channels; ch++) {
    const events: TimedEvent[] = [];
    const name = song.tracks[ch]?.name ?? `Track ${trackNum(ch)}`;
    events.push({ tick: 0, rank: 0, bytes: textMeta(0x03, name) });
    events.push({ tick: 0, rank: 0, bytes: [0xff, 0x20, 0x01, ch] });

    // Pitch bend range = ±2 semitones, stated explicitly so a DAW whose default
    // differs still places the residual cents correctly.
    events.push({ tick: 0, rank: 0, bytes: channelEvent(0xb0 | ch, 101, 0) });
    events.push({ tick: 0, rank: 0, bytes: channelEvent(0xb0 | ch, 100, 0) });
    events.push({ tick: 0, rank: 0, bytes: channelEvent(0xb0 | ch, 6, 2) });
    events.push({ tick: 0, rank: 0, bytes: channelEvent(0xb0 | ch, 38, 0) });
    events.push({ tick: 0, rank: 0, bytes: bendBytes(ch, 8192) });
    events.push({ tick: 0, rank: 0, bytes: channelEvent(0xb0 | ch, 7, 100) });

    // Walk the track once and collect spans. A note with no explicit length
    // runs until the next note, off or cut on its track; one with a length is a
    // gate of its own, and the micro-time shifts the attack inside the row.
    const spans: Span[] = [];
    const cellAt = (i: number) => {
      const at = timeline[i];
      return at ? song.patterns[at.pattern]?.rows[at.row]?.[ch] : undefined;
    };
    const startTickOf = (i: number, cell: ReturnType<typeof cellAt>): number => {
      const speed = Math.max(1, song.speed);
      // Swing is pattern-local, exactly as the sequencer applies it; a
      // pattern's first row is on the beat wherever its order entry starts.
      const at =
        cellStartTicks(cell, speed) +
        swingTicks(song, song.tracks[ch], timeline[i]?.row ?? i);
      return i * ticksPerRow + at * ticksPerTick;
    };
    const nextEventTick = (i: number): number => {
      for (let n = i + 1; n < totalRows; n++) {
        const c = cellAt(n);
        if (c && c.note !== null && c.note !== undefined) return startTickOf(n, c);
      }
      return totalRows * ticksPerRow;
    };
    for (let i = 0; i < totalRows; i++) {
      const cell = cellAt(i);
      if (!cell) continue;
      const tick = i * ticksPerRow;

      if (cell.inst !== null && cell.inst !== undefined) {
        // Program change carries one data byte: writing a third would shift
        // every event after it.
        const program = Math.abs(cell.inst) % 128;
        events.push({ tick, rank: 2, bytes: [0xc0 | ch, program] });
      }
      if (cell.vol !== null && cell.vol !== undefined) {
        const v = Math.round((Math.max(0, Math.min(64, cell.vol)) / 64) * 127);
        events.push({ tick, rank: 2, bytes: channelEvent(0xb0 | ch, 7, v) });
      }

      if (cell.note === null || cell.note === undefined) continue;
      if (cell.note === NOTE_OFF || cell.note === NOTE_CUT) {
        if (cell.note === NOTE_CUT) {
          // A cut is a hard stop: silence the channel, whatever was sounding.
          events.push({ tick, rank: 1, bytes: channelEvent(0xb0 | ch, 123, 0) });
        }
        continue;
      }

      const base = startTickOf(i, cell);
      const len = cellLengthTicks(cell);
      const end = len === null ? nextEventTick(i) : base + len * ticksPerTick;
      const dup = duplicateOf(cell);
      const attacks = [{ at: 0, by: 0, vel: 1, chance: 1 }];
      if (dup) {
        for (let n = 1; n <= dup.count; n++) {
          attacks.push({
            at: n * dup.time * ticksPerTick,
            by: n * dup.pitch,
            vel: Math.pow(dup.vel, n),
            chance: dup.chance,
          });
        }
      }
      for (const attack of attacks) {
        const attackTick = Math.round((base - i * ticksPerRow) / ticksPerTick + attack.at / ticksPerTick);
        if (
          attack.chance < 1 &&
          !chanceAt(`${i}:${ch}:${attackTick}:${attack.by}`, attack.chance)
        ) continue;
        for (const degree of cellNotes(cell)) {
          const hz = hzOf(song.tuning, Math.max(0, degree + attack.by));
          const { note, cents } = nearestSemitone(hz);
          const velocity =
            cell.vol === null || cell.vol === undefined
              ? 100
              : Math.max(1, Math.round((Math.max(0, Math.min(64, cell.vol)) / 64) * 127 * attack.vel));
          // Each attack owns its gate: a repeated note with an explicit length
          // must not inherit the first attack's already-elapsed end.
          const attackEnd = len === null ? end : base + attack.at + len * ticksPerTick;
          spans.push({ start: base + attack.at, end: attackEnd, note, cents, velocity });
        }
      }
    }

    for (const span of spans) {
      const onTick = Math.max(0, Math.round(span.start));
      const offTick = Math.max(onTick + 1, Math.round(span.end));
      // The bend goes just before the note it belongs to; a bend sent while the
      // channel is sounding would drag the previous note with it.
      events.push({ tick: onTick, rank: 2, bytes: bendBytes(ch, 8192 + (span.cents / BEND_CENTS) * 8192) });
      events.push({ tick: onTick, rank: 3, bytes: channelEvent(0x90 | ch, span.note, span.velocity) });
      events.push({ tick: offTick, rank: 1, bytes: channelEvent(0x80 | ch, span.note, 0x40) });
    }

    chunks.push(trackChunk(events));
  }

  const w = new Writer();
  w.ascii('MThd');
  w.u32(6);
  w.u16(1); // format 1: several tracks played together
  w.u16(chunks.length);
  w.u16(PPQ);
  for (const body of chunks) {
    w.ascii('MTrk');
    w.u32(body.length);
    for (const b of body) w.u8(b);
  }
  return Uint8Array.from(w.bytes);
}

/* --------------------------------------------------------------- reading */

export interface ImportedNote {
  /** MIDI channel the note came from, used as the tracker track. */
  track: number;
  row: number;
  degree: number;
  vol: number;
  lengthRows: number;
  /** Micro-time inside the row, in tracker ticks. */
  atTicks?: number;
  /** The MIDI note's exact gate, in tracker ticks. */
  lenTicks?: number;
}

export interface Imported {
  bpm: number;
  speed: number;
  lines: number;
  notes: ImportedNote[];
  /** Tempo changes after the opening tempo, as rows in the imported block. */
  tempoLane?: TempoPoint[];
}

interface Tempo {
  tick: number;
  us: number;
}

/** Seconds at a tick, through the file's tempo map. */
function secondsAt(tick: number, ppq: number, tempos: Tempo[]): number {
  let seconds = 0;
  let lastTick = 0;
  let us = 500000; // 120 bpm until a tempo event says otherwise
  for (const t of tempos) {
    if (t.tick > tick) break;
    if (t.tick > lastTick) {
      seconds += ((t.tick - lastTick) * us) / (ppq * 1e6);
      lastTick = t.tick;
    }
    us = t.us;
  }
  return seconds + ((tick - lastTick) * us) / (ppq * 1e6);
}

/**
 * Read a Standard MIDI File into tracker rows, mapping pitches onto the current
 * tuning's degrees. Tolerant by design: unknown meta events are skipped and a
 * truncated file yields whatever was read before the damage.
 */
export function decodeMidi(bytes: Uint8Array, tuning: Tuning): Imported {
  const empty: Imported = { bpm: 120, speed: 6, lines: 16, notes: [] };
  if (bytes.length < 14 || String.fromCharCode(...bytes.subarray(0, 4)) !== 'MThd') return empty;

  const view = new DataView(bytes.buffer, bytes.byteOffset, bytes.byteLength);
  const headerLen = view.getUint32(4);
  const ppqRaw = view.getUint16(12);
  // SMPTE division is not used by anything we write; fall back to 480 rather
  // than dividing by a negative.
  const ppq = (ppqRaw & 0x8000) !== 0 || ppqRaw === 0 ? PPQ : ppqRaw;

  const tempos: Tempo[] = [];
  interface RawNote {
    channel: number;
    tick: number;
    endTick: number | null;
    note: number;
    bend: number;
    velocity: number;
  }
  const raw: RawNote[] = [];
  // A stack per pitch and channel, oldest first. MIDI does not say which of two
  // overlapping same-pitch notes an off belongs to; FIFO is the only rule that
  // preserves the explicit gates of a duplicate stack on import.
  const pending = new Map<string, RawNote[]>();
  let lastTick = 0;
  const bendByChannel = new Map<number, number>();
  const bendRangeByChannel = new Map<number, number>();
  const rpn = new Map<string, { msb: number; lsb: number }>();

  let pos = 8 + headerLen;
  let sawTempo = false;
  while (pos + 8 <= bytes.length) {
    const id = String.fromCharCode(...bytes.subarray(pos, pos + 4));
    const len = view.getUint32(pos + 4);
    const start = pos + 8;
    const end = Math.min(bytes.length, start + len);
    pos = start + len;
    if (id !== 'MTrk') continue;

    let p = start;
    let tick = 0;
    let status = 0;
    while (p < end) {
      // Delta time.
      let delta = 0;
      let shift = 0;
      while (p < end) {
        const b = bytes[p++]!;
        delta = (delta << 7) | (b & 0x7f);
        shift += 7;
        if ((b & 0x80) === 0 || shift > 28) break;
      }
      tick += delta;
      lastTick = Math.max(lastTick, tick);
      if (p >= end) break;
      let b = bytes[p++]!;
      if (b === 0xff) {
        if (p >= end) break;
        const type = bytes[p++]!;
        let mlen = 0;
        let mshift = 0;
        while (p < end) {
          const mb = bytes[p++]!;
          mlen = (mlen << 7) | (mb & 0x7f);
          mshift += 7;
          if ((mb & 0x80) === 0 || mshift > 28) break;
        }
        const data = bytes.subarray(p, Math.min(end, p + mlen));
        p += mlen;
        if (type === 0x51 && data.length >= 3) {
          const us = (data[0]! << 16) | (data[1]! << 8) | data[2]!;
          if (us > 0) {
            tempos.push({ tick, us });
            sawTempo = true;
          }
        }
        continue;
      }
      if (b === 0xf0 || b === 0xf7) {
        // SysEx: skip its payload.
        let slen = 0;
        let sshift = 0;
        while (p < end) {
          const sb = bytes[p++]!;
          slen = (slen << 7) | (sb & 0x7f);
          sshift += 7;
          if ((sb & 0x80) === 0 || sshift > 28) break;
        }
        p += slen;
        continue;
      }
      if (b & 0x80) {
        status = b;
      } else {
        // Running status: this byte is the first data byte.
        p--;
      }
      const kind = status & 0xf0;
      const channel = status & 0x0f;
      const need = kind === 0xc0 || kind === 0xd0 ? 1 : 2;
      const d1 = bytes[p] ?? 0;
      const d2 = need === 2 ? bytes[p + 1] ?? 0 : 0;
      p += need;

      if (kind === 0x90 && d2 > 0) {
        const key = `${channel}:${d1}`;
        const note: RawNote = {
          channel,
          tick,
          endTick: null,
          note: d1,
          bend: bendByChannel.get(channel) ?? 8192,
          velocity: d2,
        };
        const queue = pending.get(key) ?? [];
        queue.push(note);
        pending.set(key, queue);
        raw.push(note);
      } else if (kind === 0x80 || (kind === 0x90 && d2 === 0)) {
        const key = `${channel}:${d1}`;
        const queue = pending.get(key);
        const note = queue?.shift();
        if (note) {
          note.endTick = tick;
          if (queue && queue.length === 0) pending.delete(key);
        }
      } else if (kind === 0xe0) {
        bendByChannel.set(channel, (d2 << 7) | d1);
      } else if (kind === 0xb0) {
        // RPN 0 is pitch bend sensitivity, the one controller a file can change
        // that alters how a bend reads. Keep its semitone value per channel.
        const r = rpn.get(`${channel}`) ?? { msb: -1, lsb: -1 };
        if (d1 === 101) r.msb = d2;
        else if (d1 === 100) r.lsb = d2;
        else if (d1 === 6 && r.msb === 0 && r.lsb === 0) {
          bendRangeByChannel.set(channel, Math.max(0.5, d2) * 100);
        }
        rpn.set(`${channel}`, r);
      }
    }
  }

  // The tempo that governs the start is the earliest event, whichever track it
  // was written in.
  // A hanging note (a file with no off) ends at the last event, never at zero.
  for (const queue of pending.values()) {
    for (const note of queue) if (note.endTick === null) note.endTick = lastTick;
  }
  tempos.sort((a, b) => a.tick - b.tick);
  const bpm = sawTempo ? Math.round(60000000 / tempos[0]!.us) : 120;
  if (!raw.length) return { ...empty, bpm, lines: 16 };

  // Choose the rows-per-beat that puts the most note starts on whole rows,
  // preferring the tracker default of 6.
  const rowSecondsFor = (speed: number) => (2.5 / bpm) * speed;
  let best = { speed: 6, score: -1 };
  for (const speed of [2, 3, 4, 5, 6, 7, 8, 9, 10, 12, 16, 24, 32]) {
    const rs = rowSecondsFor(speed);
    let score = 0;
    for (const n of raw) {
      const rows = secondsAt(n.tick, ppq, tempos) / rs;
      if (rows >= 0 && Math.abs(rows - Math.round(rows)) < 0.08) score++;
    }
    if (score > best.score || (score === best.score && speed === 6)) best = { speed, score };
  }
  const speed = best.speed;
  const rowSeconds = rowSecondsFor(speed);

  const notes: ImportedNote[] = [];
  let maxRow = 0;
  for (const n of raw) {
    const semis =
      ((n.bend - 8192) / 8192) * ((bendRangeByChannel.get(n.channel) ?? BEND_CENTS) / 100);
    const hz = 440 * Math.pow(2, (n.note + semis - 69) / 12);
    const degree = degreeNearHz(tuning, hz);
    const exact = secondsAt(n.tick, ppq, tempos) / rowSeconds;
    // Floor, don't round: a note 0.75 of a row after the barline belongs to this
    // row with micro-time 4, not to the next row on the beat. Carry only when
    // the micro-time reaches the row's full tick count.
    let row = Math.max(0, Math.floor(exact + 1e-9));
    let atTicks = Math.max(0, Math.round((exact - row) * speed));
    if (atTicks >= speed) {
      row += Math.floor(atTicks / speed);
      atTicks %= speed;
    }
    const endExact = secondsAt(n.endTick ?? n.tick, ppq, tempos) / rowSeconds;
    const lenTicks = Math.max(1, Math.round((Math.max(exact + 1 / speed, endExact) - row) * speed - atTicks));
    notes.push({
      track: n.channel,
      row,
      degree,
      vol: Math.max(1, Math.min(64, Math.round((n.velocity / 127) * 64))),
      lengthRows: Math.max(1, lenTicks / speed),
      atTicks,
      lenTicks,
    });
    maxRow = Math.max(maxRow, row);
  }
  notes.sort((a, b) => a.row - b.row || a.track - b.track);

  // Tempo changes after the opening tempo become a lane on the imported block.
  // A row-0 event that merely restates the base tempo is not a point; one that
  // changes it is, so the conductor map survives a round trip.
  const ticksPerRow = Math.max(1, Math.round((speed * PPQ) / 24));
  const laneAt = new Map<number, number>();
  for (const tempo of tempos) {
    const row = Math.max(0, Math.round(tempo.tick / ticksPerRow));
    const pointBpm = Math.round(60000000 / tempo.us);
    if (pointBpm === bpm && row === 0) continue;
    laneAt.set(row, Math.max(20, Math.min(999, pointBpm)));
  }
  const tempoLane: TempoPoint[] = [...laneAt]
    .map(([row, pointBpm]) => ({ row, bpm: pointBpm }))
    .sort((a, b) => a.row - b.row);

  return {
    bpm,
    speed,
    lines: Math.max(16, Math.ceil((maxRow + 1) / 16) * 16),
    notes,
    tempoLane,
  };
}
