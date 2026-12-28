// The Studio: the parts of a song that are not a tracker row. It is one modal
// with small, direct panels rather than seven separate sheets, because these
// controls are read together — a gate, the take it belongs to, the patch it
// feeds, the controller that moves it.
import { MAX_RETURN, clipVoice, type AudioClip, type Cell, type Song } from './song';
import {
  SHORTCUT_ACTIONS,
  applyMidiCC,
  comboOf,
  learnBinding,
  loadKeymap,
  saveKeymap,
  type Keymap,
  type LearnedControl,
} from './learn';
import { patchFromMixer, applyPatchToMixer, patchMatchesMixer, isAudioEdge } from './routing';
import { frozenTrackForClip } from './freeze';
import { samplePeak } from './samples';
import { defaultPaulStretch, normalisePaulStretch, type PaulStretch } from './paulstretch';
import { renderPaulStretchControls } from './psui';

export interface StudioHost {
  song(): Song;
  /** The Base BPM field changed: one host update, separate from row edits. */
  baseTempoChanged(): void;
  commit(label: string, structural?: boolean): void;
  status(msg: string): void;
  controls(): LearnedControl[];
  currentCell(): { row: number; track: number; cell: Cell } | null;
  /** The cursor as an absolute song row, for timeline objects like tempo and clips. */
  cursorSongRow(): number;
  setCellTiming(row: number, track: number, at: number, len: number | null): boolean;
  applyDup(count: number, time: number, chance: number, vel: number, pitch: number): boolean;
  recordAudio(track: number): Promise<boolean>;
  importAudio(track: number): void;
  audioLaneChanged(track: number): void;
  mixerChanged(): void;
  addClip(track: number): void;
  removeClip(index: number): void;
  /** A clip's PaulStretch settings changed: update its sounding voice now. */
  paulStretchChanged(inst: number, key: string, ps: PaulStretch | null): void;
  exportScore(): void;
}

type Tab = 'timing' | 'clips' | 'load' | 'routing' | 'control' | 'tempo' | 'dup' | 'score';

const TABS: { id: Tab; label: string }[] = [
  { id: 'timing', label: 'Timing' },
  { id: 'clips', label: 'Audio' },
  { id: 'load', label: 'Load' },
  { id: 'routing', label: 'Routing' },
  { id: 'control', label: 'Control' },
  { id: 'tempo', label: 'Tempo & groove' },
  { id: 'dup', label: 'Duplicator' },
  { id: 'score', label: 'Score' },
];

function h<K extends keyof HTMLElementTagNameMap>(
  tag: K,
  cls?: string,
  text?: string,
): HTMLElementTagNameMap[K] {
  const el = document.createElement(tag);
  if (cls) el.className = cls;
  if (text !== undefined) el.textContent = text;
  return el;
}

function svg(tag: string, attrs: Record<string, string | number>): SVGElement {
  const el = document.createElementNS('http://www.w3.org/2000/svg', tag);
  for (const [k, v] of Object.entries(attrs)) el.setAttribute(k, String(v));
  return el;
}

function field(label: string, node: HTMLElement, hint?: string): HTMLElement {
  const wrap = h('label', 'studio-field');
  wrap.append(h('span', 'studio-label', label), node);
  if (hint) wrap.append(h('span', 'studio-hint', hint));
  return wrap;
}

function numberInput(value: number, min: number, max: number, step = 1): HTMLInputElement {
  const input = h('input', 'studio-num');
  input.type = 'number';
  input.min = String(min);
  input.max = String(max);
  input.step = String(step);
  input.value = String(value);
  return input;
}

export class Studio {
  private host: StudioHost;
  private modal: HTMLElement;
  private tabs: HTMLElement;
  private body: HTMLElement;
  private tab: Tab = 'timing';
  private keymap: Keymap;
  private recording: string | null = null;
  private armed: string | null = null;

  constructor(host: StudioHost) {
    this.host = host;
    const modal = document.getElementById('studio-modal');
    const tabs = document.getElementById('studio-tabs');
    const body = document.getElementById('studio-body');
    if (!modal || !tabs || !body) throw new Error('Studio markup is missing');
    this.modal = modal;
    this.tabs = tabs;
    this.body = body;
    this.keymap = loadKeymap();
    document.getElementById('btn-studio-close')?.addEventListener('click', () => this.hide());
    document.getElementById('btn-studio')?.addEventListener('click', () => this.show());
    document.addEventListener(
      'keydown',
      (e) => {
        if (this.modal.classList.contains('hidden') && !this.recording) return;
        if (e.key === 'Escape' && !this.recording) {
          e.preventDefault();
          e.stopImmediatePropagation();
          this.hide();
          return;
        }
        if (!this.recording) return;
        if (e.key === 'Escape') {
          this.recording = null;
          this.render();
          return;
        }
        e.preventDefault();
        e.stopImmediatePropagation();
        const action = this.recording;
        this.recording = null;
        this.keymap[action] = comboOf(e);
        saveKeymap(this.keymap);
        this.host.status(`Shortcut ${comboOf(e)} → ${SHORTCUT_ACTIONS.find((a) => a.id === action)?.label ?? action}`);
        this.render();
      },
      true,
    );
    modal.addEventListener('click', (e) => {
      if (e.target === modal) this.hide();
    });
  }

  show(tab?: Tab): void {
    if (tab) this.tab = tab;
    this.modal.classList.remove('hidden');
    this.render();
  }

  hide(): void {
    this.modal.classList.add('hidden');
    this.recording = null;
    this.armed = null;
  }

  /** A CC from Web MIDI or the native host. While a Learn button is armed the
   *  next CC is the assignment; otherwise the song's map is applied. */
  handleCC(cc: number, value: number, channel: number): boolean {
    if (this.armed) {
      const control = this.host.controls().find((c) => c.id === this.armed);
      if (control) {
        learnBinding(this.host.song(), control.id, control.label, cc, channel);
        this.host.commit('MIDI learn');
        this.host.status(`CC ${cc} → ${control.label}`);
        this.armed = null;
        this.render();
        return true;
      }
    }
    const hits = applyMidiCC(this.host.song(), cc, value, channel, this.host.controls());
    if (hits.length) this.host.status(`CC ${cc} → ${hits.join(', ')}`);
    return hits.length > 0;
  }


  private render(): void {
    this.tabs.replaceChildren();
    for (const t of TABS) {
      const b = h('button', `studio-tab${t.id === this.tab ? ' active' : ''}`, t.label);
      b.type = 'button';
      b.setAttribute('role', 'tab');
      b.setAttribute('aria-selected', String(t.id === this.tab));
      b.onclick = () => {
        this.tab = t.id;
        this.render();
      };
      this.tabs.append(b);
    }
    // The Load panel (CPU estimate, headroom, freeze) is persistent DOM built
    // by CpuPanel, so it lives beside the body and is shown on its own tab.
    const loadPanel = document.getElementById('studio-load-panel');
    const onLoad = this.tab === 'load';
    loadPanel?.classList.toggle('hidden', !onLoad);
    this.body.classList.toggle('hidden', onLoad);
    this.body.replaceChildren();
    switch (this.tab) {
      case 'timing':
        this.renderTiming();
        break;
      case 'clips':
        this.renderClips();
        break;
      case 'load':
        break;
      case 'routing':
        this.renderRouting();
        break;
      case 'control':
        this.renderControl();
        break;
      case 'tempo':
        this.renderTempo();
        break;
      case 'dup':
        this.renderDup();
        break;
      case 'score':
        this.renderScore();
        break;
    }
  }

  private changed(label: string, structural = false): void {
    this.host.commit(label, structural);
    this.render();
  }

  /** Send a clip's PaulStretch settings to the voice that clip already owns. */
  private pushClipPs(clip: AudioClip, index: number, song: Song): void {
    const voice = clipVoice(song, clip);
    if (!voice) return;
    let ps: PaulStretch | null = null;
    if (clip.mode === 'paulstretch') {
      const zone = song.instruments[voice.inst]?.zones?.find(
        (z) => z.sampleId === clip.sampleId && !z.mute,
      );
      ps = normalisePaulStretch(clip.ps ?? zone?.ps ?? defaultPaulStretch());
    }
    this.host.paulStretchChanged(voice.inst, `clip:${index}`, ps);
  }

  private renderTiming(): void {
    const song = this.host.song();
    const speed = Math.max(1, song.speed);
    const rowMs = (2.5 / Math.max(20, song.bpm)) * speed * 1000;
    const tickMs = rowMs / speed;
    const at = Math.round(tickMs * 10) / 10;
    this.body.append(
      h('h3', undefined, 'Micro-timed gates'),
      h(
        'p',
        'studio-copy',
        `A row is still a row, but a note can start anywhere inside it and end on its own gate. ` +
          `One tick is ${at} ms (one row is ${Math.round(rowMs)} ms) at ${song.bpm} BPM and speed ${speed}. Drag either time edge of a bar in the piano scroll (the top moves the start, crossing rows when there is room, and the bottom sets the gate), ` +
          `or type exact ticks here.`,
      ),
    );
    const current = this.host.currentCell();
    const card = h('div', 'studio-card');
    if (!current) {
      card.append(h('p', 'studio-copy', 'Put the cursor on a note to edit its gate.'));
      this.body.append(card);
    } else {
      const cell = current.cell;
      const hasNote = cell.note !== null || (cell.chord && cell.chord.length > 0);
      card.append(
        h(
          'div',
          'studio-card-head',
          `${hasNote ? 'Cell' : 'Row'} ${current.row + 1} · track ${current.track + 1}`,
        ),
      );
      const atInput = numberInput(cell.at ?? 0, 0, Math.max(0, speed - 1), 1);
      const lenInput = numberInput(cell.len ?? 0, 0, Math.max(1, speed * 64), 1);
      const row = h('div', 'studio-grid');
      row.append(
        field('Start (ticks)', atInput, '0 = on the row'),
        field('Length (ticks)', lenInput, '0 = sustain to the next event'),
      );
      card.append(row);
      const actions = h('div', 'studio-actions');
      const apply = h('button', 'preset active', 'Set gate');
      apply.type = 'button';
      apply.onclick = () => {
        const a = Math.max(0, Math.min(speed - 1, Math.round(Number(atInput.value) || 0)));
        const l = Math.max(0, Math.round(Number(lenInput.value) || 0));
        if (this.host.setCellTiming(current.row, current.track, a, l || null)) {
          this.host.status(l ? `Gate ${l} ticks at +${a}` : a ? `Starts +${a} ticks, sustains` : 'Back on the row');
        }
        this.render();
      };
      const clear = h('button', 'preset', 'Clear timing');
      clear.type = 'button';
      clear.onclick = () => {
        this.host.setCellTiming(current.row, current.track, 0, null);
        this.render();
      };
      actions.append(apply, clear);
      card.append(actions);
      if (hasNote) {
        const preview = h('div', 'studio-preview');
        const len = cell.len ?? 0;
        const a = cell.at ?? 0;
        preview.style.setProperty('--at', `${Math.max(0, Math.min(100, (a / Math.max(1, speed)) * 100))}%`);
        preview.style.setProperty('--len', `${Math.max(2, Math.min(100, (len / Math.max(1, speed)) * 100))}%`);
        const bar = h('span', 'studio-gate-bar');
        preview.append(bar);
        card.append(preview, h('p', 'studio-hint', len ? `${len} ticks is about ${(len / speed).toFixed(2)} rows.` : 'No explicit end: the next event on this track closes the note.'));
      }
    }
    this.body.append(card);

    const timed: string[] = [];
    song.patterns.forEach((pat, pi) => {
      pat.rows.forEach((line, r) => {
        line.forEach((cell, t) => {
          if (cell?.at || cell?.len) timed.push(`${pi + 1}:${String(r + 1).padStart(2, '0')} · ${song.tracks[t]?.name ?? t + 1}`);
        });
      });
    });
    this.body.append(
      h('h3', undefined, 'Timed cells in this song'),
      h('p', 'studio-copy', timed.length ? `${timed.length} cell${timed.length === 1 ? '' : 's'} are off the row or have their own gate.` : 'Every note is still a whole-row tracker note.'),
    );
    if (timed.length) {
      const list = h('div', 'studio-chips');
      for (const label of timed.slice(0, 80)) list.append(h('span', 'chip', label));
      this.body.append(list);
    }
  }

  private renderClips(): void {
    const song = this.host.song();
    const lanes = song.audioTracks ?? [];
    this.body.append(
      h('h3', undefined, 'Audio lanes'),
      h(
        'p',
        'studio-copy',
        'Record a take with the microphone, or add the selected sample. Clips have their own gain envelope, ' +
          'pitch, stretch and granular window; punch-in and punch-out bound a recording to the loop. ' +
          'The two lanes play together: overlap clips across them for a real crossfade.',
      ),
    );

    lanes.forEach((lane, i) => {
      const card = h('div', 'studio-card');
      const head = h('div', 'studio-card-head', lane.name || `Audio ${i + 1}`);
      card.append(head);
      const row = h('div', 'studio-grid');
      const gain = numberInput(Math.round(lane.gain * 100), 0, 100, 1);
      gain.onchange = () => {
        lane.gain = Math.max(0, Math.min(1, Number(gain.value) / 100));
        this.host.audioLaneChanged(i);
        this.changed(`Audio ${i + 1} level`);
      };
      const punchIn = numberInput(lane.punchIn + 1, 1, 9999);
      punchIn.onchange = () => {
        lane.punchIn = Math.max(0, Math.round(Number(punchIn.value) || 1) - 1);
        this.changed(`Punch in ${i + 1}`);
      };
      const punchOut = numberInput(lane.punchOut + 1, 1, 9999);
      punchOut.onchange = () => {
        lane.punchOut = Math.max(lane.punchIn + 1, Math.round(Number(punchOut.value) || 1) - 1);
        this.changed(`Punch out ${i + 1}`);
      };
      row.append(
        field('Gain %', gain),
        field('Punch in', punchIn),
        field('Punch out', punchOut),
      );
      card.append(row);
      const toggles = h('div', 'studio-actions');
      for (const [label, key] of [
        ['Mute', 'mute'],
        ['Punch', 'punch'],
      ] as const) {
        const b = h('button', `preset${lane[key] ? ' active' : ''}`, label);
        b.type = 'button';
        b.onclick = () => {
          lane[key] = !lane[key];
          this.host.audioLaneChanged(i);
          this.changed(`Audio ${i + 1} ${label.toLowerCase()}`);
        };
        toggles.append(b);
      }
      const rec = h('button', 'preset', 'Record take');
      rec.type = 'button';
      rec.onclick = () => {
        void this.host.recordAudio(i).then((ok) => {
          if (ok) {
            this.host.status(`Recorded into audio ${i + 1}`);
            this.render();
          }
        });
      };
      const add = h('button', 'preset', 'Add selected sample');
      add.type = 'button';
      add.onclick = () => {
        this.host.addClip(i);
        this.render();
      };
      const imp = h('button', 'preset', 'Import audio…');
      imp.type = 'button';
      imp.onclick = () => this.host.importAudio(i);
      toggles.append(rec, add, imp);
      card.append(toggles);
      this.body.append(card);
    });

    const clips = song.clips ?? [];
    this.body.append(h('h3', undefined, `Clips (${clips.length})`));
    if (!clips.length) {
      this.body.append(h('p', 'studio-copy', 'No audio clips yet.'));
      return;
    }
    clips.forEach((clip, index) => this.clipCard(clip, index, song));
  }

  private clipCard(clip: AudioClip, index: number, song: Song): void {
    const card = h('div', 'studio-card');
    const sample = song.samples?.[clip.sampleId];
    const head = h('div', 'studio-card-head', `${sample?.name ?? clip.sampleId} · clip ${index + 1}`);
    const remove = h('button', 'studio-mini', 'Remove');
    remove.type = 'button';
    remove.onclick = () => {
      this.host.removeClip(index);
      this.render();
    };
    head.append(remove);
    card.append(head);
    const grid = h('div', 'studio-grid');
    const track = h('select', 'studio-num');
    const frozenClip = frozenTrackForClip(song, clip) >= 0;
    if (frozenClip) {
      // The lane carries the source solo, fader and may be the only free lane.
      // A moved clip would leave freeze bookkeeping on the old lane.
      track.disabled = true;
      track.title = 'Frozen clips stay on their lane; use Unfreeze in Load to change it.';
    }
    for (const [value, label] of [
      [0, 'Audio 1'],
      [1, 'Audio 2'],
    ] as const) {
      const opt = h('option', undefined, label);
      opt.value = String(value);
      if ((clip.track ?? 0) === value) opt.selected = true;
      track.append(opt);
    }
    track.onchange = () => {
      // The selector is disabled for a frozen clip. Keep the guard here too:
      // lane and freeze ownership must move together, and this UI never moves
      // a frozen clip. Unfreeze in Load is the supported way to move it.
      if (frozenClip) {
        track.value = String(clip.track ?? 0);
        return;
      }
      clip.track = Number(track.value) ? 1 : 0;
      this.changed('Clip lane');
    };
    const row = numberInput(clip.row + 1, 1, 99999);
    row.onchange = () => {
      clip.row = Math.max(0, Math.round(Number(row.value) || 1) - 1);
      this.changed('Clip start');
    };
    const rows = numberInput(clip.rows, 1, 99999);
    rows.onchange = () => {
      clip.rows = Math.max(1, Math.round(Number(rows.value) || 1));
      this.changed('Clip length');
    };
    const gain = numberInput(Math.round(clip.gain * 100), 0, 100);
    gain.onchange = () => {
      clip.gain = Math.max(0, Math.min(1, Number(gain.value) / 100));
      this.changed('Clip gain');
    };
    const offset = numberInput(clip.offset ?? 0, 0, 65536);
    offset.onchange = () => {
      clip.offset = Math.max(0, Math.round(Number(offset.value) || 0));
      this.changed('Clip offset');
    };
    const pitch = numberInput(clip.pitch ?? 0, -4800, 4800, 1);
    pitch.onchange = () => {
      clip.pitch = Math.max(-4800, Math.min(4800, Number(pitch.value) || 0));
      this.changed('Clip pitch');
    };
    const stretch = numberInput(clip.stretch ?? 1, 0.125, 8, 0.01);
    stretch.onchange = () => {
      clip.stretch = Math.max(0.125, Math.min(8, Number(stretch.value) || 1));
      this.changed('Clip stretch');
    };
    const fadeIn = numberInput(clip.fadeIn ?? 0, 0, 4096);
    fadeIn.onchange = () => {
      clip.fadeIn = Math.max(0, Math.round(Number(fadeIn.value) || 0));
      this.changed('Clip fade in');
    };
    const fadeOut = numberInput(clip.fadeOut ?? 0, 0, 4096);
    fadeOut.onchange = () => {
      clip.fadeOut = Math.max(0, Math.round(Number(fadeOut.value) || 0));
      this.changed('Clip fade out');
    };
    const crossfade = numberInput(clip.crossfade ?? 0, 0, 4096);
    crossfade.onchange = () => {
      clip.crossfade = Math.max(0, Math.round(Number(crossfade.value) || 0));
      this.changed('Clip crossfade');
    };
    const grain = numberInput(clip.grain ?? 60, 5, 500);
    grain.onchange = () => {
      clip.grain = Math.max(5, Math.min(500, Math.round(Number(grain.value) || 60)));
      this.changed('Clip grain');
    };
    const mode = h('select', 'studio-num');
    for (const value of ['resample', 'granular', 'paulstretch'] as const) {
      const opt = h(
        'option',
        undefined,
        value === 'resample' ? 'Resample' : value === 'granular' ? 'Granular' : 'PaulStretch',
      );
      opt.value = value;
      if ((clip.mode ?? 'resample') === value) opt.selected = true;
      mode.append(opt);
    }
    mode.onchange = () => {
      clip.mode = mode.value === 'granular' ? 'granular' : mode.value === 'paulstretch' ? 'paulstretch' : 'resample';
      if (clip.mode === 'paulstretch' && !clip.ps) clip.ps = defaultPaulStretch();
      this.changed('Clip mode');
      this.pushClipPs(clip, index, song);
    };
    grid.append(
      field('Lane', track),
      field('Start', row),
      field('Rows', rows),
      field('Gain %', gain),
      field('Offset', offset, 'rows'),
      field('Pitch', pitch, 'cents'),
      field('Stretch', stretch, '0.125–8×'),
      field('Fade in', fadeIn, 'rows'),
      field('Fade out', fadeOut, 'rows'),
      field('Crossfade', crossfade, 'rows'),
      field('Mode', mode),
      field('Grain', grain, 'ms'),
    );
    card.append(grid);
    // PaulStretch runs the clip through the spectral stretcher. Edits commit
    // without a full redraw so the open panel does not collapse on every edit.
    if (clip.mode === 'paulstretch') {
      if (!clip.ps) clip.ps = defaultPaulStretch();
      const psWrap = h('div', 'studio-ps');
      psWrap.append(h('div', 'studio-copy', 'PaulStretch'));
      renderPaulStretchControls(psWrap, clip.ps, (label) => {
        this.host.commit(label);
        this.pushClipPs(clip, index, song);
      });
      card.append(psWrap);
    }
    // Clip tools: normalize the clip gain to its sample peak, and put a copy
    // of the clip directly after itself on the same lane.
    const tools = h('div', 'studio-actions');
    const normalize = h('button', 'preset', 'Normalize gain');
    normalize.type = 'button';
    normalize.title = 'Set the clip gain so its loudest sample peaks at full scale';
    normalize.onclick = () => {
      const sample = song.samples?.[clip.sampleId];
      const peak = sample ? samplePeak(sample) : 0;
      if (!sample || peak <= 0.0001) {
        this.host.status('This sample is silent — nothing to normalize');
        return;
      }
      clip.gain = Math.max(0, Math.min(1, clip.gain / peak));
      this.changed('Clip gain normalized');
      this.render();
    };
    const duplicate = h('button', 'preset', 'Duplicate after');
    duplicate.type = 'button';
    duplicate.title = 'Place a copy of this clip directly after it';
    duplicate.onclick = () => {
      if (frozenClip) {
        this.host.status('Unfreeze before duplicating a frozen clip');
        return;
      }
      const clips = song.clips ?? [];
      const copy: AudioClip = { ...clip, row: clip.row + Math.max(1, clip.rows) };
      clips.splice(index + 1, 0, copy);
      song.clips = clips;
      this.changed('Duplicate clip');
      this.render();
    };
    tools.append(normalize, duplicate);
    card.append(tools);
    this.body.append(card);
  }

  private renderRouting(): void {
    const song = this.host.song();
    if (!song.patch || song.patch.nodes.length === 0) song.patch = patchFromMixer(song);
    const patch = song.patch!;
    this.body.append(
      h('h3', undefined, 'Patch graph'),
      h(
        'p',
        'studio-copy',
        'The mixer is a modular graph. Note edges send a track’s notes to instruments or to other tracks. ' +
          'Audio edges connect instrument channels, return buses and the master; forward-only edges keep the graph acyclic. ' +
          `This graph is stored with the song; ${patchMatchesMixer(song, patch) ? 'it matches the mixer now' : 'the mixer has newer send levels'}.`,
      ),
    );

    const nodeById = new Map(patch.nodes.map((n) => [n.id, n]));
    const maxRows = Math.max(1, song.tracks.length, song.audioTracks?.length ?? 0, MAX_RETURN);
    const width = 900;
    const height = Math.max(140, maxRows * 42 + 30);
    const el = svg('svg', { viewBox: `0 0 ${width} ${height}`, class: 'studio-patch', role: 'img' });
          const title = svg('title', {});
      title.textContent = 'Audio routing graph';
      el.append(title);
    const pos = new Map<string, { x: number; y: number; w: number; h: number }>();
    const column = (kind: 'track' | 'audio' | 'return' | 'master' | 'instrument', x: number): void => {
      let y = 16;
      for (const node of patch.nodes.filter((n) => n.kind === kind)) {
        pos.set(node.id, { x, y, w: kind === 'master' ? 100 : 150, h: 28 });
        y += 40;
      }
    };
    column('track', 8);
    column('audio', 180);
    column('instrument', 360);
    column('return', 550);
    column('master', 780);
    for (const edge of patch.edges) {
      const a = pos.get(edge.from);
      const b = pos.get(edge.to);
      if (!a || !b) continue;
      const line = svg('path', {
        d: `M ${a.x + a.w} ${a.y + a.h / 2} C ${a.x + a.w + 60} ${a.y + a.h / 2}, ${b.x - 60} ${b.y + b.h / 2}, ${b.x} ${b.y + b.h / 2}`,
        stroke: edge.kind === 'audio'
          ? '#6fb26f'
          : edge.kind === 'note'
            ? '#d78be8'
            : edge.to.startsWith('return:')
              ? '#c98b4b'
              : edge.to.startsWith('inst:')
                ? '#42c1ea'
                : '#7e8a94',
        'stroke-width': 1 + edge.gain * 3,
        'stroke-opacity': 0.35 + edge.gain * 0.6,
        fill: 'none',
      });
      const tip = svg('title', {});
      tip.textContent = `${edge.kind ? `${edge.kind} · ` : ''}${edge.from} → ${edge.to} · ${Math.round(edge.gain * 100)}%`;
      line.append(tip);
      el.append(line);
    }
    for (const [id, p] of pos) {
      const node = nodeById.get(id);
      if (!node) continue;
      const g = svg('g', {});
      g.append(
        svg('rect', {
          x: p.x,
          y: p.y,
          width: p.w,
          height: p.h,
          rx: 5,
          fill: node.kind === 'master' ? '#2b3a3a' : node.kind === 'return' ? '#3a2f26' : node.kind === 'audio' ? '#26343a' : '#242d33',
          stroke: node.kind === 'master' ? '#88a' : '#4b5a63',
        }),
      );
      const text = svg('text', {
        x: p.x + 9,
        y: p.y + 18,
        fill: '#dfe7ec',
        'font-size': 11,
        'font-family': 'ui-monospace, monospace',
      });
      text.dataset.noI18n = '';
      text.textContent = node.name.length > 18 ? `${node.name.slice(0, 17)}…` : node.name;
      g.append(text);
      el.append(g);
    }
    this.body.append(el);

    const matrix = h('div', 'studio-card');
    matrix.append(h('div', 'studio-card-head', 'Sends'));
    const grid = h('div', 'studio-grid');
    song.tracks.forEach((track, ti) => {
      for (let r = 0; r < MAX_RETURN; r++) {
        const edge = patch.edges.find((e) => e.from === `track:${ti}` && e.to === `return:${r}`);
        const slider = numberInput(Math.round((edge?.gain ?? 0) * 100), 0, 100);
        slider.onchange = () => {
          const gain = Math.max(0, Math.min(1, Number(slider.value) / 100));
          const existing = patch.edges.find((e) => e.from === `track:${ti}` && e.to === `return:${r}`);
          if (existing) existing.gain = gain;
          else if (gain > 0) patch.edges.push({ from: `track:${ti}`, to: `return:${r}`, gain });
          applyPatchToMixer(song, patch);
          this.host.mixerChanged();
          this.changed(`Send ${track.name} → ${String.fromCharCode(65 + r)}`);
        };
        grid.append(field(`${track.name} → ${String.fromCharCode(65 + r)} %`, slider));
      }
    });
    matrix.append(grid);
    this.body.append(matrix);

    const levels = h('div', 'studio-card');
    levels.append(h('div', 'studio-card-head', 'Output edges'));
    const levelGrid = h('div', 'studio-grid');
    const edgeLevel = (from: string, to: string): number =>
      patch.edges.find((e) => e.from === from && e.to === to)?.gain ?? 0;
    const writeEdge = (from: string, to: string, gain: number): void => {
      const edge = patch.edges.find((e) => e.from === from && e.to === to);
      if (edge) edge.gain = gain;
      else if (gain > 0) patch.edges.push({ from, to, gain });
    };
    song.tracks.forEach((track, ti) => {
      const input = numberInput(Math.round(edgeLevel(`track:${ti}`, 'master') * 100), 0, 100);
      input.onchange = () => {
        writeEdge(`track:${ti}`, 'master', Math.max(0, Math.min(1, Number(input.value) / 100)));
        applyPatchToMixer(song, patch);
        this.host.mixerChanged();
        this.changed(`Master edge ${track.name}`);
      };
      levelGrid.append(field(`${track.name} → master %`, input));
    });
    (song.audioTracks ?? []).forEach((lane, i) => {
      const input = numberInput(Math.round(edgeLevel(`audio:${i}`, 'master') * 100), 0, 100);
      input.onchange = () => {
        writeEdge(`audio:${i}`, 'master', Math.max(0, Math.min(1, Number(input.value) / 100)));
        applyPatchToMixer(song, patch);
        this.host.mixerChanged();
        this.changed(`Master edge ${lane.name}`);
      };
      levelGrid.append(field(`${lane.name} → master %`, input));
    });
    (song.returns ?? []).forEach((bus, i) => {
      const input = numberInput(Math.round(edgeLevel(`return:${i}`, 'master') * 100), 0, 100);
      input.onchange = () => {
        writeEdge(`return:${i}`, 'master', Math.max(0, Math.min(1, Number(input.value) / 100)));
        applyPatchToMixer(song, patch);
        this.host.mixerChanged();
        this.changed(`Master edge ${bus.name}`);
      };
      levelGrid.append(field(`${bus.name} → master %`, input));
    });
    levels.append(levelGrid);
    this.body.append(levels);

    const nodeLabel = (id: string): string => {
      const node = nodeById.get(id) ?? patch.nodes.find((n) => n.id === id);
      return node ? node.name : id;
    };
    const audioCard = h('div', 'studio-card');
    audioCard.append(
      h('div', 'studio-card-head', 'Audio connections'),
      h(
        'p',
        'studio-copy',
        'Each row is an audio edge: an instrument channel, a return bus or the master at each end. ' +
          'A graph replaces the default instrument-to-master routing, so remove or add edges to rewire, chain or silence a channel.',
      ),
    );
    const audioList = h('div', 'studio-grid');
    patch.edges.forEach((edge) => {
      if (edge.kind !== 'audio') return;
      const gain = numberInput(Math.round(edge.gain * 100), 0, 100);
      gain.onchange = () => {
        edge.gain = Math.max(0, Math.min(1, Number(gain.value) / 100));
        this.host.mixerChanged();
        this.changed('Audio edge level');
      };
      const remove = h('button', 'preset', 'Remove');
      remove.type = 'button';
      remove.onclick = () => {
        patch.edges = patch.edges.filter((e) => e !== edge);
        patch.audioRouted = true;
        this.host.mixerChanged();
        this.changed('Remove audio edge');
        this.render();
      };
      const row = h('div', undefined);
      row.append(field(`${nodeLabel(edge.from)} → ${nodeLabel(edge.to)} %`, gain), remove);
      audioList.append(row);
    });
    audioCard.append(audioList);
    const audioFrom = h('select', 'studio-num');
    song.instruments.forEach((inst, i) => {
      const opt = h('option', undefined, `${inst.name || `Instrument ${i}`} (inst ${i})`);
      opt.value = `inst:${i}`;
      audioFrom.append(opt);
    });
    for (let r = 0; r < MAX_RETURN; r++) {
      const opt = h('option', undefined, `${song.returns?.[r]?.name || String.fromCharCode(65 + r)} (return ${r})`);
      opt.value = `return:${r}`;
      audioFrom.append(opt);
    }
    const audioTo = h('select', 'studio-num');
    const fillAudioTo = (): void => {
      audioTo.replaceChildren();
      const from = audioFrom.value;
      const master = h('option', undefined, 'Master');
      master.value = 'master';
      audioTo.append(master);
      song.instruments.forEach((inst, i) => {
        if (!isAudioEdge(song, from, `inst:${i}`)) return;
        const opt = h('option', undefined, `${inst.name || `Instrument ${i}`} (inst ${i})`);
        opt.value = `inst:${i}`;
        audioTo.append(opt);
      });
      for (let r = 0; r < MAX_RETURN; r++) {
        if (!isAudioEdge(song, from, `return:${r}`)) continue;
        const opt = h('option', undefined, `${song.returns?.[r]?.name || String.fromCharCode(65 + r)} (return ${r})`);
        opt.value = `return:${r}`;
        audioTo.append(opt);
      }
    };
    audioFrom.onchange = fillAudioTo;
    fillAudioTo();
    const audioGain = numberInput(100, 0, 100);
    const addAudio = h('button', 'preset', 'Add audio connection');
    addAudio.type = 'button';
    addAudio.onclick = () => {
      const from = audioFrom.value;
      const to = audioTo.value;
      if (!isAudioEdge(song, from, to)) return;
      const gain = Math.max(0, Math.min(1, Number(audioGain.value) / 100));
      patch.audioRouted = true;
      const existing = patch.edges.find((e) => e.kind === 'audio' && e.from === from && e.to === to);
      if (existing) existing.gain = gain;
      else patch.edges.push({ from, to, gain, kind: 'audio' });
      this.host.mixerChanged();
      this.changed(`Audio route ${from} → ${to}`);
      this.render();
    };
    const audioAdd = h('div', 'studio-grid');
    audioAdd.append(
      field('From', audioFrom),
      field('To', audioTo),
      field('Gain %', audioGain),
      addAudio,
    );
    audioCard.append(audioAdd);
    this.body.append(audioCard);

    const noteCard = h('div', 'studio-card');
    noteCard.append(
      h('div', 'studio-card-head', 'Free note connections'),
      h(
        'p',
        'studio-copy',
        'A note edge sends a track’s notes to an instrument, or to another track (which forwards to that track’s instrument). ' +
          'The level scales velocity. When a track has any note edge here, these edges replace its single destination below; several edges fan the notes out.',
      ),
    );
    const noteList = h('div', 'studio-grid');
    patch.edges.forEach((edge) => {
      if (edge.kind !== 'note') return;
      const gain = numberInput(Math.round(edge.gain * 100), 0, 100);
      gain.onchange = () => {
        edge.gain = Math.max(0, Math.min(1.5, Number(gain.value) / 100));
        this.changed('Note edge level');
      };
      const remove = h('button', 'preset', 'Remove');
      remove.type = 'button';
      remove.onclick = () => {
        patch.edges = patch.edges.filter((e) => e !== edge);
        this.changed('Remove note edge');
        this.render();
      };
      const row = h('div', undefined);
      row.append(field(`${nodeLabel(edge.from)} ⇢ ${nodeLabel(edge.to)} %`, gain), remove);
      noteList.append(row);
    });
    noteCard.append(noteList);
    const noteFrom = h('select', 'studio-num');
    song.tracks.forEach((track, i) => {
      const opt = h('option', undefined, `${track.name || `Track ${i}`} (track ${i})`);
      opt.value = `track:${i}`;
      noteFrom.append(opt);
    });
    const noteTo = h('select', 'studio-num');
    song.instruments.forEach((inst, i) => {
      const opt = h('option', undefined, `${inst.name || `Instrument ${i}`} (inst ${i})`);
      opt.value = `inst:${i}`;
      noteTo.append(opt);
    });
    song.tracks.forEach((track, i) => {
      const opt = h('option', undefined, `${track.name || `Track ${i}`} → its instrument (track ${i})`);
      opt.value = `track:${i}`;
      noteTo.append(opt);
    });
    const noteGain = numberInput(100, 0, 150);
    const addNote = h('button', 'preset', 'Add note connection');
    addNote.type = 'button';
    addNote.onclick = () => {
      const from = noteFrom.value;
      const to = noteTo.value;
      if (from === to) return;
      const gain = Math.max(0, Math.min(1.5, Number(noteGain.value) / 100));
      const existing = patch.edges.find((e) => e.kind === 'note' && e.from === from && e.to === to);
      if (existing) existing.gain = gain;
      else patch.edges.push({ from, to, gain, kind: 'note' });
      this.changed(`Note route ${from} → ${to}`);
      this.render();
    };
    const noteAdd = h('div', 'studio-grid');
    noteAdd.append(field('From', noteFrom), field('To', noteTo), field('Level %', noteGain), addNote);
    noteCard.append(noteAdd);
    this.body.append(noteCard);

    const notes = h('div', 'studio-card');
    notes.append(h('div', 'studio-card-head', 'Note destinations'));
    const noteGrid = h('div', 'studio-grid');
    song.tracks.forEach((track, ti) => {
      const select = h('select', 'studio-num');
      const cellOpt = h('option', undefined, 'As written (cell instrument)');
      cellOpt.value = 'cell';
      if (track.inst === undefined) cellOpt.selected = true;
      select.append(cellOpt);
      song.instruments.forEach((inst, ii) => {
        const opt = h('option', undefined, inst.name || `Instrument ${ii}`);
        opt.value = String(ii);
        if (track.inst === ii) opt.selected = true;
        select.append(opt);
      });
      select.onchange = () => {
        patch.edges = patch.edges.filter((e) => !(e.kind !== 'note' && e.kind !== 'audio' && e.from === `track:${ti}` && e.to.startsWith('inst:')));
        if (select.value === 'cell') {
          track.inst = undefined;
        } else {
          const target = Number(select.value);
          patch.edges.push({ from: `track:${ti}`, to: `inst:${target}`, gain: 1 });
          track.inst = target;
        }
        applyPatchToMixer(song, patch);
        this.host.mixerChanged();
        this.changed(`Note route ${track.name}`);
      };
      noteGrid.append(field(track.name, select, 'where its notes play'));
    });
    notes.append(noteGrid);
    this.body.append(notes);

    const actions = h('div', 'studio-actions');
    const sync = h('button', 'preset', 'Read mixer into graph');
    sync.type = 'button';
    sync.onclick = () => {
      song.patch = patchFromMixer(song);
      this.host.mixerChanged();
      this.changed('Patch from mixer');
    };
    const apply = h('button', 'preset active', 'Write graph into mixer');
    apply.type = 'button';
    apply.onclick = () => {
      applyPatchToMixer(song, patch);
      this.host.mixerChanged();
      this.changed('Patch to mixer');
    };
    actions.append(sync, apply);
    this.body.append(actions);
  }

  private renderControl(): void {
    const song = this.host.song();
    this.body.append(
      h('h3', undefined, 'MIDI learn'),
      h(
        'p',
        'studio-copy',
        'Choose a control, press Learn, then move a knob. The CC is saved in the song. ' +
          'The keymap is saved in the app, so it follows you from project to project.',
      ),
    );
    const bindings = song.midiLearn ?? [];
    const card = h('div', 'studio-card');
    for (const control of this.host.controls()) {
      const row = h('div', 'studio-learn-row');
      const binding = bindings.find((b) => b.target === control.id);
      row.append(h('span', 'studio-learn-label', control.label));
      row.append(h('span', 'studio-learn-cc', binding ? `CC ${binding.cc}${binding.channel >= 0 ? ` ch ${binding.channel + 1}` : ''}` : '—'));
      const learn = h('button', `preset${this.armed === control.id ? ' active' : ''}`, this.armed === control.id ? 'Waiting…' : 'Learn');
      learn.type = 'button';
      learn.onclick = () => {
        this.armed = this.armed === control.id ? null : control.id;
        this.host.status(this.armed ? `Move a knob for ${control.label}` : 'MIDI learn cancelled');
        this.render();
      };
      row.append(learn);
      if (binding) {
        const remove = h('button', 'studio-mini', 'Forget');
        remove.type = 'button';
        remove.onclick = () => {
          song.midiLearn = bindings.filter((b) => b.target !== control.id);
          this.changed('MIDI learn');
        };
        row.append(remove);
      }
      card.append(row);
    }
    this.body.append(card);

    this.body.append(h('h3', undefined, 'Keyboard map'));
    const keys = h('div', 'studio-card');
    for (const action of SHORTCUT_ACTIONS) {
      const row = h('div', 'studio-learn-row');
      row.append(h('span', 'studio-learn-label', action.label));
      row.append(h('span', 'studio-learn-cc', this.keymap[action.id] || action.defaultKey || '—'));
      const learn = h('button', `preset${this.recording === action.id ? ' active' : ''}`, this.recording === action.id ? 'Press keys…' : 'Record');
      learn.type = 'button';
      learn.onclick = () => {
        this.recording = this.recording === action.id ? null : action.id;
        this.render();
      };
      row.append(learn);
      const reset = h('button', 'studio-mini', 'Reset');
      reset.type = 'button';
      reset.onclick = () => {
        delete this.keymap[action.id];
        saveKeymap(this.keymap);
        this.render();
      };
      row.append(reset);
      keys.append(row);
    }
    this.body.append(keys);
  }

  private renderTempo(): void {
    const song = this.host.song();
    this.body.append(
      h('h3', undefined, 'Tempo & groove'),
      h(
        'p',
        'studio-copy',
        'The tempo lane is a conductor map: the sequencer, the WAV bounce and the MIDI file all ' +
          'read it. Swing is per track, with a song-wide amount under it; chase starts a pattern on ' +
          'the notes that would already be sounding.',
      ),
    );
    const card = h('div', 'studio-card');
    const grid = h('div', 'studio-grid');
    const bpm = numberInput(song.bpm, 20, 999, 0.1);
    bpm.onchange = () => {
      song.bpm = Math.max(20, Math.min(999, Number(bpm.value) || 125));
      this.host.baseTempoChanged();
      this.changed('Tempo');
    };
    const swing = numberInput(Math.round((song.swing ?? 0) * 100), 0, 75);
    swing.onchange = () => {
      song.swing = Math.max(0, Math.min(0.75, Number(swing.value) / 100));
      this.changed('Swing');
    };
    grid.append(field('Base BPM', bpm), field('Swing %', swing, '0–75'));
    card.append(grid);
    const chaseRow = h('div', 'studio-actions');
    const chase = h('button', `preset${song.chase ? ' active' : ''}`, 'Chase notes on pattern start');
    chase.type = 'button';
    chase.onclick = () => {
      song.chase = !song.chase;
      this.changed('Chase');
    };
    chaseRow.append(chase);
    card.append(chaseRow);
    this.body.append(card);

    this.body.append(h('h3', undefined, 'Tempo lane'));
    const lane = h('div', 'studio-card');
    const points = song.tempoLane ?? [];
    if (!points.length) lane.append(h('p', 'studio-copy', 'No points: the base tempo holds for the whole order.'));
    points.forEach((point, i) => {
      const row = h('div', 'studio-grid');
      const at = numberInput(point.row + 1, 1, 99999);
      at.onchange = () => {
        point.row = Math.max(0, Math.round(Number(at.value) || 1) - 1);
        song.tempoLane = points.slice().sort((a, b) => a.row - b.row);
        this.changed('Tempo lane');
      };
      const b = numberInput(point.bpm, 20, 999, 0.1);
      b.onchange = () => {
        point.bpm = Math.max(20, Math.min(999, Number(b.value) || 125));
        this.changed('Tempo lane');
      };
      const remove = h('button', 'studio-mini', 'Remove');
      remove.type = 'button';
      remove.onclick = () => {
        song.tempoLane = points.filter((_, j) => j !== i);
        this.changed('Tempo lane');
      };
      row.append(field('Row', at), field('BPM', b), remove);
      lane.append(row);
    });
    const add = h('button', 'preset active', 'Add point at cursor row');
    add.type = 'button';
    add.onclick = () => {
      const row = this.host.cursorSongRow();
      song.tempoLane = [...(song.tempoLane ?? []).filter((p) => p.row !== row), { row, bpm: song.bpm }].sort((a, b) => a.row - b.row);
      this.changed('Tempo lane');
    };
    lane.append(add);
    this.body.append(lane);

    this.body.append(h('h3', undefined, 'Track swing'));
    const tracks = h('div', 'studio-card');
    song.tracks.forEach((track) => {
      const row = h('div', 'studio-learn-row');
      row.append(h('span', 'studio-learn-label', track.name));
      const value = numberInput(Math.round((track.swing ?? song.swing ?? 0) * 100), 0, 75);
      value.onchange = () => {
        track.swing = Math.max(0, Math.min(0.75, Number(value.value) / 100));
        this.changed(`Swing ${track.name}`);
      };
      row.append(value);
      tracks.append(row);
    });
    this.body.append(tracks);
  }

  private renderDup(): void {
    const song = this.host.song();
    const current = this.host.currentCell();
    this.body.append(
      h('h3', undefined, 'Note duplicator'),
      h(
        'p',
        'studio-copy',
        'A duplicate is a stack of attacks from one row: count, time between attacks in ticks, ' +
          'pitch step in degrees, velocity falloff and the chance each repeat fires. The engine, ' +
          'MIDI export and score read the same deterministic draw, so a take sounds the same twice.',
      ),
    );
    const card = h('div', 'studio-card');
    if (!current || current.cell.note === null || current.cell.note === undefined) {
      card.append(h('p', 'studio-copy', 'Put the cursor on a note to attach a stack.'));
    } else {
      const dup = current.cell.dup;
      card.append(h('div', 'studio-card-head', `Row ${current.row + 1} · track ${current.track + 1}`));
      const grid = h('div', 'studio-grid');
      const count = numberInput(dup?.count ?? 2, 0, 8);
      const time = numberInput(dup?.time ?? song.speed, 0, 256);
      const chance = numberInput(Math.round((dup?.chance ?? 1) * 100), 0, 100);
      const vel = numberInput(Math.round((dup?.vel ?? 0.75) * 100), 0, 100);
      const pitch = numberInput(dup?.pitch ?? 0, -128, 128);
      grid.append(
        field('Repeats', count, '0 removes the stack'),
        field('Time', time, 'ticks between attacks'),
        field('Chance %', chance),
        field('Velocity %', vel, 'multiplied each repeat'),
        field('Pitch step', pitch, 'degrees'),
      );
      card.append(grid);
      const apply = h('button', 'preset active', 'Apply stack');
      apply.type = 'button';
      apply.onclick = () => {
        this.host.applyDup(
          Math.max(0, Math.round(Number(count.value) || 0)),
          Math.max(0, Math.round(Number(time.value) || 0)),
          Math.max(0, Math.min(1, Number(chance.value) / 100)),
          Math.max(0, Math.min(1, Number(vel.value) / 100)),
          Math.round(Number(pitch.value) || 0),
        );
        this.render();
      };
      card.append(apply);
    }
    this.body.append(card);

    this.body.append(
      h('h3', undefined, 'Chase'),
      h(
        'p',
        'studio-copy',
        song.chase
          ? 'Chase is on. Starting a pattern starts the notes already under the playhead, including explicit gates, so entering mid-pattern does not begin in silence.'
          : 'Chase is off. Starting a pattern waits for the next row.',
      ),
    );
    const toggle = h('button', `preset${song.chase ? ' active' : ''}`, song.chase ? 'Chase on' : 'Chase off');
    toggle.type = 'button';
    toggle.onclick = () => {
      song.chase = !song.chase;
      this.changed('Chase');
    };
    this.body.append(toggle);
  }

  private renderScore(): void {
    this.body.append(
      h('h3', undefined, 'Score'),
      h(
        'p',
        'studio-copy',
        'The score is written as SVG in common music notation, then handed to the browser\'s print ' +
          'sheet, which is where “Save as PDF” lives. It uses the song\'s tuning to label degrees, so ' +
          'a non-12-EDO line is named as it is heard.',
      ),
    );
    const card = h('div', 'studio-card');
    card.append(
      h('p', 'studio-copy', 'The score follows the order, one staff per track, with the tempo lane as its tempo marks.'),
    );
    const go = h('button', 'preset active', 'Open score sheet');
    go.type = 'button';
    go.onclick = () => this.host.exportScore();
    card.append(go);
    this.body.append(card);
  }
}
