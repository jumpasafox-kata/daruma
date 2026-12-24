//! Studio board: audio clips, lanes, timing and routing at a glance.

use super::*;
use crate::i18n::tr;
use crate::model::row_seconds;
use egui::{Align, Frame, Margin, Stroke, Vec2};

fn stat_chip(ui: &mut egui::Ui, label: &str, value: &str, color: Color32) {
    let label = tr(label);
    Frame::new()
        .fill(pal().well)
        .stroke(Stroke::new(1.0_f32, pal().line_soft))
        .corner_radius(6)
        .inner_margin(Margin::symmetric(9, 5))
        .show(ui, |ui| {
            ui.vertical(|ui| {
                ui.spacing_mut().item_spacing.y = 0.0;
                ui.label(RichText::new(label.to_uppercase()).size(8.5).color(pal().dim_2));
                ui.label(RichText::new(value).monospace().size(12.0).strong().color(color));
            });
        });
}

impl NativeApp {
    pub(crate) fn studio_view(&mut self, ui: &mut egui::Ui) {
        egui::ScrollArea::vertical()
            .id_salt("studio_scroll")
            .auto_shrink([false, false])
            .show(ui, |ui| {
                let sample_ids = self.project.sample_ids();
                let clip_count = self
                    .project
                    .json
                    .get("clips")
                    .and_then(|v| v.as_array())
                    .map(|a| a.len())
                    .unwrap_or(0);
                let lane_count = self
                    .project
                    .json
                    .get("audioTracks")
                    .and_then(|v| v.as_array())
                    .map(|a| a.len())
                    .unwrap_or(0);

                card(ui, |ui| {
                    section(ui, "Studio");
                    ui.add_space(2.0);
                    ui.label(RichText::new("Clips, lanes and timing").size(17.0).strong().color(pal().text));
                    ui.label(
                        RichText::new(
                            "Shape the linear side of the song: recorded samples on the timeline, audio lanes, swing and the routing that carries the mix.",
                        )
                        .size(11.0)
                        .color(pal().dim),
                    );
                    ui.add_space(7.0);
                    ui.horizontal_wrapped(|ui| {
                        ui.spacing_mut().item_spacing = Vec2::new(6.0, 6.0);
                        stat_chip(ui, "Tempo", &format!("{:.1} BPM", self.project.bpm()), pal().accent);
                        stat_chip(ui, "Speed", &format!("{:.0} rows/beat", self.project.speed()), pal().cyan);
                        stat_chip(ui, "Length", &fmt_time(self.project.song_seconds()), pal().green);
                        stat_chip(ui, "Clips", &format!("{clip_count}"), pal().yellow);
                        stat_chip(ui, "Lanes", &format!("{lane_count}"), pal().purple);
                        stat_chip(ui, "Samples", &format!("{}", sample_ids.len()), pal().text_2);
                    });
                });
                ui.add_space(7.0);

                // ---------------------------------------------------- clips
                let mut add_clip = false;
                let mut open_mixer = false;
                card(ui, |ui| {
                    ui.horizontal(|ui| {
                        section(ui, "Audio clips");
                        ui.with_layout(Layout::right_to_left(Align::Center), |ui| {
                            badge(ui, &format!("{clip_count} CLIPS"), pal().dim, pal().panel_2);
                        });
                    });
                    ui.add_space(2.0);
                    ui.label(
                        RichText::new(
                            "A clip places one sample at an absolute row, independent of tracker cells. Row 0 is the top of the order; rows count through the song.",
                        )
                        .size(10.5)
                        .color(pal().dim),
                    );
                    ui.add_space(4.0);
                    if sample_ids.is_empty() {
                        ui.label(
                            RichText::new(
                                "The sample bank is empty. Open a project with inline samples to place clips here; sampler instruments can use those samples in Zones.",
                            )
                            .size(10.5)
                            .color(pal().dim_2),
                        );
                    } else if btn(ui, "+ Add clip", false)
                        .on_hover_text("Place the first sample at the top of the song")
                        .clicked()
                    {
                        add_clip = true;
                    }
                });
                if add_clip {
                    self.push_undo();
                    if !self.project.json.get("clips").is_some_and(|v| v.is_array()) {
                        self.project.json["clips"] = json!([]);
                    }
                    if let Some(arr) = self.project.json["clips"].as_array_mut() {
                        arr.push(json!({
                            "sampleId": sample_ids[0], "row": 0, "rows": 16, "gain": 1.0,
                            "track": 0, "offset": 0, "pitch": 0.0, "stretch": 1.0, "mode": "resample"
                        }));
                    }
                    self.dirty = true;
                    self.status = "Added audio clip".into();
                }
                ui.add_space(5.0);

                let mut remove_clip: Option<usize> = None;
                let mut clips_dirty = false;
                let mut live_clip_ps: Vec<usize> = Vec::new();
                for ci in 0..clip_count {
                    let mut rm = false;
                    let mut ch = false;
                    let mut clip_ps_changed = false;
                    let mut clip_ps_structural = false;
                    let ps_before = self.project.json["clips"][ci].get("ps").cloned();
                    let mode_before = self.project.json["clips"][ci]
                        .get("mode")
                        .and_then(|v| v.as_str())
                        .map(str::to_string);
                    card(ui, |ui| {
                        let clip = &mut self.project.json["clips"][ci];
                        let sid = clip
                            .get("sampleId")
                            .and_then(|v| v.as_str())
                            .unwrap_or("")
                            .to_string();
                        ui.horizontal(|ui| {
                            badge(ui, &format!("CLIP {:02}", ci + 1), pal().text, mix(pal().panel, pal().yellow, 0.28));
                            let mut pick = sid.clone();
                            egui::ComboBox::from_id_salt(("clip_sid", ci))
                                .selected_text(truncate(if sid.is_empty() { "(no sample)" } else { &sid }, 22))
                                .width(160.0)
                                .show_ui(ui, |ui| {
                                    for s in &sample_ids {
                                        if ui.selectable_label(sid == *s, s).clicked() {
                                            pick = s.clone();
                                        }
                                    }
                                });
                            if pick != sid {
                                clip["sampleId"] = json!(pick);
                                ch = true;
                                clip_ps_changed = true;
                            }
                            ui.with_layout(Layout::right_to_left(Align::Center), |ui| {
                                if btn(ui, "x", false).on_hover_text("Remove clip").clicked() {
                                    rm = true;
                                }
                            });
                        });
                        ui.add_space(2.0);
                        let mut row = clip.get("row").and_then(|v| v.as_i64()).unwrap_or(0);
                        let mut rows = clip.get("rows").and_then(|v| v.as_i64()).unwrap_or(16);
                        let mut lane = clip.get("track").and_then(|v| v.as_i64()).unwrap_or(0);
                        let mut offset = clip.get("offset").and_then(|v| v.as_i64()).unwrap_or(0);
                        ui.horizontal_wrapped(|ui| {
                            ui.spacing_mut().item_spacing.x = 5.0;
                            ui.label(RichText::new(tr("Row")).size(10.0).color(pal().dim));
                            if ui.add(egui::DragValue::new(&mut row).speed(1.0).range(0..=100_000)).changed() {
                                clip["row"] = json!(row);
                                ch = true;
                            }
                            ui.label(RichText::new(tr("Rows")).size(10.0).color(pal().dim));
                            if ui.add(egui::DragValue::new(&mut rows).speed(0.5).range(1..=100_000)).changed() {
                                clip["rows"] = json!(rows);
                                ch = true;
                            }
                            ui.label(RichText::new(tr("Lane")).size(10.0).color(pal().dim));
                            if ui.add(egui::DragValue::new(&mut lane).speed(0.2).range(0..=15)).changed() {
                                clip["track"] = json!(lane);
                                ch = true;
                            }
                            ui.label(RichText::new(tr("Offset")).size(10.0).color(pal().dim));
                            if ui.add(egui::DragValue::new(&mut offset).speed(1.0).range(0..=10_000_000)).changed() {
                                clip["offset"] = json!(offset);
                                ch = true;
                            }
                        });
                        let mut gain = jnum(clip, "gain", 1.0);
                        if ui.add(egui::Slider::new(&mut gain, 0.0..=1.5).text(tr("Gain")).fixed_decimals(2)).changed() {
                            clip["gain"] = json!(gain);
                            ch = true;
                        }
                        ui.horizontal_wrapped(|ui| {
                            ui.spacing_mut().item_spacing.x = 5.0;
                            let mut pitch = jnum(clip, "pitch", 0.0);
                            ui.label(RichText::new(tr("Pitch ¢")).size(10.0).color(pal().dim));
                            if ui.add(egui::DragValue::new(&mut pitch).speed(2.0).range(-2400.0..=2400.0).fixed_decimals(0)).changed() {
                                clip["pitch"] = json!(pitch);
                                ch = true;
                            }
                            let mut stretch = jnum(clip, "stretch", 1.0);
                            ui.label(RichText::new(tr("Stretch")).size(10.0).color(pal().dim));
                            if ui.add(egui::DragValue::new(&mut stretch).speed(0.01).range(0.25..=4.0).fixed_decimals(2)).changed() {
                                clip["stretch"] = json!(stretch);
                                ch = true;
                            }
                        });
                        let mut mode = clip
                            .get("mode")
                            .and_then(|v| v.as_str())
                            .unwrap_or("resample")
                            .to_string();
                        ui.horizontal(|ui| {
                            ui.label(RichText::new(tr("Mode")).size(10.0).color(pal().dim));
                            let mut pick_mode = mode.clone();
                            for (value, label) in [
                                ("resample", "Resample"),
                                ("granular", "Granular"),
                                ("paulstretch", "PaulStretch"),
                            ] {
                                if pill_button(ui, label, mode == value, pal().cyan).clicked() {
                                    pick_mode = value.to_string();
                                }
                            }
                            if pick_mode != mode {
                                mode = pick_mode.clone();
                                clip["mode"] = json!(mode);
                                if mode == "paulstretch"
                                    && !clip.get("ps").is_some_and(|p| p.is_object())
                                {
                                    clip["ps"] = crate::ps::PaulStretch::default().to_value();
                                }
                                ch = true;
                                clip_ps_changed = true;
                                clip_ps_structural = true;
                            }
                        });
                        if mode == "granular" {
                            let mut grain = jnum(clip, "grain", 80.0);
                            if ui.add(egui::Slider::new(&mut grain, 5.0..=500.0).logarithmic(true).text(tr("Grain ms")).fixed_decimals(0)).changed() {
                                clip["grain"] = json!(grain);
                                ch = true;
                            }
                        }
                        if mode == "paulstretch" {
                            if !clip.get("ps").is_some_and(|p| p.is_object()) {
                                clip["ps"] = crate::ps::PaulStretch::default().to_value();
                                ch = true;
                                clip_ps_changed = true;
                                clip_ps_structural = true;
                            }
                            ui.add_space(4.0);
                            section(ui, "PaulStretch");
                            ui.add_space(2.0);
                            let raw = clip.get("ps").cloned().unwrap_or(Value::Null);
                            let mut ps = crate::ps::PaulStretch::from_value(&raw);
                            if crate::ps::render_controls(ui, ("clip_ps", ci), &mut ps) {
                                clip["ps"] = ps.to_value();
                                ch = true;
                                clip_ps_changed = true;
                            }
                        }
                    });
                    if rm {
                        remove_clip = Some(ci);
                    }
                    if ch {
                        clips_dirty = true;
                    }
                    if clip_ps_changed && !rm {
                        let ps_now = self.project.json["clips"][ci].get("ps").cloned();
                        let mode_now = self.project.json["clips"][ci]
                            .get("mode")
                            .and_then(|v| v.as_str())
                            .map(str::to_string);
                        if ps_now != ps_before || mode_now != mode_before {
                            let coalesce = if clip_ps_structural {
                                None
                            } else {
                                Some(format!("clip:{ci}"))
                            };
                            self.push_ps_undo_clip(
                                ci,
                                ps_before.clone(),
                                mode_before.clone(),
                                coalesce.as_deref(),
                            );
                        }
                        live_clip_ps.push(ci);
                    }
                    ui.add_space(5.0);
                }
                if let Some(ci) = remove_clip {
                    self.push_undo();
                    if let Some(arr) = self.project.json["clips"].as_array_mut() {
                        if ci < arr.len() {
                            arr.remove(ci);
                        }
                    }
                    self.dirty = true;
                    self.status = "Removed audio clip".into();
                } else if clips_dirty {
                    self.dirty = true;
                }
                for ci in live_clip_ps {
                    if remove_clip == Some(ci) {
                        continue;
                    }
                    let mapped = match remove_clip {
                        Some(r) if ci > r => ci - 1,
                        _ => ci,
                    };
                    self.send_clip_ps(mapped);
                }

                // ---------------------------------------------------- lanes
                card(ui, |ui| {
                    ui.horizontal(|ui| {
                        section(ui, "Audio lanes");
                        ui.with_layout(Layout::right_to_left(Align::Center), |ui| {
                            if btn(ui, "+ Add lane", false).clicked() {
                                let n = lane_count + 1;
                                self.push_undo();
                                if !self.project.json.get("audioTracks").is_some_and(|v| v.is_array()) {
                                    self.project.json["audioTracks"] = json!([]);
                                }
                                if let Some(arr) = self.project.json["audioTracks"].as_array_mut() {
                                    arr.push(json!({
                                        "name": format!("Lane {n}"), "gain": 0.8, "mute": false,
                                        "punch": false, "punchIn": 0, "punchOut": 0
                                    }));
                                }
                                self.dirty = true;
                                self.status = format!("Added audio lane {n}");
                            }
                        });
                    });
                    ui.add_space(2.0);
                    if lane_count == 0 {
                        ui.label(RichText::new("No audio lanes yet. Add a lane for clips and punch recordings.").size(10.5).color(pal().dim));
                    }
                });
                if lane_count > 0 {
                    let mut lanes_dirty = false;
                    for li in 0..lane_count {
                        card(ui, |ui| {
                            let lane = &mut self.project.json["audioTracks"][li];
                            let mut name = lane.get("name").and_then(|v| v.as_str()).unwrap_or("Lane").to_string();
                            ui.horizontal(|ui| {
                                badge(ui, &format!("LANE {:02}", li + 1), pal().text, mix(pal().panel, pal().purple, 0.28));
                                if ui.add(egui::TextEdit::singleline(&mut name).desired_width(110.0)).changed() {
                                    lane["name"] = json!(name);
                                    lanes_dirty = true;
                                }
                                let mute = jbool(lane, "mute", false);
                                if pill_button(ui, "MUTE", mute, pal().accent).clicked() {
                                    lane["mute"] = json!(!mute);
                                    lanes_dirty = true;
                                }
                                let punch = jbool(lane, "punch", false);
                                if pill_button(ui, "PUNCH", punch, pal().yellow).clicked() {
                                    lane["punch"] = json!(!punch);
                                    lanes_dirty = true;
                                }
                            });
                            let mut gain = jnum(lane, "gain", 0.8);
                            if ui.add(egui::Slider::new(&mut gain, 0.0..=1.5).text(tr("Gain")).fixed_decimals(2)).changed() {
                                lane["gain"] = json!(gain);
                                lanes_dirty = true;
                            }
                            if jbool(lane, "punch", false) {
                                let mut pin = lane.get("punchIn").and_then(|v| v.as_i64()).unwrap_or(0);
                                let mut pout = lane.get("punchOut").and_then(|v| v.as_i64()).unwrap_or(0);
                                ui.horizontal(|ui| {
                                    ui.label(RichText::new("Punch in").size(10.0).color(pal().dim));
                                    if ui.add(egui::DragValue::new(&mut pin).range(0..=100_000)).changed() {
                                        lane["punchIn"] = json!(pin);
                                        lanes_dirty = true;
                                    }
                                    ui.label(RichText::new("out").size(10.0).color(pal().dim));
                                    if ui.add(egui::DragValue::new(&mut pout).range(0..=100_000)).changed() {
                                        lane["punchOut"] = json!(pout);
                                        lanes_dirty = true;
                                    }
                                });
                            }
                        });
                        ui.add_space(4.0);
                    }
                    if lanes_dirty {
                        self.dirty = true;
                    }
                }
                ui.add_space(5.0);

                // ------------------------------------------------- MIDI learn
                let controls = self.midi_controls();
                let bindings = self.project.midi_learn();
                let armed = self.midi_learn_armed.clone();
                let mut toggle_learn: Option<String> = None;
                let mut forget_learn: Option<String> = None;
                card(ui, |ui| {
                    section(ui, "MIDI learn");
                    ui.add_space(2.0);
                    ui.label(
                        RichText::new(
                            "Choose a control, press Learn, then move a knob on your controller. The CC is saved in the song.",
                        )
                        .size(10.5)
                        .color(pal().dim),
                    );
                    ui.add_space(5.0);
                    egui::Grid::new("studio_midi_learn")
                        .num_columns(4)
                        .spacing(Vec2::new(10.0, 5.0))
                        .show(ui, |ui| {
                            for (id, label) in &controls {
                                let binding = bindings.iter().find(|b| b.target == *id);
                                ui.label(RichText::new(label).size(11.0).color(pal().text_2));
                                let cc_text = match binding {
                                    Some(b) if b.channel >= 0 => {
                                        format!("CC {} ch {}", b.cc, b.channel + 1)
                                    }
                                    Some(b) => format!("CC {}", b.cc),
                                    None => "—".to_string(),
                                };
                                ui.label(
                                    RichText::new(cc_text)
                                        .monospace()
                                        .size(10.5)
                                        .color(pal().dim),
                                );
                                let waiting = armed.as_deref() == Some(id.as_str());
                                if pill_button(
                                    ui,
                                    if waiting { "Waiting…" } else { "Learn" },
                                    waiting,
                                    pal().accent,
                                )
                                .on_hover_text(if waiting {
                                    "Move a knob on your controller, or click to cancel"
                                } else {
                                    "Learn the next CC for this control"
                                })
                                .clicked()
                                {
                                    toggle_learn = Some(id.clone());
                                }
                                if binding.is_some() {
                                    if btn(ui, "Forget", false)
                                        .on_hover_text("Remove this MIDI assignment")
                                        .clicked()
                                    {
                                        forget_learn = Some(id.clone());
                                    }
                                } else {
                                    ui.label("");
                                }
                                ui.end_row();
                            }
                        });
                });
                if let Some(id) = toggle_learn {
                    if self.midi_learn_armed.as_deref() == Some(id.as_str()) {
                        self.midi_learn_armed = None;
                        self.status = "MIDI learn cancelled".into();
                    } else {
                        let label = controls
                            .iter()
                            .find(|(cid, _)| *cid == id)
                            .map(|(_, label)| label.clone())
                            .unwrap_or_default();
                        self.midi_learn_armed = Some(id);
                        self.status = format!("Move a knob for {label}");
                    }
                }
                if let Some(target) = forget_learn {
                    let label = controls
                        .iter()
                        .find(|(cid, _)| *cid == target)
                        .map(|(_, label)| label.clone())
                        .unwrap_or_default();
                    if self.project.midi_learn().iter().any(|b| b.target == target) {
                        self.push_undo();
                        self.project.remove_midi_learn_binding(&target);
                        self.dirty = true;
                        self.status = format!("MIDI learn: forgotten {label}");
                    }
                    if self.midi_learn_armed.as_deref() == Some(target.as_str()) {
                        self.midi_learn_armed = None;
                    }
                }
                ui.add_space(5.0);

                // --------------------------------------------------- timing
                let mut timing_dirty = false;
                card(ui, |ui| {
                    section(ui, "Timing");
                    ui.add_space(2.0);
                    let mut swing = jnum(&self.project.json, "swing", 0.0);
                    if ui
                        .add(egui::Slider::new(&mut swing, 0.0..=0.75).text("Swing").fixed_decimals(2))
                        .on_hover_text("Delay of every odd row, as a fraction of a row")
                        .changed()
                    {
                        self.project.json["swing"] = json!(swing);
                        timing_dirty = true;
                    }
                    egui::Grid::new("studio_timing_grid")
                        .num_columns(4)
                        .spacing(Vec2::new(16.0, 5.0))
                        .show(ui, |ui| {
                            ui.label(RichText::new("Row length").size(10.5).color(pal().dim));
                            ui.label(
                                RichText::new(format!(
                                    "{:.1} ms",
                                    row_seconds(self.project.bpm(), self.project.speed()) * 1000.0
                                ))
                                .monospace()
                                .size(11.0)
                                .color(pal().text_2),
                            );
                            ui.label(RichText::new("Master").size(10.5).color(pal().dim));
                            ui.label(
                                RichText::new(db_text(self.project.master_gain()))
                                    .monospace()
                                    .size(11.0)
                                    .color(pal().text_2),
                            );
                            ui.end_row();
                            ui.label(RichText::new("Tempo lane").size(10.5).color(pal().dim));
                            let tl = self.project.json["tempoLane"].as_array().map(|a| a.len()).unwrap_or(0);
                            ui.label(RichText::new(format!("{tl} points")).monospace().size(11.0).color(pal().text_2));
                            ui.label(RichText::new("Chase").size(10.5).color(pal().dim));
                            ui.label(
                                RichText::new(if jbool(&self.project.json, "chase", true) { "on" } else { "off" })
                                    .monospace()
                                    .size(11.0)
                                    .color(pal().text_2),
                            );
                            ui.end_row();
                        });
                    ui.add_space(4.0);
                    ui.horizontal(|ui| {
                        if btn(ui, "Open Pattern", false).clicked() {
                            self.tab = Tab::Pattern;
                        }
                        if btn(ui, "Open Mixer", false).clicked() {
                            open_mixer = true;
                        }
                        if btn(ui, "Open Arranger", false).clicked() {
                            self.tab = Tab::Arranger;
                        }
                    });
                });
                if open_mixer {
                    self.tab = Tab::Mixer;
                }
                if timing_dirty {
                    self.dirty = true;
                }
                ui.add_space(5.0);

                // -------------------------------------------------- routing
                card(ui, |ui| {
                    section(ui, "Routing & returns");
                    ui.add_space(2.0);
                    let rc = self.project.return_count();
                    if rc == 0 {
                        ui.label(RichText::new("No return buses in this song.").size(10.5).color(pal().dim));
                    }
                    for r in 0..rc {
                        let bus = self.project.return_bus(r);
                        let name = bus.get("name").and_then(|v| v.as_str()).unwrap_or("Return");
                        let kind = bus.get("type").and_then(|v| v.as_str()).unwrap_or("lowpass");
                        ui.horizontal(|ui| {
                            badge(ui, &format!("RET {}", (b'A' + r as u8) as char), pal().cyan, pal().info_bg);
                            ui.label(RichText::new(name).size(12.0).strong().color(pal().text));
                            ui.label(
                                RichText::new(format!(
                                    "{} · {:.0} Hz · gain {:.2} · pan {:.2}",
                                    kind,
                                    jnum(&bus, "cutoff", 8000.0),
                                    jnum(&bus, "gain", 0.7),
                                    jnum(&bus, "pan", 0.5)
                                ))
                                .monospace()
                                .size(10.0)
                                .color(pal().dim),
                            );
                        });
                    }
                    ui.add_space(3.0);
                    let vc = self.project.vca_count();
                    if vc > 0 {
                        ui.horizontal_wrapped(|ui| {
                            for v in 0..vc {
                                let val = self.project.vca(v);
                                let name = val.get("name").and_then(|x| x.as_str()).unwrap_or("VCA");
                                badge(
                                    ui,
                                    &format!("{} x{:.2}", name, jnum(&val, "gain", 1.0)),
                                    pal().text,
                                    mix(pal().panel, pal().yellow, 0.28),
                                );
                            }
                        });
                    }
                    ui.add_space(3.0);
                    ui.label(
                        RichText::new(
                            "Route audio in the Mixer: track sends A-D feed the return buses, VCA groups scale assigned track faders, and the master fader sets the final level sent to edo-host.",
                        )
                        .size(10.0)
                        .color(pal().dim_2),
                    );
                });
            });
    }
}
