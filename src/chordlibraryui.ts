// The chord library panel: save the wheel's current voicing, sequence voicings
// into a progression, and let a small compatibility aid suggest the next move.
// Saved progressions are shown again beside the Order list, where they can be
// dragged in; this sheet is where they are authored.

import {
  CUSTOM_CHORD_ID,
  MOTION_CHOICES,
  chordDescription,
  chordFromShape,
  deleteChord,
  deleteMotion,
  deleteProgression,
  inversionLabel,
  loadChordLibrary,
  motionChoices,
  motionLabel,
  progressionRoots,
  resolveSavedChord,
  saveChord,
  saveMotion,
  saveProgression,
  shapeLabel,
  suggestNext,
  type ChordLibrary,
  type ProgressionStep,
  type SavedChord,
  type SavedProgression,
  type SuggestionStyle,
} from './chordlibrary';
import type { ChordShape, ChordSpread, ChordWrite } from './chords';
import type { Tuning } from './tuning';

export interface ChordLibraryHost {
  tuning(): Tuning;
  /** The root the wheel would build on at the cursor. */
  root(): number;
  current(): { shape: ChordShape | null; write: ChordWrite };
  /** Load a saved voicing into the wheel and writer. */
  useChord(chord: SavedChord): boolean;
  /** Append a saved progression to the song order. */
  addProgression(progression: SavedProgression): boolean;
  /** Refresh the progression chips beside the order. */
  refreshOrder(): void;
  status(text: string): void;
}

function el<K extends keyof HTMLElementTagNameMap>(tag: K, cls = ''): HTMLElementTagNameMap[K] {
  const node = document.createElement(tag);
  if (cls) node.className = cls;
  return node;
}

function button(text: string, cls = 'preset'): HTMLButtonElement {
  const node = el('button', cls);
  node.type = 'button';
  node.textContent = text;
  return node;
}

export class ChordLibraryUI {
  private modal: HTMLDivElement;
  private body: HTMLDivElement;
  private library: ChordLibrary = { chords: [], progressions: [], motions: [] };
  private draft: ProgressionStep[] = [];
  private voicingName = '';
  private customName = '';
  private customIntervals = '0, 386.314, 701.955';
  private customInversion = 0;
  private customSpread: ChordSpread = 'close';
  private motionName = '';
  private progressionName = '';
  private suggestionStyle: SuggestionStyle = 'balanced';
  private note = '';

  constructor(private host: ChordLibraryHost) {
    this.modal = el('div', 'chord-library hidden');
    this.modal.id = 'chord-library-modal';
    const card = el('div', 'cl-card');
    const head = el('div', 'cl-head');
    const kicker = el('span', 'cl-kicker');
    kicker.textContent = 'CHORD LIBRARY';
    const title = el('span', 'cl-title');
    title.textContent = 'Voicings and progressions';
    const close = button('×', 'cl-close');
    close.title = 'Close the chord library';
    close.onclick = () => this.close();
    head.append(kicker, title, close);
    this.body = el('div', 'cl-body');
    card.append(head, this.body);
    this.modal.appendChild(card);
    document.body.appendChild(this.modal);
    this.modal.addEventListener('mousedown', (event) => {
      if (event.target === this.modal) this.close();
    });
  }

  open(): void {
    this.library = loadChordLibrary();
    this.note = '';
    this.render();
    this.modal.classList.remove('hidden');
  }

  close(): void {
    this.modal.classList.add('hidden');
  }

  private render(): void {
    this.body.innerHTML = '';
    const { shape, write } = this.host.current();
    this.body.appendChild(this.renderCurrent(shape, write));
    this.body.appendChild(this.renderVoicings(shape, write));
    this.body.appendChild(this.renderBuilder());
    this.body.appendChild(this.renderProgressions());
    const note = el('p', 'cl-note');
    note.textContent = this.note;
    this.body.appendChild(note);
  }

  /** The current wheel shape, with its own save form. */
  private renderCurrent(shape: ChordShape | null, write: ChordWrite): HTMLElement {
    const section = el('section', 'cl-section cl-current');
    const head = el('div', 'cl-section-head');
    const title = el('h3');
    title.textContent = 'Current voicing';
    const state = el('span', 'cl-hint');
    state.textContent = shape
      ? `${shape.name} · ${inversionLabel(write.inversion)} · ${write.spread}`
      : 'no chord chosen';
    head.append(title, state);
    section.appendChild(head);

    if (!shape) {
      const hint = el('p', 'cl-hint');
      hint.textContent = 'Hover a shape on the wheel and click it first, or save your own intervals below.';
      section.appendChild(hint);
    } else {
      const row = el('div', 'cl-row cl-save-row');
      const name = el('input');
      name.type = 'text';
      name.placeholder = 'Voicing name';
      name.value = this.voicingName || shape.name;
      name.oninput = () => {
        this.voicingName = name.value;
      };
      const save = button('Save voicing');
      save.title = 'Save the current shape, inversion and spread in My voicings';
      save.onclick = () => {
        const saved = chordFromShape(shape, write, this.voicingName || name.value || shape.name);
        const next = saveChord(this.library, saved);
        if (!next) {
          this.note = 'The voicing could not be saved — browser storage is unavailable';
          this.render();
          return;
        }
        this.library = next;
        this.voicingName = '';
        this.host.status(`Saved voicing ${saved.name}`);
        this.note = `${saved.name} is in My voicings`;
        this.render();
      };
      row.append(name, save);
      section.appendChild(row);
    }

    // A custom shape is not limited to the wheel's list: the field takes any
    // ascending set of cents above the root, and the library resolves it at
    // every root and tuning like a built-in shape.
    const custom = el('div', 'cl-custom');
    const customHead = el('div', 'cl-section-head');
    const customTitle = el('h3');
    customTitle.textContent = 'Custom voicing';
    const customHint = el('span', 'cl-hint');
    customHint.textContent = 'cents above the root, lowest first';
    customHead.append(customTitle, customHint);
    custom.appendChild(customHead);
    const customRow = el('div', 'cl-row cl-save-row');
    const customName = el('input');
    customName.type = 'text';
    customName.placeholder = 'Custom name';
    customName.value = this.customName;
    customName.oninput = () => {
      this.customName = customName.value;
    };
    const customIntervals = el('input');
    customIntervals.type = 'text';
    customIntervals.title = 'Comma-separated cents, for example 0, 386.314, 701.955';
    customIntervals.value = this.customIntervals;
    customIntervals.oninput = () => {
      this.customIntervals = customIntervals.value;
    };
    const customInversion = document.createElement('select');
    customInversion.title = 'Which voice sits lowest';
    for (let i = 0; i < 4; i++) {
      const option = document.createElement('option');
      option.value = String(i);
      option.textContent = inversionLabel(i);
      customInversion.add(option);
    }
    customInversion.value = String(this.customInversion);
    customInversion.onchange = () => {
      this.customInversion = Number(customInversion.value);
    };
    const customSpread = document.createElement('select');
    customSpread.title = 'Close stacks voices on neighbouring tracks; open leaves a track between';
    for (const value of ['close', 'open'] as const) {
      const option = document.createElement('option');
      option.value = value;
      option.textContent = value;
      customSpread.add(option);
    }
    customSpread.value = this.customSpread;
    customSpread.onchange = () => {
      this.customSpread = customSpread.value === 'open' ? 'open' : 'close';
    };
    const customSave = button('Save custom');
    customSave.title = 'Save these intervals as a voicing; the first value is the root';
    customSave.onclick = () => {
      const values = this.customIntervals
        .split(/[\s,]+/)
        .map((part) => Number(part))
        .filter((value) => Number.isFinite(value));
      if (values.length < 2) {
        this.note = 'A custom voicing needs at least two intervals';
        this.render();
        return;
      }
      const saved: SavedChord = {
        id: '',
        name: this.customName.trim() || 'Custom voicing',
        shapeId: CUSTOM_CHORD_ID,
        customCents: values,
        inversion: this.customInversion,
        spread: this.customSpread,
        start: null,
        step: 1,
      };
      const next = saveChord(this.library, saved);
      if (!next) {
        this.note = 'The custom voicing could not be saved — browser storage is unavailable';
        this.render();
        return;
      }
      this.library = next;
      this.customName = '';
      this.host.status(`Saved custom voicing ${saved.name}`);
      this.note = `${saved.name} is in My voicings`;
      this.render();
    };
    customRow.append(customName, customIntervals, customInversion, customSpread, customSave);
    custom.appendChild(customRow);
    section.appendChild(custom);
    return section;
  }

  private renderVoicings(shape: ChordShape | null, write: ChordWrite): HTMLElement {
    const section = el('section', 'cl-section');
    const head = el('div', 'cl-section-head');
    const title = el('h3');
    title.textContent = `My voicings · ${this.library.chords.length}`;
    head.appendChild(title);
    section.appendChild(head);
    if (this.library.chords.length === 0) {
      const hint = el('p', 'cl-hint');
      hint.textContent = 'Save the current wheel shape here to give it a name and reuse it in progressions.';
      section.appendChild(hint);
      return section;
    }
    for (const chord of this.library.chords) {
      const row = el('div', 'cl-row cl-saved-row');
      const copy = el('div', 'cl-row-copy');
      const name = el('strong');
      name.dataset.noI18n = '';
      name.textContent = chord.name;
      const sub = el('span', 'cl-hint');
      sub.textContent = chordDescription(chord);
      copy.append(name, sub);
      const use = button('Use');
      use.title = `Load ${chord.name} into the wheel and chord writer`;
      use.onclick = () => {
        if (!this.host.useChord(chord)) {
          this.note = `${shapeLabel(chord)} does not fit the current tuning at this root`;
          this.render();
          return;
        }
        this.host.status(`Voicing ${chord.name} loaded`);
        this.note = `${chord.name} is now the wheel's chord`;
        this.render();
      };
      const add = button('+ Step');
      add.title = `Add ${chord.name} to the progression below`;
      add.onclick = () => {
        this.addStep(chord, 0);
        this.note = `${chord.name} added to the progression`;
        this.render();
      };
      const remove = button('×');
      remove.title = `Remove ${chord.name} from My voicings`;
      remove.onclick = () => {
        this.library = deleteChord(this.library, chord.id);
        this.note = `${chord.name} removed`;
        this.host.refreshOrder();
        this.render();
      };
      row.append(copy, use, add, remove);
      section.appendChild(row);
    }
    // The current shape can be added even before it has been saved.
    if (shape) {
      const add = button('+ Add current voicing', 'cl-wide');
      add.onclick = () => {
        const saved = chordFromShape(shape, write, shape.name);
        this.addStep(saved, 0);
        this.note = `${saved.name} added to the progression`;
        this.render();
      };
      section.appendChild(add);
    }
    return section;
  }

  private addStep(chord: SavedChord, motion: number): void {
    this.draft.push({ chord, motion });
  }

  /** Named root moves are part of the shelf, not just a step's private field. */
  private renderMotions(): HTMLElement {
    const section = el('div', 'cl-motions');
    const head = el('div', 'cl-section-head');
    const title = el('h3');
    title.textContent = `My root motions · ${this.library.motions.length}`;
    head.appendChild(title);
    section.appendChild(head);
    for (const motion of this.library.motions) {
      const row = el('div', 'cl-row cl-saved-row');
      const copy = el('div', 'cl-row-copy');
      const name = el('strong');
      name.dataset.noI18n = '';
      name.textContent = motion.name;
      const sub = el('span', 'cl-hint');
      sub.textContent = motionLabel(motion.motion);
      copy.append(name, sub);
      const use = button('Use on last');
      use.disabled = this.draft.length === 0;
      use.title = 'Set the last progression step to this root motion';
      use.onclick = () => {
        const last = this.draft[this.draft.length - 1];
        if (!last) return;
        last.motion = motion.motion;
        this.note = `${motion.name} set on the last step`;
        this.render();
      };
      const remove = button('×', 'cl-mini');
      remove.title = `Remove ${motion.name} from My root motions`;
      remove.onclick = () => {
        this.library = deleteMotion(this.library, motion.id);
        this.note = `${motion.name} removed`;
        this.render();
      };
      row.append(copy, use, remove);
      section.appendChild(row);
    }
    const saveRow = el('div', 'cl-row cl-save-row');
    const name = el('input');
    name.type = 'text';
    name.placeholder = 'Motion name';
    name.value = this.motionName;
    name.oninput = () => {
      this.motionName = name.value;
    };
    const save = button('Save last motion');
    save.disabled = this.draft.length === 0;
    save.title = 'Save the last step’s root motion by name for another progression';
    save.onclick = () => {
      const last = this.draft[this.draft.length - 1];
      if (!last) return;
      const label = this.motionName.trim() || motionLabel(last.motion);
      const next = saveMotion(this.library, { id: '', name: label, motion: last.motion, savedAt: 0 });
      if (!next) {
        this.note = 'The root motion could not be saved — browser storage is unavailable';
        this.render();
        return;
      }
      this.library = next;
      this.motionName = '';
      this.note = `${label} is in My root motions`;
      this.render();
    };
    saveRow.append(name, save);
    section.appendChild(saveRow);
    return section;
  }

  private renderBuilder(): HTMLElement {
    const section = el('section', 'cl-section');
    const head = el('div', 'cl-section-head');
    const title = el('h3');
    title.textContent = `Build a progression · ${this.draft.length} step${this.draft.length === 1 ? '' : 's'}`;
    const clear = button('Clear', 'cl-mini');
    clear.disabled = this.draft.length === 0;
    clear.title = 'Clear the progression draft';
    clear.onclick = () => {
      this.draft = [];
      this.note = '';
      this.render();
    };
    head.append(title, clear);
    section.appendChild(head);

    if (this.draft.length === 0) {
      const hint = el('p', 'cl-hint');
      hint.textContent = 'Add a voicing from above, or let the suggestion row below choose the next move. A step keeps its own inversion, spread and root motion.';
      section.appendChild(hint);
    } else {
      this.draft.forEach((step, i) => {
        const row = el('div', 'cl-row cl-step-row');
        const order = el('span', 'cl-step-index');
        order.textContent = String(i + 1);
        const copy = el('div', 'cl-row-copy');
        const name = el('strong');
        name.dataset.noI18n = '';
        name.textContent = step.chord.name;
        const sub = el('span', 'cl-hint');
        sub.textContent = `${shapeLabel(step.chord)} · ${inversionLabel(step.chord.inversion)} · ${step.chord.spread}`;
        copy.append(name, sub);
        const motion = el('select', 'cl-motion');
        motion.title = 'Root motion from the previous step, in periods';
        const choices = motionChoices(step.motion);
        for (const saved of this.library.motions) {
          if (!choices.some((choice) => Math.abs(choice.value - saved.motion) < 1e-6)) {
            choices.push({ value: saved.motion, label: `${saved.name} · ${motionLabel(saved.motion)}` });
          }
        }
        for (const choice of choices) {
          const option = document.createElement('option');
          option.value = String(choice.value);
          option.textContent = choice.label;
          motion.add(option);
        }
        motion.value = String(step.motion);
        motion.onchange = () => {
          const value = Number(motion.value);
          if (Number.isFinite(value)) step.motion = Math.max(-4, Math.min(4, value));
          this.render();
        };
        const up = button('↑', 'cl-mini');
        up.disabled = i === 0;
        up.title = 'Move this step earlier';
        up.onclick = () => {
          [this.draft[i - 1], this.draft[i]] = [this.draft[i]!, this.draft[i - 1]!];
          this.render();
        };
        const down = button('↓', 'cl-mini');
        down.disabled = i === this.draft.length - 1;
        down.title = 'Move this step later';
        down.onclick = () => {
          [this.draft[i], this.draft[i + 1]] = [this.draft[i + 1]!, this.draft[i]!];
          this.render();
        };
        const remove = button('×', 'cl-mini');
        remove.title = 'Remove this step';
        remove.onclick = () => {
          this.draft.splice(i, 1);
          this.render();
        };
        row.append(order, copy, motion, up, down, remove);
        section.appendChild(row);
      });
    }

    section.appendChild(this.renderMotions());
    section.appendChild(this.renderSuggestions());

    const saveRow = el('div', 'cl-row cl-save-row');
    const name = el('input');
    name.type = 'text';
    name.placeholder = `Progression ${this.library.progressions.length + 1}`;
    name.value = this.progressionName;
    name.oninput = () => {
      this.progressionName = name.value;
    };
    const save = button('Save progression');
    save.disabled = this.draft.length === 0;
    save.onclick = () => {
      const title = this.progressionName.trim() || `Progression ${this.library.progressions.length + 1}`;
      const progression: SavedProgression = {
        id: '',
        name: title,
        steps: this.draft.map((step) => ({
          chord: { ...step.chord },
          motion: step.motion,
        })),
        savedAt: Date.now(),
      };
      const next = saveProgression(this.library, progression);
      if (!next) {
        this.note = 'The progression could not be saved — browser storage is unavailable';
        this.render();
        return;
      }
      this.library = next;
      this.draft = [];
      this.progressionName = '';
      this.host.refreshOrder();
      this.host.status(`Saved progression ${title} — close the library and drag it from Order`);
      this.note = `${title} is in My progressions`;
      this.render();
    };
    saveRow.append(name, save);
    section.appendChild(saveRow);
    return section;
  }

  /**
   * Three or four gentle next moves. The suggestions follow the last step (or
   * the wheel's current chord when the draft is empty), and clicking one adds it
   * with exactly the suggested root motion.
   */
  private renderSuggestions(): HTMLElement {
    const wrap = el('div', 'cl-suggestions');
    const head = el('div', 'cl-section-head');
    const title = el('h3');
    title.textContent = 'Try next';
    const hint = el('span', 'cl-hint');
    hint.textContent = 'common tones, a friendly root move, spellable in this tuning';
    const style = document.createElement('select');
    style.className = 'cl-style';
    for (const [value, label] of [
      ['balanced', 'Balanced'],
      ['common', 'Lean on common tones'],
      ['stepwise', 'Prefer stepwise motion'],
    ] as const) {
      const option = document.createElement('option');
      option.value = value;
      option.textContent = label;
      style.add(option);
    }
    style.value = this.suggestionStyle;
    style.onchange = () => {
      this.suggestionStyle = style.value === 'common' || style.value === 'stepwise' ? style.value : 'balanced';
      this.render();
    };
    head.append(title, hint, style);
    wrap.appendChild(head);

    const t = this.host.tuning();
    const base = this.host.root();
    const current = this.host.current();
    let shape = current.shape;
    let root = base;
    if (this.draft.length > 0) {
      const last = this.draft[this.draft.length - 1]!;
      const roots = progressionRoots(t, base, this.draft);
      root = roots[roots.length - 1] ?? base;
      shape = resolveSavedChord(t, root, last.chord);
    }
    if (!shape) {
      const hint = el('p', 'cl-hint');
      hint.textContent = 'Pick a chord on the wheel or add a step, then the suggestions can follow it.';
      wrap.appendChild(hint);
      return wrap;
    }
    const suggestions = suggestNext(t, shape, root, 4, this.suggestionStyle);
    if (suggestions.length === 0) {
      const hint = el('p', 'cl-hint');
      hint.textContent = `No compatible shapes in ${t.name} at this root.`;
      wrap.appendChild(hint);
      return wrap;
    }
    const row = el('div', 'cl-suggest-row');
    for (const suggestion of suggestions) {
      const pick = button('', 'cl-suggest');
      const name = el('strong');
      name.textContent = `${suggestion.shape.name} · ${motionLabel(suggestion.motion)}`;
      const why = el('span');
      why.textContent = suggestion.reason;
      pick.append(name, why);
      pick.title = `Add ${suggestion.shape.name} ${motionLabel(suggestion.motion)} to the progression`;
      pick.onclick = () => {
        const saved = chordFromShape(suggestion.shape, this.host.current().write, suggestion.shape.name);
        this.addStep(saved, suggestion.motion);
        this.note = `${suggestion.shape.name} added — ${suggestion.reason}`;
        this.render();
      };
      row.appendChild(pick);
    }
    wrap.appendChild(row);
    return wrap;
  }

  private renderProgressions(): HTMLElement {
    const section = el('section', 'cl-section');
    const head = el('div', 'cl-section-head');
    const title = el('h3');
    title.textContent = `My progressions · ${this.library.progressions.length}`;
    head.appendChild(title);
    section.appendChild(head);
    if (this.library.progressions.length === 0) {
      const hint = el('p', 'cl-hint');
      hint.textContent = 'Save a progression above. It appears beside Order as a chip you can drag into the song.';
      section.appendChild(hint);
      return section;
    }
    for (const progression of this.library.progressions) {
      const row = el('div', 'cl-row cl-saved-row');
      const copy = el('div', 'cl-row-copy');
      const name = el('strong');
      name.dataset.noI18n = '';
      name.textContent = progression.name;
      const sub = el('span', 'cl-hint');
      const roots = progression.steps.map((step) => motionLabel(step.motion)).join(' · ');
      sub.textContent = `${progression.steps.length} step${progression.steps.length === 1 ? '' : 's'} · ${roots}`;
      copy.append(name, sub);
      const add = button('Add to order');
      add.title = 'Append this progression to the order';
      add.onclick = () => {
        if (this.host.addProgression(progression)) {
          this.host.status(`${progression.name} added to the order`);
          this.close();
        }
      };
      const remove = button('×');
      remove.title = `Remove ${progression.name} from My progressions`;
      remove.onclick = () => {
        this.library = deleteProgression(this.library, progression.id);
        this.host.refreshOrder();
        this.note = `${progression.name} removed`;
        this.render();
      };
      row.append(copy, add, remove);
      section.appendChild(row);
    }
    const hint = el('p', 'cl-hint');
    hint.textContent = `Close this panel, then drag a progression chip from the Order panel into the order list. ${MOTION_CHOICES.length} root motions are offered per step.`;
    section.appendChild(hint);
    return section;
  }
}
