//! The Voice card's engine figure, ported from `src/graphs.ts` (`voiceWidget`).
//!
//! Each of Plaits' twenty-four engines gets its own picture drawn from the
//! macros that shape it: the VCF's response behind its saw, the FM banks, the
//! additive partials, the drum bodies, and the real wavetable frames for the
//! wavetable engine. The wavetable screen is also a control: dragging across it
//! sets MORPH and dragging up or down sets TIMBRE, the two axes of the table.
//! Every other engine screen is read-only.

use super::*;
use crate::model::VoiceModel;
use egui::{pos2, Align2, Color32, CornerRadius, Pos2, Rect, Sense, Shape, Stroke, StrokeKind, Vec2};
use std::sync::OnceLock;

/// Short names, keyed by the engine list so a rename cannot reorder the tags.
const ENGINE_SHORT: [&str; 24] = [
    "VA VCF",
    "PHASE DIST",
    "6-OP A",
    "6-OP B",
    "6-OP C",
    "WAVE TERRAIN",
    "STRING MACHINE",
    "CHIPTUNE",
    "CLASSIC",
    "WAVESHAPING",
    "2-OP FM",
    "GRANULAR",
    "ADDITIVE",
    "WAVETABLE",
    "CHORD",
    "SPEECH",
    "SWARM",
    "FILTER NOISE",
    "PARTICLES",
    "INHARMONIC",
    "MODAL",
    "BASS DRUM",
    "SNARE",
    "HI-HAT",
];

const FM2_RATIOS: [f32; 8] = [0.5, 1.0, 1.5, 2.0, 2.5, 3.0, 4.0, 5.0];

/// Chord names and their notes in semitones, matching the web figure.
const CHORDS: [(&str, [f32; 4]); 7] = [
    ("MAJOR", [0.0, 4.0, 7.0, 12.0]),
    ("MINOR", [0.0, 3.0, 7.0, 12.0]),
    ("SUS4", [0.0, 5.0, 7.0, 12.0]),
    ("DIM", [0.0, 3.0, 6.0, 12.0]),
    ("AUG", [0.0, 4.0, 8.0, 12.0]),
    ("MAJ7", [0.0, 4.0, 7.0, 11.0]),
    ("MIN7", [0.0, 3.0, 7.0, 10.0]),
];

#[derive(Clone, Copy)]
struct Colors {
    accent: Color32,
    accent2: Color32,
    dim: Color32,
    line: Color32,
}

fn colors() -> Colors {
    let c = pal();
    Colors {
        accent: c.accent,
        accent2: c.accent_2,
        dim: c.dim,
        line: c.line,
    }
}

fn mix(a: Color32, b: Color32, t: f32) -> Color32 {
    let t = t.clamp(0.0, 1.0);
    let f = |x: u8, y: u8| -> u8 { (x as f32 + (y as f32 - x as f32) * t).round() as u8 };
    Color32::from_rgb(f(a.r(), b.r()), f(a.g(), b.g()), f(a.b(), b.b()))
}

fn hash01(n: f32) -> f32 {
    let x = ((n as f64) * 127.1 + 311.7).sin() * 43758.5453;
    (x - x.floor()) as f32
}

fn clamp_unit(v: f64) -> f32 {
    if v.is_finite() {
        v.clamp(0.0, 1.0) as f32
    } else {
        0.0
    }
}

#[derive(Clone, Copy)]
struct PlotBox {
    x: f32,
    y: f32,
    w: f32,
    h: f32,
}

impl PlotBox {
    fn shifted(self, x: f32, y: f32, w: f32, h: f32) -> PlotBox {
        PlotBox { x, y, w, h }
    }
}

/// Draw one sampled curve across a plot box, optionally filled down to the
/// centre line.
fn trace(
    p: &egui::Painter,
    b: PlotBox,
    sample: impl Fn(f32) -> f32,
    color: Color32,
    width: f32,
    filled: bool,
) {
    let center = b.y + b.h / 2.0;
    let amp = b.h * 0.42;
    let mut pts: Vec<Pos2> = Vec::with_capacity(221);
    for i in 0..=220 {
        let ph = i as f32 / 220.0;
        let v = sample(ph).clamp(-1.0, 1.0);
        pts.push(pos2(b.x + ph * b.w, center - v * amp));
    }
    if filled {
        let mut poly = Vec::with_capacity(pts.len() + 2);
        poly.extend_from_slice(&pts);
        poly.push(pos2(b.x + b.w, center));
        poly.push(pos2(b.x, center));
        p.add(Shape::Path(egui::epaint::PathShape {
            points: poly,
            closed: true,
            fill: with_alpha(color, 30),
            stroke: Stroke::NONE.into(),
        }));
    }
    p.add(Shape::line(pts, Stroke::new(width, color)));
}

/// Draw a bar chart whose bars rise from the bottom of the box.
fn bars(p: &egui::Painter, b: PlotBox, values: &[f32], color: Color32) {
    if values.is_empty() {
        return;
    }
    let gap = if values.len() > 24 { 1.0 } else { 2.0 };
    let bw = ((b.w - gap * (values.len() as f32 - 1.0)) / values.len() as f32).max(0.6);
    let base = b.y + b.h;
    for (i, &v) in values.iter().enumerate() {
        let v = v.clamp(0.0, 1.0);
        let height = (v * b.h).max(1.0);
        let alpha = (0.22 + v * 0.68).clamp(0.0, 1.0);
        let r = Rect::from_min_size(
            pos2(b.x + i as f32 * (bw + gap), base - height),
            Vec2::new(bw, height),
        );
        p.rect_filled(r, CornerRadius::ZERO, with_alpha(color, (alpha * 255.0) as u8));
    }
}

/// Draw the engine's screen. Returns the new `(morph, timbre)` when the
/// wavetable engine was dragged.
pub(crate) fn engine_figure(ui: &mut egui::Ui, model: &VoiceModel) -> Option<(f64, f64)> {
    let w = ui.available_width().max(80.0);
    let (rect, resp) = ui.allocate_exact_size(Vec2::new(w, 158.0), Sense::click_and_drag());
    let engine = (model.engine.min(23)) as usize;
    let mut scan: Option<(f64, f64)> = None;
    if engine == 13 {
        if let Some(pos) = resp.interact_pointer_pos() {
            if resp.clicked() || resp.dragged() {
                let x = ((pos.x - rect.left()) / rect.width().max(1.0)).clamp(0.0, 1.0) as f64;
                let y = (1.0 - (pos.y - rect.top()) / rect.height().max(1.0)).clamp(0.0, 1.0) as f64;
                let morph = (x * 100.0).round() / 100.0;
                let timbre = (y * 100.0).round() / 100.0;
                if (morph - model.morph).abs() > 0.004 || (timbre - model.timbre).abs() > 0.004 {
                    scan = Some((morph, timbre));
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
    }
    let resp = resp.on_hover_text(
        "The voice's engine figure. On the wavetable, drag across to scan MORPH and up or down to set TIMBRE.",
    );

    let c = colors();
    let p = ui.painter().with_clip_rect(rect);
    p.rect_filled(rect, CornerRadius::same(5), pal().pat_bg);
    p.rect_stroke(
        rect,
        CornerRadius::same(5),
        Stroke::new(1.0_f32, c.line),
        StrokeKind::Inside,
    );

    let h1 = clamp_unit(model.harmonics);
    let t2 = clamp_unit(model.timbre);
    let t3 = clamp_unit(model.morph);
    let bx = rect.left() + 13.0;
    let by = rect.top() + 25.0;
    let bw = (rect.width() - 26.0).max(20.0);
    let bh = (rect.height() - 49.0).max(20.0);
    let b = PlotBox { x: bx, y: by, w: bw, h: bh };

    if engine != 13 {
        p.line_segment(
            [pos2(b.x, b.y + b.h / 2.0), pos2(b.x + b.w, b.y + b.h / 2.0)],
            Stroke::new(1.0_f32, with_alpha(c.line, 153)),
        );
    }

    draw_engine(&p, b, engine, h1, t2, t3, &c);

    let reading = voice_readout(engine, model);
    p.text(
        pos2(rect.left() + 8.0, rect.top() + 6.0),
        Align2::LEFT_TOP,
        ENGINE_SHORT[engine],
        mono(9.0),
        c.accent,
    );
    p.text(
        pos2(rect.right() - 8.0, rect.top() + 6.0),
        Align2::RIGHT_TOP,
        reading,
        mono(9.0),
        pal().dim_2,
    );
    let foot_left = format!(
        "H {}% · T {}% · M {}%",
        (h1 * 100.0).round(),
        (t2 * 100.0).round(),
        (t3 * 100.0).round()
    );
    p.text(
        pos2(rect.left() + 8.0, rect.bottom() - 5.0),
        Align2::LEFT_BOTTOM,
        foot_left,
        mono(8.5),
        pal().text_2,
    );
    if engine == 13 {
        p.text(
            pos2(rect.right() - 8.0, rect.bottom() - 5.0),
            Align2::RIGHT_BOTTOM,
            "drag to scan",
            mono(8.5),
            pal().dim_3,
        );
    }
    let _ = resp;
    scan
}

fn draw_engine(
    p: &egui::Painter,
    box_: PlotBox,
    engine: usize,
    h1: f32,
    t2: f32,
    t3: f32,
    c: &Colors,
) {
    let tau = std::f32::consts::TAU;
    match engine {
        0 => {
            // Virtual analog VCF: the response behind the saw it is filtering.
            let cutoff = 0.06 + h1 * 0.86;
            let res = t2;
            trace(
                p,
                box_,
                |ph| {
                    let f = 0.01 + ph * 0.99;
                    let body = 1.0 / (1.0 + (f / cutoff.max(0.02)).powi(4));
                    let peak = (-((f - cutoff) / (0.025 + 0.07 * (1.0 - res))).powi(2)).exp();
                    ((body + peak * res * 1.8) * 2.0 - 1.0).clamp(-1.0, 1.0)
                },
                with_alpha(c.accent2, 140),
                1.2,
                false,
            );
            trace(
                p,
                box_,
                |ph| (2.0 * (ph - (ph + 0.5).floor())) * (0.6 + 0.4 * t3),
                c.accent,
                2.2,
                true,
            );
        }
        1 => {
            // Phase distortion: the phase bends, the pitch does not.
            let warp = 0.08 + t2 * 0.82;
            trace(
                p,
                box_,
                |ph| (ph * tau).sin(),
                with_alpha(c.dim, 90),
                1.0,
                false,
            );
            trace(
                p,
                box_,
                |ph| {
                    let q = ph + (ph * tau).sin() * warp * 0.18;
                    (q * tau).sin()
                },
                c.accent,
                2.2,
                true,
            );
        }
        2 | 3 | 4 => {
            // Six-op FM: a bank of operators under the wave they make.
            let bank = engine - 2;
            let ratios: [[f32; 6]; 3] = [
                [1.0, 2.0, 3.0, 4.0, 5.0, 6.0],
                [1.0, 1.5, 2.0, 3.0, 4.0, 6.0],
                [1.0, 2.0, 2.5, 3.0, 4.5, 6.0],
            ];
            let ratios = ratios[bank];
            let wave_box = box_.shifted(box_.x, box_.y, box_.w, box_.h * 0.62);
            let op_box = box_.shifted(box_.x, box_.y + box_.h * 0.72, box_.w, box_.h * 0.24);
            trace(
                p,
                wave_box,
                |ph| ((ph * tau + h1 * 2.4 * (ph * tau * ratios[1]).sin()) * 0.9).sin(),
                c.accent,
                1.8,
                true,
            );
            let levels: Vec<f32> = (0..6)
                .map(|i| 0.16 + 0.74 * (i as f32 * 1.4 + t2 * 2.8).sin().abs())
                .collect();
            bars(p, op_box, &levels, c.accent2);
        }
        5 => {
            // Wave terrain: a wire landscape and the line that reads it.
            let rows = 11;
            let cols = 20;
            for r in 0..rows {
                let z = r as f32 / (rows - 1) as f32;
                let mut pts = Vec::with_capacity(cols + 1);
                for cc in 0..=cols {
                    let x = cc as f32 / cols as f32;
                    let y = (x * 6.0 + z * 3.0 + h1 * 4.0).sin() * 0.55
                        + (x * 3.0 - z * 5.0).cos() * 0.45;
                    let px = box_.x + x * box_.w;
                    let py = box_.y + box_.h * 0.30 + z * box_.h * 0.46
                        - y * box_.h * 0.22 * (0.65 + t2);
                    pts.push(pos2(px, py));
                }
                let base = if r % 2 == 0 { c.accent2 } else { c.accent };
                let a = (0.16 + 0.3 * (1.0 - z)).clamp(0.0, 1.0);
                p.add(Shape::line(pts, Stroke::new(1.0_f32, with_alpha(base, (a * 255.0) as u8))));
            }
            let scan = box_.x + box_.w * (0.16 + t3 * 0.68);
            p.line_segment(
                [
                    pos2(scan, box_.y + box_.h * 0.2),
                    pos2(scan, box_.y + box_.h * 0.86),
                ],
                Stroke::new(1.5_f32, with_alpha(c.accent, 204)),
            );
        }
        6 => {
            // String machine: three players slightly apart, as an ensemble.
            for i in 0..3 {
                let f = i as f32;
                let detune = (f - 1.0) * (0.01 + h1 * 0.05);
                trace(
                    p,
                    box_,
                    move |ph| ((ph * (1.0 + detune) + f * 0.018) * tau).sin(),
                    with_alpha(
                        mix(c.accent2, c.accent, f / 2.0),
                        if i == 1 { 242 } else { 128 },
                    ),
                    if i == 1 { 2.0 } else { 1.1 },
                    false,
                );
            }
        }
        7 => {
            // Chiptune: a pulse with a short arpeggio under it.
            let notes = [0.0f32, 4.0, 7.0, 12.0, 7.0, 4.0, 0.0, -5.0];
            let step = ((h1 * notes.len() as f32).floor() as usize).min(notes.len() - 1);
            let freq = 2.0f32.powf(notes[step] / 12.0);
            let duty = 0.14 + t2 * 0.46;
            trace(
                p,
                box_,
                move |ph| {
                    if (ph * freq * 2.0) % 1.0 < duty {
                        0.85
                    } else {
                        -0.85
                    }
                },
                c.accent,
                2.2,
                true,
            );
            trace(
                p,
                box_,
                move |ph| {
                    if (ph * freq * 4.0) % 1.0 < duty {
                        0.4
                    } else {
                        -0.4
                    }
                },
                with_alpha(c.accent2, 128),
                1.0,
                false,
            );
        }
        8 => {
            // Classic waveforms: the saw and square crossfade.
            let saw = |ph: f32| 2.0 * (ph - (ph + 0.5).floor());
            let square = |ph: f32| if (ph * tau).sin() >= 0.0 { 1.0 } else { -1.0 };
            trace(
                p,
                box_,
                move |ph| saw(ph) * (1.0 - t3) + square(ph) * t3,
                c.accent,
                2.2,
                true,
            );
            trace(
                p,
                box_,
                |ph| (ph * tau * 2.0).sin() * 0.28,
                with_alpha(c.accent2, 128),
                1.0,
                false,
            );
        }
        9 => {
            // Waveshaping: the fold is the picture.
            trace(
                p,
                box_,
                |ph| (ph * tau).sin(),
                with_alpha(c.dim, 90),
                1.0,
                false,
            );
            let drive = 1.0 + h1 * 9.0;
            trace(
                p,
                box_,
                move |ph| {
                    let x = (ph * tau).sin() * drive;
                    ((((x + 1.0) % 4.0) + 4.0) % 4.0 - 2.0).abs() - 1.0
                },
                c.accent,
                2.2,
                true,
            );
        }
        10 => {
            // Two-operator FM: carrier and modulator, in one trace.
            let ratio = FM2_RATIOS[((h1 * FM2_RATIOS.len() as f32).floor() as usize).min(7)];
            let index = 0.15 + t2 * 5.5;
            trace(
                p,
                box_,
                move |ph| (ph * tau * ratio).sin() * 0.3,
                with_alpha(c.accent2, 140),
                1.0,
                false,
            );
            trace(
                p,
                box_,
                move |ph| (ph * tau + index * (ph * tau * ratio).sin()).sin(),
                c.accent,
                2.2,
                true,
            );
        }
        11 => {
            // Granular formant: grains drift through three formant bands.
            for i in 0..3 {
                let y = box_.y + box_.h * (0.32 + i as f32 * 0.18);
                let band = if i == 1 { c.accent } else { c.accent2 };
                p.rect_filled(
                    Rect::from_min_size(pos2(box_.x, y - 4.0), Vec2::new(box_.w, 8.0)),
                    CornerRadius::ZERO,
                    with_alpha(band, 26),
                );
            }
            for i in 0..80 {
                let seed = hash01(i as f32 * 3.7);
                let px = box_.x + ((seed + t3 * 0.2) % 1.0) * box_.w;
                let py = box_.y + box_.h * (0.2 + hash01(i as f32 * 5.1) * 0.62);
                let base = if i % 3 == 0 { c.accent } else { c.accent2 };
                let a = 0.18 + hash01(i as f32) * 0.55;
                p.circle_filled(
                    pos2(px, py),
                    0.8 + hash01(i as f32 * 1.7) * 2.0,
                    with_alpha(base, (a * 255.0) as u8),
                );
            }
        }
        12 => {
            // Harmonic additive: the partials are the instrument.
            let count = 4 + (t2 * 20.0).floor() as usize;
            let mut values = Vec::with_capacity(count);
            for i in 0..count {
                let v = (1.0 / (i as f32 + 1.0)).powf(1.35 - h1 * 0.8)
                    * (0.45 + 0.55 * (i as f32 * 0.55 + t2 * 2.4).sin().abs());
                values.push(v);
            }
            let bar_box = box_.shifted(box_.x, box_.y + box_.h * 0.08, box_.w, box_.h * 0.78);
            bars(p, bar_box, &values, c.accent);
        }
        13 => {
            draw_wavetable(p, box_, h1, t2, t3, c);
        }
        14 => {
            // Chord: four notes, strummed, over the interval that names them.
            let chord = CHORDS[((h1 * CHORDS.len() as f32).floor() as usize).min(CHORDS.len() - 1)];
            for (i, &degree) in chord.1.iter().enumerate() {
                let freq = 2.0f32.powf(degree / 12.0);
                let y = box_.y + box_.h * 0.24 + i as f32 * box_.h * 0.14;
                let lane = box_.shifted(box_.x, y, box_.w, box_.h * 0.26);
                let fi = i as f32;
                trace(
                    p,
                    lane,
                    move |ph| ((ph * freq + fi * 0.025) * tau).sin() * (0.75 - fi * 0.1),
                    with_alpha(mix(c.accent2, c.accent, fi / 3.0), 204),
                    1.35,
                    false,
                );
            }
        }
        15 => {
            // Speech: a vowel's formants, plus the pulse that excites them.
            let formants: [[f32; 3]; 5] = [
                [800.0, 1150.0, 2900.0],
                [400.0, 1600.0, 2700.0],
                [300.0, 2300.0, 3000.0],
                [450.0, 800.0, 2830.0],
                [325.0, 700.0, 2530.0],
            ];
            let vowel = ((t3 * 5.0).floor() as usize).min(4);
            let peaks = formants[vowel];
            let spec_box = box_.shifted(box_.x, box_.y, box_.w, box_.h * 0.65);
            trace(
                p,
                spec_box,
                move |ph| {
                    let mut v = 0.0;
                    for f in peaks {
                        v += (-((ph * 4000.0 - f) / (180.0 + t2 * 180.0)).powi(2)).exp();
                    }
                    v.min(1.0)
                },
                c.accent,
                2.0,
                true,
            );
            let pulse_box = box_.shifted(box_.x, box_.y + box_.h * 0.72, box_.w, box_.h * 0.18);
            trace(
                p,
                pulse_box,
                |ph| if (ph * 14.0) % 1.0 < 0.12 { 0.9 } else { -0.9 },
                with_alpha(c.accent2, 179),
                1.0,
                false,
            );
        }
        16 => {
            // Swarm: saws detuned around the note until they beat.
            let n = 14;
            for i in 0..n {
                let fi = i as f32;
                let detune = (fi / (n - 1) as f32 - 0.5) * (0.005 + h1 * 0.11);
                trace(
                    p,
                    box_,
                    move |ph| {
                        let x = (ph * (1.0 + detune) + fi * 0.009) % 1.0;
                        2.0 * (x - (x + 0.5).floor())
                    },
                    with_alpha(mix(c.accent2, c.accent, fi / (n - 1) as f32), 71),
                    0.85,
                    false,
                );
            }
        }
        17 => {
            // Filtered noise: bins under a moving corner.
            let cutoff = 0.08 + h1 * 0.84;
            let bins = 56;
            let mut values = Vec::with_capacity(bins);
            for i in 0..bins {
                let f = i as f32 / (bins - 1) as f32;
                let shape = 1.0 / (1.0 + (f / cutoff.max(0.03)).powi(4));
                values.push(hash01(i as f32 * 7.0) * shape * (0.65 + 0.35 * t2));
            }
            bars(p, box_, &values, c.accent2);
            let mut pts = Vec::with_capacity(bins);
            for i in 0..bins {
                let f = i as f32 / (bins - 1) as f32;
                let shape = 1.0 / (1.0 + (f / cutoff.max(0.03)).powi(4));
                pts.push(pos2(
                    box_.x + f * box_.w,
                    box_.y + box_.h * 0.9 - box_.h * 0.8 * shape,
                ));
            }
            p.add(Shape::line(pts, Stroke::new(1.5_f32, with_alpha(c.accent, 204))));
        }
        18 => {
            // Particle noise: a field of short lives.
            for i in 0..100 {
                let fi = i as f32;
                let seed = hash01(fi * 4.3);
                let px = box_.x + ((seed + t3 * 0.2) % 1.0) * box_.w;
                let py = box_.y + hash01(fi * 8.7) * box_.h;
                let trail = 2.0 + hash01(fi * 3.3) * 12.0 * (0.3 + h1);
                let base = if i % 4 == 0 { c.accent } else { c.accent2 };
                let a = 0.15 + hash01(fi) * 0.5;
                p.line_segment(
                    [pos2(px - trail, py), pos2(px, py)],
                    Stroke::new(
                        0.7 + hash01(fi * 1.3) * 1.4,
                        with_alpha(base, (a * 255.0) as u8),
                    ),
                );
            }
        }
        19 => {
            // Inharmonic string: modes that do not line up.
            trace(
                p,
                box_,
                move |ph| {
                    let mut v = 0.0;
                    for mode in 0..5 {
                        let m = mode as f32;
                        v += (ph * tau * (m + 1.0) * (1.0 + m * 0.015 * (1.0 + t2))).sin()
                            * (-m * 0.55).exp();
                    }
                    v * 0.55
                },
                c.accent,
                2.0,
                true,
            );
        }
        20 => {
            // Modal resonator: eight modes, struck and left to ring.
            let values: Vec<f32> = (0..8)
                .map(|i| {
                    let fi = i as f32;
                    0.82f32.powf(fi) * (0.35 + 0.65 * (fi * 0.9 + h1 * 2.2).sin().abs())
                })
                .collect();
            bars(p, box_, &values, c.accent);
        }
        21 => {
            // Bass drum: a fast pitch drop and a body that decays.
            trace(
                p,
                box_,
                move |ph| (ph * tau * 9.0).sin() * (-ph * 4.0).exp() * (0.5 + h1 * 0.5),
                c.accent,
                2.0,
                true,
            );
        }
        22 => {
            // Snare: body and noise together.
            trace(
                p,
                box_,
                move |ph| {
                    (ph * tau * 7.0).sin() * 0.45
                        + (hash01((ph * 300.0).floor()) * 2.0 - 1.0) * (0.3 + h1 * 0.55)
                },
                c.accent,
                1.4,
                false,
            );
        }
        23 => {
            // Hi-hat: a short metallic burst, repeated.
            trace(
                p,
                box_,
                move |ph| {
                    (ph * tau * 37.0).sin() * 0.35
                        + (hash01((ph * 320.0).floor()) * 2.0 - 1.0) * 0.35
                },
                with_alpha(c.accent2, 230),
                1.25,
                false,
            );
        }
        _ => {}
    }
}

/* --------------------------------------------------------------- wavetable */

/// HARMONICS selects one of seven bank boundaries, and the DSP folds the upper
/// half back over the lower: z above 3 counts down from B instead of on.
fn wavetable_banks(harmonics: f32) -> (usize, usize, f32) {
    let z = harmonics.clamp(0.0, 1.0) * 6.9999;
    let z0 = (z.floor() as usize).min(6);
    let z1 = z0 + 1;
    let b0 = if z0 >= 4 { 7 - z0 } else { z0 };
    let b1 = if z1 >= 4 { 7 - z1 } else { z1 };
    (b0, b1, z - z0 as f32)
}

fn draw_wavetable(p: &egui::Painter, box_: PlotBox, h1: f32, t2: f32, t3: f32, c: &Colors) {
    let (bank0, bank1, zf) = wavetable_banks(h1);
    let x = t2.clamp(0.0, 1.0) * 6.9999;
    let y_now = t3.clamp(0.0, 1.0) * 6.9999;
    let wave_at = |y: f32, ph: f32| -> f32 {
        let a = read_wave(bank0 as i32, x, y, ph);
        let b = read_wave(bank1 as i32, x, y, ph);
        a + (b - a) * zf
    };

    // A shallow floor under the stack: enough to read as a room, not a grid.
    for i in 0..7 {
        let y = box_.y + box_.h * 0.58 + i as f32 * box_.h * 0.052;
        let a = (0.35 - i as f32 * 0.035).max(0.0);
        p.line_segment(
            [pos2(box_.x, y), pos2(box_.x + box_.w, y)],
            Stroke::new(1.0_f32, with_alpha(c.line, (a * 255.0) as u8)),
        );
    }

    // The stack recedes up and to the right; each frame is a slice of the table
    // at one MORPH column.
    for i in 0..8 {
        let d = i as f32 / 7.0;
        let fw = box_.w * (0.58 + 0.22 * d);
        let fh = box_.h * (0.58 + 0.22 * d);
        let fx = box_.x + (1.0 - d) * box_.w * 0.22;
        let fy = box_.y + d * box_.h * 0.18;
        let color = with_alpha(mix(c.accent2, c.accent, d), ((0.09 + 0.4 * d) * 255.0) as u8);
        let y = (i as f32 / 7.0) * 6.9999;
        wavetable_frame(
            p,
            fx,
            fy,
            fw,
            fh,
            |ph| wave_at(y, ph),
            color,
            0.75 + 0.85 * d,
            false,
            Some(with_alpha(c.accent2, ((0.018 + 0.03 * d) * 255.0) as u8)),
        );
    }

    // The frame under MORPH, at its own fractional depth, drawn last.
    let d = (y_now / 6.9999).clamp(0.0, 1.0);
    let fw = box_.w * (0.58 + 0.22 * d);
    let fh = box_.h * (0.58 + 0.22 * d);
    let fx = box_.x + (1.0 - d) * box_.w * 0.22;
    let fy = box_.y + d * box_.h * 0.18;

    // A faint pane around the current slice, with the phase quarters on it.
    let pane = Rect::from_min_size(pos2(fx, fy), Vec2::new(fw, fh));
    p.rect_stroke(
        pane,
        CornerRadius::ZERO,
        Stroke::new(1.0_f32, with_alpha(c.line, 128)),
        StrokeKind::Inside,
    );
    for q in 1..4 {
        let qx = fx + fw * q as f32 / 4.0;
        p.line_segment(
            [pos2(qx, fy), pos2(qx, fy + fh)],
            Stroke::new(1.0_f32, with_alpha(c.line, 71)),
        );
    }
    p.line_segment(
        [pos2(fx, fy + fh / 2.0), pos2(fx + fw, fy + fh / 2.0)],
        Stroke::new(1.0_f32, with_alpha(c.line, 71)),
    );

    let bright = mix(c.accent, Color32::WHITE, 0.35);
    wavetable_frame(
        p,
        fx,
        fy,
        fw,
        fh,
        |ph| wave_at(y_now, ph),
        mix(c.accent2, bright, 0.6),
        2.1,
        true,
        Some(with_alpha(c.accent, 16)),
    );

    // The four banks as a small stack of marks, so HARMONICS has a visible home.
    for b in 0..4 {
        let active = b == bank0 || (zf > 0.01 && b == bank1);
        let color = if active { c.accent } else { with_alpha(c.dim, 77) };
        p.rect_filled(
            Rect::from_min_size(
                pos2(box_.x, box_.y + 4.0 + b as f32 * 7.0),
                Vec2::new(if active { 7.0 } else { 4.0 }, 2.0),
            ),
            CornerRadius::ZERO,
            color,
        );
    }
}

#[allow(clippy::too_many_arguments)]
fn wavetable_frame(
    p: &egui::Painter,
    x: f32,
    y: f32,
    w: f32,
    h: f32,
    sample: impl Fn(f32) -> f32,
    color: Color32,
    width: f32,
    strong: bool,
    fill_color: Option<Color32>,
) {
    let center = y + h / 2.0;
    let amp = h * 0.4;
    let mut pts: Vec<Pos2> = Vec::with_capacity(181);
    for i in 0..=180 {
        let ph = i as f32 / 180.0;
        let px = x + ph * w;
        let py = center - sample(ph).clamp(-1.0, 1.0) * amp;
        pts.push(pos2(px, py));
    }
    if strong {
        p.add(Shape::line(pts.clone(), Stroke::new(width, color)));
    }
    if strong || fill_color.is_some() {
        let mut poly = pts.clone();
        poly.push(pos2(x + w, center));
        poly.push(pos2(x, center));
        let fill = fill_color.unwrap_or(with_alpha(Color32::WHITE, 16));
        p.add(Shape::Path(egui::epaint::PathShape {
            points: poly,
            closed: true,
            fill,
            stroke: Stroke::NONE.into(),
        }));
    }
    if !strong {
        p.add(Shape::line(pts, Stroke::new(width, color)));
    }
}

/// The 192 frames of the vendored Plaits table (192 × 128 i16, little-endian,
/// base64), read from the same generated file the web app imports.
fn wavetable_data() -> &'static [i16] {
    static DATA: OnceLock<Vec<i16>> = OnceLock::new();
    DATA.get_or_init(|| {
        let src = include_str!("../../../src/wavetable-data.ts");
        let mut b64 = String::new();
        for line in src.lines() {
            let line = line.trim();
            if line.starts_with("//") {
                continue;
            }
            let mut inside = false;
            for ch in line.chars() {
                if ch == '\'' {
                    inside = !inside;
                } else if inside {
                    b64.push(ch);
                }
            }
        }
        let bytes = b64_decode(&b64);
        bytes
            .chunks_exact(2)
            .map(|c| i16::from_le_bytes([c[0], c[1]]))
            .collect()
    })
}

fn b64_decode(s: &str) -> Vec<u8> {
    let val = |b: u8| -> Option<u32> {
        match b {
            b'A'..=b'Z' => Some((b - b'A') as u32),
            b'a'..=b'z' => Some((b - b'a' + 26) as u32),
            b'0'..=b'9' => Some((b - b'0' + 52) as u32),
            b'+' => Some(62),
            b'/' => Some(63),
            _ => None,
        }
    };
    let mut out = Vec::with_capacity(s.len() / 4 * 3);
    let mut acc: u32 = 0;
    let mut bits = 0u32;
    for b in s.bytes() {
        if b == b'=' {
            break;
        }
        if let Some(v) = val(b) {
            acc = (acc << 6) | v;
            bits += 6;
            if bits >= 8 {
                bits -= 8;
                out.push((acc >> bits) as u8);
            }
        }
    }
    out
}

/// One 128-sample frame, with the same smooth tap the DSP uses between samples.
fn sample_wave(frame: i32, ph: f32) -> f32 {
    let data = wavetable_data();
    let base = (frame.rem_euclid(192) * 128) as usize;
    let pos = ph * 128.0;
    let floor = pos.floor();
    let i = (floor as i32).rem_euclid(128) as usize;
    let f = pos - floor;
    let at = |k: i32| -> f32 { data[base + k.rem_euclid(128) as usize] as f32 / 32768.0 };
    let y0 = at(i as i32 - 1);
    let y1 = at(i as i32);
    let y2 = at(i as i32 + 1);
    let y3 = at(i as i32 + 2);
    let a = -0.5 * y0 + 1.5 * y1 - 1.5 * y2 + 0.5 * y3;
    let b = y0 - 2.5 * y1 + 2.0 * y2 - 0.5 * y3;
    let c = -0.5 * y0 + 0.5 * y2;
    ((a * f + b) * f + c) * f + y1
}

/// The engine's read of one frame. Bank D multiplies the frame sum by 101, the
/// semi-random permutation the DSP uses, then wraps to 192.
fn read_wave(bank: i32, x: f32, y: f32, ph: f32) -> f32 {
    let x0 = x.floor().min(7.0) as i32;
    let x1 = (x0 + 1).min(7);
    let y0 = y.floor().min(7.0) as i32;
    let y1 = (y0 + 1).min(7);
    let xf = x - x0 as f32;
    let yf = y - y0 as f32;
    let r = if bank == 3 { 101 } else { 1 };
    let a = sample_wave((x0 + y0 * 8 + bank * 64) * r, ph);
    let b = sample_wave((x1 + y0 * 8 + bank * 64) * r, ph);
    let cc = sample_wave((x0 + y1 * 8 + bank * 64) * r, ph);
    let d = sample_wave((x1 + y1 * 8 + bank * 64) * r, ph);
    let ab = a + (b - a) * xf;
    let cd = cc + (d - cc) * xf;
    ab + (cd - ab) * yf
}

fn pct(v: f64) -> String {
    format!("{}%", (clamp_unit(v) * 100.0).round())
}

/// The one-line readout under an engine's name, word for word from `src/graphs.ts`.
pub(crate) fn voice_readout(engine: usize, m: &VoiceModel) -> String {
    match engine {
        0 => format!("CUTOFF {} · RES {}", pct(m.harmonics), pct(m.timbre)),
        1 => format!("WARP {}", pct(m.timbre)),
        2 => "BANK A · 6 OPS".into(),
        3 => "BANK B · 6 OPS".into(),
        4 => "BANK C · 6 OPS".into(),
        5 => format!("TERRAIN {}", pct(m.morph)),
        6 => format!("ENSEMBLE {}", pct(m.harmonics)),
        7 => format!("DUTY {}", pct(m.timbre)),
        8 => format!("{}% SQUARE", (clamp_unit(m.morph) * 100.0).round()),
        9 => format!("FOLD {}", pct(m.harmonics)),
        10 => {
            let idx = ((clamp_unit(m.harmonics) * FM2_RATIOS.len() as f32).floor() as usize).min(7);
            format!("RATIO {:.1} · INDEX {}", FM2_RATIOS[idx], pct(m.timbre))
        }
        11 => format!("FORMANT {}", pct(m.morph)),
        12 => format!("PARTIALS {}", 4 + (clamp_unit(m.timbre) * 20.0).floor() as usize),
        13 => {
            let (b0, b1, zf) = wavetable_banks(clamp_unit(m.harmonics));
            let names = ['A', 'B', 'C', 'D'];
            let first = names[b0];
            let second = names[b1];
            let bank = if second != first && zf > 0.01 {
                format!("{first}–{second}")
            } else {
                format!("{first}")
            };
            format!(
                "BANK {bank} · ROW {}/8",
                (clamp_unit(m.timbre) * 7.0).round() as usize + 1
            )
        }
        14 => {
            let chord = CHORDS[((clamp_unit(m.harmonics) * CHORDS.len() as f32).floor() as usize)
                .min(CHORDS.len() - 1)];
            format!("CHORD {}", chord.0)
        }
        15 => {
            let vowels = ['A', 'E', 'I', 'O', 'U'];
            format!(
                "VOWEL {}",
                vowels[((clamp_unit(m.morph) * 5.0).floor() as usize).min(4)]
            )
        }
        16 => format!("DETUNE {}", pct(m.harmonics)),
        17 => format!("CUTOFF {}", pct(m.harmonics)),
        18 => format!("DENSITY {}", pct(m.harmonics)),
        19 => format!("INHARMONIC {}", pct(m.timbre)),
        20 => format!("MODES 8 · DECAY {}", pct(m.decay)),
        21 => format!("PITCH {} · DECAY {}", pct(m.harmonics), pct(m.decay)),
        22 => format!("NOISE {} · BODY {}", pct(m.harmonics), pct(m.timbre)),
        23 => format!("METAL {}", pct(m.harmonics)),
        _ => String::new(),
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn the_wavetable_holds_all_192_real_frames() {
        let data = wavetable_data();
        assert_eq!(data.len(), 192 * 128);
        assert!(data.iter().any(|&s| s != 0), "frames are real samples");
        // Every engine's tag and readout exist, and the bank folding matches the
        // web figure's description: 0..3 forward, 4..6 back down.
        assert_eq!(ENGINE_SHORT.len(), 24);
        assert_eq!(wavetable_banks(0.0), (0, 1, 0.0));
        let (b0, b1, _) = wavetable_banks(0.5); // z = 3.49995
        assert_eq!((b0, b1), (3, 3));
        let (b0, b1, zf) = wavetable_banks(0.6); // z = 4.19994: D folded back to C
        assert_eq!((b0, b1), (3, 2));
        assert!((zf - 0.19994).abs() < 1e-3);
        let (b0, b1, zf) = wavetable_banks(1.0); // z = 6.9999: B to A
        assert_eq!((b0, b1), (1, 0));
        assert!(zf > 0.99);
    }

    #[test]
    fn engine_readouts_match_the_figure() {
        let mut m = VoiceModel::default();
        m.engine = 13;
        m.harmonics = 0.0;
        m.timbre = 0.0;
        m.morph = 0.0;
        assert_eq!(voice_readout(13, &m), "BANK A · ROW 1/8");
        m.harmonics = 0.6;
        m.timbre = 5.0 / 7.0;
        assert_eq!(voice_readout(13, &m), "BANK D–C · ROW 6/8");
        m.engine = 10;
        m.harmonics = 0.0;
        m.timbre = 0.5;
        assert_eq!(voice_readout(10, &m), "RATIO 0.5 · INDEX 50%");
        m.engine = 15;
        m.morph = 0.99;
        assert_eq!(voice_readout(15, &m), "VOWEL U");
        m.engine = 23;
        m.harmonics = 0.25;
        assert_eq!(voice_readout(23, &m), "METAL 25%");
    }

    #[test]
    fn base64_and_hash_helpers_are_stable() {
        assert_eq!(b64_decode("QUJD"), b"ABC");
        assert_eq!(b64_decode("QQ=="), b"A");
        let h = hash01(3.0);
        assert!((0.0..1.0).contains(&h));
    }
}
