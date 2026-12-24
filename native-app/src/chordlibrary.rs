//! The personal chord and progression shelf, ported from the HTML app.
//!
//! A voicing is a shape plus the writer settings that make it a particular
//! arrangement; a progression is a sequence of those voicings with root motion
//! between them. The shelf is kept outside the song, in the app's saved
//! settings, so a progression can travel between projects. This module holds
//! only data and rules; the panel and the song writer live in the app.

use crate::model::Project;
use serde::{Deserialize, Serialize};
use std::sync::atomic::{AtomicU64, Ordering};
use std::time::{SystemTime, UNIX_EPOCH};

/// Built-in shape id and the short name the wheel shows for it.
pub const BUILTIN_SHAPES: &[(&str, &str)] = &[
    ("maj", "maj"),
    ("min", "min"),
    ("5", "5"),
    ("sus2", "sus2"),
    ("sus4", "sus4"),
    ("maj6", "6"),
    ("min6", "m6"),
    ("maj7", "maj7"),
    ("dom7", "7"),
    ("min7", "m7"),
    ("add9", "add9"),
    ("dim", "dim"),
    ("aug", "aug"),
    ("n3", "n3"),
    ("justmaj", "JM"),
    ("justmin", "Jm"),
    ("harm7", "h7"),
];

/// The id of a shape authored from its own intervals in cents.
pub const CUSTOM_CHORD_ID: &str = "custom";
/// The id of the shape built from the loaded scale rather than a list.
pub const SCALE_CHORD_ID: &str = "scale";
/// How many entries one shelf list keeps.
pub const LIBRARY_LIMIT: usize = 80;
/// Longest progression the builder stores.
pub const MAX_PROGRESSION_STEPS: usize = 32;

/// Common root motions, in periods, so they mean the same interval in any EDO.
pub const MOTION_CHOICES: &[(f64, &str)] = &[
    (0.0, "same root"),
    (7.0 / 12.0, "up a fifth"),
    (5.0 / 12.0, "up a fourth"),
    (-5.0 / 12.0, "down a fourth"),
    (-7.0 / 12.0, "down a fifth"),
    (2.0 / 12.0, "up a step"),
    (-2.0 / 12.0, "down a step"),
    (4.0 / 12.0, "up a major third"),
    (-3.0 / 12.0, "down a minor third"),
    (3.0 / 12.0, "up a minor third"),
    (-4.0 / 12.0, "down a major third"),
    (1.0 / 12.0, "up a semitone"),
    (-1.0 / 12.0, "down a semitone"),
];

pub fn chord_name(shape_id: &str) -> Option<&'static str> {
    BUILTIN_SHAPES
        .iter()
        .find(|(id, _)| *id == shape_id)
        .map(|(_, name)| *name)
}

#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
#[serde(default, rename_all = "camelCase")]
pub struct SavedChord {
    pub id: String,
    pub name: String,
    /// A built-in shape id, `scale`, or `custom` for authored intervals.
    pub shape_id: String,
    /// Cents above the root, only for shape_id `custom`.
    pub custom_cents: Option<Vec<f64>>,
    /// Which voice sits lowest: 0 is root position.
    pub inversion: i32,
    /// `close` or `open`.
    pub spread: String,
    /// Track the chord starts on; None starts at the cursor's track.
    pub start: Option<usize>,
    /// 1 stacks voices on neighbouring tracks, 2 leaves a track between.
    pub step: u8,
}

impl Default for SavedChord {
    fn default() -> Self {
        Self {
            id: String::new(),
            name: String::new(),
            shape_id: String::new(),
            custom_cents: None,
            inversion: 0,
            spread: "close".into(),
            start: None,
            step: 1,
        }
    }
}

/// A step's motion is measured from the previous step, in periods.
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
#[serde(default, rename_all = "camelCase")]
pub struct ProgressionStep {
    pub chord: SavedChord,
    pub motion: f64,
}

impl Default for ProgressionStep {
    fn default() -> Self {
        Self {
            chord: SavedChord::default(),
            motion: 0.0,
        }
    }
}

#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
#[serde(default, rename_all = "camelCase")]
pub struct SavedProgression {
    pub id: String,
    pub name: String,
    pub steps: Vec<ProgressionStep>,
    /// Milliseconds since the Unix epoch; 0 when unknown.
    pub saved_at: u64,
}

impl Default for SavedProgression {
    fn default() -> Self {
        Self {
            id: String::new(),
            name: "Progression".into(),
            steps: Vec::new(),
            saved_at: 0,
        }
    }
}

/// A named root move, so a favourite motion can be used in any progression.
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
#[serde(default, rename_all = "camelCase")]
pub struct SavedMotion {
    pub id: String,
    pub name: String,
    pub motion: f64,
    pub saved_at: u64,
}

impl Default for SavedMotion {
    fn default() -> Self {
        Self {
            id: String::new(),
            name: String::new(),
            motion: 0.0,
            saved_at: 0,
        }
    }
}

#[derive(Clone, Debug, Default, PartialEq, Serialize, Deserialize)]
#[serde(default)]
pub struct ChordLibrary {
    pub chords: Vec<SavedChord>,
    pub progressions: Vec<SavedProgression>,
    pub motions: Vec<SavedMotion>,
}

fn now_millis() -> u64 {
    SystemTime::now()
        .duration_since(UNIX_EPOCH)
        .map(|d| d.as_millis() as u64)
        .unwrap_or(0)
}

fn fresh_id(prefix: &str) -> String {
    static NEXT: AtomicU64 = AtomicU64::new(0);
    let n = NEXT.fetch_add(1, Ordering::Relaxed);
    format!("{prefix}{:x}{:x}", now_millis(), n)
}

fn short_name(raw: &str, fallback: &str) -> String {
    let trimmed = raw.trim();
    let picked = if trimmed.is_empty() { fallback } else { trimmed };
    picked.chars().take(80).collect()
}

/// The short name of a saved voicing's shape.
pub fn shape_label(chord: &SavedChord) -> String {
    if chord.shape_id == SCALE_CHORD_ID {
        "in-scale".into()
    } else if chord.shape_id == CUSTOM_CHORD_ID {
        "custom".into()
    } else {
        chord_name(&chord.shape_id)
            .map(|name| name.to_string())
            .unwrap_or_else(|| chord.shape_id.clone())
    }
}

pub fn inversion_label(inversion: i32) -> &'static str {
    match inversion.clamp(0, 3) {
        0 => "root position",
        1 => "1st inversion",
        2 => "2nd inversion",
        _ => "3rd inversion",
    }
}

/// A one-line description for a shelf row.
pub fn chord_description(chord: &SavedChord) -> String {
    format!(
        "{} · {} · {}",
        shape_label(chord),
        inversion_label(chord.inversion),
        if chord.spread == "open" { "open" } else { "close" }
    )
}

pub fn motion_label(motion: f64) -> String {
    if let Some((_, label)) = MOTION_CHOICES
        .iter()
        .find(|(value, _)| (value - motion).abs() < 1e-6)
    {
        return (*label).to_string();
    }
    let periods = motion * 12.0;
    let sign = if periods >= 0.0 { "+" } else { "" };
    format!("{sign}{periods:.2}/12 period")
}

/// Every root motion the panel offers, plus one exact value if it is unusual.
pub fn motion_choices(current: f64) -> Vec<(f64, String)> {
    let mut out: Vec<(f64, String)> = MOTION_CHOICES
        .iter()
        .map(|(value, label)| (*value, (*label).to_string()))
        .collect();
    if !out.iter().any(|(value, _)| (value - current).abs() < 1e-6) {
        out.push((current, motion_label(current)));
    }
    out
}

/// Validate a voicing read from storage or built by the panel.
pub fn normalise_saved_chord(raw: SavedChord) -> Option<SavedChord> {
    let shape_id = raw.shape_id.trim().to_string();
    let known = shape_id == SCALE_CHORD_ID
        || shape_id == CUSTOM_CHORD_ID
        || chord_name(&shape_id).is_some();
    if !known {
        return None;
    }
    let custom_cents = if shape_id == CUSTOM_CHORD_ID {
        let mut cents: Vec<f64> = raw
            .custom_cents
            .unwrap_or_default()
            .into_iter()
            .filter(|value| value.is_finite() && *value >= 0.0)
            .collect();
        cents.sort_by(|a, b| a.partial_cmp(b).unwrap_or(std::cmp::Ordering::Equal));
        cents.truncate(32);
        if cents.len() < 2 {
            return None;
        }
        if !cents.iter().any(|value| value.abs() < 1e-6) {
            cents.insert(0, 0.0);
        }
        Some(cents)
    } else {
        None
    };
    let fallback = shape_label(&SavedChord {
        shape_id: shape_id.clone(),
        ..SavedChord::default()
    });
    let name = short_name(&raw.name, &fallback);
    let id = if raw.id.trim().is_empty() {
        fresh_id("c")
    } else {
        raw.id.trim().to_string()
    };
    Some(SavedChord {
        id,
        name,
        shape_id,
        custom_cents,
        inversion: raw.inversion.clamp(0, 3),
        spread: if raw.spread == "open" { "open" } else { "close" }.into(),
        start: raw.start.map(|start| start.min(127)),
        step: if raw.step == 2 { 2 } else { 1 },
    })
}

/// Validate a stored progression; a step without a valid chord is discarded.
pub fn normalise_progression(raw: SavedProgression) -> Option<SavedProgression> {
    let mut steps: Vec<ProgressionStep> = Vec::new();
    for step in raw.steps {
        let Some(chord) = normalise_saved_chord(step.chord) else {
            continue;
        };
        let motion = if step.motion.is_finite() {
            step.motion.clamp(-4.0, 4.0)
        } else {
            0.0
        };
        steps.push(ProgressionStep { chord, motion });
        if steps.len() >= MAX_PROGRESSION_STEPS {
            break;
        }
    }
    if steps.is_empty() {
        return None;
    }
    let id = if raw.id.trim().is_empty() {
        fresh_id("p")
    } else {
        raw.id.trim().to_string()
    };
    Some(SavedProgression {
        id,
        name: short_name(&raw.name, "Progression"),
        steps,
        saved_at: raw.saved_at,
    })
}

fn normalise_motion(raw: SavedMotion) -> Option<SavedMotion> {
    if !raw.motion.is_finite() {
        return None;
    }
    let motion = raw.motion.clamp(-4.0, 4.0);
    let fallback = motion_label(motion);
    let id = if raw.id.trim().is_empty() {
        fresh_id("m")
    } else {
        raw.id.trim().to_string()
    };
    Some(SavedMotion {
        id,
        name: short_name(&raw.name, &fallback),
        motion,
        saved_at: raw.saved_at,
    })
}

fn keep_last<T>(mut list: Vec<T>) -> Vec<T> {
    if list.len() > LIBRARY_LIMIT {
        let drop = list.len() - LIBRARY_LIMIT;
        list.drain(0..drop);
    }
    list
}

impl ChordLibrary {
    /// A clean copy: invalid entries are skipped and ranges are clamped.
    /// Everything already written by the app passes through unchanged.
    pub fn normalised(self) -> ChordLibrary {
        ChordLibrary {
            chords: keep_last(
                self.chords
                    .into_iter()
                    .filter_map(normalise_saved_chord)
                    .collect(),
            ),
            progressions: keep_last(
                self.progressions
                    .into_iter()
                    .filter_map(normalise_progression)
                    .collect(),
            ),
            motions: keep_last(self.motions.into_iter().filter_map(normalise_motion).collect()),
        }
    }

    /// Save a voicing by name. The same name replaces its earlier entry.
    pub fn save_chord(&mut self, chord: SavedChord) -> Option<SavedChord> {
        let clean = normalise_saved_chord(chord)?;
        let key = clean.name.to_lowercase();
        let same = self
            .chords
            .iter()
            .position(|entry| entry.name.to_lowercase() == key);
        let saved = if let Some(index) = same {
            SavedChord {
                id: self.chords[index].id.clone(),
                ..clean
            }
        } else {
            clean
        };
        if let Some(index) = same {
            self.chords[index] = saved.clone();
        } else {
            self.chords.push(saved.clone());
            self.chords = keep_last(std::mem::take(&mut self.chords));
        }
        Some(saved)
    }

    pub fn delete_chord(&mut self, chord_id: &str) -> bool {
        let before = self.chords.len();
        self.chords.retain(|chord| chord.id != chord_id);
        self.chords.len() != before
    }

    /// Save a progression by name. The same name replaces its earlier entry.
    pub fn save_progression(
        &mut self,
        progression: SavedProgression,
    ) -> Option<SavedProgression> {
        let clean = normalise_progression(progression)?;
        let key = clean.name.to_lowercase();
        let same = self
            .progressions
            .iter()
            .position(|entry| entry.name.to_lowercase() == key);
        let saved = SavedProgression {
            id: same
                .map(|index| self.progressions[index].id.clone())
                .unwrap_or(clean.id),
            saved_at: now_millis(),
            ..clean
        };
        if let Some(index) = same {
            self.progressions[index] = saved.clone();
        } else {
            self.progressions.push(saved.clone());
            self.progressions = keep_last(std::mem::take(&mut self.progressions));
        }
        Some(saved)
    }

    pub fn delete_progression(&mut self, progression_id: &str) -> bool {
        let before = self.progressions.len();
        self.progressions
            .retain(|progression| progression.id != progression_id);
        self.progressions.len() != before
    }

    /// Save a named root motion. The same name replaces its earlier entry.
    pub fn save_motion(&mut self, motion: SavedMotion) -> Option<SavedMotion> {
        let clean = normalise_motion(motion)?;
        let key = clean.name.to_lowercase();
        let same = self
            .motions
            .iter()
            .position(|entry| entry.name.to_lowercase() == key);
        let saved = SavedMotion {
            id: same
                .map(|index| self.motions[index].id.clone())
                .unwrap_or(clean.id),
            saved_at: now_millis(),
            ..clean
        };
        if let Some(index) = same {
            self.motions[index] = saved.clone();
        } else {
            self.motions.push(saved.clone());
            self.motions = keep_last(std::mem::take(&mut self.motions));
        }
        Some(saved)
    }

    pub fn delete_motion(&mut self, motion_id: &str) -> bool {
        let before = self.motions.len();
        self.motions.retain(|motion| motion.id != motion_id);
        self.motions.len() != before
    }
}

/// The degree nearest a root motion, measured in periods from `root`.
///
/// Unlike a chord voice this search can descend: "down a fourth" must not stay
/// on the same root. The search is in cents and starts from the estimated
/// degree, so an uneven scale is not assumed to have equal steps. Degrees stay
/// at zero or above because a pattern cell cannot hold a negative note.
pub fn root_for_motion(project: &Project, root: f64, motion: f64) -> f64 {
    let period = project.tuning_period_cents();
    let target = project.degree_to_cents(root) + motion * period;
    let dpo = project.degrees_per_octave().max(1.0);
    let estimate = (root + motion * dpo).round() as i64;
    let reach = (motion.abs() * dpo).ceil() as i64 + 2;
    let from = (estimate - reach).max(0);
    let to = (estimate + reach).max(from);
    let mut best = from;
    let mut best_delta = f64::INFINITY;
    for degree in from..=to {
        let delta = (project.degree_to_cents(degree as f64) - target).abs();
        if delta < best_delta {
            best_delta = delta;
            best = degree;
        }
    }
    best as f64
}

/// The roots of a progression, with each step's motion accumulating.
pub fn progression_roots(
    project: &Project,
    base_root: f64,
    steps: &[ProgressionStep],
) -> Vec<f64> {
    let mut motion = 0.0;
    steps
        .iter()
        .map(|step| {
            motion += step.motion;
            root_for_motion(project, base_root, motion)
        })
        .collect()
}

#[cfg(test)]
mod tests {
    use super::*;

    fn project_12() -> Project {
        Project {
            json: serde_json::json!({
                "tuning": { "name": "12-EDO", "divisions": 12, "periodCents": 1200, "rootHz": 16.351597831287414, "steps": null }
            }),
        }
    }

    fn chord(name: &str, shape: &str) -> SavedChord {
        SavedChord {
            name: name.into(),
            shape_id: shape.into(),
            ..SavedChord::default()
        }
    }

    #[test]
    fn voicing_keeps_shape_and_writer_settings() {
        let saved = normalise_saved_chord(SavedChord {
            id: "c1".into(),
            name: "  Bright  ".into(),
            shape_id: "maj".into(),
            inversion: 1,
            spread: "open".into(),
            start: Some(2),
            step: 2,
            ..SavedChord::default()
        })
        .expect("valid voicing");
        assert_eq!(saved.name, "Bright");
        assert_eq!(saved.inversion, 1);
        assert_eq!(saved.spread, "open");
        assert_eq!(saved.start, Some(2));
        assert_eq!(saved.step, 2);
        assert_eq!(chord_description(&saved), "maj · 1st inversion · open");
        assert_eq!(shape_label(&saved), "maj");
        assert!(normalise_saved_chord(chord("Bad", "nope")).is_none());
        // Missing names take the shape's short name; ranges are clamped.
        let unnamed = normalise_saved_chord(SavedChord {
            shape_id: "maj6".into(),
            inversion: 9,
            spread: "wide".into(),
            start: Some(500),
            step: 7,
            ..SavedChord::default()
        })
        .unwrap();
        assert_eq!(unnamed.name, "6");
        assert_eq!(unnamed.inversion, 3);
        assert_eq!(unnamed.spread, "close");
        assert_eq!(unnamed.start, Some(127));
        assert_eq!(unnamed.step, 1);
    }

    #[test]
    fn custom_intervals_are_cleaned_and_need_two_values() {
        let custom = normalise_saved_chord(SavedChord {
            name: "Glass".into(),
            shape_id: CUSTOM_CHORD_ID.into(),
            custom_cents: Some(vec![500.0, 200.0, f64::NAN, -10.0]),
            ..SavedChord::default()
        })
        .unwrap();
        assert_eq!(custom.custom_cents, Some(vec![0.0, 200.0, 500.0]));
        assert_eq!(shape_label(&custom), "custom");
        let one = SavedChord {
            shape_id: CUSTOM_CHORD_ID.into(),
            custom_cents: Some(vec![0.0]),
            ..SavedChord::default()
        };
        assert!(normalise_saved_chord(one).is_none());
    }

    #[test]
    fn motion_labels_use_common_intervals_or_exact_values() {
        assert_eq!(motion_label(7.0 / 12.0), "up a fifth");
        assert_eq!(motion_label(-5.0 / 12.0), "down a fourth");
        assert_eq!(motion_label(0.125), "+1.50/12 period");
        // 0.25 is already the minor third choice, so no extra entry appears.
        let common = motion_choices(0.25);
        assert_eq!(common.len(), MOTION_CHOICES.len());
        // An unusual motion adds one exact choice.
        let choices = motion_choices(0.125);
        assert_eq!(choices.len(), MOTION_CHOICES.len() + 1);
        assert!(choices.iter().any(|(value, _)| (*value - 0.125).abs() < 1e-9));
    }

    #[test]
    fn library_normalises_and_skips_bad_entries() {
        let progression = normalise_progression(SavedProgression {
            name: " Cadence ".into(),
            steps: vec![
                ProgressionStep {
                    chord: chord("Bright", "maj"),
                    motion: 0.0,
                },
                ProgressionStep {
                    chord: chord("Broken", "nope"),
                    motion: 0.5,
                },
                ProgressionStep {
                    chord: chord("Answer", "min"),
                    motion: 99.0,
                },
            ],
            ..SavedProgression::default()
        })
        .unwrap();
        assert_eq!(progression.name, "Cadence");
        assert_eq!(progression.steps.len(), 2);
        assert_eq!(progression.steps[1].motion, 4.0);
        assert!(normalise_progression(SavedProgression {
            steps: vec![ProgressionStep {
                chord: chord("Broken", "nope"),
                motion: 0.0,
            }],
            ..SavedProgression::default()
        })
        .is_none());
        let library = ChordLibrary {
            chords: vec![chord("Bright", "maj"), chord("Broken", "nope")],
            progressions: vec![progression],
            motions: vec![
                SavedMotion {
                    name: "Lift".into(),
                    motion: 7.0 / 12.0,
                    ..SavedMotion::default()
                },
                SavedMotion {
                    name: "Bad".into(),
                    motion: f64::NAN,
                    ..SavedMotion::default()
                },
            ],
        }
        .normalised();
        assert_eq!(library.chords.len(), 1);
        assert_eq!(library.progressions.len(), 1);
        assert_eq!(library.motions.len(), 1);
        assert_eq!(library.motions[0].name, "Lift");
        assert_eq!(library.motions[0].motion, 7.0 / 12.0);
        assert!(!library.chords[0].id.is_empty());
    }

    #[test]
    fn saving_by_name_replaces_and_keeps_the_id() {
        let mut library = ChordLibrary::default();
        let first = library
            .save_chord(SavedChord {
                name: "Bright".into(),
                shape_id: "maj".into(),
                inversion: 0,
                ..SavedChord::default()
            })
            .unwrap();
        let second = library
            .save_chord(SavedChord {
                name: "bright".into(),
                shape_id: "min".into(),
                inversion: 2,
                ..SavedChord::default()
            })
            .unwrap();
        assert_eq!(library.chords.len(), 1);
        assert_eq!(second.id, first.id);
        assert_eq!(second.shape_id, "min");
        assert_eq!(second.inversion, 2);
        assert!(library.delete_chord(&first.id));
        assert!(library.chords.is_empty());
        assert!(!library.delete_chord(&first.id));
    }

    #[test]
    fn progressions_and_motions_save_by_name() {
        let mut library = ChordLibrary::default();
        let progression = SavedProgression {
            name: "Cadence".into(),
            steps: vec![ProgressionStep {
                chord: chord("Bright", "maj"),
                motion: 0.0,
            }],
            ..SavedProgression::default()
        };
        let first = library.save_progression(progression.clone()).unwrap();
        let again = library
            .save_progression(SavedProgression {
                name: "CADENCE".into(),
                steps: vec![
                    ProgressionStep {
                        chord: chord("Bright", "maj"),
                        motion: 0.0,
                    },
                    ProgressionStep {
                        chord: chord("Answer", "min"),
                        motion: 7.0 / 12.0,
                    },
                ],
                ..SavedProgression::default()
            })
            .unwrap();
        assert_eq!(library.progressions.len(), 1);
        assert_eq!(again.id, first.id);
        assert_eq!(again.steps.len(), 2);
        assert!(again.saved_at > 0);
        assert!(library.delete_progression(&first.id));
        assert!(library.progressions.is_empty());

        let lift = library
            .save_motion(SavedMotion {
                name: "Lift".into(),
                motion: 7.0 / 12.0,
                ..SavedMotion::default()
            })
            .unwrap();
        let lift2 = library
            .save_motion(SavedMotion {
                name: "lift".into(),
                motion: 5.0 / 12.0,
                ..SavedMotion::default()
            })
            .unwrap();
        assert_eq!(library.motions.len(), 1);
        assert_eq!(lift2.id, lift.id);
        assert_eq!(lift2.motion, 5.0 / 12.0);
        assert!(library.delete_motion(&lift.id));
    }

    #[test]
    fn root_motion_accumulates_and_can_descend() {
        let p = project_12();
        let steps = vec![
            ProgressionStep {
                chord: chord("Bright", "maj"),
                motion: 0.0,
            },
            ProgressionStep {
                chord: chord("Answer", "min"),
                motion: 7.0 / 12.0,
            },
            ProgressionStep {
                chord: chord("Return", "maj"),
                motion: -5.0 / 12.0,
            },
        ];
        let roots = progression_roots(&p, 0.0, &steps);
        assert_eq!(roots, vec![0.0, 7.0, 2.0]);
        assert!(root_for_motion(&p, 24.0, -7.0 / 12.0) < 24.0);
        assert!(root_for_motion(&p, 24.0, 7.0 / 12.0) > 24.0);
        assert_eq!(root_for_motion(&p, 1.0, -7.0 / 12.0), 0.0);
    }
}
