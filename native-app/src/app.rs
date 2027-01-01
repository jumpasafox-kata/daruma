//! Core state, transport, history and keyboard handling for Daruma Rusty.

mod boards;
mod chordfigure;
mod chordlibrary;
mod chordwheel;
mod fxfig;
mod inspector;
mod keymap;
mod menu;
mod midi;
mod panels;
mod pianokeys;
mod rhythm;
mod roll;
mod rusty_art;
mod sampler;
mod sampler_ui;
mod scale;
mod scopes;
mod spiral;
mod tuningeditor;
mod views;
mod voicefig;

use crate::i18n;
use crate::model::{chain_message, schedule_orders, Project, RowMark};
use crate::plugins::{self, PluginInfo, PluginSync};
use crate::theme::*;
use eframe::egui::{self, Align, Color32, Layout, RichText};
use serde_json::{json, Value};
use std::net::{SocketAddr, TcpStream};
use std::path::PathBuf;
use std::sync::mpsc::{self, Receiver, RecvTimeoutError, Sender};
use std::sync::{Arc, Mutex, OnceLock};
use std::time::{Duration, Instant};

pub(crate) const PREROLL_FRAMES: f64 = 2400.0;
/// The built-in song on the start screen. Compiled in from the docs folder so
/// the binary works from any directory and never writes to the doc file.
pub(crate) const TECHNO_01_JSON: &str = include_str!("../../docs/Techno 01.drmi");
/// The audio host reports one peak per instrument slot (`engine::MAX_INST`).
pub(crate) const HOST_PEAKS: usize = 16;

/// Facts about the start-screen demo, read from its embedded JSON once.
#[derive(Clone)]
pub(crate) struct DemoFacts {
    pub(crate) title: String,
    pub(crate) bpm: f64,
    pub(crate) tracks: usize,
    pub(crate) instruments: usize,
    pub(crate) patterns: usize,
}

pub(crate) fn builtin_demo_facts() -> DemoFacts {
    static FACTS: OnceLock<DemoFacts> = OnceLock::new();
    FACTS
        .get_or_init(|| {
            let v: Value = serde_json::from_str(TECHNO_01_JSON).unwrap_or(Value::Null);
            let count = |key: &str| {
                v.get(key)
                    .and_then(|x| x.as_array())
                    .map(|a| a.len())
                    .unwrap_or(0)
            };
            DemoFacts {
                title: v
                    .get("title")
                    .and_then(|x| x.as_str())
                    .unwrap_or("Techno 01")
                    .to_string(),
                bpm: v.get("bpm").and_then(|x| x.as_f64()).unwrap_or(132.0),
                tracks: count("tracks"),
                instruments: count("instruments"),
                patterns: count("patterns"),
            }
        })
        .clone()
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(crate) enum Tab {
    Pattern,
    Roll,
    Arranger,
    Mixer,
    Studio,
}

impl Tab {
    pub(crate) const ALL: [Tab; 5] = [
        Tab::Pattern,
        Tab::Roll,
        Tab::Arranger,
        Tab::Mixer,
        Tab::Studio,
    ];

    pub(crate) fn title(self) -> &'static str {
        match self {
            Tab::Pattern => "Pattern",
            Tab::Roll => "Piano Scroll",
            Tab::Arranger => "Arranger",
            Tab::Mixer => "Mixer",
            Tab::Studio => "Studio",
        }
    }
}

#[derive(Clone, Copy, PartialEq, Eq)]
pub(crate) enum InstTab {
    Sound,
    Inserts,
    Mod,
    Sampler,
}

impl InstTab {
    pub(crate) const ALL: [InstTab; 4] = [
        InstTab::Sound,
        InstTab::Inserts,
        InstTab::Mod,
        InstTab::Sampler,
    ];

    pub(crate) fn title(self) -> &'static str {
        match self {
            InstTab::Sound => "Sound",
            InstTab::Inserts => "FX",
            InstTab::Mod => "Mod",
            InstTab::Sampler => "Sampler",
        }
    }
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(crate) enum Field {
    Note,
    Inst,
    Vol,
    Fx,
}

/// The Pattern tab's block selection: a rectangle from the anchor to the
/// cursor. The two points are equal when no block is selected.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(crate) struct BlockSel {
    pub(crate) r0: usize,
    pub(crate) r1: usize,
    pub(crate) t0: usize,
    pub(crate) t1: usize,
}

impl BlockSel {
    pub(crate) fn rows(self) -> usize {
        self.r1 - self.r0 + 1
    }

    pub(crate) fn tracks(self) -> usize {
        self.t1 - self.t0 + 1
    }

    pub(crate) fn single(self) -> bool {
        self.r0 == self.r1 && self.t0 == self.t1
    }
}

/// What the start screen should do once unsaved work is confirmed for discard.
#[derive(Clone, PartialEq, Eq, Debug)]
pub(crate) enum WelcomeAction {
    NewProject,
    Open,
    /// Open a specific file sent by Finder's launcher or a second launch.
    OpenFile(PathBuf),
    Demo,
}

pub(crate) struct HostJob {
    messages: Vec<Value>,
}

/// Live output levels from the audio host: one linear peak per instrument,
/// the post-master peak and the host connection state.
#[derive(Clone, Default)]
pub(crate) struct HostMeters {
    pub(crate) peaks: [f32; HOST_PEAKS],
    pub(crate) master: f32,
    pub(crate) connected: bool,
    /// Port the WebSocket worker connected to, for restarting that host.
    pub(crate) port: Option<u16>,
    /// Last transport frame reported by the host; negative during the preroll.
    pub(crate) frame: i64,
    /// When the last `pos` frame report arrived, for interpolating between them.
    pub(crate) frame_at: Option<Instant>,
    pub(crate) host_playing: bool,
}

impl HostMeters {
    /// The host's transport frame now, interpolated from the last `pos`
    /// report while the host is playing. `None` without a fresh playing host.
    pub(crate) fn frame_now(&self, now: Instant) -> Option<f64> {
        if !self.connected || !self.host_playing {
            return None;
        }
        let at = self.frame_at?;
        Some(
            self.frame as f64
                + now.saturating_duration_since(at).as_secs_f64() * 48_000.0,
        )
    }
}

/// How many earlier XY windows the trail keeps. At the host's ~35 ms scope
/// interval this covers a little over a second, enough for the longest trail
/// (0.92) to fade out instead of ending in a hard edge.
pub(crate) const SCOPE_TRAIL_FRAMES: usize = 36;

/// One analysed window from the host's scope stream: the triggered mono trace,
/// the spectrum and the left/right pairs. Mirrors `native/src/scope.rs`.
#[derive(Clone, Default)]
pub(crate) struct ScopeFrame {
    pub(crate) sr: f32,
    pub(crate) wave: Vec<f32>,
    pub(crate) spec: Vec<f32>,
    pub(crate) xy: Vec<f32>,
    /// The left/right pairs of the last `SCOPE_TRAIL_FRAMES` windows, newest
    /// first, so the Lissajous figure can leave a fading trail behind it.
    pub(crate) past: Vec<Vec<f32>>,
}

/// What the socket worker shares with the UI for the live scope views.
#[derive(Default)]
pub(crate) struct HostStream {
    pub(crate) frame: Option<ScopeFrame>,
}

/// The worker talks WebSocket to the running audio host. Scheduled note events
/// carry their own frame, so no timer is needed. While the socket is open the
/// worker reads the host's ~35 ms `pos` messages (live peaks for the pattern
/// track meters, the mixer and the top-bar master meter) and its scope stream
/// (the waveform, XY figure and trace history for the scope cards).
pub(crate) struct HostLink {
    pub(crate) tx: Sender<HostJob>,
    rx: Receiver<String>,
    meters: Arc<Mutex<HostMeters>>,
    stream: Arc<Mutex<HostStream>>,
    /// Host replies other than meters and scope frames (plugin scan lists,
    /// parameter lists, editor answers, plugin state), drained by the UI.
    inbox: Arc<Mutex<Vec<Value>>>,
    /// What the host currently holds for plugin assignments and insert slots.
    sync: Arc<Mutex<PluginSync>>,
}

type HostSocket = tungstenite::WebSocket<TcpStream>;

/// A song's sample bank travels as one text message per sample. Long WAV
/// imports can be larger than tungstenite's defaults (16 MiB per frame, 64 MiB
/// per message); match the host's generous limit on this local link.
const MAX_WS_MESSAGE: usize = 1 << 30;

fn host_ws_config() -> tungstenite::protocol::WebSocketConfig {
    tungstenite::protocol::WebSocketConfig {
        max_message_size: Some(MAX_WS_MESSAGE),
        max_frame_size: Some(MAX_WS_MESSAGE),
        ..Default::default()
    }
}

/// Host ports tried in order, and how long to wait between reconnect tries.
const HOST_PORTS: [u16; 2] = [8767, 8766];
const HOST_RETRY: Duration = Duration::from_millis(1000);

fn set_host_connected(meters: &Arc<Mutex<HostMeters>>, on: bool) {
    if let Ok(mut m) = meters.lock() {
        m.connected = on;
        if !on {
            m.port = None;
            m.peaks = [0.0; HOST_PEAKS];
            m.master = 0.0;
            m.frame = 0;
            m.frame_at = None;
            m.host_playing = false;
        }
    }
}

/// Decode the standard base64 the host uses for scope frames. Padding and
/// line breaks are ignored. Returns `None` on a character outside the alphabet.
fn b64_decode(text: &str) -> Option<Vec<u8>> {
    let mut out = Vec::with_capacity(text.len() * 3 / 4);
    let mut acc = 0u32;
    let mut bits = 0u32;
    for c in text.bytes() {
        let v = match c {
            b'A'..=b'Z' => c - b'A',
            b'a'..=b'z' => c - b'a' + 26,
            b'0'..=b'9' => c - b'0' + 52,
            b'+' => 62,
            b'/' => 63,
            b'=' | b'\n' | b'\r' => continue,
            _ => return None,
        };
        acc = (acc << 6) | v as u32;
        bits += 6;
        if bits >= 8 {
            bits -= 8;
            out.push((acc >> bits) as u8);
        }
    }
    Some(out)
}

/// Decode one `{"t":"scope"}` frame into the shared stream state. The layout is
/// little-endian: `[wave i16][spec f32][xy i16]` with `n`, `bins` and `xy`
/// (pairs) telling the lengths, exactly as the host packs it.
fn absorb_scope(msg: &Value, stream: &Arc<Mutex<HostStream>>) -> bool {
    let n = msg.get("n").and_then(|v| v.as_u64()).unwrap_or(0) as usize;
    let bins = msg.get("bins").and_then(|v| v.as_u64()).unwrap_or(0) as usize;
    let pairs = msg.get("xy").and_then(|v| v.as_u64()).unwrap_or(0) as usize;
    if n == 0 || bins == 0 || pairs == 0 || n > 8192 || bins > 4096 || pairs > 4096 {
        return false;
    }
    let Some(data) = msg.get("d").and_then(|v| v.as_str()) else {
        return false;
    };
    let Some(bytes) = b64_decode(data) else {
        return false;
    };
    if bytes.len() < n * 2 + bins * 4 + pairs * 4 {
        return false;
    }
    let mut at = 0usize;
    let mut wave = Vec::with_capacity(n);
    for _ in 0..n {
        wave.push(i16::from_le_bytes([bytes[at], bytes[at + 1]]) as f32 / 32768.0);
        at += 2;
    }
    let mut spec = Vec::with_capacity(bins);
    for _ in 0..bins {
        spec.push(f32::from_le_bytes([
            bytes[at],
            bytes[at + 1],
            bytes[at + 2],
            bytes[at + 3],
        ]));
        at += 4;
    }
    let mut xy = Vec::with_capacity(pairs * 2);
    for _ in 0..pairs * 2 {
        xy.push(i16::from_le_bytes([bytes[at], bytes[at + 1]]) as f32 / 32768.0);
        at += 2;
    }
    let sr = msg.get("sr").and_then(|v| v.as_f64()).unwrap_or(48000.0) as f32;
    let Ok(mut st) = stream.lock() else {
        return false;
    };
    let mut past = Vec::with_capacity(SCOPE_TRAIL_FRAMES);
    if let Some(old) = st.frame.take() {
        past.push(old.xy);
        past.extend(old.past.into_iter().take(SCOPE_TRAIL_FRAMES - 1));
    }
    st.frame = Some(ScopeFrame {
        sr,
        wave,
        spec,
        xy,
        past,
    });
    true
}

/// Read one host message. Returns true when it carried meter or scope data.
/// Every other message (plugin scan lists, parameter replies, editor answers,
/// state blobs, log lines) is queued on `inbox` for the UI thread.
fn absorb_host_text(
    text: &str,
    meters: &Arc<Mutex<HostMeters>>,
    stream: &Arc<Mutex<HostStream>>,
    inbox: &Arc<Mutex<Vec<Value>>>,
) -> bool {
    let Ok(msg) = serde_json::from_str::<Value>(text) else {
        return false;
    };
    match msg.get("t").and_then(|t| t.as_str()) {
        Some("scope") => absorb_scope(&msg, stream),
        Some("pos") => {
            let Ok(mut m) = meters.lock() else {
                return false;
            };
            let mut any = false;
            if let Some(peaks) = msg.get("peaks").and_then(|p| p.as_array()) {
                for (i, slot) in m.peaks.iter_mut().enumerate() {
                    let v = peaks.get(i).and_then(|x| x.as_f64()).unwrap_or(0.0) as f32;
                    *slot = if v.is_finite() { v.max(0.0) } else { 0.0 };
                }
                any = true;
            }
            if let Some(master) = msg.get("masterPeak").and_then(|v| v.as_f64()) {
                let v = master as f32;
                m.master = if v.is_finite() { v.max(0.0) } else { 0.0 };
                any = true;
            }
            if let Some(frame) = msg.get("frame").and_then(|v| v.as_i64()) {
                m.frame = frame;
                m.frame_at = Some(Instant::now());
            }
            m.host_playing = msg.get("playing").and_then(|v| v.as_bool()).unwrap_or(false);
            any
        }
        Some(_) => {
            if let Ok(mut q) = inbox.lock() {
                if q.len() >= 512 {
                    q.remove(0);
                }
                q.push(msg);
            }
            false
        }
        None => false,
    }
}

fn clear_plugin_sync(sync: &Arc<Mutex<PluginSync>>) {
    if let Ok(mut s) = sync.lock() {
        s.clear();
    }
}

/// Send one job on the open socket. Returns false when there is no socket or
/// the send failed; the caller handles the lost link once.
fn deliver_job(socket: &mut Option<HostSocket>, job: &HostJob) -> bool {
    let Some(ws) = socket.as_mut() else {
        return false;
    };
    let mut failed = false;
    for message in &job.messages {
        let text = message.to_string();
        if ws.send(tungstenite::Message::Text(text)).is_err() {
            failed = true;
            break;
        }
    }
    if !failed && ws.flush().is_err() {
        failed = true;
    }
    if failed {
        *socket = None;
        return false;
    }
    true
}

/// Mark the connection down, clear the host plugin bookkeeping, and report
/// the loss once per outage. Retries stay silent until the host is back.
fn mark_link_lost(
    socket: &mut Option<HostSocket>,
    meters: &Arc<Mutex<HostMeters>>,
    sync: &Arc<Mutex<PluginSync>>,
    status_tx: &Sender<String>,
    offline_reported: &mut bool,
    next_connect: &mut Instant,
    retry: Duration,
) {
    *socket = None;
    set_host_connected(meters, false);
    clear_plugin_sync(sync);
    if !*offline_reported {
        let _ = status_tx.send("audio host disconnected".into());
        *offline_reported = true;
    }
    *next_connect = Instant::now() + retry;
}

impl HostLink {
    fn new(ctx: &egui::Context) -> HostLink {
        // A test launch can pin the port so it never attaches to another
        // Daruma Rusty's host. Normal launches try the app host first.
        let pinned: Vec<u16> = std::env::var("DARUMA_NATIVE_HOST_PORT")
            .ok()
            .and_then(|p| p.parse::<u16>().ok())
            .into_iter()
            .collect();
        let ports = if pinned.is_empty() {
            HOST_PORTS.to_vec()
        } else {
            pinned
        };
        Self::start(ctx, &ports, HOST_RETRY)
    }

    fn start(ctx: &egui::Context, ports: &[u16], retry: Duration) -> HostLink {
        let (tx, jobs) = mpsc::channel::<HostJob>();
        let (status_tx, rx) = mpsc::channel::<String>();
        let meters = Arc::new(Mutex::new(HostMeters::default()));
        let worker_meters = Arc::clone(&meters);
        let stream = Arc::new(Mutex::new(HostStream::default()));
        let worker_stream = Arc::clone(&stream);
        let inbox = Arc::new(Mutex::new(Vec::<Value>::new()));
        let worker_inbox = Arc::clone(&inbox);
        let sync = Arc::new(Mutex::new(PluginSync::default()));
        let worker_sync = Arc::clone(&sync);
        let ports = ports.to_vec();
        let ctx = ctx.clone();
        std::thread::spawn(move || {
            let mut socket: Option<HostSocket> = None;
            let mut scope_on = false;
            let mut last_hello: Option<Instant> = None;
            let mut offline_reported = false;
            let mut next_connect = Instant::now();
            let reset_offline = |socket: &mut Option<HostSocket>,
                                 scope_on: &mut bool,
                                 last_hello: &mut Option<Instant>,
                                 offline_reported: &mut bool,
                                 next_connect: &mut Instant| {
                mark_link_lost(
                    socket,
                    &worker_meters,
                    &worker_sync,
                    &status_tx,
                    offline_reported,
                    next_connect,
                    retry,
                );
                *scope_on = false;
                *last_hello = None;
            };
            loop {
                // Collect the jobs that are ready, waiting briefly when idle so
                // a send still goes out at once.
                let mut pending: Vec<HostJob> = Vec::new();
                match jobs.recv_timeout(Duration::from_millis(4)) {
                    Ok(job) => pending.push(job),
                    Err(RecvTimeoutError::Timeout) => {}
                    Err(RecvTimeoutError::Disconnected) => break,
                }
                while let Ok(job) = jobs.try_recv() {
                    pending.push(job);
                }
                if socket.is_none() {
                    scope_on = false;
                    last_hello = None;
                }
                // Connect on a timer without needing a user action. This lets
                // a host that starts later, or restarts, come back on its own.
                if socket.is_none() && Instant::now() >= next_connect {
                    match connect_host_ports(&ports) {
                        Ok((ws, port)) => {
                            let _ = ws
                                .get_ref()
                                .set_read_timeout(Some(Duration::from_millis(4)));
                            let _ = ws.get_ref().set_nodelay(true);
                            socket = Some(ws);
                            set_host_connected(&worker_meters, true);
                            if let Ok(mut m) = worker_meters.lock() {
                                m.port = Some(port);
                            }
                            offline_reported = false;
                            let _ = status_tx.send("audio host connected".into());
                            ctx.request_repaint();
                        }
                        Err(e) => {
                            next_connect = Instant::now() + retry;
                            if !offline_reported {
                                set_host_connected(&worker_meters, false);
                                clear_plugin_sync(&worker_sync);
                                let _ = status_tx.send(format!(
                                    "audio host not reachable ({e}) - start it with `bun run host`"
                                ));
                                offline_reported = true;
                                ctx.request_repaint();
                            }
                        }
                    }
                }
                for job in &pending {
                    let had_socket = socket.is_some();
                    let sent = deliver_job(&mut socket, job);
                    if had_socket && !sent {
                        reset_offline(
                            &mut socket,
                            &mut scope_on,
                            &mut last_hello,
                            &mut offline_reported,
                            &mut next_connect,
                        );
                    }
                    ctx.request_repaint();
                }
                let mut link_failed = false;
                // The scope stream runs whenever the socket is open, as in the
                // HTML app: the host analyses ~30 windows a second and the
                // scope cards only draw the newest one.
                if socket.is_some() && !scope_on {
                    if let Some(ws) = socket.as_mut() {
                        let msg = json!({"t": "scope", "on": true}).to_string();
                        if ws.send(tungstenite::Message::Text(msg)).is_ok() {
                            if ws.flush().is_ok() {
                                scope_on = true;
                            } else {
                                link_failed = true;
                            }
                        } else {
                            link_failed = true;
                        }
                    }
                }
                // Ask the host which MIDI input ports it has open, so the
                // Preferences picker follows controllers plugged in later.
                if socket.is_some()
                    && !link_failed
                    && last_hello.is_none_or(|t| t.elapsed() >= Duration::from_millis(1500))
                {
                    if let Some(ws) = socket.as_mut() {
                        let msg = json!({"t": "hello"}).to_string();
                        if ws.send(tungstenite::Message::Text(msg)).is_ok() {
                            if ws.flush().is_ok() {
                                last_hello = Some(Instant::now());
                            } else {
                                link_failed = true;
                            }
                        } else {
                            link_failed = true;
                        }
                    }
                }
                if link_failed {
                    reset_offline(
                        &mut socket,
                        &mut scope_on,
                        &mut last_hello,
                        &mut offline_reported,
                        &mut next_connect,
                    );
                    ctx.request_repaint();
                }

                // Drain everything the host has sent since the last pass. The
                // short read timeout ends this loop without closing the link.
                let mut closed = false;
                if let Some(ws) = socket.as_mut() {
                    let mut any = false;
                    for _ in 0..64 {
                        match ws.read() {
                            Ok(tungstenite::Message::Text(text)) => {
                                any |= absorb_host_text(
                                    &text,
                                    &worker_meters,
                                    &worker_stream,
                                    &worker_inbox,
                                );
                            }
                            Ok(tungstenite::Message::Ping(p)) => {
                                let _ = ws.send(tungstenite::Message::Pong(p));
                                let _ = ws.flush();
                            }
                            Ok(tungstenite::Message::Close(_)) => {
                                closed = true;
                                break;
                            }
                            Ok(_) => {}
                            Err(tungstenite::Error::Io(e))
                                if matches!(
                                    e.kind(),
                                    std::io::ErrorKind::WouldBlock | std::io::ErrorKind::TimedOut
                                ) =>
                            {
                                break;
                            }
                            Err(_) => {
                                closed = true;
                                break;
                            }
                        }
                    }
                    if any && !closed {
                        ctx.request_repaint();
                    }
                }
                if closed {
                    reset_offline(
                        &mut socket,
                        &mut scope_on,
                        &mut last_hello,
                        &mut offline_reported,
                        &mut next_connect,
                    );
                    ctx.request_repaint();
                }
            }
        });
        HostLink {
            tx,
            rx,
            meters,
            stream,
            inbox,
            sync,
        }
    }

    pub(crate) fn send(&self, messages: Vec<Value>) {
        let _ = self.tx.send(HostJob { messages });
    }

    /// Open the audio host link without playing anything (startup, the plugin
    /// browser and the live scope cards need a socket).
    pub(crate) fn connect(&self) {
        let _ = self.tx.send(HostJob { messages: Vec::new() });
    }

    /// The port the current socket is connected to.
    pub(crate) fn port(&self) -> Option<u16> {
        self.meters.lock().ok().and_then(|m| m.port)
    }

    /// Take the replies the worker has received since the last call.
    pub(crate) fn take_replies(&self) -> Vec<Value> {
        self.inbox
            .lock()
            .map(|mut q| std::mem::take(&mut *q))
            .unwrap_or_default()
    }

    /// Append the plugin messages that bring the host in step with the song,
    /// for one instrument or (with `None`) for all of them.
    pub(crate) fn sync_plugins(
        &self,
        project: &Project,
        inst: Option<usize>,
        crashed: &std::collections::HashSet<String>,
        out: &mut Vec<Value>,
    ) {
        let Ok(mut sync) = self.sync.lock() else {
            return;
        };
        match inst {
            Some(i) => plugins::sync_plugin_messages(project, i, crashed, &mut sync, out),
            None => {
                for i in 0..project.instrument_count() {
                    plugins::sync_plugin_messages(project, i, crashed, &mut sync, out);
                }
            }
        }
    }

    /// Run one operation on the shared host plugin bookkeeping.
    pub(crate) fn with_sync<R>(&self, f: impl FnOnce(&mut PluginSync) -> R) -> Option<R> {
        self.sync.lock().ok().map(|mut s| f(&mut s))
    }

    fn status(&self) -> Option<String> {
        let mut last = None;
        while let Ok(msg) = self.rx.try_recv() {
            last = Some(msg);
        }
        last
    }

    pub(crate) fn meters(&self) -> HostMeters {
        self.meters.lock().map(|m| m.clone()).unwrap_or_default()
    }

    /// The newest analysed window from the host, if the scope stream is live.
    pub(crate) fn scope_frame(&self) -> Option<ScopeFrame> {
        self.stream.lock().ok().and_then(|s| s.frame.clone())
    }
}

fn connect_host_ports(ports: &[u16]) -> Result<(tungstenite::WebSocket<TcpStream>, u16), String> {
    let mut last = String::new();
    for &port in ports {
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
        // A wedged host still owns its listening port, so TCP connects while
        // the WebSocket handshake never answers. Bound the handshake as well,
        // or the worker stops trying and the app stays silent forever.
        let _ = stream.set_read_timeout(Some(Duration::from_millis(700)));
        let _ = stream.set_write_timeout(Some(Duration::from_millis(700)));
        match tungstenite::client::client_with_config(&url, stream, Some(host_ws_config())) {
            Ok((ws, _)) => {
                let _ = ws.get_ref().set_read_timeout(None);
                let _ = ws.get_ref().set_write_timeout(None);
                return Ok((ws, port));
            }
            Err(e) => last = e.to_string(),
        }
    }
    Err(last)
}

/// A chain move or removal, applied after the active plugin inserts have
/// handed over their patches (or at once when there is nothing to capture).
#[derive(Clone, Copy, PartialEq, Eq)]
pub(crate) enum FxAction {
    Up,
    Down,
    Remove,
}

#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub(crate) enum HistoryStep {
    Undo,
    Redo,
}

#[derive(Clone, Copy, PartialEq, Eq)]
pub(crate) enum StateAskKind {
    Save,
    FxAction,
    /// A patch read before an undo or redo restores the song.
    Restore,
}

/// One `getstate` request whose reply belongs in the song.
pub(crate) struct StateAsk {
    pub(crate) kind: StateAskKind,
    pub(crate) cache_key: String,
    pub(crate) plugin_id: String,
    pub(crate) inst: usize,
    pub(crate) fx: Option<usize>,
    pub(crate) uid: Option<String>,
}

/// A plugin insert action waiting for the instrument's live patches.
pub(crate) struct PendingFxAction {
    pub(crate) inst: usize,
    pub(crate) di: usize,
    pub(crate) action: FxAction,
    pub(crate) deadline: Instant,
    pub(crate) reqs: std::collections::HashSet<u64>,
}

/// A save waiting for live plugin patches from the host.
pub(crate) struct PendingSave {
    pub(crate) path: PathBuf,
    pub(crate) deadline: Instant,
}

/// An undo or redo waiting for the live plugin patches before restoring.
pub(crate) struct PendingRestore {
    pub(crate) step: HistoryStep,
    pub(crate) deadline: Instant,
    pub(crate) reqs: std::collections::HashSet<u64>,
}

/// One plugin target whose live patch a capture should read.
struct PluginStateTarget {
    cache_key: String,
    plugin_id: String,
    inst: usize,
    fx: Option<usize>,
    uid: Option<String>,
}

/// One destructive sample edit: the old buffer and the window each affected
/// zone had before the edit. Only those windows are put back on Undo, so
/// edits made later on other zones survive.
struct SamplerUndo {
    sample_id: String,
    sample: Value,
    zones: Vec<(usize, usize, Value)>,
    label: String,
}

pub(crate) struct NativeApp {
    pub(crate) project: Project,
    pub(crate) path: Option<PathBuf>,
    pub(crate) pattern: usize,
    pub(crate) selected_order: usize,
    pub(crate) cursor_row: usize,
    pub(crate) cursor_track: usize,
    /// Pattern block selection anchor. Equal to the cursor when no block is
    /// selected.
    pub(crate) anchor_row: usize,
    pub(crate) anchor_track: usize,
    /// Pattern block clipboard: one row of cloned cells per entry.
    pub(crate) clipboard: Option<Vec<Vec<Value>>>,
    /// The automation lane open in the pattern view, if any.
    pub(crate) auto_target: Option<crate::automation::AutoTarget>,
    /// The row whose automation point is being dragged.
    pub(crate) auto_drag_row: Option<usize>,
    /// Scroll the pattern grid back to its left edge when a lane opens, so the
    /// lane is in view even after the tracks were scrolled right.
    pub(crate) auto_reset_scroll: bool,
    pub(crate) edit_field: Field,
    pub(crate) hex_first: bool,
    pub(crate) octave: i32,
    pub(crate) step: i32,
    pub(crate) instrument: usize,
    pub(crate) status: String,
    pub(crate) host: HostLink,
    pub(crate) playing: bool,
    pub(crate) play_started: Option<Instant>,
    pub(crate) play_total: f64,
    pub(crate) marks: Vec<RowMark>,
    pub(crate) dirty: bool,
    pub(crate) tab: Tab,
    pub(crate) inst_tab: InstTab,
    pub(crate) follow: bool,
    pub(crate) edit_mode: bool,
    pub(crate) loop_song: bool,
    pub(crate) loop_pattern: bool,
    pub(crate) show_prefs: bool,
    pub(crate) show_guide: bool,
    /// Which page the Guide window shows: the visual keyboard map or the text
    /// shortcut reference.
    pub(crate) guide_tab: panels::GuideTab,
    /// Keyboard layout drawn in the Guide's visual keyboard map.
    pub(crate) keymap_platform: keymap::Platform,
    /// Detached Lissajous figures, keyed by (instrument, insert slot).
    pub(crate) lissajous_windows:
        std::collections::BTreeMap<(usize, usize), scopes::LissajousWindow>,
    /// Side panel fold state: both rails and the four left cards.
    pub(crate) panels: crate::settings::PanelLayout,
    pub(crate) undo: Vec<Value>,
    pub(crate) redo: Vec<Value>,
    pub(crate) roll_track: i64,
    pub(crate) roll_zoom: f32,
    pub(crate) roll: roll::RollState,
    pub(crate) zone_pick: usize,
    /// The zone selected in the Sampler's sample list.
    pub(crate) sampler_zone: usize,
    /// Waveform selection in frames of the zone's sample.
    pub(crate) sampler_sel: (usize, usize),
    /// Frame where the current selection drag started, while the button is down.
    pub(crate) sampler_sel_drag: Option<usize>,
    /// Marker being dragged on the waveform: 0 start, 1 end, 2 loop start, 3 loop end.
    pub(crate) sampler_marker: Option<u8>,
    /// What `sampler_sel` belongs to (instrument, zone, sample id, frames).
    sampler_sel_key: (usize, usize, String, usize),
    /// Decoded audio for the waveform, keyed by sample id and edit revision.
    sampler_audio_cache: Option<(String, u64, Arc<crate::sampler::SampleAudio>)>,
    /// Bumped on every sample edit so the waveform cache refreshes.
    sampler_rev: u64,
    /// Destructive sample edits keep their own short undo stack: history
    /// snapshots leave sample audio out.
    sampler_undo: Vec<SamplerUndo>,
    /// Slice tool settings: transient mode, span count for Equal, sensitivity.
    pub(crate) sampler_slice_transient: bool,
    pub(crate) sampler_slice_count: usize,
    pub(crate) sampler_slice_sens: f64,
    pub(crate) scroll_cursor: bool,
    pub(crate) browser: crate::plugins::PluginBrowser,
    /// The parameter sheet window, when one plugin's knobs are open.
    pub(crate) param_sheet: Option<crate::plugins::ParamSheet>,
    /// Plugin-parameter destination lists and the host-side modulation tick.
    mod_params: crate::modparams::ModParams,
    /// Route edits waiting for a fresh list before taking their base value.
    mod_param_waits: Vec<crate::modparams::ModParamWait>,
    /// Plugin ids the host's load probe caught crashing; kept out of the chain
    /// for the rest of the session.
    pub(crate) crashed_plugins: std::collections::HashSet<String>,
    /// Outstanding plugin state requests (save capture / pre-move capture).
    state_asks: std::collections::HashMap<u64, StateAsk>,
    pending_save: Option<PendingSave>,
    pending_fx: Option<PendingFxAction>,
    /// An undo or redo waiting for the live plugin patches.
    pending_restore: Option<PendingRestore>,
    /// The newest plugin patches read from the host, keyed
    /// `i:<inst>:<plugin id>` for an instrument's plugin and `fx:<uid>` for an
    /// insert. Undo snapshots leave patches out; this restores the live sound
    /// after an undo without one plugin overwriting another plugin's patch.
    patch_cache: std::collections::HashMap<String, (String, String)>,
    pub(crate) chord_wheel: chordwheel::ChordWheel,
    pub(crate) chord_library: chordlibrary::ChordLibraryPanel,
    /// Shelf copy last written to settings, so shelf edits flush at once.
    saved_library: crate::chordlibrary::ChordLibrary,
    /// The user's tuning shelf, kept outside any one song.
    pub(crate) tuning_bank: Vec<crate::tuning::SavedTuning>,
    /// Bank copy last written to settings, so a saved tuning flushes at once.
    saved_tunings: Vec<crate::tuning::SavedTuning>,
    /// The tuning editor modal, when open; it edits its own draft.
    pub(crate) tuning_editor: Option<tuningeditor::TuningEditor>,
    /// First note column spelling and the extra columns beside it.
    pub(crate) notation: crate::notation::Notation,
    pub(crate) notation_columns: Vec<crate::notation::Notation>,
    /// Shared record arm: what the spiral hover rests on is written at the
    /// playhead while the transport runs.
    pub(crate) picker_rec: bool,
    pub(crate) scale_explorer: scale::ScaleExplorer,
    pub(crate) spiral: spiral::SpiralState,
    /// Set when Chordomat and Snail Keys should be tiled together on the next
    /// frame: the second picker opening, or FIT in either window.
    pub(crate) tile_pickers_pending: bool,
    pub(crate) piano: pianokeys::PianoState,
    pub(crate) rhythm: rhythm::RhythmState,
    pub(crate) euclid_lines: Vec<crate::generative::EuclidUiLine>,
    pub(crate) generator: Option<crate::generative::GenerativeOptions>,
    /// Zones whose PaulStretch panel is open, keyed by (instrument, zone).
    /// Last coalesced-undo target and time for a continuous edit (a PaulStretch
    /// drag, a scope pad or colour-grid drag, a vector slider). Rapid edits on
    /// the same key merge into one undo entry.
    ps_undo_coalesce: Option<(String, Instant)>,
    /// True once the sample bank has been sent to the current host connection.
    /// Reset on a failed link or a project change so an audition can resend it.
    host_samples_sent: bool,
    last_window_title: String,
    /// Start screen, shown at launch when no project was passed on the command
    /// line and reopened by clicking the mascot.
    pub(crate) show_welcome: bool,
    /// Smoothed peak levels drawn by the track and master meters.
    pub(crate) peaks_shown: [f32; HOST_PEAKS],
    pub(crate) master_peak_shown: f32,
    /// True while the WebSocket to edo-host is open.
    pub(crate) host_online: bool,
    /// Whether the current song's chains and plugins have been sent on this
    /// host connection. Reset when the socket drops or the host goes away.
    host_synced: bool,
    /// Slice, operating system and pid the connected host reported in hello.
    host_arch: Option<String>,
    host_platform: Option<String>,
    host_pid: Option<u32>,
    /// True while the audio host is being restarted under Rosetta for an
    /// Intel-only plugin.
    switching_intel: bool,
    /// MIDI input ports the host reports open, newest reply first.
    pub(crate) midi_devices: Vec<String>,
    /// Chosen MIDI input port; empty listens to every connected controller.
    pub(crate) midi_input: String,
    /// True while MIDI recording is armed for the next played take.
    pub(crate) midi_rec: bool,
    /// Notes captured while the song played with recording armed.
    midi_take: Vec<crate::midi::MidiTakeNote>,
    /// The post-record take window, when a take waits for review.
    pub(crate) midi_take_view: Option<crate::midi::MidiTakeView>,
    /// MIDI keys currently sounding on audition voice tracks.
    midi_voices: Vec<crate::midi::MidiVoice>,
    /// Control target waiting for the next controller CC on the Studio page.
    pub(crate) midi_learn_armed: Option<String>,
    /// Start-screen action waiting for a discard confirmation.
    pub(crate) welcome_pending: Option<WelcomeAction>,
    /// Paths handed to this window by the bundle launcher or a second launch.
    open_inbox: crate::instance::OpenInbox,
    /// The live macOS menu bar (a no-op elsewhere).
    menu: menu::NativeMenu,
    /// Instrument > Test Note audition: start, instrument and voice count.
    test_note: Option<(Instant, usize, usize)>,
}

impl NativeApp {
    pub(crate) fn new(
        ctx: &egui::Context,
        project: Project,
        path: Option<PathBuf>,
        storage: Option<&dyn eframe::Storage>,
        open_inbox: crate::instance::OpenInbox,
    ) -> NativeApp {
        let saved = crate::settings::Settings::load(storage).clamped(&project);
        let saved_library = saved.chord_library.clone();
        let saved_tunings = saved.tuning_bank.clone();
        let midi_input = saved.midi_input.clone();
        let locale = i18n::Locale::from_code(&saved.locale).unwrap_or(i18n::Locale::En);
        i18n::set_locale(locale);
        // Apply the saved palette before installing the egui style again, so
        // every theme starts with matching widget colours.
        crate::theme::set_theme(&saved.theme);
        i18n::install_fonts(ctx);
        crate::theme::install(ctx);
        let show_welcome = path.is_none();
        // Connect at startup so the online status and scope stream work before
        // the first Play. A missing host reports the usual offline message.
        let host = HostLink::new(ctx);
        host.connect();
        let loop_song = project.json["loopSong"].as_bool().unwrap_or(false);
        let loop_pattern = project.json["loopPattern"].as_bool().unwrap_or(false);
        let menu = menu::NativeMenu::new(ctx);
        let notation = crate::notation::Notation::from_id(&saved.notation)
            .unwrap_or(crate::notation::Notation::Names);
        let notation_columns: Vec<crate::notation::Notation> = crate::notation::Notation::ALL
            .iter()
            .copied()
            .filter(|n| {
                *n != notation
                    && saved
                        .columns
                        .iter()
                        .any(|id| crate::notation::Notation::from_id(id) == Some(*n))
            })
            .collect();
        let euclid_lines = saved.euclid_lines.clone().unwrap_or_else(|| {
            crate::generative::seed_euclid_lines(&project.tuning(), saved.octave)
        });
        let generator = saved.generator.clone();
        let status = format!(
            "Ready · {} · {} patterns · {} tracks",
            project.title(),
            project.pattern_count(),
            project.track_count_song()
        );
        NativeApp {
            project,
            path,
            pattern: saved.pattern,
            selected_order: 0,
            cursor_row: saved.cursor_row,
            cursor_track: saved.cursor_track,
            anchor_row: saved.cursor_row,
            anchor_track: saved.cursor_track,
            clipboard: None,
            auto_target: None,
            auto_drag_row: None,
            auto_reset_scroll: false,
            edit_field: Field::Note,
            hex_first: false,
            octave: saved.octave,
            step: 0,
            instrument: saved.instrument,
            status,
            host,
            playing: false,
            play_started: None,
            play_total: 0.0,
            marks: Vec::new(),
            dirty: false,
            tab: Tab::Pattern,
            inst_tab: InstTab::Sound,
            follow: true,
            edit_mode: true,
            loop_song,
            loop_pattern,
            show_prefs: false,
            show_guide: false,
            guide_tab: panels::GuideTab::Keymap,
            keymap_platform: keymap::Platform::for_host(),
            lissajous_windows: std::collections::BTreeMap::new(),
            panels: saved.panels,
            undo: Vec::new(),
            redo: Vec::new(),
            roll_track: -1,
            roll_zoom: 20.0,
            roll: roll::RollState::default(),
            zone_pick: 0,
            sampler_zone: 0,
            sampler_sel: (0, 0),
            sampler_sel_drag: None,
            sampler_marker: None,
            sampler_sel_key: (usize::MAX, usize::MAX, String::new(), 0),
            sampler_audio_cache: None,
            sampler_rev: 0,
            sampler_undo: Vec::new(),
            sampler_slice_transient: false,
            sampler_slice_count: 8,
            sampler_slice_sens: 0.5,
            scroll_cursor: false,
            browser: crate::plugins::PluginBrowser::default(),
            param_sheet: None,
            mod_params: crate::modparams::ModParams::default(),
            mod_param_waits: Vec::new(),
            crashed_plugins: std::collections::HashSet::new(),
            state_asks: std::collections::HashMap::new(),
            pending_save: None,
            pending_fx: None,
            pending_restore: None,
            patch_cache: std::collections::HashMap::new(),
            chord_wheel: chordwheel::ChordWheel::default(),
            chord_library: chordlibrary::ChordLibraryPanel {
                data: saved.chord_library,
                ..Default::default()
            },
            saved_library,
            tuning_bank: saved.tuning_bank,
            saved_tunings,
            tuning_editor: None,
            notation,
            notation_columns,
            picker_rec: false,
            scale_explorer: scale::ScaleExplorer::default(),
            spiral: spiral::SpiralState::default(),
            tile_pickers_pending: false,
            piano: pianokeys::PianoState::default(),
            rhythm: rhythm::RhythmState::default(),
            euclid_lines,
            generator,
            ps_undo_coalesce: None,
            host_samples_sent: false,
            last_window_title: String::new(),
            show_welcome,
            peaks_shown: [0.0; HOST_PEAKS],
            master_peak_shown: 0.0,
            host_online: false,
            host_synced: false,
            host_arch: None,
            host_platform: None,
            host_pid: None,
            switching_intel: false,
            midi_devices: Vec::new(),
            midi_input,
            midi_rec: false,
            midi_take: Vec::new(),
            midi_take_view: None,
            midi_voices: Vec::new(),
            midi_learn_armed: None,
            welcome_pending: None,
            open_inbox,
            menu,
            test_note: None,
        }
    }

    // ------------------------------------------------------------- history

    fn snapshot(&self) -> Value {
        let mut j = self.project.json.clone();
        if let Some(obj) = j.as_object_mut() {
            obj.remove("samples");
        }
        strip_plugin_states(&mut j);
        j
    }

    fn restore(&mut self, snap: Value) {
        self.release_picker_holds();
        self.close_spiral();
        self.close_piano();
        self.rhythm.open = false;
        self.scale_explorer.open = false;
        self.stop_roll_audition();
        self.stop_test_note();
        self.roll.clear_transient();
        // Put any modulated plugin parameter back before the chains change.
        if self.playing {
            self.mod_params
                .restore_all_bases(&self.host, &self.project, self.host_online);
        }
        self.mod_params.invalidate(None);
        self.mod_param_waits.clear();
        self.mod_params.clear_open_restore();
        let samples = self.project.json.get("samples").cloned();
        let mut next = snap;
        if let Some(s) = samples {
            next["samples"] = s;
        }
        self.project.json = next;
        self.clamp_state();
        // Coalescing state belongs to the old project snapshot; a restored or
        // newly opened project starts fresh. Sample edits undo on their own
        // stack, which does not describe the restored project.
        self.sampler_undo.clear();
        self.ps_undo_coalesce = None;
        self.sampler_sel_drag = None;
        self.sampler_marker = None;
        self.sampler_sel_key = (usize::MAX, usize::MAX, String::new(), 0);
        self.pending_fx = None;
        self.midi_learn_armed = None;
        self.state_asks.retain(|_, a| {
            !matches!(a.kind, StateAskKind::FxAction | StateAskKind::Restore)
        });
        // Snapshots leave plugin patches out; the live patches read before the
        // restore are in the cache, so fill them by target and resend the
        // song's chains and plugins so a plugin the undo removed or restored
        // follows at once.
        self.hydrate_patches(true);
        if self.host_online {
            self.send_session_sync(0);
            if !self.playing {
                self.mod_params
                    .schedule_open_restore(&self.host, &self.project, self.host_online);
            }
        }
    }

    pub(crate) fn push_undo(&mut self) {
        let snap = self.snapshot();
        self.push_undo_snapshot(snap);
    }

    /// Record an already-taken snapshot as one undo step.
    fn push_undo_snapshot(&mut self, snap: Value) {
        self.undo.push(snap);
        if self.undo.len() > 64 {
            self.undo.remove(0);
        }
        self.redo.clear();
        self.ps_undo_coalesce = None;
    }

    /// Start (or continue) one undo step for a continuous edit on `key`. Call
    /// before changing the project: rapid moves on the same key within 700 ms
    /// keep the first snapshot, so one drag is one undo step.
    pub(crate) fn begin_edit_undo(&mut self, key: &str) {
        if let Some((last, at)) = &self.ps_undo_coalesce {
            if last == key && at.elapsed() < Duration::from_millis(700) {
                self.ps_undo_coalesce = Some((key.to_string(), Instant::now()));
                return;
            }
        }
        let snap = self.snapshot();
        self.undo.push(snap);
        if self.undo.len() > 64 {
            self.undo.remove(0);
        }
        self.redo.clear();
        self.ps_undo_coalesce = Some((key.to_string(), Instant::now()));
    }

    /// Push an undo snapshot for an FX card edit that already wrote to the
    /// project during layout (a filter-pad drag, a kijambiya control): the
    /// snapshot takes the project as it is now and puts the device's previous
    /// value back in its slot. Rapid edits on the same card coalesce.
    pub(crate) fn push_fx_undo(&mut self, inst: usize, di: usize, prev: Value, key: &str) {
        if let Some((last, at)) = &self.ps_undo_coalesce {
            if last == key && at.elapsed() < Duration::from_millis(700) {
                self.ps_undo_coalesce = Some((key.to_string(), Instant::now()));
                return;
            }
        }
        let mut snap = self.snapshot();
        if let Some(slot) = snap
            .get_mut("instruments")
            .and_then(|v| v.get_mut(inst))
            .and_then(|v| v.get_mut("fx"))
            .and_then(|v| v.get_mut(di))
        {
            *slot = prev;
        }
        self.undo.push(snap);
        if self.undo.len() > 64 {
            self.undo.remove(0);
        }
        self.redo.clear();
        self.ps_undo_coalesce = Some((key.to_string(), Instant::now()));
    }

    /// Push an undo snapshot for a whole zone edit (Sampler properties or its
    /// PaulStretch block). `prev_zone` is the zone before this frame; rapid
    /// edits on the same zone coalesce into one undo step.
    pub(crate) fn push_zone_undo(
        &mut self,
        inst: usize,
        zi: usize,
        prev_zone: Value,
        coalesce_key: Option<&str>,
    ) {
        if let Some(key) = coalesce_key {
            if let Some((last, at)) = &self.ps_undo_coalesce {
                if last == key && at.elapsed() < Duration::from_millis(700) {
                    self.ps_undo_coalesce = Some((key.to_string(), Instant::now()));
                    return;
                }
            }
        }
        let mut snap = self.snapshot();
        if let Some(slot) = snap
            .get_mut("instruments")
            .and_then(|v| v.get_mut(inst))
            .and_then(|v| v.get_mut("zones"))
            .and_then(|v| v.get_mut(zi))
        {
            *slot = prev_zone;
        }
        self.undo.push(snap);
        if self.undo.len() > 64 {
            self.undo.remove(0);
        }
        self.redo.clear();
        self.ps_undo_coalesce = coalesce_key.map(|k| (k.to_string(), Instant::now()));
    }

    /// Push an undo snapshot for a clip PaulStretch edit (including a mode
    /// switch to or from PaulStretch).
    pub(crate) fn push_ps_undo_clip(
        &mut self,
        ci: usize,
        prev_ps: Option<Value>,
        prev_mode: Option<String>,
        coalesce_key: Option<&str>,
    ) {
        if let Some(key) = coalesce_key {
            if let Some((last, at)) = &self.ps_undo_coalesce {
                if last == key && at.elapsed() < Duration::from_millis(700) {
                    self.ps_undo_coalesce = Some((key.to_string(), Instant::now()));
                    return;
                }
            }
        }
        let mut snap = self.snapshot();
        if let Some(clip) = snap.get_mut("clips").and_then(|v| v.get_mut(ci)) {
            match prev_ps {
                Some(v) => clip["ps"] = v,
                None => {
                    if let Some(obj) = clip.as_object_mut() {
                        obj.remove("ps");
                    }
                }
            }
            match prev_mode {
                Some(m) => clip["mode"] = json!(m),
                None => {
                    if let Some(obj) = clip.as_object_mut() {
                        obj.remove("mode");
                    }
                }
            }
        }
        self.undo.push(snap);
        if self.undo.len() > 64 {
            self.undo.remove(0);
        }
        self.redo.clear();
        self.ps_undo_coalesce = coalesce_key.map(|k| (k.to_string(), Instant::now()));
    }

    pub(crate) fn undo(&mut self) {
        self.request_history(HistoryStep::Undo);
    }

    pub(crate) fn redo(&mut self) {
        self.request_history(HistoryStep::Redo);
    }

    /// Undo or redo reads every live plugin patch first, so an edit made in a
    /// plugin window after the snapshot was made is not lost when the song is
    /// restored. One history read runs at a time, and not during a chain move.
    fn request_history(&mut self, step: HistoryStep) {
        let available = match step {
            HistoryStep::Undo => !self.undo.is_empty(),
            HistoryStep::Redo => !self.redo.is_empty(),
        };
        if !available || self.pending_restore.is_some() || self.pending_fx.is_some() {
            return;
        }
        self.start_history(step);
    }

    fn start_history(&mut self, step: HistoryStep) {
        if !self.host_online {
            self.apply_history(step);
            return;
        }
        let (reqs, msgs) = self.queue_plugin_state_requests(StateAskKind::Restore);
        if msgs.is_empty() {
            self.apply_history(step);
            return;
        }
        self.host.send(msgs);
        self.pending_restore = Some(PendingRestore {
            step,
            deadline: Instant::now() + Duration::from_millis(4000),
            reqs,
        });
        self.status = match step {
            HistoryStep::Undo => "Reading plugin patches before undo…".into(),
            HistoryStep::Redo => "Reading plugin patches before redo…".into(),
        };
    }

    fn apply_history(&mut self, step: HistoryStep) {
        match step {
            HistoryStep::Undo => {
                if let Some(prev) = self.undo.pop() {
                    let cur = self.snapshot();
                    self.redo.push(cur);
                    self.restore(prev);
                    self.status = "Undo".into();
                }
            }
            HistoryStep::Redo => {
                if let Some(next) = self.redo.pop() {
                    let cur = self.snapshot();
                    self.undo.push(cur);
                    self.restore(next);
                    self.status = "Redo".into();
                }
            }
        }
    }

    fn finish_pending_restore(&mut self) {
        let Some(p) = self.pending_restore.take() else {
            return;
        };
        self.state_asks
            .retain(|_, a| a.kind != StateAskKind::Restore);
        self.apply_history(p.step);
    }

    /// A patch read that timed out or lost the host must not restore an older
    /// patch over the live one; leave the song and history untouched.
    fn cancel_pending_restore(&mut self) {
        let Some(p) = self.pending_restore.take() else {
            return;
        };
        self.state_asks
            .retain(|_, a| a.kind != StateAskKind::Restore);
        let action = match p.step {
            HistoryStep::Undo => "Undo",
            HistoryStep::Redo => "Redo",
        };
        self.status = format!("{action} cancelled · the host did not return the live plugin patches");
    }

    pub(crate) fn clamp_state(&mut self) {
        let pc = self.project.pattern_count();
        if pc == 0 {
            self.pattern = 0;
        } else if self.pattern >= pc {
            self.pattern = pc - 1;
        }
        let ic = self.project.instrument_count();
        if ic == 0 {
            self.instrument = 0;
        } else if self.instrument >= ic {
            self.instrument = ic - 1;
        }
        let order_len = self.project.order().len();
        if order_len == 0 {
            self.selected_order = 0;
            if pc > 0 && self.pattern >= pc {
                self.pattern = 0;
            }
        } else if self.selected_order >= order_len {
            self.selected_order = order_len - 1;
        }
        if pc > 0 {
            let rows = self.project.pattern_rows(self.pattern);
            let tracks = self.project.track_count(self.pattern);
            if rows > 0 {
                self.cursor_row = self.cursor_row.min(rows - 1);
                self.anchor_row = self.anchor_row.min(rows - 1);
            } else {
                self.cursor_row = 0;
                self.anchor_row = 0;
            }
            if tracks > 0 {
                self.cursor_track = self.cursor_track.min(tracks - 1);
                self.anchor_track = self.anchor_track.min(tracks - 1);
            } else {
                self.cursor_track = 0;
                self.anchor_track = 0;
            }
        }
        if self.roll_track >= self.project.track_count_song() as i64 {
            self.roll_track = -1;
        }
    }

    // --------------------------------------------------------------- files

    /// Another process (the bundle launcher or a second launch) sent this
    /// window a song to open. It opens here, like File > Open, after the same
    /// unsaved-changes question; no second window is started.
    fn receive_open_request(&mut self, path: PathBuf, ctx: &egui::Context) {
        self.browser.open = false;
        self.close_floating_windows();
        if self.dirty {
            self.welcome_pending = Some(WelcomeAction::OpenFile(path));
            self.show_welcome = true;
        } else {
            self.open_path(path);
        }
        // Bring the window forward so an open from Finder or a second launch
        // visibly lands here.
        ctx.send_viewport_cmd(egui::ViewportCommand::Focus);
    }

    pub(crate) fn open_dialog(&mut self) {
        let Some(path) = rfd::FileDialog::new()
            .add_filter("Daruma project", &["drmi", "drma", "json"])
            .pick_file()
        else {
            return;
        };
        self.open_path(path);
    }

    /// Replace the open project with a fresh one and reset every editor view
    /// to the start of the song. Used by Open, New project and the built-in
    /// demo on the start screen.
    fn adopt_project(&mut self, project: Project, path: Option<PathBuf>, status: String) {
        // A take belongs to the song that was playing; drop it before the
        // stop handler could offer the take window for the new song.
        self.midi_rec = false;
        self.midi_take.clear();
        self.midi_take_view = None;
        // Put the old song's modulated knobs back before its chains leave.
        if self.playing {
            self.mod_params
                .restore_all_bases(&self.host, &self.project, self.host_online);
        }
        self.stop();
        self.stop_test_note();
        let old_count = self.project.instrument_count();
        self.chord_wheel.open = false;
        self.chord_wheel.hover = -1;
        self.chord_wheel.audition = None;
        self.lissajous_windows.clear();
        self.close_spiral();
        self.drop_piano();
        self.rhythm.open = false;
        self.scale_explorer.open = false;
        self.host_samples_sent = false;
        self.project = project;
        self.path = path;
        self.pattern = self.project.order().first().copied().unwrap_or(0);
        self.selected_order = 0;
        self.cursor_row = 0;
        self.cursor_track = 0;
        self.anchor_row = 0;
        self.anchor_track = 0;
        self.clipboard = None;
        self.edit_field = Field::Note;
        self.instrument = 0;
        self.dirty = false;
        self.undo.clear();
        self.redo.clear();
        self.ps_undo_coalesce = None;
        self.sampler_zone = 0;
        self.sampler_sel = (0, 0);
        self.sampler_sel_drag = None;
        self.sampler_marker = None;
        self.sampler_sel_key = (usize::MAX, usize::MAX, String::new(), 0);
        self.sampler_audio_cache = None;
        self.sampler_rev = self.sampler_rev.wrapping_add(1);
        self.sampler_undo.clear();
        self.tuning_editor = None;
        self.param_sheet = None;
        self.pending_fx = None;
        self.pending_save = None;
        self.state_asks.clear();
        self.pending_restore = None;
        self.patch_cache.clear();
        self.seed_patch_cache_from_project();
        self.mod_params.invalidate(None);
        self.mod_params.host_lost();
        self.mod_params.clear_open_restore();
        self.mod_param_waits.clear();
        self.tab = Tab::Pattern;
        self.inst_tab = InstTab::Sound;
        self.loop_song = self.project.json["loopSong"].as_bool().unwrap_or(false);
        self.loop_pattern = self.project.json["loopPattern"].as_bool().unwrap_or(false);
        self.peaks_shown = [0.0; HOST_PEAKS];
        self.master_peak_shown = 0.0;
        self.show_welcome = false;
        self.welcome_pending = None;
        self.clamp_state();
        // The host keeps whatever the previous song loaded; clear its
        // instruments and insert slots, then send the new song's chains and
        // plugins so it follows at once even before Play.
        self.host.with_sync(|sync| sync.clear());
        if self.host_online {
            self.send_session_sync(old_count);
            if !self.playing {
                self.mod_params
                    .schedule_open_restore(&self.host, &self.project, self.host_online);
            }
        }
        self.status = status;
    }

    pub(crate) fn open_path(&mut self, path: PathBuf) {
        match Project::load(&path) {
            Ok(project) => {
                self.adopt_project(
                    project,
                    Some(path),
                    String::new(),
                );
                self.status = format!(
                    "Opened {} · {} patterns · {} tracks · {} instruments",
                    self.project.title(),
                    self.project.pattern_count(),
                    self.project.track_count_song(),
                    self.project.instrument_count()
                );
            }
            Err(e) => self.status = format!("Open failed: {e}"),
        }
    }

    /// Start an empty 12-EDO song from the start screen.
    pub(crate) fn new_project(&mut self) {
        self.adopt_project(empty_project(), None, "New project · 12-EDO".into());
    }

    /// Load the built-in Techno 01 demo without touching the docs folder.
    pub(crate) fn load_builtin_demo(&mut self) {
        match Project::from_json_str(TECHNO_01_JSON) {
            Ok(project) => {
                let status = format!("Loaded built-in demo · {}", builtin_demo_facts().title);
                self.adopt_project(project, None, status);
            }
            Err(e) => self.status = format!("Built-in demo failed to load: {e}"),
        }
    }

    /// Fold the host's raw peaks into the meter values drawn this frame.
    /// A new peak jumps up at once; silence falls back smoothly.
    fn pump_meters(&mut self, ctx: &egui::Context) {
        let m = self.host.meters();
        let was_online = self.host_online;
        self.host_online = m.connected;
        if self.host_online {
            if !was_online && !self.host_synced {
                self.host_synced = true;
                self.sync_host_session();
            }
        } else {
            self.host_synced = false;
        }
        let decay = 0.88f32;
        for i in 0..HOST_PEAKS {
            let target = m.peaks.get(i).copied().unwrap_or(0.0).max(0.0).min(4.0);
            let cur = self.peaks_shown[i];
            let next = if target >= cur {
                target
            } else {
                (cur * decay).max(target)
            };
            self.peaks_shown[i] = if next < 0.0004 { 0.0 } else { next };
        }
        let target = m.master.max(0.0).min(4.0);
        let next = if target >= self.master_peak_shown {
            target
        } else {
            (self.master_peak_shown * decay).max(target)
        };
        self.master_peak_shown = if next < 0.0004 { 0.0 } else { next };
        if self.playing || m.connected {
            ctx.request_repaint_after(Duration::from_millis(30));
        }
    }

    /// The decaying peak of the instrument(s) a track plays in the pattern
    /// under the playhead, or in the edited pattern when stopped. The host
    /// reports peaks per instrument, not per track, so each track's meter reads
    /// the instruments its notes actually use (default instrument 0 until a
    /// cell names one).
    fn track_peak(&self, track: usize) -> f32 {
        let pat = if self.playing {
            self.playhead()
                .and_then(|(oi, _)| self.project.order().get(oi).copied())
                .unwrap_or(self.pattern)
        } else {
            self.pattern
        };
        if pat >= self.project.pattern_count() {
            return 0.0;
        }
        let rows = self.project.pattern_rows(pat);
        let mut current_inst = 0usize;
        let mut peak = 0.0f32;
        for row in 0..rows {
            if let Some(inst) = self.project.cell_inst(pat, row, track) {
                current_inst = inst as usize;
            }
            if self.project.cell_notes(pat, row, track).is_empty() {
                continue;
            }
            if current_inst < HOST_PEAKS {
                peak = peak.max(self.peaks_shown[current_inst]);
            }
        }
        peak
    }

    /// Meter level 0..1 for a track strip, scaled the way the HTML meters are
    /// (`peak * 190%`) so quiet material still moves the bar.
    pub(crate) fn track_meter_level(&self, track: usize) -> f32 {
        (self.track_peak(track) * 1.9).clamp(0.0, 1.0)
    }

    pub(crate) fn master_meter_level(&self) -> f32 {
        (self.master_peak_shown * 1.9).clamp(0.0, 1.0)
    }

    pub(crate) fn save(&mut self, save_as: bool) {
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
        self.start_save(path);
    }

    /// Ask the host for every live plugin patch, then write the file once the
    /// replies are in (or after a short wait, so a stuck plugin cannot block
    /// saving). With nothing to capture, the file is written at once.
    fn start_save(&mut self, path: PathBuf) {
        self.state_asks.retain(|_, a| a.kind != StateAskKind::Save);
        self.pending_save = None;
        if !self.host_online {
            self.finish_save_to(path);
            return;
        }
        let (_reqs, msgs) = self.queue_plugin_state_requests(StateAskKind::Save);
        if msgs.is_empty() {
            self.finish_save_to(path);
            return;
        }
        self.host.send(msgs);
        self.pending_save = Some(PendingSave {
            path,
            deadline: Instant::now() + Duration::from_millis(4000),
        });
        self.status = "Saving · reading plugin patches…".into();
    }

    /// Ask the host for every live plugin patch the current song uses: each
    /// instrument's source plugin and each active hosted insert.
    fn queue_plugin_state_requests(
        &mut self,
        kind: StateAskKind,
    ) -> (std::collections::HashSet<u64>, Vec<Value>) {
        let targets = plugin_state_targets(&self.project);
        let mut reqs = std::collections::HashSet::with_capacity(targets.len());
        let mut msgs = Vec::with_capacity(targets.len());
        for t in targets {
            let req = plugins::next_req();
            reqs.insert(req);
            self.state_asks.insert(
                req,
                StateAsk {
                    kind,
                    cache_key: t.cache_key,
                    plugin_id: t.plugin_id,
                    inst: t.inst,
                    fx: t.fx,
                    uid: t.uid,
                },
            );
            let mut msg = json!({"t": "getstate", "inst": t.inst, "req": req});
            if let Some(slot) = t.fx {
                msg["fx"] = json!(slot);
            }
            msgs.push(msg);
        }
        (reqs, msgs)
    }

    fn finish_save_to(&mut self, path: PathBuf) {
        match self.project.save(&path) {
            Ok(()) => {
                self.path = Some(path);
                self.dirty = false;
                self.status = format!("Saved {}", self.project.title());
            }
            Err(e) => self.status = format!("Save failed: {e}"),
        }
    }

    // ----------------------------------------------------------- transport

    /// Release both pickers' latches and turn their Hold switches off.
    pub(crate) fn release_picker_holds(&mut self) {
        self.chord_wheel.hold = false;
        self.chord_wheel.held = None;
        self.chord_wheel.pending = None;
        self.stop_chord_audition();
        self.spiral.hold = false;
        self.spiral.held.clear();
        self.stop_spiral_audition();
        self.hush_piano();
        // Stop is not another picker taking the voices, so no handover note stays.
        self.chord_wheel.hold_notice = None;
        self.spiral.hold_notice = None;
        self.piano.hold_notice = None;
    }

    pub(crate) fn stop(&mut self) {
        self.release_picker_holds();
        let was_playing = self.playing;
        self.mod_params
            .stop(&self.host, &self.project, self.host_online);
        self.playing = false;
        self.play_started = None;
        self.play_total = 0.0;
        self.marks.clear();
        self.midi_voices.clear();
        // Only talk to the host when there is a session to end. Loading a
        // project while the host is not running must not start a connection
        // attempt or report the host as unreachable.
        if was_playing || self.host_online {
            let _ = self.host.tx.send(HostJob {
                messages: vec![json!({"t": "panic"}), json!({"t": "stop"})],
            });
        }
        if was_playing {
            self.status = "Stopped".into();
        }
        // A recorded take waits for review when the transport stops.
        self.finish_midi_take();
    }

    pub(crate) fn play(&mut self) {
        if self.project.pattern_count() == 0 {
            self.status = "No pattern to play".into();
            return;
        }
        let mut order = self.project.order();
        if order.is_empty() {
            self.status = "Order is empty - add a pattern slot first".into();
            return;
        }
        order.retain(|p| *p < self.project.pattern_count());
        if order.is_empty() {
            self.status = "Order has no valid patterns".into();
            return;
        }
        let slots: Vec<usize> = if self.loop_pattern {
            vec![self.selected_order.min(order.len() - 1)]
        } else {
            (0..order.len()).collect()
        };
        let (events, marks, total) = schedule_orders(&self.project, 48_000.0, &slots);
        // Start resets the host clock to -PREROLL, so it must arrive before
        // the scheduled notes. A note with `at: 0` then falls just after the
        // preroll; if it arrived before Start while the host clock was past
        // zero, the whole song would fire at once and finish before playback.
        let mut all = vec![
            json!({"t": "panic"}),
            json!({"t": "stop"}),
            json!({"t": "start"}),
            self.project.tuning_message(),
        ];
        // The session sync already loaded the sample bank into this host
        // connection, so Play only carries it when it was never sent.
        let sent = self.host_samples_sent;
        all.extend(events.into_iter().filter(|m| !(sent && m["t"] == "smp")));
        self.host.sync_plugins(&self.project, None, &self.crashed_plugins, &mut all);
        self.host.send(all);
        self.host_samples_sent = true;
        self.marks = marks;
        self.playing = true;
        self.mod_params.begin_play();
        self.play_started = Some(Instant::now());
        self.play_total = total as f64 / 48_000.0;
        let mode = if self.loop_pattern {
            format!("pattern loop · slot {:02X}", slots[0])
        } else if self.loop_song {
            "song loop".into()
        } else {
            "song".into()
        };
        self.status = format!(
            "Playing {mode} · {} order entries · {:.1} s",
            slots.len(),
            self.play_total
        );
    }

    pub(crate) fn toggle_play(&mut self) {
        if self.playing {
            self.stop();
        } else {
            self.play();
        }
    }

    /// Seconds into the transport, matching the playhead's host frame clock.
    fn transport_seconds(&self) -> f64 {
        let Some(started) = self.play_started else {
            return 0.0;
        };
        let meters = self.host.meters();
        let now = Instant::now();
        let frame = if meters.frame_at.is_some_and(|at| at >= started) {
            meters.frame_now(now)
        } else {
            None
        }
        .unwrap_or_else(|| started.elapsed().as_secs_f64() * 48_000.0 - PREROLL_FRAMES);
        (frame / 48_000.0).max(0.0)
    }

    /// The order slot and row under the playhead. Uses the host's transport
    /// frame when it is fresh, with the wall clock as a fallback.
    pub(crate) fn playhead(&self) -> Option<(usize, usize)> {
        if !self.playing {
            return None;
        }
        let started = self.play_started?;
        let meters = self.host.meters();
        let now = Instant::now();
        // Ignore a pos report that predates this run's Start, so a loop restart
        // cannot briefly read the previous run's frame.
        let frame = if meters.frame_at.is_some_and(|at| at >= started) {
            meters.frame_now(now)
        } else {
            None
        }
        .unwrap_or_else(|| started.elapsed().as_secs_f64() * 48_000.0 - PREROLL_FRAMES);
        let mark = self
            .marks
            .iter()
            .rev()
            .find(|m| m.frame as f64 <= frame)
            .or_else(|| self.marks.first())?;
        Some((mark.order, mark.row))
    }

    /// Row of the playhead if it is on the pattern the editor shows.
    pub(crate) fn pattern_playhead(&self) -> Option<usize> {
        let (oi, row) = self.playhead()?;
        let pat = *self.project.order().get(oi)?;
        (pat == self.pattern).then_some(row)
    }

    pub(crate) fn set_loop_song(&mut self, on: bool) {
        if self.loop_song == on {
            return;
        }
        self.loop_song = on;
        self.project.json["loopSong"] = json!(on);
        self.dirty = true;
    }

    pub(crate) fn set_loop_pattern(&mut self, on: bool) {
        if self.loop_pattern == on {
            return;
        }
        self.loop_pattern = on;
        self.project.json["loopPattern"] = json!(on);
        self.dirty = true;
    }

    // ------------------------------------------------------------- editing

    pub(crate) fn advance_row(&mut self) {
        let rows = self.project.pattern_rows(self.pattern);
        if rows == 0 {
            return;
        }
        let step = self.step.max(1) as usize;
        self.cursor_row = (self.cursor_row + step) % rows;
        self.reset_anchor();
        self.hex_first = false;
        self.scroll_cursor = true;
    }

    pub(crate) fn type_note(&mut self, semitone: i32) {
        if !self.edit_mode || self.project.pattern_count() == 0 {
            return;
        }
        let dpo = self.project.degrees_per_octave().max(1.0);
        // Each tracker key writes one degree of the octave, as in the HTML app:
        // twelve keys cover the lower octave and twelve the upper one for any EDO.
        let degree = (self.octave as f64 * dpo + semitone as f64).round();
        self.write_degree(degree);
    }

    pub(crate) fn write_note_special(&mut self, degree: f64) {
        if !self.edit_mode || self.project.pattern_count() == 0 {
            return;
        }
        let (p, r, t) = (self.pattern, self.cursor_row, self.cursor_track);
        self.push_undo();
        if self.project.set_note(p, r, t, degree, self.instrument as u64) {
            self.dirty = true;
            self.status = if degree <= -1.5 { "Note cut".into() } else { "Note off".into() };
            self.advance_row();
        }
    }

    pub(crate) fn write_degree(&mut self, degree: f64) {
        if !self.edit_mode || self.project.pattern_count() == 0 {
            return;
        }
        let (p, r, t) = (self.pattern, self.cursor_row, self.cursor_track);
        self.push_undo();
        if self.project.set_note(p, r, t, degree, self.instrument as u64) {
            self.dirty = true;
            self.advance_row();
        }
    }

    pub(crate) fn type_hex(&mut self, digit: u8) {
        if !self.edit_mode || self.project.pattern_count() == 0 {
            return;
        }
        let (p, r, t) = (self.pattern, self.cursor_row, self.cursor_track);
        match self.edit_field {
            Field::Inst => {
                let cur = self.project.cell_inst(p, r, t).unwrap_or(0);
                let next = if self.hex_first {
                    (cur & 0xF0) | digit as u64
                } else {
                    (digit as u64) << 4
                };
                let next = next.min(0xFF);
                self.push_undo();
                self.project.set_cell_inst(p, r, t, Some(next));
                self.dirty = true;
                if self.hex_first {
                    self.hex_first = false;
                    self.edit_field = Field::Vol;
                    // A finished instrument number becomes the one the
                    // Instrument panel edits.
                    if (next as usize) < self.project.instrument_count() {
                        self.instrument = next as usize;
                    }
                } else {
                    self.hex_first = true;
                }
            }
            Field::Vol => {
                let cur = self.project.cell_vol(p, r, t).unwrap_or(0);
                let next = if self.hex_first {
                    (cur & 0xF0) | digit as u64
                } else {
                    (digit as u64) << 4
                };
                self.push_undo();
                self.project.set_cell_vol(p, r, t, Some(next.min(0x7F)));
                self.dirty = true;
                self.hex_first = !self.hex_first;
            }
            Field::Fx | Field::Note => {}
        }
    }

    /// Type one key in the FX field, as the HTML tracker does. On an empty
    /// effect the key picks the command: digits 0–9, A–F for 10–15 and G–V for
    /// 16–31. Once a command is there, hex digits shift into the value byte.
    pub(crate) fn type_fx_key(&mut self, key: egui::Key) {
        if !self.edit_mode || self.project.pattern_count() == 0 {
            return;
        }
        let (p, r, t) = (self.pattern, self.cursor_row, self.cursor_track);
        let cur = self.project.cell_fx_pair(p, r, t);
        let Some((cmd, next)) = fx_key_step(cur, key) else {
            return;
        };
        if cur == Some((cmd, next)) {
            return;
        }
        self.push_undo();
        if self.project.set_cell_fx(p, r, t, Some((cmd as u64, next as u64))) {
            self.dirty = true;
            self.hex_first = false;
            self.status = format!(
                "FX {} · {}",
                crate::model::fx_text(cmd, next),
                crate::model::fx_name(cmd)
            );
        }
    }

    pub(crate) fn move_cursor_row(&mut self, delta: isize, extend: bool) {
        let rows = self.project.pattern_rows(self.pattern) as isize;
        if rows <= 0 {
            return;
        }
        self.cursor_row = (self.cursor_row as isize + delta).clamp(0, rows - 1) as usize;
        if !extend {
            self.reset_anchor();
        }
        self.hex_first = false;
        self.scroll_cursor = true;
    }

    pub(crate) fn move_cursor_track(&mut self, delta: isize) {
        let tracks = self.project.track_count(self.pattern) as isize;
        if tracks <= 0 {
            return;
        }
        let track = (self.cursor_track as isize + delta).clamp(0, tracks - 1) as usize;
        self.select_track(track, Field::Note);
    }

    /// Move the cursor to a track and field. Only a track change points the
    /// Instrument panel at the new track's instrument, so a pick made in the
    /// panel stays while the cursor stays on the same track.
    pub(crate) fn select_track(&mut self, track: usize, field: Field) {
        let changed = track != self.cursor_track;
        self.cursor_track = track;
        self.edit_field = field;
        self.hex_first = false;
        if changed {
            self.sync_instrument_to_track();
        }
    }

    /// Point the Instrument panel at the selected track's instrument.
    pub(crate) fn sync_instrument_to_track(&mut self) {
        if let Some(i) = self.project.edit_instrument_for_track(
            self.pattern,
            self.cursor_row,
            self.cursor_track,
        ) {
            self.instrument = i;
        }
    }

    /// Collapse the block selection onto the cursor without a status message.
    pub(crate) fn reset_anchor(&mut self) {
        self.anchor_row = self.cursor_row;
        self.anchor_track = self.cursor_track;
    }

    /// The Pattern tab's block selection rectangle, clamped to the pattern.
    pub(crate) fn selection_bounds(&self) -> BlockSel {
        let rows = self.project.pattern_rows(self.pattern);
        let tracks = self.project.track_count(self.pattern);
        let max_row = rows.saturating_sub(1);
        let max_track = tracks.saturating_sub(1);
        let ar = self.anchor_row.min(max_row);
        let at = self.anchor_track.min(max_track);
        let cr = self.cursor_row.min(max_row);
        let ct = self.cursor_track.min(max_track);
        BlockSel {
            r0: ar.min(cr),
            r1: ar.max(cr),
            t0: at.min(ct),
            t1: at.max(ct),
        }
    }

    /// True when the Pattern tab owns the keyboard: no start screen, dialog,
    /// modal sheet or floating tool is open. The caller checks text focus.
    pub(crate) fn pattern_block_active(&self) -> bool {
        self.tab == Tab::Pattern
            && !self.show_welcome
            && self.midi_take_view.is_none()
            && self.tuning_editor.is_none()
            && !self.browser.open
            && self.param_sheet.is_none()
            && !self.show_prefs
            && !self.show_guide
            && !self.rhythm.open
            && !self.chord_library.open
            && !self.chord_wheel.open
            && !self.spiral.open
            && !self.scale_explorer.open
    }

    /// Extend the block selection to every cell of the current pattern.
    pub(crate) fn select_all_pattern(&mut self) {
        let rows = self.project.pattern_rows(self.pattern);
        let tracks = self.project.track_count(self.pattern);
        if rows == 0 || tracks == 0 {
            return;
        }
        self.anchor_row = 0;
        self.anchor_track = 0;
        self.cursor_row = rows - 1;
        let field = self.edit_field;
        self.select_track(tracks - 1, field);
        self.scroll_cursor = true;
        self.status = format!("Selected the whole pattern · {rows} × {tracks}");
    }

    /// Select every row of the cursor track.
    pub(crate) fn select_whole_track(&mut self) {
        let rows = self.project.pattern_rows(self.pattern);
        let tracks = self.project.track_count(self.pattern);
        if rows == 0 || tracks == 0 {
            return;
        }
        let track = self.cursor_track.min(tracks - 1);
        self.anchor_row = 0;
        self.anchor_track = track;
        self.cursor_row = rows - 1;
        self.hex_first = false;
        self.scroll_cursor = true;
        self.status = format!("Selected track {}", track + 1);
    }

    /// Select every track of the cursor row.
    pub(crate) fn select_whole_row(&mut self) {
        let rows = self.project.pattern_rows(self.pattern);
        let tracks = self.project.track_count(self.pattern);
        if rows == 0 || tracks == 0 {
            return;
        }
        let row = self.cursor_row.min(rows - 1);
        self.anchor_row = row;
        self.anchor_track = 0;
        let field = self.edit_field;
        self.select_track(tracks - 1, field);
        self.status = format!("Selected row {row}");
    }

    /// Collapse the block selection back to the cursor.
    pub(crate) fn collapse_selection(&mut self) {
        self.reset_anchor();
        self.status = "Selection cleared".into();
    }

    /// Marker put on the system clipboard when a block is copied or cut.
    /// egui-winit turns Cmd/Ctrl+C, X and V into Copy, Cut and Paste events
    /// instead of key presses, and only sends Paste when the system clipboard
    /// has text. The block itself stays in `self.clipboard`.
    const BLOCK_CLIPBOARD_MARKER: &'static str = "Daruma pattern block";

    /// Copy the block selection (keyboard or Edit menu) and put the marker on
    /// the system clipboard so Ctrl+V reaches the Pattern tab as a Paste event.
    pub(crate) fn copy_block(&mut self, ctx: &egui::Context) {
        self.copy_selection();
        if self.clipboard.is_some() {
            ctx.copy_text(Self::BLOCK_CLIPBOARD_MARKER.to_owned());
        }
    }

    /// Copy the selected block to the in-app block clipboard.
    pub(crate) fn copy_selection(&mut self) {
        let rows = self.project.pattern_rows(self.pattern);
        let tracks = self.project.track_count(self.pattern);
        if rows == 0 || tracks == 0 {
            return;
        }
        let sel = self.selection_bounds();
        let Some(block) = self
            .project
            .block_cells(self.pattern, sel.r0, sel.r1, sel.t0, sel.t1)
        else {
            return;
        };
        self.clipboard = Some(block);
        self.status = format!("Copied {} × {} block", sel.rows(), sel.tracks());
    }

    /// Cut the block selection (keyboard or Edit menu) and refresh the system
    /// clipboard marker so Ctrl+V still arrives when the system clipboard was empty.
    pub(crate) fn cut_block(&mut self, ctx: &egui::Context) {
        if self.cut_selection() {
            ctx.copy_text(Self::BLOCK_CLIPBOARD_MARKER.to_owned());
        }
    }

    /// Cut the selected block: copy it, then blank every cell in one undo step.
    /// Returns true when at least one cell was cleared.
    pub(crate) fn cut_selection(&mut self) -> bool {
        if !self.edit_mode || self.project.pattern_count() == 0 {
            return false;
        }
        let rows = self.project.pattern_rows(self.pattern);
        let tracks = self.project.track_count(self.pattern);
        if rows == 0 || tracks == 0 {
            return false;
        }
        let sel = self.selection_bounds();
        if !self
            .project
            .block_has_content(self.pattern, sel.r0, sel.r1, sel.t0, sel.t1)
        {
            self.status = "Nothing to cut in the selection".into();
            return false;
        }
        let Some(block) = self
            .project
            .block_cells(self.pattern, sel.r0, sel.r1, sel.t0, sel.t1)
        else {
            return false;
        };
        self.clipboard = Some(block);
        self.push_undo();
        let cleared = self
            .project
            .clear_block(self.pattern, sel.r0, sel.r1, sel.t0, sel.t1);
        if cleared == 0 {
            self.undo.pop();
            return false;
        }
        self.dirty = true;
        self.hex_first = false;
        self.status = format!("Cut {cleared} cell(s)");
        true
    }

    /// Paste the block clipboard at the cursor, clipped at the pattern edges.
    pub(crate) fn paste_selection(&mut self) {
        if !self.edit_mode || self.project.pattern_count() == 0 {
            return;
        }
        let Some(block) = self.clipboard.clone() else {
            self.status = "Paste: the clipboard is empty".into();
            return;
        };
        let rows = self.project.pattern_rows(self.pattern);
        let tracks = self.project.track_count(self.pattern);
        if rows == 0 || tracks == 0 || block.is_empty() {
            return;
        }
        let block_rows = block.len();
        let block_tracks = block.iter().map(|line| line.len()).max().unwrap_or(0);
        if block_tracks == 0 {
            return;
        }
        let (row, track) = (self.cursor_row, self.cursor_track);
        if row >= rows || track >= tracks {
            return;
        }
        self.push_undo();
        let (written_rows, written_tracks) = self
            .project
            .paste_block(self.pattern, row, track, &block);
        if written_rows == 0 || written_tracks == 0 {
            self.undo.pop();
            self.status = "Paste: no room at the cursor".into();
            return;
        }
        self.dirty = true;
        self.hex_first = false;
        let clipped_rows = block_rows.saturating_sub(written_rows);
        let clipped_tracks = block_tracks.saturating_sub(written_tracks);
        let mut status = format!("Pasted {written_rows} × {written_tracks} block at row {row}");
        if clipped_rows > 0 {
            status.push_str(&format!(
                " · {clipped_rows} row(s) clipped at the pattern end"
            ));
        }
        if clipped_tracks > 0 {
            status.push_str(&format!(
                " · {clipped_tracks} track(s) clipped at the last track"
            ));
        }
        self.status = status;
    }

    /// Clear every cell of a multi-cell block selection as one undo step.
    /// Returns false when the selection is a single cell, so the caller can
    /// clear only the cursor field instead.
    pub(crate) fn clear_selected_block(&mut self) -> bool {
        let rows = self.project.pattern_rows(self.pattern);
        let tracks = self.project.track_count(self.pattern);
        if rows == 0 || tracks == 0 {
            return false;
        }
        let sel = self.selection_bounds();
        if sel.single() {
            return false;
        }
        if !self.edit_mode || self.project.pattern_count() == 0 {
            return true;
        }
        if !self
            .project
            .block_has_content(self.pattern, sel.r0, sel.r1, sel.t0, sel.t1)
        {
            self.status = "Nothing to clear in the selection".into();
            return true;
        }
        self.push_undo();
        let cleared = self
            .project
            .clear_block(self.pattern, sel.r0, sel.r1, sel.t0, sel.t1);
        if cleared == 0 {
            self.undo.pop();
            return true;
        }
        self.dirty = true;
        self.hex_first = false;
        self.status = format!("Cleared {cleared} cell(s)");
        true
    }

    /// Focus a new instrument and the exact track that was added for it, so
    /// the tracker, piano scroll and mixer show it at once.
    pub(crate) fn focus_new_instrument(&mut self, inst: usize, track: usize) {
        self.instrument = inst;
        self.select_track(track, self.edit_field);
        self.clamp_state();
    }

    pub(crate) fn clear_current_field(&mut self) {
        if !self.edit_mode || self.project.pattern_count() == 0 {
            return;
        }
        let (p, r, t) = (self.pattern, self.cursor_row, self.cursor_track);
        // Do not push an undo step (or clear redo) when the field is already
        // empty: a plain Backspace on an empty cell changes nothing.
        let has = match self.edit_field {
            Field::Note => {
                self.project.cell_note(p, r, t).is_some()
                    || self.project.cell_vol(p, r, t).is_some()
            }
            Field::Inst => self.project.cell_inst(p, r, t).is_some(),
            Field::Vol => self.project.cell_vol(p, r, t).is_some(),
            Field::Fx => self.project.cell_fx_pair(p, r, t).is_some(),
        };
        if !has {
            return;
        }
        self.push_undo();
        let changed = match self.edit_field {
            Field::Note => {
                let a = self.project.clear_note(p, r, t);
                let b = self.project.set_cell_vol(p, r, t, None);
                a || b
            }
            Field::Inst => self.project.set_cell_inst(p, r, t, None),
            Field::Vol => self.project.set_cell_vol(p, r, t, None),
            Field::Fx => self.project.set_cell_fx(p, r, t, None),
        };
        if changed {
            self.dirty = true;
            self.hex_first = false;
        }
    }

    pub(crate) fn set_edit_field(&mut self, field: Field) {
        self.edit_field = field;
        self.hex_first = false;
    }

    /// Insert or delete a row at the cursor from the keyboard. `all` shifts
    /// every track's column; otherwise only the cursor track moves.
    pub(crate) fn edit_row_key(&mut self, insert: bool, all: bool) {
        if !self.edit_mode || self.project.pattern_count() == 0 {
            return;
        }
        let (p, r, t) = (self.pattern, self.cursor_row, self.cursor_track);
        let scope = if all { None } else { Some(t) };
        if !self.project.row_edit_changes(p, r, scope) {
            self.status = if insert {
                "Insert row: nothing below to move".into()
            } else {
                "Delete row: the rows below are already empty".into()
            };
            return;
        }
        self.push_undo();
        let changed = if insert {
            self.project.insert_row(p, r, scope)
        } else {
            self.project.delete_row(p, r, scope)
        };
        if changed {
            self.dirty = true;
            self.hex_first = false;
            let where_txt = if all {
                "all tracks".to_string()
            } else {
                format!("track {}", t + 1)
            };
            self.status = if insert {
                format!("Inserted empty row at row {r} on {where_txt}")
            } else {
                format!("Deleted row {r} on {where_txt}")
            };
        } else {
            self.undo.pop();
        }
    }

    /// Duplicate the selected cell at the next edit step, or the selected block
    /// directly below itself. Rows below the copy are overwritten, and the
    /// pattern end clips the copy.
    pub(crate) fn duplicate_selection(&mut self) {
        if !self.edit_mode || self.project.pattern_count() == 0 {
            return;
        }
        let rows = self.project.pattern_rows(self.pattern);
        let tracks = self.project.track_count(self.pattern);
        if rows == 0 || tracks == 0 {
            return;
        }
        let sel = self.selection_bounds();
        if sel.single() {
            let (p, r, t) = (self.pattern, sel.r0, sel.t0);
            let lines = self.project.pattern_rows(p);
            let step = self.step.max(1) as usize;
            let target_row = r.saturating_add(step);
            // Check before push_undo so a no-op never clears the redo stack.
            if target_row >= lines {
                self.status = "Duplicate: no room below the cursor row".into();
                return;
            }
            if !self.project.cell_has_content_at(p, r, t) {
                self.status = "Duplicate: the cell is empty".into();
                return;
            }
            let replaced = self.project.cell_has_content_at(p, target_row, t);
            self.push_undo();
            if let Some(target) = self.project.duplicate_cell(p, r, t, step) {
                self.cursor_row = target;
                self.anchor_row = target;
                self.anchor_track = t;
                self.hex_first = false;
                self.scroll_cursor = true;
                self.dirty = true;
                self.status = format!(
                    "Duplicated cell to row {target}{}",
                    if replaced { " (overwrites)" } else { "" }
                );
            } else {
                self.undo.pop();
                self.status = "Duplicate: the cell is empty".into();
            }
            return;
        }
        let start = sel.r1 + 1;
        if start >= rows {
            self.status = "Duplicate: the selection ends at the last row".into();
            return;
        }
        if !self
            .project
            .block_has_content(self.pattern, sel.r0, sel.r1, sel.t0, sel.t1)
        {
            self.status = "Duplicate: the block is empty".into();
            return;
        }
        let Some(block) = self
            .project
            .block_cells(self.pattern, sel.r0, sel.r1, sel.t0, sel.t1)
        else {
            return;
        };
        self.push_undo();
        let (written, _) = self
            .project
            .paste_block(self.pattern, start, sel.t0, &block);
        if written == 0 {
            self.undo.pop();
            self.status = "Duplicate: the selection ends at the last row".into();
            return;
        }
        let clipped = block.len().saturating_sub(written);
        self.anchor_row = start;
        self.anchor_track = sel.t0;
        self.cursor_row = start + written - 1;
        let field = self.edit_field;
        self.select_track(sel.t1, field);
        self.hex_first = false;
        self.scroll_cursor = true;
        self.dirty = true;
        self.status = if clipped > 0 {
            format!(
                "Duplicated {written} row(s) at row {start} — {clipped} row(s) clipped at the pattern end"
            )
        } else {
            format!("Duplicated {written} row(s) at row {start}")
        };
    }

    // ---------------------------------------------------- block transforms

    /// Run one block transform as a single undo step. `op` returns `Some(result)`
    /// when it changed the project, or `None` when nothing changed. A no-op
    /// leaves the undo stack, redo history and dirty flag untouched.
    fn commit_block_op<T, F>(&mut self, op: F) -> Option<T>
    where
        F: FnOnce(&mut Project) -> Option<T>,
    {
        let snapshot = self.snapshot();
        let result = op(&mut self.project)?;
        self.push_undo_snapshot(snapshot);
        self.dirty = true;
        self.hex_first = false;
        Some(result)
    }

    /// Transpose the selected block by one degree, or one tuning period when
    /// `period` is set. Chords move with their root and notes clamp to the
    /// tuning range.
    pub(crate) fn block_transpose(&mut self, up: bool, period: bool) {
        if !self.edit_mode || self.project.pattern_count() == 0 {
            return;
        }
        let pattern = self.pattern;
        let rows = self.project.pattern_rows(pattern);
        let tracks = self.project.track_count(pattern);
        if rows == 0 || tracks == 0 {
            return;
        }
        let step = if period {
            self.project.tuning_divisions().max(1.0).round()
        } else {
            1.0
        };
        let delta = if up { step } else { -step };
        let sel = self.selection_bounds();
        let Some(changed) = self.commit_block_op(|p| {
            let n = p.block_transpose(pattern, sel.r0, sel.r1, sel.t0, sel.t1, delta);
            (n > 0).then_some(n)
        }) else {
            self.status = "Transpose: no notes moved in the block".into();
            return;
        };
        self.status = format!(
            "Transposed {changed} note(s) in {} row(s) by {delta:+.0} degree(s)",
            sel.rows()
        );
    }

    /// Interpolate the cursor column (volume or FX) between the first and
    /// last rows of the selected block, per track.
    pub(crate) fn block_interpolate(&mut self) {
        if !self.edit_mode || self.project.pattern_count() == 0 {
            return;
        }
        let pattern = self.pattern;
        let rows = self.project.pattern_rows(pattern);
        let tracks = self.project.track_count(pattern);
        if rows == 0 || tracks == 0 {
            return;
        }
        let volume = match self.edit_field {
            Field::Vol => true,
            Field::Fx => false,
            _ => {
                self.status = "Interpolate: put the cursor in the volume or FX column".into();
                return;
            }
        };
        let sel = self.selection_bounds();
        let steps = sel.r1.saturating_sub(sel.r0);
        if steps < 2 {
            self.status = "Interpolate: select at least three rows".into();
            return;
        }
        let Some(touched) = self.commit_block_op(|p| {
            let n = p.block_interpolate(pattern, sel.r0, sel.r1, sel.t0, sel.t1, volume);
            (n > 0).then_some(n)
        }) else {
            self.status = "Interpolate: the block ends need a value in this column".into();
            return;
        };
        self.status = format!(
            "Interpolated {touched} {} cell(s) over {} rows",
            if volume { "volume" } else { "FX" },
            steps + 1
        );
    }

    /// Halve or double the selected rows in place. The pattern keeps its
    /// length and the selection follows the scaled block.
    pub(crate) fn block_scale(&mut self, expand: bool) {
        if !self.edit_mode || self.project.pattern_count() == 0 {
            return;
        }
        let pattern = self.pattern;
        let rows = self.project.pattern_rows(pattern);
        let tracks = self.project.track_count(pattern);
        if rows == 0 || tracks == 0 {
            return;
        }
        let sel = self.selection_bounds();
        let Some((scaled, lost)) =
            self.commit_block_op(|p| p.scale_block_rows(pattern, sel.r0, sel.r1, expand))
        else {
            return;
        };
        let rows = self.project.pattern_rows(pattern);
        let tracks = self.project.track_count(pattern);
        self.anchor_row = sel.r0;
        self.anchor_track = sel.t0.min(tracks.saturating_sub(1));
        self.cursor_row = (sel.r0 + scaled.saturating_sub(1)).min(rows.saturating_sub(1));
        self.cursor_track = sel.t1.min(tracks.saturating_sub(1));
        self.scroll_cursor = true;
        let tail = if lost > 0 {
            format!(", {lost} row(s) fell off the end")
        } else {
            String::new()
        };
        self.status = format!(
            "{} {} row(s) into {scaled}{tail}",
            if expand { "Expanded" } else { "Shrank" },
            sel.rows()
        );
    }

    /// Reverse the rows of the selected block, keeping every cell field with
    /// its row.
    pub(crate) fn block_reverse(&mut self) {
        if !self.edit_mode || self.project.pattern_count() == 0 {
            return;
        }
        let pattern = self.pattern;
        let rows = self.project.pattern_rows(pattern);
        let tracks = self.project.track_count(pattern);
        if rows == 0 || tracks == 0 {
            return;
        }
        let sel = self.selection_bounds();
        if sel.rows() < 2 {
            self.status = "Reverse: select at least two rows".into();
            return;
        }
        let Some(reversed) = self.commit_block_op(|p| {
            let n = p.block_reverse(pattern, sel.r0, sel.r1, sel.t0, sel.t1);
            (n > 0).then_some(n)
        }) else {
            return;
        };
        self.status = format!(
            "Reversed {reversed} row(s) across {} track{}",
            sel.tracks(),
            if sel.tracks() == 1 { "" } else { "s" }
        );
    }

    /// Mirror the notes of the selected block around its own pitch axis.
    pub(crate) fn block_invert(&mut self) {
        if !self.edit_mode || self.project.pattern_count() == 0 {
            return;
        }
        let pattern = self.pattern;
        let rows = self.project.pattern_rows(pattern);
        let tracks = self.project.track_count(pattern);
        if rows == 0 || tracks == 0 {
            return;
        }
        let sel = self.selection_bounds();
        let Some(changed) = self.commit_block_op(|p| {
            let n = p.block_invert(pattern, sel.r0, sel.r1, sel.t0, sel.t1);
            (n > 0).then_some(n)
        }) else {
            self.status = "Invert: the block needs notes at two or more pitches".into();
            return;
        };
        self.status = format!("Inverted {changed} note(s) around the block's pitch axis");
    }

    /// Fill empty rows between each track's first and last note in the
    /// selected block with a straight line of degrees.
    pub(crate) fn block_glissando(&mut self) {
        if !self.edit_mode || self.project.pattern_count() == 0 {
            return;
        }
        let pattern = self.pattern;
        let rows = self.project.pattern_rows(pattern);
        let tracks = self.project.track_count(pattern);
        if rows == 0 || tracks == 0 {
            return;
        }
        let sel = self.selection_bounds();
        let Some(written) = self.commit_block_op(|p| {
            let n = p.block_glissando(pattern, sel.r0, sel.r1, sel.t0, sel.t1);
            (n > 0).then_some(n)
        }) else {
            self.status = "Glissando: put a note at each end of a track in the block".into();
            return;
        };
        self.status = format!("Glissando filled {written} empty row(s) between notes");
    }

    /// Vary the volume of every note in the selected block. `seed` makes the
    /// jitter repeatable from the keyboard handler and in tests.
    pub(crate) fn block_humanize(&mut self, seed: u64) {
        if !self.edit_mode || self.project.pattern_count() == 0 {
            return;
        }
        let pattern = self.pattern;
        let rows = self.project.pattern_rows(pattern);
        let tracks = self.project.track_count(pattern);
        if rows == 0 || tracks == 0 {
            return;
        }
        let sel = self.selection_bounds();
        let Some(changed) = self.commit_block_op(|p| {
            let n = p.block_humanize(pattern, sel.r0, sel.r1, sel.t0, sel.t1, seed);
            (n > 0).then_some(n)
        }) else {
            self.status = "Humanize: no note velocities changed in the block".into();
            return;
        };
        self.status = format!("Humanized {changed} note(s) — ⌘Z to undo");
    }

    /// Add or remove one note column (voice) on the cursor track.
    pub(crate) fn change_note_columns(&mut self, delta: isize) {
        let t = self.cursor_track;
        if t >= self.project.track_count_song() {
            return;
        }
        let before = self.project.track_voices(t);
        let next = (before as isize + delta).clamp(1, crate::model::MAX_VOICES as isize) as usize;
        if next == before {
            self.status = format!("Track {:02}: already at {next} note column(s)", t + 1);
            return;
        }
        self.push_undo();
        if self.project.set_track_voices(t, next) {
            self.host.send(vec![json!({"t": "trackvoices", "tr": t, "voices": next})]);
            self.dirty = true;
            self.status = format!("Track {:02}: {next} note column(s)", t + 1);
        } else {
            self.undo.pop();
        }
    }

    /// Mute or solo the cursor track from the pattern grid.
    pub(crate) fn toggle_track_mix(&mut self, mute: bool) {
        let t = self.cursor_track;
        if t >= self.project.track_count_song() {
            return;
        }
        self.push_undo();
        if mute {
            let next = !self.project.track_mute(t);
            self.project.set_track_mute(t, next);
            self.status = format!("Track {:02}: {}", t + 1, if next { "muted" } else { "unmuted" });
        } else {
            let next = !self.project.track_solo(t);
            self.project.set_track_solo(t, next);
            self.status = format!("Track {:02}: {}", t + 1, if next { "solo on" } else { "solo off" });
        }
        self.broadcast_track_audible();
        self.dirty = true;
    }

    /// Change the edit step from the keyboard; the toolbar field follows.
    pub(crate) fn step_by(&mut self, delta: isize) {
        let next = (self.step as isize + delta).clamp(0, 16) as i32;
        if next != self.step {
            self.step = next;
            self.status = format!("Edit step {next}");
        }
    }

    // ------------------------------------------------------------- keyboard

    pub(crate) fn handle_keys(&mut self, ctx: &egui::Context) {
        // Release held computer keys even while a modal sheet owns the
        // keyboard, so a key let go behind the sheet cannot stay sounding.
        if self.piano.open {
            let mut released: Vec<egui::Key> = Vec::new();
            ctx.input(|input| {
                for event in &input.events {
                    if let egui::Event::Key {
                        key,
                        pressed: false,
                        ..
                    } = event
                    {
                        released.push(*key);
                    }
                }
            });
            for key in released {
                self.piano_key_release(key);
            }
        }
        if self.show_welcome {
            if ctx.input(|i| i.key_pressed(egui::Key::Escape)) {
                self.show_welcome = false;
                self.welcome_pending = None;
            }
            return;
        }
        // The recorded-take window is modal: Escape discards it, and no edit
        // or transport key reaches the editor behind it.
        if self.midi_take_view.is_some() {
            if ctx.input(|i| i.key_pressed(egui::Key::Escape)) {
                self.discard_midi_take();
            }
            return;
        }
        // The tuning editor is modal: Escape cancels it and no edit or
        // transport key reaches the editor behind it.
        if self.tuning_editor.is_some() {
            if ctx.input(|i| i.key_pressed(egui::Key::Escape)) {
                self.tuning_editor = None;
            }
            return;
        }
        // The plugin browser and parameter sheet are modal: note and transport
        // keys must not edit the pattern or start playback behind them.
        if self.browser.open || self.param_sheet.is_some() {
            if ctx.input(|i| i.key_pressed(egui::Key::Escape)) {
                if self.param_sheet.is_some() {
                    self.param_sheet = None;
                } else {
                    self.browser.open = false;
                }
            }
            return;
        }
        let mut presses: Vec<(egui::Key, egui::Modifiers, bool)> = Vec::new();
        let mut releases: Vec<egui::Key> = Vec::new();
        let (mut block_copy, mut block_cut, mut block_paste) = (false, false, false);
        ctx.input(|input| {
            for event in &input.events {
                match event {
                    egui::Event::Key {
                        key,
                        pressed: true,
                        modifiers,
                        repeat,
                        ..
                    } => presses.push((*key, *modifiers, *repeat)),
                    egui::Event::Key {
                        key,
                        pressed: false,
                        ..
                    } => releases.push(*key),
                    // egui-winit reports clipboard shortcuts as these events,
                    // not as Key presses.
                    egui::Event::Copy => block_copy = true,
                    egui::Event::Cut => block_cut = true,
                    egui::Event::Paste(_) => block_paste = true,
                    _ => {}
                }
            }
        });
        if presses.is_empty()
            && releases.is_empty()
            && !block_copy
            && !block_cut
            && !block_paste
        {
            return;
        }
        // F1 opens the Guide from any tab, text field or open tool, as the
        // macOS menu shortcut does. Pressing it again keeps the Guide open.
        if presses.iter().any(|(key, _, _)| *key == egui::Key::F1) {
            self.close_floating_windows();
            self.show_welcome = false;
            self.welcome_pending = None;
            self.show_guide = true;
            return;
        }
        if self.piano.open {
            for key in &releases {
                self.piano_key_release(*key);
            }
        }
        if presses.iter().any(|(key, _, _)| *key == egui::Key::Escape) && self.piano.open {
            self.close_piano();
            // Escape closes every open picker, as it does on the web: the
            // chord wheel and Snail Keys blocks below still see this press.
            if !self.chord_wheel.open && !self.spiral.open {
                return;
            }
        }
        if self.rhythm.open && ctx.input(|i| i.key_pressed(egui::Key::Escape)) {
            self.close_rhythm();
            return;
        }
        if ctx.wants_keyboard_input() {
            if self.piano.open {
                self.piano_release_keys();
            }
            return;
        }
        if self.pattern_block_active() {
            if block_copy {
                self.copy_block(ctx);
            }
            if block_cut {
                self.cut_block(ctx);
            }
            if block_paste {
                self.paste_selection();
            }
        }
        for (key, mods, repeat) in presses {
            if mods.command {
                // Pattern block keys: copy, cut, paste, select all and the
                // block duplicate. They wait while a sheet or floating tool is
                // open, as the other pattern keys do.
                if self.pattern_block_active() {
                    match key {
                        egui::Key::C => {
                            self.copy_block(ctx);
                            continue;
                        }
                        egui::Key::X => {
                            self.cut_block(ctx);
                            continue;
                        }
                        egui::Key::V => {
                            self.paste_selection();
                            continue;
                        }
                        egui::Key::A => {
                            self.select_all_pattern();
                            continue;
                        }
                        egui::Key::D => {
                            self.duplicate_selection();
                            continue;
                        }
                        _ => {}
                    }
                }
                match key {
                    egui::Key::S => self.save(mods.shift),
                    egui::Key::O => self.open_dialog(),
                    egui::Key::Z => {
                        if mods.shift {
                            self.redo();
                        } else {
                            self.undo();
                        }
                    }
                    egui::Key::Y => self.redo(),
                    egui::Key::Num1 => self.tab = Tab::Pattern,
                    egui::Key::Num2 => self.tab = Tab::Roll,
                    egui::Key::Num3 => self.tab = Tab::Arranger,
                    egui::Key::Num4 => self.tab = Tab::Mixer,
                    egui::Key::Num5 => self.tab = Tab::Studio,
                    egui::Key::K => self.toggle_chord_wheel(),
                    egui::Key::J => self.toggle_spiral(),
                    egui::Key::I => self.toggle_piano_keys(),
                    egui::Key::E => self.toggle_rhythm(rhythm::RhythmTab::Euclid),
                    egui::Key::G => self.toggle_rhythm(rhythm::RhythmTab::PolyMetatron),
                    _ => {}
                }
                continue;
            }
            if self.piano.open && !mods.alt {
                if self.piano.mode == pianokeys::PianoMode::Keys && !mods.shift {
                    if key == egui::Key::Minus {
                        self.piano_set_octave(self.octave - 1, ctx);
                        continue;
                    }
                    if key == egui::Key::Equals {
                        self.piano_set_octave(self.octave + 1, ctx);
                        continue;
                    }
                    if key_semitone(key).is_some() {
                        if !repeat {
                            self.piano_key_press(key, ctx);
                        }
                        continue;
                    }
                }
            }
            if self.rhythm.open {
                if key == egui::Key::Escape {
                    self.close_rhythm();
                    continue;
                }
                if key == egui::Key::ArrowLeft || key == egui::Key::ArrowRight {
                    self.rhythm.tab = if self.rhythm.tab == rhythm::RhythmTab::Euclid {
                        rhythm::RhythmTab::PolyMetatron
                    } else {
                        rhythm::RhythmTab::Euclid
                    };
                }
                continue;
            }
            if self.chord_library.open {
                if key == egui::Key::Escape {
                    self.chord_library.open = false;
                }
                continue;
            }
            if self.chord_wheel.open {
                // Snail Keys can stay open beside Chordomat. Arrow keys always
                // walk the wheel; Return belongs to Snail Keys while its Hold
                // latch is on (to commit the held chord) and Shift+Enter is
                // always Snail Keys'. With Snail Keys open, keys the wheel does
                // not use fall through so the spiral and the pattern still work.
                let mut consumed = false;
                match key {
                    egui::Key::Escape => {
                        self.chord_wheel.open = false;
                        if self.spiral.open {
                            self.close_spiral();
                        }
                        consumed = true;
                    }
                    egui::Key::ArrowRight | egui::Key::ArrowDown => {
                        self.chord_wheel.step_hover(1);
                        consumed = true;
                    }
                    egui::Key::ArrowLeft | egui::Key::ArrowUp => {
                        self.chord_wheel.step_hover(-1);
                        consumed = true;
                    }
                    egui::Key::Enter
                        if !mods.shift && !(self.spiral.open && self.spiral.hold) =>
                    {
                        consumed = true;
                        if let Some(pick) = self.chord_wheel.hover_id() {
                            if self.chord_wheel.hold {
                                if pick.is_some() {
                                    let root = self.chord_root();
                                    let slot = self.chord_wheel.hover;
                                    self.send_chord_audition(slot, Instant::now(), root);
                                } else {
                                    self.chord_wheel.held = None;
                                    self.chord_wheel.pending = None;
                                    self.stop_chord_audition();
                                }
                            }
                            self.apply_chord_pick(pick);
                            self.chord_wheel.open = false;
                        }
                    }
                    _ => {}
                }
                if consumed || !self.spiral.open {
                    continue;
                }
            }
            if self.spiral.open {
                if key == egui::Key::Escape {
                    self.close_spiral();
                    continue;
                }
                if key == egui::Key::OpenBracket {
                    self.spiral_step_hover(-1);
                    continue;
                }
                if key == egui::Key::CloseBracket {
                    self.spiral_step_hover(1);
                    continue;
                }
                if key == egui::Key::OpenCurlyBracket {
                    self.spiral_step_octave(-1);
                    continue;
                }
                if key == egui::Key::CloseCurlyBracket {
                    self.spiral_step_octave(1);
                    continue;
                }
                if key == egui::Key::Enter && self.spiral.hold {
                    if mods.shift {
                        self.spiral_toggle_hovered();
                    } else {
                        self.spiral_commit_held();
                    }
                    continue;
                }
                if key == egui::Key::Enter && mods.shift {
                    self.spiral_take_hovered();
                    continue;
                }
            }
            if self.scale_explorer.open {
                if key == egui::Key::Escape {
                    self.scale_explorer.open = false;
                }
                continue;
            }
            if self.show_prefs || self.show_guide {
                if key == egui::Key::Escape || key == egui::Key::G {
                    self.show_prefs = false;
                    self.show_guide = false;
                }
                continue;
            }
            // Pattern and order edits from the keyboard, in the pattern and
            // arranger views only.
            if mods.alt && mods.shift && matches!(self.tab, Tab::Pattern | Tab::Arranger) {
                match key {
                    egui::Key::N => {
                        self.new_pattern();
                        continue;
                    }
                    egui::Key::D => {
                        self.duplicate_current_pattern();
                        continue;
                    }
                    egui::Key::O => {
                        self.add_current_to_order();
                        continue;
                    }
                    egui::Key::X => {
                        self.remove_selected_order();
                        continue;
                    }
                    egui::Key::PageUp => {
                        self.step_order_slot(-1);
                        continue;
                    }
                    egui::Key::PageDown => {
                        self.step_order_slot(1);
                        continue;
                    }
                    _ => {}
                }
            }
            // The Guide card lists order stepping as Alt+PageUp / Alt+PageDown
            // (no Shift). Accept that chord as well as the Alt+Shift alias above.
            if mods.alt && matches!(self.tab, Tab::Pattern | Tab::Arranger) {
                match key {
                    egui::Key::PageUp => {
                        self.step_order_slot(-1);
                        continue;
                    }
                    egui::Key::PageDown => {
                        self.step_order_slot(1);
                        continue;
                    }
                    _ => {}
                }
            }
            // Pattern block transforms: transpose by degree or period,
            // interpolate volume / FX, shrink / expand rows, and the four
            // transforms under Alt+Shift. Overlays above already took their
            // keys, and Edit mode gates every change.
            if self.tab == Tab::Pattern && mods.alt {
                if mods.shift {
                    match key {
                        egui::Key::R => {
                            self.block_reverse();
                            continue;
                        }
                        egui::Key::I => {
                            self.block_invert();
                            continue;
                        }
                        egui::Key::G => {
                            self.block_glissando();
                            continue;
                        }
                        egui::Key::H => {
                            self.block_humanize(ctx.input(|i| i.time).to_bits());
                            continue;
                        }
                        _ => {}
                    }
                }
                match key {
                    egui::Key::ArrowUp => {
                        self.block_transpose(true, mods.shift);
                        continue;
                    }
                    egui::Key::ArrowDown => {
                        self.block_transpose(false, mods.shift);
                        continue;
                    }
                    egui::Key::OpenBracket | egui::Key::OpenCurlyBracket => {
                        self.block_scale(false);
                        continue;
                    }
                    egui::Key::CloseBracket | egui::Key::CloseCurlyBracket => {
                        self.block_scale(true);
                        continue;
                    }
                    egui::Key::I if !mods.shift => {
                        self.block_interpolate();
                        continue;
                    }
                    _ => {}
                }
            }
            if key == egui::Key::Escape {
                if self.playing {
                    self.stop();
                }
                continue;
            }
            if key == egui::Key::Space {
                self.toggle_play();
                continue;
            }
            if key == egui::Key::Minus {
                self.octave = (self.octave - 1).clamp(0, 9);
                continue;
            }
            if key == egui::Key::Equals {
                self.octave = (self.octave + 1).clamp(0, 9);
                continue;
            }
            let pattern_or_roll = matches!(self.tab, Tab::Pattern | Tab::Roll);
            if self.tab == Tab::Pattern && mods.alt && mods.shift {
                match key {
                    egui::Key::T => {
                        self.select_whole_track();
                        continue;
                    }
                    egui::Key::L => {
                        self.select_whole_row();
                        continue;
                    }
                    egui::Key::A => {
                        self.collapse_selection();
                        continue;
                    }
                    _ => {}
                }
            }
            if pattern_or_roll && mods.alt && mods.shift {
                match key {
                    egui::Key::ArrowRight => {
                        self.change_note_columns(1);
                        continue;
                    }
                    egui::Key::ArrowLeft => {
                        self.change_note_columns(-1);
                        continue;
                    }
                    egui::Key::M => {
                        self.toggle_track_mix(true);
                        continue;
                    }
                    egui::Key::S => {
                        self.toggle_track_mix(false);
                        continue;
                    }
                    _ => {}
                }
            }
            if pattern_or_roll && mods.alt && key == egui::Key::Period {
                self.step_by(1);
                continue;
            }
            if pattern_or_roll && mods.alt && key == egui::Key::Comma {
                self.step_by(-1);
                continue;
            }
            if self.tab == Tab::Pattern && mods.alt && key == egui::Key::Enter {
                self.edit_row_key(true, mods.shift);
                continue;
            }
            if self.tab == Tab::Pattern
                && mods.alt
                && matches!(key, egui::Key::Backspace | egui::Key::Delete)
            {
                self.edit_row_key(false, mods.shift);
                continue;
            }
            match self.tab {
                Tab::Pattern => self.pattern_key(key, mods.shift),
                Tab::Roll => self.roll_key(key, mods),
                _ => {}
            }
        }
    }

    fn pattern_key(&mut self, key: egui::Key, shift: bool) {
        use egui::Key::*;
        let rows = self.project.pattern_rows(self.pattern);
        let tracks = self.project.track_count(self.pattern);
        if rows == 0 || tracks == 0 {
            return;
        }
        match key {
            ArrowUp => self.move_cursor_row(-1, shift),
            ArrowDown => self.move_cursor_row(1, shift),
            PageUp => self.move_cursor_row(-16, shift),
            PageDown => self.move_cursor_row(16, shift),
            Home => {
                self.cursor_row = 0;
                self.hex_first = false;
                self.scroll_cursor = true;
                if !shift {
                    self.reset_anchor();
                }
            }
            End => {
                self.cursor_row = rows - 1;
                self.hex_first = false;
                self.scroll_cursor = true;
                if !shift {
                    self.reset_anchor();
                }
            }
            ArrowLeft => {
                let (field, dt) = step_pattern_field(self.edit_field, -1);
                if dt < 0 {
                    if self.cursor_track > 0 {
                        self.select_track(self.cursor_track - 1, field);
                    }
                } else {
                    self.set_edit_field(field);
                }
                if !shift {
                    self.reset_anchor();
                }
            }
            ArrowRight => {
                let (field, dt) = step_pattern_field(self.edit_field, 1);
                if dt > 0 {
                    if self.cursor_track + 1 < tracks {
                        self.select_track(self.cursor_track + 1, field);
                    }
                } else {
                    self.set_edit_field(field);
                }
                if !shift {
                    self.reset_anchor();
                }
            }
            Tab => {
                let delta = if shift { -1 } else { 1 };
                let track = (self.cursor_track as isize + delta)
                    .rem_euclid(tracks as isize) as usize;
                self.select_track(track, Field::Note);
                if !shift {
                    self.reset_anchor();
                }
            }
            Enter => self.advance_row(),
            Backspace | Delete => {
                if !self.clear_selected_block() {
                    self.clear_current_field();
                }
            }
            _ => {
                if self.edit_field == Field::Fx {
                    self.type_fx_key(key);
                    return;
                }
                if self.edit_field != Field::Note {
                    if let Some(d) = hex_digit(key) {
                        self.type_hex(d);
                        return;
                    }
                    if key != Backspace && key != Delete {
                        if let Some(semi) = key_semitone(key) {
                            let _ = semi;
                        }
                    }
                } else if self.edit_mode {
                    if key == Num0 {
                        self.write_note_special(-2.0);
                    } else if key == Num1 {
                        self.write_note_special(-1.0);
                    } else if let Some(off) = key_semitone(key) {
                        self.type_note(off);
                    }
                }
            }
        }
    }

    fn roll_key(&mut self, key: egui::Key, mods: egui::Modifiers) {
        use egui::Key::*;
        let rows = self.project.pattern_rows(self.pattern);
        let tracks = self.project.track_count(self.pattern);
        if rows == 0 || tracks == 0 {
            return;
        }
        if self.roll.has_selection() {
            match key {
                Backspace | Delete => {
                    self.roll_erase_selected();
                    return;
                }
                ArrowUp | ArrowDown if mods.alt => {
                    let up = key == ArrowUp;
                    self.roll_transpose_selected(up, mods.shift);
                    return;
                }
                _ => {}
            }
        }
        let shift = mods.shift;
        match key {
            ArrowUp => self.move_cursor_row(-1, false),
            ArrowDown => self.move_cursor_row(1, false),
            PageUp => self.move_cursor_row(-16, false),
            PageDown => self.move_cursor_row(16, false),
            ArrowLeft | ArrowRight => {
                let before = self.cursor_track;
                self.move_cursor_track(if key == ArrowLeft { -1 } else { 1 });
                if self.cursor_track != before {
                    self.roll.clear_transient();
                    let track = self.cursor_track;
                    self.roll_editing_status(track);
                }
            }
            Tab => {
                let delta = if shift { -1 } else { 1 };
                let n = tracks as isize;
                let next = (self.cursor_track as isize + delta).rem_euclid(n) as usize;
                if next != self.cursor_track {
                    self.cursor_track = next;
                    self.roll.clear_transient();
                    let track = self.cursor_track;
                    self.roll_editing_status(track);
                }
                self.hex_first = false;
            }
            Enter => self.advance_row(),
            Backspace | Delete => {
                if self.edit_mode {
                    let (r, t) = (self.cursor_row, self.cursor_track);
                    self.roll_erase_cell(r, t);
                }
            }
            _ => {
                if self.edit_mode {
                    if key == Num0 {
                        self.write_note_special(-2.0);
                    } else if key == Num1 {
                        self.write_note_special(-1.0);
                    } else if let Some(off) = key_semitone(key) {
                        self.type_note(off);
                    }
                }
            }
        }
    }

    // ---------------------------------------------------------- view helpers

    pub(crate) fn pattern_notes(&self, pattern: usize, only_track: Option<usize>) -> Vec<(usize, usize, f64, usize)> {
        let mut out = Vec::new();
        if pattern >= self.project.pattern_count() {
            return out;
        }
        let rows = self.project.pattern_rows(pattern);
        let tracks = self.project.track_count(pattern);
        for row in 0..rows {
            for tr in 0..tracks {
                if let Some(t) = only_track {
                    if tr != t {
                        continue;
                    }
                }
                if let Some(note) = self.project.cell_note(pattern, row, tr) {
                    if note < 0.0 {
                        continue;
                    }
                    let inst = self.project.cell_inst(pattern, row, tr).unwrap_or(0) as usize;
                    out.push((row, tr, note, inst));
                }
            }
        }
        out
    }

    pub(crate) fn new_pattern(&mut self) {
        self.push_undo();
        let idx = self.project.add_pattern();
        let order_len = self.project.order().len();
        self.project.add_order_slot(idx);
        self.pattern = idx;
        self.selected_order = order_len;
        self.cursor_row = 0;
        self.cursor_track = 0;
        self.anchor_row = 0;
        self.anchor_track = 0;
        self.edit_field = Field::Note;
        self.dirty = true;
        self.status = format!("New pattern {} · added to order", self.project.pattern_name(idx));
    }

    pub(crate) fn duplicate_current_pattern(&mut self) {
        self.push_undo();
        if let Some(idx) = self.project.duplicate_pattern(self.pattern) {
            let order_len = self.project.order().len();
            self.project.add_order_slot(idx);
            self.pattern = idx;
            self.selected_order = order_len;
            self.reset_anchor();
            self.dirty = true;
            self.status = format!("Duplicated pattern -> {}", self.project.pattern_name(idx));
        }
    }

    pub(crate) fn transpose_pattern(&mut self, delta: f64) {
        let p = self.pattern;
        let rows = self.project.pattern_rows(p);
        let tracks = self.project.track_count(p);
        self.push_undo();
        let mut count = 0;
        for r in 0..rows {
            for t in 0..tracks {
                if let Some(n) = self.project.cell_note(p, r, t) {
                    let next = (n + delta).max(0.0);
                    self.project.json["patterns"][p]["rows"][r][t]["note"] = json!(next);
                    count += 1;
                }
            }
        }
        if count > 0 {
            self.dirty = true;
            self.status = format!("Transposed {count} notes by {delta:+.0}");
        } else {
            self.undo.pop();
            self.status = "No notes to transpose".into();
        }
    }

    /// Set the spelling of the first note column. Extra columns stay beside
    /// it, as in the web app.
    pub(crate) fn set_notation(&mut self, notation: crate::notation::Notation) {
        if self.notation == notation {
            return;
        }
        let previous = self.notation;
        self.notation = notation;
        // The old first spelling stays beside the new one, as in the web app.
        self.notation_columns.retain(|n| *n != notation);
        if !self.notation_columns.contains(&previous) {
            self.notation_columns.push(previous);
        }
        let order = |n: &crate::notation::Notation| {
            crate::notation::Notation::ALL
                .iter()
                .position(|x| x == n)
                .unwrap_or(usize::MAX)
        };
        self.notation_columns.sort_by_key(order);
        self.status = format!("First column: {}", notation.label());
    }

    /// Add or remove one note column beside the first column.
    pub(crate) fn toggle_notation_column(&mut self, notation: crate::notation::Notation) {
        if notation == self.notation {
            return;
        }
        let label = notation.label();
        if let Some(pos) = self.notation_columns.iter().position(|n| *n == notation) {
            self.notation_columns.remove(pos);
            self.status = format!("{label} column removed");
        } else {
            self.notation_columns.push(notation);
            let order = |n: &crate::notation::Notation| {
                crate::notation::Notation::ALL
                    .iter()
                    .position(|x| x == n)
                    .unwrap_or(usize::MAX)
            };
            self.notation_columns.sort_by_key(order);
            self.status = format!("{label} column added");
        }
    }

    /// Every note column, primary first, in the order the grid draws them.
    pub(crate) fn note_notations(&self) -> Vec<crate::notation::Notation> {
        let mut out = vec![self.notation];
        out.extend(self.notation_columns.iter().copied());
        out
    }

    pub(crate) fn select_pattern(&mut self, pat: usize) {
        if pat < self.project.pattern_count() {
            self.pattern = pat;
            self.cursor_row = 0;
            self.cursor_track = 0;
            self.reset_anchor();
            self.edit_field = Field::Note;
            self.hex_first = false;
            if let Some(slot) = self.project.order().iter().position(|p| *p == pat) {
                self.selected_order = slot;
            }
        }
    }

    pub(crate) fn select_order_slot(&mut self, slot: usize) {
        if let Some(pat) = self.project.order().get(slot).copied() {
            self.selected_order = slot;
            self.pattern = pat;
            self.cursor_row = 0;
            self.cursor_track = 0;
            self.reset_anchor();
            self.edit_field = Field::Note;
            self.hex_first = false;
        }
    }

    /// Step through the song order, wrapping at both ends.
    pub(crate) fn step_order_slot(&mut self, delta: isize) {
        let len = self.project.order().len();
        if len < 2 {
            self.status = "Keep at least one order slot".into();
            return;
        }
        let next = (self.selected_order as isize + delta).rem_euclid(len as isize) as usize;
        self.select_order_slot(next);
        self.status = format!("Order {}/{} · pattern {}", next + 1, len, self.pattern + 1);
    }

    pub(crate) fn send_chain(&self, inst: usize) {
        let mut msgs = vec![chain_message(&self.project, inst)];
        self.host.sync_plugins(&self.project, Some(inst), &self.crashed_plugins, &mut msgs);
        self.host.send(msgs);
    }

    /// Tuning, hosted samples (only when the host connection does not hold
    /// them yet), chains, modulation assignments and hosted plugins for the
    /// whole song. `clear_insts` also empties that many old host instrument
    /// slots and their hosted insert slots (project changes).
    fn session_sync_messages(&self, clear_insts: usize) -> Vec<Value> {
        let mut msgs = song_sync_messages(
            &self.project,
            !self.host_samples_sent,
            clear_insts,
        );
        self.host
            .sync_plugins(&self.project, None, &self.crashed_plugins, &mut msgs);
        msgs
    }

    /// Send the whole song session sync and mark the sample bank as sent.
    fn send_session_sync(&mut self, clear_insts: usize) {
        let msgs = self.session_sync_messages(clear_insts);
        self.host.send(msgs);
        self.host_samples_sent = true;
    }

    /// Add the hosted sample bank to `msgs` when the current host connection
    /// does not hold it yet, and mark it sent.
    fn append_samples(&mut self, msgs: &mut Vec<Value>) {
        if !self.host_samples_sent {
            msgs.extend(self.project.sample_messages());
            self.host_samples_sent = true;
        }
    }

    /// Send every chain, hosted plugin, hosted sample and modulation
    /// assignment of the open song when the host connection comes up,
    /// including a project opened straight from Finder. This loads the song
    /// into the host before Play.
    fn sync_host_session(&mut self) {
        self.send_session_sync(0);
        if !self.playing {
            self.mod_params
                .schedule_open_restore(&self.host, &self.project, true);
        }
    }

    pub(crate) fn send_mix(&self, inst: usize) {
        self.host.send(vec![json!({
            "t": "mix",
            "inst": inst,
            "gain": self.project.instrument_gain(inst),
            "pan": self.project.instrument_pan(inst),
        })]);
    }

    pub(crate) fn send_mod(&self, inst: usize) {
        self.host.send(vec![self.project.mod_message(inst)]);
    }

    /// Send the PaulStretch settings for one zone so sounding notes of that
    /// zone follow the edit live. A missing `ps` turns the stretcher off.
    pub(crate) fn send_zone_ps(&self, inst: usize, zi: usize) {
        if inst >= self.project.instrument_count() {
            return;
        }
        let ps = self.project.json["instruments"][inst]["zones"]
            .get(zi)
            .and_then(|z| z.get("ps"));
        let key = format!("zone:{zi}");
        self.host
            .send(vec![crate::ps::live_message(inst, &key, ps)]);
    }

    /// Send the PaulStretch settings for one Studio clip to the instrument
    /// voice that owns its sample. Resample and granular clips turn the
    /// stretcher off; palette clips without an owning zone send nothing.
    pub(crate) fn send_clip_ps(&self, ci: usize) {
        let Some(clip) = self.project.json.get("clips").and_then(|c| c.get(ci)) else {
            return;
        };
        let Some(sid) = clip.get("sampleId").and_then(|v| v.as_str()) else {
            return;
        };
        let mut voice: Option<(usize, Option<&Value>)> = None;
        for inst in 0..self.project.instrument_count() {
            let Some(zones) = self.project.json["instruments"][inst]
                .get("zones")
                .and_then(|z| z.as_array())
            else {
                continue;
            };
            if let Some(zone) = zones.iter().find(|z| {
                z.get("sampleId").and_then(|v| v.as_str()) == Some(sid)
                    && !z.get("mute").and_then(|v| v.as_bool()).unwrap_or(false)
            }) {
                voice = Some((inst, zone.get("ps")));
                break;
            }
        }
        let Some((inst, zone_ps)) = voice else {
            return;
        };
        let mode = clip.get("mode").and_then(|v| v.as_str()).unwrap_or("resample");
        let ps = if mode == "paulstretch" {
            Some(
                clip.get("ps")
                    .filter(|p| p.is_object())
                    .or(zone_ps)
                    .cloned()
                    .unwrap_or_else(|| crate::ps::PaulStretch::default().to_value()),
            )
        } else {
            None
        };
        let key = format!("clip:{ci}");
        self.host
            .send(vec![crate::ps::live_message(inst, &key, ps.as_ref())]);
    }
}

pub(crate) fn hex_digit(key: egui::Key) -> Option<u8> {
    use egui::Key::*;
    let num = [Num0, Num1, Num2, Num3, Num4, Num5, Num6, Num7, Num8, Num9];
    if let Some(i) = num.iter().position(|k| *k == key) {
        return Some(i as u8);
    }
    let alpha = [A, B, C, D, E, F];
    alpha.iter().position(|k| *k == key).map(|i| i as u8 + 10)
}

/// A key as the command code it picks in an empty FX cell: digits 0–9,
/// letters A–F for 10–15 and G–V for 16–31 (`parseFxCode` in `src/stepfx.ts`).
pub(crate) fn fx_command_from_key(key: egui::Key) -> Option<u8> {
    use egui::Key::*;
    let num = [Num0, Num1, Num2, Num3, Num4, Num5, Num6, Num7, Num8, Num9];
    if let Some(i) = num.iter().position(|k| *k == key) {
        return Some(i as u8);
    }
    let alpha = [
        A, B, C, D, E, F, G, H, I, J, K, L, M, N, O, P, Q, R, S, T, U, V,
    ];
    alpha.iter().position(|k| *k == key).map(|i| i as u8 + 10)
}

/// The next FX cell state for one key, or `None` when the key does nothing.
/// On an empty cell a command key writes `{cmd, 0}`; with an effect already
/// in the cell only a hex digit acts, shifting into the value byte.
pub(crate) fn fx_key_step(cur: Option<(i32, i32)>, key: egui::Key) -> Option<(i32, i32)> {
    match cur {
        None => fx_command_from_key(key).map(|cmd| (cmd as i32, 0)),
        Some((cmd, val)) => {
            hex_digit(key).map(|d| (cmd, ((val << 4) | d as i32) & 0xff))
        }
    }
}

/// Move the cursor one field left (`dir = -1`) or right (`dir = 1`). The second
/// value is the track step to take: 0 stays on the track, -1 / +1 cross to the
/// neighbouring track at its last / first field.
pub(crate) fn step_pattern_field(field: Field, dir: isize) -> (Field, isize) {
    let fields = [Field::Note, Field::Inst, Field::Vol, Field::Fx];
    let idx = fields.iter().position(|f| *f == field).unwrap_or(0) as isize;
    let next = idx + dir;
    if next < 0 {
        (Field::Fx, -1)
    } else if next >= fields.len() as isize {
        (Field::Note, 1)
    } else {
        (fields[next as usize], 0)
    }
}

pub(crate) fn key_semitone(key: egui::Key) -> Option<i32> {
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

pub(crate) fn wave_title(wave: &str) -> String {
    let mut chars = wave.chars();
    match chars.next() {
        Some(first) => format!("{}{}", first.to_uppercase(), chars.as_str()),
        None => String::new(),
    }
}

pub(crate) fn truncate(s: &str, max: usize) -> String {
    if s.chars().count() <= max {
        s.to_string()
    } else {
        let mut out: String = s.chars().take(max.saturating_sub(3)).collect();
        out.push_str("...");
        out
    }
}

pub(crate) fn fmt_time(seconds: f64) -> String {
    let total = seconds.max(0.0);
    let m = (total / 60.0).floor() as u64;
    let s = total - m as f64 * 60.0;
    format!("{m}:{s:04.1}")
}

pub(crate) fn db_text(gain: f64) -> String {
    if gain <= 0.0001 {
        "-inf dB".into()
    } else {
        format!("{:+.1} dB", 20.0 * gain.max(1e-6).log10())
    }
}

/// Tracker note name for a degree, matching the HTML `noteName`: `C-4` and
/// `C#4` in plain 12-EDO, and a zero-padded `step.octave` pair (for example
/// `17.1` in 31-EDO) in every other tuning.
pub(crate) fn degree_name(project: &Project, degree: i64) -> String {
    if project.tuning_is_12edo() {
        const NAMES: [&str; 12] = [
            "C-", "C#", "D-", "D#", "E-", "F-", "F#", "G-", "G#", "A-", "A#", "B-",
        ];
        let idx = degree.rem_euclid(12) as usize;
        let oct = degree.div_euclid(12);
        format!("{}{}", NAMES[idx], oct)
    } else {
        let dpo = project.degrees_per_octave().round().max(1.0) as i64;
        let step = degree.rem_euclid(dpo);
        let oct = degree.div_euclid(dpo);
        let width = (dpo - 1).max(1).to_string().len();
        format!("{:0width$}.{}", step, oct, width = width)
    }
}

/// Tuning, hosted samples, voice chains and modulation assignments for a whole
/// song while the transport is stopped. `samples` adds the hosted sample
/// bank. `clear_insts` first clears that many old host instrument plugin
/// slots (project changes). The app adds the new song's hosted plugin state
/// after these messages.
fn song_sync_messages(project: &Project, samples: bool, clear_insts: usize) -> Vec<Value> {
    let mut msgs = vec![project.tuning_message()];
    if samples {
        msgs.extend(project.sample_messages());
    }
    plugins::clear_plugin_slots(clear_insts, &mut msgs);
    for inst in 0..project.instrument_count() {
        msgs.push(chain_message(project, inst));
        msgs.push(project.mod_message(inst));
    }
    msgs
}

pub(crate) fn jnum(v: &Value, key: &str, default: f64) -> f64 {
    v.get(key)
        .and_then(|x| x.as_f64())
        .filter(|x| x.is_finite())
        .unwrap_or(default)
}

pub(crate) fn jbool(v: &Value, key: &str, default: bool) -> bool {
    v.get(key).and_then(|x| x.as_bool()).unwrap_or(default)
}

impl eframe::App for NativeApp {
    fn update(&mut self, ctx: &egui::Context, frame: &mut eframe::Frame) {
        for path in self.open_inbox.take() {
            self.receive_open_request(path, ctx);
        }
        self.menu.sync_locale();
        for action in self.menu.take_actions() {
            self.perform_menu_action(action, ctx);
        }
        self.menu.sync_locale();
        self.poll_test_note(ctx);
        if let Some(msg) = self.host.status() {
            let failed = msg.contains("not reachable") || msg.contains("disconnected");
            if failed {
                self.playing = false;
                self.play_started = None;
                self.marks.clear();
                self.host_samples_sent = false;
                self.host_arch = None;
                self.host_platform = None;
                self.host_pid = None;
                self.midi_devices.clear();
                self.midi_voices.clear();
                self.host_failed_chord_audition(ctx);
                self.release_picker_holds();
                self.close_spiral();
                self.close_piano();
                self.rhythm.open = false;
                self.scale_explorer.open = false;
                self.finish_midi_take();
                self.mod_params.host_lost();
                self.mod_param_waits.clear();
                self.status = msg;
            } else if !(self.playing && msg == "audio host connected") {
                self.status = msg;
            }
        }
        self.pump_meters(ctx);
        self.pump_plugins(ctx);
        // Playback follow switches pattern after handle_keys so a key press on
        // the boundary frame acts on the pattern that was on screen, never on
        // the new pattern through an old roll selection.
        let mut follow_switch: Option<(usize, usize, usize, usize)> = None;
        if self.playing {
            let finished = self
                .play_started
                .is_some_and(|s| s.elapsed().as_secs_f64() > self.play_total + 0.15);
            if finished {
                if self.loop_song || self.loop_pattern {
                    self.play();
                } else {
                    self.stop();
                }
            }
            let pointer_pressed = ctx.input(|i| {
                i.pointer.button_pressed(egui::PointerButton::Primary)
                    || i.pointer.button_pressed(egui::PointerButton::Secondary)
            });
            if self.follow && !self.roll_dragging() && !pointer_pressed {
                if let Some((oi, row)) = self.playhead() {
                    let playing_pat = self.project.order().get(oi).copied();
                    if matches!(self.tab, Tab::Pattern | Tab::Roll) {
                        if let Some(pat) = playing_pat {
                            if pat != self.pattern && pat < self.project.pattern_count() {
                                follow_switch = Some((self.pattern, pat, oi, row));
                            }
                        }
                    }
                    if follow_switch.is_none()
                        && matches!(self.tab, Tab::Pattern | Tab::Roll)
                        && self.project.order().get(oi).copied() == Some(self.pattern)
                    {
                        let rows = self.project.pattern_rows(self.pattern);
                        if row < rows {
                            self.cursor_row = row;
                            self.reset_anchor();
                        }
                    }
                }
            }
            ctx.request_repaint_after(Duration::from_millis(33));
        }
        self.sync_roll_pattern();
        self.handle_keys(ctx);
        if let Some((old_pat, pat, oi, row)) = follow_switch {
            if self.playing
                && self.follow
                && matches!(self.tab, Tab::Pattern | Tab::Roll)
                && self.pattern == old_pat
                && pat < self.project.pattern_count()
            {
                self.follow_switch_pattern(pat, oi, row);
            }
        }
        // A pending Learn belongs to the Studio page; leaving it or opening an
        // overlay cancels the arm.
        if self.midi_learn_blocked() {
            self.midi_learn_armed = None;
        }
        self.clamp_state();

        let want_title = format!(
            "{}{} - Daruma Rusty",
            self.project.title(),
            if self.dirty { " *" } else { "" }
        );
        if want_title != self.last_window_title {
            ctx.send_viewport_cmd(egui::ViewportCommand::Title(want_title.clone()));
            self.last_window_title = want_title;
        }

        self.top_bar(ctx);
        self.status_bar(ctx);
        self.left_panel(ctx);
        self.right_panel(ctx);
        self.central_panel(ctx);
        self.windows(ctx);
        self.lissajous_windows(ctx);
        self.plugin_windows(ctx);
        self.chord_wheel_window(ctx);
        self.chord_library_window(ctx);
        self.tuning_editor_window(ctx);
        self.scale_explorer_window(ctx);
        self.spiral_window(ctx);
        self.piano_window(ctx);
        self.rhythm_window(ctx);
        if self.show_welcome {
            self.welcome_overlay(ctx);
        }
        self.save_shelf_if_changed(frame);
    }

    fn save(&mut self, storage: &mut dyn eframe::Storage) {
        self.write_settings(storage);
    }
}

impl NativeApp {
    /// Write the settings value into eframe storage.
    fn write_settings(&self, storage: &mut dyn eframe::Storage) {
        crate::settings::Settings {
            pattern: self.pattern,
            cursor_row: self.cursor_row,
            cursor_track: self.cursor_track,
            octave: self.octave,
            instrument: self.instrument,
            locale: i18n::active_locale().code().to_string(),
            theme: crate::theme::current_id(),
            chord_library: self.chord_library.data.clone(),
            midi_input: self.midi_input.clone(),
            tuning_bank: self.tuning_bank.clone(),
            panels: self.panels,
            notation: self.notation.id().to_string(),
            columns: {
                let mut columns = vec![self.notation.id().to_string()];
                columns.extend(self.notation_columns.iter().map(|n| n.id().to_string()));
                columns
            },
            euclid_lines: Some(self.euclid_lines.clone()),
            generator: self.generator.clone(),
        }
        .save(storage);
    }

    /// The chord shelf and tuning bank are saved immediately when they change,
    /// like the HTML app, so a saved or deleted entry is not lost if the app is
    /// closed abruptly.
    fn save_shelf_if_changed(&mut self, frame: &mut eframe::Frame) {
        if self.saved_library == self.chord_library.data && self.saved_tunings == self.tuning_bank {
            return;
        }
        if let Some(storage) = frame.storage_mut() {
            self.write_settings(storage);
            storage.flush();
            self.saved_library = self.chord_library.data.clone();
            self.saved_tunings = self.tuning_bank.clone();
        }
    }
}

pub(crate) fn empty_project() -> Project {
    let empty_cell = json!({ "note": null, "inst": null, "vol": null, "fx": null });
    let rows: Vec<Value> = (0..32).map(|_| json!([empty_cell.clone()])).collect();
    Project {
        json: json!({
            "title": "Empty",
            "bpm": 125, "speed": 6,
            "tuning": { "name": "12-EDO", "divisions": 12, "periodCents": 1200, "rootHz": 16.351597831287414, "steps": null },
            "tracks": [ { "name": "Track 1", "gain": 1, "voices": 4 } ],
            "instruments": [ { "name": "Instrument 1", "wave": "saw", "attack": 0.005, "decay": 0.2, "sustain": 0.5, "release": 0.2, "cutoff": 4000, "res": 0.2, "gain": 0.8, "pan": 0.5, "mod": Project::default_mod() } ],
            "patterns": [ { "name": "Pattern 1", "lines": 32, "rows": rows } ],
            "order": [0],
            "returns": [
                { "name": "Return A", "gain": 0.7, "pan": 0.5, "type": "lowpass", "cutoff": 8000, "res": 0.1 },
                { "name": "Return B", "gain": 0.7, "pan": 0.5, "type": "lowpass", "cutoff": 8000, "res": 0.1 },
                { "name": "Return C", "gain": 0.7, "pan": 0.5, "type": "lowpass", "cutoff": 8000, "res": 0.1 },
                { "name": "Return D", "gain": 0.7, "pan": 0.5, "type": "lowpass", "cutoff": 8000, "res": 0.1 }
            ],
            "vcas": [ { "name": "VCA 1", "gain": 1.0 } ],
            "clips": []
        }),
    }
}

/// Frame shared by the centre modal windows (Scale explorer, rhythm window).
pub(crate) fn center_modal_frame() -> egui::Frame {
    egui::Frame::new()
        .fill(pal().panel)
        .stroke(egui::Stroke::new(1.0_f32, pal().line))
        .corner_radius(egui::CornerRadius::same(10))
        .inner_margin(egui::Margin::same(16))
}

#[allow(dead_code)]
pub(crate) fn accent_text(text: &str) -> RichText {
    RichText::new(text).color(pal().accent)
}

#[allow(dead_code)]
pub(crate) fn right_layout(ui: &mut egui::Ui, add: impl FnOnce(&mut egui::Ui)) {
    ui.with_layout(Layout::right_to_left(Align::Center), |ui| {
        add(ui);
    });
}

#[allow(dead_code)]
pub(crate) fn dim_color() -> Color32 {
    pal().dim
}

/// Every live plugin target in a song: each instrument's source plugin and
/// each active hosted insert. Used to read the latest patches for a save or
/// before an undo or redo restores the song.
fn plugin_state_targets(project: &Project) -> Vec<PluginStateTarget> {
    let mut out = Vec::new();
    for inst in 0..project.instrument_count() {
        if let Some(pid) = project.instrument_plugin(inst) {
            out.push(PluginStateTarget {
                cache_key: format!("i:{inst}:{pid}"),
                plugin_id: pid,
                inst,
                fx: None,
                uid: None,
            });
        }
        for d in plugins::plugin_devices(project, inst) {
            if !d.active || d.id.is_empty() {
                continue;
            }
            out.push(PluginStateTarget {
                cache_key: format!("fx:{}", d.uid),
                plugin_id: d.id,
                inst,
                fx: Some(d.slot),
                uid: Some(d.uid),
            });
        }
    }
    out
}

/// Put the newest cached patch on every instrument plugin and insert that is
/// missing one (or on all of them when `fill_only_missing` is false).
fn hydrate_project_patches(
    project: &mut Project,
    patch_cache: &std::collections::HashMap<String, (String, String)>,
    fill_only_missing: bool,
) {
    if patch_cache.is_empty() {
        return;
    }
    let count = project.instrument_count();
    for inst in 0..count {
        if let Some(pid) = project.instrument_plugin(inst) {
            if let Some((cpid, data)) = patch_cache.get(&format!("i:{inst}:{pid}")) {
                if cpid == &pid
                    && (!fill_only_missing || project.instrument_plugin_state(inst).is_empty())
                {
                    project.set_instrument_plugin_state(inst, data);
                }
            }
        }
    }
    let mut writes: Vec<(usize, usize, String)> = Vec::new();
    for inst in 0..count {
        let Some(chain) = project.json["instruments"][inst]
            .get("fx")
            .and_then(|v| v.as_array())
        else {
            continue;
        };
        for (di, dev) in chain.iter().enumerate() {
            if dev.get("kind").and_then(|v| v.as_str()) != Some("plugin") {
                continue;
            }
            let Some(pid) = dev.get("pluginId").and_then(|v| v.as_str()) else {
                continue;
            };
            let uid = dev
                .get("uid")
                .and_then(|v| v.as_str())
                .filter(|s| !s.is_empty())
                .unwrap_or(pid);
            let current = dev.get("pluginState").and_then(|v| v.as_str()).unwrap_or("");
            if fill_only_missing && !current.is_empty() {
                continue;
            }
            if let Some((cpid, data)) = patch_cache.get(&format!("fx:{uid}")) {
                if cpid == pid && !data.is_empty() {
                    writes.push((inst, di, data.clone()));
                }
            }
        }
    }
    for (inst, di, data) in writes {
        project.json["instruments"][inst]["fx"][di]["pluginState"] = json!(data);
    }
}

/// Remove plugin patches from an undo snapshot: the blobs belong to the host,
/// and `patch_cache` keeps the newest copy per target.
fn strip_plugin_states(j: &mut Value) {
    let Some(list) = j.get_mut("instruments").and_then(|v| v.as_array_mut()) else {
        return;
    };
    for inst in list {
        if let Some(obj) = inst.as_object_mut() {
            obj.remove("pluginState");
        }
        if let Some(fx) = inst.get_mut("fx").and_then(|v| v.as_array_mut()) {
            for dev in fx {
                if let Some(o) = dev.as_object_mut() {
                    o.remove("pluginState");
                }
            }
        }
    }
}

impl NativeApp {
    // ------------------------------------------------------------- plugins

    /// The display name of a scanned plugin, falling back to its id.
    pub(crate) fn plugin_name(&self, id: &str) -> String {
        plugins::find_plugin(&self.browser.plugins, id)
            .map(|p| p.name.clone())
            .filter(|n| !n.is_empty())
            .unwrap_or_else(|| id.to_string())
    }

    /// Open the plugin browser for an instrument's source or its effect chain.
    pub(crate) fn open_plugin_browser(&mut self, mode: plugins::PickMode) {
        let inst = self.instrument;
        self.browser.open(&self.host, mode, inst);
    }

    /// Restart the audio host under Rosetta so an Intel-only plugin can load.
    /// Only an Apple silicon host sends the `intel` flag. The app stops that
    /// host and starts edo-host through `/usr/bin/arch -x86_64`; the link
    /// worker reconnects and resends the whole session, which loads the
    /// plugin on the Rosetta host with the song around it.
    fn switch_host_for_intel(&mut self, name: &str, error: &str) {
        if self.switching_intel {
            return;
        }
        if self.host_platform.as_deref() != Some("macos")
            || self.host_arch.as_deref() != Some("aarch64")
        {
            if !error.is_empty() {
                self.status = format!("{name}: {error}");
            }
            return;
        }
        let port = self.host.port().unwrap_or(8766);
        self.switching_intel = true;
        self.status = format!(
            "{name}: Intel-only plugin — restarting the audio host under Rosetta to load it…"
        );
        match crate::host_proc::restart_under_rosetta(self.host_pid, port) {
            Ok(note) => {
                self.status = format!("{name}: {note} — restoring the session…");
                eprintln!("[daruma-native] {name}: {note} (port {port}) — restoring the session");
            }
            Err(e) => {
                self.switching_intel = false;
                self.status = format!("{name}: could not switch the audio host to Rosetta: {e}");
                eprintln!("[daruma-native] could not switch the audio host to Rosetta: {e}");
            }
        }
    }

    /// Send the host the source plugin change for one instrument.
    pub(crate) fn send_plugin_assign(&self, inst: usize) {
        let mut msgs = Vec::new();
        self.host.sync_plugins(&self.project, Some(inst), &self.crashed_plugins, &mut msgs);
        if !msgs.is_empty() {
            self.host.send(msgs);
        }
    }

    /// Open the parameter sheet for an instrument's plugin or one insert slot.
    pub(crate) fn open_plugin_params(&mut self, inst: usize, fx: Option<usize>, name: &str) {
        if !self.host_online {
            self.host.connect();
        }
        self.param_sheet = Some(plugins::ParamSheet::open(&self.host, inst, fx, name));
        self.status = format!("Reading {name} parameters…");
    }

    fn plugin_windows(&mut self, ctx: &egui::Context) {
        let current = if self.inst_tab == InstTab::Sound {
            self.project.instrument_plugin(self.instrument)
        } else {
            None
        };
        if let Some(pick) = self
            .browser
            .show(ctx, &self.host, self.host_online, current.as_deref())
        {
            self.apply_browser_pick(pick);
        }
        if let Some(sheet) = &mut self.param_sheet {
            sheet.show(ctx);
            if !sheet.open {
                self.param_sheet = None;
            }
        }
    }

    fn apply_browser_pick(&mut self, pick: plugins::BrowserPick) {
        let inst = self.browser.target_inst;
        if inst >= self.project.instrument_count() {
            return;
        }
        let name = if pick.plugin.name.is_empty() {
            pick.plugin.id.clone()
        } else {
            pick.plugin.name.clone()
        };
        match pick.mode {
            plugins::PickMode::Instrument => {
                self.push_undo();
                self.project.set_instrument_plugin(inst, Some(&pick.plugin.id));
                self.crashed_plugins.remove(&pick.plugin.id);
                self.mod_params.invalidate(Some(inst));
                self.mod_param_waits.retain(|w| w.inst != inst);
                self.dirty = true;
                self.inst_tab = InstTab::Sound;
                self.send_plugin_assign(inst);
                self.status = format!("Loading {} into instrument {:02X}…", name, inst);
            }
            plugins::PickMode::Effect => {
                if self.crashed_plugins.contains(&pick.plugin.id) {
                    self.status = format!(
                        "{name} crashed the audio host earlier in this session — restart Daruma Rusty to try it again"
                    );
                    return;
                }
                if plugins::plugin_devices(&self.project, inst).len() >= plugins::MAX_INSERT_PLUGINS
                {
                    self.status = format!(
                        "The chain already holds {} plugins — remove one first",
                        plugins::MAX_INSERT_PLUGINS
                    );
                    return;
                }
                self.push_undo();
                let inst_json = &mut self.project.json["instruments"][inst];
                if !inst_json.get("fx").is_some_and(|v| v.is_array()) {
                    inst_json["fx"] = json!([]);
                }
                let uid = plugins::new_plugin_uid();
                if let Some(arr) = inst_json["fx"].as_array_mut() {
                    arr.push(json!({
                        "kind": "plugin", "on": true, "active": true,
                        "pluginId": pick.plugin.id, "pluginName": name,
                        "uid": uid
                    }));
                }
                self.mod_params.invalidate(Some(inst));
                self.mod_param_waits.retain(|w| w.inst != inst);
                self.dirty = true;
                self.send_chain(inst);
                self.status = format!("Loading {} into the chain…", name);
            }
        }
    }

    /// Seed the patch cache from the patches the open song already carries, so
    /// undo snapshots (which drop patches) never lose a loaded song's sound.
    fn seed_patch_cache_from_project(&mut self) {
        let count = self.project.instrument_count();
        for inst in 0..count {
            if let Some(pid) = self.project.instrument_plugin(inst) {
                let state = self.project.instrument_plugin_state(inst);
                if !state.is_empty() {
                    self.remember_patch(&format!("i:{inst}:{pid}"), &pid, &state);
                }
            }
            for d in plugins::plugin_devices(&self.project, inst) {
                if !d.state.is_empty() {
                    self.remember_patch(&format!("fx:{}", d.uid), &d.id, &d.state);
                }
            }
        }
    }

    /// Remember a plugin patch so undo, redo and a chain move can bring it back.
    fn remember_patch(&mut self, key: &str, plugin_id: &str, data: &str) {
        if data.is_empty() {
            return;
        }
        self.patch_cache
            .insert(key.to_string(), (plugin_id.to_string(), data.to_string()));
    }

    /// Put the newest cached patch on every instrument plugin and insert that
    /// is missing one (or on all of them when `fill_only_missing` is false).
    fn hydrate_patches(&mut self, fill_only_missing: bool) {
        hydrate_project_patches(&mut self.project, &self.patch_cache, fill_only_missing);
    }

    /// Write a captured patch back onto the plugin target it was read from.
    fn store_patch(&mut self, ask: &StateAsk, data: &str) {
        if data.is_empty() {
            return;
        }
        self.remember_patch(&ask.cache_key, &ask.plugin_id, data);
        match ask.fx {
            None => {
                let pid = ask.plugin_id.clone();
                if self.project.instrument_plugin(ask.inst).as_deref() == Some(pid.as_str()) {
                    self.project.set_instrument_plugin_state(ask.inst, data);
                    self.host.with_sync(|sync| {
                        if let Some(a) = sync.assigned.get_mut(&ask.inst) {
                            if a.id == pid {
                                a.state_key = data.to_string();
                            }
                        }
                    });
                }
            }
            Some(slot) => {
                let uid = ask.uid.clone().unwrap_or_default();
                self.store_insert_patch(ask.inst, slot, &uid, &ask.plugin_id, data);
                let pid = ask.plugin_id.clone();
                self.host.with_sync(|sync| {
                    if let Some(e) = sync.inserts.get_mut(&(ask.inst, slot)) {
                        if e.uid == uid && e.id == pid && e.confirmed {
                            e.patch_uid = uid.clone();
                        }
                    }
                });
            }
        }
    }

    /// Write a captured patch onto the insert at `slot` when it still holds the
    /// same plugin instance.
    fn store_insert_patch(
        &mut self,
        inst: usize,
        slot: usize,
        uid: &str,
        plugin_id: &str,
        data: &str,
    ) {
        let devices = plugins::plugin_devices(&self.project, inst);
        let Some(d) = devices.iter().find(|d| d.slot == slot) else {
            return;
        };
        if d.id != plugin_id || (!uid.is_empty() && d.uid != uid) {
            return;
        }
        let di = d.di;
        self.project.json["instruments"][inst]["fx"][di]["pluginState"] = json!(data);
        self.remember_patch(&format!("fx:{}", d.uid), plugin_id, data);
    }

    /// Apply route choices that waited for a fresh parameter list.
    fn apply_mod_param_waits(&mut self) {
        if self.mod_param_waits.is_empty() {
            return;
        }
        let waits = std::mem::take(&mut self.mod_param_waits);
        let mut keep = Vec::new();
        for wait in waits {
            let current = self.mod_params.generation(wait.inst);
            if self.mod_params.loaded_generation(wait.inst) != Some(wait.generation) {
                if current == wait.generation {
                    keep.push(wait);
                }
                continue;
            }
            if wait.inst >= self.project.instrument_count() {
                continue;
            }
            let Some(choices) = self.mod_params.choices(wait.inst).map(|c| c.to_vec()) else {
                continue;
            };
            let mut mv = self.project.mod_json(wait.inst);
            let mut changed = false;
            let mut restore: Vec<Value> = Vec::new();
            match wait.kind {
                crate::modparams::ModParamWaitKind::AutoFirst => {
                    if let Some(routes) = mv.get_mut("routes").and_then(|v| v.as_array_mut()) {
                        for route in routes.iter_mut() {
                            if route.get("dest").and_then(|v| v.as_u64())
                                != Some(crate::modparams::MOD_PLUGIN_PARAM as u64)
                                || route.get("param").is_some()
                            {
                                continue;
                            }
                            let Some(first) = choices.first() else {
                                break;
                            };
                            crate::modparams::apply_choice_to_route(route, first);
                            changed = true;
                        }
                    }
                }
                crate::modparams::ModParamWaitKind::Pick { route_index, choice } => {
                    let picked_key = crate::modparams::choice_key(&choice);
                    let next = choices
                        .iter()
                        .find(|c| crate::modparams::choice_key(c) == picked_key)
                        .or_else(|| {
                            choices
                                .iter()
                                .find(|c| c.uid == choice.uid && c.param.id == choice.param.id)
                        })
                        .or_else(|| {
                            choices.iter().find(|c| {
                                c.plugin_id == choice.plugin_id && c.param.id == choice.param.id
                            })
                        })
                        .cloned();
                    let Some(next) = next else {
                        self.status = format!(
                            "{} is no longer published by the plugin",
                            choice.label
                        );
                        continue;
                    };
                    if let Some(route) = mv
                        .get_mut("routes")
                        .and_then(|v| v.as_array_mut())
                        .and_then(|a| a.get_mut(route_index))
                    {
                        if route.get("dest").and_then(|v| v.as_u64())
                            == Some(crate::modparams::MOD_PLUGIN_PARAM as u64)
                        {
                            let previous = route.clone();
                            crate::modparams::apply_choice_to_route(route, &next);
                            if !crate::modparams::same_plugin_target(&previous, route) {
                                restore.push(previous);
                            }
                            changed = true;
                        }
                    }
                }
            }
            if changed {
                self.project.set_mod_json(wait.inst, &mv);
                self.send_mod(wait.inst);
                self.dirty = true;
                for old in restore {
                    self.mod_params.restore_route(
                        &self.host,
                        &self.project,
                        wait.inst,
                        &old,
                        self.host_online,
                    );
                }
            }
        }
        self.mod_param_waits.extend(keep);
    }

    /// Run the host-side plugin-parameter routes, or return knobs to base.
    fn plugin_mod_tick(&mut self, now: Instant) {
        let elapsed = self.transport_seconds();
        let playing = self.playing && self.host_online;
        let online = self.host_online;
        self.mod_params
            .tick(&self.host, &self.project, playing, online, elapsed, now);
    }

    /// Drain host replies and run the plugin timers; called once per frame.
    fn pump_plugins(&mut self, ctx: &egui::Context) {
        for msg in self.host.take_replies() {
            self.handle_host_reply(&msg, ctx);
        }
        self.apply_mod_param_waits();
        self.browser.tick(self.host_online);
        if let Some(sheet) = &mut self.param_sheet {
            sheet.flush(&self.host);
        }
        // Close the parameter sheet when its plugin or insert slot is gone.
        if let Some(sheet) = &self.param_sheet {
            let alive = match sheet.fx {
                None => self.project.instrument_plugin(sheet.inst).is_some(),
                Some(slot) => plugins::plugin_devices(&self.project, sheet.inst)
                    .iter()
                    .any(|d| d.slot == slot),
            };
            if !alive {
                self.param_sheet = None;
            }
        }
        let now = Instant::now();
        if self.pending_save.as_ref().is_some_and(|p| now >= p.deadline) {
            self.state_asks.retain(|_, a| a.kind != StateAskKind::Save);
            if let Some(p) = self.pending_save.take() {
                self.finish_save_to(p.path);
            }
        }
        if self.pending_fx.as_ref().is_some_and(|p| now >= p.deadline) {
            self.state_asks
                .retain(|_, a| a.kind != StateAskKind::FxAction);
            if let Some(p) = self.pending_fx.take() {
                self.apply_fx_action(p.inst, p.di, p.action);
            }
        }
        if self.pending_restore.is_some()
            && (!self.host_online
                || self
                    .pending_restore
                    .as_ref()
                    .is_some_and(|p| now >= p.deadline))
        {
            self.cancel_pending_restore();
        }
        self.plugin_mod_tick(now);
        if self.browser.open
            || self.param_sheet.is_some()
            || self.pending_save.is_some()
            || self.pending_fx.is_some()
            || self.pending_restore.is_some()
            || self.mod_params.busy()
        {
            ctx.request_repaint_after(Duration::from_millis(60));
            ctx.request_repaint();
        }
    }

    fn handle_host_reply(&mut self, msg: &Value, ctx: &egui::Context) {
        match msg.get("t").and_then(|v| v.as_str()) {
            Some("hello") => {
                if let Some(arch) = msg.get("arch").and_then(|v| v.as_str()) {
                    self.host_arch = Some(arch.to_string());
                    if arch != "aarch64" && self.switching_intel {
                        self.switching_intel = false;
                    }
                }
                if let Some(platform) = msg.get("platform").and_then(|v| v.as_str()) {
                    self.host_platform = Some(platform.to_string());
                }
                if let Some(pid) = msg.get("pid").and_then(|v| v.as_u64()) {
                    self.host_pid = Some(pid as u32);
                }
                // The host lists the MIDI input ports it has open in its hello
                // reply; the Preferences picker offers them.
                if let Some(names) = msg.get("midi").and_then(|v| v.as_array()) {
                    let devices: Vec<String> = names
                        .iter()
                        .filter_map(|n| n.as_str())
                        .filter(|n| !n.is_empty())
                        .map(|n| n.to_string())
                        .collect();
                    if devices != self.midi_devices {
                        self.midi_devices = devices;
                    }
                }
            }
            Some("midi") => self.handle_host_midi(msg),
            Some("plugins") => {
                let list: Vec<PluginInfo> = msg
                    .get("plugins")
                    .and_then(|v| v.as_array())
                    .map(|a| a.iter().map(PluginInfo::from_value).collect())
                    .unwrap_or_default();
                self.browser.got_plugins(list);
            }
            Some("params") => {
                let mut done = None;
                if let Some(sheet) = &mut self.param_sheet {
                    if sheet.got_params(msg) && !sheet.loading {
                        done = Some(format!("{}: {}", sheet.title, sheet.message));
                    }
                }
                if let Some(s) = done {
                    self.status = s;
                }
                if self.mod_params.got_params(msg, &mut self.project) {
                    self.apply_mod_param_waits();
                    ctx.request_repaint();
                }
            }
            Some("param") => {
                if let Some(sheet) = &mut self.param_sheet {
                    sheet.got_param(msg);
                }
                self.mod_params.got_param(msg);
            }
            Some("fxins") => {
                let effects = self
                    .host
                    .with_sync(|sync| plugins::fxins_reply_effects(&self.project, sync, msg));
                if let Some((msgs, status, crash, done)) = effects {
                    if !msgs.is_empty() {
                        self.host.send(msgs);
                    }
                    let ok = status.is_none() && crash.is_none();
                    let inst = msg.get("inst").and_then(|v| v.as_u64()).unwrap_or(0) as usize;
                    let slot = msg.get("slot").and_then(|v| v.as_u64()).unwrap_or(0) as usize;
                    self.mod_params.got_fxins(
                        &self.host,
                        &self.project,
                        inst,
                        slot,
                        ok,
                        self.host_online,
                    );
                    if let Some(id) = crash {
                        plugins::remember_crash(&mut self.crashed_plugins, id);
                    }
                    if let Some(s) = status {
                        self.status = s;
                    } else if let Some(s) = done {
                        self.status = s;
                    }
                    if msg.get("intel").and_then(|v| v.as_bool()).unwrap_or(false) {
                        let name = match msg.get("plugin").and_then(|v| v.as_str()) {
                            Some(id) => self.plugin_name(id),
                            None => "Plugin".to_string(),
                        };
                        let error = msg
                            .get("error")
                            .and_then(|v| v.as_str())
                            .unwrap_or("")
                            .to_string();
                        self.switch_host_for_intel(&name, &error);
                    }
                    ctx.request_repaint();
                }
            }
            Some("assign") => {
                if msg.get("intel").and_then(|v| v.as_bool()).unwrap_or(false) {
                    let name = match msg.get("plugin").and_then(|v| v.as_str()) {
                        Some(id) => self.plugin_name(id),
                        None => "Plugin".to_string(),
                    };
                    let error = msg
                        .get("error")
                        .and_then(|v| v.as_str())
                        .unwrap_or("")
                        .to_string();
                    self.switch_host_for_intel(&name, &error);
                }
            }
            Some("editor") => {
                let ok = msg.get("ok").and_then(|v| v.as_bool()).unwrap_or(false);
                if ok {
                    let w = msg.get("w").and_then(|v| v.as_u64()).unwrap_or(0);
                    let h = msg.get("h").and_then(|v| v.as_u64()).unwrap_or(0);
                    self.status = if w > 0 && h > 0 {
                        format!("Plugin window open ({w}×{h})")
                    } else {
                        "Plugin window open".into()
                    };
                } else {
                    let err = msg
                        .get("error")
                        .and_then(|v| v.as_str())
                        .unwrap_or("the plugin opened no window");
                    self.status = format!("Plugin window: {err}");
                }
            }
            Some("state") => self.handle_state_reply(msg),
            Some("log") => {
                if let Some(line) = msg.get("msg").and_then(|v| v.as_str()) {
                    if line.starts_with("load failed") || line.starts_with("insert ") {
                        self.status = line.to_string();
                    } else if let Some(rest) = line.strip_prefix("loaded '") {
                        if let Some((name, tail)) = rest.split_once("' into instrument ") {
                            let inst = tail
                                .split_whitespace()
                                .next()
                                .and_then(|s| s.parse::<usize>().ok())
                                .unwrap_or(0);
                            self.status = format!("{name} loaded into instrument {inst:02X}");
                        }
                    }
                }
            }
            _ => {}
        }
    }

    fn handle_state_reply(&mut self, msg: &Value) {
        let Some(data_val) = msg.get("data") else {
            // A `setstate` reply: only a rejection is news.
            if !msg.get("ok").and_then(|v| v.as_bool()).unwrap_or(true) {
                let inst = msg.get("inst").and_then(|v| v.as_u64()).unwrap_or(0);
                self.status = format!("The plugin rejected the saved state on instrument {inst}");
            }
            return;
        };
        let req = msg.get("req").and_then(|v| v.as_u64()).unwrap_or(0);
        let data = data_val.as_str().unwrap_or("").to_string();

        // 1) A patch read before a deactivated insert's slot is cleared.
        let park = self.host.with_sync(|sync| sync.parks.remove(&req));
        if let Some(park) = park.flatten() {
            if !data.is_empty() {
                self.store_insert_patch(park.inst, park.slot, &park.uid, &park.plugin_id, &data);
            }
            self.host.with_sync(|sync| {
                if let Some(e) = sync.inserts.get_mut(&(park.inst, park.slot)) {
                    e.park_pending = false;
                    e.patch_uid = "parked".into();
                }
            });
            let mut out = Vec::new();
            self.host.sync_plugins(&self.project, Some(park.inst), &self.crashed_plugins, &mut out);
            if !out.is_empty() {
                self.host.send(out);
            }
            return;
        }

        // 2) A save capture, chain move or undo/redo patch read.
        let Some(ask) = self.state_asks.remove(&req) else {
            return;
        };
        if !data.is_empty() {
            self.store_patch(&ask, &data);
        }
        if ask.kind == StateAskKind::Restore {
            if let Some(p) = &mut self.pending_restore {
                p.reqs.remove(&req);
            }
            if self
                .pending_restore
                .as_ref()
                .is_some_and(|p| p.reqs.is_empty())
            {
                self.finish_pending_restore();
            }
            return;
        }
        if let Some(p) = &mut self.pending_fx {
            p.reqs.remove(&req);
        }
        let fx_done = self
            .pending_fx
            .as_ref()
            .is_some_and(|p| p.reqs.is_empty());
        if fx_done {
            if let Some(p) = self.pending_fx.take() {
                self.apply_fx_action(p.inst, p.di, p.action);
            }
        }
        if ask.kind == StateAskKind::Save
            && !self
                .state_asks
                .values()
                .any(|a| a.kind == StateAskKind::Save)
        {
            if let Some(p) = self.pending_save.take() {
                self.finish_save_to(p.path);
            }
        }
    }

    /// Start a chain move or removal. When the instrument has active hosted
    /// effects, read their live patches first so moving them does not bring
    /// them back on their defaults.
    pub(crate) fn begin_fx_action(&mut self, inst: usize, di: usize, action: FxAction) {
        if self.pending_fx.is_some() || self.pending_restore.is_some() {
            return;
        }
        let active: Vec<_> = plugins::plugin_devices(&self.project, inst)
            .into_iter()
            .filter(|d| d.active && !d.id.is_empty())
            .collect();
        if !self.host_online || active.is_empty() {
            self.apply_fx_action(inst, di, action);
            return;
        }
        let mut reqs = std::collections::HashSet::new();
        let mut msgs = Vec::new();
        for d in active {
            let req = plugins::next_req();
            reqs.insert(req);
            self.state_asks.insert(
                req,
                StateAsk {
                    kind: StateAskKind::FxAction,
                    cache_key: format!("fx:{}", d.uid),
                    plugin_id: d.id.clone(),
                    inst,
                    fx: Some(d.slot),
                    uid: Some(d.uid.clone()),
                },
            );
            msgs.push(json!({"t": "getstate", "inst": inst, "fx": d.slot, "req": req}));
        }
        self.host.send(msgs);
        self.pending_fx = Some(PendingFxAction {
            inst,
            di,
            action,
            deadline: Instant::now() + Duration::from_millis(3000),
            reqs,
        });
        self.status = "Reading plugin patches before the chain changes…".into();
    }

    /// Move or remove one chain device, then tell the host.
    fn apply_fx_action(&mut self, inst: usize, di: usize, action: FxAction) {
        if inst >= self.project.instrument_count() {
            return;
        }
        let count = self.project.json["instruments"][inst]
            .get("fx")
            .and_then(|v| v.as_array())
            .map(|a| a.len())
            .unwrap_or(0);
        let mut changed = false;
        match action {
            FxAction::Up if di > 0 && di < count => {
                self.push_undo();
                if let Some(arr) = self.project.json["instruments"][inst]["fx"].as_array_mut() {
                    arr.swap(di, di - 1);
                }
                changed = true;
            }
            FxAction::Down if di + 1 < count => {
                self.push_undo();
                if let Some(arr) = self.project.json["instruments"][inst]["fx"].as_array_mut() {
                    arr.swap(di, di + 1);
                }
                changed = true;
            }
            FxAction::Remove if di < count => {
                self.push_undo();
                if let Some(arr) = self.project.json["instruments"][inst]["fx"].as_array_mut() {
                    arr.remove(di);
                }
                changed = true;
            }
            _ => {}
        }
        if changed {
            self.shift_lissajous_windows(inst, di, action);
            self.mod_params.invalidate(Some(inst));
            self.mod_param_waits.retain(|w| w.inst != inst);
            self.dirty = true;
            self.send_chain(inst);
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn tuning_project(divisions: u32) -> Project {
        Project {
            json: json!({
                "tuning": { "name": format!("{divisions}-EDO"), "type": "edo", "divisions": divisions, "periodCents": 1200, "rootHz": 16.351597831287414, "steps": null },
                "patterns": []
            }),
        }
    }

    #[test]
    fn degree_names_use_tracker_spelling_in_12_edo_and_step_pairs_elsewhere() {
        let p12 = tuning_project(12);
        assert_eq!(degree_name(&p12, 36), "C-3");
        assert_eq!(degree_name(&p12, 48), "C-4");
        assert_eq!(degree_name(&p12, 49), "C#4");
        assert_eq!(degree_name(&p12, 35), "B-2");
        let p31 = tuning_project(31);
        assert_eq!(degree_name(&p31, 0), "00.0");
        assert_eq!(degree_name(&p31, 35), "04.1");
        assert_eq!(degree_name(&p31, 48), "17.1");
        let mut p53 = tuning_project(53);
        assert_eq!(degree_name(&p53, 52), "52.0");
        assert_eq!(degree_name(&p53, 53), "00.1");
        p53.json["tuning"]["steps"] = json!([0.0, 700.0, 1200.0]);
        assert_eq!(degree_name(&p53, 4), "1.1");
    }

    #[test]
    fn song_sync_messages_load_samples_and_modulation_before_play() {
        let mut p = Project {
            json: json!({
                "tuning": { "name": "12-EDO", "type": "edo", "divisions": 12, "periodCents": 1200, "rootHz": 16.351597831287414, "steps": null },
                "instruments": [
                    {
                        "name": "Sampler", "wave": "saw", "gain": 0.5, "pan": 0.5,
                        "mod": {
                            "sources": [{ "wave": 2, "rate": 3.5 }],
                            "routes": [{ "src": 1, "dest": 3, "amount": 0.5, "by": -1, "param": 0 }]
                        }
                    }
                ],
                "patterns": []
            }),
        };
        p.json["samples"] = json!({
            "s1": { "id": "s1", "rate": 48000.0, "ch": 1, "d": "AAAAAAAAAAAAAAAAAAAAAA==" }
        });
        let msgs = song_sync_messages(&p, true, 0);
        assert_eq!(msgs[0]["t"], "tuning");
        let smp_at = msgs
            .iter()
            .position(|v| v["t"] == "smp")
            .expect("no hosted sample in the song sync");
        let chain_at = msgs
            .iter()
            .position(|v| v["t"] == "chain")
            .expect("no chain in the song sync");
        let mod_at = msgs
            .iter()
            .position(|v| v["t"] == "mod")
            .expect("no modulation assignment in the song sync");
        assert!(smp_at < chain_at && chain_at < mod_at, "bad order: {msgs:?}");
        assert_eq!(msgs[smp_at]["id"], "s1");
        assert_eq!(msgs[smp_at]["rate"], 48000.0);
        assert_eq!(msgs[smp_at]["d"], "AAAAAAAAAAAAAAAAAAAAAA==");
        assert_eq!(msgs[mod_at], p.mod_message(0));
        assert_eq!(msgs[mod_at]["sources"][0]["wave"], 2);
        assert_eq!(msgs[mod_at]["routes"][0]["dest"], 3);
        assert_eq!(msgs[mod_at]["routes"][0]["amount"], 0.5);
        // A connection that already holds the bank skips it but keeps the rest.
        let msgs = song_sync_messages(&p, false, 0);
        assert!(!msgs.iter().any(|v| v["t"] == "smp"));
        assert!(msgs.iter().any(|v| v["t"] == "chain"));
        assert_eq!(
            msgs.iter().find(|v| v["t"] == "mod").unwrap(),
            &p.mod_message(0)
        );
        // Opening another song clears two old host instrument plugin slots
        // and their insert slots before it sends the new song's messages.
        let msgs = song_sync_messages(&p, true, 2);
        let cleared: Vec<usize> = msgs
            .iter()
            .filter(|v| v["t"] == "assign" && v["plugin"] == "")
            .map(|v| v["inst"].as_u64().unwrap() as usize)
            .collect();
        assert_eq!(cleared, vec![0, 1]);
        assert_eq!(
            msgs.iter()
                .filter(|v| v["t"] == "fxins" && v["plugin"] == "")
                .count(),
            2 * plugins::MAX_INSERT_PLUGINS
        );
        assert!(msgs.iter().any(|v| v["t"] == "smp"));
        assert!(msgs.iter().any(|v| v["t"] == "mod" && v["inst"] == 0));
    }

    #[test]
    fn plugin_state_targets_cover_instruments_and_active_inserts() {
        let project = Project {
            json: json!({
                "instruments": [
                    {
                        "name": "one", "plugin": "au:a",
                        "fx": [
                            {"kind": "plugin", "pluginId": "clap:a", "uid": "u1", "active": true, "on": true},
                            {"kind": "plugin", "pluginId": "clap:b", "uid": "u2", "active": false, "on": true}
                        ]
                    },
                    {
                        "name": "two",
                        "fx": [
                            {"kind": "plugin", "pluginId": "vst3:c", "uid": "u3", "active": true, "on": false}
                        ]
                    }
                ]
            }),
        };
        let targets = plugin_state_targets(&project);
        assert_eq!(targets.len(), 3);
        assert_eq!(targets[0].cache_key, "i:0:au:a");
        assert_eq!(targets[0].fx, None);
        assert_eq!(targets[1].cache_key, "fx:u1");
        assert_eq!(targets[1].fx, Some(0));
        assert_eq!(targets[1].uid.as_deref(), Some("u1"));
        assert_eq!(targets[2].cache_key, "fx:u3");
        assert_eq!(targets[2].inst, 1);
        assert!(targets.iter().all(|t| t.plugin_id != "clap:b"));
    }

    #[test]
    fn undo_snapshot_hydrates_the_live_patches_captured_before_restore() {
        let mut project = Project {
            json: json!({
                "instruments": [{
                    "name": "one", "plugin": "au:a", "pluginState": "b2xk",
                    "fx": [{
                        "kind": "plugin", "pluginId": "clap:a", "uid": "u1",
                        "active": true, "on": true, "pluginState": "b2xk"
                    }]
                }]
            }),
        };
        let mut snap = project.json.clone();
        strip_plugin_states(&mut snap);
        assert!(snap["instruments"][0].get("pluginState").is_none());
        assert!(snap["instruments"][0]["fx"][0].get("pluginState").is_none());

        // The live patches read from the host before restoring win over the
        // older state the snapshot was taken with.
        let mut cache = std::collections::HashMap::new();
        cache.insert(
            "i:0:au:a".to_string(),
            ("au:a".to_string(), "bGl2ZQ==".to_string()),
        );
        cache.insert(
            "fx:u1".to_string(),
            ("clap:a".to_string(), "bGl2Zg==".to_string()),
        );
        project.json = snap;
        hydrate_project_patches(&mut project, &cache, true);
        assert_eq!(project.instrument_plugin_state(0), "bGl2ZQ==");
        assert_eq!(
            project.json["instruments"][0]["fx"][0]["pluginState"],
            "bGl2Zg=="
        );
    }

    #[test]
    fn undoing_a_plugin_switch_keeps_the_previous_plugins_patch() {
        let mut project = Project {
            json: json!({
                "instruments": [{"name": "one", "plugin": "au:a"}]
            }),
        };
        // Instrument slot 0 used plugin A before, was switched to B and
        // tweaked; both live patches are cached under their plugin ids.
        let mut cache = std::collections::HashMap::new();
        cache.insert(
            "i:0:au:a".to_string(),
            ("au:a".to_string(), "b2xkQQ==".to_string()),
        );
        cache.insert(
            "i:0:au:b".to_string(),
            ("au:b".to_string(), "bGl2ZUI=".to_string()),
        );
        hydrate_project_patches(&mut project, &cache, true);
        assert_eq!(project.instrument_plugin_state(0), "b2xkQQ==");
    }

    #[test]
    fn embedded_demo_facts_match_the_docs_song() {
        let f = builtin_demo_facts();
        assert_eq!(f.title, "Techno 01");
        assert_eq!(f.bpm, 132.0);
        assert_eq!(f.tracks, 8);
        assert_eq!(f.instruments, 8);
        assert_eq!(f.patterns, 4);
    }

    #[test]
    fn scope_frames_decode_the_host_payload_and_keep_a_history() {
        let inbox = Arc::new(Mutex::new(Vec::new()));
        // Two traces: one i16 pair and one f32 bin each, packed like the host.
        let encode = |wave: [i16; 2], xy: [i16; 2]| {
            let mut bytes = Vec::new();
            for v in wave {
                bytes.extend_from_slice(&v.to_le_bytes());
            }
            bytes.extend_from_slice(&0.5f32.to_le_bytes());
            for v in xy {
                bytes.extend_from_slice(&v.to_le_bytes());
            }
            let mut text = String::new();
            const A: &[u8] = b"ABCDEFGHIJKLMNOPQRSTUVWXYZabcdefghijklmnopqrstuvwxyz0123456789+/";
            for chunk in bytes.chunks(3) {
                let b0 = chunk[0] as u32;
                let b1 = *chunk.get(1).unwrap_or(&0) as u32;
                let b2 = *chunk.get(2).unwrap_or(&0) as u32;
                let n = (b0 << 16) | (b1 << 8) | b2;
                text.push(A[(n >> 18) as usize & 63] as char);
                text.push(A[(n >> 12) as usize & 63] as char);
                text.push(if chunk.len() > 1 { A[(n >> 6) as usize & 63] as char } else { '=' });
                text.push(if chunk.len() > 2 { A[n as usize & 63] as char } else { '=' });
            }
            text
        };
        let stream = Arc::new(Mutex::new(HostStream::default()));
        let first = json!({
            "t": "scope", "sr": 48000, "n": 2, "bins": 1, "xy": 1,
            "d": encode([16384, -16384], [8192, -8192])
        });
        assert!(absorb_host_text(&first.to_string(), &Arc::new(Mutex::new(HostMeters::default())), &stream, &inbox));
        let second = json!({
            "t": "scope", "sr": 48000, "n": 2, "bins": 1, "xy": 1,
            "d": encode([0, 0], [0, 0])
        });
        assert!(absorb_host_text(&second.to_string(), &Arc::new(Mutex::new(HostMeters::default())), &stream, &inbox));
        let frame = stream.lock().unwrap().frame.clone().expect("a decoded frame");
        assert_eq!(frame.sr, 48000.0);
        assert_eq!(frame.wave, vec![0.0, 0.0]);
        assert_eq!(frame.spec, vec![0.5]);
        assert_eq!(frame.xy, vec![0.0, 0.0]);
        assert_eq!(frame.past.len(), 1, "the previous window is kept");
        assert!((frame.past[0][0] - 0.25).abs() < 1e-6);
        assert!((frame.past[0][1] + 0.25).abs() < 1e-6);
        // A long trail keeps a full second of history, capped so a long run
        // cannot grow the shared stream without bound.
        for i in 0..SCOPE_TRAIL_FRAMES + 4 {
            let msg = json!({
                "t": "scope", "sr": 48000, "n": 2, "bins": 1, "xy": 1,
                "d": encode([0, 0], [i as i16, -(i as i16)])
            });
            assert!(absorb_host_text(&msg.to_string(), &Arc::new(Mutex::new(HostMeters::default())), &stream, &inbox));
        }
        let frame = stream.lock().unwrap().frame.clone().expect("a decoded frame");
        assert_eq!(frame.past.len(), SCOPE_TRAIL_FRAMES);
        assert!((frame.past[0][0] - (SCOPE_TRAIL_FRAMES + 2) as f32 / 32768.0).abs() < 1e-6);
        // Truncated payloads and bad base64 must not replace the frame.
        let bad = json!({"t": "scope", "n": 2, "bins": 1, "xy": 1, "d": "AAAA"});
        assert!(!absorb_host_text(&bad.to_string(), &Arc::new(Mutex::new(HostMeters::default())), &stream, &inbox));
        let bad = json!({"t": "scope", "n": 2, "bins": 1, "xy": 1, "d": "!!!!"});
        assert!(!absorb_host_text(&bad.to_string(), &Arc::new(Mutex::new(HostMeters::default())), &stream, &inbox));
        assert_eq!(stream.lock().unwrap().frame.as_ref().unwrap().wave, vec![0.0, 0.0]);
    }

    #[test]
    fn host_pos_messages_fill_the_live_meters() {
        let meters = Arc::new(Mutex::new(HostMeters::default()));
        let stream = Arc::new(Mutex::new(HostStream::default()));
        let inbox = Arc::new(Mutex::new(Vec::new()));
        let msg = json!({
            "t": "pos", "frame": 9600, "playing": true,
            "peaks": [0.25, 0.5, 0.125], "masterPeak": 0.8
        });
        assert!(absorb_host_text(&msg.to_string(), &meters, &stream, &inbox));
        {
            let m = meters.lock().unwrap();
            assert_eq!(m.peaks[0], 0.25);
            assert_eq!(m.peaks[1], 0.5);
            assert_eq!(m.peaks[2], 0.125);
            assert_eq!(m.peaks[3], 0.0);
            assert_eq!(m.master, 0.8);
            assert_eq!(m.frame, 9600);
            assert!(m.host_playing);
        }
        // Negative preroll frames are kept, and a fresh playing report lets the
        // transport frame be interpolated between pos messages.
        let at = Instant::now();
        {
            let mut m = meters.lock().unwrap();
            m.connected = true;
            m.frame = -2400;
            m.frame_at = Some(at);
        }
        let m = meters.lock().unwrap();
        let f = m.frame_now(at + Duration::from_millis(25)).unwrap();
        assert!((f - (-1200.0)).abs() < 1.0);
        drop(m);
        {
            let mut m = meters.lock().unwrap();
            m.host_playing = false;
            assert!(m.frame_now(at + Duration::from_millis(25)).is_none());
        }
        // Other host messages and broken JSON leave the meter values alone.
        assert!(!absorb_host_text("{\"t\":\"midi\"}", &meters, &stream, &inbox));
        assert!(!absorb_host_text("not json", &meters, &stream, &inbox));
        assert!(!absorb_host_text(
            "{\"t\":\"pos\",\"peaks\":\"bad\",\"masterPeak\":null}",
            &meters,
            &stream,
            &inbox
        ));
        let m = meters.lock().unwrap();
        assert_eq!(m.peaks[0], 0.25);
        assert_eq!(m.master, 0.8);
        // The non-meter messages were queued for the UI; the pos and scope
        // messages were consumed and are not in the inbox.
        let queued = inbox.lock().unwrap();
        assert_eq!(queued.len(), 1);
        assert_eq!(queued[0]["t"], "midi");
    }

    #[test]
    fn plugin_scan_replies_land_in_the_inbox_and_fill_the_browser() {
        let meters = Arc::new(Mutex::new(HostMeters::default()));
        let stream = Arc::new(Mutex::new(HostStream::default()));
        let inbox = Arc::new(Mutex::new(Vec::new()));
        let reply = json!({"t": "plugins", "plugins": [
            {"id": "au:x", "name": "Test AU", "format": "AU", "vendor": "Apple", "effect": false, "editor_unsafe": false}
        ]});
        assert!(!absorb_host_text(&reply.to_string(), &meters, &stream, &inbox));
        let queued: Vec<Value> = inbox.lock().unwrap().clone();
        assert_eq!(queued.len(), 1);
        let list: Vec<PluginInfo> = queued[0]["plugins"]
            .as_array()
            .unwrap()
            .iter()
            .map(PluginInfo::from_value)
            .collect();
        let mut browser = plugins::PluginBrowser::default();
        browser.open = true;
        browser.mode = plugins::PickMode::Instrument;
        browser.got_plugins(list);
        assert_eq!(browser.plugins.len(), 1);
        assert_eq!(browser.plugins[0].format_group(), "AU");
        assert!(!browser.scanning);
    }

    fn free_tcp_port() -> u16 {
        let listener = std::net::TcpListener::bind(("127.0.0.1", 0)).unwrap();
        listener.local_addr().unwrap().port()
    }

    fn serve_test_host(
        listener: std::net::TcpListener,
        stop: Arc<std::sync::atomic::AtomicBool>,
        received: mpsc::Sender<Value>,
    ) -> std::thread::JoinHandle<()> {
        std::thread::spawn(move || {
            let Ok((stream, _)) = listener.accept() else {
                return;
            };
            let _ = stream.set_read_timeout(Some(Duration::from_millis(20)));
            let Ok(mut ws) = tungstenite::accept(stream) else {
                return;
            };
            while !stop.load(std::sync::atomic::Ordering::Relaxed) {
                match ws.read() {
                    Ok(tungstenite::Message::Text(text)) => {
                        if let Ok(v) = serde_json::from_str::<Value>(&text) {
                            if received.send(v).is_err() {
                                break;
                            }
                        }
                    }
                    Ok(tungstenite::Message::Close(_)) => break,
                    Ok(_) => {}
                    Err(tungstenite::Error::Io(e))
                        if matches!(
                            e.kind(),
                            std::io::ErrorKind::WouldBlock | std::io::ErrorKind::TimedOut
                        ) => {}
                    Err(_) => break,
                }
            }
        })
    }

    fn wait_for_host_message(
        rx: &mpsc::Receiver<Value>,
        timeout: Duration,
        pred: impl Fn(&Value) -> bool,
    ) -> bool {
        let deadline = Instant::now() + timeout;
        loop {
            let left = deadline.saturating_duration_since(Instant::now());
            if left.is_zero() {
                return false;
            }
            match rx.recv_timeout(left.min(Duration::from_millis(50))) {
                Ok(v) => {
                    if pred(&v) {
                        return true;
                    }
                }
                Err(mpsc::RecvTimeoutError::Timeout) => {}
                Err(mpsc::RecvTimeoutError::Disconnected) => return false,
            }
        }
    }

    fn collect_statuses(link: &HostLink, all: &mut Vec<String>) {
        while let Ok(msg) = link.rx.try_recv() {
            all.push(msg);
        }
    }

    fn wait_for_status(
        link: &HostLink,
        all: &mut Vec<String>,
        timeout: Duration,
        pred: impl Fn(&[String]) -> bool,
    ) -> bool {
        let deadline = Instant::now() + timeout;
        loop {
            collect_statuses(link, all);
            if pred(all) {
                return true;
            }
            if Instant::now() >= deadline {
                return false;
            }
            std::thread::sleep(Duration::from_millis(10));
        }
    }

    #[test]
    fn host_link_reconnects_after_late_start_and_restart_without_repeating_offline() {
        use std::sync::atomic::{AtomicBool, Ordering};
        let port1 = free_tcp_port();
        let mut port2 = free_tcp_port();
        while port2 == port1 {
            port2 = free_tcp_port();
        }
        let ctx = egui::Context::default();
        let link = HostLink::start(&ctx, &[port1, port2], Duration::from_millis(60));
        link.connect();
        let mut seen = Vec::new();
        let count = |s: &[String], needle: &str| s.iter().filter(|m| m.contains(needle)).count();

        assert!(
            wait_for_status(&link, &mut seen, Duration::from_secs(2), |s| {
                count(s, "not reachable") >= 1
            }),
            "no offline status: {seen:?}"
        );
        std::thread::sleep(Duration::from_millis(220));
        collect_statuses(&link, &mut seen);
        assert_eq!(count(&seen, "not reachable"), 1, "offline repeated: {seen:?}");
        assert_eq!(count(&seen, "audio host connected"), 0, "unexpected connect: {seen:?}");

        // The host starts later: the worker connects by itself.
        let listener1 = std::net::TcpListener::bind(("127.0.0.1", port1)).unwrap();
        let stop1 = Arc::new(AtomicBool::new(false));
        let (tx1, rx1) = mpsc::channel();
        let server1 = serve_test_host(listener1, Arc::clone(&stop1), tx1);
        assert!(
            wait_for_status(&link, &mut seen, Duration::from_secs(2), |s| {
                count(s, "audio host connected") >= 1
            }),
            "did not connect to a late host: {seen:?}"
        );
        assert!(link.meters().connected);
        assert!(wait_for_host_message(&rx1, Duration::from_secs(1), |v| {
            v["t"] == "scope" && v["on"] == true
        }));
        assert!(wait_for_host_message(&rx1, Duration::from_secs(1), |v| {
            v["t"] == "hello"
        }));
        std::thread::sleep(Duration::from_millis(60));
        collect_statuses(&link, &mut seen);
        assert_eq!(count(&seen, "not reachable"), 1, "offline repeated: {seen:?}");

        // The host stops: report the loss once, then retry without status spam.
        stop1.store(true, Ordering::Relaxed);
        server1.join().unwrap();
        assert!(
            wait_for_status(&link, &mut seen, Duration::from_secs(2), |s| {
                count(s, "audio host disconnected") >= 1
            }),
            "no disconnect status: {seen:?}"
        );
        assert!(!link.meters().connected);
        std::thread::sleep(Duration::from_millis(220));
        collect_statuses(&link, &mut seen);
        assert_eq!(
            count(&seen, "audio host disconnected"),
            1,
            "disconnect repeated: {seen:?}"
        );
        assert_eq!(count(&seen, "not reachable"), 1, "offline repeated: {seen:?}");

        // The host restarts on the second port: automatic reconnect again.
        let listener2 = std::net::TcpListener::bind(("127.0.0.1", port2)).unwrap();
        let stop2 = Arc::new(AtomicBool::new(false));
        let (tx2, rx2) = mpsc::channel();
        let server2 = serve_test_host(listener2, Arc::clone(&stop2), tx2);
        assert!(
            wait_for_status(&link, &mut seen, Duration::from_secs(2), |s| {
                count(s, "audio host connected") >= 2
            }),
            "did not reconnect after restart: {seen:?}"
        );
        assert!(link.meters().connected);
        assert!(wait_for_host_message(&rx2, Duration::from_secs(1), |v| {
            v["t"] == "scope" && v["on"] == true
        }));
        assert!(wait_for_host_message(&rx2, Duration::from_secs(1), |v| {
            v["t"] == "hello"
        }));
        // Jobs use the new socket, not just the handshake.
        link.send(vec![json!({"t": "panic"})]);
        assert!(wait_for_host_message(&rx2, Duration::from_secs(1), |v| {
            v["t"] == "panic"
        }));
        std::thread::sleep(Duration::from_millis(60));
        collect_statuses(&link, &mut seen);
        assert_eq!(count(&seen, "not reachable"), 1, "offline repeated: {seen:?}");
        assert_eq!(count(&seen, "audio host connected"), 2, "connect repeated: {seen:?}");
        assert_eq!(
            count(&seen, "audio host disconnected"),
            1,
            "disconnect repeated: {seen:?}"
        );
        drop(link);
        stop2.store(true, Ordering::Relaxed);
        server2.join().unwrap();
    }

    #[test]
    fn file_new_opens_the_start_screen_over_the_current_song() {
        use menu::MenuAction;
        let mut h = PatternKeys::new();
        let title = h.app.project.title();
        h.app.dirty = false;
        h.app.perform_menu_action(MenuAction::NewProject, &h.ctx);
        assert!(h.app.show_welcome);
        assert!(h.app.welcome_pending.is_none());
        assert_eq!(h.app.project.title(), title, "File > New must not replace the song before a card is chosen");

        h.app.show_welcome = false;
        h.app.dirty = true;
        h.app.perform_menu_action(MenuAction::NewProject, &h.ctx);
        assert!(h.app.show_welcome);
        assert_eq!(h.app.welcome_pending, Some(WelcomeAction::NewProject));
    }

    #[test]
    fn fx_command_keys_map_like_the_html_editor() {
        use egui::Key;
        assert_eq!(fx_command_from_key(Key::Num0), Some(0));
        assert_eq!(fx_command_from_key(Key::Num9), Some(9));
        assert_eq!(fx_command_from_key(Key::A), Some(10));
        assert_eq!(fx_command_from_key(Key::F), Some(15));
        assert_eq!(fx_command_from_key(Key::G), Some(16));
        assert_eq!(fx_command_from_key(Key::V), Some(31));
        assert_eq!(fx_command_from_key(Key::W), None);
        assert_eq!(fx_command_from_key(Key::Z), None);
        assert_eq!(hex_digit(Key::G), None);
        assert_eq!(hex_digit(Key::F), Some(15));
        // Entry flow: command then two value digits, for a hex letter command
        // and for a new letter command.
        let mut fx = fx_key_step(None, Key::G);
        assert_eq!(fx, Some((16, 0)));
        fx = fx_key_step(fx, Key::Num4);
        assert_eq!(fx, Some((16, 4)));
        fx = fx_key_step(fx, Key::Num0);
        assert_eq!(fx, Some((16, 0x40)));
        let mut fx = fx_key_step(None, Key::A);
        fx = fx_key_step(fx, Key::Num8);
        fx = fx_key_step(fx, Key::Num0);
        assert_eq!(fx, Some((10, 0x80)));
        // With an effect present only hex digits act: another command letter
        // leaves the cell alone, a hex letter shifts the value.
        assert_eq!(fx_key_step(Some((16, 0x40)), Key::H), None);
        assert_eq!(fx_key_step(Some((16, 0x40)), Key::A), Some((16, 0x0a)));
        assert_eq!(fx_key_step(None, Key::W), None);
        // Field walk: Note → Inst → Vol → FX, then onto the next track; left
        // from the first field wraps to the previous track's FX.
        assert_eq!(step_pattern_field(Field::Note, 1), (Field::Inst, 0));
        assert_eq!(step_pattern_field(Field::Inst, 1), (Field::Vol, 0));
        assert_eq!(step_pattern_field(Field::Vol, 1), (Field::Fx, 0));
        assert_eq!(step_pattern_field(Field::Fx, 1), (Field::Note, 1));
        assert_eq!(step_pattern_field(Field::Fx, -1), (Field::Vol, 0));
        assert_eq!(step_pattern_field(Field::Note, -1), (Field::Fx, -1));
    }

    fn pattern_keys_project() -> Project {
        let rows: Vec<Value> = (0..6)
            .map(|_| {
                json!([
                    {"note": null, "inst": null, "vol": null, "fx": null},
                    {"note": null, "inst": null, "vol": null, "fx": null},
                    {"note": null, "inst": null, "vol": null, "fx": null}
                ])
            })
            .collect();
        let json = json!({
            "title": "Pattern keys",
            "bpm": 120,
            "speed": 6,
            "tuning": {
                "name": "12-EDO",
                "divisions": 12,
                "periodCents": 1200,
                "rootHz": 16.351597831287414,
                "steps": null
            },
            "tracks": [
                {"name": "Lead", "gain": 1.0, "pan": 0.5, "voices": 4, "inst": 0},
                {"name": "Bass", "gain": 1.0, "pan": 0.5, "voices": 1, "inst": 1},
                {"name": "Pad", "gain": 1.0, "pan": 0.5, "voices": 1, "inst": 0}
            ],
            "instruments": [
                {"name": "Poly", "mono": false},
                {"name": "Mono", "mono": true}
            ],
            "patterns": [{"name": "P0", "lines": 6, "rows": rows}],
            "order": [0]
        });
        Project::from_json_str(&json.to_string()).unwrap_or_else(|_| Project { json })
    }

    struct PatternKeys {
        app: NativeApp,
        ctx: egui::Context,
        time: f64,
    }

    const NO_MODS: egui::Modifiers = egui::Modifiers::NONE;

    fn shift_mods() -> egui::Modifiers {
        egui::Modifiers {
            shift: true,
            ..Default::default()
        }
    }

    fn alt_mods() -> egui::Modifiers {
        egui::Modifiers {
            alt: true,
            ..Default::default()
        }
    }

    fn alt_shift_mods() -> egui::Modifiers {
        egui::Modifiers {
            alt: true,
            shift: true,
            ..Default::default()
        }
    }

    fn command_mods() -> egui::Modifiers {
        egui::Modifiers {
            command: true,
            ..Default::default()
        }
    }

    impl PatternKeys {
        fn new() -> PatternKeys {
            let ctx = egui::Context::default();
            let mut app = NativeApp::new(
                &ctx,
                pattern_keys_project(),
                None,
                None,
                crate::instance::OpenInbox::default(),
            );
            app.show_welcome = false;
            app.tab = Tab::Pattern;
            app.pattern = 0;
            app.cursor_row = 0;
            app.cursor_track = 0;
            app.anchor_row = 0;
            app.anchor_track = 0;
            PatternKeys {
                app,
                ctx,
                time: 1.0,
            }
        }

        fn press(&mut self, key: egui::Key, mods: egui::Modifiers) {
            self.time += 1.0 / 60.0;
            let input = egui::RawInput {
                screen_rect: Some(egui::Rect::from_min_size(
                    egui::Pos2::ZERO,
                    egui::Vec2::new(1200.0, 900.0),
                )),
                time: Some(self.time),
                modifiers: mods,
                events: vec![egui::Event::Key {
                    key,
                    physical_key: None,
                    pressed: true,
                    repeat: false,
                    modifiers: mods,
                }],
                ..Default::default()
            };
            let app = &mut self.app;
            let _ = self.ctx.run(input, |ctx| {
                app.handle_keys(ctx);
            });
        }

        fn push_event(&mut self, event: egui::Event) -> egui::FullOutput {
            self.time += 1.0 / 60.0;
            let input = egui::RawInput {
                screen_rect: Some(egui::Rect::from_min_size(
                    egui::Pos2::ZERO,
                    egui::Vec2::new(1200.0, 900.0),
                )),
                time: Some(self.time),
                events: vec![event],
                ..Default::default()
            };
            let app = &mut self.app;
            self.ctx.run(input, |ctx| {
                app.handle_keys(ctx);
            })
        }

        fn sel(&self) -> BlockSel {
            self.app.selection_bounds()
        }

        fn select_block(&mut self, r0: usize, r1: usize, t0: usize, t1: usize) {
            self.app.anchor_row = r0;
            self.app.anchor_track = t0;
            self.app.cursor_row = r1;
            self.app.cursor_track = t1;
        }
    }

    #[test]
    fn pattern_selection_keys_extend_collapse_and_select_tracks_rows_and_all() {
        use egui::Key;
        let mut h = PatternKeys::new();
        let rows = h.app.project.pattern_rows(0);
        let tracks = h.app.project.track_count(0);

        // Shift+Down extends the block from the anchor; a plain move collapses it.
        h.app.cursor_row = 1;
        h.app.reset_anchor();
        h.press(Key::ArrowDown, shift_mods());
        assert_eq!(h.app.cursor_row, 2);
        assert_eq!(
            h.sel(),
            BlockSel {
                r0: 1,
                r1: 2,
                t0: 0,
                t1: 0
            }
        );
        h.press(Key::ArrowDown, shift_mods());
        assert_eq!(h.sel().rows(), 3);
        h.press(Key::ArrowUp, NO_MODS);
        assert!(h.sel().single());
        assert_eq!(h.app.cursor_row, 2);

        // Shift+Home / Shift+End extend to the pattern ends from the anchor row.
        h.app.cursor_row = 3;
        h.app.reset_anchor();
        h.press(Key::Home, shift_mods());
        assert_eq!(h.app.cursor_row, 0);
        assert_eq!((h.sel().r0, h.sel().r1), (0, 3));
        h.press(Key::End, NO_MODS);
        assert!(h.sel().single());
        assert_eq!(h.app.cursor_row, rows - 1);
        h.press(Key::Home, NO_MODS);
        h.press(Key::End, shift_mods());
        assert_eq!((h.sel().r0, h.sel().r1), (0, rows - 1));

        // Shift+Right walks the fields and crosses to the next track without
        // dropping the anchor.
        h.app.cursor_row = 2;
        h.app.cursor_track = 0;
        h.app.edit_field = Field::Note;
        h.app.reset_anchor();
        for _ in 0..4 {
            h.press(Key::ArrowRight, shift_mods());
        }
        assert_eq!((h.app.cursor_track, h.app.edit_field), (1, Field::Note));
        assert_eq!(
            h.sel(),
            BlockSel {
                r0: 2,
                r1: 2,
                t0: 0,
                t1: 1
            }
        );
        h.press(Key::Tab, NO_MODS);
        assert!(h.sel().single());

        // Alt+Shift+T selects the cursor track; L selects the cursor row.
        h.app.cursor_row = 2;
        h.app.cursor_track = 1;
        h.app.edit_field = Field::Vol;
        h.app.reset_anchor();
        h.press(Key::T, alt_shift_mods());
        assert_eq!(
            h.sel(),
            BlockSel {
                r0: 0,
                r1: rows - 1,
                t0: 1,
                t1: 1
            }
        );
        assert_eq!(h.app.cursor_row, rows - 1);
        assert_eq!(h.app.cursor_track, 1);
        assert!(h.app.status.contains("Selected track 2"));
        h.app.cursor_row = 2;
        h.app.cursor_track = 1;
        h.press(Key::L, alt_shift_mods());
        assert_eq!(
            h.sel(),
            BlockSel {
                r0: 2,
                r1: 2,
                t0: 0,
                t1: tracks - 1
            }
        );
        assert_eq!(h.app.cursor_track, tracks - 1);
        assert!(h.app.status.contains("Selected row 2"));

        // Alt+Shift+A collapses the block back to the cursor.
        h.press(Key::A, alt_shift_mods());
        assert!(h.sel().single());
        assert_eq!(h.app.status, "Selection cleared");

        // Cmd+A selects the whole pattern.
        h.press(Key::A, command_mods());
        assert_eq!(
            h.sel(),
            BlockSel {
                r0: 0,
                r1: rows - 1,
                t0: 0,
                t1: tracks - 1
            }
        );
        assert_eq!(h.app.cursor_row, rows - 1);
        assert_eq!(h.app.cursor_track, tracks - 1);
    }

    #[test]
    fn pattern_block_clipboard_and_duplicate_match_the_maps() {
        use egui::Key;
        let mut h = PatternKeys::new();
        // Seed a 2 × 2 block: rows 1–2 on tracks 0–1.
        h.app.project.set_note(0, 1, 0, 36.0, 0);
        h.app.project.set_cell_inst(0, 1, 0, Some(3));
        h.app.project.set_cell_fx(0, 1, 0, Some((16, 0x40)));
        h.app.project.set_note(0, 2, 1, 43.0, 1);
        h.app.project.set_cell_vol(0, 2, 1, Some(0x30));
        // A note below the block to be overwritten by Cmd+D.
        h.app.project.set_note(0, 4, 0, 60.0, 0);

        // Select rows 1–2, tracks 0–1 with the keyboard.
        h.app.cursor_row = 1;
        h.app.cursor_track = 0;
        h.app.edit_field = Field::Note;
        h.app.reset_anchor();
        h.press(Key::ArrowDown, shift_mods());
        for _ in 0..4 {
            h.press(Key::ArrowRight, shift_mods());
        }
        assert_eq!(
            h.sel(),
            BlockSel {
                r0: 1,
                r1: 2,
                t0: 0,
                t1: 1
            }
        );

        // Cmd+C copies the block; Cmd+V pastes it at the cursor and clips at
        // the pattern end.
        h.press(Key::C, command_mods());
        assert_eq!(h.app.status, "Copied 2 × 2 block");
        assert!(h.app.clipboard.is_some());
        h.app.cursor_row = 5;
        h.app.cursor_track = 2;
        h.app.reset_anchor();
        h.press(Key::V, command_mods());
        assert_eq!(h.app.project.cell_note(0, 5, 2), Some(36.0));
        assert_eq!(h.app.project.cell_fx_pair(0, 5, 2), Some((16, 0x40)));
        assert!(h.app.status.contains("Pasted 1 × 1 block at row 5"));
        assert!(h.app.status.contains("clipped at the pattern end"));
        assert!(h.app.status.contains("clipped at the last track"));
        // A second paste at row 4, track 0 writes the full 2 × 2 block.
        h.app.cursor_row = 4;
        h.app.cursor_track = 0;
        h.press(Key::V, command_mods());
        assert_eq!(h.app.project.cell_note(0, 4, 0), Some(36.0));
        assert_eq!(h.app.project.cell_note(0, 5, 1), Some(43.0));
        assert_eq!(h.app.project.cell_vol(0, 5, 1), Some(0x30));

        // Cmd+D duplicates the block directly below itself and overwrites the
        // rows under it; the copy becomes the new selection.
        h.app.cursor_row = 1;
        h.app.cursor_track = 0;
        h.app.reset_anchor();
        h.press(Key::ArrowDown, shift_mods());
        for _ in 0..4 {
            h.press(Key::ArrowRight, shift_mods());
        }
        h.press(Key::D, command_mods());
        assert_eq!(h.app.project.cell_note(0, 3, 0), Some(36.0));
        assert_eq!(h.app.project.cell_note(0, 4, 1), Some(43.0));
        // Row 4's old note on track 0 was overwritten by row 2's empty cell.
        assert_eq!(h.app.project.cell_note(0, 4, 0), None);
        assert_eq!(
            h.sel(),
            BlockSel {
                r0: 3,
                r1: 4,
                t0: 0,
                t1: 1
            }
        );
        assert_eq!(h.app.cursor_row, 4);
        assert_eq!(h.app.cursor_track, 1);
        assert_eq!(h.app.status, "Duplicated 2 row(s) at row 3");

        // Cmd+X cuts the selection: copies it, then blanks every cell once.
        h.app.cursor_row = 1;
        h.app.cursor_track = 0;
        h.app.reset_anchor();
        h.press(Key::ArrowDown, shift_mods());
        for _ in 0..4 {
            h.press(Key::ArrowRight, shift_mods());
        }
        let undo_before = h.app.undo.len();
        h.press(Key::X, command_mods());
        assert_eq!(h.app.undo.len(), undo_before + 1);
        assert_eq!(h.app.project.cell_note(0, 1, 0), None);
        assert_eq!(h.app.project.cell_fx_pair(0, 1, 0), None);
        assert_eq!(h.app.project.cell_note(0, 2, 1), None);
        assert_eq!(h.app.status, "Cut 2 cell(s)");
        // The cut block is on the clipboard and pastes back at another row.
        h.app.cursor_row = 0;
        h.app.cursor_track = 0;
        h.press(Key::V, command_mods());
        assert_eq!(h.app.project.cell_note(0, 0, 0), Some(36.0));
        assert_eq!(h.app.project.cell_note(0, 1, 1), Some(43.0));

        // Backspace on the block clears every cell in one undo step.
        h.app.cursor_row = 0;
        h.app.cursor_track = 0;
        h.app.reset_anchor();
        h.press(Key::ArrowDown, shift_mods());
        for _ in 0..4 {
            h.press(Key::ArrowRight, shift_mods());
        }
        let undo_before = h.app.undo.len();
        h.press(Key::Backspace, NO_MODS);
        assert_eq!(h.app.undo.len(), undo_before + 1);
        assert_eq!(h.app.project.cell_note(0, 0, 0), None);
        assert_eq!(h.app.project.cell_note(0, 1, 1), None);
        assert_eq!(h.app.status, "Cleared 2 cell(s)");

        // Single-cell Cmd+D copies at the next edit step and follows the copy.
        h.app.project.set_note(0, 0, 2, 48.0, 0);
        h.app.cursor_row = 0;
        h.app.cursor_track = 2;
        h.app.edit_field = Field::Note;
        h.app.reset_anchor();
        h.app.step = 1;
        h.press(Key::D, command_mods());
        assert_eq!(h.app.project.cell_note(0, 1, 2), Some(48.0));
        assert_eq!(h.app.cursor_row, 1);
        assert!(h.sel().single());

        // Cut with nothing in the selection leaves the clipboard alone.
        h.app.cursor_row = 3;
        h.app.cursor_track = 1;
        h.app.reset_anchor();
        let clip_before = h.app.clipboard.clone();
        h.press(Key::X, command_mods());
        assert_eq!(h.app.status, "Nothing to cut in the selection");
        assert_eq!(h.app.clipboard, clip_before);
    }

    #[test]
    fn pattern_clipboard_shortcut_events_reach_the_block() {
        let mut h = PatternKeys::new();
        h.app.project.set_note(0, 1, 0, 36.0, 0);
        h.app.project.set_note(0, 2, 1, 43.0, 0);
        h.app.anchor_row = 1;
        h.app.anchor_track = 0;
        h.app.cursor_row = 2;
        h.app.cursor_track = 1;
        h.app.edit_field = Field::Note;
        assert_eq!(
            h.sel(),
            BlockSel {
                r0: 1,
                r1: 2,
                t0: 0,
                t1: 1
            }
        );

        // egui-winit reports Ctrl+C as a Copy event, not a Key press.
        let out = h.push_event(egui::Event::Copy);
        assert_eq!(h.app.status, "Copied 2 × 2 block");
        assert!(h.app.clipboard.is_some());
        assert!(out.platform_output.commands.iter().any(|cmd| matches!(
            cmd,
            egui::OutputCommand::CopyText(text) if text == NativeApp::BLOCK_CLIPBOARD_MARKER
        )));

        // Ctrl+V arrives as Paste with the system clipboard text; the block
        // clipboard pastes at the cursor.
        h.app.cursor_row = 4;
        h.app.cursor_track = 0;
        h.app.reset_anchor();
        h.push_event(egui::Event::Paste("system clipboard".into()));
        assert_eq!(h.app.project.cell_note(0, 4, 0), Some(36.0));
        assert_eq!(h.app.project.cell_note(0, 5, 1), Some(43.0));
        assert_eq!(h.app.status, "Pasted 2 × 2 block at row 4");

        // Ctrl+X arrives as Cut; it blanks the block and refreshes the marker.
        h.app.anchor_row = 1;
        h.app.anchor_track = 0;
        h.app.cursor_row = 2;
        h.app.cursor_track = 1;
        let out = h.push_event(egui::Event::Cut);
        assert_eq!(h.app.project.cell_note(0, 1, 0), None);
        assert_eq!(h.app.project.cell_note(0, 2, 1), None);
        assert_eq!(h.app.status, "Cut 2 cell(s)");
        assert!(out.platform_output.commands.iter().any(|cmd| matches!(
            cmd,
            egui::OutputCommand::CopyText(text) if text == NativeApp::BLOCK_CLIPBOARD_MARKER
        )));

        // Paste the cut block back at the top.
        h.app.cursor_row = 0;
        h.app.cursor_track = 0;
        h.app.reset_anchor();
        h.push_event(egui::Event::Paste("system clipboard".into()));
        assert_eq!(h.app.project.cell_note(0, 0, 0), Some(36.0));
        assert_eq!(h.app.project.cell_note(0, 1, 1), Some(43.0));

        // Overlays and floating tools stop clipboard events like the keys.
        h.app.show_guide = true;
        let sel_before = h.sel();
        let clip_before = h.app.clipboard.clone();
        h.push_event(egui::Event::Cut);
        h.push_event(egui::Event::Paste("x".into()));
        assert_eq!(h.sel(), sel_before);
        assert_eq!(h.app.clipboard, clip_before);
        assert_eq!(h.app.project.cell_note(0, 0, 0), Some(36.0));
        h.app.show_guide = false;
    }

    #[test]
    fn pattern_clipboard_events_wait_for_text_fields() {
        let mut h = PatternKeys::new();
        h.app.project.set_note(0, 1, 0, 36.0, 0);
        h.app.anchor_row = 1;
        h.app.anchor_track = 0;
        h.app.cursor_row = 2;
        h.app.cursor_track = 1;
        // A focused text field owns the clipboard shortcuts.
        let field = egui::Id::new("pattern_clipboard_text_field");
        let before = h.app.project.cell_note(0, 1, 0);
        let before_status = h.app.status.clone();
        for event in [
            egui::Event::Copy,
            egui::Event::Cut,
            egui::Event::Paste("typed text".into()),
        ] {
            h.ctx.memory_mut(|m| m.request_focus(field));
            assert!(h.ctx.wants_keyboard_input());
            let out = h.push_event(event);
            assert_eq!(h.app.project.cell_note(0, 1, 0), before);
            assert!(h.app.clipboard.is_none());
            assert_eq!(h.app.status, before_status);
            assert!(!out.platform_output.commands.iter().any(|cmd| matches!(
                cmd,
                egui::OutputCommand::CopyText(_)
            )));
        }
        // Releasing the field lets the same events reach the pattern again.
        h.ctx.memory_mut(|m| m.surrender_focus(field));
        assert!(!h.ctx.wants_keyboard_input());
        h.push_event(egui::Event::Copy);
        assert_eq!(h.app.status, "Copied 2 × 2 block");
        assert!(h.app.clipboard.is_some());
    }

    #[test]
    fn pattern_block_undo_restores_cut_paste_and_duplicate() {
        use egui::Key;
        let mut h = PatternKeys::new();
        h.app.project.set_note(0, 1, 0, 36.0, 0);
        h.app.project.set_cell_inst(0, 1, 0, Some(2));
        h.app.cursor_row = 1;
        h.app.cursor_track = 0;
        h.app.reset_anchor();

        // Cut the cell, then undo brings it back.
        h.press(Key::X, command_mods());
        assert_eq!(h.app.project.cell_note(0, 1, 0), None);
        h.app.undo();
        assert_eq!(h.app.project.cell_note(0, 1, 0), Some(36.0));
        assert_eq!(h.app.project.cell_inst(0, 1, 0), Some(2));

        // Paste into row 3, then undo removes it.
        h.app.cursor_row = 3;
        h.app.reset_anchor();
        h.press(Key::V, command_mods());
        assert_eq!(h.app.project.cell_note(0, 3, 0), Some(36.0));
        h.app.undo();
        assert_eq!(h.app.project.cell_note(0, 3, 0), None);

        // Block duplicate, then undo removes the copy.
        h.app.project.set_note(0, 1, 1, 40.0, 0);
        h.app.cursor_row = 1;
        h.app.cursor_track = 1;
        h.app.anchor_row = 1;
        h.app.anchor_track = 0;
        h.press(Key::D, command_mods());
        assert_eq!(h.app.project.cell_note(0, 2, 0), Some(36.0));
        assert_eq!(h.app.project.cell_note(0, 2, 1), Some(40.0));
        h.app.undo();
        assert_eq!(h.app.project.cell_note(0, 2, 0), None);
        assert_eq!(h.app.project.cell_note(0, 2, 1), None);
    }

    #[test]
    fn f1_opens_the_guide_and_keeps_it_open() {
        let mut h = PatternKeys::new();
        assert!(!h.app.show_guide);
        h.press(egui::Key::F1, NO_MODS);
        assert!(h.app.show_guide);
        h.press(egui::Key::F1, NO_MODS);
        assert!(h.app.show_guide);
        h.press(egui::Key::Escape, NO_MODS);
        assert!(!h.app.show_guide);
    }

    #[test]
    fn alt_page_keys_step_order_slots_like_the_guide_says() {
        use egui::Key;
        let mut h = PatternKeys::new();
        // One slot: Alt+PageUp reports the same guard as the Shift alias and
        // leaves the cursor and selection alone instead of moving 16 rows.
        h.app.cursor_row = 3;
        h.app.anchor_row = 0;
        h.press(Key::PageUp, alt_mods());
        assert_eq!(h.app.status, "Keep at least one order slot");
        assert_eq!(h.app.cursor_row, 3);
        assert_eq!(h.sel().rows(), 4);

        // A new pattern adds and selects a second order slot.
        h.press(Key::N, alt_shift_mods());
        assert_eq!(h.app.project.order(), vec![0, 1]);
        assert_eq!((h.app.selected_order, h.app.pattern), (1, 1));

        // Alt+PageDown / Alt+PageUp step the order (wrapping) and reset the
        // cursor to row 0; Alt+Shift+PageDown still works as an alias.
        h.app.cursor_row = 4;
        h.press(Key::PageDown, alt_mods());
        assert_eq!((h.app.selected_order, h.app.pattern), (0, 0));
        assert_eq!(h.app.cursor_row, 0);
        assert_eq!(h.app.status, "Order 1/2 · pattern 1");
        h.press(Key::PageUp, alt_mods());
        assert_eq!((h.app.selected_order, h.app.pattern), (1, 1));
        assert_eq!(h.app.status, "Order 2/2 · pattern 2");
        h.press(Key::PageDown, alt_shift_mods());
        assert_eq!((h.app.selected_order, h.app.pattern), (0, 0));
        assert_eq!(h.app.status, "Order 1/2 · pattern 1");

        // The Arranger uses the same keys.
        h.app.tab = Tab::Arranger;
        h.press(Key::PageDown, alt_mods());
        assert_eq!((h.app.selected_order, h.app.pattern), (1, 1));
        assert_eq!(h.app.status, "Order 2/2 · pattern 2");

        // Back in the Pattern tab, Alt+PageDown still steps the order and does
        // not move the cursor; plain PageDown still moves it 16 rows.
        h.app.tab = Tab::Pattern;
        h.app.cursor_row = 2;
        h.press(Key::PageDown, alt_mods());
        assert_eq!((h.app.selected_order, h.app.pattern), (0, 0));
        assert_eq!(h.app.cursor_row, 0);
        h.press(Key::PageDown, NO_MODS);
        assert_eq!(h.app.cursor_row, 5);
        assert_eq!(h.app.selected_order, 0);
    }

    #[test]
    fn pattern_menu_edit_actions_reach_the_block_and_wait_for_overlays() {
        use menu::MenuAction;
        let mut h = PatternKeys::new();
        h.app.project.set_note(0, 1, 0, 36.0, 0);
        h.app.project.set_note(0, 1, 1, 40.0, 0);

        // Select All from the Edit menu takes the whole pattern.
        h.app.perform_menu_action(MenuAction::SelectAll, &h.ctx);
        assert_eq!(
            h.sel(),
            BlockSel {
                r0: 0,
                r1: 5,
                t0: 0,
                t1: 2
            }
        );
        // Copy and Cut act on the block, not on a text field.
        h.app.perform_menu_action(MenuAction::Copy, &h.ctx);
        assert_eq!(h.app.status, "Copied 6 × 3 block");
        h.app.cursor_row = 1;
        h.app.cursor_track = 0;
        h.app.anchor_row = 1;
        h.app.anchor_track = 2;
        h.app.perform_menu_action(MenuAction::Cut, &h.ctx);
        assert_eq!(h.app.project.cell_note(0, 1, 0), None);
        assert_eq!(h.app.project.cell_note(0, 1, 1), None);
        assert_eq!(h.app.status, "Cut 2 cell(s)");
        h.app.cursor_row = 0;
        h.app.cursor_track = 0;
        h.app.perform_menu_action(MenuAction::Paste, &h.ctx);
        assert_eq!(h.app.project.cell_note(0, 0, 0), Some(36.0));
        assert_eq!(h.app.project.cell_note(0, 0, 1), Some(40.0));

        // While an overlay owns the keyboard the menu edit commands do nothing.
        h.app.show_guide = true;
        let sel_before = h.sel();
        let clip_before = h.app.clipboard.clone();
        h.app.perform_menu_action(MenuAction::SelectAll, &h.ctx);
        h.app.perform_menu_action(MenuAction::Cut, &h.ctx);
        assert_eq!(h.sel(), sel_before);
        assert_eq!(h.app.clipboard, clip_before);
        assert_eq!(h.app.project.cell_note(0, 0, 0), Some(36.0));
        h.app.show_guide = false;
    }

    #[test]
    fn pattern_block_transpose_keys_move_degrees_periods_and_chords() {
        use egui::Key;
        let mut h = PatternKeys::new();
        h.app.project.json["patterns"][0]["rows"][0][0] = json!({
            "note": 143.0, "chord": [140.0, 144.0], "inst": 2, "vol": 48, "fx": { "cmd": 16, "val": 64 }
        });
        h.app.project.set_note(0, 1, 0, 1.0, 0);
        h.app.project.set_note(0, 1, 1, 143.0, 0);
        h.app.project.set_cell_vol(0, 1, 1, Some(30));
        h.app.project.set_note(0, 2, 0, -2.0, 0);
        h.app.project.set_note(0, 0, 2, 60.0, 0);
        h.app.edit_field = Field::Note;
        h.select_block(0, 2, 0, 1);
        let undo_before = h.app.undo.len();

        // Alt+Up moves root and chord notes one degree, clamping at the top.
        h.press(Key::ArrowUp, alt_mods());
        assert_eq!(h.app.project.cell_note(0, 0, 0), Some(144.0));
        assert_eq!(
            h.app.project.cell_value(0, 0, 0).unwrap()["chord"],
            json!([141.0, 144.0])
        );
        assert_eq!(h.app.project.cell_inst(0, 0, 0), Some(2));
        assert_eq!(h.app.project.cell_vol(0, 0, 0), Some(48));
        assert_eq!(h.app.project.cell_fx_pair(0, 0, 0), Some((16, 64)));
        assert_eq!(h.app.project.cell_note(0, 1, 0), Some(2.0));
        assert_eq!(h.app.project.cell_note(0, 1, 1), Some(144.0));
        assert_eq!(h.app.project.cell_vol(0, 1, 1), Some(30));
        assert_eq!(h.app.project.cell_note(0, 2, 0), Some(-2.0));
        assert_eq!(h.app.project.cell_note(0, 0, 2), Some(60.0));
        assert_eq!(h.app.undo.len(), undo_before + 1);
        assert!(h.app.dirty);
        assert_eq!(h.app.status, "Transposed 4 note(s) in 3 row(s) by +1 degree(s)");
        assert_eq!(h.sel(), BlockSel { r0: 0, r1: 2, t0: 0, t1: 1 });
        assert_eq!((h.app.cursor_row, h.app.cursor_track), (2, 1));

        // Alt+Down moves every voice down one degree again.
        h.press(Key::ArrowDown, alt_mods());
        assert_eq!(h.app.project.cell_note(0, 0, 0), Some(143.0));
        assert_eq!(
            h.app.project.cell_value(0, 0, 0).unwrap()["chord"],
            json!([140.0, 143.0])
        );
        assert_eq!(h.app.project.cell_note(0, 1, 0), Some(1.0));
        assert_eq!(h.app.project.cell_note(0, 1, 1), Some(143.0));
        assert_eq!(h.app.status, "Transposed 5 note(s) in 3 row(s) by -1 degree(s)");

        // A note already at the tuning top does not move; the failure leaves
        // no undo step and does not mark the project dirty.
        h.select_block(1, 1, 1, 1);
        let undo_before = h.app.undo.len();
        h.press(Key::ArrowUp, alt_mods());
        assert_eq!(h.app.project.cell_note(0, 1, 1), Some(144.0));
        assert_eq!(h.app.undo.len(), undo_before + 1);
        let undo_before = h.app.undo.len();
        h.app.dirty = false;
        h.press(Key::ArrowUp, alt_mods());
        assert_eq!(h.app.project.cell_note(0, 1, 1), Some(144.0));
        assert_eq!(h.app.undo.len(), undo_before);
        assert_eq!(h.app.status, "Transpose: no notes moved in the block");
        assert!(!h.app.dirty);

        // Chords clamp as well: only the root moves from 143 to 144.
        h.app.project.json["patterns"][0]["rows"][3][0] =
            json!({ "note": 143.0, "chord": [144.0], "inst": 0, "vol": null, "fx": null });
        h.select_block(3, 3, 0, 0);
        h.press(Key::ArrowUp, alt_mods());
        assert_eq!(h.app.project.cell_note(0, 3, 0), Some(144.0));
        assert_eq!(
            h.app.project.cell_value(0, 3, 0).unwrap()["chord"],
            json!([144.0])
        );
        assert_eq!(h.app.status, "Transposed 1 note(s) in 1 row(s) by +1 degree(s)");

        // Alt+Shift moves one whole tuning period, rounded to whole degrees.
        let mut h = PatternKeys::new();
        h.app.project.set_note(0, 0, 0, 5.0, 0);
        h.app.project.set_note(0, 0, 1, 5.0, 0);
        h.app.project.set_cell_vol(0, 0, 0, Some(20));
        h.select_block(0, 0, 0, 0);
        h.press(Key::ArrowUp, alt_shift_mods());
        assert_eq!(h.app.project.cell_note(0, 0, 0), Some(17.0));
        assert_eq!(h.app.project.cell_note(0, 0, 1), Some(5.0));
        assert_eq!(h.app.status, "Transposed 1 note(s) in 1 row(s) by +12 degree(s)");
        h.press(Key::ArrowDown, alt_shift_mods());
        assert_eq!(h.app.project.cell_note(0, 0, 0), Some(5.0));
        assert_eq!(h.app.status, "Transposed 1 note(s) in 1 row(s) by -12 degree(s)");
        h.app.project.json["tuning"]["divisions"] = json!(19);
        h.press(Key::ArrowUp, alt_shift_mods());
        assert_eq!(h.app.project.cell_note(0, 0, 0), Some(24.0));
        assert_eq!(h.app.status, "Transposed 1 note(s) in 1 row(s) by +19 degree(s)");

        // One undo step restores the moved notes and their chord.
        let mut u = PatternKeys::new();
        u.app.project.set_note(0, 0, 0, 36.0, 0);
        u.app.project.json["patterns"][0]["rows"][0][0]["chord"] = json!([40.0]);
        u.select_block(0, 0, 0, 0);
        u.press(Key::ArrowUp, alt_mods());
        assert_eq!(u.app.project.cell_note(0, 0, 0), Some(37.0));
        assert_eq!(u.app.project.cell_value(0, 0, 0).unwrap()["chord"], json!([41.0]));
        u.app.undo();
        assert_eq!(u.app.project.cell_note(0, 0, 0), Some(36.0));
        assert_eq!(u.app.project.cell_value(0, 0, 0).unwrap()["chord"], json!([40.0]));
    }

    #[test]
    fn pattern_block_interpolate_key_uses_the_cursor_column_and_validates() {
        use egui::Key;
        let mut h = PatternKeys::new();
        h.app.project.json["patterns"][0]["rows"][0][0] =
            json!({ "note": 36.0, "inst": 0, "vol": 0, "fx": { "cmd": 16, "val": 0 } });
        h.app.project.json["patterns"][0]["rows"][3][0] =
            json!({ "note": 48.0, "inst": 1, "vol": 64, "fx": { "cmd": 16, "val": 255 } });
        h.app.project.json["patterns"][0]["rows"][0][1] =
            json!({ "note": 40.0, "inst": 0, "vol": 16, "fx": { "cmd": 10, "val": 0 } });
        h.app.project.json["patterns"][0]["rows"][3][1] =
            json!({ "note": 52.0, "inst": 0, "vol": 16, "fx": { "cmd": 10, "val": 255 } });
        h.app.project.json["patterns"][0]["rows"][0][2] =
            json!({ "note": 44.0, "inst": 0, "vol": 8, "fx": { "cmd": 10, "val": 0 } });
        h.app.project.json["patterns"][0]["rows"][2][0] =
            json!({ "note": null, "inst": null, "vol": null, "fx": { "cmd": 12, "val": 5 } });

        // The Note and Inst fields reject interpolation before any undo step.
        h.select_block(0, 3, 0, 2);
        for field in [Field::Note, Field::Inst] {
            h.app.edit_field = field;
            let undo_before = h.app.undo.len();
            h.press(Key::I, alt_mods());
            assert_eq!(h.app.status, "Interpolate: put the cursor in the volume or FX column");
            assert_eq!(h.app.undo.len(), undo_before);
        }
        // Two rows are too few.
        h.app.edit_field = Field::Vol;
        h.select_block(0, 1, 0, 2);
        let undo_before = h.app.undo.len();
        h.press(Key::I, alt_mods());
        assert_eq!(h.app.status, "Interpolate: select at least three rows");
        assert_eq!(h.app.undo.len(), undo_before);

        // Volume across three tracks: tracks 0 and 1 fill; track 2 has no end.
        h.select_block(0, 3, 0, 2);
        h.press(Key::I, alt_mods());
        assert_eq!(h.app.project.cell_vol(0, 1, 0), Some(21));
        assert_eq!(h.app.project.cell_vol(0, 2, 0), Some(43));
        assert_eq!(h.app.project.cell_vol(0, 1, 1), Some(16));
        assert_eq!(h.app.project.cell_vol(0, 2, 1), Some(16));
        assert_eq!(h.app.project.cell_vol(0, 1, 2), None);
        assert_eq!(h.app.project.cell_vol(0, 0, 0), Some(0));
        assert_eq!(h.app.project.cell_vol(0, 3, 0), Some(64));
        assert_eq!(h.app.status, "Interpolated 4 volume cell(s) over 4 rows");
        assert_eq!(h.app.undo.len(), undo_before + 1);
        assert!(h.app.dirty);
        h.app.undo();
        assert_eq!(h.app.project.cell_vol(0, 1, 0), None);
        assert_eq!(h.app.project.cell_vol(0, 2, 1), None);
        assert_eq!(h.app.project.cell_note(0, 0, 0), Some(36.0));

        // FX: the first row's command fills empty cells; existing commands stay.
        h.app.edit_field = Field::Fx;
        h.select_block(0, 3, 0, 2);
        let undo_before = h.app.undo.len();
        h.press(Key::I, alt_mods());
        assert_eq!(h.app.project.cell_fx_pair(0, 1, 0), Some((16, 85)));
        assert_eq!(h.app.project.cell_fx_pair(0, 2, 0), Some((12, 170)));
        assert_eq!(h.app.project.cell_fx_pair(0, 1, 1), Some((10, 85)));
        assert_eq!(h.app.project.cell_fx_pair(0, 2, 1), Some((10, 170)));
        assert_eq!(h.app.project.cell_fx_pair(0, 1, 2), None);
        assert_eq!(h.app.status, "Interpolated 4 FX cell(s) over 4 rows");
        assert_eq!(h.app.undo.len(), undo_before + 1);
        // Track 2 has no last-row effect, so that track alone writes nothing
        // and adds no undo step.
        h.app.undo();
        h.select_block(0, 3, 2, 2);
        let undo_before = h.app.undo.len();
        h.press(Key::I, alt_mods());
        assert_eq!(
            h.app.status,
            "Interpolate: the block ends need a value in this column"
        );
        assert_eq!(h.app.undo.len(), undo_before);
    }

    #[test]
    fn pattern_block_scale_keys_shrink_expand_and_follow_the_block() {
        use egui::Key;
        let seed = |h: &mut PatternKeys| {
            for r in 0..6usize {
                h.app.project.set_note(0, r, 0, 10.0 + r as f64, 0);
                h.app.project.set_note(0, r, 1, 20.0 + r as f64, 0);
                h.app.project.set_note(0, r, 2, 30.0 + r as f64, 0);
            }
            h.app.project.set_cell_inst(0, 1, 1, Some(2));
            h.app.project.set_cell_vol(0, 1, 1, Some(48));
            h.app.project.set_cell_fx(0, 2, 0, Some((16, 0x40)));
            h.app.edit_field = Field::Note;
            h.app.dirty = false;
        };
        let notes = |h: &PatternKeys, track: usize| -> Vec<Option<f64>> {
            (0..6).map(|r| h.app.project.cell_note(0, r, track)).collect()
        };

        let mut h = PatternKeys::new();
        seed(&mut h);
        // Alt+] expands rows 1..=2: each row twice, rows after shifted down and
        // the last two rows drop off the 6-row pattern.
        h.select_block(1, 2, 0, 2);
        let undo_before = h.app.undo.len();
        h.press(Key::CloseBracket, alt_mods());
        assert_eq!(notes(&h, 0), vec![Some(10.0), Some(11.0), Some(11.0), Some(12.0), Some(12.0), Some(13.0)]);
        assert_eq!(notes(&h, 1), vec![Some(20.0), Some(21.0), Some(21.0), Some(22.0), Some(22.0), Some(23.0)]);
        assert_eq!(notes(&h, 2), vec![Some(30.0), Some(31.0), Some(31.0), Some(32.0), Some(32.0), Some(33.0)]);
        // Whole cells duplicate: row 1's inst/vol sit on row 2 too, and row 2's
        // fx sits on rows 3 and 4. The selection follows the scaled rows.
        assert_eq!(h.app.project.cell_inst(0, 2, 1), Some(2));
        assert_eq!(h.app.project.cell_vol(0, 2, 1), Some(48));
        assert_eq!(h.app.project.cell_fx_pair(0, 3, 0), Some((16, 0x40)));
        assert_eq!(h.app.project.cell_fx_pair(0, 4, 0), Some((16, 0x40)));
        assert_eq!(h.sel(), BlockSel { r0: 1, r1: 4, t0: 0, t1: 2 });
        assert_eq!((h.app.anchor_row, h.app.cursor_row), (1, 4));
        assert_eq!((h.app.anchor_track, h.app.cursor_track), (0, 2));
        assert!(h.app.scroll_cursor);
        assert_eq!(h.app.status, "Expanded 2 row(s) into 4, 2 row(s) fell off the end");
        assert_eq!(h.app.project.pattern_rows(0), 6);
        assert_eq!(h.app.undo.len(), undo_before + 1);
        assert!(h.app.dirty);
        h.app.undo();
        assert_eq!(notes(&h, 0), (10..16).map(|r| Some(r as f64)).collect::<Vec<_>>());

        // Alt+[ shrinks rows 0..=3 to every other row and pads the end empty.
        h.app.dirty = false;
        h.select_block(0, 3, 0, 2);
        let undo_before = h.app.undo.len();
        h.press(Key::OpenBracket, alt_mods());
        assert_eq!(notes(&h, 0), vec![Some(10.0), Some(12.0), Some(14.0), Some(15.0), None, None]);
        assert_eq!(notes(&h, 1), vec![Some(20.0), Some(22.0), Some(24.0), Some(25.0), None, None]);
        assert_eq!(notes(&h, 2), vec![Some(30.0), Some(32.0), Some(34.0), Some(35.0), None, None]);
        assert_eq!(h.sel(), BlockSel { r0: 0, r1: 1, t0: 0, t1: 2 });
        assert_eq!((h.app.anchor_row, h.app.cursor_row), (0, 1));
        assert_eq!(h.app.status, "Shrank 4 row(s) into 2");
        assert_eq!(h.app.project.track_count(0), 3);
        assert_eq!(h.app.undo.len(), undo_before + 1);
        h.app.undo();

        // Shift variants (curly brackets) take the same paths.
        h.select_block(0, 0, 0, 2);
        h.press(Key::CloseCurlyBracket, alt_shift_mods());
        assert_eq!(notes(&h, 0), vec![Some(10.0), Some(10.0), Some(11.0), Some(12.0), Some(13.0), Some(14.0)]);
        assert_eq!(h.sel(), BlockSel { r0: 0, r1: 1, t0: 0, t1: 2 });
        assert_eq!(h.app.status, "Expanded 1 row(s) into 2, 1 row(s) fell off the end");
        h.app.undo();
        h.select_block(0, 5, 0, 2);
        h.press(Key::OpenCurlyBracket, alt_mods());
        assert_eq!(notes(&h, 0), vec![Some(10.0), Some(12.0), Some(14.0), None, None, None]);
        assert_eq!(h.app.status, "Shrank 6 row(s) into 3");
        h.app.undo();
        assert_eq!(notes(&h, 0), (10..16).map(|r| Some(r as f64)).collect::<Vec<_>>());

        // Edit mode off: the scale keys do nothing.
        h.app.edit_mode = false;
        h.select_block(0, 5, 0, 2);
        let undo_before = h.app.undo.len();
        let status_before = h.app.status.clone();
        h.press(Key::CloseBracket, alt_mods());
        h.press(Key::OpenCurlyBracket, alt_mods());
        assert_eq!(notes(&h, 0), (10..16).map(|r| Some(r as f64)).collect::<Vec<_>>());
        assert_eq!(h.app.undo.len(), undo_before);
        assert_eq!(h.app.status, status_before);
    }

    #[test]
    fn pattern_block_ops_keys_reverse_invert_glissando_and_humanize() {
        use egui::Key;
        // Reverse: whole rows swap with their fields across the selected tracks.
        let mut h = PatternKeys::new();
        h.app.project.json["patterns"][0]["rows"][0][0] =
            json!({ "note": 10.0, "inst": 2, "vol": 50, "fx": { "cmd": 16, "val": 7 } });
        h.app.project.set_note(0, 0, 1, 30.0, 0);
        h.app.project.set_note(0, 1, 0, 20.0, 0);
        h.app.project.set_cell_vol(0, 1, 0, Some(40));
        h.app.project.set_note(0, 1, 1, 40.0, 0);
        h.app.project.set_note(0, 2, 0, 50.0, 0);
        h.select_block(0, 1, 0, 1);
        let undo_before = h.app.undo.len();
        h.press(Key::R, alt_shift_mods());
        assert_eq!(h.app.project.cell_note(0, 0, 0), Some(20.0));
        assert_eq!(h.app.project.cell_vol(0, 0, 0), Some(40));
        assert_eq!(h.app.project.cell_inst(0, 0, 0), Some(0));
        assert_eq!(h.app.project.cell_note(0, 0, 1), Some(40.0));
        assert_eq!(h.app.project.cell_note(0, 1, 0), Some(10.0));
        assert_eq!(h.app.project.cell_vol(0, 1, 0), Some(50));
        assert_eq!(h.app.project.cell_inst(0, 1, 0), Some(2));
        assert_eq!(h.app.project.cell_fx_pair(0, 1, 0), Some((16, 7)));
        assert_eq!(h.app.project.cell_note(0, 1, 1), Some(30.0));
        assert_eq!(h.app.project.cell_note(0, 2, 0), Some(50.0));
        assert_eq!(h.app.status, "Reversed 2 row(s) across 2 tracks");
        assert_eq!(h.app.undo.len(), undo_before + 1);
        assert!(h.app.dirty);
        h.app.undo();
        assert_eq!(h.app.project.cell_note(0, 0, 0), Some(10.0));
        assert_eq!(h.app.project.cell_fx_pair(0, 0, 0), Some((16, 7)));
        assert_eq!(h.app.project.cell_note(0, 1, 0), Some(20.0));
        // A one-row block is rejected before an undo step is pushed.
        h.select_block(0, 0, 0, 1);
        let undo_before = h.app.undo.len();
        h.press(Key::R, alt_shift_mods());
        assert_eq!(h.app.status, "Reverse: select at least two rows");
        assert_eq!(h.app.undo.len(), undo_before);

        // Invert: one axis for the whole block, chords keep their voice order.
        let mut h = PatternKeys::new();
        h.app.project.json["patterns"][0]["rows"][0][0] =
            json!({ "note": 10.0, "chord": [20.0], "inst": 0, "vol": 48, "fx": null });
        h.app.project.set_note(0, 0, 1, 30.0, 0);
        h.app.project.set_note(0, 1, 0, 20.0, 0);
        h.app.project.set_note(0, 1, 1, 40.0, 0);
        h.select_block(0, 1, 0, 1);
        let undo_before = h.app.undo.len();
        h.press(Key::I, alt_shift_mods());
        assert_eq!(h.app.project.cell_note(0, 0, 0), Some(40.0));
        assert_eq!(h.app.project.cell_value(0, 0, 0).unwrap()["chord"], json!([30.0]));
        assert_eq!(h.app.project.cell_vol(0, 0, 0), Some(48));
        assert_eq!(h.app.project.cell_note(0, 0, 1), Some(20.0));
        assert_eq!(h.app.project.cell_note(0, 1, 0), Some(30.0));
        assert_eq!(h.app.project.cell_note(0, 1, 1), Some(10.0));
        assert_eq!(h.app.status, "Inverted 5 note(s) around the block's pitch axis");
        assert_eq!(h.app.undo.len(), undo_before + 1);
        assert!(h.app.dirty);
        h.app.undo();
        assert_eq!(h.app.project.cell_note(0, 0, 0), Some(10.0));
        assert_eq!(h.app.project.cell_value(0, 0, 0).unwrap()["chord"], json!([20.0]));
        // One pitch has no axis and no undo step is pushed.
        h.app.project.set_note(0, 2, 0, 36.0, 0);
        h.select_block(2, 2, 0, 0);
        let undo_before = h.app.undo.len();
        h.press(Key::I, alt_shift_mods());
        assert_eq!(h.app.status, "Invert: the block needs notes at two or more pitches");
        assert_eq!(h.app.undo.len(), undo_before);
        assert_eq!(h.app.project.cell_note(0, 2, 0), Some(36.0));

        // Glissando: a straight line between each track's ends in the block.
        let mut h = PatternKeys::new();
        h.app.project.set_note(0, 0, 0, 10.0, 0);
        h.app.project.set_note(0, 4, 0, 20.0, 0);
        h.app.project.set_note(0, 0, 1, 30.0, 0);
        h.app.project.set_note(0, 3, 1, 40.0, 0);
        h.app.project.json["patterns"][0]["rows"][2][1] =
            json!({ "note": null, "chord": [50.0], "inst": 0, "vol": null, "fx": null });
        h.app.project.set_note(0, 5, 2, 60.0, 0);
        h.select_block(0, 4, 0, 1);
        let undo_before = h.app.undo.len();
        h.press(Key::G, alt_shift_mods());
        assert_eq!(h.app.project.cell_note(0, 1, 0), Some(13.0));
        assert_eq!(h.app.project.cell_note(0, 2, 0), Some(15.0));
        assert_eq!(h.app.project.cell_note(0, 3, 0), Some(18.0));
        assert_eq!(h.app.project.cell_note(0, 1, 1), Some(33.0));
        assert_eq!(h.app.project.cell_note(0, 2, 1), None);
        assert_eq!(h.app.project.cell_value(0, 2, 1).unwrap()["chord"], json!([50.0]));
        assert_eq!(h.app.project.cell_note(0, 0, 0), Some(10.0));
        assert_eq!(h.app.project.cell_note(0, 4, 0), Some(20.0));
        assert_eq!(h.app.project.cell_note(0, 5, 2), Some(60.0));
        assert_eq!(h.app.status, "Glissando filled 4 empty row(s) between notes");
        assert_eq!(h.app.undo.len(), undo_before + 1);
        assert!(h.app.dirty);
        h.app.undo();
        assert_eq!(h.app.project.cell_note(0, 1, 0), None);
        assert_eq!(h.app.project.cell_note(0, 1, 1), None);
        // A track with no notes at both ends is rejected without an undo step.
        h.select_block(0, 1, 2, 2);
        let undo_before = h.app.undo.len();
        h.press(Key::G, alt_shift_mods());
        assert_eq!(
            h.app.status,
            "Glissando: put a note at each end of a track in the block"
        );
        assert_eq!(h.app.undo.len(), undo_before);

        // Humanize: note volumes change inside 0..=64; null volumes stay null.
        let mut h = PatternKeys::new();
        for r in 0..5usize {
            h.app.project.set_note(0, r, 0, 36.0 + r as f64, 0);
        }
        h.app.project.set_cell_vol(0, 0, 0, Some(32));
        h.app.project.set_cell_vol(0, 1, 0, Some(48));
        h.app.project.set_cell_vol(0, 2, 0, Some(64));
        h.app.project.set_cell_vol(0, 3, 0, Some(4));
        h.app.project.set_cell_vol(0, 4, 0, None);
        h.app.project.set_note(0, 0, 1, 60.0, 0);
        h.app.project.set_cell_vol(0, 0, 1, Some(32));
        h.select_block(0, 4, 0, 0);
        let before: Vec<Option<u64>> = (0..5).map(|r| h.app.project.cell_vol(0, r, 0)).collect();
        let undo_before = h.app.undo.len();
        h.press(Key::H, alt_shift_mods());
        let after: Vec<Option<u64>> = (0..5).map(|r| h.app.project.cell_vol(0, r, 0)).collect();
        let changed = before.iter().zip(&after).filter(|(a, b)| a != b).count();
        assert!(changed > 0, "humanize should move at least one velocity");
        for (b, a) in before.iter().zip(&after) {
            match b {
                Some(_) => assert!(a.is_some_and(|v| v <= 0x40)),
                None => assert_eq!(a, &None),
            }
        }
        assert_eq!(h.app.project.cell_vol(0, 4, 0), None);
        assert_eq!(h.app.project.cell_vol(0, 0, 1), Some(32));
        assert_eq!(h.app.status, format!("Humanized {changed} note(s) — ⌘Z to undo"));
        assert_eq!(h.app.undo.len(), undo_before + 1);
        assert!(h.app.dirty);
        h.app.undo();
        let restored: Vec<Option<u64>> = (0..5).map(|r| h.app.project.cell_vol(0, r, 0)).collect();
        assert_eq!(restored, before);
        // A block whose notes have no volumes changes nothing and adds no undo.
        h.app.project.set_note(0, 0, 2, 50.0, 0);
        h.app.project.set_cell_vol(0, 0, 2, None);
        h.select_block(0, 0, 2, 2);
        let undo_before = h.app.undo.len();
        h.press(Key::H, alt_shift_mods());
        assert_eq!(h.app.status, "Humanize: no note velocities changed in the block");
        assert_eq!(h.app.undo.len(), undo_before);
        assert_eq!(h.app.project.cell_vol(0, 0, 2), None);
    }

    #[test]
    fn pattern_block_transform_keys_wait_for_edit_mode_and_the_pattern_tab() {
        use egui::Key;
        let mut h = PatternKeys::new();
        h.app.project.set_note(0, 0, 0, 30.0, 0);
        h.app.project.set_cell_vol(0, 0, 0, Some(40));
        h.app.project.set_note(0, 2, 0, 42.0, 0);
        h.app.project.set_cell_vol(0, 2, 0, Some(40));
        h.app.edit_field = Field::Vol;
        h.select_block(0, 2, 0, 0);
        let rows_before = h.app.project.json["patterns"][0]["rows"].clone();
        let undo_before = h.app.undo.len();
        let status_before = h.app.status.clone();
        for (key, mods) in [
            (Key::ArrowUp, alt_mods()),
            (Key::ArrowDown, alt_shift_mods()),
            (Key::I, alt_mods()),
            (Key::OpenBracket, alt_mods()),
            (Key::CloseBracket, alt_mods()),
            (Key::R, alt_shift_mods()),
            (Key::I, alt_shift_mods()),
            (Key::G, alt_shift_mods()),
            (Key::H, alt_shift_mods()),
        ] {
            // Armed on another tab, none of the transforms touch the pattern.
            h.app.tab = Tab::Arranger;
            h.app.edit_mode = true;
            h.press(key, mods);
            assert_eq!(
                h.app.project.json["patterns"][0]["rows"], rows_before,
                "{key:?} on Arranger"
            );
            h.app.tab = Tab::Pattern;
            h.app.edit_mode = false;
            h.press(key, mods);
            assert_eq!(
                h.app.project.json["patterns"][0]["rows"], rows_before,
                "{key:?} in play mode"
            );
        }
        assert_eq!(h.app.undo.len(), undo_before);
        assert_eq!(h.app.status, status_before);
    }

    #[test]
    fn pattern_block_no_op_transforms_keep_redo_history() {
        use egui::Key;
        let mut h = PatternKeys::new();
        h.app.project.set_note(0, 0, 0, 144.0, 0);
        h.select_block(0, 0, 0, 0);
        h.press(Key::ArrowDown, alt_mods());
        assert_eq!(h.app.project.cell_note(0, 0, 0), Some(143.0));
        h.app.undo();
        assert_eq!(h.app.project.cell_note(0, 0, 0), Some(144.0));
        assert_eq!(h.app.redo.len(), 1);

        // Transpose up from the top clamps every note, so it is a no-op; it
        // must leave redo intact for the next redo.
        h.press(Key::ArrowUp, alt_mods());
        assert_eq!(h.app.project.cell_note(0, 0, 0), Some(144.0));
        assert_eq!(h.app.status, "Transpose: no notes moved in the block");
        assert_eq!(h.app.redo.len(), 1);
        h.app.redo();
        assert_eq!(h.app.project.cell_note(0, 0, 0), Some(143.0));

        // The same holds for a no-op invert (one pitch has no axis).
        h.app.undo();
        assert_eq!(h.app.redo.len(), 1);
        h.press(Key::I, alt_shift_mods());
        assert_eq!(
            h.app.status,
            "Invert: the block needs notes at two or more pitches"
        );
        assert_eq!(h.app.redo.len(), 1);
        h.app.redo();
        assert_eq!(h.app.project.cell_note(0, 0, 0), Some(143.0));
    }
}
