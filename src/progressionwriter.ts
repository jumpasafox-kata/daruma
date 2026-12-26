// Turn a saved progression into pattern copies for the order. This is kept
// separate from the app shell so the whole copy-and-write path can be tested
// without a DOM, a song, or the order panel.
import { noteLengthTicks, writeChordCell, type ChordWrite } from './chords';
import { progressionRoots, resolveSavedChord, writeFor, type SavedProgression } from './chordlibrary';
import { MAX_VOICES, cloneCell, type Pattern } from './song';
import type { Tuning } from './tuning';

export interface ProgressionWriteContext {
  tuning: Tuning;
  /** The root under the cursor when the progression is dropped. */
  baseRoot: number;
  /** The track under the cursor when the voicing has no saved start. */
  startTrack: number;
  instrument: number;
  chordWrite: ChordWrite;
  /** Song speed in ticks per row; converts the selected note length to ticks. */
  speed: number;
  /** The voice count of each track, in order. */
  trackVoices: readonly number[];
}

export interface ProgressionWriteResult {
  /** One copy per step that could be written. */
  patterns: Pattern[];
  /** Steps that did not fit the tuning or the available tracks. */
  skipped: number;
  roots: number[];
  /** Most voices any step wrote; the caller raises the target track to fit. */
  voices: number;
}

/**
 * Copy the source pattern once per progression step, write that step's chord
 * at row 0, and return the copies in step order. The source is never changed.
 * Automation is copied with its points, so editing a generated section cannot
 * mutate the groove it came from.
 */
export function writeProgression(
  source: Pattern,
  progression: SavedProgression,
  context: ProgressionWriteContext,
): ProgressionWriteResult {
  const roots = progressionRoots(context.tuning, context.baseRoot, progression.steps);
  const patterns: Pattern[] = [];
  let skipped = 0;
  let mostVoices = 0;

  progression.steps.forEach((step, index) => {
    const root = roots[index] ?? context.baseRoot;
    const shape = resolveSavedChord(context.tuning, root, step.chord);
    if (!shape) {
      skipped += 1;
      return;
    }
    const copy: Pattern = {
      name: `${progression.name} ${index + 1}`,
      lines: source.lines,
      rows: source.rows.map((row) => row.map((cell) => cloneCell(cell))),
      automation: source.automation?.map((curve) => ({
        ...curve,
        points: curve.points.map((point) => ({ ...point })),
      })),
    };
    const line = copy.rows[0];
    if (!line || context.trackVoices.length === 0) {
      skipped += 1;
      return;
    }
    const write = writeFor(step.chord, context.chordWrite);
    // Always the selected track: old saved voicings may still carry a start
    // track, but the writer now keeps the whole chord in one cell there.
    const start = Math.max(0, Math.min(context.trackVoices.length - 1, context.startTrack));
    // The selected Length applies to progression copies too; Auto removes any
    // old gate cloned from the source cell. Clamp the gate at the pattern end.
    const speed = Math.max(1, context.speed);
    const ticks = noteLengthTicks(write.length, speed);
    const len =
      ticks === undefined
        ? undefined
        : Math.max(1, Math.min(Math.round(ticks), Math.round(copy.lines * speed)));
    const written = writeChordCell(
      line,
      start,
      root,
      shape,
      context.tuning,
      context.instrument,
      write,
      MAX_VOICES,
      len,
    );
    if (written === 0) {
      skipped += 1;
      return;
    }
    mostVoices = Math.max(mostVoices, written);
    patterns.push(copy);
  });

  return { patterns, skipped, roots, voices: mostVoices };
}
