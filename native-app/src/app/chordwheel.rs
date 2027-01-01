//! Chordomat: every shape drawn as its Lissajous signature in the loaded
//! tuning. Cmd+K opens and closes it, and clicking a shape writes the whole
//! chord into one cell of the selected track, with its voices stacked in that
//! track's pitch columns.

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

/// Initial top-left position of a movable picker window, centred on `screen`
/// with a small safety margin and room for its titlebar.
pub(crate) fn centered_window_pos(screen: egui::Rect, size: Vec2) -> egui::Pos2 {
    const MARGIN: f32 = 12.0;
    let min_x = screen.left() + MARGIN;
    let min_y = screen.top() + MARGIN;
    let max_x = (screen.right() - size.x - MARGIN).max(min_x);
    let max_y = (screen.bottom() - size.y - MARGIN).max(min_y);
    egui::pos2(
        (screen.center().x - size.x / 2.0).clamp(min_x, max_x),
        (screen.center().y - size.y / 2.0 + 6.0).clamp(min_y, max_y),
    )
}

/// Where to put Chordomat and Snail Keys when both are open: side by side when
/// the screen holds both, stacked when only the height allows it, and
/// otherwise against opposite edges with Snail Keys one titlebar lower, so
/// both titlebars stay reachable and the overlap is as small as the screen
/// allows. The first position is Chordomat's, the second Snail Keys'.
pub(crate) fn tile_picker_pair(
    screen: egui::Rect,
    a: Vec2,
    b: Vec2,
) -> (egui::Pos2, egui::Pos2) {
    const MARGIN: f32 = 12.0;
    const GAP: f32 = 8.0;
    let min_x = screen.left() + MARGIN;
    let min_y = screen.top() + MARGIN;
    let max_x = |w: f32| (screen.right() - w - MARGIN).max(min_x);
    let max_y = |h: f32| (screen.bottom() - h - MARGIN).max(min_y);
    let clamp_x = |x: f32, w: f32| x.clamp(min_x, max_x(w));
    let clamp_y = |y: f32, h: f32| y.clamp(min_y, max_y(h));
    let usable_w = screen.width() - 2.0 * MARGIN;
    let usable_h = screen.height() - 2.0 * MARGIN;
    if a.x + GAP + b.x <= usable_w {
        let left = min_x + ((usable_w - (a.x + GAP + b.x)) / 2.0).max(0.0);
        return (
            egui::pos2(
                clamp_x(left, a.x),
                clamp_y(screen.center().y - a.y / 2.0 + 6.0, a.y),
            ),
            egui::pos2(
                clamp_x(left + a.x + GAP, b.x),
                clamp_y(screen.center().y - b.y / 2.0 + 6.0, b.y),
            ),
        );
    }
    if a.y + GAP + b.y <= usable_h {
        let upper = min_y + ((usable_h - (a.y + GAP + b.y)) / 2.0).max(0.0);
        return (
            egui::pos2(clamp_x(screen.center().x - a.x / 2.0, a.x), clamp_y(upper, a.y)),
            egui::pos2(
                clamp_x(screen.center().x - b.x / 2.0, b.x),
                clamp_y(upper + a.y + GAP, b.y),
            ),
        );
    }
    let top = clamp_y(screen.center().y - a.y.max(b.y) / 2.0 + 6.0, a.y.max(b.y));
    (
        egui::pos2(min_x, clamp_y(top, a.y)),
        egui::pos2(max_x(b.x), clamp_y(top + 44.0, b.y)),
    )
}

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

const NEAR_TOLERANCE_CENTS: f64 = 60.0;
const TIE_CENTS: f64 = 12.0;

fn pitch_classes(cents: &[f64], period: f64) -> Vec<f64> {
    let period = period.max(1.0);
    let mut out: Vec<f64> = Vec::new();
    for c in cents {
        let v = c.rem_euclid(period);
        let near = out.iter().any(|o| {
            let d = (o - v).abs();
            d < 6.0 || period - d < 6.0
        });
        if !near {
            out.push(v);
        }
    }
    out.sort_by(|a, b| a.partial_cmp(b).unwrap_or(std::cmp::Ordering::Equal));
    out
}

fn cents_apart(a: &[f64], b: &[f64], period: f64, circular: bool) -> f64 {
    if a.len() != b.len() {
        return f64::INFINITY;
    }
    let mut worst = 0.0_f64;
    for i in 0..a.len() {
        let mut d = (a[i] - b[i]).abs();
        if circular {
            d = d.min(period - d);
        }
        if d > worst {
            worst = d;
        }
    }
    worst
}

fn class_distance(row: &[f64], shape: &[f64], period: f64) -> f64 {
    if row.len() != shape.len() {
        return f64::INFINITY;
    }
    let mut best = f64::INFINITY;
    for &root in row {
        let mut anchored: Vec<f64> = row
            .iter()
            .map(|c| (c - root).rem_euclid(period))
            .collect();
        anchored.sort_by(|a, b| a.partial_cmp(b).unwrap_or(std::cmp::Ordering::Equal));
        best = best.min(cents_apart(&anchored, shape, period, true));
    }
    best
}

fn shape_cents(shape: &ChordShape, period: f64) -> Vec<f64> {
    if !shape.cents.is_empty() {
        shape.cents.iter().copied().collect()
    } else if shape.steps.is_empty() {
        vec![0.0]
    } else {
        shape.steps.iter().map(|s| s * period).collect()
    }
}

/// The chord shape a set of notes spells, read exactly as the web roll's
/// `rowChord` does: the voiced intervals first, then the pitch classes with the
/// bass as root, then with any chord tone as root (inversions and open
/// voicings). Returns the matched shape and the worst voice miss in cents.
pub(crate) fn row_chord_shape(project: &Project, degrees: &[f64]) -> Option<(ChordShape, f64)> {
    let mut notes: Vec<f64> = degrees
        .iter()
        .copied()
        .filter(|d| d.is_finite() && *d >= 0.0)
        .collect();
    notes.sort_by(|a, b| a.partial_cmp(b).unwrap_or(std::cmp::Ordering::Equal));
    notes.dedup_by(|a, b| (*a - *b).abs() < 1e-9);
    if notes.len() < 2 {
        return None;
    }
    let period = project.tuning_period_cents().max(1.0);
    let base = project.degree_to_cents(notes[0]);
    let intervals: Vec<f64> = notes
        .iter()
        .map(|d| project.degree_to_cents(*d) - base)
        .collect();
    let classes = pitch_classes(&intervals, period);
    struct Hit {
        idx: usize,
        worst: f64,
    }
    let mut as_voiced: Option<Hit> = None;
    let mut from_bass: Option<Hit> = None;
    let mut from_tone: Option<Hit> = None;
    let take = |best: &mut Option<Hit>, idx: usize, worst: f64| {
        let limit = best.as_ref().map_or(f64::INFINITY, |h| h.worst) - TIE_CENTS;
        if worst <= NEAR_TOLERANCE_CENTS && worst < limit {
            *best = Some(Hit { idx, worst });
        }
    };
    for (idx, shape) in chords().iter().enumerate() {
        let want = shape_cents(shape, period);
        let want_classes = pitch_classes(&want, period);
        take(
            &mut as_voiced,
            idx,
            cents_apart(&intervals, &want, period, false),
        );
        take(
            &mut from_bass,
            idx,
            cents_apart(&classes, &want_classes, period, true),
        );
        take(
            &mut from_tone,
            idx,
            class_distance(&classes, &want_classes, period),
        );
    }
    let hit = as_voiced.or(from_bass).or(from_tone)?;
    chords()
        .get(hit.idx)
        .cloned()
        .map(|shape| (shape, hit.worst))
}

/// What chord a row or held set spells, as the shape name and whether every
/// voice is exact.
pub(crate) fn row_chord_label(project: &Project, degrees: &[f64]) -> Option<(String, bool)> {
    let (shape, worst) = row_chord_shape(project, degrees)?;
    Some((shape.name, worst <= SPELL_TOLERANCE_CENTS))
}

/// The shape closest to a set of notes when none classifies, as the web's
/// `nearestChordShape` finds it: the notes as voiced and their pitch classes
/// from the bass or any tone are tried, and a shape of another voice count is
/// measured by the mean distance from each held class to its nearest class in
/// the shape, so two held keys still lean toward a shape.
pub(crate) fn nearest_chord_shape(project: &Project, degrees: &[f64]) -> Option<ChordShape> {
    let mut notes: Vec<f64> = degrees
        .iter()
        .copied()
        .filter(|d| d.is_finite() && *d >= 0.0)
        .collect();
    notes.sort_by(|a, b| a.partial_cmp(b).unwrap_or(std::cmp::Ordering::Equal));
    notes.dedup_by(|a, b| (*a - *b).abs() < 1e-9);
    if notes.len() < 2 {
        return None;
    }
    let period = project.tuning_period_cents().max(1.0);
    let base = project.degree_to_cents(notes[0]);
    let intervals: Vec<f64> = notes
        .iter()
        .map(|d| project.degree_to_cents(*d) - base)
        .collect();
    let classes = pitch_classes(&intervals, period);
    let reach_one = |from: &[f64], to: &[f64]| -> f64 {
        if from.is_empty() || to.is_empty() {
            return 0.0;
        }
        let sum: f64 = from
            .iter()
            .map(|c| {
                to.iter()
                    .map(|o| {
                        let d = (c - o).abs();
                        d.min(period - d)
                    })
                    .fold(f64::INFINITY, f64::min)
            })
            .sum();
        sum / from.len() as f64
    };
    let mut best: Option<(ChordShape, f64)> = None;
    for shape in chords() {
        let want = shape_cents(shape, period);
        let want_classes = pitch_classes(&want, period);
        let worst = cents_apart(&intervals, &want, period, false)
            .min(cents_apart(&classes, &want_classes, period, true))
            .min(class_distance(&classes, &want_classes, period))
            .min(reach_one(&classes, &want_classes).max(reach_one(&want_classes, &classes)));
        if best.as_ref().map_or(true, |(_, w)| worst < *w) {
            best = Some((shape.clone(), worst));
        }
    }
    best.map(|(shape, _)| shape)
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

#[derive(Clone, Copy, Debug, PartialEq)]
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

/// Draw the root's phase against the mean of all voice ratios over two root
/// cycles, normalised so every figure fills its box. Two sets with different
/// intervals draw visibly different figures.
pub(crate) fn signature_from_ratios(ratios: &[f64], samples: usize) -> Vec<[f32; 2]> {
    let n = ratios.len().max(1) as f64;
    let mut raw: Vec<[f32; 2]> = Vec::with_capacity(samples + 1);
    for i in 0..=samples {
        let u = (i as f64 / samples as f64) * 2.0;
        let mut y = 0.0;
        for r in ratios {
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

pub(crate) fn chord_signature(project: &Project, root: f64, shape: &ChordShape, samples: usize) -> Vec<[f32; 2]> {
    signature_from_ratios(&chord_ratios(project, root, shape), samples)
}

/// What Snail Keys shows for held keys: the Lissajous figure drawn from the
/// held pitches, the shape they spell when they spell one, and every interval
/// measured from the lowest held key.
pub(crate) struct HeldChordInfo {
    pub notes: Vec<f64>,
    pub shape: Option<ChordShape>,
    /// The nearest Chordomat shape when the held keys classify as none.
    pub nearest: Option<ChordShape>,
    pub name: String,
    pub exact: bool,
    pub worst: f64,
    pub signature: Vec<[f32; 2]>,
    pub intervals: Vec<(f64, JustRatio)>,
}

pub(crate) fn held_chord_info(
    project: &Project,
    degrees: &[f64],
    samples: usize,
) -> Option<HeldChordInfo> {
    let mut notes: Vec<f64> = degrees
        .iter()
        .copied()
        .filter(|d| d.is_finite() && *d >= 0.0)
        .collect();
    notes.sort_by(|a, b| a.partial_cmp(b).unwrap_or(std::cmp::Ordering::Equal));
    notes.dedup_by(|a, b| (*a - *b).abs() < 1e-9);
    if notes.len() < 2 {
        return None;
    }
    let base = project.degree_to_cents(notes[0]);
    let ratios: Vec<f64> = notes
        .iter()
        .map(|d| 2f64.powf((project.degree_to_cents(*d) - base) / 1200.0))
        .collect();
    let signature = signature_from_ratios(&ratios, samples);
    let matched = row_chord_shape(project, &notes);
    let intervals = notes
        .iter()
        .map(|d| {
            let cents = project.degree_to_cents(*d) - base;
            (cents, nearest_just(cents))
        })
        .collect();
    Some(match matched {
        Some((shape, worst)) => HeldChordInfo {
            notes,
            name: shape.name.clone(),
            exact: worst <= SPELL_TOLERANCE_CENTS,
            shape: Some(shape),
            nearest: None,
            worst,
            signature,
            intervals,
        },
        None => {
            let nearest = nearest_chord_shape(project, &notes);
            HeldChordInfo {
                notes,
                name: "unclassified".to_string(),
                exact: false,
                shape: None,
                nearest,
                worst: 0.0,
                signature,
                intervals,
            }
        }
    })
}

/// The gate committed with a note or chord, in pattern rows.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(crate) enum NoteLength {
    Auto,
    Half,
    One,
    Two,
    Four,
    Eight,
    Sixteen,
}

impl Default for NoteLength {
    fn default() -> Self {
        Self::Auto
    }
}

impl NoteLength {
    pub const ALL: [NoteLength; 7] = [
        NoteLength::Auto,
        NoteLength::Half,
        NoteLength::One,
        NoteLength::Two,
        NoteLength::Four,
        NoteLength::Eight,
        NoteLength::Sixteen,
    ];

    pub fn label(self) -> &'static str {
        match self {
            NoteLength::Auto => "Auto",
            NoteLength::Half => "1/2 row",
            NoteLength::One => "1 row",
            NoteLength::Two => "2 rows",
            NoteLength::Four => "4 rows",
            NoteLength::Eight => "8 rows",
            NoteLength::Sixteen => "16 rows",
        }
    }

    /// Explicit gate ticks for the current speed and rows left in the pattern.
    /// Auto returns None: the tracker rule lets the note run to the next event.
    pub fn ticks(self, speed: f64, rows_left: usize) -> Option<i64> {
        let rows = match self {
            NoteLength::Auto => return None,
            NoteLength::Half => 0.5,
            NoteLength::One => 1.0,
            NoteLength::Two => 2.0,
            NoteLength::Four => 4.0,
            NoteLength::Eight => 8.0,
            NoteLength::Sixteen => 16.0,
        };
        let speed = speed.max(1.0);
        let raw = (rows * speed).round().max(1.0) as i64;
        let room = (rows_left.max(1) as f64 * speed).round().max(1.0) as i64;
        Some(raw.min(room))
    }
}

#[derive(Clone, Default)]
pub(crate) struct ChordWrite {
    pub inversion: i32,
    pub open_spread: bool,
    pub length: NoteLength,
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

/// Sorted distinct degrees; values equal within 1e-9 collapse into one.
pub(crate) fn unique_degrees(degrees: &[f64]) -> Vec<f64> {
    let mut out: Vec<f64> = degrees
        .iter()
        .copied()
        .filter(|d| d.is_finite() && *d >= 0.0)
        .collect();
    out.sort_by(|a, b| a.partial_cmp(b).unwrap_or(std::cmp::Ordering::Equal));
    out.dedup_by(|a, b| (*a - *b).abs() < 1e-9);
    out
}

/// A key colour washed toward the accent, for keys linked from another picker.
pub(crate) fn linked_wash(base: Color32, accent: Color32, black: bool) -> Color32 {
    let t = if black { 0.5_f32 } else { 0.36_f32 };
    let mix = |a: u8, b: u8| -> u8 {
        (a as f32 + (b as f32 - a as f32) * t)
            .round()
            .clamp(0.0, 255.0) as u8
    };
    Color32::from_rgb(
        mix(base.r(), accent.r()),
        mix(base.g(), accent.g()),
        mix(base.b(), accent.b()),
    )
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
    /// Hold switch: the chosen shape keeps sounding after the pointer leaves.
    pub hold: bool,
    /// The slot latched by Hold, or `None`.
    pub held: Option<i32>,
    /// A hovered slot waiting out its dwell before it replaces the audition.
    pub(crate) pending: Option<(i32, Instant)>,
    /// The slot the dwell last ran for; `-2` forces a fresh dwell.
    dwell_hover: i32,
    /// The dwell for `dwell_hover` has settled: it sounded (or had nothing
    /// to sound), so a still pointer must not arm it again.
    dwell_settled: bool,
    /// Live centre figure for the hovered or selected chord.
    pub live: LiveChordFigure,
    /// Screen rectangle of the open window.
    pub(crate) window_rect: Option<egui::Rect>,
    /// One-shot position applied on the next frame when the pair is tiled.
    pub(crate) tile_pos: Option<egui::Pos2>,
    /// Why Hold went off and who took the shared voices, shown for a few seconds.
    pub(crate) hold_notice: Option<(String, std::time::Instant)>,
}

impl Default for ChordWheel {
    fn default() -> Self {
        Self {
            open: false,
            hover: -1,
            selected: None,
            write: ChordWrite {
                inversion: 0,
                open_spread: false,
                length: NoteLength::Auto,
                start: None,
                step: 1,
            },
            pointer_pos: None,
            audition: None,
            hold: false,
            held: None,
            pending: None,
            dwell_hover: -2,
            dwell_settled: false,
            live: LiveChordFigure::default(),
            window_rect: None,
            tile_pos: None,
            hold_notice: None,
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
    /// Cmd+K and the Pattern toolbar's Chordomat button: open, close or switch
    /// to the wheel from the chord library. Snail Keys and Piano Keys stay
    /// open beside it; the rhythm window and scale explorer still give way.
    pub(crate) fn toggle_chord_wheel(&mut self) {
        if self.chord_library.open {
            self.chord_library.open = false;
            self.chord_wheel.open = true;
        } else {
            self.chord_wheel.open = !self.chord_wheel.open;
        }
        if self.chord_wheel.open {
            self.close_rhythm();
            self.scale_explorer.open = false;
            self.chord_library.open = false;
            if self.spiral.open {
                self.tile_pickers_pending = true;
            }
        }
        self.chord_wheel.hover = -1;
        self.chord_wheel.dwell_hover = -2;
        self.chord_wheel.dwell_settled = false;
    }

    /// Show a shape in Chordomat without writing it: select it and open the
    /// wheel if it is closed, leaving the click that writes for the user. The
    /// held-chord card's name in Snail Keys calls this.
    pub(crate) fn show_shape_in_chord_wheel(&mut self, id: &str) {
        let Some(shape) = chord_by_id(id) else {
            return;
        };
        self.chord_wheel.selected = Some(shape.id.clone());
        self.chord_wheel.hover = -1;
        self.chord_wheel.dwell_hover = -2;
        self.chord_wheel.dwell_settled = false;
        if !self.chord_wheel.open {
            self.chord_wheel.open = true;
            self.close_rhythm();
            self.scale_explorer.open = false;
            self.chord_library.open = false;
            if self.spiral.open {
                self.tile_pickers_pending = true;
            }
        }
        self.status = format!(
            "Chordomat: {} selected \u{2014} click the shape to write it at the cursor",
            shape.name
        );
    }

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

    /// The shape the wheel shows: the hovered slot, else the held shape while
    /// Hold is on, else the selected one.
    fn chord_wheel_focus_id(&self) -> Option<String> {
        let list = slots();
        let id_at = |i: i32| -> Option<String> {
            usize::try_from(i)
                .ok()
                .and_then(|i| list.get(i))
                .and_then(|s| s.id)
                .map(str::to_string)
        };
        if let Some(id) = id_at(self.chord_wheel.hover) {
            return Some(id);
        }
        if self.chord_wheel.hold {
            if let Some(id) = self.chord_wheel.held.and_then(id_at) {
                return Some(id);
            }
        }
        self.chord_wheel.selected.clone()
    }

    /// The degrees the Chordomat window shows now, voiced as a click would
    /// write them. Empty when the wheel is closed or shows no chord.
    pub(crate) fn chord_wheel_degrees(&self) -> Vec<f64> {
        if !self.chord_wheel.open {
            return Vec::new();
        }
        let root = self.chord_root();
        let Some(id) = self.chord_wheel_focus_id() else {
            return Vec::new();
        };
        let Some(shape) = self.chord_shape_for_id(&id, root) else {
            return Vec::new();
        };
        voiced_degrees(&self.project, root, &shape, &self.chord_wheel.write)
    }

    /// The shape the wheel rings for keys selected in Snail Keys or Piano Keys:
    /// the shape they spell, else the nearest, from the first keyboard that
    /// selects two or more keys.
    pub(crate) fn linked_chord_shape_id(&self) -> Option<String> {
        for keys in [self.spiral_selected_keys(), self.piano_selected_keys()] {
            let unique = unique_degrees(&keys);
            if unique.len() < 2 {
                continue;
            }
            let Some(info) = held_chord_info(&self.project, &unique, 16) else {
                continue;
            };
            if let Some(shape) = info.shape.or(info.nearest) {
                return Some(shape.id);
            }
        }
        None
    }

    /// Stop the chord-wheel audition and release its notes on the host.
    pub(crate) fn stop_chord_audition(&mut self) {
        self.chord_wheel.pending = None;
        self.chord_wheel.held = None;
        if let Some(a) = self.chord_wheel.audition.take() {
            if a.started && a.voices > 0 {
                self.host
                    .send(self.project.audition_off_messages(a.inst, a.voices));
            }
        }
    }

    /// Set the shared record switch (the REC pill in Chordomat, Snail Keys
    /// and Piano Keys all read and toggle this one flag) and say so in the
    /// status line.
    pub(crate) fn set_picker_rec(&mut self, on: bool) {
        self.picker_rec = on;
        self.status = if on {
            "Record armed \u{2014} what the pickers rest on is written at the playhead while the transport runs".into()
        } else {
            "Record off \u{2014} the pickers audition only again".into()
        };
    }

    /// Sound one slot now, replacing whatever was sounding. With Hold on the
    /// slot becomes the latched shape. This never writes: only the hover dwell
    /// records, through `record_chord_hover`.
    pub(crate) fn send_chord_audition(&mut self, slot: i32, since: Instant, root: f64) -> bool {
        let list = slots();
        let Some(id) = list.get(slot.max(0) as usize).and_then(|s| s.id) else {
            return false;
        };
        let Some(degrees) = self.chord_audition_degrees(id, root) else {
            return false;
        };
        let inst = self.instrument;
        if inst >= self.project.instrument_count() {
            return false;
        }
        let mut msgs = Vec::new();
        self.append_samples(&mut msgs);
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
        if voices == 0 {
            return false;
        }
        msgs.extend(voice_msgs);
        // Chord voices share the four audition tracks with Test Note, Snail
        // Keys and Piano Keys; taking them releases the other latches so
        // their switches never lie about what sounds.
        self.stop_test_note();
        self.stop_chord_audition();
        self.yield_spiral_audition("Chordomat");
        self.yield_piano_audition("Chordomat");
        self.host.send(msgs);
        self.chord_wheel.audition = Some(ChordAudition {
            slot,
            since,
            started: true,
            inst,
            voices,
        });
        if self.chord_wheel.hold {
            self.chord_wheel.held = Some(slot);
        }
        true
    }

    /// With REC armed and the transport running, write a rested-on shape as one
    /// chord cell on the selected track at the playhead, voiced like a click
    /// (inversion, spread and the shared Length). A set instrument stays; an
    /// empty cell takes the writer. One undo step; the cursor stays where it is.
    fn record_chord_hover(&mut self, id: &str, root: f64) {
        if !self.picker_rec || !self.playing {
            return;
        }
        let Some(row) = self.pattern_playhead() else {
            return;
        };
        let shape = if id == SCALE_ID {
            scale_chord(&self.project, root)
        } else {
            chord_by_id(id)
        };
        let Some(shape) = shape else {
            return;
        };
        let degrees = voiced_degrees(&self.project, root, &shape, &self.chord_wheel.write);
        let tracks = self.project.track_count(self.pattern);
        if degrees.is_empty() || tracks == 0 || self.cursor_track >= tracks {
            return;
        }
        let (p, tr) = (self.pattern, self.cursor_track);
        let rows = self.project.pattern_rows(p);
        let len = self
            .chord_wheel
            .write
            .length
            .ticks(self.project.speed(), rows.saturating_sub(row));
        self.push_undo();
        let written = self.project.set_chord_cell(
            p,
            row,
            tr,
            &degrees,
            self.instrument as u64,
            len,
        );
        if written == 0 {
            self.undo.pop();
            return;
        }
        self.dirty = true;
        let exact = chord_spelling(&self.project, root, &shape)
            .iter()
            .all(|v| v.exact);
        self.status = format!(
            "Recorded {}{} \u{b7} row {row:02X} \u{b7} {written} voice{} \u{b7} Cmd+Z to undo",
            if exact { "" } else { "\u{2248}" },
            shape.name,
            if written == 1 { "" } else { "s" }
        );
    }

    /// Turn Hold on and latch the hovered shape, else the selected shape, else
    /// whatever preview is sounding.
    pub(crate) fn arm_chord_hold(&mut self, root: f64) {
        self.chord_wheel.hold = true;
        // Arming Hold again clears the old handover note.
        self.chord_wheel.hold_notice = None;
        self.chord_wheel.pending = None;
        let list = slots();
        let mut slot = if self.chord_wheel.hover >= 0 {
            self.chord_wheel.hover
        } else {
            -1
        };
        let hover_ok = list
            .get(slot.max(0) as usize)
            .and_then(|s| s.id)
            .and_then(|id| self.chord_audition_degrees(id, root))
            .is_some();
        if slot < 0 || !hover_ok {
            slot = self
                .chord_wheel
                .selected
                .as_deref()
                .and_then(|id| list.iter().position(|s| s.id == Some(id)))
                .map(|i| i as i32)
                .unwrap_or(-1);
        }
        if slot >= 0 {
            let already = self
                .chord_wheel
                .audition
                .as_ref()
                .is_some_and(|a| a.started && a.slot == slot);
            if already {
                self.chord_wheel.held = Some(slot);
            } else if !self.send_chord_audition(slot, Instant::now(), root) {
                self.chord_wheel.held = None;
            }
        } else if let Some(a) = self.chord_wheel.audition.as_ref().filter(|a| a.started) {
            self.chord_wheel.held = Some(a.slot);
        }
        self.status = "Hold on — the chosen chord keeps sounding; click HOLD off or press Stop to release".into();
    }

    /// Turn Hold off and release the latched chord.
    pub(crate) fn drop_chord_hold(&mut self) {
        let was = self.chord_wheel.hold;
        self.chord_wheel.hold = false;
        self.chord_wheel.held = None;
        self.chord_wheel.pending = None;
        self.stop_chord_audition();
        if was {
            self.status = "Hold off — the picker auditions only while you rest on a shape".into();
        }
    }

    /// Give the shared audition voices to another picker: drop Hold and its
    /// sound quietly, leaving the status line to the picker taking the voices.
    /// When Hold was on, a short note in the window says who took the sound.
    pub(crate) fn yield_chord_audition(&mut self, by: &str) {
        if !self.chord_wheel.hold
            && self.chord_wheel.held.is_none()
            && self.chord_wheel.audition.is_none()
        {
            return;
        }
        let was_hold = self.chord_wheel.hold;
        self.chord_wheel.hold = false;
        self.chord_wheel.held = None;
        self.chord_wheel.pending = None;
        self.stop_chord_audition();
        if was_hold {
            self.chord_wheel.hold_notice = Some((
                format!("{by} took the sound \u{2014} Hold is off"),
                Instant::now(),
            ));
        }
    }

    /// Follow the hovered slot: a new shape waits out the dwell; after 220 ms
    /// the chord sounds; leaving the ring or landing on the empty slot releases
    /// it unless Hold is on, where the latched shape keeps sounding. Repaints
    /// are scheduled for the dwell so the note starts even when the pointer
    /// then rests still.
    fn update_chord_audition(&mut self, ctx: &egui::Context, hover: i32, root: f64) {
        // A new slot gets one fresh dwell. The same still-resting slot that
        // already settled does not arm again (so a yield or Hold off does not
        // re-sound and re-record it); moving to another slot does.
        if hover != self.chord_wheel.dwell_hover {
            self.chord_wheel.dwell_hover = hover;
            self.chord_wheel.dwell_settled = false;
        }
        let list = slots();
        let id = if hover >= 0 {
            list.get(hover as usize).and_then(|s| s.id)
        } else {
            None
        };
        let Some(id) = id else {
            self.chord_wheel.pending = None;
            self.chord_wheel.dwell_settled = false;
            if !self.chord_wheel.hold {
                self.stop_chord_audition();
            }
            return;
        };
        if self.chord_wheel.dwell_settled {
            self.chord_wheel.pending = None;
            return;
        }
        let sounding = self
            .chord_wheel
            .audition
            .as_ref()
            .is_some_and(|a| a.started && a.slot == hover);
        if sounding {
            self.chord_wheel.pending = None;
            self.chord_wheel.dwell_settled = true;
            return;
        }
        // Do not start a dwell on a slot that has no chord to sound. With Hold
        // on, the shape already held keeps sounding; without it, release it.
        if self.chord_audition_degrees(id, root).is_none() {
            self.chord_wheel.pending = None;
            self.chord_wheel.dwell_settled = true;
            if !self.chord_wheel.hold {
                self.stop_chord_audition();
            }
            return;
        }
        let since = match self.chord_wheel.pending {
            Some((slot, since)) if slot == hover => since,
            _ => {
                if !self.chord_wheel.hold {
                    self.stop_chord_audition();
                }
                let now = Instant::now();
                self.chord_wheel.pending = Some((hover, now));
                now
            }
        };
        let remaining = AUDITION_DWELL.saturating_sub(since.elapsed());
        if remaining > Duration::ZERO {
            ctx.request_repaint_after(remaining);
            return;
        }
        // The dwell is over: replace whatever was sounding with this shape.
        // Resting on a shape is the one gesture that REC writes.
        if self.send_chord_audition(hover, since, root) {
            self.chord_wheel.dwell_settled = true;
            self.record_chord_hover(id, root);
        } else {
            self.chord_wheel.pending = None;
        }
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
        self.chord_wheel.dwell_settled = false;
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
        // The whole chord goes into one cell of the selected track, with its
        // voices stacked in that track's pitch columns. set_chord_cell raises
        // the track's voice count to fit and leaves the tracks after it alone.
        let track = self.cursor_track.min(tracks - 1);
        let row = self.cursor_row;
        let len = self
            .chord_wheel
            .write
            .length
            .ticks(self.project.speed(), rows.saturating_sub(row));
        self.push_undo();
        let written = self.project.set_chord_cell(
            self.pattern,
            row,
            track,
            &degrees,
            self.instrument as u64,
            len,
        );
        if written == 0 {
            self.undo.pop();
            self.status = format!("Chord: {} - no cell to write here", shape.name);
            return;
        }
        self.dirty = true;
        self.chord_wheel.selected = Some(shape.id.clone());
        let short = degrees.len().saturating_sub(written);
        self.status = format!(
            "Chord: {} ({}) · track {:02X} · {} voice{} · row {:02X} · length {}{} · Cmd+Z to undo",
            shape.name,
            shape.mood_label,
            track,
            written,
            if written == 1 { "" } else { "s" },
            row,
            self.chord_wheel.write.length.label(),
            if short > 0 { format!(" · {short} voice(s) not written") } else { String::new() }
        );
    }

    pub(crate) fn chord_wheel_window(&mut self, ctx: &egui::Context) {
        // Opening the second picker, or FIT, places both windows together
        // inside the screen before either is drawn.
        if self.tile_pickers_pending && self.chord_wheel.open && self.spiral.open {
            self.tile_pickers_pending = false;
            // Use the sizes the windows really had last frame so the pair is
            // clamped to the screen even when a window grew past the default.
            let fallback = Vec2::new(772.0, 560.0);
            let chord_size = self
                .chord_wheel
                .window_rect
                .map(|r| r.size())
                .unwrap_or(fallback);
            let spiral_size = self.spiral.window_rect.map(|r| r.size()).unwrap_or(fallback);
            let (a, b) = tile_picker_pair(ctx.screen_rect(), chord_size, spiral_size);
            self.chord_wheel.tile_pos = Some(a);
            self.spiral.tile_pos = Some(b);
            ctx.request_repaint();
        }
        if !self.chord_wheel.open {
            self.chord_wheel.pending = None;
            self.chord_wheel.dwell_hover = -2;
            self.chord_wheel.dwell_settled = false;
            // Hold is a latch: a closed wheel keeps its chord sounding until
            // Hold is turned off or the transport stops.
            if !self.chord_wheel.hold {
                self.stop_chord_audition();
            }
            self.chord_wheel.pointer_pos = None;
            self.chord_wheel.live.clear();
            return;
        }
        let root = self.chord_root();
        let linked_id = self.linked_chord_shape_id();
        let mut open = true;
        let mut open_library = false;
        let mut rec_toggled = false;
        let mut hold_toggled = false;
        let mut pick: Option<Option<&'static str>> = None;
        let mut live_active = false;
        let now = Instant::now();
        let default_pos = centered_window_pos(ctx.screen_rect(), Vec2::new(772.0, 560.0));
        let mut win = egui::Window::new("Chordomat");
        if let Some(pos) = self.chord_wheel.tile_pos.take() {
            win = win.current_pos(pos);
        }
        let win = win
            .open(&mut open)
            .collapsible(false)
            .resizable(false)
            .movable(true)
            .default_width(772.0)
            .default_pos(default_pos)
            .show(ctx, |ui| {
                ui.set_width(756.0);
                let list = slots();
                let selected = self.chord_wheel.selected.clone();
                let linked = linked_id.as_deref();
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
                    // slot under the pointer. Old audio tails and other
                    // instrument audio do not wake it; the audition's
                    // instrument drives the glow brightness.
                    let held_slot = if self.chord_wheel.hold {
                        self.chord_wheel.held.unwrap_or(-1)
                    } else {
                        -1
                    };
                    let live_slot = if hover >= 0 && list[hover as usize].id.is_some() {
                        hover
                    } else {
                        held_slot
                    };
                    let auditioning = audition_sounding(
                        self.host_online,
                        live_slot,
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
                        let is_held = self.chord_wheel.hold
                            && self.chord_wheel.held == Some(i as i32);
                        let is_linked = slot.id.is_some() && slot.id == linked;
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
                        if is_held {
                            // A second ring marks the shape Hold is keeping sounding.
                            p.circle_stroke(
                                c,
                                SLOT + 4.0,
                                Stroke::new(2.0_f32, pal().accent_2),
                            );
                        }
                        if is_linked {
                            // A dashed outer ring marks the shape nearest the
                            // keys selected in Snail Keys or Piano Keys.
                            let dashes = 18;
                            let r = SLOT + 9.5;
                            for d in 0..dashes {
                                if d % 2 == 0 {
                                    let a0 = d as f32 / dashes as f32 * std::f32::consts::TAU;
                                    let a1 =
                                        (d as f32 + 0.62) / dashes as f32 * std::f32::consts::TAU;
                                    p.line_segment(
                                        [
                                            egui::pos2(c.x + a0.cos() * r, c.y + a0.sin() * r),
                                            egui::pos2(c.x + a1.cos() * r, c.y + a1.sin() * r),
                                        ],
                                        Stroke::new(1.6_f32, pal().accent_2),
                                    );
                                }
                            }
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
                            } else if is_held || is_linked {
                                pal().accent_2
                            } else {
                                pal().dim
                            },
                        );
                    }

                    // Focus: the hovered shape, else the held shape while the
                    // pointer is away, else the selected one. The centre figure
                    // eases into a new shape when the focus changes and glows
                    // softly while the chord sounds.
                    let held_id = if self.chord_wheel.hold && held_slot >= 0 {
                        list.get(held_slot as usize).and_then(|s| s.id)
                    } else {
                        None
                    };
                    let focus_id = if hover >= 0 {
                        list[hover as usize].id.or(held_id).or(selected.as_deref())
                    } else {
                        held_id.or(selected.as_deref())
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
                    );
                    let center = egui::pos2(rect.left() + CENTER, rect.top() + CENTER);
                    if let Some(shape) = &focus_shape {
                        // A dark well and hairline make the centre read as a
                        // scope screen, so the soft glow has a frame.
                        p.circle_filled(center, 82.0, pal().well);
                        p.circle_stroke(center, 82.0, Stroke::new(1.0_f32, pal().line));
                        paint_live_figure(
                            &p,
                            &self.chord_wheel.live,
                            center.x,
                            center.y,
                            68.0,
                            pal().accent,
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
                            let held_focus = focus_id.is_some()
                                && focus_id == held_id
                                && !(hover >= 0 && list[hover as usize].id == focus_id);
                            let caption = match focus_id {
                                Some(_) => format!(
                                    "{} · {}",
                                    if chosen {
                                        "chosen"
                                    } else if held_focus {
                                        "held"
                                    } else {
                                        "pointer"
                                    },
                                    degree_name(&self.project, root.round() as i64)
                                ),
                                None => String::new(),
                            };
                            ui.horizontal(|ui| {
                                ui.label(RichText::new(caption.to_uppercase()).size(9.5).color(pal().dim_2).extra_letter_spacing(1.0));
                                ui.with_layout(Layout::right_to_left(Align::Center), |ui| {
                                    if pill_button(ui, "REC", self.picker_rec, pal().accent)
                                        .on_hover_text(if self.picker_rec {
                                            "Recording the hovered shape at the playhead \u{2014} click to stop"
                                        } else {
                                            "Record the hovered shape at the playhead while the transport runs"
                                        })
                                        .clicked()
                                    {
                                        rec_toggled = true;
                                    }
                                    if pill_button(ui, "HOLD", self.chord_wheel.hold, pal().accent)
                                        .on_hover_text(if self.chord_wheel.hold {
                                            "Holding the chosen shape — click to release"
                                        } else {
                                            "Hold the chosen or hovered shape: it keeps sounding until Hold is off"
                                        })
                                        .clicked()
                                    {
                                        hold_toggled = true;
                                    }
                                    if self.spiral.open
                                        && pill_button(ui, "FIT", false, pal().accent)
                                            .on_hover_text(
                                                "Fit Chordomat and Snail Keys inside the screen",
                                            )
                                            .clicked()
                                    {
                                        self.tile_pickers_pending = true;
                                        ctx.request_repaint();
                                    }
                                });
                            });
                            // A short note when Snail Keys or Piano Keys took the
                            // shared sound voices and Hold turned off by itself.
                            if let Some((text, at)) = self.chord_wheel.hold_notice.clone() {
                                let left = Duration::from_secs(4).saturating_sub(at.elapsed());
                                if left > Duration::ZERO {
                                    ui.label(RichText::new(text).size(10.0).color(pal().accent_2));
                                    ctx.request_repaint_after(left);
                                } else {
                                    self.chord_wheel.hold_notice = None;
                                }
                            }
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
                                ui.label(
                                    RichText::new(format!(
                                        "{} voice{} · {} · {} · selected track",
                                        voices.len(),
                                        if voices.len() == 1 { "" } else { "s" },
                                        inv,
                                        if w.open_spread { "open" } else { "close" }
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
                                    ui.label(RichText::new("LENGTH").size(9.0).color(pal().dim_2).extra_letter_spacing(1.0));
                                    let mut length = self.chord_wheel.write.length;
                                    egui::ComboBox::from_id_salt("cw_length")
                                        .selected_text(length.label())
                                        .width(110.0)
                                        .show_ui(ui, |ui| {
                                            for choice in NoteLength::ALL {
                                                if ui.selectable_label(length == choice, choice.label()).clicked() {
                                                    length = choice;
                                                }
                                            }
                                        });
                                    self.chord_wheel.write.length = length;
                                });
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
                    "Rest on a shape to hear it · Click a shape to write the whole chord on the selected track · HOLD keeps the chosen shape sounding · Cmd+Z undoes it · Esc closes".to_string()
                } else {
                    format!(
                        "{} of {} shapes cannot be spelled in {} at this root - dashed ones write the nearest degree{} · Rest on a shape to hear it · Click to write it on the selected track · HOLD keeps it sounding",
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
        if let Some(done) = win {
            self.chord_wheel.window_rect = Some(done.response.rect);
        }
        if rec_toggled {
            // The record switch is shared with Snail Keys and Piano Keys: each
            // window's pill reads this one flag.
            self.set_picker_rec(!self.picker_rec);
        }
        if hold_toggled {
            if self.chord_wheel.hold {
                self.drop_chord_hold();
            } else {
                self.arm_chord_hold(root);
            }
        }
        if open_library {
            self.drop_piano();
            self.drop_spiral_hold();
            self.close_spiral();
            self.chord_wheel.open = false;
            self.chord_wheel.pending = None;
            self.chord_wheel.dwell_hover = -2;
            self.chord_wheel.dwell_settled = false;
            if !self.chord_wheel.hold {
                self.stop_chord_audition();
            }
            self.chord_library.open = true;
            self.chord_library.note.clear();
            return;
        }
        if !open {
            self.chord_wheel.open = false;
        }
        if self.chord_wheel.open {
            if let Some(pick) = pick {
                if self.chord_wheel.hold {
                    if pick.is_some() {
                        // Picking with Hold on latches the picked shape so it
                        // carries on after the wheel closes.
                        let slot = self.chord_wheel.hover;
                        self.send_chord_audition(slot, Instant::now(), root);
                    } else {
                        self.chord_wheel.held = None;
                        self.chord_wheel.pending = None;
                        self.stop_chord_audition();
                    }
                } else {
                    self.stop_chord_audition();
                }
            } else {
                let hover = self.chord_wheel.hover;
                self.update_chord_audition(ctx, hover, root);
            }
        } else if !self.chord_wheel.hold {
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

    #[test]
    fn picker_pair_tiles_side_by_side_or_at_opposite_edges() {
        let size = Vec2::new(772.0, 560.0);
        // A wide screen holds both windows whole, side by side with no overlap.
        let wide = egui::Rect::from_min_size(egui::pos2(0.0, 0.0), Vec2::new(1920.0, 1080.0));
        let (chord, spiral) = tile_picker_pair(wide, size, size);
        assert!(chord.x >= 12.0 && chord.y >= 12.0);
        assert!(spiral.x >= chord.x + 772.0 + 8.0);
        assert!(spiral.x + 772.0 <= wide.right() - 12.0 + 0.5);
        assert!(chord.y + 560.0 <= wide.bottom() - 12.0 + 0.5);
        assert!(spiral.y + 560.0 <= wide.bottom() - 12.0 + 0.5);
        assert!((chord.y - spiral.y).abs() < 0.01, "side by side shares a top edge");
        // Only height allows a stack.
        let tall = egui::Rect::from_min_size(egui::pos2(0.0, 0.0), Vec2::new(1200.0, 1300.0));
        let (chord, spiral) = tile_picker_pair(tall, size, size);
        assert!((chord.x - spiral.x).abs() < 0.01);
        assert!(spiral.y >= chord.y + 560.0 + 8.0);
        assert!(spiral.y + 560.0 <= tall.bottom() - 12.0 + 0.5);
        // A laptop screen fits neither: opposite edges, Snail Keys a titlebar
        // lower, both inside the screen and both titlebars visible.
        let small = egui::Rect::from_min_size(egui::pos2(0.0, 0.0), Vec2::new(1440.0, 900.0));
        let (chord, spiral) = tile_picker_pair(small, size, size);
        assert_eq!(chord.x, 12.0);
        assert_eq!(spiral.x, 1440.0 - 772.0 - 12.0);
        assert_eq!(chord.y, 176.0);
        assert_eq!(spiral.y, 220.0);
        assert!(spiral.y > chord.y, "the second titlebar sits below the first");
        assert!(chord.y + 560.0 <= small.bottom() - 12.0 + 0.5);
        assert!(spiral.y + 560.0 <= small.bottom() - 12.0 + 0.5);
    }

    #[test]
    fn recorded_hover_writes_the_voiced_chord_at_the_playhead() {
        use crate::model::RowMark;
        let ctx = egui::Context::default();
        let mut app = NativeApp::new(
            &ctx,
            empty_project(),
            None,
            None,
            crate::instance::OpenInbox::default(),
        );
        app.show_welcome = false;
        app.tab = Tab::Pattern;
        app.pattern = 0;
        app.cursor_row = 0;
        app.cursor_track = 0;
        app.octave = 4;
        let list = slots();
        let maj = list.iter().position(|s| s.id == Some("maj")).expect("maj slot") as i32;
        let min = list.iter().position(|s| s.id == Some("min")).expect("min slot") as i32;
        let rows = app.project.pattern_rows(0);
        app.project.set_cell_inst(0, 5, 0, Some(7));
        app.chord_wheel.write.length = NoteLength::Two;
        let expected_len = NoteLength::Two
            .ticks(app.project.speed(), rows.saturating_sub(5))
            .unwrap();
        // Rest on a slot until its dwell runs out, then run one more frame.
        let rest_on = |app: &mut NativeApp, slot: i32| {
            app.update_chord_audition(&ctx, slot, 48.0);
            app.chord_wheel.pending = Some((slot, Instant::now() - AUDITION_DWELL));
            app.update_chord_audition(&ctx, slot, 48.0);
        };
        // Stopped: the hover sounds, but there is no playhead to write on.
        rest_on(&mut app, maj);
        assert!(app.chord_wheel.audition.as_ref().is_some_and(|a| a.slot == maj));
        assert!(app.project.cell_notes(0, 5, 0).is_empty());
        app.playing = true;
        app.play_started = Some(Instant::now());
        app.marks = vec![RowMark {
            frame: 0,
            order: 0,
            row: 5,
        }];
        // REC off: a new hover sounds, still nothing written.
        rest_on(&mut app, min);
        assert!(app.chord_wheel.audition.as_ref().is_some_and(|a| a.slot == min));
        assert!(app.project.cell_notes(0, 5, 0).is_empty());
        // REC armed through the shared switch: resting on a shape writes it at
        // the playhead, voiced like a click, with the shared Length, keeping
        // the cell's instrument.
        app.set_picker_rec(true);
        assert!(app.picker_rec);
        assert!(app.status.contains("Record armed"));
        let undo = app.undo.len();
        rest_on(&mut app, maj);
        assert_eq!(app.project.cell_notes(0, 5, 0), vec![48.0, 52.0, 55.0]);
        assert_eq!(
            app.project.cell_value(0, 5, 0).unwrap()["len"],
            json!(expected_len)
        );
        assert_eq!(app.project.cell_inst(0, 5, 0), Some(7));
        assert_eq!(app.undo.len(), undo + 1, "one undo step");
        assert_eq!(app.cursor_row, 0, "the cursor stays put");
        assert!(
            app.status.contains("Recorded maj"),
            "status was {}",
            app.status
        );
        // A still pointer on the same slot that already settled does not arm
        // again after another picker takes the voices.
        app.yield_chord_audition("Snail Keys");
        app.update_chord_audition(&ctx, maj, 48.0);
        assert!(app.chord_wheel.audition.is_none());
        assert!(app.chord_wheel.pending.is_none());
        assert_eq!(app.undo.len(), undo + 1, "nothing re-recorded");
        // Moving to another slot arms one new dwell and records that shape.
        rest_on(&mut app, min);
        assert_eq!(app.project.cell_notes(0, 5, 0), vec![48.0, 51.0, 55.0]);
        assert_eq!(app.undo.len(), undo + 2, "each rest is one undo step");
        // Hold and picks latch and sound without writing.
        app.chord_wheel.hold = true;
        let held_cell = app.project.cell_notes(0, 5, 0);
        assert!(app.send_chord_audition(maj, Instant::now(), 48.0));
        assert_eq!(app.project.cell_notes(0, 5, 0), held_cell);
        // A stopped transport turns recording off again.
        app.playing = false;
        app.chord_wheel.hold = false;
        rest_on(&mut app, maj);
        assert_eq!(app.project.cell_notes(0, 5, 0), held_cell);
        assert!(app.chord_wheel.audition.as_ref().is_some_and(|a| a.slot == maj));
        app.set_picker_rec(false);
        assert!(!app.picker_rec);
        assert!(app.status.contains("Record off"));
    }

    fn chord_header_texts(app: &mut NativeApp, ctx: &egui::Context) -> Vec<(String, egui::Rect)> {
        let input = egui::RawInput {
            screen_rect: Some(egui::Rect::from_min_size(
                egui::pos2(0.0, 0.0),
                egui::vec2(1440.0, 900.0),
            )),
            ..Default::default()
        };
        let out = ctx.run(input, |ctx| app.chord_wheel_window(ctx));
        fn walk(shape: &egui::Shape, acc: &mut Vec<(String, egui::Rect)>) {
            match shape {
                egui::Shape::Text(t) => acc.push((
                    t.galley.text().to_string(),
                    egui::Rect::from_min_size(t.pos, t.galley.size()),
                )),
                egui::Shape::Vec(v) => {
                    for s in v {
                        walk(s, acc);
                    }
                }
                _ => {}
            }
        }
        let mut texts = Vec::new();
        for cs in &out.shapes {
            walk(&cs.shape, &mut texts);
        }
        texts
    }

    #[test]
    fn chordomat_header_caption_never_runs_into_the_pills() {
        let ctx = egui::Context::default();
        let mut app = NativeApp::new(
            &ctx,
            empty_project(),
            None,
            None,
            crate::instance::OpenInbox::default(),
        );
        app.show_welcome = false;
        app.octave = 4;
        app.spiral.open = true;
        app.chord_wheel.open = true;
        let list = slots();
        let maj = list.iter().position(|s| s.id == Some("maj")).expect("maj slot") as i32;
        // Caption, hover, selected, hold, held slot. The widest case has all
        // three pills (FIT comes with Snail Keys) and the longest caption.
        let cases: [(&str, i32, Option<&str>, bool, i32); 3] = [
            ("POINTER", maj, None, false, -1),
            ("CHOSEN", -1, Some("maj"), false, -1),
            ("HELD", -1, None, true, maj),
        ];
        for (label, hover, selected, hold, held) in cases {
            app.chord_wheel.hover = hover;
            app.chord_wheel.selected = selected.map(str::to_string);
            app.chord_wheel.hold = hold;
            app.chord_wheel.held = (held >= 0).then_some(held);
            app.chord_wheel.dwell_hover = -2;
            let _ = chord_header_texts(&mut app, &ctx);
            let texts = chord_header_texts(&mut app, &ctx);
            let find = |name: &str| {
                texts
                    .iter()
                    .find(|(t, _)| t == name || t.starts_with(&format!("{name} \u{b7}")))
                    .unwrap_or_else(|| {
                        panic!("{label}: {name} not drawn in {:?}", texts.iter().map(|(t, _)| t.as_str()).collect::<Vec<_>>())
                    })
                    .1
            };
            let caption = find(label);
            let pills = [find("REC"), find("HOLD"), find("FIT")];
            let left_pill = pills.iter().map(|r| r.left()).fold(f32::INFINITY, f32::min);
            assert!(
                caption.right() <= left_pill - 2.0,
                "{label} caption {:?} runs into the pills at {left_pill}",
                caption
            );
            let win = app.chord_wheel.window_rect.expect("window rect");
            let right_pill = pills.iter().map(|r| r.right()).fold(f32::NEG_INFINITY, f32::max);
            assert!(
                right_pill <= win.right(),
                "{label} pills end at {right_pill}, outside the window at {}",
                win.right()
            );
            // The pills sit on one row with even spacing.
            assert!((pills[0].center().y - pills[1].center().y).abs() < 0.5);
        }
    }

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

    #[test]
    fn note_lengths_map_rows_to_clamped_gate_ticks() {
        assert_eq!(NoteLength::ALL.len(), 7);
        assert_eq!(NoteLength::default(), NoteLength::Auto);
        assert_eq!(NoteLength::Auto.label(), "Auto");
        assert_eq!(NoteLength::Half.label(), "1/2 row");
        assert_eq!(NoteLength::Auto.ticks(6.0, 32), None);
        assert_eq!(NoteLength::Half.ticks(6.0, 32), Some(3));
        assert_eq!(NoteLength::One.ticks(6.0, 32), Some(6));
        assert_eq!(NoteLength::Two.ticks(6.0, 32), Some(12));
        assert_eq!(NoteLength::Four.ticks(6.0, 32), Some(24));
        assert_eq!(NoteLength::Eight.ticks(6.0, 32), Some(48));
        assert_eq!(NoteLength::Sixteen.ticks(6.0, 32), Some(96));
        // A gate never runs past the end of the pattern or below one tick.
        assert_eq!(NoteLength::Sixteen.ticks(6.0, 4), Some(24));
        assert_eq!(NoteLength::Half.ticks(1.0, 0), Some(1));
    }

    #[test]
    fn held_chords_match_shapes_and_draw_their_own_figures() {
        let p = project_12();
        let maj = held_chord_info(&p, &[7.0, 0.0, 4.0, 4.0], 96).expect("major held chord");
        assert_eq!(maj.notes, vec![0.0, 4.0, 7.0]);
        assert_eq!(maj.name, "maj");
        assert_eq!(maj.shape.as_ref().map(|s| s.id.as_str()), Some("maj"));
        assert!(maj.exact);
        assert_eq!(maj.signature.len(), 97);
        assert!(maj.signature.iter().all(|q| q[0].is_finite() && q[1].is_finite()));
        assert_eq!(maj.intervals.len(), 3);
        assert!((maj.intervals[0].0).abs() < 1e-9);
        assert!((maj.intervals[1].0 - 400.0).abs() < 1e-6);
        assert_eq!((maj.intervals[1].1.n, maj.intervals[1].1.d), (5, 4));
        assert!((maj.intervals[2].0 - 700.0).abs() < 1e-6);
        assert_eq!((maj.intervals[2].1.n, maj.intervals[2].1.d), (3, 2));

        let min = held_chord_info(&p, &[0.0, 3.0, 7.0], 96).expect("minor held chord");
        assert_eq!(min.name, "min");
        assert_ne!(maj.signature, min.signature);

        // First inversion still spells major, with its own figure and intervals.
        let inv = held_chord_info(&p, &[12.0, 4.0, 7.0], 96).expect("inverted held chord");
        assert_eq!(inv.notes, vec![4.0, 7.0, 12.0]);
        assert_eq!(inv.shape.as_ref().map(|s| s.id.as_str()), Some("maj"));
        assert_ne!(inv.signature, maj.signature);
        assert!((inv.intervals[1].0 - 300.0).abs() < 1e-6);

        // Unrecognized keys still get a figure and their actual intervals, and
        // keep the nearest Chordomat shape for the link back to the wheel.
        let odd = held_chord_info(&p, &[0.0, 1.0], 96).expect("two-note cluster");
        assert!(odd.shape.is_none());
        assert_eq!(odd.name, "unclassified");
        assert!(!odd.exact);
        assert_eq!(odd.intervals.len(), 2);
        assert!((odd.intervals[1].0 - 100.0).abs() < 1e-6);
        assert_eq!(odd.signature.len(), 97);
        assert!(
            odd.nearest.as_ref().is_some_and(|s| chord_by_id(&s.id).is_some()),
            "an unclassified chord still names the nearest shape"
        );
        // A classified chord carries no nearest fallback.
        assert!(maj.nearest.is_none());
        // Two held keys find a two-note shape when they spell one.
        let fifth = held_chord_info(&p, &[0.0, 7.0], 96).expect("two-note fifth");
        assert_eq!(fifth.name, "5");
        let pair = nearest_chord_shape(&p, &[0.0, 6.0]).expect("nearest to a tritone");
        assert_eq!(pair.id, "5");

        // Fewer than two sounding keys has no chord card.
        assert!(held_chord_info(&p, &[4.0], 96).is_none());
        assert!(held_chord_info(&p, &[4.0, 4.0], 96).is_none());
        assert!(held_chord_info(&p, &[-1.0, f64::NAN], 96).is_none());

        let p31 = project_31();
        let near = held_chord_info(&p31, &[0.0, 10.0, 18.0], 96).expect("31-EDO major");
        assert_eq!(near.name, "maj");
    }

}
