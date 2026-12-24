#![allow(dead_code)]
//! Automation curves: one value per row, per instrument and target.
//!
//! This module ports the pure model and helpers of the web app's
//! `src/automation.ts` to the native app. The curve lives on the pattern
//! (`pattern.automation`), so it saves and undoes with the project. The
//! scheduler samples it once per row, and the pattern view draws the same
//! numbers in its lane.

use serde_json::Value;
use std::collections::BTreeMap;

#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
pub enum TargetGroup {
    Instrument,
    Track,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
pub enum AutoTarget {
    Gain,
    Cutoff,
    Fcut,
    Fres,
    Sstart,
    Send,
    Sloop0,
    Sloop1,
    Tvol,
    Tsnd0,
    Tsnd1,
    Tsnd2,
    Tsnd3,
}

impl AutoTarget {
    /// Every lane, in the order the picker lists them.
    pub const ALL: [AutoTarget; 13] = [
        AutoTarget::Gain,
        AutoTarget::Cutoff,
        AutoTarget::Fcut,
        AutoTarget::Fres,
        AutoTarget::Sstart,
        AutoTarget::Send,
        AutoTarget::Sloop0,
        AutoTarget::Sloop1,
        AutoTarget::Tvol,
        AutoTarget::Tsnd0,
        AutoTarget::Tsnd1,
        AutoTarget::Tsnd2,
        AutoTarget::Tsnd3,
    ];

    pub fn id(self) -> &'static str {
        match self {
            AutoTarget::Gain => "gain",
            AutoTarget::Cutoff => "cutoff",
            AutoTarget::Fcut => "fcut",
            AutoTarget::Fres => "fres",
            AutoTarget::Sstart => "sstart",
            AutoTarget::Send => "send",
            AutoTarget::Sloop0 => "sloop0",
            AutoTarget::Sloop1 => "sloop1",
            AutoTarget::Tvol => "tvol",
            AutoTarget::Tsnd0 => "tsnd0",
            AutoTarget::Tsnd1 => "tsnd1",
            AutoTarget::Tsnd2 => "tsnd2",
            AutoTarget::Tsnd3 => "tsnd3",
        }
    }

    pub fn label(self) -> &'static str {
        match self {
            AutoTarget::Gain => "Volume",
            AutoTarget::Cutoff => "Cutoff",
            AutoTarget::Fcut => "Filter cut",
            AutoTarget::Fres => "Filter res",
            AutoTarget::Sstart => "Sample start",
            AutoTarget::Send => "Sample end",
            AutoTarget::Sloop0 => "Loop in",
            AutoTarget::Sloop1 => "Loop out",
            AutoTarget::Tvol => "Fader",
            AutoTarget::Tsnd0 => "Send A",
            AutoTarget::Tsnd1 => "Send B",
            AutoTarget::Tsnd2 => "Send C",
            AutoTarget::Tsnd3 => "Send D",
        }
    }

    pub fn group(self) -> TargetGroup {
        if self.is_track_target() {
            TargetGroup::Track
        } else {
            TargetGroup::Instrument
        }
    }

    pub fn from_id(id: &str) -> Option<AutoTarget> {
        Self::ALL.into_iter().find(|t| t.id() == id)
    }

    /// True for the mixer lanes, whose curve belongs to a track rather than an
    /// instrument.
    pub fn is_track_target(self) -> bool {
        matches!(
            self,
            AutoTarget::Tvol
                | AutoTarget::Tsnd0
                | AutoTarget::Tsnd1
                | AutoTarget::Tsnd2
                | AutoTarget::Tsnd3
        )
    }

    /// Which edge of a sample window a lane drives, or None for every other
    /// lane.
    pub fn window_field(self) -> Option<WindowField> {
        match self {
            AutoTarget::Sstart => Some(WindowField::Start),
            AutoTarget::Send => Some(WindowField::End),
            AutoTarget::Sloop0 => Some(WindowField::LoopStart),
            AutoTarget::Sloop1 => Some(WindowField::LoopEnd),
            _ => None,
        }
    }

    /// Which return a send lane drives, or None for every other lane.
    pub fn send_index(self) -> Option<usize> {
        match self {
            AutoTarget::Tsnd0 => Some(0),
            AutoTarget::Tsnd1 => Some(1),
            AutoTarget::Tsnd2 => Some(2),
            AutoTarget::Tsnd3 => Some(3),
            _ => None,
        }
    }
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum WindowField {
    Start,
    End,
    LoopStart,
    LoopEnd,
}

#[derive(Clone, Copy, Debug, PartialEq)]
pub struct AutoPoint {
    pub row: usize,
    /// 0..1: unity gain, or the top of the cutoff range.
    pub value: f64,
}

#[derive(Clone, Debug, PartialEq)]
pub struct AutoCurve {
    /// The lane's owner: an instrument index, or the track for a mixer lane.
    pub inst: usize,
    pub target: AutoTarget,
    pub points: Vec<AutoPoint>,
}

pub const CUTOFF_MIN: f64 = 30.0;
pub const CUTOFF_MAX: f64 = 20000.0;
/// The top of the resonance axis, matching what the filter will take.
pub const RES_MAX: f64 = 0.97;

/// 0..1 to Hz, logarithmically: a straight line in the lane then sweeps by ear
/// rather than spending most of its travel in the top octave.
pub fn cutoff_of(value: f64) -> f64 {
    let v = value.clamp(0.0, 1.0);
    CUTOFF_MIN * (CUTOFF_MAX / CUTOFF_MIN).powf(v)
}

/// Hz to 0..1, the inverse, for drawing a cutoff that was set by hand.
pub fn cutoff_value(hz: f64) -> f64 {
    let h = hz.clamp(CUTOFF_MIN, CUTOFF_MAX);
    (h / CUTOFF_MIN).ln() / (CUTOFF_MAX / CUTOFF_MIN).ln()
}

/// 0..1 to the filter's resonance: a straight fraction of its range.
pub fn res_of(value: f64) -> f64 {
    value.clamp(0.0, 1.0) * RES_MAX
}

/// Resonance to 0..1, the inverse.
pub fn res_value(res: f64) -> f64 {
    res.clamp(0.0, RES_MAX) / RES_MAX
}

/// The two Philtermangler pad axes as the audio path stores them.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct PadPosition {
    pub cutoff: f64,
    pub res: f64,
}

pub fn pad_to_filter(x: f64, y: f64) -> PadPosition {
    PadPosition {
        cutoff: cutoff_of(x),
        res: res_of(y),
    }
}

pub fn filter_to_pad(pos: PadPosition) -> (f64, f64) {
    (cutoff_value(pos.cutoff), res_value(pos.res))
}

/// The curve for one lane, or None when nothing has been drawn on it.
pub fn curve_of(curves: &[AutoCurve], inst: usize, target: AutoTarget) -> Option<&AutoCurve> {
    curves.iter().find(|c| c.inst == inst && c.target == target)
}

/// The value the curve holds at `row`: straight between points, and the
/// nearest point's value outside them. None when the lane is empty, so a lane
/// that was never drawn changes nothing at all.
pub fn value_at(curve: &AutoCurve, row: usize) -> Option<f64> {
    let points = &curve.points;
    if points.is_empty() {
        return None;
    }
    let first = points[0];
    let r = row as f64;
    if r <= first.row as f64 {
        return Some(first.value);
    }
    let last = points[points.len() - 1];
    if r >= last.row as f64 {
        return Some(last.value);
    }
    for i in 1..points.len() {
        let b = points[i];
        if r > b.row as f64 {
            continue;
        }
        let a = points[i - 1];
        let span = (b.row as f64) - (a.row as f64);
        return Some(if span <= 0.0 {
            b.value
        } else {
            a.value + (b.value - a.value) * (r - a.row as f64) / span
        });
    }
    Some(last.value)
}

/// The value for one instrument and target on a row, if the lane has points.
pub fn value_for(curves: &[AutoCurve], inst: usize, target: AutoTarget, row: usize) -> Option<f64> {
    curve_of(curves, inst, target).and_then(|c| value_at(c, row))
}

fn js_number(v: &Value) -> Option<f64> {
    let n = match v {
        Value::Number(n) => n.as_f64(),
        Value::String(s) => s.trim().parse::<f64>().ok(),
        _ => None,
    }?;
    n.is_finite().then_some(n)
}

/// What a loaded project's curves look like once they are trustworthy: valid
/// targets only, non-negative integer owners, rows clamped into the pattern,
/// values clamped to 0..1, duplicate rows last-write-wins, sorted by row.
pub fn normalise_curves(raw: &Value, lines: usize) -> Option<Vec<AutoCurve>> {
    let entries = raw.as_array()?;
    let max_row = lines.saturating_sub(1);
    let mut out = Vec::new();
    for entry in entries {
        if !entry.is_object() {
            continue;
        }
        let Some(target) = entry
            .get("target")
            .and_then(|v| v.as_str())
            .and_then(AutoTarget::from_id)
        else {
            continue;
        };
        let Some(inst_num) = entry.get("inst").and_then(js_number) else {
            continue;
        };
        if inst_num.fract() != 0.0 || inst_num < 0.0 || inst_num > usize::MAX as f64 {
            continue;
        }
        let inst = inst_num as usize;
        let mut by_row: BTreeMap<usize, f64> = BTreeMap::new();
        if let Some(points) = entry.get("points").and_then(|v| v.as_array()) {
            for p in points {
                if !p.is_object() {
                    continue;
                }
                let (Some(row), Some(value)) = (
                    p.get("row").and_then(js_number),
                    p.get("value").and_then(js_number),
                ) else {
                    continue;
                };
                let row = row.round().max(0.0).min(max_row as f64) as usize;
                by_row.insert(row, value.clamp(0.0, 1.0));
            }
        }
        if !by_row.is_empty() {
            out.push(AutoCurve {
                inst,
                target,
                points: by_row
                    .into_iter()
                    .map(|(row, value)| AutoPoint { row, value })
                    .collect(),
            });
        }
    }
    (!out.is_empty()).then_some(out)
}

/// Store curves in the project's JSON shape, matching `src/automation.ts`.
pub fn curves_to_json(curves: &[AutoCurve]) -> Value {
    Value::Array(
        curves
            .iter()
            .map(|c| {
                Value::Object(
                    [
                        ("inst".to_string(), Value::from(c.inst as u64)),
                        ("target".to_string(), Value::from(c.target.id())),
                        (
                            "points".to_string(),
                            Value::Array(
                                c.points
                                    .iter()
                                    .map(|p| {
                                        serde_json::json!({
                                            "row": p.row,
                                            "value": p.value
                                        })
                                    })
                                    .collect(),
                            ),
                        ),
                    ]
                    .into_iter()
                    .collect(),
                )
            })
            .collect(),
    )
}

#[cfg(test)]
mod tests {
    use super::*;
    use serde_json::json;

    fn curve(points: &[(usize, f64)]) -> AutoCurve {
        AutoCurve {
            inst: 0,
            target: AutoTarget::Gain,
            points: points
                .iter()
                .map(|(row, value)| AutoPoint {
                    row: *row,
                    value: *value,
                })
                .collect(),
        }
    }

    #[test]
    fn targets_round_trip_and_group_by_owner() {
        assert_eq!(AutoTarget::ALL.len(), 13);
        for t in AutoTarget::ALL {
            assert_eq!(AutoTarget::from_id(t.id()), Some(t));
            assert!(!t.label().is_empty());
        }
        assert_eq!(AutoTarget::from_id("nope"), None);
        assert!(AutoTarget::Tvol.is_track_target());
        assert!(AutoTarget::Tsnd2.is_track_target());
        assert!(!AutoTarget::Gain.is_track_target());
        assert_eq!(AutoTarget::Tsnd3.send_index(), Some(3));
        assert_eq!(AutoTarget::Gain.send_index(), None);
        assert_eq!(
            AutoTarget::Sloop0.window_field(),
            Some(WindowField::LoopStart)
        );
        assert_eq!(AutoTarget::Cutoff.window_field(), None);
    }

    #[test]
    fn cutoff_resonance_and_pad_conversions_invert() {
        assert!((cutoff_of(0.0) - 30.0).abs() < 1e-9);
        assert!((cutoff_of(1.0) - 20000.0).abs() < 1e-9);
        assert!((cutoff_value(30.0) - 0.0).abs() < 1e-9);
        assert!((cutoff_value(20000.0) - 1.0).abs() < 1e-9);
        let mid = cutoff_of(0.37);
        assert!((cutoff_value(mid) - 0.37).abs() < 1e-9);
        // Out-of-range input clamps instead of producing NaN or a negative knob.
        assert_eq!(cutoff_of(-4.0), 30.0);
        assert_eq!(cutoff_of(4.0), 20000.0);
        assert!((res_of(1.0) - 0.97).abs() < 1e-9);
        assert!((res_of(-1.0) - 0.0).abs() < 1e-9);
        assert!((res_value(0.97) - 1.0).abs() < 1e-9);
        let pad = pad_to_filter(0.5, 0.4);
        let (x, y) = filter_to_pad(pad);
        assert!((x - 0.5).abs() < 1e-9);
        assert!((y - 0.4).abs() < 1e-9);
    }

    #[test]
    fn value_at_interpolates_and_holds_the_ends() {
        let c = curve(&[(4, 0.2), (8, 0.8)]);
        assert_eq!(value_at(&c, 0), Some(0.2));
        assert_eq!(value_at(&c, 4), Some(0.2));
        assert!((value_at(&c, 6).unwrap() - 0.5).abs() < 1e-9);
        assert_eq!(value_at(&c, 8), Some(0.8));
        assert_eq!(value_at(&c, 99), Some(0.8));
        assert_eq!(value_at(&curve(&[]), 0), None);
        let single = curve(&[(3, 0.4)]);
        assert_eq!(value_at(&single, 0), Some(0.4));
        assert_eq!(value_at(&single, 10), Some(0.4));
    }

    #[test]
    fn normalise_clamps_sorts_dedupes_and_drops_invalid_entries() {
        let raw = json!([
            { "inst": 1, "target": "gain", "points": [
                { "row": 12.4, "value": 1.8 },
                { "row": -3, "value": -0.2 },
                { "row": 2, "value": 0.3 },
                { "row": 2, "value": 0.6 },
                { "row": "bad", "value": 0.5 },
                null
            ] },
            { "inst": -1, "target": "gain", "points": [{ "row": 0, "value": 0.5 }] },
            { "inst": 1.5, "target": "gain", "points": [{ "row": 0, "value": 0.5 }] },
            { "inst": 0, "target": "bogus", "points": [{ "row": 0, "value": 0.5 }] },
            { "inst": 0, "target": "cutoff", "points": [] },
            { "inst": "2", "target": "fres", "points": [{ "row": "3", "value": "0.25" }] }
        ]);
        let curves = normalise_curves(&raw, 12).expect("curves");
        assert_eq!(curves.len(), 2);
        assert_eq!(curves[0].inst, 1);
        assert_eq!(curves[0].target, AutoTarget::Gain);
        assert_eq!(
            curves[0].points,
            vec![
                AutoPoint { row: 0, value: 0.0 },
                AutoPoint { row: 2, value: 0.6 },
                AutoPoint { row: 11, value: 1.0 },
            ]
        );
        assert_eq!(curves[1].inst, 2);
        assert_eq!(curves[1].target, AutoTarget::Fres);
        assert_eq!(curves[1].points, vec![AutoPoint { row: 3, value: 0.25 }]);
        assert!(normalise_curves(&json!({}), 12).is_none());
        assert!(normalise_curves(&json!([]), 12).is_none());
    }

    #[test]
    fn curves_round_trip_through_json() {
        let curves = vec![
            curve(&[(0, 0.1), (3, 0.9)]),
            AutoCurve {
                inst: 2,
                target: AutoTarget::Tsnd1,
                points: vec![AutoPoint { row: 1, value: 0.4 }],
            },
        ];
        let json = curves_to_json(&curves);
        assert_eq!(json[0]["target"], "gain");
        assert_eq!(json[1]["target"], "tsnd1");
        let back = normalise_curves(&json, 16).unwrap();
        assert_eq!(back, curves);
        assert!(curve_of(&back, 2, AutoTarget::Tsnd1).is_some());
        assert_eq!(value_for(&back, 2, AutoTarget::Tsnd1, 9), Some(0.4));
    }
}
