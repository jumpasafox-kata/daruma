//! The chord wheel: every shape drawn as its Lissajous signature in the
//! loaded tuning. Cmd+K opens and closes it, and clicking a shape writes the
//! chord at the tracker cursor, one voice per track.

use super::*;
use super::chordfigure::{
    audition_sounding, paint_live_figure, LiveChordFigure, SIGNATURE_SAMPLES,
};
use crate::model::{chain_message, Project};
use egui::{CornerRadius, Sense, Stroke, Vec2};
use std::borrow::Cow;
use std::sync::OnceLock;
use std::time::{Duration, Instant};

pub(crate) const SIZE: f32 = 480.0;
const CENTER: f32 = SIZE * 0.5;
const RING: f32 = 202.0;
const SLOT: f32 = 31.0;
const SPELL_TOLERANCE_CENTS: f64 = 25.0;
pub(crate) const SCALE_ID: &str = crate::chordlibrary::SCALE_CHORD_ID;
/// How long the pointer must rest on a shape before its audition sounds.
/// Sweeping the ring therefore stays silent, and stopping on a shape plays it.
const AUDITION_DWELL: Duration = Duration::from_millis(220);
const AUDITION_VELOCITY: f64 = 0.85;

#[derive(Clone)]
pub(crate) struct ChordShape {
    pub id: String,
    pub name: String,
    pub(crate) steps: &'static [f64],
    pub(crate) cents: Cow<'static, [f64]>,
    pub mood_label: &'static str,
    pub mood_text: &'static str,
}

impl ChordShape {
    fn wants(&self, period: f64) -> Vec<f64> {
        if !self.cents.is_empty() {
            self.cents.iter().copied().collect()
        } else {
            self.steps.iter().map(|s| s * period).collect()
        }
    }
}

fn shape(
    id: &'static str,
    name: &'static str,
    steps: &'static [f64],
    cents: &'static [f64],
    mood_label: &'static str,
    mood_text: &'static str,
) -> ChordShape {
    ChordShape {
        id: id.to_string(),
        name: name.to_string(),
        steps,
        cents: Cow::Borrowed(cents),
        mood_label,
        mood_text,
    }
}

pub(crate) fn chords() -> &'static [ChordShape] {
    static LIST: OnceLock<Vec<ChordShape>> = OnceLock::new();
    LIST.get_or_init(|| {
        vec![
            shape("maj", "maj", &[0.0, 4.0 / 12.0, 7.0 / 12.0], &[], "Open",
                "Bright and settled: the fifth holds the third up, and nothing in it wants to move."),
            shape("min", "min", &[0.0, 3.0 / 12.0, 7.0 / 12.0], &[], "Wistful",
                "The same frame as major with the third lowered a step - tender rather than sad."),
            shape("5", "5", &[0.0, 7.0 / 12.0], &[], "Hollow",
                "Root and fifth with no third: open enough to lean either way, so it feels like space."),
            shape("sus2", "sus2", &[0.0, 2.0 / 12.0, 7.0 / 12.0], &[], "Floating",
                "A second stands where the third would be, so the chord hangs without landing."),
            shape("sus4", "sus4", &[0.0, 5.0 / 12.0, 7.0 / 12.0], &[], "Poised",
                "The fourth leans forward over the fifth, waiting to fall to the third."),
            shape("maj6", "6", &[0.0, 4.0 / 12.0, 7.0 / 12.0, 9.0 / 12.0], &[], "Sunny",
                "A major triad with a sixth on top - warm, a little nostalgic, never heavy."),
            shape("min6", "m6", &[0.0, 3.0 / 12.0, 7.0 / 12.0, 9.0 / 12.0], &[], "Smoky",
                "The major sixth over a minor third: cool and cinematic, sad without complaining."),
            shape("maj7", "maj7", &[0.0, 4.0 / 12.0, 7.0 / 12.0, 11.0 / 12.0], &[], "Dreamy",
                "The seventh sits a step under the octave, close enough to ache: sweet and unresolved."),
            shape("dom7", "7", &[0.0, 4.0 / 12.0, 7.0 / 12.0, 10.0 / 12.0], &[], "Restless",
                "The flat seventh makes a hinge of it - the chord is already on its way somewhere."),
            shape("min7", "m7", &[0.0, 3.0 / 12.0, 7.0 / 12.0, 10.0 / 12.0], &[], "Mellow",
                "Minor with the edge taken off: soft, inward, in no hurry to resolve."),
            shape("add9", "add9", &[0.0, 4.0 / 12.0, 7.0 / 12.0, 14.0 / 12.0], &[], "Wide-eyed",
                "A ninth dropped into a major triad, opening the top of it out like a held breath."),
            shape("dim", "dim", &[0.0, 3.0 / 12.0, 6.0 / 12.0], &[], "Uneasy",
                "Two minor thirds, a tritone between the outer voices: a knot that never sits still."),
            shape("aug", "aug", &[0.0, 4.0 / 12.0, 8.0 / 12.0], &[], "Suspended",
                "Two major thirds widen past the octave, so the chord tilts and the floor goes soft."),
            shape("n3", "n3", &[], &[0.0, 350.0, 700.0], "Between",
                "A third halfway between minor and major: the chord leans neither way, which is where Rast and Bayati live."),
            shape("justmaj", "JM", &[], &[0.0, 386.314, 701.955], "Pure",
                "5/4 over 3/2 with no beating in it: the chord most tunings are measured against."),
            shape("justmin", "Jm", &[], &[0.0, 315.641, 701.955], "Velvet",
                "6/5 under a pure fifth: darker than a 12-EDO minor triad and smoother than any of them."),
            shape("harm7", "h7", &[], &[0.0, 386.314, 701.955, 968.826], "Bluesy",
                "The seventh is 7/4, a septimal interval: flat enough to growl, and the chord blues and barbershop share."),
        ]
    })
}

pub(crate) fn chord_by_id(id: &str) -> Option<ChordShape> {
    chords().iter().find(|c| c.id == id).cloned()
}

#[derive(Clone, Copy)]
pub(crate) struct JustRatio {
    pub n: u32,
    pub d: u32,
    pub cents: f64,
}

const JUST_RATIOS: &[(u32, u32)] = &[
    (1, 1), (16, 15), (9, 8), (7, 6), (6, 5), (5, 4), (4, 3), (7, 5),
    (11, 9), (11, 8), (45, 32), (3, 2), (8, 5), (5, 3), (7, 4), (9, 5), (15, 8),
];

fn gcd(mut a: u32, mut b: u32) -> u32 {
    while b != 0 {
        let t = b;
        b = a % b;
        a = t;
    }
    a.max(1)
}

/// The just ratio nearest an interval in cents, two octaves up so a ninth can
/// name 9/4. On an even tie the simpler ratio wins.
pub(crate) fn nearest_just(cents: f64) -> JustRatio {
    let mut best = JustRatio { n: 1, d: 1, cents: 0.0 };
    let mut best_gap = f64::INFINITY;
    for &(n, d) in JUST_RATIOS {
        for oct in 0..=2 {
            let g = gcd(n << oct, d);
            let num = (n << oct) / g;
            let den = d / g;
            let c = 1200.0 * (num as f64 / den as f64).log2();
            let gap = (c - cents).abs();
            let simpler = num + den < best.n + best.d;
            if gap < best_gap - 0.01 || (gap <= best_gap + 0.01 && simpler) {
                best = JustRatio { n: num, d: den, cents: c };
                best_gap = gap;
            }
        }
    }
    best
}

#[derive(Clone, Debug, PartialEq)]
pub(crate) struct ChordVoice {
    pub degree: f64,
    pub cents: f64,
    pub want: f64,
    pub delta: f64,
    pub exact: bool,
}

fn nearest_degree(project: &Project, root: f64, offset: f64) -> (f64, f64) {
    let target = project.degree_to_cents(root) + offset;
    let period = project.tuning_period_cents().max(1.0);
    let dpo = project.degrees_per_octave().max(1.0);
    let reach = (offset.abs() / period).ceil() + 1.0;
    let steps = (reach * dpo).round().max(0.0) as i64;
    let mut best = root;
    let mut best_delta = f64::INFINITY;
    for i in 0..=steps {
        let degree = root + i as f64;
        let delta = (project.degree_to_cents(degree) - target).abs();
        // On a tie the higher degree wins, as round() did for equal divisions.
        if delta <= best_delta {
            best_delta = delta;
            best = degree;
        }
    }
    (best, project.degree_to_cents(best) - target)
}

/// Each voice of a shape on the degrees this tuning actually plays.
pub(crate) fn chord_spelling(project: &Project, root: f64, shape: &ChordShape) -> Vec<ChordVoice> {
    let base = project.degree_to_cents(root);
    let period = project.tuning_period_cents();
    let mut out: Vec<ChordVoice> = Vec::new();
    for want in shape.wants(period) {
        let (degree, delta) = nearest_degree(project, root, want);
        if out.iter().any(|v| v.degree == degree) {
            continue;
        }
        out.push(ChordVoice {
            degree,
            cents: project.degree_to_cents(degree) - base,
            want,
            delta,
            exact: delta.abs() <= SPELL_TOLERANCE_CENTS,
        });
    }
    out
}

/// The chord built from the scale's own steps (2, 4 and 6 degrees up), when
/// those intervals land in the bands of a third and a fifth.
pub(crate) fn scale_chord(project: &Project, root: f64) -> Option<ChordShape> {
    let at = |steps: f64| project.degree_to_cents(root + steps) - project.degree_to_cents(root);
    let third = at(2.0);
    let fifth = at(4.0);
    let seventh = at(6.0);
    if !(250.0..=500.0).contains(&third) || !(600.0..=800.0).contains(&fifth) {
        return None;
    }
    let mut cents = vec![0.0, third, fifth];
    if (850.0..=1250.0).contains(&seventh) {
        cents.push(seventh);
    }
    Some(ChordShape {
        id: SCALE_ID.to_string(),
        name: "in-scale".to_string(),
        steps: &[],
        cents: Cow::Owned(cents),
        mood_label: "Native",
        mood_text: "Built from this scale's own steps instead of a 12-tone grid: the third is whatever the scale calls a third, so the chord belongs to the tuning.",
    })
}

pub(crate) fn chord_degrees(project: &Project, root: f64, shape: &ChordShape) -> Vec<f64> {
    chord_spelling(project, root, shape).into_iter().map(|v| v.degree).collect()
}

pub(crate) fn chord_ratios(project: &Project, root: f64, shape: &ChordShape) -> Vec<f64> {
    let base = project.degree_to_cents(root);
    chord_degrees(project, root, shape)
        .into_iter()
        .map(|d| 2f64.powf((project.degree_to_cents(d) - base) / 1200.0))
        .collect()
}

/// The Lissajous signature of a chord: the root's phase against the mean of
/// all its voices over two root cycles, normalised so every figure fills its
/// box. Two shapes with different intervals draw visibly different figures.
pub(crate) fn chord_signature(project: &Project, root: f64, shape: &ChordShape, samples: usize) -> Vec<[f32; 2]> {
    let ratios = chord_ratios(project, root, shape);
    let n = ratios.len().max(1) as f64;
    let mut raw: Vec<[f32; 2]> = Vec::with_capacity(samples + 1);
    for i in 0..=samples {
        let u = (i as f64 / samples as f64) * 2.0;
        let mut y = 0.0;
        for r in &ratios {
            y += (2.0 * std::f64::consts::PI * r * u).sin();
        }
        raw.push([
            (2.0 * std::f64::consts::PI * u).sin() as f32,
            (y / n) as f32,
        ]);
    }
    let peak = raw.iter().fold(0.0f32, |m, p| m.max(p[1].abs()));
    let scale = if peak > 0.0 { 1.0 / peak } else { 1.0 };
    for p in &mut raw {
        p[1] *= scale;
    }
    raw
}

#[derive(Clone, Default)]
pub(crate) struct ChordWrite {
    pub inversion: i32,
    pub open_spread: bool,
    pub start: Option<usize>,
    pub step: usize,
}

impl ChordWrite {
    pub fn step(&self) -> usize {
        if self.step >= 2 { 2 } else { 1 }
    }
}

/// The shape's requested intervals with inversion and spread applied.
pub(crate) fn voice_shape(cents: &[f64], period: f64, write: &ChordWrite) -> Vec<f64> {
    let n = cents.len();
    if n == 0 {
        return Vec::new();
    }
    let turn = write.inversion.rem_euclid(n as i32) as usize;
    let octave = (write.inversion.div_euclid(n as i32)) as f64 * period;
    let mut turned: Vec<f64> = cents
        .iter()
        .enumerate()
        .map(|(i, c)| if i < turn { c + period } else { *c })
        .collect();
    turned.rotate_left(turn);
    turned.sort_by(|a, b| a.partial_cmp(b).unwrap_or(std::cmp::Ordering::Equal));
    if write.open_spread && n > 1 {
        turned[1] += period;
        turned.sort_by(|a, b| a.partial_cmp(b).unwrap_or(std::cmp::Ordering::Equal));
    }
    turned.into_iter().map(|c| c + octave).collect()
}

pub(crate) fn voice_degrees(project: &Project, root: f64, intervals: &[f64]) -> Vec<f64> {
    intervals
        .iter()
        .map(|c| nearest_degree(project, root, *c).0)
        .collect()
}

/// The shape's degrees with the writer's inversion and spread applied. Both
/// the click writer and the hover audition use this, so what is heard is what
/// a click would write.
pub(crate) fn voiced_degrees(
    project: &Project,
    root: f64,
    shape: &ChordShape,
    write: &ChordWrite,
) -> Vec<f64> {
    let period = project.tuning_period_cents();
    let cents: Vec<f64> = chord_spelling(project, root, shape)
        .into_iter()
        .map(|v| v.want)
        .collect();
    let voiced = voice_shape(&cents, period, write);
    voice_degrees(project, root, &voiced)
}

/// The degrees a hovered slot sounds with: the same spelling and voicing a
/// click would write. `None` when the slot has no chord (the empty slot, or a
/// scale that does not stack into one).
pub(crate) fn audition_degrees(
    project: &Project,
    root: f64,
    id: &str,
    write: &ChordWrite,
) -> Option<Vec<f64>> {
    let shape = if id == SCALE_ID {
        scale_chord(project, root)?
    } else {
        chord_by_id(id)?
    };
    let degrees = voiced_degrees(project, root, &shape, write);
    (!degrees.is_empty()).then_some(degrees)
}

/// The shape the pointer is resting on, or waiting to hear. `since` starts the
/// dwell timer; `started` flips when the host has been sent the note-ons.
#[derive(Clone)]
pub(crate) struct ChordAudition {
    pub slot: i32,
    pub since: Instant,
    pub started: bool,
    pub inst: usize,
    pub voices: usize,
}

#[derive(Clone)]
pub(crate) struct ChordWheel {
    pub open: bool,
    pub hover: i32,
    pub selected: Option<String>,
    pub write: ChordWrite,
    pointer_pos: Option<egui::Pos2>,
    pub audition: Option<ChordAudition>,
    /// Live centre figure for the hovered or selected chord.
    pub live: LiveChordFigure,
}

impl Default for ChordWheel {
    fn default() -> Self {
        Self {
            open: false,
            hover: -1,
            selected: None,
            write: ChordWrite { inversion: 0, open_spread: false, start: None, step: 1 },
            pointer_pos: None,
            audition: None,
            live: LiveChordFigure::default(),
        }
    }
}

struct Slot {
    id: Option<&'static str>,
    label: &'static str,
    cx: f32,
    cy: f32,
}

fn slots() -> Vec<Slot> {
    let mut defs: Vec<(Option<&'static str>, &'static str)> = vec![(None, "-")];
    for c in chords() {
        defs.push((Some(c.id.as_str()), c.name.as_str()));
    }
    defs.push((Some(SCALE_ID), "scl"));
    let count = defs.len() as f32;
    defs.into_iter()
        .enumerate()
        .map(|(i, (id, label))| {
            let angle = -std::f32::consts::FRAC_PI_2 + (i as f32 * std::f32::consts::TAU) / count;
            Slot {
                id,
                label,
                cx: CENTER + angle.cos() * RING,
                cy: CENTER + angle.sin() * RING,
            }
        })
        .collect()
}

impl ChordWheel {
    pub(crate) fn step_hover(&mut self, delta: i32) {
        let n = slots().len() as i32;
        let from = if self.hover >= 0 { self.hover } else { 0 };
        self.hover = (from + delta).rem_euclid(n);
    }

    pub(crate) fn hover_id(&self) -> Option<Option<&'static str>> {
        let list = slots();
        let idx = self.hover;
        if idx < 0 || idx as usize >= list.len() {
            return None;
        }
        Some(list[idx as usize].id)
    }
}

pub(super) fn paint_figure(
    p: &egui::Painter,
    points: &[[f32; 2]],
    cx: f32,
    cy: f32,
    half: f32,
    color: Color32,
    width: f32,
    dashed: bool,
) {
    let pts: Vec<egui::Pos2> = points
        .iter()
        .map(|q| egui::pos2(cx + q[0] * half, cy + q[1] * half))
        .collect();
    if dashed {
        for (i, pair) in pts.windows(2).enumerate() {
            if i % 3 != 2 {
                p.line_segment([pair[0], pair[1]], Stroke::new(width, color));
            }
        }
    } else {
        p.add(egui::Shape::line(pts, Stroke::new(width, color)));
    }
}

impl NativeApp {
    /// The degree a chord picked at the cursor is built on: the note under the
    /// cursor, or the current octave's root when that cell is empty.
    pub(crate) fn chord_root(&self) -> f64 {
        let dpo = self.project.degrees_per_octave().max(1.0);
        match self.project.cell_note(self.pattern, self.cursor_row, self.cursor_track) {
            Some(n) if n >= 0.0 => n,
            _ => self.octave as f64 * dpo,
        }
    }

    fn chord_audition_degrees(&self, id: &str, root: f64) -> Option<Vec<f64>> {
        audition_degrees(&self.project, root, id, &self.chord_wheel.write)
    }

    /// Stop the chord-wheel audition and release its notes on the host.
    pub(crate) fn stop_chord_audition(&mut self) {
        if let Some(a) = self.chord_wheel.audition.take() {
            if a.started && a.voices > 0 {
                self.host
                    .send(self.project.audition_off_messages(a.inst, a.voices));
            }
        }
    }

    /// Follow the hovered slot: a new shape releases the old audition and starts
    /// the dwell timer; after 220 ms the chord sounds; leaving the ring or
    /// landing on the empty slot releases it. Repaints are scheduled for the
    /// dwell so the note starts even when the pointer then rests still.
    fn update_chord_audition(&mut self, ctx: &egui::Context, hover: i32, root: f64) {
        let list = slots();
        let id = if hover >= 0 {
            list.get(hover as usize).and_then(|s| s.id)
        } else {
            None
        };
        let Some(id) = id else {
            self.stop_chord_audition();
            return;
        };
        let same = self
            .chord_wheel
            .audition
            .as_ref()
            .filter(|a| a.slot == hover)
            .map(|a| (a.since, a.started));
        let since = if let Some((since, started)) = same {
            if started {
                return;
            }
            since
        } else {
            // Do not start a dwell on a slot that has no chord to sound.
            if self.chord_audition_degrees(id, root).is_none() {
                self.stop_chord_audition();
                return;
            }
            self.stop_chord_audition();
            self.chord_wheel.audition = Some(ChordAudition {
                slot: hover,
                since: Instant::now(),
                started: false,
                inst: self.instrument,
                voices: 0,
            });
            ctx.request_repaint_after(AUDITION_DWELL);
            return;
        };
        let remaining = AUDITION_DWELL.saturating_sub(since.elapsed());
        if remaining > Duration::ZERO {
            ctx.request_repaint_after(remaining);
            return;
        }
        let Some(degrees) = self.chord_audition_degrees(id, root) else {
            self.chord_wheel.audition = None;
            return;
        };
        let inst = self.instrument;
        if inst >= self.project.instrument_count() {
            self.chord_wheel.audition = None;
            return;
        }
        let mut msgs = Vec::new();
        if !self.host_samples_sent {
            msgs.extend(self.project.sample_messages());
            self.host_samples_sent = true;
        }
        // The host may not have seen this project yet (no Play), so refresh
        // the voice and chain before the audition notes.
        msgs.push(chain_message(&self.project, inst));
        msgs.push(self.project.mod_message(inst));
        msgs.push(json!({
            "t": "mix", "inst": inst,
            "gain": self.project.instrument_gain(inst),
            "pan": self.project.instrument_pan(inst),
        }));
        let voice_msgs = self
            .project
            .audition_note_messages(inst, &degrees, AUDITION_VELOCITY);
        let voices = voice_msgs.len();
        msgs.extend(voice_msgs);
        if voices == 0 {
            self.chord_wheel.audition = None;
            return;
        }
        // Chord voices share the four audition tracks with Test Note.
        self.stop_test_note();
        self.host.send(msgs);
        self.chord_wheel.audition = Some(ChordAudition {
            slot: hover,
            since,
            started: true,
            inst,
            voices,
        });
    }

    /// A dropped host link may have dropped the audition note-on job. Put a
    /// sounding audition back in its dwell state so it retries when the host
    /// comes back, even if the pointer never leaves the shape.
    pub(crate) fn host_failed_chord_audition(&mut self, ctx: &egui::Context) {
        if let Some(a) = self.chord_wheel.audition.as_mut() {
            if a.started {
                a.started = false;
                a.since = Instant::now();
            }
        }
        if self.chord_wheel.open
            && self
                .chord_wheel
                .audition
                .as_ref()
                .is_some_and(|a| !a.started)
        {
            ctx.request_repaint_after(AUDITION_DWELL);
        }
    }

    pub(crate) fn apply_chord_pick(&mut self, pick: Option<&'static str>) {
        let Some(id) = pick else {
            self.chord_wheel.selected = None;
            self.status = "Chord off".into();
            return;
        };
        if self.project.pattern_count() == 0 {
            return;
        }
        let root = self.chord_root();
        let shape = if id == SCALE_ID {
            scale_chord(&self.project, root)
        } else {
            chord_by_id(id)
        };
        let Some(shape) = shape else {
            self.status = "This scale does not stack into a chord - no third and fifth to build on".into();
            return;
        };
        let degrees = voiced_degrees(&self.project, root, &shape, &self.chord_wheel.write);
        let tracks = self.project.track_count(self.pattern);
        let rows = self.project.pattern_rows(self.pattern);
        if tracks == 0 || rows == 0 {
            return;
        }
        let start = self
            .chord_wheel
            .write
            .start
            .unwrap_or(self.cursor_track)
            .min(tracks - 1);
        let step = self.chord_wheel.write.step();
        let row = self.cursor_row;
        self.push_undo();
        let mut written = 0usize;
        let mut last_track = start;
        for (i, deg) in degrees.iter().enumerate() {
            let tr = start + i * step;
            if tr >= tracks {
                break;
            }
            let prev_inst = self.project.cell_inst(self.pattern, row, tr);
            if self.project.set_note(self.pattern, row, tr, *deg, self.instrument as u64) {
                // Like the HTML writer, keep the instrument an occupied cell already had.
                if let Some(inst) = prev_inst {
                    self.project.set_cell_inst(self.pattern, row, tr, Some(inst));
                }
                written += 1;
                last_track = tr;
            }
        }
        if written == 0 {
            self.undo.pop();
            self.status = format!("Chord: {} - no track to write it into here", shape.name);
            return;
        }
        self.dirty = true;
        self.chord_wheel.selected = Some(shape.id.clone());
        let span = if written > 1 {
            format!("tracks {:02X}-{:02X}", start, last_track)
        } else {
            format!("track {:02X}", last_track)
        };
        let short = degrees.len().saturating_sub(written);
        self.status = format!(
            "Chord: {} ({}) · {} · row {:02X}{} · Cmd+Z to undo",
            shape.name,
            shape.mood_label,
            span,
            row,
            if short > 0 { format!(" · {short} voice(s) not written") } else { String::new() }
        );
    }

    pub(crate) fn chord_wheel_window(&mut self, ctx: &egui::Context) {
        if !self.chord_wheel.open {
            self.stop_chord_audition();
            self.chord_wheel.pointer_pos = None;
            self.chord_wheel.live.clear();
            return;
        }
        let root = self.chord_root();
        let tracks = self.project.track_count(self.pattern).max(1);
        let mut open = true;
        let mut open_library = false;
        let mut pick: Option<Option<&'static str>> = None;
        let mut live_active = false;
        let now = Instant::now();
        let root_hz = self.project.degree_to_hz(root);
        egui::Window::new("Chord wheel")
            .open(&mut open)
            .collapsible(false)
            .resizable(false)
            .default_width(772.0)
            .anchor(egui::Align2::CENTER_CENTER, [0.0, 6.0])
            .show(ctx, |ui| {
                ui.set_width(756.0);
                let list = slots();
                let selected = self.chord_wheel.selected.clone();
                let scale_shape = scale_chord(&self.project, root);
                let resolved = |id: &str| -> Option<ChordShape> {
                    if id == SCALE_ID {
                        scale_shape.clone()
                    } else if let Some(saved_id) = id.strip_prefix("custom:") {
                        let saved = self
                            .chord_library
                            .data
                            .chords
                            .iter()
                            .find(|chord| chord.id == saved_id)?;
                        super::chordlibrary::resolve_saved_chord(&self.project, root, saved)
                    } else {
                        chord_by_id(id)
                    }
                };
                let is_broken = |shape: &ChordShape| -> bool {
                    chord_spelling(&self.project, root, shape)
                        .iter()
                        .any(|v| !v.exact)
                };

                ui.horizontal(|ui| {
                    ui.spacing_mut().item_spacing.x = 10.0;
                    // ------------------------------------------------ ring
                    let (rect, resp) = ui.allocate_exact_size(
                        Vec2::splat(SIZE),
                        Sense::click(),
                    );
                    let resp = resp.on_hover_cursor(egui::CursorIcon::PointingHand);
                    let p = ui.painter_at(rect);
                    p.rect_filled(rect, CornerRadius::same(6), pal().panel_2);

                    // Pointer hover follows the pointer only when it moves, so
                    // the arrow keys can walk the ring while the pointer rests.
                    let hover_pos = resp.hover_pos();
                    if hover_pos != self.chord_wheel.pointer_pos {
                        self.chord_wheel.pointer_pos = hover_pos;
                        if let Some(pos) = hover_pos {
                            let lx = pos.x - rect.left();
                            let ly = pos.y - rect.top();
                            let mut best: i32 = -1;
                            let mut best_gap = SLOT + 8.0;
                            for (i, s) in list.iter().enumerate() {
                                let gap = ((lx - s.cx).powi(2) + (ly - s.cy).powi(2)).sqrt();
                                if gap < best_gap {
                                    best_gap = gap;
                                    best = i as i32;
                                }
                            }
                            self.chord_wheel.hover = best;
                        } else if self.chord_wheel.hover >= 0 {
                            self.chord_wheel.hover = -1;
                        }
                    }
                    let hover = self.chord_wheel.hover;
                    // The live figure follows the wheel's own audition for the
                    // slot under the pointer. Old tails and other instrument
                    // audio do not wake it; the audition's instrument drives
                    // the head glow.
                    let auditioning = audition_sounding(
                        self.host_online,
                        hover,
                        self.chord_wheel
                            .audition
                            .as_ref()
                            .map(|a| (a.slot, a.started)),
                    );
                    let level = if auditioning {
                        self.chord_wheel
                            .audition
                            .as_ref()
                            .and_then(|a| self.peaks_shown.get(a.inst).copied())
                            .unwrap_or(0.0)
                            .max(0.0)
                    } else {
                        0.0
                    };
                    if resp.clicked() && hover >= 0 {
                        pick = Some(list[hover as usize].id);
                    }

                    for (i, slot) in list.iter().enumerate() {
                        let is_sel = slot.id.is_some() && slot.id == selected.as_deref();
                        let is_hover = i as i32 == hover;
                        let shape = slot.id.and_then(resolved);
                        let broken = shape.as_ref().is_some_and(&is_broken);
                        let c = egui::pos2(rect.left() + slot.cx, rect.top() + slot.cy);
                        p.circle_filled(
                            c,
                            SLOT,
                            if is_sel {
                                pal().accent
                            } else if is_hover {
                                pal().well
                            } else {
                                Color32::from_rgba_unmultiplied(0, 0, 0, 70)
                            },
                        );
                        if broken {
                            let dashes = 12;
                            for d in 0..dashes {
                                if d % 2 == 0 {
                                    let a0 = d as f32 / dashes as f32 * std::f32::consts::TAU;
                                    let a1 = (d as f32 + 0.7) / dashes as f32 * std::f32::consts::TAU;
                                    p.line_segment(
                                        [
                                            egui::pos2(c.x + a0.cos() * SLOT, c.y + a0.sin() * SLOT),
                                            egui::pos2(c.x + a1.cos() * SLOT, c.y + a1.sin() * SLOT),
                                        ],
                                        Stroke::new(
                                            if is_sel || is_hover { 1.6_f32 } else { 1.0_f32 },
                                            if is_sel || is_hover { pal().accent } else { pal().line },
                                        ),
                                    );
                                }
                            }
                        } else {
                            p.circle_stroke(
                                c,
                                SLOT,
                                Stroke::new(
                                    if is_sel || is_hover { 1.6_f32 } else { 1.0_f32 },
                                    if is_sel || is_hover { pal().accent } else { pal().line },
                                ),
                            );
                        }
                        if let Some(shape) = &shape {
                            let pts = chord_signature(&self.project, root, shape, SIGNATURE_SAMPLES);
                            paint_figure(
                                &p,
                                &pts,
                                c.x,
                                c.y - 5.0,
                                15.0,
                                if is_sel { pal().panel } else { pal().text },
                                1.1,
                                broken,
                            );
                        } else if slot.id.is_some() {
                            p.text(
                                egui::pos2(c.x, c.y - 4.0),
                                egui::Align2::CENTER_CENTER,
                                "x",
                                mono(13.0),
                                if is_sel { pal().panel } else { pal().dim },
                            );
                        } else {
                            p.text(
                                egui::pos2(c.x, c.y - 3.0),
                                egui::Align2::CENTER_CENTER,
                                "-",
                                mono(14.0),
                                if is_sel { pal().panel } else { pal().dim },
                            );
                        }
                        p.text(
                            egui::pos2(c.x, c.y + 17.0),
                            egui::Align2::CENTER_CENTER,
                            slot.label,
                            mono(10.5),
                            if is_sel {
                                pal().panel
                            } else if is_hover {
                                pal().bright
                            } else {
                                pal().dim
                            },
                        );
                    }

                    // Focus: the hovered shape, or the selected one. The centre
                    // figure is live: it reshapes when the focus changes and
                    // traces itself while the chord sounds.
                    let focus_id = if hover >= 0 {
                        list[hover as usize].id.or(selected.as_deref())
                    } else {
                        selected.as_deref()
                    };
                    let focus_shape = focus_id.and_then(resolved);
                    let target = focus_shape
                        .as_ref()
                        .map(|shape| chord_signature(&self.project, root, shape, SIGNATURE_SAMPLES));
                    live_active = self.chord_wheel.live.update(
                        now,
                        target,
                        auditioning,
                        level,
                        root_hz,
                    );
                    let center = egui::pos2(rect.left() + CENTER, rect.top() + CENTER);
                    if let Some(shape) = &focus_shape {
                        // A dark well and hairline make the centre read as a
                        // scope screen, so the live trace has a frame.
                        p.circle_filled(center, 82.0, pal().well);
                        p.circle_stroke(center, 82.0, Stroke::new(1.0_f32, pal().line));
                        paint_live_figure(
                            &p,
                            &self.chord_wheel.live,
                            center.x,
                            center.y,
                            68.0,
                            pal().accent,
                            pal().bright,
                            is_broken(shape),
                        );
                    } else {
                        p.text(
                            center,
                            egui::Align2::CENTER_CENTER,
                            "no chord",
                            mono(11.0),
                            pal().dim,
                        );
                    }

                    // ---------------------------------------------- readout
                    ui.allocate_ui_with_layout(
                        Vec2::new(258.0, SIZE),
                        Layout::top_down(Align::LEFT),
                        |ui| {
                            ui.set_width(258.0);
                            let chosen = focus_id.is_some() && focus_id == selected.as_deref();
                            let caption = match focus_id {
                                Some(_) => format!(
                                    "{} · root {}",
                                    if chosen { "chosen shape" } else { "under the pointer" },
                                    degree_name(&self.project, root.round() as i64)
                                ),
                                None => String::new(),
                            };
                            ui.label(RichText::new(caption.to_uppercase()).size(9.5).color(pal().dim_2).extra_letter_spacing(1.0));
                            ui.add_space(2.0);
                            if let Some(shape) = &focus_shape {
                                ui.label(RichText::new(&shape.name).size(25.0).color(pal().bright));
                                ui.add_space(2.0);
                                let voices = chord_spelling(&self.project, root, shape);
                                let worst = voices.iter().fold(0.0f64, |m, v| m.max(v.delta.abs()));
                                let exact = voices.iter().all(|v| v.exact);
                                for v in &voices {
                                    ui.horizontal(|ui| {
                                        ui.spacing_mut().item_spacing.x = 8.0;
                                        let plays = if v.cents >= 0.0 {
                                            format!("+{:.0}¢", v.cents)
                                        } else {
                                            format!("{:.0}¢", v.cents)
                                        };
                                        ui.label(RichText::new(plays).monospace().size(11.0).color(if v.exact { pal().cyan } else { pal().accent }));
                                        let just = nearest_just(v.cents);
                                        ui.label(RichText::new(format!("{}/{} {:.0}¢", just.n, just.d, just.cents)).monospace().size(11.0).color(pal().dim_2));
                                    });
                                }
                                ui.add_space(4.0);
                                ui.label(RichText::new(shape.mood_label.to_uppercase()).size(13.0).color(pal().accent).extra_letter_spacing(1.0));
                                ui.add_space(2.0);
                                ui.label(RichText::new(shape.mood_text).size(11.5).color(pal().text_2));
                                ui.add_space(4.0);
                                let w = &self.chord_wheel.write;
                                let inv = ["root position", "1st inversion", "2nd inversion", "3rd inversion"]
                                    [w.inversion.clamp(0, 3) as usize];
                                let from = match w.start {
                                    None => "from the cursor".to_string(),
                                    Some(i) => format!("from track {:02X}", i),
                                };
                                ui.label(
                                    RichText::new(format!(
                                        "{} voice{} · {} · {} · {}",
                                        voices.len(),
                                        if voices.len() == 1 { "" } else { "s" },
                                        inv,
                                        if w.open_spread { "open" } else { "close" },
                                        from
                                    ))
                                    .size(10.5)
                                    .color(pal().dim),
                                );
                                ui.add_space(4.0);
                                let tune = if exact {
                                    format!("{} · {} voices", self.project.tuning_name(), voices.len())
                                } else {
                                    format!("{} · cannot be spelled here: {:.0}¢ off", self.project.tuning_name(), worst)
                                };
                                ui.label(RichText::new(tune).size(10.5).color(pal().dim_2));
                            } else {
                                ui.label(RichText::new("no chord").size(25.0).color(pal().bright));
                                ui.add_space(4.0);
                                ui.label(
                                    RichText::new("Hover a shape to see its intervals in this tuning and how it feels. Rest on it to hear it.")
                                        .size(11.5)
                                        .color(pal().text_2),
                                );
                                ui.add_space(4.0);
                                ui.label(RichText::new(self.project.tuning_name()).size(10.5).color(pal().dim_2));
                            }

                            ui.add_space(8.0);
                            // Writer controls: how the next click lays the chord down.
                            let mut inversion = self.chord_wheel.write.inversion;
                            ui.label(RichText::new("VOICE").size(9.0).color(pal().dim_2).extra_letter_spacing(1.0));
                            egui::ComboBox::from_id_salt("cw_voice")
                                .selected_text(["Root position", "1st inversion", "2nd inversion", "3rd inversion"]
                                    [inversion.clamp(0, 3) as usize])
                                .width(150.0)
                                .show_ui(ui, |ui| {
                                    for (i, name) in ["Root position", "1st inversion", "2nd inversion", "3rd inversion"].iter().enumerate() {
                                        if ui.selectable_label(inversion == i as i32, *name).clicked() {
                                            inversion = i as i32;
                                        }
                                    }
                                });
                            if inversion != self.chord_wheel.write.inversion {
                                self.chord_wheel.write.inversion = inversion;
                            }
                            ui.horizontal(|ui| {
                                ui.vertical(|ui| {
                                    ui.label(RichText::new("VOICING").size(9.0).color(pal().dim_2).extra_letter_spacing(1.0));
                                    let mut open_s = self.chord_wheel.write.open_spread;
                                    egui::ComboBox::from_id_salt("cw_spread")
                                        .selected_text(if open_s { "Open" } else { "Close" })
                                        .width(100.0)
                                        .show_ui(ui, |ui| {
                                            if ui.selectable_label(!open_s, "Close").clicked() {
                                                open_s = false;
                                            }
                                            if ui.selectable_label(open_s, "Open").clicked() {
                                                open_s = true;
                                            }
                                        });
                                    self.chord_wheel.write.open_spread = open_s;
                                });
                                ui.vertical(|ui| {
                                    ui.label(RichText::new("TRACKS").size(9.0).color(pal().dim_2).extra_letter_spacing(1.0));
                                    let mut start = self.chord_wheel.write.start;
                                    let label = match start {
                                        None => "From cursor".to_string(),
                                        Some(i) => format!("Track {:02X}", i),
                                    };
                                    egui::ComboBox::from_id_salt("cw_start")
                                        .selected_text(label)
                                        .width(110.0)
                                        .show_ui(ui, |ui| {
                                            if ui.selectable_label(start.is_none(), "From cursor").clicked() {
                                                start = None;
                                            }
                                            for i in 0..tracks {
                                                if ui.selectable_label(start == Some(i), format!("Track {:02X}", i)).clicked() {
                                                    start = Some(i);
                                                }
                                            }
                                        });
                                    self.chord_wheel.write.start = start;
                                });
                            });
                            ui.horizontal(|ui| {
                                ui.label(RichText::new("LAYOUT").size(9.0).color(pal().dim_2).extra_letter_spacing(1.0));
                                let mut step = self.chord_wheel.write.step();
                                egui::ComboBox::from_id_salt("cw_layout")
                                    .selected_text(if step == 2 { "Every other" } else { "Stacked" })
                                    .width(120.0)
                                    .show_ui(ui, |ui| {
                                        if ui.selectable_label(step == 1, "Stacked").clicked() {
                                            step = 1;
                                        }
                                        if ui.selectable_label(step == 2, "Every other").clicked() {
                                            step = 2;
                                        }
                                    });
                                self.chord_wheel.write.step = step;
                            });
                            ui.add_space(6.0);
                            if btn(ui, "Chord library…", false)
                                .on_hover_text(
                                    "Save voicings and progressions, or load a saved voicing into the wheel",
                                )
                                .clicked()
                            {
                                open_library = true;
                            }
                        },
                    );
                });

                ui.add_space(4.0);
                let fixed_broken = chords()
                    .iter()
                    .filter(|c| {
                        chord_spelling(&self.project, root, c)
                            .iter()
                            .any(|v| !v.exact)
                    })
                    .count();
                let foot = if fixed_broken == 0 {
                    "Rest on a shape to hear it · Click a shape to write it at the cursor · Cmd+Z undoes it · Esc closes".to_string()
                } else {
                    format!(
                        "{} of {} shapes cannot be spelled in {} at this root - dashed ones write the nearest degree{} · Rest on a shape to hear it · Click to write it at the cursor",
                        fixed_broken,
                        chords().len(),
                        self.project.tuning_name(),
                        if scale_shape.is_some() { "; scl is built from the scale" } else { "" }
                    )
                };
                ui.vertical_centered(|ui| {
                    ui.label(RichText::new(foot).size(10.0).color(pal().dim_2));
                });
            });
        if open_library {
            self.chord_wheel.open = false;
            self.stop_chord_audition();
            self.chord_library.open = true;
            self.chord_library.note.clear();
            return;
        }
        if !open {
            self.chord_wheel.open = false;
        }
        if pick.is_none() && self.chord_wheel.open {
            let hover = self.chord_wheel.hover;
            self.update_chord_audition(ctx, hover, root);
        }
        if pick.is_some() || !self.chord_wheel.open {
            self.stop_chord_audition();
        }
        if self.chord_wheel.open
            && (live_active
                || (self.host_online
                    && self
                        .chord_wheel
                        .audition
                        .as_ref()
                        .is_some_and(|a| a.started)))
        {
            ctx.request_repaint_after(Duration::from_millis(16));
        }
        if let Some(pick) = pick {
            self.apply_chord_pick(pick);
            self.chord_wheel.open = false;
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn project_12() -> Project {
        Project {
            json: json!({
                "tuning": { "name": "12-EDO", "divisions": 12, "periodCents": 1200, "rootHz": 16.351597831287414, "steps": null }
            }),
        }
    }

    fn project_31() -> Project {
        Project {
            json: json!({
                "tuning": { "name": "31-EDO", "divisions": 31, "periodCents": 1200, "rootHz": 16.351597831287414, "steps": null }
            }),
        }
    }

    #[test]
    fn chord_spelling_finds_major_and_minor_in_12_edo() {
        let p = project_12();
        let maj = chord_by_id("maj").unwrap();
        let degs = chord_degrees(&p, 48.0, &maj);
        assert_eq!(degs, vec![48.0, 52.0, 55.0]);
        assert!(chord_spelling(&p, 48.0, &maj).iter().all(|v| v.exact));
        let min = chord_by_id("min").unwrap();
        assert_eq!(chord_degrees(&p, 48.0, &min), vec![48.0, 51.0, 55.0]);
    }

    #[test]
    fn chord_spelling_follows_a_31_edo_tuning() {
        let p = project_31();
        let maj = chord_by_id("maj").unwrap();
        let voices = chord_spelling(&p, 31.0, &maj);
        assert_eq!(voices.len(), 3);
        assert_eq!(voices[0].degree, 31.0);
        assert_eq!(voices[1].degree, 41.0); // 387.1 cents, 12.9 cents under 400
        assert_eq!(voices[2].degree, 49.0); // 696.8 cents
        assert!(voices.iter().all(|v| v.exact));
        // 31-EDO cannot spell a 12-EDO major third exactly, but it is close.
        assert!((voices[1].delta + 12.9).abs() < 0.2);
    }

    #[test]
    fn scale_chord_stacks_degrees_when_the_scale_allows() {
        // A chromatic 12-tone stack is a cluster (0, 200, 400), so it is refused.
        assert!(scale_chord(&project_12(), 0.0).is_none());
        // A seven-step scale stacks 2, 4 and 6 degrees into a real chord.
        let p = Project {
            json: json!({
                "tuning": { "name": "Test 7", "divisions": 7, "periodCents": 1200, "rootHz": 16.351597831287414,
                    "steps": [0, 200, 350, 500, 700, 850, 1000] }
            }),
        };
        let sc = scale_chord(&p, 0.0).expect("the seven-step scale stacks a chord");
        assert_eq!(sc.name, "in-scale");
        assert_eq!(sc.wants(1200.0), vec![0.0, 350.0, 700.0, 1000.0]);
    }

    #[test]
    fn lissajous_signature_is_normalised_and_shape_specific() {
        let p = project_12();
        let maj = chord_by_id("maj").unwrap();
        let min = chord_by_id("min").unwrap();
        let a = chord_signature(&p, 0.0, &maj, 240);
        let b = chord_signature(&p, 0.0, &min, 240);
        assert_eq!(a.len(), 241);
        let peak = a.iter().fold(0.0f32, |m, q| m.max(q[1].abs()));
        assert!((peak - 1.0).abs() < 1e-4);
        assert!(a.iter().zip(&b).any(|(x, y)| (x[1] - y[1]).abs() > 0.05));
    }

    #[test]
    fn inversion_and_open_voicing_move_the_right_voices() {
        let cents = [0.0, 400.0, 700.0, 1100.0];
        let mut w = ChordWrite::default();
        assert_eq!(voice_shape(&cents, 1200.0, &w), cents.to_vec());
        w.inversion = 1;
        assert_eq!(voice_shape(&cents, 1200.0, &w), vec![400.0, 700.0, 1100.0, 1200.0]);
        w.inversion = 0;
        w.open_spread = true;
        assert_eq!(voice_shape(&cents, 1200.0, &w), vec![0.0, 700.0, 1100.0, 1600.0]);
        w.open_spread = false;
        w.inversion = 4;
        assert_eq!(voice_shape(&cents, 1200.0, &w), vec![1200.0, 1600.0, 1900.0, 2300.0]);
    }

    #[test]
    fn audition_degrees_follow_the_writer_voicing() {
        let p = project_12();
        let mut w = ChordWrite::default();
        assert_eq!(
            audition_degrees(&p, 48.0, "maj", &w),
            Some(vec![48.0, 52.0, 55.0])
        );
        w.inversion = 1;
        assert_eq!(
            audition_degrees(&p, 48.0, "maj", &w),
            Some(vec![52.0, 55.0, 60.0])
        );
        w.inversion = 0;
        w.open_spread = true;
        assert_eq!(
            audition_degrees(&p, 48.0, "maj", &w),
            Some(vec![48.0, 55.0, 64.0])
        );
        // The empty slot and a scale that cannot stack a chord stay silent.
        assert_eq!(audition_degrees(&p, 48.0, "-", &w), None);
        assert_eq!(audition_degrees(&p, 48.0, SCALE_ID, &w), None);
    }

    #[test]
    fn nearest_just_names_a_major_third_and_a_neutral_third() {
        let just = nearest_just(386.3);
        assert_eq!((just.n, just.d), (5, 4));
        let neutral = nearest_just(350.0);
        assert_eq!((neutral.n, neutral.d), (11, 9));
    }

}
