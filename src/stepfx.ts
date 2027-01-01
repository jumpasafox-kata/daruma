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
//
// This module is the single source for the FX command records. The sequencer's
// calculations stay here too, so the picker, the Guide reference, docs/MANUAL.md
// and the status line all describe the same commands with the same values.

import type { FilterStage } from './fx';

export type FxCategory = 'pitch' | 'level' | 'filters' | 'sample' | 'song';
export type FxTiming = 'row' | 'start' | 'holds' | 'holds-silent' | 'window' | 'end' | 'read';
export type FxValueKind =
  | 'xy'
  | 'byte'
  | 'volume'
  | 'pan'
  | 'cutoff'
  | 'detune'
  | 'drive'
  | 'window'
  | 'fade'
  | 'speedTempo'
  | 'order'
  | 'break';

export interface FxExample {
  /** The full three-character example code, such as `G40`. */
  code: string;
  /** What that byte does, in one short phrase. */
  note: string;
}

export interface FxReadoutContext {
  /** Ticks per row, used by the fade's zero value. */
  speed?: number;
}

export interface StepFxInfo {
  cmd: number;
  /** The three-character shape of the command: one code character and `xy` or `xx`. */
  code: string;
  name: string;
  /** Extra words the search understands, even when the name does not use them. */
  aliases: readonly string[];
  category: FxCategory;
  description: string;
  valueKind: FxValueKind;
  range: string;
  zeroMeaning: string;
  timing: FxTiming;
  readout: (val: number, context?: FxReadoutContext) => string;
  examples: readonly FxExample[];
}

function clampByte(val: number): number {
  return Math.max(0, Math.min(0xff, Math.round(val)));
}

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

/** Two uppercase hex digits for a byte. */
export function formatFxByte(val: number): string {
  return clampByte(val).toString(16).toUpperCase().padStart(2, '0');
}

/** The full three-character code for a command and its byte, such as `G40`. */
export function formatStepFx(cmd: number, val: number): string {
  return `${fxCode(cmd)}${formatFxByte(val)}`;
}

/** Parse one or two hex digits from a raw byte field. */
export function parseFxByteText(text: string): number | null {
  const clean = text.trim();
  if (!/^[0-9a-fA-F]{1,2}$/.test(clean)) return null;
  return Number.parseInt(clean, 16);
}

/** Parse a full three-character code such as `G40` or `037`. */
export function parseFxCodeText(text: string): { cmd: number; val: number } | null {
  const clean = text.trim();
  if (!/^[0-9a-zA-Z][0-9a-fA-F]{2}$/.test(clean)) return null;
  const cmd = parseFxCode(clean.charAt(0));
  if (cmd === null) return null;
  return { cmd, val: Number.parseInt(clean.slice(1), 16) };
}

/** The byte an example code spells. */
export function fxExampleValue(example: FxExample): number {
  const parsed = parseFxCodeText(example.code);
  return parsed ? parsed.val : 0;
}

/** The record for a command, or undefined for a reserved code. */
export function stepFxInfo(cmd: number): StepFxInfo | undefined {
  return STEP_FX.find((entry) => entry.cmd === cmd);
}

/**
 * A filter byte as a corner: 0 is 20 Hz, 255 is 20 kHz, exponential so every
 * step is an equal musical interval rather than a wider step at the top.
 */
export function stepCutoff(val: number): number {
  const v = Math.max(0, Math.min(255, Math.round(val)));
  return 20 * Math.pow(1000, v / 255);
}

/** The inverse of stepCutoff: the byte nearest a corner in Hz. */
export function stepCutoffByte(hz: number): number {
  if (!Number.isFinite(hz)) return 0;
  const h = Math.max(20, Math.min(20000, hz));
  return clampByte((255 * Math.log(h / 20)) / Math.log(1000));
}

/** A frequency as the detail pane and status line show it. */
export function formatHz(hz: number): string {
  if (hz >= 10000) return `${Number((hz / 1000).toFixed(1))} kHz`;
  if (hz >= 1000) return `${Number((hz / 1000).toFixed(2))} kHz`;
  return `${Math.round(hz)} Hz`;
}

/** Volume percent to the A command's byte: 100% is 40, 200% is 80. */
export function fxVolumeByte(percent: number): number {
  return Math.max(0, Math.min(0x80, Math.round(percent * 0.64)));
}

/** A 0–100% control to a 00–FF byte. */
export function fxPercentByte(percent: number): number {
  return clampByte((Math.max(0, Math.min(100, percent)) / 100) * 255);
}

/** A detune in cents (−128..127) to the E command's byte, with 80 as zero. */
export function fxDetuneByte(cents: number): number {
  return clampByte(Math.max(-128, Math.min(127, cents)) + 128);
}

/** Speed (1–31) or tempo (32–255) to the F command's byte. */
export function fxSpeedTempoByte(mode: 'speed' | 'tempo', amount: number): number {
  if (mode === 'speed') return Math.max(1, Math.min(31, Math.round(amount)));
  return Math.max(32, Math.min(255, Math.round(amount)));
}

function readoutArpeggio(val: number): string {
  const x = (val >> 4) & 0xf;
  const y = val & 0xf;
  if (x === 0 && y === 0) return 'Root only';
  return `+${x} / +${y} degrees`;
}

function readoutSlideUp(val: number): string {
  const v = clampByte(val);
  return v === 0 ? 'No slide' : `+${v} cents/tick`;
}

function readoutSlideDown(val: number): string {
  const v = clampByte(val);
  return v === 0 ? 'No slide' : `−${v} cents/tick`;
}

function readoutGlide(val: number): string {
  const v = clampByte(val);
  return v === 0 ? 'Instrument Glide' : `${v} ticks`;
}

function readoutVibrato(val: number): string {
  const x = (clampByte(val) >> 4) & 0xf;
  const y = clampByte(val) & 0xf;
  return `speed ${x}, depth ${y}`;
}

function readoutVolumeSlide(val: number): string {
  const v = clampByte(val);
  const up = (v >> 4) & 0xf;
  const down = v & 0xf;
  if (up === 0 && down === 0) return 'No change';
  const parts: string[] = [];
  if (up > 0) parts.push(`+${((up / 48) * 100).toFixed(1)}%`);
  if (down > 0) parts.push(`−${((down / 48) * 100).toFixed(1)}%`);
  return `${parts.join(' / ')} per tick`;
}

function readoutPan(val: number): string {
  const v = clampByte(val);
  if (v === 0) return 'Left';
  if (v === 0x80) return 'Centre';
  if (v === 0xff) return 'Right';
  if (v < 0x80) return `${Math.round(((0x80 - v) / 0x80) * 100)}% left`;
  return `${Math.round(((v - 0x80) / 0x80) * 100)}% right`;
}

function readoutWindow(val: number): string {
  return `${Math.round((clampByte(val) / 255) * 100)}%`;
}

/**
 * The volume effect's level: 64 (0x40) is the note's own 100%, and the upper
 * half of the byte reaches 200% (0x80). A byte above that stops at 200%.
 */
export function volumeLevel(val: number): number {
  const v = Math.max(0, Math.min(0xff, Math.round(val)));
  return Math.min(2, v / 0x40);
}

function readoutVolume(val: number): string {
  const v = clampByte(val);
  const pct = Math.round(volumeLevel(v) * 100);
  if (v > 0x80) return `${pct}% (clamped)`;
  if (v === 0) return '0% (silence)';
  return `${pct}%`;
}

function readoutDetune(val: number): string {
  const cents = clampByte(val) - 0x80;
  if (cents === 0) return '0 cents';
  return cents > 0 ? `+${cents} cents` : `−${Math.abs(cents)} cents`;
}

function readoutSpeedTempo(val: number): string {
  const v = clampByte(val);
  if (v === 0) return 'No change';
  if (v < 0x20) return `Speed ${v} ticks/row`;
  return `${v} BPM`;
}

function readoutCutoff(val: number): string {
  return formatHz(stepCutoff(val));
}

function readoutDrive(val: number): string {
  return `${Math.round((clampByte(val) / 255) * 100)}%`;
}

/** A fade's length in ticks; 0 means the row's own length. */
export function fadeTicks(val: number, speed: number): number {
  const v = Math.max(0, Math.min(255, Math.round(val)));
  return v > 0 ? v : Math.max(1, Math.round(speed));
}

function readoutFade(val: number, context?: FxReadoutContext): string {
  const v = clampByte(val);
  const speed = Math.max(1, Math.round(context?.speed ?? 6));
  const ticks = fadeTicks(v, speed);
  return v === 0 ? `One-row fade (${ticks} ticks)` : `${ticks} ticks`;
}

function readoutOrder(val: number): string {
  return `Slot ${clampByte(val)}`;
}

function readoutBreak(val: number): string {
  return `Row ${clampByte(val)}`;
}

/** Every supported command the FX column plays, in code order. */
export const STEP_FX: readonly StepFxInfo[] = [
  {
    cmd: 0x0,
    code: '0xy',
    name: 'Arpeggio',
    aliases: ['arp', 'arpeggio', 'chord', 'pitch', 'degrees'],
    category: 'pitch',
    description:
      'Cycles the note through the root, +x degrees and +y degrees, one step a tick, for three ticks.',
    valueKind: 'xy',
    range: 'x, y: degree offsets 0–F each',
    zeroMeaning:
      '00 plays the root only; in an old one-row song it repeats the held byte when 0xy is already held.',
    timing: 'row',
    readout: readoutArpeggio,
    examples: [
      { code: '037', note: 'root, +3 degrees, +7 degrees over three ticks' },
      { code: '05C', note: 'root, +5 degrees, +12 degrees over three ticks' },
    ],
  },
  {
    cmd: 0x1,
    code: '1xx',
    name: 'Pitch slide up',
    aliases: ['slide up', 'pitch', 'bend', 'rise'],
    category: 'pitch',
    description: 'Slides the note pitch up by xx cents on every tick.',
    valueKind: 'byte',
    range: '00–FF cents per tick',
    zeroMeaning:
      '00 repeats the held slide byte if this command is already held; otherwise it does not slide.',
    timing: 'holds',
    readout: readoutSlideUp,
    examples: [
      { code: '110', note: '+16 cents per tick' },
      { code: '1FF', note: '+255 cents per tick (maximum)' },
    ],
  },
  {
    cmd: 0x2,
    code: '2xx',
    name: 'Pitch slide down',
    aliases: ['slide down', 'pitch', 'bend', 'fall'],
    category: 'pitch',
    description: 'Slides the note pitch down by xx cents on every tick.',
    valueKind: 'byte',
    range: '00–FF cents per tick',
    zeroMeaning:
      '00 repeats the held slide byte if this command is already held; otherwise it does not slide.',
    timing: 'holds',
    readout: readoutSlideDown,
    examples: [
      { code: '220', note: '−32 cents per tick' },
      { code: '2FF', note: '−255 cents per tick (maximum)' },
    ],
  },
  {
    cmd: 0x3,
    code: '3xx',
    name: 'Glide',
    aliases: ['portamento', 'glide', 'pitch', 'slide', 'legato'],
    category: 'pitch',
    description:
      'Glides from the previous note to the new note over xx ticks; 00 uses the instrument Glide time.',
    valueKind: 'byte',
    range: '00–FF ticks to target note; 00 uses instrument Glide',
    zeroMeaning:
      '00 uses the instrument Glide time; in an old one-row song it repeats the held byte when 3xx is already held.',
    timing: 'start',
    readout: readoutGlide,
    examples: [
      { code: '310', note: '16-tick glide from the previous note' },
      { code: '300', note: "use the instrument's Glide time" },
    ],
  },
  {
    cmd: 0x4,
    code: '4xy',
    name: 'Vibrato',
    aliases: ['vibrato', 'vib', 'wobble', 'pitch'],
    category: 'pitch',
    description: 'Adds vibrato with speed x and depth y; depth y is 9 cents per step.',
    valueKind: 'xy',
    range: 'x: speed 0–F; y: depth 0–F',
    zeroMeaning:
      '00 repeats the held byte if this command is already held; otherwise it adds no vibrato.',
    timing: 'holds',
    readout: readoutVibrato,
    examples: [
      { code: '448', note: 'speed 4, depth 8' },
      { code: '4FF', note: 'maximum speed and depth' },
    ],
  },
  {
    cmd: 0x5,
    code: '5xy',
    name: 'Volume slide',
    aliases: ['volume slide', 'vol slide', 'fade', 'level', 'volume'],
    category: 'level',
    description:
      'Slides the volume up by x steps or down by y steps each tick; one step is 1/48 of full level.',
    valueKind: 'xy',
    range: 'x: up 0–F; y: down 0–F',
    zeroMeaning:
      '00 repeats the held byte if this command is already held; otherwise it leaves the volume unchanged.',
    timing: 'holds',
    readout: readoutVolumeSlide,
    examples: [
      { code: '504', note: 'down 4/48 ≈ 8.3% of full level per tick' },
      { code: '540', note: 'up 4/48 ≈ 8.3% of full level per tick' },
    ],
  },
  {
    cmd: 0x6,
    code: '6xx',
    name: 'Pan',
    aliases: ['balance', 'pan', 'panning', 'stereo', 'left', 'right'],
    category: 'level',
    description: 'Sets the track pan position from left (00) through centre (80) to right (FF).',
    valueKind: 'pan',
    range: '00 left, 80 centre, FF right',
    zeroMeaning:
      '00 repeats the held pan byte if this command is already held; otherwise it pans hard left.',
    timing: 'holds',
    readout: readoutPan,
    examples: [
      { code: '680', note: 'centre' },
      { code: '600', note: 'left' },
      { code: '6FF', note: 'right' },
    ],
  },
  {
    cmd: 0x7,
    code: '7xx',
    name: 'Sample end',
    aliases: ['sample end', 'sample', 'end', 'trim', 'position', 'window'],
    category: 'sample',
    description: 'Sets the sample end point as a position in the buffer.',
    valueKind: 'window',
    range: '00–FF = 0–100% of buffer',
    zeroMeaning:
      '00 sets the end to the start of the buffer (0%); in an old one-row song it repeats a held byte.',
    timing: 'window',
    readout: readoutWindow,
    examples: [
      { code: '7C0', note: 'end at 75% of the buffer' },
      { code: '7FF', note: 'end at 100% of the buffer' },
    ],
  },
  {
    cmd: 0x8,
    code: '8xx',
    name: 'Loop start',
    aliases: ['loop start', 'loop', 'sample', 'position', 'window'],
    category: 'sample',
    description: 'Sets the loop start point; it does not enable looping by itself.',
    valueKind: 'window',
    range: '00–FF = 0–100% of buffer',
    zeroMeaning:
      '00 sets the loop start to 0% of the buffer; in an old one-row song it repeats a held byte.',
    timing: 'window',
    readout: readoutWindow,
    examples: [
      { code: '880', note: 'loop start near 50%; does not enable looping' },
      { code: '800', note: 'loop start at 0% of the buffer' },
    ],
  },
  {
    cmd: 0x9,
    code: '9xx',
    name: 'Sample start',
    aliases: ['sample start', 'sample', 'start', 'trim', 'position', 'window'],
    category: 'sample',
    description: 'Sets the sample start point as a position in the buffer.',
    valueKind: 'window',
    range: '00–FF = 0–100% of buffer',
    zeroMeaning:
      '00 sets the start to 0% of the buffer; in an old one-row song it repeats a held byte.',
    timing: 'window',
    readout: readoutWindow,
    examples: [
      { code: '980', note: 'start at 50% of the buffer' },
      { code: '9FF', note: 'start at 100% of the buffer' },
    ],
  },
  {
    cmd: 0xa,
    code: 'Axx',
    name: 'Volume',
    aliases: ['volume', 'level', 'trim', 'amp', 'gain'],
    category: 'level',
    description:
      'Sets the note volume from silence (00) to 100% (40) and up to 200% (80); values above 80 stop at 200%.',
    valueKind: 'volume',
    range: '00 silence, 40 100%, 80 200%; above 80 clamps',
    zeroMeaning: '00 is silence, a real value; it never repeats the held byte.',
    timing: 'holds',
    readout: readoutVolume,
    examples: [
      { code: 'A40', note: '100% of the note level' },
      { code: 'A80', note: '200% of the note level' },
      { code: 'A00', note: 'silence' },
    ],
  },
  {
    cmd: 0xb,
    code: 'Bxx',
    name: 'Jump order',
    aliases: ['jump order', 'order', 'jump', 'song', 'pattern'],
    category: 'song',
    description: 'Jumps to an order slot at the end of the pattern.',
    valueKind: 'order',
    range: '00–FF zero-based order slot',
    zeroMeaning:
      '00 jumps to order slot 0; in an old one-row song it repeats a held byte.',
    timing: 'end',
    readout: readoutOrder,
    examples: [
      { code: 'B02', note: 'jump to order slot 2 at pattern end' },
      { code: 'B00', note: 'jump to order slot 0 at pattern end' },
    ],
  },
  {
    cmd: 0xc,
    code: 'Cxx',
    name: 'Break row',
    aliases: ['break row', 'break', 'row', 'song', 'pattern'],
    category: 'song',
    description: 'Continues at a row of the next pattern at the end of the pattern.',
    valueKind: 'break',
    range: '00–FF zero-based row',
    zeroMeaning:
      '00 continues at row 0 of the next pattern; in an old one-row song it repeats a held byte.',
    timing: 'end',
    readout: readoutBreak,
    examples: [
      { code: 'C10', note: 'continue at row 16 of the next pattern' },
      { code: 'C00', note: 'continue at row 0 of the next pattern' },
    ],
  },
  {
    cmd: 0xd,
    code: 'Dxx',
    name: 'Loop end',
    aliases: ['loop end', 'loop', 'sample', 'end', 'position', 'window'],
    category: 'sample',
    description: 'Sets the loop end point as a position in the buffer.',
    valueKind: 'window',
    range: '00–FF = 0–100% of buffer',
    zeroMeaning:
      '00 sets the loop end to 0% of the buffer; in an old one-row song it repeats a held byte.',
    timing: 'window',
    readout: readoutWindow,
    examples: [
      { code: 'DC0', note: 'loop end at 75% of the buffer' },
      { code: 'DFF', note: 'loop end at 100% of the buffer' },
    ],
  },
  {
    cmd: 0xe,
    code: 'Exx',
    name: 'Detune',
    aliases: ['detune', 'fine tune', 'tune', 'pitch', 'cents'],
    category: 'pitch',
    description:
      'Detunes the note in cents, with 80 as zero; 00 is −128 cents and FF is +127 cents.',
    valueKind: 'detune',
    range: '00–FF = −128 to +127 cents; 80 is 0',
    zeroMeaning:
      '00 repeats the held byte if this command is already held; otherwise it detunes by −128 cents (use 80 for 0).',
    timing: 'holds',
    readout: readoutDetune,
    examples: [
      { code: 'E88', note: '+8 cents' },
      { code: 'E78', note: '−8 cents' },
      { code: 'E80', note: '0 cents (no detune)' },
    ],
  },
  {
    cmd: 0xf,
    code: 'Fxx',
    name: 'Speed / tempo',
    aliases: ['speed', 'tempo', 'bpm', 'ticks per row', 'song', 'fxx'],
    category: 'song',
    description:
      'Sets the song speed when the byte is 01–1F, or the tempo in BPM when it is 20–FF; 00 does nothing.',
    valueKind: 'speedTempo',
    range: '01–1F speed 1–31 ticks/row; 20–FF tempo 32–255 BPM',
    zeroMeaning:
      '00 does nothing; in an old one-row song it repeats a held byte. 20 is hex, or 32 decimal.',
    timing: 'read',
    readout: readoutSpeedTempo,
    examples: [
      { code: 'F06', note: 'speed 6 ticks per row' },
      { code: 'F84', note: 'tempo 132 BPM' },
    ],
  },
  {
    cmd: 0x10,
    code: 'Gxx',
    name: 'Low-pass',
    aliases: ['low-pass', 'lowpass', 'low pass', 'cutoff', 'filter', 'filter cutoff'],
    category: 'filters',
    description:
      'Applies a low-pass filter at the cutoff selected by the byte; the cutoff rises exponentially from 20 Hz to 20 kHz.',
    valueKind: 'cutoff',
    range: '00–FF cutoff, 20 Hz–20 kHz exponential',
    zeroMeaning: '00 is the 20 Hz corner, a real value; it never repeats the held byte.',
    timing: 'holds',
    readout: readoutCutoff,
    examples: [
      { code: 'G40', note: '≈ 113 Hz' },
      { code: 'G80', note: '≈ 641 Hz' },
      { code: 'GFF', note: '20 kHz' },
    ],
  },
  {
    cmd: 0x11,
    code: 'Hxx',
    name: 'High-pass',
    aliases: ['high-pass', 'highpass', 'high pass', 'cutoff', 'filter', 'filter cutoff'],
    category: 'filters',
    description:
      'Applies a high-pass filter at the cutoff selected by the byte; the cutoff rises exponentially from 20 Hz to 20 kHz.',
    valueKind: 'cutoff',
    range: '00–FF cutoff, 20 Hz–20 kHz exponential',
    zeroMeaning: '00 is the 20 Hz corner, a real value; it never repeats the held byte.',
    timing: 'holds',
    readout: readoutCutoff,
    examples: [
      { code: 'H80', note: '≈ 641 Hz' },
      { code: 'HFF', note: '20 kHz' },
    ],
  },
  {
    cmd: 0x12,
    code: 'Ixx',
    name: 'Band-pass',
    aliases: ['band-pass', 'bandpass', 'band pass', 'cutoff', 'filter', 'filter cutoff'],
    category: 'filters',
    description:
      'Applies a band-pass filter at the cutoff selected by the byte; the cutoff rises exponentially from 20 Hz to 20 kHz.',
    valueKind: 'cutoff',
    range: '00–FF cutoff, 20 Hz–20 kHz exponential',
    zeroMeaning: '00 is the 20 Hz corner, a real value; it never repeats the held byte.',
    timing: 'holds',
    readout: readoutCutoff,
    examples: [
      { code: 'I80', note: '≈ 641 Hz' },
      { code: 'IFF', note: '20 kHz' },
    ],
  },
  {
    cmd: 0x13,
    code: 'Jxx',
    name: 'Drive',
    aliases: ['drive', 'overdrive', 'distortion', 'soft clip', 'gain', 'level'],
    category: 'filters',
    description: 'Drives the voice into its soft clip; 00 is clean and FF is full drive.',
    valueKind: 'drive',
    range: '00–FF = 0–100% into soft clip',
    zeroMeaning: '00 is 0% drive (clean), a real value; it never repeats the held byte.',
    timing: 'holds',
    readout: readoutDrive,
    examples: [
      { code: 'J80', note: '≈ 50% drive' },
      { code: 'JFF', note: '100% drive (full soft clip)' },
    ],
  },
  {
    cmd: 0x15,
    code: 'Lxx',
    name: 'Fade out',
    aliases: ['fade out', 'fade', 'fadeout', 'level', 'volume'],
    category: 'level',
    description: 'Fades the note to silence over the byte ticks; 00 fades over one row.',
    valueKind: 'fade',
    range: '00–FF ticks to silence; 00 = one row',
    zeroMeaning: '00 is a one-row fade, a real value; it never repeats the held byte.',
    timing: 'holds-silent',
    readout: readoutFade,
    examples: [
      { code: 'L10', note: '16-tick fade to silence' },
      { code: 'L00', note: 'one-row fade (uses the current speed)' },
      { code: 'LFF', note: '255-tick fade to silence' },
    ],
  },
];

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

/** The name shown in the manual and the status line. */
export function fxName(cmd: number): string {
  return stepFxInfo(cmd)?.name ?? `FX ${fxCode(cmd)}`;
}

/** The calculated result for a command's current byte. */
export function fxReadout(cmd: number, val: number, context?: FxReadoutContext): string {
  const entry = stepFxInfo(cmd);
  return entry ? entry.readout(clampByte(val), context) : '—';
}

/** The status line after inserting an effect from the picker. */
export function fxStatusText(cmd: number, val: number, context?: FxReadoutContext): string {
  const code = formatStepFx(cmd, val);
  const entry = stepFxInfo(cmd);
  if (!entry) return `FX ${code} · Unused effect FX ${fxCode(cmd)}`;
  return `FX ${code} · ${entry.name} · ${entry.readout(clampByte(val), context)}`;
}

/** The short heading over the reference's explanation of the code layout. */
export const FX_REFERENCE_HEADING = 'Reading an FX code';

/** The shared introduction used by the Guide reference and docs/MANUAL.md. */
export const FX_REFERENCE_INTRO: readonly string[] = [
  'Cxx means one command character and two hex digits. Commands G–L are codes 16–21 (K is reserved).',
  'xy splits the byte into high and low nibbles: x is the high nibble and y is the low nibble.',
  'Fxx: 01–1F sets speed in ticks per row; 20–FF sets tempo in BPM. Here 20 is hex, or 32 in decimal.',
  'Hold rule: with Hold step effects on, value effects last until the next note. Old songs without fxHold use one-row effects until the switch is turned on.',
  '00 can mean “repeat the held byte”, a real value (silence, 20 Hz, one-row fade) or “do nothing”. Each entry states its own meaning.',
  'One FX command fits in a cell. Bxx and Cxx act at pattern end and can be placed on different tracks or rows.',
  'K and M–V are reserved: the FX column stores them, but they have no playback and the picker never offers them.',
];

/** Timing labels for the manual table (short form). */
export const FX_TIMING_TABLE_LABELS: Record<FxTiming, string> = {
  row: 'Row only',
  start: 'Note start',
  holds: 'Holds',
  'holds-silent': 'Holds until silent',
  window: 'Window state',
  end: 'Pattern end',
  read: 'When read',
};

/** The effect-command table shared by docs/MANUAL.md and the reference. */
export function stepFxMarkdownTable(): string[] {
  const lines = [
    '| Code | Command | Value and range | Example | Timing |',
    '| --- | --- | --- | --- | --- |',
  ];
  for (const entry of STEP_FX) {
    const examples = entry.examples.map((ex) => `\`${ex.code}\`: ${ex.note}`).join('; ');
    lines.push(
      `| \`${entry.code}\` | ${entry.name} | ${entry.range} | ${examples} | ${FX_TIMING_TABLE_LABELS[entry.timing]} |`,
    );
  }
  return lines;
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
