#![allow(dead_code)]
//! Project file model shared by the native editor and the scheduler.
//!
//! The native app reads the same `.drmi` JSON the web app writes and keeps
//! every unknown field intact, so a native save does not drop song data the
//! native editor cannot show yet.

use crate::automation::{
    curves_to_json, cutoff_of, normalise_curves, res_of, value_at, AutoCurve, AutoPoint, AutoTarget,
    WindowField,
};
use crate::midi::MidiLearnBinding;
use serde_json::{json, Value};
use std::collections::HashMap;
use std::path::Path;

/// The legacy waveform names the HTML app keeps for older songs.
pub const WAVES: &[&str] = &[
    "sine", "saw", "square", "triangle", "pulse", "noise", "fm", "super",
];

/// The Plaits engine names, in the order `native/src/voice.rs` dispatches them.
pub const PLAITS_ENGINES: &[&str] = &[
    "Virtual analog VCF",
    "Phase distortion",
    "Six-op FM (bank A)",
    "Six-op FM (bank B)",
    "Six-op FM (bank C)",
    "Wave terrain",
    "String machine",
    "Chiptune",
    "Classic waveforms",
    "Waveshaping",
    "Two-operator FM",
    "Granular formant",
    "Harmonic additive",
    "Wavetable",
    "Chord",
    "Speech",
    "Swarm of saws",
    "Filtered noise",
    "Particle noise",
    "Inharmonic string",
    "Modal resonator",
    "Bass drum",
    "Snare drum",
    "Hi-hat",
];

/// Filter responses, in the host's wire order.
pub const FILTER_TYPES: &[&str] = &[
    "lowpass",
    "bandpass",
    "highpass",
    "notch",
    "peak",
    "comb+",
    "comb-",
    "ladder lowpass",
    "ladder highpass",
];

pub const FILTER_LABELS: &[&str] = &[
    "Low pass",
    "Band pass",
    "High pass",
    "Notch",
    "Peak",
    "Comb +",
    "Comb -",
    "Ladder low",
    "Ladder high",
];

pub const LFO_WAVES: &[&str] = &[
    "Sine",
    "Triangle",
    "Saw up",
    "Saw down",
    "Square",
    "Random",
    "Random steps",
    "Stairs",
    "Pulse train",
];

pub const MOD_SOURCES: &[&str] = &["LFO 1", "LFO 2", "Envelope", "Random", "Velocity"];

pub const MOD_DESTS: &[&str] = &[
    "Filter cutoff",
    "Filter resonance",
    "Level",
    "Send A",
    "Send B",
    "Send C",
    "Send D",
    "Sample start",
    "Sample end",
    "LFO 2 rate",
    "Harmonics",
    "Timbre",
    "Morph",
    "Vector shape 1",
    "Vector shape 2",
    "Vector shape 3",
    "Vector shape 4",
    "Vector shape 5",
    "Vector shape 6",
    "Plugin parameter",
];

/// The names of the insert devices the HTML app knows.
pub const FX_KINDS: &[(&str, &str)] = &[
    ("filtermangler", "Philtermangler"),
    ("sidechain", "Sidechain"),
    ("scopes", "Oscilloscope"),
    ("lissajous", "Lissajous"),
    ("plugin", "Plugin"),
];

/// One control of a vector figure: label, range, step, default and display kind.
#[derive(Clone, Copy, Debug)]
pub struct VectorParam {
    pub label: &'static str,
    pub min: f64,
    pub max: f64,
    pub step: f64,
    pub def: f64,
    /// 0 percent, 1 count, 2 two decimals, 3 hertz, 4 one decimal, 5 "x" one decimal.
    pub fmt: u8,
}

impl VectorParam {
    pub fn format(&self, v: f64) -> String {
        match self.fmt {
            0 => format!("{:.0}%", v * 100.0),
            1 => format!("{:.0}", v),
            3 => format!("{:.2} Hz", v),
            4 => format!("{:.1}", v),
            5 => format!("{:.1} ×", v),
            _ => format!("{:.2}", v),
        }
    }
}

/// How the Sound card's live figure draws a vector shape: ink, trail and zoom.
#[derive(Clone, Copy, Debug)]
pub struct VectorScopeStyle {
    pub hue: f32,
    pub trail: f32,
    pub scale: f32,
    pub mode: usize,
}

pub struct VectorShape {
    pub name: &'static str,
    pub scope: VectorScopeStyle,
    pub params: &'static [VectorParam],
}

const fn vp(label: &'static str, min: f64, max: f64, step: f64, def: f64, fmt: u8) -> VectorParam {
    VectorParam { label, min, max, step, def, fmt }
}

const fn look(hue: f32, trail: f32, scale: f32, mode: usize) -> VectorScopeStyle {
    VectorScopeStyle { hue, trail, scale, mode }
}

/// The fifteen vector figures the host renders, in the host's shape order.
/// Names, ranges, defaults, formats and figure looks mirror `src/song.ts`.
pub const VECTOR_SHAPES: &[VectorShape] = &[
    VectorShape {
        name: "Kepler–Bouwkamp",
        scope: look(0.34, 0.58, 1.0, 4),
        params: &[
            vp("First", 3.0, 12.0, 1.0, 3.0, 1),
            vp("Count", 1.0, 12.0, 1.0, 7.0, 1),
            vp("Circles", 0.0, 0.95, 0.01, 0.15, 0),
            vp("Zoom", 0.02, 0.98, 0.01, 0.5, 0),
            vp("Rotate", -1.0, 1.0, 0.01, 0.0, 2),
            vp("Triangle", 0.0, 1.0, 0.01, 0.5, 0),
        ],
    },
    VectorShape {
        name: "Sincos",
        scope: look(0.52, 0.7, 0.9, 4),
        params: &[
            vp("Point", 0.0, 1.0, 0.01, 0.5, 0),
            vp("Catheti", 0.0, 1.0, 0.01, 0.5, 0),
            vp("Hypotenuse", 0.0, 1.0, 0.01, 0.5, 0),
            vp("Rotate", 0.0, 1.0, 0.01, 0.25, 0),
            vp("Zoom", 0.0, 1.0, 0.01, 0.5, 0),
            vp("Phase", 0.0, 1.0, 0.01, 0.25, 0),
        ],
    },
    VectorShape {
        name: "Line horizon",
        scope: look(0.08, 0.52, 0.95, 4),
        params: &[
            vp("Density", 1.0, 12.0, 1.0, 5.0, 1),
            vp("Triangle", 0.02, 0.98, 0.01, 0.5, 0),
            vp("Bow", 0.0, 1.0, 0.01, 0.45, 0),
            vp("Split", 0.0, 1.0, 0.01, 0.75, 0),
            vp("Squeeze", 0.0, 1.0, 0.01, 0.55, 0),
            vp("Sunrise", 0.0, 1.0, 0.01, 0.3, 0),
            vp("Shape", 0.0, 1.0, 0.01, 0.88, 0),
        ],
    },
    VectorShape {
        name: "Nyquist–Shannon",
        scope: look(0.72, 0.38, 0.92, 4),
        params: &[
            vp("Scan freq", 0.0, 100.0, 0.1, 9.5, 5),
            vp("Pitch ×", 0.0, 100.0, 0.1, 5.0, 5),
            vp("Samples", 1.0, 100.0, 1.0, 20.0, 1),
            vp("Dots", 0.0, 1.0, 0.01, 0.2, 0),
            vp("Phase", 0.0, 1.0, 0.01, 0.0, 0),
            vp("Artifact", 0.0, 1.0, 0.01, 0.0, 0),
        ],
    },
    VectorShape {
        name: "Butterfly",
        scope: look(0.88, 0.62, 0.9, 4),
        params: &[
            vp("Round", 0.0, 1.0, 0.01, 0.5, 0),
            vp("Fly", 0.0, 1.0, 0.01, 0.5, 0),
            vp("Flower", 0.0, 1.0, 0.01, 0.5, 0),
            vp("Speed", 0.0, 10.0, 0.01, 0.5, 3),
            vp("Flutter", 0.0, 1.0, 0.01, 0.03, 0),
            vp("Whiny", 0.0, 10.0, 0.01, 0.5, 3),
            vp("Pitch", -12.0, 12.0, 0.01, 12.0, 4),
        ],
    },
    VectorShape {
        name: "Spore garden",
        scope: look(0.12, 0.55, 0.95, 4),
        params: &[
            vp("Grow", 0.0, 1.0, 0.01, 0.5, 0),
            vp("Count", 1.0, 12.0, 1.0, 5.0, 1),
            vp("Width", 0.02, 1.0, 0.01, 0.45, 0),
            vp("Cap", 0.0, 1.0, 0.01, 0.6, 0),
            vp("Stem", 0.0, 1.0, 0.01, 0.5, 0),
            vp("Spread", 0.0, 1.0, 0.01, 0.5, 0),
            vp("Wobble", 0.0, 1.0, 0.01, 0.3, 0),
            vp("Speed", 0.0, 4.0, 0.01, 0.5, 3),
            vp("Sharp", 0.0, 1.0, 0.01, 0.5, 0),
            vp("Kick", 0.0, 1.0, 0.01, 0.2, 0),
        ],
    },
    VectorShape {
        name: "Bubble raft",
        scope: look(0.58, 0.66, 0.9, 4),
        params: &[
            vp("Size", 0.05, 1.0, 0.01, 0.4, 0),
            vp("Rate", 0.1, 8.0, 0.01, 1.5, 3),
            vp("Density", 1.0, 10.0, 1.0, 4.0, 1),
            vp("Rise", 0.0, 1.0, 0.01, 0.5, 0),
            vp("Wobble", 0.0, 1.0, 0.01, 0.4, 0),
            vp("Swirl", 0.0, 1.0, 0.01, 0.3, 0),
            vp("Bright", 0.0, 1.0, 0.01, 0.5, 0),
            vp("Scatter", 0.0, 1.0, 0.01, 0.4, 0),
        ],
    },
    VectorShape {
        name: "Tropic rings",
        scope: look(0.95, 0.58, 0.92, 4),
        params: &[
            vp("Rings", 1.0, 8.0, 1.0, 4.0, 1),
            vp("Count", 1.0, 12.0, 1.0, 5.0, 1),
            vp("Radius", 0.1, 1.0, 0.01, 0.6, 0),
            vp("Twist", 0.0, 1.0, 0.01, 0.3, 0),
            vp("Orbit", 0.0, 2.0, 0.01, 0.7, 2),
            vp("Spread", 0.0, 1.0, 0.01, 0.5, 0),
            vp("Pulse", 0.0, 1.0, 0.01, 0.3, 0),
            vp("Spin", -1.0, 1.0, 0.01, 0.2, 2),
        ],
    },
    VectorShape {
        name: "Wirdo spirals",
        scope: look(0.78, 0.7, 0.9, 4),
        params: &[
            vp("Arms", 1.0, 8.0, 1.0, 3.0, 1),
            vp("Twist", 0.5, 12.0, 0.01, 3.0, 2),
            vp("Curl", 0.0, 1.0, 0.01, 0.5, 0),
            vp("Skew", -1.0, 1.0, 0.01, 0.2, 2),
            vp("Warp", 0.0, 1.0, 0.01, 0.4, 0),
            vp("Echo", 0.0, 1.0, 0.01, 0.3, 0),
            vp("Zoom", 0.1, 1.0, 0.01, 0.7, 0),
            vp("Spin", -2.0, 2.0, 0.01, 0.5, 2),
        ],
    },
    VectorShape {
        name: "Boing ball",
        scope: look(0.03, 0.44, 0.92, 4),
        params: &[
            vp("Bounce", 1.0, 8.0, 1.0, 3.0, 1),
            vp("Drop", 0.0, 1.0, 0.01, 0.5, 0),
            vp("Elastic", 0.0, 1.0, 0.01, 0.4, 0),
            vp("Ratio", 1.0, 8.0, 0.01, 2.5, 2),
            vp("Squash", 0.0, 1.0, 0.01, 0.4, 0),
            vp("Spin", 0.0, 1.0, 0.01, 0.3, 0),
            vp("Damping", 0.0, 1.0, 0.01, 0.3, 0),
            vp("Gravity", 0.0, 1.0, 0.01, 0.5, 0),
        ],
    },
    VectorShape {
        name: "Radar sweep",
        scope: look(0.42, 0.5, 0.95, 4),
        params: &[
            vp("Sweep", 0.1, 6.0, 0.01, 1.2, 3),
            vp("Rings", 1.0, 8.0, 1.0, 4.0, 1),
            vp("Tunnels", 1.0, 8.0, 1.0, 3.0, 1),
            vp("Beam", 0.0, 1.0, 0.01, 0.7, 0),
            vp("Trail", 0.0, 1.0, 0.01, 0.5, 0),
            vp("Spread", 0.0, 1.0, 0.01, 0.5, 0),
            vp("Pulse", 0.0, 1.0, 0.01, 0.4, 0),
            vp("Fade", 0.0, 1.0, 0.01, 0.5, 0),
            vp("Kick", 0.0, 1.0, 0.01, 0.2, 0),
            vp("Spin", -1.0, 1.0, 0.01, 0.2, 2),
        ],
    },
    VectorShape {
        name: "Fractal spiral",
        scope: look(0.66, 0.64, 0.9, 4),
        params: &[
            vp("Depth", 1.0, 5.0, 1.0, 3.0, 1),
            vp("Twist", 0.25, 8.0, 0.01, 2.0, 2),
            vp("Scale", 0.2, 0.9, 0.01, 0.55, 0),
            vp("Rotate", 0.0, 1.0, 0.01, 0.35, 0),
            vp("Branches", 1.0, 4.0, 1.0, 2.0, 1),
            vp("Drift", 0.0, 1.0, 0.01, 0.3, 0),
            vp("Echo", 0.0, 1.0, 0.01, 0.4, 0),
            vp("Warp", 0.0, 1.0, 0.01, 0.3, 0),
            vp("Spin", -1.0, 1.0, 0.01, 0.2, 2),
        ],
    },
    VectorShape {
        name: "Glyph writer",
        scope: look(0.18, 0.7, 0.92, 4),
        params: &[
            vp("Glyph", 0.0, 5.0, 1.0, 0.0, 1),
            vp("Size", 0.2, 1.0, 0.01, 0.7, 0),
            vp("Slant", -1.0, 1.0, 0.01, 0.25, 2),
            vp("Space", 0.1, 1.0, 0.01, 0.5, 0),
            vp("Repeat", 1.0, 6.0, 1.0, 3.0, 1),
            vp("Jitter", 0.0, 1.0, 0.01, 0.1, 0),
            vp("Weight", 0.0, 1.0, 0.01, 0.5, 0),
            vp("Echo", 0.0, 1.0, 0.01, 0.2, 0),
        ],
    },
    VectorShape {
        name: "Starfield",
        scope: look(0.62, 0.78, 0.95, 4),
        params: &[
            vp("Stars", 4.0, 64.0, 1.0, 24.0, 1),
            vp("Speed", 0.1, 6.0, 0.01, 1.2, 3),
            vp("Spread", 0.2, 1.0, 0.01, 0.7, 0),
            vp("Depth", 0.0, 1.0, 0.01, 0.5, 0),
            vp("Warp", 0.0, 1.0, 0.01, 0.3, 0),
            vp("Twinkle", 0.0, 1.0, 0.01, 0.4, 0),
            vp("Spin", -1.0, 1.0, 0.01, 0.1, 2),
            vp("Jitter", 0.0, 1.0, 0.01, 0.3, 0),
        ],
    },
    VectorShape {
        name: "Harmonic bloom",
        scope: look(0.3, 0.5, 0.92, 4),
        params: &[
            vp("Spread", 0.0, 1.0, 0.01, 0.4, 0),
            vp("Fine", 0.0, 1.0, 0.01, 0.5, 0),
            vp("Odd", 0.0, 1.0, 0.01, 0.6, 0),
            vp("Even", 0.0, 1.0, 0.01, 0.4, 0),
            vp("Tilt", 0.0, 1.0, 0.01, 0.5, 0),
            vp("Phase", 0.0, 1.0, 0.01, 0.25, 0),
            vp("Shimmer", 0.0, 1.0, 0.01, 0.2, 0),
            vp("Stereo", 0.0, 1.0, 0.01, 0.5, 0),
            vp("Focus", 0.0, 1.0, 0.01, 0.5, 0),
            vp("Bloom", 0.0, 1.0, 0.01, 0.3, 0),
        ],
    },
];

/// The sound source of one instrument: a Plaits engine and its six macros.
/// This is the same model the HTML Sound card edits and the host receives.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct VoiceModel {
    pub engine: u64,
    pub harmonics: f64,
    pub timbre: f64,
    pub morph: f64,
    pub aux: f64,
    pub decay: f64,
    pub colour: f64,
}

impl Default for VoiceModel {
    fn default() -> VoiceModel {
        VoiceModel {
            engine: 8,
            harmonics: 0.5,
            timbre: 0.0,
            morph: 0.66,
            aux: 0.0,
            decay: 0.5,
            colour: 0.5,
        }
    }
}

impl VoiceModel {
    pub fn macro_value(&self, key: &str) -> f64 {
        match key {
            "harmonics" => self.harmonics,
            "timbre" => self.timbre,
            "morph" => self.morph,
            "aux" => self.aux,
            "decay" => self.decay,
            "colour" => self.colour,
            _ => 0.0,
        }
    }

    pub fn set_macro(&mut self, key: &str, value: f64) {
        let v = value.clamp(0.0, 1.0);
        match key {
            "harmonics" => self.harmonics = v,
            "timbre" => self.timbre = v,
            "morph" => self.morph = v,
            "aux" => self.aux = v,
            "decay" => self.decay = v,
            "colour" => self.colour = v,
            _ => {}
        }
    }

    fn to_json(self) -> Value {
        json!({
            "engine": self.engine,
            "harmonics": self.harmonics,
            "timbre": self.timbre,
            "morph": self.morph,
            "aux": self.aux,
            "decay": self.decay,
            "colour": self.colour,
        })
    }
}

/// The envelope and voice filter of one instrument, as the chain message sends
/// them. The host synth owns one envelope and filter per instrument.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct AmpParams {
    pub a: f64,
    pub d: f64,
    pub s: f64,
    pub r: f64,
    pub cutoff: f64,
    pub res: f64,
}

/// Basic facts about one encoded sample in the song bank.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct SampleMeta {
    pub rate: f64,
    pub ch: usize,
    pub frames: usize,
}

/// The track controller the chord wheel auditions on: the first track above
/// the song's own sixteen, so a preview is never muted or soloed by a song
/// track and never releases a note the song is holding.
pub const AUDITION_TRACK: usize = 16;
/// One audition track per chord voice, capped like the HTML wheel.
pub const AUDITION_VOICES: usize = 4;

pub struct Project {
    pub json: Value,
}

pub fn num(v: &Value, key: &str, default: f64) -> f64 {
    v.get(key)
        .and_then(|x| x.as_f64())
        .filter(|x| x.is_finite())
        .unwrap_or(default)
}

fn text<'a>(v: &'a Value, key: &str, default: &'a str) -> &'a str {
    v.get(key).and_then(|x| x.as_str()).unwrap_or(default)
}

fn flag(v: &Value, key: &str, default: bool) -> bool {
    v.get(key).and_then(|x| x.as_bool()).unwrap_or(default)
}

fn empty_cell() -> Value {
    json!({ "note": null, "inst": null, "vol": null, "fx": null })
}

fn default_cell() -> Value {
    empty_cell()
}

/// Most notes one cell can hold, matching the HTML song model.
pub const MAX_VOICES: usize = 8;

/// Result of adding one voice to a cell from the piano roll.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum AddNote {
    Added,
    Present,
    Full,
}

/// Which time edge of a note bar the pointer is on.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum TimeEdge {
    Start,
    End,
}

/// A planned note head: row, micro-time ticks and fractional start.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct StartPlacement {
    pub row: usize,
    pub at: i64,
    pub start: f64,
}

/// A row's micro offset in ticks, inside the row.
pub fn cell_start_ticks(cell: &Value, speed: f64) -> i64 {
    let s = speed.round().max(1.0) as i64;
    match cell.get("at").and_then(|v| v.as_f64()) {
        Some(at) if at.is_finite() => (at.round() as i64).clamp(0, s - 1),
        _ => 0,
    }
}

/// An explicit gate in ticks, or None when the tracker sustain rule applies.
pub fn cell_length_ticks(cell: &Value) -> Option<i64> {
    let len = cell.get("len").and_then(|v| v.as_f64())?;
    if len.is_finite() && len > 0.0 {
        Some((len.round() as i64).max(1))
    } else {
        None
    }
}

/// The end a new note takes when the pointer is dragged after an empty click.
pub fn drawn_end(start: f64, pointer: f64, speed: f64, lines: usize) -> f64 {
    let s = speed.round().max(1.0);
    let snapped = (pointer * s).round() / s;
    (start + 1.0 / s).max(snapped.min(lines as f64))
}

/// Which time edge of a bar a fractional row is on.
pub fn time_edge_at(start: f64, end: f64, at_row: f64, row_height: f32) -> Option<TimeEdge> {
    const EDGE_REACH: f64 = 5.0;
    const TAIL_REACH: f64 = 2.0;
    let rh = row_height.max(0.1) as f64;
    let height = (end - start).max(0.0) * rh;
    let inside = EDGE_REACH
        .min(height * 0.3)
        .min(((height - 1.0).max(0.1)) / 2.0);
    let below_head = (at_row - start) * rh;
    let above_tail = (end - at_row) * rh;
    if at_row >= start && at_row <= end {
        if below_head.min(above_tail) > inside {
            return None;
        }
        return Some(if below_head <= above_tail {
            TimeEdge::Start
        } else {
            TimeEdge::End
        });
    }
    if at_row > end && (at_row - end) * rh <= if height < 8.0 { TAIL_REACH } else { 0.0 } {
        return Some(TimeEdge::End);
    }
    None
}

/// Place a note head at `desired` rows between the previous and next event and
/// before the fixed tail. Mirrors the HTML pointer planner.
pub fn plan_start_placement(
    desired: f64,
    min_row: f64,
    max_row: f64,
    max_start: f64,
    speed: f64,
    swing_at_row: impl Fn(f64) -> f64,
) -> StartPlacement {
    let s = speed.max(1.0);
    let lo = min_row.max(0.0).floor();
    let hi = max_row.max(lo).floor();
    let swing = |row: f64| swing_at_row(row).max(0.0) / s;
    let mut row = (desired + 1e-9).floor().clamp(lo, hi);
    while row > lo && row + swing(row) > max_start + 1e-9 {
        row -= 1.0;
    }
    let mut at = ((desired - row - swing(row)) * s).round().clamp(0.0, s - 1.0);
    let mut start = row + swing(row) + at / s;
    if start > max_start + 1e-9 {
        at = ((max_start - row - swing(row)) * s)
            .floor()
            .clamp(0.0, s - 1.0);
        start = row + swing(row) + at / s;
    }
    StartPlacement {
        row: row.max(0.0) as usize,
        at: at.round() as i64,
        start,
    }
}

/// A song written before the Model control uses its waveform name to pick the
/// voice. This is the same compatibility table the HTML app keeps.
fn wave_model(wave: &str, fm_ratio: f64, fm_index: f64) -> VoiceModel {
    let clamp = |v: f64| v.clamp(0.0, 1.0);
    let (engine, harmonics, timbre, morph) = match wave {
        "sine" => (13, 0.0, 0.0, 0.0),
        "triangle" => (8, 0.5, 0.0, 0.33),
        "square" => (0, 0.5, 1.0, 0.5),
        "pulse" => (8, 0.5, 0.0, 0.9),
        "noise" => (17, 1.0, 1.0, 0.0),
        "fm" => (10, clamp(fm_ratio / 8.0), clamp(fm_index), 0.0),
        "super" => (6, 0.0, 0.5, 0.5),
        _ => (8, 0.5, 0.0, 0.66),
    };
    VoiceModel {
        engine,
        harmonics,
        timbre,
        morph,
        ..VoiceModel::default()
    }
}

fn filter_index(name: &str) -> u64 {
    FILTER_TYPES
        .iter()
        .position(|t| *t == name)
        .unwrap_or(0) as u64
}

fn sync_hz(bpm: f64, sync: i64) -> f64 {
    const BEATS: [f64; 6] = [4.0, 2.0, 1.0, 0.5, 0.25, 0.125];
    let at = sync.clamp(0, 5) as usize;
    bpm.clamp(20.0, 999.0) / 60.0 / BEATS[at]
}

fn decoded_len(b64: &str) -> usize {
    let bytes = b64.as_bytes();
    if bytes.is_empty() {
        return 0;
    }
    let padding = bytes.iter().rev().take_while(|b| **b == b'=').count();
    let full = bytes.len() / 4;
    (full * 3).saturating_sub(padding + bytes.len() % 4)
}

fn clip_chars(text: &str, max: usize) -> String {
    text.chars().take(max).collect()
}

/// Read one stored MIDI learn entry with the same clamps the web app uses on
/// load: CC 0..127, channel -1..15 (-1 means any channel), target up to 120
/// characters.
fn midi_binding_from_json(value: &Value) -> Option<MidiLearnBinding> {
    let obj = value.as_object()?;
    let cc = obj.get("cc")?.as_f64()?;
    if !cc.is_finite() {
        return None;
    }
    let target = obj.get("target")?.as_str()?;
    let channel = obj
        .get("channel")
        .and_then(|v| v.as_f64())
        .filter(|v| v.is_finite())
        .map(|v| v.round() as i64)
        .unwrap_or(-1)
        .clamp(-1, 15) as i8;
    let label = obj
        .get("label")
        .and_then(|v| v.as_str())
        .map(|s| clip_chars(s, 120))
        .unwrap_or_default();
    Some(MidiLearnBinding {
        cc: cc.round().clamp(0.0, 127.0) as u8,
        channel,
        target: clip_chars(target, 120),
        label,
    })
}

fn read_midi_learn(value: Option<&Value>) -> Vec<MidiLearnBinding> {
    value
        .and_then(|v| v.as_array())
        .map(|list| list.iter().filter_map(midi_binding_from_json).collect())
        .unwrap_or_default()
}

fn midi_binding_to_json(binding: &MidiLearnBinding) -> Value {
    let mut obj = serde_json::Map::new();
    obj.insert("cc".into(), json!(binding.cc));
    obj.insert("channel".into(), json!(binding.channel));
    obj.insert("target".into(), json!(binding.target));
    if !binding.label.is_empty() {
        obj.insert("label".into(), json!(binding.label));
    }
    Value::Object(obj)
}

/// What the host needs to hear after a learned controller moves a song
/// control. The caller sends the matching host message and marks the song dirty.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum MidiControlEffect {
    Master,
    Tempo,
    Swing,
    TrackGain(usize),
    ReturnGain(usize),
    InstrumentChain(usize),
    AudioGain(usize),
}

impl Project {
    pub fn load(path: &Path) -> Result<Project, String> {
        let text = std::fs::read_to_string(path).map_err(|e| format!("{e}"))?;
        Self::from_json_str(&text)
    }

    /// Parse a project already in memory, such as the built-in Techno 01 demo.
    pub fn from_json_str(text: &str) -> Result<Project, String> {
        let json: Value = serde_json::from_str(text).map_err(|e| format!("{e}"))?;
        if !json.is_object() || !json.get("patterns").is_some_and(|p| p.is_array()) {
            return Err("not a Daruma project (no patterns)".into());
        }
        let mut project = Project { json };
        project.normalise_automation();
        project.normalise_midi_learn();
        Ok(project)
    }

    pub fn save(&self, path: &Path) -> Result<(), String> {
        let text = serde_json::to_string_pretty(&self.json).map_err(|e| format!("{e}"))?;
        std::fs::write(path, text + "\n").map_err(|e| format!("{e}"))
    }

    pub fn title(&self) -> String {
        self.json
            .get("title")
            .and_then(|v| v.as_str())
            .unwrap_or("Untitled")
            .to_string()
    }

    pub fn set_title(&mut self, title: &str) {
        self.json["title"] = json!(title.trim());
    }

    pub fn bpm(&self) -> f64 {
        self.json.get("bpm").and_then(|v| v.as_f64()).unwrap_or(125.0)
    }

    pub fn set_bpm(&mut self, bpm: f64) {
        self.json["bpm"] = json!(bpm.clamp(20.0, 999.0));
    }

    pub fn speed(&self) -> f64 {
        self.json.get("speed").and_then(|v| v.as_f64()).unwrap_or(6.0)
    }

    pub fn set_speed(&mut self, speed: f64) {
        self.json["speed"] = json!(speed.clamp(1.0, 24.0).round());
    }

    pub fn master_gain(&self) -> f64 {
        num(&self.json, "masterGain", 0.9).clamp(0.0, 1.4)
    }

    pub fn set_master_gain(&mut self, gain: f64) {
        self.json["masterGain"] = json!(gain.clamp(0.0, 1.4));
    }

    // ------------------------------------------------------------- patterns

    pub fn pattern_count(&self) -> usize {
        self.json
            .get("patterns")
            .and_then(|v| v.as_array())
            .map(|a| a.len())
            .unwrap_or(0)
    }

    pub fn pattern_name(&self, index: usize) -> String {
        self.json["patterns"][index]
            .get("name")
            .and_then(|v| v.as_str())
            .unwrap_or("Pattern")
            .to_string()
    }

    pub fn set_pattern_name(&mut self, index: usize, name: &str) {
        if index < self.pattern_count() {
            self.json["patterns"][index]["name"] = json!(name.trim());
        }
    }

    pub fn pattern_rows(&self, index: usize) -> usize {
        self.json["patterns"][index]
            .get("rows")
            .and_then(|v| v.as_array())
            .map(|a| a.len())
            .unwrap_or(0)
    }

    pub fn track_count(&self, index: usize) -> usize {
        self.json["patterns"][index]
            .get("rows")
            .and_then(|v| v.as_array())
            .and_then(|rows| rows.first())
            .and_then(|row| row.as_array())
            .map(|a| a.len())
            .unwrap_or(0)
    }

    pub fn set_pattern_rows(&mut self, index: usize, rows: usize) -> bool {
        if index >= self.pattern_count() {
            return false;
        }
        let rows = rows.clamp(1, 1024);
        let old_rows = self.pattern_rows(index);
        if rows < old_rows {
            self.trim_automation(index, rows);
        }
        let tracks = self.track_count(index).max(self.track_count_song()).max(1);
        let Some(list) = self.json["patterns"][index]
            .get_mut("rows")
            .and_then(|v| v.as_array_mut())
        else {
            return false;
        };
        list.truncate(rows);
        while list.len() < rows {
            list.push(Value::Array(
                (0..tracks).map(|_| default_cell()).collect(),
            ));
        }
        for row in list.iter_mut() {
            let Some(cells) = row.as_array_mut() else {
                *row = Value::Array((0..tracks).map(|_| default_cell()).collect());
                continue;
            };
            while cells.len() < tracks {
                cells.push(default_cell());
            }
        }
        self.json["patterns"][index]["lines"] = json!(rows);
        true
    }

    // ---------------------------------------------------------- automation

    /// The curves stored on one pattern, normalised against its row count.
    pub fn pattern_automation(&self, index: usize) -> Vec<AutoCurve> {
        if index >= self.pattern_count() {
            return Vec::new();
        }
        let lines = self.pattern_rows(index).max(1);
        self.json["patterns"][index]
            .get("automation")
            .and_then(|raw| normalise_curves(raw, lines))
            .unwrap_or_default()
    }

    /// One lane's curve, or None when nothing has been drawn on it.
    pub fn automation_curve(
        &self,
        pattern: usize,
        inst: usize,
        target: AutoTarget,
    ) -> Option<AutoCurve> {
        self.pattern_automation(pattern)
            .into_iter()
            .find(|c| c.inst == inst && c.target == target)
    }

    fn write_automation(&mut self, index: usize, curves: &[AutoCurve]) {
        if index >= self.pattern_count() || !self.json["patterns"][index].is_object() {
            return;
        }
        if curves.is_empty() {
            if let Some(obj) = self.json["patterns"][index].as_object_mut() {
                obj.remove("automation");
            }
        } else {
            self.json["patterns"][index]["automation"] = curves_to_json(curves);
        }
    }

    /// Drop points past the new last row when a pattern shrinks, pruning empty
    /// lanes, so the curves keep matching the rows the grid shows.
    fn trim_automation(&mut self, index: usize, rows: usize) {
        let Some(raw) = self.json["patterns"][index].get("automation").cloned() else {
            return;
        };
        let lines = self.pattern_rows(index).max(1);
        let mut curves = normalise_curves(&raw, lines).unwrap_or_default();
        for curve in &mut curves {
            curve.points.retain(|p| p.row < rows);
        }
        curves.retain(|c| !c.points.is_empty());
        self.write_automation(index, &curves);
    }

    /// Normalise every pattern's curves once on load, matching the web song
    /// normaliser: invalid entries are dropped and rows and values clamped.
    pub fn normalise_automation(&mut self) {
        let count = self.pattern_count();
        for index in 0..count {
            let Some(raw) = self.json["patterns"][index].get("automation").cloned() else {
                continue;
            };
            let lines = self.pattern_rows(index).max(1);
            let curves = normalise_curves(&raw, lines).unwrap_or_default();
            self.write_automation(index, &curves);
        }
    }

    /// Add or move an automation point at `row`; a lane is created on demand.
    pub fn set_automation_point(
        &mut self,
        pattern: usize,
        inst: usize,
        target: AutoTarget,
        row: usize,
        value: f64,
    ) -> bool {
        if pattern >= self.pattern_count() || !value.is_finite() {
            return false;
        }
        let lines = self.pattern_rows(pattern).max(1);
        let row = row.min(lines - 1);
        let value = value.clamp(0.0, 1.0);
        let mut curves = self.pattern_automation(pattern);
        if let Some(curve) = curves
            .iter_mut()
            .find(|c| c.inst == inst && c.target == target)
        {
            if let Some(point) = curve.points.iter_mut().find(|p| p.row == row) {
                point.value = value;
            } else {
                curve.points.push(AutoPoint { row, value });
                curve.points.sort_by_key(|p| p.row);
            }
        } else {
            curves.push(AutoCurve {
                inst,
                target,
                points: vec![AutoPoint { row, value }],
            });
        }
        self.write_automation(pattern, &curves);
        true
    }

    /// Remove the point at `row`; a lane with no points left disappears.
    pub fn remove_automation_point(
        &mut self,
        pattern: usize,
        inst: usize,
        target: AutoTarget,
        row: usize,
    ) -> bool {
        let mut curves = self.pattern_automation(pattern);
        let Some(at) = curves
            .iter()
            .position(|c| c.inst == inst && c.target == target)
        else {
            return false;
        };
        let before = curves[at].points.len();
        curves[at].points.retain(|p| p.row != row);
        if curves[at].points.len() == before {
            return false;
        }
        curves.retain(|c| !c.points.is_empty());
        self.write_automation(pattern, &curves);
        true
    }

    // ---------------------------------------------------------- MIDI learn

    /// The controller assignments stored in the song, normalised on read so a
    /// damaged entry cannot break the Learn page.
    pub fn midi_learn(&self) -> Vec<MidiLearnBinding> {
        read_midi_learn(self.json.get("midiLearn"))
    }

    fn write_midi_learn(&mut self, bindings: &[MidiLearnBinding]) {
        self.json["midiLearn"] = Value::Array(bindings.iter().map(midi_binding_to_json).collect());
    }

    /// Sanitise the song's `midiLearn` array on load, matching the web song
    /// normaliser. A song without the field stays untouched until a control is
    /// learned, so old projects do not gain empty data on a plain save.
    pub fn normalise_midi_learn(&mut self) {
        let Some(raw) = self.json.get("midiLearn").cloned() else {
            return;
        };
        let bindings = read_midi_learn(Some(&raw));
        self.write_midi_learn(&bindings);
    }

    /// Add or replace the assignment for one control target, like the web
    /// `learnBinding`: a control has at most one CC.
    pub fn set_midi_learn_binding(&mut self, binding: MidiLearnBinding) -> bool {
        if binding.target.is_empty() {
            return false;
        }
        let target = clip_chars(&binding.target, 120);
        let clean = MidiLearnBinding {
            cc: binding.cc.min(127),
            channel: binding.channel.clamp(-1, 15),
            label: clip_chars(&binding.label, 120),
            target: target.clone(),
        };
        let mut list = self.midi_learn();
        list.retain(|b| b.target != target);
        list.push(clean);
        self.write_midi_learn(&list);
        true
    }

    /// Remove the assignment for a control target. Returns true when one was
    /// stored; an empty list stays in the song, as in the web app.
    pub fn remove_midi_learn_binding(&mut self, target: &str) -> bool {
        let mut list = self.midi_learn();
        let before = list.len();
        list.retain(|b| b.target != target);
        if list.len() == before {
            return false;
        }
        self.write_midi_learn(&list);
        true
    }

    /// Move one of the controls the Learn page offers from a 0..1 CC value.
    /// The target ids and ranges follow the HTML app's `learnControls`: master
    /// level, tempo, global swing, track levels, return levels, instrument
    /// cutoff and resonance, and audio-lane levels.
    pub fn apply_midi_control(&mut self, target: &str, value: f64) -> Option<MidiControlEffect> {
        if !value.is_finite() {
            return None;
        }
        let v = value.clamp(0.0, 1.0);
        match target {
            "master" => {
                self.set_master_gain((v * 1.4).clamp(0.0, 1.4));
                Some(MidiControlEffect::Master)
            }
            "tempo" => {
                let bpm = (20.0 + v * 979.0).round().clamp(20.0, 999.0);
                self.set_bpm(bpm);
                Some(MidiControlEffect::Tempo)
            }
            "swing" => {
                self.json["swing"] = json!(v.clamp(0.0, 0.75));
                Some(MidiControlEffect::Swing)
            }
            _ => {
                let mut parts = target.split(':');
                let kind = parts.next()?;
                let index = parts.next()?.parse::<usize>().ok()?;
                let prop = parts.next()?;
                if parts.next().is_some() {
                    return None;
                }
                match (kind, prop) {
                    ("track", "gain") => {
                        if index >= self.track_count_song() {
                            return None;
                        }
                        self.set_track_gain(index, v);
                        Some(MidiControlEffect::TrackGain(index))
                    }
                    ("return", "gain") => {
                        if index >= self.return_count() {
                            return None;
                        }
                        let mut bus = self.return_bus(index);
                        bus["gain"] = json!(v);
                        self.set_return_bus(index, &bus);
                        Some(MidiControlEffect::ReturnGain(index))
                    }
                    ("inst", "cutoff") => {
                        if index >= self.instrument_count() {
                            return None;
                        }
                        self.set_instrument_amp(index, "cutoff", 100.0 + v * 15900.0);
                        Some(MidiControlEffect::InstrumentChain(index))
                    }
                    ("inst", "res") => {
                        if index >= self.instrument_count() {
                            return None;
                        }
                        self.set_instrument_amp(index, "res", v);
                        Some(MidiControlEffect::InstrumentChain(index))
                    }
                    ("audio", "gain") => {
                        if index >= self.audio_track_count() {
                            return None;
                        }
                        let lane = self.json["audioTracks"].get_mut(index)?;
                        if !lane.is_object() {
                            return None;
                        }
                        lane["gain"] = json!(v);
                        Some(MidiControlEffect::AudioGain(index))
                    }
                    _ => None,
                }
            }
        }
    }

    pub fn pattern_note_count(&self, index: usize) -> usize {
        if index >= self.pattern_count() {
            return 0;
        }
        let rows = self.pattern_rows(index);
        let tracks = self.track_count(index);
        let mut n = 0;
        for row in 0..rows {
            for tr in 0..tracks {
                if self.cell_note(index, row, tr).is_some() {
                    n += 1;
                }
            }
        }
        n
    }

    /// Add an empty pattern using the song's track count. Returns its index.
    pub fn add_pattern(&mut self) -> usize {
        let tracks = self.track_count_song().max(1);
        let n = self.pattern_count();
        let rows: Vec<Value> = (0..32)
            .map(|_| Value::Array((0..tracks).map(|_| default_cell()).collect()))
            .collect();
        let pat = json!({
            "name": format!("Pattern {}", n + 1),
            "lines": 32,
            "rows": rows,
        });
        if let Some(arr) = self.json.get_mut("patterns").and_then(|v| v.as_array_mut()) {
            arr.push(pat);
        } else {
            self.json["patterns"] = json!([pat]);
        }
        n
    }

    /// Copy one pattern with all notes, effects and automation.
    pub fn duplicate_pattern(&mut self, index: usize) -> Option<usize> {
        if index >= self.pattern_count() {
            return None;
        }
        let mut copy = self.json["patterns"][index].clone();
        let name = format!("{} copy", self.pattern_name(index));
        copy["name"] = json!(name);
        let at = self.pattern_count();
        self.json["patterns"].as_array_mut()?.push(copy);
        Some(at)
    }

    pub fn order(&self) -> Vec<usize> {
        self.json
            .get("order")
            .and_then(|v| v.as_array())
            .map(|a| {
                a.iter()
                    .filter_map(|v| v.as_u64().map(|n| n as usize))
                    .collect()
            })
            .unwrap_or_default()
    }

    pub fn add_order_slot(&mut self, pattern: usize) -> bool {
        if pattern >= self.pattern_count() {
            return false;
        }
        if !self.json.get("order").is_some_and(|v| v.is_array()) {
            self.json["order"] = json!([]);
        }
        let order = self.json["order"].as_array_mut().unwrap();
        order.push(json!(pattern));
        true
    }

    pub fn remove_order_slot(&mut self, slot: usize) -> bool {
        let Some(order) = self.json.get_mut("order").and_then(|v| v.as_array_mut()) else {
            return false;
        };
        if slot >= order.len() || order.len() <= 1 {
            return false;
        }
        order.remove(slot);
        true
    }

    pub fn move_order_slot(&mut self, slot: usize, delta: isize) -> bool {
        let Some(order) = self.json.get_mut("order").and_then(|v| v.as_array_mut()) else {
            return false;
        };
        let Some(to) = slot.checked_add_signed(delta) else {
            return false;
        };
        if slot >= order.len() || to >= order.len() {
            return false;
        }
        order.swap(slot, to);
        true
    }

    pub fn set_order_slot(&mut self, slot: usize, pattern: usize) -> bool {
        if pattern >= self.pattern_count() {
            return false;
        }
        let Some(order) = self.json.get_mut("order").and_then(|v| v.as_array_mut()) else {
            return false;
        };
        let Some(entry) = order.get_mut(slot) else {
            return false;
        };
        *entry = json!(pattern);
        true
    }

    pub fn song_rows(&self) -> usize {
        self.order()
            .iter()
            .map(|p| self.pattern_rows(*p))
            .sum()
    }

    pub fn song_seconds(&self) -> f64 {
        self.song_rows() as f64 * row_seconds(self.bpm(), self.speed())
    }

    // --------------------------------------------------------------- tracks

    pub fn track_name(&self, track: usize) -> String {
        self.json["tracks"][track]
            .get("name")
            .and_then(|v| v.as_str())
            .map(|s| s.to_string())
            .unwrap_or_else(|| format!("Track {}", track + 1))
    }

    pub fn set_track_name(&mut self, track: usize, name: &str) {
        if track < self.track_count_song() {
            self.json["tracks"][track]["name"] = json!(name.trim());
        }
    }

    pub fn track_count_song(&self) -> usize {
        self.json
            .get("tracks")
            .and_then(|v| v.as_array())
            .map(|a| a.len())
            .unwrap_or(0)
    }

    /// How many notes one track can sound at once, clamped like the HTML app.
    pub fn track_voices(&self, track: usize) -> usize {
        self.json["tracks"][track]
            .get("voices")
            .and_then(|v| v.as_f64())
            .filter(|v| v.is_finite())
            .map(|v| (v.floor() as i64).clamp(1, 8) as usize)
            .unwrap_or(1)
    }

    pub fn track_gain(&self, track: usize) -> f64 {
        num(&self.json["tracks"][track], "gain", 1.0).clamp(0.0, 2.0)
    }

    pub fn set_track_gain(&mut self, track: usize, gain: f64) {
        if track < self.track_count_song() {
            self.json["tracks"][track]["gain"] = json!(gain.clamp(0.0, 2.0));
        }
    }

    pub fn track_pan(&self, track: usize) -> f64 {
        num(&self.json["tracks"][track], "pan", 0.5).clamp(0.0, 1.0)
    }

    pub fn set_track_pan(&mut self, track: usize, pan: f64) {
        if track < self.track_count_song() {
            self.json["tracks"][track]["pan"] = json!(pan.clamp(0.0, 1.0));
        }
    }

    pub fn track_mute(&self, track: usize) -> bool {
        flag(&self.json["tracks"][track], "mute", false)
    }

    pub fn set_track_mute(&mut self, track: usize, mute: bool) {
        if track < self.track_count_song() {
            self.json["tracks"][track]["mute"] = json!(mute);
        }
    }

    pub fn track_solo(&self, track: usize) -> bool {
        flag(&self.json["tracks"][track], "solo", false)
    }

    pub fn set_track_solo(&mut self, track: usize, solo: bool) {
        if track < self.track_count_song() {
            self.json["tracks"][track]["solo"] = json!(solo);
        }
    }

    pub fn track_solo_safe(&self, track: usize) -> bool {
        flag(&self.json["tracks"][track], "soloSafe", false)
    }

    pub fn track_audible(&self, track: usize) -> bool {
        let any_solo = (0..self.track_count_song()).any(|i| self.track_solo(i));
        let t = &self.json["tracks"][track];
        let muted = flag(t, "mute", false);
        if any_solo {
            flag(t, "solo", false) || flag(t, "soloSafe", false)
        } else {
            !muted
        }
    }

    pub fn clear_solos(&mut self) {
        for tr in 0..self.track_count_song() {
            self.json["tracks"][tr]["solo"] = json!(false);
        }
    }

    pub fn track_sends(&self, track: usize) -> [f64; 4] {
        let mut out = [0.0; 4];
        if let Some(list) = self.json["tracks"][track].get("sends").and_then(|v| v.as_array()) {
            for (i, v) in list.iter().take(4).enumerate() {
                out[i] = v.as_f64().unwrap_or(0.0).clamp(0.0, 1.0);
            }
        }
        out
    }

    pub fn set_track_send(&mut self, track: usize, bus: usize, value: f64) {
        if track >= self.track_count_song() || bus >= 4 {
            return;
        }
        let mut sends = self.track_sends(track);
        sends[bus] = value.clamp(0.0, 1.0);
        self.json["tracks"][track]["sends"] = json!(sends);
    }

    pub fn track_vca(&self, track: usize) -> Option<usize> {
        self.json["tracks"][track]
            .get("vca")
            .and_then(|v| v.as_u64())
            .map(|v| v as usize)
    }

    pub fn set_track_vca(&mut self, track: usize, vca: Option<usize>) {
        if track < self.track_count_song() {
            self.json["tracks"][track]["vca"] = match vca {
                Some(v) => json!(v),
                None => Value::Null,
            };
        }
    }

    /// Add a track and widen every pattern so the new lane is visible.
    pub fn add_track(&mut self, name: &str) -> usize {
        if !self.json.get("tracks").is_some_and(|v| v.is_array()) {
            self.json["tracks"] = json!([]);
        }
        let n = self.track_count_song();
        let name = if name.trim().is_empty() {
            format!("Track {}", n + 1)
        } else {
            name.trim().to_string()
        };
        let tracks = self.json["tracks"].as_array_mut().unwrap();
        tracks.push(json!({
            "name": name, "gain": 0.8, "pan": 0.5, "mute": false, "solo": false,
            "voices": 4, "sends": [0.0, 0.0, 0.0, 0.0], "vca": null
        }));
        for p in 0..self.pattern_count() {
            let Some(rows) = self.json["patterns"][p]
                .get_mut("rows")
                .and_then(|v| v.as_array_mut())
            else {
                continue;
            };
            for row in rows.iter_mut() {
                if let Some(cells) = row.as_array_mut() {
                    cells.push(default_cell());
                }
            }
        }
        n
    }

    // ------------------------------------------------------ returns and VCAs

    fn return_default(r: usize) -> Value {
        json!({
            "name": format!("Return {}", (b'A' + r as u8) as char),
            "gain": 0.7, "pan": 0.5, "type": "lowpass", "cutoff": 8000.0, "res": 0.1
        })
    }

    pub fn return_count(&self) -> usize {
        self.json
            .get("returns")
            .and_then(|v| v.as_array())
            .map(|a| a.len())
            .unwrap_or(0)
            .min(4)
    }

    pub fn return_bus(&self, r: usize) -> Value {
        let mut out = Self::return_default(r);
        if let Some(stored) = self.json["returns"].get(r) {
            if let Some(obj) = stored.as_object() {
                for (k, v) in obj {
                    out[k] = v.clone();
                }
            }
        }
        out
    }

    pub fn set_return_bus(&mut self, r: usize, bus: &Value) {
        if r >= self.return_count() {
            return;
        }
        self.json["returns"][r] = bus.clone();
    }

    // ----------------------------------------------------------- audio lanes

    pub fn audio_track_count(&self) -> usize {
        self.json
            .get("audioTracks")
            .and_then(|v| v.as_array())
            .map(|a| a.len())
            .unwrap_or(0)
    }

    pub fn audio_track_name(&self, index: usize) -> String {
        self.json["audioTracks"][index]
            .get("name")
            .and_then(|v| v.as_str())
            .filter(|s| !s.is_empty())
            .map(|s| s.to_string())
            .unwrap_or_else(|| format!("Audio {}", index + 1))
    }

    pub fn audio_track_gain(&self, index: usize) -> f64 {
        num(&self.json["audioTracks"][index], "gain", 0.9).clamp(0.0, 1.0)
    }

    pub fn vca_count(&self) -> usize {
        self.json
            .get("vcas")
            .and_then(|v| v.as_array())
            .map(|a| a.len())
            .unwrap_or(0)
            .min(4)
    }

    pub fn vca(&self, v: usize) -> Value {
        let mut out = json!({ "name": format!("VCA {}", v + 1), "gain": 1.0 });
        if let Some(stored) = self.json["vcas"].get(v) {
            if let Some(obj) = stored.as_object() {
                for (k, val) in obj {
                    out[k] = val.clone();
                }
            }
        }
        out
    }

    pub fn set_vca(&mut self, v: usize, val: &Value) {
        if v < self.vca_count() {
            self.json["vcas"][v] = val.clone();
        }
    }

    // ----------------------------------------------------------- instruments

    pub fn instrument_count(&self) -> usize {
        self.json
            .get("instruments")
            .and_then(|v| v.as_array())
            .map(|a| a.len())
            .unwrap_or(0)
    }

    pub fn instrument_name(&self, index: usize) -> String {
        self.json["instruments"][index]
            .get("name")
            .and_then(|v| v.as_str())
            .map(|s| s.to_string())
            .unwrap_or_else(|| format!("Instrument {}", index + 1))
    }

    pub fn set_instrument_name(&mut self, index: usize, name: &str) {
        if index < self.instrument_count() {
            self.json["instruments"][index]["name"] = json!(name.trim());
        }
    }

    pub fn instrument_source(&self, index: usize) -> String {
        text(&self.json["instruments"][index], "source", "osc").to_string()
    }

    pub fn instrument_is_sample(&self, index: usize) -> bool {
        index < self.instrument_count()
            && text(&self.json["instruments"][index], "source", "osc") == "sample"
    }

    pub fn instrument_pan(&self, index: usize) -> f64 {
        num(&self.json["instruments"][index], "pan", 0.5).clamp(0.0, 1.0)
    }

    pub fn set_instrument_pan(&mut self, index: usize, pan: f64) {
        if index < self.instrument_count() {
            self.json["instruments"][index]["pan"] = json!(pan.clamp(0.0, 1.0));
        }
    }

    pub fn instrument_wave(&self, index: usize) -> String {
        self.json["instruments"][index]
            .get("wave")
            .and_then(|v| v.as_str())
            .unwrap_or("saw")
            .to_string()
    }

    /// True when the song stores a Plaits model. False means the old waveform
    /// name still picks the voice.
    pub fn has_stored_model(&self, index: usize) -> bool {
        self.json["instruments"][index]
            .get("model")
            .is_some_and(|m| m.is_object())
    }

    /// The voice this instrument plays, stored or implied by its waveform.
    pub fn instrument_model(&self, index: usize) -> VoiceModel {
        let inst = &self.json["instruments"][index];
        if let Some(m) = inst.get("model").filter(|m| m.is_object()) {
            return VoiceModel {
                engine: m.get("engine").and_then(|v| v.as_u64()).unwrap_or(8).min(23),
                harmonics: num(m, "harmonics", 0.5).clamp(0.0, 1.0),
                timbre: num(m, "timbre", 0.0).clamp(0.0, 1.0),
                morph: num(m, "morph", 0.66).clamp(0.0, 1.0),
                aux: num(m, "aux", 0.0).clamp(0.0, 1.0),
                decay: num(m, "decay", 0.5).clamp(0.0, 1.0),
                colour: num(m, "colour", 0.5).clamp(0.0, 1.0),
            };
        }
        let wave = inst.get("wave").and_then(|v| v.as_str()).unwrap_or("saw");
        wave_model(wave, num(inst, "fmRatio", 0.0), num(inst, "fmIndex", 0.0))
    }

    /// Pick a legacy waveform. The old name drives the voice again, so a stored
    /// model and vector figure are removed from the instrument.
    pub fn set_instrument_wave(&mut self, index: usize, wave: &str) {
        if !WAVES.contains(&wave) || index >= self.instrument_count() {
            return;
        }
        let inst = &mut self.json["instruments"][index];
        inst["wave"] = json!(wave);
        if let Some(obj) = inst.as_object_mut() {
            obj.remove("model");
            obj.remove("vector");
        }
    }

    /// Store a Plaits engine, keeping the current macros as its starting point.
    pub fn set_instrument_engine(&mut self, index: usize, engine: u64) {
        if index >= self.instrument_count() {
            return;
        }
        let mut model = self.instrument_model(index);
        model.engine = engine.min(23);
        let inst = &mut self.json["instruments"][index];
        if let Some(obj) = inst.as_object_mut() {
            obj.remove("vector");
        }
        inst["model"] = model.to_json();
    }

    /// Store a model macro (harmonics, timbre, morph, aux, decay, colour).
    pub fn set_instrument_model_macro(&mut self, index: usize, key: &str, value: f64) {
        if index >= self.instrument_count() {
            return;
        }
        let mut model = self.instrument_model(index);
        model.set_macro(key, value);
        let inst = &mut self.json["instruments"][index];
        if let Some(obj) = inst.as_object_mut() {
            obj.remove("vector");
        }
        inst["model"] = model.to_json();
    }

    /// The vector figure stored on an instrument, clamped to the shapes and
    /// ranges the host knows. `None` when the instrument uses a Plaits model or
    /// legacy wave.
    pub fn instrument_vector(&self, index: usize) -> Option<(usize, Vec<f64>)> {
        let v = self.json["instruments"].get(index)?.get("vector")?;
        if v.is_null() {
            return None;
        }
        let shape = v.get("shape").and_then(|x| x.as_f64()).filter(|x| x.is_finite())?;
        let shape = (shape.round() as i64).clamp(0, VECTOR_SHAPES.len() as i64 - 1) as usize;
        let raw = v.get("params").and_then(|p| p.as_array());
        let params = VECTOR_SHAPES[shape]
            .params
            .iter()
            .enumerate()
            .map(|(i, p)| {
                raw.and_then(|a| a.get(i))
                    .and_then(|x| x.as_f64())
                    .filter(|n| n.is_finite())
                    .map(|n| n.clamp(p.min, p.max))
                    .unwrap_or(p.def)
            })
            .collect();
        Some((shape, params))
    }

    /// The plugin id assigned to an instrument, when a hosted plugin renders
    /// it instead of the internal synth.
    pub fn instrument_plugin(&self, index: usize) -> Option<String> {
        self.json["instruments"]
            .get(index)?
            .get("plugin")
            .and_then(|v| v.as_str())
            .filter(|s| !s.is_empty())
            .map(String::from)
    }

    /// The opaque base64 patch saved for the instrument's plugin ("" when no
    /// patch has been captured yet).
    pub fn instrument_plugin_state(&self, index: usize) -> String {
        self.json["instruments"]
            .get(index)
            .and_then(|i| i.get("pluginState"))
            .and_then(|v| v.as_str())
            .unwrap_or("")
            .to_string()
    }

    pub fn set_instrument_plugin_state(&mut self, index: usize, data: &str) {
        let Some(inst) = self.json["instruments"].get_mut(index) else {
            return;
        };
        if data.is_empty() {
            if let Some(obj) = inst.as_object_mut() {
                obj.remove("pluginState");
            }
        } else {
            inst["pluginState"] = json!(data);
        }
    }

    /// Assign a hosted plugin to an instrument, or return it to the internal
    /// synth with `None`. A new plugin starts from its own defaults: the old
    /// plugin's saved patch is dropped, as in the HTML app. The stored model
    /// and vector stay, so the internal voice returns as it was.
    pub fn set_instrument_plugin(&mut self, index: usize, id: Option<&str>) {
        if index >= self.instrument_count() {
            return;
        }
        let inst = &mut self.json["instruments"][index];
        match id.filter(|s| !s.is_empty()) {
            Some(id) => {
                inst["plugin"] = json!(id);
                if let Some(obj) = inst.as_object_mut() {
                    obj.remove("pluginState");
                }
            }
            None => {
                if let Some(obj) = inst.as_object_mut() {
                    obj.remove("plugin");
                    obj.remove("pluginState");
                }
            }
        }
    }

    /// Pick a vector figure. The figure replaces the voice while it is stored;
    /// any earlier Plaits model is kept so switching back restores its macros.
    pub fn set_instrument_vector_shape(&mut self, index: usize, shape: usize) {
        if index >= self.instrument_count() {
            return;
        }
        let shape = shape.min(VECTOR_SHAPES.len() - 1);
        let params: Vec<f64> = VECTOR_SHAPES[shape].params.iter().map(|p| p.def).collect();
        let inst = &mut self.json["instruments"][index];
        inst["vector"] = json!({"shape": shape, "params": params});
    }

    /// Write one vector control, clamped to the shape's range.
    pub fn set_instrument_vector_param(&mut self, index: usize, param: usize, value: f64) {
        let Some((shape, mut params)) = self.instrument_vector(index) else {
            return;
        };
        let Some(spec) = VECTOR_SHAPES[shape].params.get(param) else {
            return;
        };
        if !value.is_finite() {
            return;
        }
        params[param] = value.clamp(spec.min, spec.max);
        self.json["instruments"][index]["vector"] = json!({"shape": shape, "params": params});
    }

    pub fn instrument_amp(&self, index: usize) -> AmpParams {
        let i = &self.json["instruments"][index];
        AmpParams {
            a: num(i, "attack", 0.004),
            d: num(i, "decay", 0.2),
            s: num(i, "sustain", 0.5),
            r: num(i, "release", 0.1),
            cutoff: num(i, "cutoff", 4000.0),
            res: num(i, "res", 0.2),
        }
    }

    /// Edit one envelope or filter field. The ranges match the HTML Sound card.
    pub fn set_instrument_amp(&mut self, index: usize, key: &str, value: f64) {
        if index >= self.instrument_count() || !value.is_finite() {
            return;
        }
        let (lo, hi) = match key {
            "attack" => (0.0, 2.0),
            "decay" => (0.0, 4.0),
            "sustain" => (0.0, 1.0),
            "release" => (0.0, 4.0),
            "cutoff" => (100.0, 16000.0),
            "res" => (0.0, 0.95),
            _ => return,
        };
        self.json["instruments"][index][key] = json!(value.clamp(lo, hi));
    }

    pub fn instrument_gain(&self, index: usize) -> f64 {
        num(&self.json["instruments"][index], "gain", 0.85)
    }

    pub fn set_instrument_gain(&mut self, index: usize, gain: f64) {
        if index >= self.instrument_count() || !gain.is_finite() {
            return;
        }
        self.json["instruments"][index]["gain"] = json!(gain.clamp(0.0, 1.2));
    }

    fn default_instrument(name: &str) -> Value {
        json!({
            "name": name,
            "source": "osc",
            "wave": "saw",
            "model": VoiceModel::default().to_json(),
            "attack": 0.005, "decay": 0.25, "sustain": 0.5, "release": 0.25,
            "cutoff": 4000.0, "res": 0.2, "gain": 0.8, "pan": 0.5,
            "fx": [], "zones": []
        })
    }

    pub fn add_instrument(&mut self, name: &str) -> usize {
        if !self.json.get("instruments").is_some_and(|v| v.is_array()) {
            self.json["instruments"] = json!([]);
        }
        let n = self.instrument_count();
        let name = if name.trim().is_empty() {
            format!("Instrument {}", n + 1)
        } else {
            name.trim().to_string()
        };
        self.json["instruments"]
            .as_array_mut()
            .unwrap()
            .push(Self::default_instrument(&name));
        n
    }

    pub fn duplicate_instrument(&mut self, index: usize) -> Option<usize> {
        if index >= self.instrument_count() {
            return None;
        }
        let mut copy = self.json["instruments"][index].clone();
        let name = format!("{} copy", self.instrument_name(index));
        copy["name"] = json!(name);
        let at = self.instrument_count();
        self.json["instruments"].as_array_mut()?.push(copy);
        Some(at)
    }

    /// Remove an instrument and clear or renumber every cell that names it.
    pub fn remove_instrument(&mut self, index: usize) -> bool {
        let count = self.instrument_count();
        if index >= count || count <= 1 {
            return false;
        }
        if let Some(arr) = self.json["instruments"].as_array_mut() {
            arr.remove(index);
        }
        for p in 0..self.pattern_count() {
            let rows = self.pattern_rows(p);
            let tracks = self.track_count(p);
            for r in 0..rows {
                for tr in 0..tracks {
                    let cell = &mut self.json["patterns"][p]["rows"][r][tr];
                    let Some(inst) = cell.get("inst").and_then(|v| v.as_u64()) else {
                        continue;
                    };
                    let inst = inst as usize;
                    if inst == index {
                        cell["note"] = Value::Null;
                        cell["inst"] = Value::Null;
                    } else if inst > index {
                        cell["inst"] = json!(inst - 1);
                    }
                }
            }
            // Instrument curves follow the same renumbering; track curves keep
            // their track owner, which shares the `inst` field in the JSON.
            let mut drop_automation = false;
            if let Some(list) = self.json["patterns"][p]
                .get_mut("automation")
                .and_then(|v| v.as_array_mut())
            {
                list.retain_mut(|entry| {
                    let Some(obj) = entry.as_object_mut() else {
                        return true;
                    };
                    let Some(target) = obj
                        .get("target")
                        .and_then(|v| v.as_str())
                        .and_then(AutoTarget::from_id)
                    else {
                        return true;
                    };
                    if target.is_track_target() {
                        return true;
                    }
                    let Some(inst) = obj.get("inst").and_then(|v| v.as_u64()) else {
                        return true;
                    };
                    let inst = inst as usize;
                    if inst == index {
                        return false;
                    }
                    if inst > index {
                        obj.insert("inst".to_string(), json!(inst - 1));
                    }
                    true
                });
                drop_automation = list.is_empty();
            }
            if drop_automation {
                if let Some(obj) = self.json["patterns"][p].as_object_mut() {
                    obj.remove("automation");
                }
            }
        }
        true
    }

    // --------------------------------------------------------- modulation

    pub fn default_mod() -> Value {
        json!({
            "sources": [
                { "kind": 0, "wave": 0, "rate": 2.0, "a": 0.01, "d": 0.3, "s": 0.4, "r": 0.4, "smooth": 0.3, "bipolar": true },
                { "kind": 1, "wave": 0, "rate": 0.4, "a": 0.01, "d": 0.3, "s": 0.4, "r": 0.4, "smooth": 0.3, "bipolar": true },
                { "kind": 2, "wave": 0, "rate": 1.0, "a": 0.01, "d": 0.35, "s": 0.3, "r": 0.4, "smooth": 0.0, "bipolar": false },
                { "kind": 3, "wave": 0, "rate": 6.0, "a": 0.01, "d": 0.3, "s": 0.4, "r": 0.4, "smooth": 0.35, "bipolar": true },
                { "kind": 4, "wave": 0, "rate": 1.0, "a": 0.01, "d": 0.3, "s": 0.4, "r": 0.4, "smooth": 0.0, "bipolar": false }
            ],
            "routes": []
        })
    }

    /// Clamp a modulation matrix to the same shape and ranges the web app uses.
    pub fn normalize_mod(raw: Option<&Value>) -> Value {
        let base = Self::default_mod();
        let mut out = base.clone();
        for i in 0..5 {
            let b = &base["sources"][i];
            let s = raw
                .and_then(|m| m.get("sources"))
                .and_then(|v| v.as_array())
                .and_then(|a| a.get(i))
                .filter(|s| s.is_object());
            let src = &mut out["sources"][i];
            let get = |key: &str, fallback: f64| -> f64 {
                s.map(|v| num(v, key, fallback)).unwrap_or(fallback)
            };
            src["kind"] = json!(i);
            src["wave"] = json!(get("wave", num(b, "wave", 0.0)).round().clamp(0.0, 7.0) as u64);
            src["rate"] = json!(get("rate", num(b, "rate", 1.0)).clamp(0.01, 40.0));
            src["a"] = json!(get("a", num(b, "a", 0.01)).clamp(0.001, 8.0));
            src["d"] = json!(get("d", num(b, "d", 0.3)).clamp(0.001, 8.0));
            src["s"] = json!(get("s", num(b, "s", 0.4)).clamp(0.0, 1.0));
            src["r"] = json!(get("r", num(b, "r", 0.4)).clamp(0.001, 8.0));
            src["smooth"] = json!(get("smooth", num(b, "smooth", 0.0)).clamp(0.0, 1.0));
            src["bipolar"] = json!(s
                .and_then(|v| v.get("bipolar"))
                .and_then(|v| v.as_bool())
                .unwrap_or(flag(b, "bipolar", true)));
        }
        let mut routes = Vec::new();
        if let Some(list) = raw
            .and_then(|m| m.get("routes"))
            .and_then(|v| v.as_array())
        {
            for r in list.iter().filter(|r| r.is_object()).take(24) {
                let mut route = r.clone();
                route["src"] = json!(r
                    .get("src")
                    .and_then(|v| v.as_i64())
                    .unwrap_or(-1)
                    .clamp(-1, 4));
                route["dest"] = json!(r
                    .get("dest")
                    .and_then(|v| v.as_u64())
                    .unwrap_or(0)
                    .min(MOD_DESTS.len() as u64 - 1));
                route["amount"] = json!(num(r, "amount", 0.0).clamp(-1.0, 1.0));
                route["by"] = json!(r
                    .get("by")
                    .and_then(|v| v.as_i64())
                    .unwrap_or(-1)
                    .clamp(-1, 4));
                routes.push(route);
            }
        }
        out["routes"] = Value::Array(routes);
        out
    }

    pub fn mod_json(&self, index: usize) -> Value {
        let raw = self.json["instruments"].get(index).and_then(|i| i.get("mod"));
        Self::normalize_mod(raw)
    }

    pub fn set_mod_json(&mut self, index: usize, value: &Value) {
        if index < self.instrument_count() {
            self.json["instruments"][index]["mod"] = Self::normalize_mod(Some(value));
        }
    }

    pub fn mod_message(&self, index: usize) -> Value {
        let mut m = self.mod_json(index);
        m["t"] = json!("mod");
        m["inst"] = json!(index);
        m
    }

    // ----------------------------------------------------------- sample bank

    pub fn sample_ids(&self) -> Vec<String> {
        let mut ids: Vec<String> = self
            .json
            .get("samples")
            .and_then(|v| v.as_object())
            .map(|m| m.keys().cloned().collect())
            .unwrap_or_default();
        ids.sort();
        ids
    }

    pub fn sample_meta(&self, id: &str) -> Option<SampleMeta> {
        let s = self.json.get("samples")?.get(id)?;
        let ch = s.get("ch").and_then(|v| v.as_u64()).unwrap_or(1).clamp(1, 2) as usize;
        let rate = num(s, "rate", 48000.0);
        let bytes = decoded_len(s.get("d").and_then(|v| v.as_str()).unwrap_or(""));
        let frames = bytes / 4 / ch;
        Some(SampleMeta { rate, ch, frames })
    }

    /// One `on` message for a note played on an audition voice track. `voice`
    /// is an offset above `AUDITION_TRACK`; `sample` carries the matching zone
    /// payload for sample instruments.
    fn live_note_json(
        &self,
        inst: usize,
        voice: usize,
        degree: f64,
        vel: f64,
        filt: &Value,
        src: u64,
    ) -> Option<Value> {
        if voice >= AUDITION_VOICES {
            return None;
        }
        let hz = self.degree_to_hz(degree);
        if !(hz.is_finite() && hz > 0.0) {
            return None;
        }
        let sample = note_sample(self, inst, degree, hz, vel * 64.0, None);
        Some(json!({
            "t": "on", "at": 0, "inst": inst, "trk": AUDITION_TRACK + voice,
            "hz": hz, "vel": vel, "gate": 0,
            "filt": filt, "src": src, "sample": sample,
        }))
    }

    /// Live note messages for the chord wheel's hover audition. Each voice
    /// takes its own audition track above the song's tracks, so a held chord
    /// does not release itself and never touches the song or its mute/solo.
    pub fn audition_note_messages(&self, inst: usize, degrees: &[f64], vel: f64) -> Vec<Value> {
        let mut out = Vec::new();
        if inst >= self.instrument_count() {
            return out;
        }
        let vel = vel.clamp(0.01, 1.0);
        let src = if self.instrument_is_sample(inst) { 1 } else { 0 };
        let filt = filter_chain(self, inst);
        let valid: Vec<f64> = degrees
            .iter()
            .filter_map(|deg| {
                let hz = self.degree_to_hz(*deg);
                (hz.is_finite() && hz > 0.0).then_some(*deg)
            })
            .take(AUDITION_VOICES)
            .collect();
        for (i, degree) in valid.into_iter().enumerate() {
            if let Some(msg) = self.live_note_json(inst, i, degree, vel, &filt, src) {
                out.push(msg);
            }
        }
        out
    }

    /// One live note from a MIDI controller on its own audition voice track.
    pub fn live_note_message(&self, inst: usize, voice: usize, degree: f64, vel: f64) -> Option<Value> {
        if inst >= self.instrument_count() || voice >= AUDITION_VOICES {
            return None;
        }
        let vel = vel.clamp(0.01, 1.0);
        let src = if self.instrument_is_sample(inst) { 1 } else { 0 };
        let filt = filter_chain(self, inst);
        self.live_note_json(inst, voice, degree, vel, &filt, src)
    }

    /// Release one audition voice track.
    pub fn live_note_off_message(&self, inst: usize, voice: usize) -> Value {
        json!({
            "t": "off", "at": 0, "inst": inst,
            "trk": AUDITION_TRACK + voice.min(AUDITION_VOICES - 1), "gate": 0,
        })
    }

    /// Release the voices started by `audition_note_messages`.
    pub fn audition_off_messages(&self, inst: usize, voices: usize) -> Vec<Value> {
        (0..voices.min(AUDITION_VOICES))
            .map(|i| self.live_note_off_message(inst, i))
            .collect()
    }

    /// Messages that load every inline sample into the host bank.
    pub fn sample_messages(&self) -> Vec<Value> {
        let mut out = Vec::new();
        let Some(map) = self.json.get("samples").and_then(|v| v.as_object()) else {
            return out;
        };
        for (key, s) in map {
            let Some(d) = s.get("d").and_then(|v| v.as_str()).filter(|d| !d.is_empty()) else {
                continue;
            };
            out.push(json!({
                "t": "smp",
                "id": s.get("id").and_then(|v| v.as_str()).unwrap_or(key),
                "rate": num(s, "rate", 48000.0),
                "ch": s.get("ch").and_then(|v| v.as_u64()).unwrap_or(1).clamp(1, 2),
                "d": d,
            }));
        }
        out
    }

    pub fn zone_count(&self, instrument: usize) -> usize {
        self.json["instruments"][instrument]
            .get("zones")
            .and_then(|v| v.as_array())
            .map(|a| a.len())
            .unwrap_or(0)
    }

    /// Add a simple full-range zone for one sample and make the instrument a
    /// sampler if it was not one yet.
    pub fn add_zone(&mut self, instrument: usize, sample_id: &str) -> bool {
        if instrument >= self.instrument_count()
            || self.sample_meta(sample_id).is_none()
        {
            return false;
        }
        let hi = (self.json["tuning"]["divisions"].as_f64().unwrap_or(12.0) * 5.0)
            .max(60.0)
            .round() as u64;
        let inst = &mut self.json["instruments"][instrument];
        inst["source"] = json!("sample");
        if !inst.get("zones").is_some_and(|v| v.is_array()) {
            inst["zones"] = json!([]);
        }
        inst["zones"].as_array_mut().unwrap().push(json!({
            "sampleId": sample_id, "lo": 0, "hi": hi, "root": 36, "mute": false,
            "gain": 0.0, "tune": 0.0, "velLo": 0, "velHi": 127,
            "start": 0, "end": 0, "loop": { "on": false, "start": 0, "end": 0 }
        }));
        true
    }

    // -------------------------------------------------------------- tuning

    /// The song's tuning as a typed value. Unknown or malformed fields fall
    /// back so a project always stays playable.
    pub fn tuning(&self) -> crate::tuning::Tuning {
        crate::tuning::Tuning::from_project_json(&self.json["tuning"])
    }

    /// Replace the song's whole tuning, including steps and a keyboard map.
    pub fn set_tuning(&mut self, tuning: &crate::tuning::Tuning) {
        self.json["tuning"] = tuning.to_json();
    }

    /// The host message for the song's tuning. Scheduled notes carry their
    /// degree, so the host re-pitches every note still in its queue when this
    /// arrives during playback.
    pub fn tuning_message(&self) -> Value {
        let mut msg = self.tuning().to_json();
        msg["t"] = json!("tuning");
        msg
    }

    pub fn tuning_name(&self) -> String {
        self.json["tuning"]
            .get("name")
            .and_then(|v| v.as_str())
            .unwrap_or("12-EDO")
            .to_string()
    }

    pub fn tuning_divisions(&self) -> f64 {
        self.json["tuning"]
            .get("divisions")
            .and_then(|v| v.as_f64())
            .filter(|d| *d > 0.0)
            .unwrap_or(12.0)
    }

    pub fn tuning_period_cents(&self) -> f64 {
        num(&self.json["tuning"], "periodCents", 1200.0)
    }

    pub fn tuning_root_hz(&self) -> f64 {
        num(&self.json["tuning"], "rootHz", 16.351597831287414)
    }

    /// True when the tuning uses an explicit list of scale steps instead of
    /// equal divisions.
    pub fn tuning_has_steps(&self) -> bool {
        self.json["tuning"]
            .get("steps")
            .and_then(|v| v.as_array())
            .is_some_and(|s| !s.is_empty())
    }

    /// True for plain 12-tone equal temperament, where note names are honest.
    pub fn tuning_is_12edo(&self) -> bool {
        !self.tuning_has_steps() && (self.tuning_divisions() - 12.0).abs() < 1e-9
    }

    /// Rename the tuning without changing its pitches.
    pub fn set_tuning_name(&mut self, name: &str) {
        if !self.json["tuning"].is_object() {
            self.json["tuning"] = json!({});
        }
        let name = name.trim();
        if !name.is_empty() {
            self.json["tuning"]["name"] = json!(name);
        }
    }

    /// Switch to `divisions` equal steps per period. Clears any explicit scale
    /// steps, resets the period to 1200 cents and names the tuning `<n>-EDO`.
    /// The root frequency is kept.
    pub fn set_tuning_edo(&mut self, divisions: f64) {
        let divisions = divisions.round().clamp(1.0, crate::tuning::MAX_EDO as f64);
        if !self.json["tuning"].is_object() {
            self.json["tuning"] = json!({});
        }
        let name = format!("{:.0}-EDO", divisions);
        let tuning = &mut self.json["tuning"];
        tuning["name"] = json!(name);
        tuning["type"] = json!("edo");
        tuning["divisions"] = json!(divisions);
        tuning["periodCents"] = json!(1200.0);
        if tuning.get("rootHz").and_then(|v| v.as_f64()).is_none() {
            tuning["rootHz"] = json!(16.351597831287414);
        }
        tuning["steps"] = Value::Null;
    }

    pub fn set_tuning_root_hz(&mut self, hz: f64) {
        if !self.json["tuning"].is_object() {
            self.json["tuning"] = json!({});
        }
        self.json["tuning"]["rootHz"] = json!(hz.clamp(1.0, 20000.0));
    }

    pub fn set_tuning_period_cents(&mut self, cents: f64) {
        if !self.json["tuning"].is_object() {
            self.json["tuning"] = json!({});
        }
        self.json["tuning"]["periodCents"] = json!(cents.clamp(60.0, 4800.0));
    }

    /// Cents above the root for a tracker degree in the loaded tuning.
    pub fn degree_to_hz(&self, degree: f64) -> f64 {
        let tuning = &self.json["tuning"];
        let root = tuning
            .get("rootHz")
            .and_then(|v| v.as_f64())
            .filter(|v| v.is_finite() && *v > 0.0)
            .unwrap_or(16.351597831287414);
        let cents = crate::tuning::cents_from_value(tuning, degree);
        root * 2f64.powf(cents / 1200.0)
    }

    /// Cents above the tuning root for a tracker degree.
    pub fn degree_to_cents(&self, degree: f64) -> f64 {
        crate::tuning::cents_from_value(&self.json["tuning"], degree)
    }

    /// Degrees in one octave, used by the computer-keyboard note map.
    pub fn degrees_per_octave(&self) -> f64 {
        let tuning = &self.json["tuning"];
        if let Some(steps) = tuning.get("steps").and_then(|v| v.as_array()) {
            if !steps.is_empty() {
                return steps.len() as f64;
            }
        }
        tuning
            .get("divisions")
            .and_then(|v| v.as_f64())
            .filter(|d| *d > 0.0)
            .unwrap_or(12.0)
    }

    /// Tracker degree a MIDI key plays, or `None` when a loaded `.kbm` map
    /// leaves that key silent. Without a map, MIDI C-1 (key 0) is the tuning
    /// root and each key sits as far above it as an equal twelve-tone key
    /// would; keys below the root stay on degree 0.
    pub fn midi_note_to_degree_opt(&self, note: i32) -> Option<f64> {
        crate::tuning::note_to_degree(&self.tuning(), note)
    }

    /// Backwards-compatible numeric map: unmapped keys return -1.
    pub fn midi_note_to_degree(&self, note: i32) -> f64 {
        self.midi_note_to_degree_opt(note).unwrap_or(-1.0)
    }

    // ---------------------------------------------------------------- cells

    /// One cell's note, or None when empty or not a number.
    pub fn cell_note(&self, pattern: usize, row: usize, track: usize) -> Option<f64> {
        self.json["patterns"][pattern]["rows"][row][track]
            .get("note")
            .and_then(|v| v.as_f64())
    }

    /// Every note a cell sounds: the root note plus any extra chord voices,
    /// in order and without duplicates or negative sentinels. Mirrors the HTML
    /// `cellNotes` helper so one-cell chords play all their voices.
    pub fn cell_notes(&self, pattern: usize, row: usize, track: usize) -> Vec<f64> {
        let Some(note) = self.cell_note(pattern, row, track) else {
            return Vec::new();
        };
        if !note.is_finite() || note < 0.0 {
            return Vec::new();
        }
        let mut out = vec![note];
        if let Some(chord) = self.json["patterns"][pattern]["rows"][row][track]
            .get("chord")
            .and_then(|v| v.as_array())
        {
            for n in chord {
                let Some(n) = n.as_f64() else {
                    continue;
                };
                if !n.is_finite() || n < 0.0 {
                    continue;
                }
                if !out.iter().any(|x| (*x - n).abs() < 1e-9) {
                    out.push(n);
                }
            }
        }
        out
    }

    pub fn cell_inst(&self, pattern: usize, row: usize, track: usize) -> Option<u64> {
        self.json["patterns"][pattern]["rows"][row][track]
            .get("inst")
            .and_then(|v| v.as_u64())
    }

    pub fn cell_vol(&self, pattern: usize, row: usize, track: usize) -> Option<u64> {
        self.json["patterns"][pattern]["rows"][row][track]
            .get("vol")
            .and_then(|v| v.as_u64())
    }

    pub fn cell_fx(&self, pattern: usize, row: usize, track: usize) -> Option<u64> {
        self.json["patterns"][pattern]["rows"][row][track]
            .get("fx")
            .and_then(|v| v.as_u64())
    }

    fn cell_mut(&mut self, pattern: usize, row: usize, track: usize) -> Option<&mut Value> {
        self.json["patterns"]
            .get_mut(pattern)?
            .get_mut("rows")?
            .as_array_mut()?
            .get_mut(row)?
            .as_array_mut()?
            .get_mut(track)
    }

    /// Write a note at one cell. `inst` is the current instrument, and a new
    /// note gets a default volume when that cell has none.
    pub fn set_note(
        &mut self,
        pattern: usize,
        row: usize,
        track: usize,
        degree: f64,
        inst: u64,
    ) -> bool {
        let Some(cell) = self.cell_mut(pattern, row, track) else {
            return false;
        };
        if !cell.is_object() {
            *cell = empty_cell();
        }
        // A typed note replaces the whole cell voicing, not only its root.
        if let Some(obj) = cell.as_object_mut() {
            obj.remove("chord");
            obj.remove("voiceSpan");
        }
        cell["note"] = json!(degree);
        if degree < 0.0 {
            // Note off / cut: like the HTML grid, keep the instrument and volume.
            return true;
        }
        cell["inst"] = json!(inst);
        if cell.get("vol").is_none_or(|v| v.is_null()) {
            cell["vol"] = json!(48);
        }
        true
    }

    pub fn set_cell_inst(&mut self, pattern: usize, row: usize, track: usize, inst: Option<u64>) -> bool {
        let Some(cell) = self.cell_mut(pattern, row, track) else {
            return false;
        };
        if !cell.is_object() {
            *cell = empty_cell();
        }
        cell["inst"] = match inst {
            Some(i) => json!(i),
            None => Value::Null,
        };
        true
    }

    pub fn set_cell_vol(&mut self, pattern: usize, row: usize, track: usize, vol: Option<u64>) -> bool {
        let Some(cell) = self.cell_mut(pattern, row, track) else {
            return false;
        };
        if !cell.is_object() {
            *cell = empty_cell();
        }
        cell["vol"] = match vol {
            Some(v) => json!(v.min(0x7f)),
            None => Value::Null,
        };
        true
    }

    /// Remove the note from one cell and keep its effect bytes.
    pub fn clear_note(&mut self, pattern: usize, row: usize, track: usize) -> bool {
        let Some(cell) = self.cell_mut(pattern, row, track) else {
            return false;
        };
        if !cell.is_object() {
            *cell = empty_cell();
        }
        cell["note"] = Value::Null;
        cell["inst"] = Value::Null;
        if let Some(obj) = cell.as_object_mut() {
            obj.remove("chord");
            obj.remove("voiceSpan");
        }
        true
    }

    /// Clear every note on one track of a pattern.
    pub fn clear_track(&mut self, pattern: usize, track: usize) -> bool {
        let rows = self.pattern_rows(pattern);
        let mut changed = false;
        for row in 0..rows {
            let has = self.cell_note(pattern, row, track).is_some()
                || self.cell_inst(pattern, row, track).is_some()
                || self.cell_vol(pattern, row, track).is_some();
            if has && self.clear_note(pattern, row, track) {
                let _ = self.set_cell_vol(pattern, row, track, None);
                changed = true;
            }
        }
        changed
    }

    // ------------------------------------------------------- piano roll model

    pub fn cell_value(&self, pattern: usize, row: usize, track: usize) -> Option<&Value> {
        self.json["patterns"]
            .get(pattern)?
            .get("rows")?
            .as_array()?
            .get(row)?
            .as_array()?
            .get(track)
    }

    pub fn cell_has_timing(&self, pattern: usize, row: usize, track: usize) -> bool {
        self.cell_value(pattern, row, track).is_some_and(|cell| {
            ["at", "len", "dup"]
                .iter()
                .any(|k| cell.get(*k).is_some_and(|v| !v.is_null()))
        })
    }

    pub fn set_track_voices(&mut self, track: usize, voices: usize) -> bool {
        let Some(t) = self.json["tracks"].get_mut(track) else {
            return false;
        };
        if !t.is_object() {
            return false;
        }
        t["voices"] = json!(voices.clamp(1, MAX_VOICES));
        true
    }

    pub fn instrument_mono(&self, inst: usize) -> bool {
        self.json["instruments"]
            .get(inst)
            .and_then(|i| i.get("mono"))
            .and_then(|v| v.as_bool())
            .unwrap_or(false)
    }

    /// Swing delay in ticks. Every odd row is late by a fraction of a row;
    /// a track's own swing overrides the song's.
    pub fn swing_ticks(&self, track: usize, row: usize) -> f64 {
        if row % 2 == 0 {
            return 0.0;
        }
        let amount = self.json["tracks"]
            .get(track)
            .and_then(|t| t.get("swing"))
            .and_then(|v| v.as_f64())
            .or_else(|| self.json.get("swing").and_then(|v| v.as_f64()))
            .unwrap_or(0.0)
            .clamp(0.0, 0.75);
        if amount <= 0.0 {
            return 0.0;
        }
        amount * self.speed().max(1.0) * 0.5
    }

    pub fn cell_start_ticks(&self, pattern: usize, row: usize, track: usize) -> i64 {
        self.cell_value(pattern, row, track)
            .map(|c| cell_start_ticks(c, self.speed()))
            .unwrap_or(0)
    }

    pub fn cell_len_ticks(&self, pattern: usize, row: usize, track: usize) -> Option<i64> {
        self.cell_value(pattern, row, track)
            .and_then(cell_length_ticks)
    }

    /// The exact place a row's event starts, including micro-time and swing.
    pub fn start_of_row(&self, pattern: usize, track: usize, row: usize) -> f64 {
        let speed = self.speed().max(1.0);
        let at = self.cell_start_ticks(pattern, row, track) as f64;
        row as f64 + (at + self.swing_ticks(track, row)) / speed
    }

    /// The next row on this track that starts any event, or the pattern end.
    pub fn next_event_row(&self, pattern: usize, track: usize, row: usize) -> usize {
        let rows = self.pattern_rows(pattern);
        for r in row + 1..rows {
            if self.cell_note(pattern, r, track).is_some() {
                return r;
            }
        }
        rows
    }

    /// Earliest row a head may move to: one row after the previous event.
    pub fn start_row_floor(&self, pattern: usize, track: usize, row: usize) -> usize {
        for r in (0..row).rev() {
            if self.cell_note(pattern, r, track).is_some() {
                return r + 1;
            }
        }
        0
    }

    /// End of one event's bar: its explicit gate, else the next event on its
    /// track, else the pattern end.
    pub fn bar_end_at(&self, pattern: usize, track: usize, row: usize) -> f64 {
        let speed = self.speed().max(1.0);
        let start = self.start_of_row(pattern, track, row);
        if let Some(len) = self.cell_len_ticks(pattern, row, track) {
            return start + len as f64 / speed;
        }
        let rows = self.pattern_rows(pattern);
        for r in row + 1..rows {
            if self.cell_note(pattern, r, track).is_some() {
                return self.start_of_row(pattern, track, r);
            }
        }
        rows as f64
    }

    pub fn set_cell_len_raw(&mut self, pattern: usize, row: usize, track: usize, len: Option<i64>) -> bool {
        let Some(cell) = self.cell_mut(pattern, row, track) else {
            return false;
        };
        if !cell.is_object() {
            *cell = empty_cell();
        }
        match len {
            Some(l) => cell["len"] = json!(l.max(1)),
            None => {
                if let Some(o) = cell.as_object_mut() {
                    o.remove("len");
                }
            }
        }
        true
    }

    /// Add one note to a cell's chord, raising the track's voice limit to fit.
    pub fn add_cell_note(&mut self, pattern: usize, row: usize, track: usize, degree: f64) -> AddNote {
        let d = degree.round();
        if !d.is_finite() || d < 0.0 {
            return AddNote::Full;
        }
        let notes = self.cell_notes(pattern, row, track);
        if notes.iter().any(|n| (*n - d).abs() < 1e-9) {
            return AddNote::Present;
        }
        if notes.len() >= MAX_VOICES {
            return AddNote::Full;
        }
        if notes.is_empty() {
            let Some(cell) = self.cell_mut(pattern, row, track) else {
                return AddNote::Full;
            };
            if !cell.is_object() {
                *cell = empty_cell();
            }
            cell["note"] = json!(d);
            if let Some(o) = cell.as_object_mut() {
                o.remove("chord");
                o.remove("voiceSpan");
            }
            return AddNote::Added;
        }
        let voices = self.track_voices(track);
        if notes.len() >= voices {
            self.set_track_voices(track, (notes.len() + 1).min(MAX_VOICES));
        }
        let Some(cell) = self.cell_mut(pattern, row, track) else {
            return AddNote::Full;
        };
        if !cell.is_object() {
            *cell = empty_cell();
        }
        if cell.get("note").and_then(|v| v.as_f64()).is_none() {
            cell["note"] = json!(notes[0]);
        }
        if let Some(o) = cell.as_object_mut() {
            let mut chord: Vec<Value> = o
                .get("chord")
                .and_then(|v| v.as_array())
                .cloned()
                .unwrap_or_default();
            chord.push(json!(d));
            o.insert("chord".to_string(), Value::Array(chord));
        }
        AddNote::Added
    }

    /// Write one note on any row and track without moving the cursor. Keeps the
    /// cell's instrument, volume and effect; a gate-only cell loses its old
    /// timing so the new note does not inherit the wrong gate.
    pub fn write_note_at(
        &mut self,
        pattern: usize,
        row: usize,
        track: usize,
        degree: f64,
        inst: u64,
        len: Option<i64>,
    ) -> AddNote {
        if self.cell_value(pattern, row, track).is_none() {
            return AddNote::Full;
        }
        if !degree.is_finite() || degree < 0.0 {
            return AddNote::Full;
        }
        let had_notes = !self.cell_notes(pattern, row, track).is_empty();
        let result = self.add_cell_note(pattern, row, track, degree);
        if result != AddNote::Added {
            return result;
        }
        if let Some(cell) = self.cell_mut(pattern, row, track) {
            if !cell.is_object() {
                *cell = empty_cell();
            }
            if cell.get("inst").is_none_or(|v| v.is_null()) {
                cell["inst"] = json!(inst);
            }
            if !had_notes {
                if let Some(o) = cell.as_object_mut() {
                    o.remove("at");
                    o.remove("len");
                    o.remove("dup");
                }
            }
            if let Some(l) = len {
                cell["len"] = json!(l.max(1));
            }
        }
        AddNote::Added
    }

    /// Remove one voice from a cell without clearing its lane values. The
    /// primary note hands over to the next chord voice; the last voice leaving
    /// also clears timing that belongs to it.
    pub fn detach_note(&mut self, pattern: usize, row: usize, track: usize, degree: f64) -> bool {
        let Some(cell) = self.cell_mut(pattern, row, track) else {
            return false;
        };
        if !cell.is_object() {
            return false;
        }
        let mut changed = false;
        if cell
            .get("note")
            .and_then(|v| v.as_f64())
            .is_some_and(|n| (n - degree).abs() < 0.5)
        {
            let mut chord: Vec<Value> = cell
                .get("chord")
                .and_then(|v| v.as_array())
                .cloned()
                .unwrap_or_default();
            if chord.is_empty() {
                cell["note"] = Value::Null;
            } else {
                let first = chord.remove(0);
                cell["note"] = first;
                if chord.is_empty() {
                    if let Some(o) = cell.as_object_mut() {
                        o.remove("chord");
                    }
                } else {
                    cell["chord"] = Value::Array(chord);
                }
            }
            changed = true;
        } else if let Some(mut chord) = cell.get("chord").and_then(|v| v.as_array()).cloned() {
            if let Some(at) = chord
                .iter()
                .position(|v| v.as_f64().is_some_and(|n| (n - degree).abs() < 0.5))
            {
                chord.remove(at);
                if chord.is_empty() {
                    if let Some(o) = cell.as_object_mut() {
                        o.remove("chord");
                    }
                } else {
                    cell["chord"] = Value::Array(chord);
                }
                changed = true;
            }
        }
        if changed {
            let no_root = cell
                .get("note")
                .and_then(|v| v.as_f64())
                .is_none_or(|n| n < 0.0);
            let no_chord = cell
                .get("chord")
                .and_then(|v| v.as_array())
                .is_none_or(|a| a.is_empty());
            if no_root && no_chord {
                if let Some(o) = cell.as_object_mut() {
                    o.remove("at");
                    o.remove("len");
                    o.remove("dup");
                }
            }
        }
        changed
    }

    /// Erase one note (or every note and gate in the cell when no degree is
    /// named). Keeps the cell's instrument, volume and effect.
    pub fn remove_note_at(
        &mut self,
        pattern: usize,
        row: usize,
        track: usize,
        degree: Option<f64>,
    ) -> bool {
        if let Some(d) = degree {
            return self.detach_note(pattern, row, track, d);
        }
        let Some(cell) = self.cell_mut(pattern, row, track) else {
            return false;
        };
        if !cell.is_object() {
            return false;
        }
        let has_note = cell.get("note").is_some_and(|v| !v.is_null());
        let has_chord = cell
            .get("chord")
            .and_then(|v| v.as_array())
            .is_some_and(|a| !a.is_empty());
        let has_timing = ["at", "len", "dup"]
            .iter()
            .any(|k| cell.get(*k).is_some_and(|v| !v.is_null()));
        if !(has_note || has_chord || has_timing) {
            return false;
        }
        cell["note"] = Value::Null;
        if let Some(o) = cell.as_object_mut() {
            o.remove("chord");
            o.remove("voiceSpan");
            o.remove("at");
            o.remove("len");
            o.remove("dup");
        }
        true
    }

    /// Erase several voices as one edit. Returns how many voices left.
    pub fn remove_notes_at(&mut self, pattern: usize, notes: &[(usize, usize, f64)]) -> usize {
        let mut removed = 0;
        for (row, track, degree) in notes {
            if self.detach_note(pattern, *row, *track, *degree) {
                removed += 1;
            }
        }
        removed
    }

    /// Transpose several voices while keeping each voice's place in its chord.
    /// A voice that lands on a pitch already kept is dropped.
    pub fn transpose_notes_at(
        &mut self,
        pattern: usize,
        notes: &[(usize, usize, f64)],
        delta: f64,
    ) -> usize {
        if delta == 0.0 || !delta.is_finite() {
            return 0;
        }
        let max = self.tuning_divisions() * 12.0;
        let mut by_cell: std::collections::BTreeMap<(usize, usize), Vec<f64>> =
            std::collections::BTreeMap::new();
        for (row, track, degree) in notes {
            by_cell.entry((*row, *track)).or_default().push(*degree);
        }
        let mut changed = 0;
        for ((row, track), degrees) in by_cell {
            let voices = self.cell_notes(pattern, row, track);
            if voices.is_empty() {
                continue;
            }
            let mut next: Vec<f64> = Vec::new();
            let mut cell_changed = 0;
            for voice in voices {
                let selected = degrees.iter().any(|d| (d - voice).abs() < 0.5);
                let pitch = if selected {
                    (voice + delta).clamp(0.0, max)
                } else {
                    voice
                };
                if selected && (pitch - voice).abs() > 1e-9 {
                    cell_changed += 1;
                }
                if !next.iter().any(|n| (*n - pitch).abs() < 1e-9) {
                    next.push(pitch);
                }
            }
            if cell_changed == 0 {
                continue;
            }
            if let Some(cell) = self.cell_mut(pattern, row, track) {
                if !cell.is_object() {
                    *cell = empty_cell();
                }
                cell["note"] = json!(next[0]);
                if next.len() > 1 {
                    let chord: Vec<Value> = next[1..].iter().map(|n| json!(n)).collect();
                    cell["chord"] = Value::Array(chord);
                } else if let Some(o) = cell.as_object_mut() {
                    o.remove("chord");
                }
                changed += cell_changed;
            }
        }
        changed
    }

    /// Move one voice to another row and pitch, keeping the cell's instrument,
    /// volume and effect. On a polyphonic destination the voice joins the chord;
    /// on a monophonic one it replaces what was there.
    pub fn move_note_at(
        &mut self,
        pattern: usize,
        from_row: usize,
        from_track: usize,
        from_degree: f64,
        to_row: usize,
        to_track: usize,
        to_degree: f64,
        fallback_inst: Option<u64>,
    ) -> bool {
        if !to_degree.is_finite() || to_degree < 0.0 {
            return false;
        }
        if self.cell_value(pattern, from_row, from_track).is_none()
            || self.cell_value(pattern, to_row, to_track).is_none()
        {
            return false;
        }
        let from_notes = self.cell_notes(pattern, from_row, from_track);
        if !from_notes.iter().any(|n| (n - from_degree).abs() < 0.5) {
            return false;
        }
        let target_degree = to_degree.round();
        let same_cell = from_row == to_row && from_track == to_track;
        if same_cell {
            if (from_degree - target_degree).abs() < 1e-9 {
                return false;
            }
            if from_notes.iter().any(|n| (n - target_degree).abs() < 0.5) {
                self.detach_note(pattern, from_row, from_track, from_degree);
            } else {
                let Some(cell) = self.cell_mut(pattern, from_row, from_track) else {
                    return false;
                };
                let is_root = cell
                    .get("note")
                    .and_then(|v| v.as_f64())
                    .is_some_and(|n| (n - from_degree).abs() < 0.5);
                if is_root {
                    cell["note"] = json!(target_degree);
                } else if let Some(chord) = cell.get_mut("chord").and_then(|v| v.as_array_mut()) {
                    if let Some(entry) = chord
                        .iter_mut()
                        .find(|v| v.as_f64().is_some_and(|n| (n - from_degree).abs() < 0.5))
                    {
                        *entry = json!(target_degree);
                    } else {
                        return false;
                    }
                } else {
                    return false;
                }
            }
            return true;
        }
        let target_notes = self.cell_notes(pattern, to_row, to_track);
        if target_notes.iter().any(|n| (n - target_degree).abs() < 0.5) {
            self.detach_note(pattern, from_row, from_track, from_degree);
            return true;
        }
        let voices = self.track_voices(to_track);
        let inst = self
            .cell_inst(pattern, to_row, to_track)
            .or_else(|| self.cell_inst(pattern, from_row, from_track))
            .or(fallback_inst);
        let timing: Vec<Option<Value>> = ["at", "len", "dup"]
            .iter()
            .map(|k| {
                self.cell_value(pattern, from_row, from_track)
                    .and_then(|c| c.get(*k))
                    .filter(|v| !v.is_null())
                    .cloned()
            })
            .collect();
        let target_was_empty = target_notes.is_empty();
        self.detach_note(pattern, from_row, from_track, from_degree);
        let Some(to) = self.cell_mut(pattern, to_row, to_track) else {
            return false;
        };
        if !to.is_object() {
            *to = empty_cell();
        }
        if target_was_empty || voices == 1 {
            if let Some(o) = to.as_object_mut() {
                for (k, v) in ["at", "len", "dup"].iter().zip(timing) {
                    match v {
                        Some(val) => {
                            o.insert((*k).to_string(), val);
                        }
                        None => {
                            o.remove(*k);
                        }
                    }
                }
            }
        }
        let root = to.get("note").and_then(|v| v.as_f64());
        if root.is_none_or(|n| n < 0.0) || target_notes.len() >= voices {
            to["note"] = json!(target_degree);
            if let Some(o) = to.as_object_mut() {
                o.remove("chord");
            }
        } else {
            let mut chord: Vec<Value> = to
                .get("chord")
                .and_then(|v| v.as_array())
                .cloned()
                .unwrap_or_default();
            chord.push(json!(target_degree));
            to["chord"] = Value::Array(chord);
        }
        if to.get("inst").is_none_or(|v| v.is_null()) {
            if let Some(i) = inst {
                to["inst"] = json!(i);
            }
        }
        true
    }

    /// Move one event to another row without crossing any other event. Keeps
    /// lane values on an erased destination when the event has none.
    pub fn relocate_event(
        &mut self,
        pattern: usize,
        row: usize,
        track: usize,
        at_row: usize,
    ) -> bool {
        let Some(source) = self.cell_value(pattern, row, track) else {
            return false;
        };
        let source_event = source.get("note").is_some_and(|v| !v.is_null())
            || source
                .get("chord")
                .and_then(|v| v.as_array())
                .is_some_and(|a| !a.is_empty());
        if !source_event {
            return false;
        }
        let rows = self.pattern_rows(pattern);
        if at_row >= rows {
            return false;
        }
        if at_row == row {
            return true;
        }
        let (lo, hi) = if at_row < row {
            (at_row, row)
        } else {
            (row + 1, at_row + 1)
        };
        for r in lo..hi.min(rows) {
            if self.cell_note(pattern, r, track).is_some() {
                return false;
            }
        }
        let Some(target) = self.cell_value(pattern, at_row, track) else {
            return false;
        };
        let target_empty = target.get("note").is_none_or(|v| v.is_null())
            && target
                .get("chord")
                .and_then(|v| v.as_array())
                .is_none_or(|a| a.is_empty())
            && !["at", "len", "dup"]
                .iter()
                .any(|k| target.get(*k).is_some_and(|v| !v.is_null()));
        if !target_empty {
            return false;
        }
        let source = source.clone();
        {
            let Some(dest) = self.cell_mut(pattern, at_row, track) else {
                return false;
            };
            if !dest.is_object() {
                *dest = empty_cell();
            }
            dest["note"] = source.get("note").cloned().unwrap_or(Value::Null);
            match source.get("chord") {
                Some(v) if !v.is_null() => dest["chord"] = v.clone(),
                _ => {
                    if let Some(o) = dest.as_object_mut() {
                        o.remove("chord");
                    }
                }
            }
            for k in ["inst", "vol", "fx"] {
                if let Some(v) = source.get(k).filter(|v| !v.is_null()) {
                    dest[k] = v.clone();
                }
            }
            match source.get("dup") {
                Some(v) if !v.is_null() => dest["dup"] = v.clone(),
                _ => {
                    if let Some(o) = dest.as_object_mut() {
                        o.remove("dup");
                    }
                }
            }
        }
        let Some(src) = self.cell_mut(pattern, row, track) else {
            return false;
        };
        src["note"] = Value::Null;
        if let Some(o) = src.as_object_mut() {
            o.remove("chord");
            o.remove("voiceSpan");
            o.remove("at");
            o.remove("len");
            o.remove("dup");
            o.insert("inst".to_string(), Value::Null);
            o.insert("vol".to_string(), Value::Null);
            o.insert("fx".to_string(), Value::Null);
        }
        true
    }

    /// Set an event's micro-time, gate and (optionally) its row. A head dragged
    /// to another row is relocated first; an occupied destination refuses.
    pub fn set_timing(
        &mut self,
        pattern: usize,
        row: usize,
        track: usize,
        at_ticks: i64,
        len_ticks: Option<i64>,
        at_row: Option<usize>,
    ) -> bool {
        let Some(cell) = self.cell_value(pattern, row, track) else {
            return false;
        };
        let has_event = cell.get("note").is_some_and(|v| !v.is_null())
            || cell
                .get("chord")
                .and_then(|v| v.as_array())
                .is_some_and(|a| !a.is_empty());
        if !has_event {
            return false;
        }
        let dest_row = match at_row {
            Some(r) if r != row => {
                if !self.relocate_event(pattern, row, track, r) {
                    return false;
                }
                r
            }
            _ => row,
        };
        let speed = self.speed().round().max(1.0) as i64;
        let Some(dest) = self.cell_mut(pattern, dest_row, track) else {
            return false;
        };
        if !dest.is_object() {
            *dest = empty_cell();
        }
        let at = at_ticks.clamp(0, speed - 1);
        if at > 0 {
            dest["at"] = json!(at);
        } else if let Some(o) = dest.as_object_mut() {
            o.remove("at");
        }
        match len_ticks {
            Some(l) => dest["len"] = json!(l.max(1)),
            None => {
                if let Some(o) = dest.as_object_mut() {
                    o.remove("len");
                }
            }
        }
        true
    }

    /// The explicit gate that holds the last sounding note's current end when a
    /// new note is added on a free row below it.
    pub fn gate_before_add(
        &self,
        pattern: usize,
        track: usize,
        row: usize,
    ) -> Option<(usize, i64)> {
        if row == 0 {
            return None;
        }
        let target = self.cell_value(pattern, row, track)?;
        if target.get("note").is_some_and(|v| !v.is_null()) {
            return None;
        }
        let mut source: Option<usize> = None;
        for r in (0..row).rev() {
            if self
                .cell_value(pattern, r, track)
                .and_then(|c| c.get("note"))
                .is_some_and(|v| !v.is_null())
            {
                source = Some(r);
                break;
            }
        }
        let source = source?;
        let cell = self.cell_value(pattern, source, track)?;
        let notes = self.cell_notes(pattern, source, track);
        if notes.is_empty() || cell_length_ticks(cell).is_some() {
            return None;
        }
        let cell_inst = self.cell_inst(pattern, source, track).map(|i| i as usize);
        let track_inst = self.json["tracks"]
            .get(track)
            .and_then(|t| t.get("inst"))
            .and_then(|v| v.as_u64())
            .map(|i| i as usize);
        if let Some(inst) = track_inst.or(cell_inst) {
            if self.instrument_mono(inst) {
                return None;
            }
        }
        if notes.len() >= self.track_voices(track) {
            return None;
        }
        let speed = self.speed().max(1.0);
        let start = self.start_of_row(pattern, track, source);
        let end = self.bar_end_at(pattern, track, source);
        if end <= row as f64 {
            return None;
        }
        Some((source, ((end - start) * speed).round().max(1.0) as i64))
    }

    /// Trim a source bar's explicit gate to a new attack's start when the same
    /// pitch is retriggered below its head.
    pub fn retrigger_gate(
        &self,
        pattern: usize,
        track: usize,
        source_row: usize,
        row: usize,
    ) -> Option<(usize, i64)> {
        if row <= source_row {
            return None;
        }
        let source = self.cell_value(pattern, source_row, track)?;
        let old_len = cell_length_ticks(source)?;
        if self.cell_notes(pattern, source_row, track).is_empty() {
            return None;
        }
        let speed = self.speed().max(1.0);
        let start = self.start_of_row(pattern, track, source_row);
        let target = self.start_of_row(pattern, track, row);
        let len = ((target - start) * speed).round().max(1.0) as i64;
        if len < old_len {
            Some((source_row, len.max(1)))
        } else {
            None
        }
    }
}

/// How long one row lasts: the tracker formula used by the web app.
pub fn row_seconds(bpm: f64, speed: f64) -> f64 {
    (2.5 / bpm.clamp(20.0, 999.0)) * speed.clamp(1.0, 24.0)
}

fn stage_json(kind: &str) -> Value {
    json!({
        "t": filter_index(kind),
        "fc": 1000.0, "res": 0.2, "mod": 0.0, "rate": 0.0, "ph": 0.0,
        "gain": 1.0, "drive": 0.0, "mix": 1.0, "wave": 0, "bypass": false,
        "track": 0, "env": null, "gate": null, "group": 0, "pan": 0.0,
        "phaser": 0.0, "phaserRate": 0.0, "phaserFb": 0.0, "send": 0.0,
        "bankLead": false, "outDry": 0.0, "outDryPan": 0.0, "outDryDuck": 0.0,
        "outMaster": 1.0, "outDelayTime": 0.0, "outDelayFeedback": 0.0,
        "outDelayPan": 0.0
    })
}

/// Where the Philtermangler pad sits for an automated filter lane.
#[derive(Clone, Copy, Debug, PartialEq)]
struct PadState {
    cutoff: f64,
    res: f64,
}

/// The pad an instrument's filter lanes start from: the first Philtermangler's
/// own cutoff and resonance, or the same defaults the web sequencer uses.
fn seed_pad(project: &Project, inst: usize) -> PadState {
    if let Some(dev) = project.json["instruments"]
        .get(inst)
        .and_then(|i| i.get("fx"))
        .and_then(|v| v.as_array())
        .and_then(|devices| devices.iter().find(|d| text(d, "kind", "") == "filtermangler"))
    {
        PadState {
            cutoff: num(dev, "cutoff", 1800.0).clamp(20.0, 20000.0),
            res: num(dev, "res", 0.25).clamp(0.0, 0.97),
        }
    } else {
        PadState {
            cutoff: 1800.0,
            res: 0.25,
        }
    }
}

/// Build the host `filt` payload for one instrument's active insert devices.
/// The native editor runs the same filter and sidechain devices as the web app.
pub fn filter_chain(project: &Project, inst: usize) -> Value {
    filter_chain_with_pad(project, inst, None)
}

/// As `filter_chain`, with an optional automation pad override on the first
/// enabled Philtermangler, matching the web `filterChain(inst, pad, bpm)`.
fn filter_chain_with_pad(project: &Project, inst: usize, pad: Option<PadState>) -> Value {
    let bpm = project.bpm();
    let mut stages: Vec<Value> = Vec::new();
    let mut duck: Option<Value> = None;
    let mut pad_taken = pad.is_none();
    let Some(devices) = project.json["instruments"]
        .get(inst)
        .and_then(|i| i.get("fx"))
        .and_then(|v| v.as_array())
    else {
        return Value::Null;
    };
    for dev in devices {
        if !flag(dev, "active", true) || !flag(dev, "on", true) {
            continue;
        }
        match text(dev, "kind", "") {
            "filtermangler" => {
                let sync = dev.get("sweepSync").and_then(|v| v.as_i64()).unwrap_or(3);
                let rate = if sync < 0 {
                    num(dev, "rate", 3.2).clamp(0.0, 40.0)
                } else {
                    sync_hz(bpm, sync)
                };
                let mut stage = stage_json(text(dev, "type", "lowpass"));
                let (cutoff, res) = if pad_taken {
                    (
                        num(dev, "cutoff", 1800.0).clamp(20.0, 20000.0),
                        num(dev, "res", 0.25).clamp(0.0, 0.97),
                    )
                } else {
                    pad_taken = true;
                    let p = pad.unwrap_or(PadState {
                        cutoff: 1800.0,
                        res: 0.25,
                    });
                    (
                        p.cutoff.clamp(20.0, 20000.0),
                        p.res.clamp(0.0, 0.97),
                    )
                };
                stage["fc"] = json!(cutoff);
                stage["res"] = json!(res);
                stage["mod"] = json!(num(dev, "mod", 0.0).clamp(-1.0, 1.0));
                stage["rate"] = json!(rate.clamp(0.0, 40.0));
                stage["drive"] = json!(num(dev, "drive", 0.0).clamp(0.0, 1.0));
                stage["mix"] = json!(num(dev, "mix", 1.0).clamp(0.0, 1.0));
                stage["wave"] = json!(dev.get("lfoWave").and_then(|v| v.as_u64()).unwrap_or(0).min(8));
                stage["track"] = json!(num(dev, "track", 0.0).clamp(0.0, 2.0));
                stage["env"] = json!({
                    "a": num(dev, "envA", 0.005).clamp(0.0, 2.0),
                    "d": num(dev, "envD", 0.25).clamp(0.0, 4.0),
                    "s": num(dev, "envS", 0.4).clamp(0.0, 1.0),
                    "r": 0.0,
                    "amt": num(dev, "envAmt", 0.0).clamp(-1.0, 1.0)
                });
                stages.push(stage);
            }
            "sidechain" => {
                if duck.is_none() {
                    if let Some(key) = dev.get("key").and_then(|v| v.as_i64()) {
                        if key >= 0 {
                            duck = Some(json!({
                                "key": key.clamp(-1, 31),
                                "threshold": num(dev, "thresh", 0.02).clamp(0.0, 1.0),
                                "depth": num(dev, "duckDepth", 0.8).clamp(0.0, 1.0),
                                "attack": num(dev, "attack", 0.004).clamp(0.0002, 2.0),
                                "release": num(dev, "release", 0.12).clamp(0.002, 8.0)
                            }));
                        }
                    }
                }
            }
            _ => {}
        }
    }
    if stages.is_empty() && duck.is_none() {
        return Value::Null;
    }
    let mut out = json!({ "stages": stages });
    if let Some(d) = duck {
        out["duck"] = d;
    }
    out
}

/// The insert chain a note carries when an automation lane has moved its
/// cutoff or Philtermangler pad: the lane's lowpass at the head, then the
/// instrument's own chain with the pad override. Null when neither lane is
/// active, keeping the ordinary note payload unchanged.
fn note_filter_message(
    project: &Project,
    inst: usize,
    cut: Option<f64>,
    pad: Option<PadState>,
) -> Value {
    if cut.is_none() && pad.is_none() {
        return Value::Null;
    }
    let base = filter_chain_with_pad(project, inst, pad);
    let mut stages: Vec<Value> = Vec::new();
    if let Some(fc) = cut {
        let mut stage = stage_json("lowpass");
        stage["fc"] = json!(fc.clamp(20.0, 20000.0));
        stage["res"] = json!(0.0);
        stages.push(stage);
    }
    let mut gate = Value::Null;
    let mut duck = Value::Null;
    if base.is_object() {
        if let Some(list) = base.get("stages").and_then(|v| v.as_array()) {
            stages.extend(list.iter().cloned());
        }
        if let Some(g) = base.get("gate").filter(|v| !v.is_null()) {
            gate = g.clone();
        }
        if let Some(d) = base.get("duck").filter(|v| !v.is_null()) {
            duck = d.clone();
        }
    }
    json!({ "stages": stages, "gate": gate, "duck": duck })
}

/// The sample window an instrument reads, as automation lanes and note-ons
/// share it: fractions of the buffer, seeded from the first zone like the web
/// sequencer's `windowOf`.
#[derive(Clone, Copy, Debug, PartialEq)]
struct WindowState {
    start: f64,
    end: f64,
    loop_on: bool,
    loop_start: f64,
    loop_end: f64,
}

fn zone_window_state(project: &Project, inst: usize) -> Option<WindowState> {
    let zone = project.json["instruments"]
        .get(inst)?
        .get("zones")?
        .as_array()?
        .first()?;
    if !zone.is_object() {
        return None;
    }
    let sample_id = text(zone, "sampleId", "");
    let frames = project
        .sample_meta(sample_id)
        .map(|m| m.frames as f64)
        .unwrap_or(0.0);
    if frames <= 0.0 {
        return Some(WindowState {
            start: 0.0,
            end: 1.0,
            loop_on: false,
            loop_start: 0.0,
            loop_end: 1.0,
        });
    }
    let start = frac_window(num(zone, "start", 0.0), frames, 0.0);
    let end = frac_window(num(zone, "end", 0.0), frames, 1.0).max(start + 0.0005);
    let lp = zone.get("loop");
    let loop_on = lp.map(|l| flag(l, "on", false)).unwrap_or(false);
    let loop_start = frac_window(
        lp.map(|l| num(l, "start", 0.0)).unwrap_or(0.0),
        frames,
        start,
    );
    let loop_end = frac_window(
        lp.map(|l| num(l, "end", 0.0)).unwrap_or(0.0),
        frames,
        end,
    )
    .max(start + 0.0005);
    Some(WindowState {
        start,
        end,
        loop_on,
        loop_start,
        loop_end,
    })
}

/// The `chain` message for one instrument: its voice engine, amp envelope,
/// voice filter and insert chain. Also used for live edits while a note sounds.
pub fn chain_message(project: &Project, inst: usize) -> Value {
    let model = project.instrument_model(inst);
    let amp = project.instrument_amp(inst);
    let vector = project.json["instruments"]
        .get(inst)
        .and_then(|i| i.get("vector"))
        .cloned()
        .unwrap_or(Value::Null);
    json!({
        "t": "chain",
        "inst": inst,
        "filt": filter_chain(project, inst),
        "model": model.to_json(),
        "vector": vector,
        "amp": {
            "a": amp.a,
            "d": amp.d,
            "s": amp.s,
            "r": amp.r,
            "cutoff": amp.cutoff,
            "res": amp.res,
        }
    })
}

/// One scheduled row marker: absolute frame, order index, row.
pub struct RowMark {
    pub frame: u64,
    pub order: usize,
    pub row: usize,
}

fn frac_window(value: f64, frames: f64, fallback: f64) -> f64 {
    if !(value > 0.0) || frames <= 0.0 {
        fallback
    } else {
        (value / frames).clamp(0.0, 1.0)
    }
}

/// Find the first unmuted zone that answers this degree and velocity.
fn zone_for(inst: &Value, degree: f64, vel127: i64) -> Option<(usize, &Value)> {
    let zones = inst.get("zones")?.as_array()?;
    for (i, z) in zones.iter().enumerate() {
        if flag(z, "mute", false) {
            continue;
        }
        let lo = num(z, "lo", 0.0);
        let hi = num(z, "hi", 127.0);
        let dlo = lo.min(hi);
        let dhi = lo.max(hi);
        if degree < dlo || degree > dhi {
            continue;
        }
        let vlo = num(z, "velLo", 0.0) as i64;
        let vhi = num(z, "velHi", 127.0) as i64;
        let vlo = vlo.min(vhi);
        let vhi = vlo.max(vhi);
        if vel127 < vlo || vel127 > vhi {
            continue;
        }
        return Some((i, z));
    }
    None
}

/// Root degree and tune of the zone a sample note selects. The host uses them
/// to rebuild the sample ratio when a tuning change reaches a queued note.
fn sample_zone_pitch(project: &Project, inst: usize, degree: f64, vol: f64) -> Option<(f64, f64)> {
    if !project.instrument_is_sample(inst) {
        return None;
    }
    let inst_json = &project.json["instruments"][inst];
    let vel127 = ((vol / 64.0).clamp(0.0, 1.0) * 127.0).round() as i64;
    let (_, zone) = zone_for(inst_json, degree, vel127)?;
    Some((
        num(zone, "root", 0.0),
        num(zone, "tune", 0.0).clamp(-2400.0, 2400.0),
    ))
}

/// Build the sample payload for one note, matching the browser sequencer.
fn note_sample(
    project: &Project,
    inst: usize,
    degree: f64,
    hz: f64,
    vol: f64,
    window: Option<&WindowState>,
) -> Value {
    if !project.instrument_is_sample(inst) {
        return Value::Null;
    }
    let inst_json = &project.json["instruments"][inst];
    let vel127 = ((vol / 64.0).clamp(0.0, 1.0) * 127.0).round() as i64;
    let Some((zi, zone)) = zone_for(inst_json, degree, vel127) else {
        return Value::Null;
    };
    let sample_id = text(zone, "sampleId", "");
    if sample_id.is_empty() {
        return Value::Null;
    }
    let root = num(zone, "root", 0.0);
    let tune = num(zone, "tune", 0.0).clamp(-2400.0, 2400.0);
    let root_hz = project.degree_to_hz(root).max(1e-6);
    let ratio = (hz / root_hz) * 2f64.powf(tune / 1200.0);
    let gain = 10f64.powf(num(zone, "gain", 0.0).clamp(-60.0, 12.0) / 20.0);
    let frames = project
        .sample_meta(sample_id)
        .map(|m| m.frames as f64)
        .unwrap_or(0.0);
    let start = frac_window(num(zone, "start", 0.0), frames, 0.0);
    let end = (frac_window(num(zone, "end", 0.0), frames, 1.0)).max(start + 0.0005);
    let lp = zone.get("loop");
    let loop_on = lp.map(|l| flag(l, "on", false)).unwrap_or(false);
    let loop_start = frac_window(
        lp.map(|l| num(l, "start", 0.0)).unwrap_or(0.0),
        frames,
        start,
    );
    let loop_end = (frac_window(
        lp.map(|l| num(l, "end", 0.0)).unwrap_or(0.0),
        frames,
        end,
    ))
    .max(start + 0.0005);
    let (start, end, loop_on, loop_start, loop_end) = match window {
        Some(w) => (w.start, w.end, w.loop_on, w.loop_start, w.loop_end),
        None => (start, end, loop_on, loop_start, loop_end),
    };
    let mut sample = json!({
        "id": sample_id,
        "ratio": ratio.max(0.0001),
        "gain": gain,
        "start": start,
        "end": end,
        "loop": loop_on,
        "loopStart": loop_start,
        "loopEnd": loop_end,
        "psKey": format!("zone:{zi}")
    });
    if let Some(ps) = zone.get("ps").filter(|p| p.is_object()) {
        sample["ps"] = crate::ps::PaulStretch::from_value(ps).to_value();
    }
    sample
}

fn return_filter_stage(bus: &Value) -> Value {
    let kind = text(bus, "type", "lowpass");
    json!({
        "t": filter_index(kind),
        "fc": num(bus, "cutoff", 8000.0).clamp(20.0, 20000.0),
        "res": num(bus, "res", 0.1).clamp(0.0, 0.97),
        "mod": 0.0, "rate": 0.0, "ph": 0.0, "gain": 1.0
    })
}

/// True when a mixer lane already holds this value, so the row sends nothing.
fn lane_unchanged(
    sent: &mut HashMap<(AutoTarget, usize), f64>,
    target: AutoTarget,
    slot: usize,
    value: f64,
) -> bool {
    let key = (target, slot);
    if let Some(was) = sent.get(&key) {
        if (was - value).abs() < 0.002 {
            return true;
        }
    }
    sent.insert(key, value);
    false
}

/// The volume lane's value for an instrument on this row, if it has one.
fn gain_at(curves: &[AutoCurve], inst: usize, row: usize) -> Option<f64> {
    curves
        .iter()
        .find(|c| c.target == AutoTarget::Gain && c.inst == inst)
        .and_then(|c| value_at(c, row))
        .map(|v| v.clamp(0.0, 1.0))
}

/// Automation state carried through the song, as the web sequencer keeps its
/// `cutoffs`, `pads`, `windows` and `sentLanes` maps across patterns.
struct AutomationState {
    cutoffs: HashMap<usize, f64>,
    pads: HashMap<usize, PadState>,
    sent_pads: HashMap<usize, PadState>,
    sent_lanes: HashMap<(AutoTarget, usize), f64>,
    windows: HashMap<usize, WindowState>,
    sent_windows: HashMap<usize, String>,
}

impl AutomationState {
    fn new() -> Self {
        Self {
            cutoffs: HashMap::new(),
            pads: HashMap::new(),
            sent_pads: HashMap::new(),
            sent_lanes: HashMap::new(),
            windows: HashMap::new(),
            sent_windows: HashMap::new(),
        }
    }

    /// Sample every lane on this row, matching the web `applyAutomation`:
    /// mixer lanes go out as the strips' own messages, cutoff is kept for the
    /// row's note-ons, sample windows and the pad travel live, and the volume
    /// lane moves the tracks already holding that instrument.
    fn apply_row(
        &mut self,
        project: &Project,
        curves: &[AutoCurve],
        row: usize,
        row_frame: u64,
        msgs: &mut Vec<Value>,
        holding: &[bool],
        sounding_inst: &[Option<usize>],
    ) {
        let mut dirty_pads: Vec<usize> = Vec::new();
        let mut dirty_windows: Vec<usize> = Vec::new();
        for curve in curves {
            let Some(v) = value_at(curve, row) else {
                continue;
            };
            let target = curve.target;
            if target == AutoTarget::Tvol || target.send_index().is_some() {
                let tr = curve.inst;
                if tr >= project.track_count_song() {
                    continue;
                }
                let level = v.clamp(0.0, 1.0);
                if target == AutoTarget::Tvol {
                    let gain = if project.track_audible(tr) { level } else { 0.0 };
                    if lane_unchanged(&mut self.sent_lanes, target, tr, gain) {
                        continue;
                    }
                    msgs.push(json!({
                        "t": "trkmix", "trk": tr, "gain": gain, "at": row_frame
                    }));
                } else if let Some(ret) = target.send_index() {
                    if lane_unchanged(&mut self.sent_lanes, target, tr, level) {
                        continue;
                    }
                    msgs.push(json!({
                        "t": "snd", "tr": tr, "ret": ret, "level": level, "at": row_frame
                    }));
                }
                continue;
            }
            if target == AutoTarget::Cutoff {
                self.cutoffs.insert(curve.inst, cutoff_of(v));
                continue;
            }
            if let Some(field) = target.window_field() {
                if !self.windows.contains_key(&curve.inst) {
                    if let Some(w) = zone_window_state(project, curve.inst) {
                        self.windows.insert(curve.inst, w);
                    }
                }
                let Some(w) = self.windows.get_mut(&curve.inst) else {
                    continue;
                };
                let value = v.clamp(0.0, 1.0);
                match field {
                    WindowField::Start => w.start = value,
                    WindowField::End => w.end = value,
                    WindowField::LoopStart => w.loop_start = value,
                    WindowField::LoopEnd => w.loop_end = value,
                }
                if !dirty_windows.contains(&curve.inst) {
                    dirty_windows.push(curve.inst);
                }
                continue;
            }
            if target == AutoTarget::Fcut || target == AutoTarget::Fres {
                let pad = self
                    .pads
                    .entry(curve.inst)
                    .or_insert_with(|| seed_pad(project, curve.inst));
                if target == AutoTarget::Fcut {
                    pad.cutoff = cutoff_of(v);
                } else {
                    pad.res = res_of(v);
                }
                if !dirty_pads.contains(&curve.inst) {
                    dirty_pads.push(curve.inst);
                }
                continue;
            }
            if target == AutoTarget::Gain {
                let level = v.clamp(0.0, 1.0);
                for tr in 0..holding.len() {
                    if tr >= sounding_inst.len() || !holding[tr] {
                        continue;
                    }
                    if sounding_inst[tr] != Some(curve.inst) {
                        continue;
                    }
                    msgs.push(json!({
                        "t": "vol", "tr": tr, "inst": curve.inst, "v": level, "at": row_frame
                    }));
                }
            }
        }
        for inst in dirty_pads {
            let Some(pad) = self.pads.get(&inst).copied() else {
                continue;
            };
            if let Some(sent) = self.sent_pads.get(&inst) {
                if (sent.cutoff - pad.cutoff).abs() < 0.25
                    && (sent.res - pad.res).abs() < 0.002
                {
                    continue;
                }
            }
            let chain = filter_chain_with_pad(project, inst, Some(pad));
            if chain.is_null() {
                continue;
            }
            self.sent_pads.insert(inst, pad);
            msgs.push(json!({
                "t": "chain", "inst": inst, "filt": chain, "at": row_frame
            }));
        }
        for inst in dirty_windows {
            let Some(w) = self.windows.get(&inst).copied() else {
                continue;
            };
            let key = format!(
                "{:.4},{:.4},{:.4},{:.4},{}",
                w.start,
                w.end,
                w.loop_start,
                w.loop_end,
                if w.loop_on { 1 } else { 0 }
            );
            if self.sent_windows.get(&inst).map(|k| k == &key).unwrap_or(false) {
                continue;
            }
            self.sent_windows.insert(inst, key);
            msgs.push(json!({
                "t": "win", "inst": inst,
                "start": w.start, "end": w.end, "loop": w.loop_on,
                "loopStart": w.loop_start, "loopEnd": w.loop_end,
                "at": row_frame
            }));
        }
    }
}

/// Build host messages for the whole song, stamped with absolute frames, and
/// the row marks for the playhead. The host schedules by `at`, so the native
/// app does not need a timer pump like the web sequencer.
pub fn schedule_song(
    project: &Project,
    sr: f64,
    from_order: usize,
) -> (Vec<Value>, Vec<RowMark>, u64) {
    let slots: Vec<usize> = (from_order..project.order().len()).collect();
    schedule_orders(project, sr, &slots)
}

/// Build host messages for a chosen list of order slots. The loop-pattern
/// transport passes one slot, so the host hears only that pattern.
pub fn schedule_orders(
    project: &Project,
    sr: f64,
    slots: &[usize],
) -> (Vec<Value>, Vec<RowMark>, u64) {
    let mut msgs = Vec::new();
    let mut marks = Vec::new();
    let bpm = project.bpm();
    let speed = project.speed();
    let order = project.order();
    let row_frames = (row_seconds(bpm, speed) * sr).max(1.0);
    msgs.extend(project.sample_messages());
    msgs.push(json!({"t": "tempo", "bpm": bpm}));
    msgs.push(json!({"t": "master", "v": project.master_gain()}));
    for inst in 0..project.instrument_count() {
        msgs.push(chain_message(project, inst));
        msgs.push(project.mod_message(inst));
        msgs.push(json!({
            "t": "mix",
            "inst": inst,
            "gain": project.instrument_gain(inst),
            "pan": project.instrument_pan(inst),
        }));
    }
    let any_solo = (0..project.track_count_song()).any(|i| project.track_solo(i));
    for tr in 0..project.track_count_song() {
        let any_solo_safe = project.track_solo_safe(tr);
        let on = if any_solo {
            project.track_solo(tr) || any_solo_safe
        } else {
            !project.track_mute(tr)
        };
        msgs.push(json!({"t": "trk", "tr": tr, "on": on}));
        msgs.push(json!({"t": "trkmix", "trk": tr, "gain": project.track_gain(tr)}));
        let voices = project.json["tracks"][tr]
            .get("voices")
            .and_then(|v| v.as_u64())
            .unwrap_or(4);
        msgs.push(json!({"t": "trackvoices", "tr": tr, "voices": voices}));
        let sends = project.track_sends(tr);
        for (r, level) in sends.iter().enumerate() {
            if *level > 0.0 {
                msgs.push(json!({"t": "snd", "tr": tr, "ret": r, "level": *level}));
            }
        }
        match project.track_vca(tr) {
            Some(v) if v < project.vca_count() => {
                msgs.push(json!({"t": "vca", "tr": tr, "vca": v}));
            }
            _ => {
                msgs.push(json!({"t": "vca", "tr": tr, "vca": null}));
            }
        }
    }
    for r in 0..project.return_count() {
        let bus = project.return_bus(r);
        msgs.push(json!({
            "t": "ret",
            "ret": r,
            "gain": num(&bus, "gain", 0.7),
            "pan": num(&bus, "pan", 0.5),
            "filt": return_filter_stage(&bus),
        }));
    }
    for v in 0..project.vca_count() {
        let vca = project.vca(v);
        msgs.push(json!({"t": "vcag", "vca": v, "gain": num(&vca, "gain", 1.0)}));
    }

    let mut frame = 0u64;
    let tick_frames = row_frames / speed.max(1.0);
    // Per-track state carried through the song, as the web sequencer's channel
    // state does: the instrument a track currently plays, the instrument that
    // actually holds its note, and the gate token of its current attack.
    let max_tracks = (0..project.pattern_count())
        .map(|p| project.track_count(p))
        .max()
        .unwrap_or(0)
        .max(project.track_count_song());
    let mut current_inst = vec![0usize; max_tracks];
    let mut sounding_inst: Vec<Option<usize>> = vec![None; max_tracks];
    let mut holding = vec![false; max_tracks];
    let mut last_gate = vec![0u64; max_tracks];
    let mut next_gate = 1u64;
    let mut auto = AutomationState::new();
    for &oi in slots {
        let Some(&pat) = order.get(oi) else {
            continue;
        };
        if pat >= project.pattern_count() {
            continue;
        }
        let pattern_start = frame;
        marks.push(RowMark {
            frame,
            order: oi,
            row: 0,
        });
        let rows = project.pattern_rows(pat);
        let tracks = project.track_count(pat);
        let curves = project.pattern_automation(pat);
        for row in 0..rows {
            if row > 0 {
                marks.push(RowMark {
                    frame,
                    order: oi,
                    row,
                });
            }
            let row_frame =
                pattern_start + (row as f64 * speed * tick_frames).round().max(0.0) as u64;
            auto.apply_row(
                project,
                &curves,
                row,
                row_frame,
                &mut msgs,
                &holding,
                &sounding_inst,
            );
            for tr in 0..tracks {
                let Some(degree) = project.cell_note(pat, row, tr) else {
                    continue;
                };
                if tr >= current_inst.len() {
                    continue;
                }
                if let Some(inst) = project.cell_inst(pat, row, tr) {
                    current_inst[tr] = inst as usize;
                }
                let at_of = |r: usize| {
                    project
                        .cell_value(pat, r, tr)
                        .map(|c| cell_start_ticks(c, speed))
                        .unwrap_or(0)
                };
                let pos_ticks = |r: usize| -> f64 {
                    r as f64 * speed + at_of(r) as f64 + project.swing_ticks(tr, r)
                };
                let start_frame = pattern_start + (pos_ticks(row) * tick_frames).round().max(0.0) as u64;
                if degree < 0.0 {
                    // A gate cell releases whatever the track is sounding, on
                    // the instrument that actually holds that note.
                    if tr < holding.len() {
                        holding[tr] = false;
                    }
                    let inst = sounding_inst[tr].unwrap_or(current_inst[tr]);
                    if inst < project.instrument_count() {
                        msgs.push(json!({
                            "t": "off", "at": start_frame, "inst": inst, "trk": tr,
                            "gate": last_gate[tr],
                        }));
                        last_gate[tr] = 0;
                    }
                    continue;
                }
                let inst = current_inst[tr];
                if inst >= project.instrument_count() {
                    continue;
                }
                // An explicit gate can overlap the next event; without one the
                // note holds to the next event on this track or the pattern end.
                let explicit_len = project.cell_len_ticks(pat, row, tr);
                let end_ticks = if let Some(len) = explicit_len {
                    pos_ticks(row) + len as f64
                } else {
                    let mut next = rows;
                    for r in row + 1..rows {
                        if project.cell_note(pat, r, tr).is_some() {
                            next = r;
                            break;
                        }
                    }
                    if next < rows {
                        pos_ticks(next)
                    } else {
                        rows as f64 * speed
                    }
                };
                let end_frame = pattern_start
                    + (end_ticks * tick_frames).round().max(0.0) as u64;
                let end_frame = end_frame.max(start_frame + 1);
                // An explicit gate gets a token shared by its note-ons and its
                // note-off, so the host ignores that off once a later attack
                // has replaced the note. Without a gate, 0 keeps the tracker's
                // hold-to-next-event rule.
                let gate = if explicit_len.is_some() {
                    let g = next_gate;
                    next_gate += 1;
                    g
                } else {
                    0
                };
                let vol = project.cell_vol(pat, row, tr).unwrap_or(48) as f64;
                // A volume lane is the last word on the level a note starts at,
                // including the velocity that picks a sample zone.
                let lane_gain = gain_at(&curves, inst, row);
                let vel = match lane_gain {
                    Some(level) => level.clamp(0.0, 1.0),
                    None => (vol / 64.0 * 0.85).clamp(0.01, 1.0),
                };
                let sample_vol = match lane_gain {
                    Some(level) => level.clamp(0.0, 1.0) * 64.0,
                    None => vol,
                };
                let src = if project.instrument_is_sample(inst) { 1 } else { 0 };
                let cut = auto.cutoffs.get(&inst).copied();
                let pad = auto.pads.get(&inst).copied();
                let win = auto.windows.get(&inst).copied();
                let filt = note_filter_message(project, inst, cut, pad);
                for voice in project.cell_notes(pat, row, tr) {
                    let hz = project.degree_to_hz(voice);
                    if !hz.is_finite() || hz <= 0.0 {
                        continue;
                    }
                    let sample = note_sample(project, inst, voice, hz, sample_vol, win.as_ref());
                    let mut note = json!({
                        "t": "on", "at": start_frame, "inst": inst, "trk": tr,
                        "hz": hz, "vel": vel, "gate": gate, "filt": filt.clone(),
                        "src": src, "sample": sample, "deg": voice,
                    });
                    if let Some((root, tune)) =
                        sample_zone_pitch(project, inst, voice, sample_vol)
                    {
                        note["sampleRoot"] = json!(root);
                        note["sampleTune"] = json!(tune);
                    }
                    // A cutoff lane is the note's filter: open the synth's own
                    // Sound filter so the lane's lowpass is the only one, as the
                    // web voice payload does with `cutoff: 20000`.
                    if cut.is_some() {
                        note["cut"] = json!(20000.0);
                    }
                    msgs.push(note);
                    if explicit_len.is_none() {
                        msgs.push(json!({
                            "t": "off", "at": end_frame,
                            "inst": inst, "trk": tr, "gate": 0,
                        }));
                    }
                }
                if explicit_len.is_some() {
                    msgs.push(json!({
                        "t": "off", "at": end_frame,
                        "inst": inst, "trk": tr, "gate": gate,
                    }));
                }
                last_gate[tr] = gate;
                sounding_inst[tr] = Some(inst);
                if tr < holding.len() {
                    holding[tr] = true;
                }
            }
            frame += row_frames.round() as u64;
        }
    }
    (msgs, marks, frame)
}

#[cfg(test)]
mod tests {
    use super::*;
    use serde_json::json;

    fn demo() -> Project {
        Project {
            json: json!({
                "title": "Test",
                "bpm": 120,
                "speed": 6,
                "masterGain": 0.9,
                "tuning": { "name": "12-EDO", "type": "edo", "divisions": 12, "periodCents": 1200, "rootHz": 16.351597831287414, "steps": null },
                "tracks": [ { "name": "Kick", "gain": 0.9, "voices": 4 } ],
                "instruments": [ { "name": "Bass", "wave": "saw", "attack": 0.004, "decay": 0.2, "sustain": 0.5, "release": 0.1, "cutoff": 900, "res": 0.3, "gain": 0.55, "pan": 0.5 } ],
                "patterns": [ { "name": "P0", "lines": 2, "rows": [
                    [ { "note": 36, "inst": 0, "vol": 56, "fx": null } ],
                    [ { "note": null, "inst": null, "vol": null, "fx": null } ],
                ] } ],
                "order": [0],
                "mystery": { "keep": true }
            }),
        }
    }

    #[test]
    fn vector_shape_and_params_round_trip_through_the_chain() {
        let mut p = demo();
        assert!(p.instrument_vector(0).is_none());
        p.set_instrument_vector_shape(0, 3);
        let (shape, params) = p.instrument_vector(0).expect("a stored figure");
        assert_eq!(shape, 3);
        assert_eq!(VECTOR_SHAPES[3].name, "Nyquist–Shannon");
        assert_eq!(params.len(), 6);
        assert!((params[0] - 9.5).abs() < 1e-9);
        assert!((params[1] - 5.0).abs() < 1e-9);
        // Writes clamp to the shape's range.
        p.set_instrument_vector_param(0, 0, 500.0);
        assert_eq!(p.instrument_vector(0).unwrap().1[0], 100.0);
        p.set_instrument_vector_param(0, 2, 0.0);
        assert_eq!(p.instrument_vector(0).unwrap().1[2], 1.0);
        let chain = chain_message(&p, 0);
        assert_eq!(chain["vector"]["shape"], 3);
        assert_eq!(chain["vector"]["params"][0], 100.0);
        // Unknown shapes fall back to the last figure and missing params to
        // their defaults; a Plaits engine clears the figure again.
        p.json["instruments"][0]["vector"] = json!({"shape": 99, "params": [0.25]});
        let (shape, params) = p.instrument_vector(0).unwrap();
        assert_eq!(shape, VECTOR_SHAPES.len() - 1);
        assert_eq!(params.len(), VECTOR_SHAPES[shape].params.len());
        assert_eq!(params[0], 0.25);
        assert_eq!(params[1], VECTOR_SHAPES[shape].params[1].def);
        p.set_instrument_engine(0, 5);
        assert!(p.instrument_vector(0).is_none());
        assert!(chain_message(&p, 0)["vector"].is_null());
        // Picking a vector figure keeps the stored Plaits model, so switching
        // back to an engine restores the macros the player had set.
        p.set_instrument_model_macro(0, "timbre", 0.9);
        p.set_instrument_vector_shape(0, 4);
        assert!(p.has_stored_model(0));
        p.set_instrument_engine(0, 7);
        let model = p.instrument_model(0);
        assert_eq!(model.engine, 7);
        assert!((model.macro_value("timbre") - 0.9).abs() < 1e-9);
        // Every figure has the parameter count the host expects and defaults
        // that sit inside its own range.
        for (i, s) in VECTOR_SHAPES.iter().enumerate() {
            assert!(!s.name.is_empty(), "shape {i} has no name");
            assert!(s.params.len() >= 6, "shape {i} has too few params");
            for p in s.params {
                assert!(p.min <= p.def && p.def <= p.max, "{} / {} default", s.name, p.label);
                assert!(p.step > 0.0);
            }
        }
    }

    #[test]
    fn instrument_plugin_assignment_round_trips_and_clears_state() {
        let mut p = demo();
        assert!(p.instrument_plugin(0).is_none());
        p.set_instrument_plugin(0, Some("au:61756d75:4f746831:4f746841"));
        assert_eq!(
            p.instrument_plugin(0).as_deref(),
            Some("au:61756d75:4f746831:4f746841")
        );
        assert_eq!(p.instrument_plugin_state(0), "");
        p.set_instrument_plugin_state(0, "QUJD");
        assert_eq!(p.instrument_plugin_state(0), "QUJD");
        // Picking another plugin drops the old patch; returning to the
        // internal synth removes the plugin but keeps a stored vector figure.
        p.set_instrument_vector_shape(0, 3);
        p.set_instrument_plugin(0, Some("clap:x"));
        assert_eq!(p.instrument_plugin_state(0), "");
        p.set_instrument_plugin(0, None);
        assert!(p.instrument_plugin(0).is_none());
        assert_eq!(p.instrument_plugin_state(0), "");
        assert_eq!(p.instrument_vector(0).map(|(s, _)| s), Some(3));
        // A blank id means no plugin.
        p.json["instruments"][0]["plugin"] = json!("");
        assert!(p.instrument_plugin(0).is_none());
    }

    #[test]
    fn tuning_presets_edit_the_tuning_and_keep_the_octave() {
        let mut p = demo();
        assert!(p.tuning_is_12edo());
        p.set_tuning_edo(31.0);
        assert_eq!(p.tuning_name(), "31-EDO");
        assert_eq!(p.tuning_divisions(), 31.0);
        assert_eq!(p.tuning_period_cents(), 1200.0);
        assert!(!p.tuning_is_12edo());
        let root = p.degree_to_hz(0.0);
        assert!((p.degree_to_hz(31.0) / root - 2.0).abs() < 1e-9);
        p.set_tuning_root_hz(440.0);
        assert!((p.degree_to_hz(0.0) - 440.0).abs() < 1e-9);
        p.set_tuning_name("My 31");
        assert_eq!(p.tuning_name(), "My 31");
        // A custom step list reports its length and is cleared by a preset.
        p.json["tuning"]["steps"] = json!([0.0, 100.0, 700.0]);
        assert!(p.tuning_has_steps());
        assert_eq!(p.degrees_per_octave(), 3.0);
        p.set_tuning_edo(22.0);
        assert!(!p.tuning_has_steps());
        assert_eq!(p.degrees_per_octave(), 22.0);
        assert_eq!(p.tuning_name(), "22-EDO");
        assert_eq!(p.tuning_root_hz(), 440.0);
    }

    #[test]
    fn loads_edits_and_saves_without_dropping_fields() {
        let mut p = demo();
        assert_eq!(p.title(), "Test");
        assert_eq!(p.cell_note(0, 0, 0), Some(36.0));
        assert!(p.set_note(0, 1, 0, 43.0, 0));
        assert_eq!(p.cell_note(0, 1, 0), Some(43.0));
        assert_eq!(p.cell_inst(0, 1, 0), Some(0));
        assert_eq!(p.cell_vol(0, 1, 0), Some(48));
        assert!(p.clear_note(0, 1, 0));
        assert_eq!(p.cell_note(0, 1, 0), None);
        let path = std::env::temp_dir().join("daruma-native-model-test.drmi");
        p.save(&path).unwrap();
        let q = Project::load(&path).unwrap();
        let _ = std::fs::remove_file(&path);
        assert_eq!(q.json["mystery"]["keep"], json!(true));
        assert_eq!(q.title(), "Test");
    }

    #[test]
    fn tuning_maps_degrees_to_hz() {
        let p = demo();
        let hz = p.degree_to_hz(36.0);
        assert!((hz - 130.8128).abs() < 0.01, "C3 is {hz}");
        assert!((p.degree_to_hz(48.0) / hz - 2.0).abs() < 1e-9);
        assert_eq!(p.degrees_per_octave(), 12.0);
        let mut p31 = demo();
        p31.json["tuning"]["divisions"] = json!(31);
        assert_eq!(p31.degrees_per_octave(), 31.0);
        assert!((p31.degree_to_hz(31.0) / p31.degree_to_hz(0.0) - 2.0).abs() < 1e-9);
    }

    #[test]
    fn step_tunings_interpolate_and_honor_kbm_maps() {
        let mut p = demo();
        let scale = crate::tuning::Tuning {
            name: "Major".into(),
            kind: "scale".into(),
            divisions: 3.0,
            period_cents: 1200.0,
            root_hz: 16.351597831287414,
            steps: Some(vec![0.0, 400.0, 700.0]),
            intervals: Some(vec![None, Some("5/4".into()), None]),
            kbm: None,
        };
        p.set_tuning(&scale);
        assert_eq!(p.tuning(), scale);
        assert_eq!(p.degrees_per_octave(), 3.0);
        assert!(p.tuning_has_steps());
        assert!((p.degree_to_cents(1.5) - 550.0).abs() < 1e-9);
        assert!((p.degree_to_hz(3.0) / p.degree_to_hz(0.0) - 2.0).abs() < 1e-9);
        // Unmapped MIDI keys keep the twelve-key spacing scaled to the period.
        assert_eq!(p.midi_note_to_degree_opt(60), Some(12.0));
        assert_eq!(p.midi_note_to_degree_opt(72), Some(15.0));

        let kbm = crate::tuning::parse_kbm(
            "! Map\n3\n0\n127\n60\n69\n440\n3\n0\n1\nx",
            "map.kbm",
        )
        .unwrap();
        let mapped = crate::tuning::with_kbm(&scale, &kbm);
        p.set_tuning(&mapped);
        assert_eq!(p.midi_note_to_degree_opt(60), Some(12.0));
        assert_eq!(p.midi_note_to_degree_opt(61), Some(13.0));
        assert_eq!(p.midi_note_to_degree_opt(62), None);
        assert_eq!(p.midi_note_to_degree(62), -1.0);
        assert_eq!(p.midi_note_to_degree_opt(63), Some(15.0));
        let a_degree = p.midi_note_to_degree_opt(69).unwrap();
        assert!((p.degree_to_hz(a_degree) - 440.0).abs() < 1e-6);

        // EDO helpers keep clamp limits.
        p.set_tuning_edo(999.0);
        assert_eq!(p.degrees_per_octave(), 64.0);
        assert!(!p.tuning_has_steps());
        p.set_tuning_root_hz(999999.0);
        assert_eq!(p.tuning_root_hz(), 20000.0);
    }

    #[test]
    fn midi_note_map_follows_the_tuning() {
        let p = demo();
        assert_eq!(p.midi_note_to_degree(12), 0.0);
        assert_eq!(p.midi_note_to_degree(0), 0.0);
        assert_eq!(p.midi_note_to_degree(60), 48.0);
        assert_eq!(p.midi_note_to_degree(69), 57.0);
        let mut p31 = demo();
        p31.json["tuning"]["divisions"] = json!(31);
        assert_eq!(p31.midi_note_to_degree(60), 124.0); // 48 * 31 / 12
        assert_eq!(p31.midi_note_to_degree(60 + 12), 155.0);
        // A period other than an octave stretches the key layout with it.
        let mut p31 = demo();
        p31.json["tuning"]["divisions"] = json!(31);
        p31.json["tuning"]["periodCents"] = json!(600.0);
        assert_eq!(p31.midi_note_to_degree(60), 248.0);
    }

    #[test]
    fn schedule_places_rows_and_notes_on_frames() {
        let p = demo();
        let (msgs, marks, frames) = schedule_song(&p, 48000.0, 0);
        // 120 BPM, speed 6: 0.125 s per row, 6000 frames.
        assert_eq!(frames, 12000);
        assert_eq!(marks.len(), 2);
        assert_eq!(marks[1].frame, 6000);
        let on = msgs.iter().find(|m| m["t"] == "on").expect("one note");
        assert_eq!(on["at"], 0);
        assert!((on["hz"].as_f64().unwrap() - 130.8128).abs() < 0.01);
        assert!(on.get("cut").is_none());
    }

    #[test]
    fn automation_point_edits_trim_duplicate_and_round_trip() {
        use crate::automation::{normalise_curves, AutoTarget};
        let mut p = demo();
        p.set_pattern_rows(0, 8);
        assert!(p.set_automation_point(0, 0, AutoTarget::Gain, 5, 0.8));
        assert!(p.set_automation_point(0, 0, AutoTarget::Gain, 1, 0.2));
        assert!(p.set_automation_point(0, 0, AutoTarget::Gain, 1, 0.7));
        let curve = p.automation_curve(0, 0, AutoTarget::Gain).unwrap();
        assert_eq!(curve.points.len(), 2);
        assert_eq!(curve.points[0].row, 1);
        assert!((curve.points[0].value - 0.7).abs() < 1e-9);
        assert_eq!(curve.points[1].row, 5);
        // Duplicate carries the curves and saves with the pattern.
        let dup = p.duplicate_pattern(0).unwrap();
        assert_eq!(
            p.automation_curve(dup, 0, AutoTarget::Gain).unwrap(),
            curve
        );
        // A track lane can share the owner index with an instrument lane.
        assert!(p.set_automation_point(0, 0, AutoTarget::Tvol, 2, 0.4));
        assert!(p.set_automation_point(0, 0, AutoTarget::Tsnd2, 3, 0.9));
        // Shrinking trims points past the new last row and drops empty lanes.
        p.set_pattern_rows(0, 4);
        let gain = p.automation_curve(0, 0, AutoTarget::Gain).unwrap();
        assert_eq!(gain.points, vec![crate::automation::AutoPoint { row: 1, value: 0.7 }]);
        p.set_pattern_rows(0, 1);
        assert!(p.automation_curve(0, 0, AutoTarget::Gain).is_none());
        assert!(p.automation_curve(0, 0, AutoTarget::Tvol).is_none());
        assert!(p.automation_curve(0, 0, AutoTarget::Tsnd2).is_none());
        // Deleting the last point removes the lane from the JSON.
        assert!(p.set_automation_point(0, 0, AutoTarget::Cutoff, 0, 0.3));
        assert!(p.remove_automation_point(0, 0, AutoTarget::Cutoff, 0));
        assert!(p.json["patterns"][0].get("automation").is_none());
        assert!(!p.remove_automation_point(0, 0, AutoTarget::Cutoff, 0));
        // Keys typed as strings and out-of-range values are normalised on load.
        let mut loaded = demo();
        loaded.json["patterns"][0]["automation"] = json!([{
            "inst": "0", "target": "fres",
            "points": [{"row": "9", "value": 3.0}, {"row": -2, "value": -1.0}]
        }]);
        let path = std::env::temp_dir().join("daruma-native-auto-test.drmi");
        loaded.save(&path).unwrap();
        let q = Project::load(&path).unwrap();
        let _ = std::fs::remove_file(&path);
        let curves = q.pattern_automation(0);
        assert_eq!(curves.len(), 1);
        assert_eq!(curves[0].target, AutoTarget::Fres);
        assert_eq!(
            curves[0].points,
            vec![
                crate::automation::AutoPoint { row: 0, value: 0.0 },
                crate::automation::AutoPoint { row: 1, value: 1.0 },
            ]
        );
        assert!(normalise_curves(&json!([]), 4).is_none());
    }

    #[test]
    fn schedule_plays_gain_and_cutoff_lanes_through_host_messages() {
        use crate::automation::{cutoff_of, AutoTarget};
        let mut p = demo();
        p.set_pattern_rows(0, 4);
        p.json["patterns"][0]["rows"][0][0] = json!({
            "note": 36, "inst": 0, "vol": 64, "fx": null
        });
        p.json["patterns"][0]["rows"][1][0] = json!({
            "note": 43, "inst": 0, "vol": 64, "fx": null
        });
        p.json["instruments"][0]["fx"] = json!([{
            "kind": "filtermangler", "active": true, "on": true,
            "type": "lowpass", "cutoff": 1800.0, "res": 0.25
        }]);
        assert!(p.set_automation_point(0, 0, AutoTarget::Gain, 0, 0.8));
        assert!(p.set_automation_point(0, 0, AutoTarget::Gain, 2, 0.4));
        assert!(p.set_automation_point(0, 0, AutoTarget::Cutoff, 0, 0.5));
        let (msgs, _, frames) = schedule_song(&p, 48_000.0, 0);
        assert_eq!(frames, 24000);
        let vol: Vec<&Value> = msgs.iter().filter(|m| m["t"] == "vol").collect();
        assert_eq!(vol.len(), 3);
        assert_eq!(vol[0]["at"], 6000);
        assert_eq!(vol[0]["tr"], 0);
        assert!((vol[0]["v"].as_f64().unwrap() - 0.6).abs() < 1e-9);
        assert_eq!(vol[1]["at"], 12000);
        assert!((vol[1]["v"].as_f64().unwrap() - 0.4).abs() < 1e-9);
        assert_eq!(vol[2]["at"], 18000);
        let on: Vec<&Value> = msgs.iter().filter(|m| m["t"] == "on").collect();
        assert_eq!(on.len(), 2);
        assert!((on[0]["vel"].as_f64().unwrap() - 0.8).abs() < 1e-9);
        assert!((on[1]["vel"].as_f64().unwrap() - 0.6).abs() < 1e-9);
        let lane_hz = cutoff_of(0.5);
        for note in &on {
            let stages = note["filt"]["stages"].as_array().expect("note filter");
            assert_eq!(stages.len(), 2);
            assert_eq!(stages[0]["t"], 0);
            assert!((stages[0]["fc"].as_f64().unwrap() - lane_hz).abs() < 1e-6);
            assert!((stages[1]["fc"].as_f64().unwrap() - 1800.0).abs() < 1e-6);
            assert_eq!(note["cut"].as_f64(), Some(20000.0));
        }
    }

    #[test]
    fn removing_an_instrument_remaps_only_its_automation_lanes() {
        use crate::automation::AutoTarget;
        let mut p = demo();
        p.add_instrument("Second");
        p.add_instrument("Third");
        p.set_pattern_rows(0, 4);
        assert!(p.set_automation_point(0, 0, AutoTarget::Gain, 1, 0.5));
        assert!(p.set_automation_point(0, 1, AutoTarget::Cutoff, 2, 0.4));
        assert!(p.set_automation_point(0, 2, AutoTarget::Gain, 3, 0.7));
        assert!(p.set_automation_point(0, 0, AutoTarget::Tvol, 0, 0.9));
        assert!(p.remove_instrument(1));
        assert!(p.automation_curve(0, 0, AutoTarget::Gain).is_some());
        assert_eq!(
            p.automation_curve(0, 1, AutoTarget::Gain).unwrap().points[0].value,
            0.7
        );
        assert!(p.automation_curve(0, 2, AutoTarget::Gain).is_none());
        assert!(p.automation_curve(0, 1, AutoTarget::Cutoff).is_none());
        assert!(p.automation_curve(0, 0, AutoTarget::Tvol).is_some());
        assert!(p.remove_instrument(0));
        assert_eq!(
            p.automation_curve(0, 0, AutoTarget::Gain).unwrap().points[0].value,
            0.7
        );
        assert!(p.automation_curve(0, 0, AutoTarget::Tvol).is_some());
    }

    #[test]
    fn gain_lane_drives_sample_zone_velocity_selection() {
        use crate::automation::AutoTarget;
        let mut p = demo();
        p.set_pattern_rows(0, 2);
        p.json["instruments"][0]["source"] = json!("sample");
        p.json["instruments"][0]["zones"] = json!([
            {"lo": 0, "hi": 127, "velLo": 0, "velHi": 50, "sampleId": "low",
             "root": 0, "tune": 0, "gain": 0, "start": 0, "end": 0, "loop": {"on": false}},
            {"lo": 0, "hi": 127, "velLo": 51, "velHi": 127, "sampleId": "high",
             "root": 0, "tune": 0, "gain": 0, "start": 0, "end": 0, "loop": {"on": false}}
        ]);
        p.json["samples"] = json!({
            "low": {"rate": 48000.0, "ch": 1, "d": ""},
            "high": {"rate": 48000.0, "ch": 1, "d": ""}
        });
        for row in 0..2 {
            p.json["patterns"][0]["rows"][row][0] = json!({
                "note": 36, "inst": 0, "vol": 56, "fx": null
            });
        }
        assert!(p.set_automation_point(0, 0, AutoTarget::Gain, 0, 0.2));
        assert!(p.set_automation_point(0, 0, AutoTarget::Gain, 1, 1.0));
        let (msgs, _, _) = schedule_song(&p, 48_000.0, 0);
        let on: Vec<&Value> = msgs.iter().filter(|m| m["t"] == "on").collect();
        assert_eq!(on.len(), 2);
        assert_eq!(on[0]["sample"]["id"], "low");
        assert_eq!(on[1]["sample"]["id"], "high");
    }

    #[test]
    fn schedule_sends_track_lanes_pad_moves_and_sample_windows() {
        use crate::automation::{cutoff_of, res_of, AutoTarget};
        let mut p = demo();
        p.set_pattern_rows(0, 2);
        // A muted track's fader lane is forced to silence, and sends pass through.
        p.json["tracks"][0]["mute"] = json!(true);
        assert!(p.set_automation_point(0, 0, AutoTarget::Tvol, 0, 0.8));
        assert!(p.set_automation_point(0, 0, AutoTarget::Tsnd1, 0, 0.2));
        assert!(p.set_automation_point(0, 0, AutoTarget::Tsnd1, 1, 0.35));
        let (msgs, _, _) = schedule_song(&p, 48_000.0, 0);
        let mix = msgs.iter().find(|m| m["t"] == "trkmix" && m["at"] == 0).expect("fader lane");
        assert_eq!(mix["trk"], 0);
        assert_eq!(mix["gain"], 0.0);
        let send0 = msgs.iter().find(|m| m["t"] == "snd" && m["at"] == 0).expect("send lane row 0");
        assert!((send0["level"].as_f64().unwrap() - 0.2).abs() < 1e-9);
        let send = msgs.iter().find(|m| m["t"] == "snd" && m["at"] == 6000).expect("send lane");
        assert_eq!(send["tr"], 0);
        assert_eq!(send["ret"], 1);
        assert!((send["level"].as_f64().unwrap() - 0.35).abs() < 1e-9);

        // The pad lanes send a live chain on the row, and the row's note starts
        // with the same pad.
        let mut pad = demo();
        pad.json["instruments"][0]["fx"] = json!([{
            "kind": "filtermangler", "active": true, "on": true,
            "type": "lowpass", "cutoff": 1800.0, "res": 0.25
        }]);
        assert!(pad.set_automation_point(0, 0, AutoTarget::Fcut, 0, 1.0));
        assert!(pad.set_automation_point(0, 0, AutoTarget::Fres, 0, 0.5));
        let (msgs, _, _) = schedule_song(&pad, 48_000.0, 0);
        let chain = msgs
            .iter()
            .find(|m| m["t"] == "chain" && m["at"] == 0)
            .expect("pad chain lane");
        assert_eq!(chain["inst"], 0);
        assert!((chain["filt"]["stages"][0]["fc"].as_f64().unwrap() - cutoff_of(1.0)).abs() < 1e-6);
        assert!((chain["filt"]["stages"][0]["res"].as_f64().unwrap() - res_of(0.5)).abs() < 1e-9);
        let on = msgs.iter().find(|m| m["t"] == "on").expect("note");
        assert!((on["filt"]["stages"][0]["fc"].as_f64().unwrap() - cutoff_of(1.0)).abs() < 1e-6);

        // A sample instrument's window lanes move its `win` message and the
        // note-on's sample payload.
        let mut smp = demo();
        smp.json["instruments"][0]["source"] = json!("sample");
        smp.json["instruments"][0]["zones"] = json!([{
            "sampleId": "s1", "lo": 0, "hi": 127, "root": 36,
            "start": 48, "end": 432,
            "loop": {"on": true, "start": 96, "end": 384}
        }]);
        smp.json["samples"] = json!({
            "s1": { "rate": 48000.0, "ch": 1, "d": "A".repeat(2564) }
        });
        assert!(smp.set_automation_point(0, 0, AutoTarget::Sstart, 0, 0.25));
        assert!(smp.set_automation_point(0, 0, AutoTarget::Send, 0, 0.75));
        assert!(smp.set_automation_point(0, 0, AutoTarget::Sloop1, 0, 0.7));
        assert!(smp.set_automation_point(0, 0, AutoTarget::Sloop1, 1, 0.6));
        let (msgs, _, _) = schedule_song(&smp, 48_000.0, 0);
        let win0 = msgs.iter().find(|m| m["t"] == "win" && m["at"] == 0).expect("window lane");
        assert!((win0["start"].as_f64().unwrap() - 0.25).abs() < 1e-9);
        assert!((win0["end"].as_f64().unwrap() - 0.75).abs() < 1e-9);
        assert_eq!(win0["loop"], true);
        assert!((win0["loopStart"].as_f64().unwrap() - 0.2).abs() < 1e-3);
        assert!((win0["loopEnd"].as_f64().unwrap() - 0.7).abs() < 1e-3);
        let win1 = msgs.iter().find(|m| m["t"] == "win" && m["at"] == 6000).expect("window lane row 1");
        assert!((win1["loopEnd"].as_f64().unwrap() - 0.6).abs() < 1e-9);
        let on = msgs.iter().find(|m| m["t"] == "on").expect("sample note");
        assert!((on["sample"]["start"].as_f64().unwrap() - 0.25).abs() < 1e-9);
        assert!((on["sample"]["end"].as_f64().unwrap() - 0.75).abs() < 1e-9);
        assert_eq!(on["sample"]["loop"], true);
        assert!((on["sample"]["loopStart"].as_f64().unwrap() - 0.2).abs() < 1e-3);
        assert!((on["sample"]["loopEnd"].as_f64().unwrap() - 0.7).abs() < 1e-3);
    }

    #[test]
    fn schedule_expands_one_cell_chords_and_edits_clear_them() {
        let mut p = demo();
        p.json["patterns"][0]["rows"][0][0] = json!({
            "note": 36, "chord": [40, 43, 40], "inst": 0, "vol": 64, "fx": null
        });
        assert_eq!(p.cell_notes(0, 0, 0), vec![36.0, 40.0, 43.0]);
        let (msgs, _, _) = schedule_song(&p, 48000.0, 0);
        let on: Vec<&Value> = msgs.iter().filter(|m| m["t"] == "on").collect();
        assert_eq!(on.len(), 3);
        for (msg, degree) in on.iter().zip([36.0_f64, 40.0, 43.0]) {
            let hz = p.degree_to_hz(degree);
            assert!((msg["hz"].as_f64().unwrap() - hz).abs() < 0.01);
            assert_eq!(msg["at"], 0);
            assert_eq!(msg["trk"], 0);
        }
        // Typing a new note clears the hidden chord, and clearing the note
        // removes it as well.
        assert!(p.set_note(0, 0, 0, 41.0, 0));
        assert_eq!(p.cell_notes(0, 0, 0), vec![41.0]);
        assert!(p.json["patterns"][0]["rows"][0][0].get("chord").is_none());
        p.json["patterns"][0]["rows"][0][0]["chord"] = json!([44, 47]);
        assert!(p.clear_note(0, 0, 0));
        assert!(p.cell_notes(0, 0, 0).is_empty());
        assert!(p.json["patterns"][0]["rows"][0][0].get("chord").is_none());
    }

    #[test]
    fn pattern_order_and_track_ops_keep_shape() {
        let mut p = demo();
        p.set_pattern_rows(0, 8);
        assert_eq!(p.pattern_rows(0), 8);
        assert_eq!(p.cell_note(0, 0, 0), Some(36.0));
        let tr = p.add_track("Snare");
        assert_eq!(tr, 1);
        assert_eq!(p.track_count(0), 2);
        assert_eq!(p.track_name(1), "Snare");
        let pat = p.add_pattern();
        assert_eq!(pat, 1);
        assert_eq!(p.pattern_rows(pat), 32);
        assert_eq!(p.track_count(pat), 2);
        let dup = p.duplicate_pattern(0).unwrap();
        assert_eq!(p.pattern_name(dup), "P0 copy");
        assert!(p.add_order_slot(dup));
        assert_eq!(p.order(), vec![0, dup]);
        assert!(p.move_order_slot(1, -1));
        assert_eq!(p.order(), vec![dup, 0]);
        assert!(p.remove_order_slot(0));
        assert_eq!(p.order(), vec![0]);
        p.set_track_gain(0, 0.5);
        p.set_track_mute(0, true);
        assert!(!p.track_audible(0));
        p.set_track_mute(0, false);
        p.set_track_solo(0, true);
        assert!(p.track_audible(0));
        p.clear_solos();
        p.set_track_send(0, 2, 0.4);
        assert_eq!(p.track_sends(0)[2], 0.4);
    }

    #[test]
    fn instrument_ops_mod_and_filter_chain() {
        let mut p = demo();
        let inst = p.add_instrument("Pad");
        assert_eq!(inst, 1);
        assert!(p.duplicate_instrument(0).is_some());
        assert_eq!(p.instrument_count(), 3);
        p.set_note(0, 1, 0, 40.0, 1);
        assert!(p.remove_instrument(0));
        // The note now points at the shifted index.
        assert_eq!(p.cell_inst(0, 1, 0), Some(0));

        let raw = json!({ "sources": [{ "wave": 99, "rate": 0.0 }], "routes": [{ "src": 9, "dest": 99, "amount": 5, "by": -9, "param": 7 }] });
        let m = Project::normalize_mod(Some(&raw));
        assert_eq!(m["sources"].as_array().unwrap().len(), 5);
        assert_eq!(m["sources"][0]["wave"], 7);
        assert_eq!(m["sources"][0]["rate"], 0.01);
        assert_eq!(m["routes"][0]["src"], 4);
        assert_eq!(m["routes"][0]["dest"], 19);
        assert_eq!(m["routes"][0]["amount"], 1.0);
        assert_eq!(m["routes"][0]["param"], 7);
        assert_eq!(m["routes"][0]["by"], -1);
        p.set_mod_json(0, &m);
        let msg = p.mod_message(0);
        assert_eq!(msg["t"], "mod");
        assert_eq!(msg["sources"].as_array().unwrap().len(), 5);

        let dev = json!({ "kind": "filtermangler", "on": true, "active": true, "type": "highpass", "cutoff": 600.0, "res": 0.4, "drive": 0.2, "mix": 0.8, "sweepSync": 3, "mod": 0.5 });
        p.json["instruments"][0]["fx"] = json!([dev]);
        let chain = chain_message(&p, 0);
        assert_eq!(chain["filt"]["stages"][0]["t"], 2);
        assert_eq!(chain["filt"]["stages"][0]["fc"], 600.0);
        assert!((chain["filt"]["stages"][0]["rate"].as_f64().unwrap() - 4.0).abs() < 1e-9);
    }

    #[test]
    fn sample_zones_build_a_sample_payload() {
        let mut p = demo();
        p.json["samples"] = json!({
            "s1": { "id": "s1", "rate": 48000.0, "ch": 1, "d": "AAAAAAAAAAAAAAAAAAAAAA==" }
        });
        p.json["instruments"][0]["source"] = json!("sample");
        p.json["instruments"][0]["zones"] = json!([{
            "sampleId": "s1", "lo": 0, "hi": 60, "root": 36, "mute": false,
            "gain": -6.0, "tune": 0.0, "velLo": 0, "velHi": 127,
            "start": 0, "end": 0, "loop": { "on": false, "start": 0, "end": 0 }
        }]);
        let meta = p.sample_meta("s1").unwrap();
        assert_eq!(meta.frames, 4);
        let smp = p.sample_messages();
        assert_eq!(smp.len(), 1);
        assert_eq!(smp[0]["t"], "smp");
        let (msgs, _, _) = schedule_song(&p, 48000.0, 0);
        let on = msgs.iter().find(|m| m["t"] == "on").unwrap();
        assert_eq!(on["src"], 1);
        assert_eq!(on["sample"]["id"], "s1");
        assert!((on["sample"]["ratio"].as_f64().unwrap() - 1.0).abs() < 1e-9);
        assert!((on["sample"]["gain"].as_f64().unwrap() - 0.501187).abs() < 1e-4);
        assert_eq!(on["sample"]["psKey"], "zone:0");
        // A chord-wheel audition note carries the same sample payload.
        let live = p.audition_note_messages(0, &[36.0], 0.85);
        assert_eq!(live.len(), 1);
        assert_eq!(live[0]["src"], 1);
        assert_eq!(live[0]["sample"]["id"], "s1");
        assert_eq!(live[0]["trk"], AUDITION_TRACK);
    }

    #[test]
    fn audition_messages_play_each_voice_on_its_own_audition_track() {
        let p = demo();
        let msgs = p.audition_note_messages(0, &[36.0, 40.0, 43.0], 0.85);
        assert_eq!(msgs.len(), 3);
        for (i, m) in msgs.iter().enumerate() {
            assert_eq!(m["t"], "on");
            assert_eq!(m["inst"], 0);
            assert_eq!(m["trk"], AUDITION_TRACK + i);
            assert_eq!(m["at"], 0);
            assert_eq!(m["src"], 0);
            assert_eq!(m["gate"], 0);
            assert_eq!(m["sample"], Value::Null);
            assert!((m["vel"].as_f64().unwrap() - 0.85).abs() < 1e-9);
        }
        assert!((msgs[0]["hz"].as_f64().unwrap() - p.degree_to_hz(36.0)).abs() < 1e-9);
        let offs = p.audition_off_messages(0, 3);
        assert_eq!(offs.len(), 3);
        for (i, m) in offs.iter().enumerate() {
            assert_eq!(m["t"], "off");
            assert_eq!(m["inst"], 0);
            assert_eq!(m["trk"], AUDITION_TRACK + i);
            assert_eq!(m["at"], 0);
        }
        // Controller notes use the same voice tracks, one track per key.
        let live = p.live_note_message(0, 2, 40.0, 0.75).unwrap();
        assert_eq!(live["t"], "on");
        assert_eq!(live["trk"], AUDITION_TRACK + 2);
        assert_eq!(live["vel"], 0.75);
        assert!((live["hz"].as_f64().unwrap() - p.degree_to_hz(40.0)).abs() < 1e-9);
        assert!(p.live_note_message(0, AUDITION_VOICES, 40.0, 0.75).is_none());
        let off = p.live_note_off_message(0, 2);
        assert_eq!(off["t"], "off");
        assert_eq!(off["trk"], AUDITION_TRACK + 2);
        assert_eq!(off["at"], 0);
    }

    #[test]
    fn sample_zone_ps_travels_normalised_in_the_note_payload() {
        let mut p = demo();
        p.json["samples"] = json!({
            "s1": { "id": "s1", "rate": 48000.0, "ch": 1, "d": "AAAAAAAAAAAAAAAAAAAAAA==" }
        });
        p.json["instruments"][0]["source"] = json!("sample");
        p.json["instruments"][0]["zones"] = json!([{
            "sampleId": "s1", "lo": 0, "hi": 60, "root": 36, "mute": false,
            "gain": 0.0, "tune": 0.0, "velLo": 0, "velHi": 127,
            "start": 0, "end": 0, "loop": { "on": false, "start": 0, "end": 0 },
            "ps": { "mode": 9, "stretch": 999999, "freeze": true }
        }]);
        let (msgs, _, _) = schedule_song(&p, 48000.0, 0);
        let on = msgs.iter().find(|m| m["t"] == "on").unwrap();
        let ps = &on["sample"]["ps"];
        // The mode clamps to Shorten (2), stretch to that mode's 1.0 cap, and
        // the fields a partial zone omits are filled from the defaults.
        assert_eq!(ps["mode"], 2);
        assert_eq!(ps["stretch"], 1.0);
        assert_eq!(ps["freeze"], true);
        assert_eq!(ps["windowSize"], 4096);
        assert_eq!(ps["binauralHz"], 10.0);
        assert!(ps["freeFilter"]["points"].is_array());
    }

    fn roll_project() -> Project {
        let mut p = demo();
        let cell = json!({ "note": null, "inst": null, "vol": null, "fx": null });
        let rows: Vec<Value> = (0..32).map(|_| json!([cell.clone(), cell.clone()])).collect();
        p.json["patterns"][0]["lines"] = json!(32);
        p.json["patterns"][0]["rows"] = Value::Array(rows);
        p.json["tracks"] = json!([
            { "name": "Lead", "gain": 0.9, "voices": 4 },
            { "name": "Mono", "gain": 0.9, "voices": 1 }
        ]);
        p.json["instruments"] = json!([
            { "name": "Poly", "wave": "saw", "attack": 0.004, "decay": 0.2, "sustain": 0.5, "release": 0.1, "cutoff": 900, "res": 0.3, "gain": 0.55, "pan": 0.5 },
            { "name": "Mono", "wave": "saw", "attack": 0.004, "decay": 0.2, "sustain": 0.5, "release": 0.1, "cutoff": 900, "res": 0.3, "gain": 0.55, "pan": 0.5, "mono": true }
        ]);
        p
    }

    #[test]
    fn plan_start_placement_matches_the_piano_roll_checks() {
        let close = |a: f64, b: f64| (a - b).abs() <= 1e-6;
        let no_swing = |_r: f64| 0.0;
        let p = plan_start_placement(7.5, 0.0, 64.0, 63.833, 6.0, no_swing);
        assert!(p.row == 7 && p.at == 3 && close(p.start, 7.5));
        let p = plan_start_placement(9.5, 0.0, 9.0, 17.833, 6.0, no_swing);
        assert!(p.row == 9 && p.at == 3 && close(p.start, 9.5));
        let p = plan_start_placement(11.5, 0.0, 9.0, 17.833, 6.0, no_swing);
        assert!(p.row == 9 && p.start < 10.0 && p.at == 5);
        let p = plan_start_placement(7.5, 8.0, 64.0, 63.833, 6.0, no_swing);
        assert!(p.row == 8 && p.at == 0 && close(p.start, 8.0));
        let swing = |r: f64| if (r - 7.0).abs() < 1e-9 { 1.5 } else { 0.0 };
        let p = plan_start_placement(7.5, 0.0, 64.0, 63.833, 6.0, swing);
        assert!(p.row == 7 && p.at == 2 && close(p.start, 7.0 + 1.5 / 6.0 + 2.0 / 6.0));
        let p = plan_start_placement(10.0, 0.0, 64.0, 8.833, 6.0, no_swing);
        assert!(p.start <= 8.833 + 1e-6 && p.row == 8);
        let tail_swing = |r: f64| if (r - 9.0).abs() < 1e-9 { 1.5 } else { 0.0 };
        let p = plan_start_placement(9.5, 0.0, 9.0, 9.1, 6.0, tail_swing);
        assert!(p.row == 8 && p.start <= 9.1 + 1e-6);
    }

    #[test]
    fn bar_edges_and_drawn_gate_follow_the_html_roll() {
        // Drawn gate snaps to ticks, ends at the pattern end and keeps one tick.
        assert!((drawn_end(2.0, 4.4, 6.0, 32) - 4.333333333).abs() < 1e-5);
        assert!((drawn_end(2.0, 1.0, 6.0, 32) - (2.0 + 1.0 / 6.0)).abs() < 1e-9);
        assert!((drawn_end(2.0, 99.0, 6.0, 32) - 32.0).abs() < 1e-9);
        // A short bar still leaves a middle to grab.
        let bar = (2.0, 3.0);
        assert_eq!(time_edge_at(bar.0, bar.1, 2.01, 20.0), Some(TimeEdge::Start));
        assert_eq!(time_edge_at(bar.0, bar.1, 2.5, 20.0), None);
        assert_eq!(time_edge_at(bar.0, bar.1, 2.99, 20.0), Some(TimeEdge::End));
        // A full-height tail is not grabbable in the row below it.
        assert_eq!(time_edge_at(bar.0, bar.1, 3.05, 20.0), None);
        // A tiny bar can be grabbed just past its tail.
        assert_eq!(time_edge_at(2.0, 2.05, 2.06, 20.0), Some(TimeEdge::End));
    }

    #[test]
    fn add_note_grows_voices_and_gate_only_cells_lose_old_timing() {
        let mut p = roll_project();
        let pat = 0;
        assert_eq!(p.add_cell_note(pat, 0, 0, 36.0), AddNote::Added);
        assert_eq!(p.add_cell_note(pat, 0, 0, 36.0), AddNote::Present);
        assert_eq!(p.add_cell_note(pat, 0, 0, 40.0), AddNote::Added);
        assert_eq!(p.cell_notes(pat, 0, 0), vec![36.0, 40.0]);
        // Four voices fit initially; the fifth raises the track limit.
        for d in [43.0, 47.0, 50.0] {
            assert_eq!(p.add_cell_note(pat, 0, 0, d), AddNote::Added);
        }
        assert_eq!(p.track_voices(0), 5);
        // A cell with only a gate forgets its old timing when a note arrives.
        p.set_cell_len_raw(pat, 2, 0, Some(4));
        assert!(p.cell_has_timing(pat, 2, 0));
        assert_eq!(p.write_note_at(pat, 2, 0, 48.0, 0, None), AddNote::Added);
        assert_eq!(p.cell_len_ticks(pat, 2, 0), None);
        assert_eq!(p.cell_note(pat, 2, 0), Some(48.0));
        // A dragged draw pins the explicit gate.
        assert_eq!(p.write_note_at(pat, 4, 0, 48.0, 0, Some(9)), AddNote::Added);
        assert_eq!(p.cell_len_ticks(pat, 4, 0), Some(9));
        // A cell at MAX_VOICES refuses another voice.
        for d in [52.0, 55.0, 59.0] {
            let _ = p.add_cell_note(pat, 0, 0, d);
        }
        assert_eq!(p.cell_notes(pat, 0, 0).len(), MAX_VOICES);
        assert_eq!(p.add_cell_note(pat, 0, 0, 62.0), AddNote::Full);
    }

    #[test]
    fn relocate_event_moves_between_rows_without_crossing_events() {
        let mut p = roll_project();
        let pat = 0;
        // Erased destination keeps lane values; the event's own values win.
        p.set_cell_inst(pat, 7, 0, Some(5));
        p.write_note_at(pat, 8, 0, 0.0, 2, None);
        assert!(p.relocate_event(pat, 8, 0, 7));
        assert_eq!(p.cell_note(pat, 7, 0), Some(0.0));
        assert_eq!(p.cell_inst(pat, 7, 0), Some(2));
        assert_eq!(p.cell_note(pat, 8, 0), None);
        // A lane value survives when the moving event has none.
        let mut p = roll_project();
        p.set_cell_inst(pat, 7, 0, Some(5));
        p.write_note_at(pat, 8, 0, 0.0, 0, None);
        p.set_cell_inst(pat, 8, 0, None);
        assert!(p.relocate_event(pat, 8, 0, 7));
        assert_eq!(p.cell_inst(pat, 7, 0), Some(5));
        // A later move may not cross the next event; an earlier move may not
        // cross the previous one.
        let mut p = roll_project();
        p.write_note_at(pat, 8, 0, 0.0, 0, None);
        p.write_note_at(pat, 10, 0, 1.0, 0, None);
        assert!(!p.relocate_event(pat, 8, 0, 11));
        assert!(!p.relocate_event(pat, 10, 0, 8));
        assert!(p.relocate_event(pat, 8, 0, 9));
        assert_eq!(p.cell_note(pat, 9, 0), Some(0.0));
        // An occupied destination refuses, and timing blocks a destination too.
        let mut p = roll_project();
        p.write_note_at(pat, 4, 0, 0.0, 0, None);
        p.write_note_at(pat, 5, 0, 1.0, 0, None);
        p.write_note_at(pat, 6, 0, 2.0, 0, None);
        assert!(!p.relocate_event(pat, 4, 0, 8));
        assert!(!p.relocate_event(pat, 4, 0, 6));
        p.set_cell_len_raw(pat, 9, 0, Some(2));
        assert!(!p.relocate_event(pat, 4, 0, 9));
    }

    #[test]
    fn timing_gate_holds_and_retriggers_match_the_roll() {
        let mut p = roll_project();
        let pat = 0;
        p.write_note_at(pat, 4, 0, 48.0, 0, None);
        // bar end follows the next event, and start_of_row includes micro-time.
        p.write_note_at(pat, 8, 0, 50.0, 0, None);
        assert!((p.bar_end_at(pat, 0, 4) - 8.0).abs() < 1e-9);
        p.set_timing(pat, 4, 0, 3, None, None);
        assert!((p.start_of_row(pat, 0, 4) - (4.0 + 0.5)).abs() < 1e-9);
        // Adding a note at row 6 holds row 4's current end with an explicit gate.
        let held = p.gate_before_add(pat, 0, 6).expect("holds the bar above");
        assert_eq!(held.0, 4);
        assert_eq!(held.1, 21);
        p.set_cell_len_raw(pat, held.0, 0, Some(held.1));
        assert_eq!(p.cell_len_ticks(pat, 4, 0), Some(21));
        // A free cell below the held bar retriggers the same pitch and trims it.
        let trimmed = p.retrigger_gate(pat, 0, 4, 6).expect("trims to row 6");
        assert_eq!(trimmed, (4, 9));
        // No hold for a mono instrument, a cell already holding a chord at the
        // voice limit, or when the target row already has an event.
        let mut mono = roll_project();
        mono.write_note_at(pat, 4, 0, 48.0, 1, None);
        mono.set_cell_inst(pat, 4, 0, Some(1));
        assert_eq!(mono.gate_before_add(pat, 0, 6), None);
        let mut full = roll_project();
        full.json["tracks"][0]["voices"] = json!(1);
        full.write_note_at(pat, 4, 0, 48.0, 0, None);
        assert_eq!(full.gate_before_add(pat, 0, 6), None);
        let mut busy = roll_project();
        busy.write_note_at(pat, 4, 0, 48.0, 0, None);
        busy.write_note_at(pat, 6, 0, 50.0, 0, None);
        assert_eq!(busy.gate_before_add(pat, 0, 6), None);
    }

    #[test]
    fn move_transpose_and_remove_keep_chord_voices_consistent() {
        let mut p = roll_project();
        let pat = 0;
        p.write_note_at(pat, 4, 0, 48.0, 0, None);
        p.write_note_at(pat, 4, 0, 52.0, 0, None);
        // Moving one voice within its cell changes only that pitch.
        assert!(p.move_note_at(pat, 4, 0, 48.0, 4, 0, 47.0, None));
        assert_eq!(p.cell_notes(pat, 4, 0), vec![47.0, 52.0]);
        // Transposing both selected voices clamps at the tuning edge and drops a
        // duplicate on collision.
        assert_eq!(p.transpose_notes_at(pat, &[(4, 0, 47.0), (4, 0, 52.0)], 1.0), 2);
        assert_eq!(p.cell_notes(pat, 4, 0), vec![48.0, 53.0]);
        assert_eq!(p.transpose_notes_at(pat, &[(4, 0, 48.0)], 1.0), 1);
        assert_eq!(p.cell_notes(pat, 4, 0), vec![49.0, 53.0]);
        // Moving onto a polyphonic destination joins its chord and carries timing.
        p.set_timing(pat, 4, 0, 2, Some(5), None);
        p.write_note_at(pat, 8, 0, 60.0, 0, None);
        assert!(p.move_note_at(pat, 4, 0, 49.0, 8, 0, 61.0, None));
        assert_eq!(p.cell_notes(pat, 8, 0), vec![60.0, 61.0]);
        assert_eq!(p.cell_notes(pat, 4, 0), vec![53.0]);
        assert_eq!(p.cell_len_ticks(pat, 8, 0), None);
        // Empty destination takes the timing with it.
        p.write_note_at(pat, 10, 0, 55.0, 0, Some(4));
        assert!(p.move_note_at(pat, 10, 0, 55.0, 12, 0, 57.0, None));
        assert_eq!(p.cell_notes(pat, 12, 0), vec![57.0]);
        assert_eq!(p.cell_len_ticks(pat, 12, 0), Some(4));
        assert_eq!(p.cell_len_ticks(pat, 10, 0), None);
        // A mono destination replaces what was there.
        p.write_note_at(pat, 14, 1, 48.0, 1, None);
        p.write_note_at(pat, 16, 1, 50.0, 1, None);
        assert!(p.move_note_at(pat, 14, 1, 48.0, 16, 1, 52.0, None));
        assert_eq!(p.cell_notes(pat, 16, 1), vec![52.0]);
        // Two cells with a null instrument take the caller's instrument.
        p.set_note(pat, 24, 0, 60.0, 0);
        p.set_cell_inst(pat, 24, 0, None);
        assert!(p.move_note_at(pat, 24, 0, 60.0, 26, 0, 64.0, Some(1)));
        assert_eq!(p.cell_notes(pat, 26, 0), vec![64.0]);
        assert_eq!(p.cell_inst(pat, 26, 0), Some(1));
        // Removing one voice hands the root to the next chord voice; removing
        // the last voice clears timing.
        p.write_note_at(pat, 20, 0, 48.0, 0, Some(3));
        p.write_note_at(pat, 20, 0, 52.0, 0, None);
        assert!(p.remove_note_at(pat, 20, 0, Some(48.0)));
        assert_eq!(p.cell_notes(pat, 20, 0), vec![52.0]);
        assert_eq!(p.cell_len_ticks(pat, 20, 0), Some(3));
        assert!(p.remove_note_at(pat, 20, 0, Some(52.0)));
        assert_eq!(p.cell_notes(pat, 20, 0), Vec::<f64>::new());
        assert_eq!(p.cell_len_ticks(pat, 20, 0), None);
    }

    #[test]
    fn scheduler_uses_micro_time_swing_gates_and_sustained_lengths() {
        let mut p = roll_project();
        let pat = 0;
        // 120 BPM, speed 6: 6000 frames per row, 1000 frames per tick.
        p.write_note_at(pat, 0, 0, 48.0, 0, Some(6));
        p.set_timing(pat, 0, 0, 2, Some(6), None);
        p.write_note_at(pat, 4, 0, 50.0, 0, None);
        p.write_note_at(pat, 4, 0, 53.0, 0, None);
        p.write_note_at(pat, 8, 0, 55.0, 0, None);
        p.json["swing"] = json!(0.5);
        let (msgs, _, _) = schedule_song(&p, 48000.0, 0);
        let ons: Vec<&Value> = msgs.iter().filter(|m| m["t"] == "on").collect();
        let offs: Vec<&Value> = msgs.iter().filter(|m| m["t"] == "off").collect();
        // Row 0 +2 ticks starts at 2000 frames and its explicit 6-tick gate ends
        // at 8000 frames, even though the next event is row 4.
        assert_eq!(ons[0]["at"], 2000);
        assert_eq!(offs[0]["at"], 8000);
        // Row 4 is even (no swing), starts at 24000; both chord voices end at
        // row 8 = 48000 (unless row 8 is odd, which it is not).
        assert_eq!(ons[1]["at"], 24000);
        assert_eq!(ons[2]["at"], 24000);
        assert!(offs.iter().any(|m| m["at"] == 48000));
        // Row 8 holds to the pattern end: 32 rows * 6000 = 192000 frames.
        assert_eq!(ons[3]["at"], 48000);
        assert!(offs.iter().any(|m| m["at"] == 192000));
        // Swing delays odd rows by 0.5 * speed * 0.5 = 1.5 ticks.
        let mut q = roll_project();
        q.write_note_at(pat, 1, 0, 48.0, 0, Some(1));
        q.json["swing"] = json!(0.5);
        let (msgs, _, _) = schedule_song(&q, 48000.0, 0);
        let on = msgs.iter().find(|m| m["t"] == "on").unwrap();
        let off = msgs.iter().find(|m| m["t"] == "off").unwrap();
        assert_eq!(on["at"], 6000 + 1500);
        assert_eq!(off["at"], 6000 + 1500 + 1000);
    }

    #[test]
    fn explicit_gate_tokens_keep_overlapping_notes_from_cutting_each_other() {
        let mut p = roll_project();
        let pat = 0;
        // Row 0's explicit 10-tick gate ends at 10000 frames, after row 1
        // begins at 6000 frames. Its off carries that attack's gate token.
        p.write_note_at(pat, 0, 0, 48.0, 0, Some(10));
        p.write_note_at(pat, 1, 0, 50.0, 0, None);
        let (msgs, _, _) = schedule_song(&p, 48000.0, 0);
        let ons: Vec<&Value> = msgs.iter().filter(|m| m["t"] == "on").collect();
        let offs: Vec<&Value> = msgs.iter().filter(|m| m["t"] == "off").collect();
        assert_eq!(ons.len(), 2);
        let gate0 = ons[0]["gate"].as_u64().unwrap();
        assert!(gate0 > 0);
        assert_eq!(ons[0]["at"], 0);
        assert_eq!(ons[1]["at"], 6000);
        assert_eq!(ons[1]["gate"], 0);
        let first_off = offs.iter().find(|m| m["gate"] == gate0).unwrap();
        assert_eq!(first_off["at"], 10000);
        // The sustained row 1 off is untokened and holds to the pattern end.
        let held_off = offs
            .iter()
            .find(|m| m["gate"] == 0 && m["at"] == 192000)
            .unwrap();
        assert_eq!(held_off["at"], 192000);
        // Two explicit gates in a row get different tokens and keep their own
        // end frames.
        let mut q = roll_project();
        q.write_note_at(pat, 0, 0, 48.0, 0, Some(10));
        q.write_note_at(pat, 1, 0, 50.0, 0, Some(2));
        let (msgs, _, _) = schedule_song(&q, 48000.0, 0);
        let ons: Vec<&Value> = msgs.iter().filter(|m| m["t"] == "on").collect();
        let offs: Vec<&Value> = msgs.iter().filter(|m| m["t"] == "off").collect();
        let gate0 = ons[0]["gate"].as_u64().unwrap();
        let gate1 = ons[1]["gate"].as_u64().unwrap();
        assert!(gate0 > 0 && gate1 > 0 && gate0 != gate1);
        assert_eq!(
            offs.iter().find(|m| m["gate"] == gate0).unwrap()["at"],
            10000
        );
        assert_eq!(
            offs.iter().find(|m| m["gate"] == gate1).unwrap()["at"],
            8000
        );
    }

    #[test]
    fn gate_cells_release_the_sounding_instrument_and_gate() {
        let mut p = roll_project();
        let pat = 0;
        p.write_note_at(pat, 0, 0, 48.0, 1, Some(10));
        // The gate cell has no instrument of its own.
        assert!(p.set_note(pat, 2, 0, -1.0, 0));
        let (msgs, _, _) = schedule_song(&p, 48000.0, 0);
        let on = msgs.iter().find(|m| m["t"] == "on").unwrap();
        assert_eq!(on["inst"], 1);
        let gate = on["gate"].as_u64().unwrap();
        assert!(gate > 0);
        let gate_off = msgs
            .iter()
            .find(|m| m["t"] == "off" && m["at"] == 12000)
            .unwrap();
        assert_eq!(gate_off["inst"], 1);
        assert_eq!(gate_off["gate"], gate);
        // A note cell with a null instrument keeps the track's last choice.
        assert!(p.write_note_at(pat, 4, 0, 52.0, 0, None) == AddNote::Added);
        p.set_cell_inst(pat, 4, 0, None);
        let (msgs, _, _) = schedule_song(&p, 48000.0, 0);
        let late = msgs
            .iter()
            .filter(|m| m["t"] == "on")
            .find(|m| m["at"] == 24000)
            .unwrap();
        assert_eq!(late["inst"], 1);
    }

    #[test]
    fn midi_learn_normalises_replaces_and_removes() {
        let mut p = Project::from_json_str(
            r#"{"title":"T","patterns":[],"midiLearn":[
                {"cc":300,"channel":99,"target":"master","label":"Master level"},
                {"cc":12,"target":"tempo"},
                {"cc":"bad","target":"nope"},
                {"cc":74,"channel":-5,"target":"swing"}
            ]}"#,
        )
        .unwrap();
        let list = p.midi_learn();
        assert_eq!(list.len(), 3);
        assert_eq!(list[0].cc, 127);
        assert_eq!(list[0].channel, 15);
        assert_eq!(list[0].target, "master");
        assert_eq!(list[1].cc, 12);
        assert_eq!(list[1].channel, -1);
        assert_eq!(list[1].label, "");
        assert_eq!(list[2].channel, -1);
        // The stored array is canonical after load, matching the web normaliser.
        assert_eq!(p.json["midiLearn"].as_array().unwrap().len(), 3);
        assert_eq!(p.json["midiLearn"][0]["channel"], 15);
        assert!(p.json["midiLearn"][1].get("label").is_none());

        // One assignment per target: learning tempo replaces the old entry.
        assert!(p.set_midi_learn_binding(crate::midi::MidiLearnBinding {
            cc: 20,
            channel: 2,
            target: "tempo".into(),
            label: "Tempo".into(),
        }));
        let tempo = p
            .midi_learn()
            .into_iter()
            .find(|b| b.target == "tempo")
            .unwrap();
        assert_eq!((tempo.cc, tempo.channel), (20, 2));
        assert_eq!(tempo.label, "Tempo");
        assert_eq!(p.midi_learn().len(), 3);
        assert!(!p.set_midi_learn_binding(crate::midi::MidiLearnBinding {
            cc: 1,
            channel: 0,
            target: "".into(),
            label: String::new(),
        }));
        assert!(p.remove_midi_learn_binding("master"));
        assert!(p.midi_learn().iter().all(|b| b.target != "master"));
        assert!(!p.remove_midi_learn_binding("master"));

        // A song without the field stays untouched until something is learned.
        let mut q = demo();
        q.normalise_midi_learn();
        assert!(q.json.get("midiLearn").is_none());
    }

    #[test]
    fn midi_learn_controls_apply_the_web_ranges_and_effects() {
        let mut p = demo();
        p.add_instrument("Lead");
        p.add_track("Snare");
        p.json["returns"] = json!([
            {"name": "Room", "gain": 0.5, "pan": 0.4, "type": "lowpass", "cutoff": 2500, "res": 0.2},
            {"name": "Return B", "gain": 0.5, "pan": 0.5, "type": "lowpass", "cutoff": 8000, "res": 0.1}
        ]);
        p.json["audioTracks"] = json!([
            {"name": "Audio 1", "gain": 0.9},
            {"name": "", "gain": 0.9}
        ]);

        assert_eq!(p.apply_midi_control("master", 0.5), Some(MidiControlEffect::Master));
        assert!((p.master_gain() - 0.7).abs() < 1e-9);
        p.apply_midi_control("master", 1.0);
        assert!((p.master_gain() - 1.4).abs() < 1e-9);
        p.apply_midi_control("master", 4.0);
        assert!((p.master_gain() - 1.4).abs() < 1e-9);

        assert_eq!(p.apply_midi_control("tempo", 0.0), Some(MidiControlEffect::Tempo));
        assert_eq!(p.bpm(), 20.0);
        p.apply_midi_control("tempo", 0.5);
        assert_eq!(p.bpm(), 510.0);
        p.apply_midi_control("tempo", 1.0);
        assert_eq!(p.bpm(), 999.0);

        assert_eq!(p.apply_midi_control("swing", 0.9), Some(MidiControlEffect::Swing));
        assert_eq!(p.json["swing"], json!(0.75));

        assert_eq!(
            p.apply_midi_control("track:1:gain", 0.4),
            Some(MidiControlEffect::TrackGain(1))
        );
        assert!((p.track_gain(1) - 0.4).abs() < 1e-9);
        assert_eq!(
            p.apply_midi_control("track:0:gain", 1.0),
            Some(MidiControlEffect::TrackGain(0))
        );
        assert!((p.track_gain(0) - 1.0).abs() < 1e-9);
        assert_eq!(p.apply_midi_control("track:9:gain", 0.5), None);

        assert_eq!(
            p.apply_midi_control("return:0:gain", 0.3),
            Some(MidiControlEffect::ReturnGain(0))
        );
        let bus = p.return_bus(0);
        assert!((num(&bus, "gain", 0.0) - 0.3).abs() < 1e-9);
        assert_eq!(bus["name"], "Room");
        assert_eq!(p.apply_midi_control("return:8:gain", 0.5), None);

        assert_eq!(
            p.apply_midi_control("inst:0:cutoff", 0.5),
            Some(MidiControlEffect::InstrumentChain(0))
        );
        assert!((p.instrument_amp(0).cutoff - 8050.0).abs() < 1e-6);
        assert_eq!(
            p.apply_midi_control("inst:0:res", 0.4),
            Some(MidiControlEffect::InstrumentChain(0))
        );
        assert!((p.instrument_amp(0).res - 0.4).abs() < 1e-9);
        p.apply_midi_control("inst:0:res", 1.0);
        assert!((p.instrument_amp(0).res - 0.95).abs() < 1e-9);
        let chain = chain_message(&p, 0);
        assert!((num(&chain["amp"], "cutoff", 0.0) - 8050.0).abs() < 1e-6);
        assert_eq!(p.apply_midi_control("inst:5:cutoff", 0.5), None);

        assert_eq!(
            p.apply_midi_control("audio:0:gain", 0.25),
            Some(MidiControlEffect::AudioGain(0))
        );
        assert!((p.audio_track_gain(0) - 0.25).abs() < 1e-9);
        assert_eq!(p.audio_track_name(0), "Audio 1");
        assert_eq!(p.audio_track_name(1), "Audio 2");
        assert_eq!(p.apply_midi_control("audio:5:gain", 0.5), None);
        assert_eq!(p.apply_midi_control("bogus", 0.5), None);
        assert_eq!(p.apply_midi_control("master", f64::NAN), None);
    }

    #[test]
    fn tuning_updates_and_scheduled_notes_carry_the_data_the_host_needs() {
        let mut p = demo();
        let msg = p.tuning_message();
        assert_eq!(msg["t"], "tuning");
        assert_eq!(msg["divisions"], 12.0);
        assert_eq!(msg["periodCents"], 1200.0);
        assert!((msg["rootHz"].as_f64().unwrap() - 16.351597831287414).abs() < 1e-9);

        // Preset, root, period and divisions all reach the host message.
        p.set_tuning(&crate::tuning::system_tuning("just", 261.6256));
        let msg = p.tuning_message();
        assert_eq!(msg["type"], "scale");
        assert_eq!(msg["rootHz"], 261.6256);
        assert!(msg["steps"].is_array());
        p.json["tuning"] = json!({
            "name": "BP", "type": "edo", "divisions": 13,
            "periodCents": 1902.0, "rootHz": 200.0, "steps": null
        });
        let msg = p.tuning_message();
        assert_eq!(msg["divisions"], 13.0);
        assert_eq!(msg["periodCents"], 1902.0);
        assert_eq!(msg["rootHz"], 200.0);

        // A scheduled note carries its degree so a tuning change can re-pitch it.
        let (msgs, _, _) = schedule_orders(&p, 48_000.0, &[0]);
        let on = msgs.iter().find(|m| m["t"] == "on").expect("a note-on");
        assert_eq!(on["deg"], 36.0);
        assert!(on.get("sampleRoot").is_none());

        // A sample note also carries the zone root and tune for its ratio.
        let mut s = demo();
        s.json["samples"] = json!({
            "smp": {"id": "smp", "rate": 48000, "ch": 1, "d": ""}
        });
        s.json["instruments"][0] = json!({
            "name": "Sampler", "source": "sample", "wave": "saw",
            "cutoff": 4000, "res": 0.2, "gain": 0.8, "pan": 0.5,
            "zones": [{
                "sampleId": "smp", "lo": 0, "hi": 1000, "root": 24,
                "mute": false, "gain": 0.0, "tune": 100.0, "velLo": 0, "velHi": 127,
                "start": 0, "end": 0, "loop": {"on": false, "start": 0, "end": 0}
            }]
        });
        let (msgs, _, _) = schedule_orders(&s, 48_000.0, &[0]);
        let on = msgs.iter().find(|m| m["t"] == "on").expect("a sample note-on");
        assert_eq!(on["deg"], 36.0);
        assert_eq!(on["sampleRoot"], 24.0);
        assert_eq!(on["sampleTune"], 100.0);
        assert!(on["sample"].is_object());
    }
}
