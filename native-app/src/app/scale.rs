//! Scale explorer: every degree of the tuning with its nearest simple ratio,
//! the nearest 12-TET note and gap, and the maqam degree where one names it.
//! Clicking a row auditions that degree through the cursor instrument.

use super::chordwheel::{nearest_just, JustRatio};
use super::*;
use crate::i18n::tr;
use crate::notation::{note_label, Notation, MAQAM_DEGREES};
use crate::tuning::{cents_of, hz_of, step_cents, Tuning, MAQAMAT};
use egui::{CornerRadius, Grid, RichText, Stroke, Vec2};

pub(crate) const TET12_TOLERANCE_CENTS: f64 = 5.0;
pub(crate) const MAQAM_TOLERANCE_CENTS: f64 = 20.0;

const NOTE_NAMES: [&str; 12] = [
    "C", "C#", "D", "D#", "E", "F", "F#", "G", "G#", "A", "A#", "B",
];

#[derive(Clone, Debug, PartialEq)]
pub(crate) struct ScaleRow {
    pub step: usize,
    pub degree: f64,
    pub label: String,
    pub cents: f64,
    pub hz: f64,
    pub ratio: JustRatio,
    pub ratio_gap: f64,
    pub tet_name: &'static str,
    pub tet_cents: f64,
    pub tet_gap: f64,
    pub maqam: Option<(&'static crate::notation::MaqamDegree, f64)>,
}

fn shortest(d: f64) -> f64 {
    (d + 600.0).rem_euclid(1200.0) - 600.0
}

pub(crate) fn is_maqam_preset(t: &Tuning) -> bool {
    MAQAMAT
        .iter()
        .any(|m| t.name == format!("Maqam {}", m.name))
}

fn nearest_maqam(cents: f64) -> Option<(&'static crate::notation::MaqamDegree, f64)> {
    let mut best: Option<(&'static crate::notation::MaqamDegree, f64)> = None;
    for d in MAQAM_DEGREES {
        let gap = shortest(cents - d.cents);
        if best.is_none_or(|(_, best_gap)| gap.abs() < best_gap.abs()) {
            best = Some((d, gap));
        }
    }
    best.filter(|(_, gap)| gap.abs() <= MAQAM_TOLERANCE_CENTS)
}

/// One explorer row for every degree of the tuning's period (up to 64).
pub(crate) fn scale_rows(t: &Tuning, notation: Notation, octave: i32) -> Vec<ScaleRow> {
    let count = t.divisions.clamp(1.0, 64.0) as usize;
    let by_position = is_maqam_preset(t) && (t.divisions - MAQAM_DEGREES.len() as f64).abs() < 1e-9;
    let mut out = Vec::with_capacity(count);
    for step in 0..count {
        let degree = octave as f64 * t.divisions + step as f64;
        let cents = cents_of(t, step as f64);
        let ratio = nearest_just(cents);
        let pc = cents.rem_euclid(1200.0);
        let tet_index = ((pc / 100.0).round() as i64).rem_euclid(12) as usize;
        let tet_cents = tet_index as f64 * 100.0;
        let placed = if by_position {
            MAQAM_DEGREES.get(step)
        } else {
            None
        };
        let maqam = placed
            .map(|d| (d, shortest(cents - d.cents)))
            .or_else(|| nearest_maqam(cents));
        out.push(ScaleRow {
            step,
            degree,
            label: note_label(t, degree, notation),
            cents,
            hz: hz_of(t, degree),
            ratio,
            ratio_gap: cents - ratio.cents,
            tet_name: NOTE_NAMES[tet_index],
            tet_cents,
            tet_gap: shortest(pc - tet_cents),
            maqam,
        });
    }
    out
}

/// The 12-TET pitch classes this tuning has no degree for, within tolerance.
pub(crate) fn missing_tet_notes(rows: &[ScaleRow]) -> Vec<&'static str> {
    let mut missing = Vec::new();
    for i in 0..12 {
        let name = NOTE_NAMES[i];
        let found = rows.iter().any(|r| {
            (r.tet_cents - i as f64 * 100.0).abs() < 1e-9
                && r.tet_gap.abs() <= TET12_TOLERANCE_CENTS
        });
        if !found {
            missing.push(name);
        }
    }
    missing
}

fn signed_cents(x: f64) -> String {
    format!(
        "{}{:.1}\u{a2}",
        if x < 0.0 { "\u{2212}" } else { "+" },
        x.abs()
    )
}

#[derive(Clone, Debug, Default)]
pub(crate) struct ScaleExplorer {
    pub open: bool,
    pub selected: Option<usize>,
}

impl NativeApp {
    /// Sound one degree on its own for the explorer row that was clicked. The
    /// regular Test Note timer releases the voice after 900 ms.
    pub(crate) fn preview_degree_once(&mut self, degree: f64, vel: f64) {
        self.stop_test_note();
        self.stop_chord_audition();
        self.stop_spiral_audition();
        let inst = self.instrument;
        if inst >= self.project.instrument_count() {
            return;
        }
        let mut msgs = Vec::new();
        self.append_samples(&mut msgs);
        msgs.push(chain_message(&self.project, inst));
        msgs.push(self.project.mod_message(inst));
        msgs.push(json!({
            "t": "mix", "inst": inst,
            "gain": self.project.instrument_gain(inst),
            "pan": self.project.instrument_pan(inst),
        }));
        let voice_msgs = self
            .project
            .audition_note_messages(inst, &[degree], vel);
        let voices = voice_msgs.len();
        if voices == 0 {
            return;
        }
        msgs.extend(voice_msgs);
        self.host.send(msgs);
        self.test_note = Some((Instant::now(), inst, voices));
    }

    pub(crate) fn scale_explorer_window(&mut self, ctx: &egui::Context) {
        if !self.scale_explorer.open {
            return;
        }
        let t = self.project.tuning();
        let rows = scale_rows(&t, self.notation, 4);
        let missing = missing_tet_notes(&rows);
        let mut close_clicked = false;
        let mut clicked: Option<usize> = None;
        let modal = egui::Modal::new(egui::Id::new("scale_explorer_modal"))
            .frame(center_modal_frame())
            .show(ctx, |ui| {
                ui.set_width(760.0);
                ui.horizontal(|ui| {
                    ui.label(
                        RichText::new("Scale explorer")
                            .size(15.0)
                            .strong()
                            .color(pal().bright),
                    );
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
                ui.add_space(2.0);
                let degrees = t.degrees_per_period().round().max(1.0) as i64;
                ui.label(
                    RichText::new(format!(
                        "{} \u{b7} {} degree{}",
                        t.name,
                        degrees,
                        if degrees == 1 { "" } else { "s" }
                    ))
                    .size(16.0)
                    .strong()
                    .color(pal().bright),
                );
                ui.add_space(2.0);
                ui.label(
                    RichText::new(format!(
                        "step {:.3}\u{a2} \u{b7} root {:.3} Hz \u{b7} A4 \u{2248} {:.2} Hz \u{b7} click a row to hear it",
                        step_cents(&t),
                        t.root_hz,
                        crate::tuning::a4_hz(&t)
                    ))
                    .size(10.5)
                    .color(pal().dim),
                );
                let gap_line = if missing.is_empty() {
                    format!(
                        "every 12-TET note is within {:.0}\u{a2} of a degree",
                        TET12_TOLERANCE_CENTS
                    )
                } else {
                    format!(
                        "no degree within {:.0}\u{a2} of {}",
                        TET12_TOLERANCE_CENTS,
                        missing.join(", ")
                    )
                };
                ui.label(
                    RichText::new(gap_line)
                        .size(11.0)
                        .color(if missing.is_empty() { pal().ok } else { pal().accent }),
                );
                ui.add_space(4.0);
                ui.separator();
                ui.add_space(2.0);

                egui::ScrollArea::vertical()
                    .id_salt("scale_explorer_scroll")
                    .max_height((ctx.screen_rect().height() - 230.0).clamp(220.0, 560.0))
                    .show(ui, |ui| {
                        Grid::new("scale_explorer_grid")
                            .num_columns(6)
                            .striped(true)
                            .spacing(Vec2::new(12.0, 3.0))
                            .show(ui, |ui| {
                                for (text, right) in [
                                    ("deg", false),
                                    ("name", false),
                                    ("cents", true),
                                    ("ratio", false),
                                    ("12-TET", false),
                                    ("maqam", false),
                                ] {
                                    let mut label =
                                        RichText::new(text).size(9.5).strong().color(pal().dim);
                                    if right {
                                        label = label.monospace();
                                    }
                                    ui.label(label);
                                }
                                ui.end_row();

                                for (idx, row) in rows.iter().enumerate() {
                                    let selected = self.scale_explorer.selected == Some(idx);
                                    let tip = format!(
                                        "{} \u{b7} degree {:.0} \u{b7} {:.2} Hz \u{b7} {} into the period \u{b7} \u{d7}{:.4} of the root",
                                        row.label,
                                        row.degree,
                                        row.hz,
                                        signed_cents(row.cents),
                                        row.hz / t.root_hz
                                    );
                                    let ratio_ok = row.ratio_gap.abs() <= 5.0;
                                    let tet_ok = row.tet_gap.abs() <= TET12_TOLERANCE_CENTS;
                                    let cells: [(&str, String, Color32, bool); 6] = [
                                        (
                                            "step",
                                            format!("{}", row.step),
                                            pal().dim_2,
                                            false,
                                        ),
                                        ("name", row.label.clone(), pal().text, false),
                                        (
                                            "cents",
                                            format!("{:.1}", row.cents),
                                            pal().text_2,
                                            true,
                                        ),
                                        (
                                            "ratio",
                                            format!(
                                                "{}/{} {}",
                                                row.ratio.n,
                                                row.ratio.d,
                                                signed_cents(row.ratio_gap)
                                            ),
                                            if ratio_ok { pal().cyan } else { pal().text_2 },
                                            false,
                                        ),
                                        (
                                            "12-TET",
                                            format!("{} {}", row.tet_name, signed_cents(row.tet_gap)),
                                            if tet_ok { pal().cyan } else { pal().yellow },
                                            false,
                                        ),
                                        (
                                            "maqam",
                                            match row.maqam {
                                                Some((d, gap)) => {
                                                    format!("{} {}", d.label, signed_cents(gap))
                                                }
                                                None => "\u{2014}".into(),
                                            },
                                            if row.maqam.is_some() {
                                                pal().text_2
                                            } else {
                                                pal().dim_3
                                            },
                                            false,
                                        ),
                                    ];
                                    for (col, (_, text, color, mono)) in cells.iter().enumerate() {
                                        let mut rt = RichText::new(text).size(11.0).color(*color);
                                        if *mono {
                                            rt = rt.monospace();
                                        }
                                        if selected {
                                            rt = rt.color(pal().sel_text);
                                        }
                                        let resp = ui
                                            .add(
                                                egui::Button::new(rt)
                                                    .frame(selected)
                                                    .fill(if selected {
                                                        pal().sel_bg
                                                    } else {
                                                        Color32::TRANSPARENT
                                                    })
                                                    .stroke(Stroke::NONE)
                                                    .corner_radius(CornerRadius::same(3)),
                                            )
                                            .on_hover_text(&tip);
                                        if col == 5 {
                                            if let Some((d, _)) = row.maqam {
                                                resp.clone().on_hover_text(format!(
                                                    "{} {}",
                                                    d.latin, d.arabic
                                                ));
                                            }
                                        }
                                        if resp.clicked() {
                                            clicked = Some(idx);
                                        }
                                    }
                                    ui.end_row();
                                }
                            });
                    });

                ui.add_space(4.0);
                ui.separator();
                ui.horizontal(|ui| {
                    ui.label(
                        RichText::new(format!(
                            "{} degree{} \u{b7} {}",
                            rows.len(),
                            if rows.len() == 1 { "" } else { "s" },
                            if missing.is_empty() {
                                "all twelve 12-TET notes present".to_string()
                            } else {
                                format!("{} of 12 12-TET notes missing", missing.len())
                            }
                        ))
                        .size(10.0)
                        .color(pal().dim),
                    );
                    ui.with_layout(Layout::right_to_left(Align::Center), |ui| {
                        if btn(ui, &tr("Close"), false).clicked() {
                            close_clicked = true;
                        }
                    });
                });
            });
        if close_clicked || modal.should_close() {
            self.scale_explorer.open = false;
        }
        if let Some(idx) = clicked {
            if let Some(row) = rows.get(idx) {
                self.scale_explorer.selected = Some(idx);
                self.preview_degree_once(row.degree, 0.85);
                self.status = format!(
                    "{} \u{b7} {:.2} Hz \u{b7} {} \u{b7} {}/{} {} \u{b7} 12-TET {} {}",
                    row.label,
                    row.hz,
                    signed_cents(row.cents),
                    row.ratio.n,
                    row.ratio.d,
                    signed_cents(row.ratio_gap),
                    row.tet_name,
                    signed_cents(row.tet_gap)
                );
            }
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::tuning::{edotuning, maqam_tuning, MAQAMAT};

    #[test]
    fn twelve_edo_rows_cover_every_note_and_a4_is_near_440() {
        let t = edotuning(12.0);
        let rows = scale_rows(&t, Notation::Names, 4);
        assert_eq!(rows.len(), 12);
        assert_eq!(rows[0].label, "C-4");
        assert_eq!(rows[9].label, "A-4");
        assert_eq!(rows[9].step, 9);
        assert_eq!(rows[9].degree, 57.0);
        assert!((rows[9].hz - 440.0).abs() < 0.001);
        assert_eq!(rows[0].ratio.n, 1);
        assert_eq!(rows[0].ratio.d, 1);
        assert_eq!(rows[7].tet_name, "G");
        assert!(rows[7].tet_gap.abs() <= 1e-9);
        assert_eq!(missing_tet_notes(&rows), Vec::<&str>::new());
        let sargam = scale_rows(&t, Notation::Sargam, 4);
        assert_eq!(sargam[0].label, "Sa4");
        assert_eq!(sargam[6].label, "Ma'4");
    }

    #[test]
    fn maqam_scale_rows_name_degrees_by_position() {
        let rast = maqam_tuning(&MAQAMAT[0], crate::tuning::C0_HZ);
        let rows = scale_rows(&rast, Notation::Maqam, 4);
        assert_eq!(rows.len(), 7);
        assert_eq!(rows[0].label, "RST4");
        assert_eq!(rows[2].label, "SIK4");
        assert_eq!(rows[6].label, "AWJ4");
        assert_eq!(rows[2].cents, 350.0);
        assert_eq!(rows[2].maqam.map(|(d, _)| d.label), Some("SIK"));
        let missing = missing_tet_notes(&rows);
        assert!(missing.contains(&"C#"));
        assert!(missing.contains(&"D#"));
        assert!(missing.contains(&"F#"));
    }

    #[test]
    fn sparse_and_equal_tunings_report_missing_twelve_tet_notes() {
        let five = edotuning(5.0);
        let rows = scale_rows(&five, Notation::Names, 4);
        assert_eq!(rows.len(), 5);
        let missing = missing_tet_notes(&rows);
        assert!(!missing.is_empty());
        assert!(missing.contains(&"C#"));
        let twelve = edotuning(12.0);
        assert!(missing_tet_notes(&scale_rows(&twelve, Notation::Glyph, 4)).is_empty());
        // Bohlen–Pierce compares 12-TET pitch classes across its tritave period.
        let bp = crate::tuning::system_tuning("bp", crate::tuning::C0_HZ);
        let bp_rows = scale_rows(&bp, Notation::Names, 4);
        assert_eq!(bp_rows.len(), 13);
    }

    #[test]
    fn ratio_and_tet_gaps_are_signed_and_short() {
        let t = edotuning(31.0);
        let rows = scale_rows(&t, Notation::Names, 4);
        assert_eq!(rows.len(), 31);
        // 31-EDO step 0 is exact; every gap is inside one 12-TET period.
        for row in &rows {
            assert!(row.tet_gap >= -600.0 && row.tet_gap <= 600.0);
        }
        assert!(rows[0].ratio_gap.abs() < 1e-9);
        assert!(signed_cents(-12.345).starts_with('\u{2212}'));
        assert!(signed_cents(4.0).starts_with('+'));
    }
}
