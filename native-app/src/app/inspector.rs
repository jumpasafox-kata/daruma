//! Right-hand instrument inspector: Sound, FX, Mod and Zones.

use super::*;
use crate::i18n::tr;
use crate::model::{
    AmpParams, FILTER_LABELS, FILTER_TYPES, FX_KINDS, LFO_WAVES, MOD_DESTS, MOD_SOURCES,
    PLAITS_ENGINES, VECTOR_SHAPES, WAVES,
};
use egui::{Align2, CornerRadius, Frame, Margin, Rect, Sense, Stroke, StrokeKind, Vec2};

fn new_fx_device(kind: &str) -> Value {
    match kind {
        "filtermangler" => json!({
            "kind": "filtermangler", "on": true, "active": true, "type": "lowpass",
            "cutoff": 1800.0, "res": 0.25, "drive": 0.0, "mix": 1.0,
            "track": 0, "mod": 0.0,
            "envA": 0.005, "envD": 0.25, "envS": 0.4, "envAmt": 0.0,
            "sweepSync": 3, "rate": 3.2, "lfoWave": 0
        }),
        "sidechain" => json!({
            "kind": "sidechain", "on": true, "active": true, "key": -1,
            "thresh": 0.02, "duckDepth": 0.8, "attack": 0.004, "release": 0.12
        }),
        "lissajous" => json!({
            "kind": "lissajous", "on": true, "active": true,
            "hue": 0.34, "level": 0.72, "drawMode": 2, "trail": 0.5,
            "scale": 1.0, "swapXY": false
        }),
        _ => json!({
            "kind": "scopes", "on": true, "active": true, "span": 512.0, "traceGain": 1.0
        }),
    }
}

impl NativeApp {
    pub(super) fn right_panel(&mut self, ctx: &egui::Context) {
        egui::SidePanel::right("instrument_inspector")
            .resizable(true)
            .default_width(332.0)
            .min_width(300.0)
            .max_width(430.0)
            .frame(Frame::new().fill(pal().bg).inner_margin(Margin::symmetric(10, 10)))
            .show(ctx, |ui| {
                let count = self.project.instrument_count();
                if count == 0 {
                    card(ui, |ui| {
                        section(ui, "Instrument");
                        empty_state(ui, "No instruments", "Create an oscillator or sampler to start shaping sound.");
                        if primary_btn(ui, "+ New instrument", false).clicked() {
                            self.push_undo();
                            let idx = self.project.add_instrument("");
                            self.instrument = idx;
                            self.dirty = true;
                        }
                    });
                    return;
                }
                self.clamp_state();
                let idx = self.instrument;
                card(ui, |ui| {
                    section(ui, "Instrument");
                    ui.add_space(2.0);
                    ui.horizontal(|ui| {
                        let (dot, _) = ui.allocate_exact_size(Vec2::new(10.0, 10.0), Sense::hover());
                        ui.painter().circle_filled(dot.center(), 4.5, instrument_color(idx));
                        let mut name = self.project.instrument_name(idx);
                        if ui
                            .add(
                                egui::TextEdit::singleline(&mut name)
                                    .desired_width((ui.available_width() - 6.0).max(100.0))
                                    .font(egui::TextStyle::Body)
                                    .hint_text("Instrument name"),
                            )
                            .on_hover_text("Rename instrument")
                            .changed()
                        {
                            self.project.set_instrument_name(idx, &name);
                            self.dirty = true;
                        }
                    });
                    ui.add_space(3.0);
                    ui.horizontal(|ui| {
                        badge(
                            ui,
                            &format!("INST {:02X}", idx),
                            pal().accent,
                            pal().accent_bg,
                        );
                        if self.project.instrument_is_sample(idx) {
                            badge(ui, "SAMPLER", pal().cyan, pal().info_bg);
                        } else {
                            badge(ui, "OSCILLATOR", pal().ok_text, pal().ok_bg);
                        }
                        ui.with_layout(Layout::right_to_left(Align::Center), |ui| {
                            let n = self.project.zone_count(idx);
                            ui.label(
                                RichText::new(format!("{n} zone{}", if n == 1 { "" } else { "s" }))
                                    .size(10.0)
                                    .color(pal().dim),
                            );
                        });
                    });
                });
                ui.add_space(6.0);
                ui.horizontal(|ui| {
                    ui.spacing_mut().item_spacing.x = 2.0;
                    for t in InstTab::ALL {
                        if tab(ui, t.title(), self.inst_tab == t).clicked() {
                            self.inst_tab = t;
                        }
                    }
                });
                ui.add_space(4.0);
                egui::ScrollArea::vertical()
                    .id_salt("inspector_scroll")
                    .auto_shrink([false, false])
                    .show(ui, |ui| match self.inst_tab {
                        InstTab::Sound => self.sound_tab(ui),
                        InstTab::Inserts => self.fx_tab(ui),
                        InstTab::Mod => self.mod_tab(ui),
                        InstTab::Zones => self.zones_tab(ui),
                    });
            });
    }

    // --------------------------------------------------------------- sound

    fn sound_tab(&mut self, ui: &mut egui::Ui) {
        let idx = self.instrument;
        if idx >= self.project.instrument_count() {
            return;
        }
        if let Some(id) = self.project.instrument_plugin(idx) {
            self.sound_tab_plugin(ui, idx, id);
            return;
        }
        let mut chain_changed = false;
        let mut open_browser = false;
        let mut mix_changed = false;
        let scope = if self.project.instrument_vector(idx).is_some() {
            self.host.scope_frame()
        } else {
            None
        };

        card(ui, |ui| {
            section(ui, "Wave / model");
            ui.add_space(2.0);
            let wave = self.project.instrument_wave(idx);
            let stored = self.project.has_stored_model(idx);
            let mut model = self.project.instrument_model(idx);
            let mut vector = self.project.instrument_vector(idx);
            let selected = if let Some((shape, _)) = vector.as_ref() {
                format!("Vector · {}", VECTOR_SHAPES[*shape].name)
            } else if stored {
                PLAITS_ENGINES
                    .get(model.engine as usize)
                    .map(|name| format!("{} · {}", model.engine, name))
                    .unwrap_or_else(|| format!("Engine {}", model.engine))
            } else {
                format!("Wave · {}", wave_title(&wave))
            };
            let mut pick_wave: Option<&'static str> = None;
            let mut pick_engine: Option<u64> = None;
            let mut pick_vector: Option<usize> = None;
            egui::ComboBox::from_id_salt("instrument_wave_model")
                .selected_text(selected)
                .width(ui.available_width())
                .show_ui(ui, |ui| {
                    ui.label(RichText::new(tr("Plaits engines")).size(10.0).color(pal().dim));
                    for (i, name) in PLAITS_ENGINES.iter().enumerate() {
                        let chosen = vector.is_none() && stored && model.engine == i as u64;
                        if ui
                            .selectable_label(chosen, format!("{i:02} · {name}"))
                            .clicked()
                        {
                            pick_engine = Some(i as u64);
                        }
                    }
                    ui.separator();
                    ui.label(RichText::new(tr("Vector figures")).size(10.0).color(pal().dim));
                    for (i, v) in VECTOR_SHAPES.iter().enumerate() {
                        let chosen = vector.as_ref().is_some_and(|(s, _)| *s == i);
                        if ui.selectable_label(chosen, v.name).clicked() {
                            pick_vector = Some(i);
                        }
                    }
                    ui.separator();
                    ui.label(RichText::new(tr("Legacy waves")).size(10.0).color(pal().dim));
                    for w in WAVES {
                        let chosen = vector.is_none() && !stored && wave == *w;
                        if ui
                            .selectable_label(chosen, format!("Wave · {}", wave_title(w)))
                            .clicked()
                        {
                            pick_wave = Some(w);
                        }
                    }
                });
            if let Some(w) = pick_wave {
                self.project.set_instrument_wave(idx, w);
                model = self.project.instrument_model(idx);
                vector = None;
                chain_changed = true;
            }
            if let Some(e) = pick_engine {
                self.project.set_instrument_engine(idx, e);
                model = self.project.instrument_model(idx);
                vector = None;
                chain_changed = true;
            }
            if let Some(s) = pick_vector {
                self.push_undo();
                self.project.set_instrument_vector_shape(idx, s);
                vector = self.project.instrument_vector(idx);
                model = self.project.instrument_model(idx);
                chain_changed = true;
            }
            if vector.is_none() && !self.project.has_stored_model(idx) {
                ui.label(
                    RichText::new("Legacy wave drives the voice; move a macro to store a model.")
                        .size(10.0)
                        .color(pal().dim),
                );
            }
            ui.add_space(4.0);
            ui.horizontal_wrapped(|ui| {
                if btn(ui, "Plugin instrument…", false)
                    .on_hover_text("Use an AU, CLAP, VST3 or LADSPA instrument instead of the internal synth")
                    .clicked()
                {
                    open_browser = true;
                }
                ui.label(
                    RichText::new(tr("hosted plugin sources"))
                        .size(10.0)
                        .color(pal().dim_2),
                );
            });
            ui.add_space(4.0);
            if let Some((shape, params)) = vector.clone() {
                let spec = &VECTOR_SHAPES[shape];
                ui.horizontal(|ui| {
                    ui.label(
                        RichText::new(spec.name)
                            .size(12.0)
                            .strong()
                            .color(pal().bright),
                    );
                    ui.label(
                        RichText::new(tr("vector figure · stored with this song"))
                            .size(10.0)
                            .color(pal().dim),
                    );
                });
                ui.add_space(3.0);
                super::scopes::vector_figure(ui, scope.as_ref(), &spec.scope, 150.0);
                ui.add_space(4.0);
                for (pi, ps) in spec.params.iter().enumerate() {
                    let mut v = params.get(pi).copied().unwrap_or(ps.def);
                    let resp = ui.add(
                        egui::Slider::new(&mut v, ps.min..=ps.max)
                            .step_by(ps.step)
                            .text(ps.label)
                            .custom_formatter(move |n, _| ps.format(n)),
                    );
                    if resp.changed() {
                        self.begin_edit_undo(&format!("vector:{idx}:{pi}"));
                        self.project.set_instrument_vector_param(idx, pi, v);
                        chain_changed = true;
                    }
                }
            } else {
                for (key, label) in [
                    ("harmonics", "Harmonics"),
                    ("timbre", "Timbre"),
                    ("morph", "Morph"),
                    ("aux", "Aux"),
                    ("decay", "Gate decay"),
                    ("colour", "Gate colour"),
                ] {
                    let mut v = model.macro_value(key);
                    if ui
                        .add(
                            egui::Slider::new(&mut v, 0.0..=1.0)
                                .text(label)
                                .fixed_decimals(2),
                        )
                        .changed()
                    {
                        model.set_macro(key, v);
                        self.project.set_instrument_model_macro(idx, key, v);
                        chain_changed = true;
                    }
                }
            }
        });
        if open_browser {
            self.open_plugin_browser(crate::plugins::PickMode::Instrument);
        }
        ui.add_space(7.0);

        let amp = self.project.instrument_amp(idx);
        card(ui, |ui| {
            section(ui, "Amp envelope");
            ui.add_space(2.0);
            paint_adsr(ui, amp);
            ui.add_space(2.0);
            let mut a = amp.a;
            if ui
                .add(
                    egui::Slider::new(&mut a, 0.0..=2.0)
                        .text("Attack")
                        .fixed_decimals(3),
                )
                .changed()
            {
                self.project.set_instrument_amp(idx, "attack", a);
                chain_changed = true;
            }
            let mut d = amp.d;
            if ui
                .add(
                    egui::Slider::new(&mut d, 0.0..=4.0)
                        .text("Decay")
                        .fixed_decimals(3),
                )
                .changed()
            {
                self.project.set_instrument_amp(idx, "decay", d);
                chain_changed = true;
            }
            let mut s = amp.s;
            if ui
                .add(
                    egui::Slider::new(&mut s, 0.0..=1.0)
                        .text("Sustain")
                        .fixed_decimals(2),
                )
                .changed()
            {
                self.project.set_instrument_amp(idx, "sustain", s);
                chain_changed = true;
            }
            let mut r = amp.r;
            if ui
                .add(
                    egui::Slider::new(&mut r, 0.0..=4.0)
                        .text("Release")
                        .fixed_decimals(3),
                )
                .changed()
            {
                self.project.set_instrument_amp(idx, "release", r);
                chain_changed = true;
            }
        });
        ui.add_space(7.0);

        card(ui, |ui| {
            section(ui, "Voice filter");
            ui.add_space(2.0);
            paint_filter_curve(ui, amp.cutoff, amp.res);
            ui.add_space(2.0);
            let mut cutoff = amp.cutoff;
            if ui
                .add(
                    egui::Slider::new(&mut cutoff, 100.0..=16000.0)
                        .logarithmic(true)
                        .text("Cutoff")
                        .fixed_decimals(0),
                )
                .changed()
            {
                self.project.set_instrument_amp(idx, "cutoff", cutoff);
                chain_changed = true;
            }
            let mut res = amp.res;
            if ui
                .add(
                    egui::Slider::new(&mut res, 0.0..=0.95)
                        .text("Resonance")
                        .fixed_decimals(2),
                )
                .changed()
            {
                self.project.set_instrument_amp(idx, "res", res);
                chain_changed = true;
            }
        });
        ui.add_space(7.0);

        card(ui, |ui| {
            section(ui, "Output");
            ui.add_space(2.0);
            let mut gain = self.project.instrument_gain(idx);
            if ui
                .add(
                    egui::Slider::new(&mut gain, 0.0..=1.2)
                        .text("Gain")
                        .fixed_decimals(2),
                )
                .changed()
            {
                self.project.set_instrument_gain(idx, gain);
                mix_changed = true;
            }
            let mut pan = self.project.instrument_pan(idx);
            if ui
                .add(
                    egui::Slider::new(&mut pan, 0.0..=1.0)
                        .text("Pan")
                        .fixed_decimals(2),
                )
                .changed()
            {
                self.project.set_instrument_pan(idx, pan);
                mix_changed = true;
            }
            ui.horizontal(|ui| {
                ui.label(RichText::new(db_text(gain)).monospace().size(10.5).color(pal().dim));
                ui.with_layout(Layout::right_to_left(Align::Center), |ui| {
                    let p = if pan < 0.45 {
                        format!("L {:3.0}%", (0.5 - pan) * 200.0)
                    } else if pan > 0.55 {
                        format!("R {:3.0}%", (pan - 0.5) * 200.0)
                    } else {
                        "CENTER".into()
                    };
                    ui.label(RichText::new(p).monospace().size(10.5).color(pal().cyan));
                });
            });
        });

        if chain_changed {
            self.send_chain(idx);
            self.dirty = true;
        }
        if mix_changed {
            self.send_mix(idx);
            self.dirty = true;
        }
    }

    /// Sound tab for an instrument rendered by a hosted plugin: its name and
    /// the way into its own window, its parameter sheet, another plugin, or
    /// back to the internal synth. The internal voice controls are hidden
    /// because they are not in the signal path.
    fn sound_tab_plugin(&mut self, ui: &mut egui::Ui, idx: usize, id: String) {
        let name = self.plugin_name(&id);
        let shown = if name == id {
            "Hosted plugin".to_string()
        } else {
            name.clone()
        };
        let crashed = self.crashed_plugins.contains(&id);
        let mut back = false;
        let mut change = false;
        let mut editor = false;
        let mut params = false;
        card(ui, |ui| {
            section(ui, "Sound source");
            ui.add_space(2.0);
            ui.horizontal(|ui| {
                badge(ui, "PLUGIN", pal().accent, pal().accent_bg);
                ui.label(
                    RichText::new(&shown)
                        .size(13.0)
                        .strong()
                        .color(pal().bright),
                );
            });
            ui.label(RichText::new(&id).monospace().size(9.5).color(pal().dim_2));
            let note = if crashed {
                "This plugin crashed the audio host earlier and stays unloaded until Daruma restarts. Pick another sound, or reload the project later."
            } else {
                "The plugin renders this instrument. The internal synth, envelope and voice filter are not in the signal path; hosted effects on the FX tab still apply."
            };
            ui.label(RichText::new(note).size(10.5).color(pal().dim));
            if !self.host_online {
                ui.label(
                    RichText::new("Start edo-host (`bun run host`) to hear plugins.")
                        .size(10.5)
                        .color(pal().yellow),
                );
            }
            ui.add_space(4.0);
            ui.horizontal_wrapped(|ui| {
                if primary_btn(ui, "Plugin window", false)
                    .on_hover_text("Open the plugin's own editor")
                    .clicked()
                {
                    editor = true;
                }
                if btn(ui, "Parameters", false)
                    .on_hover_text("List and edit this plugin's parameters here")
                    .clicked()
                {
                    params = true;
                }
                if btn(ui, "Change plugin…", false).clicked() {
                    change = true;
                }
                if btn(ui, "Back to internal synth", false).clicked() {
                    back = true;
                }
            });
        });
        ui.add_space(7.0);
        card(ui, |ui| {
            section(ui, "Output");
            ui.add_space(2.0);
            let mut gain = self.project.instrument_gain(idx);
            if ui
                .add(
                    egui::Slider::new(&mut gain, 0.0..=1.2)
                        .text("Gain")
                        .fixed_decimals(2),
                )
                .changed()
            {
                self.project.set_instrument_gain(idx, gain);
                self.send_mix(idx);
                self.dirty = true;
            }
            let mut pan = self.project.instrument_pan(idx);
            if ui
                .add(
                    egui::Slider::new(&mut pan, 0.0..=1.0)
                        .text("Pan")
                        .fixed_decimals(2),
                )
                .changed()
            {
                self.project.set_instrument_pan(idx, pan);
                self.send_mix(idx);
                self.dirty = true;
            }
        });
        if editor {
            if !self.host_online {
                self.host.connect();
            }
            self.host.send(vec![json!({"t": "editor", "inst": idx})]);
            self.status = format!("Opening {name}…");
        }
        if params {
            self.open_plugin_params(idx, None, &name);
        }
        if change {
            self.open_plugin_browser(crate::plugins::PickMode::Instrument);
        }
        if back {
            self.push_undo();
            self.project.set_instrument_plugin(idx, None);
            self.crashed_plugins.remove(&id);
            self.mod_params.invalidate(Some(idx));
            self.mod_param_waits.retain(|w| w.inst != idx);
            self.dirty = true;
            self.send_plugin_assign(idx);
            self.status = "Instrument set to internal synth".into();
        }
    }

    // ------------------------------------------------------------------ fx

    fn fx_tab(&mut self, ui: &mut egui::Ui) {
        let idx = self.instrument;
        if idx >= self.project.instrument_count() {
            return;
        }
        let has_display = self.project.json["instruments"][idx]
            .get("fx")
            .and_then(|v| v.as_array())
            .is_some_and(|a| {
                a.iter().any(|d| {
                    matches!(
                        d.get("kind").and_then(|k| k.as_str()),
                        Some("scopes") | Some("lissajous")
                    )
                })
            });
        let scope = if has_display { self.host.scope_frame() } else { None };
        card(ui, |ui| {
            section(ui, "Insert chain");
            ui.add_space(2.0);
            ui.label(
                RichText::new("Devices run in order after the voice. Filters and sidechain reach the audio host live.")
                    .size(10.5)
                    .color(pal().dim),
            );
            ui.add_space(4.0);
            ui.horizontal_wrapped(|ui| {
                if btn(ui, "+ Filter", false).on_hover_text("Add a Philtermangler filter").clicked() {
                    self.fx_add("filtermangler");
                }
                if btn(ui, "+ Sidechain", false).on_hover_text("Add a ducking sidechain").clicked() {
                    self.fx_add("sidechain");
                }
                if btn(ui, "+ Scope", false).on_hover_text("Add an oscilloscope display device").clicked() {
                    self.fx_add("scopes");
                }
                if btn(ui, "+ Lissajous", false).on_hover_text("Add a Lissajous figure display").clicked() {
                    self.fx_add("lissajous");
                }
                if btn(ui, "+ Plugin...", false)
                    .on_hover_text("Add a hosted AU, CLAP, VST3 or LADSPA effect")
                    .clicked()
                {
                    if crate::plugins::plugin_devices(&self.project, idx).len()
                        >= crate::plugins::MAX_INSERT_PLUGINS
                    {
                        self.status = format!(
                            "The chain already holds {} plugins — remove one first",
                            crate::plugins::MAX_INSERT_PLUGINS
                        );
                    } else {
                        self.open_plugin_browser(crate::plugins::PickMode::Effect);
                    }
                }
            });
        });
        ui.add_space(6.0);

        let count = self
            .project.json["instruments"][idx]
            .get("fx")
            .and_then(|v| v.as_array())
            .map(|a| a.len())
            .unwrap_or(0);
        if count == 0 {
            card(ui, |ui| {
                empty_state(
                    ui,
                    "No insert devices",
                    "Add a filter or sidechain to shape this instrument's chain.",
                );
            });
            return;
        }

        let mut chain_changed = false;
        let mut plugin_power_changed = false;
        let mut deactivated_slot: Option<usize> = None;
        let mut actions: Vec<(usize, FxAction)> = Vec::new();
        let mut card_edits: Vec<(usize, Vec<super::scopes::CardEdit>)> = Vec::new();
        let mut editor_asks: Vec<(usize, Option<usize>)> = Vec::new();
        let mut param_asks: Vec<(usize, Option<usize>, String)> = Vec::new();
        let mut plugin_names: Vec<(String, Option<usize>)> = Vec::new();
        for di in 0..count {
            let kind = self.project.json["instruments"][idx]["fx"][di]
                .get("kind")
                .and_then(|v| v.as_str())
                .unwrap_or("")
                .to_string();
            let mut changed = false;
            let mut power_changed = false;
            let mut act: Option<FxAction> = None;
            let plugin_slot = super::plugins::plugin_slot_of(&self.project, idx, di);
            let mut want_editor = false;
            let mut want_params = false;
            card(ui, |ui| {
                let dev = &mut self.project.json["instruments"][idx]["fx"][di];
                let on = jbool(dev, "on", true);
                let active = jbool(dev, "active", true);
                let display = kind == "scopes" || kind == "lissajous";
                // Hosted effects switch `active` on the power pill and keep a
                // separate On switch for bypass, like the HTML card.
                let power = display || kind == "plugin";
                let lit = on && active;
                ui.horizontal(|ui| {
                    let pill_on = if power { active } else { on };
                    if pill_button(ui, if pill_on { "ON" } else { "OFF" }, lit, pal().ok).clicked() {
                        if power {
                            if kind == "plugin" && active {
                                deactivated_slot = plugin_slot;
                            }
                            dev["active"] = json!(!active);
                            if kind == "plugin" {
                                power_changed = true;
                            }
                        } else {
                            dev["on"] = json!(!on);
                        }
                        changed = true;
                    }
                    let kind_name = if kind == "plugin" {
                        dev.get("pluginName")
                            .and_then(|v| v.as_str())
                            .filter(|s| !s.is_empty())
                            .unwrap_or("Plugin")
                            .to_string()
                    } else {
                        FX_KINDS
                            .iter()
                            .find(|(k, _)| *k == kind)
                            .map(|(_, n)| n.to_string())
                            .unwrap_or_else(|| kind.clone())
                    };
                    ui.label(RichText::new(kind_name).size(13.0).strong().color(if lit { pal().bright } else { pal().dim }));
                    ui.with_layout(Layout::right_to_left(Align::Center), |ui| {
                        if btn(ui, "x", false).on_hover_text("Remove device").clicked() {
                            act = Some(FxAction::Remove);
                        }
                        if btn(ui, "Down", false).clicked() && di + 1 < count {
                            act = Some(FxAction::Down);
                        }
                        if btn(ui, "Up", false).clicked() && di > 0 {
                            act = Some(FxAction::Up);
                        }
                    });
                });
                match kind.as_str() {
                    "filtermangler" => {
                        ui.add_space(2.0);
                        let cur_type = dev
                            .get("type")
                            .and_then(|v| v.as_str())
                            .unwrap_or("lowpass");
                        let ti = FILTER_TYPES.iter().position(|t| *t == cur_type).unwrap_or(0);
                        let label = FILTER_LABELS.get(ti).copied().unwrap_or("Low pass");
                        egui::ComboBox::from_id_salt(("fx_type", di))
                            .selected_text(label)
                            .width(ui.available_width())
                            .show_ui(ui, |ui| {
                                for (i, name) in FILTER_LABELS.iter().enumerate() {
                                    if ui.selectable_label(ti == i, *name).clicked() {
                                        dev["type"] = json!(FILTER_TYPES[i]);
                                        changed = true;
                                    }
                                }
                            });
                        let mut fc = jnum(dev, "cutoff", 1800.0);
                        if ui
                            .add(
                                egui::Slider::new(&mut fc, 20.0..=20000.0)
                                    .logarithmic(true)
                                    .text("Cutoff")
                                    .fixed_decimals(0),
                            )
                            .changed()
                        {
                            dev["cutoff"] = json!(fc);
                            changed = true;
                        }
                        let mut res = jnum(dev, "res", 0.25);
                        if ui.add(egui::Slider::new(&mut res, 0.0..=0.97).text("Res").fixed_decimals(2)).changed() {
                            dev["res"] = json!(res);
                            changed = true;
                        }
                        let mut drive = jnum(dev, "drive", 0.0);
                        if ui.add(egui::Slider::new(&mut drive, 0.0..=1.0).text("Drive").fixed_decimals(2)).changed() {
                            dev["drive"] = json!(drive);
                            changed = true;
                        }
                        let mut mix = jnum(dev, "mix", 1.0);
                        if ui.add(egui::Slider::new(&mut mix, 0.0..=1.0).text("Wet mix").fixed_decimals(2)).changed() {
                            dev["mix"] = json!(mix);
                            changed = true;
                        }
                        let mut modamt = jnum(dev, "mod", 0.0);
                        if ui.add(egui::Slider::new(&mut modamt, -1.0..=1.0).text("LFO -> cutoff").fixed_decimals(2)).changed() {
                            dev["mod"] = json!(modamt);
                            changed = true;
                        }
                        let sync = dev.get("sweepSync").and_then(|v| v.as_i64()).unwrap_or(3);
                        let sync_labels = ["Free", "1/1", "1/2", "1/4", "1/8", "1/16", "1/32"];
                        let sync_i = if sync < 0 { 0 } else { (sync + 1).clamp(1, 6) };
                        ui.horizontal(|ui| {
                            ui.label(RichText::new("Sweep").size(11.0).color(pal().dim));
                            egui::ComboBox::from_id_salt(("fx_sync", di))
                                .selected_text(sync_labels[sync_i as usize])
                                .width(92.0)
                                .show_ui(ui, |ui| {
                                    for (i, label) in sync_labels.iter().enumerate() {
                                        if ui.selectable_label(sync_i == i as i64, *label).clicked() {
                                            dev["sweepSync"] = json!(if i == 0 { -1 } else { i as i64 - 1 });
                                            changed = true;
                                        }
                                    }
                                });
                            if sync < 0 {
                                let mut rate = jnum(dev, "rate", 3.2);
                                ui.spacing_mut().slider_width = 70.0;
                                if ui.add(egui::Slider::new(&mut rate, 0.05..=20.0).logarithmic(true).suffix(" Hz").fixed_decimals(2)).changed() {
                                    dev["rate"] = json!(rate);
                                    changed = true;
                                }
                            }
                        });
                        let wave = dev.get("lfoWave").and_then(|v| v.as_u64()).unwrap_or(0).min(8) as usize;
                        ui.horizontal(|ui| {
                            ui.label(RichText::new("LFO wave").size(11.0).color(pal().dim));
                            egui::ComboBox::from_id_salt(("fx_wave", di))
                                .selected_text(LFO_WAVES.get(wave).copied().unwrap_or("Sine"))
                                .width(132.0)
                                .show_ui(ui, |ui| {
                                    for (i, name) in LFO_WAVES.iter().enumerate() {
                                        if ui.selectable_label(wave == i, *name).clicked() {
                                            dev["lfoWave"] = json!(i);
                                            changed = true;
                                        }
                                    }
                                });
                        });
                        let mut env_amt = jnum(dev, "envAmt", 0.0);
                        if ui.add(egui::Slider::new(&mut env_amt, -1.0..=1.0).text("Env -> cutoff").fixed_decimals(2)).changed() {
                            dev["envAmt"] = json!(env_amt);
                            changed = true;
                        }
                    }
                    "sidechain" => {
                        ui.add_space(2.0);
                        let mut key = dev.get("key").and_then(|v| v.as_i64()).unwrap_or(-1);
                        ui.horizontal(|ui| {
                            ui.label(RichText::new("Key track").size(11.0).color(pal().dim));
                            if ui
                                .add(egui::DragValue::new(&mut key).speed(0.2).range(-1..=31))
                                .on_hover_text("Track number that ducks this instrument, or -1 for none")
                                .changed()
                            {
                                dev["key"] = json!(key);
                                changed = true;
                            }
                        });
                        let mut thresh = jnum(dev, "thresh", 0.02);
                        if ui.add(egui::Slider::new(&mut thresh, 0.001..=1.0).logarithmic(true).text("Threshold").fixed_decimals(3)).changed() {
                            dev["thresh"] = json!(thresh);
                            changed = true;
                        }
                        let mut depth = jnum(dev, "duckDepth", 0.8);
                        if ui.add(egui::Slider::new(&mut depth, 0.0..=1.0).text("Depth").fixed_decimals(2)).changed() {
                            dev["duckDepth"] = json!(depth);
                            changed = true;
                        }
                        let mut attack = jnum(dev, "attack", 0.004);
                        if ui.add(egui::Slider::new(&mut attack, 0.0002..=0.2).logarithmic(true).text("Attack").fixed_decimals(4)).changed() {
                            dev["attack"] = json!(attack);
                            changed = true;
                        }
                        let mut release = jnum(dev, "release", 0.12);
                        if ui.add(egui::Slider::new(&mut release, 0.002..=2.0).logarithmic(true).text("Release").fixed_decimals(3)).changed() {
                            dev["release"] = json!(release);
                            changed = true;
                        }
                    }
                    "scopes" => {
                        ui.add_space(2.0);
                        let edits = super::scopes::scope_card(ui, dev, scope.as_ref());
                        if !edits.is_empty() {
                            card_edits.push((di, edits));
                        }
                    }
                    "lissajous" => {
                        ui.add_space(2.0);
                        let edits = super::scopes::lissajous_card(ui, dev, scope.as_ref());
                        if !edits.is_empty() {
                            card_edits.push((di, edits));
                        }
                    }
                    "plugin" => {
                        ui.add_space(2.0);
                        let id = dev.get("pluginId").and_then(|v| v.as_str()).unwrap_or("").to_string();
                        let name = dev
                            .get("pluginName")
                            .and_then(|v| v.as_str())
                            .filter(|s| !s.is_empty())
                            .unwrap_or("Plugin")
                            .to_string();
                        let slot = plugin_slot;
                        let crashed = !id.is_empty() && self.crashed_plugins.contains(&id);
                        let off = !active;
                        let sub = match slot {
                            Some(s) => format!("host effect · slot {}", s + 1),
                            None => "host effect".to_string(),
                        };
                        ui.label(RichText::new(sub).size(10.5).color(pal().dim));
                        let note = if crashed {
                            "This plugin crashed the audio host earlier and stays unloaded until Daruma restarts — remove it, or reload the project later.".to_string()
                        } else if off {
                            "Deactivated: unloaded from the audio host, so it costs no CPU and adds no latency. Its settings and automation stay — activate it to hear it again.".to_string()
                        } else {
                            "A hosted effect: it runs on this instrument's audio, ahead of the built-in effects.".to_string()
                        };
                        ui.label(RichText::new(note).size(10.5).color(pal().dim));
                        ui.add_space(2.0);
                        let mut bypass_on = jbool(dev, "on", true);
                        if ui
                            .add_enabled(
                                !off && !crashed,
                                egui::Checkbox::new(&mut bypass_on, tr("On")),
                            )
                            .on_hover_text("Leave the plugin loaded and let the audio pass it by")
                            .changed()
                        {
                            dev["on"] = json!(bypass_on);
                            changed = true;
                        }
                        if !id.is_empty() {
                            ui.label(RichText::new(&id).monospace().size(9.5).color(pal().dim_2));
                        }
                        ui.add_space(2.0);
                        ui.horizontal_wrapped(|ui| {
                            if btn(ui, "Plugin window", false)
                                .on_hover_text("Open the effect's own editor")
                                .clicked()
                            {
                                want_editor = true;
                            }
                            if btn(ui, "Parameters", false)
                                .on_hover_text("List and edit this effect's parameters here")
                                .clicked()
                            {
                                want_params = true;
                            }
                        });
                        plugin_names.push((name, slot));
                    }
                    _ => {
                        ui.label(
                            RichText::new(tr("Display device. It stays in the chain and is saved with the song."))
                                .size(10.5)
                                .color(pal().dim),
                        );
                    }
                }
            });
            if changed {
                chain_changed = true;
            }
            if power_changed {
                plugin_power_changed = true;
            }
            if let Some(a) = act {
                actions.push((di, a));
            }
            if want_editor {
                editor_asks.push((idx, plugin_names.last().and_then(|(_, slot)| *slot)));
            }
            if want_params {
                if let Some((name, slot)) = plugin_names.last().cloned() {
                    param_asks.push((idx, slot, name));
                }
            }
        }

        if !card_edits.is_empty() {
            // Snapshot before writing, so one drag is one undo step and the
            // saved song can return to the values before the drag.
            for (di, _) in &card_edits {
                self.begin_edit_undo(&format!("fx:{idx}:{di}"));
            }
            for (di, edits) in card_edits {
                for e in edits {
                    self.project.json["instruments"][idx]["fx"][di][e.key] = e.value;
                }
            }
            chain_changed = true;
        }

        if let Some((di, act)) = actions.into_iter().next() {
            if self.pending_fx.is_none() {
                self.begin_fx_action(idx, di, act);
            }
        }
        if let Some(slot) = deactivated_slot {
            self.mod_params.restore_insert_bases(
                &self.host,
                &self.project,
                idx,
                slot,
                self.host_online,
            );
        }
        if chain_changed {
            if plugin_power_changed {
                self.mod_params.invalidate(Some(idx));
                self.mod_param_waits.retain(|w| w.inst != idx);
            }
            self.send_chain(idx);
            self.dirty = true;
        }
        for (inst, fx) in editor_asks {
            if !self.host_online {
                self.host.connect();
            }
            let mut msg = json!({"t": "editor", "inst": inst});
            if let Some(slot) = fx {
                msg["fx"] = json!(slot);
            }
            self.host.send(vec![msg]);
            self.status = "Opening plugin window…".into();
        }
        for (inst, fx, name) in param_asks {
            self.open_plugin_params(inst, fx, &name);
        }
    }

    fn fx_add(&mut self, kind: &str) {
        let idx = self.instrument;
        if idx >= self.project.instrument_count() {
            return;
        }
        self.push_undo();
        let inst = &mut self.project.json["instruments"][idx];
        if !inst.get("fx").is_some_and(|v| v.is_array()) {
            inst["fx"] = json!([]);
        }
        if let Some(arr) = inst["fx"].as_array_mut() {
            arr.push(new_fx_device(kind));
        }
        self.dirty = true;
        self.status = format!("Added {}", if kind == "filtermangler" { "Philtermangler" } else { kind });
        self.send_chain(idx);
    }

    // ----------------------------------------------------------------- mod

    fn mod_plugin_label(&self, inst: usize) -> String {
        if let Some(pid) = self.project.instrument_plugin(inst) {
            let name = self.plugin_name(&pid);
            if name.is_empty() { "Plugin".to_string() } else { name }
        } else {
            self.project.instrument_name(inst)
        }
    }

    fn mod_tab(&mut self, ui: &mut egui::Ui) {
        let idx = self.instrument;
        if idx >= self.project.instrument_count() {
            return;
        }
        // Existing plugin-parameter routes need a parameter list; read it
        // once when the tab opens, and pick a first parameter for old routes
        // that still lack one.
        let mut mv = self.project.mod_json(idx);
        let is_plugin_dest = |r: &Value| {
            r.get("dest").and_then(|v| v.as_u64())
                == Some(crate::modparams::MOD_PLUGIN_PARAM as u64)
        };
        let plugin_routes: Vec<Value> = mv["routes"]
            .as_array()
            .map(|a| a.iter().filter(|r| is_plugin_dest(r)).cloned().collect())
            .unwrap_or_default();
        let has_cache = self.mod_params.has_choices(idx);
        let loading = self.mod_params.is_loading(idx);
        if !has_cache && !loading && !plugin_routes.is_empty() && self.host_online {
            let label = self.mod_plugin_label(idx);
            let missing = plugin_routes.iter().any(|r| r.get("param").is_none());
            let generation = self.mod_params.request(
                &self.host,
                &self.project,
                idx,
                &label,
                true,
                self.host_online,
            );
            if generation != 0 && missing {
                self.mod_param_waits.push(crate::modparams::ModParamWait {
                    inst: idx,
                    generation,
                    kind: crate::modparams::ModParamWaitKind::AutoFirst,
                });
            }
        }
        let choices = self
            .mod_params
            .choices(idx)
            .map(|c| c.to_vec())
            .unwrap_or_default();
        let has_cache = self.mod_params.has_choices(idx);
        let mut changed = false;
        let mut targets_changed = false;
        let mut restore_routes: Vec<Value> = Vec::new();
        let mut pick_wait: Option<(usize, crate::modparams::ModParamChoice)> = None;
        let mut auto_wait = false;
        let mut force_read = false;

        card(ui, |ui| {
            section(ui, "Routes");
            ui.add_space(2.0);
            ui.label(
                RichText::new("Move cutoff, level, sends, Plaits macros or hosted plugin parameters from the five modulation sources.")
                    .size(10.5)
                    .color(pal().dim),
            );
            ui.add_space(4.0);
            let route_count = mv["routes"].as_array().map(|a| a.len()).unwrap_or(0);
            if route_count == 0 {
                ui.label(
                    RichText::new("No routes yet. Add one to bring the matrix to life.")
                        .size(11.0)
                        .color(pal().dim_2),
                );
                ui.add_space(4.0);
            }
            if route_count < 24 && btn(ui, "+ Add route", false).clicked() {
                if !mv["routes"].is_array() {
                    mv["routes"] = json!([]);
                }
                if let Some(arr) = mv["routes"].as_array_mut() {
                    arr.push(json!({"src": 0, "dest": 0, "amount": 0.4, "by": -1}));
                }
                changed = true;
            }
            ui.add_space(4.0);
            ui.label(
                RichText::new("Plugin-parameter routes move a knob on the host at about 30 Hz while the transport runs, and return it to base when stopped.")
                    .size(10.0)
                    .color(pal().dim),
            );
        });
        ui.add_space(6.0);

        let route_count = mv["routes"].as_array().map(|a| a.len()).unwrap_or(0);
        let mut remove_route: Option<usize> = None;
        for ri in 0..route_count {
            let mut rm = false;
            card(ui, |ui| {
                let route = &mut mv["routes"][ri];
                ui.horizontal(|ui| {
                    badge(ui, &format!("ROUTE {:02}", ri + 1), pal().accent, pal().accent_bg);
                    ui.with_layout(Layout::right_to_left(Align::Center), |ui| {
                        if btn(ui, "x", false).on_hover_text("Remove route").clicked() {
                            rm = true;
                        }
                    });
                });
                let src = route["src"].as_i64().unwrap_or(-1);
                let dest = route["dest"].as_u64().unwrap_or(0) as usize;
                let by = route["by"].as_i64().unwrap_or(-1);
                ui.horizontal(|ui| {
                    ui.label(RichText::new("From").size(10.0).color(pal().dim));
                    egui::ComboBox::from_id_salt(("mod_src", ri))
                        .selected_text(if src < 0 {
                            "None".to_string()
                        } else {
                            MOD_SOURCES.get(src as usize).copied().unwrap_or("None").to_string()
                        })
                        .width(92.0)
                        .show_ui(ui, |ui| {
                            if ui.selectable_label(src == -1, "None").clicked() {
                                route["src"] = json!(-1);
                                changed = true;
                            }
                            for (i, name) in MOD_SOURCES.iter().enumerate() {
                                if ui.selectable_label(src == i as i64, *name).clicked() {
                                    route["src"] = json!(i);
                                    changed = true;
                                }
                            }
                        });
                });
                ui.horizontal(|ui| {
                    ui.label(RichText::new("To").size(10.0).color(pal().dim));
                    egui::ComboBox::from_id_salt(("mod_dest", ri))
                        .selected_text(MOD_DESTS.get(dest).copied().unwrap_or("Filter cutoff"))
                        .width(92.0)
                        .show_ui(ui, |ui| {
                            for (i, name) in MOD_DESTS.iter().enumerate() {
                                if ui.selectable_label(dest == i, *name).clicked() && dest != i {
                                    let previous = route.clone();
                                    route["dest"] = json!(i);
                                    changed = true;
                                    targets_changed = true;
                                    if crate::modparams::is_plugin_route(&previous)
                                        && i != crate::modparams::MOD_PLUGIN_PARAM
                                    {
                                        restore_routes.push(previous);
                                    }
                                    if i == crate::modparams::MOD_PLUGIN_PARAM
                                        && route.get("param").is_none()
                                    {
                                        force_read = true;
                                        auto_wait = true;
                                    }
                                }
                            }
                        });
                });
                if dest == crate::modparams::MOD_PLUGIN_PARAM {
                    let live = crate::modparams::find_choice(&choices, route).cloned();
                    let absent = route
                        .get("paramName")
                        .and_then(|v| v.as_str())
                        .unwrap_or("missing parameter")
                        .to_string();
                    let selected = if let Some(c) = &live {
                        c.label.clone()
                    } else if route.get("param").is_some() {
                        format!("{absent} · absent")
                    } else if !choices.is_empty() {
                        "choose parameter…".to_string()
                    } else if has_cache {
                        "no plugin parameters".to_string()
                    } else {
                        "reading parameters…".to_string()
                    };
                    ui.horizontal(|ui| {
                        ui.label(RichText::new("Param").size(10.0).color(pal().dim));
                        ui.add_enabled_ui(!choices.is_empty(), |ui| {
                            egui::ComboBox::from_id_salt(("mod_param", ri))
                                .selected_text(selected)
                                .width((ui.available_width() - 4.0).max(110.0))
                                .show_ui(ui, |ui| {
                                    if live.is_none() && route.get("param").is_some() {
                                        ui.label(
                                            RichText::new(format!("{absent} · absent"))
                                                .size(10.0)
                                                .color(pal().dim),
                                        );
                                        ui.separator();
                                    }
                                    for choice in &choices {
                                        let chosen = live.as_ref().is_some_and(|c| {
                                            crate::modparams::choice_key(c)
                                                == crate::modparams::choice_key(choice)
                                        });
                                        if ui.selectable_label(chosen, &choice.label).clicked() {
                                            pick_wait = Some((ri, choice.clone()));
                                            force_read = true;
                                        }
                                    }
                                });
                        })
                        .response
                        .on_hover_text("The plugin parameter this route moves");
                    });
                }
                let mut amount = route["amount"].as_f64().unwrap_or(0.0);
                if ui
                    .add(egui::Slider::new(&mut amount, -1.0..=1.0).text("Amount").fixed_decimals(2))
                    .changed()
                {
                    route["amount"] = json!(amount);
                    changed = true;
                }
                ui.horizontal(|ui| {
                    ui.label(RichText::new("By").size(10.0).color(pal().dim));
                    egui::ComboBox::from_id_salt(("mod_by", ri))
                        .selected_text(if by < 0 {
                            "None".to_string()
                        } else {
                            MOD_SOURCES.get(by as usize).copied().unwrap_or("None").to_string()
                        })
                        .width(92.0)
                        .show_ui(ui, |ui| {
                            if ui.selectable_label(by == -1, "None").clicked() {
                                route["by"] = json!(-1);
                                changed = true;
                            }
                            for (i, name) in MOD_SOURCES.iter().enumerate() {
                                if ui.selectable_label(by == i as i64, *name).clicked() {
                                    route["by"] = json!(i);
                                    changed = true;
                                }
                            }
                        });
                });
            });
            if rm {
                remove_route = Some(ri);
            }
            ui.add_space(5.0);
        }
        if let Some(ri) = remove_route {
            if let Some(arr) = mv["routes"].as_array_mut() {
                let removed = arr.remove(ri);
                if crate::modparams::is_plugin_route(&removed) {
                    restore_routes.push(removed);
                }
            }
            changed = true;
            targets_changed = true;
        }

        for si in 0..5 {
            let mut ch = false;
            card(ui, |ui| {
                let s = &mut mv["sources"][si];
                let kind = s["kind"].as_u64().unwrap_or(si as u64) as usize;
                ui.horizontal(|ui| {
                    let (label, col) = match kind {
                        0 => ("LFO 1", pal().accent),
                        1 => ("LFO 2", pal().cyan),
                        2 => ("ENVELOPE", pal().green),
                        3 => ("RANDOM", pal().purple),
                        _ => ("VELOCITY", pal().yellow),
                    };
                    badge(ui, label, col, col.gamma_multiply(0.22));
                    ui.label(
                        RichText::new(match kind {
                            0 | 1 => "Waveform oscillator",
                            2 => "Per-note envelope",
                            3 => "Sample and hold",
                            _ => "Note velocity",
                        })
                        .size(10.0)
                        .color(pal().dim),
                    );
                    ui.with_layout(Layout::right_to_left(Align::Center), |ui| {
                        if kind != 4 {
                            let mut bipolar = s["bipolar"].as_bool().unwrap_or(true);
                            if pill_button(ui, if bipolar { "BIPOLAR" } else { "UNIPOLAR" }, bipolar, pal().cyan).clicked() {
                                bipolar = !bipolar;
                                s["bipolar"] = json!(bipolar);
                                ch = true;
                            }
                        }
                    });
                });
                match kind {
                    0 | 1 => {
                        let wave = s["wave"].as_u64().unwrap_or(0).min(7) as usize;
                        ui.horizontal(|ui| {
                            ui.label(RichText::new("Shape").size(10.0).color(pal().dim));
                            egui::ComboBox::from_id_salt(("mod_wave", si))
                                .selected_text(LFO_WAVES.get(wave).copied().unwrap_or("Sine"))
                                .width(118.0)
                                .show_ui(ui, |ui| {
                                    for (i, name) in LFO_WAVES.iter().take(8).enumerate() {
                                        if ui.selectable_label(wave == i, *name).clicked() {
                                            s["wave"] = json!(i);
                                            ch = true;
                                        }
                                    }
                                });
                        });
                        let mut rate = s["rate"].as_f64().unwrap_or(1.0);
                        if ui.add(egui::Slider::new(&mut rate, 0.01..=20.0).logarithmic(true).text("Rate Hz").fixed_decimals(2)).changed() {
                            s["rate"] = json!(rate);
                            ch = true;
                        }
                    }
                    2 => {
                        let mut a = s["a"].as_f64().unwrap_or(0.01);
                        if ui.add(egui::Slider::new(&mut a, 0.001..=4.0).logarithmic(true).text("Attack").fixed_decimals(3)).changed() {
                            s["a"] = json!(a);
                            ch = true;
                        }
                        let mut d = s["d"].as_f64().unwrap_or(0.3);
                        if ui.add(egui::Slider::new(&mut d, 0.001..=8.0).logarithmic(true).text("Decay").fixed_decimals(3)).changed() {
                            s["d"] = json!(d);
                            ch = true;
                        }
                        let mut sus = s["s"].as_f64().unwrap_or(0.4);
                        if ui.add(egui::Slider::new(&mut sus, 0.0..=1.0).text("Sustain").fixed_decimals(2)).changed() {
                            s["s"] = json!(sus);
                            ch = true;
                        }
                        let mut r = s["r"].as_f64().unwrap_or(0.4);
                        if ui.add(egui::Slider::new(&mut r, 0.001..=8.0).logarithmic(true).text("Release").fixed_decimals(3)).changed() {
                            s["r"] = json!(r);
                            ch = true;
                        }
                    }
                    3 => {
                        let mut rate = s["rate"].as_f64().unwrap_or(6.0);
                        if ui.add(egui::Slider::new(&mut rate, 0.05..=20.0).logarithmic(true).text("Rate Hz").fixed_decimals(2)).changed() {
                            s["rate"] = json!(rate);
                            ch = true;
                        }
                        let mut smooth = s["smooth"].as_f64().unwrap_or(0.3);
                        if ui.add(egui::Slider::new(&mut smooth, 0.0..=1.0).text("Smooth").fixed_decimals(2)).changed() {
                            s["smooth"] = json!(smooth);
                            ch = true;
                        }
                    }
                    _ => {
                        ui.label(
                            RichText::new("Velocity follows each note's level from 0 to 1. Try it on filter cutoff or timbre.")
                                .size(10.5)
                                .color(pal().dim),
                        );
                    }
                }
            });
            if ch {
                changed = true;
            }
            ui.add_space(5.0);
        }

        if changed {
            if targets_changed {
                self.mod_param_waits.retain(|w| w.inst != idx);
            }
            self.project.set_mod_json(idx, &mv);
            self.send_mod(idx);
            self.dirty = true;
            for old in restore_routes {
                self.mod_params.restore_route(
                    &self.host,
                    &self.project,
                    idx,
                    &old,
                    self.host_online,
                );
            }
        }
        if force_read || pick_wait.is_some() || auto_wait {
            if self.host_online {
                let label = self.mod_plugin_label(idx);
                let generation = self.mod_params.request(
                    &self.host,
                    &self.project,
                    idx,
                    &label,
                    true,
                    self.host_online,
                );
                if generation != 0 {
                    if auto_wait {
                        self.mod_param_waits.push(crate::modparams::ModParamWait {
                            inst: idx,
                            generation,
                            kind: crate::modparams::ModParamWaitKind::AutoFirst,
                        });
                    }
                    if let Some((route_index, choice)) = pick_wait {
                        self.mod_param_waits.push(crate::modparams::ModParamWait {
                            inst: idx,
                            generation,
                            kind: crate::modparams::ModParamWaitKind::Pick { route_index, choice },
                        });
                    }
                }
            } else if pick_wait.is_some() {
                self.status = "Audio host is offline — cannot read plugin parameters".into();
            }
        }
    }

    // --------------------------------------------------------------- zones

    fn zones_tab(&mut self, ui: &mut egui::Ui) {
        let idx = self.instrument;
        if idx >= self.project.instrument_count() {
            return;
        }
        let samples = self.project.sample_ids();
        if self.zone_pick >= samples.len() {
            self.zone_pick = 0;
        }
        card(ui, |ui| {
            section(ui, "Sample bank");
            ui.add_space(2.0);
            if samples.is_empty() {
                ui.label(
                    RichText::new("No samples in this song yet. Samples are stored inline in .drmi projects made by the web app.")
                        .size(10.5)
                        .color(pal().dim),
                );
            } else {
                let mut pick = self.zone_pick;
                egui::ComboBox::from_id_salt("zone_sample_pick")
                    .selected_text(truncate(samples.get(pick).map(|s| s.as_str()).unwrap_or(""), 24))
                    .width(170.0)
                    .show_ui(ui, |ui| {
                        for (i, id) in samples.iter().enumerate() {
                            if ui.selectable_label(pick == i, id).clicked() {
                                pick = i;
                            }
                        }
                    });
                self.zone_pick = pick;
                ui.allocate_ui_with_layout(
                    Vec2::new(ui.available_width(), 26.0),
                    Layout::right_to_left(Align::Center),
                    |ui| {
                        if btn(ui, "+ Add zone", false)
                            .on_hover_text("Map this sample across the full range and switch the instrument to sampler")
                            .clicked()
                        {
                            let sample = samples[self.zone_pick].clone();
                            self.push_undo();
                            if self.project.add_zone(idx, &sample) {
                                self.dirty = true;
                                self.status = format!("Added zone for {sample}");
                            }
                        }
                    },
                );
                ui.add_space(3.0);
                for id in &samples {
                    if let Some(meta) = self.project.sample_meta(id) {
                        ui.label(
                            RichText::new(format!(
                                "{} · {:.1} kHz · {} ch · {:.2} s",
                                truncate(id, 20),
                                meta.rate / 1000.0,
                                meta.ch,
                                meta.frames as f64 / meta.rate.max(1.0)
                            ))
                            .monospace()
                            .size(10.0)
                            .color(pal().dim),
                        );
                    }
                }
            }
        });
        ui.add_space(6.0);

        let zc = self.project.zone_count(idx);
        if zc == 0 {
            card(ui, |ui| {
                empty_state(
                    ui,
                    "No sample zones",
                    "Add a sample from the bank above to make this a sampler instrument.",
                );
            });
            return;
        }
        let mut remove_zone: Option<usize> = None;
        let mut dirty = false;
        let mut zone_ps_live: Vec<usize> = Vec::new();
        let mut ps_status: Option<String> = None;
        for zi in 0..zc {
            let mut rm = false;
            let key = (idx, zi);
            let mut ps_open = self.zone_ps_open.contains(&key);
            let mut ps_open_changed = false;
            let mut ps_changed = false;
            let mut ps_structural = false;
            let ps_before = self.project.json["instruments"][idx]["zones"][zi]
                .get("ps")
                .cloned();
            let peek = self.project.json["instruments"][idx]["zones"][zi]
                .get("sampleId")
                .and_then(|v| v.as_str())
                .unwrap_or("sample")
                .to_string();
            let frames = self
                .project
                .sample_meta(&peek)
                .map(|m| m.frames as i64)
                .unwrap_or(0);
            card(ui, |ui| {
                let zone = &mut self.project.json["instruments"][idx]["zones"][zi];
                let sid = zone.get("sampleId").and_then(|v| v.as_str()).unwrap_or("sample").to_string();
                ui.horizontal(|ui| {
                    badge(ui, &format!("ZONE {:02}", zi), pal().cyan, pal().info_bg);
                    ui.label(RichText::new(truncate(&sid, 18)).monospace().size(11.0).color(pal().text));
                    ui.with_layout(Layout::right_to_left(Align::Center), |ui| {
                        if btn(ui, "x", false).on_hover_text("Remove zone").clicked() {
                            rm = true;
                        }
                        let mute = jbool(zone, "mute", false);
                        if pill_button(ui, "MUTE", mute, pal().accent).clicked() {
                            zone["mute"] = json!(!mute);
                            dirty = true;
                        }
                    });
                });
                ui.add_space(2.0);
                ui.horizontal(|ui| {
                    ui.label(RichText::new(tr("Root")).size(10.0).color(pal().dim));
                    let mut root = zone.get("root").and_then(|v| v.as_i64()).unwrap_or(0);
                    if ui.add(egui::DragValue::new(&mut root).range(0..=256)).changed() {
                        zone["root"] = json!(root);
                        dirty = true;
                    }
                    ui.label(RichText::new("Lo").size(10.0).color(pal().dim));
                    let mut lo = zone.get("lo").and_then(|v| v.as_i64()).unwrap_or(0);
                    if ui.add(egui::DragValue::new(&mut lo).range(0..=256)).changed() {
                        zone["lo"] = json!(lo);
                        dirty = true;
                    }
                    ui.label(RichText::new("Hi").size(10.0).color(pal().dim));
                    let mut hi = zone.get("hi").and_then(|v| v.as_i64()).unwrap_or(127);
                    if ui.add(egui::DragValue::new(&mut hi).range(0..=256)).changed() {
                        zone["hi"] = json!(hi);
                        dirty = true;
                    }
                });
                let mut gain = jnum(zone, "gain", 0.0);
                if ui.add(egui::Slider::new(&mut gain, -24.0..=12.0).text(tr("Gain dB")).fixed_decimals(1)).changed() {
                    zone["gain"] = json!(gain);
                    dirty = true;
                }
                let mut tune = jnum(zone, "tune", 0.0);
                if ui.add(egui::Slider::new(&mut tune, -2400.0..=2400.0).text(tr("Tune ¢")).fixed_decimals(0)).changed() {
                    zone["tune"] = json!(tune);
                    dirty = true;
                }
                let loop_on = zone.get("loop").map(|l| jbool(l, "on", false)).unwrap_or(false);
                ui.horizontal(|ui| {
                    if pill_button(ui, "LOOP", loop_on, pal().ok).clicked() {
                        if !zone.get("loop").is_some_and(|v| v.is_object()) {
                            zone["loop"] = json!({"on": false, "start": 0, "end": 0});
                        }
                        zone["loop"]["on"] = json!(!loop_on);
                        dirty = true;
                    }
                    if loop_on && frames > 0 {
                        let mut ls = zone["loop"].get("start").and_then(|v| v.as_i64()).unwrap_or(0);
                        let mut le = zone["loop"].get("end").and_then(|v| v.as_i64()).unwrap_or(0);
                        ui.label(RichText::new(tr("from")).size(10.0).color(pal().dim));
                        if ui.add(egui::DragValue::new(&mut ls).range(0..=frames)).changed() {
                            zone["loop"]["start"] = json!(ls);
                            dirty = true;
                        }
                        ui.label(RichText::new(tr("to")).size(10.0).color(pal().dim));
                        if ui.add(egui::DragValue::new(&mut le).range(0..=frames)).changed() {
                            zone["loop"]["end"] = json!(le);
                            dirty = true;
                        }
                    }
                });
                ui.add_space(4.0);
                ui.horizontal(|ui| {
                    if pill_button(ui, "PaulStretch", ps_open, pal().yellow)
                        .on_hover_text("Spectral stretch settings for this zone; edits reach sounding notes live")
                        .clicked()
                    {
                        ps_open = !ps_open;
                        ps_open_changed = true;
                        if ps_open && !zone.get("ps").is_some_and(|p| p.is_object()) {
                            zone["ps"] = crate::ps::PaulStretch::default().to_value();
                            dirty = true;
                            ps_changed = true;
                            ps_structural = true;
                            ps_status = Some(format!("PaulStretch on for zone {zi:02}"));
                        }
                    }
                });
                if ps_open {
                    let raw = zone.get("ps").cloned().unwrap_or(Value::Null);
                    let mut ps = crate::ps::PaulStretch::from_value(&raw);
                    let changed = crate::ps::render_controls(ui, ("zone_ps", idx, zi), &mut ps);
                    if changed || !raw.is_object() {
                        zone["ps"] = ps.to_value();
                        dirty = true;
                        ps_changed = true;
                    }
                    ui.add_space(3.0);
                    if btn(ui, "Clear PaulStretch", false).clicked() {
                        if let Some(obj) = zone.as_object_mut() {
                            obj.remove("ps");
                        }
                        ps_open = false;
                        ps_open_changed = true;
                        ps_changed = true;
                        ps_structural = true;
                        dirty = true;
                        ps_status = Some(format!("PaulStretch off for zone {zi:02}"));
                    }
                }
            });
            if ps_open_changed {
                if ps_open {
                    self.zone_ps_open.insert(key);
                } else {
                    self.zone_ps_open.remove(&key);
                }
            }
            if ps_changed {
                let ps_now = self.project.json["instruments"][idx]["zones"][zi]
                    .get("ps")
                    .cloned();
                if ps_now != ps_before {
                    let coalesce = if ps_structural {
                        None
                    } else {
                        Some(format!("zone:{idx}:{zi}"))
                    };
                    self.push_ps_undo_zone(idx, zi, ps_before.clone(), coalesce.as_deref());
                }
                zone_ps_live.push(zi);
            }
            if rm {
                remove_zone = Some(zi);
            }
            ui.add_space(5.0);
        }
        if let Some(zi) = remove_zone {
            self.push_undo();
            if let Some(arr) = self.project.json["instruments"][idx]["zones"].as_array_mut() {
                if zi < arr.len() {
                    arr.remove(zi);
                }
            }
            self.zone_ps_open.retain(|(i, _)| *i != idx);
            self.dirty = true;
            self.status = "Removed sample zone".into();
        } else if dirty {
            self.dirty = true;
        }
        if remove_zone.is_none() {
            for zi in zone_ps_live {
                self.send_zone_ps(idx, zi);
            }
        }
        if let Some(msg) = ps_status {
            self.status = msg;
        }
    }
}

fn paint_adsr(ui: &mut egui::Ui, amp: AmpParams) {
    let w = ui.available_width();
    let (rect, _) = ui.allocate_exact_size(Vec2::new(w, 54.0), Sense::hover());
    let p = ui.painter();
    p.rect_filled(rect, CornerRadius::same(6), pal().well);
    p.rect_stroke(
        rect,
        CornerRadius::same(6),
        Stroke::new(1.0_f32, pal().line_soft),
        StrokeKind::Inside,
    );
    let a = amp.a.max(0.004) as f32;
    let d = amp.d.max(0.01) as f32;
    let r = amp.r.max(0.02) as f32;
    let hold = 0.35f32;
    let total = a + d + hold + r;
    let x0 = rect.left() + 6.0;
    let x1 = rect.right() - 6.0;
    let top = rect.top() + 7.0;
    let bottom = rect.bottom() - 7.0;
    let x = |t: f32| x0 + (x1 - x0) * (t / total);
    let peak = egui::pos2(x(a), top);
    let sustain_y = bottom - (bottom - top) * amp.s as f32;
    let decay_end = egui::pos2(x(a + d), sustain_y);
    let hold_end = egui::pos2(x(a + d + hold), sustain_y);
    let release_end = egui::pos2(x1, bottom);
    let start = egui::pos2(x0, bottom);
    let pts = vec![start, peak, decay_end, hold_end, release_end];
    p.add(egui::Shape::line(pts.clone(), Stroke::new(2.0_f32, pal().accent)));
    for pt in [peak, decay_end, hold_end, release_end] {
        p.circle_filled(pt, 2.4, Color32::from_rgb(0xff, 0xc1, 0x99));
    }
    p.line_segment(
        [egui::pos2(x0, bottom), egui::pos2(x1, bottom)],
        Stroke::new(1.0_f32, pal().line),
    );
    p.text(
        egui::pos2(rect.left() + 7.0, rect.top() + 6.0),
        Align2::LEFT_TOP,
        "ADSR",
        mono(8.5),
        pal().dim_2,
    );
}

fn paint_filter_curve(ui: &mut egui::Ui, cutoff: f64, res: f64) {
    let w = ui.available_width();
    let (rect, _) = ui.allocate_exact_size(Vec2::new(w, 46.0), Sense::hover());
    let p = ui.painter();
    p.rect_filled(rect, CornerRadius::same(6), pal().well);
    p.rect_stroke(
        rect,
        CornerRadius::same(6),
        Stroke::new(1.0_f32, pal().line_soft),
        StrokeKind::Inside,
    );
    let x0 = rect.left() + 6.0;
    let x1 = rect.right() - 6.0;
    let top = rect.top() + 6.0;
    let bottom = rect.bottom() - 6.0;
    let fc = cutoff.clamp(100.0, 16000.0);
    let mut pts = Vec::new();
    let steps = 44;
    for i in 0..=steps {
        let t = i as f32 / steps as f32;
        let hz = 20.0 * (20000.0f32 / 20.0).powf(t);
        let ratio = hz / fc as f32;
        let mut gain = 1.0 / (1.0 + ratio.powi(4)).sqrt();
        let bump = (-((ratio - 1.0).abs() * 2.2).powi(2)).exp() * res as f32 * 0.9;
        gain = (gain + bump).clamp(0.0, 1.4);
        let y = bottom - (gain / 1.4) * (bottom - top);
        pts.push(egui::pos2(x0 + t * (x1 - x0), y));
    }
    p.add(egui::Shape::line(pts, Stroke::new(1.8_f32, pal().cyan)));
    let fx = x0 + ((fc as f32 / 20.0).ln() / 1000.0f32.ln()) * (x1 - x0);
    p.line_segment(
        [egui::pos2(fx.clamp(x0, x1), top), egui::pos2(fx.clamp(x0, x1), bottom)],
        Stroke::new(1.0_f32, with_alpha(pal().accent, 120)),
    );
    p.text(
        egui::pos2(rect.left() + 7.0, rect.top() + 6.0),
        Align2::LEFT_TOP,
        format!("LP {:.0} Hz", fc),
        mono(8.5),
        pal().dim_2,
    );
    let _ = Rect::NOTHING;
}
