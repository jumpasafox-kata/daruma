//! MIDI input from the machine's controllers.
//!
//! The macOS webview has no Web MIDI, so the host owns the ports and hands note
//! events to the app over the same socket it already streams meters and scopes
//! on. The port list is rescanned every couple of seconds: new controllers are
//! opened, and a controller that is unplugged or powered off is dropped and
//! opened again when it comes back, all without a host restart.

use serde_json::{json, Value};
use std::collections::VecDeque;
use std::sync::atomic::{AtomicBool, Ordering};
use std::sync::{Mutex, OnceLock};

#[derive(Clone, Debug, PartialEq)]
pub struct MidiEvent {
    pub up: bool,
    /// Note number, or the controller number for a CC event.
    pub note: u8,
    /// Velocity 0..1, or the controller value 0..1 for a CC event.
    pub vel: f32,
    /// `Some(controller)` marks a control-change event rather than a note.
    pub cc: Option<u8>,
    /// Name of the input port the event came from, for the app's device picker.
    pub dev: String,
}

static NAMES: Mutex<Vec<String>> = Mutex::new(Vec::new());
static STARTED: AtomicBool = AtomicBool::new(false);

/// A bounded log of recent events with sequence numbers. Every connected window
/// keeps its own cursor, so two windows (the HTML app and the native app, or two
/// native windows) all receive the same controller notes instead of racing to
/// drain one shared queue.
#[derive(Default)]
struct Feed {
    log: VecDeque<(u64, MidiEvent)>,
    next: u64,
}

impl Feed {
    const CAP: usize = 512;

    fn new() -> Self {
        Self::default()
    }

    fn push(&mut self, event: MidiEvent) {
        let id = self.next;
        self.next += 1;
        if self.log.len() >= Self::CAP {
            self.log.pop_front();
        }
        self.log.push_back((id, event));
    }

    /// Events with an id at or above `cursor`, advancing the cursor past them.
    fn since(&self, cursor: &mut u64) -> Vec<MidiEvent> {
        let mut out = Vec::new();
        for (id, event) in &self.log {
            if *id >= *cursor {
                out.push(event.clone());
                *cursor = id + 1;
            }
        }
        if *cursor > self.next {
            *cursor = self.next;
        }
        out
    }

    fn end(&self) -> u64 {
        self.next
    }
}

fn feed() -> &'static Mutex<Feed> {
    static FEED: OnceLock<Mutex<Feed>> = OnceLock::new();
    FEED.get_or_init(|| Mutex::new(Feed::new()))
}

/// One window's place in the MIDI event log. A new cursor starts at the end, so
/// a window that connects later is not flooded with notes from before it opened.
pub struct Cursor(u64);

impl Cursor {
    pub fn new() -> Self {
        let at = feed().lock().map(|f| f.end()).unwrap_or(0);
        Cursor(at)
    }

    /// Everything that arrived since the last call, oldest first.
    pub fn take(&mut self) -> Vec<MidiEvent> {
        match feed().lock() {
            Ok(f) => f.since(&mut self.0),
            Err(_) => Vec::new(),
        }
    }
}

impl Default for Cursor {
    fn default() -> Self {
        Self::new()
    }
}

/// Open the input thread once; later calls do nothing.
pub fn start() {
    if STARTED.swap(true, Ordering::SeqCst) {
        return;
    }
    std::thread::spawn(run);
}

/// Names of the controllers that are open, for the app's status line.
pub fn names() -> Vec<String> {
    NAMES.lock().map(|n| n.clone()).unwrap_or_default()
}

fn run() {
    // Connections must stay alive: dropping one closes its port.
    let mut live: Vec<(String, midir::MidiInputConnection<()>)> = Vec::new();
    // On macOS the CoreMIDI source list is only refreshed while a client
    // with notifications has its run loop serviced, so a notification client
    // lives on this thread and its run loop replaces the plain sleep. Without
    // it, a controller unplugged and plugged back in is never seen again.
    #[cfg(target_os = "macos")]
    let _notify = notify::client();
    loop {
        scan_ports(&mut live);
        wait_for_ports();
    }
}

#[cfg(target_os = "macos")]
mod notify {
    use coremidi::Client;
    use std::ffi::c_void;

    #[link(name = "CoreFoundation", kind = "framework")]
    extern "C" {
        static kCFRunLoopDefaultMode: *const c_void;
        fn CFRunLoopRunInMode(mode: *const c_void, seconds: f64, return_after: u8) -> i32;
    }

    /// A CoreMIDI client with a notification callback; the notification
    /// wakes the run loop so the next port scan sees the change.
    pub fn client() -> Option<Client> {
        Client::new_with_notifications("Daruma", |_: &coremidi::Notification| {}).ok()
    }

    /// Service CoreMIDI notifications for up to two seconds. Returns early
    /// when a notification arrives, so a hot-plug is picked up at once.
    pub fn wait() {
        unsafe {
            CFRunLoopRunInMode(kCFRunLoopDefaultMode, 2.0, 0);
        }
    }
}

#[cfg(target_os = "macos")]
fn wait_for_ports() {
    notify::wait();
}

#[cfg(not(target_os = "macos"))]
fn wait_for_ports() {
    std::thread::sleep(std::time::Duration::from_secs(2));
}

/// Compare the ports the system lists now with the open connections. Returns
/// the port names to open and the names to close: a vanished port is closed,
/// and a port that appears again after an unplug is opened fresh.
fn port_changes(available: &[String], live: &[String]) -> (Vec<String>, Vec<String>) {
    use std::collections::HashMap;
    let mut live_counts: HashMap<&str, usize> = HashMap::new();
    for name in live {
        *live_counts.entry(name.as_str()).or_insert(0) += 1;
    }
    // Match available ports against open connections one for one.
    let mut claimed: HashMap<&str, usize> = HashMap::new();
    let mut open = Vec::new();
    for name in available {
        let c = claimed.entry(name.as_str()).or_insert(0);
        if *c < *live_counts.get(name.as_str()).unwrap_or(&0) {
            *c += 1;
        } else {
            open.push(name.clone());
        }
    }
    // Connections still unmatched after that are stale and close.
    let mut seen: HashMap<&str, usize> = HashMap::new();
    let mut close = Vec::new();
    for name in live {
        let n = seen.entry(name.as_str()).or_insert(0);
        *n += 1;
        if *n > *claimed.get(name.as_str()).unwrap_or(&0) {
            close.push(name.clone());
        }
    }
    (open, close)
}

/// Probe the system's input ports and open or close connections so `live`
/// matches exactly what is connected now. `MidiInput::connect` consumes its
/// `MidiInput`, so each newly opened port gets its own fresh handle.
fn scan_ports(live: &mut Vec<(String, midir::MidiInputConnection<()>)>) {
    let probe = match midir::MidiInput::new("Daruma") {
        Ok(i) => i,
        Err(e) => {
            println!("[edo-host] MIDI unavailable: {e}");
            return;
        }
    };
    // A vanished endpoint can linger briefly in CoreMIDI's port list with no
    // readable name; skip it so it is not retried every scan as "MIDI input".
    let available: Vec<String> = probe
        .ports()
        .iter()
        .filter_map(|port| probe.port_name(port).ok())
        .collect();
    drop(probe);
    let live_names: Vec<String> = live.iter().map(|(name, _)| name.clone()).collect();
    let (open, close) = port_changes(&available, &live_names);
    for name in close {
        if let Some(pos) = live.iter().position(|(n, _)| *n == name) {
            let (_, conn) = live.remove(pos);
            drop(conn);
            println!("[edo-host] MIDI disconnected: {name}");
        }
    }
    for name in open {
        match open_port(&name) {
            Ok(conn) => {
                println!("[edo-host] MIDI in: {name}");
                live.push((name, conn));
            }
            Err(e) => println!("[edo-host] MIDI open failed: {e}"),
        }
    }
    let mut names: Vec<String> = Vec::new();
    for (name, _) in live.iter() {
        if !names.iter().any(|n| n == name) {
            names.push(name.clone());
        }
    }
    if let Ok(mut n) = NAMES.lock() {
        *n = names;
    }
}

/// Connect one input port by name.
fn open_port(target: &str) -> Result<midir::MidiInputConnection<()>, String> {
    let input = midir::MidiInput::new("Daruma").map_err(|e| e.to_string())?;
    let port = {
        let ports = input.ports();
        ports
            .into_iter()
            .find(|port| input.port_name(port).ok().as_deref() == Some(target))
    };
    let Some(port) = port else {
        return Err(format!("{target} is no longer connected"));
    };
    let dev = target.to_string();
    input
        .connect(
            &port,
            "daruma-in",
            move |_stamp, message, _| handle(message, &dev),
            (),
        )
        .map_err(|e| e.to_string())
}

/// Turn one raw MIDI message into an event. Clock, pitch bend and aftertouch
/// are not part of note entry yet, so they return `None`.
fn event_from(message: &[u8], dev: &str) -> Option<MidiEvent> {
    let &status = message.first()?;
    let &note = message.get(1)?;
    let value = *message.get(2).unwrap_or(&0);
    let event = match status & 0xf0 {
        0x90 => MidiEvent {
            up: value == 0,
            note,
            vel: value as f32 / 127.0,
            cc: None,
            dev: dev.to_string(),
        },
        0x80 => MidiEvent {
            up: true,
            note,
            vel: 0.0,
            cc: None,
            dev: dev.to_string(),
        },
        0xb0 => MidiEvent {
            up: false,
            note,
            vel: value as f32 / 127.0,
            cc: Some(note),
            dev: dev.to_string(),
        },
        _ => return None,
    };
    Some(event)
}

fn handle(message: &[u8], dev: &str) {
    let Some(event) = event_from(message, dev) else {
        return;
    };
    if let Ok(mut f) = feed().lock() {
        f.push(event);
    }
}

/// The socket message for one controller event, sent to every connected app.
/// It keeps the original host shape (no channel field), so a binding learned
/// from the host uses channel 0 exactly as the HTML app does.
pub fn socket_message(event: &MidiEvent) -> Value {
    if event.cc.is_some() {
        json!({
            "t": "midi",
            "k": "cc",
            "cc": event.note,
            "val": event.vel,
            "dev": event.dev,
        })
    } else {
        json!({
            "t": "midi",
            "k": if event.up { "off" } else { "on" },
            "note": event.note,
            "vel": event.vel,
            "dev": event.dev,
        })
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn note_and_cc_events_carry_their_port_name() {
        let on = event_from(&[0x90, 60, 100], "Keystation").unwrap();
        assert!(!on.up);
        assert_eq!(on.note, 60);
        assert!((on.vel - 100.0 / 127.0).abs() < 1e-6);
        assert_eq!(on.cc, None);
        assert_eq!(on.dev, "Keystation");

        // Note-on with velocity zero is a note-off, as in MIDI.
        let zero = event_from(&[0x90, 60, 0], "Keystation").unwrap();
        assert!(zero.up);
        assert_eq!(zero.note, 60);

        let off = event_from(&[0x81, 64, 0], "Pad Controller").unwrap();
        assert!(off.up);
        assert_eq!(off.note, 64);
        assert_eq!(off.dev, "Pad Controller");

        let cc = event_from(&[0xb0, 1, 127], "Keystation").unwrap();
        assert!(!cc.up);
        assert_eq!(cc.cc, Some(1));
        assert_eq!(cc.note, 1);
        assert!((cc.vel - 1.0).abs() < 1e-6);
        assert_eq!(cc.dev, "Keystation");
    }

    #[test]
    fn socket_messages_carry_kind_value_and_port() {
        let on = event_from(&[0x92, 64, 100], "Keystation").unwrap();
        let msg = socket_message(&on);
        assert_eq!(msg["t"], "midi");
        assert_eq!(msg["k"], "on");
        assert_eq!(msg["note"], 64);
        assert_eq!(msg["dev"], "Keystation");
        assert!(msg.get("ch").is_none());
        assert!((msg["vel"].as_f64().unwrap() - 100.0 / 127.0).abs() < 1e-6);

        let off = event_from(&[0x83, 64, 0], "Pad").unwrap();
        assert_eq!(socket_message(&off)["k"], "off");

        let cc = event_from(&[0xb5, 74, 32], "Pad").unwrap();
        let msg = socket_message(&cc);
        assert_eq!(msg["k"], "cc");
        assert_eq!(msg["cc"], 74);
        assert!((msg["val"].as_f64().unwrap() - 32.0 / 127.0).abs() < 1e-6);
    }

    #[test]
    fn other_midi_messages_are_ignored() {
        assert!(event_from(&[], "Keys").is_none());
        assert!(event_from(&[0x90], "Keys").is_none());
        assert!(event_from(&[0xf8], "Keys").is_none());
        assert!(event_from(&[0xe0, 64], "Keys").is_none());
        assert!(event_from(&[0xd0, 64], "Keys").is_none());
    }

    #[test]
    fn every_window_receives_the_same_events() {
        let mut feed = Feed::new();
        let mut a = feed.end();
        let mut b = feed.end();
        feed.push(event_from(&[0x90, 60, 90], "Keys").unwrap());
        feed.push(event_from(&[0x80, 60, 0], "Keys").unwrap());
        let first = feed.since(&mut a);
        assert_eq!(first.len(), 2);
        assert_eq!(first[0].note, 60);
        assert!(!first[0].up);
        assert!(first[1].up);
        // The second window sees the same two events, not an empty queue.
        let second = feed.since(&mut b);
        assert_eq!(second.len(), 2);
        assert_eq!(second[0].note, 60);
        assert!(feed.since(&mut a).is_empty());
        // A cursor created now starts after the old events.
        let mut late = feed.end();
        feed.push(event_from(&[0x90, 64, 80], "Keys").unwrap());
        let fresh = feed.since(&mut late);
        assert_eq!(fresh.len(), 1);
        assert_eq!(fresh[0].note, 64);
    }

    #[test]
    fn port_scan_opens_new_ports_and_reopens_reconnected_ones() {
        let names = |list: &[&str]| list.iter().map(|s| s.to_string()).collect::<Vec<_>>();
        // First scan: two controllers, nothing open yet.
        let (open, close) = port_changes(&names(&["Keys", "Pad"]), &[]);
        assert_eq!(open, names(&["Keys", "Pad"]));
        assert!(close.is_empty());
        // Both open: nothing to do.
        let (open, close) = port_changes(&names(&["Keys", "Pad"]), &names(&["Keys", "Pad"]));
        assert!(open.is_empty());
        assert!(close.is_empty());
        // The pad is unplugged: its connection closes, no reopen.
        let (open, close) = port_changes(&names(&["Keys"]), &names(&["Keys", "Pad"]));
        assert!(open.is_empty());
        assert_eq!(close, names(&["Pad"]));
        // It comes back: the stale name is open again.
        let (open, close) = port_changes(&names(&["Keys", "Pad"]), &names(&["Keys"]));
        assert_eq!(open, names(&["Pad"]));
        assert!(close.is_empty());
        // Reconnecting after a full disconnect works the same way.
        let (open, close) = port_changes(&names(&["Keys"]), &[]);
        assert_eq!(open, names(&["Keys"]));
        assert!(close.is_empty());
        // Same-named ports are counted one for one.
        let (open, close) = port_changes(&names(&["Keys", "Keys"]), &names(&["Keys"]));
        assert_eq!(open, names(&["Keys"]));
        assert!(close.is_empty());
        let (open, close) = port_changes(&names(&["Keys"]), &names(&["Keys", "Keys"]));
        assert!(open.is_empty());
        assert_eq!(close, names(&["Keys"]));
    }

    #[test]
    fn the_log_stays_bounded_and_old_cursors_catch_up() {
        let mut feed = Feed::new();
        let mut cursor = feed.end();
        for i in 0..(Feed::CAP + 10) {
            feed.push(event_from(&[0x90, (i % 128) as u8, 100], "Keys").unwrap());
        }
        let got = feed.since(&mut cursor);
        assert_eq!(got.len(), Feed::CAP);
        assert!(feed.since(&mut cursor).is_empty());
    }
}
