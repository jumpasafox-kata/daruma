// The step-effect vocabulary: the classic hex commands plus the newer effects
// that need their own code. A command is still a number with a byte argument, so
// an old song reads exactly as it did; commands 0x10 and up draw as letters G–V
// in the FX column, the space the three-character cell has always had.
//
// The rule follows SuperTracker 0.3.0 and every tracker before it: an effect that
// sets a value holds from its row until the next note on the track. A new note
// ends it and returns the value to the note's or the instrument's own. Effects
// that shape how a note starts — arpeggio, glide, the sample window, the song
// commands — stay on their row.

import type { FilterStage } from './fx';

export interface StepFxInfo {
  cmd: number;
  name: string;
  value: string;
}

/** Every command the FX column understands, in code order. */
export const STEP_FX: readonly StepFxInfo[] = [
  { cmd: 0x0, name: 'Arpeggio', value: '+x/+y degrees, three ticks' },
  { cmd: 0x1, name: 'Pitch slide up', value: 'cents per tick' },
  { cmd: 0x2, name: 'Pitch slide down', value: 'cents per tick' },
  { cmd: 0x3, name: 'Glide', value: 'ticks to each new note' },
  { cmd: 0x4, name: 'Vibrato', value: 'speed x, depth y' },
  { cmd: 0x5, name: 'Volume slide', value: 'up x, down y' },
  { cmd: 0x6, name: 'Pan', value: '00 left – FF right' },
  { cmd: 0x7, name: 'Sample end', value: 'position 00–FF' },
  { cmd: 0x8, name: 'Loop start', value: 'position 00–FF' },
  { cmd: 0x9, name: 'Sample start', value: 'position 00–FF' },
  { cmd: 0xa, name: 'Volume', value: '00–40 = 0–100%, 41–80 = 100–200%' },
  { cmd: 0xb, name: 'Jump order', value: 'order slot' },
  { cmd: 0xc, name: 'Break row', value: 'next row' },
  { cmd: 0xd, name: 'Loop end', value: 'position 00–FF' },
  { cmd: 0xe, name: 'Detune', value: '±cents around 80' },
  { cmd: 0xf, name: 'Speed / tempo', value: 'speed below 20, tempo above' },
  { cmd: 0x10, name: 'Low-pass', value: 'cutoff 20 Hz–20 kHz' },
  { cmd: 0x11, name: 'High-pass', value: 'cutoff 20 Hz–20 kHz' },
  { cmd: 0x12, name: 'Band-pass', value: 'cutoff 20 Hz–20 kHz' },
  { cmd: 0x13, name: 'Drive', value: '0–100% into the soft clip' },
  { cmd: 0x15, name: 'Fade out', value: 'ticks to silence, 0 = one row' },
];

/** The command's letter or digit as the FX column shows it: 0–9 A–F G–V. */
export function fxCode(cmd: number): string {
  const n = Math.max(0, Math.min(31, Math.round(cmd)));
  if (n < 10) return String(n);
  return String.fromCharCode(0x41 + n - 10);
}

/** A typed character as a command number, or null when it is not a code. */
export function parseFxCode(ch: string): number | null {
  if (ch.length !== 1) return null;
  const up = ch.toUpperCase();
  const code = up.charCodeAt(0);
  if (code >= 0x30 && code <= 0x39) return code - 0x30;
  if (code >= 0x41 && code <= 0x46) return 10 + code - 0x41;
  if (code >= 0x47 && code <= 0x56) return 16 + code - 0x47;
  return null;
}

/** The name shown in the manual and the status line. */
export function fxName(cmd: number): string {
  return STEP_FX.find((e) => e.cmd === cmd)?.name ?? `FX ${fxCode(cmd)}`;
}

/**
 * True when a 00 byte is a value of its own, not a request to repeat the held
 * one: A00 is silence, G00 is the 20 Hz corner, L00 is a one-row fade.
 */
export function zeroIsValue(cmd: number): boolean {
  return cmd === 0xa || (cmd >= 0x10 && cmd <= 0x15);
}

/** True for the value effects that hold from their row to the next note. */
export function holdsUntilNextNote(cmd: number): boolean {
  return (
    cmd === 0x1 ||
    cmd === 0x2 ||
    cmd === 0x4 ||
    cmd === 0x5 ||
    cmd === 0x6 ||
    cmd === 0xa ||
    cmd === 0xe ||
    cmd === 0x10 ||
    cmd === 0x11 ||
    cmd === 0x12 ||
    cmd === 0x13 ||
    cmd === 0x15
  );
}

/**
 * The volume effect's level: 64 (0x40) is the note's own 100%, and the upper
 * half of the byte reaches 200% (0x80). A byte above that stops at 200%.
 */
export function volumeLevel(val: number): number {
  const v = Math.max(0, Math.min(0xff, Math.round(val)));
  return Math.min(2, v / 0x40);
}

/**
 * A filter byte as a corner: 0 is 20 Hz, 255 is 20 kHz, exponential so every
 * step is an equal musical interval rather than a wider step at the top.
 */
export function stepCutoff(val: number): number {
  const v = Math.max(0, Math.min(255, Math.round(val)));
  return 20 * Math.pow(1000, v / 255);
}

/** A fade's length in ticks; 0 means the row's own length. */
export function fadeTicks(val: number, speed: number): number {
  const v = Math.max(0, Math.min(255, Math.round(val)));
  return v > 0 ? v : Math.max(1, Math.round(speed));
}

/**
 * The filter stage a G–J command asks for, or null for another command. G, H and
 * I pick the response at the byte's cutoff; J drives the voice's own soft clip
 * with the filter held open, so it colours the level instead of the corner.
 */
export function stepFilterStage(cmd: number, val: number): FilterStage | null {
  const type = cmd === 0x10 ? 0 : cmd === 0x12 ? 1 : cmd === 0x11 ? 2 : null;
  if (type === null && cmd !== 0x13) return null;
  const drive = cmd === 0x13 ? Math.max(0, Math.min(1, val / 255)) : 0;
  return {
    t: type ?? 0,
    fc: type === null ? 20000 : stepCutoff(val),
    res: 0,
    mod: 0,
    rate: 0,
    ph: 0,
    gain: 1,
    drive,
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
  };
}
