// kijambiya is a data model before it is audio: three channels that must share
// one bank id, a pattern player that must actually shut the gates, and an old
// project whose kind must not disappear on load. These checks run the real
// front-end model, not a copy of it.
import {
  filterChain,
  GATE_MASKS,
  GATE_PATTERNS,
  LFO_WAVES,
  makeDevice,
  parseChain,
} from '../src/fx';
import type { Instrument } from '../src/song';

let failed = 0;

function check(name: string, ok: boolean): void {
  if (ok) return;
  failed += 1;
  console.error(`kijambiya: ${name}`);
}

const allPatternMasks = new Set(GATE_MASKS);
check('sixty-four slots hold sixty-four different figures', allPatternMasks.size === GATE_PATTERNS.length && GATE_PATTERNS.length === 64);

function chainFor(inst: unknown) {
  const chain = filterChain(inst as Instrument, null, 120);
  if (!chain) throw new Error('kijambiya: the chain was empty');
  return chain;
}

const dev = makeDevice('kijambiya');
check('the device is named kijambiya', dev.kind === 'kijambiya');
check('it opens with 64 patterns', GATE_PATTERNS.length === 64);
check('it opens with 9 LFO waves', LFO_WAVES.length === 9);
check(
  'its three fixed channel responses are HP, BP and LP',
  dev.bands[0]?.type === 'highpass' &&
    dev.bands[1]?.type === 'bandpass' &&
    dev.bands[2]?.type === 'lowpass',
);

const inst = { fx: [dev] } as unknown;
const chain = chainFor(inst);
check('three channels become three stages', chain.stages.length === 3);
const group = chain.stages[0]?.group ?? 0;
check('the channels share one parallel group', group > 0 && chain.stages.every((s) => s.group === group));
check(
  'each channel carries its pan, phaser and delay send',
  chain.stages.every((s) => s.pan === 0 && s.phaser === 0 && s.send === 0),
);
check(
  'each channel carries an amp gate and a filter envelope',
  chain.stages.every((s) => !!s.gate && !!s.env && s.env.r === dev.bands[0]?.fenvR),
);
check('the gate uses the channel pattern', chain.stages.every((s) => s.gate?.steps === channelMask(dev)));
check(
  'the first channel carries the bank output',
  chain.stages[0]?.bankLead === true &&
    chain.stages[0]?.outMaster === 1 &&
    chain.stages[1]?.bankLead === false,
);
check('no send means no delay line', chain.stages[0]?.outDelayTime === 0);

function channelMask(d: typeof dev): number {
  return d.bands[0]!.steps & 0xffff;
}

dev.bands[0]!.send = 0.5;
dev.delaySync = 3;
let delayed = chainFor(inst);
check('a send builds the global delay', (delayed.stages[0]?.outDelayTime ?? 0) > 0 && (delayed.stages[0]?.outDelayTime ?? 0) <= 2);

dev.patternOn = false;
let closed = chainFor(inst);
check('pattern off closes every gate', closed.stages.every((s) => s.gate?.steps === 0));

dev.manual = 1;
let held = chainFor(inst);
check('the first manual button opens its channel', held.stages[0]?.gate?.steps === 0xffff);
check('the other channels stay closed', held.stages[1]?.gate?.steps === 0 && held.stages[2]?.gate?.steps === 0);

const migrated = parseChain([
  { kind: 'idiamin', on: true, bands: [] },
  { kind: 'alligator', on: true, bands: [] },
]);
check('both older names migrate to kijambiya', migrated.length === 2 && migrated.every((d) => d.kind === 'kijambiya'));
check('a saved manual hold is not restored', migrated.every((d) => d.manual === 0));
check('a saved device starts with its pattern on', migrated.every((d) => d.patternOn !== false));

const serial = makeDevice('filtermangler');
const mixed = chainFor({ fx: [serial, dev] });
check('a serial filter keeps group zero', mixed.stages[0]?.group === 0);
check('the bank still has its own group after a serial device', (mixed.stages[1]?.group ?? 0) > 0);
check('the bank is still three stages', mixed.stages.length === 4);

const first = makeDevice('kijambiya');
const second = makeDevice('kijambiya');
const two = chainFor({ fx: [first, second] });
check('two devices make two banks', two.stages.length === 6 && two.stages[0]?.group !== two.stages[3]?.group);
check(
  'each bank has its own leader',
  two.stages[0]?.bankLead === true &&
    two.stages[1]?.bankLead === false &&
    two.stages[3]?.bankLead === true,
);

const full = Array.from({ length: 6 }, () => makeDevice('filtermangler'));
const overfull = chainFor({ fx: [...full, makeDevice('kijambiya')] });
check('a bank that would be sliced is left out whole', overfull.stages.length === 6 && overfull.stages.every((s) => s.group === 0));

if (failed > 0) {
  console.error(`kijambiya: ${failed} check(s) failed`);
  process.exit(1);
}
console.log('kijambiya: ok');
