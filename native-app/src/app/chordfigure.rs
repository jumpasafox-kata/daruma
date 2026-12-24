//! The live centre figure of the chord wheel: the chord's Lissajous signature
//! reshapes when the focus moves, and while the wheel's audition sounds it
//! traces itself with a moving head and fading tail. In silence the whole
//! figure stays drawn at full ink, as the HTML wheel draws it.

use super::chordwheel::paint_figure;
use super::*;
use egui::Stroke;
use std::time::{Duration, Instant};

/// Samples along a chord signature. Every signature uses this count, so one
/// figure can reshape point for point into the next.
pub(crate) const SIGNATURE_SAMPLES: usize = 240;
/// How long the centre figure takes to reshape when the focus moves.
const MORPH_TIME: Duration = Duration::from_millis(200);
/// Steps in the live trace's fading tail, and the share of the figure it spans.
const TRACE_STEPS: usize = 72;
const TRACE_TRAIL: f32 = 0.40;
/// Full figure passes per second for the live trace; the root pitch picks a
/// rate inside these bounds.
const TRACE_RATE_MIN: f32 = 0.45;
const TRACE_RATE_MAX: f32 = 3.6;
/// The instrument peak that lights the trace head to full size.
const LEVEL_FULL_SCALE: f32 = 0.06;

/// True when the wheel's audition is sounding the slot under the pointer. A
/// disconnected host sounds nothing, and an old audition's tail does not count
/// once the focus has moved to another slot.
pub(crate) fn audition_sounding(
    host_online: bool,
    hover: i32,
    audition: Option<(i32, bool)>,
) -> bool {
    host_online && hover >= 0 && matches!(audition, Some((slot, true)) if slot == hover)
}

fn smooth(t: f32) -> f32 {
    let t = t.clamp(0.0, 1.0);
    t * t * (3.0 - 2.0 * t)
}

/// Reshape one signature into another. Both have the same sample count, and
/// their first and last points coincide, so every point maps straight across.
fn morph_points(from: &[[f32; 2]], to: &[[f32; 2]], t: f32) -> Vec<[f32; 2]> {
    let e = smooth(t);
    to.iter()
        .enumerate()
        .map(|(i, b)| {
            let a = from.get(i).copied().unwrap_or([0.0, 0.0]);
            [a[0] + (b[0] - a[0]) * e, a[1] + (b[1] - a[1]) * e]
        })
        .collect()
}

/// Position on a closed signature at `pos` in samples, wrapping around the
/// loop. The last point repeats the first, so the loop has `len - 1` segments.
fn sample_signature(points: &[[f32; 2]], pos: f32) -> [f32; 2] {
    let n = points.len().saturating_sub(1);
    if n == 0 {
        return [0.0, 0.0];
    }
    let p = pos.rem_euclid(n as f32);
    let i = p.floor() as usize % n;
    let f = p - p.floor();
    let a = points[i];
    let b = points[(i + 1) % n];
    [a[0] + (b[0] - a[0]) * f, a[1] + (b[1] - a[1]) * f]
}

/// Points along the fading tail behind the live trace head at `phase` (0..1
/// around the figure), from the newest to the oldest. The tail wraps around
/// the loop.
fn trace_trail(points: &[[f32; 2]], phase: f32) -> Vec<[f32; 2]> {
    let n = points.len().saturating_sub(1) as f32;
    if n <= 0.0 {
        return Vec::new();
    }
    let head = phase.rem_euclid(1.0) * n;
    let len = n * TRACE_TRAIL;
    (0..=TRACE_STEPS)
        .map(|k| {
            let age = k as f32 / TRACE_STEPS as f32;
            sample_signature(points, head - len * age)
        })
        .collect()
}

/// The live state of the centre figure. It reshapes when the focus moves, and
/// while the wheel's audition sounds it traces its Lissajous figure with a
/// moving head and fading tail. In silence the whole figure stays visible, as
/// in the HTML wheel.
#[derive(Clone, Default)]
pub(crate) struct LiveChordFigure {
    /// Current interpolated signature (241 points in the unit box).
    points: Vec<[f32; 2]>,
    from: Vec<[f32; 2]>,
    to: Vec<[f32; 2]>,
    morph_started: Option<Instant>,
    last_tick: Option<Instant>,
    /// Head position around the loop, 0..1.
    phase: f32,
    /// Smoothed wake amount, 0..1; 0 is the still figure.
    live: f32,
    /// Smoothed level for the head glow.
    level: f32,
}

impl LiveChordFigure {
    /// Forget the current figure, so reopening the wheel starts fresh.
    pub(crate) fn clear(&mut self) {
        *self = LiveChordFigure::default();
    }

    /// Advance the figure to `now` for `target` (`None` when nothing is
    /// focused). `sounding` is true while the wheel's own audition is sounding
    /// the focused slot, and `level` is that audition's instrument peak.
    /// Returns true when the figure is still moving and needs another repaint.
    pub(crate) fn update(
        &mut self,
        now: Instant,
        target: Option<Vec<[f32; 2]>>,
        sounding: bool,
        level: f32,
        root_hz: f64,
    ) -> bool {
        let dt = self
            .last_tick
            .map(|t| now.saturating_duration_since(t).as_secs_f32().min(0.1))
            .unwrap_or(0.0);
        self.last_tick = Some(now);
        let Some(target) = target else {
            self.points.clear();
            self.from.clear();
            self.to.clear();
            self.morph_started = None;
            self.phase = 0.0;
            self.live = 0.0;
            self.level = 0.0;
            return false;
        };
        let mut moving = false;
        if target != self.to {
            let len = target.len();
            self.from = if self.points.len() == len {
                self.points.clone()
            } else {
                vec![[0.0, 0.0]; len]
            };
            self.to = target;
            self.morph_started = Some(now);
            // A new shape starts still: it wakes only when its own audition
            // sounds, not on the previous chord's decaying tail.
            self.phase = 0.0;
            self.live = 0.0;
            self.level = 0.0;
            moving = true;
        }
        if self.points.len() != self.to.len() {
            self.points = vec![[0.0, 0.0]; self.to.len()];
        }
        if let Some(start) = self.morph_started {
            let t =
                now.saturating_duration_since(start).as_secs_f32() / MORPH_TIME.as_secs_f32();
            if t >= 1.0 {
                self.points = self.to.clone();
                self.morph_started = None;
            } else {
                self.points = morph_points(&self.from, &self.to, t);
                moving = true;
            }
        }
        let level01 = if sounding {
            (level.max(0.0) / LEVEL_FULL_SCALE).clamp(0.0, 1.0)
        } else {
            0.0
        };
        let wake = if sounding { 1.0 } else { 0.0 };
        // Quick attack, slower release: the trace catches the audition at once
        // and settles back to the still figure after the chord stops.
        let tau = if wake > self.live { 0.045 } else { 0.16 };
        let k = if dt > 0.0 {
            1.0 - (-dt / tau).exp()
        } else {
            0.0
        };
        self.live += (wake - self.live) * k;
        if wake == 0.0 && self.live < 0.002 {
            self.live = 0.0;
        }
        self.level += (level01 - self.level) * k;
        if wake > 0.0 || self.live > 0.002 {
            moving = true;
        }
        if self.live > 0.004 {
            let rate = (root_hz / 64.0) as f32;
            let rate = rate.clamp(TRACE_RATE_MIN, TRACE_RATE_MAX);
            self.phase = (self.phase + dt * rate).rem_euclid(1.0);
        }
        moving
    }
}

/// Paint the centre chord figure as a live screen. In silence the whole figure
/// is drawn at full ink, as the HTML wheel draws it. While the chord sounds,
/// the figure dims to a guide and a bright trace head runs around it with a
/// fading, glowing tail; the head grows with the audition's level.
pub(crate) fn paint_live_figure(
    p: &egui::Painter,
    fig: &LiveChordFigure,
    cx: f32,
    cy: f32,
    half: f32,
    accent: Color32,
    bright: Color32,
    broken: bool,
) {
    if fig.points.len() < 2 {
        return;
    }
    let live = fig.live.clamp(0.0, 1.0);
    let base_a = (255.0 * (1.0 - 0.72 * live)).round().clamp(0.0, 255.0) as u8;
    paint_figure(
        p,
        &fig.points,
        cx,
        cy,
        half,
        with_alpha(accent, base_a),
        1.7 - 0.4 * live,
        broken,
    );
    if live <= 0.01 {
        return;
    }
    let trail = trace_trail(&fig.points, fig.phase);
    let steps = trail.len().saturating_sub(1);
    for i in 0..steps {
        // Broken shapes keep their dashed warning under the live trace.
        if broken && i % 5 >= 3 {
            continue;
        }
        let a = trail[i];
        let b = trail[i + 1];
        let age = i as f32 / steps.max(1) as f32;
        let fade = (1.0 - age).powf(1.6);
        let glow = with_alpha(accent, (live * fade * 46.0).round().clamp(0.0, 255.0) as u8);
        let ink = with_alpha(accent, (live * fade * 255.0).round().clamp(0.0, 255.0) as u8);
        let seg = [
            egui::pos2(cx + a[0] * half, cy + a[1] * half),
            egui::pos2(cx + b[0] * half, cy + b[1] * half),
        ];
        p.line_segment(seg, Stroke::new(6.0_f32, glow));
        p.line_segment(seg, Stroke::new(2.1_f32, ink));
    }
    // The head: a bright dot with a halo that swells with the chord's level.
    let n = fig.points.len() - 1;
    let head = sample_signature(&fig.points, fig.phase * n as f32);
    let hp = egui::pos2(cx + head[0] * half, cy + head[1] * half);
    let glow_a = (live * (70.0 + 70.0 * fig.level)).round().clamp(0.0, 255.0) as u8;
    p.circle_filled(
        hp,
        7.0 + 3.0 * fig.level,
        with_alpha(accent, glow_a),
    );
    p.circle_filled(hp, 3.4, with_alpha(accent, (live * 255.0) as u8));
    p.circle_filled(hp, 1.5, with_alpha(bright, (live * 255.0) as u8));
}

#[cfg(test)]
mod tests {
    use super::super::chordwheel::{chord_by_id, chord_signature};
    use super::*;

    fn project_12() -> Project {
        Project {
            json: json!({
                "tuning": { "name": "12-EDO", "divisions": 12, "periodCents": 1200, "rootHz": 16.351597831287414, "steps": null }
            }),
        }
    }

    #[test]
    fn morph_points_ease_between_two_signatures() {
        let a = vec![[0.0, 0.0], [1.0, 1.0]];
        let b = vec![[1.0, -1.0], [0.0, 0.0]];
        assert_eq!(morph_points(&a, &b, 0.0), a);
        assert_eq!(morph_points(&a, &b, 1.0), b);
        assert_eq!(morph_points(&a, &b, 2.0), b);
        let mid = morph_points(&a, &b, 0.5);
        assert!((mid[0][0] - 0.5).abs() < 1e-6);
        assert!((mid[0][1] + 0.5).abs() < 1e-6);
        // A missing starting point grows from the middle.
        assert_eq!(morph_points(&[], &b, 1.0), b);
    }

    #[test]
    fn signature_sampling_wraps_and_interpolates() {
        let pts = vec![[0.0, 0.0], [2.0, 0.0], [2.0, 2.0], [0.0, 2.0], [0.0, 0.0]];
        // Four unique samples in the closed loop.
        assert_eq!(sample_signature(&pts, 0.0), [0.0, 0.0]);
        assert_eq!(sample_signature(&pts, 0.5), [1.0, 0.0]);
        assert_eq!(sample_signature(&pts, 4.0), [0.0, 0.0]);
        assert_eq!(sample_signature(&pts, -1.0), [0.0, 2.0]);
    }

    #[test]
    fn trace_trail_starts_at_the_head_and_wraps_behind_it() {
        let pts: Vec<[f32; 2]> = (0..=24)
            .map(|i| {
                let a = i as f32 / 24.0 * std::f32::consts::TAU;
                [a.cos(), a.sin()]
            })
            .collect();
        let trail = trace_trail(&pts, 0.25);
        assert_eq!(trail.len(), TRACE_STEPS + 1);
        let head = sample_signature(&pts, 0.25 * 24.0);
        assert!((trail[0][0] - head[0]).abs() < 1e-5);
        assert!((trail[0][1] - head[1]).abs() < 1e-5);
        // The oldest point is behind the head and stays on the curve when the
        // trail wraps across the start of the loop.
        let wrapped = trace_trail(&pts, 0.05);
        assert!(wrapped
            .iter()
            .all(|q| (q[0].powi(2) + q[1].powi(2) - 1.0).abs() < 0.03));
    }

    #[test]
    fn audition_sounding_requires_the_host_and_the_hovered_slot() {
        assert!(audition_sounding(true, 1, Some((1, true))));
        assert!(!audition_sounding(false, 1, Some((1, true))));
        assert!(!audition_sounding(true, -1, Some((1, true))));
        assert!(!audition_sounding(true, 2, Some((1, true))));
        assert!(!audition_sounding(true, 1, Some((1, false))));
        assert!(!audition_sounding(true, 1, None));
    }

    #[test]
    fn live_figure_reshapes_then_traces_while_sounding() {
        let p = project_12();
        let maj = chord_by_id("maj").unwrap();
        let min = chord_by_id("min").unwrap();
        let a = chord_signature(&p, 0.0, &maj, SIGNATURE_SAMPLES);
        let b = chord_signature(&p, 0.0, &min, SIGNATURE_SAMPLES);
        let t0 = Instant::now();
        let at = |ms: u64| t0 + Duration::from_millis(ms);
        fn step(
            fig: &mut LiveChordFigure,
            at: Instant,
            target: &[[f32; 2]],
            sounding: bool,
            level: f32,
        ) -> bool {
            fig.update(at, Some(target.to_vec()), sounding, level, 65.0)
        }
        let mut fig = LiveChordFigure::default();
        // First focus grows from the centre and settles when the morph ends.
        assert!(step(&mut fig, at(0), &a, false, 0.0));
        assert!(fig.points.iter().all(|q| q[0] == 0.0 && q[1] == 0.0));
        assert!(step(&mut fig, at(100), &a, false, 0.0));
        assert!(fig.points.iter().zip(&a).any(|(q, r)| q[1] != r[1]));
        step(&mut fig, at(250), &a, false, 0.0);
        assert_eq!(fig.points, a);
        assert!(!step(&mut fig, at(300), &a, false, 0.0));
        // A new focus reshapes into the other chord; without sound it is still.
        assert!(step(&mut fig, at(400), &b, false, 0.0));
        assert!(step(&mut fig, at(500), &b, false, 0.0));
        assert_ne!(fig.points, b);
        step(&mut fig, at(650), &b, false, 0.0);
        assert_eq!(fig.points, b);
        assert_eq!(fig.live, 0.0);
        // The audition wakes the trace and moves the head.
        let t_sound = at(800);
        assert!(step(&mut fig, t_sound, &b, true, 0.05));
        let p0 = fig.phase;
        assert!(step(&mut fig, at(900), &b, true, 0.05));
        assert!(fig.live > 0.5);
        assert!(fig.phase > p0);
        // Moving to another shape resets the old chord's glow at once, even
        // while its level tail is still in the meter.
        assert!(step(&mut fig, at(950), &a, false, 0.05));
        assert_eq!(fig.live, 0.0);
        assert_eq!(fig.phase, 0.0);
        assert_eq!(fig.level, 0.0);
        // A sounding chord followed by silence decays back to the still figure,
        // even if stale level is still present without an audition.
        step(&mut fig, at(1200), &a, false, 0.0);
        assert!(step(&mut fig, at(1300), &a, true, 0.05));
        step(&mut fig, at(1400), &a, true, 0.05);
        let mid_live = fig.live;
        assert!(mid_live > 0.8);
        assert!(step(&mut fig, at(1450), &a, false, 0.05));
        for n in 1..=40 {
            step(&mut fig, at(1450 + n * 30), &a, false, 0.05);
        }
        assert!(fig.live < mid_live * 0.3);
        // Clearing the focus empties the figure.
        assert!(!fig.update(at(3000), None, false, 0.0, 65.0));
        assert!(fig.points.is_empty());
    }
}
