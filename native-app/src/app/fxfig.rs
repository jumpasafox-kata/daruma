//! Figures and small controls for the FX cards, ported from `src/fx.ts` and
//! `src/main.ts`: the Philtermangler's response pad, the kijambiya's sweep
//! figure, its sixteen-step gate strips and its small envelope pictures.

use super::*;
use crate::automation::{cutoff_of, cutoff_value, res_of, res_value};
use egui::{pos2, Align2, Color32, CornerRadius, Pos2, Rect, Sense, Stroke, StrokeKind, Vec2};

const PAD_MIN_HZ: f64 = 30.0;
const PAD_MAX_HZ: f64 = 20000.0;

/// The filter pad's short type name, as `bandShort` in `src/main.ts` spells it.
const SHORT_NAMES: [&str; 9] = [
    "LP", "BP", "HP", "notch", "peak", "comb +", "comb −", "ladder LP", "ladder HP",
];

/// The pad's short type name for a `FILTER_TYPES` index.
pub(crate) fn filter_short(kind: usize) -> &'static str {
    SHORT_NAMES[kind.min(8)]
}

/// `hzText` from `src/main.ts`: two decimals of kHz below 9.9 kHz, one above.
pub(crate) fn hz_text(hz: f64) -> String {
    if hz >= 1000.0 {
        let digits = if hz >= 9900.0 { 1 } else { 2 };
        format!("{:.*} kHz", digits, hz / 1000.0)
    } else {
        format!("{:.0} Hz", hz.round())
    }
}

/// Linear magnitude of one filter at `hz`, ported one-for-one from
/// `filterMagnitude` in `src/fx.ts`. The pad takes `20 log10` of it.
pub(crate) fn filter_magnitude(kind: usize, cutoff: f64, res: f64, hz: f64) -> f64 {
    let r = hz.max(1e-4) / cutoff.max(20.0);
    let level = res.clamp(0.0, 0.97);
    // Comb + / −: teeth at multiples of the corner, feedback sets the gaps.
    if kind == 5 || kind == 6 {
        let g = level;
        let cycle = (2.0 * std::f64::consts::PI * r).cos();
        let sign = if kind == 5 { -2.0 * g } else { 2.0 * g };
        return 1.0 / (1.0 + g * g + sign * cycle).sqrt();
    }
    // Ladder low / high: four poles, 24 dB an octave, resonance lifts the corner.
    if kind == 7 || kind == 8 {
        let r2 = r * r;
        let r4 = r2 * r2;
        let bump = 1.0
            + level * 8.0 * (-((r.max(1e-6)).log2().powi(2)) / 0.08).exp();
        let den = (1.0 + r4 * r4).sqrt();
        let den = if den == 0.0 { 1e-6 } else { den };
        return if kind == 8 { r4 } else { 1.0 } * bump / den;
    }
    let q = 0.6 + level * 18.0;
    let a = 1.0 - r * r;
    let b = r / q;
    let den = (a * a + b * b).sqrt();
    let den = if den == 0.0 { 1e-6 } else { den };
    match kind {
        2 => (r * r) / den,               // highpass
        1 => b / den,                     // bandpass
        3 => a.abs() / den,               // notch
        4 => 1.0 + b / den,               // peak
        _ => 1.0 / den,                   // lowpass
    }
}

/// The Philtermangler's XY pad: cutoff across, log as the lanes are;
/// resonance up. Dragging inside returns the new `(cutoff, res)`.
/// `band_hz` optionally shades a kijambiya band's reach on the same axes.
pub(crate) fn filter_pad(
    ui: &mut egui::Ui,
    kind: usize,
    cutoff: f64,
    res: f64,
    band_hz: Option<(f64, f64)>,
) -> Option<(f64, f64)> {
    let w = ui.available_width().max(120.0);
    let (rect, resp) = ui.allocate_exact_size(Vec2::new(w, 168.0), Sense::click_and_drag());
    let kind = kind.min(8);
    let mut out: Option<(f64, f64)> = None;
    if let Some(p) = resp.interact_pointer_pos() {
        if resp.clicked() || resp.dragged() {
            let x = ((p.x - rect.left()) / rect.width().max(1.0)).clamp(0.0, 1.0) as f64;
            let y = (1.0 - (p.y - rect.top()) / rect.height().max(1.0)).clamp(0.0, 1.0) as f64;
            out = Some((cutoff_of(x), res_of(y)));
        }
    }
    if resp.hovered() || resp.dragged() {
        ui.ctx().set_cursor_icon(if resp.dragged() {
            egui::CursorIcon::Grabbing
        } else {
            egui::CursorIcon::Grab
        });
    }
    let resp = resp.on_hover_text(
        "Drag: cutoff across, resonance up. Both axes are automation targets (lane: Filter cut / Filter res).",
    );

    let c = pal();
    let p = ui.painter().with_clip_rect(rect);
    p.rect_filled(rect, CornerRadius::same(5), c.input_bg);
    p.rect_stroke(
        rect,
        CornerRadius::same(5),
        Stroke::new(1.0_f32, c.line),
        StrokeKind::Inside,
    );

    let px_of = |hz: f64| -> f32 {
        rect.left() + cutoff_value(hz) as f32 * rect.width()
    };
    let y_of_db = |db: f64| -> f32 {
        let t = ((db.clamp(-33.0, 27.0) + 33.0) / 60.0) as f32;
        rect.bottom() - t * rect.height()
    };
    // The cutoff axis is log, so one gridline per decade; the gain axis has
    // quarter lines with nothing at zero: the curve is its own reference.
    for f in [100.0, 1000.0, 10000.0] {
        let x = px_of(f);
        p.line_segment(
            [pos2(x, rect.top()), pos2(x, rect.bottom())],
            Stroke::new(1.0_f32, with_alpha(c.line, 170)),
        );
    }
    for q in [0.25_f32, 0.5, 0.75] {
        let y = rect.top() + q * rect.height();
        p.line_segment(
            [pos2(rect.left(), y), pos2(rect.right(), y)],
            Stroke::new(1.0_f32, with_alpha(c.line, 170)),
        );
    }
    for (hz, label) in [(100.0, "100"), (1000.0, "1k"), (10000.0, "10k")] {
        let x = px_of(hz);
        p.text(
            pos2(x + 3.0, rect.bottom() - 3.0),
            Align2::LEFT_BOTTOM,
            label,
            mono(8.0),
            c.dim_3,
        );
    }

    // A kijambiya band's reach, if the pad is showing one band.
    if let Some((lo, hi)) = band_hz {
        let x0 = px_of(lo);
        let x1 = px_of(hi).max(x0 + 2.0);
        let r = Rect::from_min_max(pos2(x0, rect.top() + 1.0), pos2(x1, rect.bottom() - 1.0));
        p.rect_filled(r, CornerRadius::ZERO, with_alpha(c.accent, 13));
        for x in [x0, x1] {
            p.line_segment(
                [pos2(x, rect.top()), pos2(x, rect.bottom())],
                Stroke::new(1.0_f32, with_alpha(c.accent, 110)),
            );
        }
    }

    // The response, −33 dB at the floor and +27 dB at the top.
    let steps = ((rect.width().round() as usize).max(48)).min(360);
    let mut pts: Vec<Pos2> = Vec::with_capacity(steps + 1);
    for i in 0..=steps {
        let f = i as f64 / steps as f64;
        let hz = PAD_MIN_HZ * (PAD_MAX_HZ / PAD_MIN_HZ).powf(f);
        let mag = filter_magnitude(kind, cutoff, res, hz);
        let db = 20.0 * mag.max(1e-6).log10();
        pts.push(pos2(rect.left() + f as f32 * rect.width(), y_of_db(db)));
    }
    let mut poly = Vec::with_capacity(pts.len() + 2);
    poly.push(pos2(rect.left(), rect.bottom()));
    poly.extend_from_slice(&pts);
    poly.push(pos2(rect.right(), rect.bottom()));
    p.add(egui::Shape::Path(egui::epaint::PathShape {
        points: poly,
        closed: true,
        fill: with_alpha(c.accent, 48),
        stroke: Stroke::NONE.into(),
    }));
    p.add(egui::Shape::line(pts, Stroke::new(1.5_f32, with_alpha(c.accent, 235))));

    // The handle: a ring at (cutoff, res) with a dashed crosshair behind it.
    let hx = rect.left() + (cutoff_value(cutoff) as f32 * rect.width()).clamp(7.0, rect.width() - 7.0);
    let hy = rect.top() + ((1.0 - res_value(res) as f32) * rect.height()).clamp(7.0, rect.height() - 7.0);
    let cpos = pos2(hx, hy);
    let dash = |a: Pos2, b: Pos2| {
        let len = (b - a).length();
        if len <= 0.0 {
            return;
        }
        let dir = (b - a) / len;
        let mut d = 0.0;
        while d < len {
            let e = (d + 3.0).min(len);
            p.line_segment([a + dir * d, a + dir * e], Stroke::new(1.0_f32, with_alpha(c.accent, 102)));
            d += 7.0;
        }
    };
    dash(pos2(hx, rect.top()), pos2(hx, rect.bottom()));
    dash(pos2(rect.left(), hy), pos2(rect.right(), hy));
    p.circle_filled(cpos, 6.5, c.input_bg);
    p.circle_stroke(cpos, 6.5, Stroke::new(2.0_f32, c.accent));

    // Readout: the type's short name, its corner in Hz and the resonance.
    let read = format!(
        "{}  {}  res {:.2}",
        SHORT_NAMES[kind],
        hz_text(cutoff),
        res.clamp(0.0, 0.97)
    );
    p.text(
        pos2(rect.left() + 8.0, rect.top() + 6.0),
        Align2::LEFT_TOP,
        read,
        mono(9.5),
        c.accent,
    );
    let _ = resp;
    out
}

/* ------------------------------------------------------------- kijambiya */

/// One of the nine sweep shapes at phase `p`, −1..1: `waveAt` from
/// `src/graphs.ts`, with the same `WAVE_SHAPES` order as `LFO_WAVES`.
pub(crate) fn sweep_wave_at(shape: usize, p: f32) -> f32 {
    let ph = p - p.floor();
    match shape.min(8) {
        1 => 1.0 - 4.0 * (ph - 0.5).abs(),
        2 => ph * 2.0 - 1.0,
        3 => 1.0 - ph * 2.0,
        4 => {
            if ph < 0.5 {
                1.0
            } else {
                -1.0
            }
        }
        5 => {
            let n = p.floor();
            let x = (n * 127.1 + 311.7).sin() * 43758.5453;
            (x - x.floor()) * 2.0 - 1.0
        }
        6 => {
            let n = (ph * 16.0).floor();
            let x = (n * 37.719 + 19.19).sin() * 17351.31;
            (x - x.floor()) * 2.0 - 1.0
        }
        7 => (ph * 8.0).floor() / 7.0 * 2.0 - 1.0,
        8 => {
            if ph < 0.12 {
                1.0
            } else {
                -1.0
            }
        }
        _ => (ph * std::f32::consts::TAU).sin(),
    }
}

/// The kijambiya's sweep figure: the three bands on one sweep, each offset by
/// SPREAD and drawn at its own sweep depth, with a lamp at each band's place.
/// Dragging sideways sets SPREAD and returns the new value.
pub(crate) fn sweep_figure(
    ui: &mut egui::Ui,
    shape: usize,
    phase: f32,
    spread: f64,
    depths: [f64; 3],
    rate_label: &str,
) -> Option<f64> {
    let w = ui.available_width().max(120.0);
    let (rect, resp) = ui.allocate_exact_size(Vec2::new(w, 112.0), Sense::click_and_drag());
    let mut out: Option<f64> = None;
    if let Some(p) = resp.interact_pointer_pos() {
        if resp.clicked() || resp.dragged() {
            let f = ((p.x - rect.left()) / rect.width().max(1.0)).clamp(0.0, 1.0) as f64;
            if (f - spread).abs() > 0.001 {
                out = Some(f);
            }
        }
    }
    if resp.hovered() || resp.dragged() {
        ui.ctx().set_cursor_icon(if resp.dragged() {
            egui::CursorIcon::Grabbing
        } else {
            egui::CursorIcon::Grab
        });
    }
    let resp = resp.on_hover_text("the three bands on one sweep · drag sideways for their spread");

    let c = pal();
    let p = ui.painter().with_clip_rect(rect);
    p.rect_filled(rect, CornerRadius::same(5), with_alpha(c.well, 200));
    p.rect_stroke(
        rect,
        CornerRadius::same(5),
        Stroke::new(1.0_f32, c.line),
        StrokeKind::Inside,
    );
    let plot = Rect::from_min_max(
        pos2(rect.left() + 2.0, rect.top() + 22.0),
        pos2(rect.right() - 2.0, rect.bottom() - 22.0),
    );
    let mid = plot.center().y;
    p.line_segment(
        [pos2(plot.left(), mid), pos2(plot.right(), mid)],
        Stroke::new(1.0_f32, with_alpha(c.line, 216)),
    );
    let cycles = 2.2_f32;
    let base_colors = [c.accent, mix(c.accent, c.accent_2, 0.5), c.accent_2];
    for i in 0..3 {
        let color = base_colors[i];
        let amp = (plot.height() / 2.0 - 4.0) * (depths[i] as f32).clamp(-1.0, 1.0);
        let offset = i as f32 * spread as f32 / 3.0;
        let mut pts = Vec::with_capacity(101);
        for k in 0..=100 {
            let x = k as f32 / 100.0;
            let ph = x * cycles + phase + offset;
            let y = mid - sweep_wave_at(shape, ph) * amp;
            pts.push(pos2(plot.left() + x * plot.width(), y));
        }
        let alpha = ((0.45 + 0.25 * (2 - i) as f32).min(1.0) * 255.0) as u8;
        p.add(egui::Shape::line(pts, Stroke::new(1.6_f32, with_alpha(color, alpha))));
        // The band's lamp where its sweep is now.
        let head = phase + offset;
        let hx = (head.rem_euclid(1.0)) * plot.width() + plot.left();
        let hy = mid - sweep_wave_at(shape, head) * amp;
        p.circle_filled(pos2(hx, hy), 2.4, color);
    }
    let spread_text = if spread <= 0.0001 {
        "together".to_string()
    } else {
        format!("{}°", (spread * 120.0).round() as i64)
    };
    p.text(
        pos2(rect.left() + 8.0, rect.bottom() - 5.0),
        Align2::LEFT_BOTTOM,
        format!("SPREAD {spread_text}"),
        mono(8.5),
        c.dim_2,
    );
    p.text(
        pos2(rect.right() - 8.0, rect.bottom() - 5.0),
        Align2::RIGHT_BOTTOM,
        format!("RATE {rate_label}"),
        mono(8.5),
        c.dim_2,
    );
    let _ = resp;
    out
}

/// A sixteen-step gate strip. Click or drag across the cells to open or close
/// them: a press on a shut step opens it and drags paint it open, a press on
/// an open step closes it and drags paint it closed. The pattern is changed in
/// place and `true` is returned when a bit moved.
pub(crate) fn gate_strip(
    ui: &mut egui::Ui,
    steps: &mut u16,
    len: u8,
    held: bool,
    active: bool,
    accent: Color32,
) -> bool {
    let w = ui.available_width().max(80.0);
    let (rect, resp) = ui.allocate_exact_size(Vec2::new(w, 22.0), Sense::click_and_drag());
    let id = resp.id.with("gate_drag");
    let mut changed = false;
    let step_at = |p: Pos2| -> Option<usize> {
        if p.x < rect.left() || p.x > rect.right() || p.y < rect.top() - 3.0 || p.y > rect.bottom() + 3.0 {
            None
        } else {
            let t = ((p.x - rect.left()) / rect.width().max(1.0)).clamp(0.0, 0.9999);
            Some((t * 16.0).floor() as usize)
        }
    };
    let mut drag_on: Option<bool> = ui.memory(|m| m.data.get_temp::<Option<bool>>(id).flatten());
    let down = resp.is_pointer_button_down_on() && !held;
    if down {
        if let Some(p) = resp.interact_pointer_pos() {
            if let Some(step) = step_at(p) {
                let want = drag_on.unwrap_or_else(|| (*steps >> step) & 1 == 0);
                drag_on = Some(want);
                let bit = 1u16 << step;
                let now = (*steps >> step) & 1 == 1;
                if now != want {
                    if want {
                        *steps |= bit;
                    } else {
                        *steps &= !bit;
                    }
                    changed = true;
                }
            }
        }
    } else {
        drag_on = None;
    }
    ui.memory_mut(|m| m.data.insert_temp(id, drag_on));
    if resp.hovered() {
        ui.ctx().set_cursor_icon(egui::CursorIcon::PointingHand);
    }
    let resp = resp.on_hover_text(
        "Click or drag across the sixteen steps: lit is open, dark is closed. Held means the gate stays open.",
    );

    let c = pal();
    let p = ui.painter().with_clip_rect(rect);
    p.rect_filled(rect, CornerRadius::same(1), c.input_bg);
    let gap = 2.0;
    let cw = ((rect.width() - gap * 15.0) / 16.0).max(2.0);
    let bits = if held { 0xffff } else { *steps };
    let lit = |a: u8| -> u8 {
        if active {
            a
        } else {
            (a as u16 / 2) as u8
        }
    };
    for i in 0..16 {
        let x = rect.left() + i as f32 * (cw + gap);
        let open = (bits >> i) & 1 == 1;
        let beyond = i >= len.clamp(1, 16) as usize;
        let fill = if open {
            with_alpha(accent, lit(if i % 4 == 0 { 255 } else { 158 }))
        } else {
            with_alpha(c.well, if beyond { 90 } else { 255 })
        };
        let r = Rect::from_min_size(pos2(x, rect.top() + 1.0), Vec2::new(cw, rect.height() - 2.0));
        p.rect_filled(r, CornerRadius::ZERO, fill);
        if !open {
            p.rect_stroke(
                r,
                CornerRadius::ZERO,
                Stroke::new(1.0_f32, with_alpha(c.line, if beyond { 70 } else { 160 })),
                StrokeKind::Inside,
            );
        }
        if i % 4 == 0 {
            p.rect_filled(
                Rect::from_min_size(pos2(x, rect.bottom() - 2.0), Vec2::new(cw, 1.0)),
                CornerRadius::ZERO,
                with_alpha(accent, if open { 140 } else { 128 }),
            );
        }
    }
    let _ = resp;
    changed
}

/// A small amplitude or filter envelope picture: attack up, decay down to the
/// hold level, and release back to rest. A filter envelope is drawn around the
/// centre line so a negative amount dips below it.
pub(crate) fn env_figure(ui: &mut egui::Ui, a: f64, d: f64, r: f64, amt: Option<f64>, color: Color32) {
    let w = ui.available_width().max(60.0);
    let (rect, _resp) = ui.allocate_exact_size(Vec2::new(w, 34.0), Sense::hover());
    let c = pal();
    let p = ui.painter().with_clip_rect(rect);
    p.rect_filled(rect, CornerRadius::same(3), c.input_bg);
    let hh = rect.height() - 8.0;
    let x_of = |t: f64| -> f32 { rect.left() + 4.0 + (t.clamp(0.0, 1.0) as f32) * (rect.width() - 8.0) };
    // Screen y grows down: a positive filter amount lifts the curve above the
    // centre line, a negative one dips it below.
    let (mid, sign, hold) = match amt {
        Some(m) => (rect.center().y, if m < 0.0 { 1.0 } else { -1.0 }, m.abs().clamp(0.0, 1.0)),
        None => (rect.bottom() - 4.0, -1.0, 1.0),
    };
    let y_at = |v: f32| -> f32 { mid + sign * v * hh };
    let a = a.max(0.004);
    let hold_d = if d <= 0.0015 { true } else { false };
    let span = (a + d + r + 0.12).max(0.05);
    let fa = (a / span).min(0.45) as f32;
    let fd = if hold_d { 0.0 } else { (d / span).min(0.3) as f32 };
    let fr = (r / span).min(0.35) as f32;
    let sus = if hold_d { 1.0 } else { 0.45 };
    let flat = (1.0 - fa - fd - fr).max(0.08);
    let (t1, t2, t3) = (fa, fa + fd, fa + fd + flat);
    let pts = [
        pos2(x_of(0.0), y_at(0.0)),
        pos2(x_of(t1 as f64), y_at(hold as f32)),
        pos2(x_of(t2 as f64), y_at((hold * sus) as f32)),
        pos2(x_of(t3 as f64), y_at((hold * sus) as f32)),
        pos2(x_of(1.0), y_at(0.0)),
    ];
    let mut poly = Vec::with_capacity(pts.len() + 1);
    poly.extend_from_slice(&pts);
    poly.push(pos2(x_of(1.0), y_at(0.0)));
    p.add(egui::Shape::Path(egui::epaint::PathShape {
        points: poly,
        closed: true,
        fill: with_alpha(color, 34),
        stroke: Stroke::NONE.into(),
    }));
    p.add(egui::Shape::line(pts.to_vec(), Stroke::new(1.5_f32, color)));
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn filter_magnitude_matches_the_web_shapes() {
        // Lowpass: unity well below the corner, far down well above it.
        assert!((filter_magnitude(0, 1000.0, 0.25, 50.0) - 1.0).abs() < 0.02);
        assert!(filter_magnitude(0, 1000.0, 0.25, 10000.0) < 0.05);
        // Highpass is the mirror: open above the corner, shut below it.
        assert!(filter_magnitude(2, 1000.0, 0.25, 50.0) < 0.05);
        assert!((filter_magnitude(2, 1000.0, 0.25, 10000.0) - 1.0).abs() < 0.02);
        // Bandpass peaks at the corner; notch dips there; peak lifts above 1.
        assert!(filter_magnitude(1, 1000.0, 0.5, 1000.0) > 0.9);
        assert!(filter_magnitude(3, 1000.0, 0.5, 1000.0) < 0.2);
        assert!(filter_magnitude(4, 1000.0, 0.5, 1000.0) > 1.5);
        // Every type stays finite and positive everywhere on the pad.
        for kind in 0..9 {
            for hz in [30.0, 120.0, 1000.0, 8000.0, 20000.0] {
                let m = filter_magnitude(kind, 900.0, 0.6, hz);
                assert!(m.is_finite() && m > 0.0, "kind {kind} at {hz}: {m}");
            }
        }
    }

    #[test]
    fn hz_text_and_sweep_shapes_read_right() {
        assert_eq!(hz_text(180.0), "180 Hz");
        assert_eq!(hz_text(1800.0), "1.80 kHz");
        assert_eq!(hz_text(12000.0), "12.0 kHz");
        assert!((sweep_wave_at(0, 0.25) - 1.0).abs() < 1e-5);
        assert!((sweep_wave_at(1, 0.5) - 1.0).abs() < 1e-5);
        assert!((sweep_wave_at(3, 1.0) - 1.0).abs() < 1e-5);
        assert!((sweep_wave_at(2, 0.0) + 1.0).abs() < 1e-5);
        assert!((sweep_wave_at(4, 0.25) - 1.0).abs() < 1e-5);
        assert!((sweep_wave_at(7, 0.875) - 1.0).abs() < 1e-5);
        for shape in 0..9 {
            for k in 0..32 {
                let v = sweep_wave_at(shape, k as f32 / 16.0);
                assert!(v.is_finite() && (-1.001..=1.001).contains(&v));
            }
        }
    }
}
