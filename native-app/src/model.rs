//! Project file model shared by the native editor and the scheduler.
//!
//! The native app reads the same `.drmi` JSON the web app writes and keeps
//! every unknown field intact, so a native save does not drop song data the
//! native editor cannot show yet.

use serde_json::{json, Value};
use std::path::Path;

pub struct Project {
    pub json: Value,
}

fn cell_rel(rows: &mut [Value], row: usize) -> Option<&mut Value> {
    rows.get_mut(row)
}

impl Project {
    pub fn load(path: &Path) -> Result<Project, String> {
        let text = std::fs::read_to_string(path).map_err(|e| format!("{e}"))?;
        let json: Value = serde_json::from_str(&text).map_err(|e| format!("{e}"))?;
        if !json.is_object() || !json.get("patterns").is_some_and(|p| p.is_array()) {
            return Err("not a Daruma project (no patterns)".into());
        }
        Ok(Project { json })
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

    pub fn track_name(&self, track: usize) -> String {
        self.json["tracks"][track]
            .get("name")
            .and_then(|v| v.as_str())
            .map(|s| s.to_string())
            .unwrap_or_else(|| format!("Track {}", track + 1))
    }

    pub fn track_count_song(&self) -> usize {
        self.json
            .get("tracks")
            .and_then(|v| v.as_array())
            .map(|a| a.len())
            .unwrap_or(0)
    }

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

    pub fn tuning_name(&self) -> String {
        self.json["tuning"]
            .get("name")
            .and_then(|v| v.as_str())
            .unwrap_or("12-EDO")
            .to_string()
    }

    /// Cents above the root for a tracker degree in the loaded tuning.
    pub fn degree_to_hz(&self, degree: f64) -> f64 {
        let tuning = &self.json["tuning"];
        let root = tuning
            .get("rootHz")
            .and_then(|v| v.as_f64())
            .unwrap_or(16.351597831287414);
        let period = tuning
            .get("periodCents")
            .and_then(|v| v.as_f64())
            .unwrap_or(1200.0);
        let divisions = tuning
            .get("divisions")
            .and_then(|v| v.as_f64())
            .filter(|d| *d > 0.0)
            .unwrap_or(12.0);
        if let Some(steps) = tuning.get("steps").and_then(|v| v.as_array()) {
            if !steps.is_empty() {
                let n = steps.len() as f64;
                let oct = (degree / n).floor();
                let idx = degree.rem_euclid(n) as usize;
                let cents_in = steps[idx % steps.len()].as_f64().unwrap_or(0.0);
                let cents = oct * period + cents_in;
                return root * 2f64.powf(cents / 1200.0);
            }
        }
        let cents = degree * period / divisions;
        root * 2f64.powf(cents / 1200.0)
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

    /// One cell's note, or None when empty or not a number.
    pub fn cell_note(&self, pattern: usize, row: usize, track: usize) -> Option<f64> {
        self.json["patterns"][pattern]["rows"][row][track]
            .get("note")
            .and_then(|v| v.as_f64())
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
        let Some(rows) = self.json["patterns"][pattern]
            .get_mut("rows")
            .and_then(|v| v.as_array_mut())
        else {
            return false;
        };
        let Some(rowv) = cell_rel(rows, row) else {
            return false;
        };
        let Some(cell) = rowv.as_array_mut().and_then(|a| a.get_mut(track)) else {
            return false;
        };
        if !cell.is_object() {
            *cell = json!({ "note": null, "inst": null, "vol": null, "fx": null });
        }
        cell["note"] = json!(degree);
        cell["inst"] = json!(inst);
        if cell.get("vol").is_none_or(|v| v.is_null()) {
            cell["vol"] = json!(48);
        }
        true
    }

    /// Remove the note from one cell and keep its effect bytes.
    pub fn clear_note(&mut self, pattern: usize, row: usize, track: usize) -> bool {
        let Some(rows) = self.json["patterns"][pattern]
            .get_mut("rows")
            .and_then(|v| v.as_array_mut())
        else {
            return false;
        };
        let Some(rowv) = cell_rel(rows, row) else {
            return false;
        };
        let Some(cell) = rowv.as_array_mut().and_then(|a| a.get_mut(track)) else {
            return false;
        };
        if !cell.is_object() {
            *cell = json!({ "note": null, "inst": null, "vol": null, "fx": null });
        }
        cell["note"] = Value::Null;
        cell["inst"] = Value::Null;
        true
    }
}

/// How long one row lasts: the tracker formula used by the web app.
pub fn row_seconds(bpm: f64, speed: f64) -> f64 {
    (2.5 / bpm.clamp(20.0, 999.0)) * speed.clamp(1.0, 24.0)
}

fn timestamp(v: &Value, key: &str) -> f64 {
    v.get(key).and_then(|x| x.as_f64()).unwrap_or(0.0)
}

/// The `chain` message for one instrument: its voice engine and amp envelope.
fn chain_message(project: &Project, inst: usize) -> Value {
    let i = &project.json["instruments"][inst];
    let wave = i.get("wave").and_then(|v| v.as_str()).unwrap_or("saw");
    let model = if let Some(m) = i.get("model").filter(|m| m.is_object()) {
        json!({
            "engine": m.get("engine").and_then(|v| v.as_u64()).unwrap_or(8),
            "harmonics": timestamp(m, "harmonics"),
            "timbre": timestamp(m, "timbre"),
            "morph": timestamp(m, "morph"),
            "aux": timestamp(m, "aux"),
            "decay": m.get("decay").and_then(|v| v.as_f64()).unwrap_or(0.5),
            "colour": m.get("colour").and_then(|v| v.as_f64()).unwrap_or(0.5),
        })
    } else {
        // The same wave-to-engine table the web app keeps for old songs.
        match wave {
            "sine" => json!({"engine": 13, "harmonics": 0.0, "timbre": 0.0, "morph": 0.0}),
            "triangle" => json!({"engine": 8, "harmonics": 0.5, "timbre": 0.0, "morph": 0.33}),
            "square" => json!({"engine": 0, "harmonics": 0.5, "timbre": 1.0, "morph": 0.5}),
            "pulse" => json!({"engine": 8, "harmonics": 0.5, "timbre": 0.0, "morph": 0.9}),
            "noise" => json!({"engine": 17, "harmonics": 1.0, "timbre": 1.0, "morph": 0.0}),
            "fm" => json!({
                "engine": 10,
                "harmonics": (timestamp(i, "fmRatio") / 8.0).clamp(0.0, 1.0),
                "timbre": timestamp(i, "fmIndex").clamp(0.0, 1.0),
                "morph": 0.0
            }),
            "super" => json!({"engine": 6, "harmonics": 0.0, "timbre": 0.5, "morph": 0.5}),
            _ => json!({"engine": 8, "harmonics": 0.5, "timbre": 0.0, "morph": 0.66}),
        }
    };
    json!({
        "t": "chain",
        "inst": inst,
        "filt": null,
        "model": model,
        "amp": {
            "a": i.get("attack").and_then(|v| v.as_f64()).unwrap_or(0.004),
            "d": i.get("decay").and_then(|v| v.as_f64()).unwrap_or(0.2),
            "s": i.get("sustain").and_then(|v| v.as_f64()).unwrap_or(0.5),
            "r": i.get("release").and_then(|v| v.as_f64()).unwrap_or(0.1),
            "cutoff": i.get("cutoff").and_then(|v| v.as_f64()).unwrap_or(4000.0),
            "res": i.get("res").and_then(|v| v.as_f64()).unwrap_or(0.2),
        }
    })
}

/// One scheduled row marker: absolute frame, order index, row.
pub struct RowMark {
    pub frame: u64,
    pub order: usize,
    pub row: usize,
}

/// Build host messages for the whole song, stamped with absolute frames, and
/// the row marks for the playhead. The host schedules by `at`, so the native
/// app does not need a timer pump like the web sequencer.
pub fn schedule_song(
    project: &Project,
    sr: f64,
    from_order: usize,
) -> (Vec<Value>, Vec<RowMark>, u64) {
    let mut msgs = Vec::new();
    let mut marks = Vec::new();
    let bpm = project.bpm();
    let speed = project.speed();
    let order = project.order();
    let row_frames = (row_seconds(bpm, speed) * sr).max(1.0);
    msgs.push(json!({"t": "tempo", "bpm": bpm}));
    msgs.push(json!({"t": "master", "v": project.json.get("masterGain").and_then(|v| v.as_f64()).unwrap_or(0.9)}));
    let any_solo = project.json["tracks"]
        .as_array()
        .is_some_and(|ts| ts.iter().any(|t| t.get("solo").and_then(|v| v.as_bool()).unwrap_or(false)));
    for inst in 0..project.instrument_count() {
        msgs.push(chain_message(project, inst));
        let i = &project.json["instruments"][inst];
        msgs.push(json!({
            "t": "mix",
            "inst": inst,
            "gain": i.get("gain").and_then(|v| v.as_f64()).unwrap_or(0.85),
            "pan": i.get("pan").and_then(|v| v.as_f64()).unwrap_or(0.5),
        }));
    }
    for tr in 0..project.track_count_song() {
        let t = &project.json["tracks"][tr];
        let mute = t.get("mute").and_then(|v| v.as_bool()).unwrap_or(false);
        let solo = t.get("solo").and_then(|v| v.as_bool()).unwrap_or(false);
        msgs.push(json!({"t": "trk", "tr": tr, "on": if any_solo { solo } else { !mute }}));
        msgs.push(json!({"t": "trkmix", "trk": tr, "gain": t.get("gain").and_then(|v| v.as_f64()).unwrap_or(1.0)}));
        msgs.push(json!({"t": "trackvoices", "tr": tr, "voices": t.get("voices").and_then(|v| v.as_u64()).unwrap_or(4)}));
    }

    let mut frame = 0u64;
    let fade_frames = row_frames.max(4.0);
    for (oi, &pat) in order.iter().enumerate().skip(from_order) {
        if pat >= project.pattern_count() {
            continue;
        }
        marks.push(RowMark {
            frame,
            order: oi,
            row: 0,
        });
        let rows = project.pattern_rows(pat);
        let tracks = project.track_count(pat);
        for row in 0..rows {
            if row > 0 {
                marks.push(RowMark {
                    frame,
                    order: oi,
                    row,
                });
            }
            for tr in 0..tracks {
                let Some(degree) = project.cell_note(pat, row, tr) else {
                    continue;
                };
                let inst = project.cell_inst(pat, row, tr).unwrap_or(0) as usize;
                if inst >= project.instrument_count() {
                    continue;
                }
                let hz = project.degree_to_hz(degree);
                if !hz.is_finite() || hz <= 0.0 {
                    continue;
                }
                let vol = project.cell_vol(pat, row, tr).unwrap_or(48) as f64;
                let vel = (vol / 64.0 * 0.85).clamp(0.01, 1.0);
                msgs.push(json!({
                    "t": "on", "at": frame, "inst": inst, "trk": tr,
                    "hz": hz, "vel": vel, "gate": 0, "filt": null,
                    "src": 0, "sample": null,
                }));
                msgs.push(json!({
                    "t": "off", "at": frame + fade_frames as u64,
                    "inst": inst, "trk": tr, "gate": 0,
                }));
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
        let off = msgs.iter().find(|m| m["t"] == "off").expect("one off");
        assert_eq!(off["at"], 6000);
        let chain = msgs.iter().find(|m| m["t"] == "chain").expect("one chain");
        assert_eq!(chain["model"]["engine"], 8);
        assert_eq!(chain["amp"]["cutoff"], 900.0);
        assert_eq!(row_seconds(120.0, 6.0), 0.125);
    }
}
