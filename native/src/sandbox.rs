//! Out-of-process plugin hosting.
//!
//! A hosted plugin is third-party code with its own bugs: an assert, a bad
//! pointer or a `std::terminate` takes its whole process with it. In-process,
//! that process is the audio engine — the song keeps playing in the window but
//! the engine, every other instrument and the mix are gone.
//!
//! Here the plugin runs in a child (`--plugin-host <id>`), the audio crosses a
//! pipe and the two sides are decoupled by a ring: the child renders a little
//! ahead, the engine reads what has been rendered, and if the child dies the
//! engine reads silence and carries on. The cost is latency — the child renders
//! before the engine plays — which is bounded by `LOOKAHEAD` and reported by
//! `latency_frames`.
//!
//! The audio thread never waits on the child: `render` drains the ring and fills
//! whatever is missing with silence, counting the underruns.

use crate::rt;
use std::collections::HashMap;
use std::io::{BufRead, BufReader, BufWriter, Read, Write};
use std::process::{Child, Command, Stdio};
use std::sync::atomic::{AtomicBool, AtomicU32, AtomicU64, Ordering};
use std::sync::{Arc, Mutex};

/// Live and dead sandboxes, for the status line: how many plugins are out of
/// process right now, and how many have died since the host started.
static LIVE: AtomicU32 = AtomicU32::new(0);
static CRASHED: AtomicU32 = AtomicU32::new(0);

pub fn stats() -> (u32, u32) {
    (
        LIVE.load(Ordering::Relaxed),
        CRASHED.load(Ordering::Relaxed),
    )
}

/// The host binary to run the child with. Under `cargo test` the current
/// executable is the test harness in `target/*/deps`, which knows nothing about
/// `--plugin-host`; the sidecar sits two levels up.
fn host_exe() -> Result<std::path::PathBuf, String> {
    let exe = std::env::current_exe().map_err(|e| format!("current exe: {e}"))?;
    let mut dir = exe.parent();
    for _ in 0..6 {
        let Some(here) = dir else { break };
        // `.exe` on Windows, nothing on macOS: the child is this same binary.
        let candidate = here.join(format!("edo-host{}", std::env::consts::EXE_SUFFIX));
        if candidate.is_file() {
            return Ok(candidate);
        }
        dir = here.parent();
    }
    Ok(exe)
}

/// Whether CLAP plugins should be hosted out of process.
///
/// macOS: on, unless `DARUMA_INPROC=1`. The crash isolation is worth it, and
/// an editor is only offered for a plugin that loads in process.
///
/// Windows and Linux: off by default, because a sandboxed plugin's editor
/// cannot be embedded and the port's point is that editors open. Opt in with
/// `DARUMA_SANDBOX=1` when isolation matters more than the window.
/// macOS keeps sandboxing on by default; `DARUMA_INPROC=1` opts out.
pub fn wanted() -> bool {
    #[cfg(any(windows, target_os = "linux"))]
    {
        std::env::var_os("DARUMA_SANDBOX").is_some()
    }
    #[cfg(not(any(windows, target_os = "linux")))]
    {
        std::env::var_os("DARUMA_INPROC").is_none()
    }
}

/// Frames the child renders per round trip. Small, because every block of
/// lookahead is latency the player feels; 64 frames is 1.3 ms at 48 kHz.
pub const CHILD_BLOCK: usize = 64;

/// How many rendered blocks may sit in the ring before the child waits. The
/// audio thread's own latency is at most this many blocks.
const LOOKAHEAD: usize = 4;

/// One event for the child. The wire carries either three raw MIDI bytes or a
/// parameter write; parameter ids and values would not fit in a MIDI message.
const EVENT_MIDI: u8 = 0;
const EVENT_PARAM: u8 = 1;

#[repr(C)]
#[derive(Clone, Copy, Default)]
struct EventMsg {
    kind: u8,
    data: [u8; 3],
    param_id: u32,
    value: f64,
    param_seq: u64,
}

fn encode_event(ev: &EventMsg) -> [u8; 24] {
    let mut msg = [0u8; 24];
    msg[0] = ev.kind;
    msg[1..4].copy_from_slice(&ev.data);
    msg[4..8].copy_from_slice(&ev.param_id.to_le_bytes());
    msg[8..16].copy_from_slice(&ev.value.to_le_bytes());
    msg[16..24].copy_from_slice(&ev.param_seq.to_le_bytes());
    msg
}

fn decode_event(msg: [u8; 24]) -> EventMsg {
    EventMsg {
        kind: msg[0],
        data: [msg[1], msg[2], msg[3]],
        param_id: u32::from_le_bytes([msg[4], msg[5], msg[6], msg[7]]),
        value: f64::from_le_bytes([
            msg[8], msg[9], msg[10], msg[11], msg[12], msg[13], msg[14], msg[15],
        ]),
        param_seq: u64::from_le_bytes([
            msg[16], msg[17], msg[18], msg[19], msg[20], msg[21], msg[22], msg[23],
        ]),
    }
}

/// Parameter writes have their own single-producer ring. Notes are pushed by
/// the audio thread, params by the control thread; putting both through one
/// SPSC ring would be a data race.
#[repr(C)]
#[derive(Clone, Copy, Default)]
struct ParamMsg {
    id: u32,
    value: f64,
    seq: u64,
}

struct Shared {
    crashed: AtomicBool,
    /// Set when the proxy should stop: the sandbox is being dropped.
    stopped: AtomicBool,
    underruns: AtomicU64,
    blocks: AtomicU64,
    /// Frames of latency the sandbox adds, from lookahead and block size.
    latency: AtomicU32,
    /// Parameter sequence at the last reset. Older writes are dropped by the
    /// proxy and ignored by readback, matching the direct CLAP queue drain.
    discard_param_seq: AtomicU64,
}

/// The engine-side half of a sandboxed plugin.
pub struct Sandbox {
    bufs: [Vec<f32>; 2],
    audio: rt::Consumer<f32>,
    events: rt::Producer<EventMsg>,
    param_events: rt::Producer<ParamMsg>,
    shared: Arc<Shared>,
    child: Child,
    worker: Option<std::thread::JoinHandle<()>>,
    /// Parameters reported by the child at load. The sandbox cannot be asked
    /// synchronously from the audio path, so this is the parent-side cache the
    /// matrix enumerates and validates against.
    params: Vec<crate::info::AuParameter>,
    /// Values the child acknowledged after applying a write, keyed by id. The
    /// control thread updates this; `parameters()` folds it into the cache so a
    /// readback shows what the child accepted, not only what the parent queued.
    acks: Arc<Mutex<HashMap<u32, (u64, f32)>>>,
    /// The newest sequence queued for each id. An ack older than this is not a
    /// readback of the current write and must not overwrite the cache.
    sent: HashMap<u32, u64>,
    /// Monotonic parameter-write sequence; wraps only after 2^64 writes.
    param_seq: u64,
    pub name: String,
}

impl Sandbox {
    /// Start a child host for `full_id` and hand back the engine-side proxy.
    /// Fails when the child cannot be spawned; the caller then decides whether
    /// to fall back to hosting in process.
    pub fn spawn(full_id: &str, max_block: usize) -> Result<Sandbox, String> {
        let exe = host_exe()?;
        let mut child = Command::new(exe)
            .arg("--plugin-host")
            .arg(full_id)
            .stdin(Stdio::piped())
            .stdout(Stdio::piped())
            .stderr(Stdio::piped())
            .spawn()
            .map_err(|e| format!("spawn plugin host: {e}"))?;

        // The child announces itself before any audio: it either loaded the
        // plugin or it did not, and the engine should know now, not on the first
        // note.
        let mut stderr = child.stderr.take().ok_or("no stderr from plugin host")?;
        let mut line = String::new();
        let mut params = Vec::new();
        let acks = Arc::new(Mutex::new(HashMap::new()));
        let mut byte = [0u8; 1];
        loop {
            line.clear();
            loop {
                match stderr.read(&mut byte) {
                    Ok(0) => {
                        let _ = child.kill();
                        return Err("plugin host exited before loading".into());
                    }
                    Ok(_) => {
                        if byte[0] == b'\n' {
                            break;
                        }
                        // A plugin can expose hundreds of parameters; the JSON
                        // handshake is larger than a log line.
                        if line.len() < 1_048_576 {
                            line.push(byte[0] as char);
                        }
                    }
                    Err(e) => {
                        let _ = child.kill();
                        return Err(format!("plugin host handshake: {e}"));
                    }
                }
            }
            let text = line.trim();
            if text.is_empty() {
                continue;
            }
            if let Some(json) = text.strip_prefix("params ") {
                if let Ok(list) = serde_json::from_str::<Vec<crate::info::AuParameter>>(json) {
                    params = list;
                }
                continue;
            }
            if let Some(name) = text.strip_prefix("ready ") {
                // Keep reading stderr in the background: a plugin that logs, and
                // a panic message if it dies.
                let tag = name.to_string();
                let log_acks = acks.clone();
                std::thread::Builder::new()
                    .name("edo-plugin-log".into())
                    .spawn(move || {
                        // Stream stderr instead of waiting for EOF: parameter
                        // acknowledgements have to arrive while the child lives.
                        let mut reader = BufReader::new(stderr);
                        let mut line = String::new();
                        while reader.read_line(&mut line).is_ok_and(|n| n > 0) {
                            let text = line.trim_end();
                            if let Some(rest) = text.strip_prefix("param-ack ") {
                                let mut parts = rest.splitn(2, ' ');
                                let id = parts.next().and_then(|s| s.parse::<u32>().ok());
                                let rest = parts.next().unwrap_or("");
                                let mut fields = rest.splitn(2, ' ');
                                let seq = fields.next().and_then(|s| s.parse::<u64>().ok());
                                let value = fields.next().and_then(|s| s.parse::<f32>().ok());
                                if let (Some(id), Some(seq), Some(value)) = (id, seq, value) {
                                    if let Ok(mut map) = log_acks.lock() {
                                        let newer = map.get(&id).is_none_or(|(old, _)| seq >= *old);
                                        if newer {
                                            map.insert(id, (seq, value));
                                        }
                                    }
                                }
                            } else {
                                if let Some(rest) = text.strip_prefix("param-error ") {
                                    eprintln!("[plugin {tag}] parameter write refused: {rest}");
                                } else {
                                    eprintln!("[plugin {tag}] {text}");
                                }
                            }
                            line.clear();
                        }
                    })
                    .ok();
                return Ok(Sandbox::connect(
                    child,
                    name.to_string(),
                    max_block,
                    params,
                    acks,
                ));
            }
            // Anything else on stderr before "ready" is the child's log.
            eprintln!("[plugin host] {text}");
        }
    }

    fn connect(
        mut child: Child,
        name: String,
        max_block: usize,
        params: Vec<crate::info::AuParameter>,
        acks: Arc<Mutex<HashMap<u32, (u64, f32)>>>,
    ) -> Sandbox {
        let stdin = child.stdin.take().expect("stdin piped");
        let stdout = child.stdout.take().expect("stdout piped");
        let (audio_tx, audio_rx) = rt::ring::<f32>(LOOKAHEAD * CHILD_BLOCK * 2);
        let (ev_tx, ev_rx) = rt::ring::<EventMsg>(256);
        let (param_tx, param_rx) = rt::ring::<ParamMsg>(256);
        let shared = Arc::new(Shared {
            crashed: AtomicBool::new(false),
            stopped: AtomicBool::new(false),
            underruns: AtomicU64::new(0),
            blocks: AtomicU64::new(0),
            latency: AtomicU32::new((LOOKAHEAD * CHILD_BLOCK) as u32),
            discard_param_seq: AtomicU64::new(0),
        });
        let worker_shared = shared.clone();
        let mut events = ev_rx;
        let mut param_events = param_rx;
        let mut audio = audio_tx;
        let worker = std::thread::Builder::new()
            .name("edo-sandbox".into())
            .spawn(move || {
                let mut out = BufWriter::new(stdin);
                let mut input = BufReader::new(stdout);
                let mut pcm = vec![0.0f32; CHILD_BLOCK * 2];
                let mut bytes = vec![0u8; CHILD_BLOCK * 2 * 4];
                // One report per sandbox, whichever way it died.
                let mut announced = false;
                let mut died = |shared: &Shared| {
                    if !announced {
                        announced = true;
                        shared.crashed.store(true, Ordering::Release);
                        CRASHED.fetch_add(1, Ordering::Relaxed);
                        LIVE.fetch_sub(1, Ordering::Relaxed);
                    }
                };
                loop {
                    if worker_shared.stopped.load(Ordering::Acquire) {
                        return;
                    }
                    // One round trip: events for the next block, then the block
                    // itself. The child cannot run ahead of this loop, and this
                    // loop cannot run ahead of the ring.
                    let mut batch = Vec::with_capacity(32);
                    // Alternate the two sources. Draining all notes first would
                    // let a dense MIDI stream starve matrix parameter writes;
                    // draining all params first would do the reverse.
                    while batch.len() < 32 {
                        let mut took = false;
                        if let Some(ev) = events.pop() {
                            batch.push(ev);
                            took = true;
                        }
                        if batch.len() < 32 {
                            if let Some(param) = param_events.pop() {
                                if param.seq
                                    <= worker_shared.discard_param_seq.load(Ordering::Acquire)
                                {
                                    continue;
                                }
                                batch.push(EventMsg {
                                    kind: EVENT_PARAM,
                                    param_id: param.id,
                                    value: param.value,
                                    param_seq: param.seq,
                                    ..EventMsg::default()
                                });
                                took = true;
                            }
                        }
                        if !took {
                            break;
                        }
                    }
                    let header = (CHILD_BLOCK as u32).to_le_bytes();
                    let count = (batch.len() as u16).to_le_bytes();
                    if out.write_all(&header).is_err() || out.write_all(&count).is_err() {
                        died(&worker_shared);
                        return;
                    }
                    for ev in &batch {
                        // Fixed 24-byte records: kind, three MIDI bytes, id,
                        // a plain f64 value and its write sequence. Both ends are this binary, so
                        // the private wire can carry more than MIDI without a
                        // second control pipe.
                        let msg = encode_event(ev);
                        if out.write_all(&msg).is_err() {
                            died(&worker_shared);
                            return;
                        }
                    }
                    if out.flush().is_err() {
                        died(&worker_shared);
                        return;
                    }
                    if input.read_exact(&mut bytes).is_err() {
                        died(&worker_shared);
                        return;
                    }
                    for (i, sample) in pcm.iter_mut().enumerate() {
                        let at = i * 4;
                        *sample = f32::from_le_bytes([
                            bytes[at],
                            bytes[at + 1],
                            bytes[at + 2],
                            bytes[at + 3],
                        ]);
                    }
                    // The ring applies back-pressure: a full ring means the
                    // engine has all the lookahead it asked for.
                    let mut next = 0;
                    while next < pcm.len() {
                        if worker_shared.stopped.load(Ordering::Acquire) {
                            return;
                        }
                        match audio.push(pcm[next]) {
                            Ok(()) => next += 1,
                            Err(_) => std::thread::sleep(std::time::Duration::from_micros(200)),
                        }
                    }
                    worker_shared.blocks.fetch_add(1, Ordering::Relaxed);
                }
            })
            .map_err(|_| ())
            .ok();
        LIVE.fetch_add(1, Ordering::Relaxed);
        Sandbox {
            bufs: [
                vec![0.0; max_block + CHILD_BLOCK],
                vec![0.0; max_block + CHILD_BLOCK],
            ],
            audio: audio_rx,
            events: ev_tx,
            param_events: param_tx,
            shared,
            child,
            worker,
            params,
            acks,
            sent: HashMap::new(),
            param_seq: 0,
            name,
        }
    }

    /// True once the child has died (or stopped answering).
    pub fn crashed(&self) -> bool {
        self.shared.crashed.load(Ordering::Acquire)
    }

    /// Frames of latency the sandbox adds, from its lookahead.
    pub fn latency_frames(&self) -> usize {
        self.shared.latency.load(Ordering::Relaxed) as usize
    }

    pub fn underruns(&self) -> u64 {
        self.shared.underruns.load(Ordering::Relaxed)
    }

    fn send(&mut self, data: [u8; 3]) {
        // Never wait: a full event ring means the child is behind, and the note
        // is dropped rather than the audio thread blocked.
        let _ = self.events.push(EventMsg {
            kind: EVENT_MIDI,
            data,
            ..EventMsg::default()
        });
    }

    /// The parameter list the child reported at load, in the same shape as an
    /// in-process AU, VST3 or CLAP plugin.
    pub fn parameters(&self) -> Vec<crate::info::AuParameter> {
        let mut params = self.params.clone();
        if let Ok(acks) = self.acks.lock() {
            for param in &mut params {
                if let Some((seq, value)) = acks.get(&param.id) {
                    let current = self.sent.get(&param.id).copied().unwrap_or(0);
                    let floor = self.shared.discard_param_seq.load(Ordering::Acquire);
                    if *seq > floor && *seq >= current {
                        param.value = *value;
                    }
                }
            }
        }
        params
    }

    /// True while a parameter write is still queued for the child. The engine
    /// renders one block while this is set even when the transport is parked,
    /// which is what lets a stopped sheet or matrix reach a CLAP plugin.
    pub fn has_pending_parameters(&self) -> bool {
        !self.crashed() && !self.param_events.is_empty()
    }

    /// Queue a parameter write for the child. The child applies it on its own
    /// main loop, before the next block, so the audio thread never waits on the
    /// plugin process. The cache is left alone until the child acknowledges the
    /// post-block value, so a refused write never looks accepted.
    pub fn set_parameter(&mut self, id: u32, value: f32) -> Result<f32, String> {
        if self.crashed() {
            return Err("the sandboxed plugin is not running".into());
        }
        if !value.is_finite() {
            return Err(format!("parameter {id} got a non-finite value"));
        }
        let param = self
            .params
            .iter()
            .find(|param| param.id == id)
            .ok_or_else(|| format!("plugin has no parameter {id}"))?;
        if !param.writable {
            return Err(format!("parameter {id} is read-only"));
        }
        let mut value = value.clamp(param.min, param.max);
        if param.stepped {
            // CLAP defines a stepped value as an integer cast; the child makes
            // the same conversion, so the cached value and the ack agree.
            value = value.trunc();
        }
        self.param_seq = self.param_seq.wrapping_add(1);
        let seq = self.param_seq;
        self.param_events
            .push(ParamMsg {
                id,
                value: value as f64,
                seq,
            })
            .map_err(|_| "the sandbox event queue is full".to_string())?;
        self.sent.insert(id, seq);
        Ok(value)
    }

    pub fn note_on(&mut self, ch: u8, key: u8, vel: f32) {
        let v = (vel.clamp(0.0, 1.0) * 127.0).round().max(1.0) as u8;
        self.send([0x90 | (ch & 0x0f), key & 0x7f, v]);
    }

    pub fn note_off(&mut self, ch: u8, key: u8) {
        self.send([0x80 | (ch & 0x0f), key & 0x7f, 0]);
    }

    pub fn bend_cents(&mut self, ch: u8, cents: f32) {
        let v = (8192.0 + (cents / 200.0).clamp(-1.0, 1.0) * 8191.0) as u16;
        self.send([0xE0 | (ch & 0x0f), (v & 0x7f) as u8, (v >> 7) as u8]);
    }

    pub fn channel_volume(&mut self, ch: u8, v: f32) {
        self.send([0xB0 | (ch & 0x0f), 7, (v.clamp(0.0, 1.0) * 127.0) as u8]);
    }

    /// ±2 semitones on every channel, and a centred pan, which is what the
    /// in-process path tells a plugin before its first note.
    pub fn prepare_channel(&mut self, ch: u8) {
        let c = 0xB0 | (ch & 0x0f);
        for msg in [
            [c, 101, 0],
            [c, 100, 0],
            [c, 6, 2],
            [c, 38, 0],
            [c, 7, 100],
            [c, 10, 64],
        ] {
            self.send(msg);
        }
    }

    pub fn enter_mpe(&mut self, master: u8, members: u8) {
        let c = 0xB0 | (master & 0x0f);
        for msg in [
            [c, 101, 0],
            [c, 100, 6],
            [c, 6, members.min(15)],
            [c, 38, 0],
            [c, 101, 127],
            [c, 100, 127],
        ] {
            self.send(msg);
        }
    }

    pub fn all_notes_off(&mut self, ch: u8) {
        let c = 0xB0 | (ch & 0x0f);
        self.send([c, 123, 0]);
        self.send([c, 120, 0]);
    }

    /// Fill `bufs` with `frames` of whatever the child has rendered. Missing
    /// audio is silence: the engine must never wait for a plugin process.
    pub fn render(&mut self, frames: usize) {
        let n = frames.min(self.bufs[0].len());
        for i in 0..n {
            self.bufs[0][i] = 0.0;
            self.bufs[1][i] = 0.0;
        }
        let mut got = 0;
        while got < n {
            let Some(l) = self.audio.pop() else { break };
            let Some(r) = self.audio.pop() else {
                self.bufs[0][got] = l;
                break;
            };
            self.bufs[0][got] = l;
            self.bufs[1][got] = r;
            got += 1;
        }
        if got < n {
            self.shared.underruns.fetch_add(1, Ordering::Relaxed);
        }
    }

    pub fn buffers(&self) -> (&[f32], &[f32]) {
        (&self.bufs[0], &self.bufs[1])
    }

    pub fn reset(&mut self) {
        // Match the direct CLAP path's queue drain: writes queued before a stop
        // must not land after the matrix restores its base value.
        self.shared
            .discard_param_seq
            .store(self.param_seq, Ordering::Release);
        self.sent.clear();
        for ch in 0..16u8 {
            self.all_notes_off(ch);
        }
    }
}

#[cfg(test)]
impl Sandbox {
    /// Kill the child the way a broken plugin would, to prove the parent lives.
    pub fn crash_for_test(&mut self) {
        let _ = self.child.kill();
    }
}

impl Drop for Sandbox {
    fn drop(&mut self) {
        // Stop the proxy first: it may be waiting for the engine to drain the
        // ring, which no longer happens once the slot is gone.
        self.shared.stopped.store(true, Ordering::Release);
        // A sandbox that died was already counted out when the proxy noticed.
        if !self.shared.crashed.load(Ordering::Acquire) {
            LIVE.fetch_sub(1, Ordering::Relaxed);
        }
        // Closing stdin ends the child's loop; the kill is the backstop for a
        // plugin that ignores it.
        drop(std::mem::replace(&mut self.child.stdin, None));
        let start = std::time::Instant::now();
        while start.elapsed() < std::time::Duration::from_millis(200) {
            if matches!(self.child.try_wait(), Ok(Some(_))) {
                break;
            }
            std::thread::sleep(std::time::Duration::from_millis(5));
        }
        let _ = self.child.kill();
        let _ = self.child.wait();
        if let Some(worker) = self.worker.take() {
            let _ = worker.join();
        }
    }
}

/// The child side: load one plugin, then render whatever the parent asks for.
/// Runs on the child's main thread; a crash here is the point of the design.
pub fn run_child(full_id: &str) -> Result<(), String> {
    use std::io::stdin;
    let instance = crate::clap::ClapInstance::load(full_id, 48_000.0, CHILD_BLOCK)?;
    let name = instance.name.clone();
    let params = instance.parameters();
    let mut host = ChildHost {
        instance,
        pending_acks: Vec::new(),
    };
    eprintln!(
        "params {}",
        serde_json::to_string(&params).unwrap_or_else(|_| "[]".into())
    );
    eprintln!("ready {name}");
    let mut input = BufReader::new(stdin());
    let mut output = BufWriter::new(std::io::stdout());
    let mut ev_bytes = [0u8; 24];
    loop {
        let mut header = [0u8; 4];
        if input.read_exact(&mut header).is_err() {
            return Ok(());
        }
        let frames = u32::from_le_bytes(header) as usize;
        let mut count = [0u8; 2];
        if input.read_exact(&mut count).is_err() {
            return Ok(());
        }
        let count = u16::from_le_bytes(count) as usize;
        for _ in 0..count {
            if input.read_exact(&mut ev_bytes).is_err() {
                return Ok(());
            }
            let ev = decode_event(ev_bytes);
            if ev.kind == EVENT_PARAM {
                host.parameter(ev.param_id, ev.value as f32, ev.param_seq);
            } else {
                host.event(ev.data);
            }
        }
        let frames = frames.min(1024);
        host.instance.render(frames);
        host.acknowledge();
        let (l, r) = host.instance.buffers();
        let mut out = Vec::with_capacity(frames * 2 * 4);
        for i in 0..frames {
            out.extend_from_slice(&l[i].to_le_bytes());
            out.extend_from_slice(&r[i].to_le_bytes());
        }
        if output.write_all(&out).is_err() || output.flush().is_err() {
            return Ok(());
        }
    }
}

struct ChildHost {
    instance: crate::clap::ClapInstance,
    /// Writes applied before this block, waiting to be read back after it. The
    /// ack must carry the plugin's processed value, not the requested one.
    pending_acks: Vec<(u32, u64)>,
}

impl ChildHost {
    fn event(&mut self, data: [u8; 3]) {
        let status = data[0] & 0xF0;
        let ch = data[0] & 0x0F;
        match status {
            0x90 => self.instance.note_on(ch, data[1], data[2] as f32 / 127.0),
            0x80 => self.instance.note_off(ch, data[1]),
            _ => self.instance.midi(data),
        }
    }

    fn parameter(&mut self, id: u32, value: f32, seq: u64) {
        // The child is the plugin's owner; a refused write must not stop audio.
        // The actual value is read after this block renders, because a CLAP
        // plugin applies the event during process and may quantise it.
        match self.instance.set_parameter(id, value) {
            Ok(_) => self.pending_acks.push((id, seq)),
            Err(e) => eprintln!("param-error {id} {seq} {e}"),
        }
    }

    fn acknowledge(&mut self) {
        for (id, seq) in self.pending_acks.drain(..) {
            if let Some(value) = self.instance.parameter_value(id) {
                eprintln!("param-ack {id} {seq} {value}");
            }
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn the_private_event_wire_round_trips() {
        for ev in [
            EventMsg {
                kind: EVENT_MIDI,
                data: [0x90, 69, 100],
                ..EventMsg::default()
            },
            EventMsg {
                kind: EVENT_PARAM,
                param_id: 0xDEAD_BEEF,
                value: 0.2580645,
                param_seq: 42,
                ..EventMsg::default()
            },
        ] {
            let back = decode_event(encode_event(&ev));
            assert_eq!(back.kind, ev.kind);
            assert_eq!(back.data, ev.data);
            assert_eq!(back.param_id, ev.param_id);
            assert_eq!(back.value, ev.value);
            assert_eq!(back.param_seq, ev.param_seq);
        }
    }

    /// A real plugin in a real child: notes come out as audio, and the proxy is
    /// the only thing between them. Skipped unless `CLAP_LIVE_ID` names a
    /// working CLAP instrument, like the other live tests.
    #[test]
    fn sandboxed_plugin_makes_audio() {
        let Ok(id) = std::env::var("CLAP_LIVE_ID") else {
            return;
        };
        let mut sb = Sandbox::spawn(&id, 512).expect("spawn sandbox");
        sb.prepare_channel(0);
        sb.note_on(0, 69, 0.9);
        let mut peak = 0.0f32;
        // Render in real time: the child fills the ring as fast as it can, but
        // the proxy never runs more than the lookahead ahead of the reader.
        for _ in 0..250 {
            sb.render(64);
            let (l, _) = sb.buffers();
            for v in &l[..64] {
                peak = peak.max(v.abs());
            }
            std::thread::sleep(std::time::Duration::from_micros(1_300));
        }
        assert!(!sb.crashed(), "child died");
        assert!(peak > 0.001, "sandboxed plugin produced no audio: {peak}");
    }

    /// The point of the feature: the child dies, the host keeps rendering and
    /// the slot falls silent instead of taking the audio engine with it.
    #[test]
    fn dead_child_silences_only_its_slot() {
        let Ok(id) = std::env::var("CLAP_LIVE_ID") else {
            return;
        };
        let mut sb = Sandbox::spawn(&id, 512).expect("spawn sandbox");
        sb.note_on(0, 69, 0.9);
        for _ in 0..50 {
            sb.render(64);
        }
        sb.crash_for_test();
        // The proxy notices the dead pipe on its next round trip.
        let start = std::time::Instant::now();
        while !sb.crashed() && start.elapsed() < std::time::Duration::from_secs(2) {
            std::thread::sleep(std::time::Duration::from_millis(10));
        }
        assert!(sb.crashed(), "the proxy did not notice the dead child");
        // Rendering after the crash is silence, and it returns.
        for _ in 0..10 {
            sb.render(512);
            let (l, r) = sb.buffers();
            assert!(l[..512].iter().all(|v| *v == 0.0));
            assert!(r[..512].iter().all(|v| *v == 0.0));
        }
    }

    /// The parent cannot call into a sandboxed plugin, so parameters cross on
    /// the child's handshake and writes cross on the event ring. This is the
    /// path the matrix uses for a sandboxed CLAP plugin.
    #[test]
    fn sandboxed_plugin_parameters_cross_the_pipe() {
        let Ok(id) = std::env::var("CLAP_LIVE_ID") else {
            return;
        };
        let mut sb = Sandbox::spawn(&id, 512).expect("spawn sandbox");
        let list = sb.parameters();
        eprintln!("{}: {} sandbox parameters", sb.name, list.len());
        assert!(!list.is_empty(), "the child reported no parameters");
        let target = list
            .iter()
            .find(|param| param.writable)
            .expect("a writable parameter");
        let want = target.min + (target.max - target.min) * 0.25;
        let got = sb
            .set_parameter(target.id, want)
            .expect("the sandbox accepted the parameter");
        assert!((got - want).abs() <= (target.max - target.min).abs() * 0.01 + 1e-6);
        // Give the proxy a round trip to hand the write to the child; a protocol
        // mismatch kills the child and the next render reports it.
        for _ in 0..20 {
            sb.render(64);
            std::thread::sleep(std::time::Duration::from_millis(1));
        }
        assert!(!sb.crashed(), "the child died applying a parameter");
        let acked = (0..100).find_map(|_| {
            sb.render(64);
            std::thread::sleep(std::time::Duration::from_millis(1));
            sb.acks
                .lock()
                .ok()
                .and_then(|acks| acks.get(&target.id).map(|(_, value)| *value))
        });
        assert!(acked.is_some(), "the child never acknowledged the write");
        let acked = acked.unwrap();
        assert!(
            (acked - want).abs() <= (target.max - target.min).abs() * 0.01 + 1e-6,
            "the child acknowledged a different value"
        );
        let cached = sb
            .parameters()
            .into_iter()
            .find(|param| param.id == target.id)
            .expect("the parameter is still listed")
            .value;
        assert!(
            (cached - acked).abs() <= 1e-6,
            "the cached value {cached} is not the child's acknowledged {acked}"
        );
    }

    /// Stopping must drop writes queued before the reset, matching the direct
    /// CLAP queue drain. A write made after the reset still lands.
    #[test]
    fn sandbox_reset_drops_queued_parameter_writes() {
        let Ok(id) = std::env::var("CLAP_LIVE_ID") else {
            return;
        };
        let mut sb = Sandbox::spawn(&id, 512).expect("spawn sandbox");
        let target = sb
            .parameters()
            .into_iter()
            .find(|param| param.writable)
            .expect("a writable parameter");
        let before = target.value;
        sb.set_parameter(target.id, target.min + (target.max - target.min) * 0.25)
            .expect("the stale write was queued");
        sb.reset();
        let base = target.min + (target.max - target.min) * 0.75;
        sb.set_parameter(target.id, base)
            .expect("the post-reset write was queued");
        for _ in 0..40 {
            sb.render(64);
            std::thread::sleep(std::time::Duration::from_millis(1));
        }
        let cached = sb
            .parameters()
            .into_iter()
            .find(|param| param.id == target.id)
            .expect("the parameter is still listed")
            .value;
        assert!(
            (cached - base).abs() <= (target.max - target.min).abs() * 0.01 + 1e-6,
            "the reset let a stale write win: {before} -> {cached}, wanted {base}"
        );
    }
}
