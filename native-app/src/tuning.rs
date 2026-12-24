//! Tuning engine, presets and Scala file interchange.
//!
//! The song stores a *degree* (step index) in every note cell. A degree is
//! resolved to a pitch when the song plays, so one click can switch a piece
//! from 12-EDO to a maqam or a Scala scale without touching the notes. This
//! module ports the web app's `tuning.ts`, `kbm.ts` and `tuningbank.ts`:
//! equal divisions, named temperaments, maqamat, `.scl` / `.kbm` parse and
//! write, the user's tuning bank, and the JSON shape kept in a project.
//!
//! The tuning editor UI lives in `app/tuningeditor.rs`; this file has no egui
//! dependency so every rule can be tested on its own.

use serde::{Deserialize, Serialize};
use serde_json::{json, Map, Value};
use std::cmp::Ordering;
use std::sync::atomic::{AtomicU64, Ordering as AtomicOrdering};
use std::time::{SystemTime, UNIX_EPOCH};

/// C0 = 16.351597831287414 Hz, i.e. A4 = 440 Hz with degree 57 = A4.
pub const C0_HZ: f64 = 16.351597831287414;

/// Highest equal division the app offers. Above this the notation columns
/// (trigrams top out at 64 figures) stop being readable, so the field, the
/// preset list and this constructor all stop at the same number.
pub const MAX_EDO: u32 = 64;

/// Maximum records kept in the user's tuning bank.
pub const BANK_LIMIT: usize = 200;

/// The standard equal-division presets offered in the tuning panel.
pub const EDO_PRESETS: [u32; 22] = [
    5, 7, 12, 17, 19, 22, 24, 26, 29, 31, 34, 36, 38, 40, 41, 43, 46, 48, 53, 55, 58, 64,
];

/// Optional Scala `.kbm` mapping: which MIDI key plays which degree.
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase", default)]
pub struct Kbm {
    pub name: String,
    pub size: i32,
    pub first: i32,
    pub last: i32,
    pub middle: i32,
    pub ref_note: i32,
    pub ref_hz: f64,
    pub octave: i32,
    pub map: Vec<i32>,
}

impl Default for Kbm {
    fn default() -> Kbm {
        Kbm {
            name: "keyboard map".into(),
            size: 12,
            first: 0,
            last: 127,
            middle: 60,
            ref_note: -1,
            ref_hz: 0.0,
            octave: 12,
            map: (0..12).collect(),
        }
    }
}

/// One tuning, in the same shape the web app stores in a song and a bank.
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase", default)]
pub struct Tuning {
    pub name: String,
    /// `"edo"` for equal divisions of the period, `"scale"` for explicit steps.
    #[serde(rename = "type")]
    pub kind: String,
    /// Steps per period (EDO divisions), or `steps.length` for a scale.
    pub divisions: f64,
    /// Size of one period in cents: 1200 = octave, 1902 = tritave, ...
    pub period_cents: f64,
    /// Frequency of degree 0. Default is C0 at A4=440 in 12-EDO.
    pub root_hz: f64,
    /// For `kind == "scale"`: cents of each step measured from period start.
    pub steps: Option<Vec<f64>>,
    /// Original `.scl` spellings parallel to `steps`; `None` writes cents.
    pub intervals: Option<Vec<Option<String>>>,
    pub kbm: Option<Kbm>,
}

impl Default for Tuning {
    fn default() -> Tuning {
        Tuning {
            name: "12-EDO".into(),
            kind: "edo".into(),
            divisions: 12.0,
            period_cents: 1200.0,
            root_hz: C0_HZ,
            steps: None,
            intervals: None,
            kbm: None,
        }
    }
}

impl Tuning {
    pub fn is_scale(&self) -> bool {
        self.kind == "scale"
    }

    /// Degrees in one period. A scale uses its step count; an EDO its divisions.
    pub fn degrees_per_period(&self) -> f64 {
        if self.is_scale() {
            match &self.steps {
                Some(steps) if !steps.is_empty() => steps.len() as f64,
                _ => self.divisions,
            }
        } else {
            self.divisions
        }
    }

    /// Parse the tolerant shape kept in a project file. Unlike the bank
    /// validator this never rejects a song: bad numbers fall back to 12-EDO.
    pub fn from_project_json(v: &Value) -> Tuning {
        if !v.is_object() {
            return Tuning::default();
        }
        let steps_raw = v.get("steps").and_then(|s| s.as_array());
        let type_str = v.get("type").and_then(|s| s.as_str());
        let scale = type_str == Some("scale")
            || (type_str.is_none() && steps_raw.is_some_and(|a| !a.is_empty()));
        let name = v
            .get("name")
            .and_then(|s| s.as_str())
            .filter(|s| !s.trim().is_empty())
            .unwrap_or(if scale { "Untitled tuning" } else { "12-EDO" })
            .to_string();
        let divisions = v
            .get("divisions")
            .and_then(|x| x.as_f64())
            .filter(|d| d.is_finite() && *d > 0.0)
            .unwrap_or_else(|| {
                if scale {
                    steps_raw
                        .map(|a| a.len() as f64)
                        .filter(|n| *n > 0.0)
                        .unwrap_or(12.0)
                } else {
                    12.0
                }
            });
        let period_cents = v
            .get("periodCents")
            .and_then(|x| x.as_f64())
            .filter(|x| x.is_finite() && *x > 0.0)
            .unwrap_or(1200.0);
        let root_hz = v
            .get("rootHz")
            .and_then(|x| x.as_f64())
            .filter(|x| x.is_finite() && *x > 0.0)
            .unwrap_or(C0_HZ);
        let (steps, intervals) = if scale {
            let steps = steps_raw
                .map(|a| {
                    a.iter()
                        .filter_map(|x| x.as_f64())
                        .filter(|x| x.is_finite())
                        .collect()
                })
                .unwrap_or_default();
            let intervals = v.get("intervals").and_then(|x| x.as_array()).map(|a| {
                a.iter()
                    .map(|x| x.as_str().map(|s| s.to_string()))
                    .collect()
            });
            (Some(steps), intervals)
        } else {
            (None, None)
        };
        let kbm = v
            .get("kbm")
            .filter(|x| x.is_object())
            .and_then(normalise_kbm_value);
        Tuning {
            name,
            kind: if scale { "scale".into() } else { "edo".into() },
            divisions,
            period_cents,
            root_hz,
            steps,
            intervals,
            kbm,
        }
    }

    /// The canonical JSON written into a project file.
    pub fn to_json(&self) -> Value {
        let mut obj = Map::new();
        obj.insert("name".into(), json!(self.name));
        obj.insert(
            "type".into(),
            json!(if self.is_scale() { "scale" } else { "edo" }),
        );
        obj.insert("divisions".into(), json!(self.divisions));
        obj.insert("periodCents".into(), json!(self.period_cents));
        obj.insert("rootHz".into(), json!(self.root_hz));
        obj.insert(
            "steps".into(),
            match &self.steps {
                Some(steps) => json!(steps),
                None => Value::Null,
            },
        );
        obj.insert(
            "intervals".into(),
            match &self.intervals {
                Some(intervals) => json!(intervals),
                None => Value::Null,
            },
        );
        obj.insert(
            "kbm".into(),
            match &self.kbm {
                Some(kbm) => serde_json::to_value(kbm).unwrap_or(Value::Null),
                None => Value::Null,
            },
        );
        Value::Object(obj)
    }
}

/// Build a blank equal division of the octave, clamped to 1..=64.
pub fn edotuning(divisions: f64) -> Tuning {
    let n = if divisions.is_finite() {
        divisions.round().clamp(1.0, MAX_EDO as f64)
    } else {
        12.0
    };
    Tuning {
        name: format!("{n:.0}-EDO"),
        kind: "edo".into(),
        divisions: n,
        period_cents: 1200.0,
        root_hz: C0_HZ,
        steps: None,
        intervals: None,
        kbm: None,
    }
}

/// Cents above degree 0 for a (possibly fractional) degree.
pub fn cents_of(t: &Tuning, degree: f64) -> f64 {
    if t.kind == "edo" || t.steps.is_none() {
        return (degree * t.period_cents) / t.divisions;
    }
    let steps = t.steps.as_ref().unwrap();
    let n = steps.len();
    if n == 0 {
        return 0.0;
    }
    let oct = (degree / n as f64).floor();
    let rel = degree - oct * n as f64;
    let i = rel.floor();
    let frac = rel - i;
    let idx = (i.max(0.0) as usize).min(n.saturating_sub(1));
    let base = oct * t.period_cents;
    let a = steps.get(idx).copied().filter(|x| x.is_finite()).unwrap_or(0.0);
    let b = if idx + 1 < n {
        steps[idx + 1]
    } else {
        t.period_cents
    };
    base + a + (b - a) * frac
}

/// Cents above degree 0 read straight from a project's tuning JSON. Used on
/// the playback path, where building a whole `Tuning` for every note is waste.
pub fn cents_from_value(tuning: &Value, degree: f64) -> f64 {
    let period = tuning
        .get("periodCents")
        .and_then(|v| v.as_f64())
        .filter(|v| v.is_finite() && *v > 0.0)
        .unwrap_or(1200.0);
    let divisions = tuning
        .get("divisions")
        .and_then(|v| v.as_f64())
        .filter(|d| d.is_finite() && *d > 0.0)
        .unwrap_or(12.0);
    let explicit_edo = tuning.get("type").and_then(|v| v.as_str()) == Some("edo");
    if !explicit_edo {
        if let Some(steps) = tuning.get("steps").and_then(|v| v.as_array()) {
            if !steps.is_empty() {
                let n = steps.len();
                let oct = (degree / n as f64).floor();
                let rel = degree - oct * n as f64;
                let i = rel.floor();
                let frac = rel - i;
                let idx = (i.max(0.0) as usize).min(n - 1);
                let a = steps
                    .get(idx)
                    .and_then(|v| v.as_f64())
                    .filter(|v| v.is_finite())
                    .unwrap_or(0.0);
                let b = if idx + 1 < n {
                    steps
                        .get(idx + 1)
                        .and_then(|v| v.as_f64())
                        .filter(|v| v.is_finite())
                        .unwrap_or(period)
                } else {
                    period
                };
                return oct * period + a + (b - a) * frac;
            }
        }
    }
    degree * period / divisions
}

pub fn hz_of(t: &Tuning, degree: f64) -> f64 {
    t.root_hz * 2f64.powf(cents_of(t, degree) / 1200.0)
}

/// Size of one step of the tuning in cents (average for unequal scales).
pub fn step_cents(t: &Tuning) -> f64 {
    t.period_cents / t.divisions
}

/// Frequency of A4 as approached by this tuning (4 octaves + 3/4 of a period).
pub fn a4_hz(t: &Tuning) -> f64 {
    hz_of(t, 4.75 * t.divisions)
}

fn fmt_number(v: f64) -> String {
    if (v - v.round()).abs() < 1e-9 {
        format!("{:.0}", v.round())
    } else {
        format!("{v}")
    }
}

/// One-line description used by the bank tooltip and status messages.
pub fn tuning_summary(t: &Tuning) -> String {
    let period = t.period_cents / 1200.0;
    let tail = if (t.period_cents - 1200.0).abs() < 1e-9 {
        "octave".to_string()
    } else {
        format!("{period:.3} period")
    };
    if t.is_scale() {
        format!(
            "{} · {} notes / {}",
            t.name,
            fmt_number(t.divisions),
            tail
        )
    } else {
        format!(
            "{}-EDO · step {:.3}¢ · {}",
            fmt_number(t.divisions),
            step_cents(t),
            tail
        )
    }
}

/// Info line at the top of the tuning card.
pub fn info_line(t: &Tuning) -> String {
    format!(
        "step {:.3}¢ · A4 ≈ {:.2} Hz · {} keys / period",
        step_cents(t),
        a4_hz(t),
        fmt_number(t.divisions)
    )
}

pub struct TuningSystem {
    pub id: &'static str,
    pub name: &'static str,
    pub title: &'static str,
}

/// Named historical temperaments and non-octave equal divisions, in the same
/// order as the tuning panel.
pub const TUNING_SYSTEMS: [TuningSystem; 7] = [
    TuningSystem {
        id: "bp",
        name: "Bohlen–Pierce",
        title: "13 equal divisions of 3:1 — a tritave, not an octave",
    },
    TuningSystem {
        id: "just",
        name: "Just",
        title: "5-limit just intonation: pure thirds and fifths on C",
    },
    TuningSystem {
        id: "pythagorean",
        name: "Pythag.",
        title: "Pythagorean: twelve pure 3:2 fifths",
    },
    TuningSystem {
        id: "meantone",
        name: "Meantone",
        title: "Quarter-comma meantone: four fifths make a pure major third",
    },
    TuningSystem {
        id: "werckmeister",
        name: "Werck. III",
        title: "Werckmeister III, 1691",
    },
    TuningSystem {
        id: "kirnberger",
        name: "Kirnb. III",
        title: "Kirnberger III",
    },
    TuningSystem {
        id: "vallotti",
        name: "Vallotti",
        title: "Vallotti, 1754",
    },
];

pub struct Maqam {
    pub id: &'static str,
    pub name: &'static str,
    /// Scale degrees in 24-EDO steps from the tonic, octave excluded.
    pub steps: &'static [u32],
}

/// Common maqamat as written in 24-EDO (one step = 50 cents).
pub const MAQAMAT: [Maqam; 8] = [
    Maqam {
        id: "rast",
        name: "Rast",
        steps: &[0, 4, 7, 10, 14, 18, 21],
    },
    Maqam {
        id: "bayati",
        name: "Bayati",
        steps: &[0, 3, 6, 10, 14, 16, 20],
    },
    Maqam {
        id: "hijaz",
        name: "Hijaz",
        steps: &[0, 2, 8, 10, 14, 16, 20],
    },
    Maqam {
        id: "saba",
        name: "Saba",
        steps: &[0, 3, 6, 8, 14, 16, 20],
    },
    Maqam {
        id: "kurd",
        name: "Kurd",
        steps: &[0, 2, 6, 10, 14, 16, 20],
    },
    Maqam {
        id: "nahawand",
        name: "Nahawand",
        steps: &[0, 4, 6, 10, 14, 16, 20],
    },
    Maqam {
        id: "ajam",
        name: "'Ajam",
        steps: &[0, 4, 8, 10, 14, 18, 22],
    },
    Maqam {
        id: "huzam",
        name: "Huzam",
        steps: &[0, 3, 7, 9, 15, 17, 21],
    },
];

/// A maqam as a seven-note scale tuning, its degrees in cents of 24-EDO.
pub fn maqam_tuning(m: &Maqam, root_hz: f64) -> Tuning {
    let steps: Vec<f64> = m.steps.iter().map(|s| *s as f64 * 50.0).collect();
    Tuning {
        name: format!("Maqam {}", m.name),
        kind: "scale".into(),
        divisions: steps.len() as f64,
        period_cents: 1200.0,
        root_hz,
        steps: Some(steps),
        intervals: None,
        kbm: None,
    }
}

fn ratio_cents(n: f64, d: f64) -> f64 {
    1200.0 * (n / d).log2()
}

const SEMITONES: [f64; 12] = [
    0.0, 100.0, 200.0, 300.0, 400.0, 500.0, 600.0, 700.0, 800.0, 900.0, 1000.0, 1100.0,
];

/// Twelve notes built from a chain of fifths (six up, five down), each placed
/// on the nearest semitone. This is how Pythagorean and meantone are made.
fn fifth_chain(fifth_cents: f64) -> Vec<f64> {
    let mut out = [f64::NAN; 12];
    for k in -5..=6 {
        let c = (((k as f64 * fifth_cents) % 1200.0) + 1200.0) % 1200.0;
        let idx = ((((c / 100.0) + 0.5).floor() as i32) % 12 + 12) % 12;
        out[idx as usize] = c;
    }
    out.iter()
        .enumerate()
        .map(|(i, c)| if c.is_finite() { *c } else { SEMITONES[i] })
        .collect()
}

/// 5-limit just intonation on C: every note a small whole-number ratio.
const JUST_RATIOS: [(f64, f64); 12] = [
    (1.0, 1.0),
    (16.0, 15.0),
    (9.0, 8.0),
    (6.0, 5.0),
    (5.0, 4.0),
    (4.0, 3.0),
    (45.0, 32.0),
    (3.0, 2.0),
    (8.0, 5.0),
    (5.0, 3.0),
    (9.0, 5.0),
    (15.0, 8.0),
];

const WERCKMEISTER_III: [f64; 12] = [
    0.0, 90.225, 192.18, 294.135, 390.225, 498.045, 588.27, 696.09, 792.18, 888.27, 996.09,
    1092.18,
];
const KIRNBERGER_III: [f64; 12] = [
    0.0, 90.225, 193.157, 294.135, 386.314, 498.045, 590.224, 696.578, 792.18, 889.735, 996.09,
    1090.225,
];
const VALLOTTI: [f64; 12] = [
    0.0, 94.135, 196.09, 298.045, 392.18, 501.955, 596.09, 698.045, 796.09, 894.135, 1000.0,
    1090.225,
];

/// A tuning system by id, as a scale or an equal division.
pub fn system_tuning(id: &str, root_hz: f64) -> Tuning {
    let scale = |name: &str, steps: Vec<f64>| -> Tuning {
        Tuning {
            name: name.into(),
            kind: "scale".into(),
            divisions: steps.len() as f64,
            period_cents: 1200.0,
            root_hz,
            steps: Some(steps),
            intervals: None,
            kbm: None,
        }
    };
    match id {
        "bp" => {
            let mut t = edotuning(13.0);
            t.name = "Bohlen–Pierce".into();
            t.period_cents = 1200.0 * 3f64.log2();
            t.root_hz = root_hz;
            t
        }
        "just" => scale(
            "Just (5-limit)",
            JUST_RATIOS.iter().map(|(n, d)| ratio_cents(*n, *d)).collect(),
        ),
        "pythagorean" => scale("Pythagorean", fifth_chain(ratio_cents(3.0, 2.0))),
        "meantone" => scale(
            "Meantone (1/4 comma)",
            fifth_chain((1200.0 * 5f64.log2()) / 4.0),
        ),
        "werckmeister" => scale("Werckmeister III", WERCKMEISTER_III.to_vec()),
        "kirnberger" => scale("Kirnberger III", KIRNBERGER_III.to_vec()),
        "vallotti" => scale("Vallotti", VALLOTTI.to_vec()),
        _ => {
            let mut t = edotuning(12.0);
            t.root_hz = root_hz;
            t
        }
    }
}

/// Parse one Scala pitch value. A ratio is a slash pair (5/4), a backslash
/// pair (5\4), or an integer (2); a decimal is cents.
pub fn parse_interval(line: &str) -> Result<f64, String> {
    let token = line.trim().split_whitespace().next().unwrap_or("");
    if token.is_empty() {
        return Err("empty interval".into());
    }
    if token.contains('/') {
        let mut parts = token.split('/');
        let a = parts.next().and_then(parse_float_prefix);
        let b = parts.next().and_then(parse_float_prefix);
        if let (Some(a), Some(b)) = (a, b) {
            if b > 0.0 {
                let v = 1200.0 * (a / b).log2();
                if v.is_finite() {
                    return Ok(v);
                }
            }
        }
        return Err(format!("not a ratio: {line}"));
    }
    if token.contains('\\') {
        let mut parts = token.split('\\');
        let a = parts.next().and_then(parse_float_prefix);
        let b = parts.next().and_then(parse_float_prefix);
        if let (Some(a), Some(b)) = (a, b) {
            if b > 0.0 {
                let v = (1200.0 * a) / b;
                if v.is_finite() {
                    return Ok(v);
                }
            }
        }
        return Err(format!("not a ratio: {line}"));
    }
    // A bare integer is a ratio (2 is 2/1), not two cents.
    let bare = token.strip_prefix('+').or_else(|| token.strip_prefix('-')).unwrap_or(token);
    if !bare.is_empty() && bare.bytes().all(|b| b.is_ascii_digit()) {
        if let Ok(ratio) = token.parse::<f64>() {
            if ratio > 0.0 {
                let v = 1200.0 * ratio.log2();
                if v.is_finite() {
                    return Ok(v);
                }
            }
        }
    }
    if let Ok(cents) = token.parse::<f64>() {
        if cents.is_finite() {
            return Ok(cents);
        }
    }
    Err(format!("not an interval: {line}"))
}

/// JavaScript `parseFloat`: the longest numeric prefix, or none.
fn parse_float_prefix(s: &str) -> Option<f64> {
    let s = s.trim_start();
    let bytes = s.as_bytes();
    let mut i = 0usize;
    if i < bytes.len() && (bytes[i] == b'+' || bytes[i] == b'-') {
        i += 1;
    }
    let mut end = i;
    let mut seen_digit = false;
    let mut seen_dot = false;
    let mut seen_exp = false;
    while i < bytes.len() {
        let c = bytes[i];
        if c.is_ascii_digit() {
            seen_digit = true;
            i += 1;
            end = i;
        } else if c == b'.' && !seen_dot && !seen_exp {
            seen_dot = true;
            i += 1;
            end = i;
        } else if (c == b'e' || c == b'E') && seen_digit && !seen_exp {
            let mut j = i + 1;
            if j < bytes.len() && (bytes[j] == b'+' || bytes[j] == b'-') {
                j += 1;
            }
            if j < bytes.len() && bytes[j].is_ascii_digit() {
                seen_exp = true;
                i = j + 1;
                end = i;
            } else {
                break;
            }
        } else {
            break;
        }
    }
    if !seen_digit {
        return None;
    }
    s[..end].parse::<f64>().ok().filter(|v| v.is_finite())
}

/// JavaScript `parseInt(s, 10)`: sign plus leading digits, stops on anything else.
fn parse_int_prefix(s: &str) -> Option<f64> {
    let s = s.trim_start();
    let bytes = s.as_bytes();
    let mut i = 0usize;
    let mut sign = 1.0f64;
    if i < bytes.len() && (bytes[i] == b'+' || bytes[i] == b'-') {
        if bytes[i] == b'-' {
            sign = -1.0;
        }
        i += 1;
    }
    let start = i;
    while i < bytes.len() && bytes[i].is_ascii_digit() {
        i += 1;
    }
    if i == start {
        return None;
    }
    s[start..i]
        .parse::<f64>()
        .ok()
        .map(|v| sign * v)
        .filter(|v| v.is_finite())
}

fn round_js(x: f64) -> f64 {
    if x >= 0.0 {
        (x + 0.5).floor()
    } else {
        -((-x + 0.5).floor())
    }
}

fn whole(value: Option<&Value>, fallback: i32, min: i32, max: i32) -> i32 {
    let Some(value) = value else {
        return fallback;
    };
    let number = match value {
        Value::Number(n) => n.as_f64(),
        Value::String(s) => s.trim().parse::<f64>().ok(),
        Value::Bool(b) => Some(if *b { 1.0 } else { 0.0 }),
        Value::Null => Some(0.0),
        _ => None,
    };
    match number.filter(|n| n.is_finite()) {
        Some(n) => round_js(n.clamp(min as f64, max as f64)) as i32,
        None => fallback,
    }
}

fn number_value(value: Option<&Value>) -> Option<f64> {
    let value = value?;
    let n = match value {
        Value::Number(n) => n.as_f64(),
        Value::String(s) => s.trim().parse::<f64>().ok(),
        Value::Bool(b) => Some(if *b { 1.0 } else { 0.0 }),
        Value::Null => Some(0.0),
        _ => None,
    };
    n.filter(|n| n.is_finite())
}

/// Validate a mapping loaded from a tuning bank or a project.
pub fn normalise_kbm(kbm: &Kbm) -> Kbm {
    let size = kbm.size.clamp(1, 128);
    let first = kbm.first.clamp(0, 127);
    let last = kbm.last.clamp(first, 127);
    let middle = kbm.middle.clamp(0, 127);
    let ref_note = kbm.ref_note.clamp(-1, 127);
    let ref_hz = if kbm.ref_hz.is_finite() {
        kbm.ref_hz.clamp(0.0, 20000.0)
    } else {
        0.0
    };
    let octave = kbm.octave.clamp(1, 1024);
    let map: Vec<i32> = (0..size)
        .map(|i| match kbm.map.get(i as usize) {
            Some(v) if *v >= -1 => *v,
            _ => -1,
        })
        .collect();
    let name = if kbm.name.trim().is_empty() {
        "keyboard map".into()
    } else {
        kbm.name.clone()
    };
    Kbm {
        name,
        size,
        first,
        last,
        middle,
        ref_note,
        ref_hz,
        octave,
        map,
    }
}

fn normalise_kbm_value(raw: &Value) -> Option<Kbm> {
    if !raw.is_object() {
        return None;
    }
    let size = whole(raw.get("size"), 12, 1, 128);
    let first = whole(raw.get("first"), 0, 0, 127);
    let last = whole(raw.get("last"), 127, first, 127);
    let middle = whole(raw.get("middle"), 60, 0, 127);
    let ref_note = whole(raw.get("refNote"), -1, -1, 127);
    let ref_hz = number_value(raw.get("refHz"))
        .map(|v| v.clamp(0.0, 20000.0))
        .unwrap_or(0.0);
    let octave = whole(raw.get("octave"), size, 1, 1024);
    let src_map = raw.get("map").and_then(|v| v.as_array());
    let map: Vec<i32> = (0..size)
        .map(|i| {
            src_map
                .and_then(|a| a.get(i as usize))
                .and_then(|v| v.as_f64())
                .filter(|v| v.is_finite() && v.fract() == 0.0 && *v >= -1.0)
                .map(|v| v as i32)
                .unwrap_or(-1)
        })
        .collect();
    let name = raw
        .get("name")
        .and_then(|v| v.as_str())
        .filter(|s| !s.trim().is_empty())
        .unwrap_or("keyboard map")
        .to_string();
    Some(Kbm {
        name,
        size,
        first,
        last,
        middle,
        ref_note,
        ref_hz,
        octave,
        map,
    })
}

/// Validate a tuning read from the bank or an editor draft. `None` discards it.
pub fn normalise_tuning_typed(raw: &Tuning) -> Option<Tuning> {
    let kind = if raw.kind == "scale" { "scale" } else { "edo" };
    let name = {
        let n = raw.name.trim();
        if n.is_empty() {
            "Untitled tuning".to_string()
        } else {
            n.to_string()
        }
    };
    let period = raw.period_cents;
    if !period.is_finite() || period <= 0.0 || period > 100000.0 {
        return None;
    }
    let root = raw.root_hz;
    if !root.is_finite() || root <= 0.0 || root > 20000.0 {
        return None;
    }
    let (steps, intervals, divisions) = if kind == "scale" {
        let source_intervals = raw.intervals.clone().unwrap_or_default();
        let mut rows: Vec<(f64, Option<String>)> = raw
            .steps
            .as_deref()
            .unwrap_or(&[])
            .iter()
            .enumerate()
            .filter_map(|(i, value)| {
                if !value.is_finite() || *value < 0.0 || *value >= period {
                    return None;
                }
                let spelling = source_intervals.get(i).cloned().flatten();
                Some((*value, spelling))
            })
            .collect();
        if !rows.iter().any(|(c, _)| c.abs() < 1e-9) {
            rows.push((0.0, None));
        }
        rows.sort_by(|a, b| a.0.partial_cmp(&b.0).unwrap_or(Ordering::Equal));
        rows.truncate(1024);
        let steps: Vec<f64> = rows.iter().map(|(c, _)| *c).collect();
        let intervals: Vec<Option<String>> = rows.iter().map(|(_, s)| s.clone()).collect();
        (Some(steps.clone()), Some(intervals), steps.len() as f64)
    } else {
        let d = match raw.divisions {
            v if v.is_finite() && v != 0.0 => round_js(v),
            _ => 12.0,
        };
        (None, None, d.clamp(1.0, MAX_EDO as f64))
    };
    let kbm = raw.kbm.as_ref().map(normalise_kbm);
    Some(Tuning {
        name,
        kind: kind.into(),
        divisions,
        period_cents: period,
        root_hz: root,
        steps,
        intervals,
        kbm,
    })
}

/// Validate a tuning JSON value, matching the web bank validator.
#[cfg(test)]
pub fn normalise_tuning(raw: &Value) -> Option<Tuning> {
    if !raw.is_object() {
        return None;
    }
    let kind = if raw.get("type").and_then(|v| v.as_str()) == Some("scale") {
        "scale"
    } else {
        "edo"
    };
    let name = raw
        .get("name")
        .and_then(|v| v.as_str())
        .filter(|s| !s.trim().is_empty())
        .unwrap_or("Untitled tuning")
        .to_string();
    let period = number_value(raw.get("periodCents"))?;
    if period <= 0.0 || period > 100000.0 {
        return None;
    }
    let root = number_value(raw.get("rootHz"))?;
    if root <= 0.0 || root > 20000.0 {
        return None;
    }
    let steps_raw = raw.get("steps").and_then(|v| v.as_array());
    let intervals_raw = raw.get("intervals").and_then(|v| v.as_array());
    let steps: Option<Vec<f64>> = if kind == "scale" {
        Some(
            steps_raw
                .map(|a| {
                    a.iter()
                        .filter_map(|v| v.as_f64())
                        .filter(|v| v.is_finite())
                        .collect()
                })
                .unwrap_or_default(),
        )
    } else {
        None
    };
    let intervals: Option<Vec<Option<String>>> = if kind == "scale" {
        Some(
            steps
                .as_ref()
                .map(|s| {
                    (0..s.len())
                        .map(|i| {
                            intervals_raw
                                .and_then(|a| a.get(i))
                                .and_then(|v| v.as_str())
                                .map(|s| s.to_string())
                        })
                        .collect()
                })
                .unwrap_or_default(),
        )
    } else {
        None
    };
    let kbm = raw
        .get("kbm")
        .filter(|v| !v.is_null())
        .and_then(normalise_kbm_value);
    let divisions_raw = number_value(raw.get("divisions"));
    let divisions = if kind == "scale" {
        steps.as_ref().map(|s| s.len() as f64).unwrap_or(1.0)
    } else {
        match divisions_raw {
            Some(d) if d != 0.0 => d,
            _ => 12.0,
        }
    };
    normalise_tuning_typed(&Tuning {
        name,
        kind: kind.into(),
        divisions,
        period_cents: period,
        root_hz: root,
        steps,
        intervals,
        kbm,
    })
}

/// Parse a Scala `.scl` file into a Tuning. Scala omits the implicit 1/1 root
/// and makes the last pitch the period, while Tuning stores the root in
/// `steps` and keeps the period separate. Fold the file's form here.
pub fn parse_scl(text: &str, filename: &str) -> Result<Tuning, String> {
    let raw: Vec<&str> = text
        .split('\n')
        .map(|line| line.strip_suffix('\r').unwrap_or(line))
        .collect();
    let content = |line: &str| -> String { line.split('!').next().unwrap_or("").trim().to_string() };
    let mut at = 0usize;
    while at < raw.len() && raw[at].trim().starts_with('!') {
        at += 1;
    }
    if at >= raw.len() {
        return Err("Not a Scala file: too short".into());
    }
    // The Scala description may legally be empty. Keep the first non-comment
    // line even when it is blank, rather than treating the count as its title.
    let description = content(raw[at]);
    at += 1;
    while at < raw.len() && (content(raw[at]).is_empty() || raw[at].trim().starts_with('!')) {
        at += 1;
    }
    if at >= raw.len() {
        return Err("Scala file has no note count".into());
    }
    let count_line = content(raw[at]);
    if count_line.is_empty() || !count_line.bytes().all(|b| b.is_ascii_digit()) {
        return Err("Scala file has no note count".into());
    }
    let count: usize = count_line
        .parse()
        .map_err(|_| "Scala file has no note count".to_string())?;
    at += 1;
    let mut values: Vec<f64> = Vec::new();
    let mut spellings: Vec<String> = Vec::new();
    for i in 0..count {
        while at < raw.len() && (content(raw[at]).is_empty() || raw[at].trim().starts_with('!')) {
            at += 1;
        }
        if at >= raw.len() {
            return Err(format!("Scala file says {count} notes but has {i}"));
        }
        let spelling = content(raw[at]);
        values.push(parse_interval(&spelling)?);
        spellings.push(spelling);
        at += 1;
    }
    let name = if description.is_empty() {
        filename.to_string()
    } else {
        description
    };
    // A zero-note file is just the implicit 1/1; keep it usable as a one-note
    // scale rather than rejecting a legal Scala file.
    if values.is_empty() {
        return Ok(Tuning {
            name,
            kind: "scale".into(),
            divisions: 1.0,
            period_cents: 1200.0,
            root_hz: C0_HZ,
            steps: Some(vec![0.0]),
            intervals: Some(vec![None]),
            kbm: None,
        });
    }
    let period = *values.last().unwrap();
    if !period.is_finite() || period <= 0.0 {
        return Err("Scala period is not positive".into());
    }
    let mut rows: Vec<(f64, Option<String>)> = Vec::with_capacity(values.len());
    rows.push((0.0, None));
    for i in 0..values.len() - 1 {
        rows.push((values[i], Some(spellings[i].clone())));
    }
    if rows
        .iter()
        .any(|(c, _)| !c.is_finite() || *c < 0.0 || *c >= period)
    {
        return Err("Scala scale has a step outside its period".into());
    }
    rows.sort_by(|a, b| a.0.partial_cmp(&b.0).unwrap_or(Ordering::Equal));
    let steps: Vec<f64> = rows.iter().map(|(c, _)| *c).collect();
    let intervals: Vec<Option<String>> = rows.iter().map(|(_, s)| s.clone()).collect();
    Ok(Tuning {
        name,
        kind: "scale".into(),
        divisions: steps.len() as f64,
        period_cents: period,
        root_hz: C0_HZ,
        steps: Some(steps),
        intervals: Some(intervals),
        kbm: None,
    })
}

/// A cents value with a decimal point, as the `.scl` format requires.
fn scl_cents(cents: f64) -> String {
    let mut text = format!("{cents:.5}");
    while text.ends_with('0') {
        text.pop();
    }
    if text.ends_with('.') {
        text.pop();
    }
    if !text.contains('.') {
        text.push_str(".0");
    }
    text
}

/// Keep an authored ratio spelling only while it still means this degree.
fn scl_pitch(cents: f64, raw: Option<&String>) -> String {
    if let Some(raw) = raw {
        let mut cleaned = String::new();
        let mut replaced = false;
        for c in raw.chars() {
            if matches!(c, '\r' | '\n' | '!') {
                if !replaced {
                    cleaned.push(' ');
                    replaced = true;
                }
            } else {
                cleaned.push(c);
                replaced = false;
            }
        }
        let spelling = cleaned.trim();
        if !spelling.is_empty() {
            if let Ok(v) = parse_interval(spelling) {
                if (v - cents).abs() <= 1e-4 {
                    return spelling.to_string();
                }
            }
        }
    }
    scl_cents(cents)
}

fn clean_description(name: &str, fallback: &str) -> String {
    let mut out = String::new();
    let mut replaced = false;
    for c in name.chars() {
        if matches!(c, '\r' | '\n' | '!') {
            if !replaced {
                out.push(' ');
                replaced = true;
            }
        } else {
            out.push(c);
            replaced = false;
        }
    }
    let collapsed = out.split_whitespace().collect::<Vec<_>>().join(" ");
    if collapsed.is_empty() {
        fallback.to_string()
    } else {
        collapsed
    }
}

/// Serialize a tuning as a Scala `.scl` file. Scala's count includes the
/// period but omits the implicit root; the period is written as the last pitch
/// so the file reopens unchanged here.
pub fn scl_text(t: &Tuning) -> Result<String, String> {
    let description = clean_description(&t.name, "Daruma tuning");
    if !t.period_cents.is_finite() || t.period_cents <= 0.0 {
        return Err("The period must be positive".into());
    }
    let mut values: Vec<f64>;
    let mut written: Vec<String>;
    if t.kind == "edo" {
        let count = if t.divisions.is_finite() && t.divisions >= 1.0 {
            t.divisions.trunc() as usize
        } else {
            0
        };
        values = (0..count)
            .map(|i| ((i + 1) as f64 * t.period_cents) / t.divisions)
            .collect();
        written = values.iter().map(|v| scl_cents(*v)).collect();
    } else {
        let mut rows: Vec<(f64, Option<String>)> = t
            .steps
            .as_deref()
            .unwrap_or(&[])
            .iter()
            .enumerate()
            .map(|(i, cents)| {
                let spelling = t
                    .intervals
                    .as_ref()
                    .and_then(|iv| iv.get(i))
                    .cloned()
                    .flatten();
                (*cents, spelling)
            })
            .collect();
        if rows.is_empty() {
            rows.push((0.0, None));
        }
        if !rows.iter().any(|(c, _)| c.abs() < 1e-9) {
            rows.push((0.0, None));
        }
        if rows.iter().any(|(c, _)| !c.is_finite()) {
            return Err("A scale step is not a finite number".into());
        }
        // Pair each spelling with its cents before sorting, so ratios stay
        // attached to their own degree.
        rows.sort_by(|a, b| a.0.partial_cmp(&b.0).unwrap_or(Ordering::Equal));
        if rows[0].0 < -1e-9 || rows.iter().any(|(c, _)| *c >= t.period_cents) {
            return Err("A scale step is outside the period".into());
        }
        values = rows.iter().skip(1).map(|(c, _)| *c).collect();
        written = rows
            .iter()
            .skip(1)
            .map(|(c, s)| scl_pitch(*c, s.as_ref()))
            .collect();
        values.push(t.period_cents);
        written.push(scl_cents(t.period_cents));
    }
    if values.is_empty() {
        values.push(t.period_cents);
    }
    if written.len() != values.len() {
        written = values.iter().map(|v| scl_cents(*v)).collect();
    }
    let mut out = format!("! {description}\n{description}\n{}\n", values.len());
    for w in written {
        out.push_str(&w);
        out.push('\n');
    }
    Ok(out)
}

/// Parse a Scala `.kbm` keyboard map. The file's first seven non-comment
/// lines are the header, followed by one entry per map slot.
pub fn parse_kbm(text: &str, filename: &str) -> Result<Kbm, String> {
    let mut body: Vec<String> = Vec::new();
    for line in text.split('\n') {
        let line = line.strip_suffix('\r').unwrap_or(line);
        let clean = line.split('!').next().unwrap_or("").trim();
        if !clean.is_empty() {
            body.push(clean.to_string());
        }
    }
    if body.len() < 7 {
        return Err("Not a Scala keyboard mapping: too short".into());
    }
    let int = |i: usize, fallback: i32| -> i32 {
        body.get(i)
            .and_then(|s| parse_int_prefix(s))
            .map(|v| round_js(v.clamp(-1e9, 1e9)) as i32)
            .unwrap_or(fallback)
    };
    let size = int(0, 12).clamp(1, 128);
    let first = int(1, 0).clamp(0, 127);
    let last_raw = int(2, 127).clamp(0, 127);
    let middle = int(3, 60).clamp(0, 127);
    let ref_note = int(4, -1).clamp(-1, 127);
    let hz_text = body[5].replace(',', ".");
    let ref_hz = parse_float_prefix(&hz_text)
        .filter(|v| *v > 0.0)
        .unwrap_or(0.0);
    let octave = int(6, size).clamp(1, 1024);
    let mut map: Vec<i32> = Vec::new();
    for i in 0..size as usize {
        let Some(line) = body.get(7 + i) else {
            break;
        };
        let v = parse_int_prefix(line)
            .map(|v| round_js(v.clamp(-1e9, 1e9)) as i32)
            .unwrap_or(-1);
        map.push(v);
    }
    // A file with no entries is the plain "each key in order" mapping.
    if map.is_empty() {
        map = (0..size).collect();
    }
    Ok(Kbm {
        name: filename.to_string(),
        size,
        first,
        last: if last_raw >= first { last_raw } else { 127 },
        middle,
        ref_note,
        ref_hz,
        octave,
        map,
    })
}

/// Serialize a keyboard mapping as a Scala `.kbm` file. Every slot is written,
/// with an unmapped key as `x`, so a reader never has to infer a short row.
pub fn kbm_text(k: &Kbm) -> String {
    let name = clean_description(&k.name, "Daruma keyboard map");
    let mut lines: Vec<String> = vec![
        format!("! {name}"),
        k.size.to_string(),
        k.first.to_string(),
        k.last.to_string(),
        k.middle.to_string(),
        k.ref_note.to_string(),
        format!("{}", k.ref_hz),
        k.octave.to_string(),
    ];
    for i in 0..k.size.max(0) {
        let degree = k.map.get(i as usize).copied().unwrap_or(-1);
        lines.push(if degree < 0 {
            "x".into()
        } else {
            degree.to_string()
        });
    }
    let mut out = lines.join("\n");
    out.push('\n');
    out
}

pub fn kbm_summary(k: &Kbm) -> String {
    let reference = if k.ref_hz > 0.0 && k.ref_note >= 0 {
        format!("{:.2} Hz on key {}", k.ref_hz, k.ref_note)
    } else {
        "scale root".to_string()
    };
    format!("{} · {}-key map · {}", k.name, k.size, reference)
}

/// Resize a map from its text form without losing authored entries. Missing
/// or invalid tokens keep the old slot, then fall back to the key's index.
pub fn resize_kbm_map(text: &str, size: f64, previous: &[i32]) -> Vec<i32> {
    let count = if size.is_finite() {
        round_js(size).clamp(1.0, 128.0) as usize
    } else {
        12
    };
    let trimmed = text.trim();
    let tokens: Vec<&str> = if trimmed.is_empty() {
        Vec::new()
    } else {
        trimmed
            .split(|c: char| c.is_whitespace() || c == ',')
            .filter(|s| !s.is_empty())
            .collect()
    };
    (0..count)
        .map(|i| {
            if tokens.is_empty() {
                return i as i32;
            }
            let Some(token) = tokens.get(i) else {
                return previous.get(i).copied().unwrap_or(i as i32);
            };
            if token.eq_ignore_ascii_case("x") {
                return -1;
            }
            if let Ok(v) = token.parse::<f64>() {
                if v.is_finite() && v.fract() == 0.0 && v >= -1.0 {
                    return v as i32;
                }
            }
            previous.get(i).copied().unwrap_or(i as i32)
        })
        .collect()
}

/// A blank but playable equal division, used when a scale type is switched.
pub fn equal_steps(divisions: f64, period_cents: f64) -> Vec<f64> {
    let count = divisions.max(0.0).trunc() as usize;
    (0..count)
        .map(|i| (i as f64 * period_cents) / divisions)
        .collect()
}

/// A fresh keyboard map for the editor's "Use a .kbm map" toggle.
pub fn default_kbm(size: f64, name: &str) -> Kbm {
    let round = if size.is_finite() { round_js(size) } else { 0.0 };
    let n = (if round == 0.0 { 12.0 } else { round }).clamp(1.0, 128.0) as i32;
    let base = if name.is_empty() { "Daruma" } else { name };
    Kbm {
        name: format!("{base} keyboard"),
        size: n,
        first: 0,
        last: 127,
        middle: 60,
        ref_note: -1,
        ref_hz: 0.0,
        octave: n,
        map: (0..n).collect(),
    }
}

/// Without a map: MIDI C-1 (key 0) sits near the tuning root and each key sits
/// as far above it as an equal twelve-tone key would.
fn default_degree(t: &Tuning, note: i32) -> f64 {
    let per_octave = t.degrees_per_period() * (1200.0 / t.period_cents.max(1e-6));
    round_js(((note - 12) as f64 * per_octave) / 12.0).max(0.0)
}

/// Degree a MIDI key plays, or `None` when that key is unmapped.
pub fn note_to_degree(t: &Tuning, note: i32) -> Option<f64> {
    let Some(k) = t.kbm.as_ref() else {
        return Some(default_degree(t, note));
    };
    if note < k.first || note > k.last {
        return None;
    }
    let rel = note - k.middle;
    let size = k.size.max(1);
    let rep = (rel as f64 / size as f64).floor();
    let i = rel - (rep as i32) * size;
    let d = *k.map.get(i.max(0) as usize)?;
    if d < 0 {
        return None;
    }
    // A map is written relative to its middle key, so that key lands where an
    // unmapped keyboard would have put it, or the whole scale changes octave.
    Some(default_degree(t, k.middle) + d as f64 + rep * k.octave as f64)
}

/// Attach a map, moving the root so its reference key sounds at its frequency.
pub fn with_kbm(t: &Tuning, kbm: &Kbm) -> Tuning {
    let mut next = t.clone();
    next.kbm = Some(kbm.clone());
    if kbm.ref_hz > 0.0 && kbm.ref_note >= 0 {
        if let Some(deg) = note_to_degree(&next, kbm.ref_note) {
            if deg.is_finite() {
                next.root_hz = kbm.ref_hz / 2f64.powf(cents_of(&next, deg) / 1200.0);
            }
        }
    }
    next
}

/// One tuning on the user's shelf, kept outside any one song.
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase", default)]
pub struct SavedTuning {
    pub id: String,
    pub tuning: Tuning,
    pub saved_at: u64,
}

impl Default for SavedTuning {
    fn default() -> SavedTuning {
        SavedTuning {
            id: String::new(),
            tuning: Tuning::default(),
            saved_at: 0,
        }
    }
}

/// Clean a bank loaded from settings: skip corrupt entries, keep the last 200.
pub fn normalise_bank(entries: Vec<SavedTuning>) -> Vec<SavedTuning> {
    let mut out: Vec<SavedTuning> = Vec::new();
    for entry in entries {
        let Some(tuning) = normalise_tuning_typed(&entry.tuning) else {
            continue;
        };
        let id = if entry.id.is_empty() {
            format!("t{}", out.len())
        } else {
            entry.id
        };
        out.push(SavedTuning {
            id,
            tuning,
            saved_at: entry.saved_at,
        });
    }
    if out.len() > BANK_LIMIT {
        out = out.split_off(out.len() - BANK_LIMIT);
    }
    out
}

fn now_ms() -> u64 {
    SystemTime::now()
        .duration_since(UNIX_EPOCH)
        .map(|d| d.as_millis() as u64)
        .unwrap_or(0)
}

fn new_bank_id() -> String {
    static NEXT: AtomicU64 = AtomicU64::new(1);
    let n = NEXT.fetch_add(1, AtomicOrdering::Relaxed);
    format!("t{:x}{:x}", now_ms(), n)
}

/// Put a tuning on the shelf. A tuning with the same name (ignoring case)
/// replaces the earlier one and keeps its id; otherwise this appends a record.
pub fn save_tuning_to_bank(bank: &mut Vec<SavedTuning>, tuning: &Tuning) -> Option<SavedTuning> {
    let clean = normalise_tuning_typed(tuning)?;
    let same = bank
        .iter()
        .position(|entry| entry.tuning.name.to_lowercase() == clean.name.to_lowercase());
    let saved = SavedTuning {
        id: same
            .map(|i| bank[i].id.clone())
            .filter(|id| !id.is_empty())
            .unwrap_or_else(new_bank_id),
        tuning: clean,
        saved_at: now_ms(),
    };
    if let Some(i) = same {
        bank[i] = saved.clone();
    } else {
        bank.push(saved.clone());
    }
    if bank.len() > BANK_LIMIT {
        bank.drain(0..bank.len() - BANK_LIMIT);
    }
    Some(saved)
}

/// Remove one tuning by id. Returns false when no entry had that id.
pub fn delete_saved_tuning(bank: &mut Vec<SavedTuning>, id: &str) -> bool {
    let before = bank.len();
    bank.retain(|entry| entry.id != id);
    bank.len() != before
}

/// File-name stem for exported Scala files, matching the web app's `slug`.
pub fn tuning_slug(name: &str) -> String {
    let mut out = String::new();
    let mut gap = false;
    for c in name.to_lowercase().chars() {
        if c.is_ascii_alphanumeric() {
            if gap && !out.is_empty() {
                out.push('-');
            }
            gap = false;
            out.push(c);
        } else {
            gap = true;
        }
    }
    if out.is_empty() {
        "tuning".into()
    } else {
        out
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn close(a: f64, b: f64, epsilon: f64) -> bool {
        (a - b).abs() <= epsilon
    }

    #[test]
    fn scala_files_fold_the_root_and_period() {
        let twelve = [
            "! 12-EDO",
            "12-EDO",
            "12",
            "100.0",
            "200.0",
            "300.0",
            "400.0",
            "500.0",
            "600.0",
            "700.0",
            "800.0",
            "900.0",
            "1000.0",
            "1100.0",
            "2/1",
        ]
        .join("\n");
        let parsed = parse_scl(&twelve, "twelve.scl").unwrap();
        assert_eq!(parsed.divisions, 12.0);
        assert_eq!(parsed.steps.as_ref().unwrap()[0], 0.0);
        assert!((parsed.period_cents - 1200.0).abs() < 1e-9);
        assert!(close(cents_of(&parsed, 11.0), 1100.0, 1e-6));
        assert!(close(cents_of(&parsed, 12.0), 1200.0, 1e-6));
        assert_eq!(parsed.name, "12-EDO");

        let blank = [
            "",
            "12",
            "100.0",
            "200.0",
            "300.0",
            "400.0",
            "500.0",
            "600.0",
            "700.0",
            "800.0",
            "900.0",
            "1000.0",
            "1100.0",
            "2/1",
        ]
        .join("\n");
        let blank = parse_scl(&blank, "blank.scl").unwrap();
        assert_eq!(blank.divisions, 12.0);
        assert_eq!(blank.name, "blank.scl");

        let zero = parse_scl("Silence\n0", "silence.scl").unwrap();
        assert_eq!(zero.divisions, 1.0);
        assert_eq!(zero.steps.as_ref().unwrap()[0], 0.0);
        assert_eq!(zero.name, "Silence");
    }

    #[test]
    fn scl_round_trips_edo_and_non_octave_periods() {
        let exported = scl_text(&edotuning(12.0)).unwrap();
        let reopened = parse_scl(&exported, "exported.scl").unwrap();
        assert_eq!(reopened.divisions, 12.0);
        assert!(close(reopened.period_cents, 1200.0, 1e-6));
        for (i, step) in reopened.steps.as_ref().unwrap().iter().enumerate() {
            assert!(close(*step, i as f64 * 100.0, 1e-4));
        }
        assert!(close(hz_of(&reopened, 12.0), hz_of(&edotuning(12.0), 12.0), 1e-6));

        let mut bp = edotuning(13.0);
        bp.name = "Bohlen–Pierce".into();
        bp.period_cents = 1200.0 * 3f64.log2();
        let back = parse_scl(&scl_text(&bp).unwrap(), "bp.scl").unwrap();
        assert!(close(back.period_cents, bp.period_cents, 1e-5));
        assert_eq!(back.divisions, 13.0);
        assert_eq!(back.steps.as_ref().unwrap().len(), 13);
    }

    #[test]
    fn scl_preserves_authored_ratios() {
        let just = parse_scl("Just\n3\n5/4\n3/2\n2/1", "just.scl").unwrap();
        let steps = just.steps.as_ref().unwrap();
        assert_eq!(steps.len(), 3);
        assert!(close(steps[1], 386.3137138648348, 1e-6));
        assert!(close(just.period_cents, 1200.0, 1e-9));
        assert!(close(cents_of(&just, 3.0), 1200.0, 1e-9));
        let intervals = just.intervals.as_ref().unwrap();
        assert_eq!(intervals[1].as_deref(), Some("5/4"));
        assert_eq!(intervals[2].as_deref(), Some("3/2"));

        let authored = Tuning {
            name: "Just major".into(),
            kind: "scale".into(),
            divisions: 3.0,
            period_cents: 1200.0,
            root_hz: C0_HZ,
            steps: Some(vec![0.0, 386.3137138648348, 701.9550008653874]),
            intervals: Some(vec![None, Some("5/4".into()), Some("3/2".into())]),
            kbm: None,
        };
        let text = scl_text(&authored).unwrap();
        assert!(text.contains("5/4") && text.contains("3/2"));
        let again = parse_scl(&text, "authored.scl").unwrap();
        assert_eq!(again.intervals.as_ref().unwrap()[1].as_deref(), Some("5/4"));

        let unsorted = Tuning {
            steps: Some(vec![701.9550008653874, 0.0, 386.3137138648348]),
            intervals: Some(vec![Some("3/2".into()), None, Some("5/4".into())]),
            ..authored.clone()
        };
        let unsorted_text = scl_text(&unsorted).unwrap();
        assert!(unsorted_text.contains("5/4") && unsorted_text.contains("3/2"));
        assert!(scl_text(&Tuning {
            steps: Some(vec![0.0, f64::NAN]),
            ..authored
        })
        .is_err());
    }

    #[test]
    fn interval_parser_reads_ratios_ratios_with_backslash_and_cents() {
        assert!(close(parse_interval("3").unwrap(), 1200.0 * 3f64.log2(), 1e-9));
        assert!(close(parse_interval("100.0").unwrap(), 100.0, 1e-9));
        assert!(close(parse_interval("5/4").unwrap(), 386.3137138648348, 1e-9));
        assert!(close(parse_interval("5\\4").unwrap(), 1500.0, 1e-9));
        assert_eq!(parse_interval("   ").unwrap_err(), "empty interval");
        assert!(parse_interval("5/").unwrap_err().starts_with("not a ratio"));
        assert!(parse_interval("abc").unwrap_err().starts_with("not an interval"));
    }

    #[test]
    fn tuning_systems_have_the_web_values() {
        let bp = system_tuning("bp", C0_HZ);
        assert_eq!(bp.name, "Bohlen–Pierce");
        assert_eq!(bp.divisions, 13.0);
        assert!(close(bp.period_cents, 1200.0 * 3f64.log2(), 1e-9));
        assert_eq!(TUNING_SYSTEMS.len(), 7);

        let just = system_tuning("just", C0_HZ);
        assert_eq!(just.name, "Just (5-limit)");
        assert_eq!(just.divisions, 12.0);
        let just_steps = just.steps.as_ref().unwrap();
        assert_eq!(just_steps[0], 0.0);
        assert!(close(just_steps[4], 386.3137138648348, 1e-6));
        assert!(close(just_steps[7], 701.9550008653874, 1e-6));

        let pyth = system_tuning("pythagorean", C0_HZ).steps.unwrap();
        assert!(close(pyth[7], 701.9550008653874, 1e-6));
        assert!(close(pyth[1], 90.225, 1e-3));
        let meantone = system_tuning("meantone", C0_HZ).steps.unwrap();
        assert!(close(meantone[4], 386.3137138648348, 1e-6));

        assert_eq!(
            system_tuning("werckmeister", C0_HZ).name,
            "Werckmeister III"
        );
        assert_eq!(system_tuning("kirnberger", C0_HZ).name, "Kirnberger III");
        assert_eq!(system_tuning("vallotti", C0_HZ).name, "Vallotti");
        assert_eq!(system_tuning("unknown", 440.0).name, "12-EDO");
        assert_eq!(system_tuning("unknown", 440.0).root_hz, 440.0);
    }

    #[test]
    fn maqamat_are_seven_note_scales_in_quarter_tone_steps() {
        assert_eq!(MAQAMAT.len(), 8);
        let rast = maqam_tuning(&MAQAMAT[0], C0_HZ);
        assert_eq!(rast.name, "Maqam Rast");
        assert_eq!(rast.kind, "scale");
        assert_eq!(rast.divisions, 7.0);
        assert_eq!(
            rast.steps.as_ref().unwrap(),
            &vec![0.0, 200.0, 350.0, 500.0, 700.0, 900.0, 1050.0]
        );
        assert_eq!(MAQAMAT[6].name, "'Ajam");
        assert_eq!(
            maqam_tuning(&MAQAMAT[6], 440.0).steps.unwrap()[6],
            1100.0
        );
    }

    #[test]
    fn kbm_parses_serializes_and_retunes_the_root() {
        let kbm = parse_kbm(
            "! test\n3\n0\n127\n60\n69\n440.0\n3\n0\n1\nx",
            "test.kbm",
        )
        .unwrap();
        assert_eq!(kbm.map, vec![0, 1, -1]);
        assert_eq!(kbm.size, 3);
        assert_eq!(kbm.ref_note, 69);
        assert!(close(kbm.ref_hz, 440.0, 1e-9));
        assert_eq!(kbm.name, "test.kbm");
        let back = parse_kbm(&kbm_text(&kbm), "again.kbm").unwrap();
        assert_eq!(back.size, 3);
        assert_eq!(back.map, vec![0, 1, -1]);
        assert_eq!(back.ref_note, 69);
        assert!(close(back.ref_hz, 440.0, 1e-9));

        let short = parse_kbm("! short\n2\n0\n127\n60\n-1\n0\n2\n0", "short.kbm").unwrap();
        assert_eq!(short.map, vec![0]);
        let again = parse_kbm(&kbm_text(&short), "short-again.kbm").unwrap();
        assert_eq!(again.map, vec![0, -1]);

        let normal = normalise_kbm(&Kbm {
            size: 2,
            map: vec![0, 1],
            ..Kbm::default()
        });
        assert_eq!(normal.ref_note, -1);
        let zero = normalise_kbm(&Kbm {
            size: 2,
            first: 0,
            last: 0,
            middle: 0,
            map: vec![0, 1],
            ..Kbm::default()
        });
        assert_eq!(zero.last, 0);
        assert_eq!(zero.middle, 0);
        assert_eq!(
            resize_kbm_map("0 2 1 x 4", 6.0, &[0, 1, 2, 3, 4]),
            vec![0, 2, 1, -1, 4, 5]
        );
        assert_eq!(
            resize_kbm_map("0 2 1 x 4", 3.0, &[0, 1, 2, 3, 4]),
            vec![0, 2, 1]
        );
        assert_eq!(resize_kbm_map("", 3.0, &[]), vec![0, 1, 2]);

        let mapped = with_kbm(&edotuning(12.0), &kbm);
        assert!(close(hz_of(&mapped, 57.0), 440.0, 1e-5));
        assert_eq!(note_to_degree(&mapped, 62), None);
        assert_eq!(note_to_degree(&mapped, 10), Some(-2.0));
        assert_eq!(note_to_degree(&mapped, 60), Some(48.0));
        assert_eq!(note_to_degree(&mapped, 61), Some(49.0));
        assert_eq!(note_to_degree(&mapped, 69), Some(57.0));
        let limited = parse_kbm("! limits\n2\n60\n70\n60\n-1\n0\n2\n0\n1", "limits.kbm").unwrap();
        let limited = with_kbm(&edotuning(12.0), &limited);
        assert_eq!(note_to_degree(&limited, 59), None);
        assert_eq!(note_to_degree(&limited, 71), None);
        // Reference key + Hz retunes a scale's root through its own steps.
        let scale = Tuning {
            name: "Major".into(),
            kind: "scale".into(),
            divisions: 3.0,
            steps: Some(vec![0.0, 400.0, 700.0]),
            ..Tuning::default()
        };
        let retuned = with_kbm(&scale, &kbm);
        assert_eq!(note_to_degree(&retuned, 69), Some(21.0));
        assert!(close(hz_of(&retuned, 21.0), 440.0, 1e-5));
    }

    #[test]
    fn bank_validates_normalises_and_keeps_names_unique() {
        let stored = normalise_tuning(&json!({
            "name": "Stored scale",
            "type": "scale",
            "divisions": 3,
            "periodCents": 1200,
            "rootHz": C0_HZ,
            "steps": [0, 300, 700],
            "kbm": null
        }))
        .unwrap();
        assert_eq!(stored.steps.as_ref().unwrap(), &vec![0.0, 300.0, 700.0]);
        assert!(normalise_tuning(&json!({
            "name": "Stored scale", "type": "scale", "periodCents": 1200,
            "rootHz": 0, "steps": [0, 300, 700]
        }))
        .is_none());
        let missing_root = normalise_tuning(&json!({
            "type": "scale", "periodCents": 1200, "rootHz": C0_HZ, "steps": [300, 700]
        }))
        .unwrap();
        assert_eq!(missing_root.steps.as_ref().unwrap()[0], 0.0);
        let clamped = normalise_tuning(&json!({
            "name": "Too many", "type": "edo", "divisions": 999,
            "periodCents": 1200, "rootHz": C0_HZ
        }))
        .unwrap();
        assert_eq!(clamped.divisions, MAX_EDO as f64);

        let mut bank: Vec<SavedTuning> = Vec::new();
        assert!(save_tuning_to_bank(&mut bank, &stored).is_some());
        let id = bank[0].id.clone();
        let mut renamed = stored.clone();
        renamed.name = "stored scale".into();
        let saved = save_tuning_to_bank(&mut bank, &renamed).unwrap();
        assert_eq!(bank.len(), 1);
        assert_eq!(saved.id, id);
        assert_eq!(saved.tuning.name, "stored scale");
        assert!(delete_saved_tuning(&mut bank, &id));
        assert!(bank.is_empty());
        assert!(!delete_saved_tuning(&mut bank, &id));
        assert_eq!(tuning_slug("My 31-EDO!"), "my-31-edo");
        assert_eq!(tuning_slug("???"), "tuning");
    }

    #[test]
    fn project_json_round_trips_optional_fields() {
        let t = with_kbm(
            &system_tuning("just", 440.0),
            &parse_kbm("! test\n3\n0\n127\n60\n-1\n0\n3\n0\n1\nx", "test.kbm").unwrap(),
        );
        let json = t.to_json();
        let back = Tuning::from_project_json(&json);
        assert_eq!(back.name, t.name);
        assert_eq!(back.kind, "scale");
        assert_eq!(back.steps, t.steps);
        assert_eq!(back.kbm.unwrap().map, vec![0, 1, -1]);
        assert_eq!(back.root_hz, t.root_hz);
        // Older project shape without a type but with steps is read as a scale.
        let old = json!({"name":"Old","divisions":3,"periodCents":1200,"rootHz":C0_HZ,"steps":[0,300,700]});
        let old = Tuning::from_project_json(&old);
        assert_eq!(old.kind, "scale");
        assert_eq!(old.degrees_per_period(), 3.0);
        let mut scalar = old.clone();
        assert!(close(cents_of(&scalar, 1.5), 500.0, 1e-9));
        assert!(close(cents_of(&scalar, 2.5), 950.0, 1e-9));
        scalar.steps = None;
        assert!(close(cents_of(&scalar, 1.5), 600.0, 1e-9));
    }
}
