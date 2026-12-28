//! Vertical piano scroll: time runs down, tuning runs across.
//!
//! This is the native port of the HTML `src/pianoroll.ts`: the same row bands,
//! keyboard strip, track chips, gutter chord names and gestures (draw with a
//! gate drag, move bars, resize either time edge, Option-click to add an
//! attack, Shift-click or right-drag to erase, Cmd-click selection, Shift-wheel pitch,
//! Cmd-wheel zoom). Editing goes through the shared model helpers in
//! `model.rs` so the roll, tracker and scheduler read timing the same way.

use super::chordwheel::row_chord_label;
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
        /// Source bar length in rows, kept when the drop lands on a fresh cell.
        length: f64,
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
        /// Cell where the press already ran the eraser; do not run it again
        /// there while the pointer is held still or jitters in the same cell.
        anchor: (usize, i64),
    },
    Scroll {
        anchor_y: f32,
        start_scroll: i64,
        travel: f32,
        max_scroll: i64,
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
            last_active: None,
            #[cfg(test)]
            last_rect: None,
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

/// Persistent state of the vertical piano scroll.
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
    /// Active track the current selection and gesture belong to.
    last_active: Option<usize>,
    /// Canvas rect from the last frame, for headless pointer tests.
    #[cfg(test)]
    last_rect: Option<Rect>,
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

#[derive(Clone, Copy)]
struct ScrollGeom {
    track: Rect,
    thumb: Rect,
    thumb_h: f32,
    travel: f32,
    max_scroll: i64,
}

/// The scroll track and thumb shared by painting, hit tests and dragging.
fn scroll_geom(
    rect: Rect,
    grid_top: f32,
    rows: usize,
    visible: usize,
    row_scroll: i64,
) -> Option<ScrollGeom> {
    if rows <= visible {
        return None;
    }
    let max_scroll = rows.saturating_sub(visible) as i64;
    if max_scroll <= 0 {
        return None;
    }
    let top = grid_top + 3.0;
    let track_h = rect.bottom() - 3.0 - top;
    if track_h <= 0.0 {
        return None;
    }
    let track = Rect::from_min_max(
        egui::pos2(rect.right() - 3.0, top),
        egui::pos2(rect.right() - 1.0, top + track_h),
    );
    let th = ((track_h * visible as f32 / rows as f32).round())
        .max(12.0)
        .min(track_h);
    let travel = (track_h - th).max(0.0);
    let frac = row_scroll.clamp(0, max_scroll) as f32 / max_scroll as f32;
    let ty = top + (travel * frac).round();
    let thumb = Rect::from_min_size(
        egui::pos2(track.left(), ty),
        egui::vec2(track.width(), th),
    );
    Some(ScrollGeom {
        track,
        thumb,
        thumb_h: th,
        travel,
        max_scroll,
    })
}

/// First row for a scrollbar drag that has moved `delta_y` pixels from the
/// press. Distance from the press, not the rounded thumb position, keeps a
/// plain press on the thumb on the same row even on very tall patterns.
fn drag_scroll_row(start_scroll: i64, delta_y: f32, travel: f32, max_scroll: i64) -> i64 {
    if travel <= 0.0 || max_scroll <= 0 {
        return 0;
    }
    // JS Math.round rounds half toward +infinity, so mirror that here.
    let steps = ((delta_y / travel) * max_scroll as f32 + 0.5).floor();
    (start_scroll as f32 + steps).clamp(0.0, max_scroll as f32) as i64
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

    /// True while a roll drag gesture is in progress.
    pub(crate) fn roll_dragging(&self) -> bool {
        self.roll.drag.is_some()
    }

    /// Status line for the track the roll edits.
    pub(crate) fn roll_editing_status(&mut self, track: usize) {
        self.status = format!(
            "Editing {:02} {} · piano scroll",
            track + 1,
            self.project.track_name(track)
        );
    }

    /// Leaving the Roll tab stops its preview and drops a selection or half drag.
    pub(crate) fn sync_roll_with_tab(&mut self) {
        if self.tab != Tab::Roll {
            let had_selection = self.roll.has_selection();
            let had_drag = self.roll.drag.is_some();
            self.stop_roll_audition();
            self.roll.clear_transient();
            if had_selection {
                self.status = "Selection cleared".into();
            } else if had_drag {
                self.status = "Piano scroll gesture cancelled".into();
            }
        }
    }

    /// A new pattern re-anchors the pitch window and drops the selection and
    /// drag, as the HTML roll clears them when the pattern changes. Run this
    /// before key handling so Delete cannot touch notes of the new pattern at
    /// the old selection's coordinates.
    pub(crate) fn sync_roll_pattern(&mut self) {
        let pattern = self.pattern;
        if self.roll.last_pattern == Some(pattern) {
            return;
        }
        let previous = self.roll.last_pattern;
        let had_selection = self.roll.has_selection();
        let had_drag = self.roll.drag.is_some();
        self.roll.last_pattern = Some(pattern);
        self.roll.clear_transient();
        self.roll.focus_key = None;
        self.roll.focus_notes.clear();
        self.roll.row_scroll = 0;
        self.roll.anchor_next = true;
        if previous.is_some() {
            if had_selection {
                self.status = "Selection cleared".into();
            } else if had_drag {
                self.status = "Piano scroll gesture cancelled".into();
            }
        }
    }

    /// Playback follow moved to another order slot: switch the edited pattern,
    /// move the cursor to the playing row and drop the old roll selection.
    pub(crate) fn follow_switch_pattern(&mut self, pattern: usize, order_index: usize, row: usize) {
        if pattern >= self.project.pattern_count() || pattern == self.pattern {
            return;
        }
        self.pattern = pattern;
        self.selected_order = order_index;
        if row < self.project.pattern_rows(pattern) {
            self.cursor_row = row;
        }
        self.reset_anchor();
        self.sync_roll_pattern();
    }

    /// Erase one whole cell from the keyboard cursor, holding the note before it
    /// at its current end and skipping empty cells without an undo step.
    pub(crate) fn roll_erase_cell(&mut self, row: usize, track: usize) {
        let pat = self.pattern;
        let Some(cell) = self.project.cell_value(pat, row, track) else {
            return;
        };
        let has_note = cell.get("note").is_some_and(|v| !v.is_null());
        let has_chord = cell
            .get("chord")
            .and_then(|v| v.as_array())
            .is_some_and(|a| !a.is_empty());
        let has_timing = ["at", "len", "dup"]
            .iter()
            .any(|k| cell.get(*k).is_some_and(|v| !v.is_null()));
        if !(has_note || has_chord || has_timing) {
            return;
        }
        let notes: Vec<(usize, usize, f64)> = self
            .project
            .cell_notes(pat, row, track)
            .into_iter()
            .map(|d| (row, track, d))
            .collect();
        let holds = self.project.erase_holds(pat, &notes);
        self.push_undo();
        let old = self.apply_gate_holds(&holds);
        if self.project.remove_note_at(pat, row, track, None) {
            self.dirty = true;
            self.roll.focus_key = None;
            self.status = format!("Erased the cell at row {row} — ⌘Z to undo");
        } else {
            self.restore_gate_holds(&old);
            self.undo.pop();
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
        let holds = self.project.erase_holds(pat, &notes);
        self.push_undo();
        let old = self.apply_gate_holds(&holds);
        let n = self.project.remove_notes_at(pat, &notes);
        if n > 0 {
            self.dirty = true;
            self.roll.focus_key = None;
            self.status = format!(
                "Erased {n} selected note{} — ⌘Z to undo",
                if n == 1 { "" } else { "s" }
            );
        } else {
            self.restore_gate_holds(&old);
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

    /// Pin the neighbour gates an edit computed, remembering the old values so
    /// a refused edit can put them back before its undo step is dropped.
    fn apply_gate_holds(&mut self, holds: &[(usize, usize, i64)]) -> Vec<(usize, usize, Option<i64>)> {
        let pat = self.pattern;
        let mut old = Vec::with_capacity(holds.len());
        for &(row, track, len) in holds {
            let before = self.project.cell_len_ticks(pat, row, track);
            self.project.set_cell_len_raw(pat, row, track, Some(len));
            old.push((row, track, before));
        }
        old
    }

    fn restore_gate_holds(&mut self, old: &[(usize, usize, Option<i64>)]) {
        let pat = self.pattern;
        for &(row, track, before) in old.iter().rev() {
            self.project.set_cell_len_raw(pat, row, track, before);
        }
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
        // A chord cell shares one gate across its voices. Attacking one voice
        // keeps the whole chord bar at its current end so the other voices do
        // not shorten; a single-note bar trims its explicit gate as before.
        let chord = self.project.cell_notes(pat, bar_row, track).len() > 1;
        let gate = if chord {
            self.project
                .bar_hold(pat, track, bar_row)
                .map(|len| (bar_row, len))
        } else {
            self.project.retrigger_gate(pat, track, bar_row, row)
        };
        // A new event at the attack row also changes the next-event boundary
        // for any unclicked note between the bar and the attack. Pin the last
        // such note at its current end too. An attack that adds a voice to an
        // existing chord cell does not change the event boundary.
        let extra = if existing.is_empty() {
            self.project
                .gate_before_row(pat, track, row, Some(bar_row))
                .filter(|(hold_row, _)| *hold_row > bar_row)
        } else {
            None
        };
        let mut holds: Vec<(usize, usize, i64)> = Vec::new();
        for (hold_row, len) in [gate, extra].into_iter().flatten() {
            if !holds.iter().any(|(r, _, _)| *r == hold_row) {
                holds.push((hold_row, track, len));
            }
        }
        let held = (chord && gate.is_some()) || extra.is_some();
        self.push_undo();
        let old = self.apply_gate_holds(&holds);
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
            self.roll_announce_added(
                row,
                track,
                degree,
                notes_before,
                voices_before,
                held,
                None,
            );
        } else {
            self.restore_gate_holds(&old);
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
        degree: Option<i64>,
        row_exact: f64,
        row_h: f32,
        done: &mut HashSet<(usize, usize, i64)>,
        undo_pushed: &mut bool,
        changed: &mut bool,
    ) {
        let pat = self.pattern;
        // A pointer outside the pitch columns still clears a gate on the row
        // under it, as in the web roll.
        let hit = degree.and_then(|degree| {
            bar_at_point(bars, track, degree, row_exact).or_else(|| {
                edge_bar_at(bars, track, degree, row_exact, row_h).map(|(bar, _)| bar)
            })
        });
        if let Some(bar) = hit {
            let key = (bar.track, bar.row, bar.degree);
            if done.contains(&key) {
                return;
            }
            let holds = self
                .project
                .erase_holds(pat, &[(bar.row, bar.track, bar.degree as f64)]);
            if !*undo_pushed {
                self.push_undo();
                *undo_pushed = true;
            }
            let old = self.apply_gate_holds(&holds);
            if self
                .project
                .detach_note(pat, bar.row, bar.track, bar.degree as f64)
            {
                done.insert(key);
                self.dirty = true;
                *changed = true;
            } else {
                self.restore_gate_holds(&old);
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
                    self.status = format!("Erased the gate at row {row} — ⌘Z to undo");
                }
            }
        }
    }

    // ------------------------------------------------------------ roll view

    pub(super) fn roll_view(&mut self, ui: &mut egui::Ui) {
        if self.project.pattern_count() == 0 {
            card(ui, |ui| {
                empty_state(ui, "No pattern", "Create a pattern to open the piano scroll.");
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

        let mut active = self.cursor_track.min(tracks - 1);
        let mut cursor_row = self.cursor_row.min(rows - 1);
        self.cursor_track = active;
        self.cursor_row = cursor_row;
        // A selection and gesture belong to one track. Changing the active
        // track other than through the chip clears both, so Delete cannot edit
        // an old track's notes while it is shown as context only.
        if self.roll.last_active != Some(active) {
            let previous = self.roll.last_active;
            let had_transient = self.roll.has_selection() || self.roll.drag.is_some();
            self.roll.last_active = Some(active);
            self.roll.clear_transient();
            if previous.is_some() && had_transient {
                self.roll_editing_status(active);
            }
        }
        let note_total = self.pattern_notes(pattern, None).len();

        // Slim header: zoom, count and the gesture reminder.
        ui.horizontal(|ui| {
            ui.spacing_mut().item_spacing.x = 6.0;
            ui.label(RichText::new("VERTICAL SCROLL").size(9.5).strong().color(pal().dim))
                .on_hover_text(
                    "Time runs down · tuning runs across\nClick writes · drag sets gate · drag bar moves · edges resize · ⌥click attack · ⇧-click/right-drag erases · ⌘click selects",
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
        #[cfg(test)]
        {
            self.roll.last_rect = Some(rect);
        }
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
                let had_selection = self.roll.has_selection();
                let had_drag = self.roll.drag.is_some();
                self.roll.clear_transient();
                self.roll.focus_key = None;
                self.roll.focus_notes.clear();
                if had_selection {
                    self.status = "Selection cleared".into();
                } else if had_drag {
                    self.status = "Piano scroll gesture cancelled".into();
                }
                let step = self.project.tuning_divisions().max(1.0).round() as i64;
                let step = step.max(1);
                self.roll.low = ((self.roll.low as f64 / step as f64).round() as i64 * step).max(0);
                self.roll.anchor_next = true;
            }
        }

        self.sync_roll_pattern();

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
        // Playback follow and cursor focus must not move the grid under a
        // press or drag: the pointer would grab a different row or pitch than
        // the one that was drawn when the button went down.
        let freeze_follow = self.roll.drag.is_some()
            || ui.input(|i| {
                i.pointer.button_pressed(PointerButton::Primary)
                    || i.pointer.button_pressed(PointerButton::Secondary)
            });
        if moved_focus && !freeze_follow {
            let notes = self.project.cell_notes(pattern, cursor_row, active);
            if !notes.is_empty() {
                self.roll_ensure_pitch_visible(&notes);
            } else if anchor {
                let octaves_in_span = (self.roll.span / d).max(1);
                let oct = self.octave.max(0) as i64;
                self.roll.low = ((oct - (octaves_in_span - 1) / 2) * d).max(0);
            }
            self.roll.focus_key = Some(key);
            self.roll.focus_notes = notes_str;
        }
        if !freeze_follow {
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
        }

        // Pointer and modifier state for this frame.
        let ptr = ui.input(|i| i.pointer.interact_pos());
        let primary_pressed = ui.input(|i| i.pointer.button_pressed(PointerButton::Primary));
        let secondary_pressed = ui.input(|i| i.pointer.button_pressed(PointerButton::Secondary));
        let primary_down = ui.input(|i| i.pointer.button_down(PointerButton::Primary));
        let secondary_down = ui.input(|i| i.pointer.button_down(PointerButton::Secondary));
        let primary_released = ui.input(|i| i.pointer.button_released(PointerButton::Primary));
        let secondary_released = ui.input(|i| i.pointer.button_released(PointerButton::Secondary));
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

        let over_scrollbar = ptr.is_some_and(|p| {
            p.x >= rect.right() - 7.0
                && scroll_geom(rect, grid_top, rows, visible, self.roll.row_scroll)
                    .is_some_and(|sg| p.y >= sg.track.top() && p.y <= sg.track.bottom())
        });

        // Hover readout (only inside the note grid).
        if let Some(pp) = ptr.filter(|_| !over_scrollbar) {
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
        // The scroll indicator is a control, not a pitch column: press or drag
        // it to move the window instead of writing a note underneath it.
        if self.roll.drag.is_none() && on_canvas && primary_pressed && over_scrollbar {
            if let (Some(pp), Some(sg)) = (
                ptr,
                scroll_geom(rect, grid_top, rows, visible, self.roll.row_scroll),
            ) {
                let on_thumb = pp.y >= sg.thumb.top() && pp.y <= sg.thumb.bottom();
                // A thumb press keeps the current row. A press on the track
                // jumps so the thumb centres under the pointer; the drag then
                // moves by delta from the press.
                let mut start_scroll = self.roll.row_scroll;
                if !on_thumb && sg.travel > 0.0 {
                    let thumb_top = (pp.y - sg.thumb_h * 0.5)
                        .clamp(sg.track.top(), sg.track.top() + sg.travel);
                    start_scroll = ((((thumb_top - sg.track.top()) / sg.travel)
                        * sg.max_scroll as f32)
                        .round() as i64)
                        .clamp(0, sg.max_scroll);
                }
                self.roll.row_scroll = start_scroll;
                self.roll.hover = None;
                self.roll.drag = Some(RollDrag::Scroll {
                    anchor_y: pp.y,
                    start_scroll,
                    travel: sg.travel,
                    max_scroll: sg.max_scroll,
                });
                want_repaint = true;
            }
        }
        if self.roll.drag.is_none() && on_canvas && !over_scrollbar {
            let pp = ptr.unwrap();
            if pp.y < rect.top() + CHIP_H {
                if primary_pressed {
                    let chips = chip_rects(rect, tracks);
                    if let Some((tr, _)) = chips.iter().find(|(_, r)| r.contains(pp)) {
                        if *tr != self.cursor_track {
                            let field = self.edit_field;
                            self.select_track(*tr, field);
                        }
                        active = self.cursor_track.min(tracks - 1);
                        self.roll.selected.clear();
                        self.roll.focus_key = None;
                        self.roll_editing_status(*tr);
                        want_repaint = true;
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
                        // Keep painting so the audition timer stops the note
                        // even when no other input wakes the window.
                        want_repaint = true;
                    }
                }
            } else if pp.x < grid_left {
                if primary_pressed {
                    if let Some(row) = geom.row_at(pp.y, rows) {
                        self.cursor_row = row;
                        cursor_row = row;
                        self.cursor_track = active;
                        self.hex_first = false;
                        self.scroll_cursor = false;
                        self.roll.focus_key = None;
                        want_repaint = true;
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
                        Some(deg),
                        row_exact,
                        geom.row_h,
                        &mut done,
                        &mut undo_pushed,
                        &mut changed,
                    );
                    self.roll.drag = Some(RollDrag::Erase {
                        done,
                        undo_pushed,
                        changed,
                        anchor: (row, deg),
                    });
                    if changed {
                        chart_changed = true;
                    }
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
                                length: (bar.end - bar.start).max(1.0 / speed.max(1.0)),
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
                            // Outside the grid the pointer makes no drop, so the
                            // preview holds its last cell, as in the web roll.
                            if let (Some(deg), Some(row)) =
                                (geom.degree_at_x(pp.x), geom.row_at(pp.y, rows))
                            {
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
                                if *edge == TimeEdge::End {
                                    // Snap the length itself to whole ticks from
                                    // the bar's start and clamp it at the
                                    // pattern end, matching the drawn gate and
                                    // the value the commit below writes.
                                    let next_end = drawn_end(*start, exact, speed, rows);
                                    if (next_end - *end).abs() > 0.001 {
                                        *end = next_end;
                                        *moved = true;
                                    }
                                } else {
                                    let snapped = (exact * speed).round() / speed;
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
                RollDrag::Scroll {
                    anchor_y,
                    start_scroll,
                    travel,
                    max_scroll,
                } => {
                    if let Some(pp) = ptr {
                        let row =
                            drag_scroll_row(*start_scroll, pp.y - *anchor_y, *travel, *max_scroll);
                        if row != self.roll.row_scroll {
                            self.roll.row_scroll = row;
                            want_repaint = true;
                        }
                    }
                }
                RollDrag::Erase { anchor, .. } => {
                    if (primary_down || secondary_down) && ptr.is_some() {
                        let pp = ptr.unwrap();
                        if let (Some(row), Some(deg)) =
                            (geom.row_at(pp.y, rows), geom.degree_at_x(pp.x))
                        {
                            if (row, deg) != *anchor {
                                let row_exact = geom.row_exact(pp.y, rows).unwrap_or(row as f64);
                                erase_done = Some((row, deg, row_exact));
                            }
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
                    ..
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
                        Some(deg),
                        row_exact,
                        geom.row_h,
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

            // Follow the button that started the gesture: a stray press of
            // the other mouse button must not drop the drag, as in the web roll.
            let released = match drag {
                RollDrag::Erase { .. } => secondary_released || !secondary_down,
                _ => primary_released || !primary_down,
            };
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
                        anchor,
                        moved,
                        ..
                    } => {
                        if moved && to_row == from_row && to_degree == degree {
                            // The drag came back to its own cell: no edit, but
                            // give the same click feedback as a still press.
                            let click_row = geom.row_at(anchor.y, rows).unwrap_or(from_row);
                            self.cursor_row = click_row;
                            self.cursor_track = track;
                            self.scroll_cursor = false;
                            self.roll.focus_key = None;
                            self.status = format!(
                                "{} at row {from_row} — drag moves · ⌥-click adds an attack",
                                roll_note_label(&self.project, degree)
                            );
                        } else if moved {
                            let target = self.project.cell_notes(pattern, to_row, track);
                            let already_there = target
                                .iter()
                                .any(|n| (*n - to_degree as f64).abs() < 0.5);
                            let hidden: Vec<f64> = target
                                .iter()
                                .copied()
                                .filter(|n| {
                                    let d = n.round() as i64;
                                    d < self.roll.low || d >= self.roll.low + self.roll.span
                                })
                                .collect();
                            let replaces = !target.is_empty()
                                && !target
                                    .iter()
                                    .any(|n| (*n - to_degree as f64).abs() < 0.5)
                                && target.len() >= self.project.track_voices(track);
                            if replaces && !hidden.is_empty() {
                                self.roll_ensure_pitch_visible(&hidden);
                                let labels: Vec<String> = hidden
                                    .iter()
                                    .map(|n| roll_note_label(&self.project, n.round() as i64))
                                    .collect();
                                self.status = format!(
                                    "A note at the drop is outside the window — showing {}",
                                    labels.join(", ")
                                );
                            } else {
                                let holds = self.project.move_holds(
                                    pattern,
                                    from_row,
                                    track,
                                    degree as f64,
                                    to_row,
                                    track,
                                    to_degree as f64,
                                );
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
                                    // Pins go on after the move so a synthetic
                                    // gate on a remaining chord is not copied
                                    // to the moved voice's empty cell.
                                    let _ = self.apply_gate_holds(&holds);
                                    self.dirty = true;
                                    self.cursor_row = to_row;
                                    self.cursor_track = track;
                                    self.roll.focus_key = None;
                                    self.status = if already_there {
                                        format!(
                                            "{} was already at row {to_row} — removed the duplicate at row {from_row} — ⌘Z to undo",
                                            roll_note_label(&self.project, degree)
                                        )
                                    } else {
                                        format!(
                                            "Moved {} → {} at row {to_row} — ⌘Z to undo",
                                            roll_note_label(&self.project, degree),
                                            roll_note_label(&self.project, to_degree)
                                        )
                                    };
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
                        anchor_y,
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
                                let holds = if edge == TimeEdge::Start {
                                    self.project.start_resize_holds(pattern, row, track, to_row)
                                } else {
                                    Vec::new()
                                };
                                self.push_undo();
                                if self.project.set_timing(
                                    pattern,
                                    row,
                                    track,
                                    at,
                                    Some(len),
                                    Some(to_row),
                                ) {
                                    let _ = self.apply_gate_holds(&holds);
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
                        } else {
                            // A click on a handle is still a click on the bar: it
                            // auditions, places the cursor and says what the bar is.
                            let click_row = geom.row_at(anchor_y, rows).unwrap_or(row);
                            self.cursor_row = click_row;
                            self.cursor_track = track;
                            self.scroll_cursor = false;
                            self.roll.focus_key = None;
                            self.roll_audition(degree);
                            self.status = format!(
                                "{} at row {row} — drag moves · ⌥-click adds an attack",
                                roll_note_label(&self.project, degree)
                            );
                        }
                        want_repaint = true;
                    }
                    RollDrag::Erase {
                        done,
                        undo_pushed,
                        changed,
                        ..
                    } => {
                        if undo_pushed && !changed {
                            self.undo.pop();
                        }
                        if changed {
                            let notes: Vec<i64> = done
                                .iter()
                                .filter(|(_, _, d)| *d != i64::MIN)
                                .map(|(_, _, d)| *d)
                                .collect();
                            let gates = done.len().saturating_sub(notes.len());
                            let what = if notes.len() == 1 && gates == 0 {
                                roll_note_label(&self.project, notes[0])
                            } else {
                                let mut parts = Vec::new();
                                if !notes.is_empty() {
                                    parts.push(format!(
                                        "{} note{}",
                                        notes.len(),
                                        if notes.len() == 1 { "" } else { "s" }
                                    ));
                                }
                                if gates > 0 {
                                    parts.push(format!(
                                        "{gates} gate{}",
                                        if gates == 1 { "" } else { "s" }
                                    ));
                                }
                                parts.join(" and ")
                            };
                            self.status = format!("Erased {what} — ⌘Z to undo");
                        }
                        want_repaint = true;
                    }
                    RollDrag::Scroll { .. } => {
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
                    degree,
                    to_row,
                    to_degree,
                    length,
                    moved: true,
                    ..
                } => {
                    if *to_degree >= geom.low && *to_degree < geom.low + geom.span {
                        // Project the same drop the model applies so the ghost
                        // shows its source length (clamped at the pattern end
                        // from the destination start and swing) or the chord
                        // cell end it will join.
                        let all_rows = self.project.pattern_rows(pattern);
                        let end = self
                            .project
                            .move_drop_end(
                                pattern,
                                *from_row,
                                *track,
                                *degree as f64,
                                *to_row,
                                *track,
                                *to_degree as f64,
                            )
                            .map(|(_, end)| end)
                            .unwrap_or((*to_row as f64 + *length).min(all_rows as f64));
                        let x = geom.degree_x(*to_degree as f64);
                        let y0 = geom.row_y(*to_row as f64);
                        let y1 = geom.row_y(end);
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
                RollDrag::Scroll { .. } => {}
                RollDrag::Erase { .. } => {
                    if let Some(pp) = ptr {
                        if let (Some(row), Some(deg)) = (
                            geom.row_at(pp.y, rows),
                            geom.degree_at_x(pp.x),
                        ) {
                            let x0 = geom.degree_x(deg as f64);
                            let y0 = geom.row_y(row as f64);
                            let row_exact = geom.row_exact(pp.y, rows).unwrap_or(row as f64);
                            let hit = bar_at_point(&bars, active, deg, row_exact).is_some()
                                || edge_bar_at(&bars, active, deg, row_exact, geom.row_h).is_some();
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
        if let Some(sg) = scroll_geom(rect, geom.grid_top, rows, visible, self.roll.row_scroll) {
            gp.rect_filled(
                sg.thumb,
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
                let icon = if pp.y < grid_top {
                    CursorIcon::PointingHand
                } else if pp.x < grid_left {
                    CursorIcon::Crosshair
                } else if over_scrollbar {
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
                RollDrag::Scroll { .. } => CursorIcon::Grabbing,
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

    // ------------------------------------------------- headless roll clicks

    fn roll_test_project() -> Project {
        let rows: Vec<Value> = (0..32)
            .map(|_| {
                json!([
                    {"note": null, "inst": null, "vol": null, "fx": null},
                    {"note": null, "inst": null, "vol": null, "fx": null}
                ])
            })
            .collect();
        let json = json!({
            "title": "Roll clicks",
            "bpm": 120,
            "speed": 6,
            "tuning": {
                "name": "12-EDO",
                "divisions": 12,
                "periodCents": 1200,
                "rootHz": 16.351597831287414,
                "steps": null
            },
            "tracks": [
                {"name": "Lead", "gain": 1.0, "pan": 0.5, "voices": 4, "inst": 0},
                {"name": "Bass", "gain": 1.0, "pan": 0.5, "voices": 1, "inst": 1}
            ],
            "instruments": [
                {"name": "Poly", "mono": false},
                {"name": "Mono", "mono": true}
            ],
            "patterns": [{"name": "P0", "rows": rows}],
            "order": [0]
        });
        Project::from_json_str(&json.to_string()).unwrap_or_else(|_| Project { json })
    }

    #[derive(Clone, Copy)]
    struct RollGeometry {
        rect: Rect,
        grid_left: f32,
        grid_top: f32,
        row_h: f32,
        pitch_w: f32,
        low: i64,
        first_row: usize,
    }

    impl RollGeometry {
        fn cell_x(&self, degree: i64) -> f32 {
            self.grid_left + (degree - self.low) as f32 * self.pitch_w + self.pitch_w * 0.5
        }

        fn row_y(&self, row: f32) -> f32 {
            self.grid_top + (row - self.first_row as f32) * self.row_h
        }

        fn cell_pos(&self, row: usize, degree: i64) -> Pos2 {
            egui::pos2(self.cell_x(degree), self.row_y(row as f32 + 0.5))
        }
    }

    struct RollHarness {
        app: NativeApp,
        ctx: egui::Context,
        time: f64,
        last_repaint_delay: Duration,
    }

    impl RollHarness {
        fn new() -> RollHarness {
            let ctx = egui::Context::default();
            let mut app = NativeApp::new(
                &ctx,
                roll_test_project(),
                None,
                None,
                crate::instance::OpenInbox::default(),
            );
            app.show_welcome = false;
            app.tab = Tab::Roll;
            app.pattern = 0;
            app.cursor_row = 0;
            app.cursor_track = 0;
            app.octave = 4;
            let mut h = RollHarness {
                app,
                ctx,
                time: 1.0,
                last_repaint_delay: Duration::MAX,
            };
            h.frame_with(Vec::new(), egui::Modifiers::NONE);
            h
        }

        fn frame(&mut self, events: Vec<egui::Event>) {
            self.frame_with(events, egui::Modifiers::NONE);
        }

        fn frame_with(&mut self, events: Vec<egui::Event>, mods: egui::Modifiers) {
            self.time += 1.0 / 60.0;
            let input = egui::RawInput {
                screen_rect: Some(Rect::from_min_size(
                    Pos2::ZERO,
                    Vec2::new(1200.0, 900.0),
                )),
                time: Some(self.time),
                modifiers: mods,
                events,
                ..Default::default()
            };
            let app = &mut self.app;
            let out = self.ctx.run(input, |ctx| {
                app.handle_keys(ctx);
                egui::CentralPanel::default().show(ctx, |ui| {
                    app.roll_view(ui);
                });
            });
            self.last_repaint_delay = out
                .viewport_output
                .get(&egui::ViewportId::ROOT)
                .map(|v| v.repaint_delay)
                .unwrap_or(Duration::MAX);
        }

        fn geometry(&self) -> RollGeometry {
            let rect = self.app.roll.last_rect.expect("roll canvas rect");
            let grid_left = rect.left() + GUTTER;
            let grid_top = rect.top() + CHIP_H + KEY_H;
            let row_h = self.app.roll_zoom.clamp(MIN_ROW_H, MAX_ROW_H);
            let grid_w = rect.right() - grid_left;
            RollGeometry {
                rect,
                grid_left,
                grid_top,
                row_h,
                pitch_w: grid_w / self.app.roll.span.max(1) as f32,
                low: self.app.roll.low,
                first_row: self.app.roll.row_scroll.max(0) as usize,
            }
        }

        fn pointer_move(&mut self, pos: Pos2, mods: egui::Modifiers) {
            self.frame_with(vec![egui::Event::PointerMoved(pos)], mods);
        }

        fn press(&mut self, pos: Pos2, button: PointerButton, mods: egui::Modifiers) {
            self.frame_with(
                vec![
                    egui::Event::PointerMoved(pos),
                    egui::Event::PointerButton {
                        pos,
                        button,
                        pressed: true,
                        modifiers: mods,
                    },
                ],
                mods,
            );
        }

        fn release(&mut self, pos: Pos2, button: PointerButton, mods: egui::Modifiers) {
            self.frame_with(
                vec![
                    egui::Event::PointerMoved(pos),
                    egui::Event::PointerButton {
                        pos,
                        button,
                        pressed: false,
                        modifiers: mods,
                    },
                ],
                mods,
            );
        }

        fn click(&mut self, pos: Pos2, button: PointerButton, mods: egui::Modifiers) {
            self.press(pos, button, mods);
            self.release(pos, button, mods);
            self.frame(Vec::new());
        }

        fn drag(
            &mut self,
            from: Pos2,
            to: Pos2,
            button: PointerButton,
            mods: egui::Modifiers,
        ) {
            self.press(from, button, mods);
            self.pointer_move(to, mods);
            self.release(to, button, mods);
            self.frame(Vec::new());
        }

        fn key(&mut self, key: egui::Key, mods: egui::Modifiers) {
            self.frame_with(
                vec![egui::Event::Key {
                    key,
                    physical_key: None,
                    pressed: true,
                    repeat: false,
                    modifiers: mods,
                }],
                mods,
            );
            self.frame(Vec::new());
        }

        fn notes(&self, row: usize, track: usize) -> Vec<i64> {
            self.app
                .project
                .cell_notes(0, row, track)
                .into_iter()
                .map(|d| d.round() as i64)
                .collect()
        }

        fn len(&self, row: usize, track: usize) -> Option<i64> {
            self.app.project.cell_len_ticks(0, row, track)
        }
    }

    const NONE: egui::Modifiers = egui::Modifiers::NONE;

    fn alt() -> egui::Modifiers {
        egui::Modifiers {
            alt: true,
            ..Default::default()
        }
    }

    fn shift() -> egui::Modifiers {
        egui::Modifiers {
            shift: true,
            ..Default::default()
        }
    }

    fn command() -> egui::Modifiers {
        egui::Modifiers {
            command: true,
            ..Default::default()
        }
    }

    #[test]
    fn mouse_writes_gates_moves_resizes_and_erases_with_holds() {
        let mut h = RollHarness::new();
        let g = h.geometry();
        let base = g.low + 4;
        let base2 = base + 4;

        // Empty clicks write a note; adding above an existing note lets the
        // later note keep its implicit end at the next event.
        let row8 = g.cell_pos(8, base);
        h.click(row8, PointerButton::Primary, NONE);
        assert_eq!(h.notes(8, 0), vec![base]);
        assert_eq!(h.len(8, 0), None);

        let row1 = g.cell_pos(1, base);
        h.click(row1, PointerButton::Primary, NONE);
        assert_eq!(h.notes(1, 0), vec![base]);

        // Draw a note on an empty pitch between them and drag its gate. The
        // earlier note keeps its end at the old next event (row 8).
        let row4 = g.cell_pos(4, base2);
        let row6 = g.cell_pos(6, base2);
        h.press(row4, PointerButton::Primary, NONE);
        h.pointer_move(row6, NONE);
        h.release(row6, PointerButton::Primary, NONE);
        h.frame(Vec::new());
        assert_eq!(h.len(1, 0), Some(42));
        assert_eq!(h.notes(4, 0), vec![base2]);
        assert_eq!(h.len(4, 0), Some(15));

        // Clicking another pitch on the same row adds a chord voice.
        let chord_voice = g.cell_pos(1, base2);
        h.click(chord_voice, PointerButton::Primary, NONE);
        assert_eq!(h.notes(1, 0), vec![base, base2]);
        assert_eq!(h.len(1, 0), Some(42));

        // Option-click inside the chord adds an attack and holds the chord end.
        let attack = g.cell_pos(3, base);
        h.click(attack, PointerButton::Primary, alt());
        assert_eq!(h.notes(1, 0), vec![base, base2]);
        assert_eq!(h.len(1, 0), Some(42));
        assert_eq!(h.notes(3, 0), vec![base]);
        assert!(
            h.app.status.starts_with("Added"),
            "status: {}",
            h.app.status
        );

        // A plain click on a bar auditions and places the cursor but does not
        // write, erase or push undo.
        let undo_before = h.app.undo.len();
        let row5 = g.cell_pos(5, base);
        h.click(row5, PointerButton::Primary, NONE);
        assert_eq!(h.notes(1, 0), vec![base, base2]);
        assert_eq!(h.app.undo.len(), undo_before, "plain bar click must not push undo");
        assert_eq!(h.app.cursor_row, 5);

        // Bar drag moves the gated note to an empty row and holds both the
        // note above its old row and the note before its drop.
        let from = g.cell_pos(4, base2);
        let to = g.cell_pos(10, base2);
        let undo_before = h.app.undo.len();
        h.drag(from, to, PointerButton::Primary, NONE);
        assert_eq!(h.notes(4, 0), Vec::<i64>::new());
        assert_eq!(h.len(3, 0), Some(6));
        assert_eq!(h.notes(8, 0), vec![base]);
        assert_eq!(h.len(8, 0), Some(144));
        assert_eq!(h.notes(10, 0), vec![base2]);
        assert_eq!(h.app.undo.len(), undo_before + 1);
        assert!(h.app.status.starts_with("Moved"));

        // Shift-click erases a bar and reports what it erased.
        let row10 = g.cell_pos(10, base2);
        h.click(row10, PointerButton::Primary, shift());
        assert_eq!(h.notes(10, 0), Vec::<i64>::new());
        assert!(h.app.status.starts_with("Erased"), "status: {}", h.app.status);
        assert!(h.app.status.contains("⌘Z to undo"));

        // Head resize changes the chord start row without moving its tail.
        let head_x = g.cell_x(base);
        let head_start = egui::pos2(head_x, g.row_y(1.0) + 2.0);
        let head_to = egui::pos2(head_x, g.row_y(2.0) + 1.0);
        h.drag(head_start, head_to, PointerButton::Primary, NONE);
        assert_eq!(h.notes(1, 0), Vec::<i64>::new());
        assert_eq!(h.notes(2, 0), vec![base, base2]);
        assert_eq!(h.len(2, 0), Some(36));

        // Tail resize sets the chord gate at the new row.
        let tail_x = g.cell_x(base);
        let tail = egui::pos2(tail_x, g.row_y(8.0) - 2.0);
        let tail_to = egui::pos2(tail_x, g.cell_pos(12, base).y);
        h.drag(tail, tail_to, PointerButton::Primary, NONE);
        assert_eq!(h.notes(2, 0), vec![base, base2]);
        assert_eq!(h.len(2, 0), Some(63));
        assert!(h.app.status.starts_with("Gate"), "status: {}", h.app.status);

        // Right-drag erases two chord voices in one undo step and reports them.
        assert_eq!(h.notes(8, 0), vec![base]);
        let before = h.app.undo.len();
        let erase_from = g.cell_pos(2, base2);
        let erase_to = g.cell_pos(2, base);
        h.press(erase_from, PointerButton::Secondary, NONE);
        h.pointer_move(erase_to, NONE);
        h.release(erase_to, PointerButton::Secondary, NONE);
        h.frame(Vec::new());
        assert_eq!(h.notes(2, 0), Vec::<i64>::new());
        assert_eq!(h.notes(3, 0), vec![base]);
        assert_eq!(h.app.undo.len(), before + 1, "one undo step for one right-drag");
        assert_eq!(h.app.status, "Erased 2 notes — ⌘Z to undo");
        // The earlier note is still held at its explicit end.
        assert_eq!(h.notes(8, 0), vec![base]);
        assert_eq!(h.len(8, 0), Some(144));
    }

    #[test]
    fn new_instrument_track_appears_in_roll_and_mixer() {
        let mut h = RollHarness::new();
        let (inst, track) = h.app.project.add_instrument("");
        h.app.focus_new_instrument(inst, track);
        assert_eq!((inst, track), (2, 2));
        assert_eq!(h.app.project.track_count_song(), 3);
        assert_eq!(h.app.project.track_count(0), 3);
        assert_eq!(h.app.project.track_name(2), "Instrument 3");
        assert_eq!(h.app.cursor_track, 2);
        assert_eq!(h.app.instrument, 2);
        h.frame(Vec::new());

        // The new chip is present. Leaving the empty track and returning picks
        // its default instrument, without forcing a route over the cell column.
        let chips = chip_rects(h.geometry().rect, 3);
        assert_eq!(chips.len(), 3);
        h.click(chips[1].1.center(), PointerButton::Primary, NONE);
        assert_eq!(h.app.instrument, 1);
        h.click(chips[2].1.center(), PointerButton::Primary, NONE);
        assert_eq!(h.app.cursor_track, 2);
        assert_eq!(h.app.instrument, 2);

        // Drawing on the new lane writes the new instrument into the cell and
        // leaves the lane free to name another instrument later.
        let g = h.geometry();
        let base = g.low + 4;
        h.click(g.cell_pos(0, base), PointerButton::Primary, NONE);
        assert_eq!(h.notes(0, 2), vec![base]);
        assert_eq!(h.app.project.cell_inst(0, 0, 2), Some(2));
        assert_eq!(h.app.project.track_inst(2), None);

        // The Mixer draws the third strip without a missing-track error.
        let ctx = egui::Context::default();
        let input = egui::RawInput {
            screen_rect: Some(Rect::from_min_size(Pos2::ZERO, Vec2::new(1200.0, 800.0))),
            ..Default::default()
        };
        let _ = ctx.run(input, |ctx| {
            egui::CentralPanel::default().show(ctx, |ui| h.app.mixer_view(ui));
        });
    }

    #[test]
    fn dragging_an_untagged_note_keeps_its_length() {
        let mut h = RollHarness::new();
        let g = h.geometry();
        let base = g.low + 4;
        h.click(g.cell_pos(8, base), PointerButton::Primary, NONE);
        assert_eq!(h.notes(8, 0), vec![base]);
        assert_eq!(h.len(8, 0), None);
        // The source bar runs to the pattern end: 24 rows at speed 6 = 144 ticks.
        h.drag(
            g.cell_pos(8, base),
            g.cell_pos(4, base),
            PointerButton::Primary,
            NONE,
        );
        assert_eq!(h.notes(8, 0), Vec::<i64>::new());
        assert_eq!(h.notes(4, 0), vec![base]);
        assert_eq!(h.len(4, 0), Some(144));
        assert!((h.app.project.bar_end_at(0, 0, 4) - 28.0).abs() < 1e-9);
        assert!(h.app.status.starts_with("Moved"), "status: {}", h.app.status);
    }

    #[test]
    fn keyboard_strip_gutter_and_track_chips_click_like_the_roll() {
        let mut h = RollHarness::new();
        let g = h.geometry();
        let base = g.low + 4;
        let base2 = base + 4;
        let total_before = h.app.pattern_notes(0, None).len();

        // Keyboard strip audition writes nothing, requests a repaint so the
        // stop timer can run, and sets the status readout.
        let key_pos = egui::pos2(g.cell_x(base), g.grid_top - KEY_H * 0.5);
        h.press(key_pos, PointerButton::Primary, NONE);
        assert!(h.app.roll.audition.is_some());
        assert_eq!(h.last_repaint_delay, Duration::ZERO, "key strip must request a repaint");
        h.release(key_pos, PointerButton::Primary, NONE);
        h.frame(Vec::new());
        assert_eq!(h.app.pattern_notes(0, None).len(), total_before);
        assert!(h.app.status.contains('¢'));
        std::thread::sleep(Duration::from_millis(AUDITION_MS + 20));
        h.frame(Vec::new());
        assert!(h.app.roll.audition.is_none(), "preview note must stop");

        // Gutter click places the cursor row and requests a repaint.
        let gutter = egui::pos2(g.grid_left - 20.0, g.cell_pos(12, base).y);
        h.press(gutter, PointerButton::Primary, NONE);
        assert_eq!(h.app.cursor_row, 12);
        assert_eq!(h.last_repaint_delay, Duration::ZERO, "gutter click must request a repaint");
        h.release(gutter, PointerButton::Primary, NONE);
        h.frame(Vec::new());
        assert_eq!(h.app.cursor_track, 0);
        assert_eq!(h.app.pattern_notes(0, None).len(), total_before);

        // Track chip click picks the edited track and requests a repaint;
        // chord writes go there.
        let chips = chip_rects(g.rect, 2);
        assert_eq!(chips.len(), 2);
        h.press(chips[1].1.center(), PointerButton::Primary, NONE);
        assert_eq!(h.app.cursor_track, 1);
        assert!(h.app.status.contains("Editing 02"));
        assert_eq!(h.last_repaint_delay, Duration::ZERO, "chip click must request a repaint");
        h.release(chips[1].1.center(), PointerButton::Primary, NONE);
        h.frame(Vec::new());
        let row5_base = g.cell_pos(5, base);
        h.click(row5_base, PointerButton::Primary, NONE);
        let row5_chord = g.cell_pos(5, base2);
        h.click(row5_chord, PointerButton::Primary, NONE);
        assert_eq!(h.notes(5, 1), vec![base, base2]);
        assert_eq!(h.notes(5, 0), Vec::<i64>::new());
        assert!(h.app.status.contains("mono"), "status: {}", h.app.status);

        // Clicking the first chip returns edits to track 1.
        h.click(chips[0].1.center(), PointerButton::Primary, NONE);
        assert_eq!(h.app.cursor_track, 0);
        assert!(h.app.status.contains("Editing 01"));
    }

    #[test]
    fn chord_voice_drag_selection_transpose_and_delete_work_by_mouse() {
        let mut h = RollHarness::new();
        let g = h.geometry();
        let base = g.low + 4;
        let base2 = base + 4;

        h.click(g.cell_pos(1, base), PointerButton::Primary, NONE);
        h.click(g.cell_pos(1, base2), PointerButton::Primary, NONE);
        assert_eq!(h.notes(1, 0), vec![base, base2]);
        assert_eq!(h.len(1, 0), None);

        // Drag one stacked bar out of the chord; grabbing at row 4 and
        // dropping the pointer at row 11 moves the bar start to row 8.
        // The remaining voice stays and keeps the chord bar's end.
        let from = g.cell_pos(4, base2);
        let to = g.cell_pos(11, base2);
        h.drag(from, to, PointerButton::Primary, NONE);
        assert_eq!(h.notes(1, 0), vec![base]);
        assert_eq!(h.len(1, 0), Some(186));
        assert_eq!(h.notes(8, 0), vec![base2]);
        assert!(h.app.status.starts_with("Moved"));

        // Add a separate note on an empty pitch below the chord for the
        // selection tests.
        let base3 = base + 8;
        h.click(g.cell_pos(2, base3), PointerButton::Primary, NONE);
        assert_eq!(h.notes(2, 0), vec![base3]);

        // Cmd-click selects two bars; Option+Down transposes both.
        h.click(g.cell_pos(2, base3), PointerButton::Primary, command());
        h.click(g.cell_pos(9, base2), PointerButton::Primary, command());
        assert_eq!(h.app.roll.selected.len(), 2);
        h.key(egui::Key::ArrowDown, alt());
        assert_eq!(h.notes(2, 0), vec![base3 - 1]);
        assert_eq!(h.notes(8, 0), vec![base2 - 1]);
        assert!(!h.app.roll.has_selection());
        assert!(h.app.status.starts_with("Transposed 2 selected notes"));

        // Cmd-click the moved notes and press Delete to erase the selection.
        h.click(g.cell_pos(2, base3 - 1), PointerButton::Primary, command());
        h.click(g.cell_pos(9, base2 - 1), PointerButton::Primary, command());
        assert_eq!(h.app.roll.selected.len(), 2);
        h.key(egui::Key::Delete, NONE);
        assert_eq!(h.notes(2, 0), Vec::<i64>::new());
        assert_eq!(h.notes(8, 0), Vec::<i64>::new());
        assert_eq!(h.notes(1, 0), vec![base]);
        assert_eq!(h.len(1, 0), Some(186));
        assert!(h.app.status.starts_with("Erased"), "status: {}", h.app.status);
    }

    #[test]
    fn dragging_a_chord_voice_onto_a_poly_chord_joins_it() {
        let mut h = RollHarness::new();
        let g = h.geometry();
        let base = g.low + 4;
        let base2 = base + 4;
        let base3 = base + 8;
        h.click(g.cell_pos(1, base), PointerButton::Primary, NONE);
        h.click(g.cell_pos(1, base2), PointerButton::Primary, NONE);
        h.click(g.cell_pos(10, base3), PointerButton::Primary, NONE);
        h.click(g.cell_pos(10, base3 + 4), PointerButton::Primary, NONE);
        assert_eq!(h.notes(1, 0), vec![base, base2]);
        assert_eq!(h.notes(10, 0), vec![base3, base3 + 4]);

        // Grab the source bar at row 4 (offset 3 rows) and drop the pointer at
        // row 13 so the voice lands on row 10, on a new pitch in that chord.
        let from = g.cell_pos(4, base2);
        let to = g.cell_pos(13, base3 + 1);
        h.drag(from, to, PointerButton::Primary, NONE);
        assert_eq!(h.notes(1, 0), vec![base]);
        let mut joined = h.notes(10, 0);
        joined.sort_unstable();
        let mut want = vec![base3, base3 + 1, base3 + 4];
        want.sort_unstable();
        assert_eq!(joined, want);
        assert!(h.app.status.starts_with("Moved"));
    }

    #[test]
    fn hidden_note_click_scrolls_the_pitch_window_instead_of_writing() {
        let mut h = RollHarness::new();
        let g = h.geometry();
        let base = g.low + 4;
        let high = ((g.low + h.app.roll.span + 12) / 12) * 12;
        h.app.project.set_note(0, 1, 0, high as f64, 0);
        h.frame(Vec::new());
        let count = h.app.pattern_notes(0, None).len();
        h.click(g.cell_pos(1, base), PointerButton::Primary, NONE);
        assert_eq!(h.notes(1, 0), vec![high]);
        assert_eq!(h.app.pattern_notes(0, None).len(), count);
        assert_eq!(h.app.roll.low, high);
        assert!(
            h.app.status.contains("outside the window"),
            "status: {}",
            h.app.status
        );
    }

    #[test]
    fn cmd_click_selects_chord_voices_and_delete_clears_them() {
        let mut h = RollHarness::new();
        let g = h.geometry();
        let base = g.low + 4;
        let base2 = base + 4;
        h.click(g.cell_pos(1, base), PointerButton::Primary, NONE);
        h.click(g.cell_pos(1, base2), PointerButton::Primary, NONE);
        assert_eq!(h.notes(1, 0), vec![base, base2]);

        h.click(g.cell_pos(4, base), PointerButton::Primary, command());
        h.click(g.cell_pos(4, base2), PointerButton::Primary, command());
        assert_eq!(h.app.roll.selected.len(), 2);
        let before = h.app.undo.len();
        h.key(egui::Key::Backspace, NONE);
        assert_eq!(h.notes(1, 0), Vec::<i64>::new());
        assert_eq!(h.app.undo.len(), before + 1);
        assert!(!h.app.roll.has_selection());
        assert!(h.app.status.starts_with("Erased"), "status: {}", h.app.status);
    }

    #[test]
    fn keyboard_track_change_drops_selection_so_delete_cannot_hit_another_track() {
        let mut h = RollHarness::new();
        let g = h.geometry();
        let base = g.low + 4;
        h.click(g.cell_pos(2, base), PointerButton::Primary, NONE);
        assert_eq!(h.notes(2, 0), vec![base]);

        h.click(g.cell_pos(2, base), PointerButton::Primary, command());
        assert_eq!(h.app.roll.selected.len(), 1);
        h.key(egui::Key::ArrowRight, NONE);
        assert_eq!(h.app.cursor_track, 1);
        assert!(!h.app.roll.has_selection(), "track change must clear the selection");
        assert!(
            h.app.status.contains("Editing 02") && !h.app.status.contains("selected"),
            "status must not claim a selection remains: {}",
            h.app.status
        );

        h.key(egui::Key::Delete, NONE);
        assert_eq!(h.notes(2, 0), vec![base], "Delete must not erase the old track's note");
    }

    #[test]
    fn leaving_the_roll_tab_drops_selection_and_stops_audition() {
        let mut h = RollHarness::new();
        let g = h.geometry();
        let base = g.low + 4;
        h.click(g.cell_pos(1, base), PointerButton::Primary, NONE);
        h.click(g.cell_pos(1, base), PointerButton::Primary, command());
        assert_eq!(h.app.roll.selected.len(), 1);
        let key_pos = egui::pos2(g.cell_x(base), g.grid_top - KEY_H * 0.5);
        h.click(key_pos, PointerButton::Primary, NONE);
        assert!(h.app.roll.audition.is_some());

        h.app.tab = Tab::Pattern;
        h.app.sync_roll_with_tab();
        assert!(!h.app.roll.has_selection(), "leaving Roll must clear the selection");
        assert!(h.app.roll.audition.is_none(), "leaving Roll must stop the preview note");
        assert_eq!(h.app.status, "Selection cleared");
        h.app.tab = Tab::Roll;
    }

    #[test]
    fn keyboard_cursor_delete_holds_the_note_above_and_ignores_empty_cells() {
        let mut h = RollHarness::new();
        let g = h.geometry();
        let base = g.low + 4;
        // Add the lower note first so the upper note starts with an implicit
        // end at row 8 and no explicit gate of its own.
        h.click(g.cell_pos(8, base), PointerButton::Primary, NONE);
        h.click(g.cell_pos(4, base), PointerButton::Primary, NONE);
        assert_eq!(h.notes(4, 0), vec![base]);
        assert_eq!(h.notes(8, 0), vec![base]);
        assert_eq!(h.len(4, 0), None);

        let gutter = egui::pos2(g.grid_left - 20.0, g.cell_pos(8, base).y);
        h.click(gutter, PointerButton::Primary, NONE);
        assert_eq!(h.app.cursor_row, 8);
        let before = h.app.undo.len();
        h.key(egui::Key::Backspace, NONE);
        assert_eq!(h.notes(8, 0), Vec::<i64>::new());
        assert_eq!(h.notes(4, 0), vec![base]);
        assert_eq!(h.len(4, 0), Some(24), "the note above must keep its end");
        assert_eq!(h.app.undo.len(), before + 1);

        // Deleting the now-empty row changes nothing and pushes no undo step.
        h.key(egui::Key::Backspace, NONE);
        assert_eq!(h.app.undo.len(), before + 1);

        h.app.undo();
        assert_eq!(h.notes(8, 0), vec![base]);
        assert_eq!(h.len(4, 0), None, "undo restores the held gate too");
    }

    #[test]
    fn option_click_attack_holds_an_unclicked_note_between_bar_and_attack() {
        let mut h = RollHarness::new();
        let g = h.geometry();
        let base = g.low + 4;
        let base2 = base + 4;
        // Row 1 is a single bar with an explicit gate to row 8. Row 4 is an
        // unclicked note on another pitch that runs implicitly to the end.
        h.app.project.write_note_at(0, 1, 0, base as f64, 0, Some(42));
        h.app.project.write_note_at(0, 4, 0, base2 as f64, 0, None);
        h.frame(Vec::new());
        assert_eq!(h.len(4, 0), None);

        // Option-click the row 1 bar at row 5: the source bar trims as before,
        // but the unclicked row 4 note must keep its current end.
        h.click(g.cell_pos(5, base), PointerButton::Primary, alt());
        assert_eq!(h.notes(5, 0), vec![base]);
        assert_eq!(h.len(1, 0), Some(24), "the clicked bar trims to the attack");
        assert_eq!(h.notes(4, 0), vec![base2]);
        assert_eq!(
            h.len(4, 0),
            Some(168),
            "the unclicked note between bar and attack must keep its end"
        );
        assert!(
            h.app.status.contains("held the notes above"),
            "status: {}",
            h.app.status
        );

        h.app.undo();
        assert_eq!(h.len(1, 0), Some(42));
        assert_eq!(h.len(4, 0), None, "undo restores both hold gates");
        assert_eq!(h.notes(5, 0), Vec::<i64>::new());
    }

    #[test]
    fn pattern_switch_clears_selection_before_delete_can_touch_the_new_pattern() {
        let mut h = RollHarness::new();
        let g = h.geometry();
        let base = g.low + 4;
        h.click(g.cell_pos(2, base), PointerButton::Primary, NONE);
        h.click(g.cell_pos(2, base), PointerButton::Primary, command());
        assert_eq!(h.app.roll.selected.len(), 1);

        // A second pattern repeats a note at the old selection coordinates.
        let pat1 = h.app.project.add_pattern();
        h.app.project.add_order_slot(pat1);
        h.app
            .project
            .write_note_at(pat1, 2, 0, base as f64, 0, None);

        h.app.follow_switch_pattern(pat1, 1, 3);
        assert_eq!(h.app.pattern, pat1);
        assert!(!h.app.roll.has_selection(), "pattern change must drop the selection");
        assert_eq!(h.app.status, "Selection cleared");

        h.key(egui::Key::Delete, NONE);
        assert_eq!(
            h.notes(2, 0),
            vec![base],
            "the old pattern's selected note stays"
        );
        assert_eq!(
            h.app.project.cell_notes(pat1, 2, 0),
            vec![base as f64],
            "Delete must not erase the new pattern at the old selection coordinates"
        );
    }

    #[test]
    fn drag_freezes_pitch_follow_when_the_cursor_moves() {
        let mut h = RollHarness::new();
        let g = h.geometry();
        let base = g.low + 4;
        let high = ((g.low + h.app.roll.span + 12) / 12) * 12;
        h.app.project.set_note(0, 1, 0, high as f64, 0);
        h.frame(Vec::new());
        let low_before = h.app.roll.low;

        let row8 = g.cell_pos(8, base);
        h.press(row8, PointerButton::Primary, NONE);
        assert!(h.app.roll_dragging());
        // Playback follow or keyboard navigation moves the cursor while the
        // drag is held. The pitch window must stay where the press found it.
        h.app.cursor_row = 1;
        h.frame(Vec::new());
        assert_eq!(h.app.roll.low, low_before);
        h.release(row8, PointerButton::Primary, NONE);
        assert_eq!(h.notes(8, 0), vec![base]);
    }

    #[test]
    fn shift_clicking_a_tail_does_not_also_erase_a_gate_at_that_row() {
        let mut h = RollHarness::new();
        let g = h.geometry();
        let base = g.low + 4;
        // A short, micro-timed bar ends on row 6; a gate lives on row 6.
        h.app.project.write_note_at(0, 5, 0, base as f64, 0, Some(1));
        assert!(h.app.project.set_timing(0, 5, 0, 5, Some(1), None));
        h.app.project.set_note(0, 6, 0, -1.0, 0);
        h.frame(Vec::new());
        let g = h.geometry();
        let tail = egui::pos2(g.cell_x(base), g.row_y(6.0) + 1.0);
        h.press(tail, PointerButton::Primary, shift());
        assert_eq!(h.notes(5, 0), Vec::<i64>::new());
        // Hold the button on the same cell for another frame: the gate on the
        // clicked row must not be erased by the continued eraser gesture.
        h.frame_with(Vec::new(), shift());
        h.release(tail, PointerButton::Primary, shift());
        h.frame(Vec::new());
        assert_eq!(
            h.app.project.cell_note(0, 6, 0),
            Some(-1.0),
            "the unseen gate on the clicked row must stay"
        );
    }

    #[test]
    fn scroll_drag_matches_the_web_roll() {
        assert_eq!(drag_scroll_row(1, 0.0, 595.0, 993), 1);
        assert_eq!(drag_scroll_row(10, 20.0, 100.0, 50), 20);
        assert_eq!(drag_scroll_row(2, -100.0, 100.0, 50), 0);
        assert_eq!(drag_scroll_row(48, 500.0, 100.0, 50), 50);
        assert_eq!(drag_scroll_row(9, 20.0, 0.0, 50), 0);
    }
}
