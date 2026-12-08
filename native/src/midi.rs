//! MIDI input from the machine's controllers.
//!
//! The macOS webview has no Web MIDI, so the host owns the ports and hands note
//! events to the app over the same socket it already streams meters and scopes
//! on. Ports are (re)opened every couple of seconds, so a controller plugged in
//! after launch is picked up without a restart.

use std::sync::atomic::{AtomicBool, Ordering};
use std::sync::Mutex;

#[derive(Clone, Copy)]
pub struct MidiEvent {
    pub up: bool,
    /// Note number, or the controller number for a CC event.
    pub note: u8,
    /// Velocity 0..1, or the controller value 0..1 for a CC event.
    pub vel: f32,
    /// `Some(controller)` marks a control-change event rather than a note.
    pub cc: Option<u8>,
}

static QUEUE: Mutex<Vec<MidiEvent>> = Mutex::new(Vec::new());
static NAMES: Mutex<Vec<String>> = Mutex::new(Vec::new());
static STARTED: AtomicBool = AtomicBool::new(false);

/// Open the input thread once; later calls do nothing.
pub fn start() {
    if STARTED.swap(true, Ordering::SeqCst) {
        return;
    }
    std::thread::spawn(run);
}

/// Everything that arrived since the last call, oldest first.
pub fn drain() -> Vec<MidiEvent> {
    match QUEUE.lock() {
        Ok(mut q) => q.drain(..).collect(),
        Err(_) => Vec::new(),
    }
}

/// Names of the controllers that are open, for the app's status line.
pub fn names() -> Vec<String> {
    NAMES.lock().map(|n| n.clone()).unwrap_or_default()
}

fn run() {
    // Connections must stay alive: dropping one closes its port.
    let mut live: Vec<midir::MidiInputConnection<()>> = Vec::new();
    let mut opened: Vec<String> = Vec::new();
    loop {
        open_new_ports(&mut opened, &mut live);
        std::thread::sleep(std::time::Duration::from_secs(2));
    }
}

/// Connect to the first port that is not open yet. `MidiInput::connect` takes
/// the input by value, so this does one port per call rather than a list.
fn open_new_ports(opened: &mut Vec<String>, live: &mut Vec<midir::MidiInputConnection<()>>) {
    let input = match midir::MidiInput::new("Daruma") {
        Ok(i) => i,
        Err(e) => {
            println!("[edo-host] MIDI unavailable: {e}");
            return;
        }
    };
    let ports = input.ports();
    let mut target = None;
    for port in ports {
        let name = input
            .port_name(&port)
            .unwrap_or_else(|_| "MIDI input".into());
        if !opened.iter().any(|o| *o == name) {
            target = Some((port, name));
            break;
        }
    }
    let Some((port, name)) = target else { return };
    let label = name.clone();
    match input.connect(
        &port,
        "daruma-in",
        move |_stamp, message, _| handle(message),
        (),
    ) {
        Ok(conn) => {
            println!("[edo-host] MIDI in: {name}");
            if let Ok(mut n) = NAMES.lock() {
                if !n.iter().any(|x| *x == name) {
                    n.push(name.clone());
                }
            }
            opened.push(label);
            live.push(conn);
        }
        Err(e) => println!("[edo-host] MIDI open failed: {e}"),
    }
}

fn handle(message: &[u8]) {
    let Some(&status) = message.first() else {
        return;
    };
    let Some(&note) = message.get(1) else { return };
    let value = *message.get(2).unwrap_or(&0);
    let event = match status & 0xf0 {
        0x90 => MidiEvent {
            up: value == 0,
            note,
            vel: value as f32 / 127.0,
            cc: None,
        },
        0x80 => MidiEvent {
            up: true,
            note,
            vel: 0.0,
            cc: None,
        },
        0xb0 => MidiEvent {
            up: false,
            note,
            vel: value as f32 / 127.0,
            cc: Some(note),
        },
        // Clock, pitch bend and aftertouch are not part of note entry yet.
        _ => return,
    };
    if let Ok(mut q) = QUEUE.lock() {
        // A stuck queue would only mean a stale app; keep it bounded anyway.
        if q.len() < 512 {
            q.push(event);
        }
    }
}
