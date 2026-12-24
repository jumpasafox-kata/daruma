//! Euclidean rhythm generator and PolyMetatron generative minimal-techno
//! sequencer, ported from `src/euclid.ts` and `src/generative.ts`.
//!
//! The engines are pure numbers; the pattern writers touch the same JSON cell
//! shape the tracker edits, so the UI can test them without a host or a window.

use crate::notation::note_name;
use crate::tuning::Tuning;
use serde::{Deserialize, Serialize};
use serde_json::{json, Value};
use std::collections::HashSet;

// -------------------------------------------------------------------- Euclid

/// The velocity a seeded Euclidean line writes: 0.8 of full scale.
pub const EUCLID_DEFAULT_VOL: i64 = 51;

#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
#[serde(default)]
pub struct EuclidUiLine {
    pub track: usize,
    pub pulses: i64,
    pub steps: i64,
    pub rotate: i64,
    pub note: String,
    pub vol: i64,
}

impl Default for EuclidUiLine {
    fn default() -> Self {
        Self {
            track: 0,
            pulses: 3,
            steps: 16,
            rotate: 0,
            note: "0".into(),
            vol: EUCLID_DEFAULT_VOL,
        }
    }
}

#[derive(Clone, Debug, PartialEq)]
pub struct EuclidFill {
    pub track: usize,
    pub pulses: i64,
    pub steps: i64,
    pub rotation: i64,
    pub note: f64,
    pub inst: usize,
    pub vol: Option<i64>,
}

fn clamp_i64(value: i64, lo: i64, hi: i64) -> i64 {
    value.clamp(lo, hi)
}

/// Round and clamp stored lines the way the web `readLine` does.
pub fn normalise_euclid_lines(lines: Vec<EuclidUiLine>) -> Vec<EuclidUiLine> {
    lines
        .into_iter()
        .filter(|line| line.steps >= 1)
        .map(|line| EuclidUiLine {
            track: line.track.max(0),
            pulses: line.pulses.max(0),
            steps: line.steps.clamp(1, 4096),
            rotate: line.rotate,
            note: line.note,
            vol: if line.vol >= 1 {
                line.vol.clamp(1, 64)
            } else {
                EUCLID_DEFAULT_VOL
            },
        })
        .collect()
}

/// A first-run polyrhythm: E(3,16) on track 0 and E(5,16) on track 1.
pub fn seed_euclid_lines(t: &Tuning, octave: i32) -> Vec<EuclidUiLine> {
    let d = t.degrees_per_period().max(1.0);
    let root = octave as f64 * d;
    let fifth = (d * 7.0 / 12.0).round();
    vec![
        EuclidUiLine {
            track: 0,
            pulses: 3,
            steps: 16,
            rotate: 0,
            note: note_name(t, root),
            vol: EUCLID_DEFAULT_VOL,
        },
        EuclidUiLine {
            track: 1,
            pulses: 5,
            steps: 16,
            rotate: 0,
            note: note_name(t, root + fifth),
            vol: EUCLID_DEFAULT_VOL,
        },
    ]
}

/// Bjorklund's distribution: one flag per step, true where an onset sits.
pub fn euclid_mask(pulses: i64, steps: i64, rotation: i64) -> Vec<bool> {
    let n = clamp_i64(steps, 1, 4096) as usize;
    let k = clamp_i64(pulses, 0, n as i64);
    if k == 0 {
        return vec![false; n];
    }
    if k == n as i64 {
        return vec![true; n];
    }
    let mut divisor = n as i64 - k;
    let mut counts: Vec<i64> = Vec::new();
    let mut remainders: Vec<i64> = vec![k];
    let mut level = 0usize;
    loop {
        let cur = remainders[level];
        counts.push(divisor / cur);
        remainders.push(divisor % cur);
        divisor = cur;
        level += 1;
        if remainders[level] <= 1 {
            break;
        }
    }
    counts.push(divisor);
    fn build(lvl: isize, counts: &[i64], remainders: &[i64], built: &mut Vec<bool>) {
        if lvl == -1 {
            built.push(false);
        } else if lvl == -2 {
            built.push(true);
        } else {
            let i = lvl as usize;
            for _ in 0..counts[i] {
                build(lvl - 1, counts, remainders, built);
            }
            if remainders[i] != 0 {
                build(lvl - 2, counts, remainders, built);
            }
        }
    }
    let mut built: Vec<bool> = Vec::new();
    build(level as isize, &counts, &remainders, &mut built);
    let first = built.iter().position(|&b| b).unwrap_or(0);
    let mut out: Vec<bool> = Vec::with_capacity(n);
    for i in 0..built.len() {
        out.push(built[(i + first) % built.len()]);
    }
    out.truncate(n);
    while out.len() < n {
        out.push(false);
    }
    let r = clamp_i64(rotation, -4096, 4096).rem_euclid(n as i64) as usize;
    if r == 0 {
        return out;
    }
    (0..n)
        .map(|i| out[(i + n - r) % n])
        .collect()
}

pub fn euclid_rows(pulses: i64, steps: i64, rotation: i64, rows: i64) -> Vec<usize> {
    let length = clamp_i64(rows, 1, 4096) as usize;
    let n = clamp_i64(steps, 1, 4096) as usize;
    let mask = euclid_mask(pulses, n as i64, rotation);
    let mut out = Vec::new();
    for row in 0..length {
        if mask[row % n] {
            out.push(row);
        }
    }
    out
}

pub fn polyrhythm_masks(layers: &[(i64, i64, i64)], rows: i64) -> Vec<Vec<bool>> {
    let length = clamp_i64(rows, 1, 4096) as usize;
    layers
        .iter()
        .map(|&(pulses, steps, rotation)| {
            let mut mask = vec![false; length];
            for row in euclid_rows(pulses, steps, rotation, length as i64) {
                if row < length {
                    mask[row] = true;
                }
            }
            mask
        })
        .collect()
}

pub fn rhythm_text(mask: &[bool]) -> String {
    mask.iter().map(|&on| if on { '\u{25CF}' } else { '\u{b7}' }).collect()
}

/// Write Euclidean lines into JSON pattern rows. Each line replaces the notes
/// on its own track; a second line on the same track is ignored.
pub fn fill_euclid_rows(rows: &mut [Value], fills: &[EuclidFill]) -> usize {
    let height = rows.len();
    let mut used: HashSet<usize> = HashSet::new();
    let mut written = 0usize;
    for fill in fills {
        if !used.insert(fill.track) {
            continue;
        }
        let onsets: HashSet<usize> = euclid_rows(fill.pulses, fill.steps, fill.rotation, height as i64)
            .into_iter()
            .collect();
        for (r, row) in rows.iter_mut().enumerate().take(height) {
            let Some(cells) = row.as_array_mut() else {
                continue;
            };
            let Some(cell) = cells.get_mut(fill.track) else {
                continue;
            };
            if !cell.is_object() {
                *cell = json!({ "note": null, "inst": null, "vol": null, "fx": null });
            }
            if onsets.contains(&r) {
                cell["note"] = json!(fill.note);
                cell["inst"] = json!(fill.inst as u64);
                if let Some(obj) = cell.as_object_mut() {
                    obj.remove("chord");
                    obj.remove("voiceSpan");
                }
                if let Some(vol) = fill.vol {
                    cell["vol"] = json!(vol.clamp(0, 64));
                }
                written += 1;
            } else if cell.get("note").is_some_and(|n| !n.is_null()) {
                cell["note"] = Value::Null;
                if let Some(obj) = cell.as_object_mut() {
                    obj.remove("chord");
                    obj.remove("voiceSpan");
                }
            }
        }
    }
    written
}

// ----------------------------------------------------------- PolyMetatron

pub const GEN_STEPS_PER_BAR: i64 = 16;
pub const GEN_MAX_BARS: i64 = 16;
pub const GEN_VOICES: usize = 6;

const FIB: [i64; 8] = [1, 2, 3, 5, 8, 13, 21, 34];
const LENGTH_POOL: [i64; 14] = [5, 6, 7, 9, 10, 11, 12, 13, 14, 15, 17, 18, 19, 21];
const DIVISIONS: [i64; 5] = [1, 2, 3, 5, 8];
const CLASSIC_KICK_STEPS: [i64; 4] = [0, 4, 8, 12];
const BREAK_KICK_STEPS: [i64; 5] = [0, 2, 6, 10, 13];
const BREAK_SNARE_STEPS: [i64; 4] = [2, 6, 10, 13];
const BREAK_INTERVALS: [i64; 3] = [8, 13, 21];

struct RoleDef {
    name: &'static str,
    note: i64,
    velocity: i64,
    length: i64,
    density: f64,
    sync: f64,
    gate: i64,
}

const ROLE_DEFS: [RoleDef; 6] = [
    RoleDef { name: "Kick", note: 36, velocity: 118, length: 16, density: 0.25, sync: 0.02, gate: 1 },
    RoleDef { name: "Perc 1", note: 43, velocity: 94, length: 15, density: 0.45, sync: 0.25, gate: 1 },
    RoleDef { name: "Clap", note: 48, velocity: 103, length: 13, density: 0.32, sync: 0.15, gate: 1 },
    RoleDef { name: "Perc 2", note: 55, velocity: 88, length: 11, density: 0.42, sync: 0.3, gate: 1 },
    RoleDef { name: "Hi-hat", note: 60, velocity: 75, length: 9, density: 0.58, sync: 0.32, gate: 1 },
    RoleDef { name: "Texture", note: 31, velocity: 84, length: 7, density: 0.34, sync: 0.24, gate: 2 },
];

#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
#[serde(default)]
pub struct GenerativeOptions {
    pub seed: i64,
    pub bars: i64,
    pub density: f64,
    pub evolution: f64,
    pub intro: bool,
    pub breakbeats: bool,
}

impl Default for GenerativeOptions {
    fn default() -> Self {
        Self {
            seed: 90210,
            bars: 4,
            density: 0.54,
            evolution: 0.65,
            intro: true,
            breakbeats: true,
        }
    }
}

#[derive(Clone, Debug, PartialEq)]
pub struct GenerativeVoice {
    pub name: &'static str,
    pub track: usize,
    pub note: i64,
    pub length: i64,
    pub pulses: i64,
    pub active: bool,
    pub pattern: Vec<bool>,
    pub velocity: i64,
    pub gate: i64,
    pub offset: i64,
    pub pause: i64,
    pub density: f64,
    pub sync: f64,
    pub division: i64,
    pub phase: i64,
    pub start_delay: i64,
}

#[derive(Clone, Debug, PartialEq)]
pub struct GenerativeHit {
    pub row: i64,
    pub bar: i64,
    pub step: i64,
    pub voice: usize,
    pub velocity: i64,
}

#[derive(Clone, Debug, PartialEq)]
pub struct GenerativeSummary {
    pub intro_lead: Option<String>,
    pub kick_entry_delay: i64,
    pub break_bars: Vec<i64>,
    pub evolutions: i64,
    pub mutations: i64,
}

#[derive(Clone, Debug, PartialEq)]
pub struct GenerativeResult {
    pub options: GenerativeOptions,
    pub rows: i64,
    pub voices: Vec<GenerativeVoice>,
    pub hits: Vec<GenerativeHit>,
    pub summary: GenerativeSummary,
}

struct Rng {
    state: i64,
}

impl Rng {
    fn new(seed: i64) -> Self {
        let mut state = seed.abs() % 2147483647;
        if state < 1 {
            state = 1;
        }
        Self { state }
    }

    fn next(&mut self) -> f64 {
        self.state = (self.state * 16807) % 2147483647;
        (self.state - 1) as f64 / 2147483646.0
    }

    fn int(&mut self, min: i64, max: i64) -> i64 {
        min + (self.next() * (max - min + 1) as f64).floor() as i64
    }

    fn chance(&mut self, probability: f64) -> bool {
        self.next() < probability
    }
}

fn clamp(value: f64, lo: f64, hi: f64) -> f64 {
    value.max(lo).min(hi)
}

fn js_round(value: f64) -> f64 {
    (value + 0.5).floor()
}

pub fn normalize_generative_options(options: &GenerativeOptions) -> GenerativeOptions {
    let seed = options.seed as f64;
    let bars = options.bars as f64;
    let density = options.density;
    let evolution = options.evolution;
    GenerativeOptions {
        seed: if seed.is_finite() {
            clamp(js_round(seed), 1.0, 2147483646.0) as i64
        } else {
            1
        },
        bars: if bars.is_finite() {
            js_round(clamp(bars, 1.0, GEN_MAX_BARS as f64)) as i64
        } else {
            4
        },
        density: if density.is_finite() {
            clamp(density, 0.2, 0.78)
        } else {
            0.54
        },
        evolution: if evolution.is_finite() {
            clamp(evolution, 0.0, 1.0)
        } else {
            0.65
        },
        intro: options.intro,
        breakbeats: options.breakbeats,
    }
}

fn new_voice(index: usize) -> GenerativeVoice {
    let def = &ROLE_DEFS[index];
    GenerativeVoice {
        name: def.name,
        track: index,
        note: def.note,
        length: def.length,
        pulses: 0,
        active: true,
        pattern: vec![false; def.length as usize],
        velocity: def.velocity,
        gate: def.gate,
        offset: 0,
        pause: 0,
        density: def.density,
        sync: def.sync,
        division: 1,
        phase: 0,
        start_delay: 0,
    }
}

fn set_length(voice: &mut GenerativeVoice, length: i64) {
    voice.length = length.max(1);
    voice.pattern = vec![false; voice.length as usize];
}

fn calculate_pulses(voice: &GenerativeVoice, rng: &mut Rng) -> i64 {
    if voice.name == "Kick" {
        return 4;
    }
    let mut pulses = js_round(voice.length as f64 * voice.density) as i64 + rng.int(-1, 1);
    if voice.name == "Clap" || voice.name == "Texture" {
        pulses -= 1;
    }
    pulses.clamp(1, voice.length - 1)
}

fn syncopate(voice: &mut GenerativeVoice, rng: &mut Rng) {
    if voice.name == "Kick" {
        return;
    }
    let additions = rng.int(1, 3);
    for _ in 0..additions {
        if !rng.chance(voice.sync) {
            continue;
        }
        let at = rng.int(0, voice.length - 1) as usize;
        if !voice.pattern[at] {
            voice.pattern[at] = true;
        }
    }
    for i in 0..voice.length as usize {
        if voice.pattern[i] && rng.chance(0.035) {
            voice.pattern[i] = false;
        }
    }
}

fn generate_voice_pattern(voice: &mut GenerativeVoice, rng: &mut Rng) {
    if voice.name == "Kick" {
        voice.pulses = 4;
        voice.pattern = vec![false; 16];
        for step in CLASSIC_KICK_STEPS {
            voice.pattern[step as usize] = true;
        }
        return;
    }
    voice.pulses = calculate_pulses(voice, rng);
    let golden = (voice.length as f64 * 0.6180339887).floor() as i64;
    let rotation = (rng.int(0, voice.length - 1) + golden) % voice.length;
    voice.pattern = euclid_mask(voice.pulses, voice.length, rotation);
    syncopate(voice, rng);
}

fn new_combination(voices: &mut [GenerativeVoice], rng: &mut Rng) {
    for voice in voices.iter_mut() {
        voice.active = false;
        voice.pause = 0;
    }
    voices[0].active = true;
    let target = rng.int(3, 5);
    let mut available = vec![1usize, 2, 3, 4, 5];
    for i in (1..available.len()).rev() {
        let j = rng.int(0, i as i64) as usize;
        available.swap(i, j);
    }
    for i in 0..(target - 1) as usize {
        let idx = available[i];
        voices[idx].active = true;
    }
}

fn randomize_speeds(voices: &mut [GenerativeVoice], rng: &mut Rng, start_window: i64) {
    voices[0].division = 1;
    voices[0].phase = 0;
    voices[0].start_delay = 0;
    for i in 1..voices.len() {
        let division = DIVISIONS[rng.int(0, DIVISIONS.len() as i64 - 1) as usize];
        let phase = rng.int(0, division - 1);
        let start_delay = rng.int(0, start_window.max(0));
        let voice = &mut voices[i];
        voice.division = division;
        voice.phase = phase;
        voice.start_delay = start_delay;
    }
}

fn randomize_polymeter(voices: &mut [GenerativeVoice], rng: &mut Rng) {
    let mut pool = LENGTH_POOL.to_vec();
    for i in (1..pool.len()).rev() {
        let j = rng.int(0, i as i64) as usize;
        pool.swap(i, j);
    }
    set_length(&mut voices[0], 16);
    for i in 1..voices.len() {
        set_length(&mut voices[i], pool[i - 1]);
    }
}

fn unused_length(voices: &[GenerativeVoice], rng: &mut Rng) -> i64 {
    let used: HashSet<i64> = voices
        .iter()
        .filter(|v| v.active)
        .map(|v| v.length)
        .collect();
    let free: Vec<i64> = LENGTH_POOL
        .iter()
        .copied()
        .filter(|l| !used.contains(l))
        .collect();
    let pool: &[i64] = if !free.is_empty() { &free[..] } else { &LENGTH_POOL[..] };
    pool[rng.int(0, pool.len() as i64 - 1) as usize]
}

fn generate_all_patterns(voices: &mut [GenerativeVoice], rng: &mut Rng, base_density: f64) {
    for i in 0..voices.len() {
        let offset = if i == 0 {
            0
        } else {
            rng.int(0, voices[i].length - 1)
        };
        let density = clamp(base_density + (rng.next() * 2.0 - 1.0) * 0.2, 0.18, 0.8);
        voices[i].offset = offset;
        voices[i].density = density;
        voices[i].pause = 0;
        generate_voice_pattern(&mut voices[i], rng);
    }
}

#[derive(Clone, Copy)]
struct FibState {
    index: usize,
    stride: usize,
}

fn init_fibonacci(rng: &mut Rng) -> FibState {
    let start = rng.int(1, FIB.len() as i64 - 1) as usize;
    let stride = rng.int(1, 3) as usize;
    FibState {
        index: start,
        stride,
    }
}

fn fib_next(fib: &mut FibState, rng: &mut Rng) -> i64 {
    let value = FIB[fib.index];
    fib.index = (fib.index + fib.stride) % FIB.len();
    if rng.chance(0.2) {
        fib.stride = rng.int(1, 3) as usize;
    }
    value
}

fn choose_break_start(bars: i64, rng: &mut Rng) -> i64 {
    if bars < 4 {
        return bars + 1;
    }
    let first = [2, 3, 5][rng.int(0, 2) as usize];
    first.min(bars - 1)
}

fn next_break_after(bar: i64, bars: i64, rng: &mut Rng) -> i64 {
    let gap = BREAK_INTERVALS[rng.int(0, BREAK_INTERVALS.len() as i64 - 1) as usize];
    bar + gap.min(bars - bar).max(2)
}

fn prepare_kick_variation(groove_mode: i64, rng: &mut Rng) -> (i64, i64) {
    let mut kick_extra = -1;
    let mut kick_skip = -1;
    if groove_mode == 1 {
        if rng.chance(0.07) {
            kick_skip = BREAK_KICK_STEPS[rng.int(0, BREAK_KICK_STEPS.len() as i64 - 1) as usize];
        }
        if rng.chance(0.06) {
            kick_extra = [1, 4, 8, 12, 15][rng.int(0, 4) as usize];
        }
    } else {
        if rng.chance(0.025) {
            kick_skip =
                CLASSIC_KICK_STEPS[rng.int(0, CLASSIC_KICK_STEPS.len() as i64 - 1) as usize];
        }
        if rng.chance(0.075) {
            kick_extra = [2, 6, 10, 14][rng.int(0, 3) as usize];
        }
    }
    (kick_extra, kick_skip)
}

fn select_fill_voice(voices: &[GenerativeVoice], rng: &mut Rng) -> i64 {
    let available: Vec<usize> = (1..voices.len())
        .filter(|&i| voices[i].active && voices[i].pause <= 0)
        .collect();
    if available.is_empty() {
        return -1;
    }
    available[rng.int(0, available.len() as i64 - 1) as usize] as i64
}

fn mutate_voice(voice: &mut GenerativeVoice, rng: &mut Rng) -> bool {
    if voice.name == "Kick" {
        return false;
    }
    let mutation = rng.int(0, 5);
    match mutation {
        0 => generate_voice_pattern(voice, rng),
        1 => {
            let at = rng.int(0, voice.length - 1) as usize;
            voice.pattern[at] = true;
        }
        2 => {
            let hits: Vec<usize> = voice
                .pattern
                .iter()
                .enumerate()
                .filter(|(_, &on)| on)
                .map(|(i, _)| i)
                .collect();
            if hits.len() > 1 {
                let pick = rng.int(0, hits.len() as i64 - 1) as usize;
                voice.pattern[hits[pick]] = false;
            }
        }
        3 => {
            let sources: Vec<usize> = voice
                .pattern
                .iter()
                .enumerate()
                .filter(|(_, &on)| on)
                .map(|(i, _)| i)
                .collect();
            if !sources.is_empty() {
                let from = sources[rng.int(0, sources.len() as i64 - 1) as usize];
                let to = rng.int(0, voice.length - 1) as usize;
                voice.pattern[from] = false;
                voice.pattern[to] = true;
            }
        }
        4 => {
            let delta = rng.int(1, voice.length - 1);
            voice.offset = (voice.offset + delta) % voice.length;
        }
        _ => {
            let delta = rng.int(-8, 8) as f64 / 100.0;
            voice.density = clamp(voice.density + delta, 0.2, 0.78);
            generate_voice_pattern(voice, rng);
        }
    }
    true
}

fn evolve_combination(voices: &mut [GenerativeVoice], rng: &mut Rng, entry_step: i64) -> bool {
    let active = voices.iter().filter(|v| v.active).count() as i64;
    let mut add_probability = 0.52;
    if active <= 3 {
        add_probability = 0.72;
    }
    if active >= 5 {
        add_probability = 0.2;
    }
    let inactive: Vec<usize> = voices
        .iter()
        .enumerate()
        .filter(|(_, v)| !v.active)
        .map(|(i, _)| i)
        .collect();
    if rng.chance(add_probability) && active < 5 && !inactive.is_empty() {
        let index = inactive[rng.int(0, inactive.len() as i64 - 1) as usize];
        if index == 0 {
            return false;
        }
        let length = unused_length(voices, rng);
        let offset = {
            let voice = &mut voices[index];
            voice.active = true;
            voice.pause = 0;
            set_length(voice, length);
            rng.int(0, voice.length - 1)
        };
        let density = 0.22 + rng.next() * 0.48;
        let division = DIVISIONS[rng.int(0, DIVISIONS.len() as i64 - 1) as usize];
        let phase = rng.int(0, division - 1);
        let voice = &mut voices[index];
        voice.offset = offset;
        voice.density = density;
        voice.division = division;
        voice.phase = phase;
        voice.start_delay = entry_step;
        generate_voice_pattern(voice, rng);
        return true;
    }
    if active > 2 {
        let aux: Vec<usize> = voices
            .iter()
            .enumerate()
            .filter(|(i, v)| *i > 0 && v.active)
            .map(|(i, _)| i)
            .collect();
        if !aux.is_empty() {
            let index = aux[rng.int(0, aux.len() as i64 - 1) as usize];
            voices[index].active = false;
            voices[index].pause = 0;
            return true;
        }
    }
    false
}

fn mutate_speeds(voices: &mut [GenerativeVoice], rng: &mut Rng) -> bool {
    let mut aux: Vec<usize> = voices
        .iter()
        .enumerate()
        .filter(|(i, v)| *i > 0 && v.active)
        .map(|(i, _)| i)
        .collect();
    if aux.is_empty() {
        return false;
    }
    let count = rng.int(1, 2);
    for _ in 0..count {
        if aux.is_empty() {
            break;
        }
        let pick = rng.int(0, aux.len() as i64 - 1) as usize;
        let index = aux.remove(pick);
        let division = DIVISIONS[rng.int(0, DIVISIONS.len() as i64 - 1) as usize];
        let phase = rng.int(0, division - 1);
        voices[index].division = division;
        voices[index].phase = phase;
    }
    true
}

fn create_pause(voices: &mut [GenerativeVoice], rng: &mut Rng, fib: &mut FibState) -> bool {
    let aux: Vec<usize> = voices
        .iter()
        .enumerate()
        .filter(|(i, v)| *i > 0 && v.active)
        .map(|(i, _)| i)
        .collect();
    if aux.is_empty() {
        return false;
    }
    let voice_index = aux[rng.int(0, aux.len() as i64 - 1) as usize];
    voices[voice_index].pause = fib_next(fib, rng);
    true
}

struct Evolved {
    evolutions: i64,
    mutations: i64,
    global_rest: i64,
}

fn evolve_section(
    voices: &mut [GenerativeVoice],
    rng: &mut Rng,
    fib: &mut FibState,
    evolution: f64,
    density: &mut (f64, i64),
    entry_step: i64,
) -> Evolved {
    if evolution <= 0.0 {
        return Evolved {
            evolutions: 0,
            mutations: 0,
            global_rest: 0,
        };
    }
    let mut mutations = 0;
    density.0 += density.1 as f64 * 0.06;
    if density.0 >= 0.8 {
        density.0 = 0.8;
        density.1 = -1;
    }
    if density.0 <= 0.3 {
        density.0 = 0.3;
        density.1 = 1;
    }
    for voice in voices.iter_mut().skip(1) {
        voice.density = clamp(voice.density + (density.0 - voice.density) * 0.12, 0.18, 0.8);
    }
    let eligible: Vec<usize> = voices
        .iter()
        .enumerate()
        .filter(|(_, v)| v.active)
        .map(|(i, _)| i)
        .collect();
    let count = 1 + if rng.chance(evolution) { 1 } else { 0 };
    for _ in 0..count {
        if eligible.is_empty() {
            break;
        }
        let idx = eligible[rng.int(0, eligible.len() as i64 - 1) as usize];
        if mutate_voice(&mut voices[idx], rng) {
            mutations += 1;
        }
    }
    if rng.chance(0.6 * evolution) {
        evolve_combination(voices, rng, entry_step);
    }
    if rng.chance(0.42 * evolution) {
        create_pause(voices, rng, fib);
    }
    if rng.chance(0.65 * evolution) {
        mutate_speeds(voices, rng);
    }
    let global_rest = if rng.chance(0.07 * evolution) {
        rng.int(2, 5)
    } else {
        0
    };
    Evolved {
        evolutions: 1,
        mutations,
        global_rest,
    }
}

fn add_hit(
    hits: &mut Vec<GenerativeHit>,
    seen: &mut HashSet<(usize, i64)>,
    rows: i64,
    row: i64,
    voice: usize,
    velocity: f64,
) {
    if row < 0 || row >= rows {
        return;
    }
    if !seen.insert((voice, row)) {
        return;
    }
    hits.push(GenerativeHit {
        row,
        bar: row / GEN_STEPS_PER_BAR,
        step: row % GEN_STEPS_PER_BAR,
        voice,
        velocity: clamp(js_round(velocity), 1.0, 127.0) as i64,
    });
}

struct PlayCtx<'a> {
    rows: i64,
    intro_lead: i64,
    kick_entry_delay: i64,
    groove_mode: i64,
    break_voice: i64,
    fill_a: i64,
    fill_b: i64,
    kick_extra: i64,
    kick_skip: i64,
    options: &'a GenerativeOptions,
}

fn select_fill_state(
    options: &GenerativeOptions,
    voices: &[GenerativeVoice],
    rng: &mut Rng,
    break_voice: &mut i64,
    fill_a: &mut i64,
    fill_b: &mut i64,
) {
    *break_voice = -1;
    *fill_a = -1;
    *fill_b = -1;
    if !options.breakbeats || !rng.chance(0.055 * (0.5 + options.evolution)) {
        return;
    }
    *break_voice = select_fill_voice(voices, rng);
    if *break_voice < 0 {
        return;
    }
    if rng.chance(0.72) {
        *fill_a = 15;
    } else {
        *fill_a = 14;
        *fill_b = 15;
    }
}

#[allow(clippy::too_many_arguments)]
fn play_voice_at(
    voice_index: usize,
    total_step: i64,
    voices: &[GenerativeVoice],
    rng: &mut Rng,
    hits: &mut Vec<GenerativeHit>,
    seen: &mut HashSet<(usize, i64)>,
    ctx: &PlayCtx,
) {
    let voice = &voices[voice_index];
    let step = total_step % GEN_STEPS_PER_BAR;
    if ctx.options.intro && total_step == 0 && voice_index as i64 != ctx.intro_lead {
        return;
    }
    if !voice.active || voice.pause > 0 {
        return;
    }
    if ctx.options.intro && voice_index as i64 == ctx.intro_lead && total_step == 0 {
        add_hit(
            hits,
            seen,
            ctx.rows,
            total_step,
            voice_index,
            (voice.velocity + 5) as f64,
        );
        return;
    }
    if voice_index == 0 && total_step < ctx.kick_entry_delay {
        return;
    }
    if voice_index == 2 && ctx.groove_mode == 1 {
        if BREAK_SNARE_STEPS.contains(&step) {
            let delta = rng.int(-5, 8);
            add_hit(
                hits,
                seen,
                ctx.rows,
                total_step,
                voice_index,
                (voice.velocity + delta) as f64,
            );
        }
        return;
    }
    if voice_index == 0 {
        let anchors: &[i64] = if ctx.groove_mode == 1 {
            &BREAK_KICK_STEPS
        } else {
            &CLASSIC_KICK_STEPS
        };
        let mut hit = anchors.contains(&step);
        if step == ctx.kick_extra {
            hit = true;
        }
        if step == ctx.kick_skip {
            hit = false;
        }
        if !hit {
            return;
        }
        let mut velocity = voice.velocity + rng.int(-3, 4);
        if step == 0 {
            velocity += 5;
        }
        add_hit(hits, seen, ctx.rows, total_step, voice_index, velocity as f64);
        return;
    }
    if voice_index as i64 == ctx.break_voice && (step == ctx.fill_a || step == ctx.fill_b) {
        return;
    }
    let elapsed = total_step - voice.start_delay - voice.phase;
    if elapsed < 0 || elapsed % voice.division != 0 {
        return;
    }
    let local = elapsed / voice.division;
    let position = ((local + voice.offset) % voice.length) as usize;
    if !voice.pattern[position] {
        return;
    }
    let mut velocity = voice.velocity;
    if step == 0 {
        velocity += 5;
    }
    if position == 0 {
        velocity += 7;
    }
    if rng.chance(0.15) {
        velocity -= rng.int(4, 15);
    }
    if rng.chance(0.08) {
        velocity -= rng.int(12, 24);
    }
    add_hit(hits, seen, ctx.rows, total_step, voice_index, velocity as f64);
}

fn play_fill_at(
    total_step: i64,
    voices: &[GenerativeVoice],
    rng: &mut Rng,
    hits: &mut Vec<GenerativeHit>,
    seen: &mut HashSet<(usize, i64)>,
    ctx: &PlayCtx,
) {
    if ctx.break_voice < 0 {
        return;
    }
    let voice = &voices[ctx.break_voice as usize];
    if !voice.active || voice.pause > 0 {
        return;
    }
    let step = total_step % GEN_STEPS_PER_BAR;
    if step == ctx.fill_a {
        let vel = rng.int(52, 83);
        add_hit(hits, seen, ctx.rows, total_step, ctx.break_voice as usize, vel as f64);
    }
    if step == ctx.fill_b {
        let vel = rng.int(48, 76);
        add_hit(hits, seen, ctx.rows, total_step, ctx.break_voice as usize, vel as f64);
    }
}

pub fn generate_pattern(input: &GenerativeOptions) -> GenerativeResult {
    let options = normalize_generative_options(input);
    let mut rng = Rng::new(options.seed);
    let mut voices: Vec<GenerativeVoice> = (0..GEN_VOICES).map(new_voice).collect();
    let rows = options.bars * GEN_STEPS_PER_BAR;
    let mut hits: Vec<GenerativeHit> = Vec::new();
    let mut seen: HashSet<(usize, i64)> = HashSet::new();
    let mut fib = init_fibonacci(&mut rng);

    new_combination(&mut voices, &mut rng);
    randomize_speeds(&mut voices, &mut rng, 21.min((rows - 1).max(0)));
    randomize_polymeter(&mut voices, &mut rng);
    generate_all_patterns(&mut voices, &mut rng, options.density);

    let mut intro_lead: i64 = -1;
    let mut kick_entry_delay: i64 = 0;
    if options.intro {
        let candidates: Vec<usize> = voices
            .iter()
            .enumerate()
            .filter(|(i, v)| *i > 0 && v.active)
            .map(|(i, _)| i)
            .collect();
        intro_lead = if !candidates.is_empty() {
            candidates[rng.int(0, candidates.len() as i64 - 1) as usize] as i64
        } else {
            0
        };
        if intro_lead > 0 {
            let lead = &mut voices[intro_lead as usize];
            lead.start_delay = 0;
            lead.division = 1;
            lead.phase = 0;
            lead.offset = 0;
            kick_entry_delay = [4, 8, 12, 16, 20, 24, 32][rng.int(0, 6) as usize]
                .min(((options.bars - 1) * GEN_STEPS_PER_BAR).max(0));
        }
    }

    let mut groove_mode: i64 = 0;
    let mut groove_bars_remaining: i64 = 0;
    let mut next_break_bar = if options.breakbeats {
        choose_break_start(options.bars, &mut rng)
    } else {
        options.bars + 1
    };
    let mut break_bars: Vec<i64> = Vec::new();
    let (mut kick_extra, mut kick_skip) = prepare_kick_variation(groove_mode, &mut rng);
    let mut global_rest: i64 = 0;
    let mut break_voice: i64 = -1;
    let mut fill_a: i64 = -1;
    let mut fill_b: i64 = -1;
    let mut mutations: i64 = 0;
    let mut evolutions: i64 = 0;
    let mut density = (options.density, 1i64);
    let fib_value = fib_next(&mut fib, &mut rng);
    let mut next_evolution_bar = (options.bars - 1).max(1).min(fib_value.max(1));
    if options.bars >= 3 && next_evolution_bar < 2 {
        next_evolution_bar = 2;
    }

    for total_step in 0..rows {
        let bar = total_step / GEN_STEPS_PER_BAR;
        let step = total_step % GEN_STEPS_PER_BAR;

        if step == 0 {
            if groove_mode == 1 {
                groove_bars_remaining -= 1;
                if groove_bars_remaining <= 0 {
                    groove_mode = 0;
                    next_break_bar = if options.breakbeats {
                        next_break_after(bar, options.bars, &mut rng)
                    } else {
                        options.bars + 1
                    };
                }
            }
            if options.breakbeats && bar > 0 && groove_mode == 0 && bar >= next_break_bar {
                groove_mode = 1;
                groove_bars_remaining = if rng.chance(0.22) { 2 } else { 1 };
                if !break_bars.contains(&bar) {
                    break_bars.push(bar);
                }
            }
            let variation = prepare_kick_variation(groove_mode, &mut rng);
            kick_extra = variation.0;
            kick_skip = variation.1;
        }

        if step == 8 {
            select_fill_state(
                &options,
                &voices,
                &mut rng,
                &mut break_voice,
                &mut fill_a,
                &mut fill_b,
            );
        }

        if global_rest <= 0 {
            let ctx = PlayCtx {
                rows,
                intro_lead,
                kick_entry_delay,
                groove_mode,
                break_voice,
                fill_a,
                fill_b,
                kick_extra,
                kick_skip,
                options: &options,
            };
            for i in 0..voices.len() {
                play_voice_at(i, total_step, &voices, &mut rng, &mut hits, &mut seen, &ctx);
            }
            play_fill_at(total_step, &voices, &mut rng, &mut hits, &mut seen, &ctx);
        }

        for voice in voices.iter_mut() {
            if voice.pause > 0 {
                voice.pause -= 1;
            }
        }
        if global_rest > 0 {
            global_rest -= 1;
        }

        if step == GEN_STEPS_PER_BAR - 1 {
            let next_bar = bar + 1;
            if next_bar < options.bars && next_bar >= next_evolution_bar {
                let evolved = evolve_section(
                    &mut voices,
                    &mut rng,
                    &mut fib,
                    options.evolution,
                    &mut density,
                    next_bar * GEN_STEPS_PER_BAR,
                );
                evolutions += evolved.evolutions;
                mutations += evolved.mutations;
                if evolved.global_rest > 0 {
                    global_rest = evolved.global_rest;
                }
                let gap = fib_next(&mut fib, &mut rng).max(1);
                next_evolution_bar = options.bars.min(next_bar + gap);
            }
        }
    }

    break_bars.sort_unstable();
    GenerativeResult {
        options,
        rows,
        summary: GenerativeSummary {
            intro_lead: if intro_lead >= 0 {
                Some(voices[intro_lead as usize].name.to_string())
            } else {
                None
            },
            kick_entry_delay,
            break_bars,
            evolutions,
            mutations,
        },
        voices,
        hits,
    }
}

/// Masks in the same shape as the Euclidean preview: one row per hit.
pub fn generative_masks(result: &GenerativeResult, rows: i64) -> Vec<Vec<bool>> {
    let height = clamp(js_round(rows as f64), 1.0, result.rows as f64) as usize;
    let mut masks = vec![vec![false; height]; result.voices.len()];
    for hit in &result.hits {
        if hit.row >= 0 && (hit.row as usize) < height && hit.voice < masks.len() {
            masks[hit.voice][hit.row as usize] = true;
        }
    }
    masks
}

/// One generated section written into JSON pattern rows. Each voice owns one
/// track: the whole cell is reset first, then every hit gets its note,
/// instrument, level and short gate.
pub fn write_generative_rows(
    rows: &mut [Value],
    result: &GenerativeResult,
    instrument_for_voice: &mut dyn FnMut(&GenerativeVoice, usize) -> usize,
) -> usize {
    let height = rows.len().min(result.rows.max(0) as usize);
    for row in rows.iter_mut().take(height) {
        let Some(cells) = row.as_array_mut() else {
            continue;
        };
        for voice in &result.voices {
            let Some(cell) = cells.get_mut(voice.track) else {
                continue;
            };
            *cell = json!({ "note": null, "inst": null, "vol": null, "fx": null });
        }
    }
    let mut written = 0usize;
    for hit in &result.hits {
        if hit.row < 0 || hit.row as usize >= height {
            continue;
        }
        let Some(voice) = result.voices.get(hit.voice) else {
            continue;
        };
        let Some(cell) = rows[hit.row as usize]
            .as_array_mut()
            .and_then(|cells| cells.get_mut(voice.track))
        else {
            continue;
        };
        if !cell.is_object() {
            *cell = json!({ "note": null, "inst": null, "vol": null, "fx": null });
        }
        let inst = instrument_for_voice(voice, hit.voice);
        let vol = clamp(js_round(hit.velocity as f64 / 127.0 * 64.0), 1.0, 64.0) as i64;
        cell["note"] = json!(voice.note);
        cell["inst"] = json!(inst as u64);
        cell["vol"] = json!(vol as u64);
        cell["len"] = json!(voice.gate);
        written += 1;
    }
    written
}

/// The instrument matched to a generated voice's role, or the cursor fallback.
/// Mirrors `generativeInstrument` in `src/main.ts`.
pub fn generative_instrument(voice: &GenerativeVoice, project_names: &[String], fallback: usize) -> usize {
    let wanted: &[&str] = match voice.name {
        "Kick" => &["kick"],
        "Perc 1" => &["pluck", "perc"],
        "Clap" => &["snare", "clap"],
        "Perc 2" => &["bell", "perc"],
        "Hi-hat" => &["hat"],
        "Texture" => &["pad", "texture"],
        _ => &[],
    };
    let names: Vec<String> = project_names.iter().map(|n| n.to_lowercase()).collect();
    if let Some(idx) = names
        .iter()
        .position(|name| wanted.iter().any(|w| name == w))
    {
        return idx;
    }
    if let Some(idx) = names
        .iter()
        .position(|name| wanted.iter().any(|w| name.contains(w)))
    {
        return idx;
    }
    fallback
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::tuning::edotuning;

    fn pattern_rows(tracks: usize, rows: usize) -> Vec<Value> {
        (0..rows)
            .map(|_| {
                Value::Array(
                    (0..tracks)
                        .map(|_| json!({ "note": null, "inst": null, "vol": null, "fx": null }))
                        .collect(),
                )
            })
            .collect()
    }

    #[test]
    fn euclid_mask_matches_the_classic_figures() {
        assert_eq!(rhythm_text(&euclid_mask(3, 8, 0)), "\u{25CF}\u{b7}\u{b7}\u{25CF}\u{b7}\u{b7}\u{25CF}\u{b7}");
        assert_eq!(rhythm_text(&euclid_mask(5, 8, 0)), "\u{25CF}\u{b7}\u{25CF}\u{25CF}\u{b7}\u{25CF}\u{25CF}\u{b7}");
        assert_eq!(euclid_mask(0, 8, 0), vec![false; 8]);
        assert_eq!(euclid_mask(8, 8, 0), vec![true; 8]);
        let rotated = euclid_mask(3, 8, 1);
        assert_eq!(rotated, vec![false, true, false, false, true, false, false, true]);
        assert_eq!(euclid_rows(5, 16, 0, 64).len(), 20);
        let first = euclid_rows(5, 16, 0, 64);
        assert_eq!(&first[..4], &[0, 3, 6, 9]);
        assert_eq!(polyrhythm_masks(&[(3, 16, 0), (5, 16, 0)], 16).len(), 2);
    }

    #[test]
    fn euclid_fill_replaces_notes_only_on_its_own_track() {
        let mut rows = pattern_rows(3, 16);
        rows[0][2]["note"] = json!(7);
        rows[1][2]["inst"] = json!(2);
        let fills = vec![
            EuclidFill {
                track: 1,
                pulses: 3,
                steps: 8,
                rotation: 0,
                note: 48.0,
                inst: 1,
                vol: Some(51),
            },
            EuclidFill {
                track: 1,
                pulses: 5,
                steps: 8,
                rotation: 0,
                note: 60.0,
                inst: 1,
                vol: Some(40),
            },
        ];
        let written = fill_euclid_rows(&mut rows, &fills);
        assert_eq!(written, 6);
        assert_eq!(rows[0][1]["note"], json!(48.0));
        assert_eq!(rows[0][1]["vol"], json!(51));
        assert_eq!(rows[3][1]["note"], json!(48.0));
        assert_eq!(rows[1][1]["note"], Value::Null);
        // A second line on the same track is ignored.
        assert_eq!(rows[7][1]["note"], Value::Null);
        assert_eq!(rows[0][2]["note"], json!(7));
        assert_eq!(rows[1][2]["inst"], json!(2));
    }

    #[test]
    fn seed_euclid_lines_use_the_tuning_root_and_fifth() {
        let t = edotuning(12.0);
        let lines = seed_euclid_lines(&t, 4);
        assert_eq!(lines.len(), 2);
        assert_eq!(lines[0].note, "C-4");
        assert_eq!(lines[1].note, "G-4");
        assert_eq!(lines[0].vol, EUCLID_DEFAULT_VOL);
        let t31 = edotuning(31.0);
        let lines31 = seed_euclid_lines(&t31, 4);
        assert_eq!(lines31[0].note, "00.4");
        assert_eq!(lines31[1].note, "18.4");
        assert_eq!(lines31[0].pulses, 3);
        assert_eq!(lines31[1].pulses, 5);
    }

    #[test]
    fn generative_options_normalise_like_the_web() {
        let clamped = normalize_generative_options(&GenerativeOptions {
            seed: -3,
            bars: 99,
            density: f64::NAN,
            evolution: -1.0,
            intro: true,
            breakbeats: true,
        });
        assert_eq!(clamped.seed, 1);
        assert_eq!(clamped.bars, 16);
        assert_eq!(clamped.density, 0.54);
        assert_eq!(clamped.evolution, 0.0);
        assert!(clamped.intro);
        assert!(clamped.breakbeats);
    }

    #[test]
    fn poly_metatron_is_deterministic_and_keeps_hits_in_range() {
        let base = normalize_generative_options(&GenerativeOptions {
            seed: 90210,
            bars: 8,
            density: 0.54,
            evolution: 0.8,
            intro: true,
            breakbeats: true,
        });
        let result = generate_pattern(&base);
        assert_eq!(result.rows, base.bars * GEN_STEPS_PER_BAR);
        assert_eq!(result.voices.len(), GEN_VOICES);
        assert!(result.voices.iter().all(|v| (1..=21).contains(&v.length)));
        assert!(result
            .voices
            .iter()
            .all(|v| [1, 2, 3, 5, 8].contains(&v.division)));
        assert!(!result.hits.is_empty());
        for hit in &result.hits {
            assert!(hit.row >= 0 && hit.row < result.rows);
            assert_eq!(hit.bar, hit.row / GEN_STEPS_PER_BAR);
            assert_eq!(hit.step, hit.row % GEN_STEPS_PER_BAR);
            assert!(hit.voice < result.voices.len());
            assert!((1..=127).contains(&hit.velocity));
        }
        let keys: HashSet<(usize, i64)> = result.hits.iter().map(|h| (h.voice, h.row)).collect();
        assert_eq!(keys.len(), result.hits.len());

        let repeat = generate_pattern(&base);
        assert_eq!(repeat, result);
        let other = generate_pattern(&GenerativeOptions {
            seed: base.seed + 1,
            ..base.clone()
        });
        assert_ne!(other.hits, result.hits);

        let intro_hits: Vec<&GenerativeHit> = result.hits.iter().filter(|h| h.row == 0).collect();
        assert_eq!(intro_hits.len(), 1);
        assert!(intro_hits[0].voice > 0);
        assert!(result.summary.kick_entry_delay > 0);
        assert!(result.summary.evolutions > 0);
        assert!(result.summary.mutations > 0);
    }

    #[test]
    fn poly_metatron_evolution_breaks_and_one_bar_rules_hold() {
        let any_breaks = (0..20).any(|i| {
            let r = generate_pattern(&GenerativeOptions {
                seed: 1000 + i,
                bars: 8,
                density: 0.6,
                evolution: 0.8,
                intro: true,
                breakbeats: true,
            });
            !r.summary.break_bars.is_empty()
        });
        assert!(any_breaks, "breakbeat scheduling can appear");

        let distinct_ok = (0..80).all(|i| {
            let r = generate_pattern(&GenerativeOptions {
                seed: 4000 + i,
                bars: 8,
                density: 0.54,
                evolution: 0.8,
                intro: true,
                breakbeats: true,
            });
            let mut lengths: Vec<i64> = r
                .voices
                .iter()
                .filter(|v| v.active)
                .map(|v| v.length)
                .collect();
            let before = lengths.len();
            lengths.sort_unstable();
            lengths.dedup();
            lengths.len() == before
        });
        assert!(distinct_ok, "active voices use distinct cycle lengths");

        let break_rewrites = (0..50).any(|i| {
            let r = generate_pattern(&GenerativeOptions {
                seed: 5000 + i,
                bars: 8,
                density: 0.54,
                evolution: 0.8,
                intro: true,
                breakbeats: true,
            });
            r.summary.break_bars.iter().any(|&bar| {
                let claps: Vec<&GenerativeHit> =
                    r.hits.iter().filter(|h| h.voice == 2 && h.bar == bar).collect();
                !claps.is_empty() && claps.iter().all(|h| [2, 6, 10, 13].contains(&h.step))
            })
        });
        assert!(break_rewrites, "break bars rewrite the clap to the break figure");

        let frozen = generate_pattern(&GenerativeOptions {
            seed: 77,
            bars: 8,
            density: 0.54,
            evolution: 0.0,
            intro: true,
            breakbeats: true,
        });
        assert_eq!(frozen.summary.evolutions, 0);
        assert_eq!(frozen.summary.mutations, 0);

        let one_bar = generate_pattern(&GenerativeOptions {
            seed: 7,
            bars: 1,
            ..GenerativeOptions::default()
        });
        assert_eq!(one_bar.rows, GEN_STEPS_PER_BAR);
        assert!(!one_bar.hits.is_empty());
        assert!(one_bar.hits.iter().any(|h| h.voice == 0));
        assert_eq!(one_bar.summary.kick_entry_delay, 0);
        assert!(one_bar.hits.iter().filter(|h| h.voice == 0).count() >= 3);

        let full = generate_pattern(&GenerativeOptions {
            seed: 90210,
            bars: 8,
            density: 0.54,
            evolution: 0.8,
            intro: true,
            breakbeats: true,
        });
        for (voice, v) in full.voices.iter().enumerate() {
            assert!(full
                .hits
                .iter()
                .filter(|h| h.voice == voice)
                .all(|h| h.row >= v.start_delay));
        }
        let masks = generative_masks(&full, full.rows);
        assert_eq!(masks.len(), full.voices.len());
        assert!(masks.iter().all(|m| m.len() == full.rows as usize));
    }

    #[test]
    fn generative_writer_owns_its_lanes_and_clears_stale_cells() {
        let result = generate_pattern(&GenerativeOptions {
            seed: 90210,
            bars: 8,
            density: 0.54,
            evolution: 0.8,
            intro: true,
            breakbeats: true,
        });
        let mut rows = pattern_rows(8, result.rows as usize);
        rows[0][0] = json!({
            "note": 99, "chord": [60, 64], "at": 3, "len": 27,
            "dup": { "count": 2, "time": 4, "chance": 1, "vel": 0.5, "pitch": 0 },
            "inst": 3, "vol": 20, "fx": { "cmd": 1, "val": 2 }
        });
        rows[0][7]["note"] = json!(12);
        let mut calls = 0usize;
        let written = write_generative_rows(&mut rows, &result, &mut |voice, _| {
            calls += 1;
            voice.track
        });
        assert_eq!(written, result.hits.len());
        assert_eq!(calls, result.hits.len());
        for hit in &result.hits {
            let cell = &rows[hit.row as usize][result.voices[hit.voice].track];
            assert!(cell["note"].is_number());
            let vol = cell["vol"].as_u64().unwrap();
            assert!((1..=64).contains(&vol));
            let len = cell["len"].as_i64().unwrap();
            assert!(len == 1 || len == 2);
            assert!(cell.get("chord").is_none());
            assert!(cell.get("fx").is_none() || cell["fx"].is_null());
        }
        assert_ne!(rows[0][0]["note"], json!(99));
        assert_eq!(rows[0][7]["note"], json!(12));
        // A hit only maps to an instrument through the role matcher with a
        // cursor fallback when the song has no matching instrument names.
        let names = vec!["Init".to_string(), "Kick 808".to_string()];
        assert_eq!(generative_instrument(&result.voices[0], &names, 0), 1);
        assert_eq!(generative_instrument(&result.voices[4], &names, 0), 0);
    }

    #[test]
    fn generative_writer_skips_voices_past_the_song_tracks() {
        let result = generate_pattern(&GenerativeOptions {
            seed: 90210,
            bars: 4,
            density: 0.54,
            evolution: 0.65,
            intro: true,
            breakbeats: true,
        });
        // A new project has one song track, as in the web app: only voice 0
        // (Kick) has a lane, and the other voices are skipped instead of
        // creating cells that have no track metadata.
        let mut one = pattern_rows(1, result.rows as usize);
        let written_one = write_generative_rows(&mut one, &result, &mut |_, _| 0);
        let kick_hits = result
            .hits
            .iter()
            .filter(|h| result.voices[h.voice].track == 0)
            .count();
        assert!(kick_hits > 0);
        assert_eq!(written_one, kick_hits);
        assert!(one.iter().all(|row| row.as_array().unwrap().len() == 1));

        let mut six = pattern_rows(6, result.rows as usize);
        let written_six = write_generative_rows(&mut six, &result, &mut |_, _| 0);
        assert_eq!(written_six, result.hits.len());
        assert!(written_six > written_one);
    }

    #[test]
    fn generative_options_round_trip_through_json() {
        let options = GenerativeOptions {
            seed: 42,
            bars: 8,
            density: 0.6,
            evolution: 0.7,
            intro: false,
            breakbeats: false,
        };
        let text = serde_json::to_string(&options).unwrap();
        let back: GenerativeOptions = serde_json::from_str(&text).unwrap();
        assert_eq!(back, options);
        assert_eq!(options.seed, 42);
    }
}
