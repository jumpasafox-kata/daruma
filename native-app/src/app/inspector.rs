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
        "kijambiya" => json!({
            "kind": "kijambiya", "on": true, "active": true,
            "bands": [
                crate::model::kijambiya_default_band(0),
                crate::model::kijambiya_default_band(1),
                crate::model::kijambiya_default_band(2)
            ],
            "patternOn": true, "manual": 0,
            "dry": 0.0, "dryPan": 0.0, "dryDuck": 0.0, "master": 1.0,
            "phaserRate": 0.5, "phaserFb": 0.3,
            "delaySync": 3, "delayTime": 0.25, "delayFeedback": 0.3, "delayPan": 0.0,
            "gateSync": 4, "gateSwing": 0.0, "gateShift": 0,
            "lfoWave": 0, "sweepSync": 3, "rate": 3.2, "spread": 0.66
        }),
        "sidechain" => json!({
            "kind": "sidechain", "on": true, "active": true, "key": -1,
            "thresh": 0.02, "duckDepth": 0.8, "attack": 0.004, "release": 0.12
        }),
        "lissajous" => json!({
            "kind": "lissajous", "on": true, "active": true,
            "hue": 0.34, "level": 0.72, "drawMode": 2, "trail": 0.5,
            "scale": 1.0, "swapXY": false, "crosshair": true
        }),
        _ => json!({
            "kind": "scopes", "on": true, "active": true, "span": 512.0, "traceGain": 1.0
        }),
    }
}

/* ------------------------------------------------------------ kijambiya */

const KIJ_SYNC: [&str; 6] = ["1/1", "1/2", "1/4", "1/8", "1/16", "1/32"];

fn kij_sync_select(
    ui: &mut egui::Ui,
    id: impl std::hash::Hash,
    cur: i64,
    free: bool,
) -> Option<i64> {
    let mut pick = None;
    let text = if cur < 0 {
        "Free"
    } else {
        KIJ_SYNC[cur.clamp(0, 5) as usize]
    };
    egui::ComboBox::from_id_salt(id)
        .selected_text(text)
        .width(96.0)
        .show_ui(ui, |ui| {
            if free && ui.selectable_label(cur < 0, "Free").clicked() {
                pick = Some(-1);
            }
            for (i, label) in KIJ_SYNC.iter().enumerate() {
                if ui.selectable_label(cur == i as i64, *label).clicked() {
                    pick = Some(i as i64);
                }
            }
        });
    pick
}

fn kij_slider(
    ui: &mut egui::Ui,
    dev: &mut Value,
    key: &str,
    label: &str,
    min: f64,
    max: f64,
    def: f64,
    log: bool,
    decimals: usize,
    suffix: &str,
) -> bool {
    let mut v = jnum(dev, key, def);
    let mut s = egui::Slider::new(&mut v, min..=max)
        .text(label)
        .fixed_decimals(decimals);
    if log {
        s = s.logarithmic(true);
    }
    if !suffix.is_empty() {
        s = s.suffix(suffix);
    }
    if ui.add(s).changed() {
        dev[key] = json!(v.clamp(min, max));
        true
    } else {
        false
    }
}

fn kij_int_slider(
    ui: &mut egui::Ui,
    dev: &mut Value,
    key: &str,
    label: &str,
    min: i64,
    max: i64,
    def: i64,
) -> bool {
    let mut v = dev.get(key).and_then(|x| x.as_i64()).unwrap_or(def).clamp(min, max);
    if ui
        .add(egui::Slider::new(&mut v, min..=max).text(label).fixed_decimals(0))
        .changed()
    {
        dev[key] = json!(v.clamp(min, max));
        true
    } else {
        false
    }
}

fn kij_filter_type(ui: &mut egui::Ui, dev: &mut Value, id: impl std::hash::Hash) -> bool {
    let cur = dev.get("type").and_then(|v| v.as_str()).unwrap_or("lowpass");
    let ti = FILTER_TYPES.iter().position(|t| *t == cur).unwrap_or(0);
    let mut pick: Option<usize> = None;
    egui::ComboBox::from_id_salt(id)
        .selected_text(FILTER_LABELS.get(ti).copied().unwrap_or("Low pass"))
        .width(ui.available_width())
        .show_ui(ui, |ui| {
            for (i, name) in FILTER_LABELS.iter().enumerate() {
                if ui.selectable_label(ti == i, *name).clicked() {
                    pick = Some(i);
                }
            }
        });
    if let Some(i) = pick {
        dev["type"] = json!(FILTER_TYPES[i]);
        true
    } else {
        false
    }
}

/// A momentary gate button: lit and `true` while the pointer holds it down.
fn kij_hold_button(ui: &mut egui::Ui, label: &str, lit: bool) -> bool {
    let (rect, resp) = ui.allocate_exact_size(Vec2::new(38.0, 21.0), Sense::click_and_drag());
    let c = pal();
    let p = ui.painter();
    let bg = if lit {
        with_alpha(c.accent, 215)
    } else if resp.hovered() {
        c.btn_hover
    } else {
        c.btn
    };
    p.rect_filled(rect, CornerRadius::same(3), bg);
    p.rect_stroke(
        rect,
        CornerRadius::same(3),
        Stroke::new(1.0_f32, if lit { c.accent } else { c.btn_line }),
        StrokeKind::Inside,
    );
    p.text(
        rect.center(),
        Align2::CENTER_CENTER,
        label,
        mono(10.0),
        if lit { c.bg } else { c.text },
    );
    let resp = resp.on_hover_text(format!("hold channel {label} open"));
    resp.is_pointer_button_down_on()
}

fn ensure_kijambiya(dev: &mut Value) {
    let ok = dev
        .get("bands")
        .and_then(|b| b.as_array())
        .is_some_and(|a| a.len() >= 3 && a.iter().all(|b| b.is_object()));
    if ok {
        return;
    }
    let mut bands: Vec<Value> = dev
        .get("bands")
        .and_then(|b| b.as_array())
        .map(|a| a.clone())
        .unwrap_or_default();
    for i in 0..3 {
        if !bands.get(i).is_some_and(|b| b.is_object()) {
            let fresh = crate::model::kijambiya_default_band(i);
            if i < bands.len() {
                bands[i] = fresh;
            } else {
                bands.push(fresh);
            }
        }
    }
    bands.truncate(3);
    dev["bands"] = Value::Array(bands);
}

/// The kijambiya card: pattern player, manual gates, the sweep figure, one
/// folded group per channel, then the sweep, phaser, delay and output stages.
/// A port of the kijambiya branch of the web instrument editor.
fn kijambiya_card(ui: &mut egui::Ui, dev: &mut Value, di: usize, bpm: f64) -> bool {
    ensure_kijambiya(dev);
    let mut changed = false;

    // Pattern on and the pattern picker (the named and Euclidean figures).
    let mut pattern_on = jbool(dev, "patternOn", true);
    if ui
        .checkbox(&mut pattern_on, "Pattern on")
        .on_hover_text("Play the bands' gate patterns; when off the gates rest unless a manual gate is held")
        .changed()
    {
        dev["patternOn"] = json!(pattern_on);
        changed = true;
    }
    let pats = crate::model::gate_patterns();
    let masks: [u16; 3] = std::array::from_fn(|i| {
        dev["bands"][i]
            .get("steps")
            .and_then(|v| v.as_u64())
            .map(|s| (s & 0xffff) as u16)
            .unwrap_or(0xaaaa)
    });
    let current = pats.iter().position(|(_, m)| masks.iter().all(|x| x == m));
    let mut pick_pattern: Option<usize> = None;
    ui.horizontal(|ui| {
        ui.label(RichText::new("Pattern").size(11.0).color(pal().dim));
        egui::ComboBox::from_id_salt(("kij_pattern", di))
            .selected_text(match current {
                Some(i) => pats[i].0.clone(),
                None => "Custom".to_string(),
            })
            .width((ui.available_width() - 4.0).max(120.0))
            .show_ui(ui, |ui| {
                egui::ScrollArea::vertical()
                    .max_height(260.0)
                    .show(ui, |ui| {
                        if current.is_none() {
                            ui.label(RichText::new("Custom").size(10.5).color(pal().dim));
                        }
                        for (i, (name, _)) in pats.iter().enumerate() {
                            if ui.selectable_label(current == Some(i), name).clicked() {
                                pick_pattern = Some(i);
                            }
                        }
                    });
            });
    });
    if let Some(i) = pick_pattern {
        let mask = pats[i].1;
        for bi in 0..3 {
            dev["bands"][bi]["steps"] = json!(mask);
        }
        changed = true;
    }

    // Resolution, shuffle and shift: the clock all three gates share.
    let gate_sync = dev.get("gateSync").and_then(|v| v.as_i64()).unwrap_or(4);
    ui.horizontal(|ui| {
        ui.label(RichText::new("Resolution").size(11.0).color(pal().dim));
        if let Some(v) = kij_sync_select(ui, ("kij_gate_sync", di), gate_sync, false) {
            dev["gateSync"] = json!(v);
            changed = true;
        }
    });
    if kij_slider(ui, dev, "gateSwing", "Shuffle", 0.0, 0.6, 0.0, false, 2, "") {
        changed = true;
    }
    if kij_int_slider(ui, dev, "gateShift", "Shift", -16, 16, 0) {
        changed = true;
    }

    // Manual gates: hold HP, BP or LP open while the button is pressed.
    let cur_manual = dev.get("manual").and_then(|v| v.as_i64()).unwrap_or(0);
    let mut manual = 0i64;
    ui.horizontal(|ui| {
        ui.label(RichText::new("Manual").size(11.0).color(pal().dim));
        for (i, name) in ["HP", "BP", "LP"].iter().enumerate() {
            let held = (cur_manual & (1 << i)) != 0;
            if kij_hold_button(ui, name, held) {
                manual |= 1 << i;
            }
        }
    });
    if manual != cur_manual {
        dev["manual"] = json!(manual);
        changed = true;
    }
    let manual_now = manual;

    // The sweep figure: three waves on the one sweep, spread dragged sideways.
    let sweep_sync = dev.get("sweepSync").and_then(|v| v.as_i64()).unwrap_or(3);
    let free_rate = jnum(dev, "rate", 3.2);
    let rate_hz = if sweep_sync < 0 {
        free_rate
    } else {
        crate::model::sync_hz(bpm, sweep_sync)
    };
    let time = ui.input(|i| i.time) as f32;
    let phase = -(time * rate_hz as f32).rem_euclid(4096.0);
    let shape = dev.get("lfoWave").and_then(|v| v.as_u64()).unwrap_or(0).min(8) as usize;
    let spread = jnum(dev, "spread", 0.66);
    let depths: [f64; 3] = std::array::from_fn(|i| jnum(&dev["bands"][i], "mod", 0.5));
    // The figure's rate chip reads in Hz, as the web sweep figure's does.
    let rate_label = if rate_hz < 1.0 {
        format!("{:.2} Hz", rate_hz)
    } else {
        format!("{:.1} Hz", rate_hz)
    };
    if let Some(ns) = super::fxfig::sweep_figure(ui, shape, phase, spread, depths, &rate_label) {
        dev["spread"] = json!(ns);
        changed = true;
    }
    ui.ctx()
        .request_repaint_after(std::time::Duration::from_millis(40));

    // One folded group per channel, as Alligator's front panel has them.
    for bi in 0..3 {
        let b = &dev["bands"][bi];
        let btype = b
            .get("type")
            .and_then(|v| v.as_str())
            .unwrap_or(["highpass", "bandpass", "lowpass"][bi]);
        let ti = FILTER_TYPES.iter().position(|t| *t == btype).unwrap_or(0);
        let cutoff = jnum(b, "cutoff", [180.0, 900.0, 4200.0][bi]);
        let div = b.get("div").and_then(|v| v.as_i64()).unwrap_or(1).clamp(0, 5) as usize;
        let len = jnum(b, "len", 16.0).round().clamp(1.0, 16.0) as i64;
        let on = jbool(b, "on", true);
        let shut = b.get("steps").and_then(|v| v.as_u64()).unwrap_or(0xaaaa) & 0xffff == 0;
        let clock = format!(
            "{}{}",
            crate::model::BAND_DIV_LABELS[div],
            if len == 16 {
                String::new()
            } else {
                format!(" · {len}/16")
            }
        );
        let summary = format!(
            "Channel {} · {} · {}{}{}",
            bi + 1,
            super::fxfig::filter_short(ti),
            super::fxfig::hz_text(cutoff),
            format_args!(" · {clock}"),
            format_args!(
                "{}{}",
                if on { "" } else { " · filter off" },
                if shut { " · gate shut" } else { "" }
            )
        );
        let dev_active = jbool(dev, "on", true) && jbool(dev, "active", true);
        egui::CollapsingHeader::new(RichText::new(summary).size(11.0).color(pal().text_2))
            .id_salt(("kij_band", di, bi))
            .default_open(false)
            .show(ui, |ui| {
                let Some(band) = dev.get_mut("bands").and_then(|b| b.get_mut(bi)) else {
                    return;
                };
                let mut c = false;
                let mut filter_on = jbool(band, "on", true);
                if ui.checkbox(&mut filter_on, "Filter").changed() {
                    band["on"] = json!(filter_on);
                    c = true;
                }
                if kij_filter_type(ui, band, ("kij_band_type", di, bi)) {
                    c = true;
                }
                let cutoff_def = [180.0, 900.0, 4200.0][bi];
                if kij_slider(ui, band, "cutoff", "Cutoff", 20.0, 20000.0, cutoff_def, true, 0, " Hz") {
                    c = true;
                }
                if kij_slider(ui, band, "res", "Reso", 0.0, 0.95, 0.35, false, 2, "") {
                    c = true;
                }
                if kij_slider(ui, band, "mod", "Sweep", -1.0, 1.0, 0.5, false, 2, "") {
                    c = true;
                }
                if kij_slider(ui, band, "gain", "Level", 0.0, 4.0, 1.6, false, 2, "") {
                    c = true;
                }
                if kij_slider(ui, band, "pan", "Pan", -1.0, 1.0, 0.0, false, 2, "") {
                    c = true;
                }
                if kij_slider(ui, band, "phaser", "Phaser", 0.0, 1.0, 0.0, false, 2, "") {
                    c = true;
                }
                if kij_slider(ui, band, "send", "Delay send", 0.0, 1.0, 0.0, false, 2, "") {
                    c = true;
                }
                if kij_slider(ui, band, "track", "Key", 0.0, 2.0, 0.0, false, 2, "") {
                    c = true;
                }
                let bdiv = band.get("div").and_then(|v| v.as_i64()).unwrap_or(1).clamp(0, 5) as usize;
                ui.horizontal(|ui| {
                    ui.label(RichText::new("Div").size(11.0).color(pal().dim));
                    let mut nd = bdiv;
                    egui::ComboBox::from_id_salt(("kij_band_div", di, bi))
                        .selected_text(crate::model::BAND_DIV_LABELS[bdiv])
                        .width(80.0)
                        .show_ui(ui, |ui| {
                            for (i, label) in crate::model::BAND_DIV_LABELS.iter().enumerate() {
                                if ui.selectable_label(bdiv == i, *label).clicked() {
                                    nd = i;
                                }
                            }
                        });
                    if nd != bdiv {
                        band["div"] = json!(nd);
                        c = true;
                    }
                });
                if kij_int_slider(ui, band, "len", "Length", 1, 16, 16) {
                    c = true;
                }
                if kij_int_slider(ui, band, "shift", "Shift", -16, 16, 0) {
                    c = true;
                }
                if kij_slider(ui, band, "drive", "Drive", 0.0, 1.0, 0.0, false, 2, "") {
                    c = true;
                }
                // This band's own sixteen-step gate strip.
                let held = (manual_now & (1 << bi)) != 0;
                let active = dev_active;
                let blen = jnum(band, "len", 16.0).round().clamp(1.0, 16.0) as u8;
                let mut steps = band
                    .get("steps")
                    .and_then(|v| v.as_u64())
                    .map(|s| (s & 0xffff) as u16)
                    .unwrap_or(0xaaaa);
                if super::fxfig::gate_strip(ui, &mut steps, blen, held, active, pal().accent) {
                    band["steps"] = json!(steps);
                    c = true;
                }
                if kij_slider(ui, band, "depth", "Gate", 0.0, 1.0, 1.0, false, 2, "") {
                    c = true;
                }
                section(ui, "Amp envelope");
                super::fxfig::env_figure(
                    ui,
                    jnum(band, "envA", 0.002),
                    jnum(band, "envD", 0.0),
                    jnum(band, "envR", 0.03),
                    None,
                    pal().accent_2,
                );
                if kij_slider(ui, band, "envA", "Attack", 0.0, 2.0, 0.002, false, 3, " s") {
                    c = true;
                }
                if kij_slider(ui, band, "envD", "Decay", 0.0, 4.0, 0.0, false, 3, " s") {
                    c = true;
                }
                if kij_slider(ui, band, "envR", "Release", 0.0, 4.0, 0.03, false, 3, " s") {
                    c = true;
                }
                section(ui, "Filter envelope");
                let famt = jnum(band, "fenvAmt", 0.0);
                super::fxfig::env_figure(
                    ui,
                    jnum(band, "fenvA", 0.002),
                    jnum(band, "fenvD", 0.25),
                    jnum(band, "fenvR", 0.12),
                    Some(famt),
                    pal().accent,
                );
                if kij_slider(ui, band, "fenvAmt", "Amount", -1.0, 1.0, 0.0, false, 2, "") {
                    c = true;
                }
                if kij_slider(ui, band, "fenvA", "Attack", 0.0, 2.0, 0.002, false, 3, " s") {
                    c = true;
                }
                if kij_slider(ui, band, "fenvD", "Decay", 0.0, 4.0, 0.25, false, 3, " s") {
                    c = true;
                }
                if kij_slider(ui, band, "fenvR", "Release", 0.0, 4.0, 0.12, false, 3, " s") {
                    c = true;
                }
                if c {
                    changed = true;
                }
            });
    }

    // The one sweep that walks all three bands.
    egui::CollapsingHeader::new(RichText::new("Sweep").size(11.0).color(pal().text_2))
        .id_salt(("kij_sweep", di))
        .default_open(false)
        .show(ui, |ui| {
            let mut c = false;
            let ss = dev.get("sweepSync").and_then(|v| v.as_i64()).unwrap_or(3);
            ui.horizontal(|ui| {
                ui.label(RichText::new("Lock to").size(11.0).color(pal().dim));
                if let Some(v) = kij_sync_select(ui, ("kij_sweep_sync", di), ss, true) {
                    dev["sweepSync"] = json!(v);
                    c = true;
                }
            });
            if kij_slider(ui, dev, "rate", "Rate", 0.05, 16.0, 3.2, false, 2, " Hz") {
                c = true;
            }
            if kij_slider(ui, dev, "spread", "Spread", 0.0, 1.0, 0.66, false, 2, "") {
                c = true;
            }
            let wave = dev.get("lfoWave").and_then(|v| v.as_u64()).unwrap_or(0).min(8) as usize;
            let mut nw = wave;
            ui.horizontal(|ui| {
                ui.label(RichText::new("Wave").size(11.0).color(pal().dim));
                egui::ComboBox::from_id_salt(("kij_sweep_wave", di))
                    .selected_text(LFO_WAVES.get(wave).copied().unwrap_or("Sine"))
                    .width(120.0)
                    .show_ui(ui, |ui| {
                        for (i, name) in LFO_WAVES.iter().enumerate() {
                            if ui.selectable_label(wave == i, *name).clicked() {
                                nw = i;
                            }
                        }
                    });
            });
            if nw != wave {
                dev["lfoWave"] = json!(nw);
                c = true;
            }
            changed |= c;
        });

    // The global phaser, the send delay and the output mixer.
    egui::CollapsingHeader::new(RichText::new("Phaser").size(11.0).color(pal().text_2))
        .id_salt(("kij_phaser", di))
        .default_open(false)
        .show(ui, |ui| {
            let mut c = false;
            if kij_slider(ui, dev, "phaserRate", "Rate", 0.02, 12.0, 0.5, true, 2, " Hz") {
                c = true;
            }
            if kij_slider(ui, dev, "phaserFb", "Feedback", 0.0, 0.95, 0.3, false, 2, "") {
                c = true;
            }
            changed |= c;
        });
    egui::CollapsingHeader::new(RichText::new("Delay").size(11.0).color(pal().text_2))
        .id_salt(("kij_delay", di))
        .default_open(false)
        .show(ui, |ui| {
            let mut c = false;
            let ds = dev.get("delaySync").and_then(|v| v.as_i64()).unwrap_or(3);
            ui.horizontal(|ui| {
                ui.label(RichText::new("Sync").size(11.0).color(pal().dim));
                if let Some(v) = kij_sync_select(ui, ("kij_delay_sync", di), ds, true) {
                    dev["delaySync"] = json!(v);
                    c = true;
                }
            });
            if kij_slider(ui, dev, "delayTime", "Time", 0.001, 2.0, 0.25, true, 3, " s") {
                c = true;
            }
            if kij_slider(ui, dev, "delayFeedback", "Feedback", 0.0, 0.95, 0.3, false, 2, "") {
                c = true;
            }
            if kij_slider(ui, dev, "delayPan", "Pan", -1.0, 1.0, 0.0, false, 2, "") {
                c = true;
            }
            changed |= c;
        });
    egui::CollapsingHeader::new(RichText::new("Output").size(11.0).color(pal().text_2))
        .id_salt(("kij_output", di))
        .default_open(false)
        .show(ui, |ui| {
            let mut c = false;
            if kij_slider(ui, dev, "dry", "Dry", 0.0, 1.0, 0.0, false, 2, "") {
                c = true;
            }
            if kij_slider(ui, dev, "dryDuck", "Dry duck", 0.0, 1.0, 0.0, false, 2, "") {
                c = true;
            }
            if kij_slider(ui, dev, "dryPan", "Dry pan", -1.0, 1.0, 0.0, false, 2, "") {
                c = true;
            }
            if kij_slider(ui, dev, "master", "Master", 0.0, 1.0, 1.0, false, 2, "") {
                c = true;
            }
            changed |= c;
        });

    let mut on = jbool(dev, "on", true);
    if ui.checkbox(&mut on, "On").changed() {
        dev["on"] = json!(on);
        changed = true;
    }
    changed
}

impl NativeApp {
    pub(super) fn right_panel(&mut self, ctx: &egui::Context) {
        if self.panels.right_min {
            let count = self.project.instrument_count();
            let dot = if count == 0 {
                pal().dim_2
            } else {
                instrument_color(self.instrument.min(count - 1))
            };
            egui::SidePanel::right("right_rail_min")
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
                        FoldDir::Left,
                        if hovered { c.bright } else { c.dim },
                    );
                    p.circle_filled(egui::pos2(rect.center().x, rect.top() + 34.0), 4.5, dot);
                    paint_stacked_label(
                        p,
                        rect.center().x,
                        rect.top() + 52.0,
                        &tr("Instrument").to_uppercase(),
                        9.0,
                        c.dim_2,
                    );
                    if resp.clicked() {
                        self.panels.right_min = false;
                    }
                    resp.on_hover_text("Restore instrument panel");
                });
            return;
        }
        // The Sampler needs room for the waveform and keyzone map, so its tab
        // gets its own wider side panel; the other tabs keep the slim inspector.
        let sampling = self.inst_tab == InstTab::Sampler && self.project.instrument_count() > 0;
        let panel = if sampling {
            egui::SidePanel::right("sampler_panel")
                .resizable(true)
                .default_width(500.0)
                .min_width(380.0)
                .max_width(540.0)
        } else {
            egui::SidePanel::right("instrument_inspector")
                .resizable(true)
                .default_width(332.0)
                .min_width(300.0)
                .max_width(430.0)
        };
        let mut minimize = false;
        panel
            .frame(Frame::new().fill(pal().bg).inner_margin(Margin::symmetric(10, 10)))
            .show(ctx, |ui| {
                let count = self.project.instrument_count();
                if count == 0 {
                    card(ui, |ui| {
                        ui.horizontal(|ui| {
                            section(ui, "Instrument");
                            ui.with_layout(Layout::right_to_left(Align::Center), |ui| {
                                if fold_button(ui, FoldDir::Right, "Minimize instrument panel")
                                    .clicked()
                                {
                                    minimize = true;
                                }
                            });
                        });
                        empty_state(ui, "No instruments", "Create an oscillator or sampler to start shaping sound.");
                        if primary_btn(ui, "+ New instrument", false).clicked() {
                            self.push_undo();
                            let (idx, track) = self.project.add_instrument("");
                            self.focus_new_instrument(idx, track);
                            self.dirty = true;
                        }
                    });
                    if minimize {
                        self.panels.right_min = true;
                    }
                    return;
                }
                self.clamp_state();
                let idx = self.instrument;
                card(ui, |ui| {
                    ui.horizontal(|ui| {
                        section(ui, "Instrument");
                        ui.with_layout(Layout::right_to_left(Align::Center), |ui| {
                            if fold_button(ui, FoldDir::Right, "Minimize instrument panel")
                                .clicked()
                            {
                                minimize = true;
                            }
                        });
                    });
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
                        let mut pick: Option<usize> = None;
                        egui::ComboBox::from_id_salt("insp_inst_pick")
                            .selected_text(format!("INST {:02X}", idx))
                            .width(86.0)
                            .show_ui(ui, |ui| {
                                for i in 0..count {
                                    let name = self.project.instrument_name(i);
                                    let kind = if self.project.instrument_is_sample(i) {
                                        "SMP"
                                    } else {
                                        "OSC"
                                    };
                                    if ui
                                        .selectable_label(i == idx, format!("{i:02X} · {name} ({kind})"))
                                        .clicked()
                                    {
                                        pick = Some(i);
                                    }
                                }
                            });
                        if let Some(i) = pick {
                            self.instrument = i;
                        }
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
                if minimize {
                    self.panels.right_min = true;
                    return;
                }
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
                        InstTab::Sampler => self.zones_tab(ui),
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
                let scan = super::voicefig::engine_figure(ui, &model);
                if let Some((morph, timbre)) = scan {
                    self.begin_edit_undo(&format!("voice:{idx}:scan"));
                    self.project.set_instrument_model_macro(idx, "morph", morph);
                    self.project.set_instrument_model_macro(idx, "timbre", timbre);
                    model.set_macro("morph", morph);
                    model.set_macro("timbre", timbre);
                    chain_changed = true;
                }
                ui.add_space(4.0);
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
                "This plugin crashed the audio host earlier and stays unloaded until Daruma Rusty restarts. Pick another sound, or reload the project later."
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
                if btn(ui, "+ Filter gate", false)
                    .on_hover_text("Add a kijambiya three-band filter gate (Alligator)")
                    .clicked()
                {
                    self.fx_add("kijambiya");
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
        let bpm = self.project.bpm();
        for di in 0..count {
            let kind = self.project.json["instruments"][idx]["fx"][di]
                .get("kind")
                .and_then(|v| v.as_str())
                .unwrap_or("")
                .to_string();
            let mut changed = false;
            let mut direct_changed = false;
            let prev_dev = if matches!(
                kind.as_str(),
                "filtermangler" | "kijambiya" | "alligator" | "idiamin"
            ) {
                Some(self.project.json["instruments"][idx]["fx"][di].clone())
            } else {
                None
            };
            let mut power_changed = false;
            let mut detach_lissajous = false;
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
                        if kind == "lissajous"
                            && btn(ui, "Pop", false)
                                .on_hover_text("Detach the figure into a window you can resize")
                                .clicked()
                        {
                            detach_lissajous = true;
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
                        if let Some((c, r)) = super::fxfig::filter_pad(
                            ui,
                            ti,
                            jnum(dev, "cutoff", 1800.0),
                            jnum(dev, "res", 0.25),
                            None,
                        ) {
                            dev["cutoff"] = json!(c);
                            dev["res"] = json!(r);
                            changed = true;
                            direct_changed = true;
                        }
                        ui.add_space(3.0);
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
                    "kijambiya" | "alligator" | "idiamin" => {
                        ui.add_space(2.0);
                        if kijambiya_card(ui, dev, di, bpm) {
                            changed = true;
                            direct_changed = true;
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
                        let edits = super::scopes::lissajous_card(ui, dev, scope.as_ref(), di);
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
                            "This plugin crashed the audio host earlier and stays unloaded until Daruma Rusty restarts — remove it, or reload the project later.".to_string()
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
            if detach_lissajous {
                self.open_lissajous_window(idx, di);
            }
            if changed {
                chain_changed = true;
            }
            if direct_changed {
                if let Some(prev) = prev_dev {
                    self.push_fx_undo(idx, di, prev, &format!("fx:{idx}:{di}"));
                }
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
