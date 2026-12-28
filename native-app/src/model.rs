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
use std::sync::OnceLock;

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
    ("kijambiya", "kijambiya"),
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

/// Whether a cell holds anything beyond its empty defaults. Used when shifting
/// or duplicating rows so an already empty lane does not create an undo step.
fn cell_has_content(cell: &Value) -> bool {
    let Some(obj) = cell.as_object() else {
        return false;
    };
    obj.iter().any(|(key, value)| {
        if value.is_null() {
            return false;
        }
        if key == "chord" {
            return value.as_array().is_some_and(|a| !a.is_empty());
        }
        true
    })
}

// ------------------------------------------------------ block transforms
// Pure cell rules behind the Pattern tab's block transforms. They mirror
// `src/blockops.ts` and `PatternEditor` so the native app and the web app
// change the same cells in the same way.

/// Move every pitched voice in the rectangle by `delta` degrees, clamped to
/// `0..=max`. Cut and note-off cells stay untouched. Returns the number of
/// voices whose pitch changed.
fn transpose_block_cells(block: &mut [Vec<Value>], delta: f64, max: f64) -> usize {
    let mut changed = 0usize;
    for row in block {
        for cell in row {
            let Some(obj) = cell.as_object_mut() else {
                continue;
            };
            let Some(note) = obj
                .get("note")
                .and_then(Value::as_f64)
                .filter(|n| n.is_finite() && *n >= 0.0)
            else {
                continue;
            };
            let next = (note + delta).clamp(0.0, max);
            if (next - note).abs() > 1e-9 {
                changed += 1;
            }
            let chord = obj.get("chord").and_then(Value::as_array).cloned();
            obj.insert("note".into(), json!(next));
            if let Some(chord) = chord {
                let mut mapped = Vec::with_capacity(chord.len());
                for value in chord {
                    if let Some(n) = value.as_f64().filter(|n| n.is_finite()) {
                        let m = (n + delta).clamp(0.0, max);
                        if (m - n).abs() > 1e-9 {
                            changed += 1;
                        }
                        mapped.push(json!(m));
                    } else {
                        mapped.push(value);
                    }
                }
                obj.insert("chord".into(), Value::Array(mapped));
            }
        }
    }
    changed
}

/// Mirror every note in the rectangle around the midpoint of the lowest and
/// highest pitch in the whole selection. A block with fewer than two distinct
/// pitches has no axis and stays unchanged.
fn invert_block_cells(block: &mut [Vec<Value>], max: f64) -> usize {
    let mut lo = f64::INFINITY;
    let mut hi = f64::NEG_INFINITY;
    for row in block.iter() {
        for cell in row {
            // Like the web `cellNotes`, a chord only counts toward the axis
            // when its cell has a valid root note.
            let Some(root) = cell
                .get("note")
                .and_then(Value::as_f64)
                .filter(|n| n.is_finite() && *n >= 0.0)
            else {
                continue;
            };
            lo = lo.min(root);
            hi = hi.max(root);
            if let Some(chord) = cell.get("chord").and_then(Value::as_array) {
                for value in chord {
                    if let Some(n) = value.as_f64().filter(|n| n.is_finite() && *n >= 0.0) {
                        lo = lo.min(n);
                        hi = hi.max(n);
                    }
                }
            }
        }
    }
    if !(hi > lo) {
        return 0;
    }
    let axis = lo + hi;
    let reflect = |degree: f64| (axis - degree).clamp(0.0, max);
    let mut changed = 0usize;
    for row in block {
        for cell in row {
            let Some(obj) = cell.as_object_mut() else {
                continue;
            };
            let root = obj
                .get("note")
                .and_then(Value::as_f64)
                .filter(|n| n.is_finite() && *n >= 0.0);
            let chord = obj.get("chord").and_then(Value::as_array).cloned();
            if let Some(n) = root {
                obj.insert("note".into(), json!(reflect(n)));
                changed += 1;
            }
            if let Some(chord) = chord {
                let mut mapped = Vec::with_capacity(chord.len());
                for value in chord {
                    match value.as_f64().filter(|n| n.is_finite() && *n >= 0.0) {
                        Some(n) => mapped.push(json!(reflect(n))),
                        None => mapped.push(value),
                    }
                }
                changed += mapped.len();
                obj.insert("chord".into(), Value::Array(mapped));
            }
        }
    }
    changed
}

/// Fill the empty note slots between a track's first and last note in the
/// block with a straight line of degrees. Existing notes, chords and
/// cut/off sentinels stay as landmarks and are never replaced.
fn glissando_block_cells(block: &mut [Vec<Value>]) -> usize {
    let tracks = block.iter().map(Vec::len).max().unwrap_or(0);
    let mut written = 0usize;
    for t in 0..tracks {
        let mut note_rows: Vec<usize> = Vec::new();
        for (r, row) in block.iter().enumerate() {
            if let Some(n) = row
                .get(t)
                .and_then(|cell| cell.get("note"))
                .and_then(Value::as_f64)
            {
                if n.is_finite() && n >= 0.0 {
                    note_rows.push(r);
                }
            }
        }
        if note_rows.len() < 2 {
            continue;
        }
        let first = note_rows[0];
        let last = note_rows[note_rows.len() - 1];
        let span = last - first;
        if span < 2 {
            continue;
        }
        let a = block[first][t]["note"].as_f64().unwrap_or(0.0);
        let b = block[last][t]["note"].as_f64().unwrap_or(a);
        for r in (first + 1)..last {
            let Some(cell) = block.get_mut(r).and_then(|row| row.get_mut(t)) else {
                continue;
            };
            let note_empty = cell.get("note").is_none_or(Value::is_null);
            let chord_used = cell
                .get("chord")
                .and_then(Value::as_array)
                .is_some_and(|a| !a.is_empty());
            if !note_empty || chord_used {
                continue;
            }
            let Some(obj) = cell.as_object_mut() else {
                continue;
            };
            let value = (a + ((b - a) * (r - first) as f64) / span as f64).round();
            obj.insert("note".into(), json!(value));
            written += 1;
        }
    }
    written
}

/// Vary the volume of every note in the block by a small random jitter.
/// Cells without a pitched note or with no volume stay untouched.
fn humanize_block_cells(block: &mut [Vec<Value>], random: &mut impl FnMut() -> f64) -> usize {
    let mut changed = 0usize;
    for row in block {
        for cell in row {
            let Some(obj) = cell.as_object_mut() else {
                continue;
            };
            let has_note = obj
                .get("note")
                .and_then(Value::as_f64)
                .is_some_and(|n| n.is_finite() && n >= 0.0);
            let Some(vol) = obj.get("vol").and_then(Value::as_u64) else {
                continue;
            };
            if !has_note {
                continue;
            }
            let jitter = ((random() * 2.0 - 1.0) * 12.0).round();
            let next = (vol as f64 + jitter).clamp(0.0, 0x40 as f64) as u64;
            if next != vol {
                obj.insert("vol".into(), json!(next));
                changed += 1;
            }
        }
    }
    changed
}

/// Fill the intermediate cells of a block linearly between its first and last
/// rows, per track, in the volume or FX value column. The first row supplies
/// the FX command for cells that have no effect yet.
fn interpolate_block_cells(block: &mut [Vec<Value>], volume: bool) -> usize {
    let rows = block.len();
    if rows < 3 {
        return 0;
    }
    let steps = rows - 1;
    let tracks = block.iter().map(Vec::len).max().unwrap_or(0);
    let mut touched = 0usize;
    for t in 0..tracks {
        let Some(first) = block[0].get(t) else {
            continue;
        };
        let Some(last) = block[rows - 1].get(t) else {
            continue;
        };
        let fx_end = |cell: &Value| -> Option<(u64, f64)> {
            let fx = cell.get("fx")?.as_object()?;
            let val = fx.get("val")?.as_f64().filter(|v| v.is_finite())?;
            let cmd = fx
                .get("cmd")
                .and_then(Value::as_f64)
                .filter(|v| v.is_finite())
                .unwrap_or(0.0)
                .round()
                .clamp(0.0, 31.0) as u64;
            Some((cmd, val))
        };
        let (a, b, cmd) = if volume {
            let a = first.get("vol").and_then(Value::as_u64);
            let b = last.get("vol").and_then(Value::as_u64);
            let (Some(a), Some(b)) = (a, b) else {
                continue;
            };
            (a as f64, b as f64, 0u64)
        } else {
            // Like the web `interpolateBlock`, a missing command defaults to 0
            // and only the end values are required.
            let (Some((cmd, a)), Some((_, b))) = (fx_end(first), fx_end(last)) else {
                continue;
            };
            (a, b, cmd)
        };
        for i in 1..steps {
            let Some(cell) = block.get_mut(i).and_then(|row| row.get_mut(t)) else {
                continue;
            };
            let Some(obj) = cell.as_object_mut() else {
                continue;
            };
            let value = (a + ((b - a) * i as f64) / steps as f64).round();
            if volume {
                obj.insert("vol".into(), json!(value.clamp(0.0, 0x40 as f64) as u64));
            } else {
                if !obj.get("fx").is_some_and(Value::is_object) {
                    obj.insert("fx".into(), json!({ "cmd": cmd, "val": 0 }));
                }
                let Some(fx) = obj.get_mut("fx").and_then(Value::as_object_mut) else {
                    continue;
                };
                fx.insert("val".into(), json!(value.clamp(0.0, 0xff as f64) as u64));
            }
            touched += 1;
        }
    }
    touched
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
    // Snap the length itself to whole ticks from the note's own start, not to
    // an absolute row tick. A swung or micro-timed head then gets the exact
    // gate the preview draws, with no half-tick drift on release.
    let s = speed.round().max(1.0);
    let max_len = ((lines as f64 - start) * s + 1e-9).floor().max(1.0);
    let len = ((pointer - start) * s).round().clamp(1.0, max_len);
    start + len / s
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

pub(crate) fn sync_hz(bpm: f64, sync: i64) -> f64 {
    const BEATS: [f64; 6] = [4.0, 2.0, 1.0, 0.5, 0.25, 0.125];
    let at = sync.clamp(0, 5) as usize;
    bpm.clamp(20.0, 999.0) / 60.0 / BEATS[at]
}

/// The clock multipliers a kijambiya band's own gate runs at, against the
/// device's step clock, in `BAND_DIVS` order.
pub const BAND_DIV_MULS: [f64; 6] = [0.5, 1.0, 1.5, 2.0, 3.0, 4.0];
pub const BAND_DIV_LABELS: [&str; 6] = ["½×", "1×", "1½×", "2×", "3×", "4×"];

/// One fresh kijambiya band: Alligator's three fixed responses (high, band,
/// low), at the web `makeBand` defaults.
pub fn kijambiya_default_band(i: usize) -> Value {
    let (kind, cutoff) = match i {
        0 => ("highpass", 180.0),
        1 => ("bandpass", 900.0),
        _ => ("lowpass", 4200.0),
    };
    json!({
        "type": kind, "cutoff": cutoff, "res": 0.35, "mod": 0.5, "gain": 1.6,
        "on": true, "track": 0.0, "div": 1, "len": 16, "shift": 0,
        "drive": 0.0, "steps": 0xaaaa, "depth": 1.0,
        "envA": 0.002, "envD": 0.0, "envR": 0.03,
        "pan": 0.0, "send": 0.0, "phaser": 0.0,
        "fenvA": 0.002, "fenvD": 0.25, "fenvR": 0.12, "fenvAmt": 0.0
    })
}

/// The gate patterns: sixteen steps each, as `GATE_PATTERNS` lists them in
/// `src/fx.ts` — nine named figures, then fifty-five Euclidean figures.
pub fn gate_patterns() -> &'static [(String, u16)] {
    static PATTERNS: OnceLock<Vec<(String, u16)>> = OnceLock::new();
    PATTERNS.get_or_init(|| {
        let named: [(&str, u16); 9] = [
            ("Eighths", 0x5555),
            ("Offbeat", 0xaaaa),
            ("Four-floor", 0x1111),
            ("Two-four", 0x3333),
            ("Three+one", 0x7777),
            ("Six-two", 0x3f3f),
            ("Stutter", 0xefef),
            ("Half bar", 0x00ff),
            ("Gapped", 0xb5ad),
        ];
        let mut out: Vec<(String, u16)> = named
            .iter()
            .map(|(n, m)| (n.to_string(), *m))
            .collect();
        let mut i: i64 = 0;
        while out.len() < 64 {
            let pulses = 2 + (i % 7);
            let rotation = (i * 3) % 16;
            i += 1;
            let steps = gate_euclid_mask(pulses, 16, rotation);
            let mut mask = 0u16;
            for (s, &on) in steps.iter().enumerate() {
                if on {
                    mask |= 1 << s;
                }
            }
            if mask == 0 || out.iter().any(|(_, m)| *m == mask) {
                continue;
            }
            out.push((format!("E {pulses}/16 · r{rotation}"), mask));
        }
        out
    })
}

/// Bjorklund's distribution, ported from `src/euclid.ts::euclidMask`.
fn gate_euclid_mask(pulses: i64, steps: i64, rotation: i64) -> Vec<bool> {
    let n = steps.clamp(1, 4096) as usize;
    let k = pulses.clamp(0, n as i64) as usize;
    if k == 0 {
        return vec![false; n];
    }
    if k == n {
        return vec![true; n];
    }
    let mut divisor = (n - k) as i64;
    let mut counts: Vec<i64> = Vec::new();
    let mut remainders: Vec<i64> = vec![k as i64];
    let mut level = 0usize;
    loop {
        counts.push(divisor / remainders[level]);
        remainders.push(divisor % remainders[level]);
        divisor = remainders[level];
        level += 1;
        if remainders[level] <= 1 {
            break;
        }
    }
    counts.push(divisor);
    fn build(lvl: isize, counts: &[i64], rem: &[i64], out: &mut Vec<bool>) {
        if lvl == -1 {
            out.push(false);
        } else if lvl == -2 {
            out.push(true);
        } else {
            let l = lvl as usize;
            for _ in 0..counts[l] {
                build(lvl - 1, counts, rem, out);
            }
            if rem[l] != 0 {
                build(lvl - 2, counts, rem, out);
            }
        }
    }
    let mut built = Vec::new();
    build(level as isize, &counts, &remainders, &mut built);
    let first = built.iter().position(|&b| b).unwrap_or(0);
    let mut out: Vec<bool> = if first > 0 {
        built[first..].iter().chain(built[..first].iter()).copied().collect()
    } else {
        built
    };
    while out.len() < n {
        out.push(false);
    }
    out.truncate(n);
    let r = rotation.rem_euclid(n as i64);
    if r == 0 {
        return out;
    }
    (0..n)
        .map(|i| out[(i as i64 - r + n as i64) as usize % n])
        .collect()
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
        // A held manual gate is performance state, not project state: a file
        // always opens with every kijambiya channel released, as the web app's
        // `parseChain` does.
        reset_fx_manual(&mut project.json);
        Ok(project)
    }

    pub fn save(&self, path: &Path) -> Result<(), String> {
        let mut json = self.json.clone();
        reset_fx_manual(&mut json);
        let text = serde_json::to_string_pretty(&json).map_err(|e| format!("{e}"))?;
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

    /// Add an empty pattern with a given name, line count and track count.
    /// Used by the generative writer; returns the new pattern's index.
    pub fn add_named_pattern(&mut self, name: &str, rows: usize, tracks: usize) -> usize {
        let tracks = tracks.max(1);
        let lines = rows.clamp(1, 1024);
        let cells: Vec<Value> = (0..lines)
            .map(|_| Value::Array((0..tracks).map(|_| default_cell()).collect()))
            .collect();
        let pat = json!({
            "name": name,
            "lines": lines,
            "rows": cells,
        });
        let n = self.pattern_count();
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

    /// The instrument a track is routed to in the patch graph, if any.
    pub fn track_inst(&self, track: usize) -> Option<u64> {
        self.json["tracks"][track]
            .get("inst")
            .and_then(|v| v.as_u64())
    }

    /// The first instrument number written on a track in one pattern.
    pub fn first_inst_on_track(&self, pattern: usize, track: usize) -> Option<u64> {
        self.json["patterns"][pattern]["rows"]
            .as_array()?
            .iter()
            .find_map(|row| row.get(track)?.get("inst")?.as_u64())
    }

    /// The instrument a new track starts on, before any cell names one. It is
    /// only an editor hint; playback still follows the cell instrument column.
    pub fn track_default_inst(&self, track: usize) -> Option<u64> {
        self.json["tracks"][track]
            .get("defaultInst")
            .and_then(|v| v.as_u64())
    }

    /// The instrument the editor should show for a track cursor: its route,
    /// then the cell under the cursor, then the first instrument written on
    /// the track in this pattern, then the new-track default. Numbers past the
    /// song's instruments are skipped.
    pub fn edit_instrument_for_track(
        &self,
        pattern: usize,
        row: usize,
        track: usize,
    ) -> Option<usize> {
        let count = self.instrument_count();
        [
            self.track_inst(track),
            self.cell_inst(pattern, row, track),
            self.first_inst_on_track(pattern, track),
            self.track_default_inst(track),
        ]
        .into_iter()
        .flatten()
        .map(|i| i as usize)
        .find(|&i| i < count)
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
        // A frozen source never plays its notes beside the clip that replaced
        // them, even if its mute button was toggled after the freeze.
        let frozen = t
            .get("freeze")
            .is_some_and(|f| f.is_object() || f.as_bool() == Some(true));
        if frozen || flag(t, "mute", false) {
            return false;
        }
        if any_solo {
            flag(t, "solo", false) || flag(t, "soloSafe", false)
        } else {
            true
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

    /// Add a track that starts on an instrument. The track carries the
    /// instrument's name, is appended to every pattern and gets the default
    /// strip settings. `defaultInst` is only an editor hint, not a route that
    /// overrides the Pattern instrument column.
    fn add_track_for_instrument(&mut self, inst: usize, name: &str) -> usize {
        let track = self.add_track(name);
        if let Some(obj) = self.json["tracks"].get_mut(track).and_then(|t| t.as_object_mut()) {
            obj.insert("defaultInst".to_string(), json!(inst));
        }
        track
    }

    fn add_instrument_only(&mut self, name: &str) -> usize {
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

    /// Add an oscillator instrument and a track for it, widening every pattern
    /// so the new lane shows in the tracker, piano scroll and mixer. Returns
    /// `(instrument, track)`.
    pub fn add_instrument(&mut self, name: &str) -> (usize, usize) {
        let inst = self.add_instrument_only(name);
        let name = self.instrument_name(inst);
        let track = self.add_track_for_instrument(inst, &name);
        (inst, track)
    }

    /// Duplicate an instrument and add a track for the copy. Returns
    /// `(instrument, track)`.
    pub fn duplicate_instrument(&mut self, index: usize) -> Option<(usize, usize)> {
        if index >= self.instrument_count() {
            return None;
        }
        let mut copy = self.json["instruments"][index].clone();
        let name = format!("{} copy", self.instrument_name(index));
        copy["name"] = json!(name);
        let at = self.instrument_count();
        self.json["instruments"].as_array_mut()?.push(copy);
        let track = self.add_track_for_instrument(at, &name);
        Some((at, track))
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
        // Track routes and new-track defaults follow the same renumbering as
        // the pattern cells. A lane whose hint or route is cleared stays as a
        // plain track.
        for tr in 0..self.track_count_song() {
            for key in ["inst", "defaultInst"] {
                let route = self.json["tracks"][tr]
                    .get(key)
                    .and_then(|v| v.as_u64());
                match route {
                    Some(r) if r as usize == index => {
                        if let Some(obj) = self.json["tracks"][tr].as_object_mut() {
                            obj.remove(key);
                        }
                    }
                    Some(r) if r as usize > index => {
                        self.json["tracks"][tr][key] = json!(r - 1);
                    }
                    _ => {}
                }
            }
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

    /// One audition `on` message for a chosen zone, whatever its range: the
    /// Sampler's Preview button plays the zone under the cursor even when a
    /// muted zone or a neighbour would answer a normal note.
    pub fn zone_audition_message(&self, inst: usize, zi: usize, vel: f64) -> Option<Value> {
        if inst >= self.instrument_count()
            || !self.instrument_is_sample(inst)
            || zi >= self.zone_count(inst)
        {
            return None;
        }
        let zone = self.json["instruments"][inst]["zones"].get(zi)?;
        let root = num(zone, "root", 0.0);
        let hz = self.degree_to_hz(root);
        if !(hz.is_finite() && hz > 0.0) {
            return None;
        }
        let vel = vel.clamp(0.01, 1.0);
        let filt = filter_chain(self, inst);
        let sample = zone_sample_payload(self, inst, zi, zone, hz, vel * 64.0, None);
        if !sample.is_object() {
            return None;
        }
        Some(json!({
            "t": "on", "at": 0, "inst": inst, "trk": AUDITION_TRACK,
            "hz": hz, "vel": vel, "gate": 0,
            "filt": filt, "src": 1, "sample": sample, "deg": root,
        }))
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

    /// The host `smp` message for one bank entry.
    pub fn sample_message(&self, key: &str) -> Option<Value> {
        let s = self.json.get("samples")?.get(key)?;
        let d = s
            .get("d")
            .and_then(|v| v.as_str())
            .filter(|d| !d.is_empty())?;
        Some(json!({
            "t": "smp",
            "id": s.get("id").and_then(|v| v.as_str()).unwrap_or(key),
            "rate": num(s, "rate", 48000.0),
            "ch": s.get("ch").and_then(|v| v.as_u64()).unwrap_or(1).clamp(1, 2),
            "d": d,
        }))
    }

    /// Display name of a bank sample, falling back to its id.
    pub fn sample_name(&self, id: &str) -> String {
        self.json
            .get("samples")
            .and_then(|s| s.get(id))
            .and_then(|s| s.get("name"))
            .and_then(|v| v.as_str())
            .filter(|n| !n.trim().is_empty())
            .map(str::to_string)
            .unwrap_or_else(|| id.to_string())
    }

    /// Messages that load every inline sample into the host bank.
    pub fn sample_messages(&self) -> Vec<Value> {
        let Some(map) = self.json.get("samples").and_then(|v| v.as_object()) else {
            return Vec::new();
        };
        let mut keys: Vec<&String> = map.keys().collect();
        keys.sort();
        keys.into_iter()
            .filter_map(|key| self.sample_message(key))
            .collect()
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

    /// Store a decoded sample in the bank under a fresh id and return the id.
    pub fn add_sample(&mut self, name: &str, audio: &crate::sampler::SampleAudio) -> String {
        if !self.json.get("samples").is_some_and(|v| v.is_object()) {
            self.json["samples"] = json!({});
        }
        let mut n = 1usize;
        let id = loop {
            let id = format!("s{n}");
            if self.json["samples"].get(&id).is_none() {
                break id;
            }
            n += 1;
        };
        let mut entry = json!({
            "name": if name.trim().is_empty() { "Sample" } else { name.trim() }
        });
        entry = crate::sampler::store_sample(&entry, audio);
        self.json["samples"][id.clone()] = entry;
        id
    }

    /// Move every zone window that reads `sample_id` onto a trimmed buffer:
    /// frames `start..end` of the old buffer, `old_frames` long. Returns, for
    /// each zone that changed, `(instrument, zone, old window)` where the
    /// window holds `sampleId`, `start`, `end` and `loop` before the trim.
    pub fn trim_sample_zones(
        &mut self,
        sample_id: &str,
        old_frames: usize,
        start: usize,
        end: usize,
    ) -> Vec<(usize, usize, Value)> {
        let new_len = end.saturating_sub(start).max(1) as f64;
        let old_len = old_frames.max(1) as f64;
        let mut old_zones = Vec::new();
        for inst in 0..self.instrument_count() {
            let map = |v: f64| -> f64 { (v - start as f64).clamp(0.0, new_len) };
            if let Some(zones) = self.json["instruments"][inst]["zones"].as_array_mut() {
                for (zi, z) in zones.iter_mut().enumerate() {
                    if z.get("sampleId").and_then(|v| v.as_str()) != Some(sample_id) {
                        continue;
                    }
                    old_zones.push((
                        inst,
                        zi,
                        json!({
                            "sampleId": sample_id,
                            "start": z.get("start").cloned().unwrap_or(json!(0)),
                            "end": z.get("end").cloned().unwrap_or(json!(0)),
                            "loop": z.get("loop").cloned().unwrap_or(json!({"on": false, "start": 0, "end": 0})),
                        }),
                    ));
                    let zs = z.get("start").and_then(|v| v.as_f64()).unwrap_or(0.0).max(0.0);
                    let ze_raw = z.get("end").and_then(|v| v.as_f64()).unwrap_or(0.0);
                    let ze = if ze_raw > 0.0 { ze_raw.min(old_len) } else { old_len };
                    let ns = map(zs);
                    let ne = map(ze).max(ns);
                    z["start"] = json!(ns.round() as u64);
                    z["end"] = json!(if ne >= new_len { 0 } else { ne.round() as u64 });
                    if let Some(lp) = z.get_mut("loop").filter(|l| l.is_object()) {
                        let ls = lp.get("start").and_then(|v| v.as_f64()).unwrap_or(0.0).max(0.0);
                        let le_raw = lp.get("end").and_then(|v| v.as_f64()).unwrap_or(0.0);
                        let le = if le_raw > 0.0 { le_raw.min(old_len) } else { ze };
                        let nls = map(ls);
                        let nle = map(le).max(nls);
                        lp["start"] = json!(nls.round() as u64);
                        lp["end"] = json!(if nle >= new_len { 0 } else { nle.round() as u64 });
                    }
                }
            }
        }
        old_zones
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

    /// The FX command and value byte of one cell, cleaned to the ranges the
    /// sequencer reads: command 0–31, value 0–255.
    pub fn cell_fx_pair(&self, pattern: usize, row: usize, track: usize) -> Option<(i32, i32)> {
        self.cell_value(pattern, row, track).and_then(cell_fx_cmd_val)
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

    /// Write a whole chord into one cell of one track: the root in `note`, the
    /// rest in `chord`, capped at MAX_VOICES. Raises the track's voice count to
    /// fit, keeps an occupied cell's instrument, and returns how many voices
    /// were written. The tracks after the selected one are left alone.
    ///
    /// `len` sets the explicit gate in ticks; None removes any old gate (Auto).
    pub fn set_chord_cell(
        &mut self,
        pattern: usize,
        row: usize,
        track: usize,
        degrees: &[f64],
        inst: u64,
        len: Option<i64>,
    ) -> usize {
        if track >= self.track_count_song()
            || self.json["tracks"].get(track).is_none_or(|t| !t.is_object())
            || row >= self.pattern_rows(pattern)
        {
            return 0;
        }
        let keep = degrees.len().min(MAX_VOICES);
        if keep == 0 {
            return 0;
        }
        let Some(cell) = self.cell_mut(pattern, row, track) else {
            return 0;
        };
        if !cell.is_object() {
            *cell = empty_cell();
        }
        if let Some(obj) = cell.as_object_mut() {
            obj.remove("voiceSpan");
            obj.insert("note".into(), json!(degrees[0]));
            if keep > 1 {
                obj.insert("chord".into(), json!(degrees[1..keep].to_vec()));
            } else {
                obj.remove("chord");
            }
            if obj.get("inst").is_none_or(|v| v.is_null()) {
                obj.insert("inst".into(), json!(inst));
            }
            if obj.get("vol").is_none_or(|v| v.is_null()) {
                obj.insert("vol".into(), json!(48));
            }
            if let Some(l) = len {
                obj.insert("len".into(), json!(l.max(1)));
            } else {
                obj.remove("len");
            }
        }
        if keep > self.track_voices(track) {
            self.set_track_voices(track, keep);
        }
        keep
    }

    /// Set one cell's explicit gate in ticks, or remove it with None so the
    /// tracker rule (until the next event on the track) applies again.
    pub fn set_cell_len(
        &mut self,
        pattern: usize,
        row: usize,
        track: usize,
        len: Option<i64>,
    ) -> bool {
        let Some(cell) = self.cell_mut(pattern, row, track) else {
            return false;
        };
        if !cell.is_object() {
            return false;
        }
        if let Some(l) = len {
            cell["len"] = json!(l.max(1));
        } else if let Some(obj) = cell.as_object_mut() {
            obj.remove("len");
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

    /// Write a step effect (`{ "cmd": 0–31, "val": 0–255 }`) into one cell,
    /// or clear it with `None`. The shape is the one the scheduler reads and
    /// the HTML app saves.
    pub fn set_cell_fx(
        &mut self,
        pattern: usize,
        row: usize,
        track: usize,
        fx: Option<(u64, u64)>,
    ) -> bool {
        let Some(cell) = self.cell_mut(pattern, row, track) else {
            return false;
        };
        if !cell.is_object() {
            *cell = empty_cell();
        }
        cell["fx"] = match fx {
            Some((cmd, val)) => json!({ "cmd": cmd.min(31), "val": val.min(0xff) }),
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

    /// Whether inserting or deleting a row at `row` would move any content in
    /// the cursor track (Some) or across every track (None).
    pub fn row_edit_changes(&self, pattern: usize, row: usize, track: Option<usize>) -> bool {
        let tracks = self.track_count(pattern);
        let Some(rows) = self.json["patterns"]
            .get(pattern)
            .and_then(|p| p.get("rows"))
            .and_then(|r| r.as_array())
        else {
            return false;
        };
        if tracks == 0 || row >= rows.len() {
            return false;
        }
        rows.iter().skip(row).any(|line| {
            line.as_array().is_some_and(|cells| {
                cells.iter().take(tracks).enumerate().any(|(t, cell)| {
                    track.is_none_or(|wanted| wanted == t) && cell_has_content(cell)
                })
            })
        })
    }

    /// Insert an empty row at `row` on one track, or on every track when
    /// `track` is None. Rows below move one step down; the last row falls off.
    pub fn insert_row(&mut self, pattern: usize, row: usize, track: Option<usize>) -> bool {
        if !self.row_edit_changes(pattern, row, track) {
            return false;
        }
        let tracks = self.track_count(pattern);
        let Some(rows) = self.json["patterns"]
            .get_mut(pattern)
            .and_then(|p| p.get_mut("rows"))
            .and_then(|r| r.as_array_mut())
        else {
            return false;
        };
        let lines = rows.len();
        if let Some(t) = track {
            if t >= tracks {
                return false;
            }
            for r in (row + 1..lines).rev() {
                let prev = rows[r - 1]
                    .as_array()
                    .and_then(|cells| cells.get(t))
                    .cloned()
                    .unwrap_or_else(default_cell);
                if let Some(cells) = rows[r].as_array_mut() {
                    if t < cells.len() {
                        cells[t] = prev;
                    }
                }
            }
            if let Some(cells) = rows[row].as_array_mut() {
                if t < cells.len() {
                    cells[t] = default_cell();
                }
            }
        } else {
            for r in (row + 1..lines).rev() {
                rows[r] = rows[r - 1].clone();
            }
            rows[row] = Value::Array((0..tracks).map(|_| default_cell()).collect());
        }
        true
    }

    /// Delete the row at `row` on one track, or on every track when `track` is
    /// None. Rows below move one step up; a blank row fills the freed end.
    pub fn delete_row(&mut self, pattern: usize, row: usize, track: Option<usize>) -> bool {
        if !self.row_edit_changes(pattern, row, track) {
            return false;
        }
        let tracks = self.track_count(pattern);
        let Some(rows) = self.json["patterns"]
            .get_mut(pattern)
            .and_then(|p| p.get_mut("rows"))
            .and_then(|r| r.as_array_mut())
        else {
            return false;
        };
        let lines = rows.len();
        if let Some(t) = track {
            if t >= tracks {
                return false;
            }
            for r in row..lines - 1 {
                let next = rows[r + 1]
                    .as_array()
                    .and_then(|cells| cells.get(t))
                    .cloned()
                    .unwrap_or_else(default_cell);
                if let Some(cells) = rows[r].as_array_mut() {
                    if t < cells.len() {
                        cells[t] = next;
                    }
                }
            }
            if let Some(cells) = rows[lines - 1].as_array_mut() {
                if t < cells.len() {
                    cells[t] = default_cell();
                }
            }
        } else {
            for r in row..lines - 1 {
                rows[r] = rows[r + 1].clone();
            }
            rows[lines - 1] = Value::Array((0..tracks).map(|_| default_cell()).collect());
        }
        true
    }

    /// Clone one cell to the next edit step on the same track. Returns the
    /// destination row, or None when the cell is empty or has no room below.
    pub fn duplicate_cell(&mut self, pattern: usize, row: usize, track: usize, step: usize) -> Option<usize> {
        let lines = self.pattern_rows(pattern);
        let tracks = self.track_count(pattern);
        if row >= lines || track >= tracks {
            return None;
        }
        let target = (row + step.max(1)).min(lines.saturating_sub(1));
        if target <= row {
            return None;
        }
        let src = self.cell_value(pattern, row, track)?.clone();
        if !cell_has_content(&src) {
            return None;
        }
        let dest = self.cell_mut(pattern, target, track)?;
        *dest = src;
        Some(target)
    }

    /// Clone a rectangle of cells: rows `r0..=r1`, tracks `t0..=t1`. Returns
    /// None when the bounds are reversed or outside the pattern.
    pub fn block_cells(
        &self,
        pattern: usize,
        r0: usize,
        r1: usize,
        t0: usize,
        t1: usize,
    ) -> Option<Vec<Vec<Value>>> {
        let rows = self.pattern_rows(pattern);
        let tracks = self.track_count(pattern);
        if r0 > r1 || t0 > t1 || r1 >= rows || t1 >= tracks {
            return None;
        }
        let mut block = Vec::with_capacity(r1 - r0 + 1);
        for row in r0..=r1 {
            let mut line = Vec::with_capacity(t1 - t0 + 1);
            for track in t0..=t1 {
                line.push(
                    self.cell_value(pattern, row, track)
                        .cloned()
                        .unwrap_or_else(empty_cell),
                );
            }
            block.push(line);
        }
        Some(block)
    }

    /// True when any cell in the rectangle holds note, effect, timing or
    /// chord data.
    pub fn block_has_content(
        &self,
        pattern: usize,
        r0: usize,
        r1: usize,
        t0: usize,
        t1: usize,
    ) -> bool {
        let rows = self.pattern_rows(pattern);
        let tracks = self.track_count(pattern);
        if r0 > r1 || t0 > t1 || r1 >= rows || t1 >= tracks {
            return false;
        }
        (r0..=r1).any(|row| {
            (t0..=t1).any(|track| self.cell_has_content_at(pattern, row, track))
        })
    }

    /// Put a cloned block at `row` / `track`, clipped at the pattern's last
    /// row and last track. Returns the rows and tracks written: one track when
    /// the block starts at the last track, and so on.
    pub fn paste_block(
        &mut self,
        pattern: usize,
        row: usize,
        track: usize,
        block: &[Vec<Value>],
    ) -> (usize, usize) {
        let rows = self.pattern_rows(pattern);
        let tracks = self.track_count(pattern);
        if block.is_empty() || row >= rows || track >= tracks {
            return (0, 0);
        }
        let mut written_rows = 0usize;
        let mut written_tracks = 0usize;
        for (dr, line) in block.iter().enumerate() {
            let Some(dst_row) = row.checked_add(dr) else {
                break;
            };
            if dst_row >= rows || line.is_empty() {
                break;
            }
            let mut wrote = 0usize;
            for (dt, cell) in line.iter().enumerate() {
                let Some(dst_track) = track.checked_add(dt) else {
                    break;
                };
                if dst_track >= tracks {
                    break;
                }
                if let Some(dst) = self.cell_mut(pattern, dst_row, dst_track) {
                    *dst = cell.clone();
                    wrote += 1;
                }
            }
            if wrote > 0 {
                written_rows += 1;
                written_tracks = written_tracks.max(wrote);
            }
        }
        (written_rows, written_tracks)
    }

    /// Blank every cell in the rectangle in place. Returns how many cells had
    /// content before the clear.
    pub fn clear_block(
        &mut self,
        pattern: usize,
        r0: usize,
        r1: usize,
        t0: usize,
        t1: usize,
    ) -> usize {
        let rows = self.pattern_rows(pattern);
        let tracks = self.track_count(pattern);
        if r0 > r1 || t0 > t1 || r1 >= rows || t1 >= tracks {
            return 0;
        }
        let mut cleared = 0usize;
        for row in r0..=r1 {
            for track in t0..=t1 {
                if self.cell_has_content_at(pattern, row, track) {
                    cleared += 1;
                }
                if let Some(cell) = self.cell_mut(pattern, row, track) {
                    *cell = empty_cell();
                }
            }
        }
        cleared
    }

    /// Move every pitched voice in the selected block by `delta` degrees,
    /// clamped to the tuning range. Cut and note-off cells stay untouched.
    /// Returns how many voices changed pitch.
    pub fn block_transpose(
        &mut self,
        pattern: usize,
        r0: usize,
        r1: usize,
        t0: usize,
        t1: usize,
        delta: f64,
    ) -> usize {
        if delta == 0.0 || !delta.is_finite() {
            return 0;
        }
        let max = self.tuning_divisions() * 12.0;
        self.transform_block(pattern, r0, r1, t0, t1, |block| {
            transpose_block_cells(block, delta, max)
        })
    }

    /// Mirror every note in the selected block around one pitch axis taken
    /// from the whole block. Returns how many note voices were written, or 0
    /// when the block has fewer than two pitches.
    pub fn block_invert(
        &mut self,
        pattern: usize,
        r0: usize,
        r1: usize,
        t0: usize,
        t1: usize,
    ) -> usize {
        let max = self.tuning_divisions() * 12.0;
        self.transform_block(pattern, r0, r1, t0, t1, |block| {
            invert_block_cells(block, max)
        })
    }

    /// Fill empty note slots between the first and last note of each track in
    /// the selected block with a straight line of degrees. Returns the number
    /// of rows written.
    pub fn block_glissando(
        &mut self,
        pattern: usize,
        r0: usize,
        r1: usize,
        t0: usize,
        t1: usize,
    ) -> usize {
        self.transform_block(pattern, r0, r1, t0, t1, glissando_block_cells)
    }

    /// Vary the volume of every note in the selected block by a small jitter
    /// derived from `seed`. Returns how many note volumes changed.
    pub fn block_humanize(
        &mut self,
        pattern: usize,
        r0: usize,
        r1: usize,
        t0: usize,
        t1: usize,
        seed: u64,
    ) -> usize {
        self.transform_block(pattern, r0, r1, t0, t1, |block| {
            let mut state = seed ^ 0x9E37_79B9_7F4A_7C15;
            let mut random = || {
                state = state
                    .wrapping_mul(6_364_136_223_846_793_005)
                    .wrapping_add(1_442_695_040_888_963_407);
                ((state >> 11) as f64) / ((1u64 << 53) as f64)
            };
            humanize_block_cells(block, &mut random)
        })
    }

    /// Interpolate the volume or FX value column between the first and last
    /// rows of the selected block, per track. Returns how many intermediate
    /// cells were written; 0 when a track lacks an end value or the block has
    /// fewer than three rows.
    pub fn block_interpolate(
        &mut self,
        pattern: usize,
        r0: usize,
        r1: usize,
        t0: usize,
        t1: usize,
        volume: bool,
    ) -> usize {
        self.transform_block(pattern, r0, r1, t0, t1, |block| {
            interpolate_block_cells(block, volume)
        })
    }

    /// Reverse the rows of the selected block, keeping every cell field with
    /// its row. Returns the number of rows reversed, or 0 for fewer than two.
    pub fn block_reverse(
        &mut self,
        pattern: usize,
        r0: usize,
        r1: usize,
        t0: usize,
        t1: usize,
    ) -> usize {
        self.transform_block(pattern, r0, r1, t0, t1, |block| {
            if block.len() < 2 {
                return 0;
            }
            block.reverse();
            block.len()
        })
    }

    /// Read a rectangle, let `op` change its cells, and write it back when
    /// `op` reports a change. Returns what `op` returned.
    fn transform_block<F>(
        &mut self,
        pattern: usize,
        r0: usize,
        r1: usize,
        t0: usize,
        t1: usize,
        op: F,
    ) -> usize
    where
        F: FnOnce(&mut [Vec<Value>]) -> usize,
    {
        let Some(mut block) = self.block_cells(pattern, r0, r1, t0, t1) else {
            return 0;
        };
        let changed = op(&mut block);
        if changed > 0 {
            self.paste_block(pattern, r0, t0, &block);
        }
        changed
    }

    /// Halve or double the selected rows in place. The pattern keeps its
    /// length: rows after the block follow the scaled rows, rows past the end
    /// fall off when expanding, and rows missing at the end are padded empty
    /// when shrinking. Returns `(scaled_rows, lost_rows)`, or None when the
    /// row bounds are outside the pattern.
    pub fn scale_block_rows(
        &mut self,
        pattern: usize,
        r0: usize,
        r1: usize,
        expand: bool,
    ) -> Option<(usize, usize)> {
        let lines = self.pattern_rows(pattern);
        if r0 > r1 || r1 >= lines {
            return None;
        }
        let tracks = self.track_count(pattern).max(1);
        let (before, block, after) = {
            let rows = self.json["patterns"]
                .get(pattern)?
                .get("rows")?
                .as_array()?;
            (
                rows[..r0].to_vec(),
                rows[r0..=r1].to_vec(),
                rows[(r1 + 1)..].to_vec(),
            )
        };
        let mut scaled: Vec<Value> = Vec::new();
        if expand {
            for row in block {
                scaled.push(row.clone());
                scaled.push(row);
            }
        } else {
            for row in block.into_iter().step_by(2) {
                scaled.push(row);
            }
        }
        let scaled_len = scaled.len();
        let mut merged = Vec::with_capacity(before.len() + scaled.len() + after.len());
        merged.extend(before);
        merged.extend(scaled);
        merged.extend(after);
        let lost = merged.len().saturating_sub(lines);
        merged.truncate(lines);
        while merged.len() < lines {
            merged.push(Value::Array((0..tracks).map(|_| empty_cell()).collect()));
        }
        self.json["patterns"][pattern]["rows"] = Value::Array(merged);
        Some((scaled_len, lost))
    }

    /// Clear every field on one track of a pattern: note, instrument, volume
    /// and FX.
    pub fn clear_track(&mut self, pattern: usize, track: usize) -> bool {
        let rows = self.pattern_rows(pattern);
        let mut changed = false;
        for row in 0..rows {
            let has = self.cell_note(pattern, row, track).is_some()
                || self.cell_inst(pattern, row, track).is_some()
                || self.cell_vol(pattern, row, track).is_some()
                || self.cell_fx_pair(pattern, row, track).is_some();
            if has && self.clear_note(pattern, row, track) {
                let _ = self.set_cell_vol(pattern, row, track, None);
                let _ = self.set_cell_fx(pattern, row, track, None);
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

    /// True when the cell holds any note, effect, timing or attack data.
    pub fn cell_has_content_at(&self, pattern: usize, row: usize, track: usize) -> bool {
        self.cell_value(pattern, row, track).is_some_and(cell_has_content)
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

    /// Where a moved voice's bar will start and end after a drop on `to_row`.
    /// Mirrors `move_note_at`: an empty destination (or a monophonic track)
    /// takes the source cell's timing, a voice joining a chord keeps the
    /// destination's timing, and a pitch the destination already sounds only
    /// leaves the old cell. The roll's move ghost reads this so its outline
    /// matches the bar the drop really produces.
    pub fn move_preview_span(
        &self,
        pattern: usize,
        track: usize,
        from_row: usize,
        from_degree: f64,
        to_row: usize,
    ) -> Option<(f64, f64)> {
        let rows = self.pattern_rows(pattern);
        if from_row >= rows || to_row >= rows {
            return None;
        }
        self.cell_value(pattern, from_row, track)?;
        self.cell_value(pattern, to_row, track)?;
        let from_notes = self.cell_notes(pattern, from_row, track);
        let target_degree = from_degree.round();
        if !from_notes
            .iter()
            .any(|n| (n - target_degree).abs() < 0.5)
        {
            return None;
        }
        let target = self.cell_notes(pattern, to_row, track);
        let dest_span = || {
            Some((
                self.start_of_row(pattern, track, to_row),
                self.bar_end_at(pattern, track, to_row),
            ))
        };
        if to_row == from_row
            || target
                .iter()
                .any(|n| (n - target_degree).abs() < 0.5)
        {
            return dest_span();
        }
        let carries_timing = target.is_empty() || self.track_voices(track) == 1;
        if !carries_timing {
            return dest_span();
        }
        let speed = self.speed().max(1.0);
        let start = to_row as f64
            + (self.cell_start_ticks(pattern, from_row, track) as f64
                + self.swing_ticks(track, to_row))
                / speed;
        if let Some(len) = self.cell_len_ticks(pattern, from_row, track) {
            return Some((start, start + len as f64 / speed));
        }
        let skip = if from_notes.len() == 1 {
            Some(from_row)
        } else {
            None
        };
        let mut end = rows as f64;
        for r in (to_row + 1)..rows {
            if Some(r) == skip {
                continue;
            }
            if self.cell_note(pattern, r, track).is_some() {
                end = self.start_of_row(pattern, track, r);
                break;
            }
        }
        Some((start, end))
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
        let needed = self.voices_needed_at(pattern, track, row, self.cell_notes(pattern, row, track).len());
        if needed > self.track_voices(track) {
            self.set_track_voices(track, needed);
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

    /// Project what a drag-move will do to its destination cell without
    /// changing the pattern: join an existing chord cell, or replace it and
    /// carry the source gate clamped by the destination start (swing included)
    /// to the pattern end. Returns (joins, end) for the drag ghost.
    pub fn move_drop_end(
        &self,
        pattern: usize,
        from_row: usize,
        from_track: usize,
        from_degree: f64,
        to_row: usize,
        to_track: usize,
        to_degree: f64,
    ) -> Option<(bool, f64)> {
        let from_notes = self.cell_notes(pattern, from_row, from_track);
        if !from_notes.iter().any(|n| (n - from_degree).abs() < 0.5) {
            return None;
        }
        let target_notes = self.cell_notes(pattern, to_row, to_track);
        let to_cell = self.cell_value(pattern, to_row, to_track)?;
        let voices = self.track_voices(to_track);
        let to_has_root = to_cell
            .get("note")
            .and_then(|v| v.as_f64())
            .is_some_and(|n| n >= 0.0);
        if target_notes.iter().any(|n| (n - to_degree).abs() < 0.5) {
            return Some((true, self.bar_end_at(pattern, to_track, to_row)));
        }
        let joins = !target_notes.is_empty() && to_has_root && target_notes.len() < voices;
        if joins {
            return Some((true, self.bar_end_at(pattern, to_track, to_row)));
        }
        let from_cell = self.cell_value(pattern, from_row, from_track)?;
        let speed = self.speed().max(1.0);
        let at = cell_start_ticks(from_cell, speed) as f64;
        let dest_start = to_row as f64 + (at + self.swing_ticks(to_track, to_row)) / speed;
        let source_start = self.start_of_row(pattern, from_track, from_row);
        let source_end = self.bar_end_at(pattern, from_track, from_row);
        let fallback = (((source_end - source_start) * speed).round()).max(1.0) as i64;
        let raw = cell_length_ticks(from_cell)
            .or_else(|| self.bar_hold(pattern, from_track, from_row))
            .unwrap_or(fallback)
            .max(1);
        let rows = self.pattern_rows(pattern) as f64;
        let room = (((rows - dest_start) * speed + 1e-9).floor().max(1.0)) as i64;
        let len = raw.min(room);
        Some((false, dest_start + len as f64 / speed))
    }

    /// Move one voice to another row and pitch, keeping the cell's instrument,
    /// volume and effect. On a polyphonic destination the voice joins the chord;
    /// a monophonic or full destination replaces it with the moved voice.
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
        let to_has_root = self
            .cell_value(pattern, to_row, to_track)
            .and_then(|c| c.get("note"))
            .and_then(|v| v.as_f64())
            .is_some_and(|n| n >= 0.0);
        // Only a voice joining a chord with room shares that cell's timing.
        // A fresh, monophonic or full destination is replaced by the moved
        // voice, so it carries the source timing and length.
        let joins = !target_notes.is_empty() && to_has_root && target_notes.len() < voices;
        // An untagged source becomes an explicit gate of its current drawn
        // length, so dropping a bar does not resize it to the destination's
        // next event. Clamp it at the pattern end from the destination start,
        // including the destination row's swing and the source micro-time.
        let mut carried_len = timing[1]
            .clone()
            .or_else(|| self.bar_hold(pattern, from_track, from_row).map(|l| json!(l)));
        if let Some(raw) = carried_len.as_ref().and_then(|v| v.as_i64()) {
            let speed = self.speed().max(1.0);
            let at = timing[0]
                .as_ref()
                .and_then(|v| v.as_i64())
                .unwrap_or(0) as f64;
            let dest_start =
                to_row as f64 + (at + self.swing_ticks(to_track, to_row)) / speed;
            let rows = self.pattern_rows(pattern) as f64;
            let room = (((rows - dest_start) * speed + 1e-9).floor().max(1.0)) as i64;
            if raw > room {
                carried_len = Some(json!(room));
            }
        }
        self.detach_note(pattern, from_row, from_track, from_degree);
        let Some(to) = self.cell_mut(pattern, to_row, to_track) else {
            return false;
        };
        if !to.is_object() {
            *to = empty_cell();
        }
        if !joins {
            if let Some(o) = to.as_object_mut() {
                for (k, v) in ["at", "len", "dup"].iter().zip(timing) {
                    let v = if *k == "len" { carried_len.clone() } else { v };
                    match v {
                        Some(val) => {
                            o.insert((*k).to_string(), val);
                        }
                        None => {
                            o.remove(*k);
                        }
                    }
                }
                o.remove("chord");
                o.remove("voiceSpan");
            }
            to["note"] = json!(target_degree);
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

    /// A cell's own gate that pins its current bar end, if it has notes and no
    /// explicit gate yet. A chord cell shares one end, so an attack on one
    /// voice uses this to keep the other voices' bar from being shortened.
    pub fn bar_hold(&self, pattern: usize, track: usize, row: usize) -> Option<i64> {
        let cell = self.cell_value(pattern, row, track)?;
        if self.cell_notes(pattern, row, track).is_empty() || cell_length_ticks(cell).is_some() {
            return None;
        }
        let speed = self.speed().max(1.0);
        let start = self.start_of_row(pattern, track, row);
        let end = self.bar_end_at(pattern, track, row);
        let len = ((end - start) * speed).round() as i64;
        if len < 1 {
            return None;
        }
        Some(len)
    }

    /// The gate that keeps the last sounding note before `row` at its current
    /// end. `skip_row` ignores one row, so a relocation can ask about its
    /// destination without counting the event that is leaving the source.
    pub fn gate_before_row(
        &self,
        pattern: usize,
        track: usize,
        row: usize,
        skip_row: Option<usize>,
    ) -> Option<(usize, i64)> {
        if row == 0 {
            return None;
        }
        let mut source: Option<usize> = None;
        for r in (0..row).rev() {
            if Some(r) == skip_row {
                continue;
            }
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
        let len = self.bar_hold(pattern, track, source)?;
        Some((source, len))
    }

    /// The explicit gate that keeps the last note before `row` at its current
    /// end when a new note is written there. A cell that already sounds a note
    /// is a chord add or retrigger and keeps the event boundary itself. Mono
    /// instruments and full chords do not exempt the bar above: the roll keeps
    /// every note's drawn length independent of its neighbours.
    pub fn gate_before_add(
        &self,
        pattern: usize,
        track: usize,
        row: usize,
    ) -> Option<(usize, i64)> {
        if !self.cell_notes(pattern, row, track).is_empty() {
            return None;
        }
        self.gate_before_row(pattern, track, row, None)
    }

    /// Gate holds `(row, track, len)` that keep the surviving notes before
    /// erased voices at their current ends. A cell that keeps a chord voice
    /// does not change the event boundary, so it asks for no hold.
    pub fn erase_holds(
        &self,
        pattern: usize,
        notes: &[(usize, usize, f64)],
    ) -> Vec<(usize, usize, i64)> {
        let mut cells: std::collections::BTreeMap<(usize, usize), Vec<f64>> =
            std::collections::BTreeMap::new();
        for (row, track, degree) in notes {
            let degrees = cells.entry((*track, *row)).or_default();
            if !degrees.iter().any(|d| (*d - *degree).abs() < 0.5) {
                degrees.push(*degree);
            }
        }
        let mut out: Vec<(usize, usize, i64)> = Vec::new();
        for ((track, row), degrees) in cells {
            let sounding = self.cell_notes(pattern, row, track);
            if sounding.is_empty() {
                continue;
            }
            let hit = sounding
                .iter()
                .filter(|n| degrees.iter().any(|d| (**n - *d).abs() < 0.5))
                .count();
            if hit == 0 || hit != sounding.len() {
                continue;
            }
            let Some((hold_row, len)) = self.gate_before_row(pattern, track, row, None) else {
                continue;
            };
            if !out.iter().any(|(r, t, _)| *r == hold_row && *t == track) {
                out.push((hold_row, track, len));
            }
        }
        out
    }

    /// Gate holds around a move: at the source when its last voice leaves and
    /// at the destination when its event boundary changes.
    pub fn move_holds(
        &self,
        pattern: usize,
        from_row: usize,
        from_track: usize,
        from_degree: f64,
        to_row: usize,
        to_track: usize,
        to_degree: f64,
    ) -> Vec<(usize, usize, i64)> {
        if from_row == to_row && from_track == to_track {
            return Vec::new();
        }
        let from_notes = self.cell_notes(pattern, from_row, from_track);
        if !from_notes.iter().any(|n| (*n - from_degree).abs() < 0.5) {
            return Vec::new();
        }
        let source_empties = from_notes.len() == 1;
        let target_notes = self.cell_notes(pattern, to_row, to_track);
        let duplicate = target_notes.iter().any(|n| (*n - to_degree).abs() < 0.5);
        // A full chord cell is replaced by the moved voice, so its start may
        // change and the note before it needs a gate to keep its current end.
        let dest_changes = !duplicate
            && (target_notes.is_empty() || target_notes.len() >= self.track_voices(to_track));
        let mut out: Vec<(usize, usize, i64)> = Vec::new();
        let mut add = |hold: Option<(usize, i64)>, track: usize| {
            let Some((hold_row, len)) = hold else { return };
            if !out.iter().any(|(r, t, _)| *r == hold_row && *t == track) {
                out.push((hold_row, track, len));
            }
        };
        if source_empties {
            add(
                self.gate_before_row(pattern, from_track, from_row, None),
                from_track,
            );
        }
        if dest_changes {
            let skip = if source_empties && from_track == to_track {
                Some(from_row)
            } else {
                None
            };
            add(
                self.gate_before_row(pattern, to_track, to_row, skip),
                to_track,
            );
        }
        out
    }

    /// Gate holds before a head resize (same row) or relocation (new row).
    pub fn start_resize_holds(
        &self,
        pattern: usize,
        row: usize,
        track: usize,
        to_row: usize,
    ) -> Vec<(usize, usize, i64)> {
        let mut out: Vec<(usize, usize, i64)> = Vec::new();
        let mut add = |hold: Option<(usize, i64)>| {
            let Some((hold_row, len)) = hold else { return };
            if !out.iter().any(|(r, t, _)| *r == hold_row && *t == track) {
                out.push((hold_row, track, len));
            }
        };
        if to_row != row {
            add(self.gate_before_row(pattern, track, row, None));
            add(self.gate_before_row(pattern, track, to_row, Some(row)));
        } else {
            add(self.gate_before_row(pattern, track, row, None));
        }
        out
    }

    /// Track voices needed when a cell at `row` holds `target_count` notes
    /// while earlier explicit-gate bars still overlap its start.
    pub fn voices_needed_at(
        &self,
        pattern: usize,
        track: usize,
        row: usize,
        target_count: usize,
    ) -> usize {
        let speed = self.speed().max(1.0);
        let start = self.start_of_row(pattern, track, row);
        let mut held = 0usize;
        for r in (0..row).rev() {
            let notes = self.cell_notes(pattern, r, track);
            if notes.is_empty() {
                continue;
            }
            let Some(len) = self.cell_len_ticks(pattern, r, track) else {
                continue;
            };
            let at = self.start_of_row(pattern, track, r);
            if at + len as f64 / speed <= start + 1e-9 {
                continue;
            }
            held += notes.len();
        }
        (target_count + held).min(MAX_VOICES)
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

/// Clear the held-gate bits of every insert device, so performance state never
/// reaches a saved file.
fn reset_fx_manual(json: &mut Value) {
    for inst in json
        .get_mut("instruments")
        .and_then(|v| v.as_array_mut())
        .into_iter()
        .flatten()
    {
        for dev in inst
            .get_mut("fx")
            .and_then(|v| v.as_array_mut())
            .into_iter()
            .flatten()
        {
            if dev.get("manual").is_some_and(|m| m.as_i64() != Some(0)) {
                dev["manual"] = json!(0);
            }
        }
    }
}

/// Build the host `filt` payload for one instrument's active insert devices.
/// The native editor runs the same filter and sidechain devices as the web app.
pub fn filter_chain(project: &Project, inst: usize) -> Value {
    filter_chain_with_pad(project, inst, None, project.bpm())
}

/// As `filter_chain`, with an optional automation pad override on the first
/// enabled Philtermangler, matching the web `filterChain(inst, pad, bpm)`.
/// The tempo is the row's: a tempo lane moves the synced sweeps with it.
fn filter_chain_with_pad(
    project: &Project,
    inst: usize,
    pad: Option<PadState>,
    bpm: f64,
) -> Value {
    let mut stages: Vec<Value> = Vec::new();
    let mut duck: Option<Value> = None;
    let mut pad_taken = pad.is_none();
    let mut group_seq: u64 = 0;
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
            "kijambiya" | "alligator" | "idiamin" => {
                // The three channels run side by side: same input, three
                // responses, summed with their pan, level and effects. Never
                // keep a bank's first stage without its other two.
                if stages.len() + 3 > 8 {
                    break;
                }
                let sweep_sync = dev.get("sweepSync").and_then(|v| v.as_i64()).unwrap_or(3);
                let rate = if sweep_sync < 0 {
                    num(dev, "rate", 3.2).clamp(0.05, 40.0)
                } else {
                    sync_hz(bpm, sweep_sync)
                };
                let gate_sync = dev.get("gateSync").and_then(|v| v.as_i64()).unwrap_or(4);
                let gate_rate = sync_hz(bpm, gate_sync);
                group_seq += 1;
                let group = group_seq;
                let manual = dev.get("manual").and_then(|v| v.as_i64()).unwrap_or(0).clamp(0, 7);
                let pattern_on = flag(dev, "patternOn", true);
                let bands: Vec<Value> = (0..3)
                    .map(|i| {
                        dev.get("bands")
                            .and_then(|b| b.get(i))
                            .cloned()
                            .unwrap_or_else(|| kijambiya_default_band(i))
                    })
                    .collect();
                let has_send = bands.iter().any(|b| num(b, "send", 0.0) > 0.0);
                let delay_sync = dev.get("delaySync").and_then(|v| v.as_i64()).unwrap_or(3);
                let delay = if !has_send {
                    0.0
                } else if delay_sync < 0 {
                    num(dev, "delayTime", 0.25).clamp(0.001, 2.0)
                } else {
                    let beats = [4.0, 2.0, 1.0, 0.5, 0.25, 0.125][delay_sync.clamp(0, 5) as usize];
                    (beats * (60.0 / bpm.max(20.0))).clamp(0.001, 2.0)
                };
                let spread = num(dev, "spread", 0.66).clamp(0.0, 1.0);
                let lfo_wave = dev.get("lfoWave").and_then(|v| v.as_u64()).unwrap_or(0).min(8);
                let gate_swing = num(dev, "gateSwing", 0.0).clamp(0.0, 0.6);
                let gate_shift = dev.get("gateShift").and_then(|v| v.as_i64()).unwrap_or(0).clamp(-16, 16);
                let phaser_rate = num(dev, "phaserRate", 0.5).clamp(0.02, 12.0);
                let phaser_fb = num(dev, "phaserFb", 0.3).clamp(0.0, 0.95);
                let dry = num(dev, "dry", 0.0).clamp(0.0, 1.0);
                let dry_pan = num(dev, "dryPan", 0.0).clamp(-1.0, 1.0);
                let dry_duck = num(dev, "dryDuck", 0.0).clamp(0.0, 1.0);
                let master = num(dev, "master", 1.0).clamp(0.0, 1.0);
                let delay_fb = num(dev, "delayFeedback", 0.3).clamp(0.0, 0.95);
                let delay_pan = num(dev, "delayPan", 0.0).clamp(-1.0, 1.0);
                for (i, band) in bands.iter().enumerate() {
                    let held = (manual & (1 << i)) != 0;
                    let band_steps = band
                        .get("steps")
                        .and_then(|v| v.as_u64())
                        .map(|s| (s & 0xffff) as u16)
                        .unwrap_or(0xaaaa);
                    let steps: u16 = if held {
                        0xffff
                    } else if pattern_on {
                        band_steps
                    } else {
                        0
                    };
                    let div = band.get("div").and_then(|v| v.as_i64()).unwrap_or(1).clamp(0, 5) as usize;
                    let len = num(band, "len", 16.0).round().clamp(1.0, 16.0) as u64;
                    let shift = gate_shift + band.get("shift").and_then(|v| v.as_i64()).unwrap_or(0).clamp(-16, 16);
                    let lead = i == 0;
                    let mut stage = stage_json(text(band, "type", ["highpass", "bandpass", "lowpass"][i]));
                    stage["fc"] = json!(num(band, "cutoff", [180.0, 900.0, 4200.0][i]).clamp(20.0, 20000.0));
                    stage["res"] = json!(num(band, "res", 0.35).clamp(0.0, 0.97));
                    stage["mod"] = json!(num(band, "mod", 0.5).clamp(-1.0, 1.0));
                    stage["rate"] = json!(rate.clamp(0.0, 40.0));
                    stage["ph"] = json!((i as f64 * spread / 3.0).clamp(0.0, 1.0));
                    stage["gain"] = json!(num(band, "gain", 1.6).clamp(0.0, 8.0));
                    stage["drive"] = json!(num(band, "drive", 0.0).clamp(0.0, 1.0));
                    stage["mix"] = json!(1.0);
                    stage["wave"] = json!(lfo_wave);
                    stage["bypass"] = json!(!flag(band, "on", true));
                    stage["track"] = json!(num(band, "track", 0.0).clamp(0.0, 2.0));
                    stage["env"] = json!({
                        "a": num(band, "fenvA", 0.002).clamp(0.0, 2.0),
                        "d": num(band, "fenvD", 0.25).clamp(0.0, 4.0),
                        "s": 0.0,
                        "r": num(band, "fenvR", 0.12).clamp(0.0, 4.0),
                        "amt": num(band, "fenvAmt", 0.0).clamp(-1.0, 1.0)
                    });
                    stage["gate"] = json!({
                        "steps": steps,
                        "depth": num(band, "depth", 1.0).clamp(0.0, 1.0),
                        "rate": (gate_rate * BAND_DIV_MULS[div]).clamp(0.0, 40.0),
                        "swing": gate_swing,
                        "shift": shift,
                        "len": len,
                        "a": num(band, "envA", 0.002).clamp(0.0, 2.0),
                        "d": num(band, "envD", 0.0).clamp(0.0, 4.0),
                        "r": num(band, "envR", 0.03).clamp(0.0, 4.0)
                    });
                    stage["group"] = json!(group);
                    stage["pan"] = json!(num(band, "pan", 0.0).clamp(-1.0, 1.0));
                    stage["phaser"] = json!(num(band, "phaser", 0.0).clamp(0.0, 1.0));
                    stage["phaserRate"] = json!(phaser_rate);
                    stage["phaserFb"] = json!(phaser_fb);
                    stage["send"] = json!(num(band, "send", 0.0).clamp(0.0, 1.0));
                    stage["bankLead"] = json!(lead);
                    stage["outDry"] = json!(if lead { dry } else { 0.0 });
                    stage["outDryPan"] = json!(if lead { dry_pan } else { 0.0 });
                    stage["outDryDuck"] = json!(if lead { dry_duck } else { 0.0 });
                    stage["outMaster"] = json!(if lead { master } else { 1.0 });
                    stage["outDelayTime"] = json!(if lead { delay } else { 0.0 });
                    stage["outDelayFeedback"] = json!(if lead { delay_fb } else { 0.0 });
                    stage["outDelayPan"] = json!(if lead { delay_pan } else { 0.0 });
                    stages.push(stage);
                }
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
    zone_sample_payload(project, inst, zi, zone, hz, vol, window)
}

/// The `sample` payload for one chosen zone: the note's pitch ratio, the
/// zone's trim, the window and loop, and its PaulStretch settings.
fn zone_sample_payload(
    project: &Project,
    inst: usize,
    zi: usize,
    zone: &Value,
    hz: f64,
    _vol: f64,
    window: Option<&WindowState>,
) -> Value {
    if !project.instrument_is_sample(inst) {
        return Value::Null;
    }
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
        chan: &mut [ChanState],
        hold: bool,
        row_bpm: f64,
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
                for (tr, ch) in chan.iter_mut().enumerate() {
                    if ch.degree.is_none() || ch.sounding_inst != curve.inst {
                        continue;
                    }
                    // The lane waits while a volume step effect holds the
                    // track: A, the slide and the fade are the last word
                    // until the next note.
                    if hold && (ch.fx_cmd == 0x5 || ch.fx_cmd == 0xa || ch.fx_cmd == 0x15) {
                        continue;
                    }
                    ch.vol = level;
                    let out = level_of(ch);
                    msgs.push(json!({
                        "t": "vol", "trk": tr, "inst": curve.inst, "v": out, "at": row_frame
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
            let Some((stages, gate, duck)) =
                chain_sections(&filter_chain_with_pad(project, inst, Some(pad), row_bpm))
            else {
                continue;
            };
            self.sent_pads.insert(inst, pad);
            msgs.push(json!({
                "t": "chain", "inst": inst,
                "filt": {"stages": stages, "gate": gate, "duck": duck},
                "at": row_frame
            }));
        }
        for inst in dirty_windows {
            self.push_window(inst, msgs, row_frame);
        }
    }

    /// Send a window move for one instrument, unless it already holds these numbers.
    fn push_window(&mut self, inst: usize, msgs: &mut Vec<Value>, at: u64) {
        let Some(w) = self.windows.get(&inst).copied() else {
            return;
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
            return;
        }
        self.sent_windows.insert(inst, key);
        msgs.push(json!({
            "t": "win", "inst": inst,
            "start": w.start, "end": w.end, "loop": w.loop_on,
            "loopStart": w.loop_start, "loopEnd": w.loop_end,
            "at": at
        }));
    }

    /// The window an instrument's sample voices read, seeded like `windowOf`.
    fn window_of(&mut self, project: &Project, inst: usize) -> Option<&mut WindowState> {
        if !self.windows.contains_key(&inst) {
            let w = zone_window_state(project, inst)?;
            self.windows.insert(inst, w);
        }
        self.windows.get_mut(&inst)
    }

    /// Move one window edge from a tracker command byte and send the change.
    fn window_command(
        &mut self,
        project: &Project,
        inst: usize,
        field: WindowField,
        value: f64,
        msgs: &mut Vec<Value>,
        at: u64,
    ) {
        let value = value.clamp(0.0, 1.0);
        let Some(w) = self.window_of(project, inst) else {
            return;
        };
        match field {
            WindowField::Start => w.start = value,
            WindowField::End => w.end = value,
            WindowField::LoopStart => w.loop_start = value,
            WindowField::LoopEnd => w.loop_end = value,
        }
        self.push_window(inst, msgs, at);
    }
}

const NOTE_OFF: f64 = -1.0;
const NOTE_CUT: f64 = -2.0;

/// The original clip channel, above the song's own tracks.
pub const CLIP_TRACK: usize = 17;
/// Audio lanes occupy 18 and 19; the host's MAX_TRACK is 20.
pub const AUDIO_TRACK_BASE: usize = 18;
pub const MAX_AUDIO_TRACKS: usize = 2;

/// The tempo lane's points as (row, bpm), sorted by row and clamped the way
/// the web `tempoAtRow` reads them. The sort is stable, so a later point on
/// the same row wins.
fn tempo_lane_points(project: &Project) -> Vec<(f64, f64)> {
    let mut pts: Vec<(f64, f64)> = project
        .json
        .get("tempoLane")
        .and_then(|v| v.as_array())
        .map(|arr| {
            arr.iter()
                .filter_map(|p| {
                    if !p.is_object() {
                        return None;
                    }
                    let row = p.get("row")?.as_f64()?;
                    let bpm = p.get("bpm")?.as_f64()?;
                    if !row.is_finite() || !bpm.is_finite() {
                        return None;
                    }
                    Some((row.max(0.0), bpm.clamp(20.0, 999.0)))
                })
                .collect()
        })
        .unwrap_or_default();
    pts.sort_by(|a, b| a.0.partial_cmp(&b.0).unwrap_or(std::cmp::Ordering::Equal));
    pts
}

fn tempo_at_lane(lane: &[(f64, f64)], abs_row: f64, base_bpm: f64) -> f64 {
    let mut out = base_bpm.clamp(20.0, 999.0);
    for &(row, bpm) in lane {
        if row > abs_row {
            break;
        }
        out = bpm;
    }
    out
}

/// The song's tempo at an absolute row, through the Studio tempo lane.
pub fn tempo_at_row(project: &Project, abs_row: usize) -> f64 {
    let lane = tempo_lane_points(project);
    tempo_at_lane(&lane, abs_row as f64, project.bpm())
}

/// Seconds one row lasts at this tempo, with no upper speed clamp: the
/// scheduler follows the web `rowSeconds`, not the editor's range.
fn row_secs(bpm: f64, speed: f64) -> f64 {
    (2.5 / bpm.clamp(20.0, 999.0)) * speed.max(1.0)
}

/// Frames one tick lasts on a row at this tempo.
fn tick_frames_for(bpm: f64, sr: f64) -> i64 {
    ((2.5 / bpm.clamp(20.0, 999.0)) * sr).round().max(1.0) as i64
}

/// Frames spanned by a run of ticks from an absolute row and an offset,
/// summed row by row through the tempo lane so a gate that crosses a tempo
/// point ends when it is heard to end. Ported from the web `framesForTicks`.
fn frames_for_ticks(
    lane: &[(f64, f64)],
    base_bpm: f64,
    speed: f64,
    sr: f64,
    abs_row: i64,
    at_ticks: f64,
    ticks: f64,
) -> i64 {
    let speed = speed.max(1.0);
    let start = at_ticks.max(0.0);
    let mut row = abs_row.max(0) as f64 + (start / speed).floor();
    let mut offset = start % speed;
    let mut left = ticks.max(0.0);
    let mut seconds = 0.0;
    while left > 0.0 {
        let in_row = (speed - offset).max(1.0);
        let take = left.min(in_row);
        let bpm = tempo_at_lane(lane, row, base_bpm);
        seconds += (take / speed) * row_secs(bpm, speed);
        left -= take;
        row += 1.0;
        offset = 0.0;
    }
    (seconds * sr).round() as i64
}

/// Seconds across a run of absolute rows, through the tempo lane.
fn rows_seconds(lane: &[(f64, f64)], base_bpm: f64, speed: f64, start_abs: i64, rows: i64) -> f64 {
    let mut seconds = 0.0;
    for i in 0..rows.max(0) {
        let bpm = tempo_at_lane(lane, (start_abs + i) as f64, base_bpm);
        seconds += row_secs(bpm, speed);
    }
    seconds
}

/// Swing delay in ticks at the working speed, so an FX F speed change moves it.
fn swing_at(project: &Project, track: usize, row: usize, speed: f64) -> f64 {
    if row % 2 == 0 {
        return 0.0;
    }
    let amount = project
        .json
        .get("tracks")
        .and_then(|t| t.get(track))
        .and_then(|t| t.get("swing"))
        .and_then(|v| v.as_f64())
        .or_else(|| project.json.get("swing").and_then(|v| v.as_f64()))
        .unwrap_or(0.0)
        .clamp(0.0, 0.75);
    if amount <= 0.0 {
        return 0.0;
    }
    amount * speed.max(1.0) * 0.5
}

/// True when a 00 byte is a value of its own, not a request to repeat the held one.
fn zero_is_value(cmd: i32) -> bool {
    cmd == 0xa || (0x10..=0x15).contains(&cmd)
}

/// True for the value effects that hold from their row to the next note.
fn holds_until_next_note(cmd: i32) -> bool {
    matches!(
        cmd,
        0x1 | 0x2 | 0x4 | 0x5 | 0x6 | 0xa | 0xe | 0x10 | 0x11 | 0x12 | 0x13 | 0x15
    )
}

/// The volume effect's level: 0x40 is 100%, the upper half reaches 200%.
fn volume_level(val: i32) -> f64 {
    let v = (val.clamp(0, 0xff) as f64).round();
    (v / 0x40 as f64).min(2.0)
}

/// A filter byte as a corner: 0 is 20 Hz, 255 is 20 kHz, exponential.
fn step_cutoff(val: i32) -> f64 {
    let v = (val.clamp(0, 255) as f64).round();
    20.0 * 1000f64.powf(v / 255.0)
}

/// A fade's length in ticks; 0 means the row's own length.
fn fade_ticks(val: i32, speed: f64) -> f64 {
    let v = (val.clamp(0, 255) as f64).round();
    if v > 0.0 {
        v
    } else {
        speed.round().max(1.0)
    }
}

/// The filter stage a G-J command asks for, or None for another command.
/// G/H/I pick low/high/band-pass at the byte's cutoff; J drives the voice's
/// soft clip with the filter held open.
fn step_filter_stage(cmd: i32, val: i32) -> Option<Value> {
    let kind = match cmd {
        0x10 => "lowpass",
        0x12 => "bandpass",
        0x11 => "highpass",
        0x13 => "lowpass",
        _ => return None,
    };
    let mut stage = stage_json(kind);
    // A step filter is plain: the byte moves the corner (or the drive), not Q.
    stage["res"] = json!(0.0);
    if cmd == 0x13 {
        stage["fc"] = json!(20000.0);
        stage["drive"] = json!((val.clamp(0, 255) as f64 / 255.0).clamp(0.0, 1.0));
    } else {
        stage["fc"] = json!(step_cutoff(val));
    }
    Some(stage)
}

/// A deterministic probability draw for a repeated attack (FNV-1a), matching
/// `chanceAt` in the web timing helper.
fn chance_at(key: &str, chance: f64) -> bool {
    if chance >= 1.0 {
        return true;
    }
    if chance <= 0.0 {
        return false;
    }
    let mut h: u32 = 0x811c_9dc5;
    for b in key.bytes() {
        h ^= b as u32;
        h = h.wrapping_mul(0x0100_0193);
    }
    ((h % 10_000) as f64 / 10_000.0) < chance
}

/// The duplicator settings a cell carries, clamped like `duplicateOf`.
#[derive(Clone, Copy, Debug)]
struct Dup {
    count: usize,
    time: i64,
    chance: f64,
    vel: f64,
    pitch: i64,
}

fn duplicate_of(cell: &Value) -> Option<Dup> {
    let d = cell.get("dup")?.as_object()?;
    let num_or_zero = |key: &str| -> f64 {
        d.get(key)
            .and_then(|v| v.as_f64())
            .filter(|n| n.is_finite())
            .unwrap_or(0.0)
    };
    let count = num_or_zero("count").clamp(0.0, 8.0).round() as i64;
    if count <= 0 {
        return None;
    }
    let opt_num = |key: &str, fallback: f64| -> f64 {
        match d.get(key) {
            None => fallback,
            Some(v) if v.is_null() => fallback,
            Some(v) => v.as_f64().filter(|n| n.is_finite()).unwrap_or(fallback),
        }
    };
    Some(Dup {
        count: count as usize,
        time: num_or_zero("time").clamp(0.0, 256.0).round() as i64,
        chance: opt_num("chance", 1.0).clamp(0.0, 1.0),
        vel: opt_num("vel", 0.75).clamp(0.0, 1.0),
        pitch: num_or_zero("pitch").clamp(-128.0, 128.0).round() as i64,
    })
}

/// The FX column's code character for a command: 0–9, A–F, G–V. This matches
/// `fxCode` in `src/stepfx.ts`.
pub fn fx_code(cmd: i32) -> char {
    let n = cmd.clamp(0, 31) as u8;
    if n < 10 {
        (b'0' + n) as char
    } else {
        (b'A' + n - 10) as char
    }
}

/// A cell's three-character FX text: the command code then two uppercase hex
/// digits of the value byte.
pub fn fx_text(cmd: i32, val: i32) -> String {
    format!("{}{:02X}", fx_code(cmd), (val & 0xff) as u8)
}

/// The effect name shown in the status line, matching `fxName` in
/// `src/stepfx.ts`. Unknown codes keep their letter. Glide says that native
/// playback does not run it yet, because the host voice has no portamento.
pub fn fx_name(cmd: i32) -> String {
    match cmd {
        0x0 => "Arpeggio".into(),
        0x1 => "Pitch slide up".into(),
        0x2 => "Pitch slide down".into(),
        0x3 => "Glide (not in native playback yet)".into(),
        0x4 => "Vibrato".into(),
        0x5 => "Volume slide".into(),
        0x6 => "Pan".into(),
        0x7 => "Sample end".into(),
        0x8 => "Loop start".into(),
        0x9 => "Sample start".into(),
        0xa => "Volume".into(),
        0xb => "Jump order".into(),
        0xc => "Break row".into(),
        0xd => "Loop end".into(),
        0xe => "Detune".into(),
        0xf => "Speed / tempo".into(),
        0x10 => "Low-pass".into(),
        0x11 => "High-pass".into(),
        0x12 => "Band-pass".into(),
        0x13 => "Drive".into(),
        0x15 => "Fade out".into(),
        _ => format!("FX {}", fx_code(cmd)),
    }
}

/// A cell's FX command and byte, cleaned to the ranges the web sequencer uses.
fn cell_fx_cmd_val(cell: &Value) -> Option<(i32, i32)> {
    let fx = cell.get("fx")?.as_object()?;
    let cmd = fx.get("cmd")?.as_f64()?;
    if !cmd.is_finite() {
        return None;
    }
    let cmd = cmd.round().clamp(0.0, 31.0) as i32;
    let raw = fx
        .get("val")
        .and_then(|v| v.as_f64())
        .filter(|v| v.is_finite())
        .unwrap_or(0.0);
    let val = (raw as i64) & 0xff;
    Some((cmd, val as i32))
}

/// One track's playback state, as the web sequencer's `ChanState` keeps it.
#[derive(Clone, Debug)]
struct ChanState {
    degree: Option<f64>,
    hz: f64,
    vol: f64,
    inst: usize,
    sounding_inst: usize,
    pan: f64,
    fx_cmd: i32,
    fx_val: i32,
    slide_cents: f64,
    detune: f64,
    vib_speed: f64,
    vib_depth: f64,
    fx_vol: f64,
    fade_left: f64,
    fade_step: f64,
    row_cmd: i32,
    row_val: i32,
    /// The last note cell had no explicit gate: it ends at the next event on
    /// the track instead of carrying on until a note-off.
    untagged: bool,
    gate: u64,
}

impl ChanState {
    fn new() -> Self {
        Self {
            degree: None,
            hz: 0.0,
            vol: 0.8,
            inst: 0,
            sounding_inst: 0,
            pan: 0.5,
            fx_cmd: -1,
            fx_val: 0,
            slide_cents: 0.0,
            detune: 0.0,
            vib_speed: 0.0,
            vib_depth: 0.0,
            fx_vol: 1.0,
            fade_left: 0.0,
            fade_step: 0.0,
            row_cmd: -1,
            row_val: 0,
            untagged: false,
            gate: 0,
        }
    }
}

impl Default for ChanState {
    fn default() -> Self {
        Self::new()
    }
}

/// One clip lane's playback state: a lane can hold a clip while another fades.
struct ClipChan {
    active: Option<usize>,
    level: f64,
    gate: u64,
}

fn level_of(ch: &ChanState) -> f64 {
    (ch.vol * ch.fx_vol).clamp(0.0, 2.0)
}

fn any_solo(project: &Project) -> bool {
    (0..project.track_count_song()).any(|i| project.track_solo(i))
}

fn pitch_cents(project: &Project, ch: &ChanState, tick: usize) -> f64 {
    let mut cents = ch.slide_cents + ch.detune;
    // Arpeggio shapes its own row only, so it reads the row's command.
    if ch.row_cmd == 0 {
        if let Some(deg) = ch.degree {
            let hi = ((ch.row_val >> 4) & 0xf) as f64;
            let lo = (ch.row_val & 0xf) as f64;
            let phase = tick % 3;
            let off = if phase == 0 {
                0.0
            } else if phase == 1 {
                hi
            } else {
                lo
            };
            if off != 0.0 {
                cents += project.degree_to_cents(deg + off) - project.degree_to_cents(deg);
            }
        }
    }
    cents
}

/// A frozen plot follows the source track's solo state, but not the mute the
/// freeze itself placed on the source.
fn frozen_lane_audible(track: &Value, any_solo: bool) -> bool {
    let frozen = track
        .get("freeze")
        .is_some_and(|f| f.is_object() || f.as_bool() == Some(true));
    let muted = if frozen {
        track
            .get("freeze")
            .and_then(|f| f.as_object())
            .map(|f| flag_slice(f, "wasMuted", false))
            .unwrap_or(false)
    } else {
        flag(track, "mute", false)
    };
    if muted {
        return false;
    }
    if any_solo {
        flag(track, "solo", false) || flag(track, "soloSafe", false)
    } else {
        true
    }
}

fn flag_slice(map: &serde_json::Map<String, Value>, key: &str, default: bool) -> bool {
    map.get(key).and_then(|v| v.as_bool()).unwrap_or(default)
}

/// The audio channel a clip plays on: 17 without a lane, 18/19 for lanes.
fn clip_track_of(clip: &Value) -> usize {
    match clip.get("track") {
        None => CLIP_TRACK,
        Some(v) => {
            let lane = v.as_f64().filter(|n| n.is_finite()).unwrap_or(0.0);
            AUDIO_TRACK_BASE + (lane.round() as i64).clamp(0, MAX_AUDIO_TRACKS as i64 - 1) as usize
        }
    }
}

/// The clip envelope at an absolute row: a linear fade in, a linear fade out,
/// and the clip's own level. Rows outside the clip are silence.
fn clip_gain_at(clip: &Value, abs_row: f64) -> f64 {
    let start = num(clip, "row", 0.0).max(0.0).round();
    let length = num(clip, "rows", 1.0).round().max(1.0);
    if abs_row < start || abs_row >= start + length {
        return 0.0;
    }
    let base = num(clip, "gain", 0.9).clamp(0.0, 1.0);
    let xf = num(clip, "crossfade", 0.0).clamp(0.0, length);
    let in_rows = num(clip, "fadeIn", 0.0).clamp(0.0, length).max(xf);
    let out_rows = num(clip, "fadeOut", 0.0).clamp(0.0, length).max(xf);
    let mut g = 1.0;
    if in_rows > 0.0 && abs_row < start + in_rows {
        g *= (abs_row - start + 1.0) / (in_rows + 1.0);
    }
    if out_rows > 0.0 && abs_row >= start + length - out_rows {
        g *= (start + length - abs_row).max(0.0) / (out_rows + 1.0);
    }
    base * g.clamp(0.0, 1.0)
}

/// Playback ratio for a clip's pitch and stretch.
fn clip_rate(clip: &Value) -> f64 {
    let cents = num(clip, "pitch", 0.0).clamp(-4800.0, 4800.0);
    let stretch = num(clip, "stretch", 1.0).clamp(0.125, 8.0);
    2f64.powf(cents / 1200.0) * stretch
}

/// The clip's pitch factor alone: what PaulStretch reads its input at.
fn clip_pitch_rate(clip: &Value) -> f64 {
    let cents = num(clip, "pitch", 0.0).clamp(-4800.0, 4800.0);
    2f64.powf(cents / 1200.0)
}

fn clip_offset_rows(clip: &Value) -> i64 {
    num(clip, "offset", 0.0).max(0.0).round() as i64
}

/// The instrument and root degree a clip plays at: the first unmuted zone
/// naming its sample.
fn clip_voice(project: &Project, clip: &Value) -> Option<(usize, f64)> {
    let sample_id = text(clip, "sampleId", "");
    for i in 0..project.instrument_count() {
        let Some(zones) = project.json["instruments"][i].get("zones").and_then(|v| v.as_array())
        else {
            continue;
        };
        for z in zones {
            if text(z, "sampleId", "") == sample_id && !flag(z, "mute", false) {
                return Some((i, num(z, "root", 0.0)));
            }
        }
    }
    None
}

fn clip_zone_ps<'a>(project: &'a Project, inst: usize, sample_id: &str) -> Option<&'a Value> {
    let zones = project.json["instruments"].get(inst)?.get("zones")?.as_array()?;
    let z = zones
        .iter()
        .find(|z| text(z, "sampleId", "") == sample_id && !flag(z, "mute", false))?;
    z.get("ps").filter(|p| p.is_object())
}

/// The window a clip reads at an absolute row, trimmed at its head by its
/// offset (and by any rows already elapsed when a clip starts mid-way), or a
/// looping grain slice in granular mode. Ported from the web `clipWindow`.
fn clip_window(
    project: &Project,
    lane: &[(f64, f64)],
    base_bpm: f64,
    speed: f64,
    clip: &Value,
    abs_row: i64,
    elapsed_rows: i64,
) -> Option<WindowState> {
    let offset_rows = clip_offset_rows(clip) + elapsed_rows.max(0);
    let sample_id = text(clip, "sampleId", "");
    let meta = project.sample_meta(sample_id)?;
    let frames = meta.frames as f64;
    if frames <= 0.0 || meta.rate <= 0.0 {
        return None;
    }
    let buffer_seconds = frames / meta.rate;
    if buffer_seconds <= 0.0 {
        return None;
    }
    let at = rows_seconds(lane, base_bpm, speed, abs_row - offset_rows, offset_rows) / buffer_seconds;
    if text(clip, "mode", "resample") == "granular" {
        let width = ((num(clip, "grain", 60.0) / 1000.0) / buffer_seconds).clamp(0.004, 0.5);
        let center = at.clamp(0.0, 1.0);
        let start = (center - width / 2.0).clamp(0.0, 1.0 - width);
        return Some(WindowState {
            start,
            end: start + width,
            loop_on: true,
            loop_start: start,
            loop_end: start + width,
        });
    }
    if offset_rows <= 0 {
        return None;
    }
    Some(WindowState {
        start: at.clamp(0.0, 1.0),
        end: 1.0,
        loop_on: false,
        loop_start: 0.0,
        loop_end: 1.0,
    })
}

/// The window a zone reads, as fractions of its sample buffer.
fn window_of_zone(project: &Project, zone: &Value) -> WindowState {
    let sample_id = text(zone, "sampleId", "");
    let frames = project
        .sample_meta(sample_id)
        .map(|m| m.frames as f64)
        .unwrap_or(0.0);
    if frames <= 0.0 {
        return WindowState {
            start: 0.0,
            end: 1.0,
            loop_on: false,
            loop_start: 0.0,
            loop_end: 1.0,
        };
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
    WindowState {
        start,
        end,
        loop_on,
        loop_start,
        loop_end,
    }
}

/// The sample payload for a scheduled note, matching the web `voiceMsg`: the
/// zone the degree and velocity pick, the rate including a clip's stretch,
/// the window a lane or clip override hands in, and the PaulStretch settings.
#[allow(clippy::too_many_arguments)]
fn scheduled_sample_payload(
    project: &Project,
    inst: usize,
    degree: f64,
    hz: f64,
    vol: f64,
    rate_scale: f64,
    window_override: Option<&WindowState>,
    ps_override: Option<Option<&crate::ps::PaulStretch>>,
    ps_key: Option<&str>,
) -> (Value, Option<f64>, Option<f64>) {
    let inst_json = &project.json["instruments"][inst];
    let vel127 = (vol.clamp(0.0, 1.0) * 127.0).round() as i64;
    let Some((zi, zone)) = zone_for(inst_json, degree, vel127) else {
        return (Value::Null, None, None);
    };
    let sample_id = text(zone, "sampleId", "");
    let root = num(zone, "root", 0.0);
    let tune = num(zone, "tune", 0.0).clamp(-2400.0, 2400.0);
    let root_hz = project.degree_to_hz(root).max(1e-6);
    let ratio = ((hz / root_hz) * 2f64.powf(tune / 1200.0)) * rate_scale.max(0.01);
    let gain = 10f64.powf(num(zone, "gain", 0.0).clamp(-60.0, 12.0) / 20.0);
    let win = match window_override {
        Some(w) => *w,
        None => window_of_zone(project, zone),
    };
    let mut sample = json!({
        "id": sample_id,
        "ratio": ratio.max(0.0001),
        "gain": gain,
        "start": win.start,
        "end": win.end,
        "loop": win.loop_on,
        "loopStart": win.loop_start,
        "loopEnd": win.loop_end,
    });
    let ps_value: Option<Value> = match ps_override {
        Some(opt) => opt.map(|p| p.to_value()),
        None => zone
            .get("ps")
            .filter(|p| p.is_object())
            .map(|p| crate::ps::PaulStretch::from_value(p).to_value()),
    };
    if let Some(ps) = ps_value {
        sample["ps"] = ps;
    }
    let key = match ps_key {
        Some(k) => k.to_string(),
        None => format!("zone:{zi}"),
    };
    if !key.is_empty() {
        sample["psKey"] = json!(key);
    }
    (sample, Some(root), Some(tune))
}

/// The three sections of a host filter chain the way the web `FilterChain`
/// always carries them: stages, gate and duck. None when the chain is null.
fn chain_sections(chain: &Value) -> Option<(Vec<Value>, Value, Value)> {
    if !chain.is_object() {
        return None;
    }
    let stages = chain
        .get("stages")
        .and_then(|v| v.as_array())
        .cloned()
        .unwrap_or_default();
    let gate = chain
        .get("gate")
        .filter(|v| !v.is_null())
        .cloned()
        .unwrap_or(Value::Null);
    let duck = chain
        .get("duck")
        .filter(|v| !v.is_null())
        .cloned()
        .unwrap_or(Value::Null);
    Some((stages, gate, duck))
}

/// Walks the song tick by tick and emits scheduled host messages. This is the
/// native port of the web `Sequencer`: one tick per call there, the whole song
/// here, so the host still gets every event stamped with its frame.
struct Scheduler<'a> {
    project: &'a Project,
    sr: f64,
    msgs: Vec<Value>,
    marks: Vec<RowMark>,
    speed: f64,
    base_bpm: f64,
    row_bpm: f64,
    sent_bpm: f64,
    hold: bool,
    chan: Vec<ChanState>,
    clip_chans: HashMap<usize, ClipChan>,
    clip_voices: HashMap<usize, ChanState>,
    auto: AutomationState,
    next_gate: u64,
    pending_jump: Option<usize>,
    pending_break: Option<usize>,
    frame: u64,
}

impl<'a> Scheduler<'a> {
    fn new(project: &'a Project, sr: f64) -> Self {
        let max_tracks = (0..project.pattern_count())
            .map(|p| project.track_count(p))
            .max()
            .unwrap_or(0)
            .max(project.track_count_song())
            .max(1);
        let base_bpm = project.bpm();
        Self {
            project,
            sr,
            msgs: Vec::new(),
            marks: Vec::new(),
            speed: project.speed(),
            base_bpm,
            row_bpm: base_bpm.clamp(20.0, 999.0),
            sent_bpm: base_bpm.clamp(20.0, 999.0),
            hold: project
                .json
                .get("fxHold")
                .and_then(|v| v.as_bool())
                .unwrap_or(true),
            chan: vec![ChanState::new(); max_tracks],
            clip_chans: HashMap::new(),
            clip_voices: HashMap::new(),
            auto: AutomationState::new(),
            next_gate: 1,
            pending_jump: None,
            pending_break: None,
            frame: 0,
        }
    }

    /// The song-wide setup: sample bank, tempo, master, each instrument's
    /// chain and matrix, the track strips, audio lanes, returns and VCAs.
    fn setup(&mut self) {
        let project = self.project;
        let bpm = project.bpm();
        self.msgs.extend(project.sample_messages());
        self.msgs.push(json!({"t": "tempo", "bpm": bpm}));
        self.msgs.push(json!({"t": "master", "v": project.master_gain()}));
        for inst in 0..project.instrument_count() {
            self.msgs.push(chain_message(project, inst));
            self.msgs.push(project.mod_message(inst));
            self.msgs.push(json!({
                "t": "mix",
                "inst": inst,
                "gain": project.instrument_gain(inst),
                "pan": project.instrument_pan(inst),
            }));
        }
        let solo = any_solo(project);
        for tr in 0..project.track_count_song() {
            let on = project.track_audible(tr);
            self.msgs.push(json!({"t": "trk", "tr": tr, "on": on}));
            self.msgs
                .push(json!({"t": "trkmix", "trk": tr, "gain": project.track_gain(tr)}));
            // The web `trackVoices` rule: 1..8, one when the track has no count.
            self.msgs.push(json!({
                "t": "trackvoices", "tr": tr, "voices": project.track_voices(tr)
            }));
            // All four sends always go out, so a send closed by an edit or an
            // undo reaches the host instead of keeping its old level.
            for (r, level) in project.track_sends(tr).iter().enumerate() {
                self.msgs
                    .push(json!({"t": "snd", "tr": tr, "ret": r, "level": *level}));
            }
            match project.track_vca(tr) {
                Some(v) if v < project.vca_count() => {
                    self.msgs.push(json!({"t": "vca", "tr": tr, "vca": v}));
                }
                _ => {
                    self.msgs.push(json!({"t": "vca", "tr": tr, "vca": null}));
                }
            }
        }
        // Audio lanes are channels above the song tracks, like the clip lane.
        // Their faders and mutes live on the lane, not on an instrument.
        let lanes: Vec<Value> = project
            .json
            .get("audioTracks")
            .and_then(|v| v.as_array())
            .map(|a| a.iter().take(MAX_AUDIO_TRACKS).cloned().collect())
            .unwrap_or_default();
        for (i, lane) in lanes.iter().enumerate() {
            let tr = AUDIO_TRACK_BASE + i;
            let source = lane
                .get("freezeOf")
                .filter(|v| !v.is_null())
                .and_then(|v| v.as_f64())
                .map(|n| n.round() as usize)
                .and_then(|ti| project.json.get("tracks").and_then(|t| t.get(ti)));
            let on = !flag(lane, "mute", false)
                && source.map(|s| frozen_lane_audible(s, solo)).unwrap_or(true);
            self.msgs.push(json!({"t": "trk", "tr": tr, "on": on}));
            self.msgs
                .push(json!({"t": "trkmix", "trk": tr, "gain": num(lane, "gain", 0.9)}));
        }
        for r in 0..project.return_count() {
            let bus = project.return_bus(r);
            self.msgs.push(json!({
                "t": "ret",
                "ret": r,
                "gain": num(&bus, "gain", 0.7),
                "pan": num(&bus, "pan", 0.5),
                "filt": return_filter_stage(&bus),
            }));
        }
        for v in 0..project.vca_count() {
            let vca = project.vca(v);
            self.msgs
                .push(json!({"t": "vcag", "vca": v, "gain": num(&vca, "gain", 1.0)}));
        }
    }

    /// The pad an instrument's lanes drive: seeded from its first Philtermangler.
    fn pad_of(&mut self, inst: usize) -> PadState {
        *self
            .auto
            .pads
            .entry(inst)
            .or_insert_with(|| seed_pad(self.project, inst))
    }

    /// One scheduled note-on: the voice with its insert chain (a step filter
    /// first, then a cutoff lane, then the instrument's chain with the pad
    /// override), its sample payload, and its degree for tuning changes.
    #[allow(clippy::too_many_arguments)]
    fn note_on_msg(
        &mut self,
        ch: &mut ChanState,
        tr: usize,
        degree: f64,
        volume: f64,
        rate_scale: f64,
        window_override: Option<&WindowState>,
        step_stage: Option<&Value>,
        ps_override: Option<Option<&crate::ps::PaulStretch>>,
        ps_key: Option<&str>,
        at: i64,
        gate: u64,
    ) -> Option<Value> {
        let project = self.project;
        if ch.inst >= project.instrument_count() {
            return None;
        }
        let hz = project.degree_to_hz(degree);
        if !hz.is_finite() || hz <= 0.0 {
            return None;
        }
        ch.degree = Some(degree);
        ch.hz = hz;
        let inst = ch.inst;
        let cut = self.auto.cutoffs.get(&inst).copied();
        let pad = if self.auto.pads.contains_key(&inst) {
            Some(self.pad_of(inst))
        } else {
            None
        };
        let win = window_override
            .copied()
            .or_else(|| self.auto.windows.get(&inst).copied());
        let mut stages: Vec<Value> = Vec::new();
        if let Some(stage) = step_stage {
            stages.push(stage.clone());
        }
        if let Some(fc) = cut {
            let mut stage = stage_json("lowpass");
            stage["fc"] = json!(fc.clamp(20.0, 20000.0));
            stage["res"] = json!(0.0);
            stages.push(stage);
        }
        let mut gate_spec = Value::Null;
        let mut duck = Value::Null;
        if let Some((base_stages, g, d)) =
            chain_sections(&filter_chain_with_pad(project, inst, pad, self.row_bpm))
        {
            stages.extend(base_stages);
            gate_spec = g;
            duck = d;
        }
        let filt = if stages.is_empty() && gate_spec.is_null() && duck.is_null() {
            Value::Null
        } else {
            json!({"stages": stages, "gate": gate_spec, "duck": duck})
        };
        let src = project.instrument_is_sample(inst);
        let (sample, sample_root, sample_tune) = if src {
            scheduled_sample_payload(
                project,
                inst,
                degree,
                hz,
                volume,
                rate_scale,
                win.as_ref(),
                ps_override,
                ps_key,
            )
        } else {
            (Value::Null, None, None)
        };
        let mut note = json!({
            "t": "on", "at": at, "inst": inst, "trk": tr, "hz": hz, "vel": volume,
            "gate": gate, "filt": filt, "src": if src { 1 } else { 0 },
            "sample": sample, "deg": degree,
        });
        if let Some(root) = sample_root {
            note["sampleRoot"] = json!(root);
            note["sampleTune"] = json!(sample_tune.unwrap_or(0.0));
        }
        // A cutoff lane is the note's filter: open the synth's own Sound
        // filter so the lane's lowpass is the only one.
        if cut.is_some() {
            note["cut"] = json!(20000.0);
        }
        Some(note)
    }
}

impl<'a> Scheduler<'a> {
    /// One row: lanes first, then clips, then every track's cell.
    fn do_row(
        &mut self,
        pat: usize,
        row: usize,
        abs_row: usize,
        row_frame: u64,
        curves: &[AutoCurve],
        lane: &[(f64, f64)],
        tick_frames: i64,
    ) {
        let project = self.project;
        let hold = self.hold;
        let row_bpm = self.row_bpm;
        self.auto.apply_row(
            project,
            curves,
            row,
            row_frame,
            &mut self.msgs,
            &mut self.chan,
            hold,
            row_bpm,
        );
        self.do_clips(row_frame, abs_row, lane);
        for tr in 0..self.chan.len() {
            let Some(cell) = project.cell_value(pat, row, tr) else {
                continue;
            };
            if !cell.is_object() {
                continue;
            }
            let mut ch = std::mem::take(&mut self.chan[tr]);
            self.process_track(
                tr, &mut ch, pat, row, abs_row, row_frame, curves, lane, tick_frames, hold,
            );
            self.chan[tr] = ch;
        }
    }

    /// One track's cell: effects held from earlier rows, the volume column,
    /// note-off/cut cells, attacks with micro-time, swing and duplicates, and
    /// the FX command that shapes the note or the voices already sounding.
    #[allow(clippy::too_many_arguments)]
    fn process_track(
        &mut self,
        tr: usize,
        ch: &mut ChanState,
        pat: usize,
        row: usize,
        abs_row: usize,
        row_frame: u64,
        curves: &[AutoCurve],
        lane: &[(f64, f64)],
        tick_frames: i64,
        hold: bool,
    ) {
        let project = self.project;
        let Some(cell) = project.cell_value(pat, row, tr) else {
            return;
        };
        if !cell.is_object() {
            return;
        }
        if let Some(inst) = cell.get("inst").and_then(|v| v.as_f64()) {
            let count = project.instrument_count();
            if inst.is_finite() && inst >= 0.0 && count > 0 {
                // A cell naming an instrument the song no longer has plays the
                // first one, like the web sequencer's `instruments[i] ?? [0]`.
                let idx = inst as usize;
                ch.inst = if idx >= count { 0 } else { idx };
            }
        }
        // A note route in the patch graph replaces the cell's instrument choice.
        if let Some(route) = project
            .json
            .get("tracks")
            .and_then(|t| t.get(tr))
            .and_then(|t| t.get("inst"))
            .and_then(|v| v.as_f64())
        {
            let count = project.instrument_count();
            if count > 0 {
                ch.inst = (route.max(0.0) as usize).min(count - 1);
            }
        }
        let note_opt = cell.get("note").and_then(|v| v.as_f64());
        let starts_note = note_opt.is_some_and(|n| n >= 0.0);
        // A new note ends whatever the column held; the row's own effect then
        // starts the next hold.
        if hold && starts_note {
            ch.fx_cmd = -1;
            ch.fx_val = 0;
        }
        let fx = cell_fx_cmd_val(cell);
        let mut cmd = -1i32;
        let mut val = 0i32;
        if let Some((c, v)) = fx {
            cmd = c;
            val = v;
            if val == 0 && cmd == ch.fx_cmd && !zero_is_value(cmd) {
                val = ch.fx_val;
            }
            if hold {
                if holds_until_next_note(cmd) {
                    ch.fx_cmd = cmd;
                    ch.fx_val = val;
                } else {
                    ch.fx_cmd = -1;
                    ch.fx_val = 0;
                }
            } else {
                ch.fx_cmd = cmd;
                ch.fx_val = val;
            }
        } else if !hold || !holds_until_next_note(ch.fx_cmd) {
            ch.fx_cmd = -1;
            ch.fx_val = 0;
        }
        ch.row_cmd = cmd;
        ch.row_val = val;
        if let Some(vol) = cell.get("vol").and_then(|v| v.as_f64()) {
            // The volume column is an absolute level, so it ends a held A,
            // volume slide or fade: the user has overridden the effect's value.
            if cmd != 0xa {
                ch.fx_vol = 1.0;
            }
            if cmd != 0xa && cmd != 0x5 && cmd != 0x15 {
                if ch.fx_cmd == 0x5 || ch.fx_cmd == 0xa || ch.fx_cmd == 0x15 {
                    ch.fx_cmd = -1;
                }
            }
            if cmd != 0x15 {
                ch.fade_left = 0.0;
                ch.fade_step = 0.0;
            }
            ch.vol = (vol / 64.0).clamp(0.0, 1.0);
            let out = level_of(ch);
            self.msgs.push(json!({
                "t": "vol", "trk": tr, "inst": ch.sounding_inst, "v": out, "at": row_frame
            }));
        }
        // A new effect in the column replaces a fade; only L itself leaves one
        // running. A row with no effect lets the fade finish.
        if fx.is_some() && cmd != 0x15 && ch.fade_left > 0.0 {
            ch.fade_left = 0.0;
            ch.fade_step = 0.0;
        }
        if cmd == 6 {
            ch.pan = (val as f64 / 255.0).clamp(0.0, 1.0);
        } else if cell.get("inst").is_some_and(|v| !v.is_null()) {
            if let Some(inst) = project.json["instruments"].get(ch.inst) {
                ch.pan = num(inst, "pan", 0.5).clamp(0.0, 1.0);
            }
        }
        let mut fx_at = row_frame as i64;
        if let Some(note) = note_opt {
            if note == NOTE_OFF || note == NOTE_CUT {
                let offs = cell_start_ticks(cell, self.speed) as f64 + swing_at(project, tr, row, self.speed);
                let at = row_frame as i64 + (offs * tick_frames as f64).round() as i64;
                self.msgs.push(json!({
                    "t": "off", "at": at, "inst": ch.sounding_inst, "trk": tr, "gate": ch.gate
                }));
                if note == NOTE_CUT {
                    ch.degree = None;
                }
                ch.gate = 0;
                ch.untagged = false;
            } else {
                let inst = project.json["instruments"].get(ch.inst);
                let was_pitched = ch.slide_cents != 0.0 || ch.detune != 0.0;
                let was_vibrato = ch.vib_speed != 0.0 || ch.vib_depth != 0.0;
                // A fade and the A level end with a new note in either rule.
                ch.fx_vol = 1.0;
                ch.fade_left = 0.0;
                ch.fade_step = 0.0;
                if cmd == 0xa {
                    if hold {
                        ch.fx_vol = volume_level(val);
                    } else {
                        ch.vol = volume_level(val);
                    }
                }
                if hold {
                    ch.slide_cents = 0.0;
                    ch.detune = 0.0;
                    if was_vibrato {
                        ch.vib_speed = 0.0;
                        ch.vib_depth = 0.0;
                        self.msgs.push(json!({
                            "t": "vib", "at": row_frame, "inst": ch.sounding_inst, "trk": tr,
                            "speed": 0.0, "depth": 0.0
                        }));
                    }
                    if was_pitched {
                        self.msgs.push(json!({
                            "t": "bend", "at": row_frame, "inst": ch.sounding_inst, "trk": tr, "cents": 0.0
                        }));
                    }
                    if cmd != 6 {
                        if let Some(pan) = inst.and_then(|i| i.get("pan")).and_then(|v| v.as_f64()) {
                            let pan = pan.clamp(0.0, 1.0);
                            if (ch.pan - pan).abs() > 1e-6 {
                                ch.pan = pan;
                            }
                        }
                    }
                }
                // A filter or drive on this row is part of the attack it starts.
                let step_stage = if fx.is_some() {
                    step_filter_stage(cmd, val)
                } else {
                    None
                };
                // A volume lane is the last word on the level a note starts at.
                if let Some(level) = gain_at(curves, ch.inst, row) {
                    ch.vol = level;
                }
                let notes = project.cell_notes(pat, row, tr);
                if notes.is_empty() {
                    return;
                }
                let at_base = cell_start_ticks(cell, self.speed) as f64
                    + swing_at(project, tr, row, self.speed);
                let len = cell_length_ticks(cell);
                let mut attacks: Vec<(f64, f64, f64, f64)> = vec![(at_base, 0.0, 1.0, 1.0)];
                if let Some(d) = duplicate_of(cell) {
                    for i in 1..=d.count {
                        attacks.push((
                            at_base + (i as f64) * (d.time as f64),
                            (i as f64) * (d.pitch as f64),
                            d.vel.powi(i as i32),
                            d.chance,
                        ));
                    }
                }
                // A cell without an explicit gate lasts to the next event on
                // its track. Release it at the new attack's own frame, which
                // includes micro-time and swing, so what plays matches the bar
                // the roll draws. An explicit gate schedules its own off and
                // stays free to overlap the next event as drawn.
                if ch.untagged {
                    let first_frame = row_frame as i64
                        + frames_for_ticks(
                            lane,
                            self.base_bpm,
                            self.speed,
                            self.sr,
                            abs_row as i64,
                            0.0,
                            at_base,
                        );
                    self.msgs.push(json!({
                        "t": "off", "at": first_frame, "inst": ch.sounding_inst, "trk": tr, "gate": ch.gate
                    }));
                }
                // One token per untagged cell, shared by its voices and duplicated
                // attacks, so the next event or a note-off releases all of them.
                let cell_gate = if len.is_none() {
                    let g = self.next_gate;
                    self.next_gate += 1;
                    g
                } else {
                    0
                };
                for (i, &(att_at, by, vel, chance)) in attacks.iter().enumerate() {
                    let start_frame = row_frame as i64
                        + frames_for_ticks(
                            lane,
                            self.base_bpm,
                            self.speed,
                            self.sr,
                            abs_row as i64,
                            0.0,
                            att_at,
                        );
                    if i == 0 {
                        fx_at = start_frame;
                    }
                    if chance < 1.0 {
                        let key = format!(
                            "{}:{}:{}:{}",
                            abs_row,
                            tr,
                            att_at.round() as i64,
                            by.round() as i64
                        );
                        if !chance_at(&key, chance) {
                            continue;
                        }
                    }
                    let gate = if len.is_none() {
                        cell_gate
                    } else {
                        let g = self.next_gate;
                        self.next_gate += 1;
                        g
                    };
                    for &degree in &notes {
                        let deg = (degree + by).max(0.0);
                        if let Some(msg) = self.note_on_msg(
                            ch,
                            tr,
                            deg,
                            level_of(ch) * vel,
                            1.0,
                            None,
                            step_stage.as_ref(),
                            None,
                            None,
                            start_frame,
                            gate,
                        ) {
                            self.msgs.push(msg);
                        }
                    }
                    if let Some(l) = len {
                        let end_frame = start_frame
                            + frames_for_ticks(
                                lane,
                                self.base_bpm,
                                self.speed,
                                self.sr,
                                abs_row as i64,
                                att_at,
                                l as f64,
                            );
                        self.msgs.push(json!({
                            "t": "off", "at": end_frame, "inst": ch.inst, "trk": tr, "gate": gate
                        }));
                    }
                    ch.gate = gate;
                }
                ch.untagged = len.is_none();
                ch.sounding_inst = ch.inst;
                ch.slide_cents = 0.0;
            }
        }
        if fx.is_some() {
            self.fx_command(tr, ch, cmd, val, starts_note, row_frame, fx_at);
        }
    }
}

impl<'a> Scheduler<'a> {
    /// The tracker FX command at the end of a track's cell: value effects that
    /// fold into the note's own level, song flow, detune, speed/tempo, step
    /// filters on held voices, fades and sample-window moves.
    #[allow(clippy::too_many_arguments)]
    fn fx_command(
        &mut self,
        tr: usize,
        ch: &mut ChanState,
        cmd: i32,
        val: i32,
        starts_note: bool,
        row_frame: u64,
        fx_at: i64,
    ) {
        let project = self.project;
        match cmd {
            0x5 => {
                // The slide replaces the A level and any running fade. Fold the
                // level into the note's own base so the next note keeps it.
                ch.vol = (ch.vol * ch.fx_vol).clamp(0.0, 1.0);
                ch.fx_vol = 1.0;
            }
            0xa => {
                // The upper half of the byte asks for up to 200% of the level.
                if self.hold {
                    ch.fx_vol = volume_level(val);
                } else {
                    ch.vol = volume_level(val);
                }
                let out = level_of(ch);
                self.msgs.push(json!({
                    "t": "vol", "at": fx_at, "inst": ch.sounding_inst, "trk": tr, "v": out
                }));
            }
            0xb => {
                let last = project.order().len().saturating_sub(1);
                self.pending_jump = Some((val.max(0) as usize).min(last));
            }
            0xc => {
                self.pending_break = Some(val.max(0) as usize);
            }
            0xe => {
                ch.detune = (val - 128) as f64;
                let cents = pitch_cents(project, ch, 0);
                self.msgs.push(json!({
                    "t": "bend", "at": row_frame, "inst": ch.sounding_inst, "trk": tr, "cents": cents
                }));
            }
            0xf => {
                if val > 0 && val < 0x20 {
                    self.speed = val as f64;
                } else if val >= 0x20 {
                    self.base_bpm = val as f64;
                }
            }
            // A filter or drive on a row with no note reaches the voices
            // already sounding on the track: the instrument's own chain with
            // this row's stage at its head.
            0x10..=0x13 => {
                if !starts_note {
                    if let Some(stage) = step_filter_stage(cmd, val) {
                        let inst = ch.sounding_inst;
                        let pad = if self.auto.pads.contains_key(&inst) {
                            Some(self.pad_of(inst))
                        } else {
                            None
                        };
                        let mut stages = vec![stage];
                        let mut gate_spec = Value::Null;
                        let mut duck = Value::Null;
                        if let Some((base_stages, g, d)) =
                            chain_sections(&filter_chain_with_pad(project, inst, pad, self.row_bpm))
                        {
                            stages.extend(base_stages);
                            gate_spec = g;
                            duck = d;
                        }
                        self.msgs.push(json!({
                            "t": "tfilt", "at": row_frame, "inst": inst, "trk": tr,
                            "filt": {"stages": stages, "gate": gate_spec, "duck": duck}
                        }));
                    }
                }
            }
            // Fade out: the level walks to silence over the byte's ticks; 0
            // takes one row. It ends with the next note like every value effect.
            0x15 => {
                let ticks = fade_ticks(val, self.speed);
                ch.fade_left = ticks;
                ch.fade_step = ch.fx_vol / ticks;
            }
            // The sample window, one byte per edge: 09 start, 07 end,
            // 08 loop in, 0D loop out.
            0x7 | 0x8 | 0x9 | 0xd => {
                let field = match cmd {
                    0x9 => WindowField::Start,
                    0x7 => WindowField::End,
                    0x8 => WindowField::LoopStart,
                    _ => WindowField::LoopEnd,
                };
                let target = if ch.degree.is_some() {
                    ch.sounding_inst
                } else {
                    ch.inst
                };
                let value = val as f64 / 255.0;
                self.auto
                    .window_command(project, target, field, value, &mut self.msgs, row_frame);
            }
            _ => {}
        }
    }

    /// One tick of the value effects that run across the rows after their own:
    /// pitch slides, the volume slide, arpeggio, vibrato and the fade.
    fn do_tick(&mut self, tick: usize, frame: u64) {
        let project = self.project;
        for tr in 0..self.chan.len() {
            let mut ch = std::mem::take(&mut self.chan[tr]);
            match ch.fx_cmd {
                0x1 => {
                    ch.slide_cents += ch.fx_val as f64;
                    let cents = pitch_cents(project, &ch, tick);
                    self.msgs.push(json!({
                        "t": "bend", "at": frame, "inst": ch.sounding_inst, "trk": tr, "cents": cents
                    }));
                }
                0x2 => {
                    ch.slide_cents -= ch.fx_val as f64;
                    let cents = pitch_cents(project, &ch, tick);
                    self.msgs.push(json!({
                        "t": "bend", "at": frame, "inst": ch.sounding_inst, "trk": tr, "cents": cents
                    }));
                }
                0x5 if tick > 0 => {
                    let up = (ch.fx_val >> 4) & 0xf;
                    let down = ch.fx_val & 0xf;
                    ch.vol = (ch.vol + (up - down) as f64 / 48.0).clamp(0.0, 1.0);
                    let out = level_of(&ch);
                    self.msgs.push(json!({
                        "t": "vol", "at": frame, "inst": ch.sounding_inst, "trk": tr, "v": out
                    }));
                }
                _ => {}
            }
            if ch.row_cmd == 0 && ch.row_val != 0 {
                let cents = pitch_cents(project, &ch, tick);
                self.msgs.push(json!({
                    "t": "bend", "at": frame, "inst": ch.sounding_inst, "trk": tr, "cents": cents
                }));
            }
            if ch.row_cmd == 0x4 {
                let speed = (((ch.row_val >> 4) & 0xf) as f64) * 0.9 + 0.4;
                let depth = ((ch.row_val & 0xf) as f64) * 9.0;
                ch.vib_speed = speed;
                ch.vib_depth = depth;
                self.msgs.push(json!({
                    "t": "vib", "at": frame, "inst": ch.sounding_inst, "trk": tr, "speed": speed, "depth": depth
                }));
            }
            if ch.fade_left > 0.0 {
                ch.fade_left -= 1.0;
                ch.fx_vol = if ch.fade_left > 0.0 {
                    (ch.fx_vol - ch.fade_step).max(0.0)
                } else {
                    0.0
                };
                let out = level_of(&ch);
                self.msgs.push(json!({
                    "t": "vol", "at": frame, "inst": ch.sounding_inst, "trk": tr, "v": out
                }));
            }
            if ch.fx_cmd != 0x4 && (ch.vib_speed != 0.0 || ch.vib_depth != 0.0) {
                ch.vib_speed = 0.0;
                ch.vib_depth = 0.0;
                self.msgs.push(json!({
                    "t": "vib", "at": frame, "inst": ch.sounding_inst, "trk": tr, "speed": 0.0, "depth": 0.0
                }));
            }
            self.chan[tr] = ch;
        }
    }

    /// The timeline's audio clips. A clip is its own channel (17 without a
    /// lane, 18/19 for the lanes), so two lanes can overlap and crossfade; its
    /// envelope is sampled every row, which is how the fades are heard.
    fn do_clips(&mut self, row_frame: u64, abs_row: usize, lane: &[(f64, f64)]) {
        let project = self.project;
        let Some(clips) = project.json.get("clips").and_then(|v| v.as_array()) else {
            return;
        };
        if clips.is_empty() {
            return;
        }
        let abs = abs_row as f64;
        let mut by_track: Vec<(usize, usize)> = Vec::new();
        for (ci, clip) in clips.iter().enumerate() {
            if !clip.is_object() {
                continue;
            }
            let start = num(clip, "row", 0.0);
            let length = num(clip, "rows", 1.0).max(1.0);
            if abs < start || abs >= start + length {
                continue;
            }
            // Later clips win on one lane; the lanes are there to overlap.
            let tr = clip_track_of(clip);
            if let Some(entry) = by_track.iter_mut().find(|(t, _)| *t == tr) {
                entry.1 = ci;
            } else {
                by_track.push((tr, ci));
            }
        }
        let mut tracks: Vec<usize> = self.clip_chans.keys().copied().collect();
        for (t, _) in &by_track {
            if !tracks.contains(t) {
                tracks.push(*t);
            }
        }
        tracks.sort();
        let solo = any_solo(project);
        for tr in tracks {
            let mut state = self.clip_chans.remove(&tr).unwrap_or(ClipChan {
                active: None,
                level: -1.0,
                gate: 0,
            });
            let clip_idx = by_track.iter().find(|(t, _)| *t == tr).map(|(_, ci)| *ci);
            let Some(ci) = clip_idx else {
                if state.active.is_some() {
                    let inst = self
                        .clip_voices
                        .get(&tr)
                        .map(|v| v.sounding_inst)
                        .unwrap_or(0);
                    self.msgs.push(json!({
                        "t": "off", "at": row_frame, "inst": inst, "trk": tr, "gate": state.gate
                    }));
                    state.active = None;
                    state.gate = 0;
                    state.level = -1.0;
                }
                self.clip_chans.insert(tr, state);
                continue;
            };
            let clip = &clips[ci];
            let Some((sample_inst, root)) = clip_voice(project, clip) else {
                self.clip_chans.insert(tr, state);
                continue;
            };
            let level = clip_gain_at(clip, abs);
            let lane_idx = num(clip, "track", 0.0).max(0.0) as usize;
            let lane_track = project
                .json
                .get("audioTracks")
                .and_then(|a| a.get(lane_idx));
            let frozen_source = lane_track
                .and_then(|l| l.get("freezeOf"))
                .filter(|v| !v.is_null())
                .and_then(|v| v.as_f64())
                .map(|n| n.round() as usize)
                .and_then(|ti| project.json.get("tracks").and_then(|t| t.get(ti)));
            let muted = lane_track.map(|l| flag(l, "mute", false)).unwrap_or(false)
                || frozen_source
                    .map(|src| !frozen_lane_audible(src, solo))
                    .unwrap_or(false);
            let lane_level = if muted { 0.0 } else { level };
            let mut voice = self.clip_voices.remove(&tr).unwrap_or_default();
            if state.active != Some(ci) {
                if state.active.is_some() {
                    self.msgs.push(json!({
                        "t": "off", "at": row_frame, "inst": voice.sounding_inst, "trk": tr, "gate": state.gate
                    }));
                }
                voice.inst = sample_inst;
                voice.sounding_inst = sample_inst;
                voice.vol = lane_level;
                // Clips number their gate token one ahead of the note gates.
                self.next_gate += 1;
                let gate = self.next_gate;
                let start_row = num(clip, "row", 0.0).round() as i64;
                let elapsed_rows = abs_row as i64 - start_row;
                let win = clip_window(
                    project, lane, self.base_bpm, self.speed, clip, abs_row as i64, elapsed_rows,
                );
                let sample_id = text(clip, "sampleId", "");
                let stretch_mode = text(clip, "mode", "resample") == "paulstretch";
                let ps_store: Option<crate::ps::PaulStretch> = if stretch_mode {
                    let raw = clip
                        .get("ps")
                        .filter(|p| p.is_object())
                        .or_else(|| clip_zone_ps(project, sample_inst, sample_id));
                    Some(match raw {
                        Some(raw) => crate::ps::PaulStretch::from_value(raw),
                        None => crate::ps::PaulStretch::default(),
                    })
                } else {
                    None
                };
                // A PaulStretch clip reads its input at the pitch rate only;
                // a clip without it forces the ordinary read head.
                let (rate, ps_override): (f64, Option<Option<&crate::ps::PaulStretch>>) =
                    if stretch_mode {
                        (clip_pitch_rate(clip), Some(ps_store.as_ref()))
                    } else {
                        (clip_rate(clip), Some(None))
                    };
                let ps_key = format!("clip:{ci}");
                if let Some(msg) = self.note_on_msg(
                    &mut voice,
                    tr,
                    root,
                    lane_level,
                    rate,
                    win.as_ref(),
                    None,
                    ps_override,
                    Some(ps_key.as_str()),
                    row_frame as i64,
                    gate,
                ) {
                    self.msgs.push(msg);
                }
                // The clip ends with an explicit gate, so a later lane event
                // cannot release it and one that runs past the song stops.
                let end_row = (abs_row as f64 + 1.0)
                    .max(num(clip, "row", 0.0) + num(clip, "rows", 1.0).max(1.0));
                let ticks = (end_row - abs_row as f64).max(0.0) * self.speed.max(1.0);
                let end_frame = row_frame as i64
                    + frames_for_ticks(
                        lane,
                        self.base_bpm,
                        self.speed,
                        self.sr,
                        abs_row as i64,
                        0.0,
                        ticks,
                    );
                self.msgs.push(json!({
                    "t": "off", "at": end_frame, "inst": sample_inst, "trk": tr, "gate": gate
                }));
                state.active = Some(ci);
                state.gate = gate;
                state.level = lane_level;
            } else if (state.level - lane_level).abs() > 0.002 {
                voice.vol = lane_level;
                self.msgs.push(json!({
                    "t": "vol", "at": row_frame, "inst": voice.sounding_inst, "trk": tr, "v": lane_level
                }));
                state.level = lane_level;
            }
            self.clip_voices.insert(tr, voice);
            self.clip_chans.insert(tr, state);
        }
    }

    /// At the end of the schedule the last tick's frame releases every clip
    /// channel, the way the web sequencer clears its clip voices when done.
    fn close_clips(&mut self, last_tick_frame: u64) {
        let mut trs: Vec<usize> = self.clip_voices.keys().copied().collect();
        trs.sort();
        for tr in trs {
            let inst = self
                .clip_voices
                .get(&tr)
                .map(|v| v.sounding_inst)
                .unwrap_or(0);
            let gate = self.clip_chans.get(&tr).map(|s| s.gate).unwrap_or(0);
            self.msgs.push(json!({
                "t": "off", "at": last_tick_frame, "inst": inst, "trk": tr, "gate": gate
            }));
        }
        self.clip_chans.clear();
    }
}

/// Where one order slot starts, in rows from the top of the song, the way the
/// web `orderStartRow` counts (a missing pattern is one 64-row block).
fn order_start_row(project: &Project, order: usize) -> usize {
    let ord = project.order();
    let mut at = 0usize;
    for &pat in ord.iter().take(order.min(ord.len())) {
        at += if pat < project.pattern_count() {
            project.pattern_rows(pat).max(1)
        } else {
            64
        };
    }
    at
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
/// transport passes one slot, so the host hears only that pattern. The walk
/// follows the web `Sequencer`: one tick at a time, the row's tempo from the
/// tempo lane, swing and micro-time at each event, and the frame-stamped
/// messages the host schedules by `at`.
pub fn schedule_orders(
    project: &Project,
    sr: f64,
    slots: &[usize],
) -> (Vec<Value>, Vec<RowMark>, u64) {
    let mut s = Scheduler::new(project, sr);
    s.setup();
    let order = project.order();
    let lane = tempo_lane_points(project);
    let slots: Vec<usize> = slots
        .iter()
        .copied()
        .filter(|&oi| oi < order.len() && order[oi] < project.pattern_count())
        .collect();
    if slots.is_empty() {
        return (s.msgs, s.marks, 0);
    }
    // Pattern loop mode hands in one slot: a jump to another slot is ignored
    // there, so the looped pattern keeps all of its rows.
    let single_pattern = slots.len() == 1;
    let mut pos = 0usize;
    let mut row = 0usize;
    let mut tick = 0usize;
    let mut done = false;
    let mut last_tick_frame = 0u64;
    // A backward jump command would loop for ever in a schedule that is built
    // ahead of time; a small budget lets a short loop play and then stops.
    let mut looped_jumps = 0usize;
    let mut guard_rows = 0usize;
    while !done {
        guard_rows += 1;
        if guard_rows > 131_072 {
            break;
        }
        let oi = slots[pos];
        let pat = order[oi];
        let rows = project.pattern_rows(pat).max(1);
        let abs_row = order_start_row(project, oi) + row;
        let frame = s.frame;
        if tick == 0 {
            // The row's tempo is sampled once, before the row runs: every tick
            // of the row has the same length. An F tempo command (0x20 and up)
            // moves the base tempo for the next row, and the tempo lane is read
            // again at each row.
            s.row_bpm = tempo_at_lane(&lane, abs_row as f64, s.base_bpm);
            // The host's synced devices follow a tempo-lane point on its row.
            if (s.row_bpm - s.sent_bpm).abs() > 1e-9 {
                s.sent_bpm = s.row_bpm;
                s.msgs.push(json!({"t": "tempo", "bpm": s.row_bpm, "at": frame}));
            }
            if row < rows {
                s.marks.push(RowMark { frame, order: oi, row });
            }
        }
        let frames = tick_frames_for(s.row_bpm, sr).max(1) as u64;
        if tick == 0 && row < rows {
            let curves = project.pattern_automation(pat);
            s.do_row(pat, row, abs_row, frame, &curves, &lane, frames as i64);
        }
        s.do_tick(tick, frame);
        s.frame += frames;
        last_tick_frame = frame;
        tick += 1;
        if tick as f64 >= s.speed.max(1.0) {
            tick = 0;
            row += 1;
            if row >= rows {
                row = s.pending_break.take().unwrap_or(0);
                if let Some(j) = s.pending_jump.take() {
                    match slots.iter().position(|&v| v == j) {
                        Some(p) => {
                            if p <= pos {
                                looped_jumps += 1;
                                if looped_jumps > 8 {
                                    done = true;
                                }
                            }
                            pos = p;
                        }
                        None if single_pattern => {}
                        None => done = true,
                    }
                } else if pos + 1 < slots.len() {
                    pos += 1;
                } else {
                    done = true;
                }
            }
        }
    }
    s.close_clips(last_tick_frame);
    (s.msgs, s.marks, s.frame)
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
        // Row 0: the cell's volume column (64 = 1.0). Row 1: the volume lane
        // at 0.6 moves the held note, then the row's own volume column sets
        // 1.0 again. Rows 2 and 3: the lane at 0.4 moves the held note.
        assert_eq!(vol.len(), 5);
        assert_eq!(vol[0]["at"], 0);
        assert_eq!(vol[0]["trk"], 0);
        assert!((vol[0]["v"].as_f64().unwrap() - 1.0).abs() < 1e-9);
        assert_eq!(vol[1]["at"], 6000);
        assert_eq!(vol[1]["trk"], 0);
        assert!((vol[1]["v"].as_f64().unwrap() - 0.6).abs() < 1e-9);
        assert_eq!(vol[2]["at"], 6000);
        assert!((vol[2]["v"].as_f64().unwrap() - 1.0).abs() < 1e-9);
        assert_eq!(vol[3]["at"], 12000);
        assert!((vol[3]["v"].as_f64().unwrap() - 0.4).abs() < 1e-9);
        assert_eq!(vol[4]["at"], 18000);
        assert!((vol[4]["v"].as_f64().unwrap() - 0.4).abs() < 1e-9);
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
    fn chord_cell_raises_one_track_and_keeps_its_voices_in_one_column_stack() {
        let mut p = demo();
        p.add_track("Second");
        p.add_track("Third");
        p.set_track_voices(0, 1);
        p.set_track_voices(1, 1);
        p.set_track_voices(2, 1);
        let keep = p.json["patterns"][0]["rows"][0][0].clone();
        p.json["patterns"][0]["rows"][0][2] = json!({
            "note": 60, "inst": 0, "vol": 64, "fx": null
        });
        let written = p.set_chord_cell(0, 0, 1, &[48.0, 52.0, 55.0], 2, Some(24));
        assert_eq!(written, 3);
        // The selected track holds the whole chord and is raised to fit it.
        assert_eq!(p.cell_notes(0, 0, 1), vec![48.0, 52.0, 55.0]);
        assert_eq!(p.track_voices(1), 3);
        let cell = p.cell_value(0, 0, 1).unwrap();
        assert_eq!(cell["note"], json!(48.0));
        assert_eq!(cell["chord"], json!([52.0, 55.0]));
        assert_eq!(cell["inst"], json!(2));
        assert_eq!(cell["vol"], json!(48));
        assert_eq!(cell["len"], json!(24));
        assert!(cell.get("voiceSpan").is_none());
        // Tracks before and after keep their own notes and voice counts.
        assert_eq!(p.cell_notes(0, 0, 0), vec![36.0]);
        assert_eq!(p.cell_notes(0, 0, 2), vec![60.0]);
        assert_eq!(p.track_voices(0), 1);
        assert_eq!(p.track_voices(2), 1);
        // A later smaller chord keeps the occupied cell's instrument and does
        // not lower the voice count; an existing instrument is preserved.
        let again = p.set_chord_cell(0, 0, 1, &[40.0, 44.0], 7, None);
        assert_eq!(again, 2);
        assert_eq!(p.track_voices(1), 3);
        assert_eq!(p.cell_value(0, 0, 1).unwrap()["inst"], json!(2));
        assert_eq!(p.cell_value(0, 0, 1).unwrap()["chord"], json!([44.0]));
        // Auto removes the old gate so the tracker rule applies again.
        assert!(p.cell_value(0, 0, 1).unwrap().get("len").is_none());
        // More voices than MAX_VOICES are capped and the track stops at the cap.
        let many: Vec<f64> = (0..12).map(|i| 40.0 + i as f64).collect();
        assert_eq!(p.set_chord_cell(0, 0, 1, &many, 2, Some(12)), MAX_VOICES);
        assert_eq!(p.cell_value(0, 0, 1).unwrap()["len"], json!(12));
        assert_eq!(p.track_voices(1), MAX_VOICES);
        assert_eq!(p.cell_notes(0, 0, 1).len(), MAX_VOICES);
        assert_eq!(keep["note"], json!(36));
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

    fn row_widths(p: &Project, pat: usize) -> Vec<usize> {
        p.json["patterns"][pat]["rows"]
            .as_array()
            .unwrap()
            .iter()
            .map(|row| row.as_array().unwrap().len())
            .collect()
    }

    #[test]
    fn adding_an_instrument_adds_a_track_in_every_pattern() {
        let mut p = demo();
        let second_pat = p.add_pattern();
        let (inst, track) = p.add_instrument("Pad");
        assert_eq!((inst, track), (1, 1));
        assert_eq!(p.track_count_song(), 2);
        assert_eq!(p.track_name(1), "Pad");
        assert_eq!(p.track_default_inst(1), Some(1));
        // The editor starts on the new instrument, but the lane does not
        // override the Pattern instrument column during playback.
        assert_eq!(p.track_inst(1), None);
        assert_eq!(p.edit_instrument_for_track(0, 0, 1), Some(1));
        for pat in 0..p.pattern_count() {
            assert!(row_widths(&p, pat).iter().all(|len| *len == 2));
        }
        assert_eq!(p.pattern_rows(second_pat), 32);
        // A duplicate gets its own track too, and widens the same rows.
        let (dup, dup_track) = p.duplicate_instrument(0).expect("a copy");
        assert_eq!((dup, dup_track), (2, 2));
        assert_eq!(p.instrument_name(dup), "Bass copy");
        assert_eq!(p.track_count_song(), 3);
        assert_eq!(p.track_name(2), "Bass copy");
        assert_eq!(p.track_default_inst(2), Some(2));
        assert_eq!(p.track_inst(2), None);
        for pat in 0..p.pattern_count() {
            assert!(row_widths(&p, pat).iter().all(|len| *len == 3));
        }
    }

    #[test]
    fn removing_an_instrument_remaps_track_routes_and_defaults() {
        let mut p = demo();
        p.add_instrument("Second");
        p.add_instrument("Third");
        p.json["tracks"][0]["inst"] = json!(0);
        p.json["tracks"][0]["defaultInst"] = json!(0);
        p.json["tracks"][1]["inst"] = json!(1);
        p.json["tracks"][2]["inst"] = json!(2);
        assert!(p.remove_instrument(0));
        // The removed route is cleared; later routes shift down one.
        assert_eq!(p.track_inst(0), None);
        assert_eq!(p.track_default_inst(0), None);
        assert_eq!(p.track_inst(1), Some(0));
        assert_eq!(p.track_default_inst(1), Some(0));
        assert_eq!(p.track_inst(2), Some(1));
        assert_eq!(p.track_default_inst(2), Some(1));
        assert_eq!(p.instrument_name(0), "Second");
        assert_eq!(p.instrument_name(1), "Third");
    }

    #[test]
    fn instrument_ops_mod_and_filter_chain() {
        let mut p = demo();
        let (inst, track) = p.add_instrument("Pad");
        assert_eq!((inst, track), (1, 1));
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
        // A mono instrument and a one-voice track still hold the bar above:
        // the roll keeps every note's drawn length independent. Only a target
        // row that already has an event owns its boundary itself.
        let mut mono = roll_project();
        mono.write_note_at(pat, 4, 0, 48.0, 1, None);
        mono.set_cell_inst(pat, 4, 0, Some(1));
        assert_eq!(mono.gate_before_add(pat, 0, 6), Some((4, 168)));
        let mut full = roll_project();
        full.json["tracks"][0]["voices"] = json!(1);
        full.write_note_at(pat, 4, 0, 48.0, 0, None);
        assert_eq!(full.gate_before_add(pat, 0, 6), Some((4, 168)));
        let mut busy = roll_project();
        busy.write_note_at(pat, 4, 0, 48.0, 0, None);
        busy.write_note_at(pat, 6, 0, 50.0, 0, None);
        assert_eq!(busy.gate_before_add(pat, 0, 6), None);
    }

    #[test]
    fn roll_edits_keep_neighbour_bar_lengths() {
        let pat = 0;
        // A note created last above another ends at that lower note implicitly.
        let mut p = roll_project();
        p.write_note_at(pat, 8, 0, 50.0, 0, None);
        p.write_note_at(pat, 1, 0, 48.0, 0, None);
        assert!((p.bar_end_at(pat, 0, 1) - 8.0).abs() < 1e-9);
        assert_eq!(p.cell_len_ticks(pat, 1, 0), None);
        // Erasing the lower note holds the upper note at its current end.
        let holds = p.erase_holds(pat, &[(8, 0, 50.0)]);
        assert_eq!(holds, vec![(1, 0, 42)]);
        for &(row, track, len) in &holds {
            p.set_cell_len_raw(pat, row, track, Some(len));
        }
        assert!(p.remove_note_at(pat, 8, 0, Some(50.0)));
        assert_eq!(p.cell_len_ticks(pat, 1, 0), Some(42));
        assert!((p.bar_end_at(pat, 0, 1) - 8.0).abs() < 1e-9);

        // Erasing one chord voice leaves the boundary; erasing the last holds.
        let mut chord = roll_project();
        chord.write_note_at(pat, 4, 0, 48.0, 0, None);
        chord.write_note_at(pat, 8, 0, 50.0, 0, None);
        chord.write_note_at(pat, 8, 0, 52.0, 0, None);
        assert!(chord.erase_holds(pat, &[(8, 0, 50.0)]).is_empty());
        assert_eq!(
            chord.erase_holds(pat, &[(8, 0, 50.0), (8, 0, 52.0)]),
            vec![(4, 0, 24)]
        );

        // Moving the next note down holds the bar above; a pitch-only move does not.
        let mut moving = roll_project();
        moving.write_note_at(pat, 4, 0, 48.0, 0, None);
        moving.write_note_at(pat, 8, 0, 50.0, 0, None);
        assert_eq!(
            moving.move_holds(pat, 8, 0, 50.0, 12, 0, 50.0),
            vec![(4, 0, 24)]
        );
        assert!(moving.move_holds(pat, 8, 0, 50.0, 8, 0, 52.0).is_empty());
        // Moving a chord voice later holds the remaining cell, and the moved
        // voice keeps its own drawn length as an explicit gate rather than
        // inheriting the remaining cell's synthetic hold gate.
        let mut mc = roll_project();
        mc.write_note_at(pat, 4, 0, 48.0, 0, None);
        mc.write_note_at(pat, 4, 0, 52.0, 0, None);
        assert_eq!(mc.bar_end_at(pat, 0, 16), 32.0);
        let holds = mc.move_holds(pat, 4, 0, 52.0, 16, 0, 52.0);
        assert_eq!(holds, vec![(4, 0, 168)]);
        assert!(mc.move_note_at(pat, 4, 0, 52.0, 16, 0, 52.0, None));
        for &(row, track, len) in &holds {
            mc.set_cell_len_raw(pat, row, track, Some(len));
        }
        assert_eq!(mc.cell_len_ticks(pat, 4, 0), Some(168));
        // Source row 4 ran to the pattern end (168 ticks at speed 6). The drop
        // at row 16 keeps the length but stops at the pattern end: 16 rows = 96.
        assert_eq!(mc.cell_len_ticks(pat, 16, 0), Some(96));
        assert!((mc.bar_end_at(pat, 0, 16) - 32.0).abs() < 1e-9);
        // Dropping earlier has room for the whole source length.
        let mut earlier = roll_project();
        earlier.write_note_at(pat, 16, 0, 48.0, 0, None);
        earlier.write_note_at(pat, 16, 0, 52.0, 0, None);
        assert!(earlier.move_note_at(pat, 16, 0, 52.0, 4, 0, 52.0, None));
        assert_eq!(earlier.cell_len_ticks(pat, 4, 0), Some(96));
        assert!((earlier.bar_end_at(pat, 0, 4) - 20.0).abs() < 1e-9);

        // A head resize holds the bar above; a skipped row does not hide it.
        let mut resizing = roll_project();
        resizing.write_note_at(pat, 4, 0, 48.0, 0, None);
        resizing.write_note_at(pat, 8, 0, 50.0, 0, None);
        assert_eq!(resizing.start_resize_holds(pat, 8, 0, 8), vec![(4, 0, 24)]);
        assert_eq!(resizing.start_resize_holds(pat, 8, 0, 12), vec![(4, 0, 24)]);
        assert_eq!(resizing.gate_before_row(pat, 0, 12, Some(8)), Some((4, 24)));

        // An attack on one chord voice holds the whole chord bar, so the other
        // voices keep their end when the new attack lands below them.
        let mut attack = roll_project();
        attack.write_note_at(pat, 1, 0, 48.0, 0, None);
        attack.write_note_at(pat, 1, 0, 52.0, 0, None);
        assert_eq!(attack.cell_notes(pat, 1, 0).len(), 2);
        assert_eq!(attack.bar_hold(pat, 0, 1), Some(186));
        attack.set_cell_len_raw(pat, 1, 0, Some(186));
        attack.write_note_at(pat, 4, 0, 48.0, 0, None);
        assert!((attack.bar_end_at(pat, 0, 1) - 32.0).abs() < 1e-9);
        assert!((attack.bar_end_at(pat, 0, 4) - 32.0).abs() < 1e-9);
        attack.set_cell_len_raw(pat, 1, 0, Some(60));
        assert_eq!(attack.bar_hold(pat, 0, 1), None);
    }

    #[test]
    fn held_chord_is_not_cut_by_the_next_event() {
        let mut p = roll_project();
        let pat = 0;
        p.write_note_at(pat, 0, 0, 48.0, 0, Some(96));
        p.write_note_at(pat, 0, 0, 52.0, 0, None);
        p.write_note_at(pat, 4, 0, 55.0, 0, None);
        let (msgs, _, _) = schedule_song(&p, 48000.0, 0);
        let ons: Vec<&Value> = msgs.iter().filter(|m| m["t"] == "on").collect();
        let offs: Vec<&Value> = msgs.iter().filter(|m| m["t"] == "off").collect();
        let gate = ons[0]["gate"].as_u64().unwrap();
        assert!(gate > 0);
        // No cleanup off at row 4 (24000 frames) for the held chord.
        assert!(!offs.iter().any(|m| m["at"] == 24000));
        let end = offs.iter().find(|m| m["gate"] == gate).unwrap();
        assert_eq!(end["at"], 96000);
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
        // A full polyphonic destination is replaced, not joined: the moved
        // voice carries its source length over the destination's old gate.
        let mut full = roll_project();
        full.json["tracks"][0]["voices"] = json!(2);
        full.write_note_at(pat, 8, 0, 48.0, 0, None);
        full.set_timing(pat, 8, 0, 0, Some(24), None);
        full.write_note_at(pat, 4, 0, 60.0, 0, None);
        full.write_note_at(pat, 4, 0, 64.0, 0, None);
        full.set_timing(pat, 4, 0, 0, Some(5), None);
        let (joins, drop_end) = full.move_drop_end(pat, 8, 0, 48.0, 4, 0, 67.0).unwrap();
        assert!(!joins);
        assert!((drop_end - 8.0).abs() < 1e-9);
        assert!(full.move_note_at(pat, 8, 0, 48.0, 4, 0, 67.0, None));
        assert_eq!(full.cell_notes(pat, 4, 0), vec![67.0]);
        assert_eq!(full.cell_len_ticks(pat, 4, 0), Some(24));
        assert_eq!(full.cell_notes(pat, 8, 0), Vec::<f64>::new());
        // The carry clamp includes the destination row's swing and micro-time,
        // and the projection the ghost draws matches the committed end.
        let mut swung = roll_project();
        swung.json["tracks"][0]["swing"] = json!(0.5);
        swung.write_note_at(pat, 0, 0, 48.0, 0, Some(24));
        let (joins, drop_end) = swung.move_drop_end(pat, 0, 0, 48.0, 31, 0, 55.0).unwrap();
        assert!(!joins);
        assert!((drop_end - (31.0 + 1.5 / 6.0 + 4.0 / 6.0)).abs() < 1e-9);
        assert!(swung.move_note_at(pat, 0, 0, 48.0, 31, 0, 55.0, None));
        assert_eq!(swung.cell_len_ticks(pat, 31, 0), Some(4));
        assert!((swung.bar_end_at(pat, 0, 31) - drop_end).abs() < 1e-9);
        assert!(swung.bar_end_at(pat, 0, 31) <= 32.0 + 1e-9);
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
        // Row 4 is even (no swing), starts at 24000; both chord voices share
        // one gate token and end at row 8 = 48000 (unless row 8 is odd, which
        // it is not).
        assert_eq!(ons[1]["at"], 24000);
        assert_eq!(ons[2]["at"], 24000);
        let chord_gate = ons[1]["gate"].as_u64().unwrap();
        assert!(chord_gate > 0);
        assert_eq!(ons[2]["gate"], chord_gate);
        assert!(offs
            .iter()
            .any(|m| m["at"] == 48000 && m["gate"] == chord_gate));
        // Row 8 holds to the end of the pattern. The web sequencer sends no
        // off for a sustained note at the pattern end: the host's voice limit
        // releases it when the track needs the voice again.
        assert_eq!(ons[3]["at"], 48000);
        assert!(!offs.iter().any(|m| m["at"] == 192000));
        assert_eq!(offs.iter().filter(|m| m["at"] == 48000).count(), 1);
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
        // The sustained row 1 note gets its own token too, so a later event can
        // release exactly it without touching row 0's still-sounding gate.
        let gate1 = ons[1]["gate"].as_u64().unwrap();
        assert!(gate1 > 0 && gate1 != gate0);
        let first_off = offs.iter().find(|m| m["gate"] == gate0).unwrap();
        assert_eq!(first_off["at"], 10000);
        // The sustained row 1 note has no scheduled end of its own.
        assert_eq!(offs.len(), 1);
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

    #[test]
    fn gate_patterns_are_the_nine_named_and_fifty_five_euclidean_figures() {
        let pats = gate_patterns();
        assert_eq!(pats.len(), 64);
        assert_eq!(pats[1], ("Offbeat".to_string(), 0xaaaa));
        assert_eq!(pats[0].1, 0x5555);
        let mut seen = std::collections::HashSet::new();
        for (name, mask) in pats {
            assert!(*mask != 0, "{name} is empty");
            assert!(seen.insert(*mask), "{name} repeats a mask");
        }
        assert!(pats[9].0.starts_with("E 2/16 · r0"), "{}", pats[9].0);
    }

    #[test]
    fn kijambiya_sends_three_parallel_gated_bands() {
        let mut p = demo();
        let mut dev = json!({
            "kind": "kijambiya", "on": true, "active": true,
            "bands": [kijambiya_default_band(0), kijambiya_default_band(1), kijambiya_default_band(2)],
            "patternOn": true, "manual": 0,
            "gateShift": 2, "gateSwing": 0.1, "gateSync": 4, "sweepSync": 3,
            "spread": 0.66, "lfoWave": 5, "dry": 0.2, "master": 0.8,
            "delaySync": 3, "delayTime": 0.25, "delayFeedback": 0.3, "delayPan": 0.0
        });
        dev["bands"][0]["div"] = json!(3);
        dev["bands"][0]["shift"] = json!(1);
        dev["bands"][0]["send"] = json!(0.5);
        dev["bands"][2]["steps"] = json!(0x1234u16);
        p.json["instruments"][0]["fx"] = json!([dev]);
        let bpm = p.bpm();
        let chain = filter_chain(&p, 0);
        let stages = chain["stages"].as_array().expect("three stages");
        assert_eq!(stages.len(), 3);
        for (i, s) in stages.iter().enumerate() {
            assert_eq!(s["group"], 1);
            assert_eq!(s["bankLead"], i == 0);
            assert_eq!(s["wave"], 5);
            assert_eq!(s["gate"]["swing"], 0.1);
            assert!((s["ph"].as_f64().unwrap() - i as f64 * 0.66 / 3.0).abs() < 1e-9);
            assert!((s["rate"].as_f64().unwrap() - sync_hz(bpm, 3)).abs() < 1e-9);
        }
        assert_eq!(stages[0]["t"], 2);
        assert_eq!(stages[1]["t"], 1);
        assert_eq!(stages[2]["t"], 0);
        assert_eq!(stages[0]["fc"], 180.0);
        assert_eq!(stages[1]["fc"], 900.0);
        assert_eq!(stages[2]["fc"], 4200.0);
        assert_eq!(stages[0]["gate"]["steps"], 0xaaaa);
        assert_eq!(stages[2]["gate"]["steps"], 0x1234);
        assert_eq!(stages[0]["gate"]["shift"], 3);
        assert_eq!(stages[1]["gate"]["shift"], 2);
        assert!((stages[0]["gate"]["rate"].as_f64().unwrap() - sync_hz(bpm, 4) * 2.0).abs() < 1e-9);
        assert!((stages[1]["gate"]["rate"].as_f64().unwrap() - sync_hz(bpm, 4)).abs() < 1e-9);
        assert_eq!(stages[0]["outDry"], 0.2);
        assert_eq!(stages[1]["outDry"], 0.0);
        assert_eq!(stages[0]["outMaster"], 0.8);
        assert_eq!(stages[1]["outMaster"], 1.0);
        let delay = 0.5 * 60.0 / bpm;
        assert!((stages[0]["outDelayTime"].as_f64().unwrap() - delay).abs() < 1e-9);
        assert_eq!(stages[1]["outDelayTime"], 0.0);
        assert!(stages[0]["env"].is_object());
        assert!(stages[0]["gate"]["a"].is_number());
    }

    #[test]
    fn kijambiya_manual_hold_pattern_and_device_state_shape_the_chain() {
        let mut p = demo();
        let mut dev = json!({
            "kind": "kijambiya", "on": true, "active": true,
            "bands": [kijambiya_default_band(0), kijambiya_default_band(1), kijambiya_default_band(2)]
        });
        dev["bands"][1]["steps"] = json!(0x00ffu16);
        dev["manual"] = json!(2);
        p.json["instruments"][0]["fx"] = json!([dev.clone()]);
        let chain = filter_chain(&p, 0);
        assert_eq!(chain["stages"][0]["gate"]["steps"], 0xaaaa);
        assert_eq!(chain["stages"][1]["gate"]["steps"], 0xffff);
        assert_eq!(chain["stages"][2]["gate"]["steps"], 0xaaaa);

        // Pattern off: only the manually held band opens.
        dev["patternOn"] = json!(false);
        p.json["instruments"][0]["fx"] = json!([dev.clone()]);
        let chain = filter_chain(&p, 0);
        assert_eq!(chain["stages"][0]["gate"]["steps"], 0);
        assert_eq!(chain["stages"][1]["gate"]["steps"], 0xffff);
        assert_eq!(chain["stages"][2]["gate"]["steps"], 0);

        // Two live banks get different group ids; a bypassed device adds none.
        dev["manual"] = json!(0);
        p.json["instruments"][0]["fx"] = json!([
            dev.clone(),
            {"kind": "filtermangler", "on": true, "active": true, "cutoff": 500.0},
            dev.clone(),
            {"kind": "kijambiya", "on": false, "active": true, "bands": []},
            {"kind": "kijambiya", "on": true, "active": false, "bands": []}
        ]);
        let chain = filter_chain(&p, 0);
        let stages = chain["stages"].as_array().unwrap();
        assert_eq!(stages.len(), 7);
        assert_eq!(stages[0]["group"], 1);
        assert_eq!(stages[3]["group"], 0);
        assert_eq!(stages[4]["group"], 2);
        assert_eq!(stages[4]["bankLead"], true);
    }

    #[test]
    fn held_manual_gates_never_reach_a_saved_or_loaded_project() {
        let mut p = demo();
        let mut dev = json!({"kind": "kijambiya", "on": true, "active": true, "manual": 5});
        dev["bands"] = json!([kijambiya_default_band(0), kijambiya_default_band(1), kijambiya_default_band(2)]);
        p.json["instruments"][0]["fx"] = json!([dev]);
        assert_eq!(p.json["instruments"][0]["fx"][0]["manual"], 5);
        let reloaded = Project::from_json_str(&serde_json::to_string(&p.json).unwrap()).unwrap();
        assert_eq!(reloaded.json["instruments"][0]["fx"][0]["manual"], 0);
        let path = std::env::temp_dir().join(format!("daruma-manual-{}.drmi", std::process::id()));
        p.save(&path).unwrap();
        let saved: Value = serde_json::from_str(&std::fs::read_to_string(&path).unwrap()).unwrap();
        let _ = std::fs::remove_file(&path);
        assert_eq!(saved["instruments"][0]["fx"][0]["manual"], 0);
    }

    #[test]
    fn legacy_kijambiya_names_still_build_the_bank() {
        let mut p = demo();
        p.json["instruments"][0]["fx"] = json!([{
            "kind": "alligator", "on": true, "active": true,
            "bands": [kijambiya_default_band(0), kijambiya_default_band(1), kijambiya_default_band(2)]
        }]);
        let chain = filter_chain(&p, 0);
        assert_eq!(chain["stages"].as_array().unwrap().len(), 3);
    }
}

#[cfg(test)]
mod schedule_tests {
    use super::*;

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
                "order": [0]
            }),
        }
    }

    fn count(msgs: &[Value], t: &str) -> usize {
        msgs.iter().filter(|m| m["t"] == t).count()
    }

    /// The native schedule for the example song, checked against the output of
    /// the web `Sequencer` on the same file at 48 kHz: 28 order slots, 1792
    /// rows, 4648 events and 9 773 568 frames.
    #[test]
    fn techno_01_schedule_matches_the_web_sequencer() {
        let text = include_str!(concat!(
            env!("CARGO_MANIFEST_DIR"),
            "/../docs/Techno 01.drmi"
        ));
        let p = Project::from_json_str(text).unwrap();
        let (msgs, marks, total) = schedule_song(&p, 48_000.0, 0);
        assert_eq!(marks.len(), 1792);
        assert_eq!(total, 9_773_568);
        assert_eq!(count(&msgs, "on"), 2308);
        assert_eq!(count(&msgs, "vol"), 2028);
        assert_eq!(count(&msgs, "off"), 2024);
        assert_eq!(count(&msgs, "bend"), 0);
        assert_eq!(count(&msgs, "vib"), 0);
        assert_eq!(count(&msgs, "tfilt"), 0);
        let ev = msgs.iter().filter(|m| m.get("at").is_some()).count();
        assert_eq!(ev, 6360);
        // Setup: 8 instrument chains, 8 tracks with their voice counts, the
        // two audio lanes (18 and 19), and one tempo message with the song's
        // tempo because the file has no tempo lane.
        assert_eq!(count(&msgs, "chain"), 8);
        assert_eq!(count(&msgs, "trackvoices"), 8);
        assert_eq!(count(&msgs, "trk"), 10);
        assert!(msgs.iter().any(|m| m["t"] == "trk" && m["tr"] == 18));
        assert!(msgs.iter().any(|m| m["t"] == "trk" && m["tr"] == 19));
        let tempo: Vec<&Value> = msgs.iter().filter(|m| m["t"] == "tempo").collect();
        assert_eq!(tempo.len(), 1);
        assert_eq!(tempo[0]["bpm"], 132.0);
        assert!(tempo[0].get("at").is_none());

        // Row 0, track 0: vol column 56 sets 0.875, then the note on inst 5
        // carries the J drive step (0x13, 48) as a lowpass stage held wide
        // open at 20000 Hz with resonance 0 and drive 48/255.
        let ons: Vec<&Value> = msgs.iter().filter(|m| m["t"] == "on").collect();
        let first = ons[0];
        assert_eq!(first["at"], 0);
        assert_eq!(first["trk"], 0);
        assert_eq!(first["inst"], 5);
        assert_eq!(first["deg"], 36.0);
        assert!((first["vel"].as_f64().unwrap() - 0.875).abs() < 1e-9);
        assert_eq!(first["gate"], 1);
        assert!(first.get("cut").is_none());
        let stages = first["filt"]["stages"].as_array().unwrap();
        assert_eq!(stages.len(), 1);
        assert_eq!(stages[0]["t"], 0);
        assert_eq!(stages[0]["fc"], 20000.0);
        assert_eq!(stages[0]["res"], 0.0);
        assert!((stages[0]["drive"].as_f64().unwrap() - 48.0 / 255.0).abs() < 1e-9);
        assert!(first["filt"]["gate"].is_null());
        assert!(first["filt"]["duck"].is_null());
        assert!(first["sample"].is_null());
        assert_eq!(first["src"], 0);
        let first_vol = msgs
            .iter()
            .find(|m| m["t"] == "vol" && m["at"] == 0 && m["trk"] == 0)
            .unwrap();
        assert!((first_vol["v"].as_f64().unwrap() - 0.875).abs() < 1e-9);

        // Every note now has a gate token, and every untagged note gets an off
        // at the next attack. A len cell also gets an explicit off: the first
        // one is track 3's 3-tick note (3 * 909 frames at 132 BPM).
        let offs: Vec<&Value> = msgs.iter().filter(|m| m["t"] == "off").collect();
        assert_eq!(offs.len(), 2024);
        assert_eq!(offs.iter().filter(|m| m["gate"] == 0).count(), 0);
        assert_eq!(offs.iter().filter(|m| m["gate"] != 0).count(), 2024);
        let off1 = offs
            .iter()
            .find(|m| m["at"] == 1_409_859 && m["trk"] == 3 && m["inst"] == 0)
            .unwrap();
        let gate1 = off1["gate"].as_u64().unwrap();
        assert!(gate1 > 0);
        let gated: Vec<&&Value> = ons
            .iter()
            .filter(|m| {
                m["gate"] == gate1 && m["at"] == 1_407_132 && m["trk"] == 3
            })
            .collect();
        assert_eq!(gated.len(), 1);

        // A dup cell repeats its attack every 2 ticks with 60% level each
        // time: 0.65625, 0.39375, 0.23625 on track 1 (inst 6, degree 48).
        let run: Vec<&Value> = ons
            .iter()
            .filter(|m| {
                m["trk"] == 1
                    && m["inst"] == 6
                    && m["deg"] == 48.0
                    && m["at"].as_u64().unwrap() >= 1_418_000
                    && m["at"].as_u64().unwrap() <= 1_422_000
            })
            .copied()
            .collect();
        assert_eq!(run.len(), 3);
        assert_eq!(run[0]["at"], 1_418_040);
        assert_eq!(run[1]["at"], 1_419_858);
        assert_eq!(run[2]["at"], 1_421_676);
        assert!((run[0]["vel"].as_f64().unwrap() - 0.65625).abs() < 1e-9);
        assert!((run[1]["vel"].as_f64().unwrap() - 0.39375).abs() < 1e-9);
        assert!((run[2]["vel"].as_f64().unwrap() - 0.23625).abs() < 1e-9);

        // A chord cell with len: the three voices share gate 67, the previous
        // chord is released on the same frame, and one off ends all voices.
        let at = 2_825_172i64;
        let chord: Vec<&&Value> = ons
            .iter()
            .filter(|m| m["at"] == at && m["trk"] == 4)
            .collect();
        assert_eq!(chord.len(), 3);
        let degs: Vec<f64> = chord.iter().map(|m| m["deg"].as_f64().unwrap()).collect();
        assert_eq!(degs, vec![36.0, 39.0, 43.0]);
        let chord_gate = chord[0]["gate"].as_u64().unwrap();
        assert!(chord_gate > 0);
        assert!(chord
            .iter()
            .all(|m| m["gate"] == chord_gate && m["inst"] == 3));
        let end = offs.iter().find(|m| m["gate"] == chord_gate).unwrap();
        assert_eq!(end["at"], 2_827_899);
        assert_eq!(end["trk"], 4);
        assert_eq!(end["inst"], 3);
    }

    fn blank_cell() -> Value {
        json!({ "note": null, "inst": null, "vol": null, "fx": null })
    }

    #[test]
    fn schedule_follows_tempo_lane_swing_and_explicit_gates() {
        let mut p = demo();
        p.add_track("Second");
        let cell = blank_cell();
        let rows: Vec<Value> = (0..8).map(|_| json!([cell.clone(), cell.clone()])).collect();
        p.json["patterns"][0]["lines"] = json!(8);
        p.json["patterns"][0]["rows"] = Value::Array(rows);
        p.json["bpm"] = json!(120.0);
        p.json["speed"] = json!(4.0);
        p.json["swing"] = json!(0.3);
        p.json["tempoLane"] = json!([{"row": 0, "bpm": 100.0}, {"row": 4, "bpm": 150.0}]);
        p.json["tracks"][0]["swing"] = json!(0.0);
        // Row 0: a 3-tick gate at 100 BPM (tick 1200) ends at 3600.
        p.json["patterns"][0]["rows"][0][0] =
            json!({"note": 36, "inst": 0, "vol": 64, "fx": null, "len": 3});
        // Row 1 on track 1 swings: 0.3 * speed 4 * 0.5 = 0.6 tick (720 frames).
        p.json["patterns"][0]["rows"][1][1] = json!({"note": 50, "inst": 0, "vol": 64, "fx": null});
        // Row 3 on track 0 (no swing): a 6-tick gate crosses the tempo point.
        p.json["patterns"][0]["rows"][3][0] =
            json!({"note": 40, "inst": 0, "vol": 64, "fx": null, "len": 6});
        // Row 7: sustained to the pattern end; no off at the end.
        p.json["patterns"][0]["rows"][7][0] = json!({"note": 43, "inst": 0, "vol": 64, "fx": null});
        let (msgs, _, total) = schedule_song(&p, 48_000.0, 0);
        // Rows 0-3 at 100 BPM: 1200 * 4 = 4800 frames a row; rows 4-7 at
        // 150 BPM: 800 * 4 = 3200 frames a row; total 4 * 4800 + 4 * 3200.
        assert_eq!(total, 32_000);
        let tempo: Vec<&Value> = msgs
            .iter()
            .filter(|m| m["t"] == "tempo" && m.get("at").is_some())
            .collect();
        assert_eq!(tempo.len(), 2);
        assert_eq!(tempo[0]["at"], 0);
        assert_eq!(tempo[0]["bpm"], 100.0);
        assert_eq!(tempo[1]["at"], 19_200);
        assert_eq!(tempo[1]["bpm"], 150.0);
        let ons: Vec<&Value> = msgs.iter().filter(|m| m["t"] == "on").collect();
        let offs: Vec<&Value> = msgs.iter().filter(|m| m["t"] == "off").collect();
        assert_eq!(ons.len(), 4);
        assert_eq!(ons[0]["at"], 0);
        let g0 = ons[0]["gate"].as_u64().unwrap();
        assert_eq!(offs.iter().find(|m| m["gate"] == g0).unwrap()["at"], 3600);
        // Row 1 on track 1 swings: 4800 + round(0.6 tick * 1200) = 5520.
        assert_eq!(ons[1]["at"], 5520);
        // Row 3 (frame 14 400, no track swing) 6 ticks: 4 ticks at 100 BPM =
        // 4800 frames, then 2 ticks at 150 BPM = 2/4 * 0.066667 s = 1600 frames.
        assert_eq!(ons[2]["at"], 14_400);
        let g3 = ons[2]["gate"].as_u64().unwrap();
        assert_eq!(
            offs.iter().find(|m| m["gate"] == g3).unwrap()["at"],
            14_400 + 6400
        );
        // Row 7 starts at 19 200 + 3 * 3200 = 28 800 and is sustained.
        assert_eq!(ons[3]["at"], 28_800);
        assert!(!offs.iter().any(|m| m["gate"] == 0));
    }

    #[test]
    fn schedule_plays_clips_with_windows_fades_and_lane_mutes() {
        let mut p = demo();
        let cell = blank_cell();
        let rows: Vec<Value> = (0..4).map(|_| json!([cell.clone()])).collect();
        p.json["patterns"][0]["lines"] = json!(4);
        p.json["patterns"][0]["rows"] = Value::Array(rows);
        p.json["order"] = json!([0]);
        p.json["bpm"] = json!(120.0);
        p.json["speed"] = json!(4.0);
        // One second of silence at 48 kHz (192000 bytes = 64000 base64
        // groups), as the base64 the project stores.
        p.json["samples"] = json!({
            "smp": { "name": "S", "rate": 48000.0, "ch": 1, "d": "AAAA".repeat(64000) }
        });
        p.json["instruments"] = json!([
            { "name": "Bass", "wave": "saw", "attack": 0.004, "decay": 0.2, "sustain": 0.5, "release": 0.1, "cutoff": 900, "res": 0.3, "gain": 0.55, "pan": 0.5 },
            { "name": "Sampler", "wave": "sine", "attack": 0.002, "decay": 0.1, "sustain": 1.0, "release": 0.05, "cutoff": 20000, "res": 0.1, "gain": 1.0, "pan": 0.5, "source": "sample",
              "zones": [{ "sampleId": "smp", "lo": 0, "hi": 127, "root": 60, "mute": false, "gain": 0, "tune": 0, "velLo": 0, "velHi": 127, "start": 0, "end": 0, "loop": { "on": false, "start": 0, "end": 0 } }],
              "fx": [] }
        ]);
        p.json["audioTracks"] = json!([
            { "name": "Audio 1", "gain": 0.8, "mute": false, "punch": false, "punchIn": 0, "punchOut": 64 },
            { "name": "Audio 2", "gain": 0.6, "mute": true, "punch": false, "punchIn": 0, "punchOut": 64 }
        ]);
        p.json["clips"] = json!([
            // Lane 0: one-row fade in and out, one row offset, +300 cents, 1.5x stretch.
            { "sampleId": "smp", "row": 0, "rows": 4, "gain": 0.8, "track": 0, "fadeIn": 1, "fadeOut": 1, "offset": 1, "pitch": 300, "stretch": 1.5, "mode": "resample" },
            // Lane 1 is muted: the clip starts at level zero.
            { "sampleId": "smp", "row": 0, "rows": 2, "gain": 0.9, "track": 1 },
            // No lane: the original clip channel 17, from row 2.
            { "sampleId": "smp", "row": 2, "rows": 2, "gain": 0.6 }
        ]);
        let (msgs, _, total) = schedule_song(&p, 48_000.0, 0);
        // 120 BPM: 1000 frames a tick, 4000 frames a row, 4 rows.
        assert_eq!(total, 4 * 4000);
        let ons: Vec<&Value> = msgs.iter().filter(|m| m["t"] == "on").collect();
        let c0 = ons[0];
        assert_eq!(c0["trk"], 18);
        assert_eq!(c0["inst"], 1);
        assert_eq!(c0["deg"], 60.0);
        assert_eq!(c0["at"], 0);
        assert_eq!(c0["src"], 1);
        assert_eq!(c0["sample"]["loop"], false);
        // Fade in over one row: row 0 gain = 0.8 * 1/2.
        assert!((c0["vel"].as_f64().unwrap() - 0.4).abs() < 1e-9);
        let ratio = c0["sample"]["ratio"].as_f64().unwrap();
        assert!((ratio - 2f64.powf(300.0 / 1200.0) * 1.5).abs() < 1e-6);
        // One row of offset at 120 BPM: 4000 frames of a 48000-frame buffer.
        assert!((c0["sample"]["start"].as_f64().unwrap() - 4000.0 / 48000.0).abs() < 1e-6);
        assert_eq!(c0["sample"]["end"], 1.0);
        assert_eq!(c0["sample"]["psKey"], "clip:0");
        let gate0 = c0["gate"].as_u64().unwrap();
        // Clip gate tokens count one ahead of the note gates.
        assert_eq!(gate0, 2);
        // Row 1: the fade-in ends and the envelope reaches 0.8.
        let vols: Vec<&Value> = msgs.iter().filter(|m| m["t"] == "vol").collect();
        let v1 = vols
            .iter()
            .find(|m| m["at"] == 4000 && m["trk"] == 18)
            .expect("clip level row 1");
        assert!((v1["v"].as_f64().unwrap() - 0.8).abs() < 1e-9);
        // The muted lane 1 clip starts at zero on row 0 and stops at row 2;
        // lane 0 holds 0.8 and the clip on channel 17 starts at 0.6 on row 2.
        let c1 = ons.iter().find(|m| m["trk"] == 19).unwrap();
        assert_eq!(c1["at"], 0);
        assert_eq!(c1["vel"], 0.0);
        assert_eq!(c1["gate"], 3);
        let c2 = ons.iter().find(|m| m["trk"] == 17).unwrap();
        assert_eq!(c2["at"], 8000);
        assert_eq!(c2["vel"], 0.6);
        assert_eq!(c2["gate"], 4);
        // Row 3: the lane 0 fade-out halves its level.
        let v3 = vols
            .iter()
            .find(|m| m["at"] == 12000 && m["trk"] == 18)
            .expect("clip fade out");
        assert!((v3["v"].as_f64().unwrap() - 0.4).abs() < 1e-9);
        assert!(!vols.iter().any(|m| m["trk"] == 19));
        // The lane 0 clip's gate ends at row 4 = 16000 frames; the muted lane
        // stops at row 2; the song closes every clip channel at its last tick.
        let offs: Vec<&Value> = msgs.iter().filter(|m| m["t"] == "off").collect();
        assert!(offs
            .iter()
            .any(|m| m["at"] == 16000 && m["trk"] == 18 && m["gate"] == gate0));
        assert!(offs.iter().any(|m| m["at"] == 8000 && m["trk"] == 19 && m["gate"] == 3));
        assert!(offs.iter().any(|m| m["at"] == 16000 && m["trk"] == 17 && m["gate"] == 4));
        for tr in [17, 18, 19] {
            assert!(offs.iter().any(|m| m["at"] == 15_000 && m["trk"] == tr));
        }
    }

    #[test]
    fn schedule_fx_commands_emit_volumes_pitch_vibrato_and_step_filters() {
        let mut p = demo();
        let cell = blank_cell();
        let rows: Vec<Value> = (0..10).map(|_| json!([cell.clone()])).collect();
        p.json["patterns"][0]["lines"] = json!(10);
        p.json["patterns"][0]["rows"] = Value::Array(rows);
        p.json["order"] = json!([0]);
        p.json["bpm"] = json!(120.0);
        p.json["speed"] = json!(4.0);
        p.json["tracks"][0]["swing"] = json!(0.0);
        p.json["instruments"].as_array_mut().unwrap().push(json!({
            "name": "Second", "wave": "saw", "attack": 0.004, "decay": 0.2, "sustain": 0.5,
            "release": 0.1, "cutoff": 900, "res": 0.3, "gain": 0.55, "pan": 0.5
        }));
        let row = |r: usize| p.json["patterns"][0]["rows"][r][0].clone();
        let _ = row;
        p.json["patterns"][0]["rows"][0][0] =
            json!({"note": 48, "inst": 0, "vol": 64, "fx": {"cmd": 10, "val": 96}});
        p.json["patterns"][0]["rows"][1][0] = json!({"note": null, "inst": null, "vol": null, "fx": {"cmd": 5, "val": 0x28}});
        p.json["patterns"][0]["rows"][2][0] =
            json!({"note": 50, "inst": 0, "vol": null, "fx": {"cmd": 14, "val": 153}});
        p.json["patterns"][0]["rows"][3][0] = json!({"note": null, "inst": null, "vol": null, "fx": {"cmd": 1, "val": 8}});
        p.json["patterns"][0]["rows"][4][0] = json!({"note": null, "inst": null, "vol": null, "fx": {"cmd": 4, "val": 0x47}});
        p.json["patterns"][0]["rows"][6][0] = json!({"note": 52, "inst": 1, "vol": null, "fx": null});
        p.json["patterns"][0]["rows"][7][0] = json!({"note": null, "inst": null, "vol": null, "fx": {"cmd": 19, "val": 48}});
        p.json["patterns"][0]["rows"][8][0] = json!({"note": -1, "inst": null, "vol": null, "fx": null});
        p.json["patterns"][0]["rows"][9][0] = json!({"note": -2, "inst": null, "vol": null, "fx": null});
        let (msgs, _, total) = schedule_song(&p, 48_000.0, 0);
        // 120 BPM: 1000 frames a tick, 4000 frames a row, 10 rows.
        assert_eq!(total, 40_000);
        // Row 0: volume column 1.0, then A 96 = 150% shapes the note-on.
        let vol: Vec<&Value> = msgs.iter().filter(|m| m["t"] == "vol").collect();
        let at0: Vec<&&Value> = vol.iter().filter(|m| m["at"] == 0).collect();
        assert_eq!(at0.len(), 2);
        assert!((at0[0]["v"].as_f64().unwrap() - 1.0).abs() < 1e-9);
        assert!((at0[1]["v"].as_f64().unwrap() - 1.5).abs() < 1e-9);
        let ons: Vec<&Value> = msgs.iter().filter(|m| m["t"] == "on").collect();
        assert_eq!(ons.len(), 3);
        assert!((ons[0]["vel"].as_f64().unwrap() - 1.5).abs() < 1e-9);
        assert_eq!(ons[0]["at"], 0);
        // Row 1 (frame 4000): the volume slide (0x28 = down 8) folds the
        // level into the note (1.5 clamped to 1.0) and steps down 8/48 a
        // tick on ticks 1..3.
        for (i, want) in [(0, 0.875), (1, 0.75), (2, 0.625)] {
            let m = vol.iter().find(|m| m["at"] == 5000 + i as u64 * 1000).unwrap();
            assert!((m["v"].as_f64().unwrap() - want).abs() < 1e-9);
        }
        // Row 2 (frame 8000): E 153 detunes +25 cents; row 3 slides 8 cents
        // a tick on ticks 0..3 = 12000, 13000, 14000, 15000.
        let bends: Vec<&Value> = msgs.iter().filter(|m| m["t"] == "bend").collect();
        let at_row2 = bends.iter().find(|m| m["at"] == 8000).unwrap();
        assert_eq!(at_row2["cents"], 25.0);
        let want = [33.0, 41.0, 49.0, 57.0];
        for (i, cents) in want.iter().enumerate() {
            let m = bends
                .iter()
                .find(|m| m["at"] == 12_000 + i as u64 * 1000)
                .unwrap();
            assert!((m["cents"].as_f64().unwrap() - cents).abs() < 1e-9);
        }
        // Row 4 (frame 16000): vibrato speed 4 * 0.9 + 0.4 = 4.0, depth
        // 7 * 9 = 63, written each tick of the row; it stops at the next note
        // (row 6, with a bend back to 0 cents and vibrato depth 0).
        let vibs: Vec<&Value> = msgs.iter().filter(|m| m["t"] == "vib").collect();
        assert_eq!(vibs.len(), 5);
        for (i, at) in [16_000u64, 17_000, 18_000, 19_000].iter().enumerate() {
            let m = vibs.iter().find(|m| m["at"] == *at).unwrap();
            assert_eq!(m["speed"], 4.0);
            assert_eq!(m["depth"], 63.0);
            assert_eq!(vibs[i]["at"], *at);
        }
        let stop = vibs.iter().find(|m| m["at"] == 24_000).unwrap();
        assert_eq!(stop["speed"], 0.0);
        assert_eq!(stop["depth"], 0.0);
        assert!(bends.iter().any(|m| m["at"] == 24_000 && m["cents"] == 0.0));
        // Row 6 (frame 24000): new note on instrument 1; row 7 (frame 28000):
        // J drive on the held note sends a tfilt with its stage at the head.
        let on6 = ons.iter().find(|m| m["at"] == 24_000).unwrap();
        assert_eq!(on6["inst"], 1);
        let tfilt: Vec<&Value> = msgs.iter().filter(|m| m["t"] == "tfilt").collect();
        assert_eq!(tfilt.len(), 1);
        assert_eq!(tfilt[0]["at"], 28_000);
        assert_eq!(tfilt[0]["inst"], 1);
        assert_eq!(tfilt[0]["trk"], 0);
        let stages = tfilt[0]["filt"]["stages"].as_array().unwrap();
        assert_eq!(stages.len(), 1);
        assert_eq!(stages[0]["fc"], 20000.0);
        assert_eq!(stages[0]["res"], 0.0);
        assert!((stages[0]["drive"].as_f64().unwrap() - 48.0 / 255.0).abs() < 1e-9);
        assert!(tfilt[0]["filt"]["gate"].is_null());
        // Each untagged note is released at the next attack's frame with its
        // own token; note-off releases the sounding row-6 token, and note-cut
        // clears it so the final release carries gate 0.
        let offs: Vec<&Value> = msgs.iter().filter(|m| m["t"] == "off").collect();
        assert_eq!(offs.len(), 4);
        let tokens: Vec<u64> = ons.iter().map(|m| m["gate"].as_u64().unwrap()).collect();
        assert!(tokens.iter().all(|g| *g > 0));
        assert_eq!(offs[0]["at"], 8_000);
        assert_eq!(offs[0]["inst"], 0);
        assert_eq!(offs[0]["gate"], tokens[0]);
        assert_eq!(offs[1]["at"], 24_000);
        assert_eq!(offs[1]["inst"], 0);
        assert_eq!(offs[1]["gate"], tokens[1]);
        assert_eq!(offs[2]["at"], 32_000);
        assert_eq!(offs[2]["inst"], 1);
        assert_eq!(offs[2]["gate"], tokens[2]);
        assert_eq!(offs[3]["at"], 36_000);
        assert_eq!(offs[3]["inst"], 1);
        assert_eq!(offs[3]["gate"], 0);
    }

    #[test]
    fn schedule_f_speed_and_tempo_keep_row_lengths() {
        let mut p = demo();
        let cell = blank_cell();
        let rows: Vec<Value> = (0..8).map(|_| json!([cell.clone()])).collect();
        p.json["patterns"][0]["lines"] = json!(8);
        p.json["patterns"][0]["rows"] = Value::Array(rows);
        p.json["order"] = json!([0]);
        p.json["bpm"] = json!(120.0);
        p.json["speed"] = json!(4.0);
        p.json["tracks"][0]["swing"] = json!(0.0);
        p.json["patterns"][0]["rows"][0][0] =
            json!({"note": 48, "inst": 0, "vol": 64, "fx": null});
        // Row 1: F 05 sets speed 5 at the row's own tick 0, so that row and
        // the next ones run 5 ticks.
        p.json["patterns"][0]["rows"][1][0] =
            json!({"note": null, "inst": null, "vol": null, "fx": {"cmd": 15, "val": 5}});
        // Row 2: a 4-tick gate, plus F 5A = tempo 90 from row 3 on.
        p.json["patterns"][0]["rows"][2][0] =
            json!({"note": 50, "inst": 0, "vol": null, "len": 4, "fx": {"cmd": 15, "val": 90}});
        p.json["patterns"][0]["rows"][3][0] =
            json!({"note": 52, "inst": 0, "vol": 64, "fx": null});
        p.json["patterns"][0]["rows"][4][0] =
            json!({"note": 55, "inst": 0, "vol": 64, "fx": null});
        let (msgs, marks, total) = schedule_song(&p, 48_000.0, 0);
        // Row 0: 4 ticks at 120 BPM = 4000. Rows 1 and 2: 5 ticks * 1000 =
        // 5000 each; row 2's tempo command does not change its own ticks.
        // Rows 3-7: tick = round(2.5 / 90 * 48000) = 1333, 5 ticks = 6665 a row.
        assert_eq!(total, 4000 + 5000 + 5000 + 5 * 6665);
        let frames: Vec<u64> = marks.iter().map(|m| m.frame).collect();
        assert_eq!(
            frames,
            vec![0, 4000, 9000, 14000, 20665, 27330, 33995, 40660]
        );
        let ons: Vec<&Value> = msgs.iter().filter(|m| m["t"] == "on").collect();
        assert_eq!(ons.len(), 4);
        assert_eq!(ons[0]["at"], 0);
        assert_eq!(ons[1]["at"], 9000);
        let gate2 = ons[1]["gate"].as_u64().unwrap();
        assert!(gate2 > 0);
        // Row 2's note is 4 ticks at the row's own 120 BPM: 9000 + 4000.
        let offs: Vec<&Value> = msgs.iter().filter(|m| m["t"] == "off").collect();
        assert_eq!(
            offs.iter().find(|m| m["gate"] == gate2).unwrap()["at"],
            13_000
        );
        assert_eq!(ons[2]["at"], 14_000);
        assert_eq!(ons[3]["at"], 20_665);
        // One tempo event on row 3, the first row that hears 90 BPM.
        let tempo: Vec<&Value> = msgs
            .iter()
            .filter(|m| m["t"] == "tempo" && m.get("at").is_some())
            .collect();
        assert_eq!(tempo.len(), 1);
        assert_eq!(tempo[0]["at"], 14_000);
        assert_eq!(tempo[0]["bpm"], 90.0);
    }

    #[test]
    fn schedule_jump_break_and_track_routes_follow_the_order() {
        let mut p = demo();
        p.add_instrument("Second");
        // Explicitly route the new lane to instrument 1 to test the override.
        p.json["tracks"][1]["inst"] = json!(1);
        let mk = || -> Value {
            json!({
                "name": "P", "lines": 4,
                "rows": (0..4).map(|_| json!([blank_cell(), blank_cell()])).collect::<Vec<_>>()
            })
        };
        let mut p0 = mk();
        p0["rows"][0][0] = json!({"note": 48, "inst": 0, "vol": 64, "fx": null});
        p0["rows"][1][1] = json!({"note": 43, "inst": 0, "vol": 64, "fx": null});
        // A cell naming an instrument the song does not have plays the first.
        p0["rows"][2][0] = json!({"note": 45, "inst": 7, "vol": 64, "fx": null});
        p0["rows"][3][0] = json!({"note": null, "inst": null, "vol": null, "fx": {"cmd": 12, "val": 1}});
        let mut p1 = mk();
        p1["rows"][1][0] = json!({"note": 50, "inst": 0, "vol": 64, "fx": null});
        p1["rows"][3][0] = json!({"note": null, "inst": null, "vol": null, "fx": {"cmd": 11, "val": 3}});
        let mut p2 = mk();
        p2["rows"][0][0] = json!({"note": 55, "inst": 0, "vol": 64, "fx": null});
        let mut p3 = mk();
        p3["rows"][0][0] = json!({"note": 60, "inst": 0, "vol": 64, "fx": null});
        p3["rows"][2][0] = json!({"note": 62, "inst": 0, "vol": 64, "fx": null});
        p.json["patterns"] = json!([p0, p1, p2, p3]);
        p.json["order"] = json!([0, 1, 2, 3]);
        p.json["bpm"] = json!(120.0);
        p.json["speed"] = json!(4.0);
        p.json["tracks"][0]["swing"] = json!(0.0);
        p.json["tracks"][1]["swing"] = json!(0.0);
        let (msgs, marks, total) = schedule_song(&p, 48_000.0, 0);
        let flow: Vec<(usize, usize)> = marks.iter().map(|m| (m.order, m.row)).collect();
        // Slot 0 rows 0..3, break to row 1 of slot 1, jump to slot 3; slot 2
        // is skipped.
        assert_eq!(
            flow,
            vec![
                (0, 0), (0, 1), (0, 2), (0, 3),
                (1, 1), (1, 2), (1, 3),
                (3, 0), (3, 1), (3, 2), (3, 3),
            ]
        );
        assert_eq!(total, 11 * 4000);
        let ons: Vec<&Value> = msgs.iter().filter(|m| m["t"] == "on").collect();
        let ats: Vec<u64> = ons.iter().map(|m| m["at"].as_u64().unwrap()).collect();
        assert_eq!(ats, vec![0, 4000, 8000, 16_000, 28_000, 36_000]);
        // Track 1 routes its notes to instrument 1 over the cell's choice.
        assert_eq!(ons[1]["inst"], 1);
        assert_eq!(ons[1]["deg"], 43.0);
        // The out-of-range cell instrument falls back to instrument 0.
        assert_eq!(ons[2]["inst"], 0);
        assert_eq!(ons[2]["deg"], 45.0);
        assert_eq!(ons[3]["deg"], 50.0);
        assert_eq!(ons[4]["deg"], 60.0);
        assert_eq!(ons[5]["deg"], 62.0);
    }

    #[test]
    fn schedule_fade_arpeggio_and_window_bytes_shape_held_voices() {
        let mut p = demo();
        let cell = blank_cell();
        let rows: Vec<Value> = (0..6).map(|_| json!([cell.clone()])).collect();
        p.json["patterns"][0]["lines"] = json!(6);
        p.json["patterns"][0]["rows"] = Value::Array(rows);
        p.json["order"] = json!([0]);
        p.json["bpm"] = json!(120.0);
        p.json["speed"] = json!(4.0);
        p.json["tracks"][0]["swing"] = json!(0.0);
        p.json["samples"] = json!({
            "smp": { "name": "S", "rate": 48000.0, "ch": 1, "d": "AAAA".repeat(64000) }
        });
        p.json["instruments"].as_array_mut().unwrap().push(json!({
            "name": "Sampler", "wave": "sine", "attack": 0.002, "decay": 0.1, "sustain": 1.0,
            "release": 0.05, "cutoff": 20000, "res": 0.1, "gain": 1.0, "pan": 0.5, "source": "sample",
            "zones": [{ "sampleId": "smp", "lo": 0, "hi": 127, "root": 60, "mute": false, "gain": 0,
                "tune": 0, "velLo": 0, "velHi": 127, "start": 0, "end": 0,
                "loop": { "on": false, "start": 0, "end": 0 } }],
            "fx": []
        }));
        // Row 0: arpeggio 0x47 on the note's own row (third, then fifth).
        p.json["patterns"][0]["rows"][0][0] =
            json!({"note": 48, "inst": 0, "vol": 64, "fx": {"cmd": 0, "val": 0x47}});
        // Row 1: a 4-tick fade out: 0.75, 0.5, 0.25, 0.
        p.json["patterns"][0]["rows"][1][0] =
            json!({"note": null, "inst": null, "vol": null, "fx": {"cmd": 0x15, "val": 4}});
        // Row 2: a sample note on instrument 1; rows 3-5 move its window.
        p.json["patterns"][0]["rows"][2][0] = json!({"note": 50, "inst": 1, "vol": null, "fx": null});
        p.json["patterns"][0]["rows"][3][0] = json!({"note": null, "inst": null, "vol": null, "fx": {"cmd": 9, "val": 128}});
        p.json["patterns"][0]["rows"][4][0] = json!({"note": null, "inst": null, "vol": null, "fx": {"cmd": 7, "val": 200}});
        p.json["patterns"][0]["rows"][5][0] = json!({"note": null, "inst": null, "vol": null, "fx": {"cmd": 13, "val": 60}});
        let (msgs, _, total) = schedule_song(&p, 48_000.0, 0);
        assert_eq!(total, 6 * 4000);
        let bends: Vec<&Value> = msgs.iter().filter(|m| m["t"] == "bend").collect();
        let cents: Vec<f64> = bends.iter().map(|m| m["cents"].as_f64().unwrap()).collect();
        assert_eq!(cents.len(), 4);
        for (i, want) in [0.0, 400.0, 700.0, 0.0].iter().enumerate() {
            assert!((cents[i] - want).abs() < 1e-6);
            assert_eq!(bends[i]["at"], i as u64 * 1000);
        }
        let vol: Vec<&Value> = msgs.iter().filter(|m| m["t"] == "vol").collect();
        for (i, want) in [0.75, 0.5, 0.25, 0.0].iter().enumerate() {
            let m = vol
                .iter()
                .find(|m| m["at"] == 4000 + i as u64 * 1000)
                .unwrap();
            assert!((m["v"].as_f64().unwrap() - want).abs() < 1e-9);
        }
        let ons: Vec<&Value> = msgs.iter().filter(|m| m["t"] == "on").collect();
        let sample_on = ons.iter().find(|m| m["at"] == 8000).unwrap();
        assert_eq!(sample_on["inst"], 1);
        assert_eq!(sample_on["src"], 1);
        assert_eq!(sample_on["sample"]["id"], "smp");
        assert_eq!(sample_on["sample"]["start"], 0.0);
        assert_eq!(sample_on["sample"]["end"], 1.0);
        let wins: Vec<&Value> = msgs.iter().filter(|m| m["t"] == "win").collect();
        assert_eq!(wins.len(), 3);
        let w0 = wins.iter().find(|m| m["at"] == 12_000).unwrap();
        assert_eq!(w0["inst"], 1);
        assert!((w0["start"].as_f64().unwrap() - 128.0 / 255.0).abs() < 1e-9);
        assert_eq!(w0["end"], 1.0);
        let w1 = wins.iter().find(|m| m["at"] == 16_000).unwrap();
        assert!((w1["end"].as_f64().unwrap() - 200.0 / 255.0).abs() < 1e-9);
        let w2 = wins.iter().find(|m| m["at"] == 20_000).unwrap();
        assert!((w2["loopEnd"].as_f64().unwrap() - 60.0 / 255.0).abs() < 1e-9);
        assert_eq!(w2["loop"], false);
    }

    #[test]
    fn editor_instrument_follows_track_route_cell_and_first_note() {
        let mut p = demo();
        p.json["instruments"] = json!([
            { "name": "Bass", "wave": "saw" },
            { "name": "Lead", "wave": "sine" },
            { "name": "Pad", "wave": "tri" }
        ]);
        p.json["tracks"] = json!([
            { "name": "0", "inst": 2 },
            { "name": "1" },
            { "name": "2" }
        ]);
        p.json["patterns"] = json!([{ "name": "P", "lines": 2, "rows": [
            [
                { "note": 36, "inst": 0, "vol": 48, "fx": null },
                { "note": 36, "inst": 1, "vol": 48, "fx": null },
                { "note": null, "inst": null, "vol": null, "fx": null }
            ],
            [
                { "note": null, "inst": null, "vol": null, "fx": null },
                { "note": null, "inst": null, "vol": null, "fx": null },
                { "note": null, "inst": null, "vol": null, "fx": null }
            ]
        ] }]);
        // A track route wins over the cell.
        assert_eq!(p.edit_instrument_for_track(0, 0, 0), Some(2));
        // Then the cell under the cursor.
        assert_eq!(p.edit_instrument_for_track(0, 0, 1), Some(1));
        // Then the first instrument written on the track.
        p.json["patterns"][0]["rows"][0][2]["inst"] = json!(1);
        assert_eq!(p.edit_instrument_for_track(0, 1, 2), Some(1));
        // Out-of-range numbers are skipped, not clamped.
        p.json["patterns"][0]["rows"][0][2]["inst"] = json!(9);
        p.json["patterns"][0]["rows"][0][1]["inst"] = json!(8);
        assert_eq!(p.edit_instrument_for_track(0, 1, 2), None);
        assert_eq!(p.edit_instrument_for_track(0, 0, 1), None);
        p.json["tracks"][0]["inst"] = json!(7);
        assert_eq!(p.edit_instrument_for_track(0, 0, 0), Some(0));
    }

    #[test]
    fn sampler_files_and_preview_follow_the_chosen_zone() {
        let mut p = demo();
        p.json["instruments"][0]["source"] = json!("sample");
        p.json["samples"] = json!({
            "s1": { "name": "Loop", "rate": 48000.0, "ch": 1, "d": crate::sampler::b64_encode(&[0u8; 32]) }
        });
        p.json["instruments"][0]["zones"] = json!([
            { "sampleId": "s1", "lo": 0, "hi": 60, "root": 36, "mute": true, "gain": 0.0, "tune": 0.0,
              "velLo": 0, "velHi": 127, "start": 0, "end": 0, "loop": {"on": false, "start": 0, "end": 0} },
            { "sampleId": "s1", "lo": 0, "hi": 60, "root": 24, "mute": false, "gain": 0.0, "tune": 0.0,
              "velLo": 0, "velHi": 127, "start": 0, "end": 0, "loop": {"on": false, "start": 0, "end": 0} }
        ]);
        // Preview plays the chosen zone even when it is muted.
        let msg = p.zone_audition_message(0, 0, 0.85).unwrap();
        assert_eq!(msg["t"], "on");
        assert_eq!(msg["sample"]["id"], "s1");
        assert_eq!(msg["deg"], 36.0);
        assert_eq!(msg["sample"]["psKey"], "zone:0");
        assert!(p.zone_audition_message(0, 2, 0.85).is_none());
        // Trimming moves the windows of every zone on that sample.
        p.json["instruments"][0]["zones"][1]["start"] = json!(4);
        p.json["instruments"][0]["zones"][1]["end"] = json!(8);
        p.json["instruments"][0]["zones"][1]["loop"] = json!({"on": true, "start": 4, "end": 8});
        let old = p.trim_sample_zones("s1", 8, 2, 6);
        assert_eq!(old.len(), 2);
        assert_eq!((old[0].0, old[0].1), (0, 0));
        assert_eq!((old[1].0, old[1].1), (0, 1));
        assert_eq!(old[1].2["start"], 4);
        assert_eq!(old[1].2["loop"]["end"], 8);
        assert_eq!(p.json["instruments"][0]["zones"][1]["start"], 2);
        assert_eq!(p.json["instruments"][0]["zones"][1]["end"], 0);
        assert_eq!(p.json["instruments"][0]["zones"][1]["loop"]["start"], 2);
        assert_eq!(p.json["instruments"][0]["zones"][1]["loop"]["end"], 0);
        // A new sample gets a fresh id and a host message.
        let audio = crate::sampler::SampleAudio {
            name: "Kick".into(), rate: 48000.0, ch: 1, data: vec![0.5; 16],
        };
        let id = p.add_sample("Kick", &audio);
        let msg = p.sample_message(&id).unwrap();
        assert_eq!(msg["t"], "smp");
        assert_eq!(msg["id"], id);
        assert_eq!(p.sample_name(&id), "Kick");
    }

    #[test]
    fn fx_cells_match_the_web_step_effects() {
        let mut p = demo();
        assert!(p.set_cell_fx(0, 1, 0, Some((16, 64))));
        assert_eq!(p.cell_fx_pair(0, 1, 0), Some((16, 64)));
        assert_eq!(
            p.json["patterns"][0]["rows"][1][0]["fx"],
            json!({"cmd": 16, "val": 64})
        );
        assert_eq!(crate::model::fx_text(16, 0x40), "G40");
        assert_eq!(crate::model::fx_text(10, 0x80), "A80");
        assert_eq!(crate::model::fx_text(15, 0xff), "FFF");
        assert_eq!(crate::model::fx_text(31, 0), "V00");
        assert_eq!(crate::model::fx_text(20, 1), "K01");
        assert_eq!(crate::model::fx_name(16), "Low-pass");
        assert_eq!(crate::model::fx_name(0x15), "Fade out");
        assert!(crate::model::fx_name(3).contains("Glide"));
        assert!(crate::model::fx_name(3).contains("not in native playback"));
        assert_eq!(crate::model::fx_name(20), "FX K");
        // Ranges are clamped when written and when read.
        assert!(p.set_cell_fx(0, 1, 0, Some((99, 300))));
        assert_eq!(
            p.json["patterns"][0]["rows"][1][0]["fx"],
            json!({"cmd": 31, "val": 255})
        );
        assert_eq!(p.cell_fx_pair(0, 1, 0), Some((31, 255)));
        // A new note keeps the cell's effect.
        assert!(p.set_note(0, 1, 0, 48.0, 0));
        assert_eq!(p.cell_fx_pair(0, 1, 0), Some((31, 255)));
        // Clearing the FX field leaves the note alone; clearing the lane
        // removes an FX-only row too.
        assert!(p.set_cell_fx(0, 1, 0, None));
        assert!(p.cell_fx_pair(0, 1, 0).is_none());
        assert_eq!(p.cell_note(0, 1, 0), Some(48.0));
        assert!(p.set_cell_fx(0, 1, 0, Some((10, 64))));
        p.json["patterns"][0]["rows"][1][0]["note"] = Value::Null;
        p.json["patterns"][0]["rows"][1][0]["inst"] = Value::Null;
        p.json["patterns"][0]["rows"][1][0]["vol"] = Value::Null;
        assert!(p.clear_track(0, 0));
        assert!(p.cell_fx_pair(0, 1, 0).is_none());
    }

    #[test]
    fn keyboard_row_edits_shift_all_tracks_and_duplicate_cells() {
        let cell = |note: f64| json!({ "note": note, "inst": 0, "vol": 48, "fx": null });
        let row = |a: Value, b: Value| json!([a, b]);
        let rows = || {
            json!([
                row(cell(36.0), cell(48.0)),
                row(cell(37.0), blank_cell()),
                row(cell(38.0), blank_cell()),
                row(cell(39.0), cell(50.0)),
            ])
        };
        let setup = |p: &mut Project| {
            p.add_track("Second");
            p.json["patterns"][0] = json!({ "name": "P0", "lines": 4, "rows": rows() });
        };

        let mut p = demo();
        setup(&mut p);
        // Inserting at the cursor pushes that track down; the last row falls off.
        assert!(p.insert_row(0, 1, Some(0)));
        assert_eq!(p.cell_note(0, 0, 0), Some(36.0));
        assert_eq!(p.cell_note(0, 1, 0), None);
        assert_eq!(p.cell_note(0, 2, 0), Some(37.0));
        assert_eq!(p.cell_note(0, 3, 0), Some(38.0));
        // The other track keeps its column.
        assert_eq!(p.cell_note(0, 0, 1), Some(48.0));
        assert_eq!(p.cell_note(0, 3, 1), Some(50.0));
        // Deleting the cursor row pulls the rows below up.
        assert!(p.delete_row(0, 1, Some(0)));
        assert_eq!(p.cell_note(0, 1, 0), Some(37.0));
        assert_eq!(p.cell_note(0, 2, 0), Some(38.0));
        assert_eq!(p.cell_note(0, 3, 0), None);
        assert_eq!(p.cell_note(0, 3, 1), Some(50.0));
        // An empty tail is a no-op, so no undo snapshot is created for it.
        assert!(!p.row_edit_changes(0, 3, Some(0)));
        assert!(!p.delete_row(0, 3, Some(0)));

        let mut q = demo();
        setup(&mut q);
        assert!(q.insert_row(0, 1, None));
        assert_eq!(q.cell_note(0, 1, 0), None);
        assert_eq!(q.cell_note(0, 1, 1), None);
        assert_eq!(q.cell_note(0, 2, 0), Some(37.0));
        assert_eq!(q.cell_note(0, 2, 1), None);
        assert_eq!(q.cell_note(0, 3, 1), None);
        assert!(q.delete_row(0, 1, None));
        assert_eq!(q.cell_note(0, 1, 0), Some(37.0));
        assert_eq!(q.cell_note(0, 2, 0), Some(38.0));
        assert_eq!(q.cell_note(0, 3, 0), None);

        let mut d = demo();
        setup(&mut d);
        assert_eq!(d.duplicate_cell(0, 0, 0, 2), Some(2));
        assert_eq!(d.cell_note(0, 2, 0), Some(36.0));
        assert_eq!(d.cell_inst(0, 2, 0), Some(0));
        assert_eq!(d.cell_vol(0, 2, 0), Some(48));
        assert_eq!(d.duplicate_cell(0, 1, 0, 1), Some(2));
        assert_eq!(d.cell_note(0, 2, 0), Some(37.0));
        assert_eq!(d.duplicate_cell(0, 3, 0, 1), None);
        assert_eq!(d.duplicate_cell(0, 1, 1, 1), None);
        // A cell with only gate/timing data still counts as content.
        d.json["patterns"][0]["rows"][0][0] = json!({ "note": null, "inst": null, "vol": null, "fx": null, "len": 12 });
        assert!(d.cell_has_content_at(0, 0, 0));
        assert_eq!(d.duplicate_cell(0, 0, 0, 1), Some(1));
        assert_eq!(
            d.json["patterns"][0]["rows"][1][0]["len"].as_f64(),
            Some(12.0)
        );
        assert!(!d.cell_has_content_at(0, 2, 1));
    }

    #[test]
    fn block_edits_copy_paste_clip_and_clear_whole_cells() {
        let cell = |note: f64| json!({ "note": note, "inst": 0, "vol": 48, "fx": null });
        let rows = || {
            json!([
                [
                    json!({ "note": 36.0, "inst": 0, "vol": 48, "fx": { "cmd": 16, "val": 64 } }),
                    blank_cell()
                ],
                [
                    json!({ "note": null, "inst": null, "vol": null, "fx": null, "len": 12 }),
                    json!({ "note": 48.0, "chord": [52.0, 55.0], "inst": 2, "vol": 40, "fx": null })
                ],
                [cell(38.0), blank_cell()],
                [blank_cell(), cell(50.0)]
            ])
        };
        let mut p = demo();
        p.add_track("Second");
        p.json["patterns"][0] = json!({ "name": "P0", "lines": 4, "rows": rows() });

        // Copy is a deep clone of the rectangle, timing and chord included.
        let block = p.block_cells(0, 0, 1, 0, 1).expect("block");
        assert_eq!(block.len(), 2);
        assert_eq!(block[0].len(), 2);
        assert_eq!(block[0][0]["fx"]["cmd"], 16);
        assert_eq!(block[1][0]["len"], 12);
        assert_eq!(block[1][1]["chord"], json!([52.0, 55.0]));
        assert!(p.block_has_content(0, 0, 1, 0, 1));
        assert!(!p.block_has_content(0, 2, 2, 1, 1));
        // Bounds outside the pattern or reversed give nothing.
        assert!(p.block_cells(0, 0, 1, 0, 2).is_none());
        assert!(p.block_cells(0, 2, 1, 0, 0).is_none());
        assert!(!p.block_has_content(0, 0, 4, 0, 0));
        assert_eq!(p.paste_block(0, 4, 0, &block), (0, 0));

        // Paste at the last row and last track clips to what fits.
        assert_eq!(p.paste_block(0, 3, 1, &block), (1, 1));
        assert_eq!(p.cell_note(0, 3, 1), Some(36.0));
        assert_eq!(p.cell_fx_pair(0, 3, 1), Some((16, 64)));
        // Paste overwrites the whole destination cell, dropping old fields.
        assert_eq!(p.paste_block(0, 0, 0, &[vec![cell(60.0)]]), (1, 1));
        assert_eq!(p.cell_note(0, 0, 0), Some(60.0));
        assert!(p.cell_fx_pair(0, 0, 0).is_none());

        // Clear blanks each cell in the rectangle and counts the ones that held data.
        let mut c = demo();
        c.add_track("Second");
        c.json["patterns"][0] = json!({ "name": "P0", "lines": 4, "rows": rows() });
        assert_eq!(c.clear_block(0, 0, 1, 0, 1), 3);
        assert_eq!(c.cell_note(0, 0, 0), None);
        assert_eq!(c.cell_fx_pair(0, 0, 0), None);
        assert!(!c.cell_has_timing(0, 1, 0));
        assert_eq!(c.cell_note(0, 2, 0), Some(38.0));
        assert_eq!(c.clear_block(0, 0, 1, 0, 1), 0);
    }

    #[test]
    fn block_transpose_moves_chords_and_clamps_to_the_tuning_range() {
        let mut p = demo();
        p.add_track("Second");
        p.json["patterns"][0] = json!({
            "name": "P0",
            "lines": 5,
            "rows": [
                [
                    { "note": 143.0, "chord": [140.0, 144.0], "inst": 2, "vol": 48, "fx": { "cmd": 16, "val": 64 } },
                    blank_cell()
                ],
                [
                    { "note": 1.0, "inst": 0, "vol": null, "fx": null },
                    { "note": 143.0, "inst": 0, "vol": null, "fx": null }
                ],
                [
                    { "note": -2.0, "inst": 0, "vol": null, "fx": null },
                    { "note": -1.0, "inst": 0, "vol": null, "fx": null }
                ],
                [
                    { "note": 36.0, "inst": 0, "vol": null, "fx": null },
                    blank_cell()
                ],
                [
                    { "note": 60.0, "inst": 0, "vol": null, "fx": null },
                    blank_cell()
                ]
            ]
        });
        // Rows 0..=2 on both tracks; rows 3 and 4 stay outside.
        assert_eq!(p.block_transpose(0, 0, 2, 0, 1, 1.0), 4);
        assert_eq!(p.cell_note(0, 0, 0), Some(144.0));
        assert_eq!(
            p.cell_value(0, 0, 0).unwrap()["chord"],
            json!([141.0, 144.0])
        );
        assert_eq!(p.cell_inst(0, 0, 0), Some(2));
        assert_eq!(p.cell_vol(0, 0, 0), Some(48));
        assert_eq!(p.cell_fx_pair(0, 0, 0), Some((16, 64)));
        assert_eq!(p.cell_note(0, 1, 0), Some(2.0));
        assert_eq!(p.cell_note(0, 1, 1), Some(144.0));
        // Cut and note-off sentinels never move.
        assert_eq!(p.cell_note(0, 2, 0), Some(-2.0));
        assert_eq!(p.cell_note(0, 2, 1), Some(-1.0));
        assert_eq!(p.cell_note(0, 3, 0), Some(36.0));
        assert_eq!(p.cell_note(0, 4, 0), Some(60.0));

        // Chords clamp at the top too: only the root moves at 143 -> 144.
        p.json["patterns"][0]["rows"][4][1] =
            json!({ "note": 143.0, "chord": [144.0], "inst": 0, "vol": null, "fx": null });
        assert_eq!(p.block_transpose(0, 4, 4, 1, 1, 5.0), 1);
        assert_eq!(p.cell_note(0, 4, 1), Some(144.0));
        assert_eq!(p.cell_value(0, 4, 1).unwrap()["chord"], json!([144.0]));

        // Clamps at the bottom; cut cells and zero deltas move nothing.
        assert_eq!(p.block_transpose(0, 3, 3, 0, 0, -100.0), 1);
        assert_eq!(p.cell_note(0, 3, 0), Some(0.0));
        assert_eq!(p.block_transpose(0, 3, 3, 0, 0, -1.0), 0);
        assert_eq!(p.block_transpose(0, 2, 2, 0, 0, -5.0), 0);
        assert_eq!(p.cell_note(0, 2, 0), Some(-2.0));
        assert_eq!(p.block_transpose(0, 1, 1, 0, 0, 0.0), 0);
        assert_eq!(p.cell_note(0, 1, 0), Some(2.0));
        assert_eq!(p.block_transpose(0, 1, 1, 0, 0, f64::NAN), 0);
        assert_eq!(p.block_transpose(0, 0, 9, 0, 0, 1.0), 0);
    }

    #[test]
    fn block_invert_mirrors_around_one_axis_for_the_whole_block() {
        let mut p = demo();
        p.add_track("Second");
        p.json["patterns"][0] = json!({
            "name": "P0",
            "lines": 4,
            "rows": [
                [
                    { "note": 10.0, "chord": [20.0], "inst": 0, "vol": 48, "fx": null },
                    { "note": 30.0, "inst": 0, "vol": null, "fx": null }
                ],
                [
                    { "note": 20.0, "inst": 0, "vol": null, "fx": null },
                    { "note": 40.0, "inst": 0, "vol": 56, "fx": { "cmd": 16, "val": 4 } }
                ],
                [
                    { "note": 36.0, "inst": 0, "vol": null, "fx": null },
                    blank_cell()
                ],
                [ blank_cell(), blank_cell() ]
            ]
        });
        // Rows 0..=1 across both tracks: lo 10, hi 40, axis 50.
        assert_eq!(p.block_invert(0, 0, 1, 0, 1), 5);
        assert_eq!(p.cell_note(0, 0, 0), Some(40.0));
        assert_eq!(p.cell_value(0, 0, 0).unwrap()["chord"], json!([30.0]));
        assert_eq!(p.cell_vol(0, 0, 0), Some(48));
        assert_eq!(p.cell_note(0, 0, 1), Some(20.0));
        assert_eq!(p.cell_note(0, 1, 0), Some(30.0));
        assert_eq!(p.cell_note(0, 1, 1), Some(10.0));
        assert_eq!(p.cell_vol(0, 1, 1), Some(56));
        assert_eq!(p.cell_fx_pair(0, 1, 1), Some((16, 4)));
        assert_eq!(p.cell_note(0, 2, 0), Some(36.0));

        // One pitch has no axis; an empty block has nothing to mirror.
        assert_eq!(p.block_invert(0, 2, 2, 0, 0), 0);
        assert_eq!(p.cell_note(0, 2, 0), Some(36.0));
        assert_eq!(p.block_invert(0, 3, 3, 0, 1), 0);
        // A chord on the same pitch as its root still has only one pitch.
        let mut c = demo();
        c.json["patterns"][0]["rows"][0][0] =
            json!({ "note": 12.0, "chord": [12.0], "inst": 0, "vol": null, "fx": null });
        c.json["patterns"][0]["rows"][1][0] =
            json!({ "note": 12.0, "inst": 0, "vol": null, "fx": null });
        assert_eq!(c.block_invert(0, 0, 1, 0, 0), 0);
        assert_eq!(c.cell_note(0, 0, 0), Some(12.0));
        // A chord on a cell with no root note does not add a pitch to the axis.
        let mut d = demo();
        d.json["patterns"][0]["rows"][0][0] =
            json!({ "note": 10.0, "inst": 0, "vol": null, "fx": null });
        d.json["patterns"][0]["rows"][1][0] =
            json!({ "note": null, "chord": [100.0], "inst": 0, "vol": null, "fx": null });
        assert_eq!(d.block_invert(0, 0, 1, 0, 0), 0);
        assert_eq!(d.cell_note(0, 0, 0), Some(10.0));
        assert_eq!(d.cell_value(0, 1, 0).unwrap()["chord"], json!([100.0]));
    }

    #[test]
    fn block_glissando_fills_gaps_and_keeps_landmarks() {
        let rows = || {
            json!([
                [
                    { "note": 10.0, "inst": 0, "vol": null, "fx": null },
                    { "note": 5.0, "inst": 0, "vol": null, "fx": null }
                ],
                [
                    blank_cell(),
                    { "note": -2.0, "inst": 0, "vol": null, "fx": null }
                ],
                [
                    { "note": null, "chord": [30.0], "inst": 0, "vol": null, "fx": null },
                    blank_cell()
                ],
                [
                    blank_cell(),
                    { "note": 17.0, "inst": 0, "vol": null, "fx": null }
                ],
                [
                    { "note": 20.0, "inst": 0, "vol": null, "fx": null },
                    blank_cell()
                ]
            ])
        };
        let mut block: Vec<Vec<Value>> = rows()
            .as_array()
            .unwrap()
            .iter()
            .map(|row| row.as_array().unwrap().clone())
            .collect();
        // Track 0: rows 0 and 4 are the ends; row 2 has a chord and is skipped.
        // Track 1: rows 0 and 3 are the ends; the row-1 cut stays put.
        assert_eq!(glissando_block_cells(&mut block), 3);
        assert_eq!(block[1][0]["note"], 13.0);
        assert!(block[2][0]["note"].is_null());
        assert_eq!(block[2][0]["chord"], json!([30.0]));
        assert_eq!(block[3][0]["note"], 18.0);
        assert_eq!(block[1][1]["note"], -2.0);
        assert_eq!(block[2][1]["note"], 13.0);
        assert!(block[4][1]["note"].is_null());

        // The project method writes the same line and leaves other tracks alone.
        let mut p = demo();
        p.add_track("Second");
        p.json["patterns"][0] = json!({ "name": "P0", "lines": 5, "rows": rows() });
        p.json["patterns"][0]["rows"][0][1]["note"] = json!(60.0);
        assert_eq!(p.block_glissando(0, 0, 4, 0, 1), 3);
        assert_eq!(p.cell_note(0, 1, 0), Some(13.0));
        assert_eq!(p.cell_note(0, 2, 0), None);
        assert_eq!(p.cell_value(0, 2, 0).unwrap()["chord"], json!([30.0]));
        // Track 1 runs from the raised row-0 note (60) to row 3 (17).
        assert_eq!(p.cell_note(0, 2, 1), Some(31.0));
        assert_eq!(p.cell_note(0, 1, 1), Some(-2.0));
        assert_eq!(p.block_glissando(0, 0, 4, 0, 1), 0);
        // Fewer than two notes, or notes on adjacent rows, fill nothing.
        assert_eq!(p.block_glissando(0, 3, 4, 1, 1), 0);
        assert_eq!(p.block_glissando(0, 0, 9, 0, 0), 0);
    }

    #[test]
    fn humanize_block_cells_varies_only_notes_with_volume() {
        let mut block = vec![vec![
            json!({ "note": 36.0, "inst": 0, "vol": 32, "fx": null }),
            json!({ "note": 40.0, "inst": 0, "vol": 4, "fx": null }),
            json!({ "note": 44.0, "inst": 0, "vol": 60, "fx": null }),
            json!({ "note": 48.0, "inst": 0, "vol": 20, "fx": null }),
            json!({ "note": null, "inst": 0, "vol": 20, "fx": null }),
            json!({ "note": -2.0, "inst": 0, "vol": 20, "fx": null }),
            json!({ "note": 50.0, "inst": 0, "vol": null, "fx": null }),
        ]];
        let values = [0.0, 0.0, 1.0, 0.5];
        let call = std::cell::Cell::new(0usize);
        let mut random = || {
            let i = call.get();
            call.set(i + 1);
            values[i % values.len()]
        };
        // Down 12, down to 0, up to 64, then 0.5 leaves 20 unchanged.
        assert_eq!(humanize_block_cells(&mut block, &mut random), 3);
        assert_eq!(call.get(), 4);
        assert_eq!(block[0][0]["vol"], 20);
        assert_eq!(block[0][1]["vol"], 0);
        assert_eq!(block[0][2]["vol"], 64);
        assert_eq!(block[0][3]["vol"], 20);
        assert_eq!(block[0][4]["vol"], 20);
        assert_eq!(block[0][5]["vol"], 20);
        assert!(block[0][6]["vol"].is_null());
        assert_eq!(block[0][0]["note"], 36.0);
        assert_eq!(block[0][0]["inst"], 0);

        // Project::block_humanize is deterministic for a seed and stays inside
        // 0..=64; no-note cells, null volumes and other fields do not move.
        let make = || {
            let mut p = demo();
            p.add_track("Second");
            p.json["patterns"][0] = json!({
                "name": "P0",
                "lines": 3,
                "rows": [
                    [
                        { "note": 36.0, "inst": 0, "vol": 32, "fx": null },
                        blank_cell()
                    ],
                    [
                        { "note": 40.0, "inst": 0, "vol": null, "fx": null },
                        { "note": null, "inst": 0, "vol": 24, "fx": null }
                    ],
                    [
                        { "note": 44.0, "inst": 0, "vol": 64, "fx": null },
                        { "note": -1.0, "inst": 0, "vol": 24, "fx": null }
                    ]
                ]
            });
            p
        };
        let mut a = make();
        let mut b = make();
        let changed_a = a.block_humanize(0, 0, 2, 0, 1, 0x5EED);
        let changed_b = b.block_humanize(0, 0, 2, 0, 1, 0x5EED);
        assert_eq!(changed_a, changed_b);
        assert_eq!(
            a.json["patterns"][0]["rows"],
            b.json["patterns"][0]["rows"]
        );
        assert_eq!(a.cell_note(0, 0, 0), Some(36.0));
        assert_eq!(a.cell_inst(0, 0, 0), Some(0));
        assert_eq!(a.cell_vol(0, 1, 0), None);
        assert_eq!(a.cell_vol(0, 1, 1), Some(24));
        assert_eq!(a.cell_vol(0, 2, 1), Some(24));
        for row in [0usize, 2] {
            let v = a.cell_vol(0, row, 0).unwrap();
            assert!(v <= 0x40);
        }
        // Some seeds move a velocity, and none touch the protected cells.
        let mut saw_change = false;
        for seed in 0..16u64 {
            let mut c = make();
            if c.block_humanize(0, 0, 2, 0, 1, seed) > 0 {
                saw_change = true;
            }
            assert_eq!(c.cell_vol(0, 1, 0), None);
            assert_eq!(c.cell_vol(0, 1, 1), Some(24));
            assert_eq!(c.cell_vol(0, 2, 1), Some(24));
            assert_eq!(c.cell_note(0, 0, 0), Some(36.0));
        }
        assert!(saw_change);
        // Out-of-range selections do nothing.
        assert_eq!(a.block_humanize(0, 0, 9, 0, 1, 5), 0);
    }

    #[test]
    fn block_interpolate_fills_volume_and_fx_between_the_ends() {
        let mut p = demo();
        p.add_track("Second");
        p.add_track("Third");
        p.json["patterns"][0] = json!({
            "name": "P0",
            "lines": 4,
            "rows": [
                [
                    { "note": 36.0, "inst": 0, "vol": 0, "fx": { "cmd": 16, "val": 0 } },
                    { "note": 40.0, "inst": 0, "vol": 16, "fx": { "val": 0 } },
                    { "note": 44.0, "inst": 0, "vol": 8, "fx": { "cmd": 10, "val": 0 } }
                ],
                [ blank_cell(), blank_cell(), blank_cell() ],
                [
                    { "note": null, "inst": null, "vol": null, "fx": { "cmd": 12, "val": 5 } },
                    blank_cell(),
                    blank_cell()
                ],
                [
                    { "note": 48.0, "inst": 1, "vol": 64, "fx": { "cmd": 16, "val": 255 } },
                    { "note": 52.0, "inst": 1, "vol": 16, "fx": { "val": 255 } },
                    { "note": 56.0, "inst": 1, "vol": null, "fx": null }
                ]
            ]
        });
        // Volume: tracks 0 and 1 have ends (0 -> 64 and 16 -> 16); track 2
        // has no value at the last row.
        assert_eq!(p.block_interpolate(0, 0, 3, 0, 2, true), 4);
        assert_eq!(p.cell_vol(0, 0, 0), Some(0));
        assert_eq!(p.cell_vol(0, 1, 0), Some(21));
        assert_eq!(p.cell_vol(0, 2, 0), Some(43));
        assert_eq!(p.cell_vol(0, 3, 0), Some(64));
        assert_eq!(p.cell_vol(0, 1, 1), Some(16));
        assert_eq!(p.cell_vol(0, 2, 1), Some(16));
        assert_eq!(p.cell_vol(0, 1, 2), None);
        assert_eq!(p.cell_vol(0, 2, 2), None);
        assert_eq!(p.cell_note(0, 0, 0), Some(36.0));
        assert_eq!(p.cell_fx_pair(0, 1, 0), None);
        assert_eq!(p.cell_fx_pair(0, 2, 0), Some((12, 5)));

        // FX: tracks 0 and 1 have end values; track 2 lacks a last-row effect.
        // Empty FX cells take the first row's command; existing commands stay.
        assert_eq!(p.block_interpolate(0, 0, 3, 0, 2, false), 4);
        assert_eq!(p.cell_fx_pair(0, 0, 0), Some((16, 0)));
        assert_eq!(p.cell_fx_pair(0, 1, 0), Some((16, 85)));
        assert_eq!(p.cell_fx_pair(0, 2, 0), Some((12, 170)));
        assert_eq!(p.cell_fx_pair(0, 3, 0), Some((16, 255)));
        // Track 1's end effects have a value without a command; the web rule
        // defaults the missing command to 0.
        assert_eq!(p.cell_fx_pair(0, 1, 1), Some((0, 85)));
        assert_eq!(p.cell_fx_pair(0, 2, 1), Some((0, 170)));
        assert_eq!(p.cell_fx_pair(0, 1, 2), None);
        assert_eq!(p.cell_fx_pair(0, 2, 2), None);
        assert_eq!(p.cell_vol(0, 1, 0), Some(21));

        // Fewer than three rows and missing end values write nothing.
        assert_eq!(p.block_interpolate(0, 0, 1, 0, 2, true), 0);
        assert_eq!(p.block_interpolate(0, 1, 3, 2, 2, true), 0);
        assert_eq!(p.block_interpolate(0, 0, 9, 0, 2, true), 0);
        let mut short = vec![
            vec![json!({ "note": 36.0, "inst": 0, "vol": 0, "fx": null })],
            vec![json!({ "note": 36.0, "inst": 0, "vol": 64, "fx": null })],
        ];
        assert_eq!(interpolate_block_cells(&mut short, true), 0);
        assert_eq!(short[1][0]["vol"], 64);
    }

    #[test]
    fn block_reverse_flips_rows_and_scale_resizes_in_place() {
        let marker_rows = |with_fields: bool| -> Value {
            (0..6)
                .map(|r| {
                    let first = if with_fields && r == 1 {
                        json!({ "note": 10.0 + r as f64, "inst": 2, "vol": 48, "fx": { "cmd": 16, "val": 64 } })
                    } else {
                        json!({ "note": 10.0 + r as f64, "inst": 0, "vol": null, "fx": null })
                    };
                    let second = json!({ "note": 20.0 + r as f64, "inst": 0, "vol": null, "fx": null });
                    json!([first, second])
                })
                .collect::<Vec<_>>()
                .into()
        };

        // Reverse rows 1..=3 across both tracks; fields move with their row.
        let mut p = demo();
        p.add_track("Second");
        p.json["patterns"][0] = json!({ "name": "P0", "lines": 6, "rows": marker_rows(true) });
        assert_eq!(p.block_reverse(0, 1, 3, 0, 1), 3);
        let notes0: Vec<Option<f64>> = (0..6).map(|r| p.cell_note(0, r, 0)).collect();
        assert_eq!(
            notes0,
            vec![Some(10.0), Some(13.0), Some(12.0), Some(11.0), Some(14.0), Some(15.0)]
        );
        let notes1: Vec<Option<f64>> = (0..6).map(|r| p.cell_note(0, r, 1)).collect();
        assert_eq!(
            notes1,
            vec![Some(20.0), Some(23.0), Some(22.0), Some(21.0), Some(24.0), Some(25.0)]
        );
        assert_eq!(p.cell_inst(0, 1, 0), Some(0));
        assert_eq!(p.cell_vol(0, 1, 0), None);
        assert_eq!(p.cell_inst(0, 3, 0), Some(2));
        assert_eq!(p.cell_vol(0, 3, 0), Some(48));
        assert_eq!(p.cell_fx_pair(0, 3, 0), Some((16, 64)));
        assert_eq!(p.block_reverse(0, 2, 2, 0, 0), 0);
        assert_eq!(p.block_reverse(0, 0, 9, 0, 0), 0);

        // Expand rows 1..=2: [11, 12] -> [11, 11, 12, 12], rows after shift
        // down, and two rows fall off the 6-row end.
        let mut p = demo();
        p.add_track("Second");
        p.json["patterns"][0] = json!({ "name": "P0", "lines": 6, "rows": marker_rows(true) });
        assert_eq!(p.scale_block_rows(0, 1, 2, true), Some((4, 2)));
        assert_eq!(p.pattern_rows(0), 6);
        let notes0: Vec<Option<f64>> = (0..6).map(|r| p.cell_note(0, r, 0)).collect();
        assert_eq!(
            notes0,
            vec![Some(10.0), Some(11.0), Some(11.0), Some(12.0), Some(12.0), Some(13.0)]
        );
        let notes1: Vec<Option<f64>> = (0..6).map(|r| p.cell_note(0, r, 1)).collect();
        assert_eq!(
            notes1,
            vec![Some(20.0), Some(21.0), Some(21.0), Some(22.0), Some(22.0), Some(23.0)]
        );
        // The duplicated row keeps its whole cell (inst/vol/fx).
        assert_eq!(p.cell_inst(0, 1, 0), Some(2));
        assert_eq!(p.cell_inst(0, 2, 0), Some(2));
        assert_eq!(p.cell_vol(0, 2, 0), Some(48));
        assert_eq!(p.cell_fx_pair(0, 2, 0), Some((16, 64)));
        assert_eq!(p.cell_fx_pair(0, 3, 0), None);

        // Shrink rows 0..=3: [10,11,12,13] -> [10,12], rows 4..5 follow and
        // the pattern is padded empty at the end.
        let mut p = demo();
        p.add_track("Second");
        p.json["patterns"][0] = json!({ "name": "P0", "lines": 6, "rows": marker_rows(false) });
        assert_eq!(p.scale_block_rows(0, 0, 3, false), Some((2, 0)));
        assert_eq!(p.pattern_rows(0), 6);
        let notes0: Vec<Option<f64>> = (0..6).map(|r| p.cell_note(0, r, 0)).collect();
        assert_eq!(
            notes0,
            vec![Some(10.0), Some(12.0), Some(14.0), Some(15.0), None, None]
        );
        assert_eq!(p.track_count(0), 2);
        assert!(p.block_has_content(0, 0, 3, 0, 1));
        assert!(!p.block_has_content(0, 4, 5, 0, 1));

        // Out-of-bounds, reversed and bad pattern indices are ignored.
        assert_eq!(p.scale_block_rows(0, 4, 6, true), None);
        assert_eq!(p.scale_block_rows(0, 3, 2, true), None);
        assert_eq!(p.scale_block_rows(9, 0, 1, true), None);
    }

    #[test]
    fn move_preview_span_matches_the_drop() {
        let blank = || json!({"note": null, "inst": null, "vol": null, "fx": null});
        let mut p = Project {
            json: json!({
                "speed": 6,
                "tracks": [{"voices": 2}, {"voices": 1}],
                "patterns": [{
                    "name": "P",
                    "lines": 32,
                    "rows": (0..32).map(|_| json!([blank(), blank()])).collect::<Vec<_>>()
                }]
            }),
        };
        let set = |p: &mut Project, row: usize, track: usize, key: &str, value: Value| {
            p.json["patterns"][0]["rows"][row][track][key] = value;
        };
        let clear = |p: &mut Project, row: usize, track: usize, key: &str| {
            p.json["patterns"][0]["rows"][row][track]
                .as_object_mut()
                .unwrap()
                .remove(key);
        };
        set(&mut p, 4, 0, "note", json!(4));
        set(&mut p, 4, 0, "len", json!(24));
        set(&mut p, 24, 0, "note", json!(9));
        let gated = p.move_preview_span(0, 0, 4, 4.0, 10).unwrap();
        assert!((gated.0 - 10.0).abs() < 1e-9 && (gated.1 - 14.0).abs() < 1e-9);
        clear(&mut p, 4, 0, "len");
        let plain = p.move_preview_span(0, 0, 4, 4.0, 10).unwrap();
        assert!((plain.0 - 10.0).abs() < 1e-9 && (plain.1 - 24.0).abs() < 1e-9);
        set(&mut p, 4, 0, "at", json!(3));
        set(&mut p, 4, 0, "len", json!(12));
        let timed = p.move_preview_span(0, 0, 4, 4.0, 10).unwrap();
        assert!((timed.0 - 10.5).abs() < 1e-9 && (timed.1 - 12.5).abs() < 1e-9);
        clear(&mut p, 4, 0, "at");
        clear(&mut p, 4, 0, "len");
        set(&mut p, 10, 0, "note", json!(2));
        set(&mut p, 10, 0, "chord", json!([3]));
        set(&mut p, 10, 0, "len", json!(12));
        let join = p.move_preview_span(0, 0, 4, 4.0, 10).unwrap();
        assert!((join.0 - 10.0).abs() < 1e-9 && (join.1 - 12.0).abs() < 1e-9);
        set(&mut p, 4, 1, "note", json!(4));
        set(&mut p, 4, 1, "len", json!(24));
        set(&mut p, 10, 1, "note", json!(2));
        set(&mut p, 10, 1, "len", json!(12));
        let mono = p.move_preview_span(0, 1, 4, 4.0, 10).unwrap();
        assert!((mono.0 - 10.0).abs() < 1e-9 && (mono.1 - 14.0).abs() < 1e-9);
        assert!(p.move_preview_span(0, 0, 4, 7.0, 10).is_none());
    }
}
