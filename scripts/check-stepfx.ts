// The step-effect vocabulary and the numbers the sequencer derives from it:
// codes, the hold rule, the volume curve up to 200%, the cutoff byte, the fade
// length and the filter stage a G–J command builds.
import { readFileSync } from 'node:fs';
import {
  FX_REFERENCE_HEADING,
  STEP_FX,
  fadeTicks,
  formatFxByte,
  formatHz,
  formatStepFx,
  fxCode,
  fxDetuneByte,
  fxExampleValue,
  fxName,
  fxPercentByte,
  fxReadout,
  fxSpeedTempoByte,
  fxStatusText,
  fxVolumeByte,
  holdsUntilNextNote,
  parseFxByteText,
  parseFxCode,
  parseFxCodeText,
  stepCutoff,
  stepCutoffByte,
  stepFilterStage,
  stepFxInfo,
  volumeLevel,
  zeroIsValue,
} from '../src/stepfx';
import { normalizeFxQuery, searchStepFx } from '../src/fxreference';
import { manualMarkdown } from '../src/workflow';
import { blankSong, normaliseCell } from '../src/song';
import { Sequencer, type Msg } from '../src/sequencer';
import { toHostMessage } from '../src/native';

let failed = 0;

function check(name: string, ok: boolean): void {
  if (ok) return;
  failed += 1;
  console.error(`stepfx: ${name}`);
}

for (const entry of STEP_FX) {
  check(`${entry.name} code round-trips`, parseFxCode(fxCode(entry.cmd)) === entry.cmd);
}

check('the first command is 0', fxCode(0) === '0');
check('command 10 is A', fxCode(10) === 'A');
check('command 15 is F', fxCode(15) === 'F');
check('command 16 is G', fxCode(16) === 'G');
check('command 21 is L', fxCode(21) === 'L');
check('a letter past the table is not a code', parseFxCode('z') === null);
check('a word is not a code', parseFxCode('GG') === null);
check('the name follows the code', fxName(0x10) === 'Low-pass' && fxName(0x99).startsWith('FX '));

for (const cmd of [0x1, 0x2, 0x4, 0x5, 0x6, 0xa, 0xe, 0x10, 0x11, 0x12, 0x13, 0x15]) {
  check(`command ${fxCode(cmd)} holds until the next note`, holdsUntilNextNote(cmd));
}
for (const cmd of [0x0, 0x3, 0x7, 0x8, 0x9, 0xb, 0xc, 0xd, 0xf]) {
  check(`command ${fxCode(cmd)} stays on its row`, !holdsUntilNextNote(cmd));
}

check('A00 is silent', volumeLevel(0) === 0);
check('A40 is the note level', volumeLevel(0x40) === 1);
check('A60 is 150%', volumeLevel(0x60) === 1.5);
check('A80 is 200%', volumeLevel(0x80) === 2);
check('a byte past A80 stops at 200%', volumeLevel(0xff) === 2);

check('cutoff starts at 20 Hz', stepCutoff(0) === 20);
check('cutoff ends at 20 kHz', Math.abs(stepCutoff(255) - 20000) < 1e-6);
check(
  'cutoff rises with the byte',
  stepCutoff(32) < stepCutoff(64) && stepCutoff(64) < stepCutoff(128),
);
check('the middle byte is a few hundred Hz', stepCutoff(128) > 300 && stepCutoff(128) < 1500);

check('a fade of 0 takes one row', fadeTicks(0, 6) === 6);
check('a fade of 12 takes 12 ticks', fadeTicks(12, 6) === 12);
check('a fade keeps its top byte', fadeTicks(255, 6) === 255);

const low = stepFilterStage(0x10, 0)!;
check('G is a lowpass', low.t === 0);
check('G reads its cutoff', low.fc === stepCutoff(0));
check('G is a full filter', low.mix === 1 && low.bypass === false);
const high = stepFilterStage(0x11, 128)!;
check('H is a highpass', high.t === 2);
const band = stepFilterStage(0x12, 255)!;
check('I is a bandpass', band.t === 1);
const drive = stepFilterStage(0x13, 255)!;
check('J opens the filter to drive it', drive.t === 0 && drive.fc === 20000);
check('J reads the whole byte as drive', drive.drive === 1);
check('a classic command has no filter stage', stepFilterStage(0x1, 100) === null);

const kept = normaliseCell({ note: null, inst: null, vol: null, fx: { cmd: 0x15, val: 0x40 } }, 64, 6);
check('a saved letter command survives the load', kept.fx?.cmd === 0x15 && kept.fx?.val === 0x40);
const clamped = normaliseCell({ note: null, inst: null, vol: null, fx: { cmd: 99, val: 0 } }, 64, 6);
check('a command past the table clamps', clamped.fx?.cmd === 31);

/* --------------------------------------------------------------- the walk */

/** Every message the first `rows` rows make, grouped by the row's own start. */
function walk(song: ReturnType<typeof blankSong>, rows: number): Array<{ row: number; msgs: Msg[] }> {
  const seq = new Sequencer(song, 0, 0, 48_000, { loopSong: false, loopPattern: false });
  const out: Array<{ row: number; msgs: Msg[] }> = [];
  const speed = Math.max(1, song.speed);
  for (let i = 0; i < rows * speed + speed; i++) {
    const step = seq.next();
    if (!step) break;
    if (step.rowStart) out.push({ row: step.rowStart.row, msgs: [] });
    out.at(-1)?.msgs.push(...step.msgs);
    if (step.rowStart && step.rowStart.row >= rows - 1) break;
  }
  return out;
}

function msgsAt(walked: Array<{ row: number; msgs: Msg[] }>, row: number, t: string): Msg[] {
  return walked.find((r) => r.row === row)?.msgs.filter((m) => m.t === t) ?? [];
}

function cellAt(song: ReturnType<typeof blankSong>, row: number, fx: { cmd: number; val: number } | null, note: number | null = null) {
  const cell = song.patterns[0]!.rows[row]![0]!;
  cell.note = note;
  cell.inst = note === null ? null : 0;
  cell.vol = note === null ? null : 32;
  cell.fx = fx;
}

{
  // A slide holds across the empty rows and stops at the next note.
  const song = blankSong(32);
  song.speed = 4;
  song.chase = false;
  song.fxHold = true;
  cellAt(song, 0, { cmd: 0x1, val: 20 }, 12);
  cellAt(song, 8, null, 16);
  const walked = walk(song, 10);
  check('a held slide moves on the next empty row', msgsAt(walked, 1, 'pitch').length > 0);
  check('a held slide still moves before the next note', msgsAt(walked, 7, 'pitch').length > 0);
  const atNote = msgsAt(walked, 8, 'pitch');
  check('the next note ends the slide at the note pitch', atNote.some((m) => m.cents === 0));
  check('the new note starts its own level', msgsAt(walked, 8, 'on').every((m) => Math.abs((m.vol as number) - 0.5) < 1e-6));
}

{
  // The 200% range is the effect's, not the hold rule's: an older song can use
  // the upper half too, even though its effects do not hold.
  const song = blankSong(32);
  song.speed = 4;
  song.chase = false;
  song.fxHold = false;
  cellAt(song, 0, { cmd: 0xa, val: 0x80 }, 12);
  const walked = walk(song, 2);
  // The old A is absolute, as it was: A80 is the 200% level itself.
  check('A80 reaches 200% in an old song', msgsAt(walked, 0, 'vol').some((m) => Math.abs((m.v as number) - 2) < 1e-6));
}

{
  // An older song keeps the one-row rule the file was written with.
  const song = blankSong(32);
  song.speed = 4;
  song.chase = false;
  song.fxHold = false;
  cellAt(song, 0, { cmd: 0x1, val: 20 }, 12);
  cellAt(song, 8, null, 16);
  const walked = walk(song, 10);
  check('an old song stops the slide after its row', msgsAt(walked, 1, 'pitch').length === 0);
  check('an old song still starts the next note', msgsAt(walked, 8, 'on').length === 1);
}

{
  // A80 is 200% of the note level; a fade walks it to zero over its ticks.
  const song = blankSong(32);
  song.speed = 4;
  song.chase = false;
  song.fxHold = true;
  cellAt(song, 0, { cmd: 0xa, val: 0x80 }, 12);
  cellAt(song, 1, { cmd: 0x15, val: 4 });
  const walked = walk(song, 4);
  const loud = msgsAt(walked, 0, 'vol');
  // The note's own level is 0.5 (volume 32), so A80 doubles it to 1.0.
  check('A80 doubles the note level', loud.some((m) => Math.abs((m.v as number) - 1) < 1e-6));
  const fade = msgsAt(walked, 1, 'vol').map((m) => m.v as number);
  check('a fade sends a level each tick', fade.length === 4);
  check('a fade falls in a straight line', fade.every((v, i) => i === 0 || v <= fade[i - 1]!));
  check('a fade ends at silence', fade.at(-1) === 0);
}

{
  // A volume slide takes over from A at the level A reached, not at the note's
  // old base, so the next note keeps where the slide took it.
  const song = blankSong(32);
  song.speed = 4;
  song.chase = false;
  song.fxHold = true;
  cellAt(song, 0, { cmd: 0xa, val: 0x80 }, 12);
  cellAt(song, 1, { cmd: 0x5, val: 0x01 });
  const walked = walk(song, 4);
  const slide = msgsAt(walked, 1, 'vol').map((m) => m.v as number);
  check('a volume slide starts at the held A level', slide.length > 0 && slide[0]! > 0.9);
}

{
  // The volume column is absolute: it overrides a held A instead of multiplying
  // it, so typing 40 on a row cannot leave the note at half the level asked for.
  const song = blankSong(32);
  song.speed = 4;
  song.chase = false;
  song.fxHold = true;
  cellAt(song, 0, { cmd: 0xa, val: 0x80 }, 12);
  song.patterns[0]!.rows[1]![0] = { note: null, inst: null, vol: 16, fx: null };
  const walked = walk(song, 3);
  check('the volume column overrides a held A', msgsAt(walked, 1, 'vol').some((m) => Math.abs((m.v as number) - 0.25) < 1e-6));
}

{
  // A on a micro-timed note is stamped at the attack, not the row start: the
  // note-on resets the level, so an earlier volume message would be lost.
  const song = blankSong(32);
  song.speed = 4;
  song.chase = false;
  song.fxHold = true;
  const cell = song.patterns[0]!.rows[0]![0]!;
  cell.note = 12;
  cell.inst = 0;
  cell.vol = 32;
  cell.fx = { cmd: 0xa, val: 0x80 };
  cell.at = 2;
  const walked = walk(song, 2);
  const on = msgsAt(walked, 0, 'on')[0];
  const vol = msgsAt(walked, 0, 'vol').find((m) => m.v === 1);
  check('the attack itself carries the A level', Math.abs((on?.vol as number) - 1) < 1e-6);
  check('A moves to the attack of a micro-timed note', vol?.at === on?.at && (on?.at as number) > 0);
}

{
  // 00 is a value of its own for the new effects.
  const song = blankSong(32);
  song.speed = 4;
  song.chase = false;
  song.fxHold = true;
  cellAt(song, 0, { cmd: 0xa, val: 0x80 }, 12);
  cellAt(song, 1, { cmd: 0xa, val: 0 });
  cellAt(song, 2, { cmd: 0x10, val: 0x80 });
  cellAt(song, 3, { cmd: 0x10, val: 0 });
  const walked = walk(song, 5);
  check('A00 mutes instead of repeating A80', msgsAt(walked, 1, 'vol').some((m) => m.v === 0));
  const stage = (msgsAt(walked, 3, 'tfilt')[0]?.filt as { stages?: Array<{ fc: number }> } | undefined)?.stages?.[0];
  check('G00 is the 20 Hz corner instead of repeating G80', Math.abs((stage?.fc ?? 0) - 20) < 1e-6);
  check('L00 fades over its row', fadeTicks(0, 6) === 6);
}

{
  // The bridge must forward a track filter, or the whole empty-row rule stops at
  // the socket: the host and its tests would never see the message.
  const stage = stepFilterStage(0x10, 128)!;
  const chain = { stages: [stage], gate: null, duck: null };
  const wire = toHostMessage({ t: 'tfilt', trk: 2, inst: 1, at: 4800, filt: chain } as Msg, 4800);
  check('the bridge forwards a track filter', wire?.t === 'tfilt' && wire.trk === 2 && wire.inst === 1 && wire.at === 4800);
  check('the bridge keeps the step chain', (wire?.filt as typeof chain | null)?.stages?.[0]?.fc === stage.fc);
}

{
  // A filter on an empty row reaches the note already sounding on that track.
  const song = blankSong(32);
  song.speed = 4;
  song.chase = false;
  song.fxHold = true;
  cellAt(song, 0, null, 12);
  cellAt(song, 2, { cmd: 0x10, val: 128 });
  const walked = walk(song, 4);
  const filt = msgsAt(walked, 2, 'tfilt');
  check('G on an empty row re-filters the held note', filt.length === 1);
  const stages = (filt[0]?.filt as { stages: Array<{ t: number; fc: number }> } | undefined)?.stages ?? [];
  check('the step low-pass leads the chain', stages[0]?.t === 0 && Math.abs((stages[0]?.fc ?? 0) - stepCutoff(128)) < 1e-6);
  check('the filter has the whole chain to run', stages.length >= 1);
}

/* ------------------------------------------------------- command records */

const EXPECTED_CODES = [
  '0xy',
  '1xx',
  '2xx',
  '3xx',
  '4xy',
  '5xy',
  '6xx',
  '7xx',
  '8xx',
  '9xx',
  'Axx',
  'Bxx',
  'Cxx',
  'Dxx',
  'Exx',
  'Fxx',
  'Gxx',
  'Hxx',
  'Ixx',
  'Jxx',
  'Lxx',
];

check(
  'the supported command list is exactly the 21 playable codes',
  STEP_FX.length === EXPECTED_CODES.length &&
    STEP_FX.every((entry, i) => entry.code === EXPECTED_CODES[i]) &&
    new Set(STEP_FX.map((entry) => entry.cmd)).size === STEP_FX.length,
);

for (const entry of STEP_FX) {
  const shape = entry.valueKind === 'xy' ? 'xy' : 'xx';
  check(`${entry.code} carries its command code`, entry.code === `${fxCode(entry.cmd)}${shape}`);
  check(`${entry.code} has a name and description`, entry.name.trim().length > 0 && entry.description.trim().length > 1);
  check(`${entry.code} has search aliases`, entry.aliases.length > 0 && entry.aliases.every((alias) => alias.trim().length > 0));
  check(`${entry.code} has a category`, ['pitch', 'level', 'filters', 'sample', 'song'].includes(entry.category));
  check(`${entry.code} has a range and zero meaning`, entry.range.trim().length > 0 && entry.zeroMeaning.trim().length > 2);
  check(`${entry.code} has one or two alternate examples`, entry.examples.length >= 2 && entry.examples.length <= 3);
  for (const example of entry.examples) {
    const parsed = parseFxCodeText(example.code);
    check(
      `${entry.code} example ${example.code} parses and formats`,
      parsed !== null &&
        parsed.cmd === entry.cmd &&
        formatStepFx(parsed.cmd, parsed.val) === example.code &&
        example.note.trim().length > 0,
    );
    const value = fxExampleValue(example);
    check(`${entry.code} example ${example.code} has a readout`, fxReadout(entry.cmd, value, { speed: 6 }).length > 0);
  }
  check(`${entry.code} readout is stored on the record`, entry.readout(0, { speed: 6 }) === fxReadout(entry.cmd, 0, { speed: 6 }));
  check(
    `${entry.code} timing matches the hold rule`,
    holdsUntilNextNote(entry.cmd)
      ? entry.timing === 'holds' || entry.timing === 'holds-silent'
      : entry.timing !== 'holds' && entry.timing !== 'holds-silent',
  );
}

check(
  'zeroIsValue covers A and the G–L block',
  zeroIsValue(0xa) &&
    [0x10, 0x11, 0x12, 0x13, 0x14, 0x15].every((cmd) => zeroIsValue(cmd)) &&
    [0x0, 0x1, 0x2, 0x3, 0x4, 0x5, 0x6, 0x7, 0x8, 0x9, 0xb, 0xc, 0xd, 0xe, 0xf].every(
      (cmd) => !zeroIsValue(cmd),
    ),
);

// Reserved codes stay typeable and saved but never appear in the picker.
const RESERVED_CMDS = [0x14, ...Array.from({ length: 10 }, (_, i) => 0x16 + i)];
check('K is reserved and V is the last reserved code', fxCode(0x14) === 'K' && fxCode(0x1f) === 'V');
check('K and M–V parse for typing', parseFxCode('K') === 0x14 && parseFxCode('V') === 0x1f);
for (const cmd of RESERVED_CMDS) {
  const code = fxCode(cmd);
  check(`${code} is not a supported record`, stepFxInfo(cmd) === undefined && !STEP_FX.some((entry) => entry.cmd === cmd));
  check(`${code} never appears in search`, searchStepFx(code).length === 0 && searchStepFx(formatStepFx(cmd, 0x40)).length === 0);
  check(`${code} status says unused`, fxStatusText(cmd, 0) === `FX ${code}00 · Unused effect FX ${code}`);
}
const savedReserved = normaliseCell(
  { note: null, inst: null, vol: null, fx: { cmd: 0x14, val: 0x40 } },
  64,
  6,
);
check('a saved reserved K stays typeable and stored', savedReserved.fx?.cmd === 0x14 && savedReserved.fx?.val === 0x40);

/* --------------------------------------------------------------- search */

check('search ignores case, spaces and hyphens', normalizeFxQuery('  Low-Pass  ') === 'lowpass');
check('search G finds Low-pass first', searchStepFx('G')[0]?.cmd === 0x10);
check('search g finds Low-pass first', searchStepFx('g')[0]?.cmd === 0x10);
check('search G40 finds Low-pass first', searchStepFx('G40')[0]?.cmd === 0x10);
check('search 037 finds Arpeggio first', searchStepFx('037')[0]?.cmd === 0x0);
check(
  'search low pass / low-pass / lowpass finds Low-pass',
  searchStepFx('low pass').some((entry) => entry.cmd === 0x10) &&
    searchStepFx('low-pass').some((entry) => entry.cmd === 0x10) &&
    searchStepFx('LOWPASS').some((entry) => entry.cmd === 0x10),
);
const ALIAS_TARGETS: ReadonlyArray<readonly [string, readonly number[]]> = [
  ['cutoff', [0x10, 0x11, 0x12]],
  ['filter', [0x10, 0x11, 0x12, 0x13]],
  ['portamento', [0x3]],
  ['glide', [0x3]],
  ['vibrato', [0x4]],
  ['volume slide', [0x5]],
  ['balance', [0x6]],
  ['loop', [0x8, 0xd]],
  ['trim', [0xa]],
  ['order', [0xb]],
  ['break', [0xc]],
  ['fine tune', [0xe]],
  ['tempo', [0xf]],
  ['bpm', [0xf]],
  ['overdrive', [0x13]],
  ['distortion', [0x13]],
  ['fade', [0x15]],
  ['arpeggio', [0x0]],
];
for (const [query, expected] of ALIAS_TARGETS) {
  const found = searchStepFx(query).map((entry) => entry.cmd);
  check(`search "${query}" finds its command`, expected.every((cmd) => found.includes(cmd)));
}
const categoryCodes = (category: Parameters<typeof searchStepFx>[1]): string =>
  searchStepFx('', category)
    .map((entry) => entry.code)
    .join(',');
check('Pitch category lists 0,1,2,3,4,E', categoryCodes('pitch') === '0xy,1xx,2xx,3xx,4xy,Exx');
check('Level & pan category lists 5,6,A,L', categoryCodes('level') === '5xy,6xx,Axx,Lxx');
check('Filters & drive category lists G,H,I,J', categoryCodes('filters') === 'Gxx,Hxx,Ixx,Jxx');
check('Sample category lists 7,8,9,D', categoryCodes('sample') === '7xx,8xx,9xx,Dxx');
check('Song category lists B,C,F', categoryCodes('song') === 'Bxx,Cxx,Fxx');
check('All category lists all 21', searchStepFx('', 'all').length === 21);
check('category filter combines with search', searchStepFx('cutoff', 'filters').every((entry) => entry.category === 'filters') && searchStepFx('cutoff', 'sample').length === 0);
check('a query with no match returns no results', searchStepFx('zzzz').length === 0 && searchStepFx('not-a-command').length === 0);

/* ------------------------------------------ value controls and readouts */

check('parse a hex byte', parseFxByteText('40') === 0x40 && parseFxByteText('f') === 15);
check('reject bad hex bytes', parseFxByteText('') === null && parseFxByteText('zz') === null && parseFxByteText('100') === null);
check('format bytes and codes', formatFxByte(5) === '05' && formatStepFx(0x10, 0x40) === 'G40');
check(
  'parse full codes including reserved K',
  parseFxCodeText('g40')?.cmd === 0x10 &&
    parseFxCodeText('g40')?.val === 0x40 &&
    parseFxCodeText('K40')?.cmd === 0x14 &&
    parseFxCodeText('X00') === null,
);
check('volume percent maps to the A byte', fxVolumeByte(100) === 0x40 && fxVolumeByte(200) === 0x80 && fxVolumeByte(50) === 0x20);
check('detune cents map to the E byte', fxDetuneByte(0) === 0x80 && fxDetuneByte(-128) === 0 && fxDetuneByte(127) === 255 && fxDetuneByte(-8) === 0x78);
check('percent maps to a 00–FF byte', fxPercentByte(0) === 0 && fxPercentByte(100) === 255 && fxPercentByte(75) === 0xbf);
check('cutoff Hz maps back to its byte', stepCutoffByte(20) === 0 && stepCutoffByte(20000) === 255 && stepCutoffByte(stepCutoff(64)) === 64 && stepCutoffByte(stepCutoff(128)) === 128);
check('Hz formatting', formatHz(113.23) === '113 Hz' && formatHz(641.08) === '641 Hz' && formatHz(1500) === '1.5 kHz' && formatHz(20000) === '20 kHz');
check('speed/tempo control maps into its ranges', fxSpeedTempoByte('speed', 6) === 6 && fxSpeedTempoByte('speed', 99) === 31 && fxSpeedTempoByte('tempo', 132) === 132 && fxSpeedTempoByte('tempo', 1) === 32);
check('arpeggio readout', fxReadout(0x0, 0x37) === '+3 / +7 degrees' && fxReadout(0x0, 0) === 'Root only');
check('slide readouts', fxReadout(0x1, 0x10) === '+16 cents/tick' && fxReadout(0x2, 0x20) === '−32 cents/tick');
check('glide readout', fxReadout(0x3, 0) === 'Instrument Glide' && fxReadout(0x3, 0x10) === '16 ticks');
check('vibrato readout', fxReadout(0x4, 0x48) === 'speed 4, depth 8');
check('volume slide readout', fxReadout(0x5, 0x04) === '−8.3% per tick' && fxReadout(0x5, 0x40) === '+8.3% per tick' && fxReadout(0x5, 0) === 'No change');
check('pan readout', fxReadout(0x6, 0) === 'Left' && fxReadout(0x6, 0x80) === 'Centre' && fxReadout(0x6, 0xff) === 'Right' && fxReadout(0x6, 0x40) === '50% left' && fxReadout(0x6, 0xc0) === '50% right');
check('sample window readout', fxReadout(0x7, 0xc0) === '75%' && fxReadout(0x9, 0) === '0%' && fxReadout(0xd, 0xff) === '100%');
check('volume readout', fxReadout(0xa, 0x40) === '100%' && fxReadout(0xa, 0x80) === '200%' && fxReadout(0xa, 0xff) === '200% (clamped)' && fxReadout(0xa, 0) === '0% (silence)');
check('order and break readouts', fxReadout(0xb, 2) === 'Slot 2' && fxReadout(0xc, 0x10) === 'Row 16');
check('detune readout', fxReadout(0xe, 0x88) === '+8 cents' && fxReadout(0xe, 0x78) === '−8 cents' && fxReadout(0xe, 0x80) === '0 cents');
check('speed/tempo readout', fxReadout(0xf, 0) === 'No change' && fxReadout(0xf, 6) === 'Speed 6 ticks/row' && fxReadout(0xf, 0x84) === '132 BPM');
check('cutoff readout', [0x10, 0x11, 0x12].every((cmd) => fxReadout(cmd, 0) === formatHz(stepCutoff(0)) && fxReadout(cmd, 255) === formatHz(stepCutoff(255))));
check('drive readout', fxReadout(0x13, 0) === '0%' && fxReadout(0x13, 0x80) === '50%' && fxReadout(0x13, 0xff) === '100%');
check('fade readout', fxReadout(0x15, 0, { speed: 6 }) === 'One-row fade (6 ticks)' && fxReadout(0x15, 0x10, { speed: 6 }) === '16 ticks' && fxReadout(0x15, 0, { speed: 4 }) === 'One-row fade (4 ticks)');
check(
  'status line names the command and its result',
  fxStatusText(0x10, 0x40) === `FX G40 · Low-pass · ${formatHz(stepCutoff(0x40))}` &&
    fxStatusText(0x15, 0, { speed: 6 }) === 'FX L00 · Fade out · One-row fade (6 ticks)',
);

/* ------------------------------------------------------- manual and wiring */

const generatedManual = manualMarkdown();
const manual = readFileSync('docs/MANUAL.md', 'utf8');
check('docs/MANUAL.md matches the generated manual', manual === generatedManual);
check('manual has the generated FX heading and table header', manual.includes(`### ${FX_REFERENCE_HEADING}`) && manual.includes('| Code | Command | Value and range | Example | Timing |'));
for (const entry of STEP_FX) {
  check(
    `manual includes ${entry.code} ${entry.name}`,
    manual.includes(`| \`${entry.code}\` | ${entry.name} | ${entry.range} |`) &&
      entry.examples.every((example) => manual.includes(`\`${example.code}\`: ${example.note}`)),
  );
}
check('manual no longer has the old Portamento row', !manual.includes('| `3xx` | Portamento |'));
check('manual describes typed reserved codes and the picker', manual.includes('Unused effect FX K') && manual.includes('FX…'));

const html = readFileSync('index.html', 'utf8');
const mainSrc = readFileSync('src/main.ts', 'utf8');
const guideSrc = readFileSync('src/guide.ts', 'utf8');
const patternSrc = readFileSync('src/pattern.ts', 'utf8');
const css = readFileSync('src/style.css', 'utf8');
check('Pattern toolbar has the FX… button', html.includes('id="btn-fx-picker"') && html.includes('>FX…</button>'));
check('Help sheet points to the Guide FX reference instead of a second table', html.includes('Guide → FX') && !html.includes('<code>0xy</code> arpeggio'));
check('pattern grid handles FX double-clicks and calls the picker host', patternSrc.includes("addEventListener('dblclick'") && patternSrc.includes('this.host.onFxPicker?.(row, track)') && patternSrc.includes('this.colAt(x, track) !== 3'));
check('pattern grid reports reserved typed codes', patternSrc.includes('Unused effect FX ${fxCode(code)}'));
check('main wires the picker from the toolbar, double-click, F1 and Guide', mainSrc.includes("new FxPicker({") && mainSrc.includes("document.getElementById('btn-fx-picker')") && mainSrc.includes('onFxPicker(row: number, track: number)') && mainSrc.includes("guide.show('fx', cell?.fx?.cmd ?? null)"));
check('picker apply writes the cell once and reports the readout', mainSrc.includes('cell.fx = { cmd: fx.cmd, val: fx.val & 0xff }') && mainSrc.includes('view.placeCursor(row, track, 3)') && mainSrc.includes('fxStatusText(cell.fx.cmd, cell.fx.val'));
check('Guide has the shared FX reference tab', guideSrc.includes("['fx', 'FX']") && guideSrc.includes('new FxReferencePanel({ mode: \'reference\'') && guideSrc.includes('panel.focusSearch()') && guideSrc.includes('panel.revealSelected()'));
const fxRefSrc = readFileSync('src/fxreference.ts', 'utf8');
check(
  'Guide FX reference is read-only with a static code badge',
  fxRefSrc.includes("this.mode === 'picker' ? formatStepFx(entry.cmd, this.value) : entry.code") &&
    fxRefSrc.includes("if (this.mode === 'picker') {\n      const readoutRow") &&
    fxRefSrc.includes("if (this.mode === 'picker') {\n      const actions"),
);
check('selected search result scrolls into view', fxRefSrc.includes("scrollIntoView({ block: 'nearest' })") && fxRefSrc.includes('revealSelected(): void'));
check('F1 only opens the FX reference from the pattern editor', mainSrc.includes("!document.body.classList.contains('mixer-view')"));
check('FX reference and picker styles exist', css.includes('.fx-reference') && css.includes('.fx-results') && css.includes('.fx-picker-modal') && css.includes('.fx-actions'));

if (failed > 0) {
  console.error(`stepfx: ${failed} check(s) failed`);
  process.exit(1);
}
console.log('stepfx checks pass');
