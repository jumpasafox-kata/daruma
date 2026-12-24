//! PaulStretch settings, serialisation and the live control panel.
//!
//! The schema matches `src/paulstretch.ts` and the HTML `psui.ts` panel: the
//! same defaults, ranges, clamping, curve rules and editable fields. The host
//! runs the spectral engine; this module only stores the settings in a zone or
//! clip, renders the controls and builds the live `"ps"` message.

use crate::i18n::tr;
use crate::theme::*;
use eframe::egui::{
    self, Color32, ComboBox, CornerRadius, DragValue, Frame, Margin, Pos2, RichText, Sense,
    Stroke, StrokeKind, Ui, Vec2,
};
use serde_json::{json, Value};

pub const PS_WINDOWS: [&str; 5] = [
    "Rectangular",
    "Hamming",
    "Hann",
    "Blackman",
    "Blackman-Harris",
];

pub const PS_WINDOW_SIZES: [u32; 10] = [
    64, 128, 256, 512, 1024, 2048, 4096, 8192, 16384, 32768,
];

pub const PS_MODES: [&str; 3] = ["Stretch", "HyperStretch", "Shorten"];

pub const PS_OCTAVE_LABELS: [&str; 6] = [
    "−2 oct", "−1 oct", "0", "+1 oct", "+1½ oct", "+2 oct",
];

pub const PS_BINAURAL_MODES: [&str; 3] = ["Left/Right", "Right/Left", "Symmetric"];

/// Named starting points the Sampler's PaulStretch card offers.
pub const PS_PRESETS: [&str; 5] = [
    "Stretch ×8",
    "Ambient wash",
    "Infinite pad",
    "Metallic choir",
    "Shorten",
];

/// One of the named PaulStretch presets. Every value stays inside the range
/// `from_value` accepts, so a preset round-trips through a project file.
pub fn preset(index: usize) -> PaulStretch {
    let mut ps = PaulStretch::default();
    match index {
        // Ambient wash: a long, wide, gently filtered stretch.
        1 => {
            ps.stretch = 24.0;
            ps.window_size = 8192;
            ps.window = 4;
            ps.spread_on = true;
            ps.spread = 1.0;
            ps.filter_on = true;
            ps.filter.low = 80.0;
            ps.filter.high = 12_000.0;
        }
        // Infinite pad: HyperStretch with tonal preservation.
        2 => {
            ps.mode = 1;
            ps.stretch = 64.0;
            ps.window_size = 16_384;
            ps.window = 4;
            ps.onset = 0.25;
            ps.tonal_on = true;
            ps.tonal.preserve = 0.35;
            ps.tonal.bandwidth = 0.6;
        }
        // Metallic choir: octave stack, a small frequency shift and a lift.
        3 => {
            ps.stretch = 12.0;
            ps.window_size = 4096;
            ps.window = 3;
            ps.octave_on = true;
            ps.octave = [0.0, 0.4, 0.8, 0.4, 0.0, 0.0];
            ps.freq_shift_on = true;
            ps.freq_shift = 12.0;
            ps.comp_on = true;
            ps.comp_power = 1.0;
        }
        // Shorten: play the input faster than it was recorded.
        4 => {
            ps.mode = 2;
            ps.stretch = 0.5;
            ps.window_size = 2048;
            ps.window = 2;
        }
        _ => {}
    }
    ps
}

#[derive(Clone, Debug, PartialEq)]
pub struct PsCurve {
    pub enabled: bool,
    pub smooth: f64,
    pub cosine: bool,
    pub points: Vec<[f64; 2]>,
}

impl PsCurve {
    pub fn flat(fallback_y: f64) -> Self {
        PsCurve {
            enabled: false,
            smooth: 0.0,
            cosine: false,
            points: vec![[0.0, fallback_y], [1.0, fallback_y]],
        }
    }

    pub fn from_value(raw: Option<&Value>, fallback_y: f64) -> Self {
        let mut d = Self::flat(fallback_y);
        let Some(v) = raw.filter(|v| v.is_object()) else {
            return d;
        };
        d.enabled = flag(v.get("enabled"));
        d.smooth = num(v.get("smooth"), 0.0, 1.0, 0.0);
        d.cosine = flag(v.get("cosine"));
        if let Some(arr) = v.get("points").and_then(|p| p.as_array()) {
            let mut pts: Vec<[f64; 2]> = Vec::new();
            for p in arr.iter().take(64) {
                let Some(a) = p.as_array() else {
                    continue;
                };
                if a.len() < 2 {
                    continue;
                }
                let (Some(x), Some(y)) = (js_number(a.first()), js_number(a.get(1))) else {
                    continue;
                };
                if x.is_finite() && y.is_finite() {
                    pts.push([x.clamp(0.0, 1.0), y.clamp(0.0, 1.0)]);
                }
            }
            if !pts.is_empty() {
                d.points = pts;
            }
        }
        d
    }

    pub fn to_value(&self) -> Value {
        json!({
            "enabled": self.enabled,
            "smooth": self.smooth,
            "cosine": self.cosine,
            "points": self.points.iter().map(|p| json!([p[0], p[1]])).collect::<Vec<_>>(),
        })
    }
}

#[derive(Clone, Debug, PartialEq)]
pub struct PsHarmonics {
    pub freq: f64,
    pub bandwidth: f64,
    pub count: i64,
    pub gauss: bool,
}

#[derive(Clone, Debug, PartialEq)]
pub struct PsTonal {
    pub preserve: f64,
    pub bandwidth: f64,
}

#[derive(Clone, Debug, PartialEq)]
pub struct PsFilter {
    pub low: f64,
    pub high: f64,
    pub hdamp: f64,
    pub stop: bool,
}

#[derive(Clone, Debug, PartialEq)]
pub struct PaulStretch {
    pub stretch: f64,
    /// 0 Stretch, 1 HyperStretch, 2 Shorten.
    pub mode: i32,
    pub window_size: u32,
    pub window: i32,
    pub onset: f64,
    pub freeze: bool,
    pub pitch_on: bool,
    pub pitch_cents: f64,
    pub octave_on: bool,
    pub octave: [f64; 6],
    pub freq_shift_on: bool,
    pub freq_shift: f64,
    pub harmonics_on: bool,
    pub harmonics: PsHarmonics,
    pub tonal_on: bool,
    pub tonal: PsTonal,
    pub spread_on: bool,
    pub spread: f64,
    pub filter_on: bool,
    pub filter: PsFilter,
    pub comp_on: bool,
    pub comp_power: f64,
    pub free_filter: PsCurve,
    pub stretch_curve: PsCurve,
    pub binaural_on: bool,
    pub binaural_mode: i32,
    pub binaural_mono: f64,
    pub binaural_hz: f64,
    pub binaural_curve: PsCurve,
}

#[derive(Clone, Copy, Debug)]
pub struct StretchRange {
    pub min: f64,
    pub max: f64,
    pub step: f64,
    pub label: &'static str,
}

pub fn stretch_range(mode: i32) -> StretchRange {
    if mode == 2 {
        StretchRange {
            min: 0.01,
            max: 1.0,
            step: 0.01,
            label: "Input length",
        }
    } else if mode == 1 {
        StretchRange {
            min: 1.0,
            max: 1e18,
            step: 1.0,
            label: "Times longer",
        }
    } else {
        StretchRange {
            min: 1.0,
            max: 10000.0,
            step: 0.1,
            label: "Times longer",
        }
    }
}

impl Default for PaulStretch {
    fn default() -> Self {
        PaulStretch {
            stretch: 8.0,
            mode: 0,
            window_size: 4096,
            window: 2,
            onset: 0.0,
            freeze: false,
            pitch_on: false,
            pitch_cents: 0.0,
            octave_on: false,
            octave: [0.0, 0.0, 1.0, 0.0, 0.0, 0.0],
            freq_shift_on: false,
            freq_shift: 0.0,
            harmonics_on: false,
            harmonics: PsHarmonics {
                freq: 100.0,
                bandwidth: 20.0,
                count: 1,
                gauss: false,
            },
            tonal_on: false,
            tonal: PsTonal {
                preserve: 0.0,
                bandwidth: 0.5,
            },
            spread_on: false,
            spread: 0.5,
            filter_on: false,
            filter: PsFilter {
                low: 20.0,
                high: 20000.0,
                hdamp: 0.0,
                stop: false,
            },
            comp_on: false,
            comp_power: 0.5,
            free_filter: PsCurve::flat(0.5),
            stretch_curve: PsCurve::flat(0.5),
            binaural_on: false,
            binaural_mode: 0,
            binaural_mono: 0.5,
            binaural_hz: 10.0,
            binaural_curve: PsCurve::flat(10.0 / 60.0),
        }
    }
}

impl PaulStretch {
    /// Normalise whatever a project file (or a partial edit) holds into
    /// complete settings, with the same clamps and defaults as the web app.
    pub fn from_value(raw: &Value) -> Self {
        let d = PaulStretch::default();
        if !raw.is_object() {
            return d;
        }
        let v = raw;
        let mut ps = d.clone();
        ps.mode = num(v.get("mode"), 0.0, 2.0, 0.0).round() as i32;
        let range = stretch_range(ps.mode);
        ps.stretch = num(
            v.get("stretch"),
            range.min,
            range.max,
            if ps.mode == 2 { 0.5 } else { 8.0 },
        );
        let ws = num(v.get("windowSize"), 64.0, 32768.0, 4096.0)
            .log2()
            .round()
            .clamp(6.0, 15.0);
        ps.window_size = 2u32.pow(ws as u32);
        ps.window = num(v.get("window"), 0.0, 4.0, 2.0).round() as i32;
        ps.onset = num(v.get("onset"), 0.0, 0.999, 0.0);
        ps.freeze = flag(v.get("freeze"));
        ps.pitch_on = flag(v.get("pitchOn"));
        ps.pitch_cents = num(v.get("pitchCents"), -7200.0, 7200.0, 0.0);
        ps.octave_on = flag(v.get("octaveOn"));
        let oct = v.get("octave").and_then(|x| x.as_array());
        for (i, fallback) in [0.0, 0.0, 1.0, 0.0, 0.0, 0.0].into_iter().enumerate() {
            ps.octave[i] = num(
                oct.and_then(|a| a.get(i)),
                -4.0,
                4.0,
                fallback,
            );
        }
        ps.freq_shift_on = flag(v.get("freqShiftOn"));
        ps.freq_shift = num(v.get("freqShift"), -24000.0, 24000.0, 0.0);
        ps.harmonics_on = flag(v.get("harmonicsOn"));
        if let Some(h) = v.get("harmonics").filter(|h| h.is_object()) {
            ps.harmonics = PsHarmonics {
                freq: num(h.get("freq"), 10.0, 12000.0, 100.0),
                bandwidth: num(h.get("bandwidth"), 0.0, 4800.0, 20.0),
                count: num(h.get("count"), 1.0, 100.0, 1.0).round() as i64,
                gauss: flag(h.get("gauss")),
            };
        }
        ps.tonal_on = flag(v.get("tonalOn"));
        if let Some(t) = v.get("tonal").filter(|t| t.is_object()) {
            ps.tonal = PsTonal {
                preserve: num(t.get("preserve"), -2.0, 2.0, 0.0),
                bandwidth: num(t.get("bandwidth"), 0.0, 2.0, 0.5),
            };
        }
        ps.spread_on = flag(v.get("spreadOn"));
        ps.spread = num(v.get("spread"), 0.0, 2.0, 0.5);
        ps.filter_on = flag(v.get("filterOn"));
        if let Some(f) = v.get("filter").filter(|f| f.is_object()) {
            ps.filter = PsFilter {
                low: num(f.get("low"), 0.0, 24000.0, 20.0),
                high: num(f.get("high"), 0.0, 24000.0, 20000.0),
                hdamp: num(f.get("hdamp"), 0.0, 2.0, 0.0),
                stop: flag(f.get("stop")),
            };
        }
        ps.comp_on = flag(v.get("compOn"));
        ps.comp_power = num(v.get("compPower"), -4.0, 4.0, 0.5);
        ps.free_filter = PsCurve::from_value(v.get("freeFilter"), 0.5);
        ps.stretch_curve = PsCurve::from_value(v.get("stretchCurve"), 0.5);
        ps.binaural_on = flag(v.get("binauralOn"));
        ps.binaural_mode = num(v.get("binauralMode"), 0.0, 2.0, 0.0).round() as i32;
        ps.binaural_mono = num(v.get("binauralMono"), 0.0, 1.0, 0.5);
        ps.binaural_hz = num(v.get("binauralHz"), 0.0, 2000.0, 10.0);
        ps.binaural_curve = PsCurve::from_value(v.get("binauralCurve"), 10.0 / 60.0);
        ps
    }

    pub fn to_value(&self) -> Value {
        json!({
            "stretch": self.stretch,
            "mode": self.mode,
            "windowSize": self.window_size,
            "window": self.window,
            "onset": self.onset,
            "freeze": self.freeze,
            "pitchOn": self.pitch_on,
            "pitchCents": self.pitch_cents,
            "octaveOn": self.octave_on,
            "octave": self.octave.to_vec(),
            "freqShiftOn": self.freq_shift_on,
            "freqShift": self.freq_shift,
            "harmonicsOn": self.harmonics_on,
            "harmonics": {
                "freq": self.harmonics.freq,
                "bandwidth": self.harmonics.bandwidth,
                "count": self.harmonics.count,
                "gauss": self.harmonics.gauss,
            },
            "tonalOn": self.tonal_on,
            "tonal": {
                "preserve": self.tonal.preserve,
                "bandwidth": self.tonal.bandwidth,
            },
            "spreadOn": self.spread_on,
            "spread": self.spread,
            "filterOn": self.filter_on,
            "filter": {
                "low": self.filter.low,
                "high": self.filter.high,
                "hdamp": self.filter.hdamp,
                "stop": self.filter.stop,
            },
            "compOn": self.comp_on,
            "compPower": self.comp_power,
            "freeFilter": self.free_filter.to_value(),
            "stretchCurve": self.stretch_curve.to_value(),
            "binauralOn": self.binaural_on,
            "binauralMode": self.binaural_mode,
            "binauralMono": self.binaural_mono,
            "binauralHz": self.binaural_hz,
            "binauralCurve": self.binaural_curve.to_value(),
        })
    }
}

/// A live PaulStretch edit for one zone or clip. `ps = None` turns the
/// stretcher off for the sounding voices that carry this key.
pub fn live_message(inst: usize, key: &str, ps: Option<&Value>) -> Value {
    json!({
        "t": "ps",
        "inst": inst,
        "key": key,
        "ps": ps.filter(|p| p.is_object()).map(|p| PaulStretch::from_value(p).to_value()),
    })
}

fn js_number(v: Option<&Value>) -> Option<f64> {
    let n = match v? {
        Value::Number(n) => n.as_f64()?,
        Value::String(s) => s.trim().parse::<f64>().ok()?,
        Value::Bool(b) => {
            if *b {
                1.0
            } else {
                0.0
            }
        }
        Value::Null => 0.0,
        _ => return None,
    };
    if n.is_finite() {
        Some(n)
    } else {
        None
    }
}

fn num(v: Option<&Value>, lo: f64, hi: f64, fallback: f64) -> f64 {
    match js_number(v) {
        Some(n) => n.clamp(lo, hi),
        None => fallback,
    }
}

fn flag(v: Option<&Value>) -> bool {
    match v {
        Some(Value::Bool(b)) => *b,
        Some(Value::Number(n)) => n.as_f64().map(|x| x != 0.0).unwrap_or(false),
        Some(Value::String(s)) => !s.is_empty(),
        _ => false,
    }
}

fn sorted_points(points: &[[f64; 2]]) -> Vec<[f64; 2]> {
    let mut pts = points.to_vec();
    pts.sort_by(|a, b| a[0].partial_cmp(&b[0]).unwrap_or(std::cmp::Ordering::Equal));
    pts
}

/// Sample a curve at `x` (0..1). Matches the HTML curve editor.
pub fn curve_at(points: &[[f64; 2]], x: f64, cosine: bool) -> f64 {
    let pts = sorted_points(points);
    if pts.is_empty() {
        return 0.5;
    }
    if pts.len() == 1 {
        return pts[0][1];
    }
    let mut p1 = 0usize;
    let mut p2 = 1usize;
    while x > pts[p2][0] && p2 < pts.len() - 1 {
        p1 = p2;
        p2 += 1;
    }
    let a = pts[p1];
    let b = pts[p2];
    let dx = b[0] - a[0];
    let mut t = if dx > 1e-6 {
        ((x - a[0]) / dx).clamp(0.0, 1.0)
    } else {
        0.0
    };
    if cosine {
        t = (1.0 - (t * std::f64::consts::PI).cos()) * 0.5;
    }
    a[1] * (1.0 - t) + b[1] * t
}

const NO_DRAG: usize = usize::MAX;

// ------------------------------------------------------------------ UI

fn row_label(ui: &mut Ui, text: &str) {
    ui.label(RichText::new(tr(text)).size(10.5).color(pal().dim));
}

fn check_row(ui: &mut Ui, label: &str, value: &mut bool, changed: &mut bool) {
    row_label(ui, label);
    let resp = ui.checkbox(value, "");
    if resp.changed() {
        *changed = true;
    }
    ui.end_row();
}

fn drag_row(
    ui: &mut Ui,
    label: &str,
    value: &mut f64,
    lo: f64,
    hi: f64,
    speed: f64,
    decimals: usize,
    changed: &mut bool,
) {
    row_label(ui, label);
    let resp = ui.add(
        DragValue::new(value)
            .range(lo..=hi)
            .speed(speed)
            .max_decimals(decimals),
    );
    if resp.changed() {
        *changed = true;
    }
    ui.end_row();
}

fn drag_int_row(
    ui: &mut Ui,
    label: &str,
    value: &mut i64,
    lo: i64,
    hi: i64,
    changed: &mut bool,
) {
    row_label(ui, label);
    let resp = ui.add(DragValue::new(value).range(lo..=hi).speed(0.2));
    if resp.changed() {
        *changed = true;
    }
    ui.end_row();
}

fn nearest_point(points: &[[f64; 2]], pos: Pos2, to_px: &impl Fn([f64; 2]) -> Pos2) -> Option<usize> {
    let mut best: Option<(usize, f32)> = None;
    for (i, p) in points.iter().enumerate() {
        let d = to_px(*p).distance(pos);
        if d <= 10.0 && best.map(|(_, bd)| d < bd).unwrap_or(true) {
            best = Some((i, d));
        }
    }
    best.map(|(i, _)| i)
}

fn curve_editor(
    ui: &mut Ui,
    id_salt: impl std::hash::Hash + Clone,
    title: &str,
    curve: &mut PsCurve,
    fallback: [f64; 2],
    hint: &str,
) -> bool {
    let mut changed = false;
    ui.add_space(4.0);
    ui.label(RichText::new(tr(title)).size(11.0).strong().color(pal().text_2));
    ui.horizontal_wrapped(|ui| {
        ui.spacing_mut().item_spacing.x = 5.0;
        let mut on = curve.enabled;
        if ui.checkbox(&mut on, tr("On")).changed() {
            curve.enabled = on;
            changed = true;
        }
        ui.label(RichText::new(tr("Smooth")).size(10.0).color(pal().dim));
        if ui
            .add(
                DragValue::new(&mut curve.smooth)
                    .range(0.0..=1.0)
                    .speed(0.02)
                    .max_decimals(2),
            )
            .changed()
        {
            changed = true;
        }
        let mut interp = if curve.cosine { 1usize } else { 0usize };
        ComboBox::from_id_salt((id_salt.clone(), "interp"))
            .width(82.0)
            .selected_text(tr(if interp == 1 { "Cosine" } else { "Linear" }))
            .show_ui(ui, |ui| {
                if ui.selectable_value(&mut interp, 0, tr("Linear")).changed() {
                    changed = true;
                }
                if ui.selectable_value(&mut interp, 1, tr("Cosine")).changed() {
                    changed = true;
                }
            });
        let cosine = interp == 1;
        if cosine != curve.cosine {
            curve.cosine = cosine;
            changed = true;
        }
        if btn(ui, "Reset", false).clicked() {
            curve.points = vec![[0.0, fallback[0]], [1.0, fallback[1]]];
            changed = true;
        }
    });

    let width = ui.available_width().max(160.0);
    let (rect, response) =
        ui.allocate_exact_size(Vec2::new(width, 66.0), Sense::click_and_drag());
    let pad = 6.0f32;
    let plot = egui::Rect::from_min_max(
        egui::pos2(rect.left() + pad, rect.top() + pad),
        egui::pos2(rect.right() - pad, rect.bottom() - pad),
    );
    let to_px = |p: [f64; 2]| -> Pos2 {
        egui::pos2(
            plot.left() + p[0] as f32 * plot.width(),
            plot.bottom() - p[1] as f32 * plot.height(),
        )
    };
    let from_px = |p: Pos2| -> [f64; 2] {
        let x = if plot.width() > 0.0 {
            ((p.x - plot.left()) / plot.width()).clamp(0.0, 1.0)
        } else {
            0.5
        };
        let y = if plot.height() > 0.0 {
            ((plot.bottom() - p.y) / plot.height()).clamp(0.0, 1.0)
        } else {
            0.5
        };
        [x as f64, y as f64]
    };

    let drag_key = ui.make_persistent_id((id_salt.clone(), "drag"));
    let mut drag_idx: Option<usize> = ui
        .data(|d| d.get_temp::<usize>(drag_key))
        .filter(|i| *i != NO_DRAG);
    let hovered = response.hovered();
    let pointer_pos = ui.input(|i| i.pointer.interact_pos());
    let (pressed, down, released) = ui.input(|i| {
        (
            i.pointer.primary_pressed(),
            i.pointer.primary_down(),
            i.pointer.primary_released(),
        )
    });

    // A double-click on a point removes it; a lone point resets to the
    // fallback pair, as in the HTML editor.
    let double = response.double_clicked();
    if double {
        let pos = response.interact_pointer_pos().or(pointer_pos);
        if let Some(pos) = pos {
            if let Some(near) = nearest_point(&curve.points, pos, &to_px) {
                if curve.points.len() > 1 {
                    curve.points.remove(near);
                } else {
                    curve.points = vec![[0.0, fallback[0]], [1.0, fallback[1]]];
                }
                drag_idx = None;
                changed = true;
            }
        }
    } else {
        if hovered && pressed && drag_idx.is_none() {
            if let Some(pos) = pointer_pos {
                if let Some(near) = nearest_point(&curve.points, pos, &to_px) {
                    drag_idx = Some(near);
                } else if curve.points.len() < 64 {
                    curve.points.push(from_px(pos));
                    drag_idx = Some(curve.points.len() - 1);
                    changed = true;
                }
            }
        }
        if down {
            if let (Some(idx), Some(pos)) = (drag_idx, pointer_pos) {
                if let Some(pt) = curve.points.get_mut(idx) {
                    let next = from_px(pos);
                    if pt[0] != next[0] || pt[1] != next[1] {
                        *pt = next;
                        changed = true;
                    }
                }
            }
        }
    }
    if released && drag_idx.is_some() {
        curve.points = sorted_points(&curve.points);
        drag_idx = None;
    }
    ui.data_mut(|d| {
        d.insert_temp(drag_key, drag_idx.unwrap_or(NO_DRAG));
    });

    {
        let p = ui.painter_at(rect);
        p.rect_filled(rect, CornerRadius::same(6), pal().well);
        p.rect_stroke(
            rect,
            CornerRadius::same(6),
            Stroke::new(1.0_f32, pal().line_soft),
            StrokeKind::Inside,
        );
        let mid_y = plot.bottom() - 0.5 * plot.height();
        p.line_segment(
            [
                egui::pos2(plot.left(), mid_y),
                egui::pos2(plot.right(), mid_y),
            ],
            Stroke::new(1.0_f32, pal().line),
        );
        let pts = sorted_points(&curve.points);
        let mut line: Vec<Pos2> = Vec::with_capacity(41);
        for i in 0..=40 {
            let x = i as f64 / 40.0;
            let y = curve_at(&pts, x, curve.cosine);
            line.push(to_px([x, y]));
        }
        p.add(egui::Shape::line(line, Stroke::new(2.0_f32, pal().cyan)));
        for (i, pt) in curve.points.iter().enumerate() {
            let c = to_px(*pt);
            let active = drag_idx == Some(i);
            p.circle_filled(
                c,
                3.4,
                if active {
                    pal().accent
                } else {
                    Color32::from_rgb(0xff, 0xc1, 0x99)
                },
            );
            p.circle_stroke(c, 3.4, Stroke::new(1.0_f32, Color32::from_rgb(0x16, 0x16, 0x16)));
        }
    }
    if hovered {
        ui.ctx().set_cursor_icon(if drag_idx.is_some() {
            egui::CursorIcon::Grabbing
        } else {
            egui::CursorIcon::Crosshair
        });
    }
    ui.label(RichText::new(tr(hint)).size(9.5).color(pal().dim_2));
    changed
}

/// Draw all PaulStretch controls for one zone or clip. Returns true when any
/// value changed this frame so the caller can save and send the live edit.
pub fn render_controls(
    ui: &mut Ui,
    id_salt: impl std::hash::Hash + Clone,
    ps: &mut PaulStretch,
) -> bool {
    let mut changed = false;
    Frame::new()
        .fill(pal().well)
        .stroke(Stroke::new(1.0_f32, pal().line_soft))
        .corner_radius(7)
        .inner_margin(Margin::same(8))
        .show(ui, |ui| {
            ui.set_width(ui.available_width());

            let old_mode = ps.mode;
            ui.spacing_mut().item_spacing = Vec2::new(6.0, 3.0);
            egui::Grid::new((id_salt.clone(), "basic"))
                .num_columns(2)
                .spacing(Vec2::new(8.0, 4.0))
                .show(ui, |ui| {
                    row_label(ui, "Mode");
                    ComboBox::from_id_salt((id_salt.clone(), "mode"))
                        .width(150.0)
                        .selected_text(tr(PS_MODES[ps.mode.clamp(0, 2) as usize]))
                        .show_ui(ui, |ui| {
                            for (i, name) in PS_MODES.iter().enumerate() {
                                if ui
                                    .selectable_value(&mut ps.mode, i as i32, tr(name))
                                    .changed()
                                {
                                    changed = true;
                                }
                            }
                        });
                    ui.end_row();

                    if ps.mode != old_mode {
                        let r = stretch_range(ps.mode);
                        if ps.stretch < r.min || ps.stretch > r.max {
                            ps.stretch = if ps.mode == 2 { 0.5 } else { 8.0 };
                        }
                    }
                    let range = stretch_range(ps.mode);
                    let decimals = if ps.mode == 2 { 2 } else if ps.mode == 1 { 0 } else { 1 };
                    drag_row(
                        ui,
                        range.label,
                        &mut ps.stretch,
                        range.min,
                        range.max,
                        range.step,
                        decimals,
                        &mut changed,
                    );
                    check_row(ui, "Freeze", &mut ps.freeze, &mut changed);

                    row_label(ui, "FFT size");
                    let size_idx = PS_WINDOW_SIZES
                        .iter()
                        .position(|n| *n == ps.window_size)
                        .unwrap_or(6);
                    let mut pick_size = size_idx;
                    ComboBox::from_id_salt((id_salt.clone(), "fft"))
                        .width(150.0)
                        .selected_text(PS_WINDOW_SIZES[pick_size].to_string())
                        .show_ui(ui, |ui| {
                            for (i, n) in PS_WINDOW_SIZES.iter().enumerate() {
                                if ui
                                    .selectable_value(&mut pick_size, i, n.to_string())
                                    .changed()
                                {
                                    ps.window_size = *n;
                                    changed = true;
                                }
                            }
                        });
                    ui.end_row();

                    row_label(ui, "Window");
                    let mut window = ps.window.clamp(0, 4) as usize;
                    ComboBox::from_id_salt((id_salt.clone(), "window"))
                        .width(150.0)
                        .selected_text(tr(PS_WINDOWS[window]))
                        .show_ui(ui, |ui| {
                            for (i, name) in PS_WINDOWS.iter().enumerate() {
                                if ui
                                    .selectable_value(&mut window, i, tr(name))
                                    .changed()
                                {
                                    ps.window = i as i32;
                                    changed = true;
                                }
                            }
                        });
                    ui.end_row();

                    drag_row(
                        ui,
                        "Onset",
                        &mut ps.onset,
                        0.0,
                        0.999,
                        0.01,
                        3,
                        &mut changed,
                    );
                });

            // ------------------------------------------------ spectral effects
            egui::CollapsingHeader::new(
                RichText::new(tr("Spectral effects")).size(11.5).color(pal().text_2),
            )
            .id_salt((id_salt.clone(), "spectral"))
            .default_open(false)
            .show(ui, |ui| {
                ui.spacing_mut().item_spacing = Vec2::new(6.0, 3.0);
                egui::Grid::new((id_salt.clone(), "spectral_grid"))
                    .num_columns(2)
                    .spacing(Vec2::new(8.0, 4.0))
                    .show(ui, |ui| {
                        check_row(ui, "Pitch shift", &mut ps.pitch_on, &mut changed);
                        drag_row(
                            ui,
                            "Pitch",
                            &mut ps.pitch_cents,
                            -7200.0,
                            7200.0,
                            1.0,
                            0,
                            &mut changed,
                        );
                        check_row(ui, "Octave mixer", &mut ps.octave_on, &mut changed);
                        for (i, name) in PS_OCTAVE_LABELS.iter().enumerate() {
                            let mut value = ps.octave[i];
                            row_label(ui, name);
                            if ui
                                .add(
                                    DragValue::new(&mut value)
                                        .range(-4.0..=4.0)
                                        .speed(0.01)
                                        .max_decimals(2),
                                )
                                .changed()
                            {
                                ps.octave[i] = value;
                                changed = true;
                            }
                            ui.end_row();
                        }
                        check_row(ui, "Frequency shift", &mut ps.freq_shift_on, &mut changed);
                        drag_row(
                            ui,
                            "Shift",
                            &mut ps.freq_shift,
                            -24000.0,
                            24000.0,
                            1.0,
                            0,
                            &mut changed,
                        );
                        check_row(ui, "Harmonics", &mut ps.harmonics_on, &mut changed);
                        drag_row(
                            ui,
                            "Fundamental",
                            &mut ps.harmonics.freq,
                            10.0,
                            12000.0,
                            1.0,
                            0,
                            &mut changed,
                        );
                        drag_row(
                            ui,
                            "Bandwidth",
                            &mut ps.harmonics.bandwidth,
                            0.0,
                            4800.0,
                            1.0,
                            0,
                            &mut changed,
                        );
                        drag_int_row(
                            ui,
                            "Count",
                            &mut ps.harmonics.count,
                            1,
                            100,
                            &mut changed,
                        );
                        check_row(ui, "Gaussian peaks", &mut ps.harmonics.gauss, &mut changed);
                        check_row(ui, "Tonal / noise", &mut ps.tonal_on, &mut changed);
                        drag_row(
                            ui,
                            "Preserve",
                            &mut ps.tonal.preserve,
                            -2.0,
                            2.0,
                            0.01,
                            2,
                            &mut changed,
                        );
                        drag_row(
                            ui,
                            "Bandwidth",
                            &mut ps.tonal.bandwidth,
                            0.0,
                            2.0,
                            0.01,
                            2,
                            &mut changed,
                        );
                        check_row(ui, "Spread", &mut ps.spread_on, &mut changed);
                        drag_row(
                            ui,
                            "Spread",
                            &mut ps.spread,
                            0.0,
                            2.0,
                            0.01,
                            2,
                            &mut changed,
                        );
                        check_row(ui, "Filter", &mut ps.filter_on, &mut changed);
                        drag_row(
                            ui,
                            "Low",
                            &mut ps.filter.low,
                            0.0,
                            24000.0,
                            1.0,
                            0,
                            &mut changed,
                        );
                        drag_row(
                            ui,
                            "High",
                            &mut ps.filter.high,
                            0.0,
                            24000.0,
                            1.0,
                            0,
                            &mut changed,
                        );
                        drag_row(
                            ui,
                            "High damp",
                            &mut ps.filter.hdamp,
                            0.0,
                            2.0,
                            0.01,
                            2,
                            &mut changed,
                        );
                        check_row(ui, "Stop band", &mut ps.filter.stop, &mut changed);
                        check_row(ui, "Compressor", &mut ps.comp_on, &mut changed);
                        drag_row(
                            ui,
                            "Power",
                            &mut ps.comp_power,
                            -4.0,
                            4.0,
                            0.01,
                            2,
                            &mut changed,
                        );
                    });
            });

            // -------------------------------------------------- free envelopes
            egui::CollapsingHeader::new(
                RichText::new(tr("Free envelopes")).size(11.5).color(pal().text_2),
            )
            .id_salt((id_salt.clone(), "envelopes"))
            .default_open(false)
            .show(ui, |ui| {
                if curve_editor(
                    ui,
                    (id_salt.clone(), "stretch_curve"),
                    "Stretch multiplier",
                    &mut ps.stretch_curve,
                    [0.5, 0.5],
                    "x: input position · y: 0.5 = ×1, 0 = ×0.25, 1 = ×4",
                ) {
                    changed = true;
                }
                if curve_editor(
                    ui,
                    (id_salt.clone(), "free_filter"),
                    "Free filter",
                    &mut ps.free_filter,
                    [0.5, 0.5],
                    "x: log frequency 20 Hz–Nyquist · y: 0.5 = 0 dB, edges ±36 dB",
                ) {
                    changed = true;
                }
            });

            // -------------------------------------------------- binaural beats
            egui::CollapsingHeader::new(
                RichText::new(tr("Binaural beats")).size(11.5).color(pal().text_2),
            )
            .id_salt((id_salt.clone(), "binaural"))
            .default_open(false)
            .show(ui, |ui| {
                ui.spacing_mut().item_spacing = Vec2::new(6.0, 3.0);
                egui::Grid::new((id_salt.clone(), "binaural_grid"))
                    .num_columns(2)
                    .spacing(Vec2::new(8.0, 4.0))
                    .show(ui, |ui| {
                        check_row(ui, "Binaural beats", &mut ps.binaural_on, &mut changed);
                        row_label(ui, "Stereo mode");
                        let mut mode = ps.binaural_mode.clamp(0, 2) as usize;
                        ComboBox::from_id_salt((id_salt.clone(), "binaural_mode"))
                            .width(150.0)
                            .selected_text(tr(PS_BINAURAL_MODES[mode]))
                            .show_ui(ui, |ui| {
                                for (i, name) in PS_BINAURAL_MODES.iter().enumerate() {
                                    if ui
                                        .selectable_value(&mut mode, i, tr(name))
                                        .changed()
                                    {
                                        ps.binaural_mode = i as i32;
                                        changed = true;
                                    }
                                }
                            });
                        ui.end_row();
                        drag_row(
                            ui,
                            "Mono mix",
                            &mut ps.binaural_mono,
                            0.0,
                            1.0,
                            0.01,
                            2,
                            &mut changed,
                        );
                        drag_row(
                            ui,
                            "Beats",
                            &mut ps.binaural_hz,
                            0.0,
                            2000.0,
                            0.1,
                            1,
                            &mut changed,
                        );
                    });
                if curve_editor(
                    ui,
                    (id_salt.clone(), "binaural_curve"),
                    "Beat frequency curve",
                    &mut ps.binaural_curve,
                    [10.0 / 60.0, 10.0 / 60.0],
                    "x: input position · y: 0–60 Hz",
                ) {
                    changed = true;
                }
            });
        });
    changed
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn defaults_match_the_html_panel() {
        let ps = PaulStretch::default();
        assert_eq!(ps.stretch, 8.0);
        assert_eq!(ps.mode, 0);
        assert_eq!(ps.window_size, 4096);
        assert_eq!(ps.window, 2);
        assert_eq!(ps.onset, 0.0);
        assert_eq!(ps.octave, [0.0, 0.0, 1.0, 0.0, 0.0, 0.0]);
        assert_eq!(ps.harmonics.count, 1);
        assert_eq!(ps.filter.low, 20.0);
        assert_eq!(ps.filter.high, 20000.0);
        assert_eq!(ps.free_filter.points, vec![[0.0, 0.5], [1.0, 0.5]]);
        assert_eq!(ps.binaural_hz, 10.0);
        assert!((ps.binaural_curve.points[0][1] - 10.0 / 60.0).abs() < 1e-12);
    }

    #[test]
    fn normalise_clamps_ranges_and_rounds_discrete_fields() {
        let raw = json!({
            "mode": 2,
            "stretch": 5,
            "windowSize": 3000,
            "window": 9,
            "onset": 5,
            "pitchCents": 99999,
            "octave": [9, -9, 0.25],
            "harmonics": { "freq": 1, "bandwidth": 99999, "count": 4.6, "gauss": true },
            "tonal": { "preserve": -9, "bandwidth": 9 },
            "filter": { "low": -20, "high": 99999, "hdamp": 9, "stop": true },
            "compPower": -99,
            "binauralMode": 2.4,
            "binauralMono": 2,
            "binauralHz": 99999,
            "freeFilter": { "enabled": true, "smooth": 2, "cosine": true, "points": [[-1, 2], [0.5, "0.25"]] },
        });
        let ps = PaulStretch::from_value(&raw);
        assert_eq!(ps.mode, 2);
        // Shorten mode caps an out-of-range stretch at 1.0.
        assert_eq!(ps.stretch, 1.0);
        // 3000 clamps to 4096 by log2 rounding (log2(3000)=11.55 -> 12).
        assert_eq!(ps.window_size, 4096);
        assert_eq!(ps.window, 4);
        assert_eq!(ps.onset, 0.999);
        assert_eq!(ps.pitch_cents, 7200.0);
        assert_eq!(ps.octave, [4.0, -4.0, 0.25, 0.0, 0.0, 0.0]);
        assert_eq!(ps.harmonics.freq, 10.0);
        assert_eq!(ps.harmonics.bandwidth, 4800.0);
        assert_eq!(ps.harmonics.count, 5);
        assert!(ps.harmonics.gauss);
        assert_eq!(ps.tonal.preserve, -2.0);
        assert_eq!(ps.tonal.bandwidth, 2.0);
        assert_eq!(ps.filter.low, 0.0);
        assert_eq!(ps.filter.high, 24000.0);
        assert_eq!(ps.filter.hdamp, 2.0);
        assert!(ps.filter.stop);
        assert_eq!(ps.comp_power, -4.0);
        assert_eq!(ps.binaural_mode, 2);
        assert_eq!(ps.binaural_mono, 1.0);
        assert_eq!(ps.binaural_hz, 2000.0);
        assert!(ps.free_filter.enabled);
        assert_eq!(ps.free_filter.smooth, 1.0);
        assert_eq!(ps.free_filter.points, vec![[0.0, 1.0], [0.5, 0.25]]);
    }

    #[test]
    fn bad_curve_falls_back_to_flat_default() {
        let c = PsCurve::from_value(Some(&json!({"points": []})), 0.25);
        assert_eq!(c.points, vec![[0.0, 0.25], [1.0, 0.25]]);
        let c = PsCurve::from_value(Some(&json!({"points": [["x", 1], [0.5, 2]]})), 0.25);
        assert_eq!(c.points, vec![[0.5, 1.0]]);
    }

    #[test]
    fn value_round_trip_preserves_every_field() {
        let mut ps = PaulStretch::default();
        ps.mode = 1;
        ps.stretch = 1234.5;
        ps.pitch_on = true;
        ps.pitch_cents = -300.0;
        ps.harmonics_on = true;
        ps.harmonics.gauss = true;
        ps.free_filter = PsCurve {
            enabled: true,
            smooth: 0.25,
            cosine: true,
            points: vec![[0.0, 0.2], [0.4, 0.8], [1.0, 0.3]],
        };
        ps.binaural_on = true;
        ps.binaural_mode = 2;
        ps.binaural_curve.enabled = true;
        let v = ps.to_value();
        for key in [
            "stretch",
            "mode",
            "windowSize",
            "window",
            "onset",
            "freeze",
            "pitchOn",
            "pitchCents",
            "octaveOn",
            "octave",
            "freqShiftOn",
            "freqShift",
            "harmonicsOn",
            "harmonics",
            "tonalOn",
            "tonal",
            "spreadOn",
            "spread",
            "filterOn",
            "filter",
            "compOn",
            "compPower",
            "freeFilter",
            "stretchCurve",
            "binauralOn",
            "binauralMode",
            "binauralMono",
            "binauralHz",
            "binauralCurve",
        ] {
            assert!(v.get(key).is_some(), "missing {key}");
        }
        assert_eq!(PaulStretch::from_value(&v), ps);
    }

    #[test]
    fn curve_sampling_matches_the_html_editor() {
        let pts = [[0.0, 0.0], [0.5, 1.0], [1.0, 0.0]];
        assert!((curve_at(&pts, 0.25, false) - 0.5).abs() < 1e-9);
        assert!((curve_at(&pts, 0.75, false) - 0.5).abs() < 1e-9);
        let cosine = curve_at(&pts, 0.25, true);
        let expected = (1.0 - (0.5 * std::f64::consts::PI).cos()) * 0.5;
        assert!((cosine - expected).abs() < 1e-9);
        assert_eq!(curve_at(&[], 0.5, false), 0.5);
        assert_eq!(curve_at(&[[0.3, 0.7]], 0.5, false), 0.7);
    }

    #[test]
    fn live_message_carries_the_zone_or_clip_key() {
        let ps = PaulStretch::default().to_value();
        let msg = live_message(3, "zone:1", Some(&ps));
        assert_eq!(msg["t"], "ps");
        assert_eq!(msg["inst"], 3);
        assert_eq!(msg["key"], "zone:1");
        assert_eq!(msg["ps"]["stretch"], 8.0);
        assert!(msg["ps"].get("harmonics").is_some());

        let off = live_message(0, "clip:2", None);
        assert_eq!(off["t"], "ps");
        assert_eq!(off["key"], "clip:2");
        assert!(off["ps"].is_null());

        let partial = json!({ "stretch": 999999 });
        let msg = live_message(1, "zone:0", Some(&partial));
        // Clamped to mode 0's maximum and filled with the remaining defaults.
        assert_eq!(msg["ps"]["stretch"], 10000.0);
        assert_eq!(msg["ps"]["windowSize"], 4096);
    }

    #[test]
    fn presets_round_trip_through_project_files() {
        for i in 0..PS_PRESETS.len() {
            let ps = preset(i);
            assert_eq!(PaulStretch::from_value(&ps.to_value()), ps);
        }
        assert_eq!(preset(0).stretch, 8.0);
        assert_eq!(preset(2).mode, 1);
        assert_eq!(preset(4).mode, 2);
        assert_eq!(PS_PRESETS.len(), 5);
    }

    #[test]
    fn stretch_ranges_follow_the_three_modes() {
        let stretch = stretch_range(0);
        assert_eq!((stretch.min, stretch.max, stretch.label), (1.0, 10000.0, "Times longer"));
        let hyper = stretch_range(1);
        assert_eq!((hyper.min, hyper.max), (1.0, 1e18));
        let shorten = stretch_range(2);
        assert_eq!((shorten.min, shorten.max, shorten.label), (0.01, 1.0, "Input length"));
        let ps = PaulStretch::from_value(&json!({ "mode": 1, "stretch": 1e18 }));
        assert_eq!(ps.stretch, 1e18);
        let ps = PaulStretch::from_value(&json!({ "stretch": 0.01 }));
        // Mode 0 has a minimum of 1, so a short stretch clamps up to 1.
        assert_eq!(ps.stretch, 1.0);
    }
}
