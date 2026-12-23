// Tuning engine: any equal division of any period, plus Scala .scl scales.
//
// Everything in the sequencer is stored as an integer *degree* (step index).
// A degree is resolved to a pitch at playback time, so switching a song from
// 12-EDO to 31-EDO re-pitches the whole piece instead of breaking it.

import type { Kbm } from './kbm';
import { t as translate } from './i18n';

export type TuningType = 'edo' | 'scale';

export interface Tuning {
  name: string;
  type: TuningType;
  /** Steps per period (EDO divisions), or steps.length for a scale. */
  divisions: number;
  /** Size of one period in cents: 1200 = octave, 1902 = tritave, ... */
  periodCents: number;
  /** Frequency of degree 0. Default is C0 at A4=440 in 12-EDO. */
  rootHz: number;
  /** For type==='scale': cents of each step measured from the period start. */
  steps: number[] | null;
  /** Original .scl spellings for those steps, so ratios survive a round trip.
   *  Entries parallel `steps`; null means write that degree as cents. */
  intervals?: (string | null)[] | null;
  /** Optional Scala .kbm mapping: which MIDI key plays which degree. */
  kbm?: Kbm | null;
}

/** C0 = 16.351597831287414 Hz, i.e. A4 = 440 Hz with degree 57 = A4. */
export const C0_HZ = 16.351597831287414;

/** Highest equal division the app offers. Above this the notation columns
 *  (trigrams top out at 64 figures) stop being readable, so the field, the
 *  preset list and this constructor all stop at the same number. */
export const MAX_EDO = 64;

export function edoTuning(divisions: number, opts: Partial<Tuning> = {}): Tuning {
  const n = Math.max(1, Math.min(MAX_EDO, Math.round(divisions)));
  return {
    name: `${n}-EDO`,
    type: 'edo',
    divisions: n,
    periodCents: 1200,
    rootHz: C0_HZ,
    steps: null,
    ...opts,
  };
}

/** Cents above degree 0 for a (possibly fractional) degree. */
export function centsOf(t: Tuning, degree: number): number {
  if (t.type === 'edo' || !t.steps) {
    return (degree * t.periodCents) / t.divisions;
  }
  const n = t.steps.length;
  if (n === 0) return 0;
  const oct = Math.floor(degree / n);
  const rel = degree - oct * n;
  const i = Math.floor(rel);
  const frac = rel - i;
  const base = oct * t.periodCents;
  const a = t.steps[Math.min(i, n - 1)] ?? 0;
  const b = i + 1 < n ? t.steps[i + 1]! : t.periodCents;
  return base + a + (b - a) * frac;
}

export function hzOf(t: Tuning, degree: number): number {
  return t.rootHz * Math.pow(2, centsOf(t, degree) / 1200);
}

/**
 * The degree whose pitch is closest to a frequency. Pitch rises with degree in
 * every tuning the app offers, so this is a bisection over enough periods to
 * reach well past the top of hearing.
 */
export function degreeNearHz(t: Tuning, hz: number): number {
  if (!(hz > 0)) return 0;
  let lo = -8 * Math.max(1, t.divisions);
  let hi = 16 * Math.max(1, t.divisions);
  while (hi - lo > 1) {
    const mid = Math.floor((lo + hi) / 2);
    if (hzOf(t, mid) < hz) lo = mid;
    else hi = mid;
  }
  return Math.abs(hzOf(t, lo) - hz) <= Math.abs(hzOf(t, hi) - hz) ? lo : hi;
}

/** Size of one step of the tuning in cents (average for unequal scales). */
export function stepCents(t: Tuning): number {
  return t.periodCents / t.divisions;
}

export function degreeToOctave(t: Tuning, degree: number): number {
  return Math.floor(degree / t.divisions);
}

export function octaveToDegree(t: Tuning, octave: number): number {
  return octave * t.divisions;
}

const LETTERS = ['C', 'C#', 'D', 'D#', 'E', 'F', 'F#', 'G', 'G#', 'A', 'A#', 'B'];

/** The twelve pitch-class names, the way `names` notation prints them. */
export const NOTE_NAMES: readonly string[] = LETTERS;

/**
 * Every note spelling the tracker can print, in the order the UI lists them.
 * One list, so the tuning panel and the saved columns cannot drift apart.
 */
export const NOTATIONS: Array<{ id: Notation; label: string }> = [
  { id: 'names', label: 'Names' },
  { id: 'glyph', label: 'Glyphs' },
  { id: 'hex', label: 'Hex' },
  { id: 'trigram', label: 'I Ching' },
  { id: 'maqam', label: 'Maqam' },
  { id: 'arabic', label: 'Arabic' },
  { id: 'farsi', label: 'Farsi' },
  { id: 'cyrillic', label: 'Russian' },
  { id: 'chinese', label: 'Chinese' },
  { id: 'japanese', label: 'Japanese' },
  { id: 'korean', label: 'Korean' },
  { id: 'french', label: 'French' },
  { id: 'spanish', label: 'Spanish' },
  { id: 'inuit', label: 'Inuktitut' },
  { id: 'runic', label: 'Runic' },
  { id: 'ogham', label: 'Ogham' },
  { id: 'oldhungarian', label: 'Old Hungarian' },
  { id: 'coptic', label: 'Coptic' },
  { id: 'gothic', label: 'Gothic' },
  { id: 'sargam', label: 'Sargam' },
  { id: 'jianpu', label: 'Jianpu' },
];

export type Notation =
  | 'names'
  | 'glyph'
  | 'hex'
  | 'trigram'
  | 'maqam'
  | 'arabic'
  | 'farsi'
  | 'cyrillic'
  | 'chinese'
  | 'japanese'
  | 'korean'
  | 'french'
  | 'spanish'
  | 'inuit'
  | 'runic'
  | 'ogham'
  | 'oldhungarian'
  | 'coptic'
  | 'gothic'
  | 'sargam'
  | 'jianpu';

/**
 * The eight trigrams, in Fu Xi (binary) order, which is also the order of the
 * Unicode block U+2630-U+2637: each glyph's three lines read top to bottom as a
 * binary number, all solid = 111 = 7, all broken = 000 = 0.
 *
 * A step is drawn as one hexagram: the upper trigram is the step divided by
 * eight, the lower is the step modulo eight. That gives 64 distinct figures per
 * period, so every step of 31-EDO and 53-EDO — and of any EDO up to 64 — gets
 * its own. The digit after the pair is the period, as in glyph notation.
 */
export const TRIGRAMS = ['\u2630', '\u2631', '\u2632', '\u2633', '\u2634', '\u2635', '\u2636', '\u2637'] as const;
/** Pinyin name of each trigram, in the same order. */
export const TRIGRAM_NAMES = ['Qian', 'Dui', 'Li', 'Zhen', 'Xun', 'Kan', 'Gen', 'Kun'] as const;
/** The trigram's Chinese name, as it is written in the I Ching. */
export const TRIGRAM_HANZI = ['\u4e7e', '\u5151', '\u96e2', '\u9707', '\u5dfd', '\u574e', '\u826e', '\u5764'] as const;
/** Its three lines, top first, solid = 1. */
export const TRIGRAM_LINES = ['111', '110', '101', '100', '011', '010', '001', '000'] as const;

/* ------------------------------------------------------------ script alphabets */

/**
 * One letter of a glyph alphabet. The columns are indexed by degree, not by
 * pitch name: the letter at step 0 is the script's first encoded letter,
 * whichever pitch the tuning puts there. That is the same contract as braille and the I
 * Ching figures, and it keeps a glyph column honest in every tuning.
 */
export interface ScriptGlyph {
  /** The Unicode character the column draws. */
  glyph: string;
  /** The letter's name, for the keys legend. */
  name: string;
}

/**
 * The twenty-four runes of the Elder Futhark, in their traditional order. The
 * Unicode Runic block also carries later and variant forms; the column uses the
 * elder row so a 24-EDO period gets one distinct rune per step.
 */
export const RUNIC_ALPHABET: readonly ScriptGlyph[] = [
  { glyph: '\u16A0', name: 'Fehu' },
  { glyph: '\u16A2', name: 'Uruz' },
  { glyph: '\u16A6', name: 'Thurisaz' },
  { glyph: '\u16A8', name: 'Ansuz' },
  { glyph: '\u16B1', name: 'Raidho' },
  { glyph: '\u16B2', name: 'Kaunan' },
  { glyph: '\u16B7', name: 'Gebo' },
  { glyph: '\u16B9', name: 'Wunjo' },
  { glyph: '\u16BA', name: 'Hagalaz' },
  { glyph: '\u16BE', name: 'Naudiz' },
  { glyph: '\u16C1', name: 'Isaz' },
  { glyph: '\u16C3', name: 'Jera' },
  { glyph: '\u16C7', name: 'Eihwaz' },
  { glyph: '\u16C8', name: 'Perthro' },
  { glyph: '\u16C9', name: 'Algiz' },
  { glyph: '\u16CA', name: 'Sowilo' },
  { glyph: '\u16CF', name: 'Tiwaz' },
  { glyph: '\u16D2', name: 'Berkanaz' },
  { glyph: '\u16D6', name: 'Ehwaz' },
  { glyph: '\u16D7', name: 'Mannaz' },
  { glyph: '\u16DA', name: 'Laguz' },
  { glyph: '\u16DC', name: 'Ingwaz' },
  { glyph: '\u16DE', name: 'Dagaz' },
  { glyph: '\u16DF', name: 'Othala' },
];

/**
 * The twenty feda of the Ogham alphabet, in the order of the Unicode block:
 * four aicmí of five letters each, starting with Beith. The forfeda that follow
 * in Unicode (U+1695-U+169C) are later additions and are left out so the row is
 * the classical twenty.
 */
export const OGHAM_ALPHABET: readonly ScriptGlyph[] = [
  { glyph: '\u1681', name: 'Beith' },
  { glyph: '\u1682', name: 'Luis' },
  { glyph: '\u1683', name: 'Fearn' },
  { glyph: '\u1684', name: 'Sail' },
  { glyph: '\u1685', name: 'Nion' },
  { glyph: '\u1686', name: 'Uath' },
  { glyph: '\u1687', name: 'Dair' },
  { glyph: '\u1688', name: 'Tinne' },
  { glyph: '\u1689', name: 'Coll' },
  { glyph: '\u168A', name: 'Ceirt' },
  { glyph: '\u168B', name: 'Muin' },
  { glyph: '\u168C', name: 'Gort' },
  { glyph: '\u168D', name: 'nG\u00e9adal' },
  { glyph: '\u168E', name: 'Straif' },
  { glyph: '\u168F', name: 'Ruis' },
  { glyph: '\u1690', name: 'Ailm' },
  { glyph: '\u1691', name: 'Onn' },
  { glyph: '\u1692', name: '\u00dar' },
  { glyph: '\u1693', name: 'Eadhadh' },
  { glyph: '\u1694', name: 'Iodhadh' },
];

/**
 * The Gothic alphabet's upper-case letters in Unicode order. U+10341 is the
 * numeral 90, not a letter, so it is skipped: the column has 25 letter forms.
 */
export const GOTHIC_ALPHABET: readonly ScriptGlyph[] = [
  { glyph: '\u{10330}', name: 'A' },
  { glyph: '\u{10331}', name: 'B' },
  { glyph: '\u{10332}', name: 'G' },
  { glyph: '\u{10333}', name: 'D' },
  { glyph: '\u{10334}', name: 'E' },
  { glyph: '\u{10335}', name: 'Q' },
  { glyph: '\u{10336}', name: 'Z' },
  { glyph: '\u{10337}', name: 'H' },
  { glyph: '\u{10338}', name: 'TH' },
  { glyph: '\u{10339}', name: 'I' },
  { glyph: '\u{1033A}', name: 'K' },
  { glyph: '\u{1033B}', name: 'L' },
  { glyph: '\u{1033C}', name: 'M' },
  { glyph: '\u{1033D}', name: 'N' },
  { glyph: '\u{1033E}', name: 'J' },
  { glyph: '\u{1033F}', name: 'U' },
  { glyph: '\u{10340}', name: 'P' },
  { glyph: '\u{10342}', name: 'R' },
  { glyph: '\u{10343}', name: 'S' },
  { glyph: '\u{10344}', name: 'T' },
  { glyph: '\u{10345}', name: 'W' },
  { glyph: '\u{10346}', name: 'F' },
  { glyph: '\u{10347}', name: 'X' },
  { glyph: '\u{10348}', name: 'HW' },
  { glyph: '\u{10349}', name: 'O' },
];

/**
 * The upper-case Coptic letters, using the Unicode names of the forms. The
 * block interleaves capitals and small letters; only the capitals are listed so
 * every glyph has the same weight in a tracker column. The standard seven
 * demotic letters (shai, fai, khei, hori, gangia, shima, dei) are encoded in the
 * Greek block, not at the end of the Coptic block, but the Coptic font subset
 * covers both ranges.
 */
export const COPTIC_ALPHABET: readonly ScriptGlyph[] = [
  { glyph: '\u2C80', name: 'Alfa' },
  { glyph: '\u2C82', name: 'Vida' },
  { glyph: '\u2C84', name: 'Gamma' },
  { glyph: '\u2C86', name: 'Dalda' },
  { glyph: '\u2C88', name: 'Eie' },
  { glyph: '\u2C8A', name: 'Sou' },
  { glyph: '\u2C8C', name: 'Zata' },
  { glyph: '\u2C8E', name: 'Hate' },
  { glyph: '\u2C90', name: 'Thethe' },
  { glyph: '\u2C92', name: 'Iauda' },
  { glyph: '\u2C94', name: 'Kapa' },
  { glyph: '\u2C96', name: 'Laula' },
  { glyph: '\u2C98', name: 'Mi' },
  { glyph: '\u2C9A', name: 'Ni' },
  { glyph: '\u2C9C', name: 'Ksi' },
  { glyph: '\u2C9E', name: 'O' },
  { glyph: '\u2CA0', name: 'Pi' },
  { glyph: '\u2CA2', name: 'Ro' },
  { glyph: '\u2CA4', name: 'Sima' },
  { glyph: '\u2CA6', name: 'Tau' },
  { glyph: '\u2CA8', name: 'Ua' },
  { glyph: '\u2CAA', name: 'Fi' },
  { glyph: '\u2CAC', name: 'Khi' },
  { glyph: '\u2CAE', name: 'Psi' },
  { glyph: '\u2CB0', name: 'Oou' },
  { glyph: '\u03E2', name: 'Shai' },
  { glyph: '\u03E4', name: 'Fai' },
  { glyph: '\u03E6', name: 'Khei' },
  { glyph: '\u03E8', name: 'Hori' },
  { glyph: '\u03EA', name: 'Gangia' },
  { glyph: '\u03EC', name: 'Shima' },
  { glyph: '\u03EE', name: 'Dei' },
];

/**
 * The upper-case Old Hungarian (rovás) forms, in Unicode block order. The block
 * is encoded in the script's letter-name order and carries historical variants
 * (EB/AMB, EC/ENC, ED/AND, ...), so it is 51 forms, not a 41-letter modern
 * alphabet. The names below are the Unicode letter names, which is what the
 * legend shows; the script is written right to left in running text, but a
 * pattern cell is a single glyph, so the column does not reverse anything.
 */
export const OLD_HUNGARIAN_ALPHABET: readonly ScriptGlyph[] = [
  { glyph: '\u{10C80}', name: 'A' },
  { glyph: '\u{10C81}', name: 'AA' },
  { glyph: '\u{10C82}', name: 'EB' },
  { glyph: '\u{10C83}', name: 'AMB' },
  { glyph: '\u{10C84}', name: 'EC' },
  { glyph: '\u{10C85}', name: 'ENC' },
  { glyph: '\u{10C86}', name: 'ECS' },
  { glyph: '\u{10C87}', name: 'ED' },
  { glyph: '\u{10C88}', name: 'AND' },
  { glyph: '\u{10C89}', name: 'E' },
  { glyph: '\u{10C8A}', name: 'CLOSE E' },
  { glyph: '\u{10C8B}', name: 'EE' },
  { glyph: '\u{10C8C}', name: 'EF' },
  { glyph: '\u{10C8D}', name: 'EG' },
  { glyph: '\u{10C8E}', name: 'EGY' },
  { glyph: '\u{10C8F}', name: 'EH' },
  { glyph: '\u{10C90}', name: 'I' },
  { glyph: '\u{10C91}', name: 'II' },
  { glyph: '\u{10C92}', name: 'EJ' },
  { glyph: '\u{10C93}', name: 'EK' },
  { glyph: '\u{10C94}', name: 'AK' },
  { glyph: '\u{10C95}', name: 'UNK' },
  { glyph: '\u{10C96}', name: 'EL' },
  { glyph: '\u{10C97}', name: 'ELY' },
  { glyph: '\u{10C98}', name: 'EM' },
  { glyph: '\u{10C99}', name: 'EN' },
  { glyph: '\u{10C9A}', name: 'ENY' },
  { glyph: '\u{10C9B}', name: 'O' },
  { glyph: '\u{10C9C}', name: 'OO' },
  { glyph: '\u{10C9D}', name: 'NIKOLSBURG OE' },
  { glyph: '\u{10C9E}', name: 'RUDIMENTA OE' },
  { glyph: '\u{10C9F}', name: 'OEE' },
  { glyph: '\u{10CA0}', name: 'EP' },
  { glyph: '\u{10CA1}', name: 'EMP' },
  { glyph: '\u{10CA2}', name: 'ER' },
  { glyph: '\u{10CA3}', name: 'SHORT ER' },
  { glyph: '\u{10CA4}', name: 'ES' },
  { glyph: '\u{10CA5}', name: 'ESZ' },
  { glyph: '\u{10CA6}', name: 'ET' },
  { glyph: '\u{10CA7}', name: 'ENT' },
  { glyph: '\u{10CA8}', name: 'ETY' },
  { glyph: '\u{10CA9}', name: 'ECH' },
  { glyph: '\u{10CAA}', name: 'U' },
  { glyph: '\u{10CAB}', name: 'UU' },
  { glyph: '\u{10CAC}', name: 'NIKOLSBURG UE' },
  { glyph: '\u{10CAD}', name: 'RUDIMENTA UE' },
  { glyph: '\u{10CAE}', name: 'EV' },
  { glyph: '\u{10CAF}', name: 'EZ' },
  { glyph: '\u{10CB0}', name: 'EZS' },
  { glyph: '\u{10CB1}', name: 'ENT-SHAPED SIGN' },
  { glyph: '\u{10CB2}', name: 'US' },
];

/** The alphabets a glyph column can write, by notation. */
export const SCRIPT_TABLES: Partial<Record<Notation, readonly ScriptGlyph[]>> = {
  runic: RUNIC_ALPHABET,
  ogham: OGHAM_ALPHABET,
  oldhungarian: OLD_HUNGARIAN_ALPHABET,
  coptic: COPTIC_ALPHABET,
  gothic: GOTHIC_ALPHABET,
};

const BRAILLE_BASE = 0x2801; // U+2800 is the blank cell; start at one dot.
const BRAILLE_MAX = 255;

/** Braille cell for a step of the period: more dots, higher step. */
export function brailleStep(step: number): string {
  if (step < 0 || step > BRAILLE_MAX) return '';
  return String.fromCharCode(BRAILLE_BASE + step);
}

/**
 * Degree written in the requested notation.
 *
 * `names` is the familiar note name (C-4), which is only honest in 12-EDO and
 * is a decimal step/octave pair everywhere else. `glyph` replaces the name with
 * a braille cell: one cell per step of the period, so 31-EDO gets 31 distinct
 * glyphs and 53-EDO 53, all one character wide. Dots fill in as the step rises,
 * so a glyph is readable at a glance once the shape is learned. `hex` writes the
 * step in hexadecimal, which is what Renoise-style trackers call a number.
 * `trigram` writes the step as an I Ching hexagram: two trigrams, the upper one
 * for step div 8 and the lower for step mod 8, which covers any period of up to
 * 64 steps (see TRIGRAMS).
 */
export function noteLabel(t: Tuning, degree: number, notation: Notation): string {
  if (notation === 'names') return noteName(t, degree);
  if (degree === -1) return 'OFF';
  if (degree === -2) return 'CUT';
  const step = ((degree % t.divisions) + t.divisions) % t.divisions;
  const oct = Math.floor(degree / t.divisions);
  if (notation === 'glyph') {
    const cell = brailleStep(step);
    if (cell) return `${cell}${oct}`;
    // Past 255 steps in one period there is no single cell left to show.
  }
  if (notation === 'trigram' && step < 64) {
    return `${TRIGRAMS[step >> 3]!}${TRIGRAMS[step & 7]!}${oct}`;
    // From 64 steps in a period upwards a hexagram cannot name the step, and
    // the label falls through to hex rather than lying about the pitch.
  }
  if (notation === 'maqam') {
    const degree = maqamDegree(t, step);
    if (degree) return `${degree.label}${oct}`;
    // Between the named degrees: Arabic practice names those with staff
    // accidentals, not with a maqam degree, so the numeric label stands.
  }
  const script = SCRIPT_TABLES[notation];
  if (script && step < script.length) {
    return `${script[step]!.glyph}${oct}`;
    // A period longer than the alphabet keeps the numeric label for the steps
    // past the last letter, as the I Ching column does past 64 figures.
  }
  if (notation === 'jianpu') {
    const named = nearestDegreeName(t, step, JIANPU_NOTES);
    if (named) return `${named.label}/${oct}`;
    // A slash keeps the period apart from the number: 1 in the second period is
    // 1/1, not the two-digit 11, and it is not Jianpu's dot, which means a
    // longer duration. A step between the named numbers still falls through to
    // the numeric label, as it does for the other tables.
  }
  const named = NAMED_TABLES[notation];
  if (named) {
    const degree = nearestDegreeName(t, step, named);
    if (degree) return `${degree.label}${oct}`;
    // Same rule as the maqam names: a step that is none of the named pitches
    // keeps its numeric label instead of being rounded into one.
  }
  const width = Math.max(2, Math.ceil(Math.log2(Math.max(1, t.divisions)) / 4));
  return `${step.toString(16).toUpperCase().padStart(width, '0')}-${oct}`;
}

/** Human label for a degree under the given tuning. */
export function noteName(t: Tuning, degree: number): string {
  if (degree === -1) return 'OFF';
  if (degree === -2) return 'CUT';
  if (t.type === 'edo' && t.divisions === 12) {
    const d = ((degree % 12) + 12) % 12;
    const oct = Math.floor(degree / 12);
    return `${LETTERS[d]}-${oct}`;
  }
  const step = ((degree % t.divisions) + t.divisions) % t.divisions;
  const oct = Math.floor(degree / t.divisions);
  const w = String(t.divisions - 1).length;
  return `${String(step).padStart(w, '0')}.${oct}`;
}

/** Semitones above C for each letter, as note names spell them. */
const LETTER_STEPS: Record<string, number> = { C: 0, D: 2, E: 4, F: 5, G: 7, A: 9, B: 11 };

/**
 * A typed pitch as a degree: a whole number, or a name in this tuning's plain
 * notation (`C-4` and `C#-4` in 12-EDO, `07.2` elsewhere). Null when the text is
 * neither, so callers can say what went wrong instead of writing a wrong pitch.
 */
export function parseDegree(t: Tuning, text: string): number | null {
  const s = text.trim();
  if (!s) return null;
  if (/^-?\d+$/.test(s)) return Number.parseInt(s, 10);
  if (t.type === 'edo' && t.divisions === 12) {
    const m = /^([A-Ga-g])([#\u266f]?)-(-?\d+)$/.exec(s);
    if (!m) return null;
    // Semitone above the letter's C, not the letter's place in the alphabet.
    const letter = LETTER_STEPS[m[1]!.toUpperCase()];
    if (letter === undefined) return null;
    const sharp = m[2] ? 1 : 0;
    return Number.parseInt(m[3]!, 10) * 12 + letter + sharp;
  }
  const m = /^(\d+)\.(-?\d+)$/.exec(s);
  if (!m) return null;
  const step = Number.parseInt(m[1]!, 10);
  if (step >= t.divisions) return null;
  return Number.parseInt(m[2]!, 10) * t.divisions + step;
}

/**
 * How wide each notation's labels are, in characters: the maqam and East Asian
 * names are three glyphs plus the period digit (CJK glyphs draw double-width,
 * hence six for the Cyrillic-and-wider case), the solfège spellings with a sharp
 * on half their names need one character more, and the Inuktitut syllables are
 * single glyphs.
 */
const NOTATION_CHARS: Partial<Record<Notation, number>> = {
  cyrillic: 6,
  maqam: 4,
  chinese: 4,
  japanese: 4,
  korean: 4,
  inuit: 4,
  french: 5,
  spanish: 5,
  arabic: 5,
  farsi: 5,
  sargam: 5,
  jianpu: 5,
};

/** Width in characters the note column needs for this tuning and notation. */
export function noteChars(t: Tuning, notation: Notation = 'names'): number {
  const base = t.type === 'edo' && t.divisions === 12 ? 3 : Math.max(3, String(t.divisions - 1).length + 3);
  return Math.max(base, NOTATION_CHARS[notation] ?? 0);
}

/**
 * The note columns to draw for a list of notations: in the order given, each
 * with the character width its labels need. A notation that appears twice is
 * drawn once, and an empty list still yields the default names column.
 */
export function noteColumns(
  t: Tuning,
  notations: readonly Notation[],
): Array<{ notation: Notation; chars: number }> {
  const seen = new Set<Notation>();
  const out: Array<{ notation: Notation; chars: number }> = [];
  for (const n of notations) {
    if (seen.has(n)) continue;
    seen.add(n);
    out.push({ notation: n, chars: noteChars(t, n) });
  }
  if (out.length === 0) out.push({ notation: 'names', chars: noteChars(t, 'names') });
  return out;
}

/**
 * One line describing a cell's pitch: the label in the current notation, the
 * note name beside it when the notation is not names, then Hz, cents above the
 * tuning's root and the frequency ratio to it. Used by the pattern's hover
 * readout so the numbers are a single tested function rather than view code.
 */
export function degreeInfo(t: Tuning, degree: number, notation: Notation): string {
  const label = noteLabel(t, degree, notation);
  if (degree < 0) return label;
  const named = noteName(t, degree);
  const hz = hzOf(t, degree);
  const cents = centsOf(t, degree);
  // A maqam degree is named in Arabic as well as in the Latin code, so the
  // readout shows both rather than the code alone.
  let shown = label;
  if (notation === 'maqam') {
    const step = ((degree % t.divisions) + t.divisions) % t.divisions;
    const ar = maqamDegree(t, step);
    if (ar) shown = `${ar.arabic} ${label}`;
  }
  const head = shown === named ? shown : `${shown} = ${named}`;
  const sign = cents < 0 ? '' : '+';
  return `${head} · ${hz.toFixed(2)} Hz · ${sign}${cents.toFixed(1)}¢ · ×${(hz / t.rootHz).toFixed(4)}`;
}

/** Frequency of A4 as approached by this tuning (4 octaves + 3/4 of a period). */
export function a4Hz(t: Tuning): number {
  return hzOf(t, 4.75 * t.divisions);
}

export const EDO_PRESETS = [
  5, 7, 12, 17, 19, 22, 24, 26, 29, 31, 34, 36, 38, 40, 41, 43, 46, 48, 53, 55, 58, 64,
];

/* ------------------------------------------- named pitches of other traditions */

/** One named step of a twelve-step naming system. */
export interface DegreeName {
  /** The label as the tradition writes it, kept short enough for a column. */
  label: string;
  /** Romanisation for tooltips and the legend. */
  latin: string;
  /** Cents above degree 0 of a 12-tone octave (C0 in the app's default). */
  cents: number;
}

/**
 * The Chinese twelve lü (十二律), the pitch pipes of the Zhou court. Names are
 * the traditional ones, with 黄钟 at A: the mapping Chinese theory uses when the
 * reference pipe is placed on A. Two characters each, as the names are written.
 */
export const CHINESE_LU: DegreeName[] = [
  { label: '\u9ec3\u9418', latin: 'huangzhong', cents: 900 },
  { label: '\u5927\u5442', latin: 'dalü', cents: 1000 },
  { label: '\u592a\u7c07', latin: 'taicu', cents: 1100 },
  { label: '\u593e\u9418', latin: 'jiazhong', cents: 0 },
  { label: '\u59d1\u6d17', latin: 'guxi', cents: 100 },
  { label: '\u4ef2\u5442', latin: 'zhonglü', cents: 200 },
  { label: '\u8564\u8cd3', latin: 'ruibin', cents: 300 },
  { label: '\u6797\u9418', latin: 'linzhong', cents: 400 },
  { label: '\u5937\u5247', latin: 'yize', cents: 500 },
  { label: '\u5357\u5442', latin: 'nanlü', cents: 600 },
  { label: '\u7121\u5c04', latin: 'wuyi', cents: 700 },
  { label: '\u61c9\u9418', latin: 'yingzhong', cents: 800 },
];

/**
 * The Japanese twelve ritsu (十二律) of gagaku. Japan renamed the Chinese lü in
 * the Heian period; 壱越 became the reference at D, which is the mapping the
 * court tradition uses (壱越 D, 黄鐘 A).
 */
export const JAPANESE_RITSU: DegreeName[] = [
  { label: '\u58f1\u8d8a', latin: 'ichikotsu', cents: 200 },
  { label: '\u65ad\u91d1', latin: 'tankin', cents: 300 },
  { label: '\u5e73\u8abf', latin: 'hyōjō', cents: 400 },
  { label: '\u52dd\u7d76', latin: 'shōzetsu', cents: 500 },
  { label: '\u4e0b\u7121', latin: 'shimo-mu', cents: 600 },
  { label: '\u53cc\u8abf', latin: 'sōjō', cents: 700 },
  { label: '\u9ce7\u9418', latin: 'fushō', cents: 800 },
  { label: '\u9ec4\u9418', latin: 'ōshiki', cents: 900 },
  { label: '\u9e1e\u93e1', latin: 'rankei', cents: 1000 },
  { label: '\u76e4\u6e09', latin: 'banshiki', cents: 1100 },
  { label: '\u795e\u4ed9', latin: 'shinsen', cents: 0 },
  { label: '\u4e0a\u7121', latin: 'kami-mu', cents: 100 },
];

/**
 * The Korean twelve yul (십이율), the same names as the Chinese lü in hangul,
 * in the modern Korean placement where 黃鍾 (황종) is E flat.
 */
export const KOREAN_YUL: DegreeName[] = [
  { label: '\ud669\uc885', latin: 'hwangjong (黃鍾)', cents: 300 },
  { label: '\ub300\ub824', latin: 'daeryeo (大呂)', cents: 400 },
  { label: '\ud0dc\uc8fc', latin: 'taeju (太簇)', cents: 500 },
  { label: '\ud611\uc885', latin: 'hyeopjong (夾鍾)', cents: 600 },
  { label: '\uace0\uc120', latin: 'goseon (姑洗)', cents: 700 },
  { label: '\uc911\ub824', latin: 'jungnyeo (仲呂)', cents: 800 },
  { label: '\uc720\ube48', latin: 'yubin (蕤賓)', cents: 900 },
  { label: '\uc784\uc885', latin: 'imjong (林鍾)', cents: 1000 },
  { label: '\uc774\uce59', latin: 'ichik (夷則)', cents: 1100 },
  { label: '\ub0a8\ub824', latin: 'namnyeo (南呂)', cents: 0 },
  { label: '\ubb34\uc5ed', latin: 'muyeok (無射)', cents: 100 },
  { label: '\uc751\uc885', latin: 'eungjong (應鍾)', cents: 200 },
];

/**
 * Cyrillic solfège as Russian theory writes it: до, ре, ми, фа, соль, ля, си,
 * with a sharp for the five chromatic steps. This is the everyday Russian note
 * naming, not a separate notation, and it is what singing and theory books use.
 */
export const CYRILLIC_NOTES: DegreeName[] = [
  { label: '\u0414\u041e', latin: 'do', cents: 0 },
  { label: '\u0414\u041e\u266f', latin: 'do-diez', cents: 100 },
  { label: '\u0420\u0415', latin: 're', cents: 200 },
  { label: '\u0420\u0415\u266f', latin: 're-diez', cents: 300 },
  { label: '\u041c\u0418', latin: 'mi', cents: 400 },
  { label: '\u0424\u0410', latin: 'fa', cents: 500 },
  { label: '\u0424\u0410\u266f', latin: 'fa-diez', cents: 600 },
  { label: '\u0421\u041e\u041b\u042c', latin: 'sol', cents: 700 },
  { label: '\u0421\u041e\u041b\u042c\u266f', latin: 'sol-diez', cents: 800 },
  { label: '\u041b\u042f', latin: 'lya', cents: 900 },
  { label: '\u041b\u042f\u266f', latin: 'lya-diez', cents: 1000 },
  { label: '\u0421\u0418', latin: 'si', cents: 1100 },
];

/**
 * French fixed-do solfège, which is how French theory names the notes: do ré mi
 * fa sol la si, with a sharp on the raised steps. Written with the accents the
 * language uses.
 */
export const FRENCH_NOTES: DegreeName[] = [
  { label: 'Do', latin: 'do', cents: 0 },
  { label: 'Do\u266f', latin: 'do dièse', cents: 100 },
  { label: 'Ré', latin: 'ré', cents: 200 },
  { label: 'Ré\u266f', latin: 'ré dièse', cents: 300 },
  { label: 'Mi', latin: 'mi', cents: 400 },
  { label: 'Fa', latin: 'fa', cents: 500 },
  { label: 'Fa\u266f', latin: 'fa dièse', cents: 600 },
  { label: 'Sol', latin: 'sol', cents: 700 },
  { label: 'Sol\u266f', latin: 'sol dièse', cents: 800 },
  { label: 'La', latin: 'la', cents: 900 },
  { label: 'La\u266f', latin: 'la dièse', cents: 1000 },
  { label: 'Si', latin: 'si', cents: 1100 },
];

/**
 * Spanish solfège, the same fixed-do names as Spanish theory writes them: do re
 * mi fa sol la si, with sostenido on the raised steps.
 */
export const SPANISH_NOTES: DegreeName[] = [
  { label: 'Do', latin: 'do', cents: 0 },
  { label: 'Do\u266f', latin: 'do sostenido', cents: 100 },
  { label: 'Re', latin: 're', cents: 200 },
  { label: 'Re\u266f', latin: 're sostenido', cents: 300 },
  { label: 'Mi', latin: 'mi', cents: 400 },
  { label: 'Fa', latin: 'fa', cents: 500 },
  { label: 'Fa\u266f', latin: 'fa sostenido', cents: 600 },
  { label: 'Sol', latin: 'sol', cents: 700 },
  { label: 'Sol\u266f', latin: 'sol sostenido', cents: 800 },
  { label: 'La', latin: 'la', cents: 900 },
  { label: 'La\u266f', latin: 'la sostenido', cents: 1000 },
  { label: 'Si', latin: 'si', cents: 1100 },
];

/**
 * The Western note names as Arabic music education writes them: du, ri, mi, fa,
 * sul, la, si. Sharps keep the sharp sign. Distinct from the maqam degrees,
 * which name positions in a mode rather than notes.
 */
export const ARABIC_NOTES: DegreeName[] = [
  { label: '\u062f\u0648', latin: 'du (do)', cents: 0 },
  { label: '\u062f\u0648\u266f', latin: 'du diyez', cents: 100 },
  { label: '\u0631\u064a', latin: 'ri (re)', cents: 200 },
  { label: '\u0631\u064a\u266f', latin: 'ri diyez', cents: 300 },
  { label: '\u0645\u064a', latin: 'mi', cents: 400 },
  { label: '\u0641\u0627', latin: 'fa', cents: 500 },
  { label: '\u0641\u0627\u266f', latin: 'fa diyez', cents: 600 },
  { label: '\u0635\u0648\u0644', latin: 'sul (sol)', cents: 700 },
  { label: '\u0635\u0648\u0644\u266f', latin: 'sul diyez', cents: 800 },
  { label: '\u0644\u0627', latin: 'la', cents: 900 },
  { label: '\u0644\u0627\u266f', latin: 'la diyez', cents: 1000 },
  { label: '\u0633\u064a', latin: 'si', cents: 1100 },
];

/**
 * The note names of Persian theory: do, re, mi, fa, sol, la, si, written as
 * Persian writes them. The raised steps take the sharp sign, as they do in the
 * Arabic spelling beside it.
 */
export const FARSI_NOTES: DegreeName[] = [
  { label: '\u062f\u0648', latin: 'do', cents: 0 },
  { label: '\u062f\u0648\u266f', latin: 'do diyez', cents: 100 },
  { label: '\u0631', latin: 're', cents: 200 },
  { label: '\u0631\u266f', latin: 're diyez', cents: 300 },
  { label: '\u0645\u06cc', latin: 'mi', cents: 400 },
  { label: '\u0641\u0627', latin: 'fa', cents: 500 },
  { label: '\u0641\u0627\u266f', latin: 'fa diyez', cents: 600 },
  { label: '\u0633\u0644', latin: 'sol', cents: 700 },
  { label: '\u0633\u0644\u266f', latin: 'sol diyez', cents: 800 },
  { label: '\u0644\u0627', latin: 'la', cents: 900 },
  { label: '\u0644\u0627\u266f', latin: 'la diyez', cents: 1000 },
  { label: '\u0633\u06cc', latin: 'si', cents: 1100 },
];

/**
 * The sung syllables in Inuktitut syllabics: tu, ri, mi, fa, sal, la, si, which
 * is how the solfège syllables can be written with the syllabary. Inuktitut has
 * no older note-naming of its own, so there are only the seven diatonic names and
 * the raised steps keep their numeric label instead of inventing glyphs.
 */
export const INUIT_NOTES: DegreeName[] = [
  { label: '\u1450', latin: 'tu (do)', cents: 0 },
  { label: '\u1546', latin: 'ri (re)', cents: 200 },
  { label: '\u14a5', latin: 'mi', cents: 400 },
  { label: '\u1559', latin: 'fa', cents: 500 },
  { label: '\u14f4\u14ea', latin: 'sal (sol)', cents: 700 },
  { label: '\u14da', latin: 'la', cents: 900 },
  { label: '\u14ef', latin: 'si', cents: 1100 },
];

/**
 * Sargam, the swara names of Hindustani music: the seven shuddha degrees and
 * the five komal/tivra alterations that fill the twelve-tone octave. Lower case
 * is the komal (flattened) form and `Ma'` is the tivra fourth, as the names are
 * written in devanagari practice transliterated. Like every named table in the
 * app these are fixed positions above degree 0, not a movable tonic.
 */
export const SARGAM_NOTES: DegreeName[] = [
  { label: 'Sa', latin: 'shadja', cents: 0 },
  { label: 're', latin: 'komal re', cents: 100 },
  { label: 'Re', latin: 'shuddha re', cents: 200 },
  { label: 'ga', latin: 'komal ga', cents: 300 },
  { label: 'Ga', latin: 'shuddha ga', cents: 400 },
  { label: 'Ma', latin: 'shuddha ma', cents: 500 },
  { label: "Ma'", latin: 'tivra ma', cents: 600 },
  { label: 'Pa', latin: 'panchama', cents: 700 },
  { label: 'dha', latin: 'komal dha', cents: 800 },
  { label: 'Dha', latin: 'shuddha dha', cents: 900 },
  { label: 'ni', latin: 'komal ni', cents: 1000 },
  { label: 'Ni', latin: 'shuddha ni', cents: 1100 },
];

/**
 * Jianpu, the numbered notation of East Asia: 1-7 for the diatonic scale, with a
 * sharp on the five raised chromatic steps. A slash separates the number from
 * the period (1/1 is 1 one period up, not eleven; it is a tracker separator,
 * not Jianpu's duration dot); this is fixed do at degree 0, not a key-relative
 * tonic, because a tracker pattern carries no key signature.
 */
export const JIANPU_NOTES: DegreeName[] = [
  { label: '1', latin: 'do', cents: 0 },
  { label: '\u266f1', latin: 'raised do', cents: 100 },
  { label: '2', latin: 're', cents: 200 },
  { label: '\u266f2', latin: 'raised re', cents: 300 },
  { label: '3', latin: 'mi', cents: 400 },
  { label: '4', latin: 'fa', cents: 500 },
  { label: '\u266f4', latin: 'raised fa', cents: 600 },
  { label: '5', latin: 'sol', cents: 700 },
  { label: '\u266f5', latin: 'raised sol', cents: 800 },
  { label: '6', latin: 'la', cents: 900 },
  { label: '\u266f6', latin: 'raised la', cents: 1000 },
  { label: '7', latin: 'ti', cents: 1100 },
];

/** The named tables the pattern column can write, by notation. */
export const NAMED_TABLES: Partial<Record<Notation, DegreeName[]>> = {
  cyrillic: CYRILLIC_NOTES,
  chinese: CHINESE_LU,
  japanese: JAPANESE_RITSU,
  korean: KOREAN_YUL,
  french: FRENCH_NOTES,
  spanish: SPANISH_NOTES,
  arabic: ARABIC_NOTES,
  farsi: FARSI_NOTES,
  inuit: INUIT_NOTES,
  sargam: SARGAM_NOTES,
  jianpu: JIANPU_NOTES,
};

/**
 * The named step a degree belongs to, or null when it sits between names. The
 * tolerance is a third of a step and never over 20 cents, so a tuning that is
 * not on the twelve-tone grid keeps its numeric labels rather than rounding
 * every pitch into the nearest name.
 */
export function nearestDegreeName<T extends DegreeName>(
  t: Tuning,
  step: number,
  table: readonly T[],
): T | null {
  const cents = centsOf(t, step);
  const inPeriod = cents - Math.floor(cents / t.periodCents) * t.periodCents;
  const tolerance = Math.min(stepCents(t) / 3, 20);
  let best: T | null = null;
  let bestGap = Infinity;
  for (const d of table) {
    const gap = Math.abs(inPeriod - d.cents);
    if (gap < bestGap) {
      bestGap = gap;
      best = d;
    }
  }
  return bestGap <= tolerance ? best : null;
}

/* ------------------------------------------------------------ Arabic maqam */

/**
 * The seven degrees of the Arabic maqam, as they are named in Arabic theory and
 * still called by players: rast, dukah, sikah, jaharkah, nawa, husayni, awj.
 * The cents are the Rast positions — the ones the names were coined for — with
 * the neutral third (sikah, 350¢) and seventh (awj, 1050¢) between the Western
 * degrees.
 */
/** A maqam degree: a named pitch, written in Latin and in Arabic script. */
export interface MaqamDegree extends DegreeName {
  arabic: string;
}

export const MAQAM_DEGREES: MaqamDegree[] = [
  { label: 'RST', arabic: '\u0631\u0627\u0633\u062a', latin: 'rast', cents: 0 },
  { label: 'DUK', arabic: '\u062f\u0648\u0643\u0627\u0647', latin: 'dukah', cents: 200 },
  { label: 'SIK', arabic: '\u0633\u064a\u0643\u0627\u0647', latin: 'sikah', cents: 350 },
  { label: 'JAH', arabic: '\u062c\u0647\u0627\u0631\u0643\u0627\u0647', latin: 'jaharkah', cents: 500 },
  { label: 'NAW', arabic: '\u0646\u0648\u0627', latin: 'nawa', cents: 700 },
  { label: 'HUS', arabic: '\u062d\u0633\u064a\u0646\u064a', latin: 'husayni', cents: 900 },
  { label: 'AWJ', arabic: '\u0639\u0648\u062c', latin: 'awj', cents: 1050 },
];

export interface Maqam {
  id: string;
  name: string;
  /** Scale degrees in 24-EDO steps from the tonic, octave excluded. */
  steps: number[];
}

/**
 * Common maqamat as they are written in 24-EDO, the quarter-tone notation Arabic
 * music adopted a century ago: one 24-EDO step = 50 cents. Transcriptions follow
 * the standard quarter-tone readings of the scales.
 */
export const MAQAMAT: Maqam[] = [
  { id: 'rast', name: 'Rast', steps: [0, 4, 7, 10, 14, 18, 21] },
  { id: 'bayati', name: 'Bayati', steps: [0, 3, 6, 10, 14, 16, 20] },
  { id: 'hijaz', name: 'Hijaz', steps: [0, 2, 8, 10, 14, 16, 20] },
  { id: 'saba', name: 'Saba', steps: [0, 3, 6, 8, 14, 16, 20] },
  { id: 'kurd', name: 'Kurd', steps: [0, 2, 6, 10, 14, 16, 20] },
  { id: 'nahawand', name: 'Nahawand', steps: [0, 4, 6, 10, 14, 16, 20] },
  { id: 'ajam', name: "'Ajam", steps: [0, 4, 8, 10, 14, 18, 22] },
  { id: 'huzam', name: 'Huzam', steps: [0, 3, 7, 9, 15, 17, 21] },
];

/** A maqam as a seven-note scale tuning, its degrees in cents of 24-EDO. */
export function maqamTuning(m: Maqam, rootHz = C0_HZ): Tuning {
  return {
    name: `Maqam ${m.name}`,
    type: 'scale',
    divisions: m.steps.length,
    periodCents: 1200,
    rootHz,
    steps: m.steps.map((s) => s * 50),
  };
}

/* -------------------------------------------------------- tuning systems */

/** Cents of a frequency ratio. */
function ratioCents(n: number, d: number): number {
  return 1200 * Math.log2(n / d);
}

const SEMITONES = [0, 100, 200, 300, 400, 500, 600, 700, 800, 900, 1000, 1100];

/**
 * Twelve notes built from a chain of fifths (six up, five down), each placed on
 * the nearest semitone. This is how Pythagorean and meantone tunings are made:
 * pick the size of the fifth and the rest follows.
 */
function fifthChain(fifthCents: number): number[] {
  const out: number[] = new Array(12).fill(Number.NaN);
  for (let k = -5; k <= 6; k++) {
    const c = (((k * fifthCents) % 1200) + 1200) % 1200;
    out[Math.round(c / 100) % 12] = c;
  }
  return out.map((c, i) => (Number.isFinite(c) ? c : SEMITONES[i]!));
}

/** 5-limit just intonation on C: every note a small whole-number ratio. */
const JUST_RATIOS: Array<[number, number]> = [
  [1, 1],
  [16, 15],
  [9, 8],
  [6, 5],
  [5, 4],
  [4, 3],
  [45, 32],
  [3, 2],
  [8, 5],
  [5, 3],
  [9, 5],
  [15, 8],
];

/**
 * Well-tempered readings in wide use, in cents from C. Werckmeister III (1691),
 * Kirnberger III and Vallotti (1754): the standard published tables, kept here
 * because re-deriving them means re-deriving a temperament's construction
 * rather than a single fifth.
 */
const WERCKMEISTER_III = [0, 90.225, 192.18, 294.135, 390.225, 498.045, 588.27, 696.09, 792.18, 888.27, 996.09, 1092.18];
const KIRNBERGER_III = [0, 90.225, 193.157, 294.135, 386.314, 498.045, 590.224, 696.578, 792.18, 889.735, 996.09, 1090.225];
const VALLOTTI = [0, 94.135, 196.09, 298.045, 392.18, 501.955, 596.09, 698.045, 796.09, 894.135, 1000, 1090.225];

export const TUNING_SYSTEMS: Array<{ id: string; name: string; title: string }> = [
  { id: 'bp', name: 'Bohlen–Pierce', title: '13 equal divisions of 3:1 — a tritave, not an octave' },
  { id: 'just', name: 'Just', title: '5-limit just intonation: pure thirds and fifths on C' },
  { id: 'pythagorean', name: 'Pythag.', title: 'Pythagorean: twelve pure 3:2 fifths' },
  { id: 'meantone', name: 'Meantone', title: 'Quarter-comma meantone: four fifths make a pure major third' },
  { id: 'werckmeister', name: 'Werck. III', title: 'Werckmeister III, 1691' },
  { id: 'kirnberger', name: 'Kirnb. III', title: 'Kirnberger III' },
  { id: 'vallotti', name: 'Vallotti', title: 'Vallotti, 1754' },
];

/** A tuning system by id, as a scale or an equal division. */
export function systemTuning(id: string, rootHz = C0_HZ): Tuning {
  const scale = (name: string, steps: number[]): Tuning => ({
    name,
    type: 'scale',
    divisions: steps.length,
    periodCents: 1200,
    rootHz,
    steps,
  });
  switch (id) {
    case 'bp':
      return edoTuning(13, { name: 'Bohlen–Pierce', periodCents: 1200 * Math.log2(3), rootHz });
    case 'just':
      return scale('Just (5-limit)', JUST_RATIOS.map(([n, d]) => ratioCents(n, d)));
    case 'pythagorean':
      return scale('Pythagorean', fifthChain(ratioCents(3, 2)));
    case 'meantone':
      return scale('Meantone (1/4 comma)', fifthChain((1200 * Math.log2(5)) / 4));
    case 'werckmeister':
      return scale('Werckmeister III', WERCKMEISTER_III.slice());
    case 'kirnberger':
      return scale('Kirnberger III', KIRNBERGER_III.slice());
    case 'vallotti':
      return scale('Vallotti', VALLOTTI.slice());
    default:
      return edoTuning(12, { rootHz });
  }
}

/**
 * The maqam degree a step belongs to, or null when it sits between two of them.
 * A seven-note maqam scale names every degree by index; any other tuning is
 * matched by pitch, within a third of a step and never more than 20 cents, so a
 * quarter tone between two degrees keeps its numeric label rather than being
 * pressed into a name it does not have.
 */
function maqamDegree(t: Tuning, step: number): MaqamDegree | null {
  // A seven-note maqam scale names every degree by index; any other tuning is
  // matched by pitch, the same way the other name tables are.
  if (t.type === 'scale' && t.divisions === MAQAM_DEGREES.length) {
    return MAQAM_DEGREES[step] ?? null;
  }
  return nearestDegreeName(t, step, MAQAM_DEGREES);
}

/**
 * Parse one Scala pitch value. A ratio is a slash pair (5/4), a backslash pair
 * (5\4), or an integer (2); a decimal is cents. This is exported because the
 * editor uses the same reading for a step as a file import does.
 */
export function parseInterval(line: string): number {
  const token = line.trim().split(/\s+/)[0] ?? '';
  if (!token) throw new Error('empty interval');
  if (token.includes('/')) {
    const [a, b] = token.split('/').map((s) => parseFloat(s));
    if (Number.isFinite(a) && Number.isFinite(b) && a! > 0 && b! > 0) {
      return 1200 * Math.log2(a! / b!);
    }
    throw new Error(`not a ratio: ${line}`);
  }
  if (token.includes('\\')) {
    const [a, b] = token.split('\\').map((s) => parseFloat(s));
    if (Number.isFinite(a) && Number.isFinite(b) && b! > 0) return (1200 * a!) / b!;
    throw new Error(`not a ratio: ${line}`);
  }
  // A bare integer is a ratio (2 is 2/1), not two cents.
  if (/^[+-]?\d+$/.test(token)) {
    const ratio = Number(token);
    if (ratio > 0) return 1200 * Math.log2(ratio);
  }
  const cents = Number(token);
  if (Number.isFinite(cents)) return cents;
  throw new Error(`not an interval: ${line}`);
}

/**
 * Parse a Scala .scl file into a Tuning. Scala omits the implicit 1/1 root and
 * makes the last pitch the period, while Tuning stores the root in `steps` and
 * leaves the period implicit. Fold the file's form into the engine's form here.
 */
export function parseScl(text: string, filename = 'scale.scl'): Tuning {
  const raw = text.split(/\r?\n/);
  const content = (line: string): string => line.replace(/!.*$/, '').trim();
  let at = 0;
  while (at < raw.length && raw[at]!.trim().startsWith('!')) at += 1;
  // The Scala description may legally be empty. Keep the first non-comment
  // line even when it is blank, rather than treating the count as its title.
  if (at >= raw.length) throw new Error('Not a Scala file: too short');
  const description = content(raw[at]!);
  at += 1;
  while (at < raw.length && (!content(raw[at]!) || raw[at]!.trim().startsWith('!'))) at += 1;
  if (at >= raw.length) throw new Error('Scala file has no note count');
  const countLine = content(raw[at]!);
  if (!/^\d+$/.test(countLine)) throw new Error('Scala file has no note count');
  const count = parseInt(countLine, 10);
  at += 1;
  const values: number[] = [];
  const spellings: string[] = [];
  for (let i = 0; i < count; i++) {
    while (at < raw.length && (!content(raw[at]!) || raw[at]!.trim().startsWith('!'))) at += 1;
    if (at >= raw.length) throw new Error(`Scala file says ${count} notes but has ${i}`);
    const spelling = content(raw[at]!);
    values.push(parseInterval(spelling));
    spellings.push(spelling);
    at += 1;
  }
  // A zero-note file is just the implicit 1/1; keep it usable as a one-note
  // scale rather than rejecting a legal Scala file.
  if (values.length === 0) {
    return { name: description || filename, type: 'scale', divisions: 1, periodCents: 1200, rootHz: C0_HZ, steps: [0], intervals: [null] };
  }
  const periodCents = values[values.length - 1]!;
  if (!Number.isFinite(periodCents) || periodCents <= 0) throw new Error('Scala period is not positive');
  const steps = [0, ...values.slice(0, -1)];
  const intervals: (string | null)[] = [null, ...spellings.slice(0, -1)];
  if (steps.some((c) => !Number.isFinite(c) || c < 0 || c >= periodCents)) {
    throw new Error('Scala scale has a step outside its period');
  }
  const ordered = steps
    .map((cents, i) => ({ cents, interval: intervals[i] ?? null }))
    .sort((a, b) => a.cents - b.cents);
  return {
    name: description || filename,
    type: 'scale',
    divisions: ordered.length,
    periodCents,
    rootHz: C0_HZ,
    steps: ordered.map((row) => row.cents),
    intervals: ordered.map((row) => row.interval),
  };
}

/** A cents value with a decimal point, as the .scl format requires. */
function sclCents(cents: number): string {
  const text = cents.toFixed(5).replace(/\.?0+$/, '');
  return text.includes('.') ? text : `${text}.0`;
}

/** Keep an authored ratio spelling only while it still means this degree. */
function sclPitch(cents: number, raw: string | null | undefined): string {
  if (!raw) return sclCents(cents);
  const spelling = raw.replace(/[\r\n!]+/g, ' ').trim();
  if (!spelling) return sclCents(cents);
  try {
    if (Math.abs(parseInterval(spelling) - cents) <= 1e-4) return spelling;
  } catch {
    // Fall through to cents.
  }
  return sclCents(cents);
}

/**
 * Serialize a tuning as a Scala .scl file. Scala's count includes the period
 * but omits the implicit root; this writes the period as the last pitch, so a
 * Daruma tuning opens in other Scala readers and comes back unchanged here.
 */
export function sclText(t: Tuning): string {
  // An exclamation mark starts a comment anywhere in a Scala line, so the
  // description must not contain one or the count/pitches that follow would be
  // hidden from other readers.
  const description =
    t.name.replace(/[\r\n!]+/g, ' ').replace(/\s+/g, ' ').trim() || 'Daruma tuning';
  if (!Number.isFinite(t.periodCents) || t.periodCents <= 0) throw new Error('The period must be positive');
  let values: number[];
  let written: string[];
  if (t.type === 'edo') {
    values = Array.from({ length: t.divisions }, (_, i) => ((i + 1) * t.periodCents) / t.divisions);
    written = values.map(sclCents);
  } else {
    // Pair each spelling with its cents before sorting; indices into the
    // original steps would otherwise attach a ratio to the wrong degree.
    const rows = (t.steps ?? []).map((cents, i) => ({ cents, interval: t.intervals?.[i] ?? null }));
    if (rows.length === 0) rows.push({ cents: 0, interval: null });
    if (!rows.some((row) => Math.abs(row.cents) < 1e-9)) {
      rows.push({ cents: 0, interval: null });
    }
    rows.sort((a, b) => a.cents - b.cents);
    if (rows.some((row) => !Number.isFinite(row.cents))) {
      throw new Error('A scale step is not a finite number');
    }
    if (rows[0]!.cents < -1e-9 || rows.some((row) => row.cents >= t.periodCents)) {
      throw new Error('A scale step is outside the period');
    }
    values = [...rows.slice(1).map((row) => row.cents), t.periodCents];
    written = [
      ...rows.slice(1).map((row) => sclPitch(row.cents, row.interval)),
      sclCents(t.periodCents),
    ];
  }
  if (values.length === 0) values.push(t.periodCents);
  if (written.length !== values.length) written = values.map(sclCents);
  return [`! ${description}`, description, String(values.length), ...written].join('\n') + '\n';
}

export function tuningSummary(t: Tuning): string {
  const period = (t.periodCents / 1200).toFixed(3);
  const tail = t.periodCents === 1200 ? translate('octave') : `${period} ${translate('period')}`;
  if (t.type === 'scale') {
    return translate(`${t.name} · ${t.divisions} notes / ${tail}`);
  }
  const s = stepCents(t);
  return translate(`${t.divisions}-EDO · step ${s.toFixed(3)}¢ · ${tail}`);
}
