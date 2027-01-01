//! On-screen piano keys: Daruma Rusty's port of `src/pianokeys.ts` and of
//! Reason's On-screen Piano Keys window. One key per degree of the loaded
//! tuning over two octaves plus the top root, Mouse and Computer Keys modes,
//! Repeat, Hold, Sustain, Velocity and Velocity Variation, octave stepping and
//! REC into the pattern at the playhead with the velocity in the volume column.

use super::chordwheel::{centered_window_pos, linked_wash, unique_degrees};
use super::*;
use crate::i18n::tr;
use crate::model::{row_seconds, AUDITION_VOICES};
use crate::notation::{note_label, note_name};
use crate::tuning::{cents_of, Tuning};
use egui::{Align2, CornerRadius, Pos2, Rect, Sense, Stroke, Vec2};

pub(crate) const BOARD_W: f32 = 632.0;
pub(crate) const BOARD_H: f32 = 190.0;
const OVERVIEW_W: f32 = 884.0;
const OVERVIEW_H: f32 = 34.0;
const OVERVIEW_OCTAVES: i64 = 10;
const MAX_OCTAVE: i32 = 9;
const BLACK_CENTS: [f64; 5] = [100.0, 300.0, 600.0, 800.0, 1000.0];
const WHITE: Color32 = Color32::from_rgb(0xe7, 0xe3, 0xdb);
const BLACK: Color32 = Color32::from_rgb(0x19, 0x1a, 0x1e);
const WHITE_LINE: Color32 = Color32::from_rgb(0xb9, 0xb4, 0xaa);
const SUSTAIN_WHITE: Color32 = Color32::from_rgb(0x9e, 0xdc, 0xf2);
const SUSTAIN_BLACK: Color32 = Color32::from_rgb(0x2d, 0x81, 0x9f);
/// The computer-key caps over the first two octaves (Z-M, Q-U).
const KEY_CAPS: [&str; 24] = [
    "Z", "S", "X", "D", "C", "V", "G", "B", "H", "N", "J", "M", "Q", "2", "W", "3", "E", "R",
    "5", "T", "6", "Y", "7", "U",
];

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(crate) enum PianoMode {
    Mouse,
    Keys,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(crate) enum VelocityVariation {
    None,
    Subtle,
    Wide,
}

impl VelocityVariation {
    pub const ALL: [VelocityVariation; 3] = [
        VelocityVariation::None,
        VelocityVariation::Subtle,
        VelocityVariation::Wide,
    ];

    pub fn label(self) -> &'static str {
        match self {
            VelocityVariation::None => "None",
            VelocityVariation::Subtle => "Subtle",
            VelocityVariation::Wide => "Wide",
        }
    }

    fn spread(self) -> f64 {
        match self {
            VelocityVariation::None => 0.0,
            VelocityVariation::Subtle => 10.0,
            VelocityVariation::Wide => 25.0,
        }
    }
}

#[derive(Clone, Debug, PartialEq)]
pub(crate) struct PianoVoice {
    pub slot: usize,
    pub degree: f64,
    pub vel: u8,
    pub inst: usize,
    pub down: bool,
    pub latched: bool,
    pub sustained: bool,
}

#[derive(Clone)]
pub(crate) struct PianoState {
    pub open: bool,
    pub mode: PianoMode,
    pub repeat: bool,
    pub hold: bool,
    pub sustain: bool,
    pub velocity: u8,
    pub variation: VelocityVariation,
    /// Voices, oldest first; at most AUDITION_VOICES.
    pub voices: Vec<PianoVoice>,
    /// Computer keys held down, with the degree each started.
    pub keyboard_keys: Vec<(egui::Key, f64)>,
    /// The degree the mouse button started, when Hold is off.
    pub pointer_down: Option<f64>,
    pub hover: Option<f64>,
    pub last_degree: Option<f64>,
    pub repeat_at: Option<Instant>,
    /// Instrument the host was last preluded for, so a chain is sent once.
    pub sync_inst: Option<usize>,
    /// Why Hold went off and who took the shared voices, shown for a few seconds.
    pub hold_notice: Option<(String, Instant)>,
    rng: u64,
    #[cfg(test)]
    pub last_board_rect: Option<Rect>,
}

impl Default for PianoState {
    fn default() -> Self {
        let seed = std::time::SystemTime::now()
            .duration_since(std::time::UNIX_EPOCH)
            .map(|d| d.as_nanos() as u64)
            .unwrap_or(0x9E37_79B9_7F4A_7C15)
            | 1;
        Self {
            open: false,
            mode: PianoMode::Mouse,
            repeat: false,
            hold: false,
            sustain: false,
            velocity: 98,
            variation: VelocityVariation::None,
            voices: Vec::new(),
            keyboard_keys: Vec::new(),
            pointer_down: None,
            hover: None,
            last_degree: None,
            repeat_at: None,
            sync_inst: None,
            hold_notice: None,
            rng: seed,
            #[cfg(test)]
            last_board_rect: None,
        }
    }
}

impl PianoState {
    /// Next xorshift value in 0..1, so variation needs no extra dependency.
    fn next_unit(&mut self) -> f64 {
        let mut x = self.rng;
        x ^= x << 13;
        x ^= x >> 7;
        x ^= x << 17;
        self.rng = x.max(1);
        (self.rng >> 11) as f64 / ((1u64 << 53) as f64)
    }

    pub(crate) fn sample_velocity(&mut self) -> u8 {
        let spread = self.variation.spread();
        let offset = if spread > 0.0 {
            (self.next_unit() * 2.0 - 1.0) * spread
        } else {
            0.0
        };
        (self.velocity as f64 + offset)
            .round()
            .clamp(1.0, 127.0) as u8
    }
}

#[derive(Clone, Copy, Debug, PartialEq)]
pub(crate) struct PianoKey {
    pub degree: f64,
    pub step: i64,
    pub octave: i64,
    pub black: bool,
    pub x: f32,
    pub y: f32,
    pub w: f32,
    pub h: f32,
}

fn divisions_int(t: &Tuning) -> i64 {
    t.divisions.round().max(1.0) as i64
}

/// The degree in one octave nearest each of a piano's five black keys.
pub(crate) fn piano_black_steps(t: &Tuning) -> Vec<i64> {
    let d = divisions_int(t);
    let mut out = Vec::new();
    for target in BLACK_CENTS {
        let mut best: i64 = -1;
        let mut best_gap = 50.0f64;
        for off in 0..d {
            let gap = (cents_of(t, off as f64) - target).abs();
            if gap < best_gap {
                best_gap = gap;
                best = off;
            }
        }
        if best >= 0 && !out.contains(&best) {
            out.push(best);
        }
    }
    out
}

/// Two octaves of the tuning plus the top root, laid out like a piano: dark
/// keys sit over the boundary between two whites. `base_octave` is the
/// app-wide octave (0–9), so the window and the pattern editor share one.
pub(crate) fn layout_piano(
    t: &Tuning,
    base_octave: i32,
    width: f32,
    height: f32,
) -> Vec<PianoKey> {
    let d = divisions_int(t);
    let darks = piano_black_steps(t);
    let total = 2 * d + 1;
    let octave = base_octave.clamp(0, MAX_OCTAVE) as i64;
    let mut whites = 0i64;
    for i in 0..total {
        if !darks.contains(&(i.rem_euclid(d))) {
            whites += 1;
        }
    }
    let white_w = width / whites.max(1) as f32;
    let black_w = (white_w * 0.62).min(26.0);
    let black_h = height * 0.62;
    let mut keys = Vec::with_capacity(total as usize);
    let mut wi = 0i64;
    for i in 0..total {
        let step = i.rem_euclid(d);
        let black = darks.contains(&step);
        let degree = (octave * d + i) as f64;
        let line = i.div_euclid(d);
        if black {
            let cx = wi as f32 * white_w;
            keys.push(PianoKey {
                degree,
                step,
                octave: octave + line,
                black,
                x: cx - black_w / 2.0,
                y: 0.0,
                w: black_w,
                h: black_h,
            });
        } else {
            keys.push(PianoKey {
                degree,
                step,
                octave: octave + line,
                black,
                x: wi as f32 * white_w,
                y: 0.0,
                w: white_w,
                h: height,
            });
            wi += 1;
        }
    }
    keys
}

/// The key under a point in board units; black keys win over the whites.
pub(crate) fn piano_key_at(keys: &[PianoKey], x: f32, y: f32) -> Option<usize> {
    for (i, key) in keys.iter().enumerate() {
        if key.black && x >= key.x && x <= key.x + key.w && y >= key.y && y <= key.y + key.h {
            return Some(i);
        }
    }
    for (i, key) in keys.iter().enumerate() {
        if !key.black && x >= key.x && x <= key.x + key.w && y >= key.y && y <= key.y + key.h {
            return Some(i);
        }
    }
    None
}

fn key_label(t: &Tuning, key: &PianoKey) -> String {
    if !t.is_scale() && (t.divisions - 12.0).abs() < 1e-9 {
        let name = note_name(t, key.degree);
        let trimmed = name.trim_end_matches(|c: char| c.is_ascii_digit() || c == '-');
        trimmed.to_string()
    } else {
        format!("{}", key.step)
    }
}

fn voice_state(voices: &[PianoVoice], degree: f64) -> Option<u8> {
    for v in voices {
        if (v.degree - degree).abs() < 1e-6 {
            if v.down {
                return Some(0);
            }
            if v.latched {
                return Some(1);
            }
            if v.sustained {
                return Some(2);
            }
        }
    }
    None
}

impl NativeApp {
    /// The keys Piano Keys selects for the other pickers: voices pressed or
    /// latched by Hold, else the hovered key. Sustain tails do not select.
    pub(crate) fn piano_selected_keys(&self) -> Vec<f64> {
        if !self.piano.open {
            return Vec::new();
        }
        let mut out: Vec<f64> = Vec::new();
        for v in &self.piano.voices {
            if (v.down || v.latched) && !out.iter().any(|d| (*d - v.degree).abs() < 1e-6) {
                out.push(v.degree);
            }
        }
        if out.is_empty() {
            if let Some(d) = self.piano.hover {
                out.push(d);
            }
        }
        unique_degrees(&out)
    }

    /// Cmd+I and the Pattern toolbar's Piano Keys button: open or close the
    /// on-screen keyboard. Chordomat and Snail Keys stay open beside it; the
    /// rhythm window, scale explorer and chord library still give way.
    pub(crate) fn toggle_piano_keys(&mut self) {
        if self.piano.open {
            self.close_piano();
            return;
        }
        self.stop_test_note();
        self.stop_roll_audition();
        self.close_rhythm();
        self.scale_explorer.open = false;
        self.chord_library.open = false;
        self.piano.open = true;
        self.piano.sync_inst = None;
        self.piano.hover = None;
        self.piano.repeat_at = None;
        self.status =
            "Piano Keys: play with the mouse or Z-M / Q-U; Repeat, Hold and Sustain shape the notes"
                .into();
    }

    /// Close the window. A latched Hold chord keeps sounding until Hold is off
    /// or Stop, like the other pickers; without Hold everything is released.
    pub(crate) fn close_piano(&mut self) {
        self.piano.repeat_at = None;
        let pointer = self.piano.pointer_down.take();
        if let Some(d) = pointer {
            self.piano_release_degree(d);
        }
        let degrees: Vec<f64> = self
            .piano
            .keyboard_keys
            .drain(..)
            .map(|(_, d)| d)
            .collect();
        for d in degrees {
            self.piano_release_degree(d);
        }
        if !self.piano.hold {
            self.piano_release_all_voices();
            self.piano.sustain = false;
        }
        self.piano.hover = None;
        self.piano.open = false;
    }

    /// Release every sound and turn Repeat, Hold and Sustain off; Stop, project
    /// loads and another picker call this.
    pub(crate) fn hush_piano(&mut self) {
        self.piano.repeat_at = None;
        self.piano.pointer_down = None;
        self.piano.keyboard_keys.clear();
        self.piano_release_all_voices();
        self.piano.hold = false;
        self.piano.sustain = false;
        self.piano.repeat = false;
        self.piano.hover = None;
        self.piano.sync_inst = None;
    }

    pub(crate) fn drop_piano(&mut self) {
        self.hush_piano();
        self.piano.open = false;
    }

    /// Give the shared audition voices to another picker: release piano voices
    /// and switches quietly, and note in the window why Hold went off.
    pub(crate) fn yield_piano_audition(&mut self, by: &str) {
        let was_hold = self.piano.hold;
        let had = was_hold
            || self.piano.sustain
            || self.piano.repeat
            || !self.piano.voices.is_empty();
        if !had {
            return;
        }
        self.hush_piano();
        if was_hold {
            self.piano.hold_notice = Some((
                format!("{by} took the sound \u{2014} Hold is off"),
                Instant::now(),
            ));
        }
    }

    pub(crate) fn piano_release_all_voices(&mut self) {
        let old: Vec<(usize, usize)> = self
            .piano
            .voices
            .drain(..)
            .map(|v| (v.slot, v.inst))
            .collect();
        for (slot, inst) in old {
            let msg = self.project.live_note_off_message(inst, slot);
            self.host.send(vec![msg]);
        }
    }

    pub(crate) fn piano_release_voice(&mut self, slot: usize) {
        if let Some(pos) = self.piano.voices.iter().position(|v| v.slot == slot) {
            let voice = self.piano.voices.remove(pos);
            let msg = self
                .project
                .live_note_off_message(voice.inst, voice.slot);
            self.host.send(vec![msg]);
        }
    }

    fn piano_find_voice(&self, degree: f64) -> Option<usize> {
        self.piano
            .voices
            .iter()
            .position(|v| (v.degree - degree).abs() < 1e-6)
    }

    fn piano_voice_on(&mut self, slot: usize, degree: f64, vel: u8) -> Option<usize> {
        let inst = self.instrument;
        if inst >= self.project.instrument_count() {
            self.status = "No instrument selected".into();
            return None;
        }
        self.stop_test_note();
        let Some(on) = self
            .project
            .live_note_message(inst, slot, degree, (vel as f64 / 127.0).clamp(0.01, 1.0))
        else {
            return None;
        };
        // The piano shares the four audition voices with both pickers:
        // taking them releases their Hold latches and notes which window did.
        self.yield_chord_audition("Piano Keys");
        self.yield_spiral_audition("Piano Keys");
        let mut msgs = Vec::new();
        if self.piano.sync_inst != Some(inst) {
            msgs.extend(self.live_prelude(inst));
            self.piano.sync_inst = Some(inst);
        }
        msgs.push(on);
        self.host.send(msgs);
        Some(inst)
    }

    fn piano_base_degree(&self) -> f64 {
        let d = divisions_int(&self.project.tuning());
        self.octave.clamp(0, MAX_OCTAVE) as f64 * d as f64
    }

    /// Release a degree when no source still holds it. Sustain keeps it ringing;
    /// Hold keeps a latched key; otherwise its voice is released.
    pub(crate) fn piano_release_degree(&mut self, degree: f64) {
        if self
            .piano
            .pointer_down
            .is_some_and(|d| (d - degree).abs() < 1e-6)
        {
            return;
        }
        if self
            .piano
            .keyboard_keys
            .iter()
            .any(|(_, d)| (*d - degree).abs() < 1e-6)
        {
            return;
        }
        let Some(pos) = self.piano_find_voice(degree) else {
            return;
        };
        self.piano.voices[pos].down = false;
        if self.piano.voices[pos].latched {
            return;
        }
        if self.piano.sustain {
            self.piano.voices[pos].sustained = true;
            return;
        }
        if self.piano.voices[pos].sustained {
            return;
        }
        let slot = self.piano.voices[pos].slot;
        self.piano_release_voice(slot);
    }

    fn piano_touch_voice(&mut self, pos: usize) {
        if pos + 1 < self.piano.voices.len() {
            let v = self.piano.voices.remove(pos);
            self.piano.voices.push(v);
        }
    }

    fn piano_start_new(
        &mut self,
        degree: f64,
        vel: u8,
        down: bool,
        latched: bool,
        sustained: bool,
    ) -> bool {
        let used: Vec<usize> = self.piano.voices.iter().map(|v| v.slot).collect();
        let slot = match (0..AUDITION_VOICES).find(|i| !used.contains(i)) {
            Some(i) => i,
            None => {
                let Some(old) = (!self.piano.voices.is_empty()).then(|| self.piano.voices.remove(0))
                else {
                    return false;
                };
                let msg = self
                    .project
                    .live_note_off_message(old.inst, old.slot);
                self.host.send(vec![msg]);
                old.slot
            }
        };
        let Some(inst) = self.piano_voice_on(slot, degree, vel) else {
            return false;
        };
        self.piano.voices.push(PianoVoice {
            slot,
            degree,
            vel,
            inst,
            down,
            latched,
            sustained,
        });
        true
    }

    /// Press a key: Hold toggles its latch; otherwise the key retriggers or
    /// starts a voice. If REC is armed and the transport runs, the held voices
    /// are written at the playhead with this velocity.
    pub(crate) fn piano_start_down(&mut self, degree: f64, ctx: &egui::Context) {
        if !self.piano.open || !degree.is_finite() || degree < 0.0 {
            return;
        }
        if degree < self.piano_base_degree() - 1e-9 {
            return;
        }
        let vel = self.piano.sample_velocity();
        self.piano.last_degree = Some(degree);
        if self.piano.hold {
            if let Some(pos) = self.piano_find_voice(degree) {
                if self.piano.voices[pos].latched {
                    self.piano.voices[pos].latched = false;
                    if !self.piano.voices[pos].down && !self.piano.voices[pos].sustained {
                        let slot = self.piano.voices[pos].slot;
                        self.piano_release_voice(slot);
                    }
                    ctx.request_repaint();
                    return;
                }
                self.piano.voices[pos].latched = true;
                self.piano.voices[pos].down = false;
                self.piano.voices[pos].sustained = false;
                let slot = self.piano.voices[pos].slot;
                if let Some(inst) = self.piano_voice_on(slot, degree, vel) {
                    self.piano.voices[pos].inst = inst;
                    self.piano.voices[pos].vel = vel;
                    self.piano_touch_voice(pos);
                } else {
                    self.piano_release_voice(slot);
                }
            } else {
                self.piano_start_new(degree, vel, false, true, false);
            }
            self.piano_record_now(vel);
            ctx.request_repaint();
            return;
        }
        if let Some(pos) = self.piano_find_voice(degree) {
            self.piano.voices[pos].down = true;
            self.piano.voices[pos].sustained = false;
            let slot = self.piano.voices[pos].slot;
            if let Some(inst) = self.piano_voice_on(slot, degree, vel) {
                self.piano.voices[pos].inst = inst;
                self.piano.voices[pos].vel = vel;
                self.piano_touch_voice(pos);
            } else {
                self.piano_release_voice(slot);
            }
        } else {
            self.piano_start_new(degree, vel, true, false, false);
        }
        self.piano_record_now(vel);
        ctx.request_repaint();
    }

    pub(crate) fn piano_key_press(&mut self, key: egui::Key, ctx: &egui::Context) {
        if !self.piano.open || self.piano.mode != PianoMode::Keys {
            return;
        }
        if self.piano.keyboard_keys.iter().any(|(k, _)| *k == key) {
            return;
        }
        let Some(off) = key_semitone(key) else {
            return;
        };
        let degree = self.piano_base_degree() + off as f64;
        if !self.piano.hold {
            self.piano.keyboard_keys.push((key, degree));
        }
        self.piano_start_down(degree, ctx);
    }

    pub(crate) fn piano_key_release(&mut self, key: egui::Key) {
        if !self.piano.open {
            return;
        }
        if let Some(pos) = self
            .piano
            .keyboard_keys
            .iter()
            .position(|(k, _)| *k == key)
        {
            let (_, degree) = self.piano.keyboard_keys.remove(pos);
            self.piano_release_degree(degree);
        }
    }

    pub(crate) fn piano_release_keys(&mut self) {
        let degrees: Vec<f64> = self
            .piano
            .keyboard_keys
            .drain(..)
            .map(|(_, d)| d)
            .collect();
        for d in degrees {
            self.piano_release_degree(d);
        }
    }

    pub(crate) fn piano_set_mode(&mut self, mode: PianoMode, ctx: &egui::Context) {
        if self.piano.mode == mode {
            return;
        }
        if mode == PianoMode::Mouse {
            self.piano_release_keys();
        }
        self.piano.mode = mode;
        ctx.request_repaint();
    }

    pub(crate) fn piano_set_octave(&mut self, octave: i32, ctx: &egui::Context) {
        let next = octave.clamp(0, MAX_OCTAVE);
        self.piano_release_keys();
        if let Some(d) = self.piano.pointer_down.take() {
            self.piano_release_degree(d);
        }
        if next != self.octave {
            self.octave = next;
        }
        ctx.request_repaint();
    }

    pub(crate) fn piano_set_hold(&mut self, on: bool, ctx: &egui::Context) {
        self.piano.hold = on;
        self.piano.repeat_at = None;
        if on {
            self.piano.hold_notice = None;
        }
        if !on {
            let old: Vec<PianoVoice> = self.piano.voices.drain(..).collect();
            let mut keep = Vec::new();
            let mut release = Vec::new();
            for mut v in old {
                if v.latched {
                    v.latched = false;
                    if !v.down && !v.sustained {
                        release.push(v);
                    } else {
                        keep.push(v);
                    }
                } else {
                    keep.push(v);
                }
            }
            self.piano.voices = keep;
            for v in release {
                let msg = self.project.live_note_off_message(v.inst, v.slot);
                self.host.send(vec![msg]);
            }
        }
        ctx.request_repaint();
    }

    pub(crate) fn piano_set_sustain(&mut self, on: bool, ctx: &egui::Context) {
        self.piano.sustain = on;
        if !on {
            let old: Vec<PianoVoice> = self.piano.voices.drain(..).collect();
            let mut keep = Vec::new();
            let mut release = Vec::new();
            for mut v in old {
                if v.sustained {
                    v.sustained = false;
                    if !v.down && !v.latched {
                        release.push(v);
                    } else {
                        keep.push(v);
                    }
                } else {
                    keep.push(v);
                }
            }
            self.piano.voices = keep;
            for v in release {
                let msg = self.project.live_note_off_message(v.inst, v.slot);
                self.host.send(vec![msg]);
            }
        }
        ctx.request_repaint();
    }

    /// Write the held or latched voices at the playhead as one note or chord
    /// cell on the selected track, velocity in the volume column.
    pub(crate) fn piano_record_now(&mut self, velocity: u8) {
        if !self.picker_rec || !self.playing {
            return;
        }
        let Some(row) = self.pattern_playhead() else {
            return;
        };
        let mut notes: Vec<f64> = self
            .piano
            .voices
            .iter()
            .filter(|v| v.down || v.latched)
            .map(|v| v.degree)
            .collect();
        notes.sort_by(|a, b| a.partial_cmp(b).unwrap_or(std::cmp::Ordering::Equal));
        notes.dedup_by(|a, b| (*a - *b).abs() < 1e-9);
        if notes.is_empty() || self.project.pattern_count() == 0 {
            return;
        }
        let tracks = self.project.track_count(self.pattern);
        if tracks == 0 || self.cursor_track >= tracks {
            return;
        }
        let (p, tr) = (self.pattern, self.cursor_track);
        let rows = self.project.pattern_rows(p);
        let len = self
            .chord_wheel
            .write
            .length
            .ticks(self.project.speed(), rows.saturating_sub(row));
        let prev_inst = self.project.cell_inst(p, row, tr);
        self.push_undo();
        let written = self.project.set_chord_cell(
            p,
            row,
            tr,
            &notes,
            self.instrument as u64,
            len,
        );
        if written == 0 {
            self.undo.pop();
            return;
        }
        if let Some(inst) = prev_inst {
            self.project.set_cell_inst(p, row, tr, Some(inst));
        }
        let vol = ((velocity as f64 / 127.0) * 64.0).round().clamp(0.0, 64.0) as u64;
        self.project.set_cell_vol(p, row, tr, Some(vol));
        self.dirty = true;
        let t = self.project.tuning();
        let what = if written == 1 {
            format!("Recorded {}", note_label(&t, notes[0], self.notation))
        } else {
            format!("Recorded {written} voices")
        };
        self.status = format!(
            "{what} \u{b7} row {row:02X} \u{b7} velocity {velocity} \u{b7} Cmd+Z to undo"
        );
    }

    fn paint_piano_key(
        p: &egui::Painter,
        rect: Rect,
        t: &Tuning,
        key: &PianoKey,
        base_degree: f64,
        state: Option<u8>,
        hover: bool,
        linked: bool,
        mode: PianoMode,
        c: &Palette,
    ) {
        let at = |x: f32, y: f32| Pos2::new(rect.left() + x, rect.top() + y);
        let base = if key.black { BLACK } else { WHITE };
        let fill = match state {
            Some(0) => c.accent,
            Some(1) => c.accent_2,
            Some(2) => {
                if key.black {
                    SUSTAIN_BLACK
                } else {
                    SUSTAIN_WHITE
                }
            }
            _ if linked => linked_wash(base, c.accent, key.black),
            _ => base,
        };
        let key_rect = Rect::from_min_size(at(key.x, key.y), Vec2::new(key.w.max(1.0), key.h.max(1.0)));
        p.rect_filled(key_rect, CornerRadius::same(2), fill);
        let stroke = if state.is_some() {
            Stroke::new(1.5_f32, Color32::from_rgb(0x10, 0x12, 0x16))
        } else if hover || linked {
            Stroke::new(2.0_f32, c.accent)
        } else if key.black {
            Stroke::new(1.0_f32, BLACK)
        } else {
            Stroke::new(1.0_f32, WHITE_LINE)
        };
        p.rect_stroke(key_rect, CornerRadius::same(2), stroke, egui::StrokeKind::Inside);

        let off = (key.degree - base_degree).round() as i64;
        let cap = if mode == PianoMode::Keys && (0..24).contains(&off) {
            Some(KEY_CAPS[off as usize])
        } else {
            None
        };
        let min_w = if key.black { 13.0 } else { 11.0 };
        if key.w < min_w {
            return;
        }
        let label_color = if state.is_some() {
            Color32::from_rgb(0x10, 0x12, 0x16)
        } else if key.black {
            Color32::from_rgb(0xe7, 0xe3, 0xdb)
        } else {
            Color32::from_rgb(0x4d, 0x4a, 0x43)
        };
        let label_y = key.y + key.h - if key.black { 8.0 } else if key.w >= 38.0 { 15.0 } else { 9.0 };
        if key.black {
            let text = match cap {
                Some(cap) => cap.to_string(),
                None if key.w >= 18.0 => key_label(t, key),
                None => return,
            };
            let size = (key.w * 0.52).clamp(7.0, 11.0);
            p.text(
                at(key.x + key.w / 2.0, label_y),
                Align2::CENTER_CENTER,
                text,
                mono(size),
                label_color,
            );
            return;
        }
        let primary = match cap {
            Some(cap) => cap.to_string(),
            None => key_label(t, key),
        };
        let size = match cap {
            Some(_) => (key.w * 0.32).clamp(9.0, 15.0),
            None => (key.w * 0.28).clamp(8.0, 13.0),
        };
        p.text(
            at(key.x + key.w / 2.0, label_y),
            Align2::CENTER_CENTER,
            primary,
            mono(size),
            label_color,
        );
        if let Some(_) = cap {
            if key.w >= 38.0 && (t.is_scale() || (t.divisions - 12.0).abs() >= 1e-9) {
                p.text(
                    at(key.x + key.w / 2.0, key.y + key.h - 4.0),
                    Align2::CENTER_CENTER,
                    format!("{}", key.step),
                    mono((size * 0.68).max(7.0)),
                    if state.is_some() {
                        Color32::from_rgb(0x10, 0x12, 0x16)
                    } else {
                        Color32::from_rgb(0x77, 0x73, 0x6a)
                    },
                );
            }
        }
    }

    pub(crate) fn piano_tick_repeat(&mut self, ctx: &egui::Context) {
        if !self.piano.open || !self.piano.repeat {
            self.piano.repeat_at = None;
            return;
        }
        if !self.piano.voices.iter().any(|v| v.down || v.latched) {
            self.piano.repeat_at = None;
            return;
        }
        let interval = row_seconds(self.project.bpm(), self.project.speed()).clamp(0.05, 2.0);
        let now = Instant::now();
        match self.piano.repeat_at {
            None => {
                self.piano.repeat_at = Some(now + Duration::from_secs_f64(interval));
                ctx.request_repaint_after(Duration::from_secs_f64(interval));
            }
            Some(at) if now >= at => {
                let voices: Vec<(usize, f64)> = self
                    .piano
                    .voices
                    .iter()
                    .filter(|v| v.down || v.latched)
                    .map(|v| (v.slot, v.degree))
                    .collect();
                for (slot, degree) in voices {
                    let vel = self.piano.sample_velocity();
                    if let Some(inst) = self.piano_voice_on(slot, degree, vel) {
                        if let Some(v) = self.piano.voices.iter_mut().find(|v| v.slot == slot) {
                            v.vel = vel;
                            v.inst = inst;
                        }
                    }
                }
                self.piano.repeat_at = Some(now + Duration::from_secs_f64(interval));
                ctx.request_repaint_after(Duration::from_secs_f64(interval));
            }
            Some(at) => {
                ctx.request_repaint_after(at.saturating_duration_since(now));
            }
        }
    }

    pub(crate) fn piano_window(&mut self, ctx: &egui::Context) {
        if !self.piano.open {
            self.piano.repeat_at = None;
            if let Some(d) = self.piano.pointer_down.take() {
                self.piano_release_degree(d);
            }
            self.piano_release_keys();
            if !self.piano.hold {
                self.piano_release_all_voices();
                self.piano.sustain = false;
            }
            return;
        }
        let t = self.project.tuning();
        let octave = self.octave.clamp(0, MAX_OCTAVE);
        let base_degree = octave as f64 * divisions_int(&t) as f64;
        let keys = layout_piano(&t, octave, BOARD_W, BOARD_H);
        let picked_before = self.piano_selected_keys();
        let mut linked = self.chord_wheel_degrees();
        linked.extend(self.spiral_selected_keys());
        let linked = unique_degrees(&linked);
        let mut open = true;
        let default_pos = centered_window_pos(ctx.screen_rect(), Vec2::new(900.0, 440.0));
        egui::Window::new("Piano Keys")
            .open(&mut open)
            .collapsible(false)
            .resizable(false)
            .movable(true)
            .default_width(900.0)
            .default_pos(default_pos)
            .show(ctx, |ui| {
                ui.set_width(884.0);
                let c = *pal();

                // ------------------------------------------------ overview
                let (orect, oresp) =
                    ui.allocate_exact_size(Vec2::new(OVERVIEW_W, OVERVIEW_H), Sense::click());
                let op = ui.painter_at(orect);
                let band_x = 20.0;
                let band_w = OVERVIEW_W - 40.0;
                let band_y = 4.0;
                let band_h = OVERVIEW_H - 8.0;
                let band = Rect::from_min_size(
                    Pos2::new(orect.left() + band_x, orect.top() + band_y),
                    Vec2::new(band_w, band_h),
                );
                op.rect_filled(band, CornerRadius::same(2), c.well);
                op.rect_stroke(
                    band,
                    CornerRadius::same(2),
                    Stroke::new(1.0_f32, c.line),
                    egui::StrokeKind::Inside,
                );
                let d = divisions_int(&t);
                let total_deg = (OVERVIEW_OCTAVES * d).max(1) as f32;
                let step_w = band_w / total_deg;
                let darks = piano_black_steps(&t);
                for oct in 0..OVERVIEW_OCTAVES {
                    let x = band.left() + (oct * d) as f32 * step_w;
                    op.rect_filled(
                        Rect::from_min_size(Pos2::new(x, band.top()), Vec2::new(1.0, band_h)),
                        CornerRadius::ZERO,
                        c.line,
                    );
                    for &step in &darks {
                        let x = band.left() + (oct * d + step) as f32 * step_w;
                        op.rect_filled(
                            Rect::from_min_size(
                                Pos2::new(x, band.top()),
                                Vec2::new(step_w.max(1.0), band_h * 0.56),
                            ),
                            CornerRadius::ZERO,
                            c.line,
                        );
                    }
                }
                for deg in &linked {
                    let deg_i = deg.round() as i64;
                    let oct = deg_i.div_euclid(d);
                    let step = deg_i.rem_euclid(d);
                    if (0..OVERVIEW_OCTAVES).contains(&oct) {
                        let x = band.left() + (oct * d + step) as f32 * step_w;
                        op.rect_filled(
                            Rect::from_min_size(
                                Pos2::new(x, band.top() + 1.0),
                                Vec2::new(step_w.max(1.5), band_h - 2.0),
                            ),
                            CornerRadius::ZERO,
                            c.accent,
                        );
                    }
                }
                for v in &self.piano.voices {
                    let deg = v.degree.round() as i64;
                    let oct = deg.div_euclid(d);
                    let step = deg.rem_euclid(d);
                    if (0..OVERVIEW_OCTAVES).contains(&oct) {
                        let x = band.left() + (oct * d + step) as f32 * step_w;
                        op.rect_filled(
                            Rect::from_min_size(
                                Pos2::new(x, band.top() + 1.0),
                                Vec2::new(step_w.max(1.5), band_h - 2.0),
                            ),
                            CornerRadius::ZERO,
                            c.accent_2,
                        );
                    }
                }
                let span = 2.0f32;
                let vx = band.left() + (octave as f32 / OVERVIEW_OCTAVES as f32) * band_w;
                let vw = ((span / OVERVIEW_OCTAVES as f32) * band_w).max(4.0);
                let view = Rect::from_min_size(Pos2::new(vx, band.top()), Vec2::new(vw, band_h));
                op.rect_filled(
                    view,
                    CornerRadius::ZERO,
                    Color32::from_rgba_unmultiplied(
                        c.accent.r(),
                        c.accent.g(),
                        c.accent.b(),
                        46,
                    ),
                );
                op.rect_stroke(
                    view,
                    CornerRadius::ZERO,
                    Stroke::new(1.5_f32, c.accent),
                    egui::StrokeKind::Inside,
                );
                let cy = orect.center().y;
                for dir in [-1.0f32, 1.0] {
                    let cx = if dir < 0.0 {
                        orect.left() + 9.0
                    } else {
                        orect.right() - 9.0
                    };
                    op.add(egui::Shape::convex_polygon(
                        vec![
                            Pos2::new(cx + dir * 4.0, cy),
                            Pos2::new(cx - dir * 4.0, cy - 6.0),
                            Pos2::new(cx - dir * 4.0, cy + 6.0),
                        ],
                        c.accent,
                        Stroke::NONE,
                    ));
                }
                if oresp.clicked() {
                    if let Some(pos) = oresp.interact_pointer_pos() {
                        let lx = pos.x - orect.left();
                        if lx < 20.0 {
                            self.piano_set_octave(octave - 1, ctx);
                        } else if lx > OVERVIEW_W - 20.0 {
                            self.piano_set_octave(octave + 1, ctx);
                        } else {
                            let frac = ((lx - 20.0) / (OVERVIEW_W - 40.0)).clamp(0.0, 1.0);
                            let target = (frac * OVERVIEW_OCTAVES as f32 - span / 2.0)
                                .round()
                                .clamp(0.0, MAX_OCTAVE as f32)
                                as i32;
                            if target != octave {
                                self.piano_set_octave(target, ctx);
                            }
                        }
                    }
                }

                // --------------------------------------------------- modes
                ui.add_space(4.0);
                ui.horizontal(|ui| {
                    ui.add_space(326.0);
                    if btn(ui, "Mouse", self.piano.mode == PianoMode::Mouse)
                        .on_hover_text(tr(
                            "Play with the mouse only; typing still edits the pattern",
                        ))
                        .clicked()
                    {
                        self.piano_set_mode(PianoMode::Mouse, ctx);
                    }
                    if btn(ui, "Computer Keys", self.piano.mode == PianoMode::Keys)
                        .on_hover_text(tr(
                            "Play with Z–M and Q–U; − and = change octave",
                        ))
                        .clicked()
                    {
                        self.piano_set_mode(PianoMode::Keys, ctx);
                    }
                    ui.with_layout(Layout::right_to_left(Align::Center), |ui| {
                        if pill_button(ui, "REC", self.picker_rec, c.accent)
                            .on_hover_text(if self.picker_rec {
                                tr("Recording the keys you hold at the playhead — click to stop")
                            } else {
                                tr("Record the keys you hold at the playhead while the transport runs")
                            })
                            .clicked()
                        {
                            self.set_picker_rec(!self.picker_rec);
                        }
                    });
                });

                // ---------------------------------------------------- main
                ui.add_space(4.0);
                ui.horizontal(|ui| {
                    ui.spacing_mut().item_spacing.x = 10.0;
                    // left toggles
                    let mut toggle_repeat = false;
                    let mut toggle_hold = false;
                    let mut toggle_sustain = false;
                    ui.allocate_ui_with_layout(
                        Vec2::new(100.0, BOARD_H),
                        Layout::top_down(Align::LEFT),
                        |ui| {
                            ui.set_width(100.0);
                            ui.add_space(40.0);
                            if pill_button(ui, "Repeat", self.piano.repeat, c.accent)
                                .on_hover_text(tr(
                                    "Retrigger held keys once per row at the song tempo",
                                ))
                                .clicked()
                            {
                                toggle_repeat = true;
                            }
                            ui.add_space(6.0);
                            if pill_button(ui, "Hold", self.piano.hold, c.accent)
                                .on_hover_text(tr(
                                    "Latch pressed keys; press a latched key again to release it",
                                ))
                                .clicked()
                            {
                                toggle_hold = true;
                            }
                            ui.add_space(6.0);
                            if pill_button(ui, "Sustain", self.piano.sustain, c.accent_2)
                                .on_hover_text(tr(
                                    "Keep released keys ringing like a sustain pedal; turn off to release",
                                ))
                                .clicked()
                            {
                                toggle_sustain = true;
                            }
                        },
                    );
                    if toggle_repeat {
                        self.piano.repeat = !self.piano.repeat;
                        self.piano.repeat_at = None;
                    }
                    if toggle_hold {
                        let on = !self.piano.hold;
                        self.piano_set_hold(on, ctx);
                    }
                    if toggle_sustain {
                        let on = !self.piano.sustain;
                        self.piano_set_sustain(on, ctx);
                    }

                    // keyboard board
                    let (rect, resp) =
                        ui.allocate_exact_size(Vec2::new(BOARD_W, BOARD_H), Sense::click_and_drag());
                    #[cfg(test)]
                    {
                        self.piano.last_board_rect = Some(rect);
                    }
                    let p = ui.painter_at(rect);
                    p.rect_filled(rect, CornerRadius::same(6), c.well);
                    p.rect_stroke(
                        rect,
                        CornerRadius::same(6),
                        Stroke::new(1.0_f32, c.line),
                        egui::StrokeKind::Inside,
                    );
                    let pointer_pos = ui.ctx().pointer_hover_pos();
                    let local = pointer_pos
                        .filter(|pos| rect.contains(*pos))
                        .map(|pos| (pos.x - rect.left(), pos.y - rect.top()));
                    let hover_idx = local.and_then(|(x, y)| piano_key_at(&keys, x, y));
                    let hover_deg = hover_idx.map(|i| keys[i].degree);
                    self.piano.hover = hover_deg;
                    for key in keys.iter().filter(|k| !k.black) {
                        Self::paint_piano_key(
                            &p,
                            rect,
                            &t,
                            key,
                            base_degree,
                            voice_state(&self.piano.voices, key.degree),
                            hover_deg.is_some_and(|d| (d - key.degree).abs() < 1e-6),
                            linked.iter().any(|d| (*d - key.degree).abs() < 1e-6),
                            self.piano.mode,
                            &c,
                        );
                    }
                    for key in keys.iter().filter(|k| k.black) {
                        Self::paint_piano_key(
                            &p,
                            rect,
                            &t,
                            key,
                            base_degree,
                            voice_state(&self.piano.voices, key.degree),
                            hover_deg.is_some_and(|d| (d - key.degree).abs() < 1e-6),
                            linked.iter().any(|d| (*d - key.degree).abs() < 1e-6),
                            self.piano.mode,
                            &c,
                        );
                    }
                    let (primary_down, pressed) = ui.input(|i| {
                        (
                            i.pointer.primary_down(),
                            i.pointer.button_pressed(egui::PointerButton::Primary),
                        )
                    });
                    if pressed && resp.hovered() {
                        if let Some(idx) = hover_idx {
                            let degree = keys[idx].degree;
                            if self.piano.hold {
                                self.piano_start_down(degree, ctx);
                            } else {
                                self.piano.pointer_down = Some(degree);
                                self.piano_start_down(degree, ctx);
                            }
                        }
                    }
                    if let Some(old) = self.piano.pointer_down {
                        if !primary_down {
                            self.piano.pointer_down = None;
                            self.piano_release_degree(old);
                        } else if let Some(deg) = hover_deg {
                            if (deg - old).abs() > 1e-6 {
                                self.piano.pointer_down = Some(deg);
                                self.piano_release_degree(old);
                                self.piano_start_down(deg, ctx);
                            }
                        } else {
                            self.piano.pointer_down = None;
                            self.piano_release_degree(old);
                        }
                    } else if primary_down && !self.piano.hold && resp.hovered() {
                        if let Some(deg) = hover_deg {
                            self.piano.pointer_down = Some(deg);
                            self.piano_start_down(deg, ctx);
                        }
                    }

                    // right controls
                    ui.allocate_ui_with_layout(
                        Vec2::new(128.0, BOARD_H),
                        Layout::top_down(Align::LEFT),
                        |ui| {
                            ui.set_width(128.0);
                            ui.add_space(32.0);
                            ui.label(RichText::new(tr("Velocity")).size(10.5).color(c.dim_2));
                            let mut vel = self.piano.velocity as i32;
                            if ui
                                .add(
                                    egui::DragValue::new(&mut vel)
                                        .range(1..=127)
                                        .speed(1.0),
                                )
                                .changed()
                            {
                                self.piano.velocity = vel.clamp(1, 127) as u8;
                            }
                            ui.add_space(8.0);
                            ui.label(
                                RichText::new(tr("Velocity Variation"))
                                    .size(10.5)
                                    .color(c.dim_2),
                            );
                            let mut variation = self.piano.variation;
                            egui::ComboBox::from_id_salt("piano_variation")
                                .selected_text(tr(variation.label()))
                                .width(118.0)
                                .show_ui(ui, |ui| {
                                    for v in VelocityVariation::ALL {
                                        if ui
                                            .selectable_label(variation == v, tr(v.label()))
                                            .clicked()
                                        {
                                            variation = v;
                                        }
                                    }
                                });
                            self.piano.variation = variation;
                        },
                    );
                });

                // -------------------------------------------------- footer
                ui.add_space(6.0);
                let focus_degree = self.piano.hover.or(self.piano.last_degree).unwrap_or(base_degree);
                ui.horizontal(|ui| {
                    ui.label(
                        RichText::new(note_name(&t, focus_degree))
                            .size(22.0)
                            .color(c.bright),
                    );
                    ui.add_space(10.0);
                    ui.label(RichText::new(tr("Octave")).size(11.0).color(c.dim));
                    if pill_button(ui, "-", false, c.accent)
                        .on_hover_text(tr("Octave down (-)"))
                        .clicked()
                    {
                        self.piano_set_octave(self.octave - 1, ctx);
                    }
                    ui.label(
                        RichText::new(format!("{}", self.octave))
                            .size(12.0)
                            .color(c.text_2),
                    );
                    if pill_button(ui, "+", false, c.accent)
                        .on_hover_text(tr("Octave up (=)"))
                        .clicked()
                    {
                        self.piano_set_octave(self.octave + 1, ctx);
                    }
                    ui.with_layout(Layout::right_to_left(Align::Center), |ui| {
                        ui.label(
                            RichText::new(format!("{} \u{b7} {} keys", t.name, keys.len()))
                                .size(10.5)
                                .color(c.dim_3),
                        );
                    });
                });
                ui.add_space(2.0);
                // A short note when Chordomat or Snail Keys took the shared
                // sound voices and Hold turned off by itself; it replaces the
                // hint line for a few seconds.
                let notice = self.piano.hold_notice.clone().and_then(|(text, at)| {
                    let left = Duration::from_secs(4).saturating_sub(at.elapsed());
                    (left > Duration::ZERO).then_some((text, left))
                });
                if let Some((text, left)) = notice {
                    ui.vertical_centered(|ui| {
                        ui.label(RichText::new(text).size(10.0).color(c.accent_2));
                    });
                    ctx.request_repaint_after(left);
                } else {
                    if self.piano.hold_notice.is_some() {
                        self.piano.hold_notice = None;
                    }
                    let foot = if self.piano.mode == PianoMode::Keys {
                        tr("Z–M lower octave · Q–U upper octave · − / = octave · Space plays · Esc closes")
                    } else {
                        tr("Click or drag across keys to play · Mouse mode leaves typing to the pattern · Esc closes")
                    };
                    ui.vertical_centered(|ui| {
                        ui.label(RichText::new(foot).size(10.0).color(c.dim_2));
                    });
                }
            });
        if !open {
            self.close_piano();
            ctx.request_repaint();
            return;
        }
        self.piano_tick_repeat(ctx);
        if self.piano_selected_keys() != picked_before {
            // Chordomat and Snail Keys read this selection on the next frame.
            ctx.request_repaint();
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::model::RowMark;
    use crate::tuning::edotuning;

    fn piano_test_app() -> (NativeApp, egui::Context) {
        let ctx = egui::Context::default();
        let mut app = NativeApp::new(
            &ctx,
            empty_project(),
            None,
            None,
            crate::instance::OpenInbox::default(),
        );
        app.show_welcome = false;
        app.tab = Tab::Pattern;
        app.pattern = 0;
        app.cursor_row = 0;
        app.cursor_track = 0;
        app.octave = 4;
        app.toggle_piano_keys();
        (app, ctx)
    }

    fn press(app: &mut NativeApp, ctx: &egui::Context, events: Vec<egui::Event>) {
        let input = egui::RawInput {
            events,
            ..Default::default()
        };
        let _ = ctx.run(input, |ctx| app.handle_keys(ctx));
    }

    fn key_event(key: egui::Key, pressed: bool, repeat: bool) -> egui::Event {
        egui::Event::Key {
            key,
            physical_key: None,
            pressed,
            repeat,
            modifiers: egui::Modifiers::NONE,
        }
    }

    #[test]
    fn layout_follows_the_tuning_and_hit_tests_black_keys_first() {
        let t12 = edotuning(12.0);
        let keys = layout_piano(&t12, 4, BOARD_W, BOARD_H);
        assert_eq!(keys.len(), 25);
        assert_eq!(keys[0].degree, 48.0);
        assert_eq!(keys[24].degree, 72.0);
        assert!(!keys[24].black);
        let dark: Vec<f64> = keys.iter().filter(|k| k.black).map(|k| k.degree).collect();
        assert_eq!(dark, vec![49.0, 51.0, 54.0, 56.0, 58.0, 61.0, 63.0, 66.0, 68.0, 70.0]);
        // A point on the first boundary in the upper half hits C#4, in the lower
        // half it hits a white key, and outside the board there is no key.
        let white1 = keys.iter().find(|k| !k.black && k.x > 0.0).unwrap();
        let black_hit = piano_key_at(&keys, white1.x, BOARD_H * 0.2).unwrap();
        assert_eq!(keys[black_hit].degree, 49.0);
        assert!(keys[black_hit].black);
        let white_hit = piano_key_at(&keys, white1.x, BOARD_H * 0.9).unwrap();
        assert!(!keys[white_hit].black);
        assert_eq!(piano_key_at(&keys, -1.0, 10.0), None);
        assert_eq!(piano_key_at(&keys, 10.0, BOARD_H + 1.0), None);

        let t31 = edotuning(31.0);
        let mut darks31 = piano_black_steps(&t31);
        darks31.sort_unstable();
        assert_eq!(darks31, vec![3, 8, 15, 21, 26]);
        let keys31 = layout_piano(&t31, 3, BOARD_W, BOARD_H);
        assert_eq!(keys31.len(), 63);
        assert_eq!(keys31[0].degree, 93.0);
        assert_eq!(keys31[62].degree, 155.0);
        assert!(!keys31[62].black);
    }

    #[test]
    fn velocity_variation_stays_inside_its_spread_and_midi_range() {
        let mut state = PianoState::default();
        state.velocity = 98;
        state.variation = VelocityVariation::None;
        assert!((0..50).all(|_| state.sample_velocity() == 98));
        state.variation = VelocityVariation::Subtle;
        assert!((0..200).all(|_| (88..=108).contains(&state.sample_velocity())));
        state.variation = VelocityVariation::Wide;
        assert!((0..200).all(|_| (73..=123).contains(&state.sample_velocity())));
        state.velocity = 1;
        assert!((0..200).all(|_| state.sample_velocity() >= 1));
        state.velocity = 127;
        assert!((0..200).all(|_| state.sample_velocity() <= 127));
    }

    #[test]
    fn keyboard_plays_and_releases_individual_voices() {
        let (mut app, ctx) = piano_test_app();
        app.piano_set_mode(PianoMode::Keys, &ctx);
        // Z = lower C (degree 48 at octave 4), C = degree 52.
        press(&mut app, &ctx, vec![key_event(egui::Key::Z, true, false)]);
        assert_eq!(app.piano.voices.len(), 1);
        assert_eq!(app.piano.voices[0].degree, 48.0);
        assert!(app.piano.voices[0].down);
        assert_eq!(app.piano.keyboard_keys.len(), 1);
        press(&mut app, &ctx, vec![key_event(egui::Key::C, true, false)]);
        assert_eq!(app.piano.voices.len(), 2);
        assert_eq!(app.piano.voices[1].degree, 52.0);
        // Key repeat must not start a second voice or toggle Hold.
        press(&mut app, &ctx, vec![key_event(egui::Key::Z, true, true)]);
        assert_eq!(app.piano.voices.len(), 2);
        // Releasing Z leaves degree 52 sounding.
        press(&mut app, &ctx, vec![key_event(egui::Key::Z, false, false)]);
        assert_eq!(app.piano.voices.len(), 1);
        assert_eq!(app.piano.voices[0].degree, 52.0);
        // Octave change releases the held computer key.
        press(&mut app, &ctx, vec![key_event(egui::Key::Equals, true, false)]);
        assert_eq!(app.octave, 5);
        assert!(app.piano.voices.is_empty());
    }

    #[test]
    fn hold_latches_sustain_rings_and_stop_hushes() {
        let (mut app, ctx) = piano_test_app();
        app.piano_set_mode(PianoMode::Keys, &ctx);
        app.piano_set_hold(true, &ctx);
        // Hold: press latches without a down source, press again releases.
        press(&mut app, &ctx, vec![key_event(egui::Key::Z, true, false)]);
        assert_eq!(app.piano.voices.len(), 1);
        assert!(app.piano.voices[0].latched && !app.piano.voices[0].down);
        press(&mut app, &ctx, vec![key_event(egui::Key::Z, false, false)]);
        assert_eq!(app.piano.voices.len(), 1);
        press(&mut app, &ctx, vec![key_event(egui::Key::Z, true, false)]);
        assert!(app.piano.voices.is_empty());
        press(&mut app, &ctx, vec![key_event(egui::Key::Z, false, false)]);
        app.piano_set_hold(false, &ctx);

        // Sustain: releasing a key keeps it ringing until Sustain is off.
        app.piano_set_sustain(true, &ctx);
        press(&mut app, &ctx, vec![key_event(egui::Key::Z, true, false)]);
        press(&mut app, &ctx, vec![key_event(egui::Key::Z, false, false)]);
        assert_eq!(app.piano.voices.len(), 1);
        assert!(app.piano.voices[0].sustained && !app.piano.voices[0].down);
        app.piano_set_sustain(false, &ctx);
        assert!(app.piano.voices.is_empty());

        // Stop releases everything and turns the switches off.
        app.piano.repeat = true;
        app.piano_set_hold(true, &ctx);
        press(&mut app, &ctx, vec![key_event(egui::Key::Z, true, false)]);
        assert!(!app.piano.voices.is_empty());
        app.release_picker_holds();
        assert!(app.piano.voices.is_empty());
        assert!(!app.piano.hold && !app.piano.sustain && !app.piano.repeat);
    }

    #[test]
    fn rec_writes_held_notes_at_the_playhead_with_velocity() {
        let (mut app, ctx) = piano_test_app();
        app.piano_set_mode(PianoMode::Keys, &ctx);
        app.playing = true;
        app.play_started = Some(Instant::now());
        app.marks = vec![RowMark {
            frame: 0,
            order: 0,
            row: 0,
        }];
        app.picker_rec = true;
        app.chord_wheel.write.length = chordwheel::NoteLength::Four;
        let rows = app.project.pattern_rows(0);
        let expected_len = app
            .chord_wheel
            .write
            .length
            .ticks(app.project.speed(), rows)
            .unwrap();
        press(&mut app, &ctx, vec![key_event(egui::Key::Z, true, false)]);
        assert_eq!(app.project.cell_notes(0, 0, 0), vec![48.0]);
        assert_eq!(
            app.project.cell_value(0, 0, 0).unwrap()["len"],
            json!(expected_len)
        );
        assert_eq!(
            app.project.cell_value(0, 0, 0).unwrap()["vol"],
            json!(((app.piano.voices[0].vel as f64 / 127.0) * 64.0).round() as u64)
        );
        // A second held key rewrites the same row as a chord.
        press(&mut app, &ctx, vec![key_event(egui::Key::C, true, false)]);
        assert_eq!(app.project.cell_notes(0, 0, 0), vec![48.0, 52.0]);
        assert!(app.piano.voices.len() == 2);
    }

    #[test]
    fn piano_keeps_mouse_typing_and_stays_open_beside_the_pickers() {
        let (mut app, ctx) = piano_test_app();
        assert!(app.piano.open);
        // Mouse mode leaves Z for the pattern editor.
        press(&mut app, &ctx, vec![key_event(egui::Key::Z, true, false)]);
        assert!(app.piano.voices.is_empty());
        // Cmd+I toggles the window closed and back open.
        let cmd_i = egui::Event::Key {
            key: egui::Key::I,
            physical_key: None,
            pressed: true,
            repeat: false,
            modifiers: egui::Modifiers::COMMAND,
        };
        press(&mut app, &ctx, vec![cmd_i.clone()]);
        assert!(!app.piano.open);
        press(&mut app, &ctx, vec![cmd_i]);
        assert!(app.piano.open);
        // Chordomat and Snail Keys open beside the piano and leave it open.
        app.toggle_chord_wheel();
        assert!(app.chord_wheel.open && app.piano.open);
        app.toggle_spiral();
        assert!(app.spiral.open && app.chord_wheel.open && app.piano.open);
        app.toggle_piano_keys();
        assert!(!app.piano.open && app.chord_wheel.open && app.spiral.open);
    }

    #[test]
    fn piano_hold_note_names_who_took_the_voices() {
        let (mut app, ctx) = piano_test_app();
        app.piano_set_hold(true, &ctx);
        assert!(app.piano.hold);
        assert!(app.send_chord_audition(1, Instant::now(), 0.0));
        assert!(!app.piano.hold);
        let note = app
            .piano
            .hold_notice
            .as_ref()
            .map(|(s, _)| s.clone())
            .unwrap_or_default();
        assert!(note.contains("Chordomat took the sound"), "notice was {note}");
        // Arming Hold again clears the old note.
        app.piano_set_hold(true, &ctx);
        assert!(app.piano.hold_notice.is_none());
        // Stop clears any handover note without adding one.
        assert!(app.send_spiral_audition(0, Instant::now(), &[0.0]));
        assert!(app.piano.hold_notice.is_some());
        app.release_picker_holds();
        assert!(app.piano.hold_notice.is_none());
        assert!(app.spiral.hold_notice.is_none() && app.chord_wheel.hold_notice.is_none());
    }
}
