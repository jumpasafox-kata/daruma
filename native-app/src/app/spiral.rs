//! The spiral keyboard: one piano key per degree of the tuning, wound outward
//! on an Archimedean spiral with an octave to a turn. Ported from `src/spiral.ts`.

use super::*;
use super::chordwheel::{
    centered_window_pos, held_chord_info, linked_wash, paint_figure, unique_degrees, NoteLength,
};
use crate::notation::{note_label, note_name};
use crate::tuning::{cents_of, Tuning};
use egui::{Align2, CornerRadius, Frame, Margin, Pos2, Sense, Stroke, Vec2};
#[cfg(test)]
use egui::Rect;
use std::collections::HashSet;
use std::time::{Duration, Instant};

const SIZE: f32 = 480.0;
const CENTER: f32 = SIZE * 0.5;
const R0: f32 = 64.0;
const R1: f32 = 214.0;
const KEY_THICK: f32 = 17.0;
const BLACK_THICK: f32 = 11.0;
const KEY_LONGEST: f32 = 34.0;
const TURNS: f32 = 3.0;
const MAX_KEYS: usize = 96;
const BLACK_CENTS: [f64; 5] = [100.0, 300.0, 600.0, 800.0, 1000.0];
const AUDITION_DWELL: Duration = Duration::from_millis(220);
const AUDITION_VELOCITY: f64 = 0.85;

#[derive(Clone, Copy, Debug)]
pub(crate) struct SpiralKey {
    pub degree: f64,
    pub x: f32,
    pub y: f32,
    pub angle: f32,
    pub half: f32,
    pub black: bool,
    pub turn: bool,
}

#[derive(Clone)]
pub(crate) struct SpiralAudition {
    pub key: usize,
    pub since: Instant,
    pub started: bool,
    pub inst: usize,
    pub voices: usize,
}

#[derive(Clone)]
pub(crate) struct SpiralState {
    pub open: bool,
    pub hover: Option<usize>,
    origin: f64,
    shown_here: f64,
    pub audition: Option<SpiralAudition>,
    /// Hold switch: rested-on or clicked keys stay sounding until it is off.
    pub hold: bool,
    /// Degrees latched by Hold, oldest first, at most one per audition voice.
    pub held: Vec<f64>,
    /// A hovered key waiting out its dwell before it joins the held set.
    hold_dwell: Option<(usize, Instant)>,
    /// A held key just toggled off, so resting on it cannot add it straight back.
    hold_holdoff: Option<usize>,
    pointer_pos: Option<Pos2>,
    hover_from_pointer: bool,
    /// Screen rectangle of the open window.
    pub(crate) window_rect: Option<egui::Rect>,
    /// One-shot position applied on the next frame when the pair is tiled.
    pub(crate) tile_pos: Option<Pos2>,
    /// Why Hold went off and who took the shared voices, shown for a few seconds.
    pub(crate) hold_notice: Option<(String, Instant)>,
    /// Canvas rectangle from the last frame, for headless pointer tests.
    #[cfg(test)]
    pub(crate) last_rect: Option<Rect>,
}

impl Default for SpiralState {
    fn default() -> Self {
        Self {
            open: false,
            hover: None,
            origin: 0.0,
            shown_here: -1.0,
            audition: None,
            hold: false,
            held: Vec::new(),
            hold_dwell: None,
            hold_holdoff: None,
            pointer_pos: None,
            hover_from_pointer: false,
            window_rect: None,
            tile_pos: None,
            hold_notice: None,
            #[cfg(test)]
            last_rect: None,
        }
    }
}

fn divisions_int(t: &Tuning) -> i64 {
    t.divisions.round().max(1.0) as i64
}

/// The keys of the current three-lap window, starting at `origin`.
pub(crate) fn layout_spiral(t: &Tuning, origin: f64) -> Vec<SpiralKey> {
    let d_i = divisions_int(t);
    let d = d_i as f64;
    let n = (((TURNS * d_i as f32) + 1.0).floor() as usize).clamp(2, MAX_KEYS);
    let mut darks: HashSet<i64> = HashSet::new();
    for target in BLACK_CENTS {
        let mut best: i64 = -1;
        let mut best_gap = 50.0f64;
        for off in 0..d_i {
            let gap = (cents_of(t, off as f64) - target).abs();
            if gap < best_gap {
                best_gap = gap;
                best = off;
            }
        }
        if best >= 0 {
            darks.insert(best);
        }
    }
    let mut keys = Vec::with_capacity(n);
    for i in 0..n {
        let frac = i as f32 / (n - 1) as f32;
        let r = R0 + (R1 - R0) * frac;
        let angle = -std::f32::consts::FRAC_PI_2 + (i as f64 / d) as f32 * std::f32::consts::TAU;
        let gap = (r * std::f32::consts::TAU) / d as f32;
        let degree = origin + i as f64;
        let step = (degree.round() as i64).rem_euclid(d_i);
        keys.push(SpiralKey {
            degree,
            x: CENTER + angle.cos() * r,
            y: CENTER + angle.sin() * r,
            angle,
            half: (gap * 0.43).clamp(3.2, KEY_LONGEST / 2.0),
            black: darks.contains(&step),
            turn: step == 0,
        });
    }
    keys
}

fn key_at(keys: &[SpiralKey], x: f32, y: f32) -> Option<usize> {
    let mut best: Option<usize> = None;
    let mut best_gap = f32::INFINITY;
    for (i, k) in keys.iter().enumerate() {
        let gap = ((x - k.x).powi(2) + (y - k.y).powi(2)).sqrt();
        let reach = KEY_THICK.max(k.half + 3.0);
        if gap <= reach && gap < best_gap {
            best_gap = gap;
            best = Some(i);
        }
    }
    best
}

impl SpiralState {
    fn sync_range(&mut self, t: &Tuning, here: f64, notes: &[f64]) {
        let d = t.divisions.round().max(1.0);
        let here = here.max(0.0);
        let mut min = here;
        let mut max = here;
        let mut all = notes.to_vec();
        if self.hold {
            all.extend_from_slice(&self.held);
        }
        for n in all {
            if n.is_finite() && n >= 0.0 {
                min = min.min(n);
                max = max.max(n);
            }
        }
        let room = (((TURNS * d as f32).floor() as usize + 1).clamp(1, MAX_KEYS) - 1) as f64;
        if self.origin <= min && max <= self.origin + room {
            return;
        }
        self.origin = ((min / d).floor() * d).max(0.0);
        if max > self.origin + room {
            self.origin = (((max - room) / d).ceil() * d).max(0.0);
        }
    }
}

fn rotated_rect_points(
    center: Pos2,
    angle: f32,
    x0: f32,
    y0: f32,
    x1: f32,
    y1: f32,
) -> Vec<Pos2> {
    let c = angle.cos();
    let s = angle.sin();
    [(x0, y0), (x1, y0), (x1, y1), (x0, y1)]
        .into_iter()
        .map(|(lx, ly)| Pos2::new(center.x + lx * c - ly * s, center.y + lx * s + ly * c))
        .collect()
}

impl NativeApp {
    /// All notes written on the cursor row, across tracks and chord voices.
    pub(crate) fn spiral_row_notes(&self) -> Vec<f64> {
        let mut out: Vec<f64> = Vec::new();
        if self.pattern >= self.project.pattern_count() {
            return out;
        }
        let tracks = self.project.track_count(self.pattern);
        for tr in 0..tracks {
            for n in self
                .project
                .cell_notes(self.pattern, self.cursor_row, tr)
            {
                if n.is_finite() && n >= 0.0 && !out.iter().any(|x| (*x - n).abs() < 1e-9) {
                    out.push(n);
                }
            }
        }
        out
    }

    /// The keys Snail Keys selects for the other pickers: held keys while Hold
    /// is on, else the hovered key. Empty when the spiral is closed.
    pub(crate) fn spiral_selected_keys(&self) -> Vec<f64> {
        if !self.spiral.open {
            return Vec::new();
        }
        if self.spiral.hold {
            return unique_degrees(&self.spiral.held);
        }
        let t = self.project.tuning();
        let keys = layout_spiral(&t, self.spiral.origin);
        self.spiral
            .hover
            .and_then(|i| keys.get(i))
            .map(|k| vec![k.degree])
            .unwrap_or_default()
    }

    pub(crate) fn toggle_spiral(&mut self) {
        if self.spiral.open {
            self.close_spiral();
            return;
        }
        self.close_rhythm();
        self.scale_explorer.open = false;
        self.chord_library.open = false;
        self.spiral.open = true;
        if self.chord_wheel.open {
            self.tile_pickers_pending = true;
        }
        self.spiral.hover = None;
        self.spiral.hold_holdoff = None;
        self.spiral.pointer_pos = None;
        self.spiral.hover_from_pointer = false;
        self.spiral.shown_here = -1.0;
        let t = self.project.tuning();
        let here = self.chord_root().max(0.0);
        let notes = self.spiral_row_notes();
        self.spiral.sync_range(&t, here, &notes);
        let keys = layout_spiral(&t, self.spiral.origin);
        self.spiral.hover = keys
            .iter()
            .position(|k| (k.degree - here).abs() < 1e-9);
        self.spiral.shown_here = here;
        self.status =
            "Snail Keys: rest on a key to hear it, click to write it at the cursor".into();
    }

    pub(crate) fn close_spiral(&mut self) {
        self.spiral.hold_dwell = None;
        self.spiral.hold_holdoff = None;
        // Hold is a latch: closing the panel keeps its keys sounding until
        // Hold is turned off or the transport stops.
        if !self.spiral.hold {
            self.stop_spiral_audition();
        }
        self.spiral.open = false;
        self.spiral.hover = None;
        self.spiral.pointer_pos = None;
        self.spiral.hover_from_pointer = false;
    }

    pub(crate) fn stop_spiral_audition(&mut self) {
        if let Some(a) = self.spiral.audition.take() {
            if a.started && a.voices > 0 {
                self.host
                    .send(self.project.audition_off_messages(a.inst, a.voices));
            }
        }
    }

    /// Send one sounding audition for `degrees` on the audition voices,
    /// replacing whatever was sounding. Shared by the hover preview and Hold.
    pub(crate) fn send_spiral_audition(&mut self, key: usize, since: Instant, degrees: &[f64]) -> bool {
        let inst = self.instrument;
        if inst >= self.project.instrument_count() || degrees.is_empty() {
            return false;
        }
        let mut msgs = Vec::new();
        self.append_samples(&mut msgs);
        msgs.push(chain_message(&self.project, inst));
        msgs.push(self.project.mod_message(inst));
        msgs.push(json!({
            "t": "mix", "inst": inst,
            "gain": self.project.instrument_gain(inst),
            "pan": self.project.instrument_pan(inst),
        }));
        let voice_msgs = self
            .project
            .audition_note_messages(inst, degrees, AUDITION_VELOCITY);
        let voices = voice_msgs.len();
        if voices == 0 {
            return false;
        }
        msgs.extend(voice_msgs);
        // Shared with Chordomat and Piano Keys: taking the four audition
        // voices drops their Hold latches quietly so their switches match
        // what sounds, and each window names who took the sound.
        self.stop_test_note();
        self.yield_chord_audition("Snail Keys");
        self.yield_piano_audition("Snail Keys");
        self.host.send(msgs);
        self.spiral.audition = Some(SpiralAudition {
            key,
            since,
            started: true,
            inst,
            voices,
        });
        true
    }

    /// Add one degree to the held set and sound the whole set together.
    fn hold_spiral_degree(&mut self, degree: f64, key: usize, since: Instant, record: bool) {
        if !self.spiral.hold {
            return;
        }
        if !self
            .spiral
            .held
            .iter()
            .any(|d| (*d - degree).abs() < 1e-9)
        {
            self.spiral.held.push(degree);
            if self.spiral.held.len() > crate::model::AUDITION_VOICES {
                self.spiral.held.remove(0);
            }
        }
        let degrees = self.spiral.held.clone();
        if !self.send_spiral_audition(key, since, &degrees) {
            self.spiral.audition = None;
            return;
        }
        // With Hold on, REC writes the whole held chord at the playhead, not
        // just the key that was added.
        if record && self.picker_rec && self.playing {
            self.record_spiral_held_chord();
        }
    }

    /// Turn Hold on and latch the hovered key, else the cursor's degree.
    pub(crate) fn set_spiral_hold(&mut self, on: bool) {
        if !on {
            self.drop_spiral_hold();
            return;
        }
        if self.spiral.hold {
            return;
        }
        self.stop_spiral_audition();
        self.spiral.hold = true;
        // Arming Hold again clears the old handover note.
        self.spiral.hold_notice = None;
        self.spiral.held.clear();
        self.spiral.hold_dwell = None;
        self.spiral.hold_holdoff = None;
        let t = self.project.tuning();
        let here = self.chord_root().max(0.0);
        let notes = self.spiral_row_notes();
        self.spiral.sync_range(&t, here, &notes);
        let keys = layout_spiral(&t, self.spiral.origin);
        let degree = self
            .spiral
            .hover
            .and_then(|i| keys.get(i))
            .map(|k| k.degree)
            .unwrap_or(here);
        self.spiral.held.push(degree);
        let seed_idx = self.spiral.hover.unwrap_or(0);
        let degrees = self.spiral.held.clone();
        if !self.send_spiral_audition(seed_idx, Instant::now(), &degrees) {
            self.spiral.audition = None;
        }
        self.status = "Hold on — click keys to toggle up to four held keys, then Return writes the held chord at the cursor".into();
    }

    /// Turn Hold off and release every latched key.
    pub(crate) fn drop_spiral_hold(&mut self) {
        let was = self.spiral.hold;
        self.spiral.hold = false;
        self.spiral.held.clear();
        self.spiral.hold_dwell = None;
        self.spiral.hold_holdoff = None;
        self.stop_spiral_audition();
        if was {
            self.status = "Hold off — Snail Keys audition only while you rest on a key".into();
        }
    }

    /// Give the shared audition voices to another picker: drop Hold and its
    /// sound quietly, leaving the status line to the picker taking the voices.
    /// When Hold was on, a short note in the window says who took the sound.
    pub(crate) fn yield_spiral_audition(&mut self, by: &str) {
        if !self.spiral.hold
            && self.spiral.held.is_empty()
            && self.spiral.audition.is_none()
        {
            return;
        }
        let was_hold = self.spiral.hold;
        self.spiral.hold = false;
        self.spiral.held.clear();
        self.spiral.hold_dwell = None;
        self.spiral.hold_holdoff = None;
        self.stop_spiral_audition();
        if was_hold {
            self.spiral.hold_notice = Some((
                format!("{by} took the sound \u{2014} Hold is off"),
                Instant::now(),
            ));
        }
    }

    /// Walk the spiral with `[` / `]` (and `{` / `}` by an octave).
    pub(crate) fn spiral_step_hover(&mut self, delta: i64) {
        let t = self.project.tuning();
        let keys = layout_spiral(&t, self.spiral.origin);
        if keys.is_empty() {
            return;
        }
        let from = self.spiral.hover.unwrap_or(0) as i64;
        let next = (from + delta).clamp(0, keys.len() as i64 - 1) as usize;
        if self.spiral.hover != Some(next) {
            if !self.spiral.hold {
                self.stop_spiral_audition();
            }
            self.spiral.hover = Some(next);
            self.spiral.hover_from_pointer = false;
            self.spiral.hold_holdoff = None;
        }
    }

    pub(crate) fn spiral_step_octave(&mut self, direction: i64) {
        let d = divisions_int(&self.project.tuning());
        self.spiral_step_hover(direction * d);
    }

    pub(crate) fn spiral_take_hovered(&mut self) -> bool {
        let t = self.project.tuning();
        let keys = layout_spiral(&t, self.spiral.origin);
        let Some(idx) = self.spiral.hover else {
            return false;
        };
        let Some(key) = keys.get(idx) else {
            return false;
        };
        self.spiral_take(key.degree)
    }

    /// Shift+Enter in Hold mode: add or remove the hovered key in the selection.
    pub(crate) fn spiral_toggle_hovered(&mut self) {
        let t = self.project.tuning();
        let keys = layout_spiral(&t, self.spiral.origin);
        let Some(idx) = self.spiral.hover else {
            return;
        };
        let Some(key) = keys.get(idx) else {
            return;
        };
        let degree = key.degree;
        self.toggle_spiral_held(degree, idx);
    }

    /// Add or remove one key in the held chord selection.
    fn toggle_spiral_held(&mut self, degree: f64, key: usize) {
        if !self.spiral.hold {
            return;
        }
        self.spiral.hold_dwell = None;
        if let Some(at) = self
            .spiral
            .held
            .iter()
            .position(|d| (*d - degree).abs() < 1e-9)
        {
            self.spiral.held.remove(at);
            self.spiral.hold_holdoff = Some(key);
        } else {
            self.spiral.held.push(degree);
            if self.spiral.held.len() > crate::model::AUDITION_VOICES {
                self.spiral.held.remove(0);
            }
            self.spiral.hold_holdoff = None;
        }
        if self.spiral.held.is_empty() {
            self.stop_spiral_audition();
            return;
        }
        let degrees = self.spiral.held.clone();
        if !self.send_spiral_audition(key, Instant::now(), &degrees) {
            self.spiral.audition = None;
        }
        // REC with Hold on writes the held keys together at the playhead each
        // time the held set changes, like the piano's held-chord recording.
        if self.picker_rec && self.playing {
            self.record_spiral_held_chord();
        }
    }

    /// Return in Hold mode: write the held keys together as one chord cell,
    /// then advance the cursor. With no keys held, the hovered key commits.
    pub(crate) fn spiral_commit_held(&mut self) -> bool {
        if !self.spiral.hold || self.project.pattern_count() == 0 {
            return false;
        }
        let tracks = self.project.track_count(self.pattern);
        if tracks == 0 || self.cursor_track >= tracks {
            return false;
        }
        let t = self.project.tuning();
        let keys = layout_spiral(&t, self.spiral.origin);
        let mut notes: Vec<f64> = if !self.spiral.held.is_empty() {
            self.spiral.held.clone()
        } else {
            self.spiral
                .hover
                .and_then(|i| keys.get(i))
                .map(|k| k.degree)
                .into_iter()
                .collect()
        };
        notes.retain(|d| d.is_finite() && *d >= 0.0);
        notes.sort_by(|a, b| a.partial_cmp(b).unwrap_or(std::cmp::Ordering::Equal));
        notes.dedup_by(|a, b| (*a - *b).abs() < 1e-9);
        if notes.is_empty() {
            return false;
        }
        let (p, r, tr) = (self.pattern, self.cursor_row, self.cursor_track);
        let len = self.note_length_at(r);
        self.push_undo();
        let written = self
            .project
            .set_chord_cell(p, r, tr, &notes, self.instrument as u64, len);
        if written == 0 {
            self.undo.pop();
            return false;
        }
        self.dirty = true;
        let info = held_chord_info(&self.project, &notes, 96);
        let what = if written == 1 {
            format!("Note {}", note_label(&t, notes[0], self.notation))
        } else {
            match &info {
                Some(i) if i.shape.is_some() => format!(
                    "Chord {}{} ({})",
                    if i.exact { "" } else { "\u{2248}" },
                    i.name,
                    i.shape.as_ref().map(|s| s.mood_label).unwrap_or("custom")
                ),
                _ => "Held chord".to_string(),
            }
        };
        self.status = format!(
            "{what} \u{2192} row {r}, track {}, {written} voice{} \u{b7} length {} \u{b7} Cmd+Z to undo",
            tr + 1,
            if written == 1 { "" } else { "s" },
            self.chord_wheel.write.length.label()
        );
        self.advance_row();
        true
    }

    /// Write one degree at the cursor, keeping the spiral open.
    pub(crate) fn spiral_take(&mut self, degree: f64) -> bool {
        if self.project.pattern_count() == 0 {
            return false;
        }
        let tracks = self.project.track_count(self.pattern);
        if tracks == 0 || self.cursor_track >= tracks {
            return false;
        }
        let (p, r, tr) = (self.pattern, self.cursor_row, self.cursor_track);
        let len = self.note_length_at(r);
        let prev_inst = self.project.cell_inst(p, r, tr);
        self.push_undo();
        if !self.project.set_note(p, r, tr, degree, self.instrument as u64) {
            self.undo.pop();
            return false;
        }
        self.project.set_cell_len(p, r, tr, len);
        if let Some(inst) = prev_inst {
            self.project.set_cell_inst(p, r, tr, Some(inst));
        }
        self.dirty = true;
        let t = self.project.tuning();
        let label = note_label(&t, degree, self.notation);
        self.status = format!("Note {label} \u{2192} row {r} \u{b7} Cmd+Z to undo");
        self.advance_row();
        true
    }

    /// With REC armed and the transport running, write the held keys together
    /// as one chord cell on the selected track at the playhead.
    fn record_spiral_held_chord(&mut self) {
        if !self.picker_rec || !self.playing {
            return;
        }
        let Some(row) = self.pattern_playhead() else {
            return;
        };
        if self.project.pattern_count() == 0 {
            return;
        }
        let tracks = self.project.track_count(self.pattern);
        if tracks == 0 || self.cursor_track >= tracks {
            return;
        }
        let mut notes = self.spiral.held.clone();
        notes.retain(|d| d.is_finite() && *d >= 0.0);
        notes.sort_by(|a, b| a.partial_cmp(b).unwrap_or(std::cmp::Ordering::Equal));
        notes.dedup_by(|a, b| (*a - *b).abs() < 1e-9);
        if notes.is_empty() {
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
        self.dirty = true;
        let t = self.project.tuning();
        let what = if written == 1 {
            format!("Recorded {}", note_label(&t, notes[0], self.notation))
        } else {
            match held_chord_info(&self.project, &notes, 96) {
                Some(info) if info.shape.is_some() => format!(
                    "Recorded {}{} chord",
                    if info.exact { "" } else { "\u{2248}" },
                    info.name
                ),
                _ => format!("Recorded {written} voices"),
            }
        };
        self.status = format!("{what} \u{b7} row {row:02X} \u{b7} Cmd+Z to undo");
    }

    fn record_spiral_note(&mut self, degree: f64) {
        let Some(row) = self.pattern_playhead() else {
            return;
        };
        if self.project.pattern_count() == 0 {
            return;
        }
        let tracks = self.project.track_count(self.pattern);
        if tracks == 0 || self.cursor_track >= tracks {
            return;
        }
        let (p, tr) = (self.pattern, self.cursor_track);
        let len = self.note_length_at(row);
        let prev_inst = self.project.cell_inst(p, row, tr);
        self.push_undo();
        if self
            .project
            .set_note(p, row, tr, degree, self.instrument as u64)
        {
            self.project.set_cell_len(p, row, tr, len);
            if let Some(inst) = prev_inst {
                self.project.set_cell_inst(p, row, tr, Some(inst));
            }
            self.dirty = true;
            let t = self.project.tuning();
            let label = note_label(&t, degree, self.notation);
            self.status = format!("Recorded {label} \u{b7} row {row:02X} \u{b7} Cmd+Z to undo");
        } else {
            self.undo.pop();
        }
    }

    /// The shared Chordomat/Snail Keys note length as a gate for this row.
    fn note_length_at(&self, row: usize) -> Option<i64> {
        let rows = self.project.pattern_rows(self.pattern);
        self.chord_wheel
            .write
            .length
            .ticks(self.project.speed(), rows.saturating_sub(row))
    }

    fn update_spiral_audition(
        &mut self,
        ctx: &egui::Context,
        hover: Option<usize>,
        keys: &[SpiralKey],
    ) {
        if self.spiral.hold {
            // Hold on: resting on a new key adds it after the dwell; keys
            // already held keep sounding when the pointer leaves. While the
            // button is down, wait for the click so a slow click toggles the
            // key once instead of dwelling it in and toggling it back out.
            if ctx.input(|i| i.pointer.button_down(egui::PointerButton::Primary)) {
                self.spiral.hold_dwell = None;
                return;
            }
            let Some(idx) = hover else {
                self.spiral.hold_dwell = None;
                return;
            };
            let Some(key) = keys.get(idx) else {
                self.spiral.hold_dwell = None;
                return;
            };
            if self.spiral.hold_holdoff == Some(idx)
                || self
                    .spiral
                    .held
                    .iter()
                    .any(|d| (*d - key.degree).abs() < 1e-9)
            {
                self.spiral.hold_dwell = None;
                return;
            }
            let since = match self.spiral.hold_dwell {
                Some((i, since)) if i == idx => since,
                _ => {
                    let now = Instant::now();
                    self.spiral.hold_dwell = Some((idx, now));
                    ctx.request_repaint_after(AUDITION_DWELL);
                    return;
                }
            };
            let remaining = AUDITION_DWELL.saturating_sub(since.elapsed());
            if remaining > Duration::ZERO {
                ctx.request_repaint_after(remaining);
                return;
            }
            self.spiral.hold_dwell = None;
            self.hold_spiral_degree(key.degree, idx, since, true);
            ctx.request_repaint();
            return;
        }
        self.spiral.hold_dwell = None;
        let Some(idx) = hover else {
            self.stop_spiral_audition();
            return;
        };
        let Some(key) = keys.get(idx) else {
            self.stop_spiral_audition();
            return;
        };
        let same = self
            .spiral
            .audition
            .as_ref()
            .filter(|a| a.key == idx)
            .map(|a| (a.since, a.started));
        let since = if let Some((since, started)) = same {
            if started {
                return;
            }
            since
        } else {
            self.stop_spiral_audition();
            self.spiral.audition = Some(SpiralAudition {
                key: idx,
                since: Instant::now(),
                started: false,
                inst: self.instrument,
                voices: 0,
            });
            ctx.request_repaint_after(AUDITION_DWELL);
            return;
        };
        let remaining = AUDITION_DWELL.saturating_sub(since.elapsed());
        if remaining > Duration::ZERO {
            ctx.request_repaint_after(remaining);
            return;
        }
        if !self.send_spiral_audition(idx, since, &[key.degree]) {
            self.spiral.audition = None;
            return;
        }
        if self.picker_rec && self.playing {
            self.record_spiral_note(key.degree);
        }
    }

    pub(crate) fn spiral_window(&mut self, ctx: &egui::Context) {
        if !self.spiral.open {
            self.spiral.hold_dwell = None;
            // Hold is a latch: a closed spiral keeps its keys sounding until
            // Hold is turned off or the transport stops.
            if !self.spiral.hold {
                self.stop_spiral_audition();
            }
            self.spiral.pointer_pos = None;
            return;
        }
        let t = self.project.tuning();
        let here = self.chord_root().max(0.0);
        let notes = self.spiral_row_notes();
        let mut linked = self.chord_wheel_degrees();
        linked.extend(self.piano_selected_keys());
        let linked = unique_degrees(&linked);
        let picked_before = self.spiral_selected_keys();
        let before_keys = layout_spiral(&t, self.spiral.origin);
        let hovered_degree = self
            .spiral
            .hover
            .and_then(|i| before_keys.get(i))
            .map(|k| k.degree);
        let mut range = notes.clone();
        range.extend(linked.iter().copied());
        let origin_before = self.spiral.origin;
        self.spiral.sync_range(&t, here, &range);
        let keys = layout_spiral(&t, self.spiral.origin);
        if here != self.spiral.shown_here || self.spiral.origin != origin_before {
            if self.spiral.hold
                && self.spiral.hover_from_pointer
                && self.spiral.pointer_pos.is_some()
            {
                // A click or Shift+Enter advances the cursor under a still
                // pointer. Drop the stale key hover and let the pointer pick
                // the key it is really resting on next frame, so no cursor key
                // latches by itself.
                self.spiral.hover = None;
                self.spiral.pointer_pos = None;
                self.spiral.hold_dwell = None;
                self.spiral.hold_holdoff = None;
                self.spiral.hover_from_pointer = false;
            } else if here != self.spiral.shown_here {
                self.spiral.hover = keys
                    .iter()
                    .position(|k| (k.degree - here).abs() < 1e-9);
                self.spiral.hover_from_pointer = false;
            } else {
                // A linked key moved the window, not the cursor: keep the
                // hovered degree when it is still on screen.
                self.spiral.hover = hovered_degree
                    .and_then(|d| keys.iter().position(|k| (k.degree - d).abs() < 1e-9));
                if self.spiral.hover.is_none() {
                    self.spiral.pointer_pos = None;
                }
            }
            self.spiral.shown_here = here;
        }
        let mut open = true;
        let default_pos = centered_window_pos(ctx.screen_rect(), Vec2::new(772.0, 560.0));
        let mut win = egui::Window::new("Snail Keys");
        if let Some(pos) = self.spiral.tile_pos.take() {
            win = win.current_pos(pos);
        }
        let win = win
            .open(&mut open)
            .collapsible(false)
            .resizable(false)
            .movable(true)
            .default_width(772.0)
            .default_pos(default_pos)
            .show(ctx, |ui| {
                ui.set_width(756.0);
                let sequencing: HashSet<i64> = notes
                    .iter()
                    .filter(|n| n.is_finite() && **n >= 0.0)
                    .map(|n| n.round() as i64)
                    .collect();
                ui.horizontal(|ui| {
                    ui.spacing_mut().item_spacing.x = 10.0;
                    // ------------------------------------------------ canvas
                    let (rect, resp) =
                        ui.allocate_exact_size(Vec2::new(SIZE, SIZE), Sense::click());
                    #[cfg(test)]
                    {
                        self.spiral.last_rect = Some(rect);
                    }
                    let resp = resp.on_hover_cursor(egui::CursorIcon::PointingHand);
                    let p = ui.painter_at(rect);
                    let c = *pal();
                    p.rect_filled(rect, CornerRadius::same(6), c.panel_2);
                    let at = |x: f32, y: f32| Pos2::new(rect.left() + x, rect.top() + y);
                    // The spiral path the keys sit on.
                    let mut path: Vec<Pos2> = Vec::with_capacity(241);
                    for i in 0..=240 {
                        let frac = i as f32 / 240.0;
                        let r = R0 + (R1 - R0) * frac;
                        let a = -std::f32::consts::FRAC_PI_2
                            + frac * TURNS * std::f32::consts::TAU;
                        path.push(at(CENTER + a.cos() * r, CENTER + a.sin() * r));
                    }
                    p.add(egui::Shape::line(path, Stroke::new(1.0_f32, c.line)));
                    p.text(
                        at(CENTER, CENTER),
                        Align2::CENTER_CENTER,
                        format!("{}", divisions_int(&t)),
                        mono(11.0),
                        c.dim,
                    );
                    let white = Color32::from_rgb(0xe7, 0xe3, 0xdb);
                    let black = Color32::from_rgb(0x19, 0x1a, 0x1e);
                    let white_line = Color32::from_rgb(0xb9, 0xb4, 0xaa);
                    let linked_white = linked_wash(white, c.accent, false);
                    let linked_black = linked_wash(black, c.accent, true);
                    for (i, k) in keys.iter().enumerate() {
                        let is_hover = self.spiral.hover == Some(i);
                        let is_here = (k.degree - here).abs() < 1e-9;
                        let is_sequenced = sequencing.contains(&(k.degree.round() as i64));
                        let is_held = self.spiral.hold
                            && self.spiral.held.iter().any(|d| (*d - k.degree).abs() < 1e-9);
                        let is_linked = linked.iter().any(|d| (*d - k.degree).abs() < 1e-9);
                        let thick = if k.black { BLACK_THICK } else { KEY_THICK };
                        let x0 = if k.black { 1.5 } else { -thick / 2.0 };
                        let pts = rotated_rect_points(
                            at(k.x, k.y),
                            k.angle,
                            x0,
                            -k.half,
                            x0 + thick,
                            k.half,
                        );
                        let fill = if is_hover {
                            c.accent
                        } else if is_held || is_sequenced {
                            c.accent_2
                        } else if is_linked {
                            if k.black {
                                linked_black
                            } else {
                                linked_white
                            }
                        } else if k.black {
                            black
                        } else {
                            white
                        };
                        let stroke_color =
                            if is_hover || is_held || is_sequenced || is_here || is_linked {
                                c.accent
                            } else if k.black {
                                black
                            } else {
                                white_line
                            };
                        let stroke_w =
                            if is_here || is_hover || is_held || is_sequenced || is_linked {
                                2.0_f32
                            } else {
                                1.0_f32
                            };
                        p.add(egui::Shape::convex_polygon(
                            pts,
                            fill,
                            Stroke::new(stroke_w, stroke_color),
                        ));
                        if k.turn {
                            let r = ((k.x - CENTER).powi(2) + (k.y - CENTER).powi(2)).sqrt();
                            let inner = r - KEY_THICK / 2.0 - 8.0;
                            let ix = CENTER + k.angle.cos() * inner;
                            let iy = CENTER + k.angle.sin() * inner;
                            p.circle_filled(at(ix, iy), 1.8, c.accent_2);
                            if k.half > 8.0 {
                                let d = divisions_int(&t) as f64;
                                let label = format!("{:.0}", k.degree / d);
                                let lx = ix - 9.0 * k.angle.cos();
                                let ly = iy - 9.0 * k.angle.sin();
                                p.text(
                                    at(lx, ly),
                                    Align2::CENTER_CENTER,
                                    label,
                                    mono(9.0),
                                    c.dim,
                                );
                            }
                        }
                    }

                    // Pointer hover and clicks, like the web canvas listeners.
                    let pointer = ui.ctx().pointer_hover_pos();
                    let inside = pointer.is_some_and(|pos| rect.contains(pos));
                    if inside {
                        let pos = pointer.unwrap();
                        if self.spiral.pointer_pos != Some(pos) {
                            self.spiral.pointer_pos = Some(pos);
                            let local = Pos2::new(pos.x - rect.left(), pos.y - rect.top());
                            let next = key_at(&keys, local.x, local.y);
                            if next != self.spiral.hover {
                                if !self.spiral.hold {
                                    self.stop_spiral_audition();
                                }
                                self.spiral.hover = next;
                                self.spiral.hover_from_pointer = true;
                                self.spiral.hold_holdoff = None;
                            }
                        }
                    } else if self.spiral.pointer_pos.is_some() {
                        self.spiral.pointer_pos = None;
                        self.spiral.hold_holdoff = None;
                        if self.spiral.hover_from_pointer {
                            if !self.spiral.hold {
                                self.stop_spiral_audition();
                            }
                            self.spiral.hover = None;
                        }
                    }
                    if resp.clicked() {
                        if let Some(pos) = resp.interact_pointer_pos() {
                            let local = Pos2::new(pos.x - rect.left(), pos.y - rect.top());
                            if let Some(idx) = key_at(&keys, local.x, local.y) {
                                let degree = keys[idx].degree;
                                if self.spiral.hold {
                                    // Hold is selection mode: a click toggles
                                    // the key in the chord; Return commits it.
                                    self.spiral.hover = Some(idx);
                                    self.spiral.hover_from_pointer = true;
                                    self.toggle_spiral_held(degree, idx);
                                } else {
                                    self.stop_spiral_audition();
                                    self.spiral_take(degree);
                                }
                            }
                        }
                    }

                    // ---------------------------------------------- readout
                    let focus = self.spiral.hover.and_then(|i| keys.get(i));
                    let d = t.divisions.max(1.0);
                    let octaves = ((keys.len().saturating_sub(1)) as f64 / d).ceil().max(1.0) as i64;
                    let row_count = sequencing.len();
                    let mut rec_toggled = false;
                    let mut hold_toggled = false;
                    ui.allocate_ui_with_layout(
                        Vec2::new(258.0, SIZE),
                        Layout::top_down(Align::LEFT),
                        |ui| {
                            ui.set_width(258.0);
                            ui.horizontal(|ui| {
                                ui.label(RichText::new("SNAIL KEYS").size(9.5).color(c.dim_2).extra_letter_spacing(1.0));
                                ui.with_layout(Layout::right_to_left(Align::Center), |ui| {
                                    if pill_button(ui, "REC", self.picker_rec, c.accent)
                                        .on_hover_text(if self.picker_rec {
                                            "Recording the hovered key or held chord at the playhead — click to stop"
                                        } else {
                                            "Record the hovered key or held chord at the playhead while the transport runs"
                                        })
                                        .clicked()
                                    {
                                        rec_toggled = true;
                                    }
                                    if pill_button(ui, "HOLD", self.spiral.hold, c.accent)
                                        .on_hover_text(if self.spiral.hold {
                                            "Holding selected keys — click keys to toggle them, Return writes the held chord, click hold to release"
                                        } else {
                                            "Hold keys you rest on or click: they keep sounding and build a chord (up to four); Return writes the held chord at the cursor"
                                        })
                                        .clicked()
                                    {
                                        hold_toggled = true;
                                    }
                                    if self.chord_wheel.open
                                        && pill_button(ui, "FIT", false, c.accent)
                                            .on_hover_text(
                                                "Fit Chordomat and Snail Keys inside the screen",
                                            )
                                            .clicked()
                                    {
                                        self.tile_pickers_pending = true;
                                        ctx.request_repaint();
                                    }
                                });
                            });
                            // A short note when Chordomat or Piano Keys took the
                            // shared sound voices and Hold turned off by itself.
                            if let Some((text, at)) = self.spiral.hold_notice.clone() {
                                let left = Duration::from_secs(4).saturating_sub(at.elapsed());
                                if left > Duration::ZERO {
                                    ui.label(RichText::new(text).size(10.0).color(c.accent_2));
                                    ctx.request_repaint_after(left);
                                } else {
                                    self.spiral.hold_notice = None;
                                }
                            }
                            ui.add_space(2.0);
                            let root_line = match focus {
                                Some(k) => {
                                    let chosen = (k.degree - here).abs() < 1e-9;
                                    let in_row = sequencing.contains(&(k.degree.round() as i64));
                                    if chosen {
                                        "at the cursor"
                                    } else if in_row {
                                        "in this row"
                                    } else if linked
                                        .iter()
                                        .any(|d| (*d - k.degree).abs() < 1e-9)
                                    {
                                        "linked key"
                                    } else {
                                        "under the pointer"
                                    }
                                }
                                None => {
                                    if row_count > 1 {
                                        // Built below with the count.
                                        ""
                                    } else if row_count == 1 {
                                        "one note in this row"
                                    } else {
                                        "no key under the pointer"
                                    }
                                }
                            };
                            let root_text = if focus.is_none() && row_count > 1 {
                                format!("{row_count} notes in this row")
                            } else {
                                root_line.to_string()
                            };
                            ui.label(
                                RichText::new(root_text.to_uppercase())
                                    .size(9.5)
                                    .color(c.dim_2)
                                    .extra_letter_spacing(1.0),
                            );
                            if let Some(k) = focus {
                                ui.label(RichText::new(note_name(&t, k.degree)).size(25.0).color(c.bright));
                                ui.add_space(2.0);
                                let cents = cents_of(&t, k.degree);
                                ui.label(
                                    RichText::new(format!(
                                        "{}{:.1}\u{a2} above the root \u{b7} octave {}, step {}",
                                        if cents >= 0.0 { "+" } else { "" },
                                        cents,
                                        (k.degree / d).floor() as i64,
                                        k.degree.rem_euclid(d).round() as i64
                                    ))
                                    .size(11.0)
                                    .monospace()
                                    .color(c.cyan),
                                );
                                let here_cents = cents_of(&t, here);
                                let step_line = if (k.degree - here).abs() < 1e-9 {
                                    "same degree as the cursor".to_string()
                                } else {
                                    let delta = cents - here_cents;
                                    let dir = if delta >= 0.0 { "+" } else { "\u{2212}" };
                                    format!(
                                        "{dir}{:.1}\u{a2} from {}",
                                        delta.abs(),
                                        note_name(&t, here)
                                    )
                                };
                                ui.add_space(2.0);
                                ui.label(RichText::new(step_line).size(12.0).color(c.accent));
                                ui.add_space(2.0);
                                let text = if k.black {
                                    "one of the degrees a piano would put on a black key \u{2014} the other key colour, the same tuning."
                                } else {
                                    "a degree on a white key here; the spiral laps once per octave, so the key a turn out is the same degree an octave higher."
                                };
                                ui.label(RichText::new(text).size(11.5).color(c.text_2));
                                ui.add_space(4.0);
                                ui.label(
                                    RichText::new(if self.spiral.hold {
                                        "click or Shift+Enter toggles this key in the held chord \u{b7} Return writes the chord at the cursor"
                                    } else {
                                        "click or Shift+Enter writes it at the cursor \u{b7} Cmd+Z undoes it"
                                    })
                                        .size(10.5)
                                        .color(c.dim),
                                );
                            } else {
                                let cents = cents_of(&t, here);
                                ui.label(RichText::new(note_name(&t, here)).size(25.0).color(c.bright));
                                ui.add_space(2.0);
                                ui.label(
                                    RichText::new(format!(
                                        "at the cursor \u{b7} {:.1}\u{a2} above the root",
                                        cents
                                    ))
                                    .size(11.0)
                                    .monospace()
                                    .color(c.cyan),
                                );
                                ui.add_space(2.0);
                                let text = if self.spiral.hold {
                                    if row_count > 0 {
                                        "the lit keys are the notes written on this row; rest on or click keys to add them to the held chord, then Return writes it at the cursor."
                                    } else {
                                        "rest on or click keys to add them to the held chord, then Return writes it at the cursor."
                                    }
                                } else if row_count > 0 {
                                    "the lit keys are the notes written on this row; rest on a key to hear it, click to write it at the cursor."
                                } else {
                                    "rest on a key to hear it, click to write it at the cursor."
                                };
                                ui.label(RichText::new(text).size(11.5).color(c.text_2));
                                ui.add_space(4.0);
                                ui.label(
                                    RichText::new(if self.spiral.hold {
                                        "held keys make one chord cell \u{b7} Return commits it to Pattern and Piano Roll"
                                    } else if row_count > 0 {
                                        "the row stays lit while the sequence cursor moves"
                                    } else {
                                        "the spiral laps once per octave"
                                    })
                                    .size(10.5)
                                    .color(c.dim),
                                );
                            }
                            ui.add_space(4.0);
                            ui.label(
                                RichText::new(format!(
                                    "{} \u{b7} {} keys over {} octave{}",
                                    t.name,
                                    keys.len(),
                                    octaves,
                                    if octaves == 1 { "" } else { "s" }
                                ))
                                .size(10.5)
                                .color(c.dim_2),
                            );
                            ui.add_space(4.0);
                            ui.horizontal(|ui| {
                                ui.label(
                                    RichText::new("LENGTH")
                                        .size(9.0)
                                        .color(c.dim_2)
                                        .extra_letter_spacing(1.0),
                                );
                                let mut length = self.chord_wheel.write.length;
                                egui::ComboBox::from_id_salt("spiral_length")
                                    .selected_text(length.label())
                                    .width(96.0)
                                    .show_ui(ui, |ui| {
                                        for choice in NoteLength::ALL {
                                            if ui.selectable_label(length == choice, choice.label()).clicked() {
                                                length = choice;
                                            }
                                        }
                                    })
                                    .response
                                    .on_hover_text(
                                        "Note length for written notes and committed chords: Auto keeps the tracker rule until the next note on the track; rows use the current speed.",
                                    );
                                self.chord_wheel.write.length = length;
                            });
                            // The chord card lives at the bottom of the empty
                            // right-hand space, mirroring the web Snail Keys.
                            ui.with_layout(Layout::bottom_up(Align::LEFT), |ui| {
                                ui.set_width(258.0);
                                if !self.spiral.hold {
                                    return;
                                }
                                let Some(info) = held_chord_info(&self.project, &self.spiral.held, 96) else {
                                    return;
                                };
                                let approx = info.shape.is_some() && !info.exact;
                                Frame::new()
                                    .fill(c.accent_bg)
                                    .stroke(Stroke::new(1.0_f32, c.accent_line))
                                    .corner_radius(CornerRadius::same(6))
                                    .inner_margin(Margin::same(7))
                                    .show(ui, |ui| {
                                        ui.set_min_width(244.0);
                                        ui.spacing_mut().item_spacing.y = 4.0;
                                        // The name is the bridge back to Chordomat:
                                        // a classified chord opens its own shape
                                        // there, and an unclassified one opens the
                                        // nearest shape.
                                        let link = info.shape.clone().or_else(|| info.nearest.clone());
                                        ui.horizontal(|ui| {
                                            ui.label(
                                                RichText::new("HELD CHORD")
                                                    .size(8.5)
                                                    .color(c.accent)
                                                    .extra_letter_spacing(1.0),
                                            );
                                            ui.with_layout(Layout::right_to_left(Align::Center), |ui| {
                                                let resp = ui
                                                    .add(
                                                        egui::Label::new(
                                                            RichText::new(format!(
                                                                "{}{}",
                                                                if approx { "\u{2248}" } else { "" },
                                                                info.name
                                                            ))
                                                            .size(13.0)
                                                            .strong()
                                                            .color(if approx {
                                                                c.accent
                                                            } else if info.shape.is_some() {
                                                                c.bright
                                                            } else {
                                                                c.accent
                                                            }),
                                                        )
                                                        .sense(Sense::click()),
                                                    );
                                                let resp = if let Some(t) = &link {
                                                    resp.on_hover_cursor(egui::CursorIcon::PointingHand)
                                                        .on_hover_text(if info.shape.is_some() {
                                                            format!("Show {} in Chordomat", t.name)
                                                        } else {
                                                            format!(
                                                                "Open the nearest shape, {}, in Chordomat",
                                                                t.name
                                                            )
                                                        })
                                                } else {
                                                    resp
                                                };
                                                if resp.clicked() {
                                                    if let Some(t) = &link {
                                                        self.show_shape_in_chord_wheel(&t.id);
                                                    }
                                                }
                                            });
                                        });
                                        ui.horizontal(|ui| {
                                            ui.spacing_mut().item_spacing.x = 7.0;
                                            let (sig_rect, _) = ui.allocate_exact_size(
                                                Vec2::new(58.0, 58.0),
                                                Sense::hover(),
                                            );
                                            let sp = ui.painter_at(sig_rect);
                                            sp.rect_filled(sig_rect, CornerRadius::same(4), c.well);
                                            sp.rect_stroke(
                                                sig_rect,
                                                CornerRadius::same(4),
                                                Stroke::new(1.0_f32, c.accent_line),
                                                egui::StrokeKind::Inside,
                                            );
                                            paint_figure(
                                                &sp,
                                                &info.signature,
                                                sig_rect.center().x,
                                                sig_rect.center().y,
                                                23.0,
                                                c.accent_2,
                                                1.8,
                                                false,
                                            );
                                            ui.vertical(|ui| {
                                                ui.set_min_width(166.0);
                                                let mood = match &info.shape {
                                                    Some(s) if approx => format!(
                                                        "{} \u{b7} {:.0}\u{a2} off",
                                                        s.mood_label, info.worst
                                                    ),
                                                    Some(s) => s.mood_label.to_string(),
                                                    None => "Custom".to_string(),
                                                };
                                                ui.label(
                                                    RichText::new(mood.to_uppercase())
                                                    .size(9.0)
                                                    .color(if approx { c.dim } else { c.accent })
                                                    .extra_letter_spacing(0.8),
                                                );
                                                for (cents, just) in &info.intervals {
                                                    ui.horizontal(|ui| {
                                                        ui.label(
                                                            RichText::new(format!(
                                                                "{}{:.0}\u{a2}",
                                                                if *cents >= 0.0 { "+" } else { "" },
                                                                cents
                                                            ))
                                                            .size(9.5)
                                                            .monospace()
                                                            .color(if approx { c.accent } else { c.accent_2 }),
                                                        );
                                                        ui.with_layout(
                                                            Layout::right_to_left(Align::Center),
                                                            |ui| {
                                                                ui.label(
                                                                    RichText::new(format!(
                                                                        "{}/{} {:.0}\u{a2}",
                                                                        just.n, just.d, just.cents
                                                                    ))
                                                                    .size(9.0)
                                                                    .monospace()
                                                                    .color(c.dim_2),
                                                                );
                                                            },
                                                        );
                                                    });
                                                }
                                            });
                                        });
                                        ui.label(
                                            RichText::new(match &info.shape {
                                                Some(shape) => shape.mood_text,
                                                None => "These held keys do not spell a named shape \u{2014} the figure is drawn from the pitches you hold.",
                                            })
                                            .size(9.5)
                                            .color(c.text_2),
                                        );
                                        ui.label(
                                            RichText::new(format!(
                                                "Return writes {} voice{} at the cursor \u{b7} length {}{}",
                                                info.notes.len(),
                                                if info.notes.len() == 1 { "" } else { "s" },
                                                self.chord_wheel.write.length.label(),
                                                if link.is_some() {
                                                    " \u{b7} click the name for Chordomat"
                                                } else {
                                                    ""
                                                }
                                            ))
                                            .size(9.0)
                                            .color(c.dim),
                                        );
                                    });
                            });
                        },
                    );
                    if rec_toggled {
                        self.set_picker_rec(!self.picker_rec);
                    }
                    if hold_toggled {
                        self.set_spiral_hold(!self.spiral.hold);
                    }
                });

                ui.add_space(4.0);
                let lit = if sequencing.is_empty() {
                    String::new()
                } else {
                    format!(
                        " \u{b7} {} sequenced key{} lit",
                        sequencing.len(),
                        if sequencing.len() == 1 { "" } else { "s" }
                    )
                };
                let octaves = ((keys.len().saturating_sub(1)) as f64 / t.divisions.max(1.0))
                    .ceil()
                    .max(1.0) as i64;
                let held = if self.spiral.hold {
                    format!(" \u{b7} {} held", self.spiral.held.len())
                } else {
                    String::new()
                };
                let linked_lit = if linked.is_empty() {
                    String::new()
                } else {
                    format!(" \u{b7} {} linked", linked.len())
                };
                let hold_hint = if self.spiral.hold {
                    "click toggles keys \u{b7} Return writes the held chord"
                } else {
                    "click or Shift+Enter writes"
                };
                let foot = if self.spiral.hover.is_some() {
                    format!(
                        "octave to a lap \u{b7} {} lap{} shown{}{}{} \u{b7} {} \u{b7} [ ] walk, {{ }} octave",
                        octaves,
                        if octaves == 1 { "" } else { "s" },
                        lit,
                        held,
                        linked_lit,
                        hold_hint
                    )
                } else {
                    format!(
                        "rest on a key to hear it{}{}{} \u{b7} [ ] walk the spiral, {{ }} an octave \u{b7} {} \u{b7} arrows move the sequence, Esc closes",
                        lit,
                        held,
                        linked_lit,
                        hold_hint
                    )
                };
                ui.vertical_centered(|ui| {
                    ui.label(RichText::new(foot).size(10.0).color(pal().dim_2));
                });
            });
        if let Some(done) = win {
            self.spiral.window_rect = Some(done.response.rect);
        }
        if !open {
            self.close_spiral();
            ctx.request_repaint();
            return;
        }
        self.update_spiral_audition(ctx, self.spiral.hover, &keys);
        if self.spiral_selected_keys() != picked_before {
            // Chordomat and Piano Keys read this selection on the next frame.
            ctx.request_repaint();
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::tuning::edotuning;

    #[test]
    fn layout_counts_three_laps_and_caps_at_ninety_six_keys() {
        let t12 = edotuning(12.0);
        let keys = layout_spiral(&t12, 0.0);
        assert_eq!(keys.len(), 37);
        assert!((keys[0].degree - 0.0).abs() < 1e-9);
        assert!((keys[36].degree - 36.0).abs() < 1e-9);
        assert!(keys[0].turn);
        assert!(keys[12].turn);
        assert!(keys[24].turn);
        assert!(!keys[1].turn);
        let t31 = edotuning(31.0);
        assert_eq!(layout_spiral(&t31, 0.0).len(), 94);
        let t53 = edotuning(53.0);
        assert_eq!(layout_spiral(&t53, 0.0).len(), 96);
    }

    #[test]
    fn black_keys_follow_the_piano_pitch_classes() {
        let t12 = edotuning(12.0);
        let keys = layout_spiral(&t12, 0.0);
        let black: Vec<usize> = keys
            .iter()
            .take(12)
            .enumerate()
            .filter(|(_, k)| k.black)
            .map(|(i, _)| i)
            .collect();
        assert_eq!(black, vec![1, 3, 6, 8, 10]);
        // 31-EDO gets its own nearest degrees rather than borrowing 12-EDO's.
        let t31 = edotuning(31.0);
        let keys31 = layout_spiral(&t31, 0.0);
        let black31: Vec<usize> = keys31
            .iter()
            .take(31)
            .enumerate()
            .filter(|(_, k)| k.black)
            .map(|(i, _)| i)
            .collect();
        assert_eq!(black31, vec![3, 8, 15, 21, 26]);
    }

    #[test]
    fn origin_window_follows_the_cursor_and_chord_voices() {
        let t = edotuning(12.0);
        let mut state = SpiralState::default();
        state.sync_range(&t, 0.0, &[]);
        assert_eq!(state.origin, 0.0);
        state.sync_range(&t, 84.0, &[84.0, 88.0, 91.0]);
        assert_eq!(state.origin, 84.0);
        let keys = layout_spiral(&t, state.origin);
        for want in [84.0, 88.0, 91.0] {
            assert!(keys.iter().any(|k| (k.degree - want).abs() < 1e-9));
        }
        state.sync_range(&t, 0.0, &[0.0, 91.0]);
        assert_eq!(state.origin, 60.0);
        assert!(layout_spiral(&t, state.origin)
            .iter()
            .any(|k| (k.degree - 91.0).abs() < 1e-9));
    }

    #[test]
    fn chordomat_and_snail_keys_stay_open_and_keep_their_keys() {
        let (mut app, ctx) = spiral_test_app();
        app.toggle_chord_wheel();
        assert!(app.chord_wheel.open && app.spiral.open);
        // Bracket keys still walk the spiral while the wheel is open.
        app.spiral.hover = Some(0);
        press(&mut app, &ctx, vec![key_event(egui::Key::CloseBracket, egui::Modifiers::NONE)]);
        assert!(app.chord_wheel.open && app.spiral.open);
        assert_eq!(app.spiral.hover, Some(1));
        // Return with Hold on commits Snail Keys' hovered key and leaves the
        // wheel open; it does not also pick a wheel shape.
        app.spiral.hover = Some(4);
        press(&mut app, &ctx, vec![key_event(egui::Key::Enter, egui::Modifiers::NONE)]);
        assert!(app.chord_wheel.open, "the wheel stays open during a spiral commit");
        assert_eq!(app.cursor_row, 1);
        assert_eq!(app.project.cell_notes(0, 0, 0), vec![4.0]);
        // Escape closes both open pickers, as it does on the web.
        press(&mut app, &ctx, vec![key_event(egui::Key::Escape, egui::Modifiers::NONE)]);
        assert!(!app.chord_wheel.open && !app.spiral.open);
        app.toggle_chord_wheel();
        app.toggle_spiral();
        // Toggling the wheel closed leaves Snail Keys open.
        app.toggle_chord_wheel();
        assert!(!app.chord_wheel.open && app.spiral.open);
        // Piano Keys stays open beside Snail Keys instead of closing it, and
        // Chordomat opens beside both.
        app.toggle_piano_keys();
        assert!(app.piano.open && app.spiral.open && !app.chord_wheel.open);
        app.toggle_chord_wheel();
        assert!(app.piano.open && app.spiral.open && app.chord_wheel.open);
        // Escape closes all three open pickers, as it does on the web.
        press(&mut app, &ctx, vec![key_event(egui::Key::Escape, egui::Modifiers::NONE)]);
        assert!(!app.piano.open && !app.chord_wheel.open && !app.spiral.open);
    }

    #[test]
    fn piano_and_pickers_hand_the_shared_voices_over_with_a_note() {
        let (mut app, ctx) = spiral_test_app();
        app.piano.open = true;
        app.piano.hold = true;
        assert!(app.send_chord_audition(1, Instant::now(), 0.0));
        assert!(!app.piano.hold, "Chordomat takes the voices from the piano");
        let note = app
            .piano
            .hold_notice
            .as_ref()
            .map(|(s, _)| s.clone())
            .unwrap_or_default();
        assert!(note.contains("Chordomat took the sound"), "notice was {note}");
        // Playing a piano key takes the voices from Snail Keys and notes it.
        // Arming Hold again clears the old handover note first.
        app.spiral.hold = true;
        app.spiral.held = vec![0.0];
        let base = app.octave as f64 * app.project.degrees_per_octave();
        app.piano_set_hold(true, &ctx);
        app.piano_start_down(base, &ctx);
        assert!(!app.spiral.hold);
        let note = app
            .spiral
            .hold_notice
            .as_ref()
            .map(|(s, _)| s.clone())
            .unwrap_or_default();
        assert!(note.contains("Piano Keys took the sound"), "notice was {note}");
        assert!(app.piano.hold_notice.is_none());
        // Piano Hold goes off when Snail Keys takes the voices back.
        assert!(app.send_spiral_audition(0, Instant::now(), &[0.0]));
        assert!(!app.piano.hold);
        let note = app
            .piano
            .hold_notice
            .as_ref()
            .map(|(s, _)| s.clone())
            .unwrap_or_default();
        assert!(note.contains("Snail Keys took the sound"), "notice was {note}");
    }

    #[test]
    fn rearming_hold_clears_the_handover_note() {
        let (mut app, _ctx) = spiral_test_app();
        app.spiral.hold = false;
        app.spiral.held.clear();
        app.spiral.hold_notice = Some((
            "Chordomat took the sound - Hold is off".into(),
            Instant::now(),
        ));
        app.set_spiral_hold(true);
        assert!(app.spiral.hold, "Hold arms again");
        assert!(
            app.spiral.hold_notice.is_none(),
            "arming Snail Keys Hold clears the old note"
        );
        app.chord_wheel.hold = false;
        app.chord_wheel.held = None;
        app.chord_wheel.audition = None;
        app.chord_wheel.hold_notice = Some((
            "Snail Keys took the sound - Hold is off".into(),
            Instant::now(),
        ));
        app.arm_chord_hold(0.0);
        assert!(app.chord_wheel.hold, "Hold arms again");
        assert!(
            app.chord_wheel.hold_notice.is_none(),
            "arming Chordomat Hold clears the old note"
        );
    }

    #[test]
    fn held_chord_records_live_at_the_playhead() {
        use crate::model::RowMark;
        let (mut app, _ctx) = spiral_test_app();
        app.playing = true;
        app.play_started = Some(Instant::now());
        app.marks = vec![RowMark {
            frame: 0,
            order: 0,
            row: 0,
        }];
        app.picker_rec = true;
        app.chord_wheel.write.length = NoteLength::Two;
        app.toggle_spiral_held(0.0, 0);
        assert_eq!(app.project.cell_notes(0, 0, 0), vec![0.0]);
        app.toggle_spiral_held(4.0, 4);
        assert_eq!(app.project.cell_notes(0, 0, 0), vec![0.0, 4.0]);
        app.toggle_spiral_held(7.0, 7);
        assert_eq!(app.project.cell_notes(0, 0, 0), vec![0.0, 4.0, 7.0]);
        let rows = app.project.pattern_rows(0);
        let expected = NoteLength::Two
            .ticks(app.project.speed(), rows)
            .unwrap();
        assert_eq!(app.project.cell_value(0, 0, 0).unwrap()["len"], json!(expected));
        assert!(
            app.status.contains("Recorded") && app.status.contains("chord"),
            "status was {}",
            app.status
        );
        // With the transport stopped nothing is written and the cursor stays put.
        app.playing = false;
        app.toggle_spiral_held(12.0, 12);
        assert_eq!(app.cursor_row, 0);
        assert_eq!(app.project.cell_notes(0, 0, 0), vec![0.0, 4.0, 7.0]);
    }

    #[test]
    fn held_name_opens_the_shape_in_chordomat() {
        let (mut app, _ctx) = spiral_test_app();
        assert!(!app.chord_wheel.open);
        app.show_shape_in_chord_wheel("min");
        assert!(app.chord_wheel.open && app.spiral.open);
        assert_eq!(app.chord_wheel.selected.as_deref(), Some("min"));
        assert!(app.tile_pickers_pending, "the newly opened pair is tiled");
    }

    #[test]
    fn held_auditions_yield_shared_voices_to_the_other_picker() {
        let (mut app, _ctx) = spiral_test_app();
        app.spiral.held = vec![0.0, 4.0];
        assert!(app.spiral.hold);
        assert!(app.send_chord_audition(1, Instant::now(), 0.0));
        assert!(!app.spiral.hold, "taking the voices turns Snail Keys Hold off");
        assert!(app.spiral.held.is_empty());
        assert!(app.chord_wheel.audition.is_some());
        let note = app
            .spiral
            .hold_notice
            .as_ref()
            .map(|(s, _)| s.clone())
            .unwrap_or_default();
        assert!(note.contains("Chordomat took the sound"), "notice was {note}");
        app.chord_wheel.hold = true;
        app.chord_wheel.held = Some(1);
        assert!(app.send_spiral_audition(0, Instant::now(), &[0.0]));
        assert!(!app.chord_wheel.hold, "taking the voices turns Chordomat Hold off");
        assert!(app.chord_wheel.held.is_none());
        assert!(app.chord_wheel.audition.is_none());
        assert!(app.spiral.audition.is_some());
        let note = app
            .chord_wheel
            .hold_notice
            .as_ref()
            .map(|(s, _)| s.clone())
            .unwrap_or_default();
        assert!(note.contains("Snail Keys took the sound"), "notice was {note}");
    }

    #[test]
    fn key_hit_testing_finds_the_nearest_key_inside_reach() {
        let t = edotuning(12.0);
        let keys = layout_spiral(&t, 0.0);
        assert_eq!(key_at(&keys, keys[5].x, keys[5].y), Some(5));
        assert_eq!(key_at(&keys, 2.0, 2.0), None);
    }

    fn spiral_test_app() -> (NativeApp, egui::Context) {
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
        app.spiral.open = true;
        app.spiral.hold = true;
        app.spiral.held.clear();
        app.spiral.hover = Some(0);
        (app, ctx)
    }

    fn key_event(key: egui::Key, modifiers: egui::Modifiers) -> egui::Event {
        egui::Event::Key {
            key,
            physical_key: None,
            pressed: true,
            repeat: false,
            modifiers,
        }
    }

    fn press(app: &mut NativeApp, ctx: &egui::Context, events: Vec<egui::Event>) {
        let input = egui::RawInput {
            events,
            ..Default::default()
        };
        let _ = ctx.run(input, |ctx| app.handle_keys(ctx));
    }

    #[test]
    fn hold_clicks_toggle_keys_and_replace_the_oldest_past_four() {
        let (mut app, _ctx) = spiral_test_app();
        app.toggle_spiral_held(0.0, 0);
        app.toggle_spiral_held(4.0, 4);
        app.toggle_spiral_held(7.0, 7);
        assert_eq!(app.spiral.held, vec![0.0, 4.0, 7.0]);
        // Toggling a held key off blocks dwell re-adding it and leaves the rest.
        app.toggle_spiral_held(4.0, 4);
        assert_eq!(app.spiral.held, vec![0.0, 7.0]);
        assert_eq!(app.spiral.hold_holdoff, Some(4));
        app.toggle_spiral_held(12.0, 12);
        app.toggle_spiral_held(16.0, 16);
        app.toggle_spiral_held(19.0, 19);
        assert_eq!(app.spiral.held, vec![7.0, 12.0, 16.0, 19.0]);
        assert_eq!(app.spiral.hold_holdoff, None);
    }

    #[test]
    fn return_commits_held_keys_as_one_chord_cell_and_advances() {
        let (mut app, _ctx) = spiral_test_app();
        app.project.set_track_voices(0, 1);
        app.spiral.held = vec![7.0, 0.0, 4.0, 0.0];
        assert!(app.spiral_commit_held());
        assert_eq!(app.cursor_row, 1);
        assert_eq!(app.project.cell_notes(0, 0, 0), vec![0.0, 4.0, 7.0]);
        assert_eq!(app.project.cell_inst(0, 0, 0), Some(0));
        assert_eq!(app.project.track_voices(0), 3);
        assert!(
            app.status.contains("Chord maj") && app.status.contains("3 voices"),
            "status was {}",
            app.status
        );
        assert_eq!(app.undo.len(), 1);
        // The held selection stays so it can be committed again or changed.
        assert_eq!(app.spiral.held, vec![7.0, 0.0, 4.0, 0.0]);

        app.spiral.held = vec![11.0, 7.0, 4.0, 0.0];
        assert!(app.spiral_commit_held());
        assert_eq!(app.cursor_row, 2);
        assert_eq!(
            app.project.cell_notes(0, 1, 0),
            vec![0.0, 4.0, 7.0, 11.0]
        );
        assert_eq!(app.project.track_voices(0), 4);
        assert!(
            app.status.contains("maj7") && app.status.contains("4 voices"),
            "status was {}",
            app.status
        );

        // With no held keys, Return falls back to the hovered key as a note.
        app.spiral.held.clear();
        app.spiral.hover = Some(12);
        assert!(app.spiral_commit_held());
        assert_eq!(app.cursor_row, 3);
        assert_eq!(app.project.cell_notes(0, 2, 0), vec![12.0]);
        assert!(app.project.json["patterns"][0]["rows"][2][0]
            .get("chord")
            .is_none());
        assert!(app.status.starts_with("Note "), "status was {}", app.status);
    }

    #[test]
    fn chordomat_pick_writes_one_track_with_the_selected_length_and_leaves_neighbours_alone() {
        let (mut app, _ctx) = spiral_test_app();
        app.project.add_track("Track 2");
        app.project.add_track("Track 3");
        app.project.set_track_voices(1, 1);
        app.project.set_note(0, 0, 0, 10.0, 0);
        app.project.set_note(0, 0, 2, 12.0, 0);
        app.cursor_track = 1;
        app.chord_wheel.write.length = NoteLength::Four;
        app.apply_chord_pick(Some("maj"));
        assert_eq!(app.project.cell_notes(0, 0, 1).len(), 3);
        assert_eq!(app.project.track_voices(1), 3);
        assert_eq!(app.project.cell_value(0, 0, 1).unwrap()["len"], json!(24));
        assert!(app.project.cell_value(0, 0, 1).unwrap().get("voiceSpan").is_none());
        assert_eq!(app.project.cell_notes(0, 0, 0), vec![10.0]);
        assert_eq!(app.project.cell_notes(0, 0, 2), vec![12.0]);
        assert!(app.status.contains("4 rows"), "status was {}", app.status);

        // Auto removes an old explicit gate on the selected track.
        app.cursor_row = 1;
        app.project.set_note(0, 1, 0, 10.0, 0);
        app.project.set_note(0, 1, 2, 12.0, 0);
        app.project.set_cell_len(0, 1, 1, Some(99));
        app.chord_wheel.write.length = NoteLength::Auto;
        app.apply_chord_pick(Some("min"));
        assert!(app.project.cell_value(0, 1, 1).unwrap().get("len").is_none());
        assert_eq!(app.project.cell_notes(0, 1, 1).len(), 3);
        assert_eq!(app.project.cell_notes(0, 1, 0), vec![10.0]);
        assert_eq!(app.project.cell_notes(0, 1, 2), vec![12.0]);
    }

    #[test]
    fn snail_keys_uses_the_shared_length_for_notes_and_held_chords() {
        let (mut app, _ctx) = spiral_test_app();
        app.spiral.hold = false;
        app.cursor_track = 0;
        app.chord_wheel.write.length = NoteLength::Half;
        assert!(app.spiral_take(0.0));
        assert_eq!(app.cursor_row, 1);
        assert_eq!(app.project.cell_value(0, 0, 0).unwrap()["len"], json!(3));
        app.chord_wheel.write.length = NoteLength::Auto;
        assert!(app.spiral_take(4.0));
        assert!(app.project.cell_value(0, 1, 0).unwrap().get("len").is_none());

        // Auto clears an old gate on the committed cell; rows set it again.
        app.cursor_row = 5;
        app.spiral.hold = true;
        app.spiral.held = vec![0.0, 4.0, 7.0];
        app.project.set_cell_len(0, 5, 0, Some(99));
        assert!(app.spiral_commit_held());
        assert!(app.project.cell_value(0, 5, 0).unwrap().get("len").is_none());
        assert_eq!(app.project.cell_notes(0, 5, 0), vec![0.0, 4.0, 7.0]);
        app.chord_wheel.write.length = NoteLength::Two;
        app.cursor_row = 7;
        assert!(app.spiral_commit_held());
        assert_eq!(app.project.cell_value(0, 7, 0).unwrap()["len"], json!(12));
        assert_eq!(app.project.cell_notes(0, 7, 0), vec![0.0, 4.0, 7.0]);
    }

    #[test]
    fn hold_keys_toggle_with_shift_enter_and_commit_with_return() {
        let (mut app, ctx) = spiral_test_app();
        app.spiral.held.clear();
        app.spiral.hover = Some(0);
        press(&mut app, &ctx, vec![key_event(egui::Key::Enter, egui::Modifiers::SHIFT)]);
        assert_eq!(app.spiral.held, vec![0.0]);
        assert_eq!(app.cursor_row, 0, "Shift+Enter in Hold must not write yet");
        assert!(app.project.cell_notes(0, 0, 0).is_empty());
        app.spiral.held = vec![0.0, 4.0, 7.0];
        press(&mut app, &ctx, vec![key_event(egui::Key::Enter, egui::Modifiers::NONE)]);
        assert_eq!(app.cursor_row, 1);
        assert_eq!(app.project.cell_notes(0, 0, 0), vec![0.0, 4.0, 7.0]);
        // Shift+Enter again removes the same hovered key from the selection.
        app.spiral.held = vec![0.0, 4.0];
        press(&mut app, &ctx, vec![key_event(egui::Key::Enter, egui::Modifiers::SHIFT)]);
        assert_eq!(app.spiral.held, vec![4.0]);
    }

    #[test]
    fn picker_windows_share_the_screen_and_pattern_toolbar_renders_icons() {
        let (mut app, ctx) = spiral_test_app();
        app.spiral.open = false;
        app.spiral.hold = false;
        app.toggle_spiral();
        assert!(app.spiral.open);
        // Chordomat and Snail Keys can be open at the same time; toggling one
        // closed leaves the other open.
        app.toggle_chord_wheel();
        assert!(app.chord_wheel.open && app.spiral.open);
        app.toggle_chord_wheel();
        assert!(!app.chord_wheel.open && app.spiral.open);
        // The rhythm window is a modal sheet and still closes the pickers.
        app.toggle_rhythm(rhythm::RhythmTab::PolyMetatron);
        assert!(app.rhythm.open && app.rhythm.tab == rhythm::RhythmTab::PolyMetatron);
        assert!(!app.spiral.open && !app.chord_wheel.open);
        app.toggle_spiral();
        assert!(app.spiral.open && !app.rhythm.open);
        // The same headless frame runs the Pattern toolbar with all three
        // icon buttons without a panic in either paint path.
        let input = egui::RawInput {
            screen_rect: Some(egui::Rect::from_min_size(
                Pos2::ZERO,
                Vec2::new(1200.0, 900.0),
            )),
            ..Default::default()
        };
        let _ = ctx.run(input, |ctx| {
            egui::CentralPanel::default().show(ctx, |ui| {
                app.pattern_view(ui);
            });
        });
    }

    fn spiral_frame(app: &mut NativeApp, ctx: &egui::Context, events: Vec<egui::Event>) {
        let input = egui::RawInput {
            screen_rect: Some(egui::Rect::from_min_size(
                egui::Pos2::ZERO,
                egui::Vec2::new(1200.0, 900.0),
            )),
            events,
            ..Default::default()
        };
        let _ = ctx.run(input, |ctx| app.spiral_window(ctx));
    }

    fn pointer_button(pos: egui::Pos2, pressed: bool) -> egui::Event {
        egui::Event::PointerButton {
            pos,
            button: egui::PointerButton::Primary,
            pressed,
            modifiers: egui::Modifiers::NONE,
        }
    }

    #[test]
    fn slow_pointer_click_selects_a_held_key_once_and_dwell_waits_for_release() {
        let (mut app, ctx) = spiral_test_app();
        app.spiral.hover = None;
        app.spiral.held.clear();
        spiral_frame(&mut app, &ctx, vec![]);
        // egui centres the window once its full height is known; a second
        // empty frame settles the canvas rectangle.
        spiral_frame(&mut app, &ctx, vec![]);
        let rect = app.spiral.last_rect.expect("spiral canvas rect");
        let keys = layout_spiral(&app.project.tuning(), app.spiral.origin);
        let key = keys[keys.len() / 2];
        let pos = egui::pos2(rect.left() + key.x, rect.top() + key.y);

        // Rest on the key, then press and hold past the dwell before release.
        spiral_frame(&mut app, &ctx, vec![egui::Event::PointerMoved(pos)]);
        std::thread::sleep(AUDITION_DWELL + Duration::from_millis(30));
        spiral_frame(&mut app, &ctx, vec![pointer_button(pos, true)]);
        std::thread::sleep(AUDITION_DWELL + Duration::from_millis(30));
        spiral_frame(&mut app, &ctx, vec![]);
        assert!(
            app.spiral.held.is_empty(),
            "dwell latched {:?} while the pointer was down",
            app.spiral.held
        );
        spiral_frame(&mut app, &ctx, vec![pointer_button(pos, false)]);
        assert_eq!(
            app.spiral.held,
            vec![key.degree],
            "a slow click must select the key exactly once"
        );

        // A second click removes it, and Hold's holdoff keeps the dwell from
        // adding the deselected key back while it is still under the pointer.
        std::thread::sleep(Duration::from_millis(350));
        spiral_frame(&mut app, &ctx, vec![pointer_button(pos, true)]);
        spiral_frame(&mut app, &ctx, vec![pointer_button(pos, false)]);
        assert!(app.spiral.held.is_empty(), "second click must deselect the key");
        std::thread::sleep(AUDITION_DWELL + Duration::from_millis(30));
        spiral_frame(&mut app, &ctx, vec![]);
        assert!(
            app.spiral.held.is_empty(),
            "holdoff must keep the deselected key out"
        );
    }

    #[test]
    fn picker_windows_share_linked_selections() {
        use super::pianokeys::PianoVoice;
        let (mut app, _ctx) = spiral_test_app();
        // Closed windows select nothing and ring no shape.
        assert!(app.chord_wheel_degrees().is_empty());
        assert!(app.piano_selected_keys().is_empty());
        assert!(app.linked_chord_shape_id().is_none());
        // Snail Keys with Hold on contributes its held keys, and the wheel
        // rings the shape they spell.
        app.spiral.held = vec![48.0, 52.0, 55.0];
        assert_eq!(app.spiral_selected_keys(), vec![48.0, 52.0, 55.0]);
        assert_eq!(app.linked_chord_shape_id().as_deref(), Some("maj"));
        // Keys that spell no exact shape ring the shape they lean to.
        app.spiral.held = vec![48.0, 53.0];
        let info = held_chord_info(&app.project, &[48.0, 53.0], 16).expect("info");
        let want = info.shape.or(info.nearest).expect("shape or nearest");
        assert_eq!(app.linked_chord_shape_id().as_deref(), Some(want.id.as_str()));
        // With Hold off the spiral selects only its hovered key.
        app.spiral.hold = false;
        app.spiral.hover = Some(0);
        assert_eq!(app.spiral_selected_keys(), vec![0.0]);
        assert!(
            app.linked_chord_shape_id().is_none(),
            "one key rings no shape"
        );
        // Chordomat shows its chosen shape's voiced degrees while open.
        app.chord_wheel.open = true;
        app.chord_wheel.selected = Some("maj".to_string());
        let tones = app.chord_wheel_degrees();
        assert_eq!(tones.len(), 3);
        for (have, want) in tones.iter().zip([48.0, 52.0, 55.0]) {
            assert!((have - want).abs() < 1e-6, "got {have}, want {want}");
        }
        app.chord_wheel.open = false;
        assert!(app.chord_wheel_degrees().is_empty());
        // Piano Keys selects pressed or latched voices before its hover, and
        // sustain tails are not a selection.
        app.piano.open = true;
        app.piano.hover = Some(60.0);
        assert_eq!(app.piano_selected_keys(), vec![60.0]);
        for (slot, degree, latched) in [(0, 48.0, true), (1, 52.0, true), (2, 55.0, true), (3, 67.0, false)] {
            app.piano.voices.push(PianoVoice {
                slot,
                degree,
                vel: 98,
                inst: 0,
                down: false,
                latched,
                sustained: !latched,
            });
        }
        assert_eq!(
            app.piano_selected_keys(),
            vec![48.0, 52.0, 55.0],
            "sustain tails do not select"
        );
        // Piano Keys' latched chord rings the wheel when Snail Keys selects
        // only one key.
        assert_eq!(app.linked_chord_shape_id().as_deref(), Some("maj"));
        app.piano.open = false;
        assert!(app.piano_selected_keys().is_empty());
    }

    #[test]
    fn linked_key_moves_the_window_without_losing_the_hovered_key() {
        let (mut app, ctx) = spiral_test_app();
        app.spiral.hold = false;
        app.spiral.origin = 48.0;
        app.spiral.shown_here = 48.0;
        let t = app.project.tuning();
        let keys = layout_spiral(&t, 48.0);
        let hovered = keys
            .iter()
            .position(|k| (k.degree - 60.0).abs() < 1e-9)
            .expect("60 in the 48..84 window");
        app.spiral.hover = Some(hovered);
        // Piano Keys hovering degree 90 pulls the spiral window up to 60..96.
        app.piano.open = true;
        app.piano.hover = Some(90.0);
        spiral_frame(&mut app, &ctx, vec![]);
        assert!((app.spiral.origin - 60.0).abs() < 1e-9);
        assert_eq!(app.spiral_selected_keys(), vec![60.0]);
    }
}
