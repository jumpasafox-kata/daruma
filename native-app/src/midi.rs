//! MIDI input helpers for the native app.
//!
//! `edo-host` owns the machine's MIDI input ports and streams their note
//! events over the WebSocket. This module turns those messages into note
//! events for the app, filters them by the port chosen in Preferences, and
//! holds the recorded-take tools that mirror the HTML app's `miditake.ts`.

use crate::model::RowMark;
use serde_json::Value;
use std::collections::HashMap;

/// Most notes one recorded take may hold before new notes write at the cursor.
pub(crate) const TAKE_MAX: usize = 4096;

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(crate) enum MidiEventKind {
    On,
    Off,
    Cc(u8),
}

/// One note, control-change or other event from a host controller port.
#[derive(Clone, Debug, PartialEq)]
pub(crate) struct HostMidiEvent {
    pub kind: MidiEventKind,
    pub note: u8,
    pub vel: f32,
    /// MIDI channel 0..15; older hosts without the field count as channel 0.
    pub channel: u8,
    /// Name of the input port the event came from; empty on older hosts.
    pub dev: String,
}

/// One learned controller assignment, stored in the song as `midiLearn`.
/// `channel` is -1 for any channel, otherwise 0..15.
#[derive(Clone, Debug, PartialEq, Eq)]
pub(crate) struct MidiLearnBinding {
    pub cc: u8,
    pub channel: i8,
    pub target: String,
    pub label: String,
}

/// Parse one `{"t":"midi"}` message from the host. Returns `None` for another
/// message type, a missing note or an unknown kind.
pub(crate) fn parse_host_midi(msg: &Value) -> Option<HostMidiEvent> {
    if msg.get("t").and_then(|v| v.as_str()) != Some("midi") {
        return None;
    }
    let dev = msg
        .get("dev")
        .and_then(|v| v.as_str())
        .unwrap_or("")
        .to_string();
    let channel = msg
        .get("ch")
        .and_then(|v| v.as_i64())
        .unwrap_or(0)
        .clamp(0, 15) as u8;
    let k = msg.get("k").and_then(|v| v.as_str())?;
    if k == "cc" {
        let cc = msg.get("cc").and_then(|v| v.as_u64())?.min(127) as u8;
        let val = msg
            .get("val")
            .and_then(|v| v.as_f64())
            .unwrap_or(0.0)
            .clamp(0.0, 1.0) as f32;
        return Some(HostMidiEvent {
            kind: MidiEventKind::Cc(cc),
            note: cc,
            vel: val,
            channel,
            dev,
        });
    }
    let note = msg.get("note").and_then(|v| v.as_u64())?.min(127) as u8;
    let vel = msg
        .get("vel")
        .and_then(|v| v.as_f64())
        .unwrap_or(0.0)
        .clamp(0.0, 1.0) as f32;
    let kind = match k {
        // A note-on with velocity zero is a note-off, as in MIDI.
        "on" if vel > 0.0 => MidiEventKind::On,
        "on" | "off" => MidiEventKind::Off,
        _ => return None,
    };
    Some(HostMidiEvent {
        kind,
        note,
        vel,
        channel,
        dev,
    })
}

/// True when an event from `dev` should be played. An empty selection accepts
/// every controller the host has open.
pub(crate) fn accepts_device(selected: &str, dev: &str) -> bool {
    selected.is_empty() || selected == dev
}

/// True when a learned binding answers this controller number and channel.
/// A binding with channel -1 listens on every channel.
pub(crate) fn binding_matches(binding: &MidiLearnBinding, cc: u8, channel: u8) -> bool {
    binding.cc == cc && (binding.channel < 0 || binding.channel == channel.min(15) as i8)
}

/// The continuous controls MIDI learn can target, with the live names shown on
/// the Studio page. The ids and order match the HTML app's `learnControls`.
pub(crate) fn learn_controls(project: &crate::model::Project) -> Vec<(String, String)> {
    let titled = |name: String, fallback: String| {
        if name.trim().is_empty() {
            fallback
        } else {
            name
        }
    };
    let mut out = vec![
        ("master".to_string(), "Master level".to_string()),
        ("tempo".to_string(), "Tempo".to_string()),
        ("swing".to_string(), "Global swing".to_string()),
    ];
    for tr in 0..project.track_count_song() {
        let name = titled(project.track_name(tr), format!("Track {}", tr + 1));
        out.push((format!("track:{tr}:gain"), format!("{name} level")));
    }
    for r in 0..project.return_count() {
        let bus = project.return_bus(r);
        let name = bus
            .get("name")
            .and_then(|v| v.as_str())
            .map(str::trim)
            .filter(|s| !s.is_empty())
            .map(str::to_string)
            .unwrap_or_else(|| ((b'A' + r as u8) as char).to_string());
        let label = if name.starts_with("Return ") {
            format!("{name} level")
        } else {
            format!("Return {name} level")
        };
        out.push((format!("return:{r}:gain"), label));
    }
    for i in 0..project.instrument_count() {
        let name = titled(
            project.instrument_name(i),
            format!("Instrument {}", i + 1),
        );
        out.push((format!("inst:{i}:cutoff"), format!("{name} cutoff")));
        out.push((format!("inst:{i}:res"), format!("{name} resonance")));
    }
    for i in 0..project.audio_track_count() {
        out.push((
            format!("audio:{i}:gain"),
            format!("{} level", project.audio_track_name(i)),
        ));
    }
    out
}

/// One note held in a recorded take until the take window settles it.
#[derive(Clone, Debug, PartialEq)]
pub(crate) struct MidiTakeNote {
    /// Pattern the note was played on.
    pub pattern: usize,
    /// Row in that pattern, and how far into it the key went down (0..1).
    pub row: usize,
    pub frac: f64,
    pub track: usize,
    pub degree: f64,
    pub vel: f64,
    pub inst: usize,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(crate) struct TakeTools {
    /// Snap each note to the nearest row; off lands on the row it was heard in.
    pub quantize: bool,
    /// Keep only the last note for each pattern, track and row.
    pub monophonic: bool,
}

impl Default for TakeTools {
    /// The take window opens with Quantize on, as the HTML app does.
    fn default() -> Self {
        Self {
            quantize: true,
            monophonic: false,
        }
    }
}

/// The post-record window: captured notes, its tools and the cached settled
/// list so a long take does not rebuild its lines on every repaint.
#[derive(Clone, Debug)]
pub(crate) struct MidiTakeView {
    pub notes: Vec<MidiTakeNote>,
    pub tools: TakeTools,
    pub lines: Vec<String>,
    pub to_write: usize,
    pub cached: Option<(TakeTools, usize)>,
}

/// Find the row mark under `frame` (a host frame) and how far into that row
/// the frame lies (0..1). Frames before the first row start return `None`, so
/// a note during the preroll is not placed on row 0.
pub(crate) fn row_at_frame(
    marks: &[RowMark],
    frame: f64,
    row_frames: f64,
) -> Option<(usize, usize, f64)> {
    if !frame.is_finite() {
        return None;
    }
    let idx = marks
        .iter()
        .rposition(|m| m.frame as f64 <= frame)?;
    let mark = &marks[idx];
    let row_frames = row_frames.max(1.0);
    let next = marks
        .get(idx + 1)
        .map(|m| m.frame as f64)
        .unwrap_or(mark.frame as f64 + row_frames);
    let frac = if next > mark.frame as f64 {
        ((frame - mark.frame as f64) / (next - mark.frame as f64)).clamp(0.0, 0.999)
    } else {
        0.0
    };
    Some((mark.order, mark.row, frac))
}

/// Apply the post-record tools and return the notes that will be written.
pub(crate) fn settle_take(
    notes: &[MidiTakeNote],
    lines_of: impl Fn(usize) -> usize,
    tools: TakeTools,
) -> Vec<MidiTakeNote> {
    let mut out: Vec<MidiTakeNote> = notes.to_vec();
    if tools.quantize {
        for n in &mut out {
            let lines = lines_of(n.pattern).max(1);
            let mut row = n.row + usize::from(n.frac >= 0.5);
            if row >= lines {
                row = lines - 1;
            }
            n.row = row;
            n.frac = 0.0;
        }
    }
    if tools.monophonic {
        let mut last: HashMap<(usize, usize, usize), usize> = HashMap::new();
        for (i, n) in out.iter().enumerate() {
            last.insert((n.pattern, n.track, n.row), i);
        }
        out = out
            .into_iter()
            .enumerate()
            .filter(|(i, n)| last.get(&(n.pattern, n.track, n.row)) == Some(i))
            .map(|(_, n)| n)
            .collect();
    }
    out
}

/// A short plain-text description of one note for the take window's list.
pub(crate) fn take_note_line(note: &MidiTakeNote, pattern_name: &str, track_name: &str) -> String {
    format!(
        "{pattern_name} · row {} · {track_name} · degree {} · vel {}",
        note.row + 1,
        note.degree.round() as i64,
        (note.vel * 127.0).round() as i64
    )
}

/// One MIDI note currently sounding through an audition voice track.
#[derive(Clone, Debug, PartialEq)]
pub(crate) struct MidiVoice {
    pub note: u8,
    pub inst: usize,
    /// Offset above `AUDITION_TRACK`; each held key gets its own track so its
    /// note-off releases only that key.
    pub voice: usize,
}

#[cfg(test)]
mod tests {
    use super::*;
    use serde_json::json;

    fn take(pattern: usize, row: usize, frac: f64, track: usize, degree: f64) -> MidiTakeNote {
        MidiTakeNote {
            pattern,
            row,
            frac,
            track,
            degree,
            vel: 0.5,
            inst: 0,
        }
    }

    #[test]
    fn host_midi_messages_parse_notes_offs_and_cc() {
        let on = parse_host_midi(&json!({
            "t": "midi", "k": "on", "note": 60, "vel": 0.5, "ch": 3, "dev": "Keystation"
        }))
        .unwrap();
        assert_eq!(on.kind, MidiEventKind::On);
        assert_eq!(on.note, 60);
        assert_eq!(on.channel, 3);
        assert_eq!(on.dev, "Keystation");
        assert!((on.vel - 0.5).abs() < 1e-6);

        let off = parse_host_midi(&json!({
            "t": "midi", "k": "off", "note": 60, "vel": 0.0, "dev": "Keystation"
        }))
        .unwrap();
        assert_eq!(off.kind, MidiEventKind::Off);

        // Velocity zero on a note-on is a note-off too.
        let zero = parse_host_midi(&json!({
            "t": "midi", "k": "on", "note": 61, "vel": 0.0
        }))
        .unwrap();
        assert_eq!(zero.kind, MidiEventKind::Off);
        assert_eq!(zero.channel, 0);
        assert_eq!(zero.dev, "");

        let cc = parse_host_midi(&json!({
            "t": "midi", "k": "cc", "cc": 74, "val": 1.0, "ch": 9, "dev": "Pad"
        }))
        .unwrap();
        assert_eq!(cc.kind, MidiEventKind::Cc(74));
        assert_eq!(cc.channel, 9);
        assert_eq!(cc.dev, "Pad");
        // A malformed channel is clamped into the 0..15 range.
        let odd = parse_host_midi(&json!({
            "t": "midi", "k": "cc", "cc": 1, "val": 1.0, "ch": 99
        }))
        .unwrap();
        assert_eq!(odd.channel, 15);

        assert!(parse_host_midi(&json!({"t": "pos"})).is_none());
        assert!(parse_host_midi(&json!({"t": "midi", "k": "on"})).is_none());
        assert!(parse_host_midi(&json!({"t": "midi", "k": "other", "note": 60})).is_none());
    }

    #[test]
    fn device_filter_accepts_all_or_the_chosen_port() {
        assert!(accepts_device("", "Keystation"));
        assert!(accepts_device("Keystation", "Keystation"));
        assert!(!accepts_device("Keystation", "Pad Controller"));
        assert!(!accepts_device("Keystation", ""));
    }

    #[test]
    fn learn_controls_match_the_web_targets_and_names() {
        let project = crate::model::Project::from_json_str(
            r#"{"patterns":[],
                "tracks":[{"name":"Kick"},{"name":"Snare"}],
                "returns":[{"name":"Room"},{"name":"Return B"}],
                "instruments":[{"name":"Bass"},{"name":""}],
                "audioTracks":[{"name":"Audio 1"},{"name":""}]}"#,
        )
        .unwrap();
        let controls = learn_controls(&project);
        let pairs: Vec<(&str, &str)> = controls
            .iter()
            .map(|(id, label)| (id.as_str(), label.as_str()))
            .collect();
        assert_eq!(
            pairs,
            vec![
                ("master", "Master level"),
                ("tempo", "Tempo"),
                ("swing", "Global swing"),
                ("track:0:gain", "Kick level"),
                ("track:1:gain", "Snare level"),
                ("return:0:gain", "Return Room level"),
                ("return:1:gain", "Return B level"),
                ("inst:0:cutoff", "Bass cutoff"),
                ("inst:0:res", "Bass resonance"),
                ("inst:1:cutoff", "Instrument 2 cutoff"),
                ("inst:1:res", "Instrument 2 resonance"),
                ("audio:0:gain", "Audio 1 level"),
                ("audio:1:gain", "Audio 2 level"),
            ]
        );
    }

    #[test]
    fn learned_bindings_match_cc_and_channel() {
        let any = MidiLearnBinding {
            cc: 7,
            channel: -1,
            target: "master".into(),
            label: "Master level".into(),
        };
        let ch3 = MidiLearnBinding {
            cc: 7,
            channel: 3,
            target: "tempo".into(),
            label: "Tempo".into(),
        };
        assert!(binding_matches(&any, 7, 0));
        assert!(binding_matches(&any, 7, 15));
        assert!(!binding_matches(&any, 8, 0));
        assert!(binding_matches(&ch3, 7, 3));
        assert!(!binding_matches(&ch3, 7, 2));
    }

    #[test]
    fn quantize_snaps_to_the_nearest_row_and_clamps_to_the_end() {
        let notes = vec![
            take(0, 3, 0.49, 0, 36.0),
            take(0, 3, 0.5, 0, 40.0),
            take(0, 7, 0.9, 0, 43.0), // last row of an 8-row pattern
        ];
        let settled = settle_take(&notes, |_| 8, TakeTools { quantize: true, monophonic: false });
        assert_eq!(settled[0].row, 3);
        assert_eq!(settled[1].row, 4);
        assert_eq!(settled[2].row, 7);
        assert!(settled.iter().all(|n| n.frac == 0.0));
        // The original take is left untouched for the other tool state.
        assert_eq!(notes[1].row, 3);
        assert_eq!(notes[1].frac, 0.5);
    }

    #[test]
    fn monophonic_keeps_the_last_note_on_each_pattern_track_row() {
        let mut notes = vec![
            take(0, 2, 0.1, 0, 36.0),
            take(0, 2, 0.4, 0, 40.0),
            take(0, 2, 0.2, 1, 43.0),
            take(1, 2, 0.3, 0, 48.0),
        ];
        notes[1].vel = 0.9;
        let settled = settle_take(&notes, |_| 16, TakeTools { quantize: false, monophonic: true });
        assert_eq!(settled.len(), 3);
        assert_eq!(settled[0].degree, 40.0);
        assert_eq!(settled[0].vel, 0.9);
        assert_eq!(settled[1].degree, 43.0);
        assert_eq!(settled[2].degree, 48.0);
    }

    #[test]
    fn take_tools_default_to_quantize_on() {
        let tools = TakeTools::default();
        assert!(tools.quantize);
        assert!(!tools.monophonic);
        let notes = vec![take(0, 3, 0.7, 0, 36.0)];
        let settled = settle_take(&notes, |_| 8, tools);
        assert_eq!(settled[0].row, 4);
        assert_eq!(settled[0].frac, 0.0);
    }

    #[test]
    fn row_at_frame_maps_host_frames_to_order_row_and_fraction() {
        let marks = vec![
            RowMark { frame: 0, order: 0, row: 0 },
            RowMark { frame: 100, order: 0, row: 1 },
            RowMark { frame: 200, order: 1, row: 0 },
        ];
        // Before the first row starts (preroll) there is no row to record on.
        assert!(row_at_frame(&marks, -10.0, 100.0).is_none());
        let (order, row, frac) = row_at_frame(&marks, 0.0, 100.0).unwrap();
        assert_eq!((order, row, frac), (0, 0, 0.0));
        let (order, row, frac) = row_at_frame(&marks, 150.0, 100.0).unwrap();
        assert_eq!((order, row), (0, 1));
        assert!((frac - 0.5).abs() < 1e-6);
        // The last mark has no next mark, so the row length bounds it.
        let (order, row, frac) = row_at_frame(&marks, 299.9, 100.0).unwrap();
        assert_eq!((order, row), (1, 0));
        assert!((frac - 0.999).abs() < 1e-6);
    }

    #[test]
    fn take_line_shows_row_degree_and_velocity() {
        let mut n = take(0, 4, 0.0, 1, 47.6);
        n.vel = 100.0 / 127.0;
        assert_eq!(
            take_note_line(&n, "Intro", "Bass"),
            "Intro · row 5 · Bass · degree 48 · vel 100"
        );
    }
}
