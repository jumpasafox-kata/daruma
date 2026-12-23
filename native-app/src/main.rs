//! Daruma Native — the Rust desktop app forked from the HTML interface.
//!
//! The native app edits the same `.drmi` projects and plays them through the
//! same `edo-host` audio process. It is its own crate and binary, so the web
//! app can keep shipping separately.

mod model;

use eframe::egui;
use model::{schedule_song, Project, RowMark};
use serde_json::{json, Value};
use std::net::{SocketAddr, TcpStream};
use std::path::PathBuf;
use std::sync::mpsc::{self, Receiver, Sender};
use std::time::{Duration, Instant};

const PREROLL_FRAMES: f64 = 2400.0;

struct HostJob {
    messages: Vec<Value>,
}

/// The worker talks WebSocket to the running audio host. The native app does
/// not need a timer pump: scheduled note events carry their frame.
struct HostLink {
    tx: Sender<HostJob>,
    rx: Receiver<String>,
}

impl HostLink {
    fn new(ctx: &egui::Context) -> HostLink {
        let (tx, jobs) = mpsc::channel::<HostJob>();
        let (status_tx, rx) = mpsc::channel::<String>();
        let ctx = ctx.clone();
        std::thread::spawn(move || {
            let mut socket: Option<tungstenite::WebSocket<TcpStream>> = None;
            while let Ok(job) = jobs.recv() {
                if socket.is_none() {
                    match connect_host() {
                        Ok(ws) => {
                            let _ = status_tx.send("audio host connected".into());
                            socket = Some(ws);
                        }
                        Err(e) => {
                            let _ = status_tx.send(format!(
                                "audio host not reachable ({e}) — start it with `bun run host`"
                            ));
                            ctx.request_repaint();
                            continue;
                        }
                    }
                }
                let mut failed = false;
                if let Some(ws) = socket.as_mut() {
                    for message in &job.messages {
                        let text = message.to_string();
                        if ws
                            .send(tungstenite::Message::Text(text))
                            .is_err()
                        {
                            failed = true;
                            break;
                        }
                    }
                    let _ = ws.flush();
                }
                if failed {
                    socket = None;
                    let _ = status_tx.send("audio host disconnected".into());
                }
                ctx.request_repaint();
            }
        });
        HostLink { tx, rx }
    }

    fn send(&self, messages: Vec<Value>) {
        let _ = self.tx.send(HostJob { messages });
    }

    fn status(&self) -> Option<String> {
        let mut last = None;
        while let Ok(msg) = self.rx.try_recv() {
            last = Some(msg);
        }
        last
    }
}

fn connect_host() -> Result<tungstenite::WebSocket<TcpStream>, String> {
    let mut last = String::new();
    for port in [8767u16, 8766u16] {
        let url = format!("ws://127.0.0.1:{port}");
        let addr: SocketAddr = format!("127.0.0.1:{port}")
            .parse()
            .map_err(|e: std::net::AddrParseError| e.to_string())?;
        let stream = match TcpStream::connect_timeout(&addr, Duration::from_millis(600)) {
            Ok(s) => s,
            Err(e) => {
                last = e.to_string();
                continue;
            }
        };
        match tungstenite::client(&url, stream) {
            Ok((ws, _)) => return Ok(ws),
            Err(e) => last = e.to_string(),
        }
    }
    Err(last)
}

fn note_label(note: Option<f64>, inst: Option<u64>, vol: Option<u64>) -> String {
    match note {
        Some(n) => format!(
            "{:3} {:1X} {:02X}",
            n.round() as i64,
            inst.unwrap_or(0).min(15),
            vol.unwrap_or(0).min(0x7f)
        ),
        None => "--- -- --".into(),
    }
}

struct NativeApp {
    project: Project,
    path: Option<PathBuf>,
    pattern: usize,
    cursor_row: usize,
    cursor_track: usize,
    octave: i32,
    instrument: usize,
    status: String,
    host: HostLink,
    playing: bool,
    play_started: Option<Instant>,
    marks: Vec<RowMark>,
    dirty: bool,
}

impl NativeApp {
    fn new(ctx: &egui::Context, project: Project, path: Option<PathBuf>) -> NativeApp {
        NativeApp {
            project,
            path,
            pattern: 0,
            cursor_row: 0,
            cursor_track: 0,
            octave: 4,
            instrument: 0,
            status: "Ready".into(),
            host: HostLink::new(ctx),
            playing: false,
            play_started: None,
            marks: Vec::new(),
            dirty: false,
        }
    }

    fn open_dialog(&mut self) {
        let Some(path) = rfd::FileDialog::new()
            .add_filter("Daruma project", &["drmi", "drma", "json"])
            .pick_file()
        else {
            return;
        };
        self.open_path(path);
    }

    fn open_path(&mut self, path: PathBuf) {
        match Project::load(&path) {
            Ok(project) => {
                self.project = project;
                self.path = Some(path);
                self.pattern = 0;
                self.cursor_row = 0;
                self.cursor_track = 0;
                self.dirty = false;
                self.stop();
                self.status = format!(
                    "Opened {} ({} patterns, {} tracks)",
                    self.project.title(),
                    self.project.pattern_count(),
                    self.project.track_count_song()
                );
            }
            Err(e) => self.status = format!("Open failed: {e}"),
        }
    }

    fn save(&mut self, save_as: bool) {
        let path = if !save_as && self.path.is_some() {
            self.path.clone().unwrap()
        } else {
            let default_name = format!("{}.drmi", self.project.title());
            let Some(path) = rfd::FileDialog::new()
                .add_filter("Daruma project", &["drmi", "drma"])
                .set_file_name(&default_name)
                .save_file()
            else {
                return;
            };
            path
        };
        match self.project.save(&path) {
            Ok(()) => {
                self.path = Some(path);
                self.dirty = false;
                self.status = "Saved".into();
            }
            Err(e) => self.status = format!("Save failed: {e}"),
        }
    }

    fn stop(&mut self) {
        self.playing = false;
        self.play_started = None;
        self.marks.clear();
        if self.host.tx.send(HostJob {
            messages: vec![json!({"t": "panic"}), json!({"t": "stop"})],
        }).is_err()
        {
            self.status = "audio host worker stopped".into();
        }
    }

    fn play(&mut self) {
        if self.project.pattern_count() == 0 {
            self.status = "No pattern to play".into();
            return;
        }
        let mut order = self.project.order();
        if order.is_empty() {
            return;
        }
        if order.iter().any(|p| *p >= self.project.pattern_count()) {
            order.retain(|p| *p < self.project.pattern_count());
        }
        let (events, marks, total) = schedule_song(&self.project, 48_000.0, 0);
        // Stop any previous run, then send the setup and start, then the
        // frame-stamped notes.
        let mut all = vec![json!({"t": "panic"}), json!({"t": "stop"})];
        all.extend(events);
        all.push(json!({"t": "start"}));
        self.host.send(all);
        self.marks = marks;
        self.playing = true;
        self.play_started = Some(Instant::now());
        self.status = format!(
            "Playing {} rows ({:.1} s)",
            self.project.order().len(),
            total as f64 / 48_000.0
        );
    }

    /// The order slot and row under the playhead, from wall time.
    fn playhead(&self) -> Option<(usize, usize)> {
        if !self.playing {
            return None;
        }
        let started = self.play_started?;
        let frame = ((started.elapsed().as_secs_f64() - 0.05).max(0.0) * 48_000.0 + PREROLL_FRAMES) as u64;
        let mark = self
            .marks
            .iter()
            .rev()
            .find(|m| m.frame <= frame)
            .or_else(|| self.marks.first())?;
        Some((mark.order, mark.row))
    }

    /// Write a note from the computer-keyboard map at the cursor.
    fn type_note(&mut self, semitone: i32) {
        let dpo = self.project.degrees_per_octave();
        let semis_in_octave = (dpo / 12.0).max(1.0);
        let degree =
            (self.octave as f64 * dpo + (semitone as f64 * semis_in_octave).round()).round();
        // Tracker notes are degree numbers.
        let pattern = self.pattern;
        let row = self.cursor_row;
        let track = self.cursor_track;
        let inst = self.instrument as u64;
        if self.project.set_note(pattern, row, track, degree, inst) {
            self.dirty = true;
            let rows = self.project.pattern_rows(pattern);
            if rows > 0 {
                self.cursor_row = (self.cursor_row + 1) % rows;
            }
        }
    }

    fn handle_keys(&mut self, ctx: &egui::Context) {
        if ctx.wants_keyboard_input() || self.project.pattern_count() == 0 {
            return;
        }
        let rows = self.project.pattern_rows(self.pattern);
        let tracks = self.project.track_count(self.pattern).max(1);
        let mut typed: Vec<i32> = Vec::new();
        let mut command: Option<&'static str> = None;
        ctx.input(|input| {
            for event in &input.events {
                let egui::Event::Key { key, pressed: true, .. } = event else {
                    continue;
                };
                match key {
                    egui::Key::ArrowUp => self.cursor_row = self.cursor_row.saturating_sub(1),
                    egui::Key::ArrowDown => {
                        if self.cursor_row + 1 < rows {
                            self.cursor_row += 1;
                        }
                    }
                    egui::Key::PageUp => self.cursor_row = self.cursor_row.saturating_sub(16),
                    egui::Key::PageDown => self.cursor_row = (self.cursor_row + 16) % rows.max(1),
                    egui::Key::Home => self.cursor_row = 0,
                    egui::Key::End => self.cursor_row = rows.saturating_sub(1),
                    egui::Key::ArrowLeft => self.cursor_track = self.cursor_track.saturating_sub(1),
                    egui::Key::ArrowRight => {
                        if self.cursor_track + 1 < tracks {
                            self.cursor_track += 1;
                        }
                    }
                    egui::Key::Tab => self.cursor_track = (self.cursor_track + 1) % tracks,
                    egui::Key::Enter => self.cursor_row = (self.cursor_row + 1) % rows.max(1),
                    egui::Key::Backspace | egui::Key::Delete => {
                        let (p, r, t) = (self.pattern, self.cursor_row, self.cursor_track);
                        if self.project.clear_note(p, r, t) {
                            self.dirty = true;
                        }
                    }
                    egui::Key::Space => command = Some("toggle"),
                    egui::Key::Minus => self.octave = (self.octave - 1).max(0),
                    egui::Key::Equals => self.octave = (self.octave + 1).min(9),
                    _ => {
                        if let Some(semi) = key_semitone(*key) {
                            typed.push(semi);
                        }
                    }
                }
            }
        });
        for semi in typed {
            self.type_note(semi);
        }
        if command == Some("toggle") {
            if self.playing {
                self.stop();
            } else {
                self.play();
            }
        }
    }
}

fn key_semitone(key: egui::Key) -> Option<i32> {
    use egui::Key::*;
    let lower = [Z, S, X, D, C, V, G, B, H, N, J, M];
    if let Some(i) = lower.iter().position(|k| *k == key) {
        return Some(i as i32);
    }
    let upper = [Q, Num2, W, Num3, E, R, Num5, T, Num6, Y, Num7, U];
    if let Some(i) = upper.iter().position(|k| *k == key) {
        return Some(12 + i as i32);
    }
    None
}

impl eframe::App for NativeApp {
    fn update(&mut self, ctx: &egui::Context, _frame: &mut eframe::Frame) {
        if let Some(msg) = self.host.status() {
            self.status = msg;
        }
        if self.playing {
            ctx.request_repaint_after(Duration::from_millis(50));
        }
        self.handle_keys(ctx);

        egui::TopBottomPanel::top("top").show(ctx, |ui| {
            ui.horizontal_wrapped(|ui| {
                if ui.button("Open…").on_hover_text("Open a .drmi project").clicked() {
                    self.open_dialog();
                }
                if ui.button("Save").clicked() {
                    self.save(false);
                }
                if ui.button("Save As…").clicked() {
                    self.save(true);
                }
                ui.separator();
                let title = self.project.title();
                let dirty = if self.dirty { "*" } else { "" };
                ui.label(egui::RichText::new(format!("{title}{dirty}")).strong());
                ui.separator();
                ui.label("BPM");
                let mut bpm = self.project.bpm();
                if ui
                    .add(egui::DragValue::new(&mut bpm).speed(1.0).range(20.0..=999.0))
                    .changed()
                {
                    self.project.set_bpm(bpm);
                    self.dirty = true;
                }
                ui.label("Speed");
                let mut speed = self.project.speed();
                if ui
                    .add(egui::DragValue::new(&mut speed).speed(0.1).range(1.0..=24.0))
                    .changed()
                {
                    self.project.set_speed(speed);
                    self.dirty = true;
                }
                ui.separator();
                let play_text = if self.playing { "Stop" } else { "Play" };
                if ui.button(play_text).clicked() {
                    if self.playing {
                        self.stop();
                    } else {
                        self.play();
                    }
                }
                ui.label(format!("Oct {}", self.octave));
            });
        });

        egui::TopBottomPanel::bottom("status").show(ctx, |ui| {
            ui.horizontal(|ui| {
                ui.label(&self.status);
                if let Some(path) = &self.path {
                    ui.separator();
                    ui.label(path.display().to_string());
                }
            });
        });

        egui::SidePanel::left("side").resizable(true).default_width(220.0).show(ctx, |ui| {
            ui.heading("Daruma Native");
            ui.label(format!("Tuning: {}", self.project.tuning_name()));
            ui.separator();
            ui.label("Instruments");
            for i in 0..self.project.instrument_count() {
                let name = self.project.instrument_name(i);
                let selected = self.instrument == i;
                if ui.selectable_label(selected, format!("{i:02X} {name}")).clicked() {
                    self.instrument = i;
                }
            }
            ui.separator();
            ui.label("Order");
            let order = self.project.order();
            egui::ScrollArea::vertical().max_height(220.0).show(ui, |ui| {
                for (i, pat) in order.iter().enumerate() {
                    ui.label(format!("{i:02}  {}", self.project.pattern_name(*pat)));
                }
            });
        });

        egui::CentralPanel::default().show(ctx, |ui| {
            ui.horizontal(|ui| {
                ui.label("Pattern");
                let count = self.project.pattern_count();
                let current = self.project.pattern_name(self.pattern);
                egui::ComboBox::from_id_salt("pattern")
                    .selected_text(format!("{} — {}", self.pattern, current))
                    .show_ui(ui, |ui| {
                        for i in 0..count {
                            let name = self.project.pattern_name(i);
                            if ui
                                .selectable_value(&mut self.pattern, i, format!("{i} — {name}"))
                                .changed()
                            {
                                self.cursor_row = 0;
                                self.cursor_track = 0;
                            }
                        }
                    });
                ui.label("Keys: Z–M / Q–U notes, arrows move, Space play, Backspace clear");
            });
            ui.separator();

            let rows = self.project.pattern_rows(self.pattern);
            let tracks = self.project.track_count(self.pattern);
            let playhead = self.playhead();
            let mut click: Option<(usize, usize)> = None;

            egui::ScrollArea::both().auto_shrink([false, false]).show(ui, |ui| {
                egui::Grid::new("tracker")
                    .spacing([10.0, 1.0])
                    .show(ui, |ui| {
                        // Track headers.
                        ui.label(egui::RichText::new("Row").monospace().strong());
                        for tr in 0..tracks {
                            ui.label(
                                egui::RichText::new(self.project.track_name(tr))
                                    .monospace()
                                    .strong(),
                            );
                        }
                        ui.end_row();
                        for row in 0..rows {
                            let at_playhead = playhead.is_some_and(|(_, r)| r == row);
                            let row_label = if at_playhead {
                                format!("▶ {:02X}", row)
                            } else {
                                format!("  {:02X}", row)
                            };
                            ui.label(egui::RichText::new(row_label).monospace());
                            for tr in 0..tracks {
                                let note = self.project.cell_note(self.pattern, row, tr);
                                let inst = self.project.cell_inst(self.pattern, row, tr);
                                let vol = self.project.cell_vol(self.pattern, row, tr);
                                let text = note_label(note, inst, vol);
                                let selected = row == self.cursor_row && tr == self.cursor_track;
                                let fill = if selected {
                                    egui::Color32::from_rgb(60, 110, 200)
                                } else if note.is_some() {
                                    egui::Color32::from_rgb(40, 70, 40)
                                } else {
                                    egui::Color32::from_rgb(28, 28, 32)
                                };
                                let color = if selected {
                                    egui::Color32::WHITE
                                } else if note.is_some() {
                                    egui::Color32::from_rgb(240, 170, 90)
                                } else {
                                    egui::Color32::from_rgb(140, 140, 150)
                                };
                                let button = egui::Button::new(
                                    egui::RichText::new(text).monospace().color(color),
                                )
                                .fill(fill)
                                .min_size(egui::vec2(86.0, 18.0));
                                if ui.add(button).clicked() {
                                    click = Some((row, tr));
                                }
                            }
                            ui.end_row();
                        }
                    });
            });
            if let Some((row, tr)) = click {
                self.cursor_row = row;
                self.cursor_track = tr;
            }
        });
    }
}

fn empty_project() -> Project {
    let empty_cell = json!({ "note": null, "inst": null, "vol": null, "fx": null });
    let rows: Vec<Value> = (0..32).map(|_| json!([empty_cell.clone()])).collect();
    Project {
        json: json!({
            "title": "Empty",
            "bpm": 125, "speed": 6,
            "tuning": { "name": "12-EDO", "divisions": 12, "periodCents": 1200, "rootHz": 16.351597831287414, "steps": null },
            "tracks": [ { "name": "Track 1", "gain": 1, "voices": 4 } ],
            "instruments": [ { "name": "Instrument 1", "wave": "saw", "attack": 0.005, "decay": 0.2, "sustain": 0.5, "release": 0.2, "cutoff": 4000, "res": 0.2, "gain": 0.8, "pan": 0.5 } ],
            "patterns": [ { "name": "Pattern 1", "lines": 32, "rows": rows } ],
            "order": [0]
        }),
    }
}

fn main() {
    let args: Vec<String> = std::env::args().collect();
    let flag_value = |name: &str| -> Option<String> {
        args.iter()
            .position(|a| a == name)
            .and_then(|i| args.get(i + 1))
            .cloned()
    };
    if args.iter().any(|a| a == "--help" || a == "-h") {
        println!(
            "daruma-native — native Rust desktop app for Daruma\n\n\
             USAGE:\n  daruma-native [--open FILE.drmi]\n  daruma-native --check FILE.drmi\n\n\
             The audio host (edo-host) must run for playback: `bun run host`."
        );
        return;
    }
    if args.get(1).map(|s| s.as_str()) == Some("--check") {
        let Some(path) = args.get(2) else {
            eprintln!("usage: daruma-native --check FILE.drmi");
            std::process::exit(2);
        };
        match Project::load(std::path::Path::new(path)) {
            Ok(p) => {
                println!(
                    "daruma-native: {} — {} patterns, {} tracks, {} instruments, {} {}",
                    p.title(),
                    p.pattern_count(),
                    p.track_count_song(),
                    p.instrument_count(),
                    p.tuning_name(),
                    if p.order().is_empty() { "no order" } else { "order present" }
                );
            }
            Err(e) => {
                eprintln!("daruma-native: {e}");
                std::process::exit(1);
            }
        }
        return;
    }
    let open = flag_value("--open").map(PathBuf::from);
    let (initial, initial_path) = match open {
        Some(path) => match Project::load(&path) {
            Ok(p) => (p, Some(path)),
            Err(e) => {
                eprintln!("daruma-native: {e}");
                std::process::exit(1);
            }
        },
        None => {
            let demo = PathBuf::from(env!("CARGO_MANIFEST_DIR")).join("../docs/Techno 01.drmi");
            match Project::load(&demo) {
                Ok(p) => (p, Some(demo)),
                Err(_) => (empty_project(), None),
            }
        }
    };

    let options = eframe::NativeOptions {
        viewport: egui::ViewportBuilder::default()
            .with_inner_size([1280.0, 800.0])
            .with_min_inner_size([900.0, 560.0])
            .with_title("Daruma Native"),
        ..Default::default()
    };
    if let Err(e) = eframe::run_native(
        "Daruma Native",
        options,
        Box::new(|cc| Ok(Box::new(NativeApp::new(&cc.egui_ctx, initial, initial_path)))),
    ) {
        eprintln!("daruma-native: {e}");
        std::process::exit(1);
    }
}
