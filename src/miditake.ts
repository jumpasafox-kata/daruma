// A recorded MIDI take and the post-record window's tools.
//
// While transport runs, every MIDI note-on is kept with the row it landed on,
// the fraction of that row that had elapsed, the track, the degree and the
// velocity. Nothing is written to the pattern until the user applies the take
// in the post-MIDI-record window, so a bad take can be discarded cleanly.

export interface MidiTakeNote {
  /** Pattern the note was played on. */
  pattern: number;
  /** Row in that pattern, and how far into it the key went down (0..1). */
  row: number;
  frac: number;
  track: number;
  degree: number;
  vel: number;
  inst: number;
}

export interface TakeTools {
  /** Snap each note to the nearest row. Off lands on the row it was heard in. */
  quantize: boolean;
  /** Keep only the last note for each pattern, track and row. */
  monophonic: boolean;
}

/** Apply the post-record tools and return the notes that will be written. */
export function settleTake(
  notes: readonly MidiTakeNote[],
  linesOf: (pattern: number) => number,
  tools: TakeTools,
): MidiTakeNote[] {
  let out: MidiTakeNote[] = notes.map((n) => ({ ...n }));
  if (tools.quantize) {
    out = out.map((n) => {
      const lines = Math.max(1, linesOf(n.pattern));
      let row = n.row + (n.frac >= 0.5 ? 1 : 0);
      if (row >= lines) row = lines - 1;
      return { ...n, row, frac: 0 };
    });
  }
  if (tools.monophonic) {
    const last = new Map<string, number>();
    out.forEach((n, i) => last.set(`${n.pattern}:${n.track}:${n.row}`, i));
    const keep = new Set(last.values());
    out = out.filter((_, i) => keep.has(i));
  }
  return out;
}

/** A short plain-text description of one note for the take window's list. */
export function takeNoteLine(
  note: MidiTakeNote,
  patternName: string,
  trackName: string,
): string {
  return `${patternName} · row ${note.row + 1} · ${trackName} · degree ${Math.round(note.degree)} · vel ${Math.round(note.vel * 127)}`;
}
