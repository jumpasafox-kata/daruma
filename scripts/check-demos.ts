// The demo and tutorial songs are ordinary project data, so a typo in a degree,
// a chord voice, an `at` offset or an automation row is a silent musical
// mistake. These checks pin the shape of each song and run every order slot
// through the real sequencer: a song that cannot schedule a note is not a demo.
import { AUTO_TARGETS, isTrackTarget } from '../src/automation';
import { demoFor, TUTORIALS, type TutorialFocus, type TutorialKind } from '../src/demos';
import { euclidRows } from '../src/euclid';
import { cellNotes, NOTE_CUT, NOTE_OFF, trackVoices, type Cell, type Pattern, type Song } from '../src/song';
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

  const expectedLines = tutorial.kind === 'tutorial-techno' ? 64 : 32;
  for (const [index, pattern] of song.patterns.entries()) {
    check(`${tutorial.kind} pattern ${index} has a name`, pattern.name.length > 0);
    check(`${tutorial.kind} pattern ${index} length`, pattern.lines === expectedLines);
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
  } else if (tutorial.kind === 'tutorial-techno') {
    check('techno is 132 BPM', song.bpm === 132);
    check('techno is 12-EDO', song.tuning.type === 'edo' && song.tuning.divisions === 12);
    check('techno has four patterns', song.patterns.length === 4);
    check(
      'techno pattern names',
      song.patterns.map((pattern) => pattern.name).join(',') === 'A Intro,B Groove,C Drop,D Break',
    );
    check('techno order is 28 slots', song.order.length === 28);
    check(
      'techno order form',
      song.order.join(',') === [
        0, 0, 0, 0,
        1, 1, 1, 1,
        2, 2, 2, 2, 2, 2, 2, 2,
        3, 3, 3, 3,
        2, 2, 2, 2,
        0, 0, 0, 0,
      ].join(','),
    );
    check('techno has clap stacks', f.dups > 0);
    check('techno has gates', f.gates > 0);
    check('techno has chords', f.chords > 0);
    check('techno has sends', f.sends > 0);
    check('techno has VCAs', f.vcas > 0);
    const duck = (song.instruments[0]?.fx ?? []).find((device) => device.kind === 'sidechain');
    check('techno bass sidechain', duck?.key === 5);
    check('techno bass sidechain depth', duck?.duckDepth === 0.55);
    check('techno bass sidechain times', duck?.attack === 0.005 && duck?.release === 0.12);

    // The loop's exact cells: a wrong row, level, gate or FX byte fails here,
    // not only in the one-off generator outside the build.
    const loop = song.patterns.find((pattern) => pattern.name === 'C Drop')!;
    const groove = song.patterns.find((pattern) => pattern.name === 'B Groove')!;
    const intro = song.patterns.find((pattern) => pattern.name === 'A Intro')!;
    const brk = song.patterns.find((pattern) => pattern.name === 'D Break')!;
    const cellAt = (pattern: Pattern, row: number, track: number): Cell =>
      pattern.rows[row]![track]!;

    const kickRows = loop.rows
      .map((row, index) => ({ row, index }))
      .filter(({ row }) => row[0]!.note !== null);
    check('techno kick count', kickRows.length === 16);
    check(
      'techno kick cells',
      kickRows.every(({ row, index }) =>
        index % 4 === 0 &&
        row[0]!.note === 36 &&
        row[0]!.inst === 5 &&
        row[0]!.vol === 0x38 &&
        row[0]!.fx?.cmd === 0x13 &&
        row[0]!.fx?.val === 0x30,
      ),
    );
    for (const row of [4, 12, 20, 28, 36, 44, 52]) {
      const cell = cellAt(loop, row, 1);
      check(`techno clap ${row}`, cell.note === 48 && cell.inst === 6 && cell.vol === 0x2a);
      check(
        `techno clap ${row} stack`,
        cell.dup?.count === 2 &&
          cell.dup?.time === 2 &&
          cell.dup?.chance === 1 &&
          cell.dup?.vel === 0.6 &&
          cell.dup?.pitch === 0,
      );
    }
    for (const row of [60, 62]) {
      const cell = cellAt(loop, row, 1);
      check(
        `techno fill ${row}`,
        cell.note === 48 && cell.inst === 6 && cell.vol === 0x20 && !cell.dup,
      );
    }
    for (let row = 0; row < 64; row += 2) {
      const cell = cellAt(loop, row, 2);
      check(`techno hat ${row}`, cell.note === 60 && cell.inst === 7);
      check(`techno hat ${row} level`, cell.vol === (row % 4 === 0 ? 0x10 : 0x18));
    }
    const bassLine: Array<[number, number]> = [
      [2, 24], [6, 24], [10, 27], [14, 31],
      [18, 24], [22, 34], [26, 27], [30, 31],
      [34, 24], [38, 24], [42, 27], [46, 31],
      [50, 24], [54, 24], [58, 27], [62, 34],
    ];
    for (const [row, note] of bassLine) {
      const cell = cellAt(loop, row, 3);
      check(
        `techno bass ${row}`,
        cell.note === note && cell.inst === 0 && cell.vol === 0x2a && cell.len === 3,
      );
      check(`techno bass ${row} filter`, cell.fx?.cmd === 0x10 && cell.fx?.val === 0x80);
    }
    const cm = cellAt(loop, 6, 4);
    const ab = cellAt(loop, 30, 4);
    check(
      'techno Cm stab',
      cm.note === 36 && cm.chord?.join(',') === '39,43' && cm.inst === 3 && cm.len === 3,
    );
    check(
      'techno Ab stab',
      ab.note === 32 && ab.chord?.join(',') === '36,39' && ab.inst === 3 && ab.len === 3,
    );
    const bellRows = loop.rows
      .map((row, index) => (row[6]!.note !== null ? index : -1))
      .filter((index) => index >= 0);
    check('techno bell is E(5,16)', bellRows.join(',') === euclidRows(5, 16, 0, 64).join(','));
    check(
      'techno bell cells',
      bellRows.every((row) => {
        const cell = cellAt(loop, row, 6);
        return cell.note === 60 && cell.inst === 4 && cell.vol === 0x10;
      }),
    );
    check(
      'techno B clears stab and bell',
      groove.rows.every((row) => row[4]!.note === null && row[6]!.note === null),
    );
    check(
      'techno A is kick and hats',
      intro.rows.every((row) => [1, 3, 4, 6].every((track) => row[track]!.note === null)),
    );
    const pad = cellAt(brk, 0, 5);
    check(
      'techno break pad',
      pad.note === 36 &&
        pad.chord?.join(',') === '39,43' &&
        pad.inst === 2 &&
        pad.len === 384 &&
        pad.vol === 0x24,
    );
    check(
      'techno break keeps hats and bell',
      brk.rows.filter((row) => row[2]!.note !== null).length === 32 &&
        brk.rows.filter((row) => row[6]!.note !== null).length === 20,
    );
    check(
      'techno gains',
      song.tracks.map((track) => track.gain).join(',') ===
        [0.9, 0.65, 0.5, 0.8, 0.55, 0.4, 0.45, 0.4].join(','),
    );
    check(
      'techno pans',
      song.tracks.map((track) => track.pan).join(',') ===
        [0.5, 0.5, 0.58, 0.5, 0.42, 0.42, 0.62, 0.68].join(','),
    );
    check(
      'techno sends',
      song.tracks.map((track) => track.sends!.join('/')).join(',') ===
        [
          '0/0/0/0', '0.1/0/0/0', '0/0.15/0/0', '0/0/0/0',
          '0.3/0/0/0', '0.4/0/0/0', '0/0.2/0/0', '0.3/0/0/0',
        ].join(','),
    );
    check('techno VCAs', song.tracks.map((track) => track.vca).join(',') === '0,0,0,1,1,1,0,1');
    check(
      'techno Room return',
      song.returns![0]!.name === 'Room' &&
        song.returns![0]!.type === 'lowpass' &&
        song.returns![0]!.cutoff === 2500 &&
        song.returns![0]!.gain === 0.5 &&
        song.returns![0]!.res === 0.2,
    );
    check(
      'techno Air return',
      song.returns![1]!.name === 'Air' &&
        song.returns![1]!.type === 'highpass' &&
        song.returns![1]!.cutoff === 1800 &&
        song.returns![1]!.gain === 0.45 &&
        song.returns![1]!.res === 0.15,
    );
    check(
      'techno drum and tone VCAs',
      song.vcas![0]!.name === 'Drums' && song.vcas![1]!.name === 'Tonal',
    );
    check('techno focus is the Bb2', song.patterns[2]?.rows[22]?.[3]?.note === 34);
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
