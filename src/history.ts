// Undo and redo as snapshots of the whole song.
//
// A tracker song is small enough that copying it is cheaper than tracking which
// field each edit touched, and it makes every edit path undoable for free: a
// pattern cell, a slider, an order list, a tuning change. Continuous edits such
// as dragging a slider merge into one step instead of filling the stack.

export class History {
  private states: string[] = [];
  private index = -1;
  private lastLabel = '';
  private lastAt = 0;

  constructor(
    /** Snapshots kept before the oldest one falls off. */
    private readonly limit = 120,
    /** Edits with the same label within this window replace each other. */
    private readonly mergeMs = 700,
  ) {}

  /** Start again from this state, discarding everything remembered. */
  reset(state: string): void {
    this.states = [state];
    this.index = 0;
    this.lastLabel = '';
    this.lastAt = 0;
  }

  /**
   * Record the state reached by an edit. `mergeable` lets a continuous control
   * (a slider drag, typing a name) replace its own previous step instead of
   * pushing one per event; discrete edits pass false so every keystroke stays
   * its own step.
   */
  commit(state: string, label: string, mergeable = false): void {
    if (this.index < 0) {
      this.reset(state);
      return;
    }
    if (this.states[this.index] === state) return; // nothing changed
    const now = Date.now();
    const merge =
      mergeable && label === this.lastLabel && now - this.lastAt < this.mergeMs && this.index > 0;
    if (merge) {
      this.states[this.index] = state;
    } else {
      // A new edit after an undo drops the states that were ahead.
      this.states.length = this.index + 1;
      this.states.push(state);
      if (this.states.length > this.limit) this.states.shift();
      this.index = this.states.length - 1;
    }
    this.lastLabel = label;
    this.lastAt = now;
  }

  /** The state to restore, or null at the beginning of the stack. */
  undo(): string | null {
    if (this.index <= 0) return null;
    this.index--;
    this.lastLabel = '';
    return this.states[this.index] ?? null;
  }

  /** The state to restore going forward, or null at the newest state. */
  redo(): string | null {
    if (this.index >= this.states.length - 1) return null;
    this.index++;
    this.lastLabel = '';
    return this.states[this.index] ?? null;
  }

  get canUndo(): boolean {
    return this.index > 0;
  }

  get canRedo(): boolean {
    return this.index >= 0 && this.index < this.states.length - 1;
  }

  /** Steps currently remembered, for tests and status lines. */
  get depth(): number {
    return this.states.length;
  }
}
