//! Live audio-scope views: the host-driven oscilloscope card (wave trace, XY
//! figure and scale pad), the Lissajous device card (colour grid, direct
//! foreground/background colours, crosshair switch, presets and five drawing
//! modes), and the vector figure screen shared with vector voices.
//!
//! All analysis runs in the host (`native/src/scope.rs`); the worker in
//! `app.rs` decodes each frame and this module draws the newest window plus
//! the trail history.

use super::*;
use crate::i18n::tr;
use crate::model::VectorScopeStyle;
use egui::{Align2, Color32, CornerRadius, Pos2, Rect, Sense, Shape, Stroke, StrokeKind, Vec2};

/// Scale limits of the oscilloscope pad, matching `src/fx.ts`.
pub(crate) const SCOPE_SPAN_MIN: f32 = 16.0;
pub(crate) const SCOPE_SPAN_MAX: f32 = 512.0;
pub(crate) const SCOPE_GAIN_MIN: f32 = 0.5;
pub(crate) const SCOPE_GAIN_MAX: f32 = 8.0;

pub(crate) const LISSAJOUS_MODES: [&str; 5] = ["Line", "Dots", "Glow", "Rainbow", "Beam"];

pub(crate) struct LissajousPreset {
    pub name: &'static str,
    pub hue: f32,
    pub level: f32,
    pub mode: i64,
    pub trail: f32,
}

/// The presets sternmull's Oscilloscope 2.0 ships, in `src/fx.ts` order.
pub(crate) const LISSAJOUS_PRESETS: &[LissajousPreset] = &[
    LissajousPreset { name: "Phosphor", hue: 0.34, level: 0.72, mode: 2, trail: 0.5 },
    LissajousPreset { name: "Amber CRT", hue: 0.08, level: 0.74, mode: 0, trail: 0.25 },
    LissajousPreset { name: "Ice", hue: 0.56, level: 0.82, mode: 0, trail: 0.04 },
    LissajousPreset { name: "Neon", hue: 0.85, level: 0.8, mode: 2, trail: 0.65 },
    LissajousPreset { name: "Ember", hue: 0.02, level: 0.76, mode: 2, trail: 0.8 },
    LissajousPreset { name: "Rainbow", hue: 0.5, level: 0.76, mode: 3, trail: 0.35 },
    LissajousPreset { name: "Dots", hue: 0.2, level: 0.7, mode: 1, trail: 0.12 },
    LissajousPreset { name: "Beam", hue: 0.34, level: 0.82, mode: 4, trail: 0.58 },
];

/// Everything one Lissajous figure needs to draw.
#[derive(Clone, Copy)]
pub(crate) struct FigureLook {
    pub hue: f32,
    pub level: f32,
    pub mode: usize,
    pub trail: f32,
    pub scale: f32,
    pub swap: bool,
    pub on: bool,
    pub fg: Option<Color32>,
    pub bg: Option<Color32>,
    pub crosshair: bool,
}

impl FigureLook {
    pub(crate) fn from_vector(style: &VectorScopeStyle) -> FigureLook {
        FigureLook {
            hue: style.hue,
            level: 0.82,
            mode: style.mode.min(LISSAJOUS_MODES.len() - 1),
            trail: style.trail,
            scale: style.scale,
            swap: false,
            on: true,
            fg: None,
            bg: None,
            crosshair: true,
        }
    }
}

#[derive(Clone, Copy)]
struct ScopeColors {
    bg: Color32,
    grid: Color32,
    accent: Color32,
    accent2: Color32,
    ok: Color32,
}

fn scope_colors() -> ScopeColors {
    let c = pal();
    ScopeColors {
        bg: c.pat_bg,
        grid: c.pat_grid,
        accent: c.accent,
        accent2: c.accent_2,
        ok: c.ok,
    }
}

fn jf(dev: &Value, key: &str, fallback: f32) -> f32 {
    dev.get(key)
        .and_then(|v| v.as_f64())
        .map(|v| v as f32)
        .filter(|v| v.is_finite())
        .unwrap_or(fallback)
}

/// A stored `#rrggbb` colour, lower-case, or None when missing or invalid.
fn parse_hex_colour(value: Option<&Value>) -> Option<Color32> {
    let hex = value?.as_str()?.trim().strip_prefix('#')?;
    if hex.len() != 6 || !hex.bytes().all(|b| b.is_ascii_hexdigit()) {
        return None;
    }
    let r = u8::from_str_radix(hex.get(0..2)?, 16).ok()?;
    let g = u8::from_str_radix(hex.get(2..4)?, 16).ok()?;
    let b = u8::from_str_radix(hex.get(4..6)?, 16).ok()?;
    Some(Color32::from_rgb(r, g, b))
}

fn colour_hex(c: Color32) -> String {
    format!("#{:02x}{:02x}{:02x}", c.r(), c.g(), c.b())
}

/// The ink the trace is drawn with: an explicit colour, else the grid's hue and
/// brightness.
fn figure_ink(look: &FigureLook) -> Color32 {
    look.fg.unwrap_or_else(|| trace_colour(look.hue, look.level))
}

/// The colour grid: hue across, brightness up, and the handle where the
/// device's ink sits.
pub(crate) fn lissajous_fields(dev: &Value) -> FigureLook {
    let d = &LISSAJOUS_PRESETS[0];
    FigureLook {
        hue: jf(dev, "hue", d.hue).clamp(0.0, 1.0),
        level: jf(dev, "level", d.level).clamp(0.0, 1.0),
        mode: (jf(dev, "drawMode", d.mode as f32).round() as i64).clamp(0, 4) as usize,
        trail: jf(dev, "trail", d.trail).clamp(0.0, 0.92),
        scale: jf(dev, "scale", 1.0).clamp(0.2, 3.0),
        swap: dev.get("swapXY").and_then(|v| v.as_bool()).unwrap_or(false),
        on: dev.get("on").and_then(|v| v.as_bool()).unwrap_or(true),
        fg: parse_hex_colour(dev.get("fg")),
        bg: parse_hex_colour(dev.get("bg")),
        crosshair: dev.get("crosshair").and_then(|v| v.as_bool()).unwrap_or(true),
    }
}

/// HSL (hue in degrees, saturation and lightness 0..1) to sRGB.
fn hsl(h: f32, s: f32, l: f32) -> Color32 {
    let h = (((h % 360.0) + 360.0) % 360.0) / 360.0;
    let s = s.clamp(0.0, 1.0);
    let l = l.clamp(0.0, 1.0);
    let q = if l < 0.5 {
        l * (1.0 + s)
    } else {
        l + s - l * s
    };
    let p = 2.0 * l - q;
    let channel = |t: f32| -> u8 {
        let t = ((t % 1.0) + 1.0) % 1.0;
        let v = if t < 1.0 / 6.0 {
            p + (q - p) * 6.0 * t
        } else if t < 0.5 {
            q
        } else if t < 2.0 / 3.0 {
            p + (q - p) * (2.0 / 3.0 - t) * 6.0
        } else {
            p
        };
        (v.clamp(0.0, 1.0) * 255.0).round() as u8
    };
    Color32::from_rgb(
        channel(h + 1.0 / 3.0),
        channel(h),
        channel(h - 1.0 / 3.0),
    )
}

/// The rainbow mode's hue for arc `arc` of `arcs` at the grid's brightness.
fn rainbow_colour(arc: usize, arcs: usize, level: f32) -> Color32 {
    hsl(
        (arc as f32 / arcs as f32) * 360.0,
        0.92,
        0.12 + level.clamp(0.0, 1.0) * 0.44,
    )
}

fn trace_colour(hue: f32, level: f32) -> Color32 {
    // `hsl` takes lightness 0..1: the grid's 10%..58% brightness.
    hsl(hue * 360.0, 0.92, 0.10 + level.clamp(0.0, 1.0) * 0.48)
}

pub(crate) fn span_fraction(span: f32) -> f32 {
    let s = span.clamp(SCOPE_SPAN_MIN, SCOPE_SPAN_MAX);
    (SCOPE_SPAN_MAX / s).ln() / (SCOPE_SPAN_MAX / SCOPE_SPAN_MIN).ln()
}

pub(crate) fn span_of(fx: f32) -> f32 {
    let t = fx.clamp(0.0, 1.0);
    (SCOPE_SPAN_MAX * (SCOPE_SPAN_MIN / SCOPE_SPAN_MAX).powf(t)).round()
}

pub(crate) fn gain_fraction(gain: f32) -> f32 {
    let g = gain.clamp(SCOPE_GAIN_MIN, SCOPE_GAIN_MAX);
    1.0 - (g / SCOPE_GAIN_MIN).ln() / (SCOPE_GAIN_MAX / SCOPE_GAIN_MIN).ln()
}

pub(crate) fn gain_of(fy: f32) -> f32 {
    let t = 1.0 - fy.clamp(0.0, 1.0);
    SCOPE_GAIN_MIN * (SCOPE_GAIN_MAX / SCOPE_GAIN_MIN).powf(t)
}

fn screen_frame(painter: &egui::Painter, rect: Rect, c: &ScopeColors) {
    painter.rect_filled(rect, CornerRadius::same(5), c.bg);
    let grid = with_alpha(c.grid, 210);
    for f in [0.25f32, 0.5, 0.75] {
        let y = rect.top() + rect.height() * f;
        let x = rect.left() + rect.width() * f;
        painter.line_segment(
            [egui::pos2(rect.left(), y), egui::pos2(rect.right(), y)],
            Stroke::new(1.0_f32, grid),
        );
        painter.line_segment(
            [egui::pos2(x, rect.top()), egui::pos2(x, rect.bottom())],
            Stroke::new(1.0_f32, grid),
        );
    }
    painter.rect_stroke(
        rect,
        CornerRadius::same(5),
        Stroke::new(1.0_f32, c.grid),
        StrokeKind::Inside,
    );
}

fn paint_wave(painter: &egui::Painter, rect: Rect, frame: Option<&ScopeFrame>, span: f32, gain: f32) {
    let c = scope_colors();
    screen_frame(painter, rect, &c);
    let Some(frame) = frame else {
        return;
    };
    if frame.wave.len() < 2 {
        return;
    }
    let n = (span.round() as usize).clamp(2, frame.wave.len());
    let mid = rect.center().y;
    let amp = (rect.height() / 2.0 - 3.0) * gain;
    let mut pts: Vec<Pos2> = Vec::with_capacity(n);
    for i in 0..n {
        let s = frame.wave[(i * frame.wave.len()) / n];
        let x = rect.left() + (i as f32 / (n - 1) as f32) * rect.width();
        let y = (mid - s.clamp(-1.0, 1.0) * amp).clamp(rect.top() + 1.0, rect.bottom() - 1.0);
        pts.push(egui::pos2(x, y));
    }
    let clip = painter.with_clip_rect(rect);
    clip.add(Shape::line(pts, Stroke::new(1.4_f32, c.accent2)));
}

fn paint_xy(painter: &egui::Painter, rect: Rect, frame: Option<&ScopeFrame>, span: f32, gain: f32) {
    let c = scope_colors();
    screen_frame(painter, rect, &c);
    let cx = rect.center().x;
    let cy = rect.center().y;
    let base = (rect.width().min(rect.height()) / 2.0 - 3.0).max(1.0);
    painter.circle_stroke(
        egui::pos2(cx, cy),
        base,
        Stroke::new(1.0_f32, with_alpha(c.grid, 220)),
    );
    let Some(frame) = frame else {
        return;
    };
    let pairs = (frame.xy.len() / 2).min(span.round().max(1.0) as usize);
    if pairs < 2 {
        return;
    }
    let r = base * gain;
    let pts: Vec<Pos2> = (0..pairs)
        .map(|i| {
            let l = frame.xy[i * 2];
            let rr = frame.xy[i * 2 + 1];
            egui::pos2(cx + rr * r, cy - l * r)
        })
        .collect();
    let clip = painter.with_clip_rect(rect);
    clip.add(Shape::line(pts, Stroke::new(1.2_f32, c.accent)));
}

fn paint_pad(painter: &egui::Painter, rect: Rect, span: f32, gain: f32) {
    let c = scope_colors();
    painter.rect_filled(rect, CornerRadius::same(5), c.bg);
    // The field tint runs from the wide, quiet end (bottom left) to the
    // narrow, loud one (top right).
    let mut mesh = egui::Mesh::default();
    let mid = mix(c.bg, mix(c.ok, c.accent, 0.5), 0.18);
    mesh.colored_vertex(rect.left_top(), mid);
    mesh.colored_vertex(rect.right_top(), mix(c.bg, c.accent, 0.18));
    mesh.colored_vertex(rect.right_bottom(), mid);
    mesh.colored_vertex(rect.left_bottom(), mix(c.bg, c.ok, 0.18));
    mesh.add_triangle(0, 1, 2);
    mesh.add_triangle(0, 2, 3);
    painter.add(Shape::mesh(mesh));
    let grid = with_alpha(c.grid, 230);
    for i in 1..3 {
        let x = rect.left() + rect.width() * i as f32 / 3.0;
        let y = rect.top() + rect.height() * i as f32 / 3.0;
        painter.line_segment([egui::pos2(x, rect.top()), egui::pos2(x, rect.bottom())], Stroke::new(1.0_f32, grid));
        painter.line_segment([egui::pos2(rect.left(), y), egui::pos2(rect.right(), y)], Stroke::new(1.0_f32, grid));
    }
    let px = rect.left() + 4.0 + span_fraction(span) * (rect.width() - 8.0);
    let py = rect.top() + 4.0 + gain_fraction(gain) * (rect.height() - 8.0);
    painter.line_segment([egui::pos2(px, rect.top()), egui::pos2(px, rect.bottom())], Stroke::new(1.0_f32, grid));
    painter.line_segment([egui::pos2(rect.left(), py), egui::pos2(rect.right(), py)], Stroke::new(1.0_f32, grid));
    painter.circle_filled(egui::pos2(px, py), 3.2, c.accent);
    painter.rect_stroke(rect, CornerRadius::same(5), Stroke::new(1.0_f32, c.grid), StrokeKind::Inside);
}

/// Paint the Lissajous colour grid: hue across, brightness up, handle at the
/// device's ink.
fn paint_colour_grid(painter: &egui::Painter, rect: Rect, hue: f32, level: f32) {
    let cols = 32usize;
    // The same three lightness stops as the web grid: 62% at the top, 32% at
    // 60% down and 9% at the bottom, so the colour scale reads the same way.
    let stops = [(0.0f32, 0.62f32), (0.6, 0.32), (1.0, 0.09)];
    let mut mesh = egui::Mesh::default();
    for i in 0..=cols {
        let f = i as f32 / cols as f32;
        let h = f * 360.0;
        let x = rect.left() + f * rect.width();
        for (at, l) in stops {
            let y = rect.top() + at * rect.height();
            mesh.colored_vertex(egui::pos2(x, y), hsl(h, 0.92, l));
        }
    }
    for i in 0..cols {
        let b = i as u32 * 3;
        for band in 0..2u32 {
            let tl = b + band;
            let bl = tl + 1;
            let tr = tl + 3;
            let br = tr + 1;
            mesh.add_triangle(tl, bl, tr);
            mesh.add_triangle(bl, br, tr);
        }
    }
    painter.add(Shape::mesh(mesh));
    painter.rect_stroke(
        rect,
        CornerRadius::same(4),
        Stroke::new(1.0_f32, pal().line),
        StrokeKind::Inside,
    );
    let px = rect.left() + 5.0 + hue.clamp(0.0, 1.0) * (rect.width() - 10.0);
    let py = rect.top() + 5.0 + (1.0 - level.clamp(0.0, 1.0)) * (rect.height() - 10.0);
    painter.circle_stroke(
        egui::pos2(px, py),
        5.8,
        Stroke::new(1.0_f32, Color32::from_rgba_unmultiplied(0, 0, 0, 150)),
    );
    painter.circle_stroke(
        egui::pos2(px, py),
        4.6,
        Stroke::new(1.5_f32, Color32::from_rgba_unmultiplied(255, 255, 255, 235)),
    );
}

fn figure_points(xy: &[f32], pairs: usize, rect: Rect, look: &FigureLook) -> Vec<Pos2> {
    let cx = rect.center().x;
    let cy = rect.center().y;
    let r = (rect.width().min(rect.height()) / 2.0 - 4.0) * look.scale.max(0.2);
    (0..pairs)
        .map(|i| {
            let l = xy[i * 2];
            let rr = xy[i * 2 + 1];
            let (x, y) = if look.swap { (rr, l) } else { (l, rr) };
            egui::pos2(cx + x * r, cy - y * r)
        })
        .collect()
}

/// Opacity of the trail frame `age` windows behind the newest one: each 35 ms
/// window leaves `trail` of the previous frame's brightness, as on the web
/// canvas.
fn trail_alpha(trail: f32, age: usize) -> f32 {
    trail.powi(age as i32 + 1)
}

/// Draw progressively tighter strokes of one path, from the widest, faintest
/// halo to the hot core. This is how egui's normal alphabetic painter stands in
/// for the web canvas's shadow bloom and additive beam.
fn stroke_layers(
    clip: &egui::Painter,
    pts: &[Pos2],
    ink: Color32,
    alpha: f32,
    layers: &[(f32, f32)],
) {
    for (width, a) in layers {
        let a = (alpha * a).clamp(0.0, 1.0);
        clip.add(Shape::line(
            pts.to_vec(),
            Stroke::new(*width, with_alpha(ink, (a * 255.0).round() as u8)),
        ));
    }
}

/// Draw one XY window as `look.mode` sees it, with an opacity multiplier for
/// trail ghosts. The clip keeps a magnified figure inside its box.
fn draw_figure_xy(painter: &egui::Painter, rect: Rect, xy: &[f32], look: &FigureLook, alpha: f32) {
    let pairs = (xy.len() / 2).min(1024);
    if pairs < 2 {
        return;
    }
    let ink = figure_ink(look);
    let ink_a = |a: f32| with_alpha(ink, (a.clamp(0.0, 1.0) * 255.0).round() as u8);
    let clip = painter.with_clip_rect(rect);
    let r = (rect.width().min(rect.height()) / 2.0 - 4.0) * look.scale.max(0.2);
    match look.mode {
        1 => {
            let cx = rect.center().x;
            let cy = rect.center().y;
            for i in 0..pairs {
                let l = xy[i * 2];
                let rr = xy[i * 2 + 1];
                let (x, y) = if look.swap { (rr, l) } else { (l, rr) };
                clip.circle_filled(egui::pos2(cx + x * r, cy - y * r), 1.4, ink_a(alpha));
            }
        }
        3 => {
            // Build the path once: slicing it into arcs must not re-project the
            // whole window for every arc on every trail frame.
            let pts = figure_points(xy, pairs, rect, look);
            let arcs = 32usize;
            let per = ((pairs + arcs - 1) / arcs).max(2);
            let a8 = (alpha.clamp(0.0, 1.0) * 255.0) as u8;
            for a in 0..arcs {
                let from = a * per;
                if from >= pairs {
                    break;
                }
                let to = (from + per + 1).min(pairs);
                if to - from < 2 {
                    continue;
                }
                let col = rainbow_colour(a, arcs, look.level);
                clip.add(Shape::line(
                    pts[from..to].to_vec(),
                    Stroke::new(1.4_f32, with_alpha(col, a8)),
                ));
            }
        }
        4 => {
            let pts = figure_points(xy, pairs, rect, look);
            stroke_layers(
                &clip,
                &pts,
                ink,
                alpha,
                &[(7.5, 0.06), (4.2, 0.10), (2.2, 0.24)],
            );
            clip.add(Shape::line(
                pts.clone(),
                Stroke::new(0.9_f32, ink_a(alpha * 0.95)),
            ));
            if let Some(last) = pts.last() {
                clip.circle_filled(*last, 4.0, ink_a(alpha * 0.14));
                clip.circle_filled(*last, 1.7, ink_a(alpha));
            }
        }
        2 => {
            let pts = figure_points(xy, pairs, rect, look);
            stroke_layers(
                &clip,
                &pts,
                ink,
                alpha,
                &[(11.0, 0.05), (7.0, 0.09), (4.4, 0.15), (2.6, 0.24)],
            );
            clip.add(Shape::line(pts, Stroke::new(1.6_f32, ink_a(alpha))));
        }
        _ => {
            let pts = figure_points(xy, pairs, rect, look);
            clip.add(Shape::line(pts, Stroke::new(1.3_f32, ink_a(alpha))));
        }
    }
}

/// The strongest spectral peak in the current window, in Hz. `spec` covers DC
/// to Nyquist over its bins, so bin `k` sits at `k * sr / (2 * bins)`.
pub(crate) fn peak_hz(frame: &ScopeFrame) -> Option<f32> {
    if frame.spec.len() < 2 || !(frame.sr > 0.0) {
        return None;
    }
    let (k, v) = frame
        .spec
        .iter()
        .enumerate()
        .max_by(|a, b| a.1.total_cmp(b.1))?;
    if k == 0 || !(*v > 0.002) {
        return None;
    }
    Some(k as f32 * frame.sr / (2.0 * frame.spec.len() as f32))
}

/// Paint the figure screen: grid, circle, fading trail frames and the newest
/// window.
pub(crate) fn paint_figure(
    painter: &egui::Painter,
    rect: Rect,
    frame: Option<&ScopeFrame>,
    look: &FigureLook,
) {
    let c = scope_colors();
    let bg = look.bg.unwrap_or(c.bg);
    painter.rect_filled(rect, CornerRadius::same(5), bg);
    let inner = rect.shrink(1.0);
    let cx = inner.center().x;
    let cy = inner.center().y;
    let base = (inner.width().min(inner.height()) / 2.0 - 4.0).max(1.0);
    let ink = figure_ink(look);
    let custom = look.bg.is_some() || look.fg.is_some();
    let (guide, border) = if custom {
        (with_alpha(ink, 85), with_alpha(ink, 140))
    } else {
        (with_alpha(c.grid, 150), c.grid)
    };
    if look.crosshair {
        painter.line_segment(
            [egui::pos2(cx, inner.top()), egui::pos2(cx, inner.bottom())],
            Stroke::new(1.0_f32, guide),
        );
        painter.line_segment(
            [egui::pos2(inner.left(), cy), egui::pos2(inner.right(), cy)],
            Stroke::new(1.0_f32, guide),
        );
    }
    painter.circle_stroke(egui::pos2(cx, cy), base, Stroke::new(1.0_f32, guide));
    painter.rect_stroke(
        rect,
        CornerRadius::same(5),
        Stroke::new(1.0_f32, border),
        StrokeKind::Inside,
    );
    let Some(frame) = frame else {
        return;
    };
    if !look.on || frame.xy.len() < 4 {
        return;
    }
    if look.trail > 0.01 {
        // `past` is newest first, so draw backwards to put the older, fainter
        // ghosts down before the nearer ones. Opacity follows the web wipe:
        // each 35 ms frame leaves `trail` of the previous frame's brightness.
        for k in (0..frame.past.len()).rev() {
            let a = trail_alpha(look.trail, k);
            if a > 0.015 {
                draw_figure_xy(painter, inner, &frame.past[k], look, a);
            }
        }
    }
    draw_figure_xy(painter, inner, &frame.xy, look, 1.0);
}

/// One device field changed by a display card. The inspector applies these
/// edits after the card closure ends, so it can snapshot undo first.
pub(crate) struct CardEdit {
    pub key: &'static str,
    pub value: Value,
}

/// The oscilloscope card body: wave screen, XY screen and the scale pad.
/// Returns the `span` / `traceGain` edits for the fields the player changed.
pub(crate) fn scope_card(
    ui: &mut egui::Ui,
    dev: &Value,
    frame: Option<&ScopeFrame>,
) -> Vec<CardEdit> {
    let live = jbool(dev, "on", true) && jbool(dev, "active", true);
    let frame = if live { frame } else { None };
    let mut span = jf(dev, "span", SCOPE_SPAN_MAX)
        .round()
        .clamp(SCOPE_SPAN_MIN, SCOPE_SPAN_MAX);
    let mut gain = ((jf(dev, "traceGain", 1.0) * 100.0).round() / 100.0)
        .clamp(SCOPE_GAIN_MIN, SCOPE_GAIN_MAX);
    let (orig_span, orig_gain) = (span, gain);
    let w = ui.available_width().max(80.0);
    let (wave_rect, _) = ui.allocate_exact_size(Vec2::new(w, 104.0), Sense::hover());
    paint_wave(ui.painter(), wave_rect, frame, span, gain);
    ui.add_space(6.0);
    let side = 142.0f32.min(w);
    ui.horizontal(|ui| {
        let (xy_rect, _) = ui.allocate_exact_size(Vec2::new(side, side), Sense::hover());
        paint_xy(ui.painter(), xy_rect, frame, span, gain);
        ui.add_space(6.0);
        let pw = (ui.available_width() - 2.0).max(60.0);
        let (pad_rect, resp) = ui.allocate_exact_size(Vec2::new(pw, side), Sense::click_and_drag());
        if let Some(pos) = resp.interact_pointer_pos() {
            if resp.clicked() || resp.dragged() {
                let fx = ((pos.x - pad_rect.left() - 4.0) / (pad_rect.width() - 8.0)).clamp(0.0, 1.0);
                let fy = ((pos.y - pad_rect.top() - 4.0) / (pad_rect.height() - 8.0)).clamp(0.0, 1.0);
                let new_span = span_of(fx).clamp(SCOPE_SPAN_MIN, SCOPE_SPAN_MAX);
                let new_gain = ((gain_of(fy) * 100.0).round() / 100.0)
                    .clamp(SCOPE_GAIN_MIN, SCOPE_GAIN_MAX);
                if (new_span - span).abs() > 0.001 || (new_gain - gain).abs() > 0.001 {
                    span = new_span;
                    gain = new_gain;
                }
            }
        }
        paint_pad(ui.painter(), pad_rect, span, gain);
        if resp.hovered() || resp.dragged() {
            ui.ctx().set_cursor_icon(egui::CursorIcon::Crosshair);
        }
    });
    ui.add_space(4.0);
    ui.horizontal_wrapped(|ui| {
        ui.spacing_mut().item_spacing.x = 5.0;
        ui.label(
            RichText::new(format!("{:.0} smp", span))
                .monospace()
                .size(10.5)
                .color(pal().dim),
        );
        ui.label(RichText::new("·").size(10.5).color(pal().dim_2));
        ui.label(
            RichText::new(format!("{:.1}×", gain))
                .monospace()
                .size(10.5)
                .color(pal().dim),
        );
        if let Some(hz) = frame.and_then(peak_hz) {
            ui.label(RichText::new("·").size(10.5).color(pal().dim_2));
            ui.label(
                RichText::new(format!("peak {:.0} Hz", hz))
                    .monospace()
                    .size(10.5)
                    .color(pal().dim),
            );
        }
        ui.label(
            RichText::new(tr("drag the pad: time across, level up and down"))
                .size(10.0)
                .color(pal().dim_2),
        );
    });
    let mut edits = Vec::new();
    if (span - orig_span).abs() > 0.001 {
        edits.push(CardEdit { key: "span", value: json!(span as f64) });
    }
    if (gain - orig_gain).abs() > 0.001 {
        edits.push(CardEdit { key: "traceGain", value: json!(gain as f64) });
    }
    edits
}

/// The colour preset the look currently matches, if any. A directly chosen
/// foreground colour also has to match the preset's grid ink.
fn lissajous_preset_at(look: &FigureLook) -> Option<usize> {
    LISSAJOUS_PRESETS.iter().position(|p| {
        (look.hue - p.hue).abs() < 0.003
            && (look.level - p.level).abs() < 0.003
            && look.mode as i64 == p.mode
            && figure_ink(look) == trace_colour(p.hue, p.level)
    })
}

/// The Lissajous device card body: figure screen, colour grid, foreground and
/// background colours, presets, mode, scale, trail, swap, crosshair and the
/// device's own On switch. Returns the field edits the player made. The figure
/// draws only while both `active` and `on` hold.
pub(crate) fn lissajous_card(
    ui: &mut egui::Ui,
    dev: &Value,
    frame: Option<&ScopeFrame>,
    device_index: usize,
) -> Vec<CardEdit> {
    let orig = lissajous_fields(dev);
    let active = jbool(dev, "active", true);
    let mut look = orig;
    let w = ui.available_width().max(80.0);
    let (rect, _) = ui.allocate_exact_size(Vec2::new(w, 170.0), Sense::hover());

    // Colour grid: hue across, brightness up. Values are rounded before they
    // are compared, so a held pointer does not rewrite the same field.
    let (grid_rect, gresp) = ui.allocate_exact_size(Vec2::new(w, 46.0), Sense::click_and_drag());
    if let Some(pos) = gresp.interact_pointer_pos() {
        if gresp.clicked() || gresp.dragged() {
            let raw_hue = ((pos.x - grid_rect.left()) / grid_rect.width()).clamp(0.0, 1.0);
            let raw_level = (1.0 - (pos.y - grid_rect.top()) / grid_rect.height()).clamp(0.0, 1.0);
            let hue = ((raw_hue * 1000.0).round() / 1000.0).clamp(0.0, 1.0);
            let level = ((raw_level * 1000.0).round() / 1000.0).clamp(0.0, 1.0);
            if (hue - look.hue).abs() > 0.0005 || (level - look.level).abs() > 0.0005 {
                look.hue = hue;
                look.level = level;
            }
            // Picking from the grid replaces a directly chosen ink colour.
            look.fg = Some(trace_colour(look.hue, look.level));
        }
    }
    if gresp.hovered() || gresp.dragged() {
        ui.ctx().set_cursor_icon(egui::CursorIcon::Crosshair);
    }
    paint_colour_grid(ui.painter(), grid_rect, look.hue, look.level);
    ui.add_space(3.0);

    // Direct foreground and background colours for the oscilloscope screen.
    // Rainbow draws its own spectrum, so its foreground picker is disabled.
    ui.add_enabled_ui(look.mode != 3, |ui| {
        ui.horizontal(|ui| {
            ui.spacing_mut().item_spacing.x = 5.0;
            let mut fg = figure_ink(&look);
            let mut fg_rgb = [fg.r(), fg.g(), fg.b()];
            ui.label(RichText::new(tr("Foreground")).size(11.0).color(pal().dim));
            if ui
                .color_edit_button_srgb(&mut fg_rgb)
                .on_disabled_hover_text(tr("Rainbow mode uses its own spectrum"))
                .changed()
            {
                fg = Color32::from_rgb(fg_rgb[0], fg_rgb[1], fg_rgb[2]);
                look.fg = Some(fg);
            }
            ui.label(RichText::new(colour_hex(fg)).monospace().size(9.0).color(pal().dim_2));
        });
    });
    ui.horizontal(|ui| {
        ui.spacing_mut().item_spacing.x = 5.0;
        let mut bg = look.bg.unwrap_or(pal().pat_bg);
        let mut bg_rgb = [bg.r(), bg.g(), bg.b()];
        ui.label(RichText::new(tr("Background")).size(11.0).color(pal().dim));
        if ui.color_edit_button_srgb(&mut bg_rgb).changed() {
            bg = Color32::from_rgb(bg_rgb[0], bg_rgb[1], bg_rgb[2]);
            look.bg = Some(bg);
        }
        ui.label(RichText::new(colour_hex(bg)).monospace().size(9.0).color(pal().dim_2));
        ui.add_space(6.0);
        if btn(ui, "Reset", false).clicked() {
            look.fg = None;
            look.bg = None;
        }
    });
    ui.add_space(2.0);

    let preset_at = lissajous_preset_at(&look);
    let mut pick_preset: Option<usize> = None;
    ui.horizontal(|ui| {
        ui.label(RichText::new(tr("Preset")).size(11.0).color(pal().dim));
        egui::ComboBox::from_id_salt(("liss_preset", device_index))
            .selected_text(
                preset_at
                    .map(|i| LISSAJOUS_PRESETS[i].name)
                    .unwrap_or("Custom"),
            )
            .width(ui.available_width())
            .show_ui(ui, |ui| {
                for (i, p) in LISSAJOUS_PRESETS.iter().enumerate() {
                    if ui.selectable_label(preset_at == Some(i), p.name).clicked() {
                        pick_preset = Some(i);
                    }
                }
                let _ = ui.selectable_label(preset_at.is_none(), "Custom");
            });
    });
    if let Some(i) = pick_preset {
        let p = &LISSAJOUS_PRESETS[i];
        look.hue = p.hue;
        look.level = p.level;
        look.fg = Some(trace_colour(p.hue, p.level));
        look.mode = p.mode as usize;
        look.trail = p.trail;
    }
    let mut pick_mode: Option<usize> = None;
    ui.horizontal(|ui| {
        ui.label(RichText::new(tr("Mode")).size(11.0).color(pal().dim));
        egui::ComboBox::from_id_salt(("liss_mode", device_index))
            .selected_text(LISSAJOUS_MODES[look.mode])
            .width(ui.available_width())
            .show_ui(ui, |ui| {
                for (i, name) in LISSAJOUS_MODES.iter().enumerate() {
                    if ui.selectable_label(look.mode == i, *name).clicked() {
                        pick_mode = Some(i);
                    }
                }
            });
    });
    if let Some(m) = pick_mode {
        look.mode = m;
    }
    let mut scale = look.scale;
    if ui
        .add(egui::Slider::new(&mut scale, 0.2..=3.0).text(tr("Scale")).fixed_decimals(2))
        .changed()
    {
        look.scale = ((scale * 100.0).round() / 100.0).clamp(0.2, 3.0);
    }
    let mut trail = look.trail;
    if ui
        .add(egui::Slider::new(&mut trail, 0.0..=0.92).text(tr("Trail")).fixed_decimals(2))
        .changed()
    {
        look.trail = ((trail * 100.0).round() / 100.0).clamp(0.0, 0.92);
    }
    let mut swap = look.swap;
    if ui.checkbox(&mut swap, tr("Swap")).changed() {
        look.swap = swap;
    }
    let mut crosshair = look.crosshair;
    if ui.checkbox(&mut crosshair, tr("Crosshair")).changed() {
        look.crosshair = crosshair;
    }
    let mut on = look.on;
    if ui.checkbox(&mut on, tr("On")).changed() {
        look.on = on;
    }
    // Painted after the controls so a drag shows in the same frame.
    let mut display = look;
    display.on = look.on && active;
    paint_figure(ui.painter(), rect, frame, &display);

    let mut edits = Vec::new();
    if (look.hue - orig.hue).abs() > 0.0005 {
        edits.push(CardEdit { key: "hue", value: json!(look.hue as f64) });
    }
    if (look.level - orig.level).abs() > 0.0005 {
        edits.push(CardEdit { key: "level", value: json!(look.level as f64) });
    }
    if look.mode != orig.mode {
        edits.push(CardEdit { key: "drawMode", value: json!(look.mode as i64) });
    }
    if (look.scale - orig.scale).abs() > 0.005 {
        edits.push(CardEdit { key: "scale", value: json!(look.scale as f64) });
    }
    if (look.trail - orig.trail).abs() > 0.005 {
        edits.push(CardEdit { key: "trail", value: json!(look.trail as f64) });
    }
    if look.swap != orig.swap {
        edits.push(CardEdit { key: "swapXY", value: json!(look.swap) });
    }
    if look.on != orig.on {
        edits.push(CardEdit { key: "on", value: json!(look.on) });
    }
    if look.fg != orig.fg {
        let value = look.fg.map(colour_hex).map_or(Value::Null, |hex| json!(hex));
        edits.push(CardEdit { key: "fg", value });
    }
    if look.bg != orig.bg {
        let value = look.bg.map(colour_hex).map_or(Value::Null, |hex| json!(hex));
        edits.push(CardEdit { key: "bg", value });
    }
    if look.crosshair != orig.crosshair {
        edits.push(CardEdit { key: "crosshair", value: json!(look.crosshair) });
    }
    edits
}

/// One detached Lissajous figure: a floating window that reads its device's
/// current colour, mode, scale and trail every frame. It is keyed by the
/// device's slot (`inst`, `di`) and closes when that device leaves the chain or
/// the song is replaced.
pub(crate) struct LissajousWindow {
    pub(crate) inst: usize,
    pub(crate) di: usize,
    pos: Option<Pos2>,
    size: Vec2,
    minimized: bool,
    zoomed: bool,
    step: usize,
    closed: bool,
}

impl LissajousWindow {
    fn new(inst: usize, di: usize, step: usize) -> Self {
        Self {
            inst,
            di,
            pos: None,
            size: Vec2::new(460.0, 340.0),
            minimized: false,
            zoomed: false,
            step,
            closed: false,
        }
    }
}

/// Whether a Lissajous window's device still sits at this slot.
fn lissajous_alive(json: &Value, inst: usize, di: usize) -> bool {
    json.pointer(&format!("/instruments/{inst}/fx/{di}/kind"))
        .and_then(|v| v.as_str())
        == Some("lissajous")
}

/// Where a chain slot lands after an up/down swap or a removal. `None` means
/// the device at that slot is gone.
fn lissajous_slot_after_edit(slot: usize, at: usize, action: FxAction) -> Option<usize> {
    match action {
        FxAction::Up if at > 0 => {
            if slot == at {
                Some(at - 1)
            } else if slot == at - 1 {
                Some(at)
            } else {
                Some(slot)
            }
        }
        FxAction::Down => {
            if slot == at {
                Some(at + 1)
            } else if slot == at + 1 {
                Some(at)
            } else {
                Some(slot)
            }
        }
        FxAction::Remove => {
            if slot == at {
                None
            } else if slot > at {
                Some(slot - 1)
            } else {
                Some(slot)
            }
        }
        _ => Some(slot),
    }
}

impl NativeApp {
    /// Pull a Lissajous figure out of the rack into a floating window. A second
    /// detach of the same device restores and raises the window already open.
    pub(super) fn open_lissajous_window(&mut self, inst: usize, di: usize) {
        if let Some(win) = self.lissajous_windows.get_mut(&(inst, di)) {
            win.minimized = false;
            win.closed = false;
            return;
        }
        let step = self.lissajous_windows.len();
        self.lissajous_windows
            .insert((inst, di), LissajousWindow::new(inst, di, step));
    }

    /// Keep each detached window on its device after its chain moves or loses
    /// an earlier insert.
    pub(super) fn shift_lissajous_windows(&mut self, inst: usize, at: usize, action: FxAction) {
        if self.lissajous_windows.is_empty() {
            return;
        }
        let old = std::mem::take(&mut self.lissajous_windows);
        for ((i, slot), win) in old {
            let next = if i == inst {
                lissajous_slot_after_edit(slot, at, action)
            } else {
                Some(slot)
            };
            if let Some(slot) = next {
                self.lissajous_windows.insert((i, slot), win);
            }
        }
    }

    /// Draw every detached Lissajous window above the workspace. Each window has
    /// traffic-light controls, drags by its header, resizes from its corner and
    /// follows its chain device until the device or the song is gone.
    pub(super) fn lissajous_windows(&mut self, ctx: &egui::Context) {
        if self.lissajous_windows.is_empty() {
            return;
        }
        self.lissajous_windows
            .retain(|&(inst, di), _| lissajous_alive(&self.project.json, inst, di));
        if self.lissajous_windows.is_empty() {
            return;
        }
        let screen = ctx.screen_rect();
        let scope = self.host.scope_frame();
        let keys: Vec<(usize, usize)> = self.lissajous_windows.keys().copied().collect();
        for key in keys {
            let dev = match self
                .project
                .json
                .get("instruments")
                .and_then(|v| v.get(key.0))
                .and_then(|v| v.get("fx"))
                .and_then(|v| v.get(key.1))
            {
                Some(d) => d.clone(),
                None => continue,
            };
            let active = jbool(&dev, "active", true);
            let mut look = lissajous_fields(&dev);
            look.on = look.on && active;
            let Some(win) = self.lissajous_windows.get_mut(&key) else {
                continue;
            };
            if win.pos.is_none() {
                let w = 460.0f32;
                let h = 340.0f32;
                let step = win.step as f32 * 26.0;
                let x = ((screen.width() - w) / 2.0 + step)
                    .clamp(12.0, (screen.width() - w - 12.0).max(12.0));
                let y = ((screen.height() - h) / 2.0 + step)
                    .clamp(12.0, (screen.height() - h - 12.0).max(12.0));
                win.pos = Some(egui::pos2(screen.left() + x, screen.top() + y));
            }
            let zoom_pos = screen.min + Vec2::splat(16.0);
            let zoom_size = Vec2::new(
                (screen.width() - 32.0).max(240.0).min(920.0),
                (screen.height() - 32.0).max(160.0).min(680.0),
            );
            let (pos, size) = if win.zoomed {
                (zoom_pos, zoom_size)
            } else if win.minimized {
                (
                    win.pos.unwrap_or(screen.min),
                    Vec2::new(win.size.x.max(220.0), 31.0),
                )
            } else {
                (win.pos.unwrap_or(screen.min), win.size)
            };
            let minimized = win.minimized;
            let zoomed = win.zoomed;
            let id = egui::Id::new(("lissajous_window", win.inst, win.di));
            let c = *pal();
            let header_h = 30.0f32;
            let mut move_delta = Vec2::ZERO;
            let mut resize_delta = Vec2::ZERO;
            let mut dismiss = false;
            let mut toggle_min = false;
            let mut toggle_zoom = false;
            let window_frame = egui::Frame::new()
                .fill(c.panel_2)
                .stroke(Stroke::new(1.0_f32, c.line))
                .corner_radius(CornerRadius::same(8))
                .inner_margin(egui::Margin::same(0))
                .shadow(egui::epaint::Shadow {
                    offset: [0, 10],
                    blur: 28,
                    spread: 0,
                    color: Color32::from_rgba_unmultiplied(0, 0, 0, if c.is_light { 60 } else { 150 }),
                });
            egui::Window::new("Lissajous")
                .id(id)
                .title_bar(false)
                .collapsible(false)
                .movable(false)
                .resizable(false)
                .frame(window_frame)
                .fixed_pos(pos)
                .fixed_size(size)
                .show(ctx, |ui| {
                    let full = ui.max_rect();
                    let (head, _) = ui.allocate_exact_size(
                        Vec2::new(ui.available_width(), header_h),
                        Sense::hover(),
                    );
                    let p = ui.painter().clone();
                    let cy = head.center().y;
                    let specs = [
                        (Color32::from_rgb(0xff, 0x5f, 0x57), Color32::from_rgb(0xff, 0x80, 0x78)),
                        (Color32::from_rgb(0xfe, 0xbc, 0x2e), Color32::from_rgb(0xff, 0xd0, 0x5c)),
                        (Color32::from_rgb(0x28, 0xc8, 0x40), Color32::from_rgb(0x4c, 0xd8, 0x62)),
                    ];
                    let ink = Color32::from_rgba_unmultiplied(45, 20, 10, 170);
                    for (i, (base, hover)) in specs.iter().enumerate() {
                        let cx = head.left() + 15.0 + i as f32 * 15.0;
                        let hit = Rect::from_center_size(egui::pos2(cx, cy), Vec2::splat(14.0));
                        let resp = ui.interact(hit, id.with(("light", i)), Sense::click());
                        let lit = resp.hovered() || resp.is_pointer_button_down_on();
                        let center = egui::pos2(cx, cy);
                        p.circle_filled(center, 5.2, if lit { *hover } else { *base });
                        p.circle_stroke(
                            center,
                            5.2,
                            Stroke::new(0.8_f32, Color32::from_rgba_unmultiplied(0, 0, 0, 62)),
                        );
                        p.circle_filled(
                            center + Vec2::new(-1.5, -1.8),
                            1.35,
                            Color32::from_rgba_unmultiplied(255, 255, 255, 66),
                        );
                        match i {
                            0 => {
                                p.line_segment(
                                    [center + Vec2::new(-2.1, -2.1), center + Vec2::new(2.1, 2.1)],
                                    Stroke::new(1.3_f32, ink),
                                );
                                p.line_segment(
                                    [center + Vec2::new(-2.1, 2.1), center + Vec2::new(2.1, -2.1)],
                                    Stroke::new(1.3_f32, ink),
                                );
                            }
                            1 => {
                                p.line_segment(
                                    [center + Vec2::new(-2.2, 0.0), center + Vec2::new(2.2, 0.0)],
                                    Stroke::new(1.3_f32, ink),
                                );
                            }
                            _ => {
                                p.line_segment(
                                    [center + Vec2::new(-2.2, 0.0), center + Vec2::new(2.2, 0.0)],
                                    Stroke::new(1.3_f32, ink),
                                );
                                p.line_segment(
                                    [center + Vec2::new(0.0, -2.2), center + Vec2::new(0.0, 2.2)],
                                    Stroke::new(1.3_f32, ink),
                                );
                            }
                        }
                        if resp.clicked() {
                            match i {
                                0 => dismiss = true,
                                1 => toggle_min = true,
                                _ => toggle_zoom = true,
                            }
                        }
                    }
                    p.text(
                        egui::pos2(head.left() + 60.0, cy),
                        Align2::LEFT_CENTER,
                        "LISSAJOUS",
                        prop(10.0),
                        c.dim,
                    );
                    let drag_rect = Rect::from_min_max(
                        egui::pos2(head.left() + 56.0, head.top()),
                        head.right_bottom(),
                    );
                    let drag = ui.interact(drag_rect, id.with("drag"), Sense::click_and_drag());
                    if drag.hovered() || drag.dragged() {
                        ui.ctx().set_cursor_icon(if drag.dragged() {
                            egui::CursorIcon::Grabbing
                        } else {
                            egui::CursorIcon::Grab
                        });
                    }
                    if drag.dragged() && !zoomed {
                        move_delta = ui.input(|i| i.pointer.delta());
                    }
                    if !minimized {
                        p.line_segment(
                            [
                                egui::pos2(head.left(), head.bottom() - 0.5),
                                egui::pos2(head.right(), head.bottom() - 0.5),
                            ],
                            Stroke::new(1.0_f32, c.line_soft),
                        );
                        let body = ui.available_rect_before_wrap().shrink(6.0);
                        if body.width() > 2.0 && body.height() > 2.0 {
                            ui.allocate_rect(body, Sense::hover());
                            paint_figure(&p, body, scope.as_ref(), &look);
                        }
                        if !zoomed {
                            let grip_rect = Rect::from_min_max(full.max - Vec2::splat(18.0), full.max);
                            let grip = ui.interact(grip_rect, id.with("grip"), Sense::drag());
                            let gcol = if grip.hovered() || grip.dragged() {
                                c.text_2
                            } else {
                                c.dim_2
                            };
                            for k in 0..3 {
                                let off = 4.0 + k as f32 * 3.5;
                                p.line_segment(
                                    [
                                        egui::pos2(full.right() - off, full.bottom() - 1.0),
                                        egui::pos2(full.right() - 1.0, full.bottom() - off),
                                    ],
                                    Stroke::new(1.0_f32, gcol),
                                );
                            }
                            if grip.hovered() || grip.dragged() {
                                ui.ctx().set_cursor_icon(egui::CursorIcon::ResizeNwSe);
                            }
                            if grip.dragged() {
                                resize_delta = ui.input(|i| i.pointer.delta());
                            }
                        }
                    }
                });
            if dismiss {
                win.closed = true;
            } else {
                if toggle_min {
                    if win.minimized {
                        win.minimized = false;
                    } else {
                        win.minimized = true;
                        win.zoomed = false;
                    }
                    ctx.request_repaint();
                }
                if toggle_zoom {
                    if win.zoomed {
                        win.zoomed = false;
                        win.minimized = false;
                    } else {
                        win.zoomed = true;
                        win.minimized = false;
                    }
                    ctx.request_repaint();
                }
                if move_delta != Vec2::ZERO && !win.zoomed {
                    if let Some(cur) = win.pos {
                        let min_x = screen.left() - win.size.x + 90.0;
                        let max_x = screen.right() - 90.0;
                        let min_y = screen.top();
                        let max_y = (screen.bottom() - 31.0).max(min_y);
                        let nx = if min_x < max_x {
                            (cur.x + move_delta.x).clamp(min_x, max_x)
                        } else {
                            screen.left()
                        };
                        let ny = (cur.y + move_delta.y).clamp(min_y, max_y);
                        win.pos = Some(egui::pos2(nx, ny));
                        ctx.request_repaint();
                    }
                }
                if resize_delta != Vec2::ZERO && !win.zoomed && !win.minimized {
                    win.size = Vec2::new(
                        (win.size.x + resize_delta.x).clamp(200.0, 1600.0),
                        (win.size.y + resize_delta.y).clamp(150.0, 1200.0),
                    );
                    ctx.request_repaint();
                }
            }
        }
        self.lissajous_windows.retain(|_, w| !w.closed);
        if !self.lissajous_windows.is_empty() {
            ctx.request_repaint_after(std::time::Duration::from_millis(40));
        }
    }
}

/// The live vector figure shown in the Sound card under a vector voice.
pub(crate) fn vector_figure(
    ui: &mut egui::Ui,
    frame: Option<&ScopeFrame>,
    style: &VectorScopeStyle,
    height: f32,
) {
    let w = ui.available_width().max(80.0);
    let (rect, _) = ui.allocate_exact_size(Vec2::new(w, height), Sense::hover());
    let look = FigureLook::from_vector(style);
    paint_figure(ui.painter(), rect, frame, &look);
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn peak_frequency_reads_the_brightest_spectral_bin() {
        let mut spec = vec![0.0f32; 256];
        spec[4] = 0.8;
        spec[9] = 0.2;
        let frame = ScopeFrame {
            sr: 48_000.0,
            spec: spec.clone(),
            ..ScopeFrame::default()
        };
        // Bin 4 of 256 covers 4 * 48000 / 512 = 375 Hz.
        let hz = peak_hz(&frame).expect("a peak");
        assert!((hz - 375.0).abs() < 0.01, "peak at {hz} Hz");
        let silent = ScopeFrame {
            sr: 48_000.0,
            spec: vec![0.0; 256],
            ..ScopeFrame::default()
        };
        assert!(peak_hz(&silent).is_none());
        let empty = ScopeFrame::default();
        assert!(peak_hz(&empty).is_none());
    }

    #[test]
    fn scope_pad_scales_round_trip() {
        for span in [16.0f32, 32.0, 64.0, 128.0, 256.0, 512.0] {
            assert!((span_of(span_fraction(span)) - span).abs() <= 1.0, "span {span}");
        }
        for gain in [0.5f32, 1.0, 2.0, 4.0, 8.0] {
            assert!((gain_of(gain_fraction(gain)) - gain).abs() < 0.02, "gain {gain}");
        }
        assert_eq!(span_fraction(SCOPE_SPAN_MAX), 0.0);
        assert_eq!(span_fraction(SCOPE_SPAN_MIN), 1.0);
        assert_eq!(gain_fraction(SCOPE_GAIN_MAX), 0.0);
        assert_eq!(gain_fraction(SCOPE_GAIN_MIN), 1.0);
        // Out-of-range values clamp the way the pad does.
        assert_eq!(span_of(-1.0), SCOPE_SPAN_MAX);
        assert_eq!(span_of(2.0), SCOPE_SPAN_MIN);
        assert!((gain_of(-1.0) - SCOPE_GAIN_MAX).abs() < 1e-4);
        assert!((gain_of(2.0) - SCOPE_GAIN_MIN).abs() < 1e-4);
    }

    #[test]
    fn lissajous_defaults_match_the_phosphor_preset() {
        let look = lissajous_fields(&json!({}));
        let p = &LISSAJOUS_PRESETS[0];
        assert_eq!(p.name, "Phosphor");
        assert!((look.hue - 0.34).abs() < 1e-6);
        assert!((look.level - 0.72).abs() < 1e-6);
        assert_eq!(look.mode, 2);
        assert!((look.trail - 0.5).abs() < 1e-6);
        assert!((look.scale - 1.0).abs() < 1e-6);
        assert!(!look.swap);
        assert!(look.on);
        assert!(look.fg.is_none());
        assert!(look.bg.is_none());
        assert!(look.crosshair);
        // Stored values out of range are clamped, not trusted.
        let look = lissajous_fields(&json!({
            "hue": 4.0, "level": -2.0, "drawMode": 9, "trail": 3.0, "scale": 0.0,
            "swapXY": true, "on": false,
            "fg": "#00FF80", "bg": "#010203", "crosshair": false
        }));
        assert_eq!(look.hue, 1.0);
        assert_eq!(look.level, 0.0);
        assert_eq!(look.mode, 4);
        assert_eq!(look.trail, 0.92);
        assert_eq!(look.scale, 0.2);
        assert!(look.swap);
        assert!(!look.on);
        assert_eq!(look.fg, Some(Color32::from_rgb(0, 255, 128)));
        assert_eq!(look.bg, Some(Color32::from_rgb(1, 2, 3)));
        assert!(!look.crosshair);
        assert_eq!(figure_ink(&look), Color32::from_rgb(0, 255, 128));
        // Invalid or reset colours fall back to the grid ink and theme screen.
        let bad = lissajous_fields(&json!({
            "fg": "green", "bg": "#12345", "crosshair": "yes"
        }));
        assert!(bad.fg.is_none());
        assert!(bad.bg.is_none());
        assert!(bad.crosshair);
        assert_eq!(figure_ink(&bad), trace_colour(bad.hue, bad.level));
        let cleared = lissajous_fields(&json!({"fg": null, "bg": null}));
        assert!(cleared.fg.is_none());
        assert!(cleared.bg.is_none());
        assert_eq!(colour_hex(Color32::from_rgb(1, 2, 15)), "#01020f");
    }

    #[test]
    fn preset_matching_tracks_the_foreground_colour() {
        let mut look = lissajous_fields(&json!({}));
        assert_eq!(lissajous_preset_at(&look), Some(0));
        look.fg = Some(Color32::from_rgb(1, 2, 3));
        assert_eq!(lissajous_preset_at(&look), None);
        look.fg = None;
        look.mode = 0;
        assert_eq!(lissajous_preset_at(&look), None);
    }

    #[test]
    fn trail_frames_fade_with_the_slider() {
        assert_eq!(trail_alpha(0.0, 0), 0.0);
        assert!((trail_alpha(0.5, 0) - 0.5).abs() < 1e-6);
        assert!((trail_alpha(0.5, 1) - 0.25).abs() < 1e-6);
        // A short trail drops old ghosts quickly; the longest trail still has
        // a visible tail at the oldest frame kept by the host stream.
        assert!(trail_alpha(0.5, 20) < 0.015);
        assert!(trail_alpha(0.92, SCOPE_TRAIL_FRAMES - 1) > 0.015);
    }

    #[test]
    fn lissajous_windows_follow_their_device_slots() {
        let song = json!({
            "instruments": [{"fx": [{"kind": "filtermangler"}, {"kind": "lissajous"}]}]
        });
        assert!(!lissajous_alive(&song, 0, 0));
        assert!(lissajous_alive(&song, 0, 1));
        assert!(!lissajous_alive(&song, 0, 2));
        assert!(!lissajous_alive(&song, 1, 0));
    }

    #[test]
    fn lissajous_slots_follow_chain_swaps_and_removals() {
        // Up swaps the moved device with the slot above it.
        assert_eq!(lissajous_slot_after_edit(2, 2, FxAction::Up), Some(1));
        assert_eq!(lissajous_slot_after_edit(1, 2, FxAction::Up), Some(2));
        assert_eq!(lissajous_slot_after_edit(0, 2, FxAction::Up), Some(0));
        // Down swaps the moved device with the slot below it.
        assert_eq!(lissajous_slot_after_edit(1, 1, FxAction::Down), Some(2));
        assert_eq!(lissajous_slot_after_edit(2, 1, FxAction::Down), Some(1));
        // Removing a device closes its window and moves later ones up.
        assert_eq!(lissajous_slot_after_edit(1, 1, FxAction::Remove), None);
        assert_eq!(lissajous_slot_after_edit(0, 1, FxAction::Remove), Some(0));
        assert_eq!(lissajous_slot_after_edit(3, 1, FxAction::Remove), Some(2));
    }

    #[test]
    fn hsl_and_trace_colours_are_valid() {
        let red = hsl(0.0, 1.0, 0.5);
        assert_eq!((red.r(), red.g(), red.b()), (255, 0, 0));
        let green = hsl(120.0, 1.0, 0.5);
        assert_eq!((green.r(), green.g(), green.b()), (0, 255, 0));
        let blue = hsl(240.0, 1.0, 0.5);
        assert_eq!((blue.r(), blue.g(), blue.b()), (0, 0, 255));
        let ink = trace_colour(0.5, 0.5);
        assert_eq!(ink.a(), 255);
        // Lightness is 0..1, so the ink keeps its hue instead of clamping to
        // white the way a 0..100 percentage would.
        assert!(ink.g() > 120 && ink.b() > 120 && ink.r() < 60, "cyan ink {ink:?}");
        let green = trace_colour(0.34, 0.72);
        assert!(green.g() > 150 && green.r() < 80 && green.b() < 80, "green ink {green:?}");
        let red = trace_colour(0.0, 0.72);
        assert!(red.r() > 150 && red.g() < 80 && red.b() < 80, "red ink {red:?}");
        // A hue outside 0..1 still lands on the colour wheel.
        let wrapped = trace_colour(1.5, 0.5);
        assert_eq!(wrapped, trace_colour(0.5, 0.5));
        // The same hex strings the web traceColour() returns.
        assert_eq!(colour_hex(trace_colour(0.0, 0.0)), "#310202");
        assert_eq!(colour_hex(trace_colour(0.5, 0.5)), "#07a6a6");
        assert_eq!(colour_hex(trace_colour(0.34, 0.72)), "#09da11");
        // Rainbow arcs are coloured at every brightness, not white.
        for arc in [0usize, 7, 15, 23, 31] {
            let c = rainbow_colour(arc, 32, 0.72);
            let max = c.r().max(c.g()).max(c.b());
            let min = c.r().min(c.g()).min(c.b());
            assert!(max - min > 80, "arc {arc} colour {c:?}");
            assert!(max < 250, "arc {arc} clipped to white: {c:?}");
        }
    }
}
