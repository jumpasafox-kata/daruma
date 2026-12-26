// Build the two keyboard maps (Mac and PC) that sit in Guide → Keymap and
// docs/KEYBOARD.md. Run with `bun run maps`; `--check` verifies the committed
// SVGs are current without rewriting them. The base note keys come from
// NOTE_KEYS in src/pattern.ts, so the maps cannot claim a key writes a degree
// that the pattern editor does not write.
import { mkdirSync, readFileSync, writeFileSync } from 'node:fs';
import { join } from 'node:path';
import { NOTE_KEYS } from '../src/pattern';

type Platform = 'mac' | 'pc';
type Tone = 'neutral' | 'note' | 'nav' | 'edit' | 'track' | 'global' | 'cmd' | 'alt' | 'shift' | 'fn';

const W = 1600;
const U = 70;
const GAP = 7;
const KH = 64;
const FH = 38;
const X0 = 58;
const KY = 136;
const keyW = (units: number): number => units * U - GAP;
const rowY = (row: number): number => (row === 0 ? KY : KY + FH + 8 + (row - 1) * (KH + 8));

const TONES: Record<Tone, { bg: string; line: string; label: string; sub: string }> = {
  neutral: { bg: '#1a222e', line: '#344152', label: '#cbd4e1', sub: '#7f8da0' },
  note: { bg: '#12322a', line: '#2e745b', label: '#a2f2d0', sub: '#6bc7a4' },
  nav: { bg: '#14293c', line: '#2f628c', label: '#bfe2ff', sub: '#7fb9e6' },
  edit: { bg: '#342817', line: '#7d5e2d', label: '#ffe0ab', sub: '#dfb271' },
  track: { bg: '#2b1f3a', line: '#684888', label: '#ebd2ff', sub: '#c59ee8' },
  global: { bg: '#361f1b', line: '#80463c', label: '#ffc1b4', sub: '#e79283' },
  cmd: { bg: '#2b2518', line: '#8d6a2f', label: '#ffd486', sub: '#c9a35d' },
  alt: { bg: '#16283a', line: '#3c79a8', label: '#9fd4ff', sub: '#7cb3dd' },
  shift: { bg: '#2a1f3a', line: '#7754a0', label: '#dcb6ff', sub: '#b592da' },
  fn: { bg: '#1a222e', line: '#3a485b', label: '#aeb9c8', sub: '#7f8da0' },
};

const FONT = "Inter, 'Segoe UI', system-ui, -apple-system, sans-serif";
const MONO = "ui-monospace, 'SF Mono', Menlo, Consolas, monospace";

interface KeySpec {
  label: string;
  sub?: string;
  units?: number;
  tone?: Tone;
  small?: boolean;
  blank?: boolean;
  arrow?: string;
}

interface MapCardRow {
  keys: string;
  action: string;
}

interface MapCard {
  title: string;
  tone: Tone;
  rows: MapCardRow[];
}

function xml(s: string): string {
  return s.replace(/&/g, '&amp;').replace(/</g, '&lt;').replace(/>/g, '&gt;');
}

function noteKey(label: string, units = 1): KeySpec {
  if (label === '0') return { label, sub: 'cut', units, tone: 'note' };
  if (label === '1') return { label, sub: 'off', units, tone: 'note' };
  const off = NOTE_KEYS[label.toLowerCase()];
  if (off !== undefined) return { label, sub: `note ${off}`, units, tone: 'note' };
  return { label, units };
}

function modifier(label: string, sub: string, tone: Tone, units = 1, small = true): KeySpec {
  return { label, sub, tone, units, small };
}

function drawKey(x: number, y: number, w: number, h: number, spec: KeySpec): string {
  const t = TONES[spec.tone ?? 'neutral'];
  const out: string[] = [];
  // A two-pixel dark foot gives the keycap a little depth without a blur.
  out.push(`<rect x="${x}" y="${y + 2}" width="${w}" height="${h}" rx="6" fill="#070a0f"/>`);
  out.push(`<rect x="${x}" y="${y}" width="${w}" height="${h}" rx="6" fill="${t.bg}" stroke="${t.line}" stroke-width="1.25"/>`);
  if (spec.arrow) {
    out.push(`<text x="${x + w / 2}" y="${y + h / 2 + 7}" text-anchor="middle" font-family="${FONT}" font-size="22" font-weight="600" fill="${t.label}">${xml(spec.arrow)}</text>`);
    return out.join('\n');
  }
  const label = spec.label ?? '';
  if (spec.blank) return out.join('\n');
  const pad = w >= 90 ? 11 : 9;
  const long = label.length > 1;
  const size = spec.small || long ? (label.length > 7 ? 10.5 : label.length > 4 ? 12 : 13.5) : 21;
  const baseY = h <= 40 ? y + 15 : long ? y + 23 : y + 24;
  const weight = long ? 600 : 700;
  out.push(`<text x="${x + pad}" y="${baseY}" font-family="${FONT}" font-size="${size}" font-weight="${weight}" fill="${t.label}">${xml(label)}</text>`);
  if (spec.sub && h > 40) {
    const subSize = spec.sub.length > 11 ? 9 : spec.sub.length > 8 ? 9.5 : 10.5;
    out.push(`<text x="${x + pad}" y="${y + h - 10}" font-family="${FONT}" font-size="${subSize}" font-weight="500" fill="${t.sub}">${xml(spec.sub)}</text>`);
  }
  if (spec.sub && h <= 40) {
    out.push(`<text x="${x + pad}" y="${y + h - 7}" font-family="${FONT}" font-size="9" font-weight="500" fill="${t.sub}">${xml(spec.sub)}</text>`);
  }
  return out.join('\n');
}

/** Draw one row of keys starting at x; returns the x just past the last key. */
function drawRow(xStart: number, row: number, items: KeySpec[]): number {
  let x = xStart;
  const y = rowY(row);
  const h = row === 0 ? FH : KH;
  for (const item of items) {
    const units = item.units ?? 1;
    const w = keyW(units);
    out.push(drawKey(x, y, w, h, item));
    x += units * U;
  }
  return x;
}

function arrowsMac(x: number, y: number): void {
  // Mac arrow keys are half-height in an inverted T at the right of the bottom row.
  const w = keyW(1);
  const h = 27;
  out.push(drawKey(x + U, y + 4, w, h, { label: '', arrow: '↑', tone: 'nav' }));
  out.push(drawKey(x, y + 34, w, h, { label: '', arrow: '←', tone: 'nav' }));
  out.push(drawKey(x + U, y + 34, w, h, { label: '', arrow: '↓', tone: 'nav' }));
  out.push(drawKey(x + 2 * U, y + 34, w, h, { label: '', arrow: '→', tone: 'nav' }));
}

function arrowsPc(x: number, row: number): void {
  const w = keyW(1);
  out.push(drawKey(x + U, rowY(row), w, KH, { label: '', arrow: '↑', tone: 'nav' }));
  out.push(drawKey(x, rowY(row + 1), w, KH, { label: '', arrow: '←', tone: 'nav' }));
  out.push(drawKey(x + U, rowY(row + 1), w, KH, { label: '', arrow: '↓', tone: 'nav' }));
  out.push(drawKey(x + 2 * U, rowY(row + 1), w, KH, { label: '', arrow: '→', tone: 'nav' }));
}

const functionKeys = (platform: Platform): KeySpec[] => {
  const keys: KeySpec[] = [];
  if (platform === 'mac') {
    keys.push({ label: 'esc', sub: 'stop', tone: 'global', units: 1.25, small: true });
    for (let i = 1; i <= 12; i++) {
      keys.push({ label: `F${i}`, sub: i === 1 ? 'guide' : undefined, tone: i === 1 ? 'global' : 'neutral', small: true });
    }
    keys.push({ label: '', units: 1.25, blank: true });
    return keys;
  }
  keys.push({ label: 'esc', sub: 'stop', tone: 'global', small: true });
  for (let i = 1; i <= 12; i++) {
    keys.push({ label: `F${i}`, sub: i === 1 ? 'guide' : undefined, tone: i === 1 ? 'global' : 'neutral', small: true });
    if (i === 4 || i === 8) keys.push({ label: '', units: 0.25, blank: true });
  }
  return keys;
};

function numberRow(platform: Platform): KeySpec[] {
  const keys: KeySpec[] = [{ label: platform === 'mac' ? '`' : '~' }];
  for (const ch of ['1', '2', '3', '4', '5', '6', '7', '8', '9', '0', '-', '=']) keys.push(noteKey(ch));
  keys.push(
    platform === 'mac'
      ? { label: 'delete', sub: 'clear field', units: 1.5, tone: 'edit', small: true }
      : { label: 'backspace', sub: 'clear field', units: 2, tone: 'edit', small: true },
  );
  return keys;
}

function qRow(platform: Platform): KeySpec[] {
  const keys: KeySpec[] = [{ label: 'tab', sub: 'next track', units: 1.5, tone: 'nav', small: true }];
  for (const ch of ['Q', 'W', 'E', 'R', 'T', 'Y', 'U', 'I', 'O', 'P']) keys.push(noteKey(ch));
  keys.push({ label: '[' }, { label: ']' });
  keys.push({ label: '\\', units: platform === 'mac' ? 1 : 1.5 });
  return keys;
}

function homeRow(platform: Platform): KeySpec[] {
  const keys: KeySpec[] = [{ label: 'caps', units: 1.75, small: true }];
  for (const ch of ['A', 'S', 'D', 'F', 'G', 'H', 'J', 'K', 'L', ';', "'"]) {
    keys.push(NOTE_KEYS[ch.toLowerCase()] !== undefined ? noteKey(ch) : { label: ch });
  }
  keys.push(platform === 'mac'
    ? { label: 'return', sub: 'next row', units: 1.75, tone: 'nav', small: true }
    : { label: 'enter', sub: 'next row', units: 2.25, tone: 'nav', small: true });
  return keys;
}

function bottomLetterRow(platform: Platform): KeySpec[] {
  const keys: KeySpec[] = [{ label: 'shift', sub: 'selection', units: 2.25, tone: 'shift', small: true }];
  for (const ch of ['Z', 'X', 'C', 'V', 'B', 'N', 'M']) keys.push(noteKey(ch));
  keys.push({ label: ',' }, { label: '.' }, { label: '/', sub: '? key help', tone: 'global' });
  keys.push({ label: 'shift', sub: 'selection', units: platform === 'mac' ? 2.25 : 2.75, tone: 'shift', small: true });
  return keys;
}

function bottomMods(platform: Platform): KeySpec[] {
  if (platform === 'mac') {
    return [
      modifier('fn', 'laptop', 'fn'),
      modifier('⌃', 'control', 'fn'),
      modifier('⌥', 'option', 'alt'),
      modifier('⌘', 'command', 'cmd', 1.25),
      { label: 'space', sub: 'play / stop', units: 5, tone: 'global', small: true },
      modifier('⌘', 'command', 'cmd', 1.25),
      modifier('⌥', 'option', 'alt'),
    ];
  }
  return [
    modifier('Ctrl', 'edit', 'cmd', 1.25),
    modifier('Win', 'os', 'neutral', 1.25),
    modifier('Alt', 'blocks', 'alt', 1.25),
    { label: 'space', sub: 'play / stop', units: 6.25, tone: 'global', small: true },
    modifier('Alt', 'blocks', 'alt', 1.25),
    modifier('Fn', '', 'neutral', 1.25),
    modifier('Menu', '', 'neutral', 1.25),
    modifier('Ctrl', 'edit', 'cmd', 1.25),
  ];
}

function drawKeyboard(platform: Platform): string {
  const parts: string[] = [];
  drawRow(X0, 0, functionKeys(platform));
  drawRow(X0, 1, numberRow(platform));
  drawRow(X0, 2, qRow(platform));
  drawRow(X0, 3, homeRow(platform));
  drawRow(X0, 4, bottomLetterRow(platform));
  const afterMods = drawRow(X0, 5, bottomMods(platform));
  if (platform === 'mac') {
    arrowsMac(afterMods, rowY(5));
  } else {
    const navX = X0 + 15 * U + 12;
    const w = keyW(1);
    const y1 = rowY(1);
    const y2 = rowY(2);
    parts.push(drawKey(navX, y1, w, KH, { label: 'insert', small: true }));
    parts.push(drawKey(navX + U, y1, w, KH, { label: 'home', sub: 'first row', tone: 'nav', small: true }));
    parts.push(drawKey(navX + 2 * U, y1, w, KH, { label: 'pgup', sub: '-16 rows', tone: 'nav', small: true }));
    parts.push(drawKey(navX, y2, w, KH, { label: 'delete', sub: 'clear field', tone: 'edit', small: true }));
    parts.push(drawKey(navX + U, y2, w, KH, { label: 'end', sub: 'last row', tone: 'nav', small: true }));
    parts.push(drawKey(navX + 2 * U, y2, w, KH, { label: 'pgdn', sub: '+16 rows', tone: 'nav', small: true }));
    arrowsPc(navX, 4);
  }
  return parts.join('\n');
}

function sidePanel(platform: Platform): string {
  const mac = platform === 'mac';
  const x = mac ? 1088 : 1338;
  const w = mac ? 466 : 216;
  const y = 134;
  const h = 400;
  const out: string[] = [];
  out.push(`<rect x="${x}" y="${y}" width="${w}" height="${h}" rx="8" fill="#0f151e" stroke="#243040"/>`);
  out.push(`<text x="${x + 16}" y="${y + 25}" font-family="${FONT}" font-size="11" font-weight="700" letter-spacing="1.4" fill="#8b97a8">MODIFIER KEYS</text>`);
  const mods = mac
    ? [
        { chip: '⌘', name: 'Command', desc: 'edit, files, views', tone: 'cmd' as Tone },
        { chip: '⌥', name: 'Option', desc: 'rows, blocks, tracks', tone: 'alt' as Tone },
        { chip: '⇧', name: 'Shift', desc: 'extend the selection', tone: 'shift' as Tone },
        { chip: '⌃', name: 'Control', desc: 'not used by these keys', tone: 'fn' as Tone },
      ]
    : [
        { chip: 'Ctrl', name: 'Control', desc: 'edit, files, views', tone: 'cmd' as Tone },
        { chip: 'Alt', name: 'Alt', desc: 'rows, blocks, tracks', tone: 'alt' as Tone },
        { chip: 'Shift', name: 'Shift', desc: 'extend the selection', tone: 'shift' as Tone },
        { chip: 'Win', name: 'Windows', desc: 'not used by these keys', tone: 'fn' as Tone },
      ];
  let my = y + 40;
  for (const m of mods) {
    const t = TONES[m.tone];
    const chipW = m.chip.length > 1 ? 46 : 30;
    out.push(`<rect x="${x + 16}" y="${my}" width="${chipW}" height="22" rx="4" fill="${t.bg}" stroke="${t.line}"/>`);
    out.push(`<text x="${x + 16 + chipW / 2}" y="${my + 15}" text-anchor="middle" font-family="${FONT}" font-size="11.5" font-weight="700" fill="${t.label}">${xml(m.chip)}</text>`);
    out.push(`<text x="${x + 16 + chipW + 9}" y="${my + 11}" font-family="${FONT}" font-size="12.5" font-weight="600" fill="#e8edf4">${xml(m.name)}</text>`);
    out.push(`<text x="${x + 16 + chipW + 9}" y="${my + 25}" font-family="${FONT}" font-size="11" fill="#8895a7">${xml(m.desc)}</text>`);
    my += 35;
  }
  out.push(`<line x1="${x + 16}" y1="${y + 188}" x2="${x + w - 16}" y2="${y + 188}" stroke="#243040"/>`);
  out.push(`<text x="${x + 16}" y="${y + 210}" font-family="${FONT}" font-size="11" font-weight="700" letter-spacing="1.4" fill="#8b97a8">${mac ? 'ON A MAC' : 'ON A PC'}</text>`);
  const lines = mac
    ? [
        'Fn+← / Fn+→   Home / End',
        'Fn+↑ / Fn+↓   PgUp / PgDn',
        'Fn+⌫   forward Delete',
        'No Insert key: Alt+Enter inserts a row.',
        '⌘ = Ctrl · ⌥ = Alt on a PC.',
      ]
    : [
        'Home/End/PgUp/PgDn: own keys.',
        'Backspace/Delete: clear field.',
        'Arrows move; Tab changes track.',
        'Ctrl = ⌘ · Alt = ⌥ on a Mac.',
        'No Fn needed for these keys.',
      ];
  lines.forEach((line, i) => {
    out.push(`<text x="${x + 16}" y="${y + 235 + i * 22}" font-family="${FONT}" font-size="${mac ? 12 : 11.5}" fill="#b9c4d3">${xml(line)}</text>`);
  });
  return out.join('\n');
}

function legendChips(): string {
  const items: Array<{ label: string; tone: Tone }> = [
    { label: 'Write note', tone: 'note' },
    { label: 'Navigate', tone: 'nav' },
    { label: 'Edit / clipboard', tone: 'edit' },
    { label: 'Track / mix', tone: 'track' },
    { label: 'Global / transport', tone: 'global' },
  ];
  const out: string[] = [];
  let x = X0 + 4;
  const y = 563;
  for (const item of items) {
    const t = TONES[item.tone];
    out.push(`<rect x="${x}" y="${y}" width="11" height="11" rx="2.5" fill="${t.bg}" stroke="${t.line}"/>`);
    out.push(`<text x="${x + 17}" y="${y + 10}" font-family="${FONT}" font-size="11.5" fill="#93a0b2">${xml(item.label)}</text>`);
    x += 17 + item.label.length * 6.4 + 24;
  }
  out.push(`<text x="${W - 52}" y="${y + 10}" text-anchor="end" font-family="${FONT}" font-size="11" fill="#66758a">Base actions on the keys · combinations on the cards below</text>`);
  return out.join('\n');
}

function cardsFor(platform: Platform): MapCard[] {
  const mac = platform === 'mac';
  const C = mac
    ? {
        copy: '⌘C', cut: '⌘X', paste: '⌘V', dup: '⌘D', all: '⌘A',
        undo: '⌘Z / ⇧⌘Z', save: '⌘S / ⇧⌘S', open: '⌘O / ⌘P', prefs: '⌘,',
        step: '⌥. / ⌥,', cutOff: '0 / 1', lower: 'Z–M', upper: 'Q–U, 2 3 5 6 7', delField: 'Delete / ⌫',
        insert: '⌥↩', insertAll: '⇧⌥↩', delRow: '⌥⌫', delRowAll: '⇧⌥⌫',
        transpose: '⌥↑ / ⌥↓', period: '⇧⌥↑ / ⇧⌥↓', interp: '⌥I', scale: '⌥[ / ⌥]', ops: '⌥⇧R/I/G/H',
        extend: 'Shift+arrows', cols: '⌥⇧→ / ⌥⇧←', mute: '⌥⇧M / ⌥⇧S', selTrack: '⌥⇧T', selRow: '⌥⇧L',
        deselect: '⌥⇧A', tab: 'Tab / ⇧Tab', extendEnds: '⇧Home / ⇧End',
        views: '⌘1 / ⌘2 / ⌘3', chord: '⌘K', spiral: '⌘J', scroll: '⌥P', focus: '⌥F',
        varr: '⌘⌥V', mod: '⌘⌥M', gen: '⌘E / ⌘G',
        patNew: '⌥⇧N', patDupe: '⌥⇧D', orderAdd: '⌥⇧O', orderDel: '⌥⇧X', orderStep: '⌥Fn+↑ / ⌥Fn+↓',
        move: '← ↑ ↓ →', page: 'Fn+↑ / Fn+↓', ends: 'Fn+← / Fn+→', advance: '↩', play: 'Space', esc: 'Esc', guide: 'F1', help: '?',
      }
    : {
        copy: 'Ctrl+C', cut: 'Ctrl+X', paste: 'Ctrl+V', dup: 'Ctrl+D', all: 'Ctrl+A',
        undo: 'Ctrl+Z / Ctrl+Shift+Z', save: 'Ctrl+S / Ctrl+Shift+S', open: 'Ctrl+O / Ctrl+P', prefs: 'Ctrl+,',
        step: 'Alt+. / Alt+,', cutOff: '0 / 1', lower: 'Z–M', upper: 'Q–U, 2 3 5 6 7', delField: 'Delete / Backspace',
        insert: 'Alt+Enter', insertAll: 'Alt+Shift+Enter', delRow: 'Alt+Backspace', delRowAll: 'Alt+Shift+Backspace',
        transpose: 'Alt+↑ / Alt+↓', period: 'Alt+Shift+↑ / ↓', interp: 'Alt+I', scale: 'Alt+[ / Alt+]', ops: 'Alt+Shift+R/I/G/H',
        extend: 'Shift+arrows', cols: 'Alt+Shift+→ / ←', mute: 'Alt+Shift+M / S', selTrack: 'Alt+Shift+T', selRow: 'Alt+Shift+L',
        deselect: 'Alt+Shift+A', tab: 'Tab / Shift+Tab', extendEnds: 'Shift+Home / End',
        views: 'Ctrl+1 / 2 / 3', chord: 'Ctrl+K', spiral: 'Ctrl+J', scroll: 'Alt+P', focus: 'Alt+F',
        varr: 'Ctrl+Alt+V', mod: 'Ctrl+Alt+M', gen: 'Ctrl+E / Ctrl+G',
        patNew: 'Alt+Shift+N', patDupe: 'Alt+Shift+D', orderAdd: 'Alt+Shift+O', orderDel: 'Alt+Shift+X', orderStep: 'Alt+PgUp / Alt+PgDn',
        move: '← ↑ ↓ →', page: 'PgUp / PgDn', ends: 'Home / End', advance: 'Enter', play: 'Space', esc: 'Esc', guide: 'F1', help: '?',
      };
  return [
    {
      title: 'EDIT & CLIPBOARD',
      tone: 'edit',
      rows: [
        { keys: `${C.copy} / ${C.cut} / ${C.paste}`, action: 'Copy / cut / paste cells' },
        { keys: C.dup, action: 'Duplicate cell / block below (overwrites)' },
        { keys: C.all, action: 'Select whole pattern' },
        { keys: C.undo, action: 'Undo / redo' },
        { keys: C.save, action: 'Save / Save as' },
        { keys: C.open, action: 'Open project / plugin browser' },
        { keys: C.prefs, action: 'Preferences' },
      ],
    },
    {
      title: 'STEP & WRITE',
      tone: 'note',
      rows: [
        { keys: C.step, action: 'Edit step up / down (0–16)' },
        { keys: C.cutOff, action: 'Note cut / note off' },
        { keys: C.lower, action: 'Write notes 0–11' },
        { keys: C.upper, action: 'Write notes 12–23' },
        { keys: C.delField, action: 'Clear cursor field' },
        { keys: C.help, action: 'Open key reference' },
        { keys: 'Alt+R', action: 'Arm automation recording' },
      ],
    },
    {
      title: 'ROWS & BLOCKS',
      tone: 'alt',
      rows: [
        { keys: C.insert, action: 'Insert row on cursor track' },
        { keys: C.insertAll, action: 'Insert row on all tracks' },
        { keys: C.delRow, action: 'Delete row on cursor track' },
        { keys: C.delRowAll, action: 'Delete row on all tracks' },
        { keys: C.transpose, action: 'Transpose block ±1 degree' },
        { keys: C.period, action: 'Transpose block ±1 period' },
        { keys: C.interp, action: 'Interpolate volume / FX' },
        { keys: C.scale, action: 'Shrink / expand block' },
        { keys: C.ops, action: 'Reverse · invert · glissando · humanize' },
        { keys: C.extend, action: 'Extend block selection' },
      ],
    },
    {
      title: 'TRACKS & SELECTION',
      tone: 'track',
      rows: [
        { keys: C.cols, action: 'Add / remove note column (voice)' },
        { keys: C.mute, action: 'Mute / solo cursor track' },
        { keys: C.selTrack, action: 'Select whole cursor track' },
        { keys: C.selRow, action: 'Select whole cursor row (line)' },
        { keys: C.deselect, action: 'Collapse selection to cursor' },
        { keys: C.tab, action: 'Next / previous track' },
        { keys: C.extendEnds, action: 'Extend selection to first / last row' },
      ],
    },
    {
      title: 'VIEWS & TOOLS',
      tone: 'global',
      rows: [
        { keys: C.views, action: 'Pattern / arranger / piano scroll' },
        { keys: C.chord, action: 'Chordomat' },
        { keys: C.spiral, action: 'Snail Keys' },
        { keys: C.scroll, action: 'Piano scroll on / off' },
        { keys: C.focus, action: 'Tracker focus (hide side rails)' },
        { keys: C.varr, action: 'Vertical arranger' },
        { keys: C.mod, action: 'Modulation matrix' },
        { keys: C.gen, action: 'Euclid / PolyMetatron generator' },
        { keys: 'Shift+/', action: 'Open key reference (?)' },
        { keys: 'F1', action: 'Open the Guide' },
      ],
    },
    {
      title: 'CURSOR & TRANSPORT',
      tone: 'nav',
      rows: [
        { keys: C.move, action: 'Move row and track' },
        { keys: C.page, action: 'Move 16 rows' },
        { keys: C.ends, action: 'First / last row' },
        { keys: C.advance, action: 'Advance by edit step' },
        { keys: C.play, action: 'Play / stop' },
        { keys: C.esc, action: 'Stop or close sheet' },
        { keys: C.guide, action: 'Guide (workflow · manual · keymap)' },
      ],
    },
    {
      title: 'PATTERNS & ORDER',
      tone: 'global',
      rows: [
        { keys: `${C.patNew} / ${C.patDupe}`, action: 'New pattern / duplicate current pattern' },
        { keys: `${C.orderAdd} / ${C.orderDel}`, action: 'Add to order / remove selected order slot' },
        { keys: C.orderStep, action: 'Previous / next order slot (wraps)' },
      ],
    },
  ];
}

let out: string[] = [];

function drawCard(x: number, y: number, w: number, card: MapCard): number {
  const rowH = 25;
  const h = 56 + card.rows.length * rowH;
  const t = TONES[card.tone];
  out.push(`<rect x="${x}" y="${y}" width="${w}" height="${h}" rx="8" fill="#111821" stroke="#222e3d"/>`);
  out.push(`<circle cx="${x + 19}" cy="${y + 21}" r="4" fill="${t.label}"/>`);
  out.push(`<text x="${x + 31}" y="${y + 25}" font-family="${FONT}" font-size="11.5" font-weight="700" letter-spacing="1.4" fill="${t.label}">${xml(card.title)}</text>`);
  out.push(`<line x1="${x + 16}" y1="${y + 35}" x2="${x + w - 16}" y2="${y + 35}" stroke="#1f2a38"/>`);
  card.rows.forEach((row, i) => {
    const by = y + 56 + i * rowH;
    const keySize = row.keys.length > 20 ? 10.5 : row.keys.length > 15 ? 11.3 : 12.3;
    out.push(`<text x="${x + 16}" y="${by}" font-family="${MONO}" font-size="${keySize}" font-weight="600" fill="${t.label}">${xml(row.keys)}</text>`);
    out.push(`<text x="${x + 186}" y="${by}" font-family="${FONT}" font-size="13" fill="#dbe2ec">${xml(row.action)}</text>`);
    if (i < card.rows.length - 1) {
      out.push(`<line x1="${x + 16}" y1="${by + 8}" x2="${x + w - 16}" y2="${by + 8}" stroke="#1a2431"/>`);
    }
  });
  return h;
}

function buildMap(platform: Platform): string {
  out = [];
  const mac = platform === 'mac';
  const height = 1320;
  out.push(`<svg xmlns="http://www.w3.org/2000/svg" viewBox="0 0 ${W} ${height}" width="${W}" height="${height}" role="img" aria-labelledby="title desc">`);
  out.push(`<title id="title">Daruma ${mac ? 'Mac' : 'PC'} keyboard map</title>`);
  out.push(`<desc id="desc">Pattern editor keys, hotkeys and key combinations on a ${mac ? 'Mac' : 'PC'} keyboard.</desc>`);
  out.push('<defs>');
  out.push('<linearGradient id="bg" x1="0" y1="0" x2="0" y2="1"><stop offset="0" stop-color="#0b1016"/><stop offset="1" stop-color="#0e141d"/></linearGradient>');
  out.push('</defs>');
  out.push(`<rect width="${W}" height="${height}" fill="url(#bg)"/>`);
  // Header
  out.push(`<rect x="44" y="34" width="4" height="46" rx="2" fill="${TONES.note.label}"/>`);
  out.push(`<text x="62" y="58" font-family="${FONT}" font-size="30" font-weight="700" letter-spacing="0.8" fill="#eef2f7">DARUMA · ${mac ? 'MAC' : 'PC'} KEYBOARD MAP</text>`);
  out.push(`<text x="62" y="81" font-family="${FONT}" font-size="14.5" fill="#8e9caf">Pattern editor · keys, hotkeys and combinations · ${mac ? 'Apple keyboard layout' : 'Windows / Linux keyboard layout'}</text>`);
  out.push(`<rect x="${W - 44 - 144}" y="35" width="144" height="32" rx="16" fill="#131b26" stroke="#2b394b"/>`);
  out.push(`<text x="${W - 44 - 72}" y="56" text-anchor="middle" font-family="${FONT}" font-size="11.5" font-weight="700" letter-spacing="1.3" fill="${mac ? TONES.cmd.label : TONES.cmd.label}">${mac ? 'MAC LAYOUT' : 'PC LAYOUT'}</text>`);

  // Keyboard panel
  out.push(`<rect x="36" y="110" width="${W - 72}" height="482" rx="10" fill="#10161f" stroke="#243040"/>`);
  out.push(drawKeyboard(platform));
  out.push(sidePanel(platform));
  out.push(legendChips());

  // Legend cards in three columns.
  const cards = cardsFor(platform);
  const cols: MapCard[][] = [
    [cards[0]!, cards[1]!, cards[6]!],
    [cards[2]!, cards[3]!],
    [cards[4]!, cards[5]!],
  ];
  const colX = [44, 554, 1064];
  const colW = 492;
  cols.forEach((col, ci) => {
    let y = 620;
    col.forEach((card, index) => {
      y += drawCard(colX[ci]!, y, colW, card) + (index < col.length - 1 ? 14 : 0);
    });
  });
  out.push(`<line x1="44" y1="${height - 40}" x2="${W - 44}" y2="${height - 40}" stroke="#1f2a38"/>`);
  out.push(`<text x="44" y="${height - 19}" font-family="${FONT}" font-size="11.5" fill="#66758a">Daruma · ${mac ? 'Mac' : 'PC'} keyboard map · generated by scripts/keyboard-maps.ts</text>`);
  out.push(`<text x="${W - 44}" y="${height - 19}" text-anchor="end" font-family="${FONT}" font-size="11.5" fill="#66758a">Guide → Keymap · docs/KEYBOARD.md · docs/KEYMAP.md</text>`);
  out.push('</svg>');
  return out.join('\n') + '\n';
}

const root = process.cwd();
const publicDir = join(root, 'public');
mkdirSync(publicDir, { recursive: true });
const files: Array<[string, string]> = [
  ['keyboard-map-mac.svg', buildMap('mac')],
  ['keyboard-map-pc.svg', buildMap('pc')],
];
const check = process.argv.includes('--check');
let stale = false;
for (const [name, body] of files) {
  const path = join(publicDir, name);
  if (check) {
    let old = '';
    try {
      old = readFileSync(path, 'utf8');
    } catch {
      old = '';
    }
    if (old !== body) {
      stale = true;
      console.error(`stale: ${path} — run bun run maps`);
    } else {
      console.log(`ok: ${path} · ${body.length} bytes`);
    }
  } else {
    writeFileSync(path, body, 'utf8');
    console.log(`${path} · ${body.length} bytes`);
  }
}
if (check && stale) process.exit(1);
