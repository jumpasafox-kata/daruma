// The generative sequencer is pure song data: a bug here is a pattern that is
// empty, out of bounds, or different every time the same seed is loaded. These
// checks run the real generator and the real pattern writer.
import {
  GEN_STEPS_PER_BAR,
  GEN_VOICES,
  generatePattern,
  generativeMasks,
  normalizeGenerativeOptions,
  writeGenerativeRows,
} from '../src/generative';
import { makePattern } from '../src/song';

let failed = 0;

function check(name: string, ok: boolean): void {
  if (ok) return;
  failed += 1;
  console.error(`generative: ${name}`);
}

const base = normalizeGenerativeOptions({ seed: 90210, bars: 8, density: 0.54, evolution: 0.8 });
const result = generatePattern(base);

check('rows follow bars', result.rows === base.bars * GEN_STEPS_PER_BAR);
check('six source voices', result.voices.length === GEN_VOICES);
check('voices have valid lengths', result.voices.every((voice) => voice.length >= 1 && voice.length <= 21));
check('voices have valid divisions', result.voices.every((voice) => [1, 2, 3, 5, 8].includes(voice.division)));
check('hits exist', result.hits.length > 0);
check(
  'hits stay inside the section',
  result.hits.every(
    (hit) =>
      hit.row >= 0 &&
      hit.row < result.rows &&
      hit.bar === Math.floor(hit.row / GEN_STEPS_PER_BAR) &&
      hit.step === hit.row % GEN_STEPS_PER_BAR &&
      hit.voice >= 0 &&
      hit.voice < result.voices.length &&
      hit.velocity >= 1 &&
      hit.velocity <= 127,
  ),
);
check('hits are unique per voice and row', new Set(result.hits.map((hit) => `${hit.voice}:${hit.row}`)).size === result.hits.length);

const repeat = generatePattern(base);
check('the same seed is the same section', JSON.stringify(repeat) === JSON.stringify(result));

const other = generatePattern({ ...base, seed: base.seed + 1 });
check('another seed is another section', JSON.stringify(other.hits) !== JSON.stringify(result.hits));

const introHits = result.hits.filter((hit) => hit.row === 0);
check('generative intro has one opening voice', introHits.length === 1);
check(
  'opening voice is an auxiliary voice',
  introHits.length === 1 && introHits[0]!.voice > 0,
);
check('kick waits for its entrance', result.summary.kickEntryDelay > 0 && result.summary.introLead !== null);

const breakBars = Array.from({ length: 20 }, (_, i) =>
  generatePattern({ seed: 1000 + i, bars: 8, density: 0.6, evolution: 0.8 }).summary.breakBars,
).some((bars) => bars.length > 0);
check('breakbeat scheduling can appear', breakBars);

check('Fibonacci evolution runs', result.summary.evolutions > 0);
check('evolution mutates patterns', result.summary.mutations > 0);
check('polymeter lengths vary', new Set(result.voices.slice(1).map((voice) => voice.length)).size > 1);
check(
  'active voices use distinct cycle lengths',
  Array.from({ length: 80 }, (_, i) =>
    generatePattern({ seed: 4000 + i, bars: 8, evolution: 0.8 }).voices,
  ).every((voices) => {
    const active = voices.filter((voice) => voice.active).map((voice) => voice.length);
    return new Set(active).size === active.length;
  }),
);
check(
  'every hit starts after its voice enters',
  result.voices.every((voice, i) =>
    result.hits.filter((hit) => hit.voice === i).every((hit) => hit.row >= voice.startDelay),
  ),
);
check(
  'break bars rewrite the clap to the break figure',
  Array.from({ length: 50 }, (_, i) =>
    generatePattern({ seed: 5000 + i, bars: 8, evolution: 0.8 }),
  ).some((pattern) =>
    pattern.summary.breakBars.some((bar) => {
      const claps = pattern.hits.filter((hit) => hit.voice === 2 && hit.bar === bar);
      return claps.length > 0 && claps.every((hit) => [2, 6, 10, 13].includes(hit.step));
    }),
  ),
);

const frozen = generatePattern({ seed: 77, bars: 8, evolution: 0 });
check('evolution zero freezes evolution', frozen.summary.evolutions === 0);
check('evolution zero makes no mutations', frozen.summary.mutations === 0);

const meanMutations = (evolution: number): number => {
  let total = 0;
  for (let i = 0; i < 120; i++) {
    total += generatePattern({ seed: 8000 + i, bars: 8, evolution }).summary.mutations;
  }
  return total / 120;
};
const lowEvolution = meanMutations(0.2);
const highEvolution = meanMutations(0.9);
check(
  `evolution scales mutation rate (${lowEvolution.toFixed(2)} -> ${highEvolution.toFixed(2)})`,
  highEvolution > lowEvolution + 0.3,
);

const masks = generativeMasks(result);
check('one mask per voice', masks.length === result.voices.length);
check('mask row count', masks.every((mask) => mask.length === result.rows));
check(
  'mask matches the hits',
  masks.every((mask, voice) =>
    mask.every((on, row) =>
      on === result.hits.some((hit) => hit.voice === voice && hit.row === row),
    ),
  ),
);

const pattern = makePattern(8, result.rows, 'Generated check');
let calls = 0;
const written = writeGenerativeRows(pattern.rows, result, (voice) => {
  calls++;
  return voice.track;
});
check('every hit is written', written === result.hits.length);
check('every voice asks for an instrument', calls === result.hits.length);
check('written cells carry a note', result.hits.every((hit) => pattern.rows[hit.row]?.[result.voices[hit.voice]!.track]?.note !== null));
check('written cells carry a level', result.hits.every((hit) => {
  const vol = pattern.rows[hit.row]?.[result.voices[hit.voice]!.track]?.vol;
  return vol !== null && vol !== undefined && vol >= 1 && vol <= 64;
}));
check('written cells carry a short gate', result.hits.every((hit) => {
  const len = pattern.rows[hit.row]?.[result.voices[hit.voice]!.track]?.len;
  return len === 1 || len === 2;
}));

// An old note on a generated track must not survive a re-run: the generator
// owns those six lanes, and a stale hit would sound like a ghost note.
const dirty = makePattern(8, result.rows, 'Dirty');
dirty.rows[0]![0]!.note = 99;
dirty.rows[0]![0]!.chord = [60, 64];
dirty.rows[0]![0]!.at = 3;
dirty.rows[0]![0]!.len = 27;
dirty.rows[0]![0]!.dup = { count: 2, time: 4, chance: 1, vel: 0.5, pitch: 0 };
dirty.rows[0]![0]!.fx = { cmd: 1, val: 2 };
writeGenerativeRows(dirty.rows, result, () => 0);
check('old generated-track notes are cleared', dirty.rows[0]![0]!.note !== 99);
check('old chords and gates are cleared', dirty.rows[0]![0]!.chord === undefined && dirty.rows[0]![0]!.at === undefined && dirty.rows[0]![0]!.dup === undefined && dirty.rows[0]![0]!.fx === null);

const clamped = normalizeGenerativeOptions({ seed: -3, bars: 99, density: Number.NaN, evolution: -1 });
check('seed is positive', clamped.seed >= 1);
check('bars are capped', clamped.bars === 16);
check('density falls back', clamped.density === 0.54);
check('evolution is clamped', clamped.evolution === 0);
check('intro defaults on', clamped.intro);
check('breakbeats default on', clamped.breakbeats);

const oneBar = generatePattern({ seed: 7, bars: 1 });
check('one bar is one bar', oneBar.rows === GEN_STEPS_PER_BAR);
check('one bar still makes a hit', oneBar.hits.length > 0);
check('one bar still contains a kick', oneBar.hits.some((hit) => hit.voice === 0));
check('one bar puts the kick in immediately', oneBar.summary.kickEntryDelay === 0);
check('one bar keeps the four-on-floor after the opening', oneBar.hits.filter((hit) => hit.voice === 0).length >= 3);

if (failed > 0) {
  console.error(`${failed} generative check${failed === 1 ? '' : 's'} failed`);
  process.exit(1);
}
console.log('generative checks pass');
