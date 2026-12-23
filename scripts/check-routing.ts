// Modular routing, MIDI take tools and clip shaping checks.
import {
  applyPatchToMixer,
  audioRouteEdges,
  isAudioEdge,
  noteDestinations,
  normalisePatch,
  patchFromMixer,
  patchMatchesMixer,
} from '../src/routing';
import { settleTake, takeNoteLine, type MidiTakeNote } from '../src/miditake';
import { clipGainAt, clipRate } from '../src/timing';
import type { Song } from '../src/song';

let failed = 0;
function check(name: string, ok: boolean): void {
  if (ok) return;
  failed += 1;
  console.error(`routing: ${name}`);
}

function song(): Song {
  return {
    title: 't',
    bpm: 120,
    speed: 6,
    tuning: { name: '12-EDO', type: 'edo', divisions: 12, periodCents: 1200, rootHz: 16.35, steps: null },
    tracks: [
      { name: 'A', gain: 0.8, pan: 0.5, mute: false, solo: false, sends: [0.2, 0, 0, 0], voices: 4 },
      { name: 'B', gain: 1, pan: 0.5, mute: false, solo: false, sends: [0, 0, 0, 0], voices: 4, inst: 1 },
    ],
    instruments: [
      { name: 'I0' },
      { name: 'I1' },
    ],
    patterns: [{ name: 'P0', lines: 16, rows: [] as never }],
    order: [0],
    loopSong: false,
    loopPattern: false,
    masterGain: 0.9,
    returns: [{ name: 'A', gain: 0.85, pan: 0.5, type: 'none', cutoff: 1000, res: 0 }],
    audioTracks: [{ name: 'Audio 1', gain: 1, mute: false, punch: false, punchIn: 0, punchOut: 64 }],
  } as unknown as Song;
}

{
  const s = song();
  const g = patchFromMixer(s);
  check('from mixer marks audio routing', g.audioRouted === true);
  check('from mixer adds instrument and return audio edges', g.edges.filter((e) => e.kind === 'audio').length === 6);
  check('legacy fader edge remains', g.edges.some((e) => !e.kind && e.from === 'track:0' && e.to === 'master'));
  check('matches mixer after sync', patchMatchesMixer(s, g));
  s.tracks[0]!.gain = 0.3;
  check('mismatch after fader change', !patchMatchesMixer(s, g));
  check('write graph restores fader', applyPatchToMixer(s, g) && Math.abs(s.tracks[0]!.gain - 0.8) < 1e-9);
}

{
  const s = song();
  check('no patch means fixed mixer', audioRouteEdges(s) === null);
  s.patch = { nodes: [], edges: [] };
  check('patch without audio edges keeps fixed mixer', audioRouteEdges(s) === null);
  s.patch = normalisePatch({
    nodes: [
      { id: 'inst:0', kind: 'instrument', index: 0, name: 'I0' },
      { id: 'inst:1', kind: 'instrument', index: 1, name: 'I1' },
      { id: 'return:0', kind: 'return', index: 0, name: 'A' },
      { id: 'master', kind: 'master', index: 0, name: 'Master' },
      { id: 'track:0', kind: 'track', index: 0, name: 'A' },
    ],
    edges: [
      { from: 'inst:0', to: 'inst:1', gain: 0.5, kind: 'audio' },
      { from: 'inst:1', to: 'master', gain: 1, kind: 'audio' },
      { from: 'return:0', to: 'master', gain: 0.7, kind: 'audio' },
      { from: 'inst:1', to: 'inst:0', gain: 1, kind: 'audio' },
      { from: 'return:0', to: 'inst:0', gain: 1, kind: 'audio' },
      { from: 'track:0', to: 'inst:0', gain: 1, kind: 'note' },
    ],
  })!;
  check('normalise keeps audioRouted', s.patch.audioRouted === true);
  const routes = audioRouteEdges(s)!;
  check('valid audio edges survive', routes.length === 3);
  check('backward instrument edge dropped', !routes.some((e) => e.from === 'inst:1' && e.to === 'inst:0'));
  check('return to instrument dropped', !isAudioEdge(s, 'return:0', 'inst:0'));
  check('note edge not an audio route', !routes.some((e) => e.from === 'track:0'));
}

{
  const s = song();
  check('no note edges keeps natural routing', noteDestinations(s, 0) === null && noteDestinations(s, 1) === null);
  s.tracks[0]!.inst = 0;
  s.patch = normalisePatch({
    nodes: [
      { id: 'track:0', kind: 'track', index: 0, name: 'A' },
      { id: 'track:1', kind: 'track', index: 1, name: 'B' },
      { id: 'inst:0', kind: 'instrument', index: 0, name: 'I0' },
      { id: 'inst:1', kind: 'instrument', index: 1, name: 'I1' },
      { id: 'master', kind: 'master', index: 0, name: 'Master' },
    ],
    edges: [
      { from: 'track:0', to: 'inst:0', gain: 1, kind: 'note' },
      { from: 'track:0', to: 'inst:1', gain: 0.5, kind: 'note' },
      { from: 'track:0', to: 'track:1', gain: 0.25, kind: 'note' },
    ],
    audioRouted: false,
  });
  const dests = noteDestinations(s, 0)!;
  check('fan-out reaches both instruments', dests.some((d) => d.inst === 0 && d.gain === 1));
  check('track-to-track forwards to the target instrument', dests.some((d) => d.inst === 1 && Math.abs(d.gain - 0.75) < 1e-9));
  check('track with no note edges untouched', noteDestinations(s, 1) === null);
}

{
  const notes: MidiTakeNote[] = [
    { pattern: 0, row: 2, frac: 0.7, track: 0, degree: 36, vel: 0.8, inst: 0 },
    { pattern: 0, row: 2, frac: 0.2, track: 0, degree: 40, vel: 0.6, inst: 0 },
    { pattern: 0, row: 15, frac: 0.9, track: 1, degree: 48, vel: 0.9, inst: 1 },
  ];
  const lines = (): number => 16;
  const q = settleTake(notes, lines, { quantize: true, monophonic: false });
  check('late note quantizes to next row', q[0]!.row === 3 && q[0]!.frac === 0);
  check('early note stays on its row', q[1]!.row === 2);
  check('last-row quantize clamps inside the pattern', q[2]!.row === 15);
  const raw = settleTake(notes, lines, { quantize: false, monophonic: false });
  check('quantize off keeps the heard row', raw[0]!.row === 2 && raw[1]!.row === 2);
  const mono = settleTake(notes, lines, { quantize: false, monophonic: true });
  check('monophonic keeps one note per track and row', mono.length === 2);
  check('monophonic keeps the newest note', mono.some((n) => n.degree === 40) && !mono.some((n) => n.degree === 36));
  check('take line names the row one based', takeNoteLine(notes[0]!, 'P0', 'A').includes('row 3'));
}

{
  const clip = { sampleId: 's', row: 4, rows: 16, gain: 0.8, fadeIn: 4, fadeOut: 4, pitch: 1200, stretch: 2 };
  check('fade-in starts quiet', clipGainAt(clip, 4) < clipGainAt(clip, 8));
  check('fade-out ends quiet', clipGainAt(clip, 19) < clipGainAt(clip, 15));
  check('middle plays at the clip gain', Math.abs(clipGainAt(clip, 12) - 0.8) < 1e-9);
  check('pitch and stretch multiply the rate', Math.abs(clipRate(clip) - 4) < 1e-9);
}

if (failed > 0) {
  console.error(`routing: ${failed} check(s) failed`);
  process.exit(1);
}
console.log('routing: modular routes, MIDI take tools and clip shaping ok');
