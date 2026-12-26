// Chord-library round-trip checks: saved voicings, progression motion, the
// in-scale resolver and the compatibility suggestions. The UI is deliberately
// out of scope here; these are the rules the panel and the Order drop rely on.
import {
  CUSTOM_CHORD_ID,
  chordDescription,
  chordFromShape,
  motionLabel,
  normaliseLibrary,
  normaliseSavedChord,
  progressionRoots,
  resolveSavedChord,
  rootForMotion,
  shapeLabel,
  suggestNext,
  writeFor,
  type ProgressionStep,
} from '../src/chordlibrary';
import {
  CHORDS,
  DEFAULT_WRITE,
  SCALE_CHORD_ID,
  noteLengthTicks,
  writeChordCell,
} from '../src/chords';
import { makePattern } from '../src/song';
import { writeProgression } from '../src/progressionwriter';
import { edoTuning } from '../src/tuning';

let failed = 0;
function check(name: string, ok: boolean): void {
  if (ok) return;
  failed += 1;
  console.error(`chords: ${name}`);
}

const t = edoTuning(12);
const maj = CHORDS.find((shape) => shape.id === 'maj');
if (!maj) throw new Error('the maj shape should exist');
const saved = normaliseSavedChord({
  id: 'c1',
  name: 'Bright',
  shapeId: 'maj',
  inversion: 1,
  spread: 'open',
  start: 2,
  step: 2,
});
if (!saved) throw new Error('the test voicing should be valid');
check('Voicing keeps its shape and writer settings', saved.inversion === 1 && saved.spread === 'open' && saved.start === 2 && saved.step === 2);
check('Voicing description names the inversion', chordDescription(saved) === 'maj · 1st inversion · open');
check('Unknown shape ids are refused', normaliseSavedChord({ shapeId: 'nope' }) === null);
check('Motion labels use the common interval', motionLabel(7 / 12) === 'up a fifth');
check('Shape labels stay short', shapeLabel(saved) === 'maj');

const progression = normaliseLibrary({
  chords: [saved],
  progressions: [
    {
      id: 'p1',
      name: 'Cadence',
      steps: [
        { chord: saved, motion: 0 },
        { chord: { ...saved, id: 'c2', name: 'Answer', shapeId: 'min' }, motion: 7 / 12 },
        { chord: { ...saved, id: 'c3', name: 'Return', shapeId: 'maj' }, motion: -5 / 12 },
      ],
    },
  ],
});
check('Library keeps a voicing and a progression', progression.chords.length === 1 && progression.progressions.length === 1);
const withMotion = normaliseLibrary({ motions: [{ name: 'Lift', motion: 7 / 12 }, { name: 'Bad', motion: 'nope' }] });
check('A named root motion is saved independently', withMotion.motions.length === 1 && withMotion.motions[0]?.name === 'Lift' && withMotion.motions[0]?.motion === 7 / 12);
const stored = progression.progressions[0]!;
check('Progression keeps every step', stored.steps.length === 3);
check('Progression clamps a runaway motion', normaliseLibrary({ progressions: [{ name: 'X', steps: [{ chord: saved, motion: 99 }] }] }).progressions[0]?.steps[0]?.motion === 4);

const roots = progressionRoots(t, 0, stored.steps as ProgressionStep[]);
check('Root motion accumulates in degrees', roots.join(',') === '0,7,2');
check('Root motion descends from a two-octave root', rootForMotion(t, 24, -7 / 12) < 24);
check('Root motion rises from a two-octave root', rootForMotion(t, 24, 7 / 12) > 24);

const resolved = resolveSavedChord(t, 0, saved);
check('Saved voicing resolves to its shape', resolved?.id === 'maj');
check('Scale voicing resolves only where the scale stacks', resolveSavedChord(t, 0, { ...saved, shapeId: SCALE_CHORD_ID }) === null);

const fromWheel = chordFromShape(maj, { ...DEFAULT_WRITE, inversion: 2, spread: 'open', start: 1, step: 2 }, 'From wheel');
check('A wheel shape becomes a saved voicing', fromWheel.shapeId === 'maj' && fromWheel.inversion === 2 && fromWheel.start === 1);
check('A saved voicing restores the writer', writeFor(fromWheel, DEFAULT_WRITE).step === 2);
const custom = normaliseSavedChord({
  name: 'Glass',
  shapeId: CUSTOM_CHORD_ID,
  customCents: [0, 200, 500],
});
check('A custom interval set is valid', custom?.shapeId === CUSTOM_CHORD_ID && custom.customCents?.join(',') === '0,200,500');
const customShape = custom ? resolveSavedChord(t, 0, custom) : null;
check('A custom interval set resolves to a shape', customShape?.cents?.join(',') === '0,200,500');
check('A custom shape saves its intervals', customShape ? chordFromShape(customShape, DEFAULT_WRITE, 'Glass').customCents?.join(',') === '0,200,500' : false);
const oldChordRow = [
  { note: 0, chord: [4, 7], inst: 0 },
  { note: null, chord: undefined, inst: null },
  { note: null, chord: undefined, inst: null },
];
writeChordCell(oldChordRow, 0, 0, maj, t, 0, DEFAULT_WRITE, 1, 12);
check(
  'A chord write stays on the selected track and clears the old extra voices',
  oldChordRow[0]?.chord === undefined &&
    oldChordRow[0]?.len === 12 &&
    oldChordRow[1]?.note === null &&
    oldChordRow[2]?.note === null,
);
writeChordCell(oldChordRow, 0, 0, maj, t, 0, DEFAULT_WRITE, 1);
check('Auto removes the explicit gate from the written cell', oldChordRow[0]?.len === undefined);
check('The default length is Auto', DEFAULT_WRITE.length === 'auto' && noteLengthTicks('auto', 6) === undefined);
check('Note length converts rows to ticks at the current speed', noteLengthTicks('half', 6) === 3 && noteLengthTicks('1', 6) === 6 && noteLengthTicks('4', 6) === 24);

const suggestions = suggestNext(t, maj, 0, 4);
check('Suggestions are produced', suggestions.length > 0);
check('Every suggestion has a root and a reason', suggestions.every((s) => Number.isInteger(s.root) && s.reason.length > 0));
check('At least one suggestion shares a tone', suggestions.some((s) => s.shared > 0));
const source = makePattern(4, 4, 'Groove');
source.rows[0]![0] = { note: 10, chord: [12, 14], inst: 0, vol: null, fx: null };
const written = writeProgression(
  source,
  {
    id: 'p2',
    name: 'Test phrase',
    steps: [
      { chord: { ...saved, start: 0 }, motion: 0 },
      { chord: { ...saved, start: 0 }, motion: 7 / 12 },
    ],
    savedAt: 0,
  },
  {
    tuning: t,
    baseRoot: 0,
    startTrack: 0,
    instrument: 0,
    chordWrite: { ...DEFAULT_WRITE, length: '4' },
    speed: 6,
    trackVoices: [1, 1, 1, 1],
  },
);
check('A progression writes one copy per step', written.patterns.length === 2);
check(
  'A progression carries the selected note length into its copied chord cell',
  written.patterns[0]?.rows[0]?.[0]?.len === 24 && written.patterns[1]?.rows[0]?.[0]?.len === 24,
);
check(
  'A progression copy writes the whole chord into one cell on the selected track',
  written.patterns[0]?.rows[0]?.[0]?.note === 4 &&
    written.patterns[0]?.rows[0]?.[0]?.chord?.join(',') === '12,19' &&
    written.patterns[0]?.rows[0]?.[1]?.note === null &&
    written.patterns[0]?.rows[0]?.[0]?.voiceSpan === undefined &&
    written.voices === 3,
);
check('A progression does not mutate its source pattern', source.rows[0]?.[0]?.note === 10 && source.rows[0]?.[0]?.chord?.join(',') === '12,14');
source.rows[0]![0]!.len = 99;
const autoCopy = writeProgression(
  source,
  { id: 'p2', name: 'Auto', steps: [{ chord: { ...saved, start: 0 }, motion: 0 }], savedAt: 0 },
  {
    tuning: t,
    baseRoot: 0,
    startTrack: 0,
    instrument: 0,
    chordWrite: DEFAULT_WRITE,
    speed: 6,
    trackVoices: [1, 1, 1, 1],
  },
);
check('Auto progression copies clear a cloned explicit gate', autoCopy.patterns[0]?.rows[0]?.[0]?.len === undefined && source.rows[0]?.[0]?.len === 99);
const moved = writeProgression(
  makePattern(4, 3, 'Selected target'),
  {
    id: 'p2',
    name: 'Selected',
    steps: [{ chord: { ...saved, start: 2, step: 2 }, motion: 0 }],
    savedAt: 0,
  },
  {
    tuning: t,
    baseRoot: 0,
    startTrack: 1,
    instrument: 0,
    chordWrite: DEFAULT_WRITE,
    speed: 6,
    trackVoices: [1, 1, 1],
  },
);
check(
  'A progression ignores an old saved start track and stays on the selected track',
  moved.patterns[0]?.rows[0]?.[1]?.note === 4 &&
    moved.patterns[0]?.rows[0]?.[1]?.chord?.join(',') === '12,19' &&
    moved.patterns[0]?.rows[0]?.[0]?.note === null &&
    moved.patterns[0]?.rows[0]?.[2]?.note === null,
);
const wide = makePattern(6, 4, 'Wide chord');
for (let i = 0; i < 5; i++) wide.rows[0]![i] = { note: 10 + i, inst: 0, vol: null, fx: null };
const wideWritten = writeProgression(
  wide,
  { id: 'p3', name: 'Narrow', steps: [{ chord: { ...saved, start: 0, step: 1 }, motion: 0 }], savedAt: 0 },
  {
    tuning: t,
    baseRoot: 0,
    startTrack: 0,
    instrument: 0,
    chordWrite: DEFAULT_WRITE,
    speed: 6,
    trackVoices: [1, 1, 1, 1, 1, 1],
  },
);
check(
  'A progression keeps the whole chord in one cell and leaves neighbouring tracks alone',
  wideWritten.patterns[0]?.rows[0]?.[0]?.note === 4 &&
    wideWritten.patterns[0]?.rows[0]?.[0]?.chord?.join(',') === '12,19' &&
    wideWritten.patterns[0]?.rows[0]?.[0]?.voiceSpan === undefined &&
    wideWritten.patterns[0]?.rows[0]?.[1]?.note === 11 &&
    wideWritten.patterns[0]?.rows[0]?.[2]?.note === 12 &&
    wideWritten.patterns[0]?.rows[0]?.[3]?.note === 13 &&
    wideWritten.patterns[0]?.rows[0]?.[4]?.note === 14,
);
check('Suggestions do not repeat the current chord', suggestions.every((s) => !(s.shape.id === 'maj' && Math.abs(s.motion) < 1e-6)));
check('Suggestions stay in the offered root range', suggestions.every((s) => s.motion >= -4 && s.motion <= 4));
check('Suggestions offer more than one shape', new Set(suggestions.map((s) => s.shape.id)).size > 1);
const common = suggestNext(t, maj, 0, 4, 'common');
const stepwise = suggestNext(t, maj, 0, 4, 'stepwise');
check('Common-tone and stepwise biases both return suggestions', common.length > 0 && stepwise.length > 0);
check('Stepwise bias keeps the root close', stepwise.every((s) => Math.abs(Math.min(Math.abs(s.motion), 1 - Math.abs(s.motion)) - 2 / 12) < 1e-9));

if (failed > 0) {
  console.error(`${failed} chord-library check${failed === 1 ? '' : 's'} failed`);
  process.exit(1);
}
console.log('chord-library checks pass');
