// Tuning round-trip checks: the editor writes Scala files, the loader reads
// them, and the engine must see the same degrees on both sides. Scala omits the
// implicit root and includes the period; Daruma stores the root and keeps the
// period separate, so this is the place that proves the fold is exact.
import { parseKbm, kbmText, normaliseKbm, resizeKbmMap, withKbm } from '../src/kbm';
import {
  C0_HZ,
  centsOf,
  edoTuning,
  hzOf,
  MAX_EDO,
  parseInterval,
  parseScl,
  sclText,
} from '../src/tuning';
import { normaliseTuning } from '../src/tuningbank';

let failed = 0;
function check(name: string, ok: boolean): void {
  if (ok) return;
  failed += 1;
  console.error(`tuning: ${name}`);
}

function close(a: number, b: number, epsilon = 1e-6): boolean {
  return Math.abs(a - b) <= epsilon;
}

const twelve = [
  '! 12-EDO',
  '12-EDO',
  '12',
  '100.0',
  '200.0',
  '300.0',
  '400.0',
  '500.0',
  '600.0',
  '700.0',
  '800.0',
  '900.0',
  '1000.0',
  '1100.0',
  '2/1',
].join('\n');

const parsed = parseScl(twelve, 'twelve.scl');
check('Scala count includes the period', parsed.divisions === 12);
check('Scala root is implicit', parsed.steps?.[0] === 0);
check('Scala period is the last pitch', close(parsed.periodCents, 1200));
check('Scala last degree is a semitone below the period', close(centsOf(parsed, 11), 1100));
check('Scala period repeats the root', close(centsOf(parsed, 12), 1200));

const blankDescription = parseScl(['', '12', '100.0', '200.0', '300.0', '400.0', '500.0', '600.0', '700.0', '800.0', '900.0', '1000.0', '1100.0', '2/1'].join('\n'), 'blank.scl');
check('Scala accepts an empty description', blankDescription.divisions === 12);
check('Scala empty description falls back to the filename', blankDescription.name === 'blank.scl');
const zeroNotes = parseScl(['Silence', '0'].join('\n'), 'silence.scl');
check('Scala zero-note file becomes a one-note scale', zeroNotes.divisions === 1 && zeroNotes.steps?.[0] === 0);
check('Scala zero-note file keeps its description', zeroNotes.name === 'Silence');

const exported = sclText(edoTuning(12));
const reopened = parseScl(exported, 'exported.scl');
check('12-EDO export reopens with twelve degrees', reopened.divisions === 12);
check('12-EDO export keeps the period', close(reopened.periodCents, 1200));
check('12-EDO export keeps every degree', reopened.steps?.every((c, i) => close(c, i * 100)) === true);
check('12-EDO export keeps the pitch', close(hzOf(reopened, 12), hzOf(edoTuning(12), 12)));

const bp = edoTuning(13, { name: 'Bohlen–Pierce', periodCents: 1200 * Math.log2(3) });
const bpBack = parseScl(sclText(bp), 'bp.scl');
check('Non-octave period survives Scala', close(bpBack.periodCents, bp.periodCents));
check('Non-octave divisions survive Scala', bpBack.divisions === 13);
check('Non-octave degrees survive Scala', bpBack.steps?.length === 13);

const just = parseScl(['Just', '3', '5/4', '3/2', '2/1'].join('\n'), 'just.scl');
check('Ratio steps are sorted into degrees', just.steps?.length === 3);
check('Ratio step 5/4 is 386.314 cents', close(just.steps?.[1] ?? 0, 386.3137138648348, 1e-6));
check('Ratio period closes the scale', close(just.periodCents, 1200));
check('Ratio scale repeats', close(centsOf(just, 3), 1200));
check('Ratio spellings are preserved on import', just.intervals?.[1] === '5/4' && just.intervals?.[2] === '3/2');

const authored = {
  name: 'Just major',
  type: 'scale' as const,
  divisions: 3,
  periodCents: 1200,
  rootHz: C0_HZ,
  steps: [0, 386.3137138648348, 701.9550008653874],
  intervals: [null, '5/4', '3/2'],
};
const authoredText = sclText(authored);
check('Authored ratios are written as ratios', authoredText.includes('5/4') && authoredText.includes('3/2'));
check('Authored ratios survive a round trip', parseScl(authoredText, 'authored.scl').intervals?.[1] === '5/4');
const unsorted = sclText({ ...authored, steps: [701.9550008653874, 0, 386.3137138648348], intervals: ['3/2', null, '5/4'] });
check('Ratios stay with their degree when steps are unsorted', unsorted.includes('5/4') && unsorted.includes('3/2'));
let rejectedNonFinite = false;
try {
  sclText({ ...authored, steps: [0, Number.NaN] });
} catch {
  rejectedNonFinite = true;
}
check('Scala writer refuses a non-finite step', rejectedNonFinite);

check('Integer interval is a ratio', close(parseInterval('3'), 1200 * Math.log2(3)));
check('Cents interval has a decimal point', close(parseInterval('100.0'), 100));

const kbm = parseKbm(
  ['! test', '3', '0', '127', '60', '69', '440.0', '3', '0', '1', 'x'].join('\n'),
  'test.kbm',
);
check('KBM reads its map', kbm.map.join(',') === '0,1,-1');
check('KBM summary is stable', kbm.size === 3 && kbm.refNote === 69 && close(kbm.refHz, 440));
const kbmBack = parseKbm(kbmText(kbm), 'again.kbm');
check('KBM survives serialization', kbmBack.size === 3 && kbmBack.map.join(',') === '0,1,-1');
check('KBM reference survives serialization', kbmBack.refNote === 69 && close(kbmBack.refHz, 440));
const shortKbm = parseKbm(['! short', '2', '0', '127', '60', '-1', '0', '2', '0'].join('\n'), 'short.kbm');
check('KBM keeps a short row short', shortKbm.map.join(',') === '0');
check('KBM writer fills an unmapped tail', parseKbm(kbmText(shortKbm), 'short-again.kbm').map.join(',') === '0,-1');
check('KBM normalisation defaults to no reference', normaliseKbm({ size: 2, map: [0, 1] })?.refNote === -1);
const zeroKeys = normaliseKbm({ size: 2, first: 0, last: 0, middle: 0, map: [0, 1] });
check('KBM keeps a zero last key', zeroKeys?.last === 0);
check('KBM keeps a zero middle key', zeroKeys?.middle === 0);
check('Map resize keeps typed entries', resizeKbmMap('0 2 1 x 4', 6, [0, 1, 2, 3, 4]).join(',') === '0,2,1,-1,4,5');
check('Map shrink keeps the leading entries', resizeKbmMap('0 2 1 x 4', 3, [0, 1, 2, 3, 4]).join(',') === '0,2,1');
check('Empty map resize is the identity', resizeKbmMap('', 3).join(',') === '0,1,2');

const mapped = withKbm(edoTuning(12), kbm);
check('KBM reference retunes the root', close(hzOf(mapped, 57), 440, 1e-5));

const stored = normaliseTuning({
  name: 'Stored scale',
  type: 'scale',
  divisions: 3,
  periodCents: 1200,
  rootHz: C0_HZ,
  steps: [0, 300, 700],
  kbm: null,
});
if (!stored) throw new Error('the test tuning should be valid');
check('Bank keeps a valid scale', stored?.steps?.join(',') === '0,300,700');
check('Bank refuses a bad root', normaliseTuning({ ...stored, rootHz: 0 }) === null);
check('Bank restores a missing root', normaliseTuning({ ...stored, steps: [300, 700] })?.steps?.[0] === 0);
check('Bank clamps EDO divisions', normaliseTuning({ ...stored, type: 'edo', divisions: 999 })?.divisions === MAX_EDO);

if (failed > 0) {
  console.error(`${failed} tuning check${failed === 1 ? '' : 's'} failed`);
  process.exit(1);
}
console.log('tuning checks pass');
