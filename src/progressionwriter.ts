// Turn a saved progression into pattern copies for the order. This is kept
// separate from the app shell so the whole copy-and-write path can be tested
// without a DOM, a song, or the order panel.
import { voicedCents, writeChordCell, writeChordTracks, type ChordWrite } from './chords';
import { progressionRoots, resolveSavedChord, writeFor, type SavedProgression } from './chordlibrary';
import { cloneCell, type Pattern } from './song';
import type { Tuning } from './tuning';

export interface ProgressionWriteContext {
  tuning: Tuning;
  /** The root under the cursor when the progression is dropped. */
  baseRoot: number;
  /** The track under the cursor when the voicing has no saved start. */
  startTrack: number;
  instrument: number;
  chordWrite: ChordWrite;
  /** The voice count of each track, in order. */
  trackVoices: readonly number[];
}

export interface ProgressionWriteResult {
  /** One copy per step that could be written. */
  patterns: Pattern[];
  /** Steps that did not fit the tuning or the available tracks. */
  skipped: number;
  roots: number[];
}

/**
 * Clear the old chord at the target track before the new one lands. A chord
 * written across tracks has no per-track link, so the writer leaves a
 * `voiceSpan` marker; older patterns fall back to the run of occupied cells
 * from the start. This is the difference between replacing a chord and stacking
 * a smaller new chord on top of the old upper voices.
 */
function clearOldChord(line: Array<{ note: number | null; chord?: number[]; voiceSpan?: number }>, start: number): void {
  const first = line[start];
  if (!first) return;
  let from = start;
  let to = start;
  const marked = first.voiceSpan ?? 0;
  if (marked > 0) {
    to = start + marked - 1;
  } else if (first.chord && first.chord.length > 0) {
    to = start;
  } else if (first.note !== null) {
    // Older patterns have no span marker: the contiguous occupied run around
    // the target track is the old chord. A gap keeps an independent hit.
    while (from > 0 && line[from - 1]?.note !== null && line[from - 1]?.note !== undefined) from--;
    while (to + 1 < line.length && line[to + 1]?.note !== null && line[to + 1]?.note !== undefined) to++;
  }
  for (let i = from; i <= to && i < line.length; i++) {
    const cell = line[i];
    if (!cell) break;
    cell.note = null;
    cell.chord = undefined;
    cell.voiceSpan = undefined;
  }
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
    const start = Math.max(
      0,
      Math.min(context.trackVoices.length - 1, write.start ?? context.startTrack),
    );
    clearOldChord(line, start);
    const voices = voicedCents(context.tuning, root, shape, write).length;
    let written = 0;
    if ((context.trackVoices[start] ?? 1) > 1) {
      written = writeChordCell(
        line,
        start,
        root,
        shape,
        context.tuning,
        context.instrument,
        write,
        context.trackVoices[start]!,
      );
    } else {
      const trackList: number[] = [];
      for (let voice = 0; voice < voices; voice++) {
        const track = start + voice * write.step;
        if (track >= context.trackVoices.length) break;
        trackList.push(track);
      }
      written = writeChordTracks(
        line,
        trackList,
        root,
        shape,
        context.tuning,
        context.instrument,
        write,
      );
    }
    if (written === 0) {
      skipped += 1;
      return;
    }
    patterns.push(copy);
  });

  return { patterns, skipped, roots };
}
