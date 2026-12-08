// Notation tables are data, and two data mistakes in them are invisible to the
// type checker: a glyph from the wrong Unicode block and a name in the wrong
// position. These assertions pin the table shape and representative labels so
// the next edit cannot quietly move a rune or a swara. Run with
// `bun run check:notation`; `bun run build` runs it before the type check.

import {
  COPTIC_ALPHABET,
  GOTHIC_ALPHABET,
  JIANPU_NOTES,
  NAMED_TABLES,
  OGHAM_ALPHABET,
  OLD_HUNGARIAN_ALPHABET,
  RUNIC_ALPHABET,
  SARGAM_NOTES,
  SCRIPT_TABLES,
  edoTuning,
  noteChars,
  noteColumns,
  noteLabel,
} from '../src/tuning.ts';

let failures = 0;

function check(name: string, got: unknown, want: unknown): void {
  if (got === want) return;
  failures++;
  console.error(`FAIL ${name}: ${JSON.stringify(got)} != ${JSON.stringify(want)}`);
}

function oneCodePoint(name: string, glyph: string): void {
  check(`${name} is one code point`, [...glyph].length, 1);
}

const t12 = edoTuning(12);
const t20 = edoTuning(20);
const t24 = edoTuning(24);
const t25 = edoTuning(25);
const t26 = edoTuning(26);
const t31 = edoTuning(31);
const t32 = edoTuning(32);
const t41 = edoTuning(41);
const t51 = edoTuning(51);
const t52 = edoTuning(52);

check('Runic count', RUNIC_ALPHABET.length, 24);
check('Ogham count', OGHAM_ALPHABET.length, 20);
check('Gothic count', GOTHIC_ALPHABET.length, 25);
check('Coptic count', COPTIC_ALPHABET.length, 32);
check('Old Hungarian count', OLD_HUNGARIAN_ALPHABET.length, 51);

for (const [table, glyphs] of [
  ['Runic', RUNIC_ALPHABET],
  ['Ogham', OGHAM_ALPHABET],
  ['Gothic', GOTHIC_ALPHABET],
  ['Coptic', COPTIC_ALPHABET],
  ['Old Hungarian', OLD_HUNGARIAN_ALPHABET],
] as const) {
  for (const entry of glyphs) oneCodePoint(`${table} ${entry.name}`, entry.glyph);
  check(`${table} glyphs unique`, new Set(glyphs.map((g) => g.glyph)).size, glyphs.length);
  check(`${table} names unique`, new Set(glyphs.map((g) => g.name)).size, glyphs.length);
}

check('Runic first', noteLabel(t12, 0, 'runic'), '\u16A00');
check('Runic twelfth', noteLabel(t12, 11, 'runic'), '\u16C30');
check('Runic next period', noteLabel(t12, 12, 'runic'), '\u16A01');
check('Runic 24th', noteLabel(t24, 23, 'runic'), '\u16DF0');
check('Runic overlong falls back to hex', noteLabel(t31, 24, 'runic'), '18-0');

check('Ogham first', noteLabel(t12, 0, 'ogham'), '\u16810');
check('Ogham last', noteLabel(t20, 19, 'ogham'), '\u16940');
check('Ogham overlong falls back to hex', noteLabel(t24, 20, 'ogham'), '14-0');

check('Gothic first', noteLabel(t12, 0, 'gothic'), '\u{10330}0');
check('Gothic last', noteLabel(t25, 24, 'gothic'), '\u{10349}0');
check('Gothic overlong falls back to hex', noteLabel(t26, 25, 'gothic'), '19-0');

check('Coptic first', noteLabel(t12, 0, 'coptic'), '\u2C800');
check('Coptic Laula', COPTIC_ALPHABET[11]?.name, 'Laula');
check('Coptic Shai', COPTIC_ALPHABET[25]?.name, 'Shai');
check('Coptic Dei', COPTIC_ALPHABET[31]?.name, 'Dei');
check('Coptic last', noteLabel(t32, 31, 'coptic'), '\u03EE0');
check('Coptic overlong falls back to hex', noteLabel(t41, 32, 'coptic'), '20-0');

check('Old Hungarian first', noteLabel(t12, 0, 'oldhungarian'), '\u{10C80}0');
check('Old Hungarian last', noteLabel(t51, 50, 'oldhungarian'), '\u{10CB2}0');
check('Old Hungarian overlong falls back to hex', noteLabel(t52, 51, 'oldhungarian'), '33-0');

check('Sargam count', SARGAM_NOTES.length, 12);
check('Sargam Sa', noteLabel(t12, 0, 'sargam'), 'Sa0');
check('Sargam komal re', noteLabel(t12, 1, 'sargam'), 're0');
check('Sargam tivra Ma', noteLabel(t12, 6, 'sargam'), "Ma'0");
check('Sargam next period', noteLabel(t12, 12, 'sargam'), 'Sa1');
check('Sargam off-grid falls back to hex', noteLabel(t24, 1, 'sargam'), '01-0');
check('Sargam 24-EDO re', noteLabel(t24, 2, 'sargam'), 're0');

check('Jianpu count', JIANPU_NOTES.length, 12);
check('Jianpu 1', noteLabel(t12, 0, 'jianpu'), '1/0');
check('Jianpu sharp 1', noteLabel(t12, 1, 'jianpu'), '\u266f1/0');
check('Jianpu 7', noteLabel(t12, 11, 'jianpu'), '7/0');
check('Jianpu next period', noteLabel(t12, 12, 'jianpu'), '1/1');
check('Jianpu off-grid falls back to hex', noteLabel(t24, 1, 'jianpu'), '01-0');
check('Jianpu 24-EDO sharp 1', noteLabel(t24, 2, 'jianpu'), '\u266f1/0');

for (const notation of ['runic', 'ogham', 'oldhungarian', 'coptic', 'gothic'] as const) {
  check(`12-EDO ${notation} width`, noteChars(t12, notation), 3);
  check(`script table ${notation}`, (SCRIPT_TABLES[notation]?.length ?? 0) > 0, true);
}
check('Sargam width', noteChars(t12, 'sargam'), 5);
check('Jianpu width', noteChars(t12, 'jianpu'), 5);
check(
  'two-column widths',
  noteColumns(t12, ['sargam', 'jianpu'])
    .map((c) => `${c.notation}:${c.chars}`)
    .join(','),
  'sargam:5,jianpu:5',
);
check('Sargam named table', NAMED_TABLES.sargam, SARGAM_NOTES);
check('Jianpu named table', NAMED_TABLES.jianpu, JIANPU_NOTES);

if (failures > 0) {
  console.error(`\n${failures} notation check(s) failed.`);
  process.exit(1);
}
console.log('notation checks pass');
