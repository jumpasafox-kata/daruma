//! The tuning editor modal: author an equal division or a scale, attach a
//! Scala keyboard map, save to the user's tuning bank and export `.scl` /
//! `.kbm` files. It edits a draft; the song changes only when Apply is pressed.

use super::*;
use crate::i18n::tr;
use crate::tuning::{self, Kbm, Tuning};
use egui::{Align2, Color32, CornerRadius, Frame, Margin, RichText, ScrollArea, Stroke, Vec2};

/// What the editor asks the application to do once a button is pressed.
pub(crate) enum EditorOutcome {
    None,
    Close,
    Apply(Tuning),
    Save(Tuning),
    ExportScl(Tuning),
    ExportKbm(Tuning),
    Error(String),
}

pub(crate) struct TuningEditor {
    draft: Tuning,
    /// One editable ratio/cents text per scale step; empty means plain cents.
    ratio_text: Vec<String>,
    map_text: String,
    error: String,
    /// The first frame of a freshly opened editor is pinned to the top.
    reset_scroll: bool,
}

impl TuningEditor {
    /// Open a copy of `current`, ready to edit without touching the song.
    pub(crate) fn open(current: &Tuning) -> TuningEditor {
        let mut draft = current.clone();
        let mut intervals: Vec<Option<String>> = Vec::new();
        if draft.is_scale() {
            let source: Vec<(f64, Option<String>)> = draft
                .steps
                .as_deref()
                .unwrap_or(&[])
                .iter()
                .enumerate()
                .map(|(i, cents)| {
                    (
                        *cents,
                        draft
                            .intervals
                            .as_ref()
                            .and_then(|iv| iv.get(i))
                            .cloned()
                            .flatten(),
                    )
                })
                .collect();
            let mut rows = source;
            if rows.is_empty() {
                rows.push((0.0, None));
            }
            if !rows.iter().any(|(c, _)| c.abs() < 1e-9) {
                rows.push((0.0, None));
            }
            rows.sort_by(|a, b| a.0.partial_cmp(&b.0).unwrap_or(std::cmp::Ordering::Equal));
            intervals = rows.iter().map(|(_, s)| s.clone()).collect();
            draft.steps = Some(rows.iter().map(|(c, _)| *c).collect());
            draft.divisions = rows.len() as f64;
        } else {
            draft.steps = None;
            draft.intervals = None;
        }
        if let Some(kbm) = draft.kbm.clone() {
            let wanted = if draft.is_scale() {
                draft.divisions
            } else {
                kbm.size as f64
            };
            let size = wanted.round().clamp(1.0, 128.0) as i32;
            let map: Vec<i32> = (0..size)
                .map(|i| match kbm.map.get(i as usize) {
                    Some(v) if *v >= -1 => *v,
                    _ => -1,
                })
                .collect();
            draft.kbm = Some(Kbm {
                size,
                map,
                ..kbm
            });
        }
        let map_text = draft
            .kbm
            .as_ref()
            .map(|k| {
                k.map
                    .iter()
                    .map(|d| if *d < 0 { "x".to_string() } else { d.to_string() })
                    .collect::<Vec<_>>()
                    .join(" ")
            })
            .unwrap_or_default();
        let ratio_text = intervals
            .iter()
            .map(|s| s.clone().unwrap_or_default())
            .collect();
        TuningEditor {
            draft,
            ratio_text,
            map_text,
            error: String::new(),
            reset_scroll: true,
        }
    }

    fn set_type(&mut self, next: &str) {
        if next == self.draft.kind {
            return;
        }
        if next == "scale" {
            let steps = tuning::equal_steps(self.draft.divisions, self.draft.period_cents);
            self.draft.divisions = steps.len() as f64;
            self.draft.steps = Some(steps);
            self.draft.intervals = Some(vec![None; self.draft.divisions.max(0.0) as usize]);
            self.ratio_text = vec![String::new(); self.draft.divisions.max(0.0) as usize];
        } else {
            self.draft.divisions = self
                .draft
                .steps
                .as_ref()
                .map(|s| s.len() as f64)
                .unwrap_or(self.draft.divisions);
            self.draft.steps = None;
            self.draft.intervals = None;
            self.ratio_text.clear();
        }
        self.draft.kind = next.into();
        if self.draft.kbm.is_some() {
            self.sync_kbm_size(None);
        }
        self.error.clear();
    }

    /// Keep the map's repeat size and octave in step with the scale when asked.
    fn sync_kbm_size(&mut self, previous_size: Option<i32>) {
        let Some(mut kbm) = self.draft.kbm.clone() else {
            return;
        };
        let old_size = previous_size.unwrap_or(kbm.size);
        let wanted = if self.draft.is_scale() {
            self.draft.divisions
        } else {
            kbm.size as f64
        };
        let next_size = wanted.round().clamp(1.0, 128.0) as i32;
        let map = tuning::resize_kbm_map(&self.map_text, next_size as f64, &kbm.map);
        kbm.size = next_size;
        kbm.map = map;
        // A map whose octave was the old size follows the new size; a
        // deliberately offset octave degree is left alone.
        if kbm.octave == old_size {
            kbm.octave = kbm.size;
        }
        kbm.octave = kbm.octave.clamp(1, 1024);
        self.map_text = kbm
            .map
            .iter()
            .map(|d| d.to_string())
            .collect::<Vec<_>>()
            .join(" ");
        self.draft.kbm = Some(kbm);
    }

    fn add_step(&mut self) {
        let mut steps = self.draft.steps.clone().unwrap_or_else(|| vec![0.0]);
        let last = *steps.last().unwrap_or(&0.0);
        let room = self.draft.period_cents - last;
        if room <= 0.001 {
            self.error = "There is no room before the period for another step".into();
            return;
        }
        steps.push(last + (room / 2.0).max(0.001));
        self.draft.steps = Some(steps.clone());
        self.draft.divisions = steps.len() as f64;
        self.ratio_text.push(String::new());
        if let Some(intervals) = self.draft.intervals.as_mut() {
            intervals.push(None);
        }
        self.error.clear();
        self.sync_kbm_size(None);
    }

    fn remove_step(&mut self, index: usize) {
        let Some(steps) = self.draft.steps.as_mut() else {
            return;
        };
        if index == 0 || steps.len() <= 1 || index >= steps.len() {
            return;
        }
        steps.remove(index);
        self.draft.divisions = steps.len() as f64;
        if index < self.ratio_text.len() {
            self.ratio_text.remove(index);
        }
        if let Some(intervals) = self.draft.intervals.as_mut() {
            if index < intervals.len() {
                intervals.remove(index);
            }
        }
        self.error.clear();
        self.sync_kbm_size(None);
    }

    fn ratio_for(&self, index: usize) -> String {
        self.ratio_text.get(index).cloned().unwrap_or_default()
    }

    fn read_kbm(&self, tuning: &Tuning) -> Result<Tuning, String> {
        let Some(kbm) = self.draft.kbm.clone() else {
            let mut next = tuning.clone();
            next.kbm = None;
            return Ok(next);
        };
        let size = kbm.size.clamp(1, 128);
        let trimmed = self.map_text.trim();
        let entries: Vec<&str> = if trimmed.is_empty() {
            Vec::new()
        } else {
            trimmed
                .split(|c: char| c.is_whitespace() || c == ',')
                .filter(|s| !s.is_empty())
                .collect()
        };
        let map: Vec<i32> = if entries.is_empty() {
            (0..size).collect()
        } else {
            if entries.len() != size as usize {
                return Err(format!(
                    "The keyboard map needs {size} entries, not {}",
                    entries.len()
                ));
            }
            let mut out = Vec::with_capacity(entries.len());
            for (i, entry) in entries.iter().enumerate() {
                if entry.eq_ignore_ascii_case("x") {
                    out.push(-1);
                    continue;
                }
                match entry.parse::<f64>() {
                    Ok(v) if v.is_finite() && v.fract() == 0.0 && v >= -1.0 => {
                        out.push(v.clamp(-1.0, 1e9) as i32)
                    }
                    _ => return Err(format!("Keyboard entry {} is not a degree or x", i + 1)),
                }
            }
            out
        };
        let kbm = Kbm { size, map, ..kbm };
        Ok(tuning::with_kbm(tuning, &kbm))
    }

    /// Validate the draft and build the tuning it describes.
    fn read(&mut self) -> Result<Tuning, String> {
        if !self.draft.period_cents.is_finite() || self.draft.period_cents <= 0.0 {
            return Err("The period must be positive".into());
        }
        if !self.draft.root_hz.is_finite() || self.draft.root_hz <= 0.0 {
            return Err("The root frequency must be positive".into());
        }
        let name = {
            let trimmed = self.draft.name.trim();
            if trimmed.is_empty() {
                "Untitled tuning".to_string()
            } else {
                trimmed.to_string()
            }
        };
        let tuning = if self.draft.kind == "edo" {
            let divisions = if self.draft.divisions.is_finite() {
                self.draft.divisions.round().clamp(1.0, tuning::MAX_EDO as f64)
            } else {
                12.0
            };
            Tuning {
                name: name.clone(),
                kind: "edo".into(),
                divisions,
                steps: None,
                intervals: None,
                ..self.draft.clone()
            }
        } else {
            let source = self.draft.steps.clone().unwrap_or_default();
            let mut rows: Vec<(f64, Option<String>)> = Vec::with_capacity(source.len());
            for (i, cents) in source.into_iter().enumerate() {
                let mut value = cents;
                let mut spelling = None;
                if i > 0 {
                    let text = self.ratio_for(i);
                    let text = text.trim();
                    if !text.is_empty() {
                        match tuning::parse_interval(text) {
                            Ok(v) if v.is_finite() => {
                                value = v;
                                spelling = Some(text.to_string());
                            }
                            Ok(_) => return Err(format!("Degree {i}: not a number")),
                            Err(e) => return Err(format!("Degree {i}: {e}")),
                        }
                    }
                }
                rows.push((value, spelling));
            }
            if rows.is_empty() {
                rows.push((0.0, None));
            }
            rows.sort_by(|a, b| a.0.partial_cmp(&b.0).unwrap_or(std::cmp::Ordering::Equal));
            let steps: Vec<f64> = rows.iter().map(|(c, _)| *c).collect();
            if (steps.first().copied().unwrap_or(0.0)).abs() > 1e-9 {
                return Err("Degree 0 is the root and must be 0 cents".into());
            }
            for (i, step) in steps.iter().enumerate() {
                if !step.is_finite() || *step < 0.0 || *step >= self.draft.period_cents {
                    return Err(format!("Degree {i} is outside the period"));
                }
                if i > 0 && *step <= steps[i - 1] {
                    return Err(format!(
                        "Degree {i} repeats or runs before degree {}",
                        i - 1
                    ));
                }
            }
            let intervals: Vec<Option<String>> = rows.iter().map(|(_, s)| s.clone()).collect();
            Tuning {
                name: name.clone(),
                kind: "scale".into(),
                divisions: steps.len() as f64,
                steps: Some(steps),
                intervals: Some(intervals),
                ..self.draft.clone()
            }
        };
        let mut tuning = tuning;
        tuning.name = name;
        self.read_kbm(&tuning)
    }

    pub(crate) fn set_error(&mut self, message: String) {
        self.error = message;
    }

    fn fail(&mut self, message: String) -> EditorOutcome {
        self.error = message.clone();
        EditorOutcome::Error(message)
    }

    /// Draw the modal. Returns one action for the application to carry out.
    pub(crate) fn show_modal(&mut self, ctx: &egui::Context) -> EditorOutcome {
        let screen = ctx.screen_rect();
        let mut outcome = EditorOutcome::None;

        // Full-screen backdrop: it sits in front of every background panel and
        // absorbs clicks so the editor behaves as a real modal.
        egui::Area::new(egui::Id::new("tuning_editor_backdrop"))
            .order(egui::Order::Foreground)
            .fixed_pos(screen.min)
            .show(ctx, |ui| {
                let (rect, backdrop) =
                    ui.allocate_exact_size(screen.size(), egui::Sense::click());
                ui.painter().rect_filled(
                    rect,
                    CornerRadius::same(0),
                    Color32::from_rgba_unmultiplied(0, 0, 0, 120),
                );
                if backdrop.clicked() {
                    outcome = EditorOutcome::Close;
                }
            });

        let width = (screen.width() - 72.0).clamp(360.0, 700.0);
        let max_scroll = (screen.height() - 220.0).clamp(220.0, 620.0);

        egui::Area::new(egui::Id::new("tuning_editor_modal"))
            .order(egui::Order::Foreground)
            .anchor(Align2::CENTER_CENTER, [0.0, 0.0])
            .show(ctx, |ui| {
                Frame::new()
                    .fill(pal().panel)
                    .stroke(Stroke::new(1.0_f32, pal().line))
                    .corner_radius(CornerRadius::same(10))
                    .inner_margin(Margin::same(16))
                    .show(ui, |ui| {
                        ui.set_width(width);
                        ui.horizontal(|ui| {
                            ui.label(
                                RichText::new(tr("Tuning editor"))
                                    .size(15.0)
                                    .strong()
                                    .color(pal().accent),
                            );
                            ui.label(
                                RichText::new(&self.draft.name)
                                    .size(11.0)
                                    .color(pal().dim),
                            );
                            ui.with_layout(Layout::right_to_left(Align::Center), |ui| {
                                if ui
                                    .add(
                                        egui::Button::new(
                                            RichText::new("✕").size(12.0).color(pal().dim),
                                        )
                                        .fill(Color32::TRANSPARENT)
                                        .stroke(Stroke::NONE),
                                    )
                                    .on_hover_text(tr("Close"))
                                    .clicked()
                                {
                                    outcome = EditorOutcome::Close;
                                }
                            });
                        });
                        ui.add_space(4.0);
                        ui.separator();
                        ui.add_space(4.0);

                        let mut scroll = ScrollArea::vertical()
                            .id_salt("tuning_editor_scroll")
                            .max_height(max_scroll)
                            .auto_shrink([false, true]);
                        if self.reset_scroll {
                            scroll = scroll.vertical_scroll_offset(0.0);
                        }
                        scroll.show(ui, |ui| {
                            self.show_form(ui);
                        });
                        self.reset_scroll = false;

                        if !self.error.is_empty() {
                            ui.add_space(4.0);
                            ui.label(
                                RichText::new(&self.error)
                                    .size(11.0)
                                    .color(pal().yellow),
                            );
                        }
                        ui.add_space(6.0);
                        ui.separator();
                        ui.add_space(4.0);

                        let mut clicked: Option<EditorAction> = None;
                        ui.horizontal(|ui| {
                            if btn(ui, "Close", false)
                                .on_hover_text(tr("Cancel"))
                                .clicked()
                            {
                                clicked = Some(EditorAction::Close);
                            }
                            let kbm_export = ui.add_enabled_ui(self.draft.kbm.is_some(), |ui| {
                                btn(ui, "Export .kbm", false)
                                    .on_hover_text(if self.draft.kbm.is_some() {
                                        "Write this keyboard map as a Scala .kbm file"
                                    } else {
                                        "Enable a keyboard map before exporting .kbm"
                                    })
                                    .clicked()
                            });
                            if kbm_export.inner {
                                clicked = Some(EditorAction::ExportKbm);
                            }
                            if btn(ui, "Export .scl", false)
                                .on_hover_text("Write this tuning as a Scala .scl file")
                                .clicked()
                            {
                                clicked = Some(EditorAction::ExportScl);
                            }
                            if btn(ui, "Save to bank", false)
                                .on_hover_text("Keep this tuning in My tunings for other songs")
                                .clicked()
                            {
                                clicked = Some(EditorAction::Save);
                            }
                            if primary_btn(ui, "Apply to song", true)
                                .on_hover_text("Use this tuning in the open song")
                                .clicked()
                            {
                                clicked = Some(EditorAction::Apply);
                            }
                        });

                        match clicked {
                            Some(EditorAction::Close) => outcome = EditorOutcome::Close,
                            Some(action) => match self.read() {
                                Ok(t) => {
                                    self.error.clear();
                                    outcome = match action {
                                        EditorAction::Apply => EditorOutcome::Apply(t),
                                        EditorAction::Save => EditorOutcome::Save(t),
                                        EditorAction::ExportScl => EditorOutcome::ExportScl(t),
                                        EditorAction::ExportKbm => {
                                            if t.kbm.is_some() {
                                                EditorOutcome::ExportKbm(t)
                                            } else {
                                                self.fail(
                                                    "This tuning has no keyboard map to export"
                                                        .into(),
                                                )
                                            }
                                        }
                                        EditorAction::Close => EditorOutcome::Close,
                                    };
                                }
                                Err(message) => outcome = self.fail(message),
                            },
                            None => {}
                        }
                    });
            });
        outcome
    }

    fn show_form(&mut self, ui: &mut egui::Ui) {
        ui.label(RichText::new(tr("Name")).size(10.5).strong().color(pal().dim));
        if ui
            .add(
                egui::TextEdit::singleline(&mut self.draft.name)
                    .desired_width(f32::INFINITY)
                    .hint_text(tr("Tuning name")),
            )
            .on_hover_text("Shown in the Tuning panel and written into the .scl description")
            .changed()
        {
            self.error.clear();
        }
        ui.add_space(6.0);

        let mut next_type: Option<&'static str> = None;
        egui::Grid::new("te_identity")
            .num_columns(2)
            .spacing(Vec2::new(12.0, 6.0))
            .show(ui, |ui| {
                ui.label(RichText::new(tr("Tuning type")).size(10.5).color(pal().dim));
                egui::ComboBox::from_id_salt("te_type")
                    .selected_text(if self.draft.is_scale() {
                        tr("Scale steps")
                    } else {
                        tr("Equal division")
                    })
                    .width(190.0)
                    .show_ui(ui, |ui| {
                        if ui
                            .selectable_label(!self.draft.is_scale(), tr("Equal division"))
                            .clicked()
                        {
                            next_type = Some("edo");
                        }
                        if ui
                            .selectable_label(self.draft.is_scale(), tr("Scale steps"))
                            .clicked()
                        {
                            next_type = Some("scale");
                        }
                    });
                ui.end_row();

                if !self.draft.is_scale() {
                    ui.label(RichText::new(tr("Divisions")).size(10.5).color(pal().dim));
                    let mut divisions = self.draft.divisions;
                    if ui
                        .add(
                            egui::DragValue::new(&mut divisions)
                                .speed(0.2)
                                .range(1.0..=tuning::MAX_EDO as f64)
                                .max_decimals(0),
                        )
                        .on_hover_text(format!("1–{} equal parts per period", tuning::MAX_EDO))
                        .changed()
                    {
                        self.draft.divisions = if divisions.is_finite() {
                            divisions.round().clamp(1.0, tuning::MAX_EDO as f64)
                        } else {
                            12.0
                        };
                        self.error.clear();
                    }
                    ui.end_row();
                }

                ui.label(RichText::new(tr("Period ratio")).size(10.5).color(pal().dim));
                let mut ratio = 2f64.powf(self.draft.period_cents / 1200.0);
                if ui
                    .add(
                        egui::DragValue::new(&mut ratio)
                            .speed(0.001)
                            .range(1.000001..=8.0)
                            .max_decimals(6),
                    )
                    .on_hover_text(format!(
                        "2 is an octave, 3 is a tritave · period {:.1}¢",
                        self.draft.period_cents
                    ))
                    .changed()
                {
                    self.draft.period_cents = 1200.0 * ratio.max(1.000001).log2();
                    self.error.clear();
                }
                ui.end_row();

                ui.label(RichText::new(tr("Root Hz")).size(10.5).color(pal().dim));
                let mut root = self.draft.root_hz;
                if ui
                    .add(
                        egui::DragValue::new(&mut root)
                            .speed(0.1)
                            .range(1.0..=20000.0)
                            .max_decimals(3),
                    )
                    .on_hover_text("Frequency of degree 0")
                    .changed()
                {
                    self.draft.root_hz = if root.is_finite() {
                        root.max(1.0)
                    } else {
                        tuning::C0_HZ
                    };
                    self.error.clear();
                }
                ui.end_row();
            });
        ui.label(
            RichText::new(format!("Period {:.2}¢", self.draft.period_cents))
                .size(10.0)
                .color(pal().dim_2),
        );
        if let Some(next) = next_type {
            self.set_type(next);
        }

        if self.draft.is_scale() {
            ui.add_space(8.0);
            ui.separator();
            ui.add_space(4.0);
            let count = self.draft.steps.as_ref().map(|s| s.len()).unwrap_or(0);
            ui.horizontal(|ui| {
                ui.label(
                    RichText::new(tr("Scale steps"))
                        .size(11.5)
                        .strong()
                        .color(pal().bright),
                );
                ui.label(
                    RichText::new(format!(
                        "{count} notes / period · degree 0 is the root"
                    ))
                    .size(10.0)
                    .color(pal().dim),
                );
            });
            ui.add_space(2.0);

            let mut remove_index: Option<usize> = None;
            egui::Grid::new("te_steps")
                .num_columns(4)
                .spacing(Vec2::new(8.0, 4.0))
                .show(ui, |ui| {
                    for heading in [tr("Degree"), tr("Cents"), tr("Ratio"), String::new()] {
                        ui.label(RichText::new(heading).size(10.0).strong().color(pal().dim_2));
                    }
                    ui.end_row();
                    let mut ratio_error: Option<String> = None;
                    let len = self.draft.steps.as_ref().map(|s| s.len()).unwrap_or(0);
                    for i in 0..len {
                        let cents_now = self.draft.steps.as_ref().map(|s| s[i]).unwrap_or(0.0);
                        ui.label(
                            RichText::new(i.to_string())
                                .monospace()
                                .size(11.0)
                                .color(pal().dim),
                        );
                        let mut cents = cents_now;
                        let cents_resp = ui
                            .add_enabled(
                                i > 0,
                                egui::DragValue::new(&mut cents)
                                    .speed(1.0)
                                    .range(-100000.0..=100000.0)
                                    .max_decimals(3),
                            )
                            .on_hover_text(if i == 0 {
                                "The root is fixed at 0 cents"
                            } else {
                                "Cents above degree 0"
                            });
                        if cents_resp.changed() {
                            if let Some(steps) = self.draft.steps.as_mut() {
                                steps[i] = cents;
                            }
                            if let Some(intervals) = self.draft.intervals.as_mut() {
                                if i < intervals.len() {
                                    intervals[i] = None;
                                }
                            }
                            if i < self.ratio_text.len() {
                                self.ratio_text[i].clear();
                            }
                            self.error.clear();
                        }

                        let mut ratio = self.ratio_for(i);
                        // A fixed cell keeps long ratios ("81/64") readable;
                        // Grid alone would squeeze the text box to its hint.
                        let ratio_resp = ui
                            .allocate_ui_with_layout(
                                Vec2::new(104.0, 22.0),
                                Layout::left_to_right(Align::Center),
                                |ui| {
                                    ui.add_enabled(
                                        i > 0,
                                        egui::TextEdit::singleline(&mut ratio)
                                            .desired_width(104.0)
                                            .hint_text(if i == 0 { "1/1" } else { "e.g. 5/4" }),
                                    )
                                },
                            )
                            .inner
                            .on_hover_text(if i == 0 {
                                "The root is fixed at 0 cents"
                            } else {
                                "A ratio uses a slash (5/4); cents need a decimal point (100.0)"
                            });
                        if ratio_resp.changed() {
                            if i < self.ratio_text.len() {
                                self.ratio_text[i] = ratio.clone();
                            }
                            let text = ratio.trim();
                            if text.is_empty() {
                                if let Some(intervals) = self.draft.intervals.as_mut() {
                                    if i < intervals.len() {
                                        intervals[i] = None;
                                    }
                                }
                            } else if let Ok(value) = tuning::parse_interval(text) {
                                if value.is_finite() {
                                    if let Some(steps) = self.draft.steps.as_mut() {
                                        steps[i] = value;
                                    }
                                    if let Some(intervals) = self.draft.intervals.as_mut() {
                                        if i < intervals.len() {
                                            intervals[i] = Some(text.to_string());
                                        }
                                    }
                                    self.error.clear();
                                }
                            }
                        }
                        if ratio_resp.lost_focus() && !ratio.trim().is_empty() {
                            if let Err(e) = tuning::parse_interval(ratio.trim()) {
                                ratio_error = Some(format!("Degree {i}: {e}"));
                            }
                        }

                        let can_remove = i > 0 && len > 1;
                        let remove_resp = ui
                            .add_enabled(
                                can_remove,
                                egui::Button::new(
                                    RichText::new("×").size(12.0).color(pal().dim),
                                )
                                .fill(pal().btn)
                                .stroke(Stroke::new(1.0_f32, pal().btn_line))
                                .corner_radius(6)
                                .min_size(Vec2::new(24.0, 22.0)),
                            )
                            .on_hover_text(tr("Remove this step"));
                        if remove_resp.clicked() && can_remove {
                            remove_index = Some(i);
                        }
                        ui.end_row();
                    }
                    if let Some(err) = ratio_error {
                        self.error = err;
                    }
                });
            ui.label(
                RichText::new("Ratios use a slash (5/4). Cents need a decimal point (100.0).")
                    .size(10.0)
                    .color(pal().dim_2),
            );
            ui.add_space(3.0);
            if btn(ui, "+ Add step", false)
                .on_hover_text("Add a step halfway to the period")
                .clicked()
            {
                self.add_step();
                remove_index = None;
            }
            if let Some(i) = remove_index {
                self.remove_step(i);
            }
        }

        ui.add_space(8.0);
        ui.separator();
        ui.add_space(4.0);

        ui.horizontal(|ui| {
            ui.label(
                RichText::new(tr("Keyboard map"))
                    .size(11.5)
                    .strong()
                    .color(pal().bright),
            );
            ui.with_layout(Layout::right_to_left(Align::Center), |ui| {
                let mut on = self.draft.kbm.is_some();
                if ui.checkbox(&mut on, tr("Use a .kbm map")).changed() {
                    if on {
                        let kbm = tuning::default_kbm(self.draft.divisions, &self.draft.name);
                        self.map_text = kbm
                            .map
                            .iter()
                            .map(|d| d.to_string())
                            .collect::<Vec<_>>()
                            .join(" ");
                        self.draft.kbm = Some(kbm);
                    } else {
                        self.draft.kbm = None;
                        self.map_text.clear();
                    }
                    self.error.clear();
                }
            });
        });

        if self.draft.kbm.is_none() {
            ui.label(
                RichText::new(
                    "Without a map, the scale repeats from its root on every keyboard period.",
                )
                .size(10.0)
                .color(pal().dim),
            );
            return;
        }

        let mut kbm = self.draft.kbm.clone().unwrap();
        let previous_size = kbm.size;
        let mut size_changed = false;
        let mut kbm_changed = false;
        egui::Grid::new("te_kbm")
            .num_columns(4)
            .spacing(Vec2::new(8.0, 5.0))
            .show(ui, |ui| {
                ui.label(RichText::new(tr("Map size")).size(10.0).color(pal().dim));
                let mut size = kbm.size as f64;
                let size_resp = ui
                    .add_enabled(
                        !self.draft.is_scale(),
                        egui::DragValue::new(&mut size)
                            .range(1.0..=128.0)
                            .speed(1.0)
                            .max_decimals(0),
                    )
                    .on_hover_text(if self.draft.is_scale() {
                        "Follows the scale steps"
                    } else {
                        "Keys in one repeat of the map"
                    });
                if size_resp.changed() {
                    let next = size.round().clamp(1.0, 128.0) as i32;
                    if next != kbm.size {
                        kbm.size = next;
                        size_changed = true;
                        kbm_changed = true;
                    }
                }
                ui.label(RichText::new(tr("First key")).size(10.0).color(pal().dim));
                let mut first = kbm.first as f64;
                if ui
                    .add(
                        egui::DragValue::new(&mut first)
                            .range(0.0..=127.0)
                            .speed(1.0)
                            .max_decimals(0),
                    )
                    .changed()
                {
                    kbm.first = first.round().clamp(0.0, 127.0) as i32;
                    kbm_changed = true;
                }
                ui.end_row();

                ui.label(RichText::new(tr("Last key")).size(10.0).color(pal().dim));
                let mut last = kbm.last as f64;
                if ui
                    .add(
                        egui::DragValue::new(&mut last)
                            .range(0.0..=127.0)
                            .speed(1.0)
                            .max_decimals(0),
                    )
                    .changed()
                {
                    kbm.last = last.round().clamp(0.0, 127.0) as i32;
                    kbm_changed = true;
                }
                ui.label(RichText::new(tr("Middle key")).size(10.0).color(pal().dim));
                let mut middle = kbm.middle as f64;
                if ui
                    .add(
                        egui::DragValue::new(&mut middle)
                            .range(0.0..=127.0)
                            .speed(1.0)
                            .max_decimals(0),
                    )
                    .changed()
                {
                    kbm.middle = middle.round().clamp(0.0, 127.0) as i32;
                    kbm_changed = true;
                }
                ui.end_row();

                ui.label(RichText::new(tr("Reference key")).size(10.0).color(pal().dim));
                let mut ref_note = kbm.ref_note as f64;
                if ui
                    .add(
                        egui::DragValue::new(&mut ref_note)
                            .range(-1.0..=127.0)
                            .speed(1.0)
                            .max_decimals(0),
                    )
                    .changed()
                {
                    kbm.ref_note = ref_note.round().clamp(-1.0, 127.0) as i32;
                    kbm_changed = true;
                }
                ui.label(RichText::new(tr("Reference Hz")).size(10.0).color(pal().dim));
                let mut ref_hz = kbm.ref_hz;
                if ui
                    .add(
                        egui::DragValue::new(&mut ref_hz)
                            .range(0.0..=20000.0)
                            .speed(0.01)
                            .max_decimals(3),
                    )
                    .on_hover_text("0 uses the scale root; above 0 retunes it on the reference key")
                    .changed()
                {
                    kbm.ref_hz = if ref_hz.is_finite() {
                        ref_hz.clamp(0.0, 20000.0)
                    } else {
                        0.0
                    };
                    kbm_changed = true;
                }
                ui.end_row();

                ui.label(RichText::new(tr("Octave degree")).size(10.0).color(pal().dim));
                let mut octave = kbm.octave as f64;
                if ui
                    .add(
                        egui::DragValue::new(&mut octave)
                            .range(1.0..=1024.0)
                            .speed(1.0)
                            .max_decimals(0),
                    )
                    .changed()
                {
                    kbm.octave = octave.round().clamp(1.0, 1024.0) as i32;
                    kbm_changed = true;
                }
                ui.label("");
                ui.label("");
                ui.end_row();
            });
        if kbm_changed {
            self.draft.kbm = Some(kbm);
            if size_changed {
                self.sync_kbm_size(Some(previous_size));
            }
            self.error.clear();
        }

        ui.add_space(4.0);
        ui.label(RichText::new(tr("Key → degree")).size(10.0).color(pal().dim));
        if ui
            .add(
                egui::TextEdit::singleline(&mut self.map_text)
                    .desired_width(f32::INFINITY)
                    .hint_text("0 1 2 … (blank = identity)"),
            )
            .changed()
        {
            self.error.clear();
        }
        ui.label(
            RichText::new(
                "One entry per map key, in key order. x leaves a key silent. The reference key and Hz retune the root, as a loaded .kbm does.",
            )
            .size(10.0)
            .color(pal().dim_2),
        );
    }
}

enum EditorAction {
    Close,
    Apply,
    Save,
    ExportScl,
    ExportKbm,
}

impl NativeApp {
    /// Send the song's tuning to the host. During playback the host re-pitches
    /// every scheduled note still in its queue, so the next note follows a
    /// preset, root, period or division change without pressing Play again.
    pub(crate) fn send_tuning(&mut self) {
        if self.host_online {
            self.host.send(vec![self.project.tuning_message()]);
        }
    }

    /// Apply a whole tuning as one undo step. `message` overrides the default
    /// "Tuning applied: name" status used by the editor and bank.
    pub(crate) fn apply_tuning(&mut self, tuning: Tuning, message: Option<String>) {
        let changed = self.project.tuning() != tuning;
        if changed {
            self.push_undo();
            self.project.set_tuning(&tuning);
            self.dirty = true;
            self.send_tuning();
        }
        self.status = message.unwrap_or_else(|| format!("Tuning applied: {}", tuning.name));
    }

    pub(crate) fn open_tuning_editor(&mut self, tuning: Tuning) {
        self.tuning_editor = Some(TuningEditor::open(&tuning));
    }

    fn tuning_editor_error(&mut self, message: String) {
        self.status = message.clone();
        if let Some(editor) = self.tuning_editor.as_mut() {
            editor.set_error(message);
        }
    }

    /// Draw the tuning editor modal and carry out the action it returns.
    pub(crate) fn tuning_editor_window(&mut self, ctx: &egui::Context) {
        let outcome = match self.tuning_editor.as_mut() {
            Some(editor) => editor.show_modal(ctx),
            None => return,
        };
        match outcome {
            EditorOutcome::None => {}
            EditorOutcome::Close => self.tuning_editor = None,
            EditorOutcome::Error(message) => self.status = message,
            EditorOutcome::Apply(tuning) => {
                let message = format!("Tuning applied: {}", tuning.name);
                self.apply_tuning(tuning, Some(message));
                self.tuning_editor = None;
            }
            EditorOutcome::Save(tuning) => {
                match crate::tuning::save_tuning_to_bank(&mut self.tuning_bank, &tuning) {
                    Some(saved) => {
                        self.status = format!("Saved {} to My tunings", saved.tuning.name);
                        self.tuning_editor = None;
                    }
                    None => {
                        self.tuning_editor_error(
                            "The tuning could not be saved — check its period and root".into(),
                        );
                    }
                }
            }
            EditorOutcome::ExportScl(tuning) => {
                let text = match crate::tuning::scl_text(&tuning) {
                    Ok(text) => text,
                    Err(e) => {
                        self.tuning_editor_error(e);
                        return;
                    }
                };
                let default = format!("{}.scl", crate::tuning::tuning_slug(&tuning.name));
                let Some(path) = rfd::FileDialog::new()
                    .add_filter("Scala scale", &["scl"])
                    .set_file_name(&default)
                    .save_file()
                else {
                    return;
                };
                match std::fs::write(&path, text) {
                    Ok(()) => {
                        let shown = path
                            .file_name()
                            .map(|s| s.to_string_lossy().to_string())
                            .unwrap_or(default);
                        self.status = format!("Exported {} as {shown}", tuning.name);
                    }
                    Err(e) => self.tuning_editor_error(format!("Export failed: {e}")),
                }
            }
            EditorOutcome::ExportKbm(tuning) => {
                let Some(kbm) = tuning.kbm.as_ref() else {
                    self.tuning_editor_error("This tuning has no keyboard map to export".into());
                    return;
                };
                let text = crate::tuning::kbm_text(kbm);
                let default = format!("{}.kbm", crate::tuning::tuning_slug(&tuning.name));
                let Some(path) = rfd::FileDialog::new()
                    .add_filter("Scala keyboard map", &["kbm"])
                    .set_file_name(&default)
                    .save_file()
                else {
                    return;
                };
                match std::fs::write(&path, text) {
                    Ok(()) => {
                        let shown = path
                            .file_name()
                            .map(|s| s.to_string_lossy().to_string())
                            .unwrap_or(default);
                        self.status = format!("Exported {} keyboard map as {shown}", tuning.name);
                    }
                    Err(e) => self.tuning_editor_error(format!("Export failed: {e}")),
                }
            }
        }
    }

    /// Pick a Scala `.scl` file, parse it, and make it the song's tuning.
    pub(crate) fn load_scale_dialog(&mut self) {
        let Some(path) = rfd::FileDialog::new()
            .add_filter("Scala scale", &["scl"])
            .pick_file()
        else {
            return;
        };
        let filename = path
            .file_name()
            .map(|s| s.to_string_lossy().to_string())
            .unwrap_or_else(|| "scale.scl".into());
        let result = std::fs::read_to_string(&path)
            .map_err(|e| e.to_string())
            .and_then(|text| crate::tuning::parse_scl(&text, &filename));
        match result {
            Ok(tuning) => {
                let message = format!(
                    "Loaded scale: {} ({} steps)",
                    tuning.name,
                    tuning.divisions.round()
                );
                self.apply_tuning(tuning, Some(message));
            }
            Err(e) => self.status = format!("Scale load failed: {e}"),
        }
    }

    /// Pick a Scala `.kbm` file, attach it to the current tuning and retune the
    /// root if the file names a reference key and frequency.
    pub(crate) fn load_kbm_dialog(&mut self) {
        let Some(path) = rfd::FileDialog::new()
            .add_filter("Scala keyboard map", &["kbm"])
            .pick_file()
        else {
            return;
        };
        let filename = path
            .file_name()
            .map(|s| s.to_string_lossy().to_string())
            .unwrap_or_else(|| "mapping.kbm".into());
        let result = std::fs::read_to_string(&path)
            .map_err(|e| e.to_string())
            .and_then(|text| crate::tuning::parse_kbm(&text, &filename));
        match result {
            Ok(kbm) => {
                let summary = crate::tuning::kbm_summary(&kbm);
                let tuning = crate::tuning::with_kbm(&self.project.tuning(), &kbm);
                self.apply_tuning(tuning, Some(format!("Keyboard map: {summary}")));
            }
            Err(e) => self.status = format!("Keyboard map failed: {e}"),
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::tuning::{default_kbm, edotuning, hz_of, note_to_degree, parse_kbm};

    #[test]
    fn editor_sorts_steps_and_reads_them_back() {
        let source = Tuning {
            name: "Major".into(),
            kind: "scale".into(),
            divisions: 3.0,
            period_cents: 1200.0,
            root_hz: 261.6256,
            steps: Some(vec![701.955, 0.0, 386.314]),
            intervals: Some(vec![Some("3/2".into()), None, Some("5/4".into())]),
            kbm: None,
        };
        let mut editor = TuningEditor::open(&source);
        assert_eq!(
            editor.draft.steps.as_ref().unwrap(),
            &vec![0.0, 386.314, 701.955]
        );
        assert_eq!(editor.ratio_text[1], "5/4");
        editor.draft.name = "  Major trims  ".into();
        let out = editor.read().unwrap();
        assert_eq!(out.name, "Major trims");
        assert_eq!(out.kind, "scale");
        assert_eq!(out.divisions, 3.0);
        // The stored ratio spelling wins over the rounded cents in the step list.
        let just_major_third = 1200.0 * (5.0_f64 / 4.0).log2();
        assert!((out.steps.as_ref().unwrap()[1] - just_major_third).abs() < 1e-9);
        assert_eq!(out.intervals.as_ref().unwrap()[1].as_deref(), Some("5/4"));

        // Editing a ratio updates the cents and keeps the spelling.
        editor.ratio_text[1] = " 81/64 ".into();
        let out = editor.read().unwrap();
        let expected = 1200.0 * (81.0_f64 / 64.0).log2();
        assert!((out.steps.as_ref().unwrap()[1] - expected).abs() < 1e-6);
        assert_eq!(out.intervals.as_ref().unwrap()[1].as_deref(), Some("81/64"));

        editor.ratio_text[1] = "nonsense".into();
        assert!(editor.read().unwrap_err().starts_with("Degree 1:"));
        editor.ratio_text[1].clear();
        assert_eq!(editor.read().unwrap().steps.unwrap()[1], 386.314);

        editor.draft.name = "   ".into();
        assert_eq!(editor.read().unwrap().name, "Untitled tuning");
        editor.draft.period_cents = 0.0;
        assert_eq!(editor.read().unwrap_err(), "The period must be positive");
        editor.draft.period_cents = 1200.0;
        editor.draft.root_hz = f64::NAN;
        assert_eq!(
            editor.read().unwrap_err(),
            "The root frequency must be positive"
        );
    }

    #[test]
    fn editor_switches_types_and_edits_steps() {
        let mut editor = TuningEditor::open(&edotuning(12.0));
        assert_eq!(editor.draft.kind, "edo");
        assert_eq!(editor.read().unwrap().divisions, 12.0);

        editor.set_type("scale");
        assert_eq!(editor.draft.steps.as_ref().unwrap().len(), 12);
        assert_eq!(editor.ratio_text.len(), 12);
        let kbm = default_kbm(12.0, "Editor test");
        editor.map_text = kbm
            .map
            .iter()
            .map(|d| d.to_string())
            .collect::<Vec<_>>()
            .join(" ");
        editor.draft.kbm = Some(kbm);

        editor.add_step();
        assert_eq!(editor.draft.steps.as_ref().unwrap().len(), 13);
        assert_eq!(editor.draft.kbm.as_ref().unwrap().size, 13);
        assert_eq!(editor.map_text.split_whitespace().count(), 13);
        assert_eq!(editor.draft.kbm.as_ref().unwrap().octave, 13);

        editor.remove_step(0);
        assert_eq!(editor.draft.steps.as_ref().unwrap().len(), 13);
        editor.remove_step(1);
        assert_eq!(editor.draft.steps.as_ref().unwrap().len(), 12);
        assert_eq!(editor.draft.kbm.as_ref().unwrap().size, 12);

        // A step that leaves no room before the period is refused.
        let mut full = TuningEditor::open(&edotuning(12.0));
        full.set_type("scale");
        full.draft.steps.as_mut().unwrap().push(1199.9995);
        full.ratio_text.push(String::new());
        full.add_step();
        assert_eq!(
            full.error,
            "There is no room before the period for another step"
        );

        editor.set_type("edo");
        assert_eq!(editor.draft.kind, "edo");
        assert_eq!(editor.draft.divisions, 12.0);
        assert!(editor.draft.steps.is_none());
        let out = editor.read().unwrap();
        assert_eq!(out.kind, "edo");
        assert_eq!(out.divisions, 12.0);
        assert!(out.steps.is_none());

        editor.draft.divisions = 999.0;
        assert_eq!(editor.read().unwrap().divisions, 64.0);
        editor.draft.divisions = f64::NAN;
        assert_eq!(editor.read().unwrap().divisions, 12.0);
    }

    #[test]
    fn editor_validates_and_reads_keyboard_maps() {
        let mut editor = TuningEditor::open(&edotuning(12.0));
        let kbm = parse_kbm(
            "! Map\n3\n0\n127\n60\n69\n440\n3\n0\n1\nx",
            "map.kbm",
        )
        .unwrap();
        editor.draft.kbm = Some(kbm);
        editor.map_text = "0 1 X".into();
        let out = editor.read().unwrap();
        let read_kbm = out.kbm.as_ref().unwrap();
        assert_eq!(read_kbm.map, vec![0, 1, -1]);
        assert_eq!(read_kbm.size, 3);
        // Reference key + Hz retune the root through the map.
        let degree = note_to_degree(&out, 69).unwrap();
        assert!((hz_of(&out, degree) - 440.0).abs() < 1e-6);

        // A blank map is the identity map.
        editor.map_text = "   ".into();
        assert_eq!(editor.read().unwrap().kbm.unwrap().map, vec![0, 1, 2]);

        editor.map_text = "0 1".into();
        assert_eq!(
            editor.read().unwrap_err(),
            "The keyboard map needs 3 entries, not 2"
        );
        editor.map_text = "0 abc x".into();
        assert_eq!(
            editor.read().unwrap_err(),
            "Keyboard entry 2 is not a degree or x"
        );
        editor.map_text = "0 -2 1".into();
        assert_eq!(
            editor.read().unwrap_err(),
            "Keyboard entry 2 is not a degree or x"
        );
        editor.map_text = "0 1.5 1".into();
        assert_eq!(
            editor.read().unwrap_err(),
            "Keyboard entry 2 is not a degree or x"
        );

        // Without a map the text field is ignored.
        editor.draft.kbm = None;
        editor.map_text = "0 1".into();
        assert!(editor.read().unwrap().kbm.is_none());
    }
}
