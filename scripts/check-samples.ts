// Sample slicing checks: equal spans cover their range, transient detection
// follows the hits in a quiet buffer, and every planned slice is playable.
import { detectTransients, planSlices, sampleFrames, sliceInstrument } from '../src/samples';
import type { SampleData } from '../src/song';

let failed = 0;

function check(name: string, ok: boolean): void {
  if (ok) return;
  failed += 1;
  console.error(`samples: ${name}`);
}

function burstSample(): SampleData {
  const rate = 48_000;
  const frames = rate * 2;
  const pcm = new Float32Array(frames);
  // Four short attacks on a silent bed. The gaps are long enough for the
  // detector's 50 ms minimum interval and for the local average to settle.
  for (const at of [0.25, 0.75, 1.25, 1.75]) {
    const start = Math.round(at * rate);
    const length = Math.round(0.08 * rate);
    for (let i = 0; i < length; i++) {
      const t = i / rate;
      pcm[start + i] = 0.7 * Math.sin(2 * Math.PI * 440 * t);
    }
  }
  return { name: 'hits', rate, pcm: [pcm] };
}

function near(points: number[], frame: number, tolerance: number): boolean {
  return points.some((p) => Math.abs(p - frame) <= tolerance);
}

{
  const sample = burstSample();
  const spans = planSlices(sample, 0, sampleFrames(sample), 'equal', 4, 0.5);
  check('equal slicing makes the requested count', spans.length === 4);
  check('equal slicing starts at the range start', spans[0]?.start === 0);
  check(
    'equal slicing ends at the range end',
    spans[spans.length - 1]?.end === sampleFrames(sample),
  );
  check(
    'equal slicing has no gaps or overlaps',
    spans.every((span, i) => i === 0 || span.start === spans[i - 1]!.end),
  );
  check(
    'equal slicing makes non-empty spans',
    spans.every((span) => span.end > span.start),
  );
}

{
  const sample = burstSample();
  const spans = planSlices(sample, 0, sampleFrames(sample), 'equal', 1, 0.5);
  check('equal slicing refuses fewer than two slices', spans.length === 2);
  const tiny = planSlices({ ...sample, pcm: [new Float32Array(1)] }, 0, 1, 'equal', 8, 0.5);
  check('a one-frame range cannot be sliced', tiny.length === 0);
}

{
  const sample = burstSample();
  const points = detectTransients(sample, 0, sampleFrames(sample), 0.5);
  const rate = sample.rate;
  check('transient detection includes the start', points[0] === 0);
  check('transient detection finds the first attack', near(points, 0.25 * rate, rate * 0.03));
  check('transient detection finds the middle attack', near(points, 1.25 * rate, rate * 0.03));
  check('transient detection finds the last attack', near(points, 1.75 * rate, rate * 0.03));
  check('transient points are ordered', points.every((p, i) => i === 0 || p > points[i - 1]!));
  check('transient points are inside the range', points.every((p) => p >= 0 && p <= sampleFrames(sample)));
}

{
  const sample = burstSample();
  const from = 48_000;
  const to = 84_000;
  const points = detectTransients(sample, from, to, 0.7);
  check('a selected range starts at its own start', points[0] === from);
  check(
    'a selected range finds an attack inside it',
    points.some((p) => p > from && p < to),
  );
  const spans = planSlices(sample, from, to, 'transient', 8, 0.7);
  check('transient slicing covers the selected range', spans[0]?.start === from && spans[spans.length - 1]?.end === to);
  check('transient slicing makes at least two spans', spans.length >= 2);
  check(
    'transient slicing has no gaps or overlaps',
    spans.every((span, i) => i === 0 || span.start === spans[i - 1]!.end),
  );
}

{
  const sample = burstSample();
  const low = detectTransients(sample, 0, sampleFrames(sample), 0.1);
  const high = detectTransients(sample, 0, sampleFrames(sample), 1);
  check('sensitivity never hides a clear attack', high.length >= low.length - 1);
  check('high sensitivity finds every clear attack', high.length >= 5);
}

{
  const spans = [
    { start: 0, end: 100 },
    { start: 100, end: 220 },
    { start: 220, end: 400 },
  ];
  const inst = sliceInstrument('s1', 'Hits', spans, 124);
  check('slicing makes a sample instrument', inst.source === 'sample');
  check('slicing names the source sample', inst.name === 'Hits slices');
  check('slicing makes one zone per span', (inst.zones ?? []).length === spans.length);
  check(
    'slicing maps consecutive degrees from the requested start',
    (inst.zones ?? []).every((z, i) => z.root === 124 + i && z.lo === 124 + i && z.hi === 124 + i),
  );
  check(
    'slicing keeps each span on its zone',
    (inst.zones ?? []).every((z, i) => z.start === spans[i]!.start && z.end === spans[i]!.end),
  );
  check('slice zones do not loop', (inst.zones ?? []).every((z) => !z.loop.on));
  const clamped = sliceInstrument('s2', 'One', [{ start: 0, end: 10 }], -20);
  check('a negative start degree clamps to the first degree', clamped.zones?.[0]?.root === 0);
}

if (failed > 0) {
  console.error(`${failed} sample check${failed === 1 ? '' : 's'} failed`);
  process.exit(1);
}
console.log('sample checks pass');
