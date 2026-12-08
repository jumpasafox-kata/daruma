/**
 * Generative minimal-techno rhythms, adapted from Firma Tovaren's "Hypnotic
 * Time Engine" for a tracker. The Max object is a realtime sequencer: six MIDI
 * voices, one 16th-note step at a time. A tracker has no separate clock — a
 * pattern is the time — so this compiles the same ideas into a fixed section:
 *
 * - six independent percussion voices, each with its own cycle, clock division,
 *   phase and start delay;
 * - Euclidean patterns with Fibonacci/golden rotations and syncopation;
 * - a seeded, reproducible composition (the seed is the whole history);
 * - a generative intro that starts on an auxiliary voice and lets the kick in
 *   after a Fibonacci-ish delay;
 * - classic 4/4 and breakbeat kick/snare variants;
 * - Fibonacci-scheduled evolution: mutations, combination changes, pauses and
 *   short global rests.
 *
 * The result is plain numbers and tracker cells. Nothing here touches audio or
 * the DOM, so a check can run a hundred seeds without a host.
 */

import { euclidMask } from './euclid';
import type { Cell } from './song';

export const GEN_STEPS_PER_BAR = 16;
export const GEN_MAX_BARS = 16;
export const GEN_VOICES = 6;

/** Fibonacci values the source uses for structural intervals. */
const FIB = [1, 2, 3, 5, 8, 13, 21, 34] as const;

/** Polymeter lengths from the source, all coprime enough to keep drifting. */
const LENGTH_POOL = [5, 6, 7, 9, 10, 11, 12, 13, 14, 15, 17, 18, 19, 21] as const;

/** Independent clock divisions: a voice plays every Nth step. */
const DIVISIONS = [1, 2, 3, 5, 8] as const;

const CLASSIC_KICK_STEPS: number[] = [0, 4, 8, 12];
const BREAK_KICK_STEPS: number[] = [0, 2, 6, 10, 13];
const BREAK_SNARE_STEPS: number[] = [2, 6, 10, 13];
const BREAK_INTERVALS = [8, 13, 21] as const;

/**
 * The six source roles, in source order. Track numbers are the tracks the
 * generator writes; notes are tracker degrees, not MIDI note numbers — the
 * tuning turns them into pitch. The drums in Daruma's default kit sit around
 * these degrees, and a user can retune any cell afterwards.
 */
const ROLE_DEFS = [
  { name: 'Kick', note: 36, velocity: 118, length: 16, density: 0.25, sync: 0.02, gate: 1 },
  { name: 'Perc 1', note: 43, velocity: 94, length: 15, density: 0.45, sync: 0.25, gate: 1 },
  { name: 'Clap', note: 48, velocity: 103, length: 13, density: 0.32, sync: 0.15, gate: 1 },
  { name: 'Perc 2', note: 55, velocity: 88, length: 11, density: 0.42, sync: 0.3, gate: 1 },
  { name: 'Hi-hat', note: 60, velocity: 75, length: 9, density: 0.58, sync: 0.32, gate: 1 },
  { name: 'Texture', note: 31, velocity: 84, length: 7, density: 0.34, sync: 0.24, gate: 2 },
] as const;

export interface GenerativeOptions {
  /** The whole composition is a pure function of this. */
  seed: number;
  /** Bars of 16 steps to write. */
  bars: number;
  /** Base density, 0.2–0.78. */
  density: number;
  /** How eagerly bars mutate, 0–1. */
  evolution: number;
  /** Start on an auxiliary voice and delay the kick. */
  intro: boolean;
  /** Schedule breakbeat bars and snare substitutions. */
  breakbeats: boolean;
}

export interface GenerativeVoice {
  name: string;
  track: number;
  /** Tracker degree written by this voice. */
  note: number;
  length: number;
  pulses: number;
  active: boolean;
  /** The current Euclidean mask, before per-bar mutations. */
  pattern: boolean[];
  velocity: number;
  /** Short gate in ticks, so a drum hit does not ring to the next event. */
  gate: number;
  /** Rotation into the pattern, in voice steps. */
  offset: number;
  /** Steps this voice sits out, counted down during the section. */
  pause: number;
  density: number;
  sync: number;
  division: number;
  phase: number;
  startDelay: number;
}

export interface GenerativeHit {
  /** Pattern row, from the top of the generated section. */
  row: number;
  bar: number;
  step: number;
  /** Index into `voices`. */
  voice: number;
  /** MIDI-style velocity, 1–127. */
  velocity: number;
}

export interface GenerativeSummary {
  introLead: string | null;
  kickEntryDelay: number;
  breakBars: number[];
  evolutions: number;
  mutations: number;
}

export interface GenerativeResult {
  options: GenerativeOptions;
  rows: number;
  voices: GenerativeVoice[];
  hits: GenerativeHit[];
  summary: GenerativeSummary;
}

interface Rng {
  next(): number;
  int(min: number, max: number): number;
  chance(probability: number): boolean;
}

function clamp(value: number, lo: number, hi: number): number {
  return Math.max(lo, Math.min(hi, value));
}

/** The source's Park–Miller generator, seeded so a run can be repeated. */
function makeRng(seed: number): Rng {
  let state = Math.floor(Math.abs(seed)) % 2147483647;
  if (state < 1) state = 1;
  const next = (): number => {
    state = (state * 16807) % 2147483647;
    return (state - 1) / 2147483646;
  };
  const int = (min: number, max: number): number => min + Math.floor(next() * (max - min + 1));
  return { next, int, chance: (probability: number) => next() < probability };
}

/** Keep a hand-typed seed or a stored one inside the generator's range. */
export function normalizeGenerativeOptions(
  options: Partial<GenerativeOptions> = {},
): GenerativeOptions {
  const seed = Number(options.seed);
  const bars = Number(options.bars);
  const density = Number(options.density);
  const evolution = Number(options.evolution);
  return {
    seed: Number.isFinite(seed) ? clamp(Math.round(seed), 1, 2147483646) : 1,
    bars: Number.isFinite(bars) ? Math.round(clamp(bars, 1, GEN_MAX_BARS)) : 4,
    density: Number.isFinite(density) ? clamp(density, 0.2, 0.78) : 0.54,
    evolution: Number.isFinite(evolution) ? clamp(evolution, 0, 1) : 0.65,
    intro: options.intro !== false,
    breakbeats: options.breakbeats !== false,
  };
}

function newVoice(index: number): GenerativeVoice {
  const def = ROLE_DEFS[index]!;
  return {
    name: def.name,
    track: index,
    note: def.note,
    length: def.length,
    pulses: 0,
    active: true,
    pattern: new Array<boolean>(def.length).fill(false),
    velocity: def.velocity,
    gate: def.gate,
    offset: 0,
    pause: 0,
    density: def.density,
    sync: def.sync,
    division: 1,
    phase: 0,
    startDelay: 0,
  };
}

function setLength(voice: GenerativeVoice, length: number): void {
  voice.length = Math.max(1, Math.round(length));
  voice.pattern = new Array<boolean>(voice.length).fill(false);
}

function calculatePulses(voice: GenerativeVoice, rng: Rng): number {
  if (voice.name === 'Kick') return 4;
  let pulses = Math.round(voice.length * voice.density) + rng.int(-1, 1);
  if (voice.name === 'Clap' || voice.name === 'Texture') pulses--;
  return clamp(pulses, 1, voice.length - 1);
}

/** Add a few off-grid hits and lose the occasional Euclidean one. */
function syncopate(voice: GenerativeVoice, rng: Rng): void {
  if (voice.name === 'Kick') return;
  const additions = rng.int(1, 3);
  for (let i = 0; i < additions; i++) {
    if (!rng.chance(voice.sync)) continue;
    const at = rng.int(0, voice.length - 1);
    if (!voice.pattern[at]) voice.pattern[at] = true;
  }
  for (let i = 0; i < voice.length; i++) {
    if (voice.pattern[i] && rng.chance(0.035)) voice.pattern[i] = false;
  }
}

/** Generate one voice's Euclidean figure with the source's golden rotation. */
function generateVoicePattern(voice: GenerativeVoice, rng: Rng): void {
  if (voice.name === 'Kick') {
    voice.pulses = 4;
    voice.pattern = new Array<boolean>(16).fill(false);
    for (const step of CLASSIC_KICK_STEPS) voice.pattern[step] = true;
    return;
  }
  voice.pulses = calculatePulses(voice, rng);
  const golden = Math.floor(voice.length * 0.6180339887);
  const rotation = (rng.int(0, voice.length - 1) + golden) % voice.length;
  voice.pattern = euclidMask(voice.pulses, voice.length, rotation);
  syncopate(voice, rng);
}

/** A new active set: the kick plus two to four auxiliary voices. */
function newCombination(voices: GenerativeVoice[], rng: Rng): void {
  for (const voice of voices) {
    voice.active = false;
    voice.pause = 0;
  }
  voices[0]!.active = true;
  const target = rng.int(3, 5);
  const available = [1, 2, 3, 4, 5];
  for (let i = available.length - 1; i > 0; i--) {
    const j = rng.int(0, i);
    [available[i], available[j]] = [available[j]!, available[i]!];
  }
  for (let i = 0; i < target - 1; i++) voices[available[i]!]!.active = true;
}

function randomizeSpeeds(voices: GenerativeVoice[], rng: Rng, startWindow: number): void {
  voices[0]!.division = 1;
  voices[0]!.phase = 0;
  voices[0]!.startDelay = 0;
  for (let i = 1; i < voices.length; i++) {
    const voice = voices[i]!;
    voice.division = DIVISIONS[rng.int(0, DIVISIONS.length - 1)]!;
    voice.phase = rng.int(0, voice.division - 1);
    voice.startDelay = rng.int(0, Math.max(0, startWindow));
  }
}

/** Every auxiliary voice gets a different length from the source's pool. */
function randomizePolymeter(voices: GenerativeVoice[], rng: Rng): void {
  const pool = [...LENGTH_POOL];
  for (let i = pool.length - 1; i > 0; i--) {
    const j = rng.int(0, i);
    [pool[i], pool[j]] = [pool[j]!, pool[i]!];
  }
  setLength(voices[0]!, 16);
  for (let i = 1; i < voices.length; i++) setLength(voices[i]!, pool[i - 1]!);
}

/** A new voice joins on a cycle no active voice is already using. */
function unusedLength(voices: GenerativeVoice[], rng: Rng): number {
  const used = new Set(voices.filter((voice) => voice.active).map((voice) => voice.length));
  const free = LENGTH_POOL.filter((length) => !used.has(length));
  const pool = free.length > 0 ? free : LENGTH_POOL;
  return pool[rng.int(0, pool.length - 1)]!;
}

function generateAllPatterns(voices: GenerativeVoice[], rng: Rng, baseDensity: number): void {
  for (let i = 0; i < voices.length; i++) {
    const voice = voices[i]!;
    voice.offset = i === 0 ? 0 : rng.int(0, voice.length - 1);
    voice.density = clamp(baseDensity + (rng.next() * 2 - 1) * 0.2, 0.18, 0.8);
    voice.pause = 0;
    generateVoicePattern(voice, rng);
  }
}

interface FibState {
  index: number;
  stride: number;
}

function initFibonacci(rng: Rng): FibState {
  const start = rng.int(1, FIB.length - 1);
  const stride = rng.int(1, 3);
  return { index: start, stride };
}

function fibNext(fib: FibState, rng: Rng): number {
  const value = FIB[fib.index]!;
  fib.index = (fib.index + fib.stride) % FIB.length;
  if (rng.chance(0.2)) fib.stride = rng.int(1, 3);
  return value;
}

function chooseBreakStart(bars: number, rng: Rng): number {
  if (bars < 4) return bars + 1;
  const first = [2, 3, 5][rng.int(0, 2)]!;
  return Math.min(first, bars - 1);
}

function nextBreakAfter(bar: number, bars: number, rng: Rng): number {
  const gap = BREAK_INTERVALS[rng.int(0, BREAK_INTERVALS.length - 1)]!;
  return bar + Math.max(2, Math.min(gap, bars - bar));
}

/** A bar's kick variation: usually the anchor, sometimes an extra or a skip. */
function prepareKickVariation(
  grooveMode: number,
  rng: Rng,
): { kickExtra: number; kickSkip: number } {
  let kickExtra = -1;
  let kickSkip = -1;
  if (grooveMode === 1) {
    if (rng.chance(0.07)) kickSkip = BREAK_KICK_STEPS[rng.int(0, BREAK_KICK_STEPS.length - 1)]!;
    if (rng.chance(0.06)) kickExtra = [1, 4, 8, 12, 15][rng.int(0, 4)]!;
  } else {
    if (rng.chance(0.025)) kickSkip = CLASSIC_KICK_STEPS[rng.int(0, CLASSIC_KICK_STEPS.length - 1)]!;
    if (rng.chance(0.075)) kickExtra = [2, 6, 10, 14][rng.int(0, 3)]!;
  }
  return { kickExtra, kickSkip };
}

function selectFillVoice(voices: GenerativeVoice[], rng: Rng): number {
  const available: number[] = [];
  for (let i = 1; i < voices.length; i++) {
    if (voices[i]!.active && voices[i]!.pause <= 0) available.push(i);
  }
  if (available.length === 0) return -1;
  return available[rng.int(0, available.length - 1)]!;
}

function mutateVoice(voice: GenerativeVoice, rng: Rng): boolean {
  if (voice.name === 'Kick') return false;
  const mutation = rng.int(0, 5);
  if (mutation === 0) {
    generateVoicePattern(voice, rng);
  } else if (mutation === 1) {
    voice.pattern[rng.int(0, voice.length - 1)] = true;
  } else if (mutation === 2) {
    const hits: number[] = [];
    voice.pattern.forEach((on, i) => {
      if (on) hits.push(i);
    });
    if (hits.length > 1) voice.pattern[hits[rng.int(0, hits.length - 1)]!] = false;
  } else if (mutation === 3) {
    const sources: number[] = [];
    voice.pattern.forEach((on, i) => {
      if (on) sources.push(i);
    });
    if (sources.length > 0) {
      const from = sources[rng.int(0, sources.length - 1)]!;
      const to = rng.int(0, voice.length - 1);
      voice.pattern[from] = false;
      voice.pattern[to] = true;
    }
  } else if (mutation === 4) {
    voice.offset = (voice.offset + rng.int(1, voice.length - 1)) % voice.length;
  } else {
    voice.density = clamp(voice.density + rng.int(-8, 8) / 100, 0.2, 0.78);
    generateVoicePattern(voice, rng);
  }
  return true;
}

function evolveCombination(voices: GenerativeVoice[], rng: Rng, entryStep: number): boolean {
  const active = voices.filter((voice) => voice.active).length;
  let addProbability = 0.52;
  if (active <= 3) addProbability = 0.72;
  if (active >= 5) addProbability = 0.2;
  const inactive = voices.map((voice, i) => (voice.active ? -1 : i)).filter((i) => i >= 0);
  if (rng.chance(addProbability) && active < 5 && inactive.length > 0) {
    const index = inactive[rng.int(0, inactive.length - 1)]!;
    if (index === 0) return false;
    const voice = voices[index]!;
    voice.active = true;
    voice.pause = 0;
    setLength(voice, unusedLength(voices, rng));
    voice.offset = rng.int(0, voice.length - 1);
    voice.density = 0.22 + rng.next() * 0.48;
    voice.division = DIVISIONS[rng.int(0, DIVISIONS.length - 1)]!;
    voice.phase = rng.int(0, voice.division - 1);
    // A voice added mid-section starts its clock at the bar it joins, not at
    // the top of the section; otherwise it enters at an arbitrary phase.
    voice.startDelay = entryStep;
    generateVoicePattern(voice, rng);
    return true;
  }
  if (active > 2) {
    const aux = voices
      .map((voice, i) => (i > 0 && voice.active ? i : -1))
      .filter((i) => i >= 0);
    if (aux.length > 0) {
      const index = aux[rng.int(0, aux.length - 1)]!;
      voices[index]!.active = false;
      voices[index]!.pause = 0;
      return true;
    }
  }
  return false;
}

function mutateSpeeds(voices: GenerativeVoice[], rng: Rng): boolean {
  const aux = voices
    .map((voice, i) => (i > 0 && voice.active ? i : -1))
    .filter((i) => i >= 0);
  if (aux.length === 0) return false;
  const count = rng.int(1, 2);
  for (let i = 0; i < count && aux.length > 0; i++) {
    const pick = rng.int(0, aux.length - 1);
    const index = aux.splice(pick, 1)[0]!;
    const voice = voices[index]!;
    voice.division = DIVISIONS[rng.int(0, DIVISIONS.length - 1)]!;
    voice.phase = rng.int(0, voice.division - 1);
  }
  return true;
}

function createPause(voices: GenerativeVoice[], rng: Rng, fib: FibState): boolean {
  const aux = voices
    .map((voice, i) => (i > 0 && voice.active ? i : -1))
    .filter((i) => i >= 0);
  if (aux.length === 0) return false;
  const voice = voices[aux[rng.int(0, aux.length - 1)]!]!;
  voice.pause = fibNext(fib, rng);
  return true;
}

/** The Fibonacci-scheduled bar-boundary evolution. */
function evolveSection(
  voices: GenerativeVoice[],
  rng: Rng,
  fib: FibState,
  evolution: number,
  density: { value: number; direction: number },
  entryStep: number,
): { evolutions: number; mutations: number; globalRest: number } {
  if (evolution <= 0) return { evolutions: 0, mutations: 0, globalRest: 0 };
  let mutations = 0;
  density.value += density.direction * 0.06;
  if (density.value >= 0.8) {
    density.value = 0.8;
    density.direction = -1;
  }
  if (density.value <= 0.3) {
    density.value = 0.3;
    density.direction = 1;
  }
  for (let i = 1; i < voices.length; i++) {
    const voice = voices[i]!;
    voice.density = clamp(voice.density + (density.value - voice.density) * 0.12, 0.18, 0.8);
  }

  const eligible = voices.filter((voice) => voice.active);
  // One mutation always; the second is what the Evolution control buys. With
  // the old unconditional 1–2, low and high settings mutated at the same rate.
  const count = 1 + (rng.chance(evolution) ? 1 : 0);
  for (let i = 0; i < count && eligible.length > 0; i++) {
    const voice = eligible[rng.int(0, eligible.length - 1)]!;
    if (mutateVoice(voice, rng)) mutations++;
  }
  if (rng.chance(0.6 * evolution)) evolveCombination(voices, rng, entryStep);
  if (rng.chance(0.42 * evolution)) createPause(voices, rng, fib);
  if (rng.chance(0.65 * evolution)) mutateSpeeds(voices, rng);
  const globalRest = rng.chance(0.07 * evolution) ? rng.int(2, 5) : 0;
  return { evolutions: 1, mutations, globalRest };
}

/**
 * Compile a seeded section. The returned hits are the performance; `voices`
 * describes the state after the final bar, so a UI can show what the next
 * evolution is working from.
 */
export function generatePattern(input: Partial<GenerativeOptions> = {}): GenerativeResult {
  const options = normalizeGenerativeOptions(input);
  const rng = makeRng(options.seed);
  const voices = Array.from({ length: GEN_VOICES }, (_, i) => newVoice(i));
  const rows = options.bars * GEN_STEPS_PER_BAR;
  const hits: GenerativeHit[] = [];
  const seen = new Set<string>();
  const fib = initFibonacci(rng);

  newCombination(voices, rng);
  randomizeSpeeds(voices, rng, Math.min(21, Math.max(0, rows - 1)));
  randomizePolymeter(voices, rng);
  generateAllPatterns(voices, rng, options.density);

  let introLead = -1;
  let kickEntryDelay = 0;
  if (options.intro) {
    const candidates = voices
      .map((voice, i) => (i > 0 && voice.active ? i : -1))
      .filter((i) => i >= 0);
    introLead = candidates.length > 0 ? candidates[rng.int(0, candidates.length - 1)]! : 0;
    if (introLead > 0) {
      const lead = voices[introLead]!;
      lead.startDelay = 0;
      lead.division = 1;
      lead.phase = 0;
      lead.offset = 0;
      // An intro longer than the section would leave the written pattern
      // kickless; keep at least one full bar after the entrance.
      kickEntryDelay = Math.min(
        [4, 8, 12, 16, 20, 24, 32][rng.int(0, 6)]!,
        Math.max(0, (options.bars - 1) * GEN_STEPS_PER_BAR),
      );
    }
  }

  let grooveMode = 0;
  let grooveBarsRemaining = 0;
  let nextBreakBar = options.breakbeats ? chooseBreakStart(options.bars, rng) : options.bars + 1;
  const breakBars: number[] = [];
  let kickVariation = prepareKickVariation(grooveMode, rng);
  let globalRest = 0;
  let breakActive = false;
  let breakVoice = -1;
  let fillA = -1;
  let fillB = -1;
  let mutations = 0;
  let evolutions = 0;
  let density = { value: options.density, direction: 1 };
  const fibValue = fibNext(fib, rng);
  let nextEvolutionBar = Math.min(Math.max(1, options.bars - 1), Math.max(1, fibValue));
  if (options.bars >= 3 && nextEvolutionBar < 2) nextEvolutionBar = 2;

  const addHit = (row: number, voiceIndex: number, velocity: number): void => {
    if (row < 0 || row >= rows) return;
    const key = `${voiceIndex}:${row}`;
    if (seen.has(key)) return;
    seen.add(key);
    hits.push({
      row,
      bar: Math.floor(row / GEN_STEPS_PER_BAR),
      step: row % GEN_STEPS_PER_BAR,
      voice: voiceIndex,
      velocity: clamp(Math.round(velocity), 1, 127),
    });
  };

  const selectFill = (): void => {
    breakActive = false;
    breakVoice = -1;
    fillA = -1;
    fillB = -1;
    if (!options.breakbeats || !rng.chance(0.055 * (0.5 + options.evolution))) return;
    breakVoice = selectFillVoice(voices, rng);
    if (breakVoice < 0) return;
    breakActive = true;
    if (rng.chance(0.72)) {
      fillA = 15;
    } else {
      fillA = 14;
      fillB = 15;
    }
  };

  const playVoice = (voiceIndex: number, totalStep: number): void => {
    const voice = voices[voiceIndex]!;
    const step = totalStep % GEN_STEPS_PER_BAR;
    if (options.intro && totalStep === 0 && voiceIndex !== introLead) return;
    if (!voice.active || voice.pause > 0) return;
    if (options.intro && voiceIndex === introLead && totalStep === 0) {
      addHit(totalStep, voiceIndex, voice.velocity + 5);
      return;
    }
    if (voiceIndex === 0 && totalStep < kickEntryDelay) return;
    if (voiceIndex === 2 && grooveMode === 1) {
      if (BREAK_SNARE_STEPS.includes(step)) {
        addHit(totalStep, voiceIndex, voice.velocity + rng.int(-5, 8));
      }
      return;
    }
    if (voiceIndex === 0) {
      const anchors = grooveMode === 1 ? BREAK_KICK_STEPS : CLASSIC_KICK_STEPS;
      let hit = anchors.includes(step);
      if (step === kickVariation.kickExtra) hit = true;
      if (step === kickVariation.kickSkip) hit = false;
      if (!hit) return;
      let velocity = voice.velocity + rng.int(-3, 4);
      if (step === 0) velocity += 5;
      addHit(totalStep, voiceIndex, velocity);
      return;
    }
    if (voiceIndex === breakVoice && (step === fillA || step === fillB)) return;
    const elapsed = totalStep - voice.startDelay - voice.phase;
    if (elapsed < 0 || elapsed % voice.division !== 0) return;
    const local = Math.floor(elapsed / voice.division);
    const position = (local + voice.offset) % voice.length;
    if (!voice.pattern[position]) return;

    let velocity = voice.velocity;
    if (step === 0) velocity += 5;
    if (position === 0) velocity += 7;
    if (rng.chance(0.15)) velocity -= rng.int(4, 15);
    if (rng.chance(0.08)) velocity -= rng.int(12, 24);
    addHit(totalStep, voiceIndex, velocity);
  };

  const playFill = (totalStep: number): void => {
    if (!breakActive || breakVoice < 0) return;
    const voice = voices[breakVoice]!;
    if (!voice.active || voice.pause > 0) return;
    const step = totalStep % GEN_STEPS_PER_BAR;
    if (step === fillA) addHit(totalStep, breakVoice, rng.int(52, 83));
    if (step === fillB) addHit(totalStep, breakVoice, rng.int(48, 76));
  };

  for (let totalStep = 0; totalStep < rows; totalStep++) {
    const bar = Math.floor(totalStep / GEN_STEPS_PER_BAR);
    const step = totalStep % GEN_STEPS_PER_BAR;

    if (step === 0) {
      breakActive = false;
      if (grooveMode === 1) {
        grooveBarsRemaining--;
        if (grooveBarsRemaining <= 0) {
          grooveMode = 0;
          nextBreakBar = options.breakbeats
            ? nextBreakAfter(bar, options.bars, rng)
            : options.bars + 1;
        }
      }
      if (options.breakbeats && bar > 0 && grooveMode === 0 && bar >= nextBreakBar) {
        grooveMode = 1;
        grooveBarsRemaining = rng.chance(0.22) ? 2 : 1;
        if (!breakBars.includes(bar)) breakBars.push(bar);
      }
      kickVariation = prepareKickVariation(grooveMode, rng);
    }

    if (step === 8) selectFill();

    if (globalRest <= 0) {
      for (let i = 0; i < voices.length; i++) playVoice(i, totalStep);
      playFill(totalStep);
    }

    for (const voice of voices) {
      if (voice.pause > 0) voice.pause--;
    }
    if (globalRest > 0) globalRest--;

    if (step === GEN_STEPS_PER_BAR - 1) {
      const nextBar = bar + 1;
      if (nextBar < options.bars && nextBar >= nextEvolutionBar) {
        const evolved = evolveSection(
          voices,
          rng,
          fib,
          options.evolution,
          density,
          nextBar * GEN_STEPS_PER_BAR,
        );
        evolutions += evolved.evolutions;
        mutations += evolved.mutations;
        if (evolved.globalRest > 0) globalRest = evolved.globalRest;
        const gap = Math.max(1, fibNext(fib, rng));
        nextEvolutionBar = Math.min(options.bars, nextBar + gap);
      }
    }
  }

  return {
    options,
    rows,
    voices,
    hits,
    summary: {
      introLead: introLead >= 0 ? voices[introLead]!.name : null,
      kickEntryDelay,
      breakBars: [...breakBars].sort((a, b) => a - b),
      evolutions,
      mutations,
    },
  };
}

/** Masks in the same shape as the Euclidean preview: one row per hit. */
export function generativeMasks(result: GenerativeResult, rows = result.rows): boolean[][] {
  const height = clamp(Math.round(rows), 1, result.rows);
  const masks = result.voices.map(() => new Array<boolean>(height).fill(false));
  for (const hit of result.hits) {
    if (hit.row >= 0 && hit.row < height) masks[hit.voice]![hit.row] = true;
  }
  return masks;
}

/**
 * Write a generated section into a pattern. Each generated voice owns one
 * track: old notes on those tracks are cleared, then every hit gets its degree,
 * instrument, level and a short gate. Each owned cell is reset first; other
 * tracks are untouched.
 */
export function writeGenerativeRows(
  rows: Cell[][],
  result: GenerativeResult,
  instrumentForVoice: (voice: GenerativeVoice, index: number) => number,
): number {
  const height = Math.min(rows.length, result.rows);
  const tracks = result.voices.map((voice) => voice.track);
  for (let row = 0; row < height; row++) {
    for (const track of tracks) {
      const cell = rows[row]?.[track];
      if (!cell) continue;
      // The generator owns these six lanes. Clear the whole cell, not just the
      // note: a stale chord, gate, micro-time or duplicate would still sound.
      cell.note = null;
      cell.chord = undefined;
      cell.inst = null;
      cell.vol = null;
      cell.fx = null;
      cell.at = undefined;
      cell.len = undefined;
      cell.dup = undefined;
    }
  }
  let written = 0;
  for (const hit of result.hits) {
    if (hit.row >= height) continue;
    const voice = result.voices[hit.voice];
    if (!voice) continue;
    const cell = rows[hit.row]?.[voice.track];
    if (!cell) continue;
    cell.note = voice.note;
    cell.inst = instrumentForVoice(voice, hit.voice);
    cell.vol = clamp(Math.round((hit.velocity / 127) * 64), 1, 64);
    cell.len = voice.gate;
    written++;
  }
  return written;
}
