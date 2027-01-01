// The in-app workflow and manual sheet.
//
// It is intentionally one surface with four readings: the seven-step path,
// the full manual, the searchable FX reference, and the keymap. Actions do not try to teach by themselves —
// they close the sheet and open the real chord wheel, spiral, arranger or
// automation canvas, so practice happens in the instrument rather than in a
// slideshow.

import {
  KEYMAP_GROUPS,
  MANUAL_REFERENCE,
  WORKFLOW_STEPS,
  type GuideActionId,
} from './workflow';
import { FxReferencePanel } from './fxreference';

export interface GuideHost {
  action(id: GuideActionId): void;
}

type GuideTab = 'workflow' | 'manual' | 'fx' | 'keymap';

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

export class WorkflowGuide {
  private root: HTMLElement | null = null;
  private body: HTMLElement | null = null;
  private tab: GuideTab = 'workflow';
  private step = 0;
  /** Which image map the Keymap tab shows; null means follow the platform. */
  private mapPlatform: 'mac' | 'pc' | null = null;
  /** The FX reference panel, while the FX tab is showing. */
  private fxPanel: FxReferencePanel | null = null;
  /** The command to show first when the FX tab opens from the picker or F1. */
  private fxCmd: number | null = null;

  constructor(private host: GuideHost) {}

  get open(): boolean {
    return this.root !== null;
  }

  show(tab?: GuideTab, fxCmd?: number | null): void {
    if (tab) this.tab = tab;
    if (fxCmd !== undefined) this.fxCmd = fxCmd;
    else if (tab && tab !== 'fx') this.fxCmd = null;
    if (this.root) {
      this.render();
      return;
    }
    const modal = el('div', 'modal workflow-modal');
    modal.setAttribute('role', 'dialog');
    modal.setAttribute('aria-modal', 'true');
    modal.setAttribute('aria-labelledby', 'workflow-title');
    const box = el('div', 'modal-box workflow-box');
    const head = el('div', 'workflow-head');
    const title = el('h2', '', 'Workflow');
    title.id = 'workflow-title';
    const subtitle = el('span', 'dim', 'make a song from tuning to export');
    const close = el('button', 'modal-close', '×');
    close.title = 'Close the workflow';
    close.onclick = () => this.close();
    head.append(title, subtitle, close);

    const tabs = el('div', 'workflow-tabs');
    for (const [id, label] of [
      ['workflow', 'Workflow'],
      ['manual', 'Manual'],
      ['fx', 'FX'],
      ['keymap', 'Keymap'],
    ] as const) {
      const b = el('button', 'workflow-tab', label);
      b.dataset.tab = id;
      b.onclick = () => {
        this.tab = id;
        this.render();
      };
      tabs.appendChild(b);
    }

    const body = el('div', 'workflow-body');
    box.append(head, tabs, body);
    modal.appendChild(box);
    modal.addEventListener('mousedown', (e) => {
      if (e.target === modal) this.close();
    });
    document.body.appendChild(modal);
    this.root = modal;
    this.body = body;
    document.addEventListener('keydown', this.onKey, true);
    this.render();
  }

  close(): void {
    if (!this.root) return;
    document.removeEventListener('keydown', this.onKey, true);
    this.fxPanel?.destroy();
    this.fxPanel = null;
    this.root.remove();
    this.root = null;
    this.body = null;
  }

  private onKey = (e: KeyboardEvent): void => {
    if (e.key !== 'Escape') return;
    this.close();
    e.preventDefault();
    e.stopPropagation();
  };

  private render(): void {
    const root = this.root;
    const body = this.body;
    if (!root || !body) return;
    root.querySelectorAll<HTMLButtonElement>('.workflow-tab').forEach((b) => {
      b.classList.toggle('active', b.dataset.tab === this.tab);
    });
    this.fxPanel?.destroy();
    this.fxPanel = null;
    body.replaceChildren();
    if (this.tab === 'manual') this.renderManual(body);
    else if (this.tab === 'fx') this.renderFx(body);
    else if (this.tab === 'keymap') this.renderKeymap(body);
    else this.renderWorkflow(body);
  }

  private renderFx(body: HTMLElement): void {
    const panel = new FxReferencePanel({ mode: 'reference', initialCmd: this.fxCmd });
    this.fxCmd = null;
    this.fxPanel = panel;
    body.appendChild(panel.el);
    panel.focusSearch();
    panel.revealSelected();
    if (typeof requestAnimationFrame === 'function') {
      requestAnimationFrame(() => {
        if (this.fxPanel === panel) panel.revealSelected();
      });
    }
  }

  private renderWorkflow(body: HTMLElement): void {
    const layout = el('div', 'workflow-layout');
    const nav = el('nav', 'workflow-nav');
    nav.setAttribute('aria-label', 'Workflow steps');
    WORKFLOW_STEPS.forEach((step, i) => {
      const b = el('button', 'workflow-step-link');
      b.classList.toggle('active', i === this.step);
      const number = el('span', 'workflow-number', String(i + 1).padStart(2, '0'));
      const name = el('span', '', step.title);
      b.append(number, name);
      b.onclick = () => {
        this.step = i;
        this.render();
      };
      nav.appendChild(b);
    });

    const step = WORKFLOW_STEPS[this.step]!;
    const main = el('article', 'workflow-main');
    const eyebrow = el('div', 'workflow-eyebrow', `Step ${this.step + 1} of ${WORKFLOW_STEPS.length}`);
    const title = el('h3', '', step.title);
    const lead = el('p', 'workflow-lead', step.lead);
    main.append(eyebrow, title, lead);
    for (const paragraph of step.body) main.appendChild(el('p', '', paragraph));

    if (step.keys.length > 0) {
      const keys = el('div', 'workflow-keys');
      for (const key of step.keys) keys.appendChild(el('kbd', '', key));
      main.appendChild(keys);
    }

    const actions = el('div', 'workflow-actions');
    for (const action of step.actions) {
      const b = el('button', 'preset', action.label);
      b.onclick = () => {
        this.close();
        this.host.action(action.id);
      };
      actions.appendChild(b);
    }
    const space = el('span', 'grow');
    actions.appendChild(space);
    const prev = el('button', 'preset', '← Previous');
    prev.disabled = this.step === 0;
    prev.onclick = () => {
      this.step = Math.max(0, this.step - 1);
      this.render();
    };
    const next = el('button', 'preset active', this.step === WORKFLOW_STEPS.length - 1 ? 'Start over' : 'Next →');
    next.onclick = () => {
      this.step = this.step === WORKFLOW_STEPS.length - 1 ? 0 : this.step + 1;
      this.render();
    };
    actions.append(prev, next);
    main.appendChild(actions);

    layout.append(nav, main);
    body.appendChild(layout);
  }

  private renderManual(body: HTMLElement): void {
    const main = el('article', 'workflow-manual');
    main.appendChild(el('p', 'workflow-lead', 'The manual is generated from these same steps and keymap records. The printable copy is written to docs/MANUAL.md by bun run manual.'));
    main.appendChild(el('h3', '', 'The seven-step path'));
    WORKFLOW_STEPS.forEach((step, i) => {
      const section = el('section', 'manual-step');
      section.appendChild(el('h4', '', `${i + 1}. ${step.title}`));
      section.appendChild(el('p', 'dim', step.lead));
      for (const paragraph of step.body) section.appendChild(el('p', '', paragraph));
      main.appendChild(section);
    });
    main.appendChild(el('h3', '', 'Reference'));
    for (const section of MANUAL_REFERENCE) {
      const box = el('section', 'manual-step');
      box.appendChild(el('h4', '', section.title));
      for (const paragraph of section.body) box.appendChild(el('p', '', paragraph));
      main.appendChild(box);
    }
    body.appendChild(main);
  }

  private renderKeymap(body: HTMLElement): void {
    const main = el('article', 'workflow-manual');
    main.appendChild(el('p', 'workflow-lead', 'The full keyboard map. The same table is generated into docs/KEYMAP.md.'));

    const probe = (navigator.platform || navigator.userAgent || '').toLowerCase();
    let platform: 'mac' | 'pc' = this.mapPlatform ?? (probe.includes('mac') || probe.includes('iphone') || probe.includes('ipad') ? 'mac' : 'pc');
    const maps = el('div', 'workflow-maps');
    const bar = el('div', 'workflow-map-bar');
    bar.append(el('span', 'workflow-map-label', 'Keyboard maps'));
    const macBtn = el('button', 'workflow-map-tab', 'Mac');
    const pcBtn = el('button', 'workflow-map-tab', 'PC');
    const open = el('a', 'workflow-map-open', 'Open full size');
    open.target = '_blank';
    open.rel = 'noopener';
    bar.append(macBtn, pcBtn, el('span', 'grow'), open);
    const img = el('img', 'workflow-map-img');
    const hint = el('p', 'workflow-map-hint', 'Every key and combination that edits the pattern. Modifier keys are colour-coded; the cards below list the exact actions.');
    hint.classList.add('dim');
    const paint = () => {
      const src = `/keyboard-map-${platform}.svg`;
      img.src = src;
      img.alt = platform === 'mac' ? 'Mac keyboard map' : 'PC keyboard map';
      open.href = src;
      macBtn.classList.toggle('active', platform === 'mac');
      pcBtn.classList.toggle('active', platform === 'pc');
    };
    macBtn.onclick = () => {
      platform = 'mac';
      this.mapPlatform = 'mac';
      paint();
    };
    pcBtn.onclick = () => {
      platform = 'pc';
      this.mapPlatform = 'pc';
      paint();
    };
    paint();
    maps.append(bar, img, hint);
    main.appendChild(maps);

    for (const group of KEYMAP_GROUPS) {
      const section = el('section', 'manual-step');
      section.appendChild(el('h4', '', group.title));
      const table = el('table', 'workflow-keymap');
      const head = el('thead');
      const hr = el('tr');
      hr.append(el('th', '', 'Keys'), el('th', '', 'Action'));
      head.appendChild(hr);
      const tbody = el('tbody');
      for (const row of group.rows) {
        const tr = el('tr');
        tr.append(el('td', '', row.keys), el('td', '', row.action));
        tbody.appendChild(tr);
      }
      table.append(head, tbody);
      section.appendChild(table);
      main.appendChild(section);
    }
    body.appendChild(main);
  }
}
