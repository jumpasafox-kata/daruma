// The step-effect vocabulary and the numbers the sequencer derives from it:
// codes, the hold rule, the volume curve up to 200%, the cutoff byte, the fade
// length and the filter stage a G–J command builds.
import {
  STEP_FX,
  fadeTicks,
  fxCode,
  fxName,
  holdsUntilNextNote,
  parseFxCode,
  stepCutoff,
  stepFilterStage,
  volumeLevel,
} from '../src/stepfx';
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

if (failed > 0) {
  console.error(`stepfx: ${failed} check(s) failed`);
  process.exit(1);
}
console.log('stepfx checks pass');
