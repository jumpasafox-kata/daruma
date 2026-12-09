// The demo and tutorial songs are ordinary project data, so a typo in a degree,
// a chord voice, an `at` offset or an automation row is a silent musical
// mistake. These checks pin the shape of each song and run every order slot
// through the real sequencer: a song that cannot schedule a note is not a demo.
import { AUTO_TARGETS, isTrackTarget } from '../src/automation';
import { demoFor, TUTORIALS, type TutorialFocus, type TutorialKind } from '../src/demos';
import { cellNotes, NOTE_CUT, NOTE_OFF, trackVoices, type Song } from '../src/song';
import { Sequencer } from '../src/sequencer';

let failed = 0;

function check(name: string, ok: boolean): void {
  if (ok) return;
  failed += 1;
  console.error(`demo: ${name}`);
}

function finite(value: unknown): boolean {
  return typeof value === 'number' && Number.isFinite(value);
}

const GUIDE_VIEWS = new Set(['pattern', 'arranger', 'roll', 'studio', 'mixer']);

function validateFocus(
  tutorial: (typeof TUTORIALS)[number],
  song: Song,
  label: string,
  focus: TutorialFocus,
): void {
  const prefix = `${tutorial.kind} ${label}`;
  check(
    `${prefix} pattern`,
    Number.isInteger(focus.pattern) && focus.pattern >= 0 && focus.pattern < song.patterns.length,
  );
  const pattern = song.patterns[focus.pattern];
  check(
    `${prefix} row`,
    Number.isInteger(focus.row) && focus.row >= 0 && focus.row < (pattern?.lines ?? 0),
  );
  check(
    `${prefix} track`,
    Number.isInteger(focus.track) && focus.track >= 0 && focus.track < song.tracks.length,
  );
  const cell = pattern?.rows[focus.row]?.[focus.track];
  check(
    `${prefix} has a note`,
    !!cell && (cell.note !== null || (cell.chord?.length ?? 0) > 0),
  );
  if (focus.auto) {
    check(`${prefix} automation target`, AUTO_TARGETS.some((target) => target.id === focus.auto));
    // Instrument lanes are filed under the focused cell's instrument, not its
    // track. A curve under another instrument renders an empty lane.
    const owner = isTrackTarget(focus.auto)
      ? focus.track
      : (cell?.inst ?? song.tracks[focus.track]?.inst ?? focus.track);
    check(
      `${prefix} automation lane belongs to its instrument`,
      (pattern?.automation ?? []).some(
        (curve) => curve.target === focus.auto && curve.inst === owner,
      ),
    );
  }
}

/** The guide is UI copy with coordinates; a stale row or view name would make
 *  its buttons point at nothing. Check it like the notes themselves. */
function validateGuide(tutorial: (typeof TUTORIALS)[number], song: Song): void {
  const guide = tutorial.guide;
  for (const key of ['listen', 'view', 'edit'] as const) {
    check(`${tutorial.kind} guide ${key} copy`, guide[key].trim().length > 0);
  }
  check(`${tutorial.kind} guide open view`, GUIDE_VIEWS.has(guide.openView));
  check(`${tutorial.kind} guide edit view`, GUIDE_VIEWS.has(guide.editView));
  validateFocus(tutorial, song, 'guide focus', guide.focus);
  if (guide.openFocus) validateFocus(tutorial, song, 'guide open focus', guide.openFocus);
}

function validateSong(tutorial: (typeof TUTORIALS)[number]): Song {
  const song = demoFor(tutorial.kind);
  check(`${tutorial.kind} title`, song.title === tutorial.title);
  check(`${tutorial.kind} tracks`, song.tracks.length === 8);
  check(`${tutorial.kind} patterns`, song.patterns.length >= 2);
  check(`${tutorial.kind} order`, song.order.length >= 2);
  check(`${tutorial.kind} returns`, (song.returns?.length ?? 0) === 4);
  check(`${tutorial.kind} vcas`, (song.vcas?.length ?? 0) === 4);

  for (const [index, pattern] of song.patterns.entries()) {
    check(`${tutorial.kind} pattern ${index} has a name`, pattern.name.length > 0);
    check(`${tutorial.kind} pattern ${index} length`, pattern.lines === 32);
    check(`${tutorial.kind} pattern ${index} rows`, pattern.rows.length === pattern.lines);
    for (let row = 0; row < pattern.lines; row++) {
      const cells = pattern.rows[row];
      check(`${tutorial.kind} pattern ${index} row ${row}`, (cells?.length ?? 0) === song.tracks.length);
      for (let track = 0; track < song.tracks.length; track++) {
        const cell = cells?.[track];
        if (!cell) continue;
        if (cell.note !== null && !Number.isInteger(cell.note)) {
          check(`${tutorial.kind} p${index} r${row} t${track} note integer`, false);
        } else if (cell.note !== null && cell.note < 0 && cell.note !== NOTE_OFF && cell.note !== NOTE_CUT) {
          check(`${tutorial.kind} p${index} r${row} t${track} note sentinel`, false);
        }
        if (cell.chord) {
          check(`${tutorial.kind} p${index} r${row} t${track} chord has a primary`, cell.note !== null && cell.note >= 0);
          check(`${tutorial.kind} p${index} r${row} t${track} chord not empty`, cell.chord.length > 0);
          for (const voice of cell.chord) {
            check(`${tutorial.kind} p${index} r${row} t${track} chord voice`, Number.isInteger(voice) && voice >= 0);
          }
          check(
            `${tutorial.kind} p${index} r${row} t${track} voices`,
            cellNotes(cell).length <= trackVoices(song.tracks[track]),
          );
        }
        if (cell.at !== undefined) {
          check(
            `${tutorial.kind} p${index} r${row} t${track} micro-time`,
            Number.isInteger(cell.at) && cell.at >= 0 && cell.at < song.speed,
          );
        }
        if (cell.len !== undefined) {
          check(`${tutorial.kind} p${index} r${row} t${track} gate`, Number.isInteger(cell.len) && cell.len > 0);
        }
        if (cell.dup) {
          const dup = cell.dup;
          check(
            `${tutorial.kind} p${index} r${row} t${track} dup voices`,
            trackVoices(song.tracks[track]) >= dup.count + 1,
          );
          check(`${tutorial.kind} p${index} r${row} t${track} dup count`, Number.isInteger(dup.count) && dup.count >= 0 && dup.count <= 8);
          check(`${tutorial.kind} p${index} r${row} t${track} dup time`, finite(dup.time) && dup.time > 0);
          check(`${tutorial.kind} p${index} r${row} t${track} dup chance`, finite(dup.chance) && dup.chance >= 0 && dup.chance <= 1);
          check(`${tutorial.kind} p${index} r${row} t${track} dup vel`, finite(dup.vel) && dup.vel >= 0 && dup.vel <= 1);
          check(`${tutorial.kind} p${index} r${row} t${track} dup pitch`, finite(dup.pitch));
        }
      }
    }
    for (const curve of pattern.automation ?? []) {
      check(
        `${tutorial.kind} automation target ${curve.target}`,
        AUTO_TARGETS.some((target) => target.id === curve.target),
      );
      check(
        `${tutorial.kind} automation owner ${curve.target}`,
        isTrackTarget(curve.target)
          ? curve.inst >= 0 && curve.inst < song.tracks.length
          : curve.inst >= 0 && curve.inst < song.instruments.length,
      );
      for (const point of curve.points) {
        check(
          `${tutorial.kind} automation point ${curve.target}`,
          Number.isInteger(point.row) && point.row >= 0 && point.row < pattern.lines,
        );
        check(`${tutorial.kind} automation value ${curve.target}`, finite(point.value) && point.value >= 0 && point.value <= 1);
      }
    }
  }

  for (const index of song.order) {
    check(`${tutorial.kind} order index`, index >= 0 && index < song.patterns.length);
  }
  for (const track of song.tracks) {
    check(`${tutorial.kind} track name`, track.name.length > 0);
    if (track.sends) {
      check(`${tutorial.kind} send count`, track.sends.length === 4);
      for (const level of track.sends) check(`${tutorial.kind} send level`, finite(level) && level >= 0 && level <= 1);
    }
    if (track.vca !== null && track.vca !== undefined) {
      check(`${tutorial.kind} vca index`, track.vca >= 0 && track.vca < song.vcas!.length);
    }
  }
  for (const point of song.tempoLane ?? []) {
    check(`${tutorial.kind} tempo row`, Number.isInteger(point.row) && point.row >= 0);
    check(`${tutorial.kind} tempo bpm`, finite(point.bpm) && point.bpm >= 20 && point.bpm <= 999);
  }
  return song;
}

function features(song: Song) {
  let chords = 0;
  let micro = 0;
  let gates = 0;
  let dups = 0;
  for (const pattern of song.patterns) {
    for (const row of pattern.rows) {
      for (const cell of row) {
        if (!cell) continue;
        if (cell.chord && cell.chord.length > 0) chords++;
        if (cell.at !== undefined) micro++;
        if (cell.len !== undefined) gates++;
        if (cell.dup) dups++;
      }
    }
  }
  return {
    chords,
    micro,
    gates,
    dups,
    automation: song.patterns.reduce((n, pattern) => n + (pattern.automation?.length ?? 0), 0),
    sends: song.tracks.filter((track) => (track.sends ?? []).some((level) => level > 0)).length,
    vcas: song.tracks.filter((track) => track.vca !== null && track.vca !== undefined).length,
    tempo: song.tempoLane?.length ?? 0,
  };
}

function scheduleCheck(song: Song, kind: string): void {
  const lines = song.patterns[0]?.lines ?? 0;
  let notes = 0;
  let filters = 0;
  // Every order slot and the whole pattern: pattern B is where the run and the
  // send automation live, and a song that only schedules its opening row is not
  // a working demo.
  for (let slot = 0; slot < song.order.length; slot++) {
    const seq = new Sequencer(song, slot, 0, 48000, { loopSong: false, loopPattern: false });
    let rows = 0;
    let slotNotes = 0;
    for (let i = 0; i < 8000 && rows < lines; i++) {
      const step = seq.next();
      if (!step) break;
      if (step.rowStart) rows++;
      for (const msg of step.msgs) {
        if (msg.t === 'on') {
          notes++;
          slotNotes++;
        }
        if (msg.t === 'filt') filters++;
      }
    }
    check(`${kind} order ${slot} schedules notes`, slotNotes > 0);
    check(`${kind} order ${slot} schedules rows`, rows === lines);
  }
  check(`${kind} schedules notes`, notes > 0);
  if (kind === 'tutorial-motion') check(`${kind} schedules filter lane`, filters > 0);
}

function validateTuningDemo(kind: '12' | '31' | '53'): void {
  const song = demoFor(kind);
  check(`${kind}-EDO demo title`, song.title.length > 0);
  check(`${kind}-EDO demo has a pattern`, song.patterns.length > 0);
  for (const [index, pattern] of song.patterns.entries()) {
    check(`${kind}-EDO demo pattern ${index} length`, pattern.lines === 64);
    check(`${kind}-EDO demo pattern ${index} rows`, pattern.rows.length === 64);
    const notes = pattern.rows.reduce(
      (n, row) => n + row.filter((cell) => cell?.note !== null).length,
      0,
    );
    check(`${kind}-EDO demo pattern ${index} has notes`, notes > 0);
  }
  for (const index of song.order) {
    check(`${kind}-EDO demo order index`, index >= 0 && index < song.patterns.length);
  }
  scheduleCheck(song, `${kind}-EDO demo`);
}

for (const tutorial of TUTORIALS) {
  const song = validateSong(tutorial);
  validateGuide(tutorial, song);
  const f = features(song);
  check(`${tutorial.kind} pattern names`, song.patterns[0]!.name.startsWith('A') && song.patterns[1]!.name.startsWith('B'));
  if (tutorial.kind === 'tutorial-grid') {
    check('grid has a chord cell', f.chords > 0);
    check('grid has two patterns', song.patterns.length === 2);
    check('grid order form', song.order.join(',') === '0,0,1,0');
    check('grid has no automation yet', f.automation === 0);
  } else if (tutorial.kind === 'tutorial-color') {
    check('color is 31-EDO', song.tuning.type === 'edo' && song.tuning.divisions === 31);
    check('color has chords', f.chords > 0);
    check('color has micro-time', f.micro > 0);
    check('color has gates', f.gates > 0);
    check('color has echoes', f.dups > 0);
    check('color has swing', (song.swing ?? 0) > 0 || song.tracks.some((track) => (track.swing ?? 0) > 0));
    const bars = [0, 8, 16, 24];
    const bass = bars.map((row) => song.patterns[0]!.rows[row]![0]!.note ?? -999);
    const chords = bars.map((row) => {
      const cell = song.patterns[0]!.rows[row]![1]!;
      return [cell.note ?? -999, ...(cell.chord ?? [])];
    });
    check('color roots are C2 Ab1 Eb2 Bb1', bass.join(',') === '62,52,70,57');
    for (let bar = 0; bar < bars.length; bar++) {
      const chord = chords[bar]!;
      check(`color ${bar} chord is a period above the bass`, chord[0]! - bass[bar]! === 31);
      check(`color ${bar} chord third`, chord[1]! - chord[0]! === (bar === 0 ? 8 : 10));
      check(`color ${bar} chord fifth`, chord[2]! - chord[0]! === 18);
    }
  } else {
    check('motion has automation', f.automation > 0);
    check('motion has sends', f.sends > 0);
    check('motion has vcas', f.vcas > 0);
    check('motion has a tempo lane', f.tempo > 0);
    check(
      'motion has a filter',
      song.instruments.some((instrument) => (instrument.fx ?? []).some((device) => device.kind === 'filtermangler')),
    );
  }
  scheduleCheck(song, tutorial.kind);
}

for (const kind of ['12', '31', '53'] as const) validateTuningDemo(kind);

check('tutorial catalogue unique', new Set(TUTORIALS.map((tutorial) => tutorial.kind)).size === TUTORIALS.length);

if (failed > 0) {
  console.error(`demo checks failed: ${failed}`);
  process.exit(1);
}
console.log('demo checks pass');
