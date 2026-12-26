// Scope and Lissajous device settings must survive save, load and undo. The
// chain parser rebuilds devices, so every display field needs its own copy.
import { hexColour, lissajousFields, makeDevice, parseChain } from '../src/fx';
import { traceColour } from '../src/scopes';

let failed = 0;
function check(name: string, ok: boolean): void {
  if (ok) return;
  failed += 1;
  console.error(`scopes: ${name}`);
}

const fresh = lissajousFields(makeDevice('lissajous'));
check('a new Lissajous device shows the crosshair', fresh.crosshair);
check('a new Lissajous device leaves colours on the grid and theme', fresh.fg === undefined && fresh.bg === undefined);

const saved = {
  kind: 'lissajous',
  hue: 0.1,
  level: 0.2,
  drawMode: 1,
  trail: 0.3,
  scale: 1.5,
  swapXY: true,
  fg: '#FF0080',
  bg: '#010203',
  crosshair: false,
};
const [restored] = parseChain([saved]);
check('parseChain keeps the Lissajous device', restored?.kind === 'lissajous');
check(
  'parseChain keeps every Lissajous display field',
  restored?.hue === 0.1 &&
    restored?.level === 0.2 &&
    restored?.drawMode === 1 &&
    restored?.trail === 0.3 &&
    restored?.scale === 1.5 &&
    restored?.swapXY === true &&
    restored?.fg === '#ff0080' &&
    restored?.bg === '#010203' &&
    restored?.crosshair === false,
);
const look = lissajousFields(restored!);
check(
  'the restored Lissajous looks as saved',
  look.hue === 0.1 &&
    look.level === 0.2 &&
    look.mode === 1 &&
    look.trail === 0.3 &&
    look.scale === 1.5 &&
    look.swap &&
    look.fg === '#ff0080' &&
    look.bg === '#010203' &&
    !look.crosshair,
);

const bad = parseChain([{ kind: 'lissajous', fg: 'red', bg: '#12345', crosshair: 'yes' }])[0]!;
const badLook = lissajousFields(bad);
check('bad stored colours fall back to the grid and theme', badLook.fg === undefined && badLook.bg === undefined);
check('a missing crosshair stays on', badLook.crosshair);

const [scopes] = parseChain([{ kind: 'scopes', span: 64, traceGain: 2.5 }]);
check('parseChain keeps the oscilloscope span and gain', scopes?.span === 64 && scopes?.traceGain === 2.5);
const [clamped] = parseChain([{ kind: 'scopes', span: 9999, traceGain: 0 }]);
check('parseChain clamps out-of-range oscilloscope scales', clamped?.span === 512 && clamped?.traceGain === 0.5);

check('hexColour normalises #rrggbb', hexColour('#Aa00Ff') === '#aa00ff');
check('hexColour rejects other strings', hexColour('red') === undefined && hexColour('#12345') === undefined);
check('traceColour matches the native ink', traceColour(0, 0) === '#310202' && traceColour(0.34, 0.72) === '#09da11');

if (failed > 0) {
  console.error(`scopes: ${failed} check${failed === 1 ? '' : 's'} failed`);
  process.exit(1);
}
console.log('scope checks pass');
