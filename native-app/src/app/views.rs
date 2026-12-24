//! Central workspace: Pattern grid, Piano Roll and Arranger.

use super::*;
use crate::automation::{value_at, AutoTarget, TargetGroup};
use crate::i18n::tr;
use egui::{Align2, CornerRadius, Frame, Margin, Rect, Sense, Stroke, StrokeKind, Vec2};

#[derive(Clone, Copy, Debug)]
enum AutoLaneAction {
    Press {
        row: usize,
        value: f64,
        remove: bool,
    },
    Drag {
        row: usize,
        value: f64,
    },
    Release,
}

impl NativeApp {
    pub(super) fn central_panel(&mut self, ctx: &egui::Context) {
        egui::CentralPanel::default()
            .frame(Frame::new().fill(pal().bg).inner_margin(Margin::symmetric(8, 8)))
            .show(ctx, |ui| {
                ui.horizontal(|ui| {
                    ui.spacing_mut().item_spacing.x = 2.0;
                    for (i, t) in Tab::ALL.iter().enumerate() {
                        if tab(ui, t.title(), self.tab == *t)
                            .on_hover_text(format!("{} (Cmd+{})", t.title(), i + 1))
                            .clicked()
                        {
                            self.tab = *t;
                        }
                    }
                    ui.with_layout(Layout::right_to_left(Align::Center), |ui| {
                        if self.playing {
                            badge(ui, "PLAYING", pal().bright, pal().accent_bg);
                        } else {
                            badge(ui, "READY", pal().dim, pal().panel_2);
                        }
                        let title = self.project.title();
                        let pat_name = if self.project.pattern_count() > 0 {
                            format!("{:02} · {}", self.pattern, self.project.pattern_name(self.pattern))
                        } else {
                            "no pattern".into()
                        };
                        ui.label(
                            RichText::new(format!("{}  /  {}", truncate(&title, 22), truncate(&pat_name, 26)))
                                .size(11.0)
                                .color(pal().dim),
                        );
                    });
                });
                ui.add_space(4.0);
                match self.tab {
                    Tab::Pattern => self.pattern_view(ui),
                    Tab::Roll => self.roll_view(ui),
                    Tab::Arranger => self.arranger_view(ui),
                    Tab::Mixer => self.mixer_view(ui),
                    Tab::Studio => self.studio_view(ui),
                }
            });
    }

    // ------------------------------------------------------------- pattern

    fn pattern_view(&mut self, ui: &mut egui::Ui) {
        if self.project.pattern_count() == 0 {
            card(ui, |ui| {
                empty_state(ui, "No patterns", "Create a pattern to start writing notes.");
                if primary_btn(ui, "+ New pattern", false).clicked() {
                    self.new_pattern();
                }
            });
            return;
        }
        let mut clear_lane = false;
        let mut transpose: Option<f64> = None;
        card(ui, |ui| {
            ui.horizontal_wrapped(|ui| {
                ui.spacing_mut().item_spacing.x = 5.0;
                ui.label(RichText::new("PATTERN").size(9.5).strong().color(pal().dim))
                    .on_hover_text("Z-M / Q-U notes · Tab track · Enter step · Backspace clear");
                let count = self.project.pattern_count();
                let current = format!("{:02} · {}", self.pattern, self.project.pattern_name(self.pattern));
                egui::ComboBox::from_id_salt("pat_toolbar_pick")
                    .selected_text(truncate(&current, 24))
                    .width(132.0)
                    .show_ui(ui, |ui| {
                        for i in 0..count {
                            let name = self.project.pattern_name(i);
                            if ui
                                .selectable_label(self.pattern == i, format!("{i:02} · {name}"))
                                .clicked()
                            {
                                self.select_pattern(i);
                            }
                        }
                    });
                let mut rows = self.project.pattern_rows(self.pattern) as i64;
                let rows_unit = if rows == 1 {
                    format!(" {}", tr("row"))
                } else {
                    format!(" {}", tr("rows"))
                };
                if ui
                    .add(
                        egui::DragValue::new(&mut rows)
                            .speed(0.5)
                            .range(1..=1024)
                            .suffix(rows_unit),
                    )
                    .on_hover_text("Pattern length in rows")
                    .changed()
                {
                    self.project.set_pattern_rows(self.pattern, rows.max(1) as usize);
                    self.clamp_state();
                    self.dirty = true;
                }
                if btn(ui, "New", false).on_hover_text("New empty pattern + order slot").clicked() {
                    self.new_pattern();
                }
                if btn(ui, "Dup", false).on_hover_text("Duplicate this pattern + order slot").clicked() {
                    self.duplicate_current_pattern();
                }
                if btn(ui, "Clear lane", false)
                    .on_hover_text("Clear every note on the cursor track")
                    .clicked()
                {
                    clear_lane = true;
                }
                let dpo = self.project.degrees_per_octave();
                if btn(ui, "- Oct", false).on_hover_text("Transpose down one octave").clicked() {
                    transpose = Some(-dpo);
                }
                if btn(ui, "+ Oct", false).on_hover_text("Transpose up one octave").clicked() {
                    transpose = Some(dpo);
                }
                let chord_label = match self.chord_wheel.selected.as_deref() {
                    Some(id) => match self.chord_shape_for_id(id, self.chord_root()) {
                        Some(shape) => format!("Chord {}", shape.name),
                        None => "Chord -".to_string(),
                    },
                    None => "Chord -".to_string(),
                };
                if btn(ui, &chord_label, self.chord_wheel.open)
                    .on_hover_text("Chord wheel (Cmd+K): every shape drawn as its Lissajous signature; clicking one writes it at the cursor")
                    .clicked()
                {
                    self.chord_wheel.open = !self.chord_wheel.open;
                    self.chord_wheel.hover = -1;
                }
            });
            ui.add_space(4.0);
            ui.horizontal_wrapped(|ui| {
                ui.spacing_mut().item_spacing.x = 5.0;
                ui.label(RichText::new("AUTO").size(9.5).strong().color(pal().dim));
                let auto_label = match self.auto_target {
                    Some(t) => format!("Auto: {}", t.label()),
                    None => "Auto: off".to_string(),
                };
                ui.spacing_mut().combo_height = 520.0;
                egui::ComboBox::from_id_salt("pat_toolbar_auto")
                    .selected_text(truncate(&auto_label, 24))
                    .width(170.0)
                    .show_ui(ui, |ui| {
                        ui.spacing_mut().item_spacing.y = 1.0;
                        ui.spacing_mut().interact_size.y = 18.0;
                        ui.spacing_mut().button_padding = Vec2::new(6.0, 1.0);
                        if ui.selectable_label(self.auto_target.is_none(), "Off").clicked() {
                            self.auto_target = None;
                            self.auto_drag_row = None;
                            self.status = "Automation lane closed".into();
                        }
                        ui.separator();
                        ui.label(RichText::new("INSTRUMENT").size(9.0).color(pal().dim));
                        for t in AutoTarget::ALL
                            .into_iter()
                            .filter(|t| t.group() == TargetGroup::Instrument)
                        {
                            if ui.selectable_label(self.auto_target == Some(t), t.label()).clicked() {
                                self.auto_target = Some(t);
                                self.auto_drag_row = None;
                                self.auto_reset_scroll = true;
                                self.status = format!("Automation lane open: {}", t.label());
                            }
                        }
                        ui.separator();
                        ui.label(RichText::new("TRACK").size(9.0).color(pal().dim));
                        for t in AutoTarget::ALL
                            .into_iter()
                            .filter(|t| t.group() == TargetGroup::Track)
                        {
                            if ui.selectable_label(self.auto_target == Some(t), t.label()).clicked() {
                                self.auto_target = Some(t);
                                self.auto_drag_row = None;
                                self.auto_reset_scroll = true;
                                self.status = format!("Automation lane open: {}", t.label());
                            }
                        }
                    })
                    .response
                    .on_hover_text("Automation lane: click adds or moves a point, drag slides it, Alt-click or right-click removes it");
                if self.auto_target.is_some() {
                    ui.label(
                        RichText::new("click adds or moves · drag slides · Alt/right-click removes")
                            .size(9.5)
                            .color(pal().dim_2),
                    );
                }
            });
        });
        if clear_lane {
            self.clear_current_lane();
        }
        if let Some(d) = transpose {
            self.transpose_pattern(d);
        }
        ui.add_space(4.0);

        let rows = self.project.pattern_rows(self.pattern);
        let tracks = self.project.track_count(self.pattern);
        if rows == 0 || tracks == 0 {
            card(ui, |ui| {
                empty_state(
                    ui,
                    "Pattern has no lines",
                    "Set Rows above to at least 1 to start editing.",
                );
            });
            return;
        }
        let gutter = 54.0f32;
        let col_w = 112.0f32;
        let row_h = 20.0f32;
        let head_h = 28.0f32;
        let pattern = self.pattern;
        let cursor_row = self.cursor_row;
        let cursor_track = self.cursor_track;
        let edit_field = self.edit_field;
        let follow = self.follow;
        let playing = self.playing;
        let auto_target = self.auto_target;
        let auto_slot = auto_target.map(|t| {
            if t.is_track_target() {
                cursor_track
            } else {
                self.instrument
            }
        });
        let auto_curve = match (auto_target, auto_slot) {
            (Some(t), Some(slot)) => self.project.automation_curve(pattern, slot, t),
            _ => None,
        };
        let auto_title = match (auto_target, auto_slot) {
            (Some(t), Some(slot)) if t.is_track_target() => {
                if slot < self.project.track_count_song() {
                    format!(
                        "{} · {}",
                        t.label(),
                        truncate(&self.project.track_name(slot), 10)
                    )
                } else {
                    t.label().to_string()
                }
            }
            (Some(t), Some(slot)) => {
                if slot < self.project.instrument_count() {
                    format!(
                        "{} · {}",
                        t.label(),
                        truncate(&self.project.instrument_name(slot), 10)
                    )
                } else {
                    t.label().to_string()
                }
            }
            _ => String::new(),
        };
        // The lane sits right after the row numbers, as in the web grid, so it
        // stays in view without scrolling past the tracks.
        let lane_w = if auto_target.is_some() { 112.0f32 } else { 0.0 };
        let lane_x = gutter;
        let tracks_x = lane_x + lane_w;
        let total_w = tracks_x + tracks as f32 * col_w;
        let body_h = (ui.available_height() - head_h - 12.0).max(120.0);
        let play_row = self.pattern_playhead();
        let mut clicked: Option<(usize, usize, Field)> = None;
        let mut drag_row = self.auto_drag_row;
        let mut lane_actions: Vec<AutoLaneAction> = Vec::new();
        let mut clear_scroll_flag = false;

        let mut pattern_scroll = egui::ScrollArea::horizontal()
            .id_salt("pattern_h")
            .drag_to_scroll(false)
            .auto_shrink([false, false]);
        if self.auto_reset_scroll {
            pattern_scroll = pattern_scroll.horizontal_scroll_offset(0.0);
            self.auto_reset_scroll = false;
        }
        pattern_scroll.show(ui, |ui| {
                ui.set_width(total_w);
                let (hrect, _) = ui.allocate_exact_size(Vec2::new(total_w, head_h), Sense::hover());
                let hp = ui.painter_at(hrect);
                hp.rect_filled(hrect, CornerRadius::same(6), pal().panel_2);
                hp.text(
                    egui::pos2(hrect.left() + gutter * 0.5, hrect.center().y),
                    Align2::CENTER_CENTER,
                    "ROW",
                    mono(9.5),
                    pal().dim,
                );
                for tr in 0..tracks {
                    let x = hrect.left() + tracks_x + tr as f32 * col_w;
                    if tr > 0 {
                        hp.line_segment(
                            [egui::pos2(x, hrect.top() + 4.0), egui::pos2(x, hrect.bottom() - 4.0)],
                            Stroke::new(1.0_f32, pal().line_soft),
                        );
                    }
                    let name = self.project.track_name(tr);
                    hp.text(
                        egui::pos2(x + 9.0, hrect.center().y - 2.0),
                        Align2::LEFT_CENTER,
                        truncate(&name, 14),
                        prop(11.5),
                        if tr == cursor_track { pal().bright } else { pal().text },
                    );
                    // Live track meter from the host peaks (replaces the old
                    // static underline); the colour marks the track.
                    let tc = track_color(tr);
                    let bar_bg = Rect::from_min_size(
                        egui::pos2(x + 8.0, hrect.bottom() - 5.0),
                        Vec2::new(col_w - 16.0, 3.0),
                    );
                    let base = mix(
                        pal().line_soft,
                        tc,
                        if tr == cursor_track { 0.42 } else { 0.22 },
                    );
                    hp.rect_filled(bar_bg, CornerRadius::same(1), base);
                    let lvl = self.track_meter_level(tr);
                    if lvl > 0.0 {
                        hp.rect_filled(
                            Rect::from_min_size(
                                bar_bg.min,
                                Vec2::new((bar_bg.width() * lvl).max(2.0), 3.0),
                            ),
                            CornerRadius::same(1),
                            tc,
                        );
                    }
                }
                if auto_target.is_some() {
                    let x = hrect.left() + lane_x;
                    hp.line_segment(
                        [egui::pos2(x, hrect.top() + 4.0), egui::pos2(x, hrect.bottom() - 4.0)],
                        Stroke::new(1.0_f32, pal().line),
                    );
                    hp.line_segment(
                        [
                            egui::pos2(x + lane_w, hrect.top() + 4.0),
                            egui::pos2(x + lane_w, hrect.bottom() - 4.0),
                        ],
                        Stroke::new(1.0_f32, pal().line_soft),
                    );
                    hp.text(
                        egui::pos2(x + 8.0, hrect.center().y),
                        Align2::LEFT_CENTER,
                        truncate(&auto_title, 16),
                        prop(10.5),
                        pal().accent,
                    );
                }

                egui::ScrollArea::vertical()
                    .id_salt("pattern_v")
                    .drag_to_scroll(false)
                    .max_height(body_h)
                    .auto_shrink([false, false])
                    .show(ui, |ui| {
                        let size = Vec2::new(total_w, rows as f32 * row_h);
                        let (rect, resp) = ui.allocate_exact_size(size, Sense::click());
                        let p = ui.painter_at(rect);
                        let c = *pal();
                        p.rect_filled(rect, CornerRadius::same(6), c.pat_bg);
                        let gutter_bg = mix(c.well, c.bg, 0.45);
                        let play_band = mix(c.pat_bg, c.accent, 0.28);
                        for row in 0..rows {
                            let y = rect.top() + row as f32 * row_h;
                            let at_play = play_row == Some(row);
                            let band = if at_play {
                                play_band
                            } else if row == cursor_row {
                                if row % 16 == 0 {
                                    mix(c.pat_bg, c.accent, 0.22)
                                } else if row % 4 == 0 {
                                    mix(c.pat_bg, c.accent, 0.16)
                                } else {
                                    c.pat_cursor_bg
                                }
                            } else if row % 16 == 0 {
                                c.pat_row16
                            } else if row % 4 == 0 {
                                c.pat_row4
                            } else {
                                c.pat_bg
                            };
                            p.rect_filled(
                                Rect::from_min_size(egui::pos2(rect.left(), y), Vec2::new(total_w, row_h)),
                                CornerRadius::ZERO,
                                band,
                            );
                            p.rect_filled(
                                Rect::from_min_size(egui::pos2(rect.left(), y), Vec2::new(gutter, row_h)),
                                CornerRadius::ZERO,
                                if at_play { c.pat_play_bg } else { gutter_bg },
                            );
                            let row_label = if at_play {
                                format!("> {:02X}", row)
                            } else {
                                format!(" {:02X}", row)
                            };
                            p.text(
                                egui::pos2(rect.left() + 8.0, y + row_h * 0.5),
                                Align2::LEFT_CENTER,
                                row_label,
                                mono(11.0),
                                if at_play {
                                    c.pat_play_fg
                                } else if row % 4 == 0 {
                                    c.pat_num4
                                } else {
                                    c.pat_num
                                },
                            );
                            let empty_col = c.pat_empty;
                            for tr in 0..tracks {
                                let x = rect.left() + tracks_x + tr as f32 * col_w;
                                let selected = row == cursor_row && tr == cursor_track;
                                if selected {
                                    p.rect_filled(
                                        Rect::from_min_size(egui::pos2(x + 1.0, y), Vec2::new(col_w - 2.0, row_h)),
                                        CornerRadius::ZERO,
                                        c.pat_sel,
                                    );
                                }
                                p.line_segment(
                                    [egui::pos2(x, y), egui::pos2(x, y + row_h)],
                                    Stroke::new(1.0_f32, c.pat_sep),
                                );
                                let note = self.project.cell_note(pattern, row, tr);
                                let inst = self.project.cell_inst(pattern, row, tr);
                                let vol = self.project.cell_vol(pattern, row, tr);
                                let ny = y + row_h * 0.5;
                                // Tracker note names, as in the HTML grid: C-4 and C#4
                                // in plain 12-EDO, step.octave in every other tuning.
                                let note_s = match note {
                                    Some(n) if n <= -1.5 => "CUT".into(),
                                    Some(n) if n < 0.0 => "OFF".into(),
                                    Some(n) => degree_name(&self.project, n.round() as i64),
                                    None => "---".into(),
                                };
                                let note_col = match note {
                                    Some(n) if n <= -1.5 => c.pat_cut,
                                    Some(n) if n < 0.0 => c.pat_off,
                                    Some(_) => c.pat_note,
                                    None => empty_col,
                                };
                                let inst_s = inst
                                    .map(|i| format!("{:02X}", i.min(255)))
                                    .unwrap_or_else(|| "--".into());
                                let vol_s = vol
                                    .map(|v| format!("{:02X}", v.min(0x7F)))
                                    .unwrap_or_else(|| "--".into());
                                p.text(
                                    egui::pos2(x + 8.0, ny),
                                    Align2::LEFT_CENTER,
                                    note_s,
                                    mono(11.5),
                                    note_col,
                                );
                                p.text(
                                    egui::pos2(x + 47.0, ny),
                                    Align2::LEFT_CENTER,
                                    inst_s,
                                    mono(11.0),
                                    if inst.is_some() { c.pat_inst } else { empty_col },
                                );
                                p.text(
                                    egui::pos2(x + 73.0, ny),
                                    Align2::LEFT_CENTER,
                                    vol_s,
                                    mono(11.0),
                                    if vol.is_some() { c.pat_vol } else { empty_col },
                                );
                                if selected {
                                    let (off, w) = match edit_field {
                                        Field::Note => (5.0, 37.0),
                                        Field::Inst => (44.0, 23.0),
                                        Field::Vol => (70.0, 25.0),
                                    };
                                    let fr = Rect::from_min_size(
                                        egui::pos2(x + off, y + 2.0),
                                        Vec2::new(w, row_h - 4.0),
                                    );
                                    p.rect_filled(
                                        fr,
                                        CornerRadius::same(3),
                                        with_alpha(c.accent, 46),
                                    );
                                    p.rect_stroke(
                                        fr,
                                        CornerRadius::same(3),
                                        Stroke::new(1.0_f32, c.accent),
                                        StrokeKind::Inside,
                                    );
                                }
                            }
                            if at_play {
                                p.rect_filled(
                                    Rect::from_min_size(egui::pos2(rect.left(), y), Vec2::new(3.0, row_h)),
                                    CornerRadius::ZERO,
                                    c.pat_play_bg,
                                );
                            }
                        }
                        let lane_rect = if auto_target.is_some() {
                            let lr = Rect::from_min_size(
                                egui::pos2(rect.left() + lane_x, rect.top()),
                                Vec2::new(lane_w, rows as f32 * row_h),
                            );
                            let lane_bg = mix(c.pat_bg, c.well, 0.5);
                            p.rect_filled(lr, CornerRadius::ZERO, lane_bg);
                            p.line_segment(
                                [lr.left_top(), lr.left_bottom()],
                                Stroke::new(1.0_f32, c.pat_sep),
                            );
                            let inner = (lane_w - 6.0).max(1.0);
                            for f in [0.25_f32, 0.5, 0.75] {
                                let gx = lr.left() + 3.0 + f * inner;
                                p.line_segment(
                                    [egui::pos2(gx, lr.top()), egui::pos2(gx, lr.bottom())],
                                    Stroke::new(1.0_f32, with_alpha(c.pat_sep, 70)),
                                );
                            }
                            let px = |v: f64| -> f32 {
                                lr.left() + 3.0 + (v.clamp(0.0, 1.0) as f32) * inner
                            };
                            let py = |r: usize| -> f32 {
                                lr.top() + r as f32 * row_h + row_h * 0.5
                            };
                            if let Some(curve) = auto_curve.as_ref() {
                                if !curve.points.is_empty() {
                                    let mut line: Vec<egui::Pos2> = Vec::with_capacity(rows);
                                    for r in 0..rows {
                                        if let Some(v) = value_at(curve, r) {
                                            line.push(egui::pos2(px(v), py(r)));
                                        }
                                    }
                                    if line.len() >= 2 {
                                        p.add(egui::Shape::line(
                                            line,
                                            Stroke::new(1.5_f32, c.pat_inst),
                                        ));
                                    }
                                    for pt in &curve.points {
                                        if pt.row < rows {
                                            let dot = egui::pos2(px(pt.value), py(pt.row));
                                            p.circle_filled(dot, 3.0, c.accent);
                                            p.circle_stroke(
                                                dot,
                                                3.0,
                                                Stroke::new(1.0_f32, c.bright),
                                            );
                                        }
                                    }
                                }
                            }
                            Some(lr)
                        } else {
                            None
                        };
                        if let Some(lr) = lane_rect {
                            let lane_resp = ui
                                .interact(
                                    lr,
                                    ui.id().with("pattern_auto_lane"),
                                    Sense::click_and_drag(),
                                )
                                .on_hover_cursor(egui::CursorIcon::Crosshair);
                            let pointer = ui.input(|i| i.pointer.interact_pos());
                            let primary_pressed = ui.input(|i| i.pointer.primary_pressed());
                            let primary_down = ui.input(|i| i.pointer.primary_down());
                            let secondary_pressed = ui.input(|i| i.pointer.secondary_pressed());
                            let alt = ui.input(|i| i.modifiers.alt);
                            let inner = (lane_w - 6.0).max(1.0);
                            let lane_value = |x: f32| {
                                (((x - lr.left() - 3.0) / inner) as f64).clamp(0.0, 1.0)
                            };
                            if let Some(pos) = pointer {
                                // Gate presses on the clipped, top-layer lane response so
                                // scrollbars, hidden rows and floating windows cannot edit it.
                                let lane_row = || {
                                    (((pos.y - lr.top()) / row_h).floor() as isize)
                                        .clamp(0, rows as isize - 1)
                                        as usize
                                };
                                if lane_resp.hovered() && secondary_pressed {
                                    lane_actions.push(AutoLaneAction::Press {
                                        row: lane_row(),
                                        value: lane_value(pos.x),
                                        remove: true,
                                    });
                                    drag_row = None;
                                } else if lane_resp.hovered() && primary_pressed {
                                    let row = lane_row();
                                    let has = auto_curve.as_ref().is_some_and(|c| {
                                        c.points.iter().any(|pt| pt.row == row)
                                    });
                                    if alt && has {
                                        lane_actions.push(AutoLaneAction::Press {
                                            row,
                                            value: lane_value(pos.x),
                                            remove: true,
                                        });
                                        drag_row = None;
                                    } else {
                                        lane_actions.push(AutoLaneAction::Press {
                                            row,
                                            value: lane_value(pos.x),
                                            remove: false,
                                        });
                                        drag_row = Some(row);
                                    }
                                }
                                if primary_down && !primary_pressed {
                                    if let Some(row) = drag_row {
                                        lane_actions.push(AutoLaneAction::Drag {
                                            row: row.min(rows - 1),
                                            value: lane_value(pos.x),
                                        });
                                    }
                                }
                            }
                            if !primary_down && drag_row.is_some() {
                                lane_actions.push(AutoLaneAction::Release);
                                drag_row = None;
                            }
                        }
                        if resp.clicked()
                            && !(auto_target.is_some()
                                && resp.interact_pointer_pos().is_some_and(|pos| {
                                    let rx = pos.x - rect.left();
                                    rx >= lane_x && rx < lane_x + lane_w
                                }))
                        {
                            if let Some(pos) = resp.interact_pointer_pos() {
                                let rx = pos.x - rect.left();
                                let ry = pos.y - rect.top();
                                let row = ((ry / row_h).floor() as usize).min(rows - 1);
                                let (tr, field) = if rx >= tracks_x {
                                    let tr = (((rx - tracks_x) / col_w).floor() as usize).min(tracks - 1);
                                    let rel = (rx - tracks_x) - tr as f32 * col_w;
                                    let field = if rel < 40.0 {
                                        Field::Note
                                    } else if rel < 66.0 {
                                        Field::Inst
                                    } else {
                                        Field::Vol
                                    };
                                    (tr, field)
                                } else {
                                    (cursor_track, self.edit_field)
                                };
                                clicked = Some((row, tr, field));
                            }
                        }
                        if follow && playing {
                            if let Some(pr) = play_row {
                                let target = Rect::from_min_size(
                                    egui::pos2(rect.left(), rect.top() + pr as f32 * row_h),
                                    Vec2::new(total_w, row_h),
                                );
                                ui.scroll_to_rect(target, Some(Align::Center));
                            }
                        } else if self.scroll_cursor {
                            let target = Rect::from_min_size(
                                egui::pos2(rect.left(), rect.top() + cursor_row as f32 * row_h),
                                Vec2::new(total_w, row_h),
                            );
                            ui.scroll_to_rect(target, Some(Align::Center));
                            clear_scroll_flag = true;
                        }
                    });
            });
        for action in lane_actions {
            let (Some(target), Some(slot)) = (auto_target, auto_slot) else {
                continue;
            };
            match action {
                AutoLaneAction::Press {
                    row,
                    value,
                    remove,
                } => {
                    if remove {
                        let has = self
                            .project
                            .automation_curve(self.pattern, slot, target)
                            .is_some_and(|c| c.points.iter().any(|pt| pt.row == row));
                        if has {
                            self.push_undo();
                            if self.project.remove_automation_point(
                                self.pattern,
                                slot,
                                target,
                                row,
                            ) {
                                self.dirty = true;
                                self.status = format!(
                                    "Auto · {} · removed row {}",
                                    target.label(),
                                    row
                                );
                            }
                        }
                    } else {
                        let key = format!(
                            "auto:{}:{}:{}:{}",
                            self.pattern,
                            slot,
                            target.id(),
                            row
                        );
                        self.begin_edit_undo(&key);
                        if self
                            .project
                            .set_automation_point(self.pattern, slot, target, row, value)
                        {
                            self.dirty = true;
                            self.status = format!("Auto · {} · row {}", target.label(), row);
                        }
                    }
                }
                AutoLaneAction::Drag { row, value } => {
                    if self
                        .project
                        .set_automation_point(self.pattern, slot, target, row, value)
                    {
                        self.dirty = true;
                        self.status = format!("Auto · {} · row {}", target.label(), row);
                    }
                }
                AutoLaneAction::Release => {}
            }
        }
        self.auto_drag_row = drag_row;
        if let Some((row, tr, field)) = clicked {
            if row != self.cursor_row || tr != self.cursor_track || field != self.edit_field {
                self.cursor_row = row;
                self.cursor_track = tr;
                self.edit_field = field;
                self.hex_first = false;
            }
        }
        if clear_scroll_flag {
            self.scroll_cursor = false;
        }
    }

    // ------------------------------------------------------------- arranger

    fn arranger_view(&mut self, ui: &mut egui::Ui) {
        let order = self.project.order();
        let mut add_slot = false;
        let mut remove_slot = false;
        let mut move_up = false;
        let mut move_down = false;
        let mut open_pattern = false;
        card(ui, |ui| {
            let order_len = order.len();
            let selected = self.selected_order;
            ui.horizontal_wrapped(|ui| {
                ui.spacing_mut().item_spacing.x = 6.0;
                section(ui, "Arranger");
                ui.label(
                    RichText::new(format!(
                        "{} slots · {} rows · {}",
                        order_len,
                        self.project.song_rows(),
                        fmt_time(self.project.song_seconds())
                    ))
                    .size(10.5)
                    .color(pal().dim),
                );
                ui.with_layout(Layout::right_to_left(Align::Center), |ui| {
                    if btn(ui, "Open in Pattern", false)
                        .on_hover_text(tr("Open the selected slot in the Pattern view"))
                        .clicked()
                    {
                        open_pattern = true;
                    }
                });
            });
            ui.add_space(3.0);
            ui.horizontal_wrapped(|ui| {
                ui.spacing_mut().item_spacing.x = 5.0;
                if btn(ui, "+ Add slot", false)
                    .on_hover_text("Append the current pattern to the order")
                    .clicked()
                {
                    add_slot = true;
                }
                if btn_enabled(ui, "- Remove", false, order_len > 0)
                    .on_hover_text(tr("Remove the selected order slot"))
                    .clicked()
                {
                    remove_slot = true;
                }
                if btn_enabled(ui, "Move Up", false, selected > 0 && selected < order_len)
                    .on_hover_text(tr("Move the selected order slot up"))
                    .clicked()
                {
                    move_up = true;
                }
                if btn_enabled(ui, "Move Down", false, selected + 1 < order_len)
                    .on_hover_text(tr("Move the selected order slot down"))
                    .clicked()
                {
                    move_down = true;
                }
                if pill_button(ui, "LOOP SONG", self.loop_song, pal().ok).clicked() {
                    let on = !self.loop_song;
                    self.set_loop_song(on);
                }
                if pill_button(ui, "PAT LOOP", self.loop_pattern, pal().yellow).clicked() {
                    let on = !self.loop_pattern;
                    self.set_loop_pattern(on);
                }
            });
        });
        if add_slot {
            self.add_current_to_order();
        }
        if remove_slot {
            self.remove_selected_order();
        }
        if move_up && self.selected_order > 0 {
            self.push_undo();
            if self.project.move_order_slot(self.selected_order, -1) {
                self.selected_order -= 1;
                self.dirty = true;
            } else {
                self.undo.pop();
            }
        }
        if move_down && self.selected_order + 1 < order.len() {
            self.push_undo();
            if self.project.move_order_slot(self.selected_order, 1) {
                self.selected_order += 1;
                self.dirty = true;
            } else {
                self.undo.pop();
            }
        }
        if open_pattern {
            self.tab = Tab::Pattern;
        }
        ui.add_space(4.0);

        let order = self.project.order();
        if order.is_empty() {
            card(ui, |ui| {
                empty_state(
                    ui,
                    "The order is empty",
                    "Add a slot to place the current pattern on the song timeline.",
                );
            });
            return;
        }
        let play_slot = self.playhead().map(|(oi, _)| oi);
        let mut select: Option<usize> = None;
        egui::ScrollArea::vertical()
            .id_salt("arranger_scroll")
            .auto_shrink([false, false])
            .show(ui, |ui| {
                for (slot, &pat) in order.iter().enumerate() {
                    let rows = self.project.pattern_rows(pat).max(1);
                    let name = self.project.pattern_name(pat);
                    let notes = self.pattern_notes(pat, None);
                    let selected = slot == self.selected_order && pat == self.pattern;
                    let playing = play_slot == Some(slot);
                    let (rect, resp) = ui.allocate_exact_size(
                        Vec2::new(ui.available_width(), 46.0),
                        Sense::click(),
                    );
                    let resp = resp.on_hover_text(tr("Click to select and edit this pattern"));
                    let p = ui.painter();
                    let fill = if selected {
                        pal().accent_bg
                    } else if playing {
                        mix(pal().pat_bg, pal().accent, 0.24)
                    } else if resp.hovered() {
                        pal().panel_2
                    } else {
                        pal().card
                    };
                    p.rect_filled(rect, CornerRadius::same(7), fill);
                    p.rect_stroke(
                        rect,
                        CornerRadius::same(7),
                        Stroke::new(
                            if playing { 1.5_f32 } else { 1.0_f32 },
                            if playing {
                                pal().accent
                            } else if selected {
                                pal().accent_line
                            } else {
                                pal().line
                            },
                        ),
                        StrokeKind::Inside,
                    );
                    p.rect_filled(
                        Rect::from_min_size(rect.min, Vec2::new(5.0, rect.height())),
                        CornerRadius { nw: 7, sw: 7, ne: 0, se: 0 },
                        track_color(pat % 8),
                    );
                    p.text(
                        egui::pos2(rect.left() + 16.0, rect.center().y - 7.0),
                        Align2::LEFT_CENTER,
                        format!("{:02X}", slot),
                        mono(12.0),
                        if selected || playing { pal().accent } else { pal().dim },
                    );
                    p.text(
                        egui::pos2(rect.left() + 46.0, rect.center().y - 7.0),
                        Align2::LEFT_CENTER,
                        truncate(&name, 18),
                        prop(12.5),
                        if selected || playing { pal().bright } else { pal().text },
                    );
                    p.text(
                        egui::pos2(rect.left() + 46.0, rect.center().y + 8.0),
                        Align2::LEFT_CENTER,
                        format!("{rows} rows · {} notes · {:.2} s", notes.len(), rows as f64 * crate::model::row_seconds(self.project.bpm(), self.project.speed())),
                        prop(9.5),
                        pal().dim,
                    );
                    // Note density strip.
                    let strip_x0 = rect.left() + 190.0;
                    let strip_x1 = rect.right() - 78.0;
                    if strip_x1 - strip_x0 > 50.0 {
                        let lanes = self.project.track_count(pat).max(1);
                        let inner_top = rect.top() + 10.0;
                        let inner_bottom = rect.bottom() - 10.0;
                        p.rect_filled(
                            Rect::from_min_max(egui::pos2(strip_x0, inner_top), egui::pos2(strip_x1, inner_bottom)),
                            CornerRadius::same(3),
                            pal().well,
                        );
                        for (r, t, _, _) in &notes {
                            let fx = strip_x0 + (strip_x1 - strip_x0) * (*r as f32 / rows as f32);
                            let lane_h = (inner_bottom - inner_top) / lanes as f32;
                            let ly = inner_top + lane_h * (*t as f32 + 0.5);
                            p.circle_filled(
                                egui::pos2(fx.clamp(strip_x0, strip_x1), ly),
                                (lane_h * 0.28).clamp(1.3, 2.8),
                                track_color(*t),
                            );
                        }
                    }
                    p.text(
                        egui::pos2(rect.right() - 10.0, rect.center().y),
                        Align2::RIGHT_CENTER,
                        if playing {
                            "PLAYING".to_string()
                        } else if selected {
                            "EDIT".to_string()
                        } else {
                            format!("P{pat:02}")
                        },
                        mono(9.5),
                        if playing { pal().accent } else { pal().dim },
                    );
                    if resp.clicked() {
                        select = Some(slot);
                    }
                    ui.add_space(5.0);
                }
            });
        if let Some(slot) = select {
            self.select_order_slot(slot);
        }
    }
}
