// PaulStretch settings and what the sequencer sends to the host.
import { Sequencer, type Msg } from '../src/sequencer';
import { defaultInstrument, type Song } from '../src/song';
import { clipPitchRate, clipRate } from '../src/timing';
import {
  defaultPaulStretch,
  normalisePaulStretch,
  PS_WINDOWS,
  psStretchRange,
} from '../src/paulstretch';

let failed = 0;
function check(name: string, ok: boolean): void {
  if (ok) return;
  failed += 1;
  console.error(`paulstretch: ${name}`);
}

{
  const d = defaultPaulStretch();
  check('default is Stretch mode at 8x', d.mode === 0 && d.stretch === 8);
  check('default FFT is 4096 Hann', d.windowSize === 4096 && d.window === 2);
  check('five window types', PS_WINDOWS.length === 5);
  const hyper = normalisePaulStretch({ ...d, mode: 1, stretch: 1e15 });
  check('HyperStretch keeps extreme amounts', hyper.stretch === 1e15);
  const shorten = normalisePaulStretch({ ...d, mode: 2, stretch: 0.25 });
  check('Shorten keeps ratios below one', shorten.stretch === 0.25);
  const clampMode0 = normalisePaulStretch({ ...d, mode: 0, stretch: 1e9 });
  check('Stretch mode caps at 10,000', clampMode0.stretch === 10000);
  check('Shorten range is below one', psStretchRange(2).max === 1 && psStretchRange(2).min === 0.01);
  const ws = normalisePaulStretch({ ...d, windowSize: 5000 });
  check('FFT size snaps to a power of two', ws.windowSize === 4096 || ws.windowSize === 8192);
  const clamped = normalisePaulStretch({
    ...d,
    onset: 5,
    window: 9,
    octave: [9, -9, 2, 0, 0, 0],
    harmonics: { freq: 0, bandwidth: -5, count: 500, gauss: true },
    filter: { low: -10, high: 99999, hdamp: 9, stop: true },
    freeFilter: { enabled: true, smooth: 3, cosine: true, points: [[-2, 5], [0.5, 0.25]] },
  });
  check('onset clamps below one', clamped.onset > 0.99 && clamped.onset < 1);
  check('window clamps to the five types', clamped.window === 4);
  check('octave levels clamp', clamped.octave[0] === 4 && clamped.octave[1] === -4 && clamped.octave[2] === 2);
  check('harmonics clamp', clamped.harmonics.freq === 10 && clamped.harmonics.bandwidth === 0 && clamped.harmonics.count === 100 && clamped.harmonics.gauss);
  check('filter clamps', clamped.filter.low === 0 && clamped.filter.high === 24000 && clamped.filter.hdamp === 2 && clamped.filter.stop);
  const curve = clamped.freeFilter;
  check('curve points clamp to 0..1', curve.points[0]![0] === 0 && curve.points[0]![1] === 1 && curve.points[1]![0] === 0.5 && curve.points[1]![1] === 0.25);
  check('curve keeps smooth and cosine', curve.smooth === 1 && curve.cosine && curve.enabled);
  check('empty settings become defaults', normalisePaulStretch(undefined).stretch === 8);
}

function songWithZone(ps?: ReturnType<typeof normalisePaulStretch>): Song {
  const inst = defaultInstrument();
  inst.source = 'sample';
  inst.zones = [
    {
      sampleId: 's',
      lo: 0,
      hi: 127,
      root: 0,
      mute: false,
      gain: 0,
      tune: 0,
      velLo: 0,
      velHi: 127,
      start: 0,
      end: 0,
      loop: { on: false, start: 0, end: 0 },
      ...(ps ? { ps } : {}),
    },
  ];
  const row = Array.from({ length: 1 }, () => ({ note: null as number | null, inst: null as number | null, vol: null as number | null, fx: null }));
  return {
    title: 't',
    bpm: 120,
    speed: 6,
    tuning: { name: '12-EDO', type: 'edo', divisions: 12, periodCents: 1200, rootHz: 16.35, steps: null },
    tracks: [{ name: 'A', gain: 0.8, pan: 0.5, mute: false, solo: false, sends: [0, 0, 0, 0], voices: 4 }],
    instruments: [inst],
    patterns: [{ name: 'P0', lines: 16, rows: Array.from({ length: 16 }, () => row.map(() => ({ ...row[0]! }))) }],
    order: [0],
    loopSong: false,
    loopPattern: false,
    masterGain: 0.9,
    returns: [],
    audioTracks: [{ name: 'Audio 1', gain: 1, mute: false, punch: false, punchIn: 0, punchOut: 64 }],
    samples: { s: { name: 's', rate: 48000, pcm: [new Float32Array(4800)] } },
  } as unknown as Song;
}

/** Collect the first notes of a song's first rows, from the sequencer. */
function play(song: Song, rows = 4): Msg[] {
  const seq = new Sequencer(song, 0, 0, 48_000, { loopSong: false, loopPattern: false });
  const out: Msg[] = [];
  for (let i = 0; i < rows * Math.max(1, song.speed) + 4; i++) {
    const step = seq.next();
    if (!step) break;
    out.push(...step.msgs);
  }
  return out;
}

function sampleOf(m: Msg): Record<string, unknown> | undefined {
  const p = m.p as { sample?: Record<string, unknown> } | undefined;
  return p?.sample;
}

{
  // A zone with PaulStretch settings sends them with every note it answers.
  const ps = normalisePaulStretch({ ...defaultPaulStretch(), stretch: 32, mode: 1, binauralOn: true });
  const s = songWithZone(ps);
  s.patterns[0]!.rows![0]![0]!.note = 0 as never;
  const msgs = play(s, 2);
  const on = msgs.find((m) => m.t === 'on');
  const sample = on ? sampleOf(on) : undefined;
  check('zone note carries a sample', !!sample);
  const sentPs = sample?.ps as Record<string, unknown> | undefined;
  check('zone note carries PaulStretch settings', !!sentPs);
  check('stretch amount reaches the host', sentPs?.stretch === 32 && sentPs?.mode === 1);
  check('binaural flag reaches the host', sentPs?.binauralOn === true);
  check('sample ratio stays the zone ratio', Math.abs(Number(sample?.ratio) - 1) < 1e-9);
  check('zone note carries its live PaulStretch tag', sample?.psKey === 'zone:0');
}

{
  // Even a plain zone note carries its tag, so turning PaulStretch on while the
  // note is held can start the voice.
  const s = songWithZone();
  s.patterns[0]!.rows![0]![0]!.note = 0 as never;
  const on = play(s, 2).find((m) => m.t === 'on');
  check('plain zone note still carries its tag', sampleOf(on!)?.psKey === 'zone:0');
}

{
  // A PaulStretch clip: the pitch sets the input rate, the stretch amount is
  // spectral and lives in ps, so clipRate's tape stretch is not applied.
  const s = songWithZone();
  s.clips = [
    {
      sampleId: 's',
      row: 0,
      rows: 8,
      gain: 1,
      pitch: 1200,
      stretch: 2,
      mode: 'paulstretch',
      ps: normalisePaulStretch({ ...defaultPaulStretch(), stretch: 16 }),
    },
  ];
  const msgs = play(s, 2);
  const on = msgs.find((m) => m.t === 'on' && typeof m.tr === 'number' && m.tr > 16);
  const sample = on ? sampleOf(on) : undefined;
  const sentPs = sample?.ps as Record<string, unknown> | undefined;
  check('clip note reaches the host', !!sample && !!sentPs);
  check('clip ps stretch wins', sentPs?.stretch === 16);
  check('clip input rate is the pitch rate only', Math.abs(Number(sample?.ratio) - 2) < 1e-9);
  check('clip note carries its live PaulStretch tag', sample?.psKey === 'clip:0');
  const clip = s.clips[0]!;
  check('clipPitchRate excludes tape stretch', Math.abs(clipPitchRate(clip) - 2) < 1e-9);
  check('clipRate still has pitch times stretch', Math.abs(clipRate(clip) - 4) < 1e-9);
}

{
  // A PaulStretch clip with no settings inherits the zone's; a resample clip
  // on the same zone does not, and keeps its tape rate.
  const zonePs = normalisePaulStretch({ ...defaultPaulStretch(), stretch: 5 });
  const s = songWithZone(zonePs);
  s.clips = [
    { sampleId: 's', row: 0, rows: 4, gain: 1, mode: 'paulstretch' },
    { sampleId: 's', row: 0, rows: 4, gain: 1, mode: 'resample', track: 1, pitch: 1200, stretch: 2 },
  ];
  const msgs = play(s, 2);
  const ons = msgs.filter((m) => m.t === 'on' && typeof m.tr === 'number' && m.tr > 16);
  const psOn = ons.map(sampleOf).find((x) => x?.ps);
  const plain = ons.map(sampleOf).find((x) => !x?.ps);
  check('clip inherits the zone PaulStretch', (psOn?.ps as Record<string, unknown> | undefined)?.stretch === 5);
  check('resample clip on a PS zone keeps the plain head', !!plain && plain.ps === undefined);
  check('resample clip rate is pitch times stretch', Math.abs(Number(plain?.ratio) - 4) < 1e-9);
  check('PS clip on the shared zone has its own tag', psOn?.psKey === 'clip:0');
  check('resample clip has its own tag', plain?.psKey === 'clip:1');
}

if (failed > 0) {
  console.error(`paulstretch: ${failed} check(s) failed`);
  process.exit(1);
}
console.log('paulstretch: settings, zone notes and clip payloads ok');
