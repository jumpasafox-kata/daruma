// MIDI learn and the user keymap. The CC assignments are part of the song, so
// a project opens with the controller it was played with; the keymap belongs to
// the app, so it applies before any project is open.
import type { MidiLearnBinding, Song } from './song';

export const KEYMAP_STORE = 'daruma.keymap.v1';

export interface ShortcutAction {
  id: string;
  label: string;
  /** The built-in key, shown until the user records one. */
  defaultKey: string;
}

/** The actions the editor can bind. Keeping this list small is deliberate:
 *  every entry is a real command that already exists in the window. */
export const SHORTCUT_ACTIONS: ShortcutAction[] = [
  { id: 'play', label: 'Play / stop', defaultKey: 'Space' },
  { id: 'stop', label: 'Stop', defaultKey: 'Escape' },
  { id: 'save', label: 'Save project', defaultKey: 'Meta+S' },
  { id: 'export', label: 'Export', defaultKey: 'Meta+Shift+E' },
  { id: 'undo', label: 'Undo', defaultKey: 'Meta+Z' },
  { id: 'redo', label: 'Redo', defaultKey: 'Meta+Shift+Z' },
  { id: 'guide', label: 'Open the Guide', defaultKey: 'F1' },
  { id: 'pattern', label: 'Pattern view', defaultKey: 'Meta+1' },
  { id: 'arranger', label: 'Arranger view', defaultKey: 'Meta+2' },
  { id: 'roll', label: 'Piano scroll', defaultKey: 'Meta+3' },
  { id: 'automation', label: 'Automation canvas', defaultKey: '' },
  { id: 'studio', label: 'Studio panel', defaultKey: '' },
];

export type Keymap = Record<string, string>;

export function loadKeymap(): Keymap {
  const out: Keymap = {};
  try {
    const raw = localStorage.getItem(KEYMAP_STORE);
    if (!raw) return out;
    const parsed = JSON.parse(raw) as unknown;
    if (!parsed || typeof parsed !== 'object') return out;
    for (const action of SHORTCUT_ACTIONS) {
      const value = (parsed as Record<string, unknown>)[action.id];
      if (typeof value === 'string' && value.length <= 80) out[action.id] = value;
    }
  } catch {
    // A damaged preference is not a reason to lose the keyboard.
  }
  return out;
}

export function saveKeymap(map: Keymap): void {
  try {
    localStorage.setItem(KEYMAP_STORE, JSON.stringify(map));
  } catch {
    // Private browsing can refuse storage; the in-memory map still works.
  }
}

/** The physical key name, so Shift+9 records as 9 rather than its parenthesis
 *  glyph. A shortcut must match the key the user pressed, not the character the
 *  keyboard layout produced under a modifier. */
function eventKey(e: KeyboardEvent): string {
  const code = e.code || '';
  if (code.startsWith('Key')) return code.slice(3).toUpperCase();
  if (code.startsWith('Digit')) return code.slice(5);
  if (code.startsWith('Numpad')) return `Num${code.slice(6)}`;
  if (e.key === ' ') return 'Space';
  return e.key.length === 1 ? e.key.toUpperCase() : e.key;
}

/** The normalised form of a key event, e.g. `Meta+Shift+Z` or `Alt+P`. */
export function comboOf(e: KeyboardEvent): string {
  const parts: string[] = [];
  if (e.metaKey || e.ctrlKey) parts.push('Meta');
  if (e.altKey) parts.push('Alt');
  if (e.shiftKey) parts.push('Shift');
  parts.push(eventKey(e));
  return parts.join('+');
}

export function comboMatches(combo: string, e: KeyboardEvent): boolean {
  if (!combo) return false;
  const want = combo.split('+').map((p) => p.trim());
  const key = eventKey(e);
  const has = (name: string): boolean => want.includes(name);
  if (has('Meta') !== Boolean(e.metaKey || e.ctrlKey)) return false;
  if (has('Alt') !== Boolean(e.altKey)) return false;
  if (has('Shift') !== Boolean(e.shiftKey)) return false;
  return want[want.length - 1] === key;
}

export interface LearnedControl {
  id: string;
  label: string;
  /** 0..127 (or the control's own range); the panel shows the value. */
  apply(value: number): void;
}

/** Apply a CC through the song's assignments. Returns the controls it moved. */
export function applyMidiCC(
  song: Song,
  cc: number,
  value: number,
  channel: number,
  controls: readonly LearnedControl[],
): string[] {
  const hits: string[] = [];
  for (const binding of song.midiLearn ?? []) {
    if (binding.cc !== cc) continue;
    if (binding.channel >= 0 && binding.channel !== channel) continue;
    const control = controls.find((c) => c.id === binding.target);
    if (!control) continue;
    control.apply(value);
    hits.push(control.label);
  }
  return hits;
}

/** Add or replace the assignment for a target. */
export function learnBinding(
  song: Song,
  target: string,
  label: string,
  cc: number,
  channel: number,
): MidiLearnBinding {
  const binding: MidiLearnBinding = { cc, channel, target, label };
  song.midiLearn = [...(song.midiLearn ?? []).filter((b) => b.target !== target), binding];
  return binding;
}
