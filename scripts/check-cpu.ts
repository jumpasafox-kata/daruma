// CPU estimate and freeze-placement checks. These are the pure rules behind the
// Load panel; the bounce itself is native and is exercised in the app.
import { estimateCpu, estimateTrackCpu, masterHeadroom } from '../src/cpu';
import {
  adoptFrozenLane,
  chooseFreezeLane,
  exclusiveTrackInstruments,
  frozenTrackForClip,
  rowsForSeconds,
} from '../src/freeze';
import { makePluginDevice } from '../src/fx';
import { base64ToBytes, bytesToBase64, makeZone } from '../src/samples';
import { blankSong, emptyCell, frozenLaneAudible, trackAudible, type Song } from '../src/song';

let failed = 0;
function check(name: string, ok: boolean): void {
  if (ok) return;
  failed += 1;
  console.error(`cpu: ${name}`);
}

const song = blankSong();
const base = estimateTrackCpu(song, 0);
check('A track has a finite estimate', base.percent > 0 && Number.isFinite(base.percent));
const report = estimateCpu(song);
check('Every track appears in the report', report.tracks.length === song.tracks.length);
check(
  'The report is exactly the sum of its rows',
  Math.abs(report.total - report.tracks.reduce((sum, track) => sum + track.percent, 0)) < 0.11,
);

const voiced = blankSong();
const note = emptyCell();
note.note = 0;
voiced.patterns[0]!.rows[0]![0] = note;
voiced.tracks[0]!.voices = 1;
const narrow = estimateTrackCpu(voiced, 0);
voiced.tracks[0]!.voices = 8;
const wide = estimateTrackCpu(voiced, 0);
check(
  'Configured headroom alone does not change the estimate',
  Math.abs(narrow.percent - wide.percent) < 0.01,
);
const chordCell = emptyCell();
chordCell.note = 0;
chordCell.chord = [4, 7];
voiced.patterns[0]!.rows[0]![0] = chordCell;
const chord = estimateTrackCpu(voiced, 0);
check('A cell that sounds three voices costs more than one', chord.percent > wide.percent);

const pluginSong = blankSong();
pluginSong.instruments[0]!.plugin = 'com.example.synth';
pluginSong.instruments[0]!.pluginState = '';
pluginSong.instruments[0]!.fx = [makePluginDevice('com.example.effect', 'Test effect')];
const plugin = estimateTrackCpu(pluginSong, 0);
check('A hosted plugin and insert raise the estimate', plugin.percent > base.percent);
check('The plugin count is reported', plugin.plugins === 1);

const frozenSong = blankSong();
frozenSong.tracks[0]!.freeze = {
  lane: 0,
  sampleId: 'frozen-1',
  instrument: 0,
  row: 0,
  rows: 128,
  laneGain: 0.9,
  laneMute: false,
  wasMuted: false,
};
const frozen = estimateTrackCpu(frozenSong, 0);
check('A frozen track is nearly free', frozen.frozen && frozen.percent < base.percent);
const movedFrozen = blankSong();
movedFrozen.tracks[0]!.freeze = { ...frozenSong.tracks[0]!.freeze!, lane: 0 };
movedFrozen.clips = [
  { sampleId: 'frozen-1', row: 0, rows: 128, gain: 1, track: 1, mode: 'resample', stretch: 1, pitch: 0 },
];
check(
  'Freeze ownership follows the sample, not the clip lane',
  frozenTrackForClip(movedFrozen, movedFrozen.clips[0]!) === 0,
);
check(
  'A clip with no frozen sample has no freeze owner',
  frozenTrackForClip(movedFrozen, { sampleId: 'other' }) === -1,
);
const adopted = blankSong();
adopted.tracks[0]!.gain = 0.8;
adopted.tracks[0]!.freeze = {
  lane: 0,
  sampleId: 'frozen-1',
  instrument: 0,
  row: 0,
  rows: 128,
  laneGain: 0.55,
  laneMute: false,
  wasMuted: false,
};
adopted.audioTracks[0] = { ...adopted.audioTracks[0]!, gain: 0.85, mute: false, freezeOf: 0 };
adopted.audioTracks[1] = { ...adopted.audioTracks[1]!, gain: 0.6, mute: true };
const adoptedClip = {
  sampleId: 'frozen-1',
  row: 0,
  rows: 128,
  gain: 1,
  track: 1,
  mode: 'resample' as const,
  stretch: 1,
  pitch: 0,
};
adopted.clips = [adoptedClip];
check('A moved frozen clip can take its lane', adoptFrozenLane(adopted, 0, adoptedClip));
check('The adopted freeze names the new lane', adopted.tracks[0]!.freeze?.lane === 1);
check(
  'The new lane follows the source fader',
  adopted.audioTracks[1]!.gain === 0.8 &&
    !adopted.audioTracks[1]!.mute &&
    adopted.audioTracks[1]!.freezeOf === 0,
);
check(
  'The old lane is restored',
  adopted.audioTracks[0]!.gain === 0.55 && adopted.audioTracks[0]!.freezeOf === undefined,
);
check(
  'The new lane keeps its own pre-freeze settings',
  adopted.tracks[0]!.freeze?.laneGain === 0.6 && adopted.tracks[0]!.freeze?.laneMute === true,
);
check('A frozen source never plays its notes', !trackAudible(frozenSong.tracks[0]!, false));
check('A frozen lane plays while its source was audible', frozenLaneAudible(frozenSong.tracks[0]!, false));
frozenSong.tracks[0]!.freeze.wasMuted = true;
check('A frozen lane stays silent when the source was muted', !frozenLaneAudible(frozenSong.tracks[0]!, false));

const headroom = masterHeadroom(0.5);
check('Half scale is 6 dB of headroom', headroom.db < -6 && headroom.db > -6.1 && !headroom.clip);
check('A peak at 0 dBFS clips', masterHeadroom(1).clip && masterHeadroom(1.2).clip);
check('Silence reads as -Infinity dB', masterHeadroom(0).db === -Infinity);

const lanes = blankSong();
check('A blank song offers audio lane 1', chooseFreezeLane(lanes) === 0);
lanes.clips = [
  { sampleId: 'a', row: 0, rows: 16, track: 0, mode: 'resample', stretch: 1, pitch: 0 },
];
check('A lane with a clip is skipped', chooseFreezeLane(lanes) === 1);
lanes.clips.push({ sampleId: 'b', row: 0, rows: 16, track: 1, mode: 'resample', stretch: 1, pitch: 0 });
check('No empty lane means freeze cannot start', chooseFreezeLane(lanes) === null);

const routed = blankSong();
routed.patterns[0]!.rows[0]![0] = { note: 0, inst: 0, vol: null, fx: null };
check('A one-track instrument is safe to suspend', exclusiveTrackInstruments(routed, 0).includes(0));
routed.patterns[0]!.rows[0]![1] = { note: 0, inst: 0, vol: null, fx: null };
check('Sharing an instrument keeps it out of the suspension', exclusiveTrackInstruments(routed, 0).length === 0);
check('An instrument shared by two tracks is not suspended', exclusiveTrackInstruments(routed, 1).length === 0);
routed.patterns[0]!.rows[0]![1] = { note: null, inst: null, vol: null, fx: null };
check('A one-track instrument is safe to suspend', exclusiveTrackInstruments(routed, 0).includes(0));
routed.samples = { s: { name: 'clip', rate: 48_000, pcm: [new Float32Array(16)] } };
routed.instruments[0]!.source = 'sample';
routed.instruments[0]!.zones = [makeZone('s', 24, 0, 96)];
routed.clips = [{ sampleId: 's', row: 0, rows: 4, track: 0, mode: 'resample', stretch: 1, pitch: 0 }];
check('An audio clip also keeps its instrument alive', exclusiveTrackInstruments(routed, 0).length === 0);

const timed: Song = blankSong();
timed.bpm = 120;
timed.speed = 4;
const rows = rowsForSeconds(timed, 2);
check('Two seconds at 120 BPM and four ticks is about 24 rows', rows >= 24 && rows <= 25);
check('A freeze always spans at least one row', rowsForSeconds(timed, 0) === 1);

// Longer than one encoder chunk, so interior padding would show here.
const pcmBytes = new Uint8Array(100_000);
for (let i = 0; i < pcmBytes.length; i++) pcmBytes[i] = (i * 37) & 255;
const encoded = bytesToBase64(pcmBytes);
const decoded = base64ToBytes(encoded);
let bytesMatch = decoded.length === pcmBytes.length;
for (let i = 0; bytesMatch && i < pcmBytes.length; i++) bytesMatch = decoded[i] === pcmBytes[i];
check('A multi-chunk base64 sample round-trips', bytesMatch);
const legacyChunks: string[] = [];
for (let i = 0; i < pcmBytes.length; i += 0x8000) {
  legacyChunks.push(btoa(String.fromCharCode(...pcmBytes.subarray(i, i + 0x8000))));
}
const legacy = base64ToBytes(legacyChunks.join(''));
let legacyMatch = legacy.length === pcmBytes.length;
for (let i = 0; legacyMatch && i < pcmBytes.length; i++) legacyMatch = legacy[i] === pcmBytes[i];
check('A legacy padded-chunk sample still loads', legacyMatch);

if (failed > 0) {
  console.error(`${failed} CPU check${failed === 1 ? '' : 's'} failed`);
  process.exit(1);
}
console.log('CPU and freeze checks pass');
