//! Top transport bar, status line, left rail and floating windows.

use super::*;
use crate::i18n::{self, tr};
use crate::model::row_seconds;
use egui::{Align2, CornerRadius, Frame, Margin, Rect, Sense, Stroke, StrokeKind, Vec2};

/// The two pages of the Guide window.
#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub(crate) enum GuideTab {
    Keymap,
    Shortcuts,
}

pub(super) fn vsep(ui: &mut egui::Ui) {
    ui.add_space(2.0);
    let (rect, _) = ui.allocate_exact_size(Vec2::new(1.0, 24.0), Sense::hover());
    ui.painter().rect_filled(rect, CornerRadius::same(0), pal().line);
    ui.add_space(2.0);
}

fn oval_points(center: egui::Pos2, rx: f32, ry: f32, n: usize) -> Vec<egui::Pos2> {
    (0..n)
        .map(|i| {
            let a = i as f32 / n as f32 * std::f32::consts::TAU;
            egui::pos2(center.x + rx * a.cos(), center.y + ry * a.sin())
        })
        .collect()
}

fn paint_oval(p: &egui::Painter, center: egui::Pos2, rx: f32, ry: f32, fill: Color32) {
    p.add(egui::Shape::convex_polygon(
        oval_points(center, rx, ry, 28),
        fill,
        Stroke::NONE,
    ));
}

/// Paint the Daruma mascot as vector shapes: warm ivory egg shell, a top
/// button, the empty lens socket on the viewer's left and the one painted red
/// eye on the viewer's right, four grille bars and two cheek bolts. `size` is
/// the full height in points; the mascot keeps its own colours in every theme
/// and takes an optional accent glow while the transport runs.
pub(super) fn paint_daruma(p: &egui::Painter, center: egui::Pos2, size: f32, glow: Option<Color32>) {
    let u = size / 100.0;
    let at = |x: f32, y: f32| egui::pos2(center.x + x * u, center.y + y * u);
    if let Some(g) = glow {
        p.circle_filled(at(0.0, 0.0), 48.0 * u, with_alpha(g, 20));
        p.circle_stroke(
            at(0.0, 0.0),
            47.0 * u,
            Stroke::new((1.1 * u).max(0.8), with_alpha(g, 74)),
        );
    }
    // Soft ground shadow.
    paint_oval(p, at(0.0, 38.4), 19.0 * u, 2.6 * u, Color32::from_rgba_unmultiplied(0, 0, 0, 44));

    // Egg shell: narrower at the crown, full through the cheeks.
    let shell = Color32::from_rgb(0xe9, 0xe3, 0xd8);
    let shell_line = Color32::from_rgb(0x8f, 0x89, 0x7e);
    let mut egg: Vec<egui::Pos2> = Vec::with_capacity(56);
    for i in 0..56 {
        let a = i as f32 / 56.0 * std::f32::consts::TAU;
        let sy = a.sin();
        let wf = if sy < 0.0 { 1.0 - 0.13 * (-sy) } else { 1.0 - 0.04 * sy };
        egg.push(at(28.5 * wf * a.cos(), 2.0 + 35.0 * sy));
    }
    p.add(egui::Shape::convex_polygon(
        egg,
        shell,
        Stroke::new((1.3 * u).max(1.0), shell_line),
    ));
    // Lower shade and upper-left highlight, both well inside the outline.
    paint_oval(p, at(0.0, 25.0), 20.0 * u, 9.0 * u, Color32::from_rgba_unmultiplied(60, 52, 42, 16));
    paint_oval(p, at(-10.5, -14.0), 5.4 * u, 8.6 * u, Color32::from_rgba_unmultiplied(255, 253, 244, 46));
    p.circle_filled(at(-11.6, -18.0), 2.0 * u, Color32::from_rgba_unmultiplied(255, 255, 255, 120));
    // Top button.
    p.circle_filled(at(0.0, -34.6), 3.1 * u, Color32::from_rgb(0x23, 0x21, 0x1e));
    p.circle_filled(at(-0.9, -35.5), 1.0 * u, Color32::from_rgba_unmultiplied(255, 255, 255, 80));

    // Cheek bolts.
    for side in [-1.0f32, 1.0] {
        p.circle_filled(at(side * 15.7, 9.2), 1.1 * u, Color32::from_rgb(0x4c, 0x48, 0x41));
        p.circle_filled(at(side * 15.7 - 0.3 * u, 9.0), 0.4 * u, Color32::from_rgba_unmultiplied(255, 255, 255, 70));
    }

    // Eyes: empty socket on the viewer's left, painted red eye on the right.
    for side in [-1.0f32, 1.0] {
        let c = at(side * 10.7, -6.8);
        p.circle_filled(c, 11.6 * u, Color32::from_rgb(0x1c, 0x1b, 0x19));
        p.circle_stroke(c, 11.6 * u, Stroke::new((0.9 * u).max(0.7), Color32::from_rgb(0x6f, 0x6a, 0x60)));
        p.circle_filled(c, 9.2 * u, Color32::from_rgb(0x2b, 0x29, 0x25));
        p.circle_stroke(
            c,
            9.2 * u,
            Stroke::new((0.6 * u).max(0.5), Color32::from_rgba_unmultiplied(255, 255, 255, 26)),
        );
        p.circle_filled(c, 7.6 * u, Color32::from_rgb(0xf2, 0xec, 0xdf));
        if side > 0.0 {
            p.circle_filled(c, 6.1 * u, Color32::from_rgb(0xd9, 0x3a, 0x2b));
            p.circle_filled(c, 4.1 * u, Color32::from_rgb(0xf2, 0x55, 0x3f));
            p.circle_stroke(c, 6.1 * u, Stroke::new((0.6 * u).max(0.4), Color32::from_rgb(0x8f, 0x24, 0x1a)));
            p.circle_filled(
                egui::pos2(c.x - 1.7 * u, c.y - 1.9 * u),
                1.5 * u,
                Color32::from_rgba_unmultiplied(255, 246, 236, 235),
            );
            p.circle_filled(
                egui::pos2(c.x + 2.0 * u, c.y + 1.8 * u),
                0.7 * u,
                Color32::from_rgba_unmultiplied(255, 214, 198, 170),
            );
        } else {
            p.circle_filled(c, 6.0 * u, Color32::from_rgb(0xd2, 0xcb, 0xbd));
            p.circle_stroke(c, 6.0 * u, Stroke::new((0.8 * u).max(0.5), Color32::from_rgb(0x7d, 0x77, 0x6c)));
            p.circle_filled(egui::pos2(c.x, c.y + 0.7 * u), 3.6 * u, Color32::from_rgb(0xbc, 0xb4, 0xa5));
            p.circle_filled(
                egui::pos2(c.x - 1.5 * u, c.y - 1.8 * u),
                1.2 * u,
                Color32::from_rgba_unmultiplied(255, 255, 255, 120),
            );
        }
    }

    // Grille: four rounded bars, the third one with a painted red segment.
    for row in 0..4 {
        let gr = egui::Rect::from_center_size(
            at(0.0, 15.4 + row as f32 * 3.75),
            egui::vec2(27.0 * u, 1.95 * u),
        );
        let radius = CornerRadius::same((1.0 * u).round().clamp(0.0, 12.0) as u8);
        p.rect_filled(gr, radius, Color32::from_rgb(0x21, 0x1f, 0x1c));
        p.rect_filled(
            egui::Rect::from_min_size(
                gr.min + egui::vec2(0.6 * u, 0.4 * u),
                egui::vec2((gr.width() - 1.2 * u).max(0.5), (gr.height() * 0.3).max(0.4)),
            ),
            CornerRadius::ZERO,
            Color32::from_rgba_unmultiplied(255, 255, 255, 32),
        );
        if row == 2 {
            p.rect_filled(
                egui::Rect::from_min_size(gr.min, egui::vec2(10.5 * u, gr.height())),
                radius,
                Color32::from_rgb(0xd9, 0x4a, 0x34),
            );
        }
    }
}

fn brand_logo(ui: &mut egui::Ui, playing: bool) -> egui::Response {
    let (rect, resp) = ui.allocate_exact_size(Vec2::new(40.0, 40.0), Sense::click());
    let p = ui.painter();
    if resp.hovered() || resp.has_focus() {
        p.rect_filled(rect, CornerRadius::same(10), with_alpha(pal().accent, 24));
        p.rect_stroke(
            rect,
            CornerRadius::same(10),
            Stroke::new(1.0_f32, pal().accent_line),
            StrokeKind::Inside,
        );
    }
    let center = rect.center() + Vec2::new(0.0, 3.0);
    paint_daruma(
        p,
        center,
        37.0,
        if playing { Some(pal().accent) } else { None },
    );
    resp
}

impl NativeApp {
    pub(super) fn top_bar(&mut self, ctx: &egui::Context) {
        egui::TopBottomPanel::top("topbar")
            .frame(
                Frame::new()
                    .fill(pal().panel)
                    .inner_margin(Margin::symmetric(12, 8)),
            )
            .show(ctx, |ui| {
                ui.horizontal(|ui| {
                    if brand_logo(ui, self.playing)
                        .on_hover_text("Start screen: new project, open a file, or load the built-in demo")
                        .clicked()
                    {
                        self.show_welcome = true;
                        self.welcome_pending = None;
                    }
                    ui.spacing_mut().item_spacing.x = 8.0;
                    ui.vertical(|ui| {
                        ui.spacing_mut().item_spacing.y = 0.0;
                        ui.label(
                            RichText::new("DARUMA")
                                .size(15.0)
                                .strong()
                                .color(pal().bright)
                                .extra_letter_spacing(1.8),
                        );
                        ui.label(
                            RichText::new("NATIVE TRACKER")
                                .size(8.5)
                                .color(pal().dim)
                                .extra_letter_spacing(1.4),
                        );
                    });
                    vsep(ui);
                    ui.vertical(|ui| {
                        ui.spacing_mut().item_spacing.y = 1.0;
                        ui.horizontal(|ui| {
                            ui.spacing_mut().item_spacing.x = 6.0;
                            ui.label(
                                RichText::new(truncate(&self.project.title(), 38))
                                    .size(14.0)
                                    .strong()
                                    .color(pal().text),
                            );
                            if self.dirty {
                                let (r, _) = ui.allocate_exact_size(Vec2::new(7.0, 7.0), Sense::hover());
                                ui.painter().circle_filled(r.center(), 3.0, pal().accent);
                            }
                        });
                        let file_line = match &self.path {
                            Some(p) => p
                                .file_name()
                                .map(|n| n.to_string_lossy().to_string())
                                .unwrap_or_else(|| p.display().to_string()),
                            None => tr("unsaved project"),
                        };
                        ui.label(RichText::new(file_line).size(10.0).color(pal().dim));
                    });

                    ui.with_layout(Layout::right_to_left(Align::Center), |ui| {
                        if btn(ui, "Prefs", self.show_prefs)
                            .on_hover_text("Preferences and session options")
                            .clicked()
                        {
                            self.show_prefs = !self.show_prefs;
                        }
                        if btn(ui, "Guide", self.show_guide)
                            .on_hover_text("Keyboard map and quick guide")
                            .clicked()
                        {
                            self.show_guide = !self.show_guide;
                        }
                        let mut pick_locale: Option<i18n::Locale> = None;
                        ui.menu_button(
                            RichText::new(tr("Language")).size(12.0).color(pal().text),
                            |ui| {
                                ui.set_min_width(156.0);
                                for loc in i18n::Locale::ALL {
                                    let selected = i18n::active_locale() == loc;
                                    let text = format!(
                                        "{}  {}",
                                        if selected { "✓" } else { " " },
                                        loc.label()
                                    );
                                    let resp = ui.add(
                                        egui::Button::new(
                                            RichText::new(text)
                                                .size(12.0)
                                                .color(if selected { pal().bright } else { pal().text }),
                                        )
                                        .fill(if selected {
                                            pal().accent_bg
                                        } else {
                                            Color32::TRANSPARENT
                                        })
                                        .stroke(Stroke::NONE)
                                        .corner_radius(5)
                                        .min_size(Vec2::new(156.0, 25.0)),
                                    );
                                    if resp.clicked() {
                                        pick_locale = Some(loc);
                                        ui.close_menu();
                                    }
                                }
                            },
                        );
                        if let Some(loc) = pick_locale {
                            i18n::set_locale(loc);
                            self.status = format!("{}: {}", tr("Language"), loc.label());
                        }
                        ui.add_space(4.0);
                        if btn(ui, "Save As", false)
                            .on_hover_text("Save to a new file (Cmd+Shift+S)")
                            .clicked()
                        {
                            self.save(true);
                        }
                        let save_ok = self.dirty || self.path.is_none();
                        if btn_enabled(ui, "Save", self.dirty, save_ok)
                            .on_hover_text("Save project (Cmd+S)")
                            .clicked()
                        {
                            self.save(false);
                        }
                        if btn(ui, "Open", false)
                            .on_hover_text("Open a .drmi project (Cmd+O)")
                            .clicked()
                        {
                            self.open_dialog();
                        }
                        vsep(ui);
                        let redo_ok = !self.redo.is_empty();
                        let undo_ok = !self.undo.is_empty();
                        if btn_enabled(ui, "Redo", false, redo_ok)
                            .on_hover_text(if redo_ok {
                                "Redo (Cmd+Shift+Z)".to_string()
                            } else {
                                tr("Nothing to redo")
                            })
                            .clicked()
                        {
                            self.redo();
                        }
                        if btn_enabled(ui, "Undo", false, undo_ok)
                            .on_hover_text(if undo_ok {
                                "Undo (Cmd+Z)".to_string()
                            } else {
                                tr("Nothing to undo")
                            })
                            .clicked()
                        {
                            self.undo();
                        }
                    });
                });

                ui.add_space(5.0);

                ui.horizontal(|ui| {
                    let play_label = if self.playing { "Stop" } else { "Play" };
                    if primary_btn(ui, play_label, self.playing)
                        .on_hover_text("Start or stop playback (Space)")
                        .clicked()
                    {
                        self.toggle_play();
                    }
                    vsep(ui);

                    ui.label(RichText::new("BPM").size(10.0).strong().color(pal().dim));
                    let mut bpm = self.project.bpm();
                    if ui
                        .add(
                            egui::DragValue::new(&mut bpm)
                                .speed(0.5)
                                .range(20.0..=999.0)
                                .max_decimals(2),
                        )
                        .on_hover_text("Tempo")
                        .changed()
                    {
                        self.project.set_bpm(bpm);
                        self.dirty = true;
                    }
                    ui.label(RichText::new("SPEED").size(10.0).strong().color(pal().dim));
                    let mut speed = self.project.speed();
                    if ui
                        .add(
                            egui::DragValue::new(&mut speed)
                                .speed(0.25)
                                .range(1.0..=24.0)
                                .max_decimals(1),
                        )
                        .on_hover_text("Speed: rows per beat")
                        .changed()
                    {
                        self.project.set_speed(speed);
                        self.dirty = true;
                    }
                    vsep(ui);

                    ui.label(RichText::new("OCT").size(10.0).strong().color(pal().dim));
                    if btn(ui, "-", false).on_hover_text("Octave down (-)").clicked() {
                        self.octave = (self.octave - 1).clamp(0, 9);
                    }
                    ui.label(
                        RichText::new(format!("{}", self.octave))
                            .monospace()
                            .strong()
                            .color(pal().accent),
                    );
                    if btn(ui, "+", false).on_hover_text("Octave up (=)").clicked() {
                        self.octave = (self.octave + 1).clamp(0, 9);
                    }
                    ui.label(RichText::new("STEP").size(10.0).strong().color(pal().dim));
                    let mut step = self.step;
                    if ui
                        .add(
                            egui::DragValue::new(&mut step)
                                .speed(0.2)
                                .range(0..=16),
                        )
                        .on_hover_text("Rows the cursor advances after a note (1 when 0)")
                        .changed()
                    {
                        self.step = step.clamp(0, 16);
                    }
                    vsep(ui);

                    if pill_button(ui, "EDIT", self.edit_mode, pal().accent)
                        .on_hover_text("When lit, note keys and hex digits edit cells")
                        .clicked()
                    {
                        self.edit_mode = !self.edit_mode;
                    }
                    if pill_button(ui, "FOLLOW", self.follow, pal().cyan)
                        .on_hover_text("Follow the playhead and switch patterns while playing")
                        .clicked()
                    {
                        self.follow = !self.follow;
                    }
                    if pill_button(ui, "LOOP", self.loop_song, pal().ok)
                        .on_hover_text("Loop the whole song")
                        .clicked()
                    {
                        let on = !self.loop_song;
                        self.set_loop_song(on);
                    }
                    if pill_button(ui, "PAT LOOP", self.loop_pattern, pal().yellow)
                        .on_hover_text("Repeat the selected order slot (enables pattern loop)")
                        .clicked()
                    {
                        let on = !self.loop_pattern;
                        self.set_loop_pattern(on);
                    }
                    if pill_button(ui, &tr("● MIDI rec"), self.midi_rec, pal().accent)
                        .on_hover_text(tr(
                            "Arm MIDI recording: while playing, incoming MIDI notes are held for the take window that opens on stop",
                        ))
                        .clicked()
                    {
                        let on = !self.midi_rec;
                        self.set_midi_rec(on);
                    }
                    vsep(ui);

                    ui.label(RichText::new("MASTER").size(10.0).strong().color(pal().dim));
                    ui.spacing_mut().slider_width = 88.0;
                    let mut master = self.project.master_gain();
                    if ui
                        .add(
                            egui::Slider::new(&mut master, 0.0..=1.4)
                                .show_value(false),
                        )
                        .on_hover_text("Master output level")
                        .changed()
                    {
                        self.project.set_master_gain(master);
                        let master = self.project.master_gain();
                        self.host.send(vec![json!({"t": "master", "v": master})]);
                        self.dirty = true;
                    }
                    ui.label(RichText::new(db_text(master)).size(10.0).color(pal().dim));
                    meter(ui, 62.0, 10.0, self.master_meter_level(), false, pal().ok);

                    ui.with_layout(Layout::right_to_left(Align::Center), |ui| {
                        let elapsed = if self.playing {
                            self.play_started
                                .map(|s| s.elapsed().as_secs_f64())
                                .unwrap_or(0.0)
                        } else {
                            0.0
                        };
                        ui.label(
                            RichText::new(format!(
                                "{} / {}",
                                fmt_time(elapsed),
                                fmt_time(self.play_total)
                            ))
                            .monospace()
                            .size(11.0)
                            .color(pal().dim),
                        );
                        let clock = match self.playhead() {
                            Some((oi, row)) => format!("ORD {:02X}  ROW {:02X}", oi, row),
                            None => "ORD --  ROW --".into(),
                        };
                        ui.label(
                            RichText::new(clock)
                                .monospace()
                                .size(11.0)
                                .strong()
                                .color(if self.playing { pal().accent } else { pal().dim }),
                        );
                    });
                });
            });
    }

    pub(super) fn status_bar(&mut self, ctx: &egui::Context) {
        egui::TopBottomPanel::bottom("statusbar")
            .frame(
                Frame::new()
                    .fill(pal().panel)
                    .inner_margin(Margin::symmetric(12, 5)),
            )
            .show(ctx, |ui| {
                ui.horizontal(|ui| {
                    let (rect, _) = ui.allocate_exact_size(Vec2::new(9.0, 9.0), Sense::hover());
                    let bad = self.status.contains("not reachable")
                        || self.status.contains("failed")
                        || self.status.contains("Could not")
                        || self.status.contains("crashed")
                        || self.status.contains("disconnected");
                    let dot = if bad {
                        pal().accent
                    } else if self.playing || self.host_online {
                        pal().ok
                    } else {
                        pal().dim_2
                    };
                    ui.painter().circle_filled(rect.center(), 3.5, dot);
                    ui.label(
                        RichText::new(truncate(&self.status, 96))
                            .size(11.0)
                            .color(pal().text_2),
                    );
                    ui.with_layout(Layout::right_to_left(Align::Center), |ui| {
                        ui.label(
                            RichText::new(if self.host_online { "edo-host · online" } else { "edo-host · offline" })
                                .size(10.5)
                                .color(if self.host_online { pal().ok } else { pal().dim_2 }),
                        );
                        if let Some(p) = &self.path {
                            ui.label(RichText::new("·").size(10.5).color(pal().dim_2));
                            let name = p
                                .file_name()
                                .map(|n| n.to_string_lossy().to_string())
                                .unwrap_or_else(|| p.display().to_string());
                            ui.label(RichText::new(truncate(&name, 30)).size(10.5).color(pal().dim));
                        }
                    });
                });
            });
    }

    pub(super) fn left_panel(&mut self, ctx: &egui::Context) {
        if self.panels.left_min {
            egui::SidePanel::left("left_rail_min")
                .resizable(false)
                .exact_width(30.0)
                .frame(Frame::new().fill(pal().panel).inner_margin(Margin::symmetric(4, 10)))
                .show(ctx, |ui| {
                    // The whole folded strip is one click target that restores it.
                    let (rect, resp) = ui.allocate_exact_size(ui.available_size(), Sense::click());
                    let hovered = resp.hovered();
                    let c = pal();
                    let p = ui.painter();
                    let btn = Rect::from_center_size(
                        egui::pos2(rect.center().x, rect.top() + 10.0),
                        Vec2::splat(22.0),
                    );
                    if resp.is_pointer_button_down_on() {
                        p.rect_filled(btn, CornerRadius::same(4), c.accent_bg);
                    } else if hovered {
                        p.rect_filled(btn, CornerRadius::same(4), c.panel_2);
                    }
                    paint_fold_chevron(
                        p,
                        btn.center(),
                        FoldDir::Right,
                        if hovered { c.bright } else { c.dim },
                    );
                    let bar = Rect::from_center_size(
                        egui::pos2(rect.center().x, rect.top() + 34.0),
                        Vec2::new(2.0, 24.0),
                    );
                    p.rect_filled(bar, CornerRadius::same(1), c.accent);
                    paint_stacked_label(
                        p,
                        rect.center().x,
                        rect.top() + 56.0,
                        &tr("Panels").to_uppercase(),
                        9.0,
                        c.dim_2,
                    );
                    if resp.clicked() {
                        self.panels.left_min = false;
                    }
                    resp.on_hover_text("Restore left panels");
                });
            return;
        }
        egui::SidePanel::left("left_rail")
            .resizable(false)
            .exact_width(274.0)
            .frame(Frame::new().fill(pal().bg).inner_margin(Margin::symmetric(10, 10)))
            .show(ctx, |ui| {
                ui.horizontal(|ui| {
                    ui.label(
                        RichText::new(tr("Panels").to_uppercase())
                            .size(9.5)
                            .strong()
                            .color(pal().dim_2)
                            .extra_letter_spacing(0.8),
                    );
                    ui.with_layout(Layout::right_to_left(Align::Center), |ui| {
                        if fold_button(ui, FoldDir::Left, "Minimize left panels").clicked() {
                            self.panels.left_min = true;
                        }
                    });
                });
                ui.add_space(4.0);
                egui::ScrollArea::vertical()
                    .id_salt("left_scroll")
                    .auto_shrink([false, false])
                    .show(ui, |ui| {
                        self.tuning_card(ui);
                        ui.add_space(8.0);
                        self.order_card(ui);
                        ui.add_space(8.0);
                        self.instruments_card(ui);
                        ui.add_space(8.0);
                        self.song_card(ui);
                    });
            });
    }

    /// Header row of a foldable left card. The whole row is the click target,
    /// like a Reason device header; returns true when the row was clicked.
    fn card_header(
        ui: &mut egui::Ui,
        id: &str,
        title: &str,
        open: bool,
        badge_text: Option<(&str, Color32, Color32)>,
    ) -> bool {
        let dir = if open { FoldDir::Down } else { FoldDir::Right };
        let row = ui.horizontal(|ui| {
            fold_icon(ui, dir, pal().dim);
            section(ui, title);
            ui.with_layout(Layout::right_to_left(Align::Center), |ui| {
                if let Some((text, fg, bg)) = badge_text {
                    badge(ui, text, fg, bg);
                }
            });
        });
        let rect = row.response.rect;
        let resp = ui.interact(rect, ui.id().with(("card_header", id)), Sense::click());
        if resp.hovered() {
            // Repaint the chevron bright over the dim one while hovered.
            paint_fold_chevron(
                ui.painter(),
                egui::pos2(rect.left() + 9.0, rect.center().y),
                dir,
                pal().bright,
            );
        }
        resp.on_hover_text(if open {
            format!("Minimize {title}")
        } else {
            format!("Restore {title}")
        })
        .clicked()
    }

    fn tuning_card(&mut self, ui: &mut egui::Ui) {
        enum Act {
            Apply(crate::tuning::Tuning, String),
            Edit(crate::tuning::Tuning),
            NewTuning,
            LoadScl,
            LoadKbm,
            RemoveBank(String),
            Rename(String),
            Root(f64),
            Period(f64),
            Divisions(f64),
            Notation(crate::notation::Notation),
            Column(crate::notation::Notation),
            ExploreScale,
        }
        let mut pending: Vec<Act> = Vec::new();
        let t = self.project.tuning();
        let open = self.panels.tuning_open;
        let mut toggle = false;
        card(ui, |ui| {
            let badge_text = if t.is_scale() {
                format!("{:.0} STEPS", t.divisions.round())
            } else {
                format!("{:.0}-EDO", t.divisions.round())
            };
            if Self::card_header(
                ui,
                "tuning",
                "Tuning",
                open,
                Some((&badge_text, pal().ok_text, pal().ok_bg)),
            ) {
                toggle = true;
            }
            if !open {
                return;
            }
            ui.add_space(2.0);
            let mut name = t.name.clone();
            if ui
                .add(
                    egui::TextEdit::singleline(&mut name)
                        .desired_width(f32::INFINITY)
                        .hint_text(tr("Tuning name")),
                )
                .on_hover_text("Rename this tuning")
                .changed()
            {
                pending.push(Act::Rename(name));
            }
            ui.label(
                RichText::new(crate::tuning::info_line(&t))
                    .size(9.5)
                    .color(pal().dim),
            );
            ui.add_space(3.0);

            let is_edo = !t.is_scale();
            let active_edo = if is_edo {
                format!("{:.0}", t.divisions)
            } else {
                "—".into()
            };
            egui::CollapsingHeader::new(format!("{} · {}", tr("Equal division"), active_edo))
                .id_salt(("tune_edo_group", if is_edo { t.divisions.round() as i64 } else { -1 }))
                .default_open(is_edo)
                .show(ui, |ui| {
                    ui.horizontal_wrapped(|ui| {
                        ui.spacing_mut().item_spacing = Vec2::new(3.0, 3.0);
                        for n in crate::tuning::EDO_PRESETS {
                            let active = is_edo && (t.divisions - n as f64).abs() < 1e-6;
                            if pill_button(ui, &n.to_string(), active, pal().accent)
                                .on_hover_text(format!("{n} equal divisions of the octave"))
                                .clicked()
                            {
                                let mut next = crate::tuning::edotuning(n as f64);
                                next.root_hz = t.root_hz;
                                next.period_cents = t.period_cents;
                                let message = format!("Tuning: {}", next.name);
                                pending.push(Act::Apply(next, message));
                            }
                        }
                    });
                });

            let active_system = crate::tuning::TUNING_SYSTEMS
                .iter()
                .find(|s| t.name == crate::tuning::system_tuning(s.id, t.root_hz).name);
            let system_label = active_system
                .map(|s| s.name.to_string())
                .unwrap_or_else(|| "—".into());
            egui::CollapsingHeader::new(format!("{} · {}", tr("Temperament"), system_label))
                .id_salt(("tune_system_group", active_system.map(|s| s.id).unwrap_or("")))
                .default_open(active_system.is_some())
                .show(ui, |ui| {
                    ui.horizontal_wrapped(|ui| {
                        ui.spacing_mut().item_spacing = Vec2::new(3.0, 3.0);
                        for s in &crate::tuning::TUNING_SYSTEMS {
                            let active = active_system.is_some_and(|a| a.id == s.id);
                            if pill_button(ui, s.name, active, pal().accent)
                                .on_hover_text(s.title)
                                .clicked()
                            {
                                let next = crate::tuning::system_tuning(s.id, t.root_hz);
                                let message = format!("Tuning: {}", next.name);
                                pending.push(Act::Apply(next, message));
                            }
                        }
                    });
                });

            let active_maqam = if t.is_scale() {
                crate::tuning::MAQAMAT
                    .iter()
                    .find(|m| t.name.strip_prefix("Maqam ") == Some(m.name))
            } else {
                None
            };
            let maqam_label = active_maqam
                .map(|m| m.name.to_string())
                .unwrap_or_else(|| "—".into());
            egui::CollapsingHeader::new(format!("{} · {}", tr("Maqam"), maqam_label))
                .id_salt(("tune_maqam_group", active_maqam.map(|m| m.id).unwrap_or("")))
                .default_open(active_maqam.is_some())
                .show(ui, |ui| {
                    ui.horizontal_wrapped(|ui| {
                        ui.spacing_mut().item_spacing = Vec2::new(3.0, 3.0);
                        for m in &crate::tuning::MAQAMAT {
                            let active = active_maqam.is_some_and(|a| a.id == m.id);
                            if pill_button(ui, m.name, active, pal().accent)
                                .on_hover_text(format!(
                                    "Maqam {} as a seven-note scale, degrees in 24-EDO (50¢ steps)",
                                    m.name
                                ))
                                .clicked()
                            {
                                let next = crate::tuning::maqam_tuning(m, t.root_hz);
                                let message = format!("Tuning: {}", next.name);
                                pending.push(Act::Apply(next, message));
                            }
                        }
                    });
                });

            let bank_count = self.tuning_bank.len();
            egui::CollapsingHeader::new(format!("{} · {}", tr("My tunings"), bank_count))
                .id_salt("tune_bank_group")
                .default_open(false)
                .show(ui, |ui| {
                    if self.tuning_bank.is_empty() {
                        ui.label(
                            RichText::new("Save a tuning here to reuse it across songs.")
                                .size(10.0)
                                .color(pal().dim_2),
                        );
                    } else {
                        for saved in &self.tuning_bank {
                            ui.horizontal_wrapped(|ui| {
                                ui.spacing_mut().item_spacing = Vec2::new(3.0, 3.0);
                                let active = t.name == saved.tuning.name;
                                let label = truncate(&saved.tuning.name, 20);
                                if pill_button(ui, &label, active, pal().accent)
                                    .on_hover_text(format!(
                                        "{} — click to load",
                                        crate::tuning::tuning_summary(&saved.tuning)
                                    ))
                                    .clicked()
                                {
                                    pending.push(Act::Apply(
                                        saved.tuning.clone(),
                                        format!("Tuning applied: {}", saved.tuning.name),
                                    ));
                                }
                                if pill_button(ui, "×", false, pal().accent)
                                    .on_hover_text(format!(
                                        "Remove {} from My tunings",
                                        saved.tuning.name
                                    ))
                                    .clicked()
                                {
                                    pending.push(Act::RemoveBank(saved.id.clone()));
                                }
                            });
                        }
                    }
                    ui.horizontal_wrapped(|ui| {
                        ui.spacing_mut().item_spacing = Vec2::new(3.0, 3.0);
                        if pill_button(ui, "New tuning…", false, pal().accent)
                            .on_hover_text("Start a fresh 12-EDO tuning in the editor")
                            .clicked()
                        {
                            pending.push(Act::NewTuning);
                        }
                        if pill_button(ui, "Save current tuning…", false, pal().accent)
                            .on_hover_text("Open the tuning editor with the current tuning")
                            .clicked()
                        {
                            pending.push(Act::Edit(t.clone()));
                        }
                    });
                });

            ui.add_space(3.0);
            ui.horizontal(|ui| {
                ui.label(
                    RichText::new(tr("First column"))
                        .size(9.5)
                        .color(pal().dim_2),
                );
                ui.with_layout(Layout::right_to_left(Align::Center), |ui| {
                    egui::ComboBox::from_id_salt("tune_first_column")
                        .selected_text(self.notation.label())
                        .width(170.0)
                        .show_ui(ui, |ui| {
                            ui.spacing_mut().item_spacing.y = 1.0;
                            ui.spacing_mut().combo_height = 420.0;
                            for choice in crate::notation::Notation::ALL {
                                if ui
                                    .selectable_label(self.notation == choice, choice.label())
                                    .clicked()
                                {
                                    pending.push(Act::Notation(choice));
                                }
                            }
                        });
                });
            })
            .response
            .on_hover_text("The spelling in the first note column");
            let column_count = 1 + self.notation_columns.len();
            egui::CollapsingHeader::new(format!(
                "More note columns \u{b7} {column_count}"
            ))
            .id_salt("tune_columns_group")
            .default_open(false)
            .show(ui, |ui| {
                ui.horizontal_wrapped(|ui| {
                    ui.spacing_mut().item_spacing = Vec2::new(3.0, 3.0);
                    for choice in crate::notation::Notation::ALL {
                        if choice == self.notation {
                            continue;
                        }
                        let on = self.notation_columns.contains(&choice);
                        if pill_button(ui, choice.label(), on, pal().accent)
                            .on_hover_text(format!(
                                "{} a {} column beside the first",
                                if on { "Remove" } else { "Add" },
                                choice.label()
                            ))
                            .clicked()
                        {
                            pending.push(Act::Column(choice));
                        }
                    }
                });
            });

            ui.add_space(3.0);
            egui::Grid::new("tuning_edit_grid")
                .num_columns(4)
                .spacing(Vec2::new(6.0, 4.0))
                .show(ui, |ui| {
                    ui.label(RichText::new(tr("Divisions")).size(9.5).color(pal().dim_2));
                    let mut div = if t.is_scale() {
                        t.degrees_per_period()
                    } else {
                        t.divisions
                    };
                    if ui
                        .add_enabled(
                            is_edo,
                            egui::DragValue::new(&mut div)
                                .speed(0.2)
                                .range(1.0..=if is_edo { 64.0 } else { 1024.0 })
                                .max_decimals(0),
                        )
                        .on_hover_text(if is_edo {
                            format!("1 to {} equal divisions of the period", crate::tuning::MAX_EDO)
                        } else {
                            "Notes in this scale — edit the steps in the tuning editor".to_string()
                        })
                        .changed()
                    {
                        let n = if is_edo {
                            div.round().clamp(1.0, 64.0)
                        } else {
                            div.round().clamp(1.0, 1024.0)
                        };
                        pending.push(Act::Divisions(n));
                    }
                    ui.label(RichText::new(tr("Period")).size(9.5).color(pal().dim_2));
                    let mut ratio = 2f64.powf(t.period_cents / 1200.0);
                    if ui
                        .add(
                            egui::DragValue::new(&mut ratio)
                                .speed(0.01)
                                .range(1.01..=8.0)
                                .max_decimals(3),
                        )
                        .on_hover_text(format!(
                            "Period ratio · {:.1}¢ (2 is an octave, 3 is a tritave)",
                            t.period_cents
                        ))
                        .changed()
                    {
                        let r = ratio.clamp(1.01, 8.0);
                        pending.push(Act::Period(1200.0 * r.log2()));
                    }
                    ui.end_row();
                    ui.label(RichText::new(tr("Root")).size(9.5).color(pal().dim_2));
                    let mut root = t.root_hz;
                    if ui
                        .add(
                            egui::DragValue::new(&mut root)
                                .speed(0.01)
                                .range(1.0..=20000.0)
                                .max_decimals(3)
                                .suffix(" Hz"),
                        )
                        .on_hover_text("Root frequency of the tuning")
                        .changed()
                    {
                        pending.push(Act::Root(root.clamp(1.0, 20000.0)));
                    }
                    ui.label(RichText::new(tr("Scale")).size(9.5).color(pal().dim_2));
                    ui.label(
                        RichText::new(tr(if t.is_scale() {
                            "custom steps"
                        } else {
                            "equal steps"
                        }))
                        .size(10.0)
                        .color(pal().cyan),
                    );
                    ui.end_row();
                });
            ui.add_space(3.0);
            ui.horizontal_wrapped(|ui| {
                ui.spacing_mut().item_spacing = Vec2::new(3.0, 3.0);
                if pill_button(ui, "Load .scl", false, pal().accent)
                    .on_hover_text("Load a Scala scale file: any number of notes, in cents or ratios")
                    .clicked()
                {
                    pending.push(Act::LoadScl);
                }
                if pill_button(ui, "Load .kbm", false, pal().accent)
                    .on_hover_text("Scala keyboard mapping: which MIDI key plays which degree")
                    .clicked()
                {
                    pending.push(Act::LoadKbm);
                }
                if t.kbm.is_some()
                    && pill_button(ui, "✕ map", false, pal().accent)
                        .on_hover_text("Forget the keyboard mapping")
                        .clicked()
                {
                    let mut next = t.clone();
                    next.kbm = None;
                    pending.push(Act::Apply(
                        next,
                        format!("Tuning: {} · keyboard map cleared", t.name),
                    ));
                }
                if pill_button(ui, "Edit tuning…", false, pal().accent)
                    .on_hover_text(
                        "Author steps, period, root and a keyboard map; save or export .scl and .kbm",
                    )
                    .clicked()
                {
                    pending.push(Act::Edit(t.clone()));
                }
                if pill_button(
                    ui,
                    &tr("Scale explorer…"),
                    self.scale_explorer.open,
                    pal().accent,
                )
                .on_hover_text(
                    "Every degree of this tuning: cents, the nearest simple ratio, the nearest 12-TET note and the gap to it, and the maqam degree where one names the pitch \u{2014} click a row to hear it",
                )
                .clicked()
                {
                    pending.push(Act::ExploreScale);
                }
            });
            if let Some(kbm) = &t.kbm {
                ui.label(
                    RichText::new(crate::tuning::kbm_summary(kbm))
                        .size(9.5)
                        .color(pal().dim),
                );
            }
            ui.add_space(4.0);

            let dpo = t.degrees_per_period().max(1.0);
            let n = dpo.round().clamp(1.0, 999.0) as i64;
            let cells = n.min(16);
            let step = if cells == 0 { 1 } else { ((n + cells - 1) / cells).max(1) };
            let cols = if n <= 12 { 6 } else { 8 };
            ui.scope(|ui| {
                ui.spacing_mut().item_spacing = Vec2::new(3.0, 3.0);
                egui::Grid::new("tuning_pad").spacing(Vec2::new(3.0, 3.0)).show(ui, |ui| {
                    for i in 0..cells {
                        let class = (i * step).min(n - 1);
                        let degree = self.octave as f64 * dpo + class as f64;
                        let label = crate::notation::note_label(&t, degree, self.notation);
                        let hot = (class % dpo.round() as i64) % 4 == 0;
                        let fill = if hot { pal().panel_2 } else { pal().well };
                        let resp = ui
                            .add(
                                egui::Button::new(
                                    RichText::new(label)
                                        .monospace()
                                        .size(10.5)
                                        .color(if hot { pal().text } else { pal().dim }),
                                )
                                .fill(fill)
                                .stroke(Stroke::new(1.0_f32, pal().line_soft))
                                .corner_radius(5)
                                .min_size(Vec2::new(34.0, 25.0)),
                            )
                            .on_hover_text(format!(
                                "Degree {:.0} · {:.2} Hz - click to write a note at the cursor",
                                degree,
                                self.project.degree_to_hz(degree)
                            ));
                        if resp.clicked() {
                            self.write_degree(degree);
                        }
                        if (i + 1) % cols == 0 {
                            ui.end_row();
                        }
                    }
                });
            });
            ui.add_space(4.0);
            let cur_deg = self
                .project
                .cell_note(self.pattern, self.cursor_row, self.cursor_track)
                .unwrap_or(self.octave as f64 * dpo);
            ui.horizontal(|ui| {
                ui.label(
                    RichText::new(format!(
                        "Cursor {}",
                        crate::notation::note_label(&t, cur_deg, self.notation)
                    ))
                    .size(10.5)
                    .color(pal().dim),
                )
                .on_hover_text(crate::notation::degree_info(&t, cur_deg, self.notation));
                ui.with_layout(Layout::right_to_left(Align::Center), |ui| {
                    ui.label(
                        RichText::new(format!(
                            "{:.2} Hz · deg {:.0}",
                            self.project.degree_to_hz(cur_deg),
                            cur_deg.round()
                        ))
                        .monospace()
                        .size(10.0)
                        .color(pal().cyan),
                    );
                });
            });
        });
        if toggle {
            self.panels.tuning_open = !open;
        }

        for act in pending {
            match act {
                Act::Apply(tuning, message) => self.apply_tuning(tuning, Some(message)),
                Act::Edit(tuning) => {
                    self.close_floating_windows();
                    self.open_tuning_editor(tuning);
                }
                Act::NewTuning => {
                    let mut next = crate::tuning::edotuning(12.0);
                    next.name = "Untitled tuning".into();
                    self.close_floating_windows();
                    self.open_tuning_editor(next);
                }
                Act::LoadScl => self.load_scale_dialog(),
                Act::LoadKbm => self.load_kbm_dialog(),
                Act::RemoveBank(id) => {
                    let name = self
                        .tuning_bank
                        .iter()
                        .find(|e| e.id == id)
                        .map(|e| e.tuning.name.clone())
                        .unwrap_or_default();
                    if crate::tuning::delete_saved_tuning(&mut self.tuning_bank, &id) {
                        self.status = format!("Removed {name} from My tunings");
                    } else {
                        self.status = "Could not update My tunings".into();
                    }
                }
                Act::Rename(name) => {
                    let trimmed = name.trim();
                    if !trimmed.is_empty() && trimmed != self.project.tuning_name() {
                        self.begin_edit_undo("tuning_name");
                        self.project.set_tuning_name(trimmed);
                        self.dirty = true;
                    }
                }
                Act::Root(hz) => {
                    self.begin_edit_undo("tuning_root");
                    self.project.set_tuning_root_hz(hz);
                    self.dirty = true;
                    self.send_tuning();
                }
                Act::Period(cents) => {
                    self.begin_edit_undo("tuning_period");
                    let mut next = self.project.tuning();
                    next.period_cents = cents;
                    self.project.set_tuning(&next);
                    self.dirty = true;
                    self.send_tuning();
                }
                Act::                Divisions(n) => {
                    self.begin_edit_undo("tuning_div");
                    let mut next = crate::tuning::edotuning(n);
                    next.root_hz = t.root_hz;
                    next.period_cents = t.period_cents;
                    let message = format!("Tuning: {}", next.name);
                    self.project.set_tuning(&next);
                    self.dirty = true;
                    self.status = message;
                    self.send_tuning();
                }
                Act::Notation(notation) => self.set_notation(notation),
                Act::Column(notation) => self.toggle_notation_column(notation),
                Act::ExploreScale => {
                    self.drop_piano();
                    self.drop_spiral_hold();
                    self.close_spiral();
                    self.close_rhythm();
                    self.drop_chord_hold();
                    self.chord_wheel.open = false;
                    self.chord_wheel.hover = -1;
                    self.chord_library.open = false;
                    self.scale_explorer.open = true;
                    self.scale_explorer.selected = None;
                }
            }
        }
    }

    fn order_card(&mut self, ui: &mut egui::Ui) {
        let mut add_progression: Option<crate::chordlibrary::SavedProgression> = None;
        let open = self.panels.order_open;
        let mut toggle = false;
        card(ui, |ui| {
            let n = self.project.order().len();
            let badge_text = format!("{n} SLOTS");
            if Self::card_header(
                ui,
                "order",
                "Order & pattern",
                open,
                Some((&badge_text, pal().dim, pal().panel_2)),
            ) {
                toggle = true;
            }
            if !open {
                return;
            }
            ui.add_space(2.0);
            let order = self.project.order();
            let order_len = order.len();
            let mut select: Option<usize> = None;
            egui::ScrollArea::vertical()
                .id_salt("order_list")
                .max_height(148.0)
                .auto_shrink([false, false])
                .show(ui, |ui| {
                    if order.is_empty() {
                        ui.add_space(6.0);
                        ui.label(
                            RichText::new("Order is empty. Add a slot below.")
                                .size(11.0)
                                .color(pal().dim),
                        );
                        ui.add_space(6.0);
                    }
                    for (slot, pat) in order.iter().enumerate() {
                        let name = self.project.pattern_name(*pat);
                        let rows = self.project.pattern_rows(*pat);
                        let selected = slot == self.selected_order && *pat == self.pattern;
                        let (rect, resp) = ui.allocate_exact_size(
                            Vec2::new(ui.available_width(), 27.0),
                            Sense::click(),
                        );
                        let fill = if selected {
                            pal().accent_bg
                        } else if resp.hovered() {
                            pal().panel_2
                        } else {
                            pal().list_row
                        };
                        let p = ui.painter();
                        p.rect_filled(rect, CornerRadius::same(5), fill);
                        if selected {
                            p.rect_stroke(
                                rect,
                                CornerRadius::same(5),
                                Stroke::new(1.0_f32, pal().accent_line),
                                StrokeKind::Inside,
                            );
                        }
                        let stripe = Rect::from_min_size(rect.min, Vec2::new(3.0, rect.height()));
                        p.rect_filled(stripe, CornerRadius::same(1), track_color(slot));
                        p.text(
                            egui::pos2(rect.left() + 10.0, rect.center().y),
                            Align2::LEFT_CENTER,
                            format!("{slot:02X}"),
                            mono(10.5),
                            if selected { pal().accent } else { pal().dim },
                        );
                        p.text(
                            egui::pos2(rect.left() + 38.0, rect.center().y),
                            Align2::LEFT_CENTER,
                            truncate(&name, 17),
                            prop(12.0),
                            if selected { pal().bright } else { pal().text },
                        );
                        p.text(
                            egui::pos2(rect.right() - 7.0, rect.center().y),
                            Align2::RIGHT_CENTER,
                            format!("{rows}r"),
                            mono(10.0),
                            pal().dim,
                        );
                        if resp.clicked() {
                            select = Some(slot);
                        }
                    }
                });
            if let Some(slot) = select {
                self.select_order_slot(slot);
            }
            // Saved progressions sit beside the order: a chip appends one
            // copied pattern per step, with each chord written at row 0.
            ui.add_space(3.0);
            let progressions = self.chord_library.data.progressions.clone();
            if progressions.is_empty() {
                ui.label(
                    RichText::new("Save a progression in the chord library.")
                        .size(9.5)
                        .color(pal().dim_2),
                );
            } else {
                ui.label(
                    RichText::new("PROGRESSIONS")
                        .size(9.0)
                        .color(pal().dim_2)
                        .extra_letter_spacing(0.8),
                );
                ui.horizontal_wrapped(|ui| {
                    ui.spacing_mut().item_spacing.x = 3.0;
                    for progression in &progressions {
                        let steps = progression.steps.len();
                        if btn(ui, &truncate(&progression.name, 14), false)
                            .on_hover_text(format!(
                                "Append {} step{} from {} to the order (one copied pattern per step)",
                                steps,
                                if steps == 1 { "" } else { "s" },
                                progression.name
                            ))
                            .clicked()
                        {
                            add_progression = Some(progression.clone());
                        }
                    }
                });
            }
            ui.add_space(4.0);
            if btn(ui, "Chord library…", false)
                .on_hover_text(
                    "Save voicings and progressions, load a voicing into the wheel, or add a progression to the order",
                )
                .clicked()
            {
                self.drop_piano();
                self.drop_spiral_hold();
                self.close_spiral();
                self.chord_wheel.open = false;
                self.chord_wheel.hover = -1;
                if !self.chord_wheel.hold {
                    self.stop_chord_audition();
                }
                self.chord_library.open = true;
            }
            ui.add_space(2.0);
            ui.horizontal(|ui| {
                if btn(ui, "+ Slot", false)
                    .on_hover_text("Append the current pattern to the order")
                    .clicked()
                {
                    self.add_current_to_order();
                }
                if btn(ui, "-", false)
                    .on_hover_text("Remove the selected order slot")
                    .clicked()
                {
                    self.remove_selected_order();
                }
                if btn(ui, "Up", false).on_hover_text("Move slot up").clicked()
                    && self.selected_order > 0
                {
                    self.push_undo();
                    if self.project.move_order_slot(self.selected_order, -1) {
                        self.selected_order -= 1;
                        self.dirty = true;
                    } else {
                        self.undo.pop();
                    }
                }
                if btn(ui, "Down", false).on_hover_text("Move slot down").clicked()
                    && self.selected_order + 1 < order_len
                {
                    self.push_undo();
                    if self.project.move_order_slot(self.selected_order, 1) {
                        self.selected_order += 1;
                        self.dirty = true;
                    } else {
                        self.undo.pop();
                    }
                }
                ui.with_layout(Layout::right_to_left(Align::Center), |ui| {
                    if btn(ui, "New Pat", false)
                        .on_hover_text("Add a new pattern and order slot")
                        .clicked()
                    {
                        self.new_pattern();
                    }
                });
            });
            ui.horizontal(|ui| {
                if btn(ui, "Duplicate", false)
                    .on_hover_text("Duplicate this pattern with all notes and automation")
                    .clicked()
                {
                    self.duplicate_current_pattern();
                }
                ui.with_layout(Layout::right_to_left(Align::Center), |ui| {
                    let mut rows = self.project.pattern_rows(self.pattern) as i64;
                    if ui
                        .add(
                            egui::DragValue::new(&mut rows)
                                .speed(0.5)
                                .range(1..=1024),
                        )
                        .on_hover_text("Pattern length in rows")
                        .changed()
                    {
                        self.project.set_pattern_rows(self.pattern, rows.max(1) as usize);
                        self.clamp_state();
                        self.dirty = true;
                    }
                    ui.label(RichText::new("Rows").size(10.5).color(pal().dim));
                });
            });
            ui.add_space(2.0);
            let count = self.project.pattern_count();
            ui.horizontal(|ui| {
                ui.label(RichText::new("Pattern").size(10.0).color(pal().dim));
                let current = if count > 0 {
                    format!("{:02} · {}", self.pattern, self.project.pattern_name(self.pattern))
                } else {
                    "none".into()
                };
                egui::ComboBox::from_id_salt("left_pattern_pick")
                    .selected_text(truncate(&current, 22))
                    .width(170.0)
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
            });
            if count > 0 {
                let mut name = self.project.pattern_name(self.pattern);
                if ui
                    .add(
                        egui::TextEdit::singleline(&mut name)
                            .desired_width(f32::INFINITY)
                            .hint_text("Pattern name"),
                    )
                    .on_hover_text("Rename this pattern")
                    .changed()
                {
                    self.project.set_pattern_name(self.pattern, &name);
                    self.dirty = true;
                }
            }
        });
        if toggle {
            self.panels.order_open = !open;
        }
        if let Some(progression) = add_progression {
            self.add_progression_to_order(&progression);
        }
    }

    fn instruments_card(&mut self, ui: &mut egui::Ui) {
        let open = self.panels.instruments_open;
        let mut toggle = false;
        card(ui, |ui| {
            let badge_text = format!("{}", self.project.instrument_count());
            if Self::card_header(
                ui,
                "instruments",
                "Instruments",
                open,
                Some((&badge_text, pal().dim, pal().panel_2)),
            ) {
                toggle = true;
            }
            if !open {
                return;
            }
            ui.add_space(2.0);
            let count = self.project.instrument_count();
            let mut pick: Option<usize> = None;
            egui::ScrollArea::vertical()
                .id_salt("inst_list")
                .max_height(142.0)
                .auto_shrink([false, false])
                .show(ui, |ui| {
                    if count == 0 {
                        ui.add_space(6.0);
                        ui.label(RichText::new("No instruments. Create one below.").size(11.0).color(pal().dim));
                        ui.add_space(6.0);
                    }
                    for i in 0..count {
                        let name = self.project.instrument_name(i);
                        let is_sample = self.project.instrument_is_sample(i);
                        let selected = i == self.instrument;
                        let (rect, resp) = ui.allocate_exact_size(
                            Vec2::new(ui.available_width(), 26.0),
                            Sense::click(),
                        );
                        let fill = if selected {
                            pal().accent_bg
                        } else if resp.hovered() {
                            pal().panel_2
                        } else {
                            pal().list_row
                        };
                        let p = ui.painter();
                        p.rect_filled(rect, CornerRadius::same(5), fill);
                        if selected {
                            p.rect_stroke(
                                rect,
                                CornerRadius::same(5),
                                Stroke::new(1.0_f32, pal().accent_line),
                                StrokeKind::Inside,
                            );
                        }
                        p.circle_filled(
                            egui::pos2(rect.left() + 11.0, rect.center().y),
                            4.0,
                            instrument_color(i),
                        );
                        p.text(
                            egui::pos2(rect.left() + 22.0, rect.center().y),
                            Align2::LEFT_CENTER,
                            format!("{i:02X}"),
                            mono(10.0),
                            pal().dim,
                        );
                        p.text(
                            egui::pos2(rect.left() + 48.0, rect.center().y),
                            Align2::LEFT_CENTER,
                            truncate(&name, 16),
                            prop(12.5),
                            if selected { pal().bright } else { pal().text },
                        );
                        p.text(
                            egui::pos2(rect.right() - 7.0, rect.center().y),
                            Align2::RIGHT_CENTER,
                            if is_sample { "SMP" } else { "OSC" },
                            mono(9.0),
                            if is_sample { pal().cyan } else { pal().dim_2 },
                        );
                        if resp.clicked() {
                            pick = Some(i);
                        }
                    }
                });
            if let Some(i) = pick {
                self.instrument = i;
            }
            ui.add_space(4.0);
            ui.horizontal(|ui| {
                if btn(ui, "+ New", false).on_hover_text("Add an oscillator instrument").clicked() {
                    self.push_undo();
                    let (idx, track) = self.project.add_instrument("");
                    self.focus_new_instrument(idx, track);
                    self.inst_tab = InstTab::Sound;
                    self.dirty = true;
                    self.status = format!("New instrument {}", self.project.instrument_name(idx));
                }
                if btn(ui, "Dup", false).on_hover_text("Duplicate the selected instrument").clicked()
                    && count > 0
                {
                    self.push_undo();
                    if let Some((idx, track)) = self.project.duplicate_instrument(self.instrument) {
                        self.focus_new_instrument(idx, track);
                        self.dirty = true;
                        self.status = format!("Duplicated -> {}", self.project.instrument_name(idx));
                    }
                }
                if btn(ui, "-", false).on_hover_text("Remove the selected instrument").clicked() {
                    if count > 1 {
                        self.push_undo();
                        let idx = self.instrument;
                        if self.project.remove_instrument(idx) {
                            self.instrument = idx.min(self.project.instrument_count() - 1);
                            self.clamp_state();
                            self.dirty = true;
                            self.status = "Removed instrument".into();
                        }
                    } else {
                        self.status = "A song needs at least one instrument".into();
                    }
                }
            });
        });
        if toggle {
            self.panels.instruments_open = !open;
        }
    }

    fn song_card(&mut self, ui: &mut egui::Ui) {
        let open = self.panels.song_open;
        let mut toggle = false;
        card(ui, |ui| {
            if Self::card_header(ui, "song", "Song", open, None) {
                toggle = true;
            }
            if !open {
                return;
            }
            ui.add_space(2.0);
            let mut title = self.project.title();
            if ui
                .add(
                    egui::TextEdit::singleline(&mut title)
                        .desired_width(f32::INFINITY)
                        .hint_text("Song title"),
                )
                .on_hover_text("Rename the song")
                .changed()
            {
                self.project.set_title(&title);
                self.dirty = true;
            }
            ui.add_space(3.0);
            egui::Grid::new("song_stats")
                .num_columns(4)
                .spacing(Vec2::new(5.0, 4.0))
                .show(ui, |ui| {
                    stat_cell(ui, "Patterns", &format!("{}", self.project.pattern_count()));
                    stat_cell(ui, "Tracks", &format!("{}", self.project.track_count_song()));
                    ui.end_row();
                    stat_cell(ui, "Instruments", &format!("{}", self.project.instrument_count()));
                    stat_cell(ui, "Order", &format!("{} slots", self.project.order().len()));
                    ui.end_row();
                    stat_cell(ui, "Length", &fmt_time(self.project.song_seconds()));
                    stat_cell(
                        ui,
                        "Row",
                        &format!("{:.0} ms", row_seconds(self.project.bpm(), self.project.speed()) * 1000.0),
                    );
                    ui.end_row();
                });
            ui.add_space(4.0);
            ui.horizontal(|ui| {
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
        if toggle {
            self.panels.song_open = !open;
        }
    }

    pub(super) fn windows(&mut self, ctx: &egui::Context) {
        if self.show_guide {
            let mut open = true;
            egui::Window::new(tr("Guide"))
                .open(&mut open)
                .collapsible(false)
                .resizable(true)
                .default_width(1060.0)
                .min_width(680.0)
                .max_width(1060.0)
                .anchor(Align2::CENTER_CENTER, [0.0, 0.0])
                .show(ctx, |ui| {
                    ui.horizontal(|ui| {
                        ui.label(RichText::new("Daruma Native").size(18.0).strong().color(pal().accent));
                        ui.label(RichText::new("keyboard map and quick guide").size(12.0).color(pal().dim));
                    });
                    ui.add_space(4.0);
                    ui.horizontal(|ui| {
                        if btn(ui, "Keyboard map", self.guide_tab == GuideTab::Keymap).clicked() {
                            self.guide_tab = GuideTab::Keymap;
                        }
                        if btn(ui, "Shortcuts", self.guide_tab == GuideTab::Shortcuts).clicked() {
                            self.guide_tab = GuideTab::Shortcuts;
                        }
                        ui.label(
                            RichText::new("F1 opens this window · Esc closes it")
                                .size(10.5)
                                .color(pal().dim),
                        );
                    });
                    ui.add_space(4.0);
                    let max_h = (ctx.screen_rect().height() - 180.0).clamp(300.0, 840.0);
                    egui::ScrollArea::vertical().id_salt("guide_scroll").max_height(max_h).auto_shrink([false, true]).show(ui, |ui| {
                        if self.guide_tab == GuideTab::Keymap {
                            keymap::show(ui, &mut self.keymap_platform);
                            return;
                        }
                        guide_section(
                            ui,
                            "Transport",
                            &[
                                ("Space", "Play or stop the song / selected pattern loop"),
                                ("Esc", "Stop playback"),
                                ("- / =", "Octave down / up"),
                                ("Cmd+1 ... Cmd+5", "Pattern, Piano Scroll, Arranger, Mixer, Studio"),
                                ("Cmd+K", "Open or close Chordomat; click a Lissajous shape to write the whole chord on the selected track"),
                            ],
                        );
                        guide_section(
                            ui,
                            "Tracker editing",
                            &[
                                ("Z S X D C V G B H N J M", "Lower octave white and black keys"),
                                ("Q 2 W 3 E R 5 T 6 Y 7 U", "Upper octave"),
                                ("Arrows / Tab", "Move row, sub-field and track"),
                                ("Enter", "Advance by STEP rows"),
                                ("Left/Right", "Move between note, instrument, volume and FX fields"),
                                ("Hex digits", "Edit instrument and volume in two nibbles"),
                                ("FX field", "Type a command (0–9, A–F, G–V), then two hex digits for its value"),
                                ("Backspace / Delete", "Clear the current field, or every cell of the selected block"),
                                ("Cmd+Z / Cmd+Shift+Z", "Undo / redo"),
                                ("Cmd+N / Cmd+S / Cmd+Shift+S / Cmd+O", "New project, Save, Save As and Open"),
                                ("Cmd+Backspace / Cmd+,", "Clear the track lane (notes and FX) / open Settings"),
                                ("Shift+Arrows / Shift+Home / Shift+End", "Extend the block selection; Shift+Home / End reach the first / last row"),
                                ("Cmd+A", "Select the whole pattern"),
                                ("Alt+Shift+T / L / A", "Select the cursor track / row; collapse the selection to the cursor"),
                                ("Cmd+C / Cmd+X / Cmd+V", "Copy / cut / paste the selected block (clipped at the pattern edges)"),
                                ("Cmd+D", "Duplicate the cursor cell at the next edit step, or the selected block directly below (overwrites; clips at the pattern end)"),
                                ("Alt+↑ / Alt+↓", "Transpose the selected block up / down one degree; notes clamp to the tuning range"),
                                ("Alt+Shift+↑ / Alt+Shift+↓", "Transpose the selected block up / down one tuning period"),
                                ("Alt+I", "Interpolate volume or FX between the block's first and last rows (cursor in the volume or FX column; at least three rows)"),
                                ("Alt+[ / Alt+]", "Shrink / expand the selected block rows; the selection follows the scaled rows"),
                                ("Alt+Shift+R / Alt+Shift+I", "Reverse the block rows / invert its notes around the block pitch axis"),
                                ("Alt+Shift+G / Alt+Shift+H", "Glissando fills empty rows between notes / humanize varies note velocities"),
                                ("Alt+Enter / Alt+Shift+Enter", "Insert an empty row on the cursor track / all tracks"),
                                ("Alt+Backspace / Alt+Shift+Backspace", "Delete the cursor row on the cursor track / all tracks"),
                                ("Alt+Shift+Right / Left", "Add / remove a note column (voice) on the cursor track"),
                                ("Alt+Shift+M / Alt+Shift+S", "Mute / solo the cursor track"),
                                ("Alt+. / Alt+,", "Increase / decrease the edit step (0–16)"),
                                ("Cut / Copy / Paste / Select All", "Edit text in the focused field from the Edit menu; with no text field they act on the Pattern block selection"),
                                ("F1", "Open this guide"),
                            ],
                        );
                        guide_section(
                            ui,
                            "Patterns and order",
                            &[
                                ("Alt+Shift+N / Alt+Shift+D", "New pattern / duplicate the current pattern"),
                                ("Alt+Shift+O / Alt+Shift+X", "Add the current pattern to the order / remove the selected order slot"),
                                ("Alt+PageUp / Alt+PageDown", "Previous / next order slot (wraps at both ends)"),
                            ],
                        );
                        guide_section(
                            ui,
                            "Notation and generators",
                            &[
                                ("First column / More note columns", "Tuning card: pick the spelling of the first note column and add columns read beside it; hover a note cell for its pitch, chord and cents"),
                                ("Tuning Editor… / Scale Explorer…", "Pattern menu or Tuning card: author and save a tuning; list every degree with its ratio, 12-TET gap and maqam name"),
                                ("Cmd+J / Snail Keys", "Every degree wound on a spiral; rest on a key to hear it, click or Shift+Enter writes it, [ ] walk, { } an octave, HOLD sustains rested-on or clicked keys (up to four), REC records at the playhead, arrows and typing still edit the pattern, Esc closes"),
                                ("Cmd+I / Piano Keys", "On-screen piano keys for the loaded tuning: two octaves plus the top root. Mouse plays by click or drag; Computer Keys plays Z–M and Q–U, − / = change octave. Repeat retriggers held keys once per row, Hold latches keys, Sustain is a pedal, Velocity and Velocity Variation set loudness, and REC writes held keys at the playhead with velocity in the volume column. Esc closes"),
                                ("Cmd+E / Euclidean Generator…", "Euclid tab of the rhythm window: pulses over steps on each track line; Fill pattern replaces the notes on each line's track"),
                                ("Cmd+G / PolyMetatron…", "PolyMetatron tab: seed, bars, density, evolution, generative intro, breakbeats and Add to order; Write pattern adds a new pattern"),
                            ],
                        );
                        guide_section(
                            ui,
                            "FX column",
                            &[
                                ("0xy / 1xx / 2xx", "Arpeggio (+x/+y degrees) / pitch slide up / down (cents per tick)"),
                                ("3xx / 4xy", "Glide (stored, but native playback does not glide yet) / vibrato speed x, depth y"),
                                ("5xy / 6xx", "Volume slide (up x, down y) / pan 00 left – FF right"),
                                ("7xx / 8xx / 9xx / Dxx", "Sample end / loop start / sample start / loop end, position 00–FF"),
                                ("Axx / Exx", "Volume (00–40 = 0–100%, 41–80 up to 200%) / detune ±cents around 80"),
                                ("Bxx / Cxx / Fxx", "Jump to order slot / break to row / speed below 20, tempo from 20"),
                                ("Gxx / Hxx / Ixx / Jxx", "Low-pass / high-pass / band-pass cutoff (20 Hz–20 kHz) / drive 0–100%"),
                                ("Lxx", "Fade out over xx ticks; 00 fades over one row"),
                                ("Hold rule", "Slides, vibrato, volume slide, pan, volume, detune, G–J and L hold until the next note on the track"),
                            ],
                        );
                        guide_section(
                            ui,
                            "Piano scroll",
                            &[
                                ("Click empty cell", "Write a note; drag down before release to set its gate"),
                                ("Click same-row other pitch", "Add a voice to that cell's chord; the bars stack and share one gate"),
                                ("Click a bar", "Audition its pitch and place the cursor; it does not write or erase"),
                                ("Drag a bar", "Move that note or chord voice in time and pitch; one undo step"),
                                ("Drag bar top / bottom edge", "Move the head across rows or micro-time / resize the explicit gate; one undo step"),
                                ("Option-click below a bar", "Add an attack on its pitch; on a chord the whole chord bar keeps its end"),
                                ("Shift-click / right-drag", "Erase bars, chord voices or gates; one drag is one undo step"),
                                ("Cmd-click bars", "Toggle a selection; click empty grid to clear it"),
                                ("Delete / Backspace", "Erase the selected roll notes in one undo step"),
                                ("Option-Up / Option-Down", "Transpose selected notes one degree; add Shift for one tuning period"),
                                ("Track chips / keyboard / gutter", "Pick the edited track / preview a pitch / place the cursor row"),
                                ("Wheel / Shift-wheel / Cmd-wheel", "Scroll rows / slide the pitch window an octave / zoom rows around the pointer"),
                                ("Neighbour rule", "Adding, moving, resizing or erasing a note holds the notes before it at their current ends, including mono and full chords; a moved bar keeps its length up to the pattern end"),
                            ],
                        );
                        guide_section(
                            ui,
                            "Chords",
                            &[
                                ("Scroll chord cell", "Root note plus chord voices share one start and one gate; each voice draws as a stacked bar that can be selected, dragged, erased or transposed alone"),
                                ("Scroll gutter", "Names the chord each row spells across all tracks; ≈ marks a near match in this tuning"),
                                ("Voice limit", "Adding chord voices raises the track voice count; a mono instrument stores the chord but plays one note until Mono is off"),
                                ("Chordomat (Cmd+K)", "17 shapes plus in-scale and off; hover reads intervals and mood, rest 220 ms to audition, HOLD keeps the chosen or hovered shape sounding, the shared REC switch writes the rested-on shape at the playhead"),
                                ("Write with Chordomat", "Click a shape or press Enter to write the whole chord into one cell on the selected track, with its voices stacked in that track's pitch columns; Voice and Voicing set inversion and spread, and the track voice count rises to fit"),
                                ("Chord library", "Save voicings (shape or custom cents), root motions and progressions; Use loads a voicing, Add to order copies the pattern per step with its chord on the selected track at row 0"),
                                ("Progressions", "Build a draft with suggestions and root motions; Save progression stores it as a chip beside Order; Cmd+K switches library to wheel, Esc closes"),
                            ],
                        );
                        guide_section(
                            ui,
                            "Views and instrument editor",
                            &[
                                ("Pattern", "Classic tracker grid with note, instrument, volume and FX columns"),
                                ("Piano Scroll", "Vertical scroll: click to write, drag to move or resize, Option-click attack, Shift/right-drag erase, Cmd-click selection; pitched bars stack as chords"),
                                ("Arranger", "Order slots with a mini note-density map; click to select"),
                                ("Mixer", "Master, track faders, sends, returns and VCA groups"),
                                ("Studio", "Audio clip and lane editor, timing and routing summary"),
                                ("Sound / FX / Mod / Sampler", "Voice and envelope, insert filters and sidechain, modulation matrix, sampler zones"),
                                ("Language", "Pick English, Русский, 简体中文, Español, Français or العربية from the top bar or Preferences"),
                                ("PaulStretch", "Enable PaulStretch in the Sampler tab, or choose PaulStretch mode on a Studio clip; edits reach the host live"),
                                ("Panel arrows", "Click a left card header or a folded side strip to minimize or restore it; the View menu also toggles both side rails"),
                            ],
                        );
                        ui.add_space(4.0);
                        ui.label(
                            RichText::new(
                                "Live edits reach edo-host immediately: chain, mod, mix, master, filter and sidechain changes apply while notes are held. Playback scheduling lives in the native app; start the host with `bun run host`.",
                            )
                            .size(11.0)
                            .color(pal().dim),
                        );
                    });
                    ui.add_space(6.0);
                    ui.with_layout(Layout::right_to_left(Align::Center), |ui| {
                        if primary_btn(ui, "Close", false).clicked() {
                            self.show_guide = false;
                        }
                    });
                });
            if !open {
                self.show_guide = false;
            }
        }

        if self.show_prefs {
            let mut open = true;
            egui::Window::new(tr("Preferences"))
                .open(&mut open)
                .collapsible(false)
                .resizable(false)
                .default_width(482.0)
                .anchor(Align2::CENTER_CENTER, [0.0, 0.0])
                .show(ctx, |ui| {
                    ui.label(RichText::new(tr("Language")).size(11.0).strong().color(pal().dim));
                    ui.add_space(2.0);
                    ui.horizontal(|ui| {
                        let before = i18n::active_locale();
                        let mut loc = before;
                        egui::ComboBox::from_id_salt("prefs_language")
                            .width(160.0)
                            .selected_text(loc.label())
                            .show_ui(ui, |ui| {
                                for option in i18n::Locale::ALL {
                                    ui.selectable_value(&mut loc, option, option.label());
                                }
                            });
                        if loc != before {
                            i18n::set_locale(loc);
                            self.status = format!("{}: {}", tr("Language"), loc.label());
                        }
                    });
                    ui.add_space(8.0);
                    ui.label(RichText::new(tr("Session")).size(11.0).strong().color(pal().dim));
                    ui.add_space(2.0);
                    let mut follow = self.follow;
                    if ui.checkbox(&mut follow, tr("Follow the playhead")).changed() {
                        self.follow = follow;
                    }
                    let mut edit = self.edit_mode;
                    if ui
                        .checkbox(&mut edit, tr("Edit mode armed (note keys write cells)"))
                        .changed()
                    {
                        self.edit_mode = edit;
                    }
                    let mut loop_song = self.loop_song;
                    if ui.checkbox(&mut loop_song, tr("Loop the song")).changed() {
                        self.set_loop_song(loop_song);
                    }
                    let mut loop_pat = self.loop_pattern;
                    if ui
                        .checkbox(&mut loop_pat, tr("Loop the selected pattern slot"))
                        .changed()
                    {
                        self.set_loop_pattern(loop_pat);
                    }
                    ui.add_space(8.0);
                    ui.label(RichText::new(tr("MIDI input")).size(11.0).strong().color(pal().dim));
                    ui.add_space(2.0);
                    let mut choices: Vec<(String, String)> =
                        vec![(String::new(), tr("All devices"))];
                    for name in &self.midi_devices {
                        if !name.is_empty() && !choices.iter().any(|(v, _)| v == name) {
                            choices.push((name.clone(), name.clone()));
                        }
                    }
                    if !self.midi_input.is_empty()
                        && !choices.iter().any(|(v, _)| v == &self.midi_input)
                    {
                        choices.push((
                            self.midi_input.clone(),
                            format!("{} ({})", self.midi_input, tr("not connected")),
                        ));
                    }
                    let selected_text = choices
                        .iter()
                        .find(|(v, _)| *v == self.midi_input)
                        .map(|(_, label)| label.clone())
                        .unwrap_or_else(|| tr("All devices"));
                    let mut picked_midi: Option<(String, String)> = None;
                    egui::ComboBox::from_id_salt("prefs_midi_input")
                        .width(240.0)
                        .selected_text(selected_text)
                        .show_ui(ui, |ui| {
                            for (value, label) in &choices {
                                if ui
                                    .selectable_label(*value == self.midi_input, label)
                                    .clicked()
                                {
                                    picked_midi = Some((value.clone(), label.clone()));
                                }
                            }
                        });
                    if let Some((value, label)) = picked_midi {
                        self.release_midi_voices();
                        self.midi_input = value;
                        self.status = format!("{}: {}", tr("MIDI input"), label);
                    }
                    ui.add_space(2.0);
                    let midi_hint = if self.midi_devices.is_empty() {
                        if self.host_online {
                            tr("No controller open. Connect a MIDI keyboard; the host picks it up in a few seconds.")
                        } else {
                            tr("MIDI controllers connect through edo-host.")
                        }
                    } else {
                        tr("Incoming notes play the current instrument and write at the cursor while EDIT is armed. Arm MIDI REC and Play to record a take.")
                    };
                    ui.label(RichText::new(midi_hint).size(10.5).color(pal().dim));
                    ui.add_space(8.0);
                    ui.label(RichText::new(tr("Editing")).size(11.0).strong().color(pal().dim));
                    ui.add_space(2.0);
                    ui.horizontal(|ui| {
                        ui.label(tr("Octave"));
                        let mut oct = self.octave;
                        if ui.add(egui::DragValue::new(&mut oct).range(0..=9)).changed() {
                            self.octave = oct;
                        }
                        ui.label(tr("Step"));
                        let mut step = self.step;
                        if ui.add(egui::DragValue::new(&mut step).range(0..=16)).changed() {
                            self.step = step;
                        }
                        ui.label(tr("Piano scroll zoom"));
                        ui.add(egui::Slider::new(&mut self.roll_zoom, 11.0..=38.0).show_value(false));
                    });
                    ui.add_space(8.0);
                    ui.label(RichText::new(tr("Appearance")).size(11.0).strong().color(pal().dim));
                    ui.add_space(2.0);
                    let selected_theme = crate::theme::current_id();
                    ui.label(
                        RichText::new(format!(
                            "{} · {}  ·  {} {}",
                            tr("Theme"),
                            crate::theme::current_name(),
                            crate::theme::THEMES.len(),
                            tr("palettes, applied at once")
                        ))
                        .size(11.0)
                        .color(pal().dim),
                    );
                    ui.add_space(4.0);
                    let mut picked_theme: Option<&'static str> = None;
                    egui::Grid::new("theme_grid")
                        .num_columns(3)
                        .spacing(Vec2::new(6.0, 6.0))
                        .show(ui, |ui| {
                            for (i, t) in crate::theme::THEMES.iter().enumerate() {
                                let pv = crate::theme::preview(t.id);
                                let selected = selected_theme == t.id;
                                let (rect, resp) =
                                    ui.allocate_exact_size(Vec2::new(142.0, 46.0), Sense::click());
                                let p = ui.painter();
                                p.rect_filled(rect, CornerRadius::same(8), pv.bg);
                                // Mini window: a panel strip with accent swatches, a well
                                // sample and a text line, so each palette shows its roles.
                                let strip = Rect::from_min_size(
                                    rect.min + Vec2::new(5.0, 5.0),
                                    Vec2::new(rect.width() - 10.0, 16.0),
                                );
                                p.rect_filled(strip, CornerRadius::same(4), pv.panel);
                                p.rect_filled(
                                    Rect::from_min_size(strip.min + Vec2::new(5.0, 5.5), Vec2::new(22.0, 5.0)),
                                    CornerRadius::same(2),
                                    pv.accent,
                                );
                                for (k, col) in [pv.accent, pv.ok, pv.cyan].iter().enumerate() {
                                    p.circle_filled(
                                        egui::pos2(strip.right() - 7.0 - k as f32 * 8.0, strip.center().y),
                                        2.2,
                                        *col,
                                    );
                                }
                                p.rect_filled(
                                    Rect::from_min_size(rect.min + Vec2::new(5.0, 25.0), Vec2::new(34.0, 6.0)),
                                    CornerRadius::same(2),
                                    pv.well,
                                );
                                p.rect_filled(
                                    Rect::from_min_size(
                                        rect.min + Vec2::new(43.0, 25.0),
                                        Vec2::new(rect.width() - 48.0, 6.0),
                                    ),
                                    CornerRadius::same(2),
                                    with_alpha(pv.text, 46),
                                );
                                p.text(
                                    egui::pos2(rect.left() + 6.0, rect.bottom() - 9.0),
                                    Align2::LEFT_CENTER,
                                    t.name,
                                    prop(11.0),
                                    pv.text,
                                );
                                p.text(
                                    egui::pos2(rect.right() - 6.0, rect.bottom() - 9.0),
                                    Align2::RIGHT_CENTER,
                                    tr(if t.light { "LIGHT" } else { "DARK" }),
                                    mono(7.5),
                                    with_alpha(pv.dim, 220),
                                );
                                let border = if selected {
                                    pv.accent
                                } else if resp.hovered() {
                                    pv.dim
                                } else {
                                    pv.line
                                };
                                p.rect_stroke(
                                    rect,
                                    CornerRadius::same(8),
                                    Stroke::new(if selected { 2.0_f32 } else { 1.0_f32 }, border),
                                    StrokeKind::Inside,
                                );
                                if selected {
                                    let cc = egui::pos2(rect.right() - 9.0, rect.top() + 9.0);
                                    p.circle_filled(cc, 5.6, pv.accent);
                                    let ink = pv.pat_play_fg;
                                    p.line_segment([cc + Vec2::new(-2.6, 0.0), cc + Vec2::new(-0.7, 2.0)], Stroke::new(1.4_f32, ink));
                                    p.line_segment([cc + Vec2::new(-0.7, 2.0), cc + Vec2::new(2.7, -2.0)], Stroke::new(1.4_f32, ink));
                                }
                                if resp.clicked() {
                                    picked_theme = Some(t.id);
                                }
                                if (i + 1) % 3 == 0 {
                                    ui.end_row();
                                }
                            }
                        });
                    if let Some(id) = picked_theme {
                        let changed = id != selected_theme;
                        crate::theme::set_theme(id);
                        crate::theme::install(ctx);
                        ctx.request_repaint();
                        if changed {
                            self.status = format!("Theme: {}", crate::theme::current_name());
                        }
                    }
                    ui.add_space(4.0);
                    ui.label(
                        RichText::new(tr(
                            "Each palette recolours the cards, pattern grid, piano scroll, meters and controls. Light palettes use dark ink on paper-like surfaces.",
                        ))
                        .size(10.5)
                        .color(pal().dim),
                    );
                    ui.add_space(8.0);
                    ui.label(RichText::new(tr("Audio host")).size(11.0).strong().color(pal().dim));
                    ui.add_space(2.0);
                    ui.label(
                        RichText::new(
                            "Start `edo-host --serve --port 8767` (or `bun run host`). The app connects at startup and keeps the WebSocket open.",
                        )
                        .size(11.0)
                        .color(pal().dim),
                    );
                    ui.add_space(8.0);
                    ui.with_layout(Layout::right_to_left(Align::Center), |ui| {
                        if primary_btn(ui, "Close", false).clicked() {
                            self.show_prefs = false;
                        }
                        if btn(ui, "Open guide", false).clicked() {
                            self.show_prefs = false;
                            self.show_guide = true;
                        }
                    });
                });
            if !open {
                self.show_prefs = false;
            }
        }

        self.midi_take_window(ctx);
    }

    /// Run a start-screen action now, without the discard check.
    fn run_welcome(&mut self, action: WelcomeAction) {
        self.welcome_pending = None;
        match action {
            WelcomeAction::NewProject => self.new_project(),
            WelcomeAction::Open => self.open_dialog(),
            WelcomeAction::OpenFile(path) => self.open_path(path),
            WelcomeAction::Demo => self.load_builtin_demo(),
        }
    }

    /// Start-screen action from a button: ask first when the open song has
    /// unsaved edits.
    pub(super) fn welcome_action(&mut self, action: WelcomeAction) {
        if self.dirty {
            self.welcome_pending = Some(action);
        } else {
            self.run_welcome(action);
        }
    }

    /// Full-window start screen: mascot hero, three start cards and a guarded
    /// discard bar. Drawn in a foreground area so it covers every panel and
    /// swallows clicks while it is open.
    pub(super) fn welcome_overlay(&mut self, ctx: &egui::Context) {
        let screen = ctx.screen_rect();
        if screen.width() < 40.0 || screen.height() < 40.0 {
            return;
        }
        let p0 = *pal();
        let pending = self.welcome_pending.clone();
        let title = self.project.title();
        let facts = super::builtin_demo_facts();
        let mut picked: Option<WelcomeAction> = None;
        let mut close_clicked = false;
        let mut confirm = false;
        let mut cancel = false;

        egui::Area::new(egui::Id::new("welcome_screen"))
            .order(egui::Order::Foreground)
            .fixed_pos(screen.min)
            .show(ctx, |ui| {
                let (full, _) = ui.allocate_exact_size(screen.size(), Sense::click());
                let painter = ui.painter().clone();
                painter.rect_filled(
                    full,
                    CornerRadius::ZERO,
                    Color32::from_rgba_unmultiplied(0, 0, 0, if p0.is_light { 104 } else { 182 }),
                );
                let cw = 860.0f32.min(full.width() - 40.0);
                let ch = 494.0f32.min(full.height() - 32.0);
                let card_rect = Rect::from_center_size(full.center(), Vec2::new(cw, ch));
                let shadow = if p0.is_light { 0.55 } else { 1.0 };
                for (grow, alpha) in [(18.0, 16.0f32), (10.0, 28.0), (4.0, 52.0)] {
                    painter.rect_filled(
                        card_rect.expand(grow),
                        CornerRadius::same((20.0 + grow) as u8),
                        Color32::from_rgba_unmultiplied(0, 0, 0, (alpha * shadow) as u8),
                    );
                }
                painter.rect_filled(card_rect, CornerRadius::same(20), p0.panel);
                painter.rect_stroke(
                    card_rect,
                    CornerRadius::same(20),
                    Stroke::new(1.0_f32, with_alpha(p0.bright, if p0.is_light { 40 } else { 28 })),
                    StrokeKind::Inside,
                );
                // Accent bar on the top edge.
                painter.rect_filled(
                    Rect::from_min_size(
                        egui::pos2(card_rect.left() + 34.0, card_rect.top()),
                        Vec2::new(72.0, 3.0),
                    ),
                    CornerRadius::same(2),
                    p0.accent,
                );

                let inner = card_rect.shrink2(Vec2::new(30.0, 18.0));
                let mut ui = ui.new_child(
                    egui::UiBuilder::new()
                        .max_rect(inner)
                        .layout(Layout::top_down(Align::Min)),
                );
                ui.set_clip_rect(inner);
                ui.horizontal(|ui| {
                    ui.with_layout(Layout::right_to_left(Align::Center), |ui| {
                        if btn(ui, "Close", false)
                            .on_hover_text("Close the start screen (Esc)")
                            .clicked()
                        {
                            close_clicked = true;
                        }
                    });
                });
                ui.add_space(1.0);

                ui.horizontal(|ui| {
                    ui.spacing_mut().item_spacing.x = 16.0;
                    let (mrect, _) = ui.allocate_exact_size(Vec2::new(196.0, 196.0), Sense::hover());
                    paint_daruma(
                        ui.painter(),
                        mrect.center() + Vec2::new(0.0, 6.0),
                        164.0,
                        Some(p0.accent),
                    );
                    ui.vertical(|ui| {
                        ui.add_space(10.0);
                        ui.label(
                            RichText::new(tr("WELCOME TO"))
                                .size(10.5)
                                .strong()
                                .color(p0.accent)
                                .extra_letter_spacing(2.4),
                        );
                        ui.label(
                            RichText::new("DARUMA")
                                .size(46.0)
                                .strong()
                                .color(p0.bright)
                                .extra_letter_spacing(6.0),
                        );
                        ui.label(
                            RichText::new(tr("MICROTONAL TRACKER"))
                                .size(11.0)
                                .strong()
                                .color(p0.dim)
                                .extra_letter_spacing(1.8),
                        );
                        ui.add_space(10.0);
                        ui.add(
                            egui::Label::new(
                                RichText::new(tr(
                                    "Write notes in any tuning, shape chords in the wheel, and mix through sends, VCAs and returns. Every song is a .drmi file you can reopen here or in the browser app.",
                                ))
                                .size(12.5)
                                .color(p0.text_2),
                            )
                            .wrap(),
                        );
                        ui.add_space(12.0);
                        ui.horizontal_wrapped(|ui| {
                            ui.spacing_mut().item_spacing = Vec2::new(6.0, 5.0);
                            badge(ui, "ANY EDO TUNING", p0.accent, p0.accent_bg);
                            badge(ui, "PIANO ROLL + CHORDS", p0.ok_text, p0.ok_bg);
                            badge(ui, "MIXER + FX + PAULSTRETCH", p0.solo_text, p0.solo_bg);
                        });
                    });
                });
                ui.add_space(6.0);
                let (line, _) = ui.allocate_exact_size(Vec2::new(inner.width(), 1.0), Sense::hover());
                ui.painter().rect_filled(line, CornerRadius::ZERO, p0.line_soft);
                ui.add_space(8.0);

                let gap = 10.0;
                let col_w = ((inner.width() - gap * 2.0) / 3.0).max(120.0);
                let card_fill = mix(p0.panel, p0.panel_2, 0.75);
                ui.horizontal(|ui| {
                    ui.spacing_mut().item_spacing.x = gap;
                    let start_card = |ui: &mut egui::Ui, fill: Color32, add: &mut dyn FnMut(&mut egui::Ui)| {
                        egui::Frame::new()
                            .fill(fill)
                            .stroke(Stroke::new(1.0_f32, p0.line_soft))
                            .corner_radius(12)
                            .inner_margin(Margin::same(11))
                            .show(ui, |ui| {
                                ui.set_width(col_w - 22.0);
                                ui.set_min_height(112.0);
                                ui.vertical(|ui| {
                                    add(ui);
                                });
                            });
                    };
                    start_card(ui, card_fill, &mut |ui| {
                        badge(ui, "NEW SONG", p0.ok_text, p0.ok_bg);
                        ui.add_space(3.0);
                        ui.label(RichText::new(tr("New project")).size(14.5).strong().color(p0.bright));
                        ui.add(
                            egui::Label::new(
                                RichText::new(tr("A clean 12-EDO song with one track and one synth."))
                                    .size(11.0)
                                    .color(p0.dim),
                            )
                            .wrap(),
                        );
                        ui.add_space(6.0);
                        if primary_btn(ui, "New project", true).clicked() {
                            picked = Some(WelcomeAction::NewProject);
                        }
                    });
                    start_card(ui, card_fill, &mut |ui| {
                        badge(ui, "FROM DISK", p0.solo_text, p0.solo_bg);
                        ui.add_space(3.0);
                        ui.label(RichText::new(tr("Open project")).size(14.5).strong().color(p0.bright));
                        ui.add(
                            egui::Label::new(
                                RichText::new(tr("Choose a .drmi song from disk and keep editing."))
                                    .size(11.0)
                                    .color(p0.dim),
                            )
                            .wrap(),
                        );
                        ui.add_space(6.0);
                        if primary_btn(ui, "Open project…", false).clicked() {
                            picked = Some(WelcomeAction::Open);
                        }
                    });
                    start_card(ui, card_fill, &mut |ui| {
                        badge(ui, "BUILT-IN DEMO", p0.accent, p0.accent_bg);
                        ui.add_space(3.0);
                        ui.label(RichText::new(facts.title.clone()).size(14.5).strong().color(p0.bright));
                        ui.add(
                            egui::Label::new(
                                RichText::new(format!(
                                    "{} BPM · {} tracks · {} instruments · {} patterns.",
                                    facts.bpm, facts.tracks, facts.instruments, facts.patterns
                                ))
                                .size(11.0)
                                .color(p0.dim),
                            )
                            .wrap(),
                        );
                        ui.add_space(6.0);
                        if primary_btn(ui, &format!("Load {}", facts.title), false).clicked() {
                            picked = Some(WelcomeAction::Demo);
                        }
                    });
                });
                ui.add_space(8.0);

                if let Some(action) = &pending {
                    let what = match action {
                        WelcomeAction::NewProject => "start a new project".to_string(),
                        WelcomeAction::Open => "open another file".to_string(),
                        WelcomeAction::OpenFile(path) => {
                            let name = path
                                .file_name()
                                .map(|n| n.to_string_lossy().into_owned())
                                .unwrap_or_else(|| path.display().to_string());
                            format!("open \"{}\"", truncate(&name, 30))
                        }
                        WelcomeAction::Demo => "load Techno 01".to_string(),
                    };
                    egui::Frame::new()
                        .fill(p0.accent_bg)
                        .stroke(Stroke::new(1.0_f32, p0.accent_line))
                        .corner_radius(9)
                        .inner_margin(Margin::symmetric(12, 6))
                        .show(&mut ui, |ui| {
                            ui.set_width(ui.available_width());
                            ui.horizontal(|ui| {
                                ui.label(
                                    RichText::new(format!(
                                        "\"{}\" has unsaved changes. Discard them and {}?",
                                        truncate(&title, 30),
                                        what
                                    ))
                                    .size(11.5)
                                    .color(p0.text),
                                );
                                ui.with_layout(Layout::right_to_left(Align::Center), |ui| {
                                    if primary_btn(ui, "Discard & continue", false).clicked() {
                                        confirm = true;
                                    }
                                    if btn(ui, "Cancel", false).clicked() {
                                        cancel = true;
                                    }
                                });
                            });
                        });
                } else {
                    ui.horizontal(|ui| {
                        ui.label(
                            RichText::new(tr("Esc closes this screen · your current song stays open until you choose above"))
                                .size(10.5)
                                .color(p0.dim),
                        );
                    });
                }
            });

        if close_clicked {
            self.show_welcome = false;
            self.welcome_pending = None;
            return;
        }
        if cancel {
            self.welcome_pending = None;
        }
        if confirm {
            if let Some(action) = pending {
                self.run_welcome(action);
            }
        }
        if let Some(action) = picked {
            self.welcome_action(action);
        }
    }
}

fn stat_cell(ui: &mut egui::Ui, label: &str, value: &str) {
    ui.label(RichText::new(label).size(10.5).color(pal().dim));
    ui.label(RichText::new(value).monospace().size(10.5).color(pal().text_2));
}

fn guide_section(ui: &mut egui::Ui, title: &str, rows: &[(&str, &str)]) {
    ui.add_space(5.0);
    section(ui, title);
    ui.add_space(2.0);
    egui::Grid::new(title)
        .num_columns(2)
        .spacing(Vec2::new(18.0, 5.0))
        .show(ui, |ui| {
            for (keys, what) in rows {
                ui.label(RichText::new(*keys).monospace().size(11.0).color(pal().accent));
                ui.label(RichText::new(*what).size(11.5).color(pal().text_2));
                ui.end_row();
            }
        });
}
