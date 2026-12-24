//! The spiral keyboard: one piano key per degree of the tuning, wound outward
//! on an Archimedean spiral with an octave to a turn. Ported from `src/spiral.ts`.

use super::*;
use crate::notation::{note_label, note_name};
use crate::tuning::{cents_of, Tuning};
use egui::{Align2, CornerRadius, Pos2, Sense, Stroke, Vec2};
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
    pointer_pos: Option<Pos2>,
    hover_from_pointer: bool,
}

impl Default for SpiralState {
    fn default() -> Self {
        Self {
            open: false,
            hover: None,
            origin: 0.0,
            shown_here: -1.0,
            audition: None,
            pointer_pos: None,
            hover_from_pointer: false,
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
        for &n in notes {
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

    pub(crate) fn toggle_spiral(&mut self) {
        if self.spiral.open {
            self.close_spiral();
            return;
        }
        self.close_rhythm();
        self.scale_explorer.open = false;
        self.stop_chord_audition();
        self.chord_wheel.open = false;
        self.chord_wheel.hover = -1;
        self.chord_library.open = false;
        self.spiral.open = true;
        self.spiral.hover = None;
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
            "Spiral keyboard: rest on a key to hear it, click to write it at the cursor".into();
    }

    pub(crate) fn close_spiral(&mut self) {
        self.stop_spiral_audition();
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
            self.stop_spiral_audition();
            self.spiral.hover = Some(next);
            self.spiral.hover_from_pointer = false;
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
        let prev_inst = self.project.cell_inst(p, r, tr);
        self.push_undo();
        if !self.project.set_note(p, r, tr, degree, self.instrument as u64) {
            self.undo.pop();
            return false;
        }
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
        let prev_inst = self.project.cell_inst(p, row, tr);
        self.push_undo();
        if self
            .project
            .set_note(p, row, tr, degree, self.instrument as u64)
        {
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

    fn update_spiral_audition(
        &mut self,
        ctx: &egui::Context,
        hover: Option<usize>,
        keys: &[SpiralKey],
    ) {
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
        let inst = self.instrument;
        if inst >= self.project.instrument_count() {
            self.spiral.audition = None;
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
        let voice_msgs = self.project.audition_note_messages(
            inst,
            &[key.degree],
            AUDITION_VELOCITY,
        );
        let voices = voice_msgs.len();
        if voices == 0 {
            self.spiral.audition = None;
            return;
        }
        msgs.extend(voice_msgs);
        self.stop_test_note();
        self.stop_chord_audition();
        self.host.send(msgs);
        self.spiral.audition = Some(SpiralAudition {
            key: idx,
            since,
            started: true,
            inst,
            voices,
        });
        if self.picker_rec && self.playing {
            self.record_spiral_note(key.degree);
        }
    }

    pub(crate) fn spiral_window(&mut self, ctx: &egui::Context) {
        if !self.spiral.open {
            self.stop_spiral_audition();
            return;
        }
        let t = self.project.tuning();
        let here = self.chord_root().max(0.0);
        let notes = self.spiral_row_notes();
        let origin_before = self.spiral.origin;
        self.spiral.sync_range(&t, here, &notes);
        let keys = layout_spiral(&t, self.spiral.origin);
        if here != self.spiral.shown_here || self.spiral.origin != origin_before {
            self.spiral.hover = keys
                .iter()
                .position(|k| (k.degree - here).abs() < 1e-9);
            self.spiral.shown_here = here;
            self.spiral.hover_from_pointer = false;
        }
        let mut open = true;
        egui::Window::new("Spiral keyboard")
            .open(&mut open)
            .collapsible(false)
            .resizable(false)
            .default_width(772.0)
            .anchor(Align2::CENTER_CENTER, [0.0, 6.0])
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
                    for (i, k) in keys.iter().enumerate() {
                        let is_hover = self.spiral.hover == Some(i);
                        let is_here = (k.degree - here).abs() < 1e-9;
                        let is_sequenced = sequencing.contains(&(k.degree.round() as i64));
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
                        } else if is_sequenced {
                            c.accent_2
                        } else if k.black {
                            black
                        } else {
                            white
                        };
                        let stroke_color = if is_hover || is_sequenced || is_here {
                            c.accent
                        } else if k.black {
                            black
                        } else {
                            white_line
                        };
                        let stroke_w = if is_here || is_hover || is_sequenced {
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
                                self.stop_spiral_audition();
                                self.spiral.hover = next;
                                self.spiral.hover_from_pointer = true;
                            }
                        }
                    } else if self.spiral.pointer_pos.is_some() {
                        self.spiral.pointer_pos = None;
                        if self.spiral.hover_from_pointer {
                            self.stop_spiral_audition();
                            self.spiral.hover = None;
                        }
                    }
                    if resp.clicked() {
                        if let Some(pos) = resp.interact_pointer_pos() {
                            let local = Pos2::new(pos.x - rect.left(), pos.y - rect.top());
                            if let Some(idx) = key_at(&keys, local.x, local.y) {
                                let degree = keys[idx].degree;
                                self.stop_spiral_audition();
                                self.spiral_take(degree);
                            }
                        }
                    }

                    // ---------------------------------------------- readout
                    let focus = self.spiral.hover.and_then(|i| keys.get(i));
                    let d = t.divisions.max(1.0);
                    let octaves = ((keys.len().saturating_sub(1)) as f64 / d).ceil().max(1.0) as i64;
                    let row_count = sequencing.len();
                    let mut rec_toggled = false;
                    ui.allocate_ui_with_layout(
                        Vec2::new(258.0, SIZE),
                        Layout::top_down(Align::LEFT),
                        |ui| {
                            ui.set_width(258.0);
                            ui.horizontal(|ui| {
                                ui.label(RichText::new("SPIRAL KEY").size(9.5).color(c.dim_2).extra_letter_spacing(1.0));
                                ui.with_layout(Layout::right_to_left(Align::Center), |ui| {
                                    if pill_button(ui, "REC", self.picker_rec, c.accent)
                                        .on_hover_text(if self.picker_rec {
                                            "Recording the hovered key at the playhead — click to stop"
                                        } else {
                                            "Record the hovered key at the playhead while the transport runs"
                                        })
                                        .clicked()
                                    {
                                        rec_toggled = true;
                                    }
                                });
                            });
                            ui.add_space(2.0);
                            let root_line = match focus {
                                Some(k) => {
                                    let chosen = (k.degree - here).abs() < 1e-9;
                                    let in_row = sequencing.contains(&(k.degree.round() as i64));
                                    if chosen {
                                        "at the cursor"
                                    } else if in_row {
                                        "in this row"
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
                                    RichText::new("click or Shift+Enter writes it at the cursor \u{b7} Cmd+Z undoes it")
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
                                let text = if row_count > 0 {
                                    "the lit keys are the notes written on this row; rest on a key to hear it, click to write it at the cursor."
                                } else {
                                    "rest on a key to hear it, click to write it at the cursor."
                                };
                                ui.label(RichText::new(text).size(11.5).color(c.text_2));
                                ui.add_space(4.0);
                                ui.label(
                                    RichText::new(if row_count > 0 {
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
                        },
                    );
                    if rec_toggled {
                        self.picker_rec = !self.picker_rec;
                        self.status = if self.picker_rec {
                            "Record armed \u{2014} what the pickers rest on is written at the playhead while the transport runs".into()
                        } else {
                            "Record off \u{2014} the pickers audition only again".into()
                        };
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
                let foot = if self.spiral.hover.is_some() {
                    format!(
                        "octave to a lap \u{b7} {} lap{} shown{} \u{b7} click or Shift+Enter writes \u{b7} [ ] walk, {{ }} octave",
                        octaves,
                        if octaves == 1 { "" } else { "s" },
                        lit
                    )
                } else {
                    format!(
                        "rest on a key to hear it{} \u{b7} [ ] walk the spiral, {{ }} an octave, Shift+Enter writes \u{b7} arrows move the sequence, Esc closes",
                        lit
                    )
                };
                ui.vertical_centered(|ui| {
                    ui.label(RichText::new(foot).size(10.0).color(pal().dim_2));
                });
            });
        if !open {
            self.close_spiral();
            return;
        }
        self.update_spiral_audition(ctx, self.spiral.hover, &keys);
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
    fn key_hit_testing_finds_the_nearest_key_inside_reach() {
        let t = edotuning(12.0);
        let keys = layout_spiral(&t, 0.0);
        assert_eq!(key_at(&keys, keys[5].x, keys[5].y), Some(5));
        assert_eq!(key_at(&keys, 2.0, 2.0), None);
    }
}
