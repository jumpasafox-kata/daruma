//! Shared rhythm window: the Euclidean generator tab and the PolyMetatron tab.
//!
//! Euclid writes a polyrhythm or polymeter into the current pattern; the
//! PolyMetatron tab previews a seeded six-voice minimal-techno section and
//! writes it as a new pattern. Both mirror the web app's `gen-modal`.

use super::*;
use crate::generative::{
    euclid_rows, fill_euclid_rows, generate_pattern, generative_instrument, generative_masks,
    normalise_euclid_lines, normalize_generative_options, polyrhythm_masks, rhythm_text,
    seed_euclid_lines, write_generative_rows, EuclidFill, GenerativeOptions, GenerativeResult,
    GEN_MAX_BARS, GEN_STEPS_PER_BAR,
};
use crate::notation::{note_label, note_name, parse_degree};
use egui::{CornerRadius, Grid, RichText, Stroke, Vec2};

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(crate) enum RhythmTab {
    Euclid,
    PolyMetatron,
}

#[derive(Clone, Debug, PartialEq)]
pub(crate) struct RhythmState {
    pub open: bool,
    pub tab: RhythmTab,
    /// Cache key of the controls that produced `result`.
    pub cache_key: String,
    pub result: Option<GenerativeResult>,
    pub add_to_order: bool,
}

impl Default for RhythmState {
    fn default() -> Self {
        Self {
            open: false,
            tab: RhythmTab::PolyMetatron,
            cache_key: String::new(),
            result: None,
            add_to_order: true,
        }
    }
}

fn fresh_seed() -> i64 {
    let nanos = std::time::SystemTime::now()
        .duration_since(std::time::UNIX_EPOCH)
        .map(|d| d.as_nanos() as u64)
        .unwrap_or(1);
    let mut x = nanos ^ 0x9E37_79B9_7F4A_7C15u64;
    x ^= x >> 30;
    x = x.wrapping_mul(0xBF58_476D_1CE4_E5B9);
    x ^= x >> 27;
    x = x.wrapping_mul(0x94D0_49BB_1331_11EB);
    x ^= x >> 31;
    (x % 2_147_483_645) as i64 + 1
}

fn fresh_generator_options() -> GenerativeOptions {
    normalize_generative_options(&GenerativeOptions {
        seed: fresh_seed(),
        bars: 4,
        density: 0.54,
        evolution: 0.65,
        intro: true,
        breakbeats: true,
    })
}

impl NativeApp {
    /// Open the rhythm window on one tab, closing the other centre windows.
    pub(crate) fn open_rhythm(&mut self, tab: RhythmTab) {
        self.drop_piano();
        self.drop_spiral_hold();
        self.close_spiral();
        self.drop_chord_hold();
        self.chord_wheel.open = false;
        self.chord_wheel.hover = -1;
        self.chord_library.open = false;
        self.scale_explorer.open = false;
        self.rhythm.open = true;
        self.rhythm.tab = tab;
        if self.generator.is_none() {
            self.generator = Some(fresh_generator_options());
        }
    }

    pub(crate) fn close_rhythm(&mut self) {
        self.rhythm.open = false;
    }

    /// Cmd+E and Cmd+G toggle their own tab: open, switch, or close.
    pub(crate) fn toggle_rhythm(&mut self, tab: RhythmTab) {
        if self.rhythm.open && self.rhythm.tab == tab {
            self.close_rhythm();
            return;
        }
        self.open_rhythm(tab);
    }

    fn fill_euclid_pattern(&mut self) {
        if self.pattern >= self.project.pattern_count() {
            return;
        }
        let t = self.project.tuning();
        let tracks_song = self.project.track_count_song().max(1);
        let mut fills: Vec<EuclidFill> = Vec::new();
        let mut summary: Vec<String> = Vec::new();
        for line in &self.euclid_lines {
            let track = line.track.min(tracks_song - 1);
            let Some(degree) = parse_degree(&t, &line.note) else {
                continue;
            };
            let vol = line.vol.clamp(1, 64);
            fills.push(EuclidFill {
                track,
                pulses: line.pulses,
                steps: line.steps,
                rotation: line.rotate,
                note: degree,
                inst: self.instrument,
                vol: Some(vol),
            });
            summary.push(format!(
                "{:02X}:{}@{:02X}",
                track,
                note_name(&t, degree),
                vol
            ));
        }
        if fills.is_empty() {
            self.status = "Euclid: no line has a note this tuning can play".into();
            return;
        }
        self.push_undo();
        let placed = match self.project.json["patterns"][self.pattern]
            .get_mut("rows")
            .and_then(|v| v.as_array_mut())
        {
            Some(rows) => fill_euclid_rows(rows, &fills),
            None => 0,
        };
        let mut tracks: Vec<usize> = fills.iter().map(|f| f.track).collect();
        tracks.sort_unstable();
        tracks.dedup();
        summary.push(format!(
            "{} track{}",
            tracks.len(),
            if tracks.len() == 1 { "" } else { "s" }
        ));
        let name = self.project.pattern_name(self.pattern);
        self.dirty = true;
        self.close_rhythm();
        self.status = format!(
            "Euclid \u{2192} {}: {} notes \u{b7} {}",
            name,
            placed,
            summary.join(" \u{b7} ")
        );
    }

    fn write_generated_pattern(&mut self, result: GenerativeResult, add_order: bool) {
        let options = normalize_generative_options(&result.options);
        let seed_text = options.seed.to_string();
        let tail = &seed_text[seed_text.len().saturating_sub(4)..];
        let name = format!("Poly {tail}");
        let tracks = self.project.track_count_song().max(1);
        let rows = result.rows.clamp(1, 1024) as usize;
        let names: Vec<String> = (0..self.project.instrument_count())
            .map(|i| self.project.instrument_name(i))
            .collect();
        let fallback = self.instrument;
        self.push_undo();
        let idx = self.project.add_named_pattern(&name, rows, tracks);
        let written = match self.project.json["patterns"][idx]
            .get_mut("rows")
            .and_then(|v| v.as_array_mut())
        {
            Some(pattern_rows) => write_generative_rows(pattern_rows, &result, &mut |voice, _| {
                generative_instrument(voice, &names, fallback)
            }),
            None => 0,
        };
        if written == 0 {
            self.undo.pop();
            if let Some(arr) = self.project.json["patterns"].as_array_mut() {
                arr.pop();
            }
            self.status = "PolyMetatron: no track could take the generated voices".into();
            return;
        }
        if add_order {
            self.project.add_order_slot(idx);
        }
        self.select_pattern(idx);
        self.dirty = true;
        self.close_rhythm();
        self.status = format!(
            "PolyMetatron wrote {}: {} notes \u{b7} {} bar{}{}",
            name,
            written,
            options.bars,
            if options.bars == 1 { "" } else { "s" },
            if add_order {
                " \u{b7} added to order"
            } else {
                " \u{b7} use + in Order to play it"
            }
        );
    }

    pub(crate) fn rhythm_window(&mut self, ctx: &egui::Context) {
        if !self.rhythm.open {
            return;
        }
        let t = self.project.tuning();
        let notation = self.notation;
        let octave = self.octave;
        let tracks_song = self.project.track_count_song().max(1);
        let track_names: Vec<String> = (0..tracks_song)
            .map(|i| self.project.track_name(i))
            .collect();
        let pattern_name = if self.pattern < self.project.pattern_count() {
            self.project.pattern_name(self.pattern)
        } else {
            "\u{2014}".into()
        };
        let pattern_rows = if self.pattern < self.project.pattern_count() {
            self.project.pattern_rows(self.pattern)
        } else {
            0
        };
        let mut tab = self.rhythm.tab;
        let mut lines = self.euclid_lines.clone();
        let mut options = self
            .generator
            .clone()
            .unwrap_or_else(fresh_generator_options);
        let mut add_to_order = self.rhythm.add_to_order;
        let mut generated = self.rhythm.result.clone();
        let mut cache_key = self.rhythm.cache_key.clone();
        // 0 = none, 1 = fill Euclid, 2 = write PolyMetatron.
        let mut action = 0u8;
        let mut close_clicked = false;

        let (title, sub) = match tab {
            RhythmTab::Euclid => ("Euclidean Generator", "part of PolyMetatron"),
            RhythmTab::PolyMetatron => ("PolyMetatron", "seeded minimal techno, six voices"),
        };
        let modal = egui::Modal::new(egui::Id::new("rhythm_modal"))
            .frame(center_modal_frame())
            .show(ctx, |ui| {
                ui.set_width(900.0);
                let c = *pal();
                ui.horizontal(|ui| {
                    ui.label(RichText::new(title).size(15.0).strong().color(c.bright));
                    ui.label(RichText::new(sub).size(11.0).color(c.dim));
                    ui.with_layout(Layout::right_to_left(Align::Center), |ui| {
                        if ui
                            .add(
                                egui::Button::new(RichText::new("\u{2715}").size(13.0))
                                    .frame(false),
                            )
                            .on_hover_text("Close")
                            .clicked()
                        {
                            close_clicked = true;
                        }
                    });
                });
                ui.add_space(4.0);
                ui.horizontal(|ui| {
                    ui.spacing_mut().item_spacing.x = 5.0;
                    if pill_button(ui, "Euclid", tab == RhythmTab::Euclid, c.accent)
                        .on_hover_text("Euclidean generator (Cmd+E)")
                        .clicked()
                    {
                        tab = RhythmTab::Euclid;
                    }
                    if pill_button(
                        ui,
                        "PolyMetatron",
                        tab == RhythmTab::PolyMetatron,
                        c.accent,
                    )
                    .on_hover_text("Six-voice generative minimal techno (Cmd+G)")
                    .clicked()
                    {
                        tab = RhythmTab::PolyMetatron;
                    }
                });
                ui.add_space(6.0);
                ui.separator();
                ui.add_space(6.0);

                if tab == RhythmTab::Euclid {
                    ui.label(
                        RichText::new(
                            "Bjorklund's algorithm spreads pulses onsets as evenly as it can over steps rows, and the figure repeats from the top of the pattern. Different steps on different tracks make a polyrhythm; the same steps with different pulses make it polymetric. Filling replaces the notes on each line's track, so a generator can be re-run without leaving the old one behind.",
                        )
                        .size(11.5)
                        .color(c.text_2),
                    );
                    ui.add_space(6.0);

                    // Column heads over the fixed-width controls.
                    ui.horizontal(|ui| {
                        ui.spacing_mut().item_spacing.x = 6.0;
                        for (label, w) in [
                            ("Track", 152.0),
                            ("Pulses", 50.0),
                            ("Steps", 50.0),
                            ("Rotate", 56.0),
                            ("Note", 96.0),
                            ("Vol", 46.0),
                            ("", 24.0),
                        ] {
                            ui.allocate_ui_with_layout(
                                Vec2::new(w, 14.0),
                                Layout::left_to_right(Align::Center),
                                |ui| {
                                    ui.label(
                                        RichText::new(label)
                                            .size(9.0)
                                            .strong()
                                            .color(c.dim),
                                    );
                                },
                            );
                        }
                    });
                    ui.add_space(2.0);

                    let shown = pattern_rows.min(64);
                    for line in lines.iter_mut() {
                        line.track = line.track.min(tracks_song - 1);
                    }
                    let shared_tracks: Vec<bool> = lines
                        .iter()
                        .map(|l| lines.iter().filter(|o| o.track == l.track).count() > 1)
                        .collect();
                    let mut remove_line: Option<usize> = None;
                    for (i, line) in lines.iter_mut().enumerate() {
                        ui.horizontal(|ui| {
                            ui.spacing_mut().item_spacing.x = 6.0;
                            ui.allocate_ui_with_layout(
                                Vec2::new(152.0, 22.0),
                                Layout::left_to_right(Align::Center),
                                |ui| {
                                    ui.spacing_mut().combo_height = 320.0;
                                    let selected = format!(
                                        "{:02X} {}",
                                        line.track,
                                        track_names
                                            .get(line.track)
                                            .cloned()
                                            .unwrap_or_else(|| format!("Track {:02X}", line.track))
                                    );
                                    egui::ComboBox::from_id_salt(("euclid_track", i))
                                        .selected_text(truncate(&selected, 20))
                                        .width(148.0)
                                        .show_ui(ui, |ui| {
                                            ui.spacing_mut().item_spacing.y = 1.0;
                                            for (ti, name) in track_names.iter().enumerate() {
                                                ui.selectable_value(
                                                    &mut line.track,
                                                    ti,
                                                    format!("{:02X} {}", ti, name),
                                                );
                                            }
                                        });
                                },
                            )
                            .response
                            .on_hover_text("The track this line writes into");
                            ui.add_sized(
                                [50.0, 22.0],
                                egui::DragValue::new(&mut line.pulses)
                                    .speed(1.0)
                                    .range(0..=256),
                            )
                            .on_hover_text("Onsets in the figure");
                            ui.add_sized(
                                [50.0, 22.0],
                                egui::DragValue::new(&mut line.steps)
                                    .speed(1.0)
                                    .range(1..=256),
                            )
                            .on_hover_text("Length of the figure in rows");
                            ui.add_sized(
                                [56.0, 22.0],
                                egui::DragValue::new(&mut line.rotate)
                                    .speed(1.0)
                                    .range(-256..=256),
                            )
                            .on_hover_text("Shift the figure by this many steps");
                            ui.add_sized(
                                [96.0, 22.0],
                                egui::TextEdit::singleline(&mut line.note)
                                    .font(egui::TextStyle::Monospace)
                                    .desired_width(92.0),
                            )
                            .on_hover_text(
                                "A degree, or a note name in this tuning (C-4, 07.2) \u{2014} typed into every onset",
                            );
                            ui.add_sized(
                                [46.0, 22.0],
                                egui::DragValue::new(&mut line.vol)
                                    .speed(1.0)
                                    .range(1..=64),
                            )
                            .on_hover_text(
                                "Velocity written into every onset, 1\u{2013}64 (the pattern shows it in hex)",
                            );
                            if btn(ui, "\u{d7}", false)
                                .on_hover_text("Remove this line")
                                .clicked()
                            {
                                remove_line = Some(i);
                            }
                        });

                        // Preview line under the controls: what the figure
                        // looks like and how many notes it writes.
                        let degree = parse_degree(&t, &line.note);
                        let shared = shared_tracks.get(i).copied().unwrap_or(false);
                        let track_label = format!("trk {:02X}", line.track);
                        if degree.is_none() {
                            ui.label(
                                RichText::new(format!(
                                    "{} \u{b7} \"{}\" is not a note in this tuning",
                                    track_label, line.note
                                ))
                                .size(10.5)
                                .color(c.accent),
                            );
                        } else if let Some(degree) = degree {
                            let mask = polyrhythm_masks(
                                &[(line.pulses, line.steps, line.rotate)],
                                shown as i64,
                            )
                            .into_iter()
                            .next()
                            .unwrap_or_default();
                            let hits =
                                euclid_rows(line.pulses, line.steps, line.rotate, pattern_rows as i64)
                                    .len();
                            let figure = format!(
                                "{}{}",
                                rhythm_text(&mask),
                                if pattern_rows > shown { "\u{2026}" } else { "" }
                            );
                            let vol = line.vol.clamp(0, 255);
                            let hits_text = if pattern_rows > shown {
                                format!(" \u{b7} {} notes", hits)
                            } else {
                                String::new()
                            };
                            ui.label(
                                RichText::new(format!(
                                    "{}{} \u{b7} {} \u{b7} v{:02X}{} \u{b7} {}",
                                    track_label,
                                    if shared { " (shared!)" } else { "" },
                                    note_label(&t, degree, notation),
                                    vol,
                                    hits_text,
                                    figure
                                ))
                                .size(10.5)
                                .monospace()
                                .color(c.text_2),
                            );
                        }
                        ui.add_space(4.0);
                    }
                    if let Some(i) = remove_line {
                        lines.remove(i);
                    }

                    ui.add_space(2.0);
                    ui.horizontal(|ui| {
                        ui.spacing_mut().item_spacing.x = 4.0;
                        if btn(ui, "Add line", false).clicked() {
                            let mut next = lines
                                .last()
                                .cloned()
                                .unwrap_or_else(|| seed_euclid_lines(&t, octave)[0].clone());
                            next.track = lines.len().min(tracks_song.saturating_sub(1));
                            lines.push(next);
                        }
                        if btn(ui, "Clear lines", false).clicked() {
                            lines.clear();
                        }
                    });
                    ui.add_space(6.0);
                    ui.separator();
                    ui.add_space(4.0);
                    ui.horizontal(|ui| {
                        ui.label(
                            RichText::new(format!(
                                "{} line{} \u{b7} pattern {} \u{b7} {} rows",
                                lines.len(),
                                if lines.len() == 1 { "" } else { "s" },
                                pattern_name,
                                pattern_rows
                            ))
                            .size(10.0)
                            .color(c.dim),
                        );
                        ui.with_layout(Layout::right_to_left(Align::Center), |ui| {
                            if btn(ui, "Fill pattern", true).clicked() {
                                action = 1;
                            }
                            if btn(ui, "Cancel", false).clicked() {
                                close_clicked = true;
                            }
                        });
                    });
                } else {
                    ui.label(
                        RichText::new(
                            "PolyMetatron is a deterministic rhythm engine adapted from a realtime six-voice minimal-techno sequencer: Euclidean polymeter, independent clock divisions, a generative intro, Fibonacci-scheduled evolution, controlled mutations and breakbeat bars. The same seed always writes the same section. Write it as a new pattern; nothing already in the song is overwritten.",
                        )
                        .size(11.5)
                        .color(c.text_2),
                    );
                    ui.add_space(6.0);

                    let mut density_pct = (options.density * 100.0).round();
                    let mut evolution_pct = (options.evolution * 100.0).round();
                    Grid::new("rhythm_generator_controls")
                        .num_columns(2)
                        .spacing(Vec2::new(12.0, 5.0))
                        .show(ui, |ui| {
                            ui.label(RichText::new("Seed").size(10.5).color(c.dim));
                            ui.vertical(|ui| {
                                ui.horizontal(|ui| {
                                    ui.add_sized(
                                        [140.0, 22.0],
                                        egui::DragValue::new(&mut options.seed)
                                            .speed(1.0)
                                            .range(1..=2_147_483_646),
                                    )
                                    .on_hover_text(
                                        "Seed (1\u{2013}2147483646): the same seed always writes the same section",
                                    );
                                    if btn(ui, "\u{27f3}", false)
                                        .on_hover_text("Pick a new seed")
                                        .clicked()
                                    {
                                        options.seed = fresh_seed();
                                    }
                                });
                                ui.spacing_mut().slider_width = 360.0;
                                ui.add(
                                    egui::Slider::new(&mut options.seed, 1..=2_147_483_646)
                                        .show_value(false)
                                        .step_by(1.0),
                                )
                                .on_hover_text("Click or drag to change the seed");
                            });
                            ui.end_row();

                            ui.label(RichText::new("Bars").size(10.5).color(c.dim));
                            ui.add_sized(
                                [80.0, 22.0],
                                egui::DragValue::new(&mut options.bars)
                                    .speed(1.0)
                                    .range(1..=GEN_MAX_BARS),
                            )
                            .on_hover_text(format!(
                                "Length in bars of {} rows (1\u{2013}{})",
                                GEN_STEPS_PER_BAR, GEN_MAX_BARS
                            ));
                            ui.end_row();

                            ui.label(
                                RichText::new(format!("Density {:.0}%", density_pct))
                                    .size(10.5)
                                    .color(c.dim),
                            );
                            ui.add(
                                egui::Slider::new(&mut density_pct, 20.0..=78.0)
                                    .step_by(1.0)
                                    .show_value(false),
                            )
                            .on_hover_text("How many pulses each voice carries");
                            ui.end_row();

                            ui.label(
                                RichText::new(format!("Evolution {:.0}%", evolution_pct))
                                    .size(10.5)
                                    .color(c.dim),
                            );
                            ui.add(
                                egui::Slider::new(&mut evolution_pct, 0.0..=100.0)
                                    .step_by(1.0)
                                    .show_value(false),
                            )
                            .on_hover_text("Fibonacci-scheduled pattern evolution");
                            ui.end_row();
                        });
                    options.density = density_pct.round() / 100.0;
                    options.evolution = evolution_pct.round() / 100.0;
                    ui.horizontal_wrapped(|ui| {
                        ui.spacing_mut().item_spacing.x = 12.0;
                        ui.checkbox(&mut options.intro, "Generative intro");
                        ui.checkbox(&mut options.breakbeats, "Breakbeats");
                        ui.checkbox(&mut add_to_order, "Add to order");
                    });
                    ui.add_space(6.0);

                    let norm = normalize_generative_options(&options);
                    let key = format!(
                        "{}|{}|{:.4}|{:.4}|{}|{}",
                        norm.seed, norm.bars, norm.density, norm.evolution, norm.intro, norm.breakbeats
                    );
                    if key != cache_key || generated.is_none() {
                        generated = Some(generate_pattern(&norm));
                        cache_key = key;
                    }
                    options = norm;
                    let result = generated.as_ref().expect("generated above");
                    let shown = result.rows.clamp(0, 96) as usize;
                    let masks = generative_masks(result, shown as i64);
                    let bar_text = |mask: &[bool]| -> String {
                        let mut bars: Vec<String> = Vec::new();
                        let mut row = 0usize;
                        while row < mask.len() {
                            let end = (row + GEN_STEPS_PER_BAR as usize).min(mask.len());
                            bars.push(rhythm_text(&mask[row..end]));
                            row = end;
                        }
                        format!(
                            "{}{}",
                            bars.join("\u{2502}"),
                            if result.rows > shown as i64 { "\u{2026}" } else { "" }
                        )
                    };
                    egui::Frame::NONE
                        .fill(c.well)
                        .stroke(Stroke::new(1.0_f32, c.line_soft))
                        .corner_radius(CornerRadius::same(5))
                        .inner_margin(egui::Margin::symmetric(7, 5))
                        .show(ui, |ui| {
                            ui.spacing_mut().item_spacing.y = 2.0;
                            for (i, voice) in result.voices.iter().enumerate() {
                                ui.horizontal(|ui| {
                                    ui.spacing_mut().item_spacing.x = 8.0;
                                    ui.allocate_ui_with_layout(
                                        Vec2::new(58.0, 17.0),
                                        Layout::left_to_right(Align::Center),
                                        |ui| {
                                            ui.label(
                                                RichText::new(voice.name)
                                                    .size(11.0)
                                                    .strong()
                                                    .color(if voice.active { c.bright } else { c.dim }),
                                            );
                                        },
                                    );
                                    ui.allocate_ui_with_layout(
                                        Vec2::new(124.0, 17.0),
                                        Layout::left_to_right(Align::Center),
                                        |ui| {
                                            let meta = if voice.active {
                                                format!(
                                                    "{:02X} \u{b7} E{}/{} \u{f7}{}",
                                                    voice.track, voice.pulses, voice.length, voice.division
                                                )
                                            } else {
                                                format!("{:02X} \u{b7} off", voice.track)
                                            };
                                            ui.label(
                                                RichText::new(meta)
                                                    .size(9.5)
                                                    .monospace()
                                                    .color(if voice.active { c.dim } else { c.dim_2 }),
                                            )
                                            .on_hover_text(format!(
                                                "{}-step cycle, {} Euclidean pulses, clock division {}",
                                                voice.length, voice.pulses, voice.division
                                            ));
                                        },
                                    );
                                    let text = masks.get(i).map(|m| bar_text(m)).unwrap_or_default();
                                    ui.label(
                                        RichText::new(text)
                                            .size(10.0)
                                            .monospace()
                                            .color(if voice.active { c.text } else { c.dim_2 }),
                                    );
                                });
                            }
                        });
                    ui.add_space(6.0);
                    ui.separator();
                    ui.add_space(4.0);
                    let s = &result.summary;
                    let intro = match &s.intro_lead {
                        Some(lead) => format!("intro {} \u{b7} kick +{}", lead, s.kick_entry_delay),
                        None => "straight start".into(),
                    };
                    let breaks = if s.break_bars.is_empty() {
                        "no break bars".to_string()
                    } else {
                        format!(
                            "breaks at {}",
                            s.break_bars
                                .iter()
                                .map(|b| (b + 1).to_string())
                                .collect::<Vec<_>>()
                                .join(", ")
                        )
                    };
                    let count = format!(
                        "seed {} \u{b7} {} bar{} \u{b7} {} \u{b7} {} \u{b7} {} evolution{} / {} mutation{}",
                        result.options.seed,
                        result.options.bars,
                        if result.options.bars == 1 { "" } else { "s" },
                        intro,
                        breaks,
                        s.evolutions,
                        if s.evolutions == 1 { "" } else { "s" },
                        s.mutations,
                        if s.mutations == 1 { "" } else { "s" }
                    );
                    ui.horizontal(|ui| {
                        ui.label(RichText::new(count).size(10.0).color(c.dim));
                        ui.with_layout(Layout::right_to_left(Align::Center), |ui| {
                            if btn(ui, "Write pattern", true).clicked() {
                                action = 2;
                            }
                            if btn(ui, "Cancel", false).clicked() {
                                close_clicked = true;
                            }
                        });
                    });
                }
            });

        // Store the controls back so they survive closing and restart.
        self.rhythm.tab = tab;
        self.rhythm.add_to_order = add_to_order;
        self.rhythm.cache_key = cache_key;
        self.rhythm.result = generated;
        let normalised_lines = normalise_euclid_lines(lines);
        if normalised_lines != self.euclid_lines {
            self.euclid_lines = normalised_lines;
        }
        let normalised_options = normalize_generative_options(&options);
        if self.generator.as_ref() != Some(&normalised_options) {
            self.generator = Some(normalised_options);
        }
        if close_clicked || modal.should_close() {
            self.close_rhythm();
            return;
        }
        match action {
            1 => self.fill_euclid_pattern(),
            2 => {
                if let Some(result) = self.rhythm.result.clone() {
                    self.write_generated_pattern(result, self.rhythm.add_to_order);
                }
            }
            _ => {}
        }
    }
}
