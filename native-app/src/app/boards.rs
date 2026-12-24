//! Mixer and Studio boards for the central workspace.

mod studio;

use super::*;
use crate::model::{FILTER_LABELS, FILTER_TYPES};
use egui::{Align, CornerRadius, Frame, Margin, Sense, Stroke, Vec2};
use serde_json::Value;

enum MixAction {
    Master(f64),
    TrackGain(usize, f64),
    TrackPan(usize, f64),
    TrackMute(usize, bool),
    TrackSolo(usize, bool),
    Send(usize, usize, f64),
    VcaAssign(usize, Option<usize>),
    Return(usize, Value),
    Vca(usize, f64),
}

/// One mixer strip, `height` pixels tall. Every strip shares the same
/// height so the bottom edges line up and the mixer fills its column.
fn strip(
    ui: &mut egui::Ui,
    title: &str,
    color: Color32,
    height: f32,
    add: impl FnOnce(&mut egui::Ui),
) {
    Frame::new()
        .fill(pal().panel)
        .stroke(Stroke::new(1.0_f32, pal().line))
        .corner_radius(9)
        .inner_margin(Margin::same(8))
        .show(ui, |ui| {
            ui.set_width(84.0);
            let inner_h = (height - 16.0).max(140.0);
            ui.set_min_height(inner_h);
            ui.set_max_height(inner_h);
            ui.vertical(|ui| {
                let (bar, _) = ui.allocate_exact_size(Vec2::new(84.0, 3.0), Sense::hover());
                ui.painter().rect_filled(bar, CornerRadius::same(1), color);
                ui.add_space(3.0);
                ui.label(
                    RichText::new(truncate(title, 12))
                        .size(10.5)
                        .strong()
                        .color(pal().text),
                );
                ui.add_space(2.0);
                add(ui);
            });
        });
}

/// Draw a fader group in the space between `body_top` and the strip footer.
/// Called at the end of a bottom-up strip body: the footer's top edge is
/// where the bottom-up used rect starts. Each strip fills the space its own
/// footer leaves free, so simple strips get a longer fader and no dead space.
fn fader_area(ui: &mut egui::Ui, body_top: f32, add: impl FnOnce(&mut egui::Ui, f32)) {
    let rect = ui.max_rect();
    let footer_top = ui.min_rect().top();
    let fader_h = (footer_top - body_top - 5.0).max(60.0);
    let fader_rect = egui::Rect::from_min_size(
        egui::pos2(rect.left(), body_top),
        Vec2::new(rect.width(), fader_h),
    );
    ui.scope_builder(
        egui::UiBuilder::new()
            .max_rect(fader_rect)
            .layout(Layout::top_down(Align::LEFT)),
        |ui| {
            ui.spacing_mut().slider_width = fader_h;
            add(ui, fader_h);
        },
    );
}

pub(super) fn return_message(r: usize, bus: &Value) -> Value {
    let type_name = bus.get("type").and_then(|v| v.as_str()).unwrap_or("lowpass");
    let ti = FILTER_TYPES.iter().position(|t| *t == type_name).unwrap_or(0) as u64;
    json!({
        "t": "ret", "ret": r,
        "gain": jnum(bus, "gain", 0.7),
        "pan": jnum(bus, "pan", 0.5),
        "filt": {
            "t": ti,
            "fc": jnum(bus, "cutoff", 8000.0).clamp(20.0, 20000.0),
            "res": jnum(bus, "res", 0.1).clamp(0.0, 0.97),
            "mod": 0.0, "rate": 0.0, "ph": 0.0, "gain": 1.0
        }
    })
}

impl NativeApp {
    pub(crate) fn broadcast_track_audible(&self) {
        let mut msgs = Vec::new();
        for tr in 0..self.project.track_count_song() {
            msgs.push(json!({"t": "trk", "tr": tr, "on": self.project.track_audible(tr)}));
        }
        if !msgs.is_empty() {
            self.host.send(msgs);
        }
    }

    pub(crate) fn mixer_view(&mut self, ui: &mut egui::Ui) {
        let mut actions: Vec<MixAction> = Vec::new();
        let mut clear_solos = false;
        let master = self.project.master_gain();
        let master_lvl = self.master_meter_level();
        let tr_count = self.project.track_count_song();
        let ret_count = self.project.return_count();
        let vca_count = self.project.vca_count();
        let any_solo = (0..tr_count).any(|tr| self.project.track_solo(tr));

        card(ui, |ui| {
            ui.horizontal_wrapped(|ui| {
                ui.spacing_mut().item_spacing.x = 6.0;
                section(ui, "Mixer");
                ui.label(
                    RichText::new(format!(
                        "{tr_count} tracks · {ret_count} returns · {vca_count} VCA groups"
                    ))
                    .size(10.5)
                    .color(pal().dim),
                );
                if btn(ui, "Clear solos", false)
                    .on_hover_text("Release every solo at once")
                    .clicked()
                {
                    clear_solos = true;
                }
                if any_solo {
                    badge(ui, "SOLO ACTIVE", pal().cyan, pal().solo_bg);
                }
                ui.label(
                    RichText::new("Scroll sideways for returns and VCAs · live to edo-host")
                        .size(9.5)
                        .color(pal().dim_2),
                );
            });
        });
        if clear_solos {
            self.push_undo();
            self.project.clear_solos();
            self.broadcast_track_audible();
            self.dirty = true;
            self.status = "Cleared all solos".into();
        }
        ui.add_space(4.0);
        // The strips fill the height left below the header, with room for
        // the scroll bars. The 400 px floor keeps track faders usable; a
        // shorter window scrolls vertically instead of clipping the footers.
        let rack_h = (ui.available_height() - 18.0).max(400.0);

        egui::ScrollArea::both()
            .id_salt("mixer_h")
            .auto_shrink([false, false])
            .show(ui, |ui| {
                ui.horizontal_top(|ui| {
                    ui.spacing_mut().item_spacing.x = 6.0;

                    // Master strip. The meter shows the host's post-master
                    // peak (after returns, master fader and limiter).
                    let mut mg = master;
                    strip(ui, "MASTER", pal().accent, rack_h, |ui| {
                        let lvl = master_lvl;
                        let body_top = ui.cursor().min.y;
                        // Bottom-up: the readout sits at the bottom edge and
                        // the fader fills the space above it, so every strip
                        // runs the full height of the mixer.
                        ui.with_layout(Layout::bottom_up(Align::LEFT), |ui| {
                            ui.label(RichText::new("MAIN OUT").size(8.5).color(pal().dim_2));
                            ui.label(
                                RichText::new(db_text(mg))
                                    .monospace()
                                    .size(9.5)
                                    .color(pal().dim),
                            );
                            fader_area(ui, body_top, |ui, fader_h| {
                                ui.horizontal(|ui| {
                                    let resp = ui.add(
                                        egui::Slider::new(&mut mg, 0.0..=1.4)
                                            .vertical()
                                            .show_value(false),
                                    );
                                    meter(ui, 10.0, fader_h, lvl as f32, true, pal().ok);
                                    if resp.changed() {
                                        actions.push(MixAction::Master(mg));
                                    }
                                });
                            });
                        });
                    });

                    // Track strips.
                    for tr in 0..tr_count {
                        let mut gain = self.project.track_gain(tr);
                        let mut pan = self.project.track_pan(tr);
                        let mute = self.project.track_mute(tr);
                        let solo = self.project.track_solo(tr);
                        let audible = self.project.track_audible(tr);
                        let sends = self.project.track_sends(tr);
                        let vca_sel = self
                            .project
                            .track_vca(tr)
                            .filter(|v| *v < vca_count)
                            .map(|v| v as i64)
                            .unwrap_or(-1);
                        let color = track_color(tr);
                        let title = format!("{:02X} {}", tr, self.project.track_name(tr));
                        strip(ui, &title, color, rack_h, |ui| {
                            // Real host peak for this strip, scaled like the HTML
                            // meters; muted or silent tracks fall to zero.
                            let lvl = if audible { self.track_meter_level(tr) } else { 0.0 };
                            let body_top = ui.cursor().min.y;
                            // Bottom-up: the footer controls stay at the bottom
                            // edge and the fader fills the space above them, so
                            // every strip runs the full height of the mixer.
                            ui.with_layout(Layout::bottom_up(Align::LEFT), |ui| {
                                let mut pick = vca_sel;
                                ui.horizontal(|ui| {
                                    ui.label(RichText::new("VCA").size(8.5).color(pal().dim_2));
                                    let label = if pick < 0 {
                                        "-".to_string()
                                    } else {
                                        format!("{}", pick + 1)
                                    };
                                    egui::ComboBox::from_id_salt(("mix_vca", tr))
                                        .selected_text(label)
                                        .width(42.0)
                                        .show_ui(ui, |ui| {
                                            if ui.selectable_label(pick < 0, "None").clicked() {
                                                pick = -1;
                                            }
                                            for v in 0..vca_count {
                                                if ui.selectable_label(pick == v as i64, format!("VCA {}", v + 1)).clicked() {
                                                    pick = v as i64;
                                                }
                                            }
                                        });
                                });
                                if pick != vca_sel {
                                    actions.push(MixAction::VcaAssign(
                                        tr,
                                        if pick < 0 { None } else { Some(pick as usize) },
                                    ));
                                }
                                ui.add_space(1.0);
                                for bus in (0..4).rev() {
                                    let mut level = sends[bus];
                                    ui.horizontal(|ui| {
                                        ui.spacing_mut().item_spacing.x = 3.0;
                                        ui.label(
                                            RichText::new(format!("{}", (b'A' + bus as u8) as char))
                                                .monospace()
                                                .size(9.0)
                                                .color(if level > 0.0 { pal().cyan } else { pal().dim_2 }),
                                        );
                                        ui.scope(|ui| {
                                            ui.spacing_mut().slider_width = 50.0;
                                            if ui
                                                .add(egui::Slider::new(&mut level, 0.0..=1.0).show_value(false))
                                                .on_hover_text(format!("Send {} · {:.0}%", (b'A' + bus as u8) as char, level * 100.0))
                                                .changed()
                                            {
                                                actions.push(MixAction::Send(tr, bus, level));
                                            }
                                        });
                                    });
                                }
                                ui.add_space(1.0);
                                ui.horizontal(|ui| {
                                    ui.spacing_mut().item_spacing.x = 5.0;
                                    if pill_button(ui, "M", mute, pal().accent)
                                        .on_hover_text("Mute this track")
                                        .clicked()
                                    {
                                        actions.push(MixAction::TrackMute(tr, !mute));
                                    }
                                    if pill_button(ui, "S", solo, pal().cyan)
                                        .on_hover_text("Solo this track")
                                        .clicked()
                                    {
                                        actions.push(MixAction::TrackSolo(tr, !solo));
                                    }
                                });
                                ui.horizontal(|ui| {
                                    ui.label(RichText::new("L").size(8.5).color(pal().dim_2));
                                    ui.with_layout(Layout::right_to_left(Align::Center), |ui| {
                                        ui.label(RichText::new("R").size(8.5).color(pal().dim_2));
                                    });
                                });
                                ui.scope(|ui| {
                                    ui.spacing_mut().slider_width = 68.0;
                                    if ui
                                        .add(egui::Slider::new(&mut pan, 0.0..=1.0).show_value(false))
                                        .on_hover_text(format!("Pan {:.0}%", pan * 100.0))
                                        .changed()
                                    {
                                        actions.push(MixAction::TrackPan(tr, pan));
                                    }
                                });
                                ui.add_space(1.0);
                                ui.label(
                                    RichText::new(db_text(gain))
                                        .monospace()
                                        .size(9.5)
                                        .color(if audible { pal().dim } else { pal().dim_2 }),
                                );
                                fader_area(ui, body_top, |ui, fader_h| {
                                    ui.horizontal(|ui| {
                                        let resp = ui.add(
                                            egui::Slider::new(&mut gain, 0.0..=1.5)
                                                .vertical()
                                                .show_value(false),
                                        );
                                        meter(
                                            ui,
                                            10.0,
                                            fader_h,
                                            lvl,
                                            true,
                                            if audible { color } else { pal().dim_2 },
                                        );
                                        if resp.changed() {
                                            actions.push(MixAction::TrackGain(tr, gain));
                                        }
                                    });
                                });
                            });
                        });
                    }

                    // Return buses.
                    for r in 0..ret_count {
                        let mut bus = self.project.return_bus(r);
                        let name = bus.get("name").and_then(|v| v.as_str()).unwrap_or("Return").to_string();
                        let mut changed = false;
                        strip(ui, &format!("{name}"), pal().cyan, rack_h, |ui| {
                            let mut gain = jnum(&bus, "gain", 0.7);
                            let mut pan = jnum(&bus, "pan", 0.5);
                            // The host reports per-instrument and master peaks
                            // only; a return bus has no separate peak stream.
                            let lvl = (master_lvl * 0.65).clamp(0.0, 1.0);
                            let body_top = ui.cursor().min.y;
                            ui.with_layout(Layout::bottom_up(Align::LEFT), |ui| {
                                let mut cutoff = jnum(&bus, "cutoff", 8000.0);
                                let mut res = jnum(&bus, "res", 0.1);
                                ui.label(RichText::new(format!("{:.0}Hz · {:.2}", cutoff, res)).monospace().size(8.5).color(pal().dim_2));
                                ui.scope(|ui| {
                                    ui.spacing_mut().slider_width = 60.0;
                                    if ui
                                        .add(egui::Slider::new(&mut res, 0.0..=0.95).show_value(false))
                                        .on_hover_text(format!("Resonance {:.2}", res))
                                        .changed()
                                    {
                                        bus["res"] = json!(res);
                                        changed = true;
                                    }
                                });
                                ui.scope(|ui| {
                                    ui.spacing_mut().slider_width = 60.0;
                                    if ui
                                        .add(egui::Slider::new(&mut cutoff, 100.0..=16000.0).logarithmic(true).show_value(false))
                                        .on_hover_text(format!("Cutoff {:.0} Hz", cutoff))
                                        .changed()
                                    {
                                        bus["cutoff"] = json!(cutoff);
                                        changed = true;
                                    }
                                });
                                let cur_type = bus.get("type").and_then(|v| v.as_str()).unwrap_or("lowpass");
                                let ti = FILTER_TYPES.iter().position(|t| *t == cur_type).unwrap_or(0);
                                egui::ComboBox::from_id_salt(("ret_type", r))
                                    .selected_text(FILTER_LABELS.get(ti).copied().unwrap_or("Low pass"))
                                    .width(76.0)
                                    .show_ui(ui, |ui| {
                                        for (i, label) in FILTER_LABELS.iter().enumerate() {
                                            if ui.selectable_label(ti == i, *label).clicked() {
                                                bus["type"] = json!(FILTER_TYPES[i]);
                                                changed = true;
                                            }
                                        }
                                    });
                                ui.scope(|ui| {
                                    ui.spacing_mut().slider_width = 68.0;
                                    if ui.add(egui::Slider::new(&mut pan, 0.0..=1.0).show_value(false)).changed() {
                                        bus["pan"] = json!(pan);
                                        changed = true;
                                    }
                                });
                                ui.label(RichText::new(db_text(gain)).monospace().size(9.5).color(pal().dim));
                                fader_area(ui, body_top, |ui, fader_h| {
                                    ui.horizontal(|ui| {
                                        if ui
                                            .add(egui::Slider::new(&mut gain, 0.0..=1.5).vertical().show_value(false))
                                            .changed()
                                        {
                                            bus["gain"] = json!(gain);
                                            changed = true;
                                        }
                                        meter(ui, 10.0, fader_h, lvl, true, pal().cyan);
                                    });
                                });
                            });
                        });
                        if changed {
                            actions.push(MixAction::Return(r, bus));
                        }
                    }

                    // VCA group strips.
                    for v in 0..vca_count {
                        let mut val = self.project.vca(v);
                        let name = val.get("name").and_then(|x| x.as_str()).unwrap_or("VCA").to_string();
                        let mut gain = jnum(&val, "gain", 1.0);
                        strip(ui, &format!("{name}"), pal().yellow, rack_h, |ui| {
                            let body_top = ui.cursor().min.y;
                            ui.with_layout(Layout::bottom_up(Align::LEFT), |ui| {
                                ui.label(RichText::new(db_text(gain)).monospace().size(8.5).color(pal().dim_2));
                                ui.label(RichText::new(format!("{:.2}x", gain)).monospace().size(9.5).color(pal().dim));
                                fader_area(ui, body_top, |ui, _| {
                                    let resp = ui.add(
                                        egui::Slider::new(&mut gain, 0.0..=2.0)
                                            .vertical()
                                            .show_value(false),
                                    );
                                    if resp.changed() {
                                        val["gain"] = json!(gain);
                                        actions.push(MixAction::Vca(v, gain));
                                    }
                                });
                            });
                        });
                    }
                });
            });

        let mut dirty = false;
        for act in actions {
            match act {
                MixAction::Master(g) => {
                    self.project.set_master_gain(g);
                    let g = self.project.master_gain();
                    self.host.send(vec![json!({"t": "master", "v": g})]);
                    dirty = true;
                }
                MixAction::TrackGain(tr, g) => {
                    self.project.set_track_gain(tr, g);
                    self.host.send(vec![json!({"t": "trkmix", "trk": tr, "gain": g})]);
                    dirty = true;
                }
                MixAction::TrackPan(tr, p) => {
                    self.project.set_track_pan(tr, p);
                    dirty = true;
                }
                MixAction::TrackMute(tr, m) => {
                    self.project.set_track_mute(tr, m);
                    self.broadcast_track_audible();
                    dirty = true;
                }
                MixAction::TrackSolo(tr, s) => {
                    self.project.set_track_solo(tr, s);
                    self.broadcast_track_audible();
                    dirty = true;
                }
                MixAction::Send(tr, bus, level) => {
                    self.project.set_track_send(tr, bus, level);
                    self.host.send(vec![json!({"t": "snd", "tr": tr, "ret": bus, "level": level})]);
                    dirty = true;
                }
                MixAction::VcaAssign(tr, v) => {
                    self.project.set_track_vca(tr, v);
                    self.host.send(vec![json!({"t": "vca", "tr": tr, "vca": v})]);
                    dirty = true;
                }
                MixAction::Return(r, bus) => {
                    self.host.send(vec![return_message(r, &bus)]);
                    self.project.set_return_bus(r, &bus);
                    dirty = true;
                }
                MixAction::Vca(v, g) => {
                    let mut val = self.project.vca(v);
                    val["gain"] = json!(g);
                    self.project.set_vca(v, &val);
                    self.host.send(vec![json!({"t": "vcag", "vca": v, "gain": g})]);
                    dirty = true;
                }
            }
        }
        if dirty {
            self.dirty = true;
        }
    }
}
