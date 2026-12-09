// The personal chord and progression shelf. A voicing is a shape plus the
// writer settings that make it a particular arrangement; a progression is a
// sequence of those voicings with root motion between them. The shelf is kept
// outside the song, like the tuning bank, so a progression can travel between
// projects. Nothing here touches the DOM: the wheel's library panel and the
// order drop target both read this module.

import {
  CHORDS,
  SCALE_CHORD_ID,
  chordById,
  chordSpelling,
  scaleChord,
  type ChordShape,
  type ChordSpread,
  type ChordWrite,
} from './chords';
import { centsOf, type Tuning } from './tuning';

export const CUSTOM_CHORD_ID = 'custom';

export interface SavedChord {
  id: string;
  name: string;
  /** A built-in shape id, `scale`, or `custom` for authored intervals. */
  shapeId: string;
  /** Cents above the root, only for shapeId `custom`. */
  customCents?: number[];
  /** Which voice sits lowest: 0 is root position. */
  inversion: number;
  spread: ChordSpread;
  /** Track the chord starts on; null starts at the cursor's track. */
  start: number | null;
  /** 1 stacks voices on neighbouring tracks, 2 leaves a track between. */
  step: 1 | 2;
}

/** A step's motion is measured from the previous step, in periods. */
export interface ProgressionStep {
  chord: SavedChord;
  motion: number;
}

export interface SavedProgression {
  id: string;
  name: string;
  steps: ProgressionStep[];
  savedAt: number;
}

/** A named root move, so a favourite motion can be used in any progression. */
export interface SavedMotion {
  id: string;
  name: string;
  motion: number;
  savedAt: number;
}

export interface ChordLibrary {
  chords: SavedChord[];
  progressions: SavedProgression[];
  motions: SavedMotion[];
}

function emptyLibrary(): ChordLibrary {
  return { chords: [], progressions: [], motions: [] };
}

export const CHORD_LIBRARY_KEY = 'edo.chordlibrary.v1';
const LIMIT = 80;

/** Common root motions, in periods, so they mean the same interval in any EDO. */
export const MOTION_CHOICES: ReadonlyArray<readonly [number, string]> = [
  [0, 'same root'],
  [7 / 12, 'up a fifth'],
  [5 / 12, 'up a fourth'],
  [-5 / 12, 'down a fourth'],
  [-7 / 12, 'down a fifth'],
  [2 / 12, 'up a step'],
  [-2 / 12, 'down a step'],
  [4 / 12, 'up a major third'],
  [-3 / 12, 'down a minor third'],
  [3 / 12, 'up a minor third'],
  [-4 / 12, 'down a major third'],
  [1 / 12, 'up a semitone'],
  [-1 / 12, 'down a semitone'],
];

function whole(value: unknown, fallback: number, min: number, max: number): number {
  const number = Number(value);
  return Number.isFinite(number) ? Math.max(min, Math.min(max, Math.round(number))) : fallback;
}

function finite(value: unknown, fallback: number): number {
  const number = Number(value);
  return Number.isFinite(number) ? number : fallback;
}

function id(prefix: string): string {
  return `${prefix}${Date.now().toString(36)}${Math.random().toString(36).slice(2, 7)}`;
}

function cloneChord(chord: SavedChord): SavedChord {
  return { ...chord };
}

function cloneStep(step: ProgressionStep): ProgressionStep {
  return { chord: cloneChord(step.chord), motion: step.motion };
}

function cloneProgression(progression: SavedProgression): SavedProgression {
  return {
    ...progression,
    steps: progression.steps.map(cloneStep),
  };
}

/** The short name of a saved voicing's shape. */
export function shapeLabel(chord: SavedChord): string {
  if (chord.shapeId === SCALE_CHORD_ID) return 'in-scale';
  if (chord.shapeId === CUSTOM_CHORD_ID) return 'custom';
  return chordById(chord.shapeId)?.name ?? chord.shapeId;
}

export function inversionLabel(inversion: number): string {
  const n = whole(inversion, 0, 0, 3);
  return ['root position', '1st inversion', '2nd inversion', '3rd inversion'][n]!;
}

/** A one-line description for a shelf row. */
export function chordDescription(chord: SavedChord): string {
  return `${shapeLabel(chord)} · ${inversionLabel(chord.inversion)} · ${chord.spread}`;
}

export function motionLabel(motion: number): string {
  const found = MOTION_CHOICES.find(([value]) => Math.abs(value - motion) < 1e-6);
  if (found) return found[1];
  const periods = motion * 12;
  return `${periods >= 0 ? '+' : ''}${periods.toFixed(2)}/12 period`;
}

/** Every root motion the UI offers, plus one exact value if it is unusual. */
export function motionChoices(current: number): Array<{ value: number; label: string }> {
  const out = MOTION_CHOICES.map(([value, label]) => ({ value, label }));
  if (!out.some((choice) => Math.abs(choice.value - current) < 1e-6)) {
    out.push({ value: current, label: motionLabel(current) });
  }
  return out;
}

/** Validate a voicing read from storage or from a progression file. */
export function normaliseSavedChord(raw: unknown): SavedChord | null {
  if (!raw || typeof raw !== 'object') return null;
  const src = raw as Partial<SavedChord>;
  const shapeId = typeof src.shapeId === 'string' ? src.shapeId : '';
  if (!shapeId || (shapeId !== SCALE_CHORD_ID && shapeId !== CUSTOM_CHORD_ID && !chordById(shapeId))) return null;
  let customCents: number[] | undefined;
  if (shapeId === CUSTOM_CHORD_ID) {
    if (!Array.isArray(src.customCents)) return null;
    customCents = src.customCents
      .map((value) => Number(value))
      .filter((value) => Number.isFinite(value) && value >= 0)
      .sort((a, b) => a - b)
      .slice(0, 32);
    if (customCents.length < 2) return null;
    if (!customCents.some((value) => Math.abs(value) < 1e-6)) customCents.unshift(0);
  }
  const name =
    typeof src.name === 'string' && src.name.trim()
      ? src.name.trim().slice(0, 80)
      : shapeLabel({
          id: '',
          name: '',
          shapeId,
          inversion: 0,
          spread: 'close',
          start: null,
          step: 1,
        });
  const start = src.start === null || src.start === undefined ? null : whole(src.start, 0, 0, 127);
  return {
    id: typeof src.id === 'string' && src.id ? src.id : id('c'),
    name,
    shapeId,
    customCents,
    inversion: whole(src.inversion, 0, 0, 3),
    spread: src.spread === 'open' ? 'open' : 'close',
    start,
    step: src.step === 2 ? 2 : 1,
  };
}

/** Validate a stored progression; a step without a valid chord is discarded. */
export function normaliseProgression(raw: unknown): SavedProgression | null {
  if (!raw || typeof raw !== 'object') return null;
  const src = raw as Partial<SavedProgression>;
  if (!Array.isArray(src.steps)) return null;
  const steps: ProgressionStep[] = [];
  for (const rawStep of src.steps) {
    if (!rawStep || typeof rawStep !== 'object') continue;
    const step = rawStep as Partial<ProgressionStep>;
    const chord = normaliseSavedChord(step.chord);
    if (!chord) continue;
    const motion = finite(step.motion, 0);
    steps.push({ chord, motion: Math.max(-4, Math.min(4, motion)) });
    if (steps.length >= 32) break;
  }
  if (steps.length === 0) return null;
  const name = typeof src.name === 'string' && src.name.trim() ? src.name.trim().slice(0, 80) : 'Progression';
  return {
    id: typeof src.id === 'string' && src.id ? src.id : id('p'),
    name,
    steps,
    savedAt: Number.isFinite(src.savedAt) ? (src.savedAt as number) : 0,
  };
}

function normaliseMotion(raw: unknown): SavedMotion | null {
  if (!raw || typeof raw !== 'object') return null;
  const src = raw as Partial<SavedMotion>;
  const motion = Number(src.motion);
  if (!Number.isFinite(motion)) return null;
  const name = typeof src.name === 'string' && src.name.trim() ? src.name.trim().slice(0, 80) : motionLabel(motion);
  return {
    id: typeof src.id === 'string' && src.id ? src.id : id('m'),
    name,
    motion: Math.max(-4, Math.min(4, motion)),
    savedAt: Number.isFinite(src.savedAt) ? (src.savedAt as number) : 0,
  };
}

/** Validate a complete shelf; corrupt entries are skipped, not fatal. */
export function normaliseLibrary(raw: unknown): ChordLibrary {
  if (!raw || typeof raw !== 'object') return emptyLibrary();
  const src = raw as Partial<ChordLibrary>;
  const chords: SavedChord[] = [];
  const progressions: SavedProgression[] = [];
  const motions: SavedMotion[] = [];
  if (Array.isArray(src.chords)) {
    for (const rawChord of src.chords) {
      const chord = normaliseSavedChord(rawChord);
      if (chord) chords.push(chord);
    }
  }
  if (Array.isArray(src.progressions)) {
    for (const rawProgression of src.progressions) {
      const progression = normaliseProgression(rawProgression);
      if (progression) progressions.push(progression);
    }
  }
  if (Array.isArray(src.motions)) {
    for (const rawMotion of src.motions) {
      const motion = normaliseMotion(rawMotion);
      if (motion) motions.push(motion);
    }
  }
  return {
    chords: chords.slice(-LIMIT),
    progressions: progressions.slice(-LIMIT),
    motions: motions.slice(-LIMIT),
  };
}

/** The shelf is intentionally outside the song, so it survives project changes. */
export function loadChordLibrary(): ChordLibrary {
  try {
    if (typeof localStorage === 'undefined') return emptyLibrary();
    return normaliseLibrary(JSON.parse(localStorage.getItem(CHORD_LIBRARY_KEY) ?? 'null'));
  } catch {
    return emptyLibrary();
  }
}

function writeChordLibrary(library: ChordLibrary): boolean {
  try {
    if (typeof localStorage === 'undefined') return false;
    localStorage.setItem(CHORD_LIBRARY_KEY, JSON.stringify(normaliseLibrary(library)));
    return true;
  } catch {
    return false;
  }
}

/** Save a voicing by name. The same name replaces its earlier entry. */
export function saveChord(library: ChordLibrary, chord: SavedChord): ChordLibrary | null {
  const clean = normaliseSavedChord(chord);
  if (!clean) return null;
  const same = library.chords.find((entry) => entry.name.toLowerCase() === clean.name.toLowerCase());
  const saved = { ...clean, id: same?.id ?? clean.id };
  const next: ChordLibrary = {
    ...library,
    chords: same
      ? library.chords.map((entry) => (entry.id === same.id ? saved : entry))
      : [...library.chords, saved].slice(-LIMIT),
  };
  return writeChordLibrary(next) ? next : null;
}

export function deleteChord(library: ChordLibrary, chordId: string): ChordLibrary {
  const next = { ...library, chords: library.chords.filter((chord) => chord.id !== chordId) };
  return writeChordLibrary(next) ? next : library;
}

/** Save a progression by name. The same name replaces its earlier entry. */
export function saveProgression(
  library: ChordLibrary,
  progression: SavedProgression,
): ChordLibrary | null {
  const clean = normaliseProgression(progression);
  if (!clean) return null;
  const same = library.progressions.find(
    (entry) => entry.name.toLowerCase() === clean.name.toLowerCase(),
  );
  const saved = {
    ...cloneProgression(clean),
    id: same?.id ?? clean.id,
    savedAt: Date.now(),
  };
  const next: ChordLibrary = {
    ...library,
    progressions: same
      ? library.progressions.map((entry) => (entry.id === same.id ? saved : entry))
      : [...library.progressions, saved].slice(-LIMIT),
  };
  return writeChordLibrary(next) ? next : null;
}

export function deleteProgression(library: ChordLibrary, progressionId: string): ChordLibrary {
  const next = {
    ...library,
    progressions: library.progressions.filter((progression) => progression.id !== progressionId),
  };
  return writeChordLibrary(next) ? next : library;
}

/** Save a named root motion. The same name replaces its earlier entry. */
export function saveMotion(library: ChordLibrary, motion: SavedMotion): ChordLibrary | null {
  const clean = normaliseMotion(motion);
  if (!clean) return null;
  const same = library.motions.find((entry) => entry.name.toLowerCase() === clean.name.toLowerCase());
  const saved = { ...clean, id: same?.id ?? clean.id, savedAt: Date.now() };
  const next: ChordLibrary = {
    ...library,
    motions: same
      ? library.motions.map((entry) => (entry.id === same.id ? saved : entry))
      : [...library.motions, saved].slice(-LIMIT),
  };
  return writeChordLibrary(next) ? next : null;
}

export function deleteMotion(library: ChordLibrary, motionId: string): ChordLibrary {
  const next = { ...library, motions: library.motions.filter((motion) => motion.id !== motionId) };
  return writeChordLibrary(next) ? next : library;
}

/** The shape a saved voicing means in this tuning and at this root. */
export function resolveSavedChord(t: Tuning, root: number, chord: SavedChord): ChordShape | null {
  if (chord.shapeId === SCALE_CHORD_ID) return scaleChord(t, root);
  if (chord.shapeId === CUSTOM_CHORD_ID) {
    const cents = chord.customCents;
    if (!cents || cents.length < 2) return null;
    return {
      id: `custom:${chord.id}`,
      name: chord.name,
      cents,
      mood: {
        label: 'Custom',
        text: 'An interval set you saved yourself. Its voices are measured in cents from the root.',
      },
    };
  }
  return chordById(chord.shapeId);
}

/** Apply a saved voicing's inversion, spread and layout to the writer. */
export function writeFor(saved: SavedChord, base: ChordWrite): ChordWrite {
  return {
    ...base,
    inversion: saved.inversion,
    spread: saved.spread,
    start: saved.start,
    step: saved.step,
  };
}

/**
 * The degree nearest a root motion, measured in periods from `root`. Unlike a
 * chord voice this search must be able to descend: a progression that says
 * "down a fourth" is not a progression that stays on the same root. The search
 * is in cents, and starts from the estimated degree so an uneven scale is not
 * assumed to have equal steps. Degrees stay at zero or above because a pattern
 * cell cannot hold a negative note.
 */
export function rootForMotion(t: Tuning, root: number, motion: number): number {
  const target = centsOf(t, root) + motion * t.periodCents;
  const averageStep = t.periodCents / Math.max(1, t.divisions);
  const estimate = Math.round(root + (motion * t.periodCents) / averageStep);
  const reach = Math.ceil(Math.abs(motion) * t.divisions) + 2;
  const from = Math.max(0, estimate - reach);
  const to = Math.max(from, estimate + reach);
  let best = from;
  let bestDelta = Infinity;
  for (let degree = from; degree <= to; degree++) {
    const delta = Math.abs(centsOf(t, degree) - target);
    if (delta < bestDelta) {
      bestDelta = delta;
      best = degree;
    }
  }
  return best;
}

/** The roots of a progression, with each step's motion accumulating from the base. */
export function progressionRoots(t: Tuning, baseRoot: number, steps: readonly ProgressionStep[]): number[] {
  let motion = 0;
  return steps.map((step) => {
    motion += step.motion;
    return rootForMotion(t, baseRoot, motion);
  });
}

/** A saved voicing built from a wheel shape. */
export function chordFromShape(shape: ChordShape, write: ChordWrite, name = ''): SavedChord {
  const custom = shape.id.startsWith('custom:') && shape.cents ? [...shape.cents] : undefined;
  return {
    id: id('c'),
    name: name.trim() || shape.name,
    shapeId: custom ? CUSTOM_CHORD_ID : shape.id,
    customCents: custom,
    inversion: whole(write.inversion, 0, 0, 3),
    spread: write.spread === 'open' ? 'open' : 'close',
    start: write.start === null ? null : whole(write.start, 0, 0, 127),
    step: write.step === 2 ? 2 : 1,
  };
}

export type SuggestionStyle = 'balanced' | 'common' | 'stepwise';

export interface ChordSuggestion {
  shape: ChordShape;
  /** Root motion from the previous chord, in periods. */
  motion: number;
  /** The root degree the suggestion lands on. */
  root: number;
  /** How many tones it shares with the chord it follows. */
  shared: number;
  reason: string;
  score: number;
}

/** Pitch classes in cents; a voice a period away is the same class. */
function classes(intervals: readonly number[], period: number): number[] {
  return intervals.map((cents) => ((cents % period) + period) % period).sort((a, b) => a - b);
}

function sharedClasses(a: readonly number[], b: readonly number[], period: number): number {
  let shared = 0;
  for (const x of a) {
    if (b.some((y) => Math.min(Math.abs(x - y), period - Math.abs(x - y)) <= 30)) shared++;
  }
  return shared;
}

/** A fifth or fourth is the strongest root motion; a step is next. */
function motionScore(motion: number): number {
  const period = 1;
  const at = ((motion % period) + period) % period;
  const near = (target: number): boolean => Math.abs(at - target) < 1e-6;
  if (near(7 / 12) || near(5 / 12)) return 7;
  if (near(2 / 12) || near(10 / 12)) return 5;
  if (near(4 / 12) || near(8 / 12) || near(3 / 12) || near(9 / 12)) return 4;
  if (near(0)) return 1;
  if (near(6 / 12)) return 0;
  return 2;
}

/**
 * A gentle next-chord aid. It tries the built-in shapes and the in-scale chord
 * at common root motions, then ranks them by common tones, root movement and
 * whether the tuning can spell them. Nothing here edits the song; the library
 * panel turns a chosen suggestion into a progression step.
 */
export function suggestNext(
  t: Tuning,
  shape: ChordShape,
  root: number,
  limit = 4,
  style: SuggestionStyle = 'balanced',
): ChordSuggestion[] {
  const current = chordSpelling(t, root, shape);
  const currentClasses = classes(
    current.map((voice) => voice.cents),
    t.periodCents,
  );
  const candidateMotions = MOTION_CHOICES.map(([motion]) => motion).concat([0.25, -0.25]);
  const out: ChordSuggestion[] = [];
  const seen = new Set<string>();

  const consider = (candidate: ChordShape, motion: number): void => {
    const candidateRoot = rootForMotion(t, root, motion);
    const voices = chordSpelling(t, candidateRoot, candidate);
    if (voices.length === 0) return;
    const shared = sharedClasses(
      currentClasses,
      classes(
        voices.map((voice) => voice.cents),
        t.periodCents,
      ),
      t.periodCents,
    );
    const movement = motionScore(motion);
    if (shared === 0 && movement < 5) return;
    if (style === 'stepwise' && movement !== 5) return;
    const exact = voices.every((voice) => voice.exact) ? 2 : -1;
    const sameShape = candidate.id === shape.id ? 1 : 0;
    const sharedWeight = style === 'common' ? 6 : style === 'stepwise' ? 3 : 4;
    const movementWeight = style === 'stepwise' ? 4 : 2;
    const score = shared * sharedWeight + movement * movementWeight + exact + sameShape;
    const key = `${candidate.id}@${motion.toFixed(6)}`;
    if (seen.has(key)) return;
    // The chord the writer already has is not a suggestion.
    if (candidate.id === shape.id && Math.abs(motion) < 1e-6) return;
    seen.add(key);
    const why: string[] = [];
    if (shared > 0) why.push(`${shared} shared tone${shared === 1 ? '' : 's'}`);
    else why.push('a fresh colour');
    if (Math.abs(motion) > 1e-6) why.push(motionLabel(motion));
    if (!exact) why.push('not exact in this tuning');
    out.push({
      shape: candidate,
      motion,
      root: candidateRoot,
      shared,
      reason: why.join(' · '),
      score,
    });
  };

  for (const motion of candidateMotions) {
    for (const candidate of CHORDS) consider(candidate, motion);
    const rootHere = rootForMotion(t, root, motion);
    const scale = scaleChord(t, rootHere);
    if (scale) consider(scale, motion);
  }

  out.sort((a, b) => b.score - a.score || a.shape.name.localeCompare(b.shape.name));
  limit = Math.max(1, limit);
  // A gentle aid is more useful when it shows different colours, not four
  // motions of the same shape. Keep the ranking, but take one candidate per
  // shape first, then fill any remaining places with the next best moves.
  const diverse: ChordSuggestion[] = [];
  for (const candidate of out) {
    if (diverse.length >= limit) break;
    if (!diverse.some((chosen) => chosen.shape.id === candidate.shape.id)) diverse.push(candidate);
  }
  for (const candidate of out) {
    if (diverse.length >= limit) break;
    if (!diverse.includes(candidate)) diverse.push(candidate);
  }
  return diverse;
}
