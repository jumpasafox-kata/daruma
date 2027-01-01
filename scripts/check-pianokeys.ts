// Piano Keys checks: the keyboard layout follows the tuning, black keys sit at
// the piano cents, hit testing puts black keys first, velocity variation stays
// inside its spread, and the toolbar, hotkey, menu and audio wiring stay in
// place in the web and desktop shells.
import { readFileSync } from 'node:fs';
import {
  BOARD_H,
  BOARD_W,
  pianoBlackSteps,
  pianoKeyAt,
  pianoLayout,
  variedVelocity,
} from '../src/pianokeys';
import { edoTuning } from '../src/tuning';

let failed = 0;
function check(name: string, ok: boolean): void {
  if (ok) return;
  failed += 1;
  console.error(`pianokeys: ${name}`);
}

const t12 = edoTuning(12);
const keys12 = pianoLayout(t12, 4);
check('two octaves plus the top root are shown', keys12.length === 25);
check('the first key is the octave root', keys12[0]?.degree === 48 && keys12[0]?.step === 0 && keys12[0]?.octave === 4);
check('the last key is the top root', keys12[24]?.degree === 72 && keys12[24]?.step === 0 && keys12[24]?.octave === 6 && !keys12[24]?.black);
const dark12 = keys12.filter((k) => k.black).map((k) => k.degree);
check(
  '12-EDO black keys match the piano',
  JSON.stringify(dark12) === JSON.stringify([49, 51, 54, 56, 58, 61, 63, 66, 68, 70]),
);
const whites12 = keys12.filter((k) => !k.black);
check('15 white keys share the board width', whites12.length === 15 && Math.abs(whites12[14]!.x + whites12[14]!.w - BOARD_W) < 1e-6);
check('black keys are shorter than white keys', keys12.filter((k) => k.black).every((k) => k.h < BOARD_H && k.h > BOARD_H * 0.5));

// Black keys sit over the boundary between two whites, so a point on that
// boundary in the upper half hits the black key; the lower half hits a white.
const whiteAtBoundary = whites12.find((k) => k.whiteIndex === 1)!;
const boundaryX = whiteAtBoundary.x;
const hitBlack = pianoKeyAt(keys12, boundaryX, BOARD_H * 0.2);
const hitWhite = pianoKeyAt(keys12, boundaryX, BOARD_H * 0.9);
check('a press in the upper half of the first boundary hits the black key', hitBlack?.degree === 49 && hitBlack.black);
check('a press in the lower half of that boundary hits a white key', hitWhite !== null && !hitWhite.black);
check('outside the board hits no key', pianoKeyAt(keys12, -1, 10) === null && pianoKeyAt(keys12, 10, BOARD_H + 1) === null);

// 31-EDO gets its own five dark degrees per octave, not a 12-key pattern.
const darks31 = [...pianoBlackSteps(edoTuning(31))].sort((a, b) => a - b);
check('31-EDO dark keys follow the piano cents', JSON.stringify(darks31) === JSON.stringify([3, 8, 15, 21, 26]));
const keys31 = pianoLayout(edoTuning(31), 3);
check('31-EDO shows two octaves plus the top root', keys31.length === 63 && keys31[0]?.degree === 93 && keys31[62]?.degree === 155);
check('the top root is white in 31-EDO', keys31[62]?.black === false);

// Velocity variation: None is exact; Subtle and Wide stay inside their spread
// and the MIDI range, even at the extremes.
check('None leaves velocity exact in the middle', variedVelocity(98, 'none', () => 0) === 98 && variedVelocity(98, 'none', () => 1) === 98);
check('Subtle stays within ten', variedVelocity(98, 'subtle', () => 0) === 88 && variedVelocity(98, 'subtle', () => 1) === 108);
check('Wide stays within twenty-five', variedVelocity(98, 'wide', () => 0) === 73 && variedVelocity(98, 'wide', () => 1) === 123);
check('velocity never leaves 1..127', variedVelocity(1, 'wide', () => 0) === 1 && variedVelocity(127, 'wide', () => 1) === 127 && variedVelocity(120, 'wide', () => 1) === 127);

const html = readFileSync('index.html', 'utf8');
const main = readFileSync('src/main.ts', 'utf8');
const css = readFileSync('src/style.css', 'utf8');
const piano = readFileSync('src/pianokeys.ts', 'utf8');
const backend = readFileSync('src/backend.ts', 'utf8');
const nativeEngine = readFileSync('src/native.ts', 'utf8');
const pattern = readFileSync('src/pattern.ts', 'utf8');
const tauri = readFileSync('src-tauri/src/main.rs', 'utf8');
const workflow = readFileSync('src/workflow.ts', 'utf8');

const button = html.match(/<button id="btn-piano"[\s\S]*?<\/button>/);
check('Piano Keys toolbar button exists', Boolean(button));
check('Piano Keys button stays visible in the desktop shell', Boolean(button) && !/menu-only/.test(button![0]));
check('Piano Keys button has its own icon', Boolean(button) && /<svg class="tb-icon"/.test(button![0]) && button![0].includes('M7.5 5 V19'));
check('Piano Keys button is icon-only with an aria-label', Boolean(button) && !button![0].includes('tb-label') && button![0].includes('aria-label="Piano Keys"'));
check('Piano Keys uses the shared floating titlebar', piano.includes('addFloatingTitlebar') && piano.includes("'Piano Keys'") && piano.includes("'edo.pianokeys.position'"));
check('Piano Keys offers the Reason controls', ['Mouse', 'Computer Keys', 'Repeat', 'Hold', 'Sustain', 'Velocity', 'Velocity Variation'].every((s) => piano.includes(`'${s}'`)));
check('Piano Keys offers Velocity Variation choices', piano.includes("make('span', 'pk-label', 'Velocity Variation')") && piano.includes("'Subtle'") && piano.includes("'Wide'"));
check('Piano Keys never closes on an outside click', !piano.includes('onOutside') && !piano.includes('addEventListener(\'mousedown\''));
check('Piano Keys is wired to the toolbar, hotkey and menu', main.includes("$('btn-piano')") && main.includes('togglePianoKeys') && main.includes("id === 'pattern-piano'") && main.includes("e.key === 'i' || e.key === 'I'"));
check('Piano Keys writes REC notes through the shared length', main.includes('recordHeldNotesAt') && pattern.includes('recordHeldNotesAt(') && pattern.includes('writeChordDegrees'));
check('Piano Keys has per-voice note on and off', backend.includes('voiceOn(') && backend.includes('voiceOff(') && nativeEngine.includes('voiceOn(voice: number') && nativeEngine.includes('voiceOff(voice: number'));
check('Piano Keys shares the picker record and hush paths', main.includes('hushPianoKeys') && main.includes('syncRecordButtons') && main.includes('piano.refresh()'));
check('Piano Keys stays open beside Chordomat and Snail Keys', main.includes('Piano Keys stays open beside Chordomat and Snail Keys') && !main.includes('only the piano gives way') && !main.includes('chordWheel.close();\n      spiral.close();'));
check('Piano Keys hands the shared voices over with a note', piano.includes('took the sound') && piano.includes('hush(by?: string)') && main.includes('hushPianoKeys = (by?: string) => piano.hush(by)') && main.includes("chordWheel.hush('Piano Keys')") && main.includes("spiral.hush('Piano Keys')") && main.includes("hushPianoKeys('Chordomat')") && main.includes("hushPianoKeys('Snail Keys')"));
check('Piano Keys styles exist', css.includes('.chord-wheel.piano-keys') && css.includes('.piano-keys .pk-board') && css.includes('.piano-keys .pk-toggle.on'));
check('Tauri Pattern menu has Piano Keys with Cmd+I', tauri.includes('"pattern-piano"') && tauri.includes('CmdOrCtrl+I') && tauri.includes('&piano,'));
check('manual and keymap describe Piano Keys', workflow.includes('title: \'Piano Keys\'') && workflow.includes("keys: '⌘I'") && workflow.includes('Piano REC'));
check('Piano Keys shares linked highlights with the other pickers', piano.includes('setLinked(degrees: number[]): void') && piano.includes('selectedKeys(): number[]') && piano.includes('this.linked.some((d) => Math.abs(d - key.degree) < 1e-6)') && piano.includes('for (const deg of this.linked)') && main.includes('linksChanged: () => refreshPickerLinks()') && piano.includes('this.opts.linksChanged?.();'));

if (failed > 0) {
  console.error(`pianokeys: ${failed} check${failed === 1 ? '' : 's'} failed`);
  process.exit(1);
}
console.log('pianokeys checks pass');
