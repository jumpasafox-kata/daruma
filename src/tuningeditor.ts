// The tuning editor: author a scale or equal division, attach a Scala keyboard
// map, save it to the bank, and export the pair as .scl / .kbm. It edits a draft
// and only touches the song when Apply is pressed, so Cancel is always safe.

import {
  MAX_EDO,
  parseInterval,
  type Tuning,
} from './tuning';
import { resizeKbmMap, withKbm, type Kbm } from './kbm';

export interface TuningEditorHost {
  apply(tuning: Tuning): void;
  save(tuning: Tuning): boolean;
  exportScl(tuning: Tuning): Promise<void>;
  exportKbm(tuning: Tuning): Promise<void>;
  status(text: string): void;
}

function el<K extends keyof HTMLElementTagNameMap>(
  tag: K,
  cls = '',
): HTMLElementTagNameMap[K] {
  const node = document.createElement(tag);
  if (cls) node.className = cls;
  return node;
}

function cloneTuning(t: Tuning): Tuning {
  return {
    ...t,
    steps: t.steps ? [...t.steps] : null,
    intervals: t.intervals ? [...t.intervals] : null,
    kbm: t.kbm ? { ...t.kbm, map: [...t.kbm.map] } : null,
  };
}

/** A blank but playable equal division, used when a scale type is switched. */
function equalSteps(divisions: number, periodCents: number): number[] {
  return Array.from({ length: divisions }, (_, i) => (i * periodCents) / divisions);
}

function defaultKbm(size: number, name: string): Kbm {
  const n = Math.max(1, Math.min(128, Math.round(size) || 12));
  return {
    name: `${name || 'Daruma'} keyboard`,
    size: n,
    first: 0,
    last: 127,
    middle: 60,
    refNote: -1,
    refHz: 0,
    octave: n,
    map: Array.from({ length: n }, (_, i) => i),
  };
}

export class TuningEditor {
  private draft: Tuning = {
    name: 'Untitled tuning',
    type: 'edo',
    divisions: 12,
    periodCents: 1200,
    rootHz: 16.351597831287414,
    steps: null,
  };
  private mapText = '';
  private intervals: (string | null)[] = [];
  private error = '';

  constructor(private host: TuningEditorHost) {
    const bind = (id: string, fn: () => void): void => {
      const node = document.getElementById(id);
      if (node) node.onclick = fn;
    };
    bind('btn-te-close', () => this.close());
    bind('btn-te-close-top', () => this.close());
    bind('btn-te-apply', () => this.apply());
    bind('btn-te-save', () => this.save());
    bind('btn-te-scl', () => void this.exportScl());
    bind('btn-te-kbm', () => void this.exportKbm());
    const modal = document.getElementById('tuning-editor-modal');
    if (modal) {
      modal.addEventListener('mousedown', (event) => {
        if (event.target === modal) this.close();
      });
    }
  }

  open(current: Tuning): void {
    this.draft = cloneTuning(current);
    if (this.draft.type === 'scale') {
      const rows = (this.draft.steps ?? []).map((cents, i) => ({
        cents,
        interval: this.draft.intervals?.[i] ?? null,
      }));
      if (rows.length === 0) rows.push({ cents: 0, interval: null });
      if (!rows.some((row) => Math.abs(row.cents) < 1e-9)) {
        rows.push({ cents: 0, interval: null });
      }
      rows.sort((a, b) => a.cents - b.cents);
      this.intervals = rows.map((row) => row.interval);
      this.draft.steps = rows.map((row) => row.cents);
      this.draft.divisions = rows.length;
    } else {
      this.draft.steps = null;
      this.intervals = [];
    }
    if (this.draft.kbm) {
      // A short .kbm row is legal; the missing slots are unmapped. Pad it so
      // the text field and the exact-entry reader agree instead of dead-ending
      // an imported map in the editor.
      const kbm = this.draft.kbm;
      const size = this.draft.type === 'scale' ? this.draft.divisions : kbm.size;
      const map = Array.from({ length: size }, (_, i) => kbm.map[i] ?? -1);
      this.draft.kbm = { ...kbm, size, map };
    }
    this.mapText = this.draft.kbm
      ? this.draft.kbm.map.map((degree) => (degree < 0 ? 'x' : String(degree))).join(' ')
      : '';
    this.error = '';
    const modal = document.getElementById('tuning-editor-modal');
    if (modal) modal.classList.remove('hidden');
    const title = document.getElementById('tuning-editor-current');
    if (title) {
      title.dataset.noI18n = '';
      title.textContent = current.name;
    }
    this.render();
    document.getElementById('te-name')?.focus();
  }

  close(): void {
    document.getElementById('tuning-editor-modal')?.classList.add('hidden');
  }

  private render(): void {
    const body = document.getElementById('tuning-editor-body');
    if (!body) return;
    body.innerHTML = '';

    const identity = el('div', 'te-grid');
    identity.append(
      this.textField('Name', 'te-name', this.draft.name, (value) => {
        this.draft.name = value;
      }, 'Shown in the Tuning panel and written into the .scl description'),
    );

    const typeField = el('label', 'te-field');
    const typeLabel = el('span', 'te-label');
    typeLabel.textContent = 'Tuning type';
    const type = el('select');
    type.id = 'te-type';
    for (const [value, text] of [
      ['edo', 'Equal division'],
      ['scale', 'Scale steps'],
    ] as const) {
      const option = document.createElement('option');
      option.value = value;
      option.textContent = text;
      type.appendChild(option);
    }
    type.value = this.draft.type;
    type.onchange = () => {
      const next = type.value === 'scale' ? 'scale' : 'edo';
      if (next === this.draft.type) return;
      if (next === 'scale') {
        this.draft.steps = equalSteps(this.draft.divisions, this.draft.periodCents);
        this.draft.divisions = this.draft.steps.length;
        this.intervals = this.draft.steps.map(() => null);
      } else {
        this.draft.divisions = this.draft.steps?.length ?? this.draft.divisions;
        this.draft.steps = null;
        this.intervals = [];
      }
      this.draft.type = next;
      if (this.draft.kbm) this.syncKbmSize();
      this.render();
    };
    typeField.append(typeLabel, type);
    identity.appendChild(typeField);

    if (this.draft.type === 'edo') {
      identity.appendChild(
        this.numberField('Divisions', 'te-divisions', this.draft.divisions, 1, MAX_EDO, 1, (value) => {
          this.draft.divisions = Math.max(1, Math.min(MAX_EDO, Math.round(value)));
        }, `1–${MAX_EDO} equal parts per period`),
      );
    }

    identity.appendChild(
      this.numberField(
        'Period ratio',
        'te-period',
        Math.pow(2, this.draft.periodCents / 1200),
        1.000001,
        8,
        0.000001,
        (value) => {
          this.draft.periodCents = 1200 * Math.log2(Math.max(1.000001, value));
        },
        `2 is an octave, 3 is a tritave · period ${this.draft.periodCents.toFixed(1)}¢`,
      ),
    );

    identity.appendChild(
      this.numberField('Root Hz', 'te-root', this.draft.rootHz, 1, 20000, 0.001, (value) => {
        this.draft.rootHz = Math.max(1, value);
      }, 'Frequency of degree 0'),
    );

    body.appendChild(identity);

    if (this.draft.type === 'scale') {
      body.appendChild(this.renderSteps());
    }

    body.appendChild(this.renderKbm());

    const error = el('div', 'te-error');
    error.id = 'te-error';
    error.textContent = this.error;
    body.appendChild(error);

    const kbmButton = document.getElementById('btn-te-kbm') as HTMLButtonElement | null;
    if (kbmButton) {
      kbmButton.disabled = !this.draft.kbm;
      kbmButton.title = this.draft.kbm
        ? 'Write this keyboard map as a Scala .kbm file'
        : 'Enable a keyboard map before exporting .kbm';
    }
  }

  private textField(
    label: string,
    id: string,
    value: string,
    onChange: (value: string) => void,
    hint?: string,
  ): HTMLElement {
    const wrap = el('label', 'te-field');
    const text = el('span', 'te-label');
    text.textContent = label;
    const input = el('input');
    input.id = id;
    input.type = 'text';
    input.value = value;
    input.oninput = () => {
      onChange(input.value);
      this.clearError();
    };
    wrap.append(text, input);
    if (hint) {
      const dim = el('span', 'te-hint');
      dim.textContent = hint;
      wrap.appendChild(dim);
    }
    return wrap;
  }

  private numberField(
    label: string,
    id: string,
    value: number,
    min: number,
    max: number,
    step: number,
    onChange: (value: number) => void,
    hint?: string,
    disabled = false,
  ): HTMLElement {
    const wrap = el('label', 'te-field');
    const text = el('span', 'te-label');
    text.textContent = label;
    const input = el('input');
    input.id = id;
    input.type = 'number';
    input.min = String(min);
    input.max = String(max);
    // The musical values are often not aligned to a fixed step (16.352 Hz,
    // 1.000001 ratios); `any` keeps the browser from marking a valid tuning
    // invalid just because it is not a multiple of the spinner's increment.
    input.step = Number.isInteger(step) ? String(step) : 'any';
    input.value = String(Number(value.toFixed(6)));
    input.disabled = disabled;
    input.onchange = () => {
      const next = Number(input.value);
      if (!Number.isFinite(next)) {
        input.value = String(value);
        return;
      }
      const clamped = Math.max(min, Math.min(max, next));
      input.value = String(Number(clamped.toFixed(6)));
      onChange(clamped);
      this.clearError();
    };
    wrap.append(text, input);
    if (hint) {
      const dim = el('span', 'te-hint');
      dim.textContent = hint;
      wrap.appendChild(dim);
    }
    return wrap;
  }

  private renderSteps(): HTMLElement {
    const section = el('section', 'te-section');
    const head = el('div', 'te-section-head');
    const title = el('h3');
    title.textContent = 'Scale steps';
    const count = el('span', 'te-hint');
    count.textContent = `${this.draft.steps?.length ?? 0} notes / period · degree 0 is the root`;
    head.append(title, count);
    section.appendChild(head);

    const table = el('div', 'te-steps');
    const headRow = el('div', 'te-step-row te-step-head');
    for (const text of ['Degree', 'Cents', 'Ratio', '']) {
      const cell = el('span');
      cell.textContent = text;
      headRow.appendChild(cell);
    }
    table.appendChild(headRow);

    for (const [i, cents] of (this.draft.steps ?? []).entries()) {
      const row = el('div', 'te-step-row');
      const index = el('span', 'te-degree');
      index.textContent = String(i);
      const centsInput = el('input');
      centsInput.type = 'number';
      centsInput.step = '0.001';
      centsInput.value = Number(cents.toFixed(6)).toString();
      centsInput.disabled = i === 0;
      centsInput.title = i === 0 ? 'The root is fixed at 0 cents' : 'Cents above degree 0';
      centsInput.onchange = () => {
        const value = Number(centsInput.value);
        if (!Number.isFinite(value)) {
          centsInput.value = String(cents);
          return;
        }
        this.draft.steps![i] = value;
        this.intervals[i] = null;
        ratioInput.value = '';
        this.clearError();
      };
      const ratioInput = el('input');
      ratioInput.type = 'text';
      ratioInput.value = this.intervals[i] ?? '';
      ratioInput.placeholder = i === 0 ? '1/1' : 'e.g. 5/4';
      ratioInput.disabled = i === 0;
      ratioInput.title =
        i === 0
          ? 'The root is fixed at 0 cents'
          : 'A ratio uses a slash (5/4); cents need a decimal point (100.0)';
      ratioInput.onchange = () => {
        const text = ratioInput.value.trim();
        if (!text) return;
        try {
          const value = parseInterval(text);
          if (!Number.isFinite(value)) throw new Error('not a number');
          this.draft.steps![i] = value;
          centsInput.value = Number(value.toFixed(6)).toString();
          this.intervals[i] = text;
          this.clearError();
        } catch (err) {
          this.showError(`Degree ${i}: ${err instanceof Error ? err.message : String(err)}`);
        }
      };
      const remove = el('button', 'preset');
      remove.type = 'button';
      remove.textContent = '×';
      remove.title = 'Remove this step';
      remove.disabled = i === 0 || (this.draft.steps?.length ?? 0) <= 1;
      remove.onclick = () => {
        this.draft.steps!.splice(i, 1);
        this.intervals.splice(i, 1);
        this.draft.divisions = this.draft.steps!.length;
        this.syncKbmSize();
        this.render();
      };
      row.append(index, centsInput, ratioInput, remove);
      table.appendChild(row);
    }
    section.appendChild(table);
    const unitHint = el('p', 'te-hint');
    unitHint.textContent = 'Ratios use a slash (5/4). Cents need a decimal point (100.0).';
    section.appendChild(unitHint);

    const foot = el('div', 'te-step-foot');
    const add = el('button', 'preset');
    add.type = 'button';
    add.textContent = '+ Add step';
    add.onclick = () => {
      const steps = this.draft.steps ?? [0];
      const last = steps[steps.length - 1] ?? 0;
      const room = this.draft.periodCents - last;
      if (room <= 0.001) {
        this.showError('There is no room before the period for another step');
        return;
      }
      steps.push(last + Math.max(0.001, room / 2));
      this.draft.steps = steps;
      this.intervals.push(null);
      this.draft.divisions = steps.length;
      this.syncKbmSize();
      this.render();
    };
    foot.appendChild(add);
    section.appendChild(foot);
    return section;
  }

  private renderKbm(): HTMLElement {
    const section = el('section', 'te-section');
    const head = el('div', 'te-section-head');
    const title = el('h3');
    title.textContent = 'Keyboard map';
    const toggleLabel = el('label', 'te-check');
    const toggle = el('input');
    toggle.type = 'checkbox';
    toggle.checked = Boolean(this.draft.kbm);
    toggle.onchange = () => {
      if (toggle.checked) {
        this.draft.kbm = defaultKbm(this.draft.divisions, this.draft.name);
        this.mapText = this.draft.kbm.map.join(' ');
      } else {
        this.draft.kbm = null;
        this.mapText = '';
      }
      this.render();
    };
    toggleLabel.append(toggle, document.createTextNode('Use a .kbm map'));
    head.append(title, toggleLabel);
    section.appendChild(head);

    if (!this.draft.kbm) {
      const dim = el('p', 'te-hint');
      dim.textContent = 'Without a map, the scale repeats from its root on every keyboard period.';
      section.appendChild(dim);
      return section;
    }

    const map = this.draft.kbm;
    const grid = el('div', 'te-grid te-kbm-grid');
    const field = (
      label: string,
      key: 'size' | 'first' | 'last' | 'middle' | 'refNote' | 'refHz' | 'octave',
      min: number,
      max: number,
      step = 1,
      hint?: string,
      disabled = false,
    ): HTMLElement =>
      this.numberField(label, `te-kbm-${key}`, map[key], min, max, step, (value) => {
        if (key === 'size') {
          const next = Math.max(1, Math.min(128, Math.round(value)));
          const previous = this.draft.kbm!.size;
          this.draft.kbm!.size = next;
          this.syncKbmSize(previous);
        } else {
          this.draft.kbm![key] = value;
        }
      }, hint, disabled);
    grid.append(
      field(
        'Map size',
        'size',
        1,
        128,
        1,
        this.draft.type === 'scale' ? 'Follows the scale steps' : undefined,
        this.draft.type === 'scale',
      ),
      field('First key', 'first', 0, 127),
      field('Last key', 'last', 0, 127),
      field('Middle key', 'middle', 0, 127),
      field('Reference key', 'refNote', -1, 127),
      field('Reference Hz', 'refHz', 0, 20000, 0.001),
      field('Octave degree', 'octave', 1, 1024),
    );
    section.appendChild(grid);

    const mapWrap = el('label', 'te-field te-map-field');
    const mapLabel = el('span', 'te-label');
    mapLabel.textContent = 'Key → degree';
    const mapInput = el('input');
    mapInput.id = 'te-kbm-map';
    mapInput.type = 'text';
    mapInput.value = this.mapText;
    mapInput.placeholder = '0 1 2 … (blank = identity)';
    mapInput.oninput = () => {
      this.mapText = mapInput.value;
      this.clearError();
    };
    const mapHint = el('span', 'te-hint');
    mapHint.textContent =
      'One entry per map key, in key order. x leaves a key silent. The reference key and Hz retune the root, as a loaded .kbm does.';
    mapWrap.append(mapLabel, mapInput, mapHint);
    section.appendChild(mapWrap);
    return section;
  }

  /**
   * Read the map field leniently while resizing. A resize must use what the user
   * has typed, not the last committed array, or a custom map is silently lost
   * when a scale step is added or removed.
   */
  private mapForSize(size: number): number[] {
    return resizeKbmMap(this.mapText, size, this.draft.kbm?.map ?? []);
  }

  /** Keep the map's repeat size and octave in step with the scale when asked. */
  private syncKbmSize(previousSize?: number): void {
    const kbm = this.draft.kbm;
    if (!kbm) return;
    const oldSize = previousSize ?? kbm.size;
    const size = this.draft.type === 'scale' ? this.draft.divisions : kbm.size;
    kbm.size = Math.max(1, Math.min(128, size));
    kbm.map = this.mapForSize(kbm.size);
    // A map whose octave was the old size follows the new size; a deliberately
    // offset octave degree is left alone.
    if (kbm.octave === oldSize) kbm.octave = kbm.size;
    kbm.octave = Math.max(1, Math.min(1024, kbm.octave));
    this.mapText = kbm.map.join(' ');
    for (const [id, value] of [
      ['te-kbm-size', kbm.size],
      ['te-kbm-octave', kbm.octave],
    ] as const) {
      const input = document.getElementById(id) as HTMLInputElement | null;
      if (input) input.value = String(value);
    }
    const mapInput = document.getElementById('te-kbm-map') as HTMLInputElement | null;
    if (mapInput) mapInput.value = this.mapText;
  }

  private readKbm(): Kbm | null {
    const kbm = this.draft.kbm;
    if (!kbm) return null;
    const size = Math.max(1, Math.min(128, Math.round(kbm.size)));
    const entries = this.mapText.trim() ? this.mapText.trim().split(/[\s,]+/) : [];
    let map: number[];
    if (entries.length === 0) {
      map = Array.from({ length: size }, (_, i) => i);
    } else {
      if (entries.length !== size) {
        throw new Error(`The keyboard map needs ${size} entries, not ${entries.length}`);
      }
      map = entries.map((entry, i) => {
        if (/^x$/i.test(entry)) return -1;
        const value = Number(entry);
        if (!Number.isInteger(value) || value < -1) {
          throw new Error(`Keyboard entry ${i + 1} is not a degree or x`);
        }
        return value;
      });
    }
    return { ...kbm, size, map };
  }

  private read(): Tuning {
    const periodCents = this.draft.periodCents;
    if (!(periodCents > 0)) throw new Error('The period must be positive');
    const rootHz = this.draft.rootHz;
    if (!(rootHz > 0)) throw new Error('The root frequency must be positive');
    const name = this.draft.name.trim() || 'Untitled tuning';

    let tuning: Tuning;
    if (this.draft.type === 'edo') {
      const divisions = Math.max(1, Math.min(MAX_EDO, Math.round(this.draft.divisions)));
      tuning = { ...this.draft, name, type: 'edo', divisions, steps: null, intervals: null };
    } else {
      const rows = (this.draft.steps ?? []).map((cents, i) => ({
        cents,
        interval: this.intervals[i] ?? null,
      }));
      if (rows.length === 0) rows.push({ cents: 0, interval: null });
      rows.sort((a, b) => a.cents - b.cents);
      const steps = rows.map((row) => row.cents);
      if (Math.abs(steps[0] ?? 0) > 1e-9) throw new Error('Degree 0 is the root and must be 0 cents');
      for (let i = 0; i < steps.length; i++) {
        const step = steps[i]!;
        if (!Number.isFinite(step) || step < 0 || step >= periodCents) {
          throw new Error(`Degree ${i} is outside the period`);
        }
        if (i > 0 && step <= steps[i - 1]!) {
          throw new Error(`Degree ${i} repeats or runs before degree ${i - 1}`);
        }
      }
      tuning = {
        ...this.draft,
        name,
        type: 'scale',
        steps,
        divisions: steps.length,
        intervals: rows.map((row) => row.interval),
      };
    }

    const kbm = this.readKbm();
    if (kbm) {
      tuning = withKbm({ ...tuning, kbm }, kbm);
    } else {
      tuning.kbm = null;
    }
    return tuning;
  }

  private showError(message: string): void {
    this.error = message;
    this.host.status(message);
    const node = document.getElementById('te-error');
    if (node) node.textContent = message;
  }

  private clearError(): void {
    if (!this.error) return;
    this.error = '';
    const node = document.getElementById('te-error');
    if (node) node.textContent = '';
  }

  private apply(): void {
    try {
      const tuning = this.read();
      this.host.apply(tuning);
      this.close();
      this.host.status(`Tuning applied: ${tuning.name}`);
    } catch (err) {
      this.showError(err instanceof Error ? err.message : String(err));
    }
  }

  private save(): void {
    try {
      const tuning = this.read();
      if (!this.host.save(tuning)) {
        this.showError('The tuning could not be saved — browser storage is unavailable');
        return;
      }
      this.host.status(`Saved ${tuning.name} to My tunings`);
      this.close();
    } catch (err) {
      this.showError(err instanceof Error ? err.message : String(err));
    }
  }

  private async exportScl(): Promise<void> {
    try {
      const tuning = this.read();
      await this.host.exportScl(tuning);
    } catch (err) {
      this.showError(err instanceof Error ? err.message : String(err));
    }
  }

  private async exportKbm(): Promise<void> {
    try {
      const tuning = this.read();
      if (!tuning.kbm) throw new Error('This tuning has no keyboard map to export');
      await this.host.exportKbm(tuning);
    } catch (err) {
      this.showError(err instanceof Error ? err.message : String(err));
    }
  }
}
