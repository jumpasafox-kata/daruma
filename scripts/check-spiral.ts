// Snail Keys held-chord checks: the held set writes as one chord cell, the
// readout matches Chordomat's shape rules and draws a signature, and the three
// window buttons keep their own icons and stay clickable in the desktop shell.
import { readFileSync } from 'node:fs';
import {
  CHORD_LENGTHS,
  DEFAULT_WRITE,
  heldChordReadout,
  noteLengthTicks,
  rowChord,
  rowSignature,
  writeChordDegrees,
} from '../src/chords';
import { makePattern } from '../src/song';
import { edoTuning } from '../src/tuning';

let failed = 0;
function check(name: string, ok: boolean): void {
  if (ok) return;
  failed += 1;
  console.error(`spiral: ${name}`);
}

const t12 = edoTuning(12);

// The held keys write as one sorted, deduplicated cell and keep the cell's
// instrument and volume. Voices cap at the passed limit; a single key clears
// the old chord; an empty set writes nothing.
const pat = makePattern(2, 4);
const row = pat.rows[0]!;
row[0] = { note: 7, inst: 3, vol: 20, fx: null };
const written = writeChordDegrees(
  row,
  0,
  [19, 12, 16, 12, -1, Number.NaN],
  1,
  8,
);
check('held keys collapse to unique sorted degrees', written === 3 && row[0]?.note === 12);
check('held keys keep every voice in one cell', row[0]?.chord?.join(',') === '16,19');
check('held keys keep an occupied cell instrument and volume', row[0]?.inst === 3 && row[0]?.vol === 20);
check('held keys clear an old voice span', row[0]?.voiceSpan === undefined);
check('a single held key writes one note', writeChordDegrees(row, 0, [21], 1, 8) === 1 && row[0]?.note === 21 && row[0]?.chord === undefined);
check(
  'held voices stop at the voice limit',
  writeChordDegrees(row, 0, [0, 1, 2, 3, 4, 5], 1, 4) === 4 &&
    row[0]?.note === 0 &&
    row[0]?.chord?.join(',') === '1,2,3',
);
check('an empty held set writes nothing', writeChordDegrees(row, 0, [], 1, 8) === 0);
const empty = makePattern(1, 2).rows[0]!;
writeChordDegrees(empty, 0, [5, 9], 2, 8);
check('a fresh cell takes the current instrument', empty[0]?.inst === 2 && empty[0]?.note === 5 && empty[0]?.chord?.join(',') === '9');

// The shared note length: rows become explicit gate ticks at the current
// speed, Auto removes any old gate, and both pickers offer the same choices.
check('the default write length is Auto', DEFAULT_WRITE.length === 'auto' && noteLengthTicks('auto', 6) === undefined);
check('length choices cover Auto and 1/2 to 16 rows', CHORD_LENGTHS.join(',') === 'auto,half,1,2,4,8,16');
check('length ticks follow the song speed', noteLengthTicks('half', 6) === 3 && noteLengthTicks('1', 6) === 6 && noteLengthTicks('16', 4) === 64);
writeChordDegrees(row, 0, [0, 4, 7], 1, 8, 18);
check('held chords carry the chosen explicit gate', row[0]?.len === 18 && row[0]?.chord?.join(',') === '4,7');
writeChordDegrees(row, 0, [0, 4, 7], 1, 8);
check('Auto clears the old explicit gate from a held chord', row[0]?.len === undefined);

// The readout: named chords match Chordomat, unrecognized sets still draw a
// figure and list their real intervals, and fewer than two keys hides the card.
const maj = heldChordReadout(t12, [7, 0, 4, 4]);
check('held chord readout sorts and deduplicates its keys', maj?.notes.join(',') === '0,4,7');
check('held major matches Chordomat', maj?.shape?.id === 'maj' && maj?.name === 'maj' && maj?.exact === true);
check('held major lists each interval and nearest just ratio', maj?.intervals.length === 3 && Math.abs((maj?.intervals[1]?.cents ?? 0) - 400) < 1e-6 && maj?.intervals[1]?.just.n === 5 && maj?.intervals[1]?.just.d === 4 && maj?.intervals[2]?.just.n === 3 && maj?.intervals[2]?.just.d === 2);
check('held signature matches the row signature', JSON.stringify(maj?.signature) === JSON.stringify(rowSignature(t12, [0, 4, 7], 96)));
const min = heldChordReadout(t12, [0, 3, 7]);
check('held minor matches Chordomat', min?.shape?.id === 'min' && min?.name === 'min');
check('major and minor draw different signatures', JSON.stringify(maj?.signature) !== JSON.stringify(min?.signature));
const inv = heldChordReadout(t12, [12, 4, 7]);
check('an inversion still matches its shape', inv?.shape?.id === 'maj' && inv?.notes.join(',') === '4,7,12');
check('an inversion gets its own signature', JSON.stringify(inv?.signature) !== JSON.stringify(maj?.signature));
const odd = heldChordReadout(t12, [0, 1]);
check('unrecognized keys are unclassified', odd !== null && odd.shape === null && odd.name === 'unclassified' && odd.exact === false);
check('unrecognized keys still list intervals and a signature', odd?.intervals.length === 2 && Math.abs((odd?.intervals[1]?.cents ?? 0) - 100) < 1e-6 && (odd?.signature.length ?? 0) > 10 && odd!.signature.every(([x, y]) => Number.isFinite(x) && Number.isFinite(y)));
check('fewer than two keys has no card', heldChordReadout(t12, [4]) === null && heldChordReadout(t12, [4, 4]) === null);
check('rowChord agrees with the held readout', rowChord(t12, [0, 4, 7])?.id === 'maj' && rowChord(t12, [0, 1]) === null);
const t31 = edoTuning(31);
const maj31 = heldChordReadout(t31, [0, 10, 18]);
check('a near-major shape in 31-EDO is still named', maj31?.shape?.id === 'maj' && maj31.name === 'maj');

// UI entry points: each window has its own icon, label span and visible button
// in the desktop shell, and its hotkey/button path stays wired.
const html = readFileSync('index.html', 'utf8');
const main = readFileSync('src/main.ts', 'utf8');
const css = readFileSync('src/style.css', 'utf8');
const chordwheel = readFileSync('src/chordwheel.ts', 'utf8');
const spiral = readFileSync('src/spiral.ts', 'utf8');
const pattern = readFileSync('src/pattern.ts', 'utf8');
const buttons: Array<[string, string]> = [
  ['btn-chord', 'Chordomat'],
  ['btn-spiral', 'Snail Keys'],
  ['btn-generate', 'PolyMetatron'],
];
for (const [id, label] of buttons) {
  const m = html.match(new RegExp(`<button id="${id}"[\\s\\S]*?</button>`));
  check(`${label} button exists`, Boolean(m));
  check(`${label} button stays visible in the desktop shell`, Boolean(m) && !/menu-only/.test(m![0]));
  check(`${label} button has its own icon`, Boolean(m) && /<svg class="tb-icon"/.test(m![0]));
  check(`${label} button keeps a label span for sync`, Boolean(m) && m![0].includes(`<span class="tb-label">${label}</span>`));
}
check('Chordomat button uses its Lissajous icon distinct from the others', (html.match(/<svg class="tb-icon"/g) ?? []).length >= 3 && html.includes('M12 12 L14.7 13.8') && html.includes('M12 10.5 L12.4 10.4') && html.includes('M12 4 L18.93 8'));
check('Chordomat renames only its label span', main.includes("querySelector<HTMLElement>('.tb-label')") && main.includes("else chordBtn.textContent = text"));
check('Spiral button follows the open window', main.includes("onOpen: (open) => spiralBtn.classList.toggle('on', open)"));
check('Spiral entry paths stay wired', main.includes("$('btn-spiral')") && main.includes('toggleSpiralKeyboard') && main.includes("id === 'pattern-spiral'"));
check(
  'Chordomat, Snail Keys and PolyMetatron buttons and hotkeys stay wired',
  main.includes("$('btn-chord')") &&
    main.includes('chordBtn.onclick') &&
    main.includes("$('btn-spiral')") &&
    main.includes('spiralBtn.onclick') &&
    main.includes("$('btn-generate').onclick") &&
    main.includes("e.key === 'k' || e.key === 'K'") &&
    main.includes("e.key === 'j' || e.key === 'J'") &&
    main.includes("e.key === 'g' || e.key === 'G'"),
);
check('icon button styles exist', css.includes('#pattern-toolbar .tb-btn.with-icon') && css.includes('.tb-icon') && css.includes('.chord-wheel .cw-held'));
check('Chordomat offers the shared Length selector', chordwheel.includes("CHORD_LENGTH_OPTIONS") && chordwheel.includes("'Length'") && chordwheel.includes("length.classList.add('cw-length')"));
check('Snail Keys offers the shared Length selector', spiral.includes("CHORD_LENGTH_OPTIONS") && spiral.includes("lengthCap.textContent = 'Length'") && spiral.includes('this.opts.setLength'));
check('both pickers persist and sync the shared length', main.includes('length: () => state.chordWrite.length') && main.includes('chordWheel.syncWrite()') && main.includes('spiralRef?.syncWrite()'));
check('Chordomat and Snail Keys writes use the selected track and gate', pattern.includes('this.chordGate(row)') && pattern.includes('writeChordDegrees') && !readFileSync('src/chords.ts', 'utf8').includes('writeChordTracks'));

const workflow = readFileSync('src/workflow.ts', 'utf8');
check('manual explains the held chord card', workflow.includes('Lissajous signature') && workflow.includes('Return writes') || workflow.includes('Return commits'));
check('manual lists Return in the spiral keys', workflow.includes("'Shift+Enter', 'Return'"));

if (failed > 0) {
  console.error(`spiral: ${failed} check${failed === 1 ? '' : 's'} failed`);
  process.exit(1);
}
console.log('spiral checks pass');
