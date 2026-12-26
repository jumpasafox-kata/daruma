//! The live centre figure of the chord wheel: the chord's Lissajous signature
//! eases into a new shape when the focus moves, and while the wheel's audition
//! sounds it gains a slow, soft glow. The whole figure stays drawn at full ink,
//! as the HTML wheel draws it. There is no moving head or dot.

use super::chordwheel::paint_figure;
use super::*;
use std::time::{Duration, Instant};

/// Samples along a chord signature. Every signature uses this count, so one
/// figure can reshape point for point into the next.
pub(crate) const SIGNATURE_SAMPLES: usize = 240;
/// How long the centre figure takes to reshape when the focus moves. Slow
/// enough to read as a settle, not a flash.
const MORPH_TIME: Duration = Duration::from_millis(320);
/// Slow breathing cycles per second for the soft glow while the chord sounds.
const BREATH_RATE: f32 = 0.40;
/// The instrument peak that reaches full glow.
const LEVEL_FULL_SCALE: f32 = 0.10;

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

/// The live state of the centre figure. It eases into a new shape when the
/// focus moves, and while the wheel's audition sounds it breathes with a slow,
/// soft glow. In silence the whole figure stays still at full ink, as in the
/// HTML wheel.
#[derive(Clone, Default)]
pub(crate) struct LiveChordFigure {
    /// Current interpolated signature (241 points in the unit box).
    points: Vec<[f32; 2]>,
    from: Vec<[f32; 2]>,
    to: Vec<[f32; 2]>,
    morph_started: Option<Instant>,
    last_tick: Option<Instant>,
    /// Phase of the slow glow breath, 0..1.
    phase: f32,
    /// Smoothed wake amount, 0..1; 0 is the still figure.
    live: f32,
    /// Heavily smoothed level for the glow brightness.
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
            // sounds, not on the previous chord's decaying audio tail.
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
        // Gentle attack and release, so the glow never flashes or flickers.
        let k = |tau: f32| {
            if dt > 0.0 {
                1.0 - (-dt / tau).exp()
            } else {
                0.0
            }
        };
        self.live += (wake - self.live) * k(if wake > self.live { 0.12 } else { 0.28 });
        if wake == 0.0 && self.live < 0.002 {
            self.live = 0.0;
        }
        // The glow brightness follows the level through a slow filter, so the
        // meter's peaks do not make the line flicker.
        self.level += (level01 - self.level) * k(0.22);
        if wake > 0.0 || self.live > 0.002 {
            moving = true;
        }
        if self.live > 0.004 {
            self.phase = (self.phase + dt * BREATH_RATE).rem_euclid(1.0);
        }
        moving
    }
}

/// Paint the centre chord figure. In silence the whole figure is drawn at full
/// ink, as the HTML wheel draws it. While the chord sounds, the figure stays at
/// full ink and gains a slow, faint glow over the whole line. It never chases,
/// dims, or draws a dot or head.
pub(crate) fn paint_live_figure(
    p: &egui::Painter,
    fig: &LiveChordFigure,
    cx: f32,
    cy: f32,
    half: f32,
    accent: Color32,
    broken: bool,
) {
    if fig.points.len() < 2 {
        return;
    }
    let live = fig.live.clamp(0.0, 1.0);
    let level = fig.level.clamp(0.0, 1.0);
    let breath = 0.5 - 0.5 * (std::f32::consts::TAU * fig.phase).cos();
    if live > 0.01 {
        let glow_a = (live * (0.45 + 0.55 * breath) * (0.65 + 0.35 * level) * 34.0)
            .round()
            .clamp(0.0, 255.0) as u8;
        paint_figure(
            p,
            &fig.points,
            cx,
            cy,
            half,
            with_alpha(accent, glow_a),
            3.8 + 0.5 * breath,
            broken,
        );
    }
    paint_figure(
        p,
        &fig.points,
        cx,
        cy,
        half,
        accent,
        1.7 + 0.12 * live * (0.35 + 0.65 * breath),
        broken,
    );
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
    fn audition_sounding_requires_the_host_and_the_hovered_slot() {
        assert!(audition_sounding(true, 1, Some((1, true))));
        assert!(!audition_sounding(false, 1, Some((1, true))));
        assert!(!audition_sounding(true, -1, Some((1, true))));
        assert!(!audition_sounding(true, 2, Some((1, true))));
        assert!(!audition_sounding(true, 1, Some((1, false))));
        assert!(!audition_sounding(true, 1, None));
    }

    #[test]
    fn live_figure_reshapes_gently_and_glows_while_sounding() {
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
            fig.update(at, Some(target.to_vec()), sounding, level)
        }
        let mut fig = LiveChordFigure::default();
        // First focus grows from the centre and settles when the slow morph ends.
        assert!(step(&mut fig, at(0), &a, false, 0.0));
        assert!(fig.points.iter().all(|q| q[0] == 0.0 && q[1] == 0.0));
        assert!(step(&mut fig, at(100), &a, false, 0.0));
        assert!(fig.points.iter().zip(&a).any(|(q, r)| q[1] != r[1]));
        assert!(step(&mut fig, at(200), &a, false, 0.0));
        assert_ne!(fig.points, a);
        step(&mut fig, at(400), &a, false, 0.0);
        assert_eq!(fig.points, a);
        assert!(!step(&mut fig, at(500), &a, false, 0.0));
        // A new focus eases into the other chord; without sound it is still.
        assert!(step(&mut fig, at(600), &b, false, 0.0));
        assert!(step(&mut fig, at(700), &b, false, 0.0));
        assert_ne!(fig.points, b);
        step(&mut fig, at(1000), &b, false, 0.0);
        assert_eq!(fig.points, b);
        assert_eq!(fig.live, 0.0);
        // The audition wakes a slow, soft glow; the breath advances gently.
        assert!(step(&mut fig, at(1100), &b, true, 0.05));
        let p0 = fig.phase;
        assert!(step(&mut fig, at(1200), &b, true, 0.05));
        assert!(fig.live > 0.5);
        assert!(fig.live < 0.9);
        assert!(fig.phase > p0);
        assert!(fig.phase - p0 < 0.1);
        // Moving to another shape resets the old chord's glow at once, even
        // while its meter level is still decaying.
        assert!(step(&mut fig, at(1250), &a, false, 0.05));
        assert_eq!(fig.live, 0.0);
        assert_eq!(fig.phase, 0.0);
        assert_eq!(fig.level, 0.0);
        // A sounding chord followed by silence decays back to the still figure,
        // even if stale level is still present without an audition.
        step(&mut fig, at(1600), &a, false, 0.0);
        step(&mut fig, at(1700), &a, true, 0.05);
        step(&mut fig, at(1900), &a, true, 0.05);
        let mid_live = fig.live;
        assert!(mid_live > 0.8);
        step(&mut fig, at(1950), &a, false, 0.05);
        for n in 1..=50 {
            step(&mut fig, at(1950 + n * 30), &a, false, 0.05);
        }
        assert!(fig.live < mid_live * 0.3);
        // Clearing the focus empties the figure.
        assert!(!fig.update(at(4000), None, false, 0.0));
        assert!(fig.points.is_empty());
    }

    #[test]
    fn glow_level_smooths_rapid_peaks() {
        let target = vec![[0.0, 0.0], [1.0, 1.0]];
        let t0 = Instant::now();
        let at = |ms: u64| t0 + Duration::from_millis(ms);
        let mut fig = LiveChordFigure::default();
        fig.update(at(0), Some(target.clone()), false, 0.0);
        fig.update(at(400), Some(target.clone()), false, 0.0);
        fig.update(at(500), Some(target.clone()), true, 0.10);
        assert!(fig.level > 0.3 && fig.level < 0.4);
        // A peak that vanishes in one frame makes the glow dim a little, not
        // snap off or flicker.
        let before = fig.level;
        fig.update(at(516), Some(target), true, 0.0);
        assert!(fig.level > before * 0.9);
    }
}
