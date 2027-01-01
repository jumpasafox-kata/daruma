// The shared FX reference and picker.
//
// `FxReferencePanel` is the read-only reference mode used by the Guide's FX tab
// and the picker mode used by the FX… modal (and the pattern double-click/F1
// path). Both modes search the same records from `stepfx.ts`; only the picker
// has editable values, examples with Use example, Insert, and the reference link.

import {
  FX_REFERENCE_HEADING,
  FX_REFERENCE_INTRO,
  STEP_FX,
  formatFxByte,
  formatStepFx,
  fxCode,
  fxDetuneByte,
  fxExampleValue,
  fxPercentByte,
  fxSpeedTempoByte,
  fxVolumeByte,
  parseFxByteText,
  stepCutoff,
  stepCutoffByte,
  stepFxInfo,
  type FxCategory,
  type FxExample,
  type FxReadoutContext,
  type FxTiming,
  type StepFxInfo,
} from './stepfx';

export type FxCategoryFilter = FxCategory | 'all';

/** Category names in the reference filter bar. */
export const FX_CATEGORY_LABELS: Record<FxCategoryFilter, string> = {
  all: 'All',
  pitch: 'Pitch',
  level: 'Level & pan',
  filters: 'Filters & drive',
  sample: 'Sample',
  song: 'Song',
};

const CATEGORY_ORDER: readonly FxCategoryFilter[] = ['all', 'pitch', 'level', 'filters', 'sample', 'song'];

/** Timing labels shown as a badge in the detail pane. */
export const FX_TIMING_LABELS: Record<FxTiming, string> = {
  row: 'This row only',
  start: 'Note start',
  holds: 'Holds until next note',
  'holds-silent': 'Holds until silent',
  window: 'Changes sample window',
  end: 'At pattern end',
  read: 'When read',
};

interface FxSearchFields {
  codes: string[];
  text: string;
}

/** Lowercase and join words/hyphens so “low pass” finds “low-pass”. */
export function normalizeFxQuery(text: string): string {
  return text.toLowerCase().replace(/[\s-]+/g, '');
}

const SEARCH_FIELDS: ReadonlyMap<number, FxSearchFields> = new Map(
  STEP_FX.map((entry) => {
    const fields = [
      entry.name,
      entry.aliases.join(' '),
      FX_CATEGORY_LABELS[entry.category],
      entry.description,
      entry.range,
      entry.zeroMeaning,
      FX_TIMING_LABELS[entry.timing],
      ...entry.examples.map((example) => example.note),
    ].map(normalizeFxQuery);
    const codes = [
      entry.code,
      ...entry.examples.map((example) => example.code),
      fxCode(entry.cmd),
    ].map((code) => code.toLowerCase());
    return [entry.cmd, { codes, text: fields.join(' ') }] as const;
  }),
);

/**
 * Search the supported commands. Case, spaces and hyphens do not matter.
 * Exact code matches come first, then command-code prefixes, then name, alias,
 * description, range and example text. Single-character queries match only the
 * command code, so reserved letters such as K never pull in an unrelated word.
 */
export function searchStepFx(query: string, category: FxCategoryFilter = 'all'): StepFxInfo[] {
  const q = normalizeFxQuery(query);
  const source = category === 'all' ? STEP_FX : STEP_FX.filter((entry) => entry.category === category);
  if (!q) return source.slice();
  const ranked: Array<{ entry: StepFxInfo; rank: number; index: number }> = [];
  source.forEach((entry, index) => {
    const fields = SEARCH_FIELDS.get(entry.cmd);
    if (!fields) return;
    let rank = -1;
    if (fields.codes.some((code) => code === q)) rank = 0;
    else if (fields.codes.some((code) => code.startsWith(q))) rank = 1;
    else if (q.length > 1 && fields.text.includes(q)) rank = 2;
    if (rank >= 0) ranked.push({ entry, rank, index });
  });
  ranked.sort((a, b) => a.rank - b.rank || a.index - b.index);
  return ranked.map((item) => item.entry);
}

export interface FxOrderSlot {
  slot: number;
  patternName: string;
}

export interface FxPickerTarget {
  patternIndex: number;
  patternName: string;
  row: number;
  track: number;
  trackName: string;
  patternLength: number;
  nextPatternLength: number;
  orderSlots: FxOrderSlot[];
  fx: { cmd: number; val: number } | null;
}

export interface FxReferencePanelOptions {
  mode: 'picker' | 'reference';
  target?: FxPickerTarget | null;
  initialCmd?: number | null;
  initialVal?: number | null;
  readoutContext?: FxReadoutContext;
  onApply?: (fx: { cmd: number; val: number }) => void;
  onOpenReference?: (cmd: number) => void;
}

export type FxPickerCloseReason = 'apply' | 'cancel' | 'reference';

export interface FxPickerOptions {
  target: FxPickerTarget;
  readoutContext?: FxReadoutContext;
  onApply: (fx: { cmd: number; val: number }) => void;
  onOpenReference?: (cmd: number) => void;
  onClose?: (reason: FxPickerCloseReason) => void;
}

function el<K extends keyof HTMLElementTagNameMap>(
  tag: K,
  className = '',
  text = '',
): HTMLElementTagNameMap[K] {
  const node = document.createElement(tag);
  if (className) node.className = className;
  if (text) node.textContent = text;
  return node;
}

function byteOf(val: number): number {
  return Math.max(0, Math.min(0xff, Math.round(val)));
}

let panelSeq = 0;

export class FxReferencePanel {
  readonly el: HTMLElement;
  private readonly options: FxReferencePanelOptions;
  private readonly mode: 'picker' | 'reference';
  private readonly target: FxPickerTarget | null;
  private readonly readoutContext: FxReadoutContext;
  private searchInput!: HTMLInputElement;
  private countEl!: HTMLElement;
  private resultsEl!: HTMLElement;
  private detailEl!: HTMLElement;
  private categoryButtons = new Map<FxCategoryFilter, HTMLButtonElement>();
  private query = '';
  private category: FxCategoryFilter = 'all';
  private results: StepFxInfo[] = [];
  private selectedCmd: number | null = null;
  private value = 0;
  private codeBadge: HTMLElement | null = null;
  private rawCodeEl: HTMLElement | null = null;
  private readoutEl: HTMLElement | null = null;
  private hexInput: HTMLInputElement | null = null;
  private syncers: Array<{ name: string; sync: () => void }> = [];

  constructor(options: FxReferencePanelOptions) {
    this.options = options;
    this.mode = options.mode;
    this.target = options.target ?? null;
    this.readoutContext = options.readoutContext ?? {};
    this.el = el('div', 'fx-reference');
    this.el.classList.add(this.mode === 'picker' ? 'fx-picker' : 'fx-reference-mode');
    if (this.mode === 'reference') this.renderIntro();
    this.el.append(this.buildToolbar());

    this.resultsEl = el('div', 'fx-results');
    this.resultsEl.setAttribute('role', 'listbox');
    this.resultsEl.setAttribute('aria-label', 'Effect commands');
    this.detailEl = el('section', 'fx-detail');
    this.detailEl.setAttribute('aria-label', 'Effect details');
    const main = el('div', 'fx-main');
    main.append(this.resultsEl, this.detailEl);
    this.el.append(main);

    const current = this.target?.fx ?? null;
    const initial =
      options.initialCmd !== undefined && options.initialCmd !== null
        ? options.initialCmd
        : current && stepFxInfo(current.cmd)
          ? current.cmd
          : null;
    if (initial !== null && stepFxInfo(initial)) {
      this.selectedCmd = initial;
      if (current && current.cmd === initial) this.value = byteOf(current.val);
      else if (options.initialVal !== undefined && options.initialVal !== null) this.value = byteOf(options.initialVal);
      else this.value = 0;
    } else {
      this.selectedCmd = STEP_FX[0]?.cmd ?? 0;
      this.value = 0;
    }
    this.results = searchStepFx(this.query, this.category);
    this.renderResults();
    this.renderDetail();
  }

  get searchElement(): HTMLInputElement {
    return this.searchInput;
  }

  destroy(): void {
    this.el.remove();
  }

  focusSearch(): void {
    this.searchInput.focus();
    this.searchInput.select();
  }

  /** Scroll the results list so the selected command is visible. */
  revealSelected(): void {
    const active = this.resultsEl.querySelector<HTMLButtonElement>('.fx-result.active');
    if (active && typeof active.scrollIntoView === 'function') active.scrollIntoView({ block: 'nearest' });
  }

  /** Choose a result and reset the byte unless an explicit value is given. */
  selectCmd(cmd: number, value?: number): void {
    if (!stepFxInfo(cmd)) return;
    const changed = this.selectedCmd !== cmd;
    if (!changed && value === undefined) return;
    this.selectedCmd = cmd;
    if (value !== undefined) this.value = byteOf(value);
    else if (changed) this.value = 0;
    this.renderResults();
    this.renderDetail();
  }

  moveSelection(delta: number, focusResult: boolean): void {
    if (this.results.length === 0) return;
    let index = this.results.findIndex((entry) => entry.cmd === this.selectedCmd);
    if (index < 0) index = delta >= 0 ? -1 : 0;
    let next = (index + delta) % this.results.length;
    if (next < 0) next += this.results.length;
    const entry = this.results[next]!;
    this.selectCmd(entry.cmd);
    if (focusResult) {
      this.resultsEl.querySelector<HTMLButtonElement>(`.fx-result[data-cmd="${entry.cmd}"]`)?.focus();
    }
  }

  applySelected(): void {
    if (this.mode !== 'picker' || this.selectedCmd === null) return;
    if (!stepFxInfo(this.selectedCmd)) return;
    this.options.onApply?.({ cmd: this.selectedCmd, val: byteOf(this.value) });
  }

  openReference(): void {
    if (this.selectedCmd === null) return;
    this.options.onOpenReference?.(this.selectedCmd);
  }

  private renderIntro(): void {
    const section = el('section', 'fx-intro');
    section.setAttribute('data-no-i18n', '');
    section.append(el('h3', '', FX_REFERENCE_HEADING));
    const list = el('ul', '');
    for (const line of FX_REFERENCE_INTRO) list.append(el('li', '', line));
    section.append(list);
    this.el.append(section);
  }

  private buildToolbar(): HTMLElement {
    const toolbar = el('div', 'fx-toolbar');
    const row = el('div', 'fx-search-row');
    const search = el('input', 'fx-search');
    search.type = 'search';
    search.placeholder = 'Search code, name or alias…';
    search.setAttribute('aria-label', 'Search effect commands');
    search.autocomplete = 'off';
    search.spellcheck = false;
    search.value = '';
    this.searchInput = search;
    this.countEl = el('span', 'fx-count');
    this.countEl.title = 'Matching commands';
    this.countEl.setAttribute('role', 'status');
    this.countEl.setAttribute('aria-live', 'polite');
    row.append(search, this.countEl);

    search.addEventListener('input', () => {
      this.query = search.value;
      const previous = this.selectedCmd;
      this.results = searchStepFx(this.query, this.category);
      if (this.selectedCmd === null || !this.results.some((entry) => entry.cmd === this.selectedCmd)) {
        this.selectedCmd = this.results[0]?.cmd ?? null;
        this.value = 0;
      }
      this.renderResults();
      if (this.selectedCmd !== previous || this.selectedCmd === null) this.renderDetail();
    });
    search.addEventListener('keydown', (e) => {
      if (e.key === 'ArrowDown') {
        e.preventDefault();
        this.moveSelection(1, false);
      } else if (e.key === 'ArrowUp') {
        e.preventDefault();
        this.moveSelection(-1, false);
      }
    });

    const cats = el('div', 'fx-cats');
    cats.setAttribute('role', 'tablist');
    cats.setAttribute('aria-label', 'Effect categories');
    for (const category of CATEGORY_ORDER) {
      const button = el('button', 'fx-cat', FX_CATEGORY_LABELS[category]);
      button.type = 'button';
      button.dataset.cat = category;
      button.setAttribute('role', 'tab');
      button.setAttribute('aria-selected', category === this.category ? 'true' : 'false');
      if (category === this.category) button.classList.add('active');
      button.addEventListener('click', () => {
        this.category = category;
        this.categoryButtons.forEach((b, key) => {
          const active = key === category;
          b.classList.toggle('active', active);
          b.setAttribute('aria-selected', active ? 'true' : 'false');
        });
        const previous = this.selectedCmd;
        this.results = searchStepFx(this.query, this.category);
        if (this.selectedCmd === null || !this.results.some((entry) => entry.cmd === this.selectedCmd)) {
          this.selectedCmd = this.results[0]?.cmd ?? null;
          this.value = 0;
        }
        this.renderResults();
        if (this.selectedCmd !== previous || this.selectedCmd === null) this.renderDetail();
      });
      this.categoryButtons.set(category, button);
      cats.append(button);
    }
    toolbar.append(row, cats);
    return toolbar;
  }

  private renderResults(): void {
    this.resultsEl.replaceChildren();
    this.countEl.textContent = String(this.results.length);
    if (this.results.length === 0) {
      const empty = el('p', 'fx-empty', 'No matching command. Try “filter” or “G80”.');
      empty.setAttribute('role', 'status');
      this.resultsEl.append(empty);
      return;
    }
    for (const entry of this.results) {
      const selected = entry.cmd === this.selectedCmd;
      const button = el('button', 'fx-result');
      button.type = 'button';
      button.dataset.cmd = String(entry.cmd);
      button.dataset.fxResult = '';
      button.setAttribute('role', 'option');
      button.setAttribute('aria-selected', selected ? 'true' : 'false');
      button.classList.toggle('active', selected);
      button.append(
        el('span', 'fx-result-code', entry.code),
        el('span', 'fx-result-name', entry.name),
        el('span', 'fx-result-range', entry.range),
      );
      button.addEventListener('click', () => {
        if (this.selectedCmd === entry.cmd) return;
        this.selectCmd(entry.cmd);
      });
      button.addEventListener('keydown', (e) => {
        if (e.key === 'ArrowDown') {
          e.preventDefault();
          e.stopPropagation();
          this.moveSelection(1, true);
        } else if (e.key === 'ArrowUp') {
          e.preventDefault();
          e.stopPropagation();
          this.moveSelection(-1, true);
        } else if (e.key === 'Home') {
          e.preventDefault();
          e.stopPropagation();
          const first = this.results[0];
          if (first) {
            this.selectCmd(first.cmd);
            this.resultsEl.querySelector<HTMLButtonElement>(`.fx-result[data-cmd="${first.cmd}"]`)?.focus();
          }
        } else if (e.key === 'End') {
          e.preventDefault();
          e.stopPropagation();
          const last = this.results[this.results.length - 1];
          if (last) {
            this.selectCmd(last.cmd);
            this.resultsEl.querySelector<HTMLButtonElement>(`.fx-result[data-cmd="${last.cmd}"]`)?.focus();
          }
        }
      });
      this.resultsEl.append(button);
    }
    this.revealSelected();
  }

  private renderDetail(): void {
    this.detailEl.replaceChildren();
    this.syncers = [];
    this.codeBadge = null;
    this.rawCodeEl = null;
    this.readoutEl = null;
    this.hexInput = null;
    const entry = this.selectedCmd === null ? undefined : stepFxInfo(this.selectedCmd);
    if (!entry) {
      this.detailEl.append(el('p', 'fx-empty', 'Choose a command to see its values and examples.'));
      return;
    }

    const head = el('div', 'fx-detail-head');
    this.codeBadge = el(
      'span',
      'fx-code-badge',
      this.mode === 'picker' ? formatStepFx(entry.cmd, this.value) : entry.code,
    );
    const titles = el('div', 'fx-detail-titles');
    titles.append(el('h3', '', entry.name), el('p', 'fx-desc', entry.description));
    head.append(this.codeBadge, titles);

    const meta = el('div', 'fx-meta');
    meta.append(
      el('span', 'fx-timing-badge', FX_TIMING_LABELS[entry.timing]),
      el('span', 'fx-range', entry.range),
    );
    const zero = el('p', 'fx-zero');
    zero.append(el('span', 'fx-meta-label', 'Zero'), document.createTextNode(` ${entry.zeroMeaning}`));
    this.detailEl.append(head, meta, zero);

    if (this.mode === 'picker') {
      const readoutRow = el('div', 'fx-readout-row');
      const readoutLabel = el('span', 'fx-meta-label', 'Result');
      this.readoutEl = el('strong', 'fx-readout-value', entry.readout(this.value, this.readoutContext));
      readoutRow.append(readoutLabel, this.readoutEl);

      const raw = el('div', 'fx-raw');
      const codeLine = el('span', 'fx-raw-code');
      this.rawCodeEl = el('code', 'fx-code-value', formatStepFx(entry.cmd, this.value));
      codeLine.append(el('span', 'fx-field-label', 'Code'), this.rawCodeEl);
      const hexLabel = el('label', 'fx-field');
      hexLabel.classList.add('fx-hex-field');
      hexLabel.append(el('span', 'fx-field-label', 'Byte (hex)'));
      const hex = el('input', 'fx-hex-input');
      hex.type = 'text';
      hex.inputMode = 'text';
      hex.maxLength = 2;
      hex.autocomplete = 'off';
      hex.spellcheck = false;
      hex.value = formatFxByte(this.value);
      hex.setAttribute('aria-label', 'Raw byte in hex');
      this.hexInput = hex;
      hex.addEventListener('input', () => {
        const clean = hex.value.toUpperCase().replace(/[^0-9A-F]/g, '').slice(0, 2);
        if (hex.value !== clean) hex.value = clean;
        const parsed = parseFxByteText(clean);
        if (parsed !== null) this.setValue(parsed, 'hex');
      });
      hex.addEventListener('blur', () => {
        const parsed = parseFxByteText(hex.value);
        if (parsed !== null) this.value = parsed;
        hex.value = formatFxByte(this.value);
        this.syncDetail();
      });
      this.syncers.push({
        name: 'hex',
        sync: () => {
          if (this.hexInput) this.hexInput.value = formatFxByte(this.value);
        },
      });
      hexLabel.append(hex);
      raw.append(codeLine, hexLabel);
      this.detailEl.append(readoutRow, raw);

      const controls = this.buildControls(entry);
      if (controls) {
        this.detailEl.append(el('h4', 'fx-section-title', 'Value'), controls);
      }
    }

    this.detailEl.append(el('h4', 'fx-section-title', 'Examples'));
    const examples = el('div', 'fx-examples');
    for (const example of entry.examples) {
      examples.append(this.renderExample(entry, example));
    }
    this.detailEl.append(examples);

    if (this.mode === 'picker') {
      const actions = el('div', 'fx-actions');
      const insert = el('button', 'fx-insert', 'Insert');
      insert.type = 'button';
      insert.addEventListener('click', () => this.applySelected());
      const openRef = el('button', 'fx-open-ref', 'Open FX reference');
      openRef.type = 'button';
      openRef.addEventListener('click', () => this.openReference());
      actions.append(insert, openRef);
      this.detailEl.append(actions);
    }
  }

  private renderExample(entry: StepFxInfo, example: FxExample): HTMLElement {
    const row = el('div', 'fx-example-row');
    const code = el('code', 'fx-example-code', example.code);
    const note = el('span', 'fx-example-note', example.note);
    row.append(code, note);
    if (this.mode === 'picker') {
      const use = el('button', 'fx-use-example', 'Use example');
      use.type = 'button';
      use.setAttribute('aria-label', `Use example ${example.code}`);
      use.addEventListener('click', () => {
        const value = fxExampleValue(example);
        this.value = value;
        this.syncDetail();
        this.options.onApply?.({ cmd: entry.cmd, val: value });
      });
      row.append(use);
    }
    return row;
  }

  private makeField(labelText: string, input: HTMLElement, suffixText?: string): HTMLLabelElement {
    const label = el('label', 'fx-field');
    label.append(el('span', 'fx-field-label', labelText), input);
    if (suffixText !== undefined) label.append(el('span', 'fx-field-suffix', suffixText));
    return label;
  }

  private textInput(value: string, className: string, maxLength: number): HTMLInputElement {
    const input = el('input', className);
    input.type = 'text';
    input.inputMode = 'text';
    input.maxLength = maxLength;
    input.autocomplete = 'off';
    input.spellcheck = false;
    input.value = value;
    return input;
  }

  private numberInput(min: number, max: number, step: number, value: number): HTMLInputElement {
    const input = el('input', 'fx-input');
    input.type = 'number';
    input.min = String(min);
    input.max = String(max);
    input.step = String(step);
    input.value = String(value);
    return input;
  }

  private rangeInput(min: number, max: number, step: number, value: number): HTMLInputElement {
    const input = el('input', 'fx-range-input');
    input.type = 'range';
    input.min = String(min);
    input.max = String(max);
    input.step = String(step);
    input.value = String(value);
    return input;
  }

  private addMapped(
    parent: HTMLElement,
    name: string,
    labelText: string,
    input: HTMLInputElement,
    read: () => number,
    write: (n: number) => number,
    suffixText?: string,
  ): void {
    input.value = String(read());
    input.addEventListener('input', () => {
      const raw = input.value.trim();
      if (raw === '' || raw === '-') return;
      const n = Number(raw);
      if (!Number.isFinite(n)) return;
      this.setValue(write(n), name);
    });
    input.addEventListener('blur', () => {
      input.value = String(read());
      this.syncDetail();
    });
    this.syncers.push({
      name,
      sync: () => {
        input.value = String(read());
      },
    });
    parent.append(this.makeField(labelText, input, suffixText));
  }

  private buildControls(entry: StepFxInfo): HTMLElement | null {
    const kind = entry.valueKind;
    if (kind === 'byte') return null;
    const wrap = el('div', 'fx-controls');

    const addNibble = (name: 'x' | 'y', labelText: string, shift: number): void => {
      const input = this.textInput(((this.value >> shift) & 0xf).toString(16).toUpperCase(), 'fx-input', 1);
      input.classList.add('fx-nibble');
      input.addEventListener('input', () => {
        const clean = input.value.toUpperCase().replace(/[^0-9A-F]/g, '').slice(0, 1);
        if (input.value !== clean) input.value = clean;
        const nibble = clean ? Number.parseInt(clean, 16) : 0;
        const next = shift === 4 ? (nibble << 4) | (this.value & 0xf) : (this.value & 0xf0) | nibble;
        this.setValue(next, name);
      });
      input.addEventListener('blur', () => {
        input.value = ((this.value >> shift) & 0xf).toString(16).toUpperCase();
        this.syncDetail();
      });
      this.syncers.push({
        name,
        sync: () => {
          input.value = ((this.value >> shift) & 0xf).toString(16).toUpperCase();
        },
      });
      wrap.append(this.makeField(labelText, input));
    };

    switch (kind) {
      case 'xy':
        addNibble('x', 'x (high nibble)', 4);
        addNibble('y', 'y (low nibble)', 0);
        break;
      case 'volume':
        this.addMapped(
          wrap,
          'volume',
          'Level',
          this.rangeInput(0, 200, 1, 0),
          () => Math.round(Math.min(2, this.value / 0x40) * 100),
          (n) => fxVolumeByte(n),
          '%',
        );
        break;
      case 'pan':
        this.addMapped(wrap, 'pan', 'Pan (0 left – 255 right)', this.rangeInput(0, 255, 1, 0), () => this.value, (n) => byteOf(n));
        break;
      case 'cutoff':
        this.addMapped(
          wrap,
          'cutoff',
          'Cutoff',
          this.numberInput(20, 20000, 1, 0),
          () => Math.round(stepCutoff(this.value)),
          (n) => stepCutoffByte(n),
          'Hz',
        );
        break;
      case 'detune':
        this.addMapped(
          wrap,
          'detune',
          'Detune',
          this.numberInput(-128, 127, 1, 0),
          () => this.value - 0x80,
          (n) => fxDetuneByte(n),
          'cents',
        );
        break;
      case 'drive':
        this.addMapped(
          wrap,
          'drive',
          'Drive',
          this.rangeInput(0, 100, 1, 0),
          () => Math.round((this.value / 255) * 100),
          (n) => fxPercentByte(n),
          '%',
        );
        break;
      case 'window':
        this.addMapped(
          wrap,
          'window',
          'Position',
          this.rangeInput(0, 100, 1, 0),
          () => Math.round((this.value / 255) * 100),
          (n) => fxPercentByte(n),
          '%',
        );
        break;
      case 'fade':
        this.addMapped(
          wrap,
          'fade',
          'Fade length',
          this.numberInput(0, 255, 1, 0),
          () => this.value,
          (n) => byteOf(n),
          'ticks (0 = one row)',
        );
        break;
      case 'order': {
        const select = el('select', 'fx-select');
        const fill = () => {
          select.replaceChildren();
          const slots = this.target?.orderSlots ?? [];
          const seen = new Set<number>();
          for (const slot of slots) {
            const option = el('option', '', `${slot.slot}: ${slot.patternName}`);
            option.value = String(slot.slot);
            select.append(option);
            seen.add(slot.slot);
          }
          if (!seen.has(this.value)) {
            const option = el('option', '', `${this.value}: outside order`);
            option.value = String(this.value);
            select.append(option);
          }
          select.value = String(this.value);
        };
        fill();
        select.addEventListener('change', () => this.setValue(Number(select.value), 'order'));
        this.syncers.push({ name: 'order', sync: fill });
        wrap.append(this.makeField('Order slot', select));
        break;
      }
      case 'break': {
        const maxRow = Math.max(
          0,
          Math.max(this.target?.patternLength ?? 1, this.target?.nextPatternLength ?? 1) - 1,
        );
        const input = this.numberInput(0, maxRow, 1, Math.min(this.value, maxRow));
        input.addEventListener('input', () => {
          const raw = input.value.trim();
          if (raw === '') return;
          const n = Number(raw);
          if (!Number.isFinite(n)) return;
          this.setValue(Math.min(maxRow, byteOf(n)), 'break');
        });
        input.addEventListener('blur', () => {
          input.value = String(Math.min(this.value, maxRow));
          this.syncDetail();
        });
        this.syncers.push({
          name: 'break',
          sync: () => {
            input.value = String(Math.min(this.value, maxRow));
          },
        });
        wrap.append(this.makeField('Row', input, `0–${maxRow}`));
        break;
      }
      case 'speedTempo': {
        const modeLabel = el('label', 'fx-field');
        modeLabel.append(el('span', 'fx-field-label', 'Mode'));
        const mode = el('select', 'fx-select');
        for (const [value, text] of [
          ['speed', 'Speed (ticks per row)'],
          ['tempo', 'Tempo (BPM)'],
        ] as const) {
          const option = el('option', '', text);
          option.value = value;
          mode.append(option);
        }
        modeLabel.append(mode);

        const amountLabel = el('label', 'fx-field');
        amountLabel.append(el('span', 'fx-field-label', 'Amount'));
        const amount = this.numberInput(1, 31, 1, 6);
        amountLabel.append(amount);

        const currentMode = (): 'speed' | 'tempo' => (mode.value === 'tempo' ? 'tempo' : 'speed');
        const syncMode = () => {
          mode.value = this.value >= 0x20 ? 'tempo' : 'speed';
        };
        const syncAmount = () => {
          const current = currentMode();
          amount.min = current === 'speed' ? '1' : '32';
          amount.max = current === 'speed' ? '31' : '255';
          const fallback = current === 'speed' ? 6 : 120;
          amount.value = String(this.value === 0 ? fallback : this.value);
        };
        mode.value = this.value >= 0x20 ? 'tempo' : 'speed';
        syncAmount();
        mode.addEventListener('change', () => {
          const current = currentMode();
          const fallback = current === 'speed' ? 6 : 120;
          let base: number;
          if (current === 'speed') base = this.value === 0 ? fallback : this.value < 0x20 ? this.value : fallback;
          else base = this.value === 0 ? fallback : this.value >= 0x20 ? this.value : fallback;
          this.setValue(fxSpeedTempoByte(current, base), 'mode');
        });
        amount.addEventListener('input', () => {
          const raw = amount.value.trim();
          if (raw === '' || raw === '-') return;
          const n = Number(raw);
          if (!Number.isFinite(n)) return;
          this.setValue(fxSpeedTempoByte(currentMode(), n), 'amount');
        });
        amount.addEventListener('blur', () => {
          syncAmount();
          this.syncDetail();
        });
        this.syncers.push({ name: 'mode', sync: syncMode });
        this.syncers.push({ name: 'amount', sync: syncAmount });
        wrap.append(modeLabel, amountLabel);
        break;
      }
      default:
        break;
    }
    return wrap.childElementCount > 0 ? wrap : null;
  }

  private setValue(val: number, source: string): void {
    this.value = byteOf(val);
    this.syncDetail(source);
  }

  private syncDetail(source = ''): void {
    const entry = this.selectedCmd === null ? undefined : stepFxInfo(this.selectedCmd);
    if (!entry) return;
    if (this.codeBadge) this.codeBadge.textContent = formatStepFx(entry.cmd, this.value);
    if (this.rawCodeEl) this.rawCodeEl.textContent = formatStepFx(entry.cmd, this.value);
    if (this.readoutEl) this.readoutEl.textContent = entry.readout(this.value, this.readoutContext);
    for (const syncer of this.syncers) {
      if (syncer.name !== source) syncer.sync();
    }
  }
}

function targetLine(target: FxPickerTarget): string {
  const track = target.trackName
    ? `track ${target.track + 1} (${target.trackName})`
    : `track ${target.track + 1}`;
  let line = `Pattern ${target.patternIndex + 1}: ${target.patternName} · row ${target.row + 1} · ${track}`;
  if (target.fx) {
    const entry = stepFxInfo(target.fx.cmd);
    line += ` · Current FX ${formatStepFx(target.fx.cmd, target.fx.val)}`;
    if (entry) line += ` ${entry.name}`;
  }
  return line;
}

export class FxPicker {
  private root: HTMLElement | null = null;
  private readonly panel: FxReferencePanel;
  private readonly options: FxPickerOptions;
  private readonly keyHandler: (e: KeyboardEvent) => void;

  constructor(options: FxPickerOptions) {
    this.options = options;
    const modal = el('div', 'modal');
    modal.classList.add('fx-picker-modal');
    modal.setAttribute('role', 'dialog');
    modal.setAttribute('aria-modal', 'true');
    const titleId = `fx-picker-title-${++panelSeq}`;
    modal.setAttribute('aria-labelledby', titleId);
    const box = el('div', 'modal-box');
    box.classList.add('fx-picker-box');
    const head = el('div', 'fx-picker-head');
    const titles = el('div', 'fx-picker-titles');
    const title = el('h2', '', 'FX picker');
    title.id = titleId;
    const targetEl = el('span', 'dim', targetLine(options.target));
    targetEl.classList.add('fx-target');
    titles.append(title, targetEl);
    const close = el('button', 'modal-close', '×');
    close.type = 'button';
    close.title = 'Close FX picker';
    close.setAttribute('aria-label', 'Close FX picker');
    close.addEventListener('click', () => this.close('cancel'));
    head.append(titles, close);

    const body = el('div', 'fx-picker-body');
    this.panel = new FxReferencePanel({
      mode: 'picker',
      target: options.target,
      readoutContext: options.readoutContext,
      onApply: (fx) => {
        options.onApply(fx);
        this.close('apply');
      },
      onOpenReference: (cmd) => {
        this.close('reference');
        options.onOpenReference?.(cmd);
      },
    });
    body.append(this.panel.el);
    box.append(head, body);
    modal.append(box);
    modal.addEventListener('mousedown', (e) => {
      if (e.target === modal) this.close('cancel');
    });
    this.keyHandler = (e) => this.onKeyDown(e);
    document.body.append(modal);
    this.root = modal;
    document.addEventListener('keydown', this.keyHandler, true);
    this.panel.focusSearch();
    this.panel.revealSelected();
    // Window decorations settle after insertion; keep the selected row visible.
    if (typeof requestAnimationFrame === 'function') {
      requestAnimationFrame(() => {
        if (this.root) this.panel.revealSelected();
      });
    }
  }

  get open(): boolean {
    return this.root !== null;
  }

  close(reason: FxPickerCloseReason): void {
    if (!this.root) return;
    const root = this.root;
    this.root = null;
    document.removeEventListener('keydown', this.keyHandler, true);
    root.remove();
    this.panel.destroy();
    this.options.onClose?.(reason);
  }

  private onKeyDown(e: KeyboardEvent): void {
    if (!this.root) return;
    if (e.key === 'Escape') {
      e.preventDefault();
      e.stopPropagation();
      this.close('cancel');
      return;
    }
    if (e.key === 'Tab') {
      const items = Array.from(
        this.root.querySelectorAll<HTMLElement>(
          'button, input, select, textarea, a[href], [tabindex]:not([tabindex="-1"])',
        ),
      ).filter((item) => !item.hasAttribute('disabled') && !item.hasAttribute('hidden') && item.tabIndex >= 0);
      if (items.length === 0) return;
      const active = document.activeElement as HTMLElement | null;
      const index = active ? items.indexOf(active) : -1;
      const next = e.shiftKey
        ? index <= 0
          ? items.length - 1
          : index - 1
        : index < 0 || index === items.length - 1
          ? 0
          : index + 1;
      e.preventDefault();
      items[next]?.focus();
      return;
    }
    const active = document.activeElement as HTMLElement | null;
    const tag = active?.tagName ?? '';
    const inControl = tag === 'INPUT' || tag === 'TEXTAREA' || tag === 'SELECT';
    if (e.key === '/' && active !== this.panel.searchElement) {
      e.preventDefault();
      this.panel.focusSearch();
      return;
    }
    if ((e.key === 'ArrowDown' || e.key === 'ArrowUp') && !inControl && !active?.closest('.fx-results')) {
      e.preventDefault();
      this.panel.moveSelection(e.key === 'ArrowDown' ? 1 : -1, false);
      return;
    }
    if (e.key === 'Insert') {
      e.preventDefault();
      this.panel.applySelected();
      return;
    }
    if (e.key === 'Enter') {
      if (active?.classList.contains('fx-result')) {
        e.preventDefault();
        this.panel.applySelected();
        return;
      }
      if (tag === 'BUTTON' || tag === 'A' || tag === 'SELECT') return;
      e.preventDefault();
      this.panel.applySelected();
    }
  }
}
