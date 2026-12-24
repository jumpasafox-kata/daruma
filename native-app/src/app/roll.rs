//! Vertical piano roll: time runs down, tuning runs across.
//!
//! This is the native port of the HTML `src/pianoroll.ts`: the same row bands,
//! keyboard strip, track chips, gutter chord names and gestures (draw with a
//! gate drag, move bars, resize either time edge, Option-click to add an
//! attack, Shift/right-drag to erase, Cmd-click selection, Shift-wheel pitch,
//! Cmd-wheel zoom). Editing goes through the shared model helpers in
//! `model.rs` so the roll, tracker and scheduler read timing the same way.

use super::chordwheel::chords;
use super::*;
use crate::model::{
    drawn_end, plan_start_placement, time_edge_at, AddNote, TimeEdge, MAX_VOICES,
};
use egui::{
    Align2, CornerRadius, CursorIcon, PointerButton, Pos2, Rect, Sense, Stroke, StrokeKind, Vec2,
};
use std::collections::HashSet;
use std::time::{Duration, Instant};

const CHIP_H: f32 = 27.0;
const KEY_H: f32 = 34.0;
const GUTTER: f32 = 88.0;
const MIN_KEY_W: f32 = 21.0;
const MIN_ROW_H: f32 = 11.0;
const MAX_ROW_H: f32 = 38.0;
const MOVE_DEADZONE: f32 = 6.0;
const DRAW_DEADZONE: f32 = 14.0;
const RESIZE_TICK_DEADZONE: f32 = 0.6;
const AUDITION_MS: u64 = 220;

const IVORY: Color32 = Color32::from_rgb(0xe7, 0xe3, 0xdb);
const EBONY: Color32 = Color32::from_rgb(0x19, 0x1a, 0x1e);
const INK: Color32 = Color32::from_rgb(0x15, 0x15, 0x15);

#[derive(Clone)]
enum RollDrag {
    Draw {
        track: usize,
        row: usize,
        degree: i64,
        start: f64,
        end: f64,
        base_end: f64,
        anchor_y: f32,
        moved: bool,
    },
    Move {
        track: usize,
        from_row: usize,
        degree: i64,
        offset: usize,
        to_row: usize,
        to_degree: i64,
        anchor: Pos2,
        moved: bool,
    },
    Resize {
        edge: TimeEdge,
        track: usize,
        row: usize,
        degree: i64,
        to_row: usize,
        start: f64,
        end: f64,
        base_start: f64,
        base_end: f64,
        anchor_y: f32,
        moved: bool,
        hinted: bool,
    },
    Erase {
        done: HashSet<(usize, usize, i64)>,
        undo_pushed: bool,
        changed: bool,
    },
}

impl Default for RollState {
    fn default() -> Self {
        RollState {
            low: 0,
            span: 0,
            last_pattern: None,
            last_tuning: None,
            focus_key: None,
            focus_notes: String::new(),
            row_scroll: 0,
            selected: HashSet::new(),
            drag: None,
            audition: None,
            wheel_px: 0.0,
            pitch_px: 0.0,
            zoom_px: 0.0,
            hover: None,
            anchor_next: false,
        }
    }
}

impl RollState {
    pub(crate) fn clear_transient(&mut self) {
        self.selected.clear();
        self.drag = None;
    }

    pub(crate) fn has_selection(&self) -> bool {
        !self.selected.is_empty()
    }
}

/// Persistent state of the vertical piano roll.
pub(crate) struct RollState {
    low: i64,
    span: i64,
    last_pattern: Option<usize>,
    last_tuning: Option<(String, i64, i64)>,
    focus_key: Option<(usize, usize)>,
    focus_notes: String,
    row_scroll: i64,
    selected: HashSet<(usize, usize, i64)>,
    drag: Option<RollDrag>,
    audition: Option<(Instant, usize, usize)>,
    wheel_px: f32,
    pitch_px: f32,
    zoom_px: f32,
    hover: Option<(usize, i64)>,
    anchor_next: bool,
}

#[derive(Clone, Copy, Debug)]
struct Bar {
    row: usize,
    track: usize,
    degree: i64,
    start: f64,
    end: f64,
}

struct RollGeom {
    grid: Rect,
    grid_left: f32,
    grid_top: f32,
    low: i64,
    span: i64,
    first_row: usize,
    row_h: f32,
    pitch_w: f32,
}

impl RollGeom {
    fn row_y(&self, row: f64) -> f32 {
        self.grid_top + (row - self.first_row as f64) as f32 * self.row_h
    }

    fn degree_x(&self, degree: f64) -> f32 {
        self.grid_left + (degree - self.low as f64) as f32 * self.pitch_w
    }

    fn row_at(&self, y: f32, rows: usize) -> Option<usize> {
        if y < self.grid_top || self.row_h <= 0.0 {
            return None;
        }
        let row = ((y - self.grid_top) / self.row_h).floor() as i64 + self.first_row as i64;
        if row < 0 || row >= rows as i64 {
            None
        } else {
            Some(row as usize)
        }
    }

    fn row_at_clamped(&self, y: f32, rows: usize) -> usize {
        let row = ((y - self.grid_top) / self.row_h).floor() as i64 + self.first_row as i64;
        row.clamp(0, rows.saturating_sub(1) as i64) as usize
    }

    fn row_exact(&self, y: f32, rows: usize) -> Option<f64> {
        if y < self.grid_top || self.row_h <= 0.0 {
            return None;
        }
        let row = (y - self.grid_top) / self.row_h + self.first_row as f32;
        let row = row as f64;
        if row < 0.0 || row > rows as f64 {
            None
        } else {
            Some(row)
        }
    }

    fn row_exact_clamped(&self, y: f32, rows: usize) -> f64 {
        ((y - self.grid_top) / self.row_h + self.first_row as f32).clamp(0.0, rows as f32) as f64
    }

    fn degree_at_x(&self, x: f32) -> Option<i64> {
        if x < self.grid_left || self.pitch_w <= 0.0 {
            return None;
        }
        let i = ((x - self.grid_left) / self.pitch_w).floor() as i64;
        if i < 0 || i >= self.span {
            None
        } else {
            Some(self.low + i)
        }
    }
}

fn chip_rects(rect: Rect, tracks: usize) -> Vec<(usize, Rect)> {
    let mut out = Vec::new();
    if tracks == 0 {
        return out;
    }
    let gap = 4.0;
    let count = tracks as f32;
    let w = ((rect.width() - gap * (count + 1.0)) / count).max(18.0);
    let mut x = rect.left() + gap;
    for i in 0..tracks {
        if x + w > rect.right() {
            break;
        }
        out.push((
            i,
            Rect::from_min_size(egui::pos2(x, rect.top() + 3.0), egui::vec2(w, CHIP_H - 7.0)),
        ));
        x += w + gap;
    }
    out
}

fn roll_note_label(project: &Project, degree: i64) -> String {
    let dpo = project.degrees_per_octave().round() as i64;
    if dpo == 12 {
        degree_name(project, degree)
    } else {
        format!("{degree}")
    }
}

const SPELL_TOLERANCE_CENTS: f64 = 25.0;
const NEAR_TOLERANCE_CENTS: f64 = 60.0;
const TIE_CENTS: f64 = 12.0;

/// The five piano black-key cents and how far a degree may sit from one. The
/// rule matches the web roll: per black key, take the nearest degree of the
/// tuning when it is within reach.
fn is_dark_degree(project: &Project, degree: i64) -> bool {
    const BLACK_CENTS: [f64; 5] = [100.0, 300.0, 600.0, 800.0, 1000.0];
    const BLACK_REACH: f64 = 50.0;
    let d = project.tuning_divisions().max(1.0).round() as i64;
    let d = d.max(1);
    let step = degree.rem_euclid(d);
    for target in BLACK_CENTS {
        let mut best: i64 = -1;
        let mut best_gap = BLACK_REACH;
        for off in 0..d {
            let gap = (project.degree_to_cents(off as f64) - target).abs();
            if gap < best_gap {
                best_gap = gap;
                best = off;
            }
        }
        if best == step {
            return true;
        }
    }
    false
}

fn pitch_classes(cents: &[f64], period: f64) -> Vec<f64> {
    let period = period.max(1.0);
    let mut out: Vec<f64> = Vec::new();
    for c in cents {
        let v = c.rem_euclid(period);
        let near = out.iter().any(|o| {
            let d = (o - v).abs();
            d < 6.0 || period - d < 6.0
        });
        if !near {
            out.push(v);
        }
    }
    out.sort_by(|a, b| a.partial_cmp(b).unwrap_or(std::cmp::Ordering::Equal));
    out
}

fn cents_apart(a: &[f64], b: &[f64], period: f64, circular: bool) -> f64 {
    if a.len() != b.len() {
        return f64::INFINITY;
    }
    let mut worst = 0.0_f64;
    for i in 0..a.len() {
        let mut d = (a[i] - b[i]).abs();
        if circular {
            d = d.min(period - d);
        }
        if d > worst {
            worst = d;
        }
    }
    worst
}

fn class_distance(row: &[f64], shape: &[f64], period: f64) -> f64 {
    if row.len() != shape.len() {
        return f64::INFINITY;
    }
    let mut best = f64::INFINITY;
    for &root in row {
        let mut anchored: Vec<f64> = row
            .iter()
            .map(|c| (c - root).rem_euclid(period))
            .collect();
        anchored.sort_by(|a, b| a.partial_cmp(b).unwrap_or(std::cmp::Ordering::Equal));
        best = best.min(cents_apart(&anchored, shape, period, true));
    }
    best
}

fn shape_cents(shape: &super::chordwheel::ChordShape, period: f64) -> Vec<f64> {
    if !shape.cents.is_empty() {
        shape.cents.iter().copied().collect()
    } else if shape.steps.is_empty() {
        vec![0.0]
    } else {
        shape.steps.iter().map(|s| s * period).collect()
    }
}

/// What chord a row spells, read from its notes exactly as the web roll's
/// `rowChord` does: the voiced intervals first, then the pitch classes with the
/// bass as root, then with any chord tone as root (inversions and open
/// voicings). Returns the shape name and whether every voice is exact.
fn row_chord_label(project: &Project, degrees: &[f64]) -> Option<(String, bool)> {
    let mut notes: Vec<f64> = degrees
        .iter()
        .copied()
        .filter(|d| d.is_finite() && *d >= 0.0)
        .collect();
    notes.sort_by(|a, b| a.partial_cmp(b).unwrap_or(std::cmp::Ordering::Equal));
    notes.dedup_by(|a, b| (*a - *b).abs() < 1e-9);
    if notes.len() < 2 {
        return None;
    }
    let period = project.tuning_period_cents().max(1.0);
    let base = project.degree_to_cents(notes[0]);
    let intervals: Vec<f64> = notes
        .iter()
        .map(|d| project.degree_to_cents(*d) - base)
        .collect();
    let classes = pitch_classes(&intervals, period);
    struct Hit {
        name: String,
        worst: f64,
    }
    let mut as_voiced: Option<Hit> = None;
    let mut from_bass: Option<Hit> = None;
    let mut from_tone: Option<Hit> = None;
    let take = |best: &mut Option<Hit>, name: &str, worst: f64| {
        let limit = best.as_ref().map_or(f64::INFINITY, |h| h.worst) - TIE_CENTS;
        if worst <= NEAR_TOLERANCE_CENTS && worst < limit {
            *best = Some(Hit {
                name: name.to_string(),
                worst,
            });
        }
    };
    for shape in chords() {
        let want = shape_cents(shape, period);
        let want_classes = pitch_classes(&want, period);
        take(
            &mut as_voiced,
            &shape.name,
            cents_apart(&intervals, &want, period, false),
        );
        take(
            &mut from_bass,
            &shape.name,
            cents_apart(&classes, &want_classes, period, true),
        );
        take(
            &mut from_tone,
            &shape.name,
            class_distance(&classes, &want_classes, period),
        );
    }
    let hit = as_voiced.or(from_bass).or(from_tone)?;
    Some((hit.name, hit.worst <= SPELL_TOLERANCE_CENTS))
}

fn bars_for(project: &Project, pattern: usize) -> Vec<Bar> {
    let mut out = Vec::new();
    let rows = project.pattern_rows(pattern);
    let tracks = project.track_count(pattern);
    for track in 0..tracks {
        for row in 0..rows {
            let notes = project.cell_notes(pattern, row, track);
            if notes.is_empty() {
                continue;
            }
            let start = project.start_of_row(pattern, track, row);
            let end = project.bar_end_at(pattern, track, row);
            for n in notes {
                out.push(Bar {
                    row,
                    track,
                    degree: n.round() as i64,
                    start,
                    end,
                });
            }
        }
    }
    out
}

fn bar_at_point(bars: &[Bar], track: usize, degree: i64, row: f64) -> Option<Bar> {
    let mut hit: Option<Bar> = None;
    for bar in bars {
        if bar.track != track || bar.degree != degree || row < bar.start || row >= bar.end {
            continue;
        }
        if hit.is_none_or(|h| bar.start > h.start) {
            hit = Some(*bar);
        }
    }
    hit
}

fn edge_bar_at(
    bars: &[Bar],
    track: usize,
    degree: i64,
    row: f64,
    row_h: f32,
) -> Option<(Bar, TimeEdge)> {
    if let Some(under) = bar_at_point(bars, track, degree, row) {
        let edge = time_edge_at(under.start, under.end, row, row_h)?;
        return Some((under, edge));
    }
    for bar in bars {
        if bar.track != track || bar.degree != degree {
            continue;
        }
        if let Some(edge) = time_edge_at(bar.start, bar.end, row, row_h) {
            return Some((*bar, edge));
        }
    }
    None
}

fn attack_row_on_click(bar_row: usize, row: usize) -> Option<usize> {
    (row > bar_row).then_some(row)
}

/// A closed dashed rectangle, for the empty-cell aim box.
fn dashed_rect_stroke(p: &egui::Painter, r: Rect, stroke: Stroke) {
    const DASH: f32 = 2.0;
    const GAP: f32 = 2.0;
    let corners = [r.left_top(), r.right_top(), r.right_bottom(), r.left_bottom()];
    for i in 0..4 {
        let a = corners[i];
        let b = corners[(i + 1) % 4];
        let len = (b - a).length();
        if len <= 0.0 {
            continue;
        }
        let dir = (b - a) / len;
        let mut at = 0.0_f32;
        while at < len {
            let end = (at + DASH).min(len);
            p.line_segment([a + dir * at, a + dir * end], stroke);
            at += DASH + GAP;
        }
    }
}

impl NativeApp {
    // -------------------------------------------------------- roll helpers

    pub(crate) fn stop_roll_audition(&mut self) {
        if let Some((_since, inst, voices)) = self.roll.audition.take() {
            if voices > 0 {
                self.host
                    .send(self.project.audition_off_messages(inst, voices));
            }
        }
    }

    fn roll_audition(&mut self, degree: i64) {
        self.stop_roll_audition();
        self.stop_test_note();
        let inst = self.instrument;
        if degree < 0 || inst >= self.project.instrument_count() {
            return;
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
            .audition_note_messages(inst, &[degree as f64], 0.85);
        let voices = voice_msgs.len();
        if voices == 0 {
            return;
        }
        msgs.extend(voice_msgs);
        self.host.send(msgs);
        self.roll.audition = Some((Instant::now(), inst, voices));
    }

    fn roll_status_selection(&mut self) {
        let n = self.roll.selected.len();
        self.status = if n > 0 {
            format!(
                "{n} note{} selected — Del erases · ⌥↑/↓ transposes",
                if n == 1 { "" } else { "s" }
            )
        } else {
            "Selection cleared".into()
        };
    }

    pub(crate) fn roll_erase_selected(&mut self) {
        if self.roll.selected.is_empty() {
            return;
        }
        let notes: Vec<(usize, usize, f64)> = self
            .roll
            .selected
            .iter()
            .map(|(t, r, d)| (*r, *t, *d as f64))
            .collect();
        let pat = self.pattern;
        self.push_undo();
        let n = self.project.remove_notes_at(pat, &notes);
        if n > 0 {
            self.dirty = true;
            self.roll.focus_key = None;
            self.status = format!(
                "Erased {n} selected note{} — ⌘Z to undo",
                if n == 1 { "" } else { "s" }
            );
        } else {
            self.undo.pop();
            self.status = "Nothing to erase in the selection".into();
        }
        self.roll.selected.clear();
    }

    pub(crate) fn roll_transpose_selected(&mut self, up: bool, octave: bool) {
        if self.roll.selected.is_empty() {
            return;
        }
        let notes: Vec<(usize, usize, f64)> = self
            .roll
            .selected
            .iter()
            .map(|(t, r, d)| (*r, *t, *d as f64))
            .collect();
        let d = self.project.tuning_divisions().max(1.0).round();
        let delta = if up { 1.0 } else { -1.0 } * if octave { d } else { 1.0 };
        let pat = self.pattern;
        self.push_undo();
        let n = self.project.transpose_notes_at(pat, &notes, delta);
        if n > 0 {
            self.dirty = true;
            self.roll.focus_key = None;
            self.status = format!(
                "Transposed {n} selected note{} {}{} — ⌘Z to undo",
                if n == 1 { "" } else { "s" },
                if delta > 0.0 { "+" } else { "" },
                delta.round() as i64
            );
        } else {
            self.undo.pop();
            self.status = format!(
                "No selected note can move {} at the tuning's edge",
                if delta > 0.0 { "up" } else { "down" }
            );
        }
        self.roll.selected.clear();
    }

    fn roll_ensure_pitch_visible(&mut self, degrees: &[f64]) {
        let notes: Vec<f64> = degrees
            .iter()
            .copied()
            .filter(|d| d.is_finite() && *d >= 0.0)
            .collect();
        if notes.is_empty() || self.roll.span <= 0 {
            return;
        }
        let d = self.project.tuning_divisions().max(1.0).round() as i64;
        let d = d.max(1);
        let min = notes.iter().copied().fold(f64::INFINITY, f64::min);
        let max = notes.iter().copied().fold(f64::NEG_INFINITY, f64::max);
        if min >= self.roll.low as f64 && max < (self.roll.low + self.roll.span) as f64 {
            return;
        }
        self.roll.low = (((min / d as f64).floor() as i64) * d).max(0);
    }

    fn roll_announce_added(
        &mut self,
        row: usize,
        track: usize,
        degree: i64,
        notes_before: usize,
        voices_before: usize,
        held: bool,
        gate: Option<i64>,
    ) {
        let pat = self.pattern;
        let notes = self.project.cell_notes(pat, row, track);
        if notes.len() <= notes_before {
            return;
        }
        let voices_after = self.project.track_voices(track);
        let note = roll_note_label(&self.project, degree);
        let inst = self.project.cell_inst(pat, row, track).unwrap_or(0) as usize;
        let inst_name = self.project.json["instruments"]
            .get(inst)
            .and_then(|i| i.get("name"))
            .and_then(|v| v.as_str())
            .unwrap_or("This instrument")
            .to_string();
        let mono = notes.len() > 1 && self.project.instrument_mono(inst);
        let voices = if voices_after > voices_before {
            format!(" · track now plays {voices_after} voices")
        } else {
            String::new()
        };
        let warning = if mono {
            format!(" · {inst_name} is mono, so only one note sounds")
        } else {
            String::new()
        };
        let held_text = if held { " · held the notes above" } else { "" };
        let gate_text = match gate {
            Some(g) => format!(" · gate {g} tick{}", if g == 1 { "" } else { "s" }),
            None => String::new(),
        };
        self.status = format!(
            "Added {note} at row {row}{gate_text}{voices}{warning}{held_text} — ⌘Z to undo"
        );
    }

    fn roll_finish_draw(
        &mut self,
        track: usize,
        row: usize,
        degree: i64,
        start: f64,
        end: f64,
        base_end: f64,
        moved: bool,
    ) {
        let pat = self.pattern;
        let speed = self.project.speed().max(1.0);
        let len = if moved && (end - base_end).abs() > 0.001 {
            Some(((end - start) * speed).round().max(1.0) as i64)
        } else {
            None
        };
        let existing = self.project.cell_notes(pat, row, track);
        let notes_before = existing.len();
        if existing
            .iter()
            .any(|n| (*n - degree as f64).abs() < 0.5)
        {
            self.cursor_row = row;
            self.cursor_track = track;
            self.status = format!(
                "{} already starts on row {row}",
                roll_note_label(&self.project, degree)
            );
            return;
        }
        if notes_before >= MAX_VOICES {
            self.status = "That cell already holds the most notes it can".into();
            return;
        }
        let voices_before = self.project.track_voices(track);
        let held = self.project.gate_before_add(pat, track, row);
        let held_old = held.and_then(|(hr, _)| self.project.cell_len_ticks(pat, hr, track));
        self.push_undo();
        if let Some((hr, hlen)) = held {
            self.project.set_cell_len_raw(pat, hr, track, Some(hlen));
        }
        let result = self.project.write_note_at(
            pat,
            row,
            track,
            degree as f64,
            self.instrument as u64,
            len,
        );
        let added = self.project.cell_notes(pat, row, track).len() > notes_before;
        if result == AddNote::Added && added {
            self.dirty = true;
            self.cursor_row = row;
            self.cursor_track = track;
            self.roll_audition(degree);
            self.roll_announce_added(
                row,
                track,
                degree,
                notes_before,
                voices_before,
                held.is_some(),
                len,
            );
        } else {
            if let Some((hr, _)) = held {
                self.project.set_cell_len_raw(pat, hr, track, held_old);
            }
            self.undo.pop();
            if result == AddNote::Full {
                self.status = "That cell already holds the most notes it can".into();
            } else if result == AddNote::Present {
                self.status = format!(
                    "{} already starts on row {row}",
                    roll_note_label(&self.project, degree)
                );
            }
        }
    }

    fn roll_add_attack(&mut self, bar_row: usize, track: usize, degree: i64, row: usize) {
        if row <= bar_row {
            return;
        }
        let pat = self.pattern;
        let existing = self.project.cell_notes(pat, row, track);
        if existing
            .iter()
            .any(|n| (*n - degree as f64).abs() < 0.5)
        {
            self.status = format!(
                "{} already sounds at row {row}",
                roll_note_label(&self.project, degree)
            );
            return;
        }
        if existing.len() >= MAX_VOICES {
            self.status = "That cell already holds the most notes it can".into();
            return;
        }
        let notes_before = existing.len();
        let voices_before = self.project.track_voices(track);
        let trim = self.project.retrigger_gate(pat, track, bar_row, row);
        let old_len = trim.and_then(|(sr, _)| self.project.cell_len_ticks(pat, sr, track));
        self.push_undo();
        if let Some((sr, len)) = trim {
            self.project.set_cell_len_raw(pat, sr, track, Some(len));
        }
        let result = self.project.write_note_at(
            pat,
            row,
            track,
            degree as f64,
            self.instrument as u64,
            None,
        );
        if result == AddNote::Added {
            self.dirty = true;
            self.cursor_row = row;
            self.cursor_track = track;
            self.roll.focus_key = None;
            self.roll_audition(degree);
            self.roll_announce_added(row, track, degree, notes_before, voices_before, false, None);
        } else {
            if let Some((sr, _)) = trim {
                self.project.set_cell_len_raw(pat, sr, track, old_len);
            }
            self.undo.pop();
            self.status = if result == AddNote::Full {
                "That cell already holds the most notes it can".into()
            } else {
                format!(
                    "{} already sounds at row {row}",
                    roll_note_label(&self.project, degree)
                )
            };
        }
    }

    fn roll_erase_point(
        &mut self,
        bars: &[Bar],
        track: usize,
        row: usize,
        degree: i64,
        row_exact: f64,
        row_h: f32,
        allow_edge: bool,
        done: &mut HashSet<(usize, usize, i64)>,
        undo_pushed: &mut bool,
        changed: &mut bool,
    ) {
        let pat = self.pattern;
        let hit = bar_at_point(bars, track, degree, row_exact).or_else(|| {
            if allow_edge {
                edge_bar_at(bars, track, degree, row_exact, row_h).map(|(bar, _)| bar)
            } else {
                None
            }
        });
        if let Some(bar) = hit {
            let key = (bar.track, bar.row, bar.degree);
            if done.contains(&key) {
                return;
            }
            if !*undo_pushed {
                self.push_undo();
                *undo_pushed = true;
            }
            done.insert(key);
            if self
                .project
                .detach_note(pat, bar.row, bar.track, bar.degree as f64)
            {
                self.dirty = true;
                *changed = true;
            }
        } else {
            // A gate/note-off under the rubber is cleared too: erasing the
            // note-off lets the previous note run on.
            let key = (track, row, i64::MIN);
            if done.contains(&key) {
                return;
            }
            let is_gate = self
                .project
                .cell_note(pat, row, track)
                .is_some_and(|n| n < 0.0);
            if is_gate {
                if !*undo_pushed {
                    self.push_undo();
                    *undo_pushed = true;
                }
                done.insert(key);
                if self.project.remove_note_at(pat, row, track, None) {
                    self.dirty = true;
                    *changed = true;
                }
            }
        }
    }

    // ------------------------------------------------------------ roll view

    pub(super) fn roll_view(&mut self, ui: &mut egui::Ui) {
        if self.project.pattern_count() == 0 {
            card(ui, |ui| {
                empty_state(ui, "No pattern", "Create a pattern to open the piano roll.");
            });
            return;
        }
        let pattern = self.pattern;
        let rows = self.project.pattern_rows(pattern);
        let tracks = self.project.track_count(pattern);
        if rows == 0 || tracks == 0 {
            card(ui, |ui| {
                empty_state(ui, "Empty pattern", "Add rows and tracks to draw notes.");
            });
            return;
        }

        if let Some((since, _inst, _voices)) = self.roll.audition {
            let elapsed = since.elapsed();
            if elapsed >= Duration::from_millis(AUDITION_MS) {
                self.stop_roll_audition();
            } else {
                ui.ctx().request_repaint_after(
                    Duration::from_millis(AUDITION_MS).saturating_sub(elapsed),
                );
            }
        }

        let active = self.cursor_track.min(tracks - 1);
        let cursor_row = self.cursor_row.min(rows - 1);
        self.cursor_track = active;
        self.cursor_row = cursor_row;
        let note_total = self.pattern_notes(pattern, None).len();

        // Slim header: zoom, count and the gesture reminder.
        ui.horizontal(|ui| {
            ui.spacing_mut().item_spacing.x = 6.0;
            ui.label(RichText::new("VERTICAL ROLL").size(9.5).strong().color(pal().dim))
                .on_hover_text(
                    "Time runs down · tuning runs across\nClick writes · drag sets gate · drag bar moves · edges resize · ⌥click attack · ⇧/right-drag erases · ⌘click selects",
                );
            ui.label(
                RichText::new(format!("{rows} rows · {note_total} notes"))
                    .size(10.0)
                    .color(pal().dim_2),
            );
            ui.label(RichText::new("ZOOM").size(9.0).strong().color(pal().dim_2));
            ui.spacing_mut().slider_width = 70.0;
            ui.add(
                egui::Slider::new(&mut self.roll_zoom, MIN_ROW_H..=MAX_ROW_H).show_value(false),
            )
            .on_hover_text("Row height · ⌘-wheel zooms around the pointer");
        });
        ui.add_space(4.0);

        let avail = ui.available_size();
        let size = Vec2::new(avail.x.max(120.0), avail.y.max(180.0));
        let (rect, resp) = ui.allocate_exact_size(size, Sense::click_and_drag());
        ui.painter().rect_filled(rect, CornerRadius::same(6), pal().roll_bg);

        let grid_left = rect.left() + GUTTER;
        let grid_top = rect.top() + CHIP_H + KEY_H;
        let grid_w = (rect.right() - grid_left).max(1.0);
        let grid_h = (rect.bottom() - grid_top).max(1.0);

        let d = self.project.tuning_divisions().max(1.0).round() as i64;
        let d = d.max(1);
        let avail_w = grid_w.max(80.0);
        let octaves = ((avail_w / (MIN_KEY_W * d as f32)).floor() as i64).clamp(1, 4);
        let span = d * octaves;
        if span != self.roll.span {
            let center = self.roll.low + self.roll.span / 2;
            self.roll.span = span;
            let new_low = (((center as f64) - span as f64 / 2.0) / d as f64).round() as i64 * d;
            self.roll.low = new_low.max(0);
        }
        let mut row_h = self.roll_zoom.clamp(MIN_ROW_H, MAX_ROW_H);
        self.roll_zoom = row_h;
        let visible = ((grid_h / row_h).ceil() as usize).max(1);
        let max_scroll = rows.saturating_sub(visible) as i64;

        // A tuning change keeps the window on an octave of the new tuning and
        // drops a selection that names degrees of the old one.
        let tuning_key = (
            self.project.tuning_name(),
            self.project.tuning_divisions().round() as i64,
            self.project.tuning_period_cents().round() as i64,
        );
        if self.roll.last_tuning.as_ref() != Some(&tuning_key) {
            let first = self.roll.last_tuning.is_none();
            self.roll.last_tuning = Some(tuning_key);
            if !first {
                self.roll.selected.clear();
                self.roll.focus_key = None;
                self.roll.focus_notes.clear();
                let step = self.project.tuning_divisions().max(1.0).round() as i64;
                let step = step.max(1);
                self.roll.low = ((self.roll.low as f64 / step as f64).round() as i64 * step).max(0);
                self.roll.anchor_next = true;
            }
        }

        // A new pattern re-anchors the pitch window and clears transient state,
        // as the HTML roll clears its selection when the pattern changes.
        if self.roll.last_pattern != Some(pattern) {
            self.roll.last_pattern = Some(pattern);
            self.roll.selected.clear();
            self.roll.drag = None;
            self.roll.focus_key = None;
            self.roll.focus_notes.clear();
            self.roll.row_scroll = 0;
            self.roll.anchor_next = true;
        }

        let play_row = self.pattern_playhead();
        let anchor = self.roll.anchor_next;
        let key = (cursor_row, active);
        let notes_str = self
            .project
            .cell_notes(pattern, cursor_row, active)
            .iter()
            .map(|n| format!("{}", n.round() as i64))
            .collect::<Vec<_>>()
            .join(",");
        let row_changed = self.roll.focus_key != Some(key);
        let notes_changed = self.roll.focus_notes != notes_str;
        let moved_focus = anchor || row_changed || notes_changed;
        self.roll.focus_key = Some(key);
        self.roll.focus_notes = notes_str;
        if moved_focus {
            let notes = self.project.cell_notes(pattern, cursor_row, active);
            if !notes.is_empty() {
                self.roll_ensure_pitch_visible(&notes);
            } else if anchor {
                let octaves_in_span = (self.roll.span / d).max(1);
                let oct = self.octave.max(0) as i64;
                self.roll.low = ((oct - (octaves_in_span - 1) / 2) * d).max(0);
            }
        }
        if let Some(pr) = play_row {
            let visible_i = visible as i64;
            if (pr as i64) < self.roll.row_scroll
                || (pr as i64) >= self.roll.row_scroll + visible_i
            {
                self.roll.row_scroll =
                    (pr as i64 - visible_i / 2).clamp(0, max_scroll);
            }
        } else if row_changed || anchor {
            let r = cursor_row as i64;
            let visible_i = visible as i64;
            if r < self.roll.row_scroll {
                self.roll.row_scroll = r;
            } else if r >= self.roll.row_scroll + visible_i {
                self.roll.row_scroll = r - visible_i + 1;
            }
        }
        self.roll.row_scroll = self.roll.row_scroll.clamp(0, max_scroll);
        self.roll.anchor_next = false;

        // Pointer and modifier state for this frame.
        let ptr = ui.input(|i| i.pointer.interact_pos());
        let primary_pressed = ui.input(|i| i.pointer.button_pressed(PointerButton::Primary));
        let secondary_pressed = ui.input(|i| i.pointer.button_pressed(PointerButton::Secondary));
        let primary_down = ui.input(|i| i.pointer.button_down(PointerButton::Primary));
        let secondary_down = ui.input(|i| i.pointer.button_down(PointerButton::Secondary));
        let any_released = ui.input(|i| i.pointer.any_released());
        let mods = ui.input(|i| i.modifiers);
        let scroll = ui.input(|i| i.raw_scroll_delta);

        // Wheel: Cmd zooms rows around the pointer, Shift (or a horizontal
        // trackpad slide) moves the pitch window by whole octaves, plain wheel
        // scrolls rows. A scroll during a drag is ignored, as in the HTML roll.
        let over = resp.hovered() || resp.is_pointer_button_down_on();
        if over && self.roll.drag.is_none() && ptr.is_some() {
            let pp = ptr.unwrap();
            if mods.command || mods.ctrl {
                if self.roll.zoom_px != 0.0
                    && scroll.y.signum() != self.roll.zoom_px.signum()
                {
                    self.roll.zoom_px = 0.0;
                }
                self.roll.zoom_px += scroll.y;
                let steps = (self.roll.zoom_px / 40.0).trunc();
                if steps != 0.0 {
                    self.roll.zoom_px -= steps * 40.0;
                    let y = (pp.y - grid_top).max(0.0);
                    let at = self.roll.row_scroll as f32 + y / row_h;
                    let next = (row_h + steps * 2.0).clamp(MIN_ROW_H, MAX_ROW_H);
                    if (next - row_h).abs() > 0.001 {
                        row_h = next;
                        self.roll_zoom = next;
                        self.roll.row_scroll =
                            (at - y / next).round().max(0.0) as i64;
                        let vis = ((grid_h / row_h).ceil() as usize).max(1);
                        let ms = rows.saturating_sub(vis) as i64;
                        self.roll.row_scroll = self.roll.row_scroll.clamp(0, ms);
                    }
                }
            } else if mods.shift || scroll.x.abs() > scroll.y.abs() {
                // egui's scroll delta points the way the content moves, the
                // web wheel delta the way the view scrolls, so flip X as well
                // as Y to keep the pitch slide in the web roll's direction.
                let dx = if mods.shift {
                    if scroll.y != 0.0 {
                        -scroll.y
                    } else {
                        -scroll.x
                    }
                } else {
                    -scroll.x
                };
                if dx != 0.0 {
                    if self.roll.pitch_px != 0.0
                        && dx.signum() != self.roll.pitch_px.signum()
                    {
                        self.roll.pitch_px = 0.0;
                    }
                    self.roll.pitch_px += dx;
                    let steps = (self.roll.pitch_px / 80.0).trunc();
                    if steps != 0.0 {
                        self.roll.pitch_px -= steps * 80.0;
                        self.roll.low =
                            (self.roll.low + steps as i64 * d).max(0);
                    }
                }
            } else if scroll.y != 0.0 {
                if self.roll.wheel_px != 0.0
                    && (-scroll.y).signum() != self.roll.wheel_px.signum()
                {
                    self.roll.wheel_px = 0.0;
                }
                self.roll.wheel_px += -scroll.y;
                let steps = (self.roll.wheel_px / row_h).trunc();
                if steps != 0.0 {
                    self.roll.wheel_px -= steps * row_h;
                    self.roll.row_scroll =
                        (self.roll.row_scroll + steps as i64).clamp(0, max_scroll);
                }
            }
        }

        let geom = RollGeom {
            grid: Rect::from_min_max(
                egui::pos2(grid_left, grid_top),
                egui::pos2(grid_left + grid_w, grid_top + grid_h),
            ),
            grid_left,
            grid_top,
            low: self.roll.low,
            span: self.roll.span,
            first_row: self.roll.row_scroll.max(0) as usize,
            row_h,
            pitch_w: grid_w / self.roll.span.max(1) as f32,
        };

        // Hover readout (only inside the note grid).
        if let Some(pp) = ptr {
            if let (Some(row), Some(deg)) =
                (geom.row_at(pp.y, rows), geom.degree_at_x(pp.x))
            {
                self.roll.hover = Some((row, deg));
            } else {
                self.roll.hover = None;
            }
        } else {
            self.roll.hover = None;
        }

        let before_bars = bars_for(&self.project, pattern);
        let speed = self.project.speed().max(1.0);
        let tick = 1.0 / speed;
        let mut chart_changed = false;
        let mut want_repaint = false;

        // Start a gesture on the press frame.
        let pressed = primary_pressed || secondary_pressed;
        let on_canvas =
            pressed && ptr.is_some_and(|p| rect.contains(p)) && resp.hovered();
        if self.roll.drag.is_none() && on_canvas {
            let pp = ptr.unwrap();
            if pp.y < rect.top() + CHIP_H {
                if primary_pressed {
                    let chips = chip_rects(rect, tracks);
                    if let Some((tr, _)) = chips.iter().find(|(_, r)| r.contains(pp)) {
                        if *tr != self.cursor_track {
                            let field = self.edit_field;
                            self.select_track(*tr, field);
                        }
                        self.roll.selected.clear();
                        self.roll.focus_key = None;
                        self.status = format!(
                            "Editing {:02} {} · piano roll",
                            tr + 1,
                            self.project.track_name(*tr)
                        );
                    }
                }
            } else if pp.y < grid_top {
                if primary_pressed && pp.x >= grid_left {
                    if let Some(deg) = geom.degree_at_x(pp.x) {
                        self.roll_audition(deg);
                        let cents = self.project.degree_to_cents(deg as f64);
                        self.status = format!(
                            "{} · {}{:.0}¢",
                            roll_note_label(&self.project, deg),
                            if cents >= 0.0 { "+" } else { "−" },
                            cents.abs()
                        );
                    }
                }
            } else if pp.x < grid_left {
                if primary_pressed {
                    if let Some(row) = geom.row_at(pp.y, rows) {
                        self.cursor_row = row;
                        self.cursor_track = active;
                        self.hex_first = false;
                        self.scroll_cursor = false;
                        self.roll.focus_key = None;
                    }
                }
            } else if let (Some(row), Some(deg)) =
                (geom.row_at(pp.y, rows), geom.degree_at_x(pp.x))
            {
                let row_exact = geom.row_exact(pp.y, rows).unwrap_or(row as f64);
                let erase_mod = pp.y >= grid_top
                    && (secondary_pressed || (primary_pressed && mods.shift));
                if erase_mod {
                    self.roll.selected.clear();
                    let mut done = HashSet::new();
                    let mut undo_pushed = false;
                    let mut changed = false;
                    self.roll_erase_point(
                        &before_bars,
                        active,
                        row,
                        deg,
                        row_exact,
                        geom.row_h,
                        primary_pressed && mods.shift,
                        &mut done,
                        &mut undo_pushed,
                        &mut changed,
                    );
                    self.roll.drag = Some(RollDrag::Erase {
                        done,
                        undo_pushed,
                        changed,
                    });
                    want_repaint = true;
                } else if primary_pressed {
                    let hit = bar_at_point(&before_bars, active, deg, row_exact);
                    let edge_hit =
                        edge_bar_at(&before_bars, active, deg, row_exact, geom.row_h);
                    if (mods.command || mods.ctrl) && !mods.alt {
                        if let Some(target) = hit.or(edge_hit.map(|(b, _)| b)) {
                            let key = (target.track, target.row, target.degree);
                            if !self.roll.selected.remove(&key) {
                                self.roll.selected.insert(key);
                            }
                        } else if !self.roll.selected.is_empty() {
                            self.roll.selected.clear();
                        }
                        self.roll_status_selection();
                        want_repaint = true;
                    } else {
                        if !self.roll.selected.is_empty() {
                            self.roll.selected.clear();
                        }
                        let attack = hit.and_then(|b| attack_row_on_click(b.row, row));
                        let mut did_attack = false;
                        if mods.alt {
                            if let (Some(target), Some(attack_row)) = (hit, attack) {
                                self.roll_add_attack(
                                    target.row,
                                    active,
                                    target.degree,
                                    attack_row,
                                );
                                want_repaint = true;
                                did_attack = true;
                            }
                        }
                        if did_attack {
                            // The attack click wrote its note above; no drag follows.
                        } else if let Some((bar, edge)) = edge_hit {
                            let start = bar.start;
                            let end = (bar.start + tick).max(bar.end);
                            self.roll.drag = Some(RollDrag::Resize {
                                edge,
                                track: active,
                                row: bar.row,
                                degree: bar.degree,
                                to_row: bar.row,
                                start,
                                end,
                                base_start: bar.start,
                                base_end: bar.end,
                                anchor_y: pp.y,
                                moved: false,
                                hinted: false,
                            });
                            want_repaint = true;
                        } else if let Some(bar) = hit {
                            self.cursor_row = row;
                            self.cursor_track = active;
                            self.scroll_cursor = false;
                            self.roll.focus_key = None;
                            self.roll_audition(bar.degree);
                            self.roll.drag = Some(RollDrag::Move {
                                track: active,
                                from_row: bar.row,
                                degree: bar.degree,
                                offset: (row as f64 - bar.start).round().max(0.0) as usize,
                                to_row: bar.row,
                                to_degree: bar.degree,
                                anchor: pp,
                                moved: false,
                            });
                            want_repaint = true;
                        } else {
                            let cell_notes =
                                self.project.cell_notes(pattern, row, active);
                            let hidden: Vec<f64> = cell_notes
                                .iter()
                                .copied()
                                .filter(|n| {
                                    let d = n.round() as i64;
                                    d < geom.low || d >= geom.low + geom.span
                                })
                                .collect();
                            if !hidden.is_empty() {
                                self.roll_ensure_pitch_visible(&hidden);
                                let labels: Vec<String> = hidden
                                    .iter()
                                    .map(|n| roll_note_label(&self.project, n.round() as i64))
                                    .collect();
                                self.status = format!(
                                    "A note here is outside the window — showing {}",
                                    labels.join(", ")
                                );
                                want_repaint = true;
                            } else if cell_notes
                                .iter()
                                .any(|n| (*n - deg as f64).abs() < 0.5)
                            {
                                self.cursor_row = row;
                                self.cursor_track = active;
                                self.roll.focus_key = None;
                                self.status = format!(
                                    "{} already starts on row {row}",
                                    roll_note_label(&self.project, deg)
                                );
                                want_repaint = true;
                            } else {
                                self.cursor_row = row;
                                self.cursor_track = active;
                                self.scroll_cursor = false;
                                self.roll.focus_key = None;
                                let start = if !cell_notes.is_empty() {
                                    self.project.start_of_row(pattern, active, row)
                                } else {
                                    row as f64
                                        + self.project.swing_ticks(active, row) / speed
                                };
                                let next = self.project.next_event_row(pattern, active, row);
                                let end = if !cell_notes.is_empty() {
                                    self.project.bar_end_at(pattern, active, row)
                                } else if next >= rows {
                                    rows as f64
                                } else {
                                    self.project.start_of_row(pattern, active, next)
                                };
                                let end = (start + tick).max(end.min(rows as f64));
                                self.roll.drag = Some(RollDrag::Draw {
                                    track: active,
                                    row,
                                    degree: deg,
                                    start,
                                    end,
                                    base_end: end,
                                    anchor_y: pp.y,
                                    moved: false,
                                });
                                want_repaint = true;
                            }
                        }
                    }
                }
            }
        }

        // Update or finish an existing gesture.
        if let Some(mut drag) = self.roll.drag.take() {
            let mut audition_deg: Option<i64> = None;
            let mut hint_msg: Option<String> = None;
            let mut erase_done: Option<(usize, i64, f64)> = None;
            match &mut drag {
                RollDrag::Draw {
                    start,
                    end,
                    base_end,
                    anchor_y,
                    moved,
                    ..
                } => {
                    if let Some(pp) = ptr {
                        let armed = (*moved) || (pp.y - *anchor_y).abs() >= DRAW_DEADZONE;
                        if armed {
                            let exact = geom.row_exact_clamped(pp.y, rows);
                            let next_end = drawn_end(*start, exact, speed, rows);
                            if (next_end - *end).abs() > 0.001 {
                                *end = next_end;
                                *moved = true;
                            }
                        }
                        let _ = base_end;
                    }
                }
                RollDrag::Move {
                    track,
                    from_row,
                    degree,
                    offset,
                    to_row,
                    to_degree,
                    anchor,
                    moved,
                    ..
                } => {
                    if let Some(pp) = ptr {
                        if *moved || (pp - *anchor).length() >= MOVE_DEADZONE {
                            if let Some(deg) = geom.degree_at_x(pp.x) {
                                let row = geom.row_at_clamped(pp.y, rows);
                                let next_row = row.saturating_sub(*offset);
                                if next_row != *to_row || deg != *to_degree {
                                    let _ = (track, from_row, degree);
                                    *to_row = next_row;
                                    *to_degree = deg;
                                    *moved = true;
                                    audition_deg = Some(deg);
                                }
                            }
                        }
                    }
                }
                RollDrag::Resize {
                    edge,
                    track,
                    row,
                    degree,
                    to_row,
                    start,
                    end,
                    base_start,
                    base_end,
                    anchor_y,
                    moved,
                    hinted,
                    ..
                } => {
                    if let Some(pp) = ptr {
                        if let Some(exact) = geom.row_exact(pp.y, rows) {
                            let deadzone = ((geom.row_h / speed as f32)
                                * RESIZE_TICK_DEADZONE)
                                .clamp(0.25, 3.0);
                            if *moved || (pp.y - *anchor_y).abs() >= deadzone {
                                let snapped = (exact * speed).round() / speed;
                                if *edge == TimeEdge::End {
                                    let next_end = (*start + tick).max(snapped);
                                    if (next_end - *end).abs() > 0.001 {
                                        *end = next_end;
                                        *moved = true;
                                    }
                                } else {
                                    let min_row = self
                                        .project
                                        .start_row_floor(pattern, *track, *row)
                                        as f64;
                                    let next_row = self
                                        .project
                                        .next_event_row(pattern, *track, *row)
                                        as f64;
                                    let max_start = *end - tick;
                                    let max_row = min_row.max(
                                        (max_start + 1e-9).floor().min(next_row - 1.0),
                                    );
                                    let placed = plan_start_placement(
                                        snapped,
                                        min_row,
                                        max_row,
                                        max_start,
                                        speed,
                                        |r| {
                                            self.project
                                                .swing_ticks(*track, r.max(0.0) as usize)
                                        },
                                    );
                                    if (placed.start - *start).abs() > 0.001
                                        || placed.row != *to_row
                                    {
                                        *start = placed.start;
                                        *to_row = placed.row;
                                        *moved = true;
                                    }
                                    if !*hinted {
                                        if snapped < min_row - 1e-9 {
                                            *hinted = true;
                                            hint_msg = Some(
                                                "Start stops after the previous event on this track"
                                                    .into(),
                                            );
                                        } else if snapped >= next_row - 1e-9 {
                                            *hinted = true;
                                            hint_msg = Some(
                                                "Start stops before the next event on this track"
                                                    .into(),
                                            );
                                        } else if snapped > max_start + 1e-9 {
                                            *hinted = true;
                                            hint_msg =
                                                Some("Start cannot pass the note's end".into());
                                        }
                                    }
                                }
                            }
                        }
                        let _ = (base_start, base_end, degree);
                    }
                }
                RollDrag::Erase { .. } => {
                    if (primary_down || secondary_down) && ptr.is_some() {
                        let pp = ptr.unwrap();
                        if let (Some(row), Some(deg)) =
                            (geom.row_at(pp.y, rows), geom.degree_at_x(pp.x))
                        {
                            let row_exact = geom.row_exact(pp.y, rows).unwrap_or(row as f64);
                            erase_done = Some((row, deg, row_exact));
                        }
                    }
                }
            }
            if let Some(msg) = hint_msg {
                self.status = msg;
            }
            if let Some(deg) = audition_deg {
                self.roll_audition(deg);
            }
            // Erase keeps painting under the held pointer: do it after the
            // borrow of the drag ends.
            if let Some((row, deg, row_exact)) = erase_done {
                if let RollDrag::Erase {
                    done,
                    undo_pushed,
                    changed,
                } = &mut drag
                {
                    let bars_now = if chart_changed {
                        bars_for(&self.project, pattern)
                    } else {
                        before_bars.clone()
                    };
                    let before = *changed;
                    self.roll_erase_point(
                        &bars_now,
                        active,
                        row,
                        deg,
                        row_exact,
                        geom.row_h,
                        false,
                        done,
                        undo_pushed,
                        changed,
                    );
                    if *changed != before {
                        chart_changed = true;
                        want_repaint = true;
                    }
                }
            }

            let released = any_released || (!primary_down && !secondary_down);
            if released {
                match drag {
                    RollDrag::Draw {
                        track,
                        row,
                        degree,
                        start,
                        end,
                        base_end,
                        moved,
                        ..
                    } => {
                        self.roll_finish_draw(track, row, degree, start, end, base_end, moved);
                        chart_changed = true;
                        want_repaint = true;
                    }
                    RollDrag::Move {
                        track,
                        from_row,
                        degree,
                        to_row,
                        to_degree,
                        moved,
                        ..
                    } => {
                        if moved {
                            let target = self.project.cell_notes(pattern, to_row, track);
                            let hidden: Vec<f64> = target
                                .iter()
                                .copied()
                                .filter(|n| {
                                    let d = n.round() as i64;
                                    d < self.roll.low || d >= self.roll.low + self.roll.span
                                })
                                .collect();
                            let replaces = to_row != from_row
                                && !target.is_empty()
                                && !target
                                    .iter()
                                    .any(|n| (*n - to_degree as f64).abs() < 0.5)
                                && target.len() >= self.project.track_voices(track);
                            if replaces && !hidden.is_empty() {
                                self.roll_ensure_pitch_visible(&hidden);
                                self.status = "A note at the drop is outside the window — showing it".into();
                            } else {
                                self.push_undo();
                                if self.project.move_note_at(
                                    pattern,
                                    from_row,
                                    track,
                                    degree as f64,
                                    to_row,
                                    track,
                                    to_degree as f64,
                                    Some(self.instrument as u64),
                                ) {
                                    self.dirty = true;
                                    self.cursor_row = to_row;
                                    self.cursor_track = track;
                                    self.roll.focus_key = None;
                                    self.status = format!(
                                        "Moved {} → {} at row {to_row} — ⌘Z to undo",
                                        roll_note_label(&self.project, degree),
                                        roll_note_label(&self.project, to_degree)
                                    );
                                    chart_changed = true;
                                } else {
                                    self.undo.pop();
                                }
                            }
                        } else {
                            self.status = format!(
                                "{} at row {from_row} — drag moves · ⌥-click adds an attack",
                                roll_note_label(&self.project, degree)
                            );
                        }
                        want_repaint = true;
                    }
                    RollDrag::Resize {
                        edge,
                        track,
                        row,
                        degree,
                        to_row,
                        start,
                        end,
                        base_start,
                        base_end,
                        moved,
                        ..
                    } => {
                        if moved {
                            let speed_i = self.project.speed().max(1.0).round() as i64;
                            let speed_i = speed_i.max(1);
                            let swing =
                                self.project.swing_ticks(track, to_row) / speed_i as f64;
                            let at = (((start - to_row as f64 - swing) * speed_i as f64)
                                .round() as i64)
                                .clamp(0, speed_i - 1);
                            let len = (((end - start) * speed_i as f64).round() as i64).max(1);
                            let unchanged = if edge == TimeEdge::Start {
                                to_row == row && (start - base_start).abs() < 0.001
                            } else {
                                (end - base_end).abs() < 0.001
                            };
                            if !unchanged {
                                self.push_undo();
                                if self.project.set_timing(
                                    pattern,
                                    row,
                                    track,
                                    at,
                                    Some(len),
                                    Some(to_row),
                                ) {
                                    self.dirty = true;
                                    self.roll.focus_key = None;
                                    if to_row != row && self.cursor_row == row {
                                        self.cursor_row = to_row;
                                    }
                                    let at_text = if at == 0 {
                                        "on the row".to_string()
                                    } else {
                                        format!(
                                            "+{at} tick{}",
                                            if at == 1 { "" } else { "s" }
                                        )
                                    };
                                    let where_text = if to_row != row {
                                        format!(
                                            "row {to_row}{}",
                                            if at == 0 {
                                                String::new()
                                            } else {
                                                format!(" +{at} tick{}", if at == 1 { "" } else { "s" })
                                            }
                                        )
                                    } else {
                                        at_text
                                    };
                                    let plural = if len == 1 { "" } else { "s" };
                                    self.status = if edge == TimeEdge::Start {
                                        format!("Start {where_text} · gate {len} tick{plural} — ⌘Z to undo")
                                    } else {
                                        format!("Gate {len} tick{plural} · {where_text} — ⌘Z to undo")
                                    };
                                    chart_changed = true;
                                } else {
                                    self.undo.pop();
                                    if edge == TimeEdge::Start && to_row != row {
                                        self.status = "Could not move the start to that row — it is occupied".into();
                                    }
                                }
                            }
                        }
                        let _ = degree;
                        want_repaint = true;
                    }
                    RollDrag::Erase {
                        undo_pushed,
                        changed,
                        ..
                    } => {
                        if undo_pushed && !changed {
                            self.undo.pop();
                        }
                        want_repaint = true;
                    }
                }
            } else {
                self.roll.drag = Some(drag);
            }
        }

        // --------------------------------------------------------------- paint

        let bars = if chart_changed {
            bars_for(&self.project, pattern)
        } else {
            before_bars
        };
        let p = ui.painter_at(rect);
        let gp = ui.painter_at(geom.grid);
        let rows_end = (geom.first_row + visible).min(rows);

        // Row bands in the grid and gutter.
        for row in geom.first_row..rows_end {
            let y0 = geom.row_y(row as f64);
            let y1 = (y0 + row_h).min(geom.grid.bottom());
            if y1 <= geom.grid_top {
                continue;
            }
            let top = y0.max(geom.grid_top);
            let band = if row % 16 == 0 {
                pal().roll_row16
            } else if row % 4 == 0 {
                pal().roll_row4
            } else {
                pal().roll_bg
            };
            p.rect_filled(
                Rect::from_min_max(egui::pos2(rect.left(), top), egui::pos2(grid_left - 1.0, y1)),
                CornerRadius::ZERO,
                band.gamma_multiply(0.92),
            );
            p.rect_filled(
                Rect::from_min_max(egui::pos2(grid_left, top), egui::pos2(rect.right(), y1)),
                CornerRadius::ZERO,
                band,
            );
            let line = if row % 16 == 0 || row == 0 {
                pal().roll_grid
            } else if row % 4 == 0 {
                mix(pal().roll_row16, pal().roll_grid, 0.45)
            } else {
                with_alpha(pal().roll_grid, 28)
            };
            p.hline(
                rect.left()..=rect.right(),
                y0,
                Stroke::new(1.0_f32, line),
            );
        }

        // Pitch columns: dark keys, octave lines and thin separators.
        for i in 0..geom.span {
            let degree = geom.low + i;
            let x0 = grid_left + i as f32 * geom.pitch_w;
            if x0 >= rect.right() {
                break;
            }
            let x1 = (x0 + geom.pitch_w).min(rect.right());
            if is_dark_degree(&self.project, degree) {
                gp.rect_filled(
                    Rect::from_min_max(
                        egui::pos2(x0, geom.grid_top),
                        egui::pos2(x1, geom.grid.bottom()),
                    ),
                    CornerRadius::ZERO,
                    Color32::from_rgba_unmultiplied(0, 0, 0, 62),
                );
            }
            let root = degree.rem_euclid(d) == 0;
            if root {
                gp.vline(
                    x0,
                    geom.grid_top..=geom.grid.bottom(),
                    Stroke::new(1.0_f32, Color32::from_rgb(0x5a, 0x5a, 0x5a)),
                );
            } else {
                gp.vline(
                    x0,
                    geom.grid_top..=geom.grid.bottom(),
                    Stroke::new(1.0_f32, Color32::from_rgba_unmultiplied(255, 255, 255, 8)),
                );
            }
        }

        // Cursor row and playhead bands sit over the row bands, under notes.
        let band_rect = |row: usize| {
            let y0 = geom.row_y(row as f64).max(geom.grid_top);
            let y1 = (geom.row_y(row as f64) + row_h).min(geom.grid.bottom());
            Rect::from_min_max(
                egui::pos2(grid_left, y0),
                egui::pos2(rect.right(), y1),
            )
        };
        if cursor_row >= geom.first_row && cursor_row < geom.first_row + visible {
            let r = band_rect(cursor_row);
            p.rect_filled(
                r,
                CornerRadius::ZERO,
                with_alpha(pal().accent, 18),
            );
            p.hline(
                grid_left..=rect.right(),
                r.top(),
                Stroke::new(1.0_f32, with_alpha(pal().accent, 110)),
            );
        }
        if let Some(pr) = play_row {
            if pr >= geom.first_row && pr < geom.first_row + visible {
                let r = band_rect(pr);
                p.rect_filled(
                    r,
                    CornerRadius::ZERO,
                    with_alpha(pal().accent, 52),
                );
                p.hline(
                    grid_left..=rect.right(),
                    r.top(),
                    Stroke::new(1.0_f32, pal().accent),
                );
                p.hline(
                    grid_left..=rect.right(),
                    r.bottom() - 0.5,
                    Stroke::new(1.0_f32, pal().accent_line),
                );
            }
        }

        // Faint other tracks first, then the active track's bars on top.
        let draw_bar = |bar: &Bar, active_track: bool, selected: bool, painter: &egui::Painter| {
            let d = bar.degree;
            if d < geom.low || d >= geom.low + geom.span {
                return;
            }
            let x = geom.degree_x(d as f64);
            let y0 = geom.row_y(bar.start);
            let y1 = geom.row_y(bar.end);
            if y1 < geom.grid_top || y0 > geom.grid.bottom() {
                return;
            }
            let color = track_color(bar.track);
            let x0 = (x + 1.0).max(geom.grid_left);
            let w = (geom.pitch_w - 2.0).max(2.0);
            let r = Rect::from_min_size(
                egui::pos2(x0, y0 + 0.5),
                egui::vec2(w.min(rect.right() - x0).max(1.0), (y1 - y0 - 1.0).max(1.5)),
            );
            let fill = if active_track {
                Color32::from_rgba_unmultiplied(color.r(), color.g(), color.b(), 238)
            } else {
                Color32::from_rgba_unmultiplied(color.r(), color.g(), color.b(), 62)
            };
            painter.rect_filled(r, CornerRadius::same(3), fill);
            if active_track {
                painter.rect_stroke(
                    r,
                    CornerRadius::same(3),
                    Stroke::new(
                        1.0_f32,
                        Color32::from_rgba_unmultiplied(255, 255, 255, 44),
                    ),
                    StrokeKind::Inside,
                );
                if selected {
                    painter.rect_stroke(
                        r.expand(0.5),
                        CornerRadius::same(3),
                        Stroke::new(1.6_f32, pal().bright),
                        StrokeKind::Outside,
                    );
                }
                let compact = r.width() < 20.0;
                let need = if compact { 12.0 } else { 18.0 };
                if bar.start >= geom.first_row as f64 && r.height() >= 11.0 && r.width() >= need {
                    let edo = self.project.tuning_divisions().max(1.0).round() as i64;
                    let edo = edo.max(1);
                    let step = d.rem_euclid(edo);
                    let digits = (edo - 1).to_string().len();
                    let step_text = format!("{step:0digits$}");
                    let label = if compact {
                        step_text
                    } else {
                        roll_note_label(&self.project, d)
                    };
                    let size = if compact {
                        7.0
                    } else if r.width() >= 30.0 {
                        9.0
                    } else {
                        8.0
                    };
                    painter.with_clip_rect(geom.grid).text(
                        egui::pos2(r.center().x, r.top() + 2.0),
                        Align2::CENTER_TOP,
                        label,
                        mono(size),
                        INK,
                    );
                }
            }
        };
        for bar in bars.iter().filter(|b| b.track != active) {
            draw_bar(bar, false, false, &gp);
        }
        for bar in bars.iter().filter(|b| b.track == active) {
            let selected = self.roll.selected.contains(&(bar.track, bar.row, bar.degree));
            draw_bar(bar, true, selected, &gp);
        }

        // Frames: every active-track bar sounding on the cursor row, and the
        // bar under the pointer, outlined so the note the next edit touches is
        // unmistakable. Only an empty cell under the pointer gets the dashed
        // aim box.
        {
            let fp = gp.with_clip_rect(geom.grid);
            for bar in bars.iter().filter(|b| b.track == active) {
                let d = bar.degree;
                if d < geom.low || d >= geom.low + geom.span {
                    continue;
                }
                let x = geom.degree_x(d as f64);
                let y0 = geom.row_y(bar.start);
                let y1 = geom.row_y(bar.end);
                if y1 - y0 < 1.0 || x + geom.pitch_w < geom.grid_left {
                    continue;
                }
                let on_cursor =
                    bar.start <= cursor_row as f64 && (cursor_row as f64) < bar.end;
                let hovered = self.roll.hover.is_some_and(|(hr, hd)| {
                    hd == d && hr as f64 >= bar.start && (hr as f64) < bar.end
                });
                if !on_cursor && !hovered {
                    continue;
                }
                let bx = x.max(geom.grid_left) + 0.5;
                let bw = ((x + geom.pitch_w).min(rect.right()) - bx - 1.0).max(2.0);
                let r = Rect::from_min_size(
                    egui::pos2(bx, y0 + 0.5),
                    egui::vec2(bw, (y1 - y0 - 1.0).max(2.0)),
                );
                fp.rect_stroke(
                    r,
                    CornerRadius::same(3),
                    Stroke::new(if hovered { 2.0_f32 } else { 1.0_f32 }, pal().bright),
                    StrokeKind::Middle,
                );
            }
            if self.roll.drag.is_none() {
                if let Some((hrow, hdeg)) = self.roll.hover {
                    let over_bar = bars.iter().any(|b| {
                        b.track == active
                            && b.degree == hdeg
                            && hrow as f64 >= b.start
                            && (hrow as f64) < b.end
                    });
                    if !over_bar
                        && hdeg >= geom.low
                        && hdeg < geom.low + geom.span
                        && hrow >= geom.first_row
                    {
                        let x = geom.degree_x(hdeg as f64);
                        if x + geom.pitch_w > geom.grid_left && x < rect.right() {
                            let x0 = x.max(geom.grid_left);
                            let x1 = (x + geom.pitch_w).min(rect.right());
                            let y0 = geom.row_y(hrow as f64);
                            let r = Rect::from_min_max(
                                egui::pos2(x0, y0),
                                egui::pos2(x1, y0 + row_h),
                            );
                            dashed_rect_stroke(
                                &fp,
                                r,
                                Stroke::new(
                                    1.0_f32,
                                    with_alpha(pal().accent, 178),
                                ),
                            );
                        }
                    }
                }
            }
        }

        // Drag previews.
        if let Some(drag) = self.roll.drag.as_ref() {
            match drag {
                RollDrag::Draw {
                    track,
                    degree,
                    start,
                    end,
                    ..
                } => {
                    if *degree >= geom.low && *degree < geom.low + geom.span {
                        let x = geom.degree_x(*degree as f64);
                        let y0 = geom.row_y(*start);
                        let y1 = geom.row_y(*end);
                        let r = Rect::from_min_size(
                            egui::pos2((x + 1.0).max(geom.grid_left), y0 + 0.5),
                            egui::vec2((geom.pitch_w - 2.0).max(2.0), (y1 - y0 - 1.0).max(2.0)),
                        );
                        let c = track_color(*track);
                        gp.rect_filled(
                            r,
                            CornerRadius::same(3),
                            Color32::from_rgba_unmultiplied(c.r(), c.g(), c.b(), 150),
                        );
                        gp.rect_stroke(
                            r,
                            CornerRadius::same(3),
                            Stroke::new(1.2_f32, pal().bright),
                            StrokeKind::Inside,
                        );
                    }
                }
                RollDrag::Resize {
                    degree,
                    start,
                    end,
                    ..
                } => {
                    if *degree >= geom.low && *degree < geom.low + geom.span {
                        let x = geom.degree_x(*degree as f64);
                        let y0 = geom.row_y(*start);
                        let y1 = geom.row_y(*end);
                        let r = Rect::from_min_size(
                            egui::pos2((x + 1.0).max(geom.grid_left), y0 + 0.5),
                            egui::vec2((geom.pitch_w - 2.0).max(2.0), (y1 - y0 - 1.0).max(2.0)),
                        );
                        gp.rect_stroke(
                            r,
                            CornerRadius::same(3),
                            Stroke::new(1.6_f32, pal().bright),
                            StrokeKind::Inside,
                        );
                    }
                }
                RollDrag::Move {
                    from_row,
                    track,
                    to_row,
                    to_degree,
                    moved: true,
                    ..
                } => {
                    if *to_degree >= geom.low && *to_degree < geom.low + geom.span {
                        // The drop's length is the next event after the new row,
                        // skipping the old row when the moved voice was alone in
                        // its cell (that row stops being an event).
                        let all_rows = self.project.pattern_rows(pattern);
                        let alone = self
                            .project
                            .cell_notes(pattern, *from_row, *track)
                            .len()
                            == 1;
                        let skip = if alone { Some(*from_row) } else { None };
                        let mut end_row = all_rows;
                        for r in (*to_row + 1)..all_rows {
                            if Some(r) == skip {
                                continue;
                            }
                            if self.project.cell_note(pattern, r, *track).is_some() {
                                end_row = r;
                                break;
                            }
                        }
                        let x = geom.degree_x(*to_degree as f64);
                        let y0 = geom.row_y(*to_row as f64);
                        let y1 = geom.row_y(end_row as f64);
                        let r = Rect::from_min_size(
                            egui::pos2((x + 1.0).max(geom.grid_left), y0 + 0.5),
                            egui::vec2((geom.pitch_w - 2.0).max(2.0), (y1 - y0 - 1.0).max(2.0)),
                        );
                        gp.rect_filled(
                            r,
                            CornerRadius::same(3),
                            with_alpha(pal().accent, 95),
                        );
                        gp.rect_stroke(
                            r,
                            CornerRadius::same(3),
                            Stroke::new(1.4_f32, pal().bright),
                            StrokeKind::Inside,
                        );
                    }
                }
                RollDrag::Erase { .. } => {
                    if let Some(pp) = ptr {
                        if let (Some(row), Some(deg)) = (
                            geom.row_at(pp.y, rows),
                            geom.degree_at_x(pp.x),
                        ) {
                            let x0 = geom.degree_x(deg as f64);
                            let y0 = geom.row_y(row as f64);
                            let hit = bar_at_point(
                                &bars,
                                active,
                                deg,
                                geom.row_exact(pp.y, rows).unwrap_or(row as f64),
                            )
                            .is_some();
                            let stroke = if hit {
                                Color32::from_rgb(0xff, 0x7b, 0x6e)
                            } else {
                                Color32::from_rgba_unmultiplied(255, 255, 255, 70)
                            };
                            gp.rect_stroke(
                                Rect::from_min_size(
                                    egui::pos2(x0 + 0.5, y0 + 0.5),
                                    egui::vec2(geom.pitch_w - 1.0, row_h - 1.0),
                                ),
                                CornerRadius::ZERO,
                                Stroke::new(1.4_f32, stroke),
                                StrokeKind::Inside,
                            );
                        }
                    }
                }
                _ => {}
            }
        }

        // Scroll indicator at the right edge of the grid.
        if rows > visible && max_scroll > 0 {
            let track = Rect::from_min_max(
                egui::pos2(rect.right() - 5.0, geom.grid_top + 2.0),
                egui::pos2(rect.right() - 1.0, geom.grid.bottom() - 2.0),
            );
            let th = (track.height() * visible as f32 / rows as f32).max(14.0);
            let frac = self.roll.row_scroll as f32 / max_scroll as f32;
            let ty = track.top() + (track.height() - th) * frac.clamp(0.0, 1.0);
            gp.rect_filled(
                Rect::from_min_size(egui::pos2(track.left(), ty), egui::vec2(track.width(), th)),
                CornerRadius::same(2),
                with_alpha(pal().dim_2, 130),
            );
        }

        // Gutter: row numbers and the row's chord name.
        p.vline(
            grid_left - 1.0,
            rect.top()..=rect.bottom(),
            Stroke::new(1.0_f32, pal().roll_grid),
        );
        let num_font = mono((row_h * 0.72).clamp(8.0, 10.5));
        for row in geom.first_row..rows_end {
            let yc = geom.row_y(row as f64) + row_h * 0.5;
            if yc < geom.grid_top || yc > rect.bottom() {
                continue;
            }
            let active_row = row == cursor_row || play_row == Some(row);
            let num_color = if active_row {
                pal().accent
            } else if row % 4 == 0 {
                pal().text_2
            } else {
                pal().dim_2
            };
            p.text(
                egui::pos2(rect.left() + 34.0, yc),
                Align2::RIGHT_CENTER,
                format!("{row:>3}"),
                num_font.clone(),
                num_color,
            );
            let mut row_notes: Vec<f64> = Vec::new();
            for tr in 0..tracks {
                row_notes.extend(self.project.cell_notes(pattern, row, tr));
            }
            if let Some((name, exact)) = row_chord_label(&self.project, &row_notes) {
                let label = if exact {
                    name
                } else {
                    format!("≈{name}")
                };
                let chord_rect = Rect::from_min_max(
                    egui::pos2(rect.left() + 38.0, yc - row_h * 0.5),
                    egui::pos2(grid_left - 3.0, yc + row_h * 0.5),
                );
                let mut color = pal().accent;
                if !exact {
                    color = color.gamma_multiply(0.64);
                }
                p.with_clip_rect(chord_rect).text(
                    egui::pos2(rect.left() + 38.0, yc),
                    Align2::LEFT_CENTER,
                    label,
                    mono(8.5),
                    color,
                );
            }
        }

        // Track chips across the top.
        p.rect_filled(
            Rect::from_min_max(
                egui::pos2(rect.left(), rect.top()),
                egui::pos2(rect.right(), rect.top() + CHIP_H),
            ),
            CornerRadius::ZERO,
            pal().roll_row16,
        );
        p.hline(
            rect.left()..=rect.right(),
            rect.top() + CHIP_H - 1.0,
            Stroke::new(1.0_f32, pal().roll_grid),
        );
        for (tr, r) in chip_rects(rect, tracks) {
            let on = tr == active;
            let track_json = &self.project.json["tracks"][tr];
            let muted = jbool(track_json, "mute", false) || jnum(track_json, "gain", 1.0) <= 0.001;
            let solo = jbool(track_json, "solo", false);
            p.rect_filled(
                r,
                CornerRadius::same(4),
                if on { pal().accent_bg } else { pal().panel_2 },
            );
            if !on {
                p.rect_stroke(
                    r,
                    CornerRadius::same(4),
                    Stroke::new(1.0_f32, pal().line),
                    StrokeKind::Inside,
                );
            }
            let label = if r.width() > 54.0 {
                let name = self.project.track_name(tr);
                let max_chars = ((r.width() - 14.0) / 7.0).max(3.0) as usize;
                format!("{:02} {}", tr + 1, truncate(&name, max_chars))
            } else {
                format!("{:02}", tr + 1)
            };
            let mut text_color = if on { pal().bright } else { pal().dim };
            if muted {
                text_color = text_color.gamma_multiply(0.6);
            }
            p.with_clip_rect(r.shrink(4.0)).text(
                egui::pos2(r.left() + 6.0, r.center().y),
                Align2::LEFT_CENTER,
                label,
                mono(10.0),
                text_color,
            );
            if r.width() > 70.0 {
                if solo {
                    p.text(
                        egui::pos2(r.right() - 6.0, r.center().y),
                        Align2::RIGHT_CENTER,
                        "S",
                        mono(8.0),
                        if on { pal().bright } else { pal().cyan },
                    );
                } else if muted {
                    p.text(
                        egui::pos2(r.right() - 6.0, r.center().y),
                        Align2::RIGHT_CENTER,
                        "M",
                        mono(8.0),
                        if on { pal().bright } else { pal().accent },
                    );
                }
            }
        }

        // Keyboard strip. Every degree is an ivory key first; a dark degree is
        // a shorter black key laid on top, inset so the ivory still shows.
        let kb = Rect::from_min_max(
            egui::pos2(grid_left, rect.top() + CHIP_H),
            egui::pos2(rect.right(), grid_top),
        );
        p.rect_filled(kb, CornerRadius::ZERO, pal().roll_row16);
        let kp = ui.painter_at(kb);
        for i in 0..geom.span {
            let degree = geom.low + i;
            let x0 = grid_left + i as f32 * geom.pitch_w;
            if x0 >= rect.right() {
                break;
            }
            let bw = geom.pitch_w.min(rect.right() - x0).max(1.0);
            let dark = is_dark_degree(&self.project, degree);
            let root = degree.rem_euclid(d) == 0;
            let key_rect = Rect::from_min_size(egui::pos2(x0, kb.top()), egui::vec2(bw, KEY_H));
            kp.rect_filled(key_rect, CornerRadius::ZERO, IVORY);
            let hovered_key = ptr.is_some_and(|pp| {
                pp.y >= kb.top() && pp.y < kb.bottom() && pp.x >= x0 && pp.x < x0 + bw
            });
            if hovered_key {
                kp.rect_filled(
                    key_rect,
                    CornerRadius::ZERO,
                    with_alpha(pal().accent, 34),
                );
            }
            if dark {
                let inset = (geom.pitch_w * 0.1).clamp(1.0, 2.5);
                let kw = (bw - inset * 2.0).max(2.0);
                let kr = Rect::from_min_size(
                    egui::pos2(x0 + inset, kb.top()),
                    egui::vec2(kw, KEY_H * 0.64),
                );
                kp.rect_filled(kr, CornerRadius::same(2), EBONY);
                kp.hline(
                    kr.left()..=kr.right(),
                    kr.top(),
                    Stroke::new(1.0_f32, Color32::from_rgba_unmultiplied(255, 255, 255, 32)),
                );
                kp.hline(
                    kr.left()..=kr.right(),
                    kr.bottom(),
                    Stroke::new(1.0_f32, Color32::from_rgba_unmultiplied(0, 0, 0, 120)),
                );
            }
            kp.vline(
                x0,
                kb.top()..=kb.bottom(),
                Stroke::new(1.0_f32, Color32::from_rgba_unmultiplied(0, 0, 0, 85)),
            );
            if root {
                kp.rect_filled(
                    Rect::from_min_size(
                        egui::pos2(x0, kb.bottom() - 3.0),
                        egui::vec2((bw - 1.0).max(1.0), 3.0),
                    ),
                    CornerRadius::ZERO,
                    Color32::from_rgb(0x2c, 0x2c, 0x30),
                );
            }
            let compact = geom.pitch_w < 20.0;
            if compact && geom.pitch_w < 11.0 {
                continue;
            }
            let named = d == 12 && (self.project.degrees_per_octave() - 12.0).abs() < 1e-6;
            let step = degree.rem_euclid(d);
            let digits = (d - 1).to_string().len();
            let step_text = format!("{step:0digits$}");
            let label = if compact {
                step_text
            } else if named || root {
                roll_note_label(&self.project, degree)
            } else {
                step_text
            };
            let size = if compact {
                (geom.pitch_w * 0.55).clamp(6.0, 8.0)
            } else if geom.pitch_w >= 30.0 {
                9.0
            } else {
                8.0
            };
            let color = if dark {
                Color32::from_rgb(0xd8, 0xd3, 0xc8)
            } else if root {
                Color32::from_rgb(0x11, 0x11, 0x14)
            } else {
                Color32::from_rgb(0x45, 0x44, 0x3f)
            };
            let ty = kb.top()
                + if dark {
                    KEY_H * 0.64 - 7.0
                } else {
                    KEY_H - 8.0
                };
            let col_rect = Rect::from_min_size(egui::pos2(x0, kb.top()), egui::vec2(bw, KEY_H));
            kp.with_clip_rect(col_rect).text(
                egui::pos2(x0 + bw * 0.5, ty),
                Align2::CENTER_CENTER,
                label,
                mono(size),
                color,
            );
        }
        p.hline(
            grid_left..=rect.right(),
            grid_top - 1.0,
            Stroke::new(1.0_f32, pal().roll_grid),
        );

        // Top-left corner: hovered pitch, or the pattern/track readout.
        let corner = Rect::from_min_max(
            egui::pos2(rect.left(), rect.top() + CHIP_H),
            egui::pos2(grid_left - 1.0, grid_top),
        );
        p.rect_filled(corner, CornerRadius::ZERO, pal().roll_row16);
        p.hline(
            corner.left()..=corner.right(),
            corner.top(),
            Stroke::new(1.0_f32, pal().roll_grid),
        );
        p.vline(
            grid_left - 1.0,
            corner.top()..=corner.bottom(),
            Stroke::new(1.0_f32, pal().roll_grid),
        );
        if let Some((hrow, hdeg)) = self.roll.hover {
            p.text(
                egui::pos2(rect.left() + 7.0, corner.top() + 11.0),
                Align2::LEFT_CENTER,
                roll_note_label(&self.project, hdeg),
                mono(10.5),
                pal().bright,
            );
            let cents = self.project.degree_to_cents(hdeg as f64);
            p.text(
                egui::pos2(rect.left() + 7.0, corner.top() + 24.0),
                Align2::LEFT_CENTER,
                format!(
                    "row {hrow} · {}{:.0}¢",
                    if cents >= 0.0 { "+" } else { "−" },
                    cents.abs()
                ),
                mono(7.5),
                pal().dim,
            );
        } else {
            p.text(
                egui::pos2(rect.left() + 7.0, corner.top() + 10.0),
                Align2::LEFT_CENTER,
                "ROLL",
                mono(9.0),
                pal().accent,
            );
            p.text(
                egui::pos2(rect.left() + 7.0, corner.top() + 23.0),
                Align2::LEFT_CENTER,
                truncate(
                    &format!("{:02} {}", active + 1, self.project.pattern_name(pattern)),
                    11,
                ),
                mono(7.5),
                pal().dim,
            );
        }

        // Outer border.
        p.rect_stroke(
            rect,
            CornerRadius::same(6),
            Stroke::new(1.0_f32, pal().line),
            StrokeKind::Inside,
        );

        // Hover cursor feedback.
        if resp.hovered() && self.roll.drag.is_none() {
            if let Some(pp) = ptr {
                let icon = if pp.y < rect.top() + CHIP_H {
                    CursorIcon::PointingHand
                } else if pp.y < grid_top {
                    if pp.x >= grid_left {
                        CursorIcon::PointingHand
                    } else {
                        CursorIcon::Default
                    }
                } else if pp.x < grid_left {
                    CursorIcon::PointingHand
                } else if let (Some(row_ex), Some(deg)) = (
                    geom.row_exact(pp.y, rows),
                    geom.degree_at_x(pp.x),
                ) {
                    if edge_bar_at(&bars, active, deg, row_ex, geom.row_h).is_some() {
                        CursorIcon::ResizeVertical
                    } else if bar_at_point(&bars, active, deg, row_ex).is_some() {
                        CursorIcon::Grab
                    } else {
                        CursorIcon::Crosshair
                    }
                } else {
                    CursorIcon::Default
                };
                ui.ctx().set_cursor_icon(icon);
            }
        } else if let Some(drag) = self.roll.drag.as_ref() {
            let icon = match drag {
                RollDrag::Resize { .. } => CursorIcon::ResizeVertical,
                RollDrag::Move { .. } => CursorIcon::Grabbing,
                RollDrag::Draw { .. } => CursorIcon::Crosshair,
                RollDrag::Erase { .. } => CursorIcon::NotAllowed,
            };
            ui.ctx().set_cursor_icon(icon);
        }

        if want_repaint {
            ui.ctx().request_repaint();
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use serde_json::json;

    fn project_with_tuning(divisions: f64, period: f64) -> Project {
        Project {
            json: json!({
                "tuning": {
                    "name": "test",
                    "divisions": divisions,
                    "periodCents": period,
                    "rootHz": 16.351597831287414,
                    "steps": null
                }
            }),
        }
    }

    #[test]
    fn dark_keys_follow_the_web_roll_rule() {
        let edo12 = project_with_tuning(12.0, 1200.0);
        let dark12: Vec<i64> = (0..12).filter(|d| is_dark_degree(&edo12, *d)).collect();
        assert_eq!(dark12, vec![1, 3, 6, 8, 10]);
        let edo31 = project_with_tuning(31.0, 1200.0);
        let dark31: Vec<i64> = (0..31).filter(|d| is_dark_degree(&edo31, *d)).collect();
        assert_eq!(dark31, vec![3, 8, 15, 21, 26]);
    }

    #[test]
    fn row_chords_match_the_web_roll() {
        let edo12 = project_with_tuning(12.0, 1200.0);
        assert_eq!(
            row_chord_label(&edo12, &[48.0, 52.0, 55.0]),
            Some(("maj".to_string(), true))
        );
        // First inversion: E above C reads as a major triad, not a new shape.
        assert_eq!(
            row_chord_label(&edo12, &[52.0, 55.0, 60.0]),
            Some(("maj".to_string(), true))
        );
        assert_eq!(
            row_chord_label(&edo12, &[48.0, 51.0, 55.0]),
            Some(("min".to_string(), true))
        );
        assert_eq!(
            row_chord_label(&edo12, &[48.0, 52.0, 55.0, 59.0]),
            Some(("maj7".to_string(), true))
        );
        // A ninth reads as add9, not as the triad it contains.
        assert_eq!(
            row_chord_label(&edo12, &[48.0, 52.0, 55.0, 62.0]),
            Some(("add9".to_string(), true))
        );
        assert_eq!(row_chord_label(&edo12, &[48.0, 50.0]), None);
        let edo31 = project_with_tuning(31.0, 1200.0);
        assert_eq!(
            row_chord_label(&edo31, &[0.0, 10.0, 18.0]),
            Some(("maj".to_string(), true))
        );
    }
}
