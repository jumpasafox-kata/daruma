// Keyboard-editing checks for the pattern grid: the row, column, duplicate,
// cut, selection, mix and edit-step shortcuts, plus the maps built from the
// same key set. Run with `bun run check:keymap`.
import { readFileSync } from 'node:fs';
import { PatternView } from '../src/pattern';
import { MAX_VOICES, blankSong, makePattern, trackVoices, type Pattern, type Song } from '../src/song';

let failed = 0;
function check(name: string, ok: boolean): void {
  if (ok) return;
  failed += 1;
  console.error(`keymap: ${name}`);
}

interface SelectionRect {
  r0: number;
  r1: number;
  t0: number;
  t1: number;
}
interface Cursor {
  row: number;
  track: number;
  col: number;
}
interface Point {
  row: number;
  track: number;
}
interface Harness {
  view: PatternView;
  song: Song;
  pat: Pattern;
  status: string[];
  edited: number;
  step: number;
  fxPicked: Point[];
}

function makeView(pat: Pattern, configure?: (song: Song) => void): Harness {
  const song = blankSong();
  song.patterns = [pat];
  configure?.(song);
  const status: string[] = [];
  const fxPicked: Point[] = [];
  let edited = 0;
  const host = {
    song,
    patternIndex: 0,
    octave: 4,
    step: 1,
    currentInstrument: 0,
    notation: 'names',
    notations: ['names'],
    chord: null,
    chordWrite: { length: 'auto' },
    autoTarget: null,
    onAutomationChanged: () => {},
    onStatus: (msg: string) => status.push(msg),
    onEdited: () => {
      edited += 1;
    },
    onCursor: () => {},
    onFxPicker: (row: number, track: number) => {
      fxPicked.push({ row, track });
    },
    onTrackVoices: (track: number, voices: number) => {
      song.tracks[track]!.voices = voices;
    },
    setStep: (next: number) => {
      host.step = next;
    },
  };
  const view = Object.assign(Object.create(PatternView.prototype) as PatternView, {
    host,
    cursor: { row: 0, track: 0, col: 0 },
    anchor: { row: 0, track: 0 },
    clipboard: null,
    draw: () => {},
    ensureVisible: () => {},
    refreshHeads: () => {},
  });
  return {
    view,
    song,
    pat,
    status,
    fxPicked,
    get edited() {
      return edited;
    },
    get step() {
      return host.step;
    },
  };
}

function handle(h: Harness, init: { key: string; code?: string; altKey?: boolean; shiftKey?: boolean; metaKey?: boolean; ctrlKey?: boolean }): boolean {
  return (h.view as unknown as { handleKey(e: unknown): boolean }).handleKey({
    key: init.key,
    code: init.code ?? '',
    altKey: Boolean(init.altKey),
    shiftKey: Boolean(init.shiftKey),
    metaKey: Boolean(init.metaKey),
    ctrlKey: Boolean(init.ctrlKey),
  });
}
function cursorOf(h: Harness): Cursor {
  return (h.view as unknown as { cursor: Cursor }).cursor;
}
function setCursor(h: Harness, row: number, track: number, col = 0): void {
  cursorOf(h).row = row;
  cursorOf(h).track = track;
  cursorOf(h).col = col;
}
function setAnchor(h: Harness, row: number, track: number): void {
  (h.view as unknown as { anchor: Point }).anchor = { row, track };
}
function selectionOf(h: Harness): SelectionRect {
  return (h.view as unknown as { selection(): SelectionRect }).selection();
}
function put(pat: Pattern, row: number, track: number, note: number, vol = 40): void {
  pat.rows[row]![track] = { note, inst: 0, vol, fx: null };
}
function rowNotes(pat: Pattern, track: number): Array<number | null> {
  return pat.rows.map((row) => row[track]!.note);
}

// Row insertion and deletion: current track and all tracks keep the length.
{
  const pat = makePattern(2, 4, 'rows-track');
  [10, 11, 12, 13].forEach((note, r) => put(pat, r, 0, note));
  put(pat, 0, 1, 60);
  put(pat, 3, 1, 61);
  const h = makeView(pat);
  setCursor(h, 1, 0);
  check('Alt+Enter is handled', handle(h, { key: 'Enter', code: 'Enter', altKey: true }));
  check('insert row starts empty at the cursor', JSON.stringify(rowNotes(pat, 0)) === '[10,null,11,12]');
  check('insert row leaves the other track alone', JSON.stringify(rowNotes(pat, 1)) === '[60,null,null,61]');
  check('insert row keeps the pattern length', pat.lines === 4 && pat.rows.length === 4);
  check('insert row commits an edit', h.edited > 0);

  const back = makeView(pat);
  setCursor(back, 1, 0);
  check('Alt+Backspace is handled', handle(back, { key: 'Backspace', code: 'Backspace', altKey: true }));
  check('delete track pulls its column up', JSON.stringify(rowNotes(pat, 0)) === '[10,11,12,null]');
  check('delete track leaves the other column', JSON.stringify(rowNotes(pat, 1)) === '[60,null,null,61]');
}

{
  const pat = makePattern(2, 4, 'rows-all');
  [10, 11, 12, 13].forEach((note, r) => put(pat, r, 0, note));
  put(pat, 2, 1, 61);
  const h = makeView(pat);
  setCursor(h, 1, 0);
  check('Alt+Shift+Enter is handled', handle(h, { key: 'Enter', code: 'Enter', altKey: true, shiftKey: true }));
  check('insert all blanks both tracks on the cursor row', JSON.stringify(rowNotes(pat, 0)) === '[10,null,11,12]' && JSON.stringify(rowNotes(pat, 1)) === '[null,null,null,61]');
  check('insert all shifts track 1 down too', pat.rows[3]![1]!.note === 61);

  check('Alt+Shift+Backspace is handled', handle(h, { key: 'Backspace', code: 'Backspace', altKey: true, shiftKey: true }));
  check('delete all pulls track 0 up', JSON.stringify(rowNotes(pat, 0)) === '[10,11,12,null]');
  check('delete all pulls track 1 up', pat.rows[2]![1]!.note === 61 && pat.rows[3]![1]!.note === null);
}

// Duplicate: one cell follows the edit step; a multi-cell block goes below.
{
  const pat = makePattern(1, 6, 'duplicate');
  put(pat, 0, 0, 7, 33);
  const h = makeView(pat);
  check('Cmd+D is handled', handle(h, { key: 'd', code: 'KeyD', metaKey: true }));
  check('duplicate copies the whole cell', pat.rows[1]![0]!.note === 7 && pat.rows[1]![0]!.vol === 33);
  check('duplicate follows the copy', cursorOf(h).row === 1);
  pat.rows[1]![0]!.note = 9;
  check('Alt+. raises the edit step', handle(h, { key: '>', code: 'Period', altKey: true }) && h.step === 2);
  check('second duplicate lands two rows on', handle(h, { key: 'd', code: 'KeyD', ctrlKey: true }) && pat.rows[3]![0]!.note === 9);
  const edge = makePattern(1, 1, 'dupe-end');
  put(edge, 0, 0, 7);
  const eh = makeView(edge);
  handle(eh, { key: 'd', code: 'KeyD', metaKey: true });
  check('duplicate at the last row is a no-op', edge.rows[0]![0]!.note === 7 && cursorOf(eh).row === 0 && eh.status.some((s) => s.includes('no room')));
}
{
  const block = makePattern(2, 6, 'block');
  put(block, 0, 0, 1);
  put(block, 0, 1, 2);
  put(block, 1, 0, 3);
  put(block, 1, 1, 4);
  const b = makeView(block);
  setAnchor(b, 0, 0);
  setCursor(b, 1, 1);
  check('block duplicate is handled', handle(b, { key: 'd', code: 'KeyD', metaKey: true }));
  check('block duplicate sits below the block', block.rows[2]![0]!.note === 1 && block.rows[3]![1]!.note === 4);
  const sel = selectionOf(b);
  check('block copy becomes the selection', sel.r0 === 2 && sel.r1 === 3 && sel.t0 === 0 && sel.t1 === 1);
}
{
  const clip = makePattern(1, 5, 'dupe-clip');
  put(clip, 2, 0, 3);
  put(clip, 3, 0, 4);
  const ch = makeView(clip);
  setAnchor(ch, 2, 0);
  setCursor(ch, 3, 0);
  handle(ch, { key: 'd', code: 'KeyD', metaKey: true });
  check('block duplicate writes what fits', clip.rows[4]![0]!.note === 3);
  check('block duplicate reports clipped rows', ch.status.some((s) => s.includes('1 row(s) clipped')));
  const over = makePattern(1, 4, 'dupe-over');
  put(over, 0, 0, 5);
  put(over, 1, 0, 6);
  const oh = makeView(over);
  handle(oh, { key: 'd', code: 'KeyD', metaKey: true });
  check('cell duplicate reports overwrite', over.rows[1]![0]!.note === 5 && oh.status.some((s) => s.includes('overwrites')));
}

// Cut and paste: the selected cells move whole.
{
  const pat = makePattern(2, 4, 'cut');
  put(pat, 0, 0, 10);
  put(pat, 1, 1, 20);
  const h = makeView(pat);
  setAnchor(h, 0, 0);
  setCursor(h, 1, 1);
  check('Cmd+X is handled', handle(h, { key: 'x', code: 'KeyX', metaKey: true }));
  check('cut empties the selected cells', pat.rows[0]![0]!.note === null && pat.rows[1]![1]!.note === null);
  setAnchor(h, 2, 0);
  setCursor(h, 2, 0);
  check('Cmd+V is handled', handle(h, { key: 'v', code: 'KeyV', metaKey: true }));
  check('paste restores the cut cells', pat.rows[2]![0]!.note === 10 && pat.rows[3]![1]!.note === 20);
}
{
  const pat = makePattern(1, 2, 'cut-timing');
  pat.rows[0]![0] = { note: null, inst: null, vol: null, fx: null, len: 12 };
  const h = makeView(pat);
  check('Cmd+X cuts a timing-only cell', handle(h, { key: 'x', code: 'KeyX', metaKey: true }));
  check('timing-only cut is a real edit', pat.rows[0]![0]!.len === undefined && h.edited === 1 && h.status.some((s) => s.includes('Cut 1 cell')));
  const blank = makePattern(1, 2, 'cut-blank');
  const bh = makeView(blank);
  check('Cmd+X on an empty cell reports nothing', handle(bh, { key: 'x', code: 'KeyX', metaKey: true }) && bh.edited === 0 && bh.status.some((s) => s.includes('Nothing to cut')));
}

// Note columns, mute/solo, selection and edit step.
{
  const pat = makePattern(4, 8, 'tracks');
  const h = makeView(pat, (song) => {
    song.tracks = song.tracks.slice(0, 4);
  });
  const voices0 = trackVoices(h.song.tracks[0]!);
  check('Alt+Shift+Right adds a note column', handle(h, { key: 'ArrowRight', code: 'ArrowRight', altKey: true, shiftKey: true }) && trackVoices(h.song.tracks[0]!) === voices0 + 1);
  check('Alt+Shift+Left removes a note column', handle(h, { key: 'ArrowLeft', code: 'ArrowLeft', altKey: true, shiftKey: true }) && trackVoices(h.song.tracks[0]!) === voices0);
  for (let i = 0; i < 12; i++) handle(h, { key: 'ArrowRight', code: 'ArrowRight', altKey: true, shiftKey: true });
  check('note columns stop at eight', trackVoices(h.song.tracks[0]!) === MAX_VOICES);
  for (let i = 0; i < 12; i++) handle(h, { key: 'ArrowLeft', code: 'ArrowLeft', altKey: true, shiftKey: true });
  check('note columns stop at one', trackVoices(h.song.tracks[0]!) === 1);
  check('Alt+Shift+M toggles mute', handle(h, { key: 'm', code: 'KeyM', altKey: true, shiftKey: true }) && h.song.tracks[0]!.mute === true);
  check('Alt+Shift+M unmutes', handle(h, { key: 'm', code: 'KeyM', altKey: true, shiftKey: true }) && h.song.tracks[0]!.mute === false);
  check('Alt+Shift+S toggles solo', handle(h, { key: 's', code: 'KeyS', altKey: true, shiftKey: true }) && h.song.tracks[0]!.solo === true);

  handle(h, { key: 't', code: 'KeyT', altKey: true, shiftKey: true });
  let sel = selectionOf(h);
  check('Alt+Shift+T selects the cursor track', sel.r0 === 0 && sel.r1 === 7 && sel.t0 === 0 && sel.t1 === 0);
  setCursor(h, 3, 1);
  handle(h, { key: 'l', code: 'KeyL', altKey: true, shiftKey: true });
  sel = selectionOf(h);
  check('Alt+Shift+L selects the whole row', sel.r0 === 3 && sel.r1 === 3 && sel.t0 === 0 && sel.t1 === 3);
  handle(h, { key: 'a', code: 'KeyA', altKey: true, shiftKey: true });
  sel = selectionOf(h);
  check('Alt+Shift+A collapses the selection', sel.r0 === 3 && sel.r1 === 3 && sel.t0 === 3 && sel.t1 === 3);
  setAnchor(h, 4, 1);
  setCursor(h, 4, 1);
  check('Shift+Home extends to the first row', handle(h, { key: 'Home', code: 'Home', shiftKey: true }));
  sel = selectionOf(h);
  check('Shift+Home selects the range', cursorOf(h).row === 0 && sel.r0 === 0 && sel.r1 === 4 && sel.t0 === 1 && sel.t1 === 1);
  setAnchor(h, 2, 1);
  setCursor(h, 2, 1);
  check('Shift+End extends to the last row', handle(h, { key: 'End', code: 'End', shiftKey: true }));
  sel = selectionOf(h);
  check('Shift+End selects the range', cursorOf(h).row === 7 && sel.r0 === 2 && sel.r1 === 7 && sel.t0 === 1 && sel.t1 === 1);
  check('Alt+, lowers the edit step', handle(h, { key: ',', code: 'Comma', altKey: true }) && h.step === 0);
  check('edit step stops at zero', handle(h, { key: ',', code: 'Comma', altKey: true }) && h.step === 0);
}

// FX column typing, reserved codes and the double-click picker target.
{
  const pat = makePattern(1, 4, 'fx-typing');
  const h = makeView(pat);
  setCursor(h, 0, 0, 3);
  check('typing G in the FX column starts Low-pass', handle(h, { key: 'G', code: 'KeyG' }) && pat.rows[0]![0]!.fx?.cmd === 0x10 && pat.rows[0]![0]!.fx?.val === 0);
  handle(h, { key: '4', code: 'Digit4' });
  handle(h, { key: '0', code: 'Digit0' });
  check('the two hex digits fill the byte', pat.rows[0]![0]!.fx?.val === 0x40);
  check('a supported code does not report an unused effect', !h.status.some((s) => s.includes('Unused effect FX')));

  const kpat = makePattern(1, 2, 'fx-reserved');
  const kh = makeView(kpat);
  setCursor(kh, 0, 0, 3);
  check('reserved K is handled', handle(kh, { key: 'K', code: 'KeyK' }));
  check('reserved K is stored and commits an edit', kpat.rows[0]![0]!.fx?.cmd === 0x14 && kh.edited === 1);
  check('reserved K reports the unused effect status', kh.status.includes('Unused effect FX K'));
  handle(kh, { key: '4', code: 'Digit4' });
  handle(kh, { key: '0', code: 'Digit0' });
  check('reserved K still takes its hex byte', kpat.rows[0]![0]!.fx?.val === 0x40);

  const fpat = makePattern(1, 2, 'fx-hex');
  const fh = makeView(fpat);
  setCursor(fh, 0, 0, 3);
  handle(fh, { key: '1', code: 'Digit1' });
  handle(fh, { key: '2', code: 'Digit2' });
  handle(fh, { key: '0', code: 'Digit0' });
  check('existing hex FX typing is unchanged', fpat.rows[0]![0]!.fx?.cmd === 1 && fpat.rows[0]![0]!.fx?.val === 0x20);
}
{
  const pat = makePattern(1, 4, 'fx-dbl');
  const h = makeView(pat);
  const v = h.view as unknown as Record<string, unknown>;
  v.canvas = { getBoundingClientRect: () => ({ left: 0, top: 0, width: 500, height: 300 }) };
  v.numW = 0;
  v.chordW = 0;
  v.autoW = 0;
  v.noteW = 30;
  v.instW = 21;
  v.volW = 21;
  v.fxW = 28;
  v.trackW = 100;
  v.lineH = 19;
  v.scroll = 0;
  const dbl = (x: number, y: number): void =>
    (v.onDoubleClick as (e: unknown) => void).call(h.view, { clientX: x, clientY: y, preventDefault() {} });
  dbl(80, 5);
  check('double-clicking an FX cell calls the picker host', h.fxPicked.length === 1 && h.fxPicked[0]!.row === 0 && h.fxPicked[0]!.track === 0);
  check('double-clicking an FX cell puts the cursor in the FX column', cursorOf(h).row === 0 && cursorOf(h).track === 0 && cursorOf(h).col === 3);
  dbl(10, 5);
  check('double-clicking a note cell does not open the FX picker', h.fxPicked.length === 1);
  dbl(80, 19 * 2 + 5);
  check('double-clicking a lower FX cell targets that row', h.fxPicked.length === 2 && h.fxPicked[1]!.row === 2);
}

// The maps exist and list the new shortcuts the editor handles.
{
  const mac = readFileSync('public/keyboard-map-mac.svg', 'utf8');
  const pc = readFileSync('public/keyboard-map-pc.svg', 'utf8');
  for (const combo of ['Alt+Enter', 'Alt+Shift+Enter', 'Alt+Backspace', 'Alt+Shift+Backspace', 'Duplicate cell', 'Add / remove note column', 'Mute / solo cursor track', 'Edit step up / down', 'Alt+Shift+N', 'Alt+Shift+O', 'Alt+PgUp / Alt+PgDn', 'PATTERNS &amp; ORDER', 'note 0', 'note 23']) {
    check(`PC map lists "${combo}"`, pc.includes(combo));
  }
  for (const combo of ['⌥↩', '⇧⌥↩', '⌥⌫', '⇧⌥⌫', 'Duplicate cell', 'Add / remove note column', 'Mute / solo cursor track', 'Edit step up / down', '⌥⇧N', '⌥⇧O', '⌥Fn+↑ / ⌥Fn+↓', 'PATTERNS &amp; ORDER', 'note 0', 'note 23']) {
    check(`Mac map lists "${combo}"`, mac.includes(combo));
  }
}

if (failed > 0) {
  console.error(`keymap: ${failed} check(s) failed`);
  process.exit(1);
}
console.log('keymap: keyboard editing and maps ok');
