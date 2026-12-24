// The native renderer and the Voice card keep the vector defaults on both sides
// of the wire. The shape ids and the numbers have to agree or a slider starts
// somewhere the audio does not: this reads the Rust tables and compares them to
// the UI's shape specs, so a retune cannot land on only one side.
import { NYQUIST_DIVISOR, NYQUIST_MAX_SCAN, VECTOR_SHAPES } from '../src/song';

const rust = await Bun.file(new URL('../native/src/vector.rs', import.meta.url)).text();

// The Rust tables may use a named constant (for example the full-scale Pitch
// value), so resolve those before reading the numeric rows.
const constFloats: Record<string, string> = {};
for (const m of rust.matchAll(/const ([A-Z][A-Z0-9_]*): f32 = (-?[\d.]+);/g)) {
  constFloats[m[1]!] = m[2]!;
}
const expandConsts = (text: string): string =>
  text.replace(/\b([A-Z][A-Z0-9_]*)\b/g, (name) => constFloats[name] ?? name);

let failed = 0;
function check(name: string, ok: boolean): void {
  if (ok) return;
  failed += 1;
  console.error(`vector: ${name}`);
}

check('Nyquist native divisor matches the UI', Number(constFloats['NYQUIST_RATE_DIVISOR']) === NYQUIST_DIVISOR);
check('Nyquist native cap matches the UI', Number(constFloats['NYQUIST_MAX_SCAN']) === NYQUIST_MAX_SCAN);

function defaults(name: string): number[] | null {
  const block = rust.match(new RegExp(`const ${name}: \\[f32; \\d+\\] = \\[([^\\]]+)\\];`));
  if (!block) return null;
  return [...expandConsts(block[1]!).matchAll(/-?\d+(?:\.\d+)?/g)].map((m) => Number(m[0]));
}

function shapeIds(): Record<string, number> {
  const ids: Record<string, number> = {};
  for (const m of rust.matchAll(/pub const (SHAPE_[A-Z_]+): u8 = (\d+);/g)) {
    ids[m[1]!] = Number(m[2]);
  }
  return ids;
}

function ranges(): number[][][] | null {
  const start = rust.indexOf('const SHAPE_RANGES');
  if (start < 0) return null;
  const end = rust.indexOf('\n];', start);
  if (end < 0) return null;
  const decl = rust.indexOf('= [', start);
  if (decl < 0) return null;
  const block = expandConsts(rust.slice(decl, end));
  const rows: number[][][] = [];
  for (const row of block.matchAll(/&\[([^\]]*)\]/g)) {
    const cells = [...row[1]!.matchAll(/\(\s*(-?[\d.]+)\s*,\s*(-?[\d.]+)\s*\)/g)];
    rows.push(cells.map((c) => [Number(c[1]), Number(c[2])]));
  }
  return rows;
}

const expectedIds: Record<string, number> = {
  SHAPE_KEPLER: 0,
  SHAPE_SINCOS: 1,
  SHAPE_LINE_HORIZON: 2,
  SHAPE_NYQUIST: 3,
  SHAPE_BUTTERFLY: 4,
  SHAPE_MUSHROOMS: 5,
  SHAPE_BLUBB: 6,
  SHAPE_TROP: 7,
  SHAPE_WIRDO: 8,
  SHAPE_BOING: 9,
  SHAPE_RADAR: 10,
  SHAPE_FRACTAL: 11,
  SHAPE_GLYPH: 12,
  SHAPE_STARFIELD: 13,
  SHAPE_HARMONICS: 14,
};
const ids = shapeIds();
for (const [name, index] of Object.entries(expectedIds)) {
  check(`${name} is ${index} (native ${ids[name]})`, ids[name] === index);
}

const nativeRanges = ranges();
check('SHAPE_RANGES found', nativeRanges !== null);
check('SHAPE_RANGES has fifteen rows', nativeRanges?.length === 15);
check('the UI has fifteen shapes', VECTOR_SHAPES.length === 15);
if (nativeRanges) {
  for (let shape = 0; shape < Math.min(nativeRanges.length, VECTOR_SHAPES.length); shape++) {
    const spec = VECTOR_SHAPES[shape]!;
    const row = nativeRanges[shape]!;
    check(
      `${spec.name} range row has ${spec.params.length} controls (native ${row.length})`,
      row.length === spec.params.length,
    );
    for (let i = 0; i < Math.min(row.length, spec.params.length); i++) {
      const p = spec.params[i]!;
      const [min, max] = row[i]!;
      check(`${spec.name} ${p.label} min ${p.min} = native ${min}`, p.min === min);
      check(`${spec.name} ${p.label} max ${p.max} = native ${max}`, p.max === max);
    }
  }
}

const shapes = [
  ['LINE_DEFAULTS', 2],
  ['NYQUIST_DEFAULTS', 3],
  ['BUTTERFLY_DEFAULTS', 4],
  ['MUSHROOMS_DEFAULTS', 5],
  ['BLUBB_DEFAULTS', 6],
  ['TROP_DEFAULTS', 7],
  ['WIRDO_DEFAULTS', 8],
  ['BOING_DEFAULTS', 9],
  ['RADAR_DEFAULTS', 10],
  ['FRACTAL_DEFAULTS', 11],
  ['GLYPH_DEFAULTS', 12],
  ['STARFIELD_DEFAULTS', 13],
  ['HARMONICS_DEFAULTS', 14],
] as const;

for (const [constant, shape] of shapes) {
  const spec = VECTOR_SHAPES[shape];
  check(`shape ${shape} exists`, Boolean(spec));
  if (!spec) continue;
  const native = defaults(constant);
  check(`${constant} found`, native !== null);
  if (!native) continue;
  check(
    `${spec.name} has the same number of defaults (${native.length} native, ${spec.params.length} UI)`,
    native.length === spec.params.length,
  );
  const count = Math.min(native.length, spec.params.length);
  for (let i = 0; i < count; i++) {
    const p = spec.params[i]!;
    check(`${spec.name} ${p.label} default ${p.def} = native ${native[i]}`, p.def === native[i]);
  }
}

for (const spec of VECTOR_SHAPES) {
  check(`${spec.name} has at most twenty-four controls`, spec.params.length > 0 && spec.params.length <= 24);
  for (const p of spec.params) {
    check(`${spec.name} ${p.label} default in range`, p.def >= p.min && p.def <= p.max);
    check(`${spec.name} ${p.label} step positive`, p.step > 0);
  }
  check(`${spec.name} scope hue is 0..1`, spec.scope.hue >= 0 && spec.scope.hue <= 1);
  check(`${spec.name} scope mode is valid`, Number.isInteger(spec.scope.mode) && spec.scope.mode >= 0 && spec.scope.mode <= 4);
}

// The ten reinterpretations explain their controls in a hint beside the
// sliders; every control has to be named there so a dead or unexplained knob
// cannot hide in the list.
for (let shape = 5; shape < VECTOR_SHAPES.length; shape++) {
  const spec = VECTOR_SHAPES[shape]!;
  check(`${spec.name} has a hint`, Boolean(spec.hint && spec.hint.length > 0));
  for (const p of spec.params) {
    check(`${spec.name} hint names ${p.label}`, Boolean(spec.hint?.includes(p.label)));
  }
}
check(
  'the ten reinterpretations have distinct scope hues',
  new Set(VECTOR_SHAPES.slice(5).map((s) => s.scope.hue)).size === VECTOR_SHAPES.length - 5,
);

const nyquist = VECTOR_SHAPES[3]!;
const frequency = nyquist.params[0]!;
const pitch = nyquist.params[1]!;
check('Nyquist frequency reads as a dial, not Hz', frequency.fmt(9.5).includes('×') && !frequency.fmt(9.5).includes('Hz'));
check('Nyquist pitch reads as a multiplier', pitch.label.includes('×') && pitch.fmt(5).includes('×'));
check('Nyquist frequency is named as a scan dial', frequency.label === 'Scan freq');
check('Nyquist keeps the source-derived 9.5 and 5 defaults', frequency.def === 9.5 && pitch.def === 5);
check('Nyquist shows the effective scan rate at the saved values', nyquist.readout?.([9.5, 5]) === 'Effective scan rate: 9.5 × 5.0 ÷ 5 = 9.50 scans/note');
check('Nyquist scan readout follows Pitch', nyquist.readout?.([9.5, 2.5]) === 'Effective scan rate: 9.5 × 2.5 ÷ 5 = 4.75 scans/note');
check(
  'Nyquist scan readout agrees with the native 48-scan cap',
  nyquist.readout?.([100, 100]) === 'Effective scan rate: 100.0 × 100.0 ÷ 5 = 48.00 scans/note (capped)',
);
check(
  'Nyquist control help explains the scan-rate adapter',
  Boolean(frequency.help?.includes('divides')) && Boolean(nyquist.hint?.includes('divides')),
);

if (failed > 0) {
  console.error(`${failed} vector check${failed === 1 ? '' : 's'} failed`);
  process.exit(1);
}
console.log('vector checks pass');
