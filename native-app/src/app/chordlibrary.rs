//! The chord library panel and the bridge from saved voicings/progressions to
//! the chord wheel and the song order. Data rules and storage live in
//! `crate::chordlibrary`; this module resolves shapes against the loaded
//! tuning, builds progressions, writes copied patterns and draws the panel.

use super::chordwheel::{
    chord_by_id, chord_spelling, chords, scale_chord, voiced_degrees, ChordShape, ChordWrite,
    NoteLength, SCALE_ID,
};
use super::*;
use crate::model::MAX_VOICES;
use crate::chordlibrary::{
    chord_description, inversion_label, motion_choices, motion_label, progression_roots,
    root_for_motion, shape_label, ChordLibrary, ProgressionStep, SavedChord, SavedMotion,
    SavedProgression, CUSTOM_CHORD_ID, MOTION_CHOICES, SCALE_CHORD_ID,
};
use egui::{Align2, Margin, Stroke, Vec2};
use std::borrow::Cow;

/// The shape a saved voicing means in this tuning and at this root.
pub(crate) fn resolve_saved_chord(
    project: &Project,
    root: f64,
    saved: &SavedChord,
) -> Option<ChordShape> {
    if saved.shape_id == SCALE_CHORD_ID {
        return scale_chord(project, root);
    }
    if saved.shape_id == CUSTOM_CHORD_ID {
        let cents = saved.custom_cents.as_ref()?;
        if cents.len() < 2 {
            return None;
        }
        return Some(ChordShape {
            id: format!("custom:{}", saved.id),
            name: saved.name.clone(),
            steps: &[],
            cents: Cow::Owned(cents.clone()),
            mood_label: "Custom",
            mood_text: "An interval set you saved yourself. Its voices are measured in cents from the root.",
        });
    }
    chord_by_id(&saved.shape_id)
}

/// Apply a saved voicing's inversion, spread and layout to the writer.
pub(crate) fn write_for(saved: &SavedChord) -> ChordWrite {
    ChordWrite {
        inversion: saved.inversion.clamp(0, 3),
        open_spread: saved.spread == "open",
        length: NoteLength::Auto,
        start: saved.start,
        step: if saved.step == 2 { 2 } else { 1 },
    }
}

/// A saved voicing built from a wheel shape.
pub(crate) fn chord_from_shape(shape: &ChordShape, write: &ChordWrite, name: &str) -> SavedChord {
    let custom = shape.id.starts_with("custom:") && !shape.cents.is_empty();
    let trimmed = name.trim();
    SavedChord {
        id: String::new(),
        name: if trimmed.is_empty() {
            shape.name.clone()
        } else {
            trimmed.to_string()
        },
        shape_id: if custom {
            CUSTOM_CHORD_ID.to_string()
        } else {
            shape.id.clone()
        },
        custom_cents: custom.then(|| shape.cents.to_vec()),
        inversion: write.inversion.clamp(0, 3),
        spread: if write.open_spread { "open" } else { "close" }.into(),
        start: write.start.map(|start| start.min(127)),
        step: if write.step() == 2 { 2 } else { 1 },
    }
}

// ------------------------------------------------------------- suggestions

#[derive(Clone, Copy, PartialEq, Eq)]
pub(crate) enum SuggestionStyle {
    Balanced,
    Common,
    Stepwise,
}

impl SuggestionStyle {
    fn label(self) -> &'static str {
        match self {
            SuggestionStyle::Balanced => "Balanced",
            SuggestionStyle::Common => "Lean on common tones",
            SuggestionStyle::Stepwise => "Prefer stepwise motion",
        }
    }
}

#[derive(Clone)]
pub(crate) struct ChordSuggestion {
    pub shape: ChordShape,
    /// Root motion from the previous chord, in periods.
    pub motion: f64,
    /// The root degree the suggestion lands on.
    pub root: f64,
    /// How many tones it shares with the chord it follows.
    pub shared: usize,
    pub reason: String,
    pub score: f64,
}

fn pitch_classes(intervals: &[f64], period: f64) -> Vec<f64> {
    let mut out: Vec<f64> = intervals.iter().map(|cents| cents.rem_euclid(period)).collect();
    out.sort_by(|a, b| a.partial_cmp(b).unwrap_or(std::cmp::Ordering::Equal));
    out
}

fn shared_classes(a: &[f64], b: &[f64], period: f64) -> usize {
    let mut shared = 0;
    for x in a {
        if b.iter().any(|y| {
            let gap = (x - y).abs();
            gap.min((period - gap).abs()) <= 30.0
        }) {
            shared += 1;
        }
    }
    shared
}

/// A fifth or fourth is the strongest root motion; a step is next.
fn motion_score(motion: f64) -> i32 {
    let at = motion.rem_euclid(1.0);
    let near = |target: f64| (at - target).abs() < 1e-6;
    if near(7.0 / 12.0) || near(5.0 / 12.0) {
        7
    } else if near(2.0 / 12.0) || near(10.0 / 12.0) {
        5
    } else if near(4.0 / 12.0)
        || near(8.0 / 12.0)
        || near(3.0 / 12.0)
        || near(9.0 / 12.0)
    {
        4
    } else if near(0.0) {
        1
    } else if near(6.0 / 12.0) {
        0
    } else {
        2
    }
}

/// A gentle next-chord aid: tries built-in shapes and the in-scale chord at
/// common root motions, then ranks them by common tones, root movement and
/// whether the tuning can spell them. Nothing here edits the song.
pub(crate) fn suggest_next(
    project: &Project,
    shape: &ChordShape,
    root: f64,
    limit: usize,
    style: SuggestionStyle,
) -> Vec<ChordSuggestion> {
    let period = project.tuning_period_cents();
    let current = chord_spelling(project, root, shape);
    let current_cents: Vec<f64> = current.iter().map(|voice| voice.cents).collect();
    let current_classes = pitch_classes(&current_cents, period);
    let mut candidate_motions: Vec<f64> = MOTION_CHOICES.iter().map(|(motion, _)| *motion).collect();
    candidate_motions.push(0.25);
    candidate_motions.push(-0.25);
    let mut out: Vec<ChordSuggestion> = Vec::new();
    let mut seen = std::collections::HashSet::new();

    let mut consider = |candidate: ChordShape, motion: f64| {
        let candidate_root = root_for_motion(project, root, motion);
        let voices = chord_spelling(project, candidate_root, &candidate);
        if voices.is_empty() {
            return;
        }
        let cents: Vec<f64> = voices.iter().map(|voice| voice.cents).collect();
        let classes = pitch_classes(&cents, period);
        let shared = shared_classes(&current_classes, &classes, period);
        let movement = motion_score(motion);
        if shared == 0 && movement < 5 {
            return;
        }
        if style == SuggestionStyle::Stepwise && movement != 5 {
            return;
        }
        let exact = voices.iter().all(|voice| voice.exact);
        let same_shape = candidate.id == shape.id;
        let shared_weight = match style {
            SuggestionStyle::Common => 6.0,
            SuggestionStyle::Stepwise => 3.0,
            SuggestionStyle::Balanced => 4.0,
        };
        let movement_weight = if style == SuggestionStyle::Stepwise { 4.0 } else { 2.0 };
        let score = shared as f64 * shared_weight
            + movement as f64 * movement_weight
            + if exact { 2.0 } else { -1.0 }
            + if same_shape { 1.0 } else { 0.0 };
        let key = format!("{}@{motion:.6}", candidate.id);
        if seen.contains(&key) {
            return;
        }
        // The chord the writer already has is not a suggestion.
        if same_shape && motion.abs() < 1e-6 {
            return;
        }
        seen.insert(key);
        let mut why: Vec<String> = Vec::new();
        if shared > 0 {
            why.push(format!(
                "{shared} shared tone{}",
                if shared == 1 { "" } else { "s" }
            ));
        } else {
            why.push("a fresh colour".into());
        }
        if motion.abs() > 1e-6 {
            why.push(motion_label(motion));
        }
        if !exact {
            why.push("not exact in this tuning".into());
        }
        out.push(ChordSuggestion {
            shape: candidate,
            motion,
            root: candidate_root,
            shared,
            reason: why.join(" · "),
            score,
        });
    };

    for motion in &candidate_motions {
        for candidate in chords() {
            consider(candidate.clone(), *motion);
        }
        let root_here = root_for_motion(project, root, *motion);
        if let Some(scale) = scale_chord(project, root_here) {
            consider(scale, *motion);
        }
    }

    out.sort_by(|a, b| {
        b.score
            .partial_cmp(&a.score)
            .unwrap_or(std::cmp::Ordering::Equal)
            .then_with(|| a.shape.name.to_lowercase().cmp(&b.shape.name.to_lowercase()))
    });
    let limit = limit.max(1);
    // Keep different colours first, then fill any remaining places with the
    // next best moves.
    let mut diverse: Vec<ChordSuggestion> = Vec::new();
    for candidate in &out {
        if diverse.len() >= limit {
            break;
        }
        if !diverse
            .iter()
            .any(|chosen| chosen.shape.id == candidate.shape.id)
        {
            diverse.push(candidate.clone());
        }
    }
    for candidate in &out {
        if diverse.len() >= limit {
            break;
        }
        if !diverse.iter().any(|chosen| {
            chosen.shape.id == candidate.shape.id
                && (chosen.motion - candidate.motion).abs() < 1e-9
        }) {
            diverse.push(candidate.clone());
        }
    }
    diverse
}

// -------------------------------------------------------- progression write

pub(crate) struct ProgressionWriteContext {
    /// The root under the cursor when the progression is placed.
    pub base_root: f64,
    /// The selected track every step writes on.
    pub start_track: usize,
    pub instrument: usize,
    /// The shared Chordomat/Snail Keys note length for each copied chord.
    pub length: NoteLength,
    /// The voice count of each song track, in order.
    pub track_voices: Vec<usize>,
}

pub(crate) struct ProgressionWriteResult {
    /// One copy per step that could be written.
    pub patterns: Vec<Value>,
    /// Steps that did not fit the tuning or the available tracks.
    pub skipped: usize,
    /// Most voices any step wrote; the target track is raised to fit.
    pub voices: usize,
}

pub(crate) struct PlacedProgression {
    pub patterns: Vec<usize>,
    pub skipped: usize,
    pub voices: usize,
}

fn set_written_note(cell: &mut Value, degree: f64, instrument: usize, len: Option<i64>) {
    if let Some(obj) = cell.as_object_mut() {
        obj.insert("note".into(), json!(degree));
        obj.remove("chord");
        obj.remove("voiceSpan");
        // Auto removes any old gate cloned from the source cell; rows set it.
        if let Some(l) = len {
            obj.insert("len".into(), json!(l));
        } else {
            obj.remove("len");
        }
        if obj.get("inst").is_none_or(|v| v.is_null()) {
            obj.insert("inst".into(), json!(instrument as u64));
        }
    }
}

/// Copy the source pattern once per progression step, write that step's chord
/// at row 0, and return the copies in step order. The source is never changed;
/// each copy keeps the groove, effects and automation of the source.
pub(crate) fn write_progression(
    project: &Project,
    source_pattern: usize,
    progression: &SavedProgression,
    context: &ProgressionWriteContext,
) -> ProgressionWriteResult {
    let roots = progression_roots(project, context.base_root, &progression.steps);
    let mut patterns: Vec<Value> = Vec::new();
    let mut skipped = 0usize;
    let mut most_voices = 0usize;
    for (index, step) in progression.steps.iter().enumerate() {
        let root = roots.get(index).copied().unwrap_or(context.base_root);
        let Some(shape) = resolve_saved_chord(project, root, &step.chord) else {
            skipped += 1;
            continue;
        };
        if source_pattern >= project.pattern_count() || context.track_voices.is_empty() {
            skipped += 1;
            continue;
        }
        let mut copy = project.json["patterns"][source_pattern].clone();
        copy["name"] = json!(format!("{} {}", progression.name, index + 1));
        let Some(line) = copy
            .get_mut("rows")
            .and_then(|rows| rows.get_mut(0))
            .and_then(|row| row.as_array_mut())
        else {
            skipped += 1;
            continue;
        };
        if line.is_empty() {
            skipped += 1;
            continue;
        }
        let write = write_for(&step.chord);
        let track_cap = context.track_voices.len().min(line.len());
        if track_cap == 0 {
            skipped += 1;
            continue;
        }
        // Always the selected track: old saved voicings may still carry a start
        // track, but the whole chord now lives in one cell there.
        let start = context.start_track.min(track_cap - 1);
        let degrees = voiced_degrees(project, root, &shape, &write);
        let keep = degrees.len().min(MAX_VOICES);
        if keep == 0 {
            skipped += 1;
            continue;
        }
        let len = context
            .length
            .ticks(project.speed(), project.pattern_rows(source_pattern));
        if let Some(cell) = line.get_mut(start) {
            set_written_note(cell, degrees[0], context.instrument, len);
            if keep > 1 {
                if let Some(obj) = cell.as_object_mut() {
                    obj.insert("chord".into(), json!(degrees[1..keep].to_vec()));
                }
            }
            most_voices = most_voices.max(keep);
            patterns.push(copy);
        } else {
            skipped += 1;
        }
    }
    ProgressionWriteResult {
        patterns,
        skipped,
        voices: most_voices,
    }
}

/// Append one copied pattern per progression step to the song and order.
/// One undo covers the whole phrase because the caller takes one snapshot.
pub(crate) fn place_progression(
    project: &mut Project,
    source_pattern: usize,
    progression: &SavedProgression,
    context: &ProgressionWriteContext,
) -> PlacedProgression {
    let result = write_progression(project, source_pattern, progression, context);
    let mut created: Vec<usize> = Vec::new();
    if !result.patterns.is_empty() {
        // Raise the selected track's voice count to fit the largest chord.
        let target = context
            .start_track
            .min(project.track_count_song().saturating_sub(1));
        if result.voices > 0 && result.voices > project.track_voices(target) {
            project.set_track_voices(target, result.voices.min(MAX_VOICES));
        }
        if !project.json.get("patterns").is_some_and(|v| v.is_array()) {
            project.json["patterns"] = json!([]);
        }
        let list = project.json["patterns"].as_array_mut().unwrap();
        for pattern in result.patterns {
            let index = list.len();
            list.push(pattern);
            created.push(index);
        }
        for &index in &created {
            project.add_order_slot(index);
        }
    }
    PlacedProgression {
        patterns: created,
        skipped: result.skipped,
        voices: result.voices,
    }
}

// -------------------------------------------------------------- panel state

#[derive(Clone, Copy)]
enum DraftAction {
    MoveUp(usize),
    MoveDown(usize),
    Remove(usize),
    SetMotion(usize, f64),
}

/// The chord library window and its draft. The shelf data (`data`) is saved in
/// the app settings; the inputs and progression draft live for the session.
pub(crate) struct ChordLibraryPanel {
    pub open: bool,
    pub data: ChordLibrary,
    pub draft: Vec<ProgressionStep>,
    pub voicing_name: String,
    pub custom_name: String,
    pub custom_intervals: String,
    pub custom_inversion: i32,
    pub custom_open: bool,
    pub motion_name: String,
    pub progression_name: String,
    pub suggestion_style: SuggestionStyle,
    pub note: String,
}

impl Default for ChordLibraryPanel {
    fn default() -> Self {
        Self {
            open: false,
            data: ChordLibrary::default(),
            draft: Vec::new(),
            voicing_name: String::new(),
            custom_name: String::new(),
            custom_intervals: "0, 386.314, 701.955".into(),
            custom_inversion: 0,
            custom_open: false,
            motion_name: String::new(),
            progression_name: String::new(),
            suggestion_style: SuggestionStyle::Balanced,
            note: String::new(),
        }
    }
}

fn small_btn(ui: &mut egui::Ui, label: &str, enabled: bool) -> egui::Response {
    let color = if enabled { pal().text_2 } else { pal().dim_2 };
    ui.add_enabled(
        enabled,
        egui::Button::new(RichText::new(label).size(11.0).color(color))
            .fill(pal().well)
            .stroke(Stroke::new(1.0_f32, pal().line))
            .corner_radius(4)
            .min_size(Vec2::new(24.0, 20.0)),
    )
}

impl NativeApp {
    /// Resolve a wheel selection id, including `custom:<saved id>` shapes.
    pub(crate) fn chord_shape_for_id(&self, id: &str, root: f64) -> Option<ChordShape> {
        if id == SCALE_ID {
            return scale_chord(&self.project, root);
        }
        if let Some(saved_id) = id.strip_prefix("custom:") {
            let saved = self
                .chord_library
                .data
                .chords
                .iter()
                .find(|chord| chord.id == saved_id)?;
            return resolve_saved_chord(&self.project, root, saved);
        }
        chord_by_id(id)
    }

    /// Load a saved voicing into the wheel and the chord writer.
    pub(crate) fn use_saved_chord(&mut self, saved: &SavedChord) -> bool {
        let root = self.chord_root();
        let Some(shape) = resolve_saved_chord(&self.project, root, saved) else {
            self.chord_library.note = format!(
                "{} does not fit the current tuning at this root",
                shape_label(saved)
            );
            self.status = format!("Voicing {} not loaded - its shape does not fit here", saved.name);
            return false;
        };
        // Keep the saved voicing's inversion and spread and the current note
        // length. Its start track is an old field the writer ignores: chords
        // go on the selected track now.
        let length = self.chord_wheel.write.length;
        let mut next = write_for(saved);
        next.length = length;
        self.drop_chord_hold();
        self.chord_wheel.write = next;
        self.chord_wheel.selected = Some(shape.id.clone());
        self.chord_library.note = format!("{} is now the wheel's chord", saved.name);
        self.status = format!("Voicing {} loaded", saved.name);
        true
    }

    /// Place a saved progression in the song: one copy of the current pattern
    /// per step, each with its chord written at row 0, appended to the order.
    pub(crate) fn add_progression_to_order(&mut self, progression: &SavedProgression) -> bool {
        if self.project.pattern_count() == 0 {
            self.status = "No pattern is selected for the progression".into();
            self.chord_library.note = self.status.clone();
            return false;
        }
        let source = self.pattern.min(self.project.pattern_count() - 1);
        let track_voices: Vec<usize> = (0..self.project.track_count_song())
            .map(|track| self.project.track_voices(track))
            .collect();
        if track_voices.is_empty() {
            self.status = format!(
                "Progression {}: no step fits this tuning or these tracks",
                progression.name
            );
            self.chord_library.note = self.status.clone();
            return false;
        }
        let context = ProgressionWriteContext {
            base_root: self.chord_root(),
            start_track: self.cursor_track,
            instrument: self.instrument,
            length: self.chord_wheel.write.length,
            track_voices,
        };
        self.push_undo();
        let placed = place_progression(&mut self.project, source, progression, &context);
        if placed.patterns.is_empty() {
            self.undo.pop();
            self.status = format!(
                "Progression {}: no step fits this tuning or these tracks",
                progression.name
            );
            self.chord_library.note = self.status.clone();
            return false;
        }
        let Some(&last_pattern) = placed.patterns.last() else {
            self.undo.pop();
            return false;
        };
        let target = context
            .start_track
            .min(self.project.track_count_song().saturating_sub(1));
        self.pattern = last_pattern;
        self.selected_order = self.project.order().len().saturating_sub(1);
        self.cursor_row = 0;
        self.cursor_track = target;
        self.reset_anchor();
        self.edit_field = Field::Note;
        self.hex_first = false;
        self.dirty = true;
        self.status = format!(
            "Progression {} -> {} order slot{} · track {:02X} · {} voice{}{}",
            progression.name,
            placed.patterns.len(),
            if placed.patterns.len() == 1 { "" } else { "s" },
            target,
            placed.voices,
            if placed.voices == 1 { "" } else { "s" },
            if placed.skipped > 0 {
                format!(
                    " · {} step{} could not be placed",
                    placed.skipped,
                    if placed.skipped == 1 { "" } else { "s" }
                )
            } else {
                String::new()
            }
        );
        true
    }

    pub(crate) fn chord_library_window(&mut self, ctx: &egui::Context) {
        if !self.chord_library.open {
            return;
        }
        let mut open = true;
        egui::Window::new("Chord library")
            .open(&mut open)
            .collapsible(false)
            .resizable(false)
            .default_width(800.0)
            .anchor(Align2::CENTER_CENTER, [0.0, 0.0])
            .show(ctx, |ui| {
                ui.set_width(776.0);
                egui::ScrollArea::vertical()
                    .id_salt("chord_library_scroll")
                    .max_height(640.0)
                    .auto_shrink([false, true])
                    .show(ui, |ui| {
                        self.chord_library_body(ui);
                    });
            });
        if !open {
            self.chord_library.open = false;
        }
    }

    fn chord_library_body(&mut self, ui: &mut egui::Ui) {
        let root = self.chord_root();
        let current = self
            .chord_wheel
            .selected
            .clone()
            .and_then(|id| self.chord_shape_for_id(&id, root));
        let write = self.chord_wheel.write.clone();

        // ---------------------------------------------------- current voicing
        let state = match &current {
            Some(shape) => format!(
                "{} · {} · {}",
                shape.name,
                inversion_label(self.chord_wheel.write.inversion),
                if self.chord_wheel.write.open_spread { "open" } else { "close" }
            ),
            None => "no chord chosen".into(),
        };
        ui.horizontal(|ui| {
            section(ui, "Current voicing");
            ui.label(RichText::new(state).size(10.5).color(pal().dim));
        });
        if let Some(shape) = current.clone() {
            ui.horizontal(|ui| {
                let hint = format!("Voicing name (default: {})", shape.name);
                ui.add(
                    egui::TextEdit::singleline(&mut self.chord_library.voicing_name)
                        .hint_text(hint)
                        .desired_width(260.0),
                );
                if btn(ui, "Save voicing", false)
                    .on_hover_text("Save the current shape, inversion and spread in My voicings")
                    .clicked()
                {
                    let name = if self.chord_library.voicing_name.trim().is_empty() {
                        shape.name.clone()
                    } else {
                        self.chord_library.voicing_name.trim().to_string()
                    };
                    let saved = chord_from_shape(&shape, &write, &name);
                    if let Some(done) = self.chord_library.data.save_chord(saved) {
                        self.chord_library.voicing_name.clear();
                        self.chord_library.note = format!("{} is in My voicings", done.name);
                        self.status = format!("Saved voicing {}", done.name);
                    } else {
                        self.chord_library.note =
                            "The voicing could not be saved - check its shape".into();
                    }
                }
            });
        } else {
            ui.label(
                RichText::new("Pick a chord on the wheel first, or save your own intervals below.")
                    .size(11.0)
                    .color(pal().dim),
            );
        }

        // ------------------------------------------------------ custom voicing
        divider(ui);
        ui.horizontal(|ui| {
            section(ui, "Custom voicing");
            ui.label(
                RichText::new("cents above the root, lowest first, for example 0, 386.314, 701.955")
                    .size(10.0)
                    .color(pal().dim),
            );
        });
        let mut save_custom = false;
        ui.horizontal_wrapped(|ui| {
            ui.add(
                egui::TextEdit::singleline(&mut self.chord_library.custom_name)
                    .hint_text("Custom name")
                    .desired_width(150.0),
            );
            ui.add(
                egui::TextEdit::singleline(&mut self.chord_library.custom_intervals)
                    .hint_text("0, 386.314, 701.955")
                    .desired_width(220.0),
            );
            let mut inversion = self.chord_library.custom_inversion.clamp(0, 3);
            egui::ComboBox::from_id_salt("cl_custom_inv")
                .selected_text(inversion_label(inversion))
                .width(128.0)
                .show_ui(ui, |ui| {
                    for i in 0..4 {
                        if ui.selectable_label(inversion == i, inversion_label(i)).clicked() {
                            inversion = i;
                        }
                    }
                });
            self.chord_library.custom_inversion = inversion;
            let mut open_spread = self.chord_library.custom_open;
            egui::ComboBox::from_id_salt("cl_custom_spread")
                .selected_text(if open_spread { "open" } else { "close" })
                .width(74.0)
                .show_ui(ui, |ui| {
                    if ui.selectable_label(!open_spread, "close").clicked() {
                        open_spread = false;
                    }
                    if ui.selectable_label(open_spread, "open").clicked() {
                        open_spread = true;
                    }
                });
            self.chord_library.custom_open = open_spread;
            if btn(ui, "Save custom", false)
                .on_hover_text("Save these intervals as a voicing; the first value is the root")
                .clicked()
            {
                save_custom = true;
            }
        });
        if save_custom {
            let values: Vec<f64> = self
                .chord_library
                .custom_intervals
                .split(|c: char| c == ',' || c.is_whitespace())
                .filter(|part| !part.is_empty())
                .filter_map(|part| part.parse::<f64>().ok())
                .filter(|value| value.is_finite())
                .collect();
            let usable = values.iter().filter(|value| **value >= 0.0).count();
            if usable < 2 {
                self.chord_library.note =
                    "A custom voicing needs at least two intervals at or above 0".into();
            } else {
                let name = if self.chord_library.custom_name.trim().is_empty() {
                    "Custom voicing".to_string()
                } else {
                    self.chord_library.custom_name.trim().to_string()
                };
                let saved = SavedChord {
                    id: String::new(),
                    name,
                    shape_id: CUSTOM_CHORD_ID.into(),
                    custom_cents: Some(values),
                    inversion: self.chord_library.custom_inversion.clamp(0, 3),
                    spread: if self.chord_library.custom_open { "open" } else { "close" }.into(),
                    start: None,
                    step: 1,
                };
                if let Some(done) = self.chord_library.data.save_chord(saved) {
                    self.chord_library.custom_name.clear();
                    self.chord_library.note = format!("{} is in My voicings", done.name);
                    self.status = format!("Saved custom voicing {}", done.name);
                } else {
                    self.chord_library.note =
                        "The custom voicing could not be saved - check its intervals".into();
                }
            }
        }

        // --------------------------------------------------------- my voicings
        divider(ui);
        ui.horizontal(|ui| {
            section(ui, "My voicings");
            ui.label(
                RichText::new(format!("· {}", self.chord_library.data.chords.len()))
                    .size(10.5)
                    .color(pal().dim),
            );
        });
        if self.chord_library.data.chords.is_empty() {
            ui.label(
                RichText::new(
                    "Save the current wheel shape here to give it a name and reuse it in progressions.",
                )
                .size(11.0)
                .color(pal().dim),
            );
        }
        for chord in self.chord_library.data.chords.clone() {
            ui.horizontal(|ui| {
                ui.vertical(|ui| {
                    ui.label(
                        RichText::new(truncate(&chord.name, 42))
                            .size(12.0)
                            .strong()
                            .color(pal().text),
                    );
                    ui.label(RichText::new(chord_description(&chord)).size(10.0).color(pal().dim));
                });
                ui.with_layout(Layout::right_to_left(Align::Center), |ui| {
                    if small_btn(ui, "x", true)
                        .on_hover_text(format!("Remove {} from My voicings", chord.name))
                        .clicked()
                        && self.chord_library.data.delete_chord(&chord.id)
                    {
                        self.chord_library.note = format!("{} removed", chord.name);
                    }
                    if small_btn(ui, "+ Step", true)
                        .on_hover_text(format!("Add {} to the progression below", chord.name))
                        .clicked()
                    {
                        self.chord_library.draft.push(ProgressionStep {
                            chord: chord.clone(),
                            motion: 0.0,
                        });
                        self.chord_library.note =
                            format!("{} added to the progression", chord.name);
                    }
                    if small_btn(ui, "Use", true)
                        .on_hover_text(format!("Load {} into the wheel and chord writer", chord.name))
                        .clicked()
                    {
                        self.use_saved_chord(&chord);
                    }
                });
            });
        }
        if let Some(shape) = &current {
            if btn(ui, "+ Add current voicing", false)
                .on_hover_text("Add the current wheel shape to the progression draft")
                .clicked()
            {
                let saved = chord_from_shape(shape, &write, &shape.name);
                let name = saved.name.clone();
                self.chord_library.draft.push(ProgressionStep {
                    chord: saved,
                    motion: 0.0,
                });
                self.chord_library.note = format!("{name} added to the progression");
            }
        }

        // -------------------------------------------------- build progression
        divider(ui);
        let draft_len = self.chord_library.draft.len();
        let mut clear_draft = false;
        ui.horizontal(|ui| {
            section(ui, "Build a progression");
            ui.label(
                RichText::new(format!(
                    "· {draft_len} step{}",
                    if draft_len == 1 { "" } else { "s" }
                ))
                .size(10.5)
                .color(pal().dim),
            );
            ui.with_layout(Layout::right_to_left(Align::Center), |ui| {
                if small_btn(ui, "Clear", draft_len > 0)
                    .on_hover_text("Clear the progression draft")
                    .clicked()
                {
                    clear_draft = true;
                }
            });
        });
        if clear_draft {
            self.chord_library.draft.clear();
            self.chord_library.note.clear();
        }
        let draft_len = self.chord_library.draft.len();
        if draft_len == 0 {
            ui.label(
                RichText::new(
                    "Add a voicing from above, or let the suggestions below choose the next move. A step keeps its own inversion, spread and root motion.",
                )
                .size(11.0)
                .color(pal().dim),
            );
        }
        let named_motions = self.chord_library.data.motions.clone();
        let mut draft_action: Option<DraftAction> = None;
        for i in 0..draft_len {
            let step = self.chord_library.draft[i].clone();
            ui.horizontal(|ui| {
                ui.label(
                    RichText::new(format!("{:02}", i + 1))
                        .monospace()
                        .size(10.5)
                        .color(pal().dim),
                );
                ui.vertical(|ui| {
                    ui.label(
                        RichText::new(truncate(&step.chord.name, 32))
                            .size(12.0)
                            .strong()
                            .color(pal().text),
                    );
                    ui.label(
                        RichText::new(chord_description(&step.chord))
                            .size(10.0)
                            .color(pal().dim),
                    );
                });
                ui.with_layout(Layout::right_to_left(Align::Center), |ui| {
                    if small_btn(ui, "x", true)
                        .on_hover_text("Remove this step")
                        .clicked()
                    {
                        draft_action = Some(DraftAction::Remove(i));
                    }
                    if small_btn(ui, "Down", i + 1 < draft_len)
                        .on_hover_text("Move this step later")
                        .clicked()
                    {
                        draft_action = Some(DraftAction::MoveDown(i));
                    }
                    if small_btn(ui, "Up", i > 0)
                        .on_hover_text("Move this step earlier")
                        .clicked()
                    {
                        draft_action = Some(DraftAction::MoveUp(i));
                    }
                    let mut choices = motion_choices(step.motion);
                    for saved_motion in &named_motions {
                        if !choices
                            .iter()
                            .any(|(value, _)| (value - saved_motion.motion).abs() < 1e-6)
                        {
                            choices.push((
                                saved_motion.motion,
                                format!(
                                    "{} · {}",
                                    saved_motion.name,
                                    motion_label(saved_motion.motion)
                                ),
                            ));
                        }
                    }
                    let selected_text = choices
                        .iter()
                        .find(|(value, _)| (value - step.motion).abs() < 1e-6)
                        .map(|(_, label)| label.clone())
                        .unwrap_or_else(|| motion_label(step.motion));
                    let mut chosen = step.motion;
                    egui::ComboBox::from_id_salt(format!("cl_step_motion_{i}"))
                        .selected_text(selected_text)
                        .width(140.0)
                        .show_ui(ui, |ui| {
                            for (value, label) in &choices {
                                if ui
                                    .selectable_label((chosen - *value).abs() < 1e-6, label)
                                    .clicked()
                                {
                                    chosen = *value;
                                }
                            }
                        });
                    if (chosen - step.motion).abs() > 1e-9 {
                        draft_action = Some(DraftAction::SetMotion(i, chosen.clamp(-4.0, 4.0)));
                    }
                });
            });
        }
        if let Some(action) = draft_action {
            let len = self.chord_library.draft.len();
            match action {
                DraftAction::MoveUp(i) if i > 0 && i < len => {
                    self.chord_library.draft.swap(i - 1, i);
                }
                DraftAction::MoveDown(i) if i + 1 < len => {
                    self.chord_library.draft.swap(i, i + 1);
                }
                DraftAction::Remove(i) if i < len => {
                    self.chord_library.draft.remove(i);
                }
                DraftAction::SetMotion(i, motion) if i < len => {
                    self.chord_library.draft[i].motion = motion;
                }
                _ => {}
            }
        }

        // ------------------------------------------------------ my root motions
        ui.add_space(8.0);
        ui.horizontal(|ui| {
            section(ui, "My root motions");
            ui.label(
                RichText::new(format!("· {}", self.chord_library.data.motions.len()))
                    .size(10.5)
                    .color(pal().dim),
            );
        });
        for saved in self.chord_library.data.motions.clone() {
            ui.horizontal(|ui| {
                ui.vertical(|ui| {
                    ui.label(
                        RichText::new(truncate(&saved.name, 36))
                            .size(11.5)
                            .strong()
                            .color(pal().text),
                    );
                    ui.label(RichText::new(motion_label(saved.motion)).size(9.5).color(pal().dim));
                });
                ui.with_layout(Layout::right_to_left(Align::Center), |ui| {
                    if small_btn(ui, "x", true)
                        .on_hover_text(format!("Remove {} from My root motions", saved.name))
                        .clicked()
                        && self.chord_library.data.delete_motion(&saved.id)
                    {
                        self.chord_library.note = format!("{} removed", saved.name);
                    }
                    if small_btn(ui, "Use on last", !self.chord_library.draft.is_empty())
                        .on_hover_text("Set the last progression step to this root motion")
                        .clicked()
                    {
                        if let Some(last) = self.chord_library.draft.last_mut() {
                            last.motion = saved.motion;
                            self.chord_library.note =
                                format!("{} set on the last step", saved.name);
                        }
                    }
                });
            });
        }
        let mut save_motion_now = false;
        ui.horizontal(|ui| {
            ui.add(
                egui::TextEdit::singleline(&mut self.chord_library.motion_name)
                    .hint_text("Motion name")
                    .desired_width(180.0),
            );
            if small_btn(ui, "Save last motion", !self.chord_library.draft.is_empty())
                .on_hover_text("Save the last step's root motion by name for another progression")
                .clicked()
            {
                save_motion_now = true;
            }
        });
        if save_motion_now {
            let last_motion = self.chord_library.draft.last().map(|step| step.motion);
            if let Some(motion) = last_motion {
                let label = if self.chord_library.motion_name.trim().is_empty() {
                    motion_label(motion)
                } else {
                    self.chord_library.motion_name.trim().to_string()
                };
                let saved = SavedMotion {
                    id: String::new(),
                    name: label,
                    motion,
                    saved_at: 0,
                };
                if let Some(done) = self.chord_library.data.save_motion(saved) {
                    self.chord_library.motion_name.clear();
                    self.chord_library.note = format!("{} is in My root motions", done.name);
                }
            }
        }

        // ------------------------------------------------------------ suggestions
        ui.add_space(8.0);
        egui::Frame::new()
            .fill(pal().well)
            .stroke(Stroke::new(1.0_f32, pal().line_soft))
            .corner_radius(6)
            .inner_margin(Margin::same(8))
            .show(ui, |ui| {
                ui.horizontal_wrapped(|ui| {
                    section(ui, "Try next");
                    ui.label(
                        RichText::new("common tones, a friendly root move, spellable in this tuning")
                            .size(10.0)
                            .color(pal().dim),
                    );
                    let mut style = self.chord_library.suggestion_style;
                    egui::ComboBox::from_id_salt("cl_suggest_style")
                        .selected_text(style.label())
                        .width(170.0)
                        .show_ui(ui, |ui| {
                            for option in [
                                SuggestionStyle::Balanced,
                                SuggestionStyle::Common,
                                SuggestionStyle::Stepwise,
                            ] {
                                if ui
                                    .selectable_label(style == option, option.label())
                                    .clicked()
                                {
                                    style = option;
                                }
                            }
                        });
                    self.chord_library.suggestion_style = style;
                });
                let base = self.chord_root();
                let mut shape = current.clone();
                let mut root_here = base;
                let last = self.chord_library.draft.last().map(|step| step.chord.clone());
                if let Some(last_chord) = last {
                    let roots =
                        progression_roots(&self.project, base, &self.chord_library.draft);
                    root_here = roots.last().copied().unwrap_or(base);
                    shape = resolve_saved_chord(&self.project, root_here, &last_chord);
                }
                match shape {
                    None => {
                        ui.label(
                            RichText::new(
                                "Pick a chord on the wheel or add a step, then the suggestions can follow it.",
                            )
                            .size(10.5)
                            .color(pal().dim),
                        );
                    }
                    Some(shape) => {
                        let suggestions = suggest_next(
                            &self.project,
                            &shape,
                            root_here,
                            4,
                            self.chord_library.suggestion_style,
                        );
                        if suggestions.is_empty() {
                            ui.label(
                                RichText::new(format!(
                                    "No compatible shapes in {} at this root.",
                                    self.project.tuning_name()
                                ))
                                .size(10.5)
                                .color(pal().dim),
                            );
                        } else {
                            ui.horizontal_wrapped(|ui| {
                                for suggestion in &suggestions {
                                    let text = format!(
                                        "{} · {}\n{}",
                                        suggestion.shape.name,
                                        motion_label(suggestion.motion),
                                        suggestion.reason
                                    );
                                    let resp = ui
                                        .add(
                                            egui::Button::new(
                                                RichText::new(text).size(10.0).color(pal().text),
                                            )
                                            .fill(pal().panel)
                                            .stroke(Stroke::new(1.0_f32, pal().line))
                                            .corner_radius(4)
                                            .min_size(Vec2::new(150.0, 36.0)),
                                        )
                                        .on_hover_text(format!(
                                            "Add {} {} to the progression\nLands on degree {:.0} · {} shared tone{}",
                                            suggestion.shape.name,
                                            motion_label(suggestion.motion),
                                            suggestion.root,
                                            suggestion.shared,
                                            if suggestion.shared == 1 { "" } else { "s" }
                                        ));
                                    if resp.clicked() {
                                        let saved = chord_from_shape(
                                            &suggestion.shape,
                                            &write,
                                            &suggestion.shape.name,
                                        );
                                        let name = suggestion.shape.name.clone();
                                        let motion = suggestion.motion;
                                        let reason = suggestion.reason.clone();
                                        self.chord_library.draft.push(ProgressionStep {
                                            chord: saved,
                                            motion,
                                        });
                                        self.chord_library.note =
                                            format!("{name} added - {reason}");
                                    }
                                }
                            });
                        }
                    }
                }
            });

        let mut save_prog_now = false;
        ui.horizontal(|ui| {
            let placeholder = format!(
                "Progression {}",
                self.chord_library.data.progressions.len() + 1
            );
            ui.add(
                egui::TextEdit::singleline(&mut self.chord_library.progression_name)
                    .hint_text(placeholder)
                    .desired_width(240.0),
            );
            let can_save = !self.chord_library.draft.is_empty();
            ui.add_enabled_ui(can_save, |ui| {
                if btn(ui, "Save progression", false).clicked() {
                    save_prog_now = true;
                }
            });
        });
        if save_prog_now && !self.chord_library.draft.is_empty() {
            let title = if self.chord_library.progression_name.trim().is_empty() {
                format!(
                    "Progression {}",
                    self.chord_library.data.progressions.len() + 1
                )
            } else {
                self.chord_library.progression_name.trim().to_string()
            };
            let progression = SavedProgression {
                id: String::new(),
                name: title,
                steps: self.chord_library.draft.clone(),
                saved_at: 0,
            };
            if let Some(saved) = self.chord_library.data.save_progression(progression) {
                self.chord_library.draft.clear();
                self.chord_library.progression_name.clear();
                self.chord_library.note = format!("{} is in My progressions", saved.name);
                self.status = format!(
                    "Saved progression {} - add it from Order or the library",
                    saved.name
                );
            } else {
                self.chord_library.note = "The progression could not be saved".into();
            }
        }

        // ------------------------------------------------------ my progressions
        divider(ui);
        ui.horizontal(|ui| {
            section(ui, "My progressions");
            ui.label(
                RichText::new(format!("· {}", self.chord_library.data.progressions.len()))
                    .size(10.5)
                    .color(pal().dim),
            );
        });
        if self.chord_library.data.progressions.is_empty() {
            ui.label(
                RichText::new(
                    "Save a progression above. It appears beside Order as a chip, and Add to order places it in the song.",
                )
                .size(11.0)
                .color(pal().dim),
            );
        }
        let mut add_progression: Option<SavedProgression> = None;
        for progression in self.chord_library.data.progressions.clone() {
            let motions = progression
                .steps
                .iter()
                .map(|step| motion_label(step.motion))
                .collect::<Vec<_>>()
                .join(" · ");
            let sub = format!(
                "{} step{} · {}",
                progression.steps.len(),
                if progression.steps.len() == 1 { "" } else { "s" },
                motions
            );
            ui.horizontal(|ui| {
                ui.vertical(|ui| {
                    ui.label(
                        RichText::new(truncate(&progression.name, 42))
                            .size(12.0)
                            .strong()
                            .color(pal().text),
                    );
                    ui.label(RichText::new(truncate(&sub, 86)).size(10.0).color(pal().dim));
                });
                ui.with_layout(Layout::right_to_left(Align::Center), |ui| {
                    if small_btn(ui, "x", true)
                        .on_hover_text(format!("Remove {} from My progressions", progression.name))
                        .clicked()
                        && self.chord_library.data.delete_progression(&progression.id)
                    {
                        self.chord_library.note = format!("{} removed", progression.name);
                    }
                    if btn(ui, "Add to order", false)
                        .on_hover_text("Append a copied pattern for every step, with its chord at row 0")
                        .clicked()
                    {
                        add_progression = Some(progression.clone());
                    }
                });
            });
        }
        if let Some(progression) = add_progression {
            if self.add_progression_to_order(&progression) {
                self.chord_library.open = false;
            }
        }
        ui.add_space(4.0);
        ui.label(
            RichText::new(format!(
                "Use loads a voicing into the wheel and writer. Add to order places one copied pattern per step; Cmd+Z undoes the whole phrase. {} root motions are offered per step.",
                MOTION_CHOICES.len()
            ))
            .size(10.0)
            .color(pal().dim_2),
        );
        if !self.chord_library.note.is_empty() {
            ui.add_space(4.0);
            ui.label(
                RichText::new(&self.chord_library.note)
                    .size(11.0)
                    .color(pal().accent),
            );
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::chordlibrary::{
        normalise_progression, normalise_saved_chord, BUILTIN_SHAPES,
    };

    fn project_with(divisions: f64, track_voices: &[usize], rows: usize) -> Project {
        let tracks: Vec<Value> = track_voices
            .iter()
            .enumerate()
            .map(|(i, voices)| {
                json!({
                    "name": format!("Track {}", i + 1),
                    "voices": voices,
                    "gain": 1.0,
                    "pan": 0.5,
                    "mute": false,
                    "solo": false
                })
            })
            .collect();
        let empty_row = || {
            Value::Array(
                (0..track_voices.len())
                    .map(|_| json!({ "note": null, "inst": null, "vol": null, "fx": null }))
                    .collect(),
            )
        };
        Project {
            json: json!({
                "title": "Chord test",
                "bpm": 125,
                "speed": 6,
                "tuning": {
                    "name": format!("{divisions}-EDO"),
                    "divisions": divisions,
                    "periodCents": 1200,
                    "rootHz": 16.351597831287414,
                    "steps": null
                },
                "tracks": tracks,
                "instruments": [{ "name": "Inst", "wave": "saw" }],
                "patterns": [{ "name": "Groove", "lines": rows, "rows": (0..rows).map(|_| empty_row()).collect::<Vec<_>>() }],
                "order": [0]
            }),
        }
    }

    fn project_12() -> Project {
        project_with(12.0, &[1, 1, 1, 1], 4)
    }

    fn saved_maj(start: Option<usize>, step: u8) -> SavedChord {
        SavedChord {
            id: "c1".into(),
            name: "Bright".into(),
            shape_id: "maj".into(),
            inversion: 0,
            spread: "close".into(),
            start,
            step,
            ..SavedChord::default()
        }
    }

    fn progression(name: &str, steps: Vec<ProgressionStep>) -> SavedProgression {
        SavedProgression {
            id: "p1".into(),
            name: name.into(),
            steps,
            saved_at: 0,
        }
    }

    fn context(track_voices: &[usize]) -> ProgressionWriteContext {
        ProgressionWriteContext {
            base_root: 0.0,
            start_track: 0,
            instrument: 0,
            length: NoteLength::Auto,
            track_voices: track_voices.to_vec(),
        }
    }

    #[test]
    fn progression_copies_use_the_selected_length_and_auto_clears_old_gates() {
        let project = project_12();
        let mut source = project.json.clone();
        source["patterns"][0]["rows"][0][0]["note"] = json!(10);
        source["patterns"][0]["rows"][0][0]["len"] = json!(99);
        let source_project = Project { json: source };
        let prog = progression(
            "Lengths",
            vec![ProgressionStep {
                chord: saved_maj(Some(0), 1),
                motion: 0.0,
            }],
        );
        let mut ctx = context(&[1, 1, 1, 1]);
        ctx.length = NoteLength::Four;
        let result = write_progression(&source_project, 0, &prog, &ctx);
        assert_eq!(result.patterns.len(), 1);
        assert_eq!(result.patterns[0]["rows"][0][0]["len"], json!(24));
        assert_eq!(source_project.json["patterns"][0]["rows"][0][0]["len"], json!(99));
        let auto = write_progression(&source_project, 0, &prog, &context(&[1, 1, 1, 1]));
        assert!(auto.patterns[0]["rows"][0][0].get("len").is_none());
        // Source stays untouched even when Auto clears the copied cell's gate.
        assert_eq!(source_project.json["patterns"][0]["rows"][0][0]["len"], json!(99));
    }

    #[test]
    fn builtin_shape_table_matches_the_wheel() {
        assert_eq!(chords().len(), BUILTIN_SHAPES.len());
        for shape in chords() {
            let name = crate::chordlibrary::chord_name(&shape.id)
                .unwrap_or_else(|| panic!("shape {} is missing from BUILTIN_SHAPES", shape.id));
            assert_eq!(name, shape.name);
        }
    }

    #[test]
    fn saved_voicing_resolves_and_restores_the_writer() {
        let p = project_12();
        let maj = chord_by_id("maj").unwrap();
        let saved = normalise_saved_chord(SavedChord {
            id: "c9".into(),
            name: "Bright".into(),
            shape_id: "maj".into(),
            inversion: 1,
            spread: "open".into(),
            start: Some(2),
            step: 2,
            ..SavedChord::default()
        })
        .unwrap();
        let shape = resolve_saved_chord(&p, 0.0, &saved).expect("maj resolves");
        assert_eq!(shape.id, "maj");
        let writer = write_for(&saved);
        assert_eq!(writer.inversion, 1);
        assert!(writer.open_spread);
        assert_eq!(writer.start, Some(2));
        assert_eq!(writer.step(), 2);
        // A saved stacked layout replaces an every-other-track wheel layout.
        let stacked = SavedChord {
            step: 1,
            ..saved.clone()
        };
        assert_eq!(write_for(&stacked).step(), 1);
        let from_wheel = chord_from_shape(&maj, &writer, "From wheel");
        assert_eq!(from_wheel.shape_id, "maj");
        assert_eq!(from_wheel.inversion, 1);
        assert_eq!(from_wheel.spread, "open");
        assert_eq!(from_wheel.start, Some(2));
        assert_eq!(from_wheel.step, 2);
        // An unknown shape does not resolve.
        let broken = SavedChord {
            name: "Broken".into(),
            shape_id: "nope".into(),
            ..SavedChord::default()
        };
        assert!(resolve_saved_chord(&p, 0.0, &broken).is_none());
    }

    #[test]
    fn scale_voicing_resolves_only_where_the_scale_stacks() {
        let p = project_12();
        let scale = SavedChord {
            name: "Scale".into(),
            shape_id: SCALE_CHORD_ID.into(),
            ..SavedChord::default()
        };
        assert!(resolve_saved_chord(&p, 0.0, &scale).is_none());
        let mut seven = project_with(7.0, &[1, 1, 1, 1], 4);
        seven.json["tuning"] = json!({
            "name": "Test 7", "divisions": 7, "periodCents": 1200,
            "rootHz": 16.351597831287414, "steps": [0, 200, 350, 500, 700, 850, 1000]
        });
        let shape = resolve_saved_chord(&seven, 0.0, &scale).expect("seven-step scale stacks");
        assert_eq!(shape.id, "scale");
        assert_eq!(shape.name, "in-scale");
    }

    #[test]
    fn custom_voicing_resolves_and_keeps_its_intervals() {
        let p = project_12();
        let saved = normalise_saved_chord(SavedChord {
            id: "c7".into(),
            name: "Glass".into(),
            shape_id: CUSTOM_CHORD_ID.into(),
            custom_cents: Some(vec![500.0, 0.0, 200.0]),
            ..SavedChord::default()
        })
        .unwrap();
        let shape = resolve_saved_chord(&p, 0.0, &saved).expect("custom resolves");
        assert_eq!(shape.id, "custom:c7");
        assert_eq!(shape.name, "Glass");
        assert_eq!(shape.cents.as_ref(), &[0.0, 200.0, 500.0]);
        let from_wheel = chord_from_shape(&shape, &ChordWrite::default(), "Glass");
        assert_eq!(from_wheel.shape_id, CUSTOM_CHORD_ID);
        assert_eq!(from_wheel.custom_cents, Some(vec![0.0, 200.0, 500.0]));
    }

    #[test]
    fn suggestions_are_diverse_and_follow_the_style() {
        let p = project_12();
        let maj = chord_by_id("maj").unwrap();
        let suggestions = suggest_next(&p, &maj, 0.0, 4, SuggestionStyle::Balanced);
        assert!(!suggestions.is_empty());
        assert!(suggestions.iter().all(|s| s.root.fract() == 0.0 && !s.reason.is_empty()));
        assert!(suggestions.iter().any(|s| s.shared > 0));
        assert!(suggestions
            .iter()
            .all(|s| !(s.shape.id == "maj" && s.motion.abs() < 1e-6)));
        assert!(suggestions
            .iter()
            .all(|s| (-4.0..=4.0).contains(&s.motion)));
        let shapes: std::collections::HashSet<&str> =
            suggestions.iter().map(|s| s.shape.id.as_str()).collect();
        assert!(shapes.len() > 1);
        let common = suggest_next(&p, &maj, 0.0, 4, SuggestionStyle::Common);
        let stepwise = suggest_next(&p, &maj, 0.0, 4, SuggestionStyle::Stepwise);
        assert!(!common.is_empty());
        assert!(!stepwise.is_empty());
        assert!(stepwise.iter().all(|s| {
            let close = s.motion.abs().min(1.0 - s.motion.abs());
            (close - 2.0 / 12.0).abs() < 1e-9
        }));
    }

    #[test]
    fn progression_writes_a_copy_per_step_and_does_not_change_the_source() {
        let mut project = project_12();
        project.json["patterns"][0]["rows"][0][0] = json!({
            "note": 10, "inst": 0, "vol": null, "fx": null, "chord": [12, 14]
        });
        let prog = progression(
            "Cadence",
            vec![
                ProgressionStep {
                    chord: saved_maj(Some(0), 1),
                    motion: 0.0,
                },
                ProgressionStep {
                    chord: saved_maj(Some(0), 1),
                    motion: 7.0 / 12.0,
                },
            ],
        );
        let result = write_progression(&project, 0, &prog, &context(&[1, 1, 1, 1]));
        assert_eq!(result.patterns.len(), 2);
        assert_eq!(result.skipped, 0);
        assert_eq!(progression_roots(&project, 0.0, &prog.steps), vec![0.0, 7.0]);
        // The source keeps its old chord.
        assert_eq!(project.json["patterns"][0]["rows"][0][0]["note"], json!(10));
        assert_eq!(
            project.json["patterns"][0]["rows"][0][0]["chord"],
            json!([12, 14])
        );
        assert_eq!(result.voices, 3);
        let first = &result.patterns[0];
        assert_eq!(first["name"], json!("Cadence 1"));
        let line = first["rows"][0].as_array().unwrap();
        // The whole chord is one cell on the selected track.
        assert_eq!(line[0]["note"], json!(0.0));
        assert_eq!(line[0]["chord"], json!([4.0, 7.0]));
        assert!(line[0].get("voiceSpan").is_none());
        assert_eq!(line[0]["inst"], json!(0));
        assert_eq!(line[1]["note"], Value::Null);
        assert_eq!(line[2]["note"], Value::Null);
        assert_eq!(first["lines"], project.json["patterns"][0]["lines"]);
        // The second step's root motion lands the major chord on degree 7.
        let second_line = result.patterns[1]["rows"][0].as_array().unwrap();
        assert_eq!(second_line[0]["note"], json!(7.0));
        assert_eq!(second_line[0]["chord"], json!([11.0, 14.0]));
        assert_eq!(second_line[1]["note"], Value::Null);
        assert_eq!(second_line[2]["note"], Value::Null);

        let placed = place_progression(&mut project, 0, &prog, &context(&[1, 1, 1, 1]));
        assert_eq!(placed.patterns, vec![1, 2]);
        assert_eq!(placed.skipped, 0);
        assert_eq!(placed.voices, 3);
        // Placing raises the selected track's voice count to fit the chord.
        assert_eq!(project.track_voices(0), 3);
        assert_eq!(project.pattern_count(), 3);
        assert_eq!(project.order(), vec![0, 1, 2]);
        assert_eq!(project.json["patterns"][2]["name"], json!("Cadence 2"));
        assert_eq!(project.json["patterns"][1]["rows"][0][0]["note"], json!(0.0));
        assert_eq!(project.json["patterns"][1]["rows"][0][0]["chord"], json!([4.0, 7.0]));
        assert_eq!(project.json["patterns"][2]["rows"][0][0]["note"], json!(7.0));
    }

    #[test]
    fn progression_leaves_neighbouring_tracks_alone() {
        let mut project = project_with(12.0, &[1, 1, 1, 1, 1, 1], 4);
        for i in 0..5 {
            project.json["patterns"][0]["rows"][0][i] =
                json!({ "note": 10 + i, "inst": 0, "vol": null, "fx": null });
        }
        let prog = progression(
            "Narrow",
            vec![ProgressionStep {
                chord: saved_maj(Some(0), 1),
                motion: 0.0,
            }],
        );
        let result = write_progression(&project, 0, &prog, &context(&[1, 1, 1, 1, 1, 1]));
        assert_eq!(result.patterns.len(), 1);
        let line = result.patterns[0]["rows"][0].as_array().unwrap();
        assert_eq!(line[0]["note"], json!(0.0));
        assert_eq!(line[0]["chord"], json!([4.0, 7.0]));
        assert!(line[0].get("voiceSpan").is_none());
        // Independent notes on the tracks beside the selected one stay put.
        assert_eq!(line[1]["note"], json!(11));
        assert_eq!(line[2]["note"], json!(12));
        assert_eq!(line[3]["note"], json!(13));
        assert_eq!(line[4]["note"], json!(14));
        assert_eq!(line[5]["note"], Value::Null);
    }

    #[test]
    fn polyphonic_track_keeps_the_whole_chord_in_one_cell() {
        let mut project = project_with(12.0, &[4, 1, 1], 4);
        project.json["patterns"][0]["rows"][0][0] = json!({
            "note": 10, "inst": 0, "vol": null, "fx": null, "chord": [11, 12, 13]
        });
        let mut chord = saved_maj(Some(0), 1);
        chord.inversion = 1;
        let prog = progression(
            "Poly",
            vec![ProgressionStep {
                chord,
                motion: 0.0,
            }],
        );
        let result = write_progression(&project, 0, &prog, &context(&[4, 1, 1]));
        assert_eq!(result.patterns.len(), 1);
        let line = result.patterns[0]["rows"][0].as_array().unwrap();
        // First inversion of maj is [4, 7, 12] in one cell on track 0.
        assert_eq!(line[0]["note"], json!(4.0));
        assert_eq!(line[0]["chord"], json!([7.0, 12.0]));
        assert!(line[0].get("voiceSpan").is_none());
        assert_eq!(line[1]["note"], Value::Null);
        assert_eq!(result.voices, 3);
    }

    #[test]
    fn progression_keeps_existing_instruments_effects_and_automation() {
        let mut project = project_with(12.0, &[1, 1, 1, 1, 1], 4);
        project.json["patterns"][0]["rows"][0][1] =
            json!({ "note": 20, "inst": 5, "vol": 64, "fx": 7 });
        project.json["patterns"][0]["rows"][0][2] = json!({
            "note": 21, "inst": 5, "vol": 64, "fx": 7
        });
        // A note on a later track must not change: the chord stays on track 0.
        project.json["patterns"][0]["rows"][0][3] = json!({
            "note": 31, "inst": 6, "vol": 40, "fx": 2
        });
        project.json["patterns"][0]["automation"] = json!([{
            "inst": 0, "target": 1, "points": [{ "row": 0, "value": 0.5 }]
        }]);
        // The old chord marker covers only track 0; tracks 1 and 2 keep their
        // notes, instrument and fx because the whole chord lands on track 0.
        project.json["patterns"][0]["rows"][0][0] = json!({
            "note": 10, "inst": 3, "vol": 64, "fx": 7, "voiceSpan": 1
        });
        let prog = progression(
            "Groove",
            vec![ProgressionStep {
                chord: saved_maj(Some(0), 1),
                motion: 0.0,
            }],
        );
        let result = write_progression(&project, 0, &prog, &context(&[1, 1, 1, 1, 1]));
        let copy = &result.patterns[0];
        let line = copy["rows"][0].as_array().unwrap();
        assert_eq!(line[0]["note"], json!(0.0));
        assert_eq!(line[0]["chord"], json!([4.0, 7.0]));
        assert_eq!(line[0]["inst"], json!(3));
        assert_eq!(line[0]["fx"], json!(7));
        assert!(line[0].get("voiceSpan").is_none());
        assert_eq!(line[1]["note"], json!(20));
        assert_eq!(line[1]["inst"], json!(5));
        assert_eq!(line[1]["fx"], json!(7));
        assert_eq!(line[2]["note"], json!(21));
        assert_eq!(line[2]["inst"], json!(5));
        assert_eq!(line[3]["note"], json!(31));
        assert_eq!(line[3]["inst"], json!(6));
        assert_eq!(copy["automation"], project.json["patterns"][0]["automation"]);
    }

    #[test]
    fn a_scale_that_does_not_stack_is_skipped() {
        let mut project = project_12();
        let scale = SavedChord {
            name: "Scale".into(),
            shape_id: SCALE_CHORD_ID.into(),
            ..SavedChord::default()
        };
        let bad = progression(
            "No fit",
            vec![ProgressionStep {
                chord: scale.clone(),
                motion: 0.0,
            }],
        );
        let result = write_progression(&project, 0, &bad, &context(&[1, 1, 1, 1]));
        assert!(result.patterns.is_empty());
        assert_eq!(result.skipped, 1);
        let placed = place_progression(&mut project, 0, &bad, &context(&[1, 1, 1, 1]));
        assert!(placed.patterns.is_empty());
        assert_eq!(project.pattern_count(), 1);
        assert_eq!(project.order(), vec![0]);

        // The same shape fits a seven-step scale.
        let mut seven = project_with(7.0, &[1, 1, 1, 1], 4);
        seven.json["tuning"] = json!({
            "name": "Test 7", "divisions": 7, "periodCents": 1200,
            "rootHz": 16.351597831287414, "steps": [0, 200, 350, 500, 700, 850, 1000]
        });
        let scale_ok = progression(
            "Scale phrase",
            vec![ProgressionStep {
                chord: scale,
                motion: 0.0,
            }],
        );
        let placed = place_progression(&mut seven, 0, &scale_ok, &context(&[1, 1, 1, 1]));
        assert_eq!(placed.patterns.len(), 1);
        let line = seven.json["patterns"][1]["rows"][0].as_array().unwrap();
        assert_eq!(line[0]["note"], json!(0.0));
        assert_eq!(line[0]["chord"], json!([2.0, 4.0, 6.0]));
        assert!(line[0].get("voiceSpan").is_none());
        assert_eq!(line[1]["note"], Value::Null);
        assert_eq!(line[2]["note"], Value::Null);
        assert_eq!(line[3]["note"], Value::Null);
        assert_eq!(seven.track_voices(0), 4);
    }

    #[test]
    fn unusual_motion_labels_and_choices_still_work() {
        let p = project_12();
        let motion = 0.125;
        // An unusual move still lands on the nearest degree above the base root.
        assert_eq!(root_for_motion(&p, 12.0, motion), 13.0);
        let prog = progression(
            "Odd",
            vec![ProgressionStep {
                chord: saved_maj(Some(0), 1),
                motion,
            }],
        );
        let result = write_progression(&p, 0, &prog, &context(&[1, 1, 1, 1]));
        assert_eq!(result.patterns.len(), 1);
        assert_eq!(progression_roots(&p, 0.0, &prog.steps), vec![1.0]);
        assert_eq!(normalise_progression(prog.clone()).unwrap().name, "Odd");
    }
}
