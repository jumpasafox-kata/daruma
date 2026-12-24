//! The Sampler tab: a Renoise-style sample list, waveform editor, keyzone map,
//! zone properties and built-in PaulStretch.

use super::sampler::SamplerAct;
use super::*;
use crate::i18n::tr;
use crate::ps::{self, PaulStretch, PS_PRESETS};
use crate::sampler::SampleOp;
use egui::{Align2, CornerRadius, Rect, Sense, Stroke, StrokeKind, Vec2};

fn zone_color(i: usize) -> Color32 {
    let c = pal();
    match i % 6 {
        0 => c.cyan,
        1 => c.green,
        2 => c.yellow,
        3 => c.purple,
        4 => c.accent,
        _ => c.ok,
    }
}

fn bank_label(bank: &[(String, String)], id: &str) -> String {
    bank.iter()
        .find(|(i, _)| i == id)
        .map(|(_, n)| n.clone())
        .unwrap_or_else(|| id.to_string())
}

fn zone_int(
    ui: &mut egui::Ui,
    label: &str,
    zone: &mut Value,
    key: &str,
    lo: i64,
    hi: i64,
) -> bool {
    ui.label(RichText::new(label).size(10.0).color(pal().dim));
    let mut v = zone
        .get(key)
        .and_then(|x| x.as_i64())
        .unwrap_or_else(|| if key == "hi" || key == "velHi" { 127 } else { 0 })
        .clamp(lo, hi);
    if ui
        .add(egui::DragValue::new(&mut v).range(lo..=hi).speed(0.5))
        .changed()
    {
        zone[key] = json!(v.clamp(lo, hi));
        true
    } else {
        false
    }
}

fn zone_num(
    ui: &mut egui::Ui,
    label: &str,
    zone: &mut Value,
    key: &str,
    lo: f64,
    hi: f64,
    speed: f64,
    decimals: usize,
    suffix: &str,
) -> bool {
    ui.label(RichText::new(label).size(10.0).color(pal().dim));
    let mut v = jnum(zone, key, 0.0).clamp(lo, hi);
    if ui
        .add(
            egui::DragValue::new(&mut v)
                .range(lo..=hi)
                .speed(speed)
                .max_decimals(decimals)
                .suffix(suffix),
        )
        .changed()
    {
        zone[key] = json!(v.clamp(lo, hi));
        true
    } else {
        false
    }
}

impl NativeApp {
    pub(super) fn zones_tab(&mut self, ui: &mut egui::Ui) {
        let idx = self.instrument;
        if idx >= self.project.instrument_count() {
            return;
        }
        let samples = self.project.sample_ids();
        let bank: Vec<(String, String)> = samples
            .iter()
            .map(|id| (id.clone(), self.project.sample_name(id)))
            .collect();
        let bank_labels: Vec<String> = bank
            .iter()
            .map(|(id, name)| {
                if name == id {
                    id.clone()
                } else {
                    format!("{name} · {id}")
                }
            })
            .collect();
        let bank_metas: Vec<String> = samples
            .iter()
            .map(|id| match self.project.sample_meta(id) {
                Some(m) => format!(
                    "{:.1} kHz · {} ch · {:.2} s",
                    m.rate / 1000.0,
                    m.ch,
                    m.frames as f64 / m.rate.max(1.0)
                ),
                None => "no audio".into(),
            })
            .collect();
        if self.zone_pick >= samples.len() {
            self.zone_pick = 0;
        }
        let bank_pick = self.zone_pick;
        let zc = self.project.zone_count(idx);
        if zc > 0 && self.sampler_zone >= zc {
            self.sampler_zone = zc - 1;
        }
        let zones: Vec<Value> = self.project.json["instruments"][idx]["zones"]
            .as_array()
            .cloned()
            .unwrap_or_default();
        let has_undo = !self.sampler_undo.is_empty();
        let mut actions: Vec<SamplerAct> = Vec::new();

        // ------------------------------------------------ sample list
        card(ui, |ui| {
            ui.horizontal(|ui| {
                section(ui, "Sample list");
                ui.with_layout(Layout::right_to_left(Align::Center), |ui| {
                    badge(ui, &format!("{zc} ZONES"), pal().dim, pal().panel_2);
                });
            });
            ui.add_space(2.0);
            egui::ScrollArea::vertical()
                .id_salt(("sampler_sample_list", idx))
                .max_height(128.0)
                .auto_shrink([false, true])
                .show(ui, |ui| {
                    if zones.is_empty() {
                        ui.add_space(4.0);
                        ui.label(
                            RichText::new(tr("No sample zones yet. Load a WAV file or add a bank sample below."))
                                .size(10.5)
                                .color(pal().dim),
                        );
                        ui.add_space(4.0);
                    }
                    for (i, z) in zones.iter().enumerate() {
                        let sid = z.get("sampleId").and_then(|v| v.as_str()).unwrap_or("");
                        let name = bank_label(&bank, sid);
                        let lo = z.get("lo").and_then(|v| v.as_i64()).unwrap_or(0);
                        let hi = z.get("hi").and_then(|v| v.as_i64()).unwrap_or(127);
                        let vlo = z.get("velLo").and_then(|v| v.as_i64()).unwrap_or(0);
                        let vhi = z.get("velHi").and_then(|v| v.as_i64()).unwrap_or(127);
                        let muted = jbool(z, "mute", false);
                        let ps_on = z.get("ps").is_some_and(|p| p.is_object());
                        let selected = i == self.sampler_zone;
                        let (rect, resp) = ui.allocate_exact_size(
                            Vec2::new(ui.available_width(), 24.0),
                            Sense::click(),
                        );
                        let c = *pal();
                        let p = ui.painter();
                        let fill = if selected {
                            c.accent_bg
                        } else if resp.hovered() {
                            c.panel_2
                        } else {
                            c.list_row
                        };
                        p.rect_filled(rect, CornerRadius::same(4), fill);
                        if selected {
                            p.rect_stroke(
                                rect,
                                CornerRadius::same(4),
                                Stroke::new(1.0_f32, c.accent_line),
                                StrokeKind::Inside,
                            );
                        }
                        p.text(
                            egui::pos2(rect.left() + 6.0, rect.center().y),
                            Align2::LEFT_CENTER,
                            format!("{:02X}", i),
                            mono(9.5),
                            c.dim,
                        );
                        p.circle_filled(
                            egui::pos2(rect.left() + 29.0, rect.center().y),
                            3.5,
                            if muted { c.dim_3 } else { zone_color(i) },
                        );
                        p.text(
                            egui::pos2(rect.left() + 38.0, rect.center().y),
                            Align2::LEFT_CENTER,
                            truncate(&name, 18),
                            prop(12.0),
                            if muted {
                                c.dim
                            } else if selected {
                                c.bright
                            } else {
                                c.text
                            },
                        );
                        let right = rect.right() - 7.0;
                        if muted {
                            p.text(
                                egui::pos2(right, rect.center().y),
                                Align2::RIGHT_CENTER,
                                "M",
                                mono(9.5),
                                c.accent,
                            );
                        }
                        if ps_on {
                            p.text(
                                egui::pos2(right - 14.0, rect.center().y),
                                Align2::RIGHT_CENTER,
                                "PS",
                                mono(8.5),
                                c.yellow,
                            );
                        }
                        p.text(
                            egui::pos2(right - 34.0, rect.center().y),
                            Align2::RIGHT_CENTER,
                            format!("{lo}–{hi}"),
                            mono(9.0),
                            c.dim,
                        );
                        let resp = resp.on_hover_text(format!(
                            "{name} · {sid}\nkeys {lo}–{hi} · velocity {vlo}–{vhi}\nclick to edit this zone"
                        ));
                        if resp.clicked() {
                            actions.push(SamplerAct::SelectZone(i));
                        }
                    }
                });
            ui.add_space(4.0);
            let mut new_pick: Option<usize> = None;
            ui.horizontal_wrapped(|ui| {
                ui.spacing_mut().item_spacing.x = 5.0;
                if samples.is_empty() {
                    ui.label(RichText::new(tr("The sample bank is empty")).size(10.5).color(pal().dim));
                } else {
                    egui::ComboBox::from_id_salt("sampler_bank_pick")
                        .selected_text(truncate(&bank_labels[bank_pick], 20))
                        .width(170.0)
                        .show_ui(ui, |ui| {
                            for (i, label) in bank_labels.iter().enumerate() {
                                if ui.selectable_label(bank_pick == i, label).clicked() {
                                    new_pick = Some(i);
                                }
                            }
                        });
                }
                if btn(ui, "+ Add zone", false)
                    .on_hover_text("Map the picked sample across the key range and make this instrument a sampler")
                    .clicked()
                    && !samples.is_empty()
                {
                    actions.push(SamplerAct::AddZoneFromBank);
                }
                if btn(ui, "Load WAV…", false)
                    .on_hover_text("Import a .wav file into the bank and add it as a zone")
                    .clicked()
                {
                    actions.push(SamplerAct::LoadWav);
                }
            });
            if let Some(i) = new_pick {
                actions.push(SamplerAct::PickBank(i));
            }
            if let Some(meta) = bank_metas.get(bank_pick) {
                ui.label(
                    RichText::new(format!("Bank · {}", meta))
                        .monospace()
                        .size(9.5)
                        .color(pal().dim_2),
                );
            }
        });

        if zc == 0 {
            ui.add_space(5.0);
            card(ui, |ui| {
                empty_state(
                    ui,
                    "No sample zones",
                    "Load a WAV file or add a sample from the bank above to start building a sampler instrument.",
                );
            });
            self.apply_sampler_actions(idx, 0, actions);
            return;
        }

        let zi = self.sampler_zone.min(zc - 1);
        let zone0 = zones[zi].clone();
        let sid = zone0
            .get("sampleId")
            .and_then(|v| v.as_str())
            .unwrap_or("")
            .to_string();
        let audio = self.sampler_audio(&sid);
        let frames = audio.as_ref().map(|a| a.frames()).unwrap_or(0);
        let sel_key = (idx, zi, sid.clone(), frames);
        if self.sampler_sel_key != sel_key {
            self.sampler_sel = (0, frames);
            self.sampler_sel_key = sel_key;
        }
        let mut sel = self.sampler_sel;
        let mut sel_drag = self.sampler_sel_drag;
        let mut marker_drag = self.sampler_marker;
        let mut zone_edit = zone0.clone();
        let mut edit_action: Option<SampleOp> = None;
        let mut do_undo = false;
        let mut preview_wave = false;
        let mut slice_transient = self.sampler_slice_transient;
        let mut slice_count = self.sampler_slice_count;
        let mut slice_sens = self.sampler_slice_sens;
        let mut slice_go = false;

        // ------------------------------------------------ waveform
        card(ui, |ui| {
            ui.horizontal(|ui| {
                section(ui, "Waveform");
                ui.with_layout(Layout::right_to_left(Align::Center), |ui| {
                    let name = bank_label(&bank, &sid);
                    ui.label(
                        RichText::new(format!("ZONE {:02} · {}", zi, truncate(&name, 18)))
                            .size(10.0)
                            .color(pal().dim),
                    );
                });
            });
            ui.add_space(2.0);
            let Some(smp) = audio.as_ref() else {
                ui.label(
                    RichText::new(tr("This zone's sample has no audio in the bank."))
                        .size(11.0)
                        .color(pal().dim),
                );
                return;
            };
            let total = frames.max(1) as f32;
            let z_start = zone_edit
                .get("start")
                .and_then(|v| v.as_u64())
                .unwrap_or(0) as usize;
            let z_start = z_start.min(frames);
            let z_end_raw = zone_edit
                .get("end")
                .and_then(|v| v.as_u64())
                .unwrap_or(0) as usize;
            let z_end = if z_end_raw == 0 || z_end_raw > frames {
                frames
            } else {
                z_end_raw
            };
            let loop_on = zone_edit
                .get("loop")
                .is_some_and(|l| jbool(l, "on", false));
            let lp_start_raw = zone_edit
                .get("loop")
                .and_then(|l| l.get("start"))
                .and_then(|v| v.as_u64())
                .unwrap_or(0) as usize;
            let lp_end_raw = zone_edit
                .get("loop")
                .and_then(|l| l.get("end"))
                .and_then(|v| v.as_u64())
                .unwrap_or(0) as usize;
            let lp_start = lp_start_raw.min(frames);
            let lp_end = if lp_end_raw == 0 || lp_end_raw > frames {
                z_end
            } else {
                lp_end_raw.min(frames)
            };
            let width = ui.available_width().max(160.0);
            let (rect, resp) = ui.allocate_exact_size(Vec2::new(width, 164.0), Sense::click_and_drag());
            let frame_to_x = |f: usize| -> f32 {
                rect.left() + (f as f32 / total) * rect.width()
            };
            let px_to_frame = |x: f32| -> usize {
                let t = ((x - rect.left()) / rect.width().max(1.0)).clamp(0.0, 1.0);
                (t * frames as f32).round() as usize
            };
            let ptr = ui.input(|i| i.pointer.interact_pos());
            let primary_pressed = ui.input(|i| i.pointer.primary_pressed());
            let primary_down = ui.input(|i| i.pointer.primary_down());
            let primary_released = ui.input(|i| i.pointer.primary_released());
            let hovered = resp.hovered();

            let near_marker = |pos: egui::Pos2| -> Option<u8> {
                let mut near: Option<(u8, f32)> = None;
                let mut consider = |id: u8, f: usize| {
                    let d = (frame_to_x(f) - pos.x).abs();
                    if d <= 7.0 && near.map(|(_, bd)| d < bd).unwrap_or(true) {
                        near = Some((id, d));
                    }
                };
                consider(0, z_start);
                consider(1, z_end);
                if loop_on {
                    consider(2, lp_start);
                    consider(3, lp_end);
                }
                near.map(|(id, _)| id)
            };

            if hovered && primary_pressed {
                if let Some(pos) = ptr {
                    if let Some(id) = near_marker(pos) {
                        marker_drag = Some(id);
                        sel_drag = None;
                    } else {
                        let f = px_to_frame(pos.x);
                        sel_drag = Some(f);
                        sel = (f, f);
                        marker_drag = None;
                    }
                }
            }
            if primary_down {
                if let Some(pos) = ptr {
                    let f = px_to_frame(pos.x);
                    if let Some(id) = marker_drag {
                        match id {
                            0 => {
                                let v = f.min(z_end.saturating_sub(1)).min(frames);
                                zone_edit["start"] = json!(v);
                            }
                            1 => {
                                let v = f.max(z_start.saturating_add(1)).min(frames);
                                zone_edit["end"] = json!(if v >= frames { 0 } else { v });
                            }
                            2 => {
                                let hi = lp_end.saturating_sub(1).max(z_start).min(frames);
                                let v = f.clamp(z_start.min(hi), hi);
                                if !zone_edit.get("loop").is_some_and(|v| v.is_object()) {
                                    zone_edit["loop"] = json!({"on": false, "start": 0, "end": 0});
                                }
                                if let Some(lp) = zone_edit.get_mut("loop") {
                                    lp["start"] = json!(v);
                                }
                            }
                            3 => {
                                let lo = lp_start.saturating_add(1).min(z_end).max(1).min(frames);
                                let v = f.clamp(lo.min(z_end), z_end);
                                if !zone_edit.get("loop").is_some_and(|v| v.is_object()) {
                                    zone_edit["loop"] = json!({"on": false, "start": 0, "end": 0});
                                }
                                if let Some(lp) = zone_edit.get_mut("loop") {
                                    lp["end"] = json!(v);
                                }
                            }
                            _ => {}
                        }
                    } else if let Some(anchor) = sel_drag {
                        sel = (anchor.min(f), anchor.max(f));
                    }
                }
            }
            if primary_released {
                marker_drag = None;
                sel_drag = None;
            }
            if hovered {
                let icon = if marker_drag.is_some() {
                    egui::CursorIcon::Grabbing
                } else if ptr.is_some_and(|p| near_marker(p).is_some()) {
                    egui::CursorIcon::ResizeHorizontal
                } else {
                    egui::CursorIcon::Crosshair
                };
                ui.ctx().set_cursor_icon(icon);
            }

            // Paint the waveform: window shading, selection, loop, peaks, markers.
            let c = *pal();
            let sa = sel.0.min(sel.1).min(frames);
            let sb = sel.0.max(sel.1).min(frames);
            {
                let p = ui.painter_at(rect);
                p.rect_filled(rect, CornerRadius::same(4), c.well);
                let sx = frame_to_x(z_start);
                let ex = frame_to_x(z_end);
                if sx > rect.left() + 0.5 {
                    p.rect_filled(
                        Rect::from_min_max(rect.left_top(), egui::pos2(sx, rect.bottom())),
                        CornerRadius::ZERO,
                        Color32::from_black_alpha(if c.is_light { 26 } else { 86 }),
                    );
                }
                if ex < rect.right() - 0.5 {
                    p.rect_filled(
                        Rect::from_min_max(egui::pos2(ex, rect.top()), rect.right_bottom()),
                        CornerRadius::ZERO,
                        Color32::from_black_alpha(if c.is_light { 26 } else { 86 }),
                    );
                }
                if sb > sa {
                    p.rect_filled(
                        Rect::from_min_max(
                            egui::pos2(frame_to_x(sa), rect.top()),
                            egui::pos2(frame_to_x(sb), rect.bottom()),
                        ),
                        CornerRadius::ZERO,
                        with_alpha(c.cyan, if c.is_light { 46 } else { 34 }),
                    );
                }
                if loop_on && lp_end > lp_start {
                    let lx = frame_to_x(lp_start);
                    let ly = frame_to_x(lp_end);
                    p.rect_filled(
                        Rect::from_min_max(egui::pos2(lx, rect.top()), egui::pos2(ly, rect.bottom())),
                        CornerRadius::ZERO,
                        with_alpha(c.yellow, 18),
                    );
                }
                let mid = rect.center().y;
                p.line_segment(
                    [
                        egui::pos2(rect.left(), mid),
                        egui::pos2(rect.right(), mid),
                    ],
                    Stroke::new(1.0_f32, c.line_soft),
                );
                let amp = rect.height() * 0.45;
                let cols = rect.width().floor().max(1.0) as usize;
                for col in 0..cols {
                    let a0 = (col as f64 / cols as f64 * frames as f64).floor() as usize;
                    let a1 = (((col as f64 + 1.0) / cols as f64 * frames as f64).ceil() as usize)
                        .max(a0 + 1);
                    if let Some((lo, hi)) = smp.minmax(a0, a1) {
                        let x = rect.left() + col as f32 + 0.5;
                        let y_hi = mid - hi.clamp(-1.0, 1.0) * amp;
                        let y_lo = mid - lo.clamp(-1.0, 1.0) * amp;
                        let (y0, y1) = (y_hi.min(y_lo), (y_hi.max(y_lo)).max(y_hi.min(y_lo) + 0.7));
                        p.line_segment([egui::pos2(x, y0), egui::pos2(x, y1)], Stroke::new(1.0_f32, c.cyan));
                    }
                }
                for (id, f) in [(0u8, z_start), (1u8, z_end)] {
                    let x = frame_to_x(f);
                    let color = if marker_drag == Some(id) {
                        c.bright
                    } else {
                        c.green
                    };
                    p.line_segment(
                        [egui::pos2(x, rect.top()), egui::pos2(x, rect.bottom())],
                        Stroke::new(1.5_f32, color),
                    );
                    p.rect_filled(
                        Rect::from_min_size(egui::pos2(x - 4.0, rect.top()), Vec2::new(8.0, 5.0)),
                        CornerRadius::same(1),
                        color,
                    );
                }
                if loop_on {
                    for (id, f) in [(2u8, lp_start), (3u8, lp_end)] {
                        let x = frame_to_x(f);
                        let color = if marker_drag == Some(id) {
                            c.bright
                        } else {
                            c.yellow
                        };
                        p.line_segment(
                            [egui::pos2(x, rect.top()), egui::pos2(x, rect.bottom())],
                            Stroke::new(1.5_f32, color),
                        );
                        p.rect_filled(
                            Rect::from_min_size(
                                egui::pos2(x - 4.0, rect.bottom() - 5.0),
                                Vec2::new(8.0, 5.0),
                            ),
                            CornerRadius::same(1),
                            color,
                        );
                    }
                }
                p.text(
                    egui::pos2(rect.left() + 5.0, rect.bottom() - 4.0),
                    Align2::LEFT_BOTTOM,
                    "0.00 s",
                    mono(8.5),
                    c.dim_2,
                );
                p.text(
                    egui::pos2(rect.right() - 5.0, rect.bottom() - 4.0),
                    Align2::RIGHT_BOTTOM,
                    format!("{:.2} s", smp.duration()),
                    mono(8.5),
                    c.dim_2,
                );
            }
            ui.add_space(2.0);
            ui.horizontal_wrapped(|ui| {
                ui.spacing_mut().item_spacing.x = 8.0;
                ui.label(
                    RichText::new(format!(
                        "{} frames · {:.0} Hz · {} · peak {:.3}",
                        frames,
                        smp.rate.round(),
                        if smp.ch == 2 { "stereo" } else { "mono" },
                        smp.peak()
                    ))
                    .monospace()
                    .size(10.0)
                    .color(c.dim),
                );
            });
            ui.horizontal_wrapped(|ui| {
                ui.spacing_mut().item_spacing.x = 8.0;
                ui.label(
                    RichText::new(format!(
                        "Selection {}–{} · {} frames · {:.3} s",
                        sa,
                        sb,
                        sb.saturating_sub(sa),
                        sb.saturating_sub(sa) as f64 / smp.rate.max(1.0)
                    ))
                    .monospace()
                    .size(10.0)
                    .color(c.text_2),
                );
                if loop_on {
                    ui.label(
                        RichText::new(format!("Loop {}–{}", lp_start, lp_end))
                            .monospace()
                            .size(10.0)
                            .color(c.yellow),
                    );
                }
            });
            ui.add_space(3.0);
            ui.horizontal_wrapped(|ui| {
                ui.spacing_mut().item_spacing = Vec2::new(4.0, 4.0);
                let tools: [(&str, SampleOp, &str); 8] = [
                    ("Trim", SampleOp::Trim, "Cut the sample down to the selection"),
                    ("Fade in", SampleOp::FadeIn, "Fade the selection up from silence"),
                    ("Fade out", SampleOp::FadeOut, "Fade the selection to silence"),
                    ("Normalize", SampleOp::Normalize, "Bring the loudest peak to 0.99"),
                    ("Reverse", SampleOp::Reverse, "Play the sample backwards"),
                    ("Mono", SampleOp::Mono, "Mix both channels down to one"),
                    ("−3 dB", SampleOp::GainDown, "Lower the whole sample by 3 dB"),
                    ("+3 dB", SampleOp::GainUp, "Raise the whole sample by 3 dB"),
                ];
                for (label, op, tip) in tools {
                    if btn(ui, label, false).on_hover_text(tip).clicked() {
                        edit_action = Some(op);
                    }
                }
                if btn_enabled(ui, "Undo", false, has_undo)
                    .on_hover_text("Undo the last sample edit")
                    .clicked()
                {
                    do_undo = true;
                }
                if btn(ui, "All", false)
                    .on_hover_text("Select the whole sample")
                    .clicked()
                {
                    sel = (0, frames);
                    sel_drag = None;
                }
                if btn(ui, "Preview", false)
                    .on_hover_text("Hear this zone at its root degree")
                    .clicked()
                {
                    preview_wave = true;
                }
            });
            ui.horizontal_wrapped(|ui| {
                ui.spacing_mut().item_spacing.x = 4.0;
                if btn(ui, "Window ← sel", false)
                    .on_hover_text("Play only the selection: set the zone's window to it")
                    .clicked()
                {
                    // A plain click leaves a zero-width selection: give it at
                    // least one frame so the window never becomes empty.
                    let wstart = sa.min(frames.saturating_sub(1));
                    let wend = sb.max(wstart + 1).min(frames);
                    zone_edit["start"] = json!(wstart);
                    zone_edit["end"] = json!(if wend >= frames { 0 } else { wend });
                }
                if btn(ui, "Loop ← sel", false)
                    .on_hover_text("Loop the selection")
                    .clicked()
                {
                    let lstart = sa.min(frames.saturating_sub(1));
                    let lend = sb.max(lstart + 1).min(frames.max(1));
                    if !zone_edit.get("loop").is_some_and(|v| v.is_object()) {
                        zone_edit["loop"] = json!({"on": false, "start": 0, "end": 0});
                    }
                    if let Some(lp) = zone_edit.get_mut("loop") {
                        lp["on"] = json!(true);
                        lp["start"] = json!(lstart);
                        lp["end"] = json!(lend);
                    }
                }
                if btn(ui, "Whole file", false)
                    .on_hover_text("Clear the zone window and play the whole sample")
                    .clicked()
                {
                    zone_edit["start"] = json!(0);
                    zone_edit["end"] = json!(0);
                }
            });
            ui.horizontal_wrapped(|ui| {
                ui.spacing_mut().item_spacing.x = 4.0;
                ui.label(RichText::new("Slice").size(10.0).color(pal().dim));
                let mut mode = slice_transient;
                egui::ComboBox::from_id_salt("sampler_slice_mode")
                    .selected_text(if mode { "Transients" } else { "Equal" })
                    .width(92.0)
                    .show_ui(ui, |ui| {
                        ui.selectable_value(&mut mode, false, "Equal spans");
                        ui.selectable_value(&mut mode, true, "Detected attacks");
                    });
                slice_transient = mode;
                if slice_transient {
                    ui.label(RichText::new("Sens").size(10.0).color(pal().dim));
                    ui.add(egui::Slider::new(&mut slice_sens, 0.0..=1.0).show_value(false))
                        .on_hover_text("Higher finds more attacks");
                } else {
                    ui.label(RichText::new("Count").size(10.0).color(pal().dim));
                    let mut n = slice_count as i64;
                    if ui.add(egui::DragValue::new(&mut n).range(2..=64)).changed() {
                        slice_count = n.clamp(2, 64) as usize;
                    }
                }
                if btn(ui, "Slice to instrument", false)
                    .on_hover_text(
                        "New sampler instrument: one zone per slice over the selection (or whole file), mapped to consecutive degrees from this octave",
                    )
                    .clicked()
                {
                    slice_go = true;
                }
            });
        });

        // ------------------------------------------------ keyzones + properties
        let divisions = self.project.tuning_divisions().round().max(1.0) as i64;
        let is_12edo = self.project.tuning_is_12edo();
        let mut key_max = 127i64;
        for z in &zones {
            for k in ["lo", "hi", "root"] {
                if let Some(v) = z.get(k).and_then(|x| x.as_i64()) {
                    key_max = key_max.max(v);
                }
            }
        }
        key_max = key_max.clamp(12, 1023);
        let frames_i = frames as i64;
        card(ui, |ui| {
            ui.horizontal(|ui| {
                section(ui, "Keyzones & sample");
                ui.with_layout(Layout::right_to_left(Align::Center), |ui| {
                    badge(
                        ui,
                        &format!("ZONE {:02}", zi),
                        zone_color(zi),
                        pal().panel_2,
                    );
                });
            });
            ui.add_space(2.0);
            let lanes_shown = zones.len();
            let lane_h = 8.0f32;
            let rows_h = (lanes_shown as f32 * (lane_h + 2.0)).max(lane_h);
            let map_h = rows_h + 20.0;
            let (rect, resp) = ui.allocate_exact_size(
                Vec2::new(ui.available_width(), map_h),
                Sense::click(),
            );
            let bars = Rect::from_min_max(
                egui::pos2(rect.left() + 3.0, rect.top() + 4.0),
                egui::pos2(rect.right() - 3.0, rect.bottom() - 14.0),
            );
            let x_of = |deg: f64| -> f32 {
                bars.left() + (deg / key_max.max(1) as f64).clamp(0.0, 1.0) as f32 * bars.width()
            };
            {
                let p = ui.painter_at(rect);
                let c = *pal();
                p.rect_filled(rect, CornerRadius::same(5), c.well);
                p.rect_stroke(
                    rect,
                    CornerRadius::same(5),
                    Stroke::new(1.0_f32, c.line_soft),
                    StrokeKind::Inside,
                );
                let mut oct = 0i64;
                while oct * divisions <= key_max {
                    let deg = oct * divisions;
                    let x = x_of(deg as f64);
                    p.line_segment(
                        [egui::pos2(x, bars.top()), egui::pos2(x, bars.bottom())],
                        Stroke::new(1.0_f32, c.line_soft),
                    );
                    let label = if is_12edo {
                        format!("{oct}")
                    } else {
                        format!("{deg}")
                    };
                    p.text(
                        egui::pos2(x + 2.0, rect.bottom() - 3.0),
                        Align2::LEFT_BOTTOM,
                        label,
                        mono(8.0),
                        c.dim_2,
                    );
                    oct += 1;
                }
                for (i, z) in zones.iter().enumerate() {
                    let y = bars.top() + i as f32 * (lane_h + 2.0);
                    let lo = z.get("lo").and_then(|v| v.as_i64()).unwrap_or(0).min(key_max);
                    let hi = z.get("hi").and_then(|v| v.as_i64()).unwrap_or(127).min(key_max);
                    let (a, b) = (lo.min(hi), lo.max(hi));
                    let x0 = x_of(a as f64);
                    let x1 = x_of((b + 1) as f64).min(bars.right());
                    let color = zone_color(i);
                    let muted = jbool(z, "mute", false);
                    let alpha = if muted {
                        50
                    } else if i == zi {
                        220
                    } else {
                        120
                    };
                    p.rect_filled(
                        Rect::from_min_size(egui::pos2(x0, y), Vec2::new((x1 - x0).max(2.0), lane_h)),
                        CornerRadius::same(2),
                        with_alpha(color, alpha),
                    );
                    if i == zi {
                        p.rect_stroke(
                            Rect::from_min_size(
                                egui::pos2(x0, y),
                                Vec2::new((x1 - x0).max(2.0), lane_h),
                            ),
                            CornerRadius::same(2),
                            Stroke::new(1.0_f32, c.bright),
                            StrokeKind::Inside,
                        );
                    }
                    let root = z.get("root").and_then(|v| v.as_i64()).unwrap_or(0);
                    let rx = x_of((root.clamp(0, key_max)) as f64);
                    p.line_segment(
                        [
                            egui::pos2(rx, y - 1.0),
                            egui::pos2(rx, y + lane_h + 1.0),
                        ],
                        Stroke::new(1.5_f32, c.bright),
                    );
                }
            }
            if resp.clicked() {
                if let Some(pos) = resp.interact_pointer_pos() {
                    let lane = if pos.y >= bars.top() {
                        ((pos.y - bars.top()) / (lane_h + 2.0)).floor() as usize
                    } else {
                        usize::MAX
                    };
                    if lane < zones.len() && lane != zi {
                        // Click another row to edit that zone.
                        actions.push(SamplerAct::SelectZone(lane));
                    } else {
                        let t = ((pos.x - bars.left()) / bars.width().max(1.0)).clamp(0.0, 1.0);
                        let deg = (t * key_max as f32).round() as i64;
                        zone_edit["root"] = json!(deg);
                    }
                }
            }
            let _ = resp.on_hover_text("Click another row to select its zone; click this zone's row to set its root degree. Every row is one zone.");
            ui.add_space(3.0);
            ui.horizontal_wrapped(|ui| {
                ui.spacing_mut().item_spacing.x = 6.0;
                zone_int(ui, "Root", &mut zone_edit, "root", 0, 512);
                zone_int(ui, "Lo", &mut zone_edit, "lo", 0, 512);
                zone_int(ui, "Hi", &mut zone_edit, "hi", 0, 512);
            });
            ui.horizontal_wrapped(|ui| {
                ui.spacing_mut().item_spacing.x = 6.0;
                zone_int(ui, "Vel lo", &mut zone_edit, "velLo", 0, 127);
                zone_int(ui, "Vel hi", &mut zone_edit, "velHi", 0, 127);
                zone_num(ui, "Gain", &mut zone_edit, "gain", -60.0, 12.0, 0.1, 1, " dB");
                zone_num(ui, "Tune", &mut zone_edit, "tune", -2400.0, 2400.0, 1.0, 0, " ¢");
            });
            ui.add_space(2.0);
            let loop_on = zone_edit
                .get("loop")
                .is_some_and(|l| jbool(l, "on", false));
            ui.horizontal_wrapped(|ui| {
                ui.spacing_mut().item_spacing.x = 6.0;
                if pill_button(ui, "LOOP", loop_on, pal().ok)
                    .on_hover_text("Loop inside the zone window; drag the yellow markers on the waveform")
                    .clicked()
                {
                    if !zone_edit.get("loop").is_some_and(|v| v.is_object()) {
                        zone_edit["loop"] = json!({"on": false, "start": 0, "end": 0});
                    }
                    if let Some(lp) = zone_edit.get_mut("loop") {
                        lp["on"] = json!(!loop_on);
                    }
                }
                if loop_on {
                    let mut ls = zone_edit["loop"]
                        .get("start")
                        .and_then(|v| v.as_i64())
                        .unwrap_or(0)
                        .clamp(0, frames_i);
                    ui.label(RichText::new("in").size(10.0).color(pal().dim));
                    if ui
                        .add(egui::DragValue::new(&mut ls).range(0..=frames_i).speed(1.0))
                        .on_hover_text("Loop start frame (0 = zone window start)")
                        .changed()
                    {
                        zone_edit["loop"]["start"] = json!(ls);
                    }
                    let mut le = zone_edit["loop"]
                        .get("end")
                        .and_then(|v| v.as_i64())
                        .unwrap_or(0)
                        .clamp(0, frames_i);
                    ui.label(RichText::new("out").size(10.0).color(pal().dim));
                    if ui
                        .add(egui::DragValue::new(&mut le).range(0..=frames_i).speed(1.0))
                        .on_hover_text("Loop end frame (0 = zone window end)")
                        .changed()
                    {
                        zone_edit["loop"]["end"] = json!(le);
                    }
                }
            });
            ui.add_space(3.0);
            ui.horizontal_wrapped(|ui| {
                ui.spacing_mut().item_spacing = Vec2::new(4.0, 4.0);
                if btn(ui, "Octave", false)
                    .on_hover_text("Map this zone from its root through one octave")
                    .clicked()
                {
                    actions.push(SamplerAct::SpanOctave);
                }
                if btn(ui, "Full range", false)
                    .on_hover_text("Map this zone across the whole range")
                    .clicked()
                {
                    actions.push(SamplerAct::FillRange);
                }
                if btn(ui, "Distribute", false)
                    .on_hover_text("Spread every zone evenly across the instrument's mapped range")
                    .clicked()
                {
                    actions.push(SamplerAct::DistributeRanges);
                }
                if btn(ui, "Dup zone", false)
                    .on_hover_text("Copy this zone, for another velocity layer or key range")
                    .clicked()
                {
                    actions.push(SamplerAct::DuplicateZone(zi));
                }
                if btn(ui, "Vel layer", false)
                    .on_hover_text("Split this zone into soft (0–63) and hard (64–127) velocity layers")
                    .clicked()
                {
                    actions.push(SamplerAct::SplitVelocity(zi));
                }
                let mute_now = jbool(&zone_edit, "mute", false);
                if pill_button(ui, "MUTE", mute_now, pal().accent)
                    .on_hover_text("A muted zone is skipped; the next zone over the same keys answers")
                    .clicked()
                {
                    zone_edit["mute"] = json!(!mute_now);
                }
                if btn(ui, "Preview", false)
                    .on_hover_text("Hear this zone at its root degree")
                    .clicked()
                {
                    actions.push(SamplerAct::PreviewZone(zi));
                }
                if btn(ui, "Remove", false)
                    .on_hover_text("Remove this zone")
                    .clicked()
                {
                    actions.push(SamplerAct::RemoveZone(zi));
                }
            });
        });

        // ------------------------------------------------ PaulStretch
        ui.add_space(5.0);
        let ps_on = zone_edit.get("ps").is_some_and(|p| p.is_object());
        card(ui, |ui| {
            ui.horizontal(|ui| {
                section(ui, "PaulStretch");
                ui.with_layout(Layout::right_to_left(Align::Center), |ui| {
                    if zone_edit.get("ps").is_some_and(|p| p.is_object()) {
                        badge(ui, "ON", pal().yellow, pal().panel_2);
                    } else {
                        badge(ui, "OFF", pal().dim, pal().panel_2);
                    }
                });
            });
            ui.label(
                RichText::new(tr(
                    "Spectral time stretch built into the sampler. Turn it on to freeze or stretch this zone by a factor, with pitch shift, harmonics, filters, free envelopes and binaural beats.",
                ))
                .size(10.5)
                .color(pal().dim),
            );
            ui.add_space(3.0);
            if !ps_on {
                if btn(ui, "Enable PaulStretch", false)
                    .on_hover_text("Store the default PaulStretch settings on this zone")
                    .clicked()
                {
                    zone_edit["ps"] = PaulStretch::default().to_value();
                }
            }
            if zone_edit.get("ps").is_some_and(|p| p.is_object()) {
                let mut ps = PaulStretch::from_value(&zone_edit["ps"]);
                let mut clear = false;
                let mut picked: Option<usize> = None;
                ui.horizontal_wrapped(|ui| {
                    ui.spacing_mut().item_spacing.x = 5.0;
                    egui::ComboBox::from_id_salt(("sampler_ps_preset", idx, zi))
                        .selected_text("Preset…")
                        .width(140.0)
                        .show_ui(ui, |ui| {
                            for (i, name) in PS_PRESETS.iter().enumerate() {
                                if ui.selectable_label(false, *name).clicked() {
                                    picked = Some(i);
                                }
                            }
                        });
                    if btn(ui, "Clear", false)
                        .on_hover_text("Turn PaulStretch off for this zone")
                        .clicked()
                    {
                        clear = true;
                    }
                });
                if clear {
                    if let Some(obj) = zone_edit.as_object_mut() {
                        obj.remove("ps");
                    }
                } else {
                    let mut changed = picked.is_some();
                    if let Some(i) = picked {
                        ps = ps::preset(i);
                    }
                    if ps::render_controls(ui, ("sampler_ps", idx, zi), &mut ps) {
                        changed = true;
                    }
                    if changed {
                        zone_edit["ps"] = ps.to_value();
                    }
                }
            }
        });
        ui.add_space(5.0);

        // ------------------------------------------------ commit
        self.sampler_sel = (sel.0.min(frames), sel.1.min(frames));
        self.sampler_sel_drag = sel_drag;
        self.sampler_marker = marker_drag;
        if zone_edit != zone0 {
            let ps_changed = zone_edit.get("ps") != zone0.get("ps");
            self.apply_sampler_zone_edit(idx, zi, zone0.clone(), zone_edit.clone());
            if ps_changed {
                self.send_zone_ps(idx, zi);
            }
            self.status = format!("Sampler · {}", bank_label(&bank, &sid));
        }
        if let Some(op) = edit_action {
            actions.push(SamplerAct::Edit(op));
        }
        if do_undo {
            actions.push(SamplerAct::Undo);
        }
        if preview_wave {
            actions.push(SamplerAct::PreviewZone(zi));
        }
        self.sampler_slice_transient = slice_transient;
        self.sampler_slice_count = slice_count;
        self.sampler_slice_sens = slice_sens;
        if slice_go {
            actions.push(SamplerAct::Slice);
        }
        self.apply_sampler_actions(idx, zi, actions);
    }
}
