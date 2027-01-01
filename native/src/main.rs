//! edo-host — native audio process for the EDO tracker.
//!
//! Owns the audio device and the plugin rack. The tracker UI keeps sequencing
//! and streams per-tick note / pitch / vibrato events here over a local
//! WebSocket, stamped with absolute song frames.

#[cfg(target_os = "macos")]
mod au;
mod arch;
mod capture;
mod clap;
#[cfg(target_os = "macos")]
mod cocoa;
#[cfg(target_os = "macos")]
mod editor;
#[cfg(target_os = "linux")]
mod editor_linux;
#[cfg(windows)]
mod editor_win;
mod engine;
#[cfg(target_os = "macos")]
mod ffi;
mod info;
mod ladspa;
mod midi;
mod paulstretch;
mod plaits;
mod plugin;
mod rt;
mod sandbox;
mod scope;
mod shell;
mod synth;
mod vector;
#[cfg(target_os = "macos")]
mod vst3;
// The Windows host loads VST2 DLLs; on Linux the same Windows host runs under
// Wine. The module is compiled everywhere so its ABI helpers stay tested.
#[cfg_attr(not(windows), allow(dead_code))]
mod vst2;
#[cfg(windows)]
mod wasapi;
#[cfg(target_os = "linux")]
mod pulse;
mod wav;

use engine::{Cmd, Engine, Ev, EvKind, NoteTune, Tuning, MAX_INST, PREROLL_FRAMES};
#[cfg(target_os = "macos")]
use ffi::*;
use plugin::Plugin;
use std::collections::HashMap;
use std::ffi::c_void;
use std::io::ErrorKind;
use std::net::{TcpListener, TcpStream};
use std::path::{Path, PathBuf};
use std::sync::atomic::{AtomicBool, AtomicI64, AtomicU32, AtomicU64, Ordering};
use std::sync::{Arc, Mutex, OnceLock};
use std::time::{Duration, Instant};
use tungstenite::{Message, WebSocket};

/// How much output the scope tap keeps for the socket thread to collect. It has
/// to hold more than one analysis window, or a trailing slice would never be
/// long enough to hand over.
pub const SCOPE_KEEP: usize = 4096;

/// Largest WebSocket message either end will accept. A whole sample bank entry
/// travels as one text frame, and a long WAV import can exceed tungstenite's
/// defaults (16 MiB per frame, 64 MiB per message). Keep a generous local cap
/// so the host receives the same sample bank the app loaded.
pub const MAX_WS_MESSAGE: usize = 1 << 30;

pub fn ws_config() -> tungstenite::protocol::WebSocketConfig {
    tungstenite::protocol::WebSocketConfig {
        max_message_size: Some(MAX_WS_MESSAGE),
        max_frame_size: Some(MAX_WS_MESSAGE),
        ..Default::default()
    }
}

pub struct Shared {
    /// Commands for the engine, in a ring of preallocated slots. The producer
    /// half is behind this lock only because several windows push; the audio
    /// thread takes the consumer half and never locks at all. Full means the
    /// command is counted and dropped, because the UI must not stall the audio
    /// thread by waiting for it either.
    pub cmds: Mutex<rt::Producer<Box<Cmd>>>,
    /// Commands the ring refused because it was full.
    pub cmd_dropped: AtomicU64,
    /// Set while a GUI-side thread is changing a plugin (opening, closing or
    /// resizing an editor). The render callback reads it and, while it is set,
    /// stays out of the plugins and hands back silence instead of waiting.
    pub plugin_gate: AtomicU32,
    /// How many render callbacks are inside plugin code right now. The GUI side
    /// waits for this to reach zero before touching a plugin; the audio side
    /// never waits for anything.
    pub audio_inside: AtomicU32,
    /// Callbacks served silence because the GUI had the plugins claimed.
    pub suspended: AtomicU64,
    /// Worst gap between two render callbacks, in microseconds.
    pub max_gap_us: AtomicU32,
    pub last_cb_us: AtomicU64,
    pub frame: AtomicI64,
    pub playing: AtomicBool,
    pub peaks: [AtomicU32; MAX_INST],
    /// Audio frames rendered so far: proves the callback is still running.
    pub rendered: AtomicU64,
    /// Peak of the final stereo output since the last status message. This is
    /// after the master fader, returns and limiter, so it is the real headroom.
    pub out_peak: AtomicU32,
    /// Newest output for the scope views, interleaved stereo, oldest first.
    /// The callback only ever `try_lock`s it, so a slow reader costs frames of
    /// scope data and never a frame of audio.
    pub scope: Mutex<Vec<f32>>,
    /// How many windows are watching the scopes. The tap runs while at least
    /// one is; each window still receives frames only while it asked for them.
    pub scope_clients: AtomicU32,
    /// Plugin instances the engine holds (instruments and inserts), counted on
    /// the audio thread as it applies commands, so a window can report what is
    /// really loaded rather than what the session asked for.
    pub plugins_loaded: AtomicU32,
    /// Set once the output device opened. Without one the host does not serve
    /// at all, but a window should hear that from the host, not guess.
    pub device_ok: AtomicBool,
}

impl Shared {
    fn new(cmds: rt::Producer<Box<Cmd>>) -> Self {
        Self {
            cmds: Mutex::new(cmds),
            cmd_dropped: AtomicU64::new(0),
            plugin_gate: AtomicU32::new(0),
            audio_inside: AtomicU32::new(0),
            suspended: AtomicU64::new(0),
            max_gap_us: AtomicU32::new(0),
            last_cb_us: AtomicU64::new(0),
            frame: AtomicI64::new(0),
            playing: AtomicBool::new(false),
            peaks: std::array::from_fn(|_| AtomicU32::new(0)),
            rendered: AtomicU64::new(0),
            out_peak: AtomicU32::new(0),
            scope: Mutex::new(Vec::with_capacity(SCOPE_KEEP * 2)),
            scope_clients: AtomicU32::new(0),
            plugins_loaded: AtomicU32::new(0),
            device_ok: AtomicBool::new(false),
        }
    }
    /// Whether any window is watching: the audio side skips the tap otherwise.
    fn scopes_wanted(&self) -> bool {
        self.scope_clients.load(Ordering::Relaxed) > 0
    }

    fn push(&self, cmd: Cmd) {
        let mut q = match self.cmds.lock() {
            Ok(q) => q,
            Err(poisoned) => poisoned.into_inner(),
        };
        if q.push(Box::new(cmd)).is_err() {
            self.cmd_dropped.fetch_add(1, Ordering::Relaxed);
        }
    }

    /// Wait until every command already in the ring has been applied to the
    /// engine. An insert load only queues the new plugin, so a parameter list
    /// read straight after it could otherwise describe the slot's previous
    /// occupant. A stopped device still renders control blocks, and the bound
    /// keeps a wedged callback from holding the socket thread forever.
    fn wait_for_engine(&self) {
        let out = Arc::new(Mutex::new(false));
        self.push(Cmd::Barrier { out: out.clone() });
        let started = Instant::now();
        loop {
            if out.lock().map(|g| *g).unwrap_or(false) {
                return;
            }
            if started.elapsed() > Duration::from_millis(500) {
                println!("[edo-host] warning: engine did not answer a command barrier in time");
                return;
            }
            std::thread::sleep(Duration::from_millis(1));
        }
    }

    /// Take the plugins away from the render callback. This side blocks until
    /// the callback has left any plugin call already in flight (at most one
    /// buffer); the callback itself only ever reads an atomic, so it cannot end
    /// up waiting on us.
    fn hold_plugins(&self) -> AudioHold<'_> {
        self.plugin_gate.store(1, Ordering::SeqCst);
        let started = Instant::now();
        while self.audio_inside.load(Ordering::SeqCst) != 0 {
            if started.elapsed() > Duration::from_millis(250) {
                println!("[edo-host] warning: render callback did not leave the plugins in time");
                break;
            }
            std::thread::sleep(Duration::from_micros(200));
        }
        AudioHold(self)
    }
}

/// The plugins stay off-limits to the render callback until this is dropped.
struct AudioHold<'a>(&'a Shared);

impl Drop for AudioHold<'_> {
    fn drop(&mut self) {
        self.0.plugin_gate.store(0, Ordering::SeqCst);
    }
}

/// A pointer handed to the AppKit thread. Only one thread dereferences it at a
/// time: the socket thread sits inside `on_main` while the block runs, and the
/// render callback is kept out of the plugins by the gate.
struct SendPtr<T>(*mut T);

// Copy for every T, unlike a derive: the pointer is the only field, so copying
// it clones nothing.
impl<T> Clone for SendPtr<T> {
    fn clone(&self) -> Self {
        *self
    }
}
impl<T> Copy for SendPtr<T> {}
unsafe impl<T> Send for SendPtr<T> {}

impl<T> SendPtr<T> {
    fn get(self) -> *mut T {
        self.0
    }
}

fn now_us() -> u64 {
    static START: std::sync::OnceLock<Instant> = std::sync::OnceLock::new();
    START.get_or_init(Instant::now).elapsed().as_micros() as u64
}

/// Debug tap: keeps a copy of what the audio thread actually produced, so a
/// live take can be compared against an offline bounce. Off unless --record.
struct Recorder {
    left: Mutex<Vec<f32>>,
    right: Mutex<Vec<f32>>,
}

impl Recorder {
    fn new() -> Arc<Recorder> {
        Arc::new(Recorder {
            left: Mutex::new(Vec::new()),
            right: Mutex::new(Vec::new()),
        })
    }

    fn push(&self, left: &[f32], right: &[f32]) {
        // Never block the audio thread for this.
        if let Ok(mut dst) = self.left.try_lock() {
            dst.extend_from_slice(left);
        }
        if let Ok(mut dst) = self.right.try_lock() {
            dst.extend_from_slice(right);
        }
    }

    fn save(&self, path: &Path, sr: f64) -> std::io::Result<()> {
        let left = self.left.lock().map(|v| v.clone()).unwrap_or_default();
        let right = self.right.lock().map(|v| v.clone()).unwrap_or_default();
        wav::write_stereo_16(path, sr as u32, &left, &right)
    }
}

struct Host {
    engine: Engine,
    shared: Arc<Shared>,
    recorder: Option<Arc<Recorder>>,
    /// Mono output scratch, allocated once: the render callback has no second
    /// channel to write into on some devices and must not make one.
    scratch: Vec<f32>,
}

/// One block of engine into the buffers the device gave us. The CoreAudio
/// callback and the WASAPI thread both call this, so the gate, the peaks, the
/// recorder and the scope tap cannot drift between platforms.
unsafe fn render_block(host: *mut Host, l: &mut [f32], mut right: Option<&mut [f32]>) {
    let n = l.len();
    let shared = unsafe { &(*host).shared };

    // Scheduling probe: the gap between callbacks is what shows whether
    // anything outside this thread ever held it up.
    let now = now_us();
    let prev = shared.last_cb_us.swap(now, Ordering::Relaxed);
    if prev > 0 {
        let gap = now.saturating_sub(prev) as u32;
        shared.max_gap_us.fetch_max(gap, Ordering::Relaxed);
    }

    // Claim check. Nothing on this path waits on another thread: if a GUI holds
    // the gate we hand back silence and leave the song clock untouched, so the
    // events queued for these frames still land where they were scheduled.
    let mut inside = false;
    let mut render = shared.plugin_gate.load(Ordering::SeqCst) == 0;
    if render {
        shared.audio_inside.fetch_add(1, Ordering::SeqCst);
        inside = true;
        // The GUI may have claimed between that read and the increment.
        render = shared.plugin_gate.load(Ordering::SeqCst) == 0;
    }
    if !render {
        l.fill(0.0);
        if let Some(r) = right.as_deref_mut() {
            r.fill(0.0);
        }
        shared.suspended.fetch_add(1, Ordering::Relaxed);
        if inside {
            shared.audio_inside.fetch_sub(1, Ordering::SeqCst);
        }
        return;
    }

    // Field-level access only: the AppKit thread borrows other fields of `Host`
    // while this callback is held off the plugins.
    let engine = unsafe { &mut (*host).engine };
    engine.drain_ring();

    // A device that hands us one buffer still gets two channels of engine: the
    // second one lands in scratch that was sized when the host was built.
    let scratch = unsafe { &mut (*host).scratch };
    let mixed: &mut [f32] = match right {
        Some(r) => {
            engine.render(l, r);
            r
        }
        None => {
            let frames = n.min(scratch.len());
            engine.render(l, &mut scratch[..frames]);
            &mut scratch[..frames]
        }
    };
    // What the speakers actually get, after returns, the master fader and the
    // limiter. The status message takes this peak and clears it.
    let mut out_peak = 0.0f32;
    for i in 0..n {
        out_peak = out_peak.max(l[i].abs()).max(mixed[i].abs());
    }
    shared.out_peak.fetch_max(out_peak.to_bits(), Ordering::Relaxed);
    if let Some(rec) = unsafe { (*host).recorder.as_ref() } {
        rec.push(l, mixed);
    }
    // Scope tap: the same samples the speakers get. Skipping a block when the
    // reader holds the lock just leaves a small hole in the trace.
    if shared.scopes_wanted() {
        if let Ok(mut buf) = shared.scope.try_lock() {
            let keep = SCOPE_KEEP * 2;
            if buf.len() + n * 2 > keep {
                let drop = (buf.len() + n * 2 - keep).min(buf.len());
                buf.drain(..drop);
            }
            for i in 0..n {
                buf.push(l[i]);
                buf.push(mixed[i]);
            }
        }
    }
    shared.rendered.fetch_add(n as u64, Ordering::Relaxed);
    engine.publish(shared);
    if inside {
        shared.audio_inside.fetch_sub(1, Ordering::SeqCst);
    }
}

/// CoreAudio's callback: parse the buffer list, then run the shared block.
#[cfg(target_os = "macos")]
extern "C" fn render_cb(
    ref_con: *mut c_void,
    _action_flags: *mut u32,
    _time_stamp: *const AudioTimeStamp,
    _bus: u32,
    frames: u32,
    io_data: *mut AudioBufferList2,
) -> OSStatus {
    if ref_con.is_null() || io_data.is_null() {
        return 0;
    }
    let n = frames as usize;
    let abl = unsafe { &mut *io_data };
    if abl.mNumberBuffers == 0 {
        return 0;
    }
    let l_ptr = abl.mBuffers[0].mData as *mut f32;
    if l_ptr.is_null() {
        return 0;
    }
    let l = unsafe { std::slice::from_raw_parts_mut(l_ptr, n) };
    let r_ptr = abl
        .mBuffers
        .get(1)
        .map(|b| b.mData as *mut f32)
        .unwrap_or(std::ptr::null_mut());
    let right = if r_ptr.is_null() || r_ptr == l_ptr {
        None
    } else {
        Some(unsafe { std::slice::from_raw_parts_mut(r_ptr, n) })
    };
    unsafe { render_block(ref_con as *mut Host, l, right) };
    0
}

#[cfg(target_os = "macos")]
fn start_output(host: *mut Host, sr: f64) -> Result<AudioUnit, String> {
    let desc = AudioComponentDescription {
        componentType: K_AUDIO_UNIT_TYPE_OUTPUT,
        componentSubType: K_AUDIO_UNIT_SUBTYPE_DEFAULT_OUTPUT,
        componentManufacturer: K_AUDIO_UNIT_MANUFACTURER_APPLE,
        componentFlags: 0,
        componentFlagsMask: 0,
    };
    let comp = unsafe { AudioComponentFindNext(std::ptr::null_mut(), &desc) };
    if comp.is_null() {
        return Err("default output AudioUnit not found".into());
    }
    let mut unit: AudioUnit = std::ptr::null_mut();
    let st = unsafe { AudioComponentInstanceNew(comp, &mut unit) };
    if st != 0 || unit.is_null() {
        return Err(format!("AudioComponentInstanceNew({st})"));
    }

    let asbd = AudioStreamBasicDescription::float_stereo(sr);
    let st = unsafe {
        AudioUnitSetProperty(
            unit,
            K_AUDIO_UNIT_PROPERTY_STREAM_FORMAT,
            K_AUDIO_UNIT_SCOPE_INPUT,
            0,
            &asbd as *const _ as *const c_void,
            std::mem::size_of::<AudioStreamBasicDescription>() as u32,
        )
    };
    if st != 0 {
        unsafe { AudioComponentInstanceDispose(unit) };
        return Err(format!("output stream format rejected ({st})"));
    }

    let cb = AURenderCallbackStruct {
        inputProc: Some(render_cb),
        inputProcRefCon: host as *mut c_void,
    };
    let st = unsafe {
        AudioUnitSetProperty(
            unit,
            K_AUDIO_UNIT_PROPERTY_SET_RENDER_CALLBACK,
            K_AUDIO_UNIT_SCOPE_INPUT,
            0,
            &cb as *const _ as *const c_void,
            std::mem::size_of::<AURenderCallbackStruct>() as u32,
        )
    };
    if st != 0 {
        unsafe { AudioComponentInstanceDispose(unit) };
        return Err(format!("render callback rejected ({st})"));
    }

    let max_frames: u32 = 4096;
    unsafe {
        AudioUnitSetProperty(
            unit,
            K_AUDIO_UNIT_PROPERTY_MAXIMUM_FRAMES_PER_SLICE,
            K_AUDIO_UNIT_SCOPE_GLOBAL,
            0,
            &max_frames as *const _ as *const c_void,
            4,
        );
    }

    let st = unsafe { AudioUnitInitialize(unit) };
    if st != 0 {
        unsafe { AudioComponentInstanceDispose(unit) };
        return Err(format!("AudioUnitInitialize({st})"));
    }
    let st = unsafe { AudioOutputUnitStart(unit) };
    if st != 0 {
        unsafe { AudioComponentInstanceDispose(unit) };
        return Err(format!("AudioOutputUnitStart({st})"));
    }
    Ok(unit)
}

fn scan_all() -> Vec<info::PluginInfo> {
    let mut list = clap::scan();
    #[cfg(target_os = "macos")]
    {
        // Audio Units are the native format on macOS; CLAP comes after them.
        let mut au_list = au::scan();
        au_list.extend(list);
        list = au_list;
        // VST3 keeps its own DTO: its scanner runs in a child process and parses
        // the probe output back as JSON.
        for v in vst3::scan() {
            list.push(info::PluginInfo {
                id: v.id,
                name: v.name,
                format: v.format,
                vendor: v.vendor,
                effect: v.effect,
                editor_unsafe: v.editor_unsafe,
            });
        }
    }
    #[cfg(windows)]
    list.extend(vst2::scan());
    list.extend(ladspa::scan());
    list.sort_by(|a, b| a.name.to_lowercase().cmp(&b.name.to_lowercase()));
    list
}

/// WASAPI output on Windows: the same shared render block, on the thread that
/// owns the device.
#[cfg(windows)]
fn start_output(host: *mut Host, sr: f64) -> Result<wasapi::Stream, String> {
    fn callback(ctx: *mut c_void, l: &mut [f32], r: &mut [f32]) {
        unsafe { render_block(ctx as *mut Host, l, Some(r)) }
    }
    wasapi::start(sr as u32, callback, host as *mut c_void)
}

/// PulseAudio output on Linux. PipeWire's `pipewire-pulse` serves the same
/// protocol, so this one path covers both sound servers a Linux desktop uses.
#[cfg(target_os = "linux")]
fn start_output(host: *mut Host, sr: f64) -> Result<pulse::Stream, String> {
    fn callback(ctx: *mut c_void, l: &mut [f32], r: &mut [f32]) {
        unsafe { render_block(ctx as *mut Host, l, Some(r)) }
    }
    pulse::start(sr as u32, callback, host as *mut c_void)
}

/// Instantiate one plugin for real. The probe child runs this same code, so a
/// plugin that dies here takes a throwaway process with it, not the audio host.
fn instantiate_plugin(id: &str, sr: f64, max_block: usize) -> Result<(Plugin, String), String> {
    #[cfg(windows)]
    if id.starts_with("vst2:") {
        let p = vst2::Vst2Instance::load(id, sr, max_block)?;
        let name = p.name.clone();
        return Ok((Plugin::Vst2(Box::new(p)), name));
    }
    #[cfg(target_os = "macos")]
    if id.starts_with("vst3:") {
        let p = vst3::Vst3Instance::load(id, sr, max_block)?;
        let name = p.name.clone();
        return Ok((Plugin::Vst3(Box::new(p)), name));
    }
    if id.starts_with("ladspa:") {
        let p = ladspa::LadspaInstance::load(id, sr, max_block)?;
        let name = p.name.clone();
        return Ok((Plugin::Ladspa(Box::new(p)), name));
    }
    if id.starts_with("clap:") {
        if sandbox::wanted() {
            match sandbox::Sandbox::spawn(id, max_block) {
                Ok(child) => {
                    let name = child.name.clone();
                    return Ok((Plugin::Sandbox(Box::new(child)), name));
                }
                // A child that cannot start is not a reason to refuse the
                // plugin: fall back to hosting it here, and say so.
                Err(e) => eprintln!("[sandbox] {id}: {e} — hosting in process"),
            }
        }
        let p = clap::ClapInstance::load(id, sr, max_block)?;
        let name = p.name.clone();
        return Ok((Plugin::Clap(Box::new(p)), name));
    }
    #[cfg(target_os = "macos")]
    {
        let p = au::AuInstance::load(id, sr, max_block)?;
        let name = p.name.clone();
        Ok((Plugin::Au(Box::new(p)), name))
    }
    #[cfg(not(target_os = "macos"))]
    {
        Err(format!("{id}: this plugin format is not hosted on this platform"))
    }
}

/// The exit code the probe child uses for a plugin that declined to load: a
/// refusal is not a crash, and the real load gets to report it in its own words.
const PROBE_REFUSED: i32 = 2;

/// What the probe puts in the error, so an insert reply can flag the plugin.
const PROBE_CRASH: &str = "crashed when instantiated in a probe";

/// Load-probe verdicts by plugin id, kept for the life of the host: `Some(how)`
/// means the child died on it, so this host never asks it to load again. One
/// probe per id, not one per load, so a refused plugin costs nothing after the
/// first ask.
static PROBED: OnceLock<Mutex<HashMap<String, Option<String>>>> = OnceLock::new();

/// Load a plugin, but only after a child process has instantiated it and lived:
/// the guard CLAP and VST3 scanning already give their bundles, now at the
/// moment of loading and for every format. A plugin that would take the host
/// down is refused while the transport is still running, and the host that says
/// so keeps serving. `EDO_NO_PROBE` skips the check for one run.
fn load_plugin(id: &str, sr: f64, max_block: usize) -> Result<(Plugin, String), String> {
    // A sandboxed plugin loads in its own child, so that child is the probe:
    // spawning one more process to ask would only repeat the same load.
    if sandbox::wanted() && id.starts_with("clap:") {
        return instantiate_plugin(id, sr, max_block);
    }
    if let Some(how) = probe_verdict(id, sr, max_block) {
        return Err(format!("{id} {PROBE_CRASH} ({how}) — left unloaded"));
    }
    instantiate_plugin(id, sr, max_block)
}

fn probe_verdict(id: &str, sr: f64, max_block: usize) -> Option<String> {
    if std::env::var_os("EDO_NO_PROBE").is_some() {
        return None;
    }
    let seen = PROBED.get_or_init(|| Mutex::new(HashMap::new()));
    if let Some(known) = seen.lock().ok().and_then(|m| m.get(id).cloned()) {
        return known;
    }
    let verdict = run_probe(id, sr, max_block);
    if let Ok(mut map) = seen.lock() {
        map.insert(id.to_string(), verdict.clone());
    }
    verdict
}

/// Ask a child process to instantiate one plugin and quit.
fn run_probe(id: &str, sr: f64, max_block: usize) -> Option<String> {
    let exe = match std::env::current_exe() {
        Ok(exe) => exe,
        Err(e) => {
            eprintln!("[edo-host] plugin probe skipped: {e}");
            return None;
        }
    };
    let out = std::process::Command::new(exe)
        .arg("--plugin-probe")
        .arg(id)
        .arg(sr.to_string())
        .arg(max_block.to_string())
        .output();
    match out {
        Ok(o) => match probe_outcome(o.status) {
            Some(how) => {
                eprintln!("[edo-host] probe: '{id}' {PROBE_CRASH} ({how})");
                Some(how)
            }
            None => None,
        },
        // No child could be run at all. Say so and let the plugin load: a probe
        // that cannot run must not take plugins away from the user.
        Err(e) => {
            eprintln!("[edo-host] plugin probe skipped for '{id}': {e}");
            None
        }
    }
}

/// Read a finished probe child. `None` when it loaded and released the plugin,
/// or refused it cleanly; `Some(how)` when the child died instantiating it.
fn probe_outcome(status: std::process::ExitStatus) -> Option<String> {
    if status.success() || status.code() == Some(PROBE_REFUSED) {
        return None;
    }
    Some(match status.code() {
        Some(code) => format!("exit status {code}"),
        None => format!("{status}"),
    })
}

/* -------------------------------------------------------------- base64 */
// Plugin state travels inside the song JSON, so the bytes go over the wire as
// base64 rather than as an array of numbers.

const B64_ALPHABET: &[u8; 64] = b"ABCDEFGHIJKLMNOPQRSTUVWXYZabcdefghijklmnopqrstuvwxyz0123456789+/";

fn b64_encode(data: &[u8]) -> String {
    let mut out = String::with_capacity(data.len().div_ceil(3) * 4);
    for chunk in data.chunks(3) {
        let b0 = chunk[0] as u32;
        let b1 = *chunk.get(1).unwrap_or(&0) as u32;
        let b2 = *chunk.get(2).unwrap_or(&0) as u32;
        let n = (b0 << 16) | (b1 << 8) | b2;
        out.push(B64_ALPHABET[(n >> 18) as usize & 63] as char);
        out.push(B64_ALPHABET[(n >> 12) as usize & 63] as char);
        out.push(if chunk.len() > 1 {
            B64_ALPHABET[(n >> 6) as usize & 63] as char
        } else {
            '='
        });
        out.push(if chunk.len() > 2 {
            B64_ALPHABET[n as usize & 63] as char
        } else {
            '='
        });
    }
    out
}

fn b64_decode(text: &str) -> Vec<u8> {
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
            _ => continue,
        } as u32;
        acc = (acc << 6) | v;
        bits += 6;
        if bits >= 8 {
            bits -= 8;
            out.push((acc >> bits) as u8);
        }
    }
    out
}

fn jf(v: &serde_json::Value, k: &str) -> f32 {
    v.get(k).and_then(|x| x.as_f64()).unwrap_or(0.0) as f32
}
fn ji(v: &serde_json::Value, k: &str) -> i64 {
    v.get(k).and_then(|x| x.as_i64()).unwrap_or(0)
}
fn ju(v: &serde_json::Value, k: &str) -> usize {
    v.get(k).and_then(|x| x.as_u64()).unwrap_or(0) as usize
}

/// The insert chain on a note: `{stages: [{t, fc, res, mod, ph, rate, gain}],
/// gate: {rate, depth, steps}}`, the same stages the worklet runs, in order. An
/// instrument whose chain has nothing enabled sends nothing, so the host's synth
/// stays unfiltered.
fn parse_filter(v: &serde_json::Value) -> Option<crate::synth::FilterChain> {
    use crate::synth::{FilterChain, FilterStage, GateSpec, StageEnv, StageGate};
    if !v.is_object() {
        return None;
    }
    let mut stages = Vec::new();
    for s in v
        .get("stages")
        .and_then(|x| x.as_array())
        .into_iter()
        .flatten()
    {
        if !s.is_object() {
            continue;
        }
        stages.push(FilterStage {
            kind: s.get("t").and_then(|x| x.as_u64()).unwrap_or(0).min(8) as u8,
            cutoff: jf(s, "fc").clamp(20.0, 20000.0),
            res: jf(s, "res").clamp(0.0, 0.97),
            // Signed: the sweep can push the corner down as far as up.
            lfo: jf(s, "mod").clamp(-1.0, 1.0),
            rate: jf(s, "rate").clamp(0.0, 40.0),
            phase: jf(s, "ph").clamp(0.0, 1.0),
            gain: {
                let g = jf(s, "gain");
                if g > 0.0 {
                    g.min(8.0)
                } else {
                    1.0
                }
            },
            drive: jf(s, "drive").clamp(0.0, 1.0),
            // Absent is fully wet: an older chain has no mix and is a filter,
            // not a parallel one.
            mix: if s.get("mix").is_some() {
                jf(s, "mix").clamp(0.0, 1.0)
            } else {
                1.0
            },
            wave: s.get("wave").and_then(|x| x.as_u64()).unwrap_or(0).min(8) as u8,
            bypass: s.get("bypass").and_then(|x| x.as_bool()).unwrap_or(false),
            track: jf(s, "track").clamp(0.0, 2.0),
            // The corner's own envelope: absent means a static corner.
            env: s.get("env").filter(|e| e.is_object()).map(|e| StageEnv {
                a: jf(e, "a").clamp(0.0, 2.0),
                d: jf(e, "d").clamp(0.0, 4.0),
                s: jf(e, "s").clamp(0.0, 1.0),
                r: jf(e, "r").clamp(0.0, 4.0),
                amt: jf(e, "amt").clamp(-1.0, 1.0),
            }),
            gate: s.get("gate").filter(|g| g.is_object()).map(|g| StageGate {
                steps: g.get("steps").and_then(|x| x.as_u64()).unwrap_or(0) as u16,
                depth: jf(g, "depth").clamp(0.0, 1.0),
                rate: jf(g, "rate").clamp(0.0, 40.0),
                swing: jf(g, "swing").clamp(0.0, 0.6),
                shift: g
                    .get("shift")
                    .and_then(|x| x.as_i64())
                    .unwrap_or(0)
                    .clamp(-32, 32) as i32,
                // Absent is the whole sixteen steps, like a pattern saved
                // before bands had their own length.
                len: g
                    .get("len")
                    .and_then(|x| x.as_u64())
                    .unwrap_or(16)
                    .clamp(1, 16) as u8,
                a: jf(g, "a").clamp(0.0, 2.0),
                d: jf(g, "d").clamp(0.0, 4.0),
                r: jf(g, "r").clamp(0.0, 4.0),
            }),
            group: s.get("group").and_then(|x| x.as_u64()).unwrap_or(0).min(255) as u8,
            pan: jf(s, "pan").clamp(-1.0, 1.0),
            phaser: jf(s, "phaser").clamp(0.0, 1.0),
            phaser_rate: jf(s, "phaserRate").clamp(0.0, 12.0),
            phaser_fb: jf(s, "phaserFb").clamp(0.0, 0.95),
            send: jf(s, "send").clamp(0.0, 1.0),
            bank_lead: s.get("bankLead").and_then(|x| x.as_bool()).unwrap_or(false),
            out_dry: jf(s, "outDry").clamp(0.0, 1.0),
            out_dry_pan: jf(s, "outDryPan").clamp(-1.0, 1.0),
            out_dry_duck: jf(s, "outDryDuck").clamp(0.0, 1.0),
            out_master: if s.get("outMaster").is_some() {
                jf(s, "outMaster").clamp(0.0, 1.0)
            } else {
                1.0
            },
            out_delay_time: jf(s, "outDelayTime").clamp(0.0, 2.0),
            out_delay_feedback: jf(s, "outDelayFeedback").clamp(0.0, 0.95),
            out_delay_pan: jf(s, "outDelayPan").clamp(-1.0, 1.0),
        });
    }
    let gate = v.get("gate").filter(|g| g.is_object()).map(|g| GateSpec {
        rate: jf(g, "rate").clamp(0.0, 40.0),
        depth: jf(g, "depth").clamp(0.0, 1.0),
        steps: g.get("steps").and_then(|x| x.as_u64()).unwrap_or(0) as u16,
        smooth: jf(g, "smooth").clamp(0.0, 1.0),
        swing: jf(g, "swing").clamp(0.0, 0.6),
    });
    // The chain's sidechain: which key it follows and how hard it pulls. Absent
    // is a chain with no duck, which is every chain saved before this one.
    let duck = v.get("duck").filter(|d| d.is_object()).map(|d| {
        crate::synth::DuckSpec {
            // Signed: -1 is none, and the table runs on past the channels.
            key: d
                .get("key")
                .and_then(|x| x.as_i64())
                .unwrap_or(-1)
                .clamp(-1, 31) as i32,
            threshold: jf(d, "threshold").clamp(0.0, 1.0),
            depth: jf(d, "depth").clamp(0.0, 1.0),
            attack: jf(d, "attack").clamp(0.0002, 2.0),
            release: jf(d, "release").clamp(0.002, 8.0),
        }
    });
    let chain = FilterChain { stages, gate, duck };
    (!chain.is_empty()).then_some(chain)
}

/// One stage of a chain, for a place that holds a single filter — a return bus —
/// rather than a whole insert chain. Parsed by the same code, so a return's
/// filter and a device in an insert chain are the same numbers.
/// Route node number for one audio graph name: `inst:N`, `return:N`, or
/// `master`. Nodes run forward only: instruments, then returns, then master.
fn parse_route_node(name: &str) -> Option<usize> {
    if name == "master" {
        return Some(engine::MAX_INST + crate::synth::MAX_RETURN);
    }
    if let Some(rest) = name.strip_prefix("inst:") {
        let i: usize = rest.parse().ok()?;
        return (i < engine::MAX_INST).then_some(i);
    }
    if let Some(rest) = name.strip_prefix("return:") {
        let r: usize = rest.parse().ok()?;
        return (r < crate::synth::MAX_RETURN).then_some(engine::MAX_INST + r);
    }
    None
}

/// Parse the `edges` of a `routes` message. Backward edges, self edges and
/// unknown nodes are dropped rather than failing the whole graph.
fn parse_routes(v: &serde_json::Value) -> Vec<engine::AudioRoute> {
    let mut out = Vec::new();
    let Some(list) = v.get("edges").and_then(|x| x.as_array()) else {
        return out;
    };
    let master = engine::MAX_INST + crate::synth::MAX_RETURN;
    for edge in list.iter().take(128) {
        let Some(from) = edge.get("from").and_then(|x| x.as_str()).and_then(parse_route_node) else {
            continue;
        };
        let Some(to) = edge.get("to").and_then(|x| x.as_str()).and_then(parse_route_node) else {
            continue;
        };
        if from >= master || to <= from {
            continue;
        }
        // A return feeds a later return or the master, never an instrument.
        if from >= engine::MAX_INST && to < engine::MAX_INST {
            continue;
        }
        out.push(engine::AudioRoute {
            from,
            to,
            gain: jf(edge, "gain").clamp(0.0, 2.0),
        });
    }
    out
}

fn parse_stage(v: &serde_json::Value) -> Option<crate::synth::FilterStage> {
    let wrapped = serde_json::json!({ "stages": [v] });
    parse_filter(&wrapped)?.stages.into_iter().next()
}

/// The Sound card's envelope and voice filter: `{a, d, s, r, cutoff, res}`. No
/// object means the panel said nothing, and the slot keeps the settings it has.
fn parse_amp(v: &serde_json::Value) -> Option<crate::synth::AmpSpec> {
    if !v.is_object() {
        return None;
    }
    Some(crate::synth::AmpSpec {
        a: jf(v, "a").clamp(0.0005, 4.0),
        d: jf(v, "d").clamp(0.001, 8.0),
        s: jf(v, "s").clamp(0.0, 1.0),
        r: jf(v, "r").clamp(0.001, 8.0),
        cutoff: jf(v, "cutoff").clamp(20.0, 20_000.0),
        res: jf(v, "res").clamp(0.0, 0.95),
    })
}

/// The sample a note plays: `{id, ratio, loop, loopStart, loopEnd}`, the same
/// payload the browser engine builds, so both engines read a zone identically.
/// The oscillator an instrument's notes play: Plaits engine plus its three
/// macros. Absent means "keep what the slot already has", so a chain push that
/// carries no voice leaves the sound alone.
fn parse_model(v: &serde_json::Value) -> Option<crate::plaits::InstModel> {
    Some(
        crate::plaits::InstModel {
            engine: v
                .get("engine")
                .and_then(|x| x.as_u64())
                .unwrap_or(8)
                .min(23) as u8,
            harmonics: jf(v, "harmonics"),
            timbre: jf(v, "timbre"),
            morph: jf(v, "morph"),
            // Absent on older songs: main output, and the port's own gate settings.
            aux: jf(v, "aux"),
            decay: if v.get("decay").is_some() {
                jf(v, "decay")
            } else {
                0.5
            },
            colour: if v.get("colour").is_some() {
                jf(v, "colour")
            } else {
                0.5
            },
        }
        .clamped(),
    )
}

/// A Sternmull vector source: `{shape, params}`. Absent or null means the slot
/// plays its Plaits voice; a shape the build does not know is clamped to the
/// first port rather than making the host reject the whole chain.
fn parse_vector(v: &serde_json::Value) -> Option<crate::vector::VectorModel> {
    if !v.is_object() {
        return None;
    }
    let shape = v.get("shape").and_then(|x| x.as_u64()).unwrap_or(0) as u8;
    let mut params = crate::vector::VectorModel::default_params(shape);
    if let Some(values) = v.get("params").and_then(|x| x.as_array()) {
        for (i, value) in values.iter().take(crate::vector::PARAMS).enumerate() {
            if let Some(n) = value.as_f64() {
                params[i] = n as f32;
            }
        }
    }
    Some(crate::vector::VectorModel { shape, params }.clamped())
}

fn parse_sample_spec(v: &serde_json::Value) -> Option<crate::synth::SampleSpec> {
    if !v.is_object() {
        return None;
    }
    let id = v.get("id").and_then(|x| x.as_str()).unwrap_or("");
    if id.is_empty() {
        return None;
    }
    Some(crate::synth::SampleSpec {
        id: id.to_string(),
        // The engine sends the ratio it derived from the tuning; 1.0 means "at
        // the recorded pitch" if a caller ever leaves it out.
        ratio: {
            let r = jf(v, "ratio");
            if r > 0.0 {
                r
            } else {
                1.0
            }
        },
        win: parse_window(v),
        // The zone's trim, linear. 1 is unity for a payload that omits it.
        gain: {
            let g = jf(v, "gain");
            if g > 0.0 {
                g
            } else {
                1.0
            }
        },
        ps: v.get("ps").and_then(parse_paulstretch),
        ps_tag: v
            .get("psKey")
            .and_then(|x| x.as_str())
            .unwrap_or("")
            .to_string(),
    })
}

/// A free envelope: `{enabled, smooth, cosine, points: [[x, y], ...]}`.
fn parse_free_curve(v: &serde_json::Value) -> crate::paulstretch::FreeCurve {
    let mut curve = crate::paulstretch::FreeCurve::default();
    if !v.is_object() {
        return curve;
    }
    curve.enabled = v.get("enabled").and_then(|x| x.as_bool()).unwrap_or(false);
    curve.smooth = jf(v, "smooth").clamp(0.0, 1.0);
    curve.cosine = v.get("cosine").and_then(|x| x.as_bool()).unwrap_or(false);
    if let Some(points) = v.get("points").and_then(|x| x.as_array()) {
        let out: Vec<(f32, f32)> = points
            .iter()
            .filter_map(|p| {
                let a = p.as_array()?;
                if a.len() < 2 {
                    return None;
                }
                let x = a[0].as_f64()? as f32;
                let y = a[1].as_f64()? as f32;
                if x.is_finite() && y.is_finite() {
                    Some((x.clamp(0.0, 1.0), y.clamp(0.0, 1.0)))
                } else {
                    None
                }
            })
            .collect();
        if !out.is_empty() {
            curve.points = out;
        }
    }
    curve
}

/// PaulStretch settings on a sample payload. Every field is optional; a
/// missing one takes the default the PaulStretch GUI starts with.
fn parse_paulstretch(v: &serde_json::Value) -> Option<crate::paulstretch::PaulStretchSpec> {
    if !v.is_object() {
        return None;
    }
    let mut spec = crate::paulstretch::PaulStretchSpec::default();
    let jb = |key: &str| v.get(key).and_then(|x| x.as_bool()).unwrap_or(false);
    if let Some(s) = v.get("stretch").and_then(|x| x.as_f64()) {
        if s.is_finite() {
            spec.stretch = s.clamp(0.01, 1e18);
        }
    }
    spec.mode = ju(v, "mode").min(2) as u8;
    let ws = ju(v, "windowSize");
    if ws > 0 {
        spec.window_size = ws.clamp(8, 32768) as u32;
    }
    spec.window = ju(v, "window").min(4) as u8;
    spec.onset = jf(v, "onset").clamp(0.0, 0.999);
    spec.freeze = jb("freeze");
    spec.pitch_on = jb("pitchOn");
    spec.pitch_cents = jf(v, "pitchCents").clamp(-7200.0, 7200.0);
    spec.octave_on = jb("octaveOn");
    if let Some(o) = v.get("octave").and_then(|x| x.as_array()) {
        for (i, slot) in spec.octave.iter_mut().enumerate() {
            if let Some(n) = o.get(i).and_then(|x| x.as_f64()) {
                *slot = (n as f32).clamp(-4.0, 4.0);
            }
        }
    }
    spec.freq_shift_on = jb("freqShiftOn");
    spec.freq_shift = jf(v, "freqShift").clamp(-24000.0, 24000.0);
    spec.harmonics_on = jb("harmonicsOn");
    if let Some(h) = v.get("harmonics") {
        spec.harmonics.freq = jf(h, "freq").clamp(10.0, 12000.0);
        spec.harmonics.bandwidth = jf(h, "bandwidth").clamp(0.0, 4800.0);
        spec.harmonics.count = ju(h, "count").clamp(1, 100) as u32;
        spec.harmonics.gauss = h.get("gauss").and_then(|x| x.as_bool()).unwrap_or(false);
    }
    spec.tonal_on = jb("tonalOn");
    if let Some(t) = v.get("tonal") {
        spec.tonal.preserve = jf(t, "preserve").clamp(-2.0, 2.0);
        spec.tonal.bandwidth = jf(t, "bandwidth").clamp(0.0, 2.0);
    }
    spec.spread_on = jb("spreadOn");
    spec.spread = jf(v, "spread").clamp(0.0, 2.0);
    spec.filter_on = jb("filterOn");
    if let Some(f) = v.get("filter") {
        spec.filter.low = jf(f, "low").clamp(0.0, 24000.0);
        spec.filter.high = jf(f, "high").clamp(0.0, 24000.0);
        spec.filter.hdamp = jf(f, "hdamp").clamp(0.0, 2.0);
        spec.filter.stop = f.get("stop").and_then(|x| x.as_bool()).unwrap_or(false);
    }
    spec.comp_on = jb("compOn");
    spec.comp_power = jf(v, "compPower").clamp(-4.0, 4.0);
    if let Some(c) = v.get("freeFilter") {
        spec.free_filter = parse_free_curve(c);
    }
    if let Some(c) = v.get("stretchCurve") {
        spec.stretch_curve = parse_free_curve(c);
    }
    spec.binaural_on = jb("binauralOn");
    spec.binaural_mode = ju(v, "binauralMode").min(2) as u8;
    spec.binaural_mono = jf(v, "binauralMono").clamp(0.0, 1.0);
    spec.binaural_hz = jf(v, "binauralHz").clamp(0.0, 2000.0);
    if let Some(c) = v.get("binauralCurve") {
        spec.binaural_curve = parse_free_curve(c);
    }
    Some(spec)
}

/// A sample window: `{start, end, loop, loopStart, loopEnd}`, every position a
/// fraction of the buffer. The same shape a note's sample carries and a live
/// window move sends, so a lane, a command and a note all mean one thing.
fn parse_window(v: &serde_json::Value) -> crate::synth::SampleWindow {
    crate::synth::SampleWindow {
        start: jf(v, "start"),
        // An old payload with no window meant the whole file. An explicit
        // zero edge is real: `700` closes the window at its start.
        end: if v.get("end").is_some() { jf(v, "end") } else { 1.0 },
        loop_on: v.get("loop").and_then(|x| x.as_bool()).unwrap_or(false),
        loop_start: jf(v, "loopStart"),
        loop_end: if v.get("loopEnd").is_some() { jf(v, "loopEnd") } else { 1.0 },
    }
    .clamped()
}

/// A sample scan: `{wave, rate, depth, dest}`. No object means the instrument has
/// no LFO, which is a still window.
fn parse_lfo(v: &serde_json::Value) -> Option<crate::synth::SmpLfo> {
    if !v.is_object() {
        return None;
    }
    Some(crate::synth::SmpLfo {
        wave: v.get("wave").and_then(|x| x.as_u64()).unwrap_or(0).min(8) as u8,
        rate: jf(v, "rate").clamp(0.01, 40.0),
        depth: jf(v, "depth").clamp(0.0, 1.0),
        dest: v.get("dest").and_then(|x| x.as_u64()).unwrap_or(0).min(4) as u8,
    })
}

/// A whole sample from the song bank: `{id, rate, ch, d}` where `d` is base64 of
/// interleaved 32-bit little-endian floats. Frames are decoded once here, on the
/// control thread, and shared by every note afterwards.
fn parse_sample(v: &serde_json::Value) -> Option<(String, crate::synth::SampleBuf)> {
    let id = v.get("id").and_then(|x| x.as_str())?.to_string();
    let rate = jf(v, "rate");
    let ch = ju(v, "ch").clamp(1, 2);
    let bytes = b64_decode(v.get("d").and_then(|x| x.as_str()).unwrap_or(""));
    let frames = bytes.len() / (4 * ch);
    if frames == 0 {
        return None;
    }
    let mut pcm = Vec::with_capacity(frames * ch);
    for i in 0..frames * ch {
        let b = &bytes[i * 4..i * 4 + 4];
        pcm.push(f32::from_le_bytes([b[0], b[1], b[2], b[3]]));
    }
    Some((
        id,
        crate::synth::SampleBuf {
            rate: if rate > 0.0 { rate } else { 48000.0 },
            ch,
            pcm,
        },
    ))
}

/// The song's tuning from a `tuning` message. Missing or bad numbers fall back
/// to the 12-EDO defaults, and non-finite steps are skipped.
fn parse_tuning(v: &serde_json::Value) -> Option<Tuning> {
    let root_hz = v
        .get("rootHz")
        .and_then(|x| x.as_f64())
        .filter(|x| x.is_finite() && *x > 0.0)?;
    let period_cents = v
        .get("periodCents")
        .and_then(|x| x.as_f64())
        .filter(|x| x.is_finite() && *x > 0.0)
        .unwrap_or(1200.0);
    let divisions = v
        .get("divisions")
        .and_then(|x| x.as_f64())
        .filter(|x| x.is_finite() && *x > 0.0)
        .unwrap_or(12.0);
    let steps = v
        .get("steps")
        .and_then(|x| x.as_array())
        .map(|a| {
            a.iter()
                .filter_map(|x| x.as_f64())
                .filter(|x| x.is_finite())
                .collect::<Vec<_>>()
        })
        .filter(|s| !s.is_empty());
    Some(Tuning {
        root_hz,
        period_cents,
        divisions,
        steps,
    })
}

/// Turn one protocol message into engine work. Shared by realtime and offline
/// modes so both exercise exactly the same code path.
fn run_message(
    v: &serde_json::Value,
    sr: f64,
    max_block: usize,
    emit: &mut dyn FnMut(Cmd),
    log: &mut dyn FnMut(String),
) {
    let t = v.get("t").and_then(|x| x.as_str()).unwrap_or("");
    match t {
        "assign" => {
            let inst = ju(v, "inst");
            let id = v.get("plugin").and_then(|x| x.as_str()).unwrap_or("");
            let gain = jf(v, "gain");
            let pan = jf(v, "pan");
            if id.is_empty() {
                emit(Cmd::SetPlugin {
                    inst,
                    plugin: None,
                    name: "Internal synth".into(),
                });
            } else {
                match load_plugin(id, sr, max_block) {
                    Ok((mut plug, name)) => {
                        // Offline scripts can carry the saved preset, as the
                        // WebSocket bounce request does.
                        let state = v.get("state").and_then(|x| x.as_str()).unwrap_or("");
                        if !state.is_empty() {
                            plug.load_state(&b64_decode(state));
                        }
                        let where_ = if plug.sandboxed() {
                            format!(
                                " — sandboxed, {} ms latency",
                                plug.latency() * 1000 / 48_000
                            )
                        } else {
                            String::new()
                        };
                        log(format!("loaded '{name}' into instrument {inst}{where_}"));
                        emit(Cmd::SetPlugin {
                            inst,
                            plugin: Some(plug),
                            name,
                        });
                    }
                    Err(e) => log(format!("load failed: {e}")),
                }
            }
            emit(Cmd::Mix {
                inst,
                gain: if gain > 0.0 { gain } else { 0.85 },
                pan: if v.get("pan").is_some() { pan } else { 0.5 },
            });
        }
        // A hosted effect insert loaded from an offline script. The live host
        // loads inserts over the WebSocket (`fxins`); scripts use the same
        // install path so a bounce carries the saved chain.
        "fxins" => {
            let inst = ju(v, "inst");
            let slot = ju(v, "slot").min(crate::engine::MAX_INSERTS - 1);
            let id = v.get("plugin").and_then(|x| x.as_str()).unwrap_or("");
            if id.is_empty() {
                emit(Cmd::InsertPlugin {
                    inst,
                    slot,
                    plugin: None,
                    name: String::new(),
                });
            } else {
                match load_plugin(id, sr, max_block) {
                    Ok((mut plug, name)) => {
                        let state = v.get("state").and_then(|x| x.as_str()).unwrap_or("");
                        if !state.is_empty() {
                            plug.load_state(&b64_decode(state));
                        }
                        log(format!(
                            "loaded insert '{name}' into instrument {inst} slot {slot}"
                        ));
                        emit(Cmd::InsertPlugin {
                            inst,
                            slot,
                            plugin: Some(plug),
                            name,
                        });
                    }
                    Err(e) => log(format!("insert load failed: {e}")),
                }
            }
        }
        "fxbypass" => {
            let inst = ju(v, "inst");
            let slot = ju(v, "slot").min(crate::engine::MAX_INSERTS - 1);
            let on = v.get("on").and_then(|x| x.as_bool()).unwrap_or(false);
            emit(Cmd::InsertBypass { inst, slot, on });
        }
        // An instrument's modulation matrix. Sent on load and whenever the matrix
        // is edited, so a held note follows a moved depth.
        "mod" => {
            let mut sources = Vec::new();
            if let Some(list) = v.get("sources").and_then(|x| x.as_array()) {
                for s in list {
                    sources.push(synth::ModSourceSpec {
                        kind: ju(s, "kind").min(4) as u8,
                        wave: ju(s, "wave").min(7) as u8,
                        rate: jf(s, "rate").max(0.0),
                        a: jf(s, "a"),
                        d: jf(s, "d"),
                        s: jf(s, "s"),
                        r: jf(s, "r"),
                        smooth: jf(s, "smooth").clamp(0.0, 1.0),
                        bipolar: s.get("bipolar").and_then(|x| x.as_bool()).unwrap_or(true),
                    });
                }
            }
            let mut routes = Vec::new();
            if let Some(list) = v.get("routes").and_then(|x| x.as_array()) {
                for r in list {
                    routes.push(synth::ModRouteSpec {
                        src: r.get("src").and_then(|x| x.as_i64()).unwrap_or(-1) as i32,
                        dest: ju(r, "dest").min(synth::MOD_DEST_MAX as usize) as u8,
                        amount: jf(r, "amount").clamp(-1.0, 1.0),
                        by: r.get("by").and_then(|x| x.as_i64()).unwrap_or(-1) as i32,
                    });
                }
            }
            emit(Cmd::SetMod {
                inst: ju(v, "inst"),
                spec: synth::ModSpec { sources, routes },
            });
        }
        // How many notes a track sounds at once, from the strip or the song load.
        "trackvoices" => emit(Cmd::TrackVoices {
            tr: ju(v, "tr"),
            voices: ju(v, "voices").clamp(1, 8),
        }),
        "mix" => emit(Cmd::Mix {
            inst: ju(v, "inst"),
            gain: jf(v, "gain"),
            pan: jf(v, "pan"),
        }),
        "master" => emit(Cmd::Master(jf(v, "v"))),
        // The modular audio graph: `on` false is the fixed mixer. With `on`
        // true the listed edges replace every instrument/return output edge;
        // an empty list therefore silences the output on purpose.
        "routes" => emit(Cmd::Routes {
            on: v.get("on").and_then(|x| x.as_bool()).unwrap_or(false),
            edges: parse_routes(v),
        }),
        "start" => emit(Cmd::Start),
        "stop" => emit(Cmd::Stop),
        "panic" => emit(Cmd::Panic),
        "trk" => emit(Cmd::TrackAudible {
            tr: ju(v, "tr"),
            on: v.get("on").and_then(|x| x.as_bool()).unwrap_or(true),
        }),
        // A hand on the strip lands at once; a lane on a row carries its frame,
        // so the fader moves with the notes instead of a quarter second early.
        "trkmix" => {
            let tr = ju(v, "trk");
            let gain = jf(v, "gain");
            if v.get("at").is_some() {
                emit(Cmd::Event(Ev {
                    at: ji(v, "at"),
                    kind: EvKind::TrackGain { tr, gain },
                }));
            } else {
                emit(Cmd::TrackMix { tr, gain });
            }
        }
        // A send, post-fader, into one of the song's return buses.
        "snd" => {
            let tr = ju(v, "tr");
            let ret = ju(v, "ret");
            let level = jf(v, "level");
            if v.get("at").is_some() {
                emit(Cmd::Event(Ev {
                    at: ji(v, "at"),
                    kind: EvKind::Send { tr, ret, level },
                }));
            } else {
                emit(Cmd::Send { tr, ret, level });
            }
        }
        // A track's VCA, or null for none.
        "vca" => emit(Cmd::Vca {
            tr: ju(v, "tr"),
            vca: v
                .get("vca")
                .and_then(|x| x.as_u64())
                .map(|x| x as usize)
                .unwrap_or(usize::MAX),
        }),
        "vcag" => emit(Cmd::VcaGain {
            vca: ju(v, "vca"),
            gain: jf(v, "gain"),
        }),
        // One song-wide tempo update. Live playback applies it on arrival; an
        // offline render carries `at`, so tempo-lane points land on their row.
        "tempo" => {
            let bpm = jf(v, "bpm");
            if let Some(at) = v.get("at").and_then(|x| x.as_i64()) {
                emit(Cmd::Event(Ev {
                    at,
                    kind: EvKind::Tempo { bpm },
                }));
            } else {
                emit(Cmd::Tempo { bpm });
            }
        }
        // The song's tuning. Live playback re-pitches every queued note-on that
        // carries a degree, so the next note follows the new tuning without a
        // restart; an offline render usually sends this once before its events.
        "tuning" => {
            if let Some(tuning) = parse_tuning(v) {
                emit(Cmd::Tuning(tuning));
            }
        }
        "ret" => emit(Cmd::Return {
            r: ju(v, "ret"),
            gain: jf(v, "gain"),
            pan: jf(v, "pan"),
            filt: v.get("filt").and_then(parse_stage),
        }),
        "on" => emit(Cmd::Event(Ev {
            at: ji(v, "at"),
            kind: EvKind::NoteOn {
                inst: ju(v, "inst"),
                trk: ju(v, "trk"),
                hz: jf(v, "hz"),
                vel: jf(v, "vel"),
                gate: v.get("gate").and_then(|x| x.as_u64()).unwrap_or(0),
                // The note carries its channel's chain, sidechain included, so
                // a voice starts already ducked rather than waiting for the next
                // knob move.
                filt: v.get("filt").and_then(parse_filter),
                src: v.get("src").and_then(|x| x.as_u64()).unwrap_or(0) == 1,
                sample: v.get("sample").and_then(parse_sample_spec),
                // A cutoff lane opens this voice's own Sound filter.
                cut: v.get("cut").and_then(|x| x.as_f64()).map(|x| x as f32),
                // Portamento length in frames and mono switch, from the script
                // or the live sequencer's note message.
                glide: v
                    .get("glide")
                    .and_then(|x| x.as_f64())
                    .filter(|x| x.is_finite())
                    .unwrap_or(0.0) as f32,
                mono: v
                    .get("mono")
                    .and_then(|x| x.as_bool())
                    .or_else(|| {
                        v.get("p")
                            .and_then(|p| p.get("mono"))
                            .and_then(|x| x.as_bool())
                    })
                    .unwrap_or(false),
                // Scheduled notes carry their degree so a tuning change can
                // re-pitch them in the host queue; live notes leave it empty.
                tune: v.get("deg").and_then(|x| x.as_f64()).map(|degree| NoteTune {
                    degree,
                    sample_root: v.get("sampleRoot").and_then(|x| x.as_f64()),
                    sample_tune: v.get("sampleTune").and_then(|x| x.as_f64()).unwrap_or(0.0),
                }),
            },
        })),
        // One sample of the song's bank. Sent when a song loads and again only
        // when that sample's audio changes, so the host holds each buffer once.
        "smp" => {
            if let Some((id, sample)) = parse_sample(v) {
                emit(Cmd::Sample {
                    id,
                    sample: std::sync::Arc::new(sample),
                });
            }
        }
        // A live knob move on an instrument's insert chain: the host re-filters
        // the notes that instrument is already holding. A message carrying
        // `at` is a drawn automation lane on its row, so it stays frame-stamped
        // and changes only the chain.
        "chain" => {
            let inst = ju(v, "inst");
            if let Some(at) = v.get("at").and_then(|x| x.as_i64()) {
                emit(Cmd::Event(Ev {
                    at,
                    kind: EvKind::InstrumentChain {
                        inst,
                        filt: v.get("filt").and_then(parse_filter),
                    },
                }));
            } else {
                emit(Cmd::Chain {
                    inst,
                    filt: v.get("filt").and_then(parse_filter),
                    model: v.get("model").and_then(parse_model),
                    vector: v.get("vector").and_then(parse_vector),
                    amp: v.get("amp").and_then(parse_amp),
                    smp_lfo: v.get("smplfo").and_then(parse_lfo),
                });
            }
        }
        // A live sample window move: a drawn lane on its row, or a command byte.
        // The host retargets the notes that instrument is holding; a lane carries
        // `at` so it lands on the row instead of early.
        "win" => {
            let inst = ju(v, "inst");
            let win = parse_window(v);
            if let Some(at) = v.get("at").and_then(|x| x.as_i64()) {
                emit(Cmd::Event(Ev {
                    at,
                    kind: EvKind::Window { inst, win },
                }));
            } else {
                emit(Cmd::Window { inst, win });
            }
        }
        // A live PaulStretch edit for one zone or clip: the host updates the
        // sounding voices with that tag, so the move is heard on the note or
        // clip that is already playing.
        "ps" => emit(Cmd::PaulStretch {
            inst: ju(v, "inst"),
            tag: v.get("key").and_then(|x| x.as_str()).unwrap_or("").to_string(),
            ps: v.get("ps").and_then(parse_paulstretch),
        }),
        // A tracker pan command or the reset to an instrument's own pan. A
        // message with `at` lands on its row; a live knob move lands at once.
        "pan" => {
            let tr = if v.get("trk").is_some() {
                ju(v, "trk")
            } else {
                ju(v, "tr")
            };
            let trk = tr.min(crate::engine::MAX_TRACK - 1);
            let pan = if v.get("v").and_then(|x| x.as_f64()).is_some() {
                jf(v, "v")
            } else if v.get("pan").and_then(|x| x.as_f64()).is_some() {
                jf(v, "pan")
            } else {
                0.5
            };
            if let Some(at) = v.get("at").and_then(|x| x.as_i64()) {
                emit(Cmd::Event(Ev {
                    at,
                    kind: EvKind::Pan { trk, pan },
                }));
            } else {
                emit(Cmd::Pan { trk, pan });
            }
        }
        "off" => emit(Cmd::Event(Ev {
            at: ji(v, "at"),
            kind: EvKind::NoteOff {
                inst: ju(v, "inst"),
                trk: ju(v, "trk"),
                gate: v.get("gate").and_then(|x| x.as_u64()).unwrap_or(0),
            },
        })),
        "bend" => emit(Cmd::Event(Ev {
            at: ji(v, "at"),
            kind: EvKind::Bend {
                inst: ju(v, "inst"),
                trk: ju(v, "trk"),
                cents: jf(v, "cents"),
            },
        })),
        "vib" => emit(Cmd::Event(Ev {
            at: ji(v, "at"),
            kind: EvKind::Vib {
                inst: ju(v, "inst"),
                trk: ju(v, "trk"),
                speed: jf(v, "speed"),
                depth: jf(v, "depth"),
            },
        })),
        "vol" => emit(Cmd::Event(Ev {
            at: ji(v, "at"),
            kind: EvKind::Vol {
                inst: ju(v, "inst"),
                trk: ju(v, "trk"),
                v: jf(v, "v"),
            },
        })),
        // A step filter or drive on an empty row, reaching the track's notes
        // that are already sounding. The chain includes the instrument's own
        // stages, so the step stage is one more filter at its head.
        "tfilt" => emit(Cmd::Event(Ev {
            at: ji(v, "at"),
            kind: EvKind::TrackChain {
                inst: ju(v, "inst"),
                trk: ju(v, "trk"),
                chain: v.get("filt").and_then(parse_filter),
            },
        })),
        _ => {}
    }
}

/// Set once the process that launched us has gone away.
static PARENT_GONE: AtomicBool = AtomicBool::new(false);
/// Set by SIGTERM / SIGINT so shutdown unwinds normally and plugins tear down.
static STOP_REQUESTED: AtomicBool = AtomicBool::new(false);

#[cfg(unix)]
const SIGINT: i32 = 2;
#[cfg(unix)]
const SIGTERM: i32 = 15;

#[cfg(unix)]
extern "C" {
    fn getppid() -> i32;
    fn signal(signum: i32, handler: extern "C" fn(i32)) -> usize;
}

#[cfg(unix)]
extern "C" fn on_stop_signal(_sig: i32) {
    STOP_REQUESTED.store(true, Ordering::Relaxed);
}

/// Without this a SIGTERM ends the process mid-render, so no plugin destructor
/// ever runs. The handler only sets a flag; the serve loop exits normally.
#[cfg(unix)]
fn install_stop_handlers() {
    unsafe {
        signal(SIGINT, on_stop_signal);
        signal(SIGTERM, on_stop_signal);
    }
}

/// Ctrl+C, or the console closing, asks for the same unwind as SIGTERM does on
/// macOS, so plugin destructors still run.
#[cfg(windows)]
fn install_stop_handlers() {
    extern "system" {
        fn SetConsoleCtrlHandler(handler: Option<extern "system" fn(u32) -> i32>, add: i32) -> i32;
    }
    extern "system" fn on_ctrl(_kind: u32) -> i32 {
        STOP_REQUESTED.store(true, Ordering::Relaxed);
        1
    }
    unsafe {
        SetConsoleCtrlHandler(Some(on_ctrl), 1);
    }
}

/// A force-killed parent never runs its cleanup, so the child has to notice on
/// its own. macOS reparents orphans to launchd, which shows up here as a change
/// of parent id; the explicit id is a Windows argument and is not needed here.
#[cfg(unix)]
fn start_parent_watchdog(_parent: Option<u32>) {
    let parent = unsafe { getppid() };
    std::thread::spawn(move || loop {
        std::thread::sleep(Duration::from_millis(400));
        if unsafe { getppid() } != parent {
            PARENT_GONE.store(true, Ordering::Relaxed);
            return;
        }
    });
}

#[cfg(windows)]
const SYNCHRONIZE_ACCESS: u32 = 0x0010_0000;
#[cfg(windows)]
const INFINITE: u32 = 0xFFFF_FFFF;

#[cfg(windows)]
#[link(name = "kernel32")]
extern "system" {
    fn OpenProcess(access: u32, inherit: i32, pid: u32) -> isize;
    fn WaitForSingleObject(handle: isize, millis: u32) -> u32;
    fn CloseHandle(handle: isize) -> i32;
}

/// Windows has no `getppid`, so the shell passes its own process id and the
/// child waits on that process handle. A crash closes the handle the same way a
/// clean quit does; the IPC loop checks `PARENT_GONE` every 40 ms and unwinds
/// through the normal shutdown, so the WASAPI stream and the plugins are
/// released rather than left to the system.
///
/// If the parent cannot be opened at all it is already gone (or its id was
/// reused), and staying up is the orphan this watchdog exists to prevent.
#[cfg(windows)]
fn start_parent_watchdog(parent: Option<u32>) {
    let Some(parent) = parent else {
        eprintln!("[edo-host] --watch-parent needs --parent-pid on Windows; not watching");
        return;
    };
    std::thread::spawn(move || unsafe {
        let handle = OpenProcess(SYNCHRONIZE_ACCESS, 0, parent);
        if handle == 0 {
            eprintln!(
                "[edo-host] cannot watch parent {parent} ({}); shutting down",
                daruma_platform::describe_last_error()
            );
        } else {
            WaitForSingleObject(handle, INFINITE);
            CloseHandle(handle);
        }
        PARENT_GONE.store(true, Ordering::Relaxed);
    });
}

/// Stop the audio unit first, then reclaim the engine that lives on the audio
/// thread, so plugins run their destructors instead of the process just dying.
#[cfg(target_os = "macos")]
unsafe fn shutdown(host: *mut Host, unit: AudioUnit) {
    unsafe {
        AudioOutputUnitStop(unit);
        AudioComponentInstanceDispose(unit);
    }
    // No render callback can run now, so the raw pointer is ours to drop.
    drop(unsafe { Box::from_raw(host) });
}

#[cfg(windows)]
unsafe fn shutdown(host: *mut Host, mut stream: wasapi::Stream) {
    stream.stop();
    // The WASAPI thread has joined, so nothing renders into the engine now.
    drop(unsafe { Box::from_raw(host) });
}

#[cfg(target_os = "linux")]
unsafe fn shutdown(host: *mut Host, mut stream: pulse::Stream) {
    stream.stop();
    // The PulseAudio thread has joined, so nothing renders into the engine now.
    drop(unsafe { Box::from_raw(host) });
}

/// Listen on the loopback port with `SO_REUSEADDR`.
///
/// The app restarts the host in place when it switches between this build and
/// the Intel one, and a listener that has just served a window can leave the
/// port in TIME_WAIT. `TcpListener::bind` does not set the option on macOS, so
/// the replacement host would fail to bind for a minute after a clean stop.
/// The standard library has no setter for it, hence the socket by hand.
/// Keep a descriptor out of every child the host starts. A probe that inherits
/// the listening socket would keep the host's port bound after the host is gone.
#[cfg(unix)]
fn close_on_exec(fd: std::os::fd::RawFd) {
    unsafe {
        libc::fcntl(fd, libc::F_SETFD, libc::FD_CLOEXEC);
    }
}

#[cfg(target_os = "macos")]
fn bind_loopback(port: u16) -> std::io::Result<TcpListener> {
    use std::os::fd::FromRawFd;
    let fd = unsafe { libc::socket(libc::AF_INET, libc::SOCK_STREAM, 0) };
    if fd < 0 {
        return Err(std::io::Error::last_os_error());
    }
    close_on_exec(fd);
    let setup = || -> std::io::Result<()> {
        let one: libc::c_int = 1;
        let set = unsafe {
            libc::setsockopt(
                fd,
                libc::SOL_SOCKET,
                libc::SO_REUSEADDR,
                &one as *const libc::c_int as *const libc::c_void,
                std::mem::size_of::<libc::c_int>() as libc::socklen_t,
            )
        };
        if set < 0 {
            return Err(std::io::Error::last_os_error());
        }
        let addr = libc::sockaddr_in {
            sin_len: std::mem::size_of::<libc::sockaddr_in>() as u8,
            sin_family: libc::AF_INET as libc::sa_family_t,
            sin_port: port.to_be(),
            sin_addr: libc::in_addr {
                s_addr: u32::from_ne_bytes([127, 0, 0, 1]),
            },
            sin_zero: [0; 8],
        };
        let bound = unsafe {
            libc::bind(
                fd,
                &addr as *const libc::sockaddr_in as *const libc::sockaddr,
                std::mem::size_of::<libc::sockaddr_in>() as libc::socklen_t,
            )
        };
        if bound < 0 {
            return Err(std::io::Error::last_os_error());
        }
        if unsafe { libc::listen(fd, 128) } < 0 {
            return Err(std::io::Error::last_os_error());
        }
        Ok(())
    };
    match setup() {
        Ok(()) => Ok(unsafe { TcpListener::from_raw_fd(fd) }),
        Err(e) => {
            unsafe { libc::close(fd) };
            Err(e)
        }
    }
}

#[cfg(not(target_os = "macos"))]
fn bind_loopback(port: u16) -> std::io::Result<TcpListener> {
    TcpListener::bind(("127.0.0.1", port))
}

fn serve(
    port: u16,
    watch_parent: bool,
    parent_pid: Option<u32>,
    record: Option<PathBuf>,
) -> Result<(), String> {
    let sr = 48000.0f64;
    let max_block = 4096usize;

    // The window shell takes the main thread from here on, so it runs its own
    // event loop instead of being polled out of the socket loop.
    shell::ensure_app();
    // Controllers feed the app over the socket; a plugged-in port is picked up
    // on the thread's next poll.
    midi::start();

    // The two rings between the UI and the audio thread: commands in, memory
    // out. The engine gets the pop halves; the push halves stay with the UI.
    let (cmd_tx, cmd_rx) = rt::ring::<Box<Cmd>>(4096);
    let (dead_tx, dead_rx) = rt::ring::<engine::Retired>(4096);
    let mut engine = Engine::new(sr as f32, max_block);
    engine.attach_rings(cmd_rx, dead_tx);
    let shared = Arc::new(Shared::new(cmd_tx));
    let recorder = record.as_ref().map(|_| Recorder::new());
    let host = Box::into_raw(Box::new(Host {
        engine,
        shared: shared.clone(),
        recorder: recorder.clone(),
        scratch: vec![0.0; max_block],
    }));
    // The recycler: everything the audio thread finished with is dropped here,
    // off the render path, in batches.
    std::thread::Builder::new()
        .name("edo-recycle".into())
        .spawn(move || {
            let mut dead = dead_rx;
            loop {
                let mut freed = 0;
                while let Some(value) = dead.pop() {
                    drop(value);
                    freed += 1;
                }
                if freed == 0 {
                    std::thread::sleep(Duration::from_millis(1));
                }
            }
        })
        .map_err(|e| format!("recycle thread: {e}"))?;

    // Bind before the run loop starts: a port error has to reach the caller
    // rather than leave a thread waiting on a main loop that never runs.
    let listener = bind_loopback(port).map_err(|e| format!("bind {port}: {e}"))?;
    listener.set_nonblocking(true).map_err(|e| e.to_string())?;

    // Start watching before the device opens: a crash during audio setup must
    // not leave a host with no owner, and the parent handle is easier to get
    // while the app is certainly alive.
    if watch_parent {
        start_parent_watchdog(parent_pid);
    }

    let output = start_output(host, sr)?;
    shared.device_ok.store(true, Ordering::Relaxed);
    #[cfg(target_os = "macos")]
    println!("[edo-host] audio running: {sr} Hz (AU + CLAP + VST3 hosting)");
    #[cfg(windows)]
    println!("[edo-host] audio running: {sr} Hz (CLAP hosting, WASAPI output)");
    #[cfg(target_os = "linux")]
    println!("[edo-host] audio running: {sr} Hz (CLAP hosting, PulseAudio/PipeWire output)");
    println!("[edo-host] ws://127.0.0.1:{port}");
    install_stop_handlers();

    let ipc = {
        let shared = shared.clone();
        let host_ptr = SendPtr(host);
        std::thread::Builder::new()
            .name("edo-ipc".into())
            .spawn(move || socket_thread(listener, shared, host_ptr, sr, max_block))
            .map_err(|e| format!("ipc thread: {e}"))?
    };

    // Blocks until the IPC thread asks the shell to stop (see `PostStop` for the
    // unwind case); meanwhile the shell dispatches events on this thread.
    shell::run_main();
    let _ = ipc.join();

    if let (Some(rec), Some(path)) = (recorder.as_ref(), record.as_ref()) {
        match rec.save(path, sr) {
            Ok(()) => println!("[edo-host] recorded live output to {path:?}"),
            Err(e) => println!("[edo-host] record failed: {e}"),
        }
    }
    unsafe { shutdown(host, output) }
    println!("[edo-host] engine released");
    Ok(())
}

/// Asks the window shell to leave its run loop when the IPC thread unwinds, so a
/// panic there cannot leave the process hung inside the loop. Posting instead
/// of waiting keeps this safe once the loop has already exited.
struct PostStop;

impl Drop for PostStop {
    fn drop(&mut self) {
        shell::post_stop();
    }
}

/// Everything that is not audio: client socket, plugin scanning and editor
/// commands. AppKit work is marshalled to the main thread from here.
fn socket_thread(
    listener: TcpListener,
    shared: Arc<Shared>,
    host: SendPtr<Host>,
    sr: f64,
    max_block: usize,
) {
    let _stop = PostStop;
    let shared_ptr = SendPtr(Arc::as_ptr(&shared) as *mut Shared);
    // Scans, editors and open windows belong to the host, not to a window: the
    // app and a browser tab share them, and share the one engine underneath.
    let cache: Arc<Mutex<Option<Arc<Vec<info::PluginInfo>>>>> = Arc::new(Mutex::new(None));
    let editors: Arc<Mutex<std::collections::HashMap<usize, shell::editors::EditorWindow>>> =
        Arc::new(Mutex::new(std::collections::HashMap::new()));
    let listening = Arc::new(AtomicU32::new(0));
    let mut clients: Vec<std::thread::JoinHandle<()>> = Vec::new();

    loop {
        if PARENT_GONE.load(Ordering::Relaxed) {
            println!("[edo-host] parent app exited, shutting down");
            break;
        }
        if STOP_REQUESTED.load(Ordering::Relaxed) {
            println!("[edo-host] stop requested, shutting down");
            break;
        }
        let stream = match listener.accept() {
            Ok((stream, _)) => stream,
            Err(e) if e.kind() == ErrorKind::WouldBlock => {
                std::thread::sleep(Duration::from_millis(40));
                continue;
            }
            Err(_) => continue,
        };
        // A probe spawned by this client must not inherit its socket either.
        #[cfg(unix)]
        {
            use std::os::unix::io::AsRawFd;
            close_on_exec(stream.as_raw_fd());
        }
        // A non-blocking listener hands back non-blocking sockets on macOS.
        let _ = stream.set_nonblocking(false);
        // One thread per window, so a window that goes quiet (or a handshake
        // that never finishes) cannot stall or silence the other one. The app
        // and a browser tab now play into the same engine at the same time.
        let shared = shared.clone();
        let cache = cache.clone();
        let editors = editors.clone();
        let listening = listening.clone();
        // Each window gets its own inbox for windows it opened that the user
        // closed, so one window never reports another's editor.
        let closed: Arc<Mutex<Vec<usize>>> = Arc::new(Mutex::new(Vec::new()));
        clients.retain(|h| !h.is_finished());
        clients.push(std::thread::spawn(move || {
            let n = listening.fetch_add(1, Ordering::SeqCst) + 1;
            println!("[edo-host] client connected ({n} listening)");
            match tungstenite::accept_with_config(stream, Some(ws_config())) {
                Ok(mut ws) => {
                    if let Err(e) = client_loop(
                        &mut ws, &shared, shared_ptr, host, sr, max_block, &cache, &editors,
                        &closed,
                    ) {
                        println!("[edo-host] client ended: {e}");
                    }
                }
                Err(e) => println!("[edo-host] handshake failed: {e}"),
            }
            let left = listening.fetch_sub(1, Ordering::SeqCst) - 1;
            println!("[edo-host] client disconnected ({left} left)");
            if left == 0 {
                // With no window left there is nothing to schedule notes, so
                // the transport stops instead of running on unheard.
                shared.push(Cmd::Stop);
            }
        }));
    }
    // A third-party plugin GUI call can wedge the main thread while a client
    // thread waits for it. Once stop is requested, give the normal unwind a
    // short window and then force the process out instead of hanging forever
    // and holding the audio port against the next launch.
    std::thread::spawn(|| {
        std::thread::sleep(Duration::from_secs(10));
        eprintln!("[edo-host] shutdown timed out; exiting");
        #[cfg(unix)]
        unsafe {
            libc::_exit(0);
        }
        #[cfg(not(unix))]
        std::process::exit(0);
    });
    // The client threads leave on the flags above, and must be gone before the
    // AppKit loop stops, or one of them could wait on it forever.
    let join_deadline = Instant::now() + Duration::from_secs(2);
    for handle in &clients {
        while !handle.is_finished() && Instant::now() < join_deadline {
            std::thread::sleep(Duration::from_millis(10));
        }
    }
    for handle in clients {
        if handle.is_finished() {
            let _ = handle.join();
        }
    }
    // Windows go away on the AppKit thread, before the plugins they hold are
    // released, with the render callback kept out of the plugins.
    let windows: Vec<(usize, usize)> = match editors.lock() {
        Ok(mut map) => map
            .drain()
            .map(|(key, w)| {
                w.alive.store(false, Ordering::Relaxed);
                (key, w.window as usize)
            })
            .collect(),
        Err(_) => Vec::new(),
    };
    if !windows.is_empty() {
        shell::on_main(move || {
            let shared = unsafe { &*shared_ptr.get() };
            let engine = unsafe { &mut (*host.get()).engine };
            let _hold = shared.hold_plugins();
            for (key, window) in windows {
                let win = window as *mut c_void;
                // The map is keyed the same way the editor requests are: an
                // insert's key is not an instrument index, so the lookup has
                // to walk the insert chains too.
                match editor_plugin(engine, key) {
                    Some(p) => shell::editors::close(p, win),
                    None => shell::close_window(win),
                }
            }
        });
    }
    shell::stop_main();
}

/// Editor windows are keyed per plugin: an instrument's own plugin under its
/// instrument number, a hosted insert above `INSERT_EDITOR_BASE`.
const INSERT_EDITOR_BASE: usize = 1000;

fn insert_editor_key(inst: usize, slot: usize) -> usize {
    INSERT_EDITOR_BASE + inst * engine::MAX_INSERTS + slot
}

/// Which plugin an editor key names: the instrument's own, or one of its inserts.
fn editor_plugin(engine: &mut engine::Engine, key: usize) -> Option<&mut Plugin> {
    if key >= INSERT_EDITOR_BASE {
        let n = key - INSERT_EDITOR_BASE;
        let inst = n / engine::MAX_INSERTS;
        let slot = n % engine::MAX_INSERTS;
        engine.insts.get_mut(inst)?.inserts.get_mut(slot)?.as_mut()
    } else {
        engine.insts.get_mut(key)?.plugin.as_mut()
    }
}

/// "— inst 03" for an instrument's plugin, "— inst 03 fx 2" for an insert.
fn editor_title(name: &str, key: usize) -> String {
    if key >= INSERT_EDITOR_BASE {
        let n = key - INSERT_EDITOR_BASE;
        format!(
            "{name} — inst {:02X} fx {}",
            n / engine::MAX_INSERTS,
            n % engine::MAX_INSERTS + 1
        )
    } else {
        format!("{name} — inst {key:02X}")
    }
}

/// Open (or close) one plugin's editor. The AppKit side runs on the main thread;
/// the plugin is only touched while the render callback is held off by
/// `Shared::hold_plugins`, so the callback never waits for this.
fn editor_op(
    host: SendPtr<Host>,
    shared: SendPtr<Shared>,
    editors: &mut std::collections::HashMap<usize, shell::editors::EditorWindow>,
    inst: usize,
    key: usize,
    close: bool,
) -> serde_json::Value {
    // Re-opening replaces the old window: the plugin only owns one view.
    if let Some(win) = editors.remove(&key) {
        // Clear liveness before the close is posted: a delayed report that is
        // still queued must not touch the window once AppKit has released it.
        win.alive.store(false, Ordering::Relaxed);
        let window = win.window as usize;
        shell::on_main(move || {
            let shared = unsafe { &*shared.get() };
            let engine = unsafe { &mut (*host.get()).engine };
            let _hold = shared.hold_plugins();
            match editor_plugin(engine, key) {
                Some(p) => shell::editors::close(p, window as *mut c_void),
                None => shell::close_window(window as *mut c_void),
            }
        });
    }
    if close {
        println!("[edo-host] editor closed: inst {inst} key {key}");
        return serde_json::json!({ "t": "editor", "inst": inst, "key": key, "ok": true, "closed": true });
    }

    // One liveness token per window: the map owns it while the editor is open,
    // and the delayed report/settle jobs hold clones.
    let alive = Arc::new(AtomicBool::new(true));
    let open_alive = alive.clone();
    let settle_alive = alive.clone();
    let opened = shell::on_main(move || {
        let shared = unsafe { &*shared.get() };
        let engine = unsafe { &mut (*host.get()).engine };
        // The app assigns a plugin and asks for its window straight after: the
        // audio callback applies the assignment on its next block, a few
        // milliseconds behind the request. Wait for it with the plugin gate
        // released, or a correct request answers "no plugin loaded here" and
        // the app falls back to the parameter sheet.
        let mut waited = 0u64;
        loop {
            let missing = {
                let _hold = shared.hold_plugins();
                editor_plugin(engine, key).is_none()
            };
            if !missing {
                break;
            }
            if waited >= 1000 {
                return Err("no plugin loaded here".into());
            }
            std::thread::sleep(std::time::Duration::from_millis(10));
            waited += 10;
        }
        if waited > 0 {
            println!("[edo-host] editor: waited {waited} ms for the plugin that was just assigned");
        }
        let started = Instant::now();
        let _hold = shared.hold_plugins();
        let plugin = match editor_plugin(engine, key) {
            Some(p) => p,
            None => return Err("no plugin loaded here".into()),
        };
        let name = plugin.name().to_string();
        let title = editor_title(&name, key);
        match shell::editors::open(plugin, &title, open_alive.clone()) {
            Ok((win, w, h)) => {
                let visible = shell::editors::still_open(&win);
                let summary = shell::content_summary(win.window);
                // What the plugin put in the window, in enough detail to tell a
                // view that never drew from a GPU surface that never came up.
                println!(
                    "[edo-host] editor view: {}",
                    shell::window_report(win.window)
                );
                // Some editors fill the window a moment after it is up, so
                // report the settled state too.
                let handle = SendPtr(win.window);
                let report_alive = open_alive.clone();
                std::thread::spawn(move || {
                    std::thread::sleep(std::time::Duration::from_secs(3));
                    let report = shell::on_main(move || {
                        if !report_alive.load(Ordering::Relaxed) {
                            return None;
                        }
                        let w = handle.get();
                        if shell::is_visible(w) {
                            Some(shell::window_report(w))
                        } else {
                            None
                        }
                    });
                    if let Some(report) = report {
                        println!("[edo-host] editor view 3s on: {report}");
                    }
                });
                Ok((
                    win.window as usize,
                    w,
                    h,
                    visible,
                    summary,
                    started.elapsed().as_millis() as u64,
                    name,
                ))
            }
            Err(e) => Err(e),
        }
    });

    match opened {
        Ok((window, w, h, visible, summary, held_ms, name)) => {
            println!(
                "[edo-host] editor open: '{name}' on instrument {inst} ({w}x{h}) visible={visible}, {summary} (plugins held off audio {held_ms} ms)"
            );
            // Some editors choose their real size on the first run-loop turn
            // after the window appears, which can be larger than the display
            // (Zebralette 3 picks 1550×930). Re-check once the window is live
            // and either grow it or ask the plugin for a fitted layout.
            std::thread::spawn(move || {
                for delay_ms in [250u64, 1000, 2500] {
                    std::thread::sleep(std::time::Duration::from_millis(delay_ms));
                    let settle = settle_alive.clone();
                    let changed = shell::on_main(move || {
                        if !settle.load(Ordering::Relaxed) {
                            return false;
                        }
                        let win = window as *mut c_void;
                        if !shell::is_visible(win) {
                            return false;
                        }
                        let shared = unsafe { &*shared.get() };
                        let engine = unsafe { &mut (*host.get()).engine };
                        let _hold = shared.hold_plugins();
                        match editor_plugin(engine, key) {
                            Some(p) => shell::editors::settle(p, win),
                            None => false,
                        }
                    });
                    if changed {
                        println!("[edo-host] editor fitted to screen on instrument {inst}");
                    }
                }
            });
            editors.insert(
                key,
                shell::editors::EditorWindow {
                    window: window as *mut c_void,
                    alive,
                },
            );
            serde_json::json!({ "t": "editor", "inst": inst, "key": key, "ok": true, "w": w, "h": h })
        }
        Err(e) => {
            println!(
                "[edo-host] editor failed on instrument {inst}: {}",
                e.message
            );
            // `intel` is the one thing the app can act on: the editor is there,
            // it is the host's architecture that cannot draw it, and a restart
            // under Rosetta turns it into a normal in-process window.
            let mut reply = serde_json::json!({
                "t": "editor",
                "inst": inst,
                "key": key,
                "ok": false,
                "error": e.message,
            });
            if e.intel {
                reply["intel"] = serde_json::Value::Bool(true);
            }
            reply
        }
    }
}

/// One window's claim on the scope tap. The tap runs while any window holds it;
/// the count is what the audio side reads, so a second window leaving cannot
/// starve the first.
struct ScopeClient<'a> {
    shared: &'a Shared,
    on: bool,
}

impl ScopeClient<'_> {
    fn set(&mut self, on: bool) {
        if on == self.on {
            return;
        }
        if on {
            self.shared.scope_clients.fetch_add(1, Ordering::SeqCst);
        } else {
            self.shared.scope_clients.fetch_sub(1, Ordering::SeqCst);
        }
        self.on = on;
    }
}

impl Drop for ScopeClient<'_> {
    fn drop(&mut self) {
        if self.on {
            self.shared.scope_clients.fetch_sub(1, Ordering::SeqCst);
        }
    }
}

fn client_loop(
    ws: &mut WebSocket<TcpStream>,
    shared: &Arc<Shared>,
    shared_ptr: SendPtr<Shared>,
    host: SendPtr<Host>,
    sr: f64,
    max_block: usize,
    cache: &Arc<Mutex<Option<Arc<Vec<info::PluginInfo>>>>>,
    editors: &Arc<Mutex<std::collections::HashMap<usize, shell::editors::EditorWindow>>>,
    closed: &Arc<Mutex<Vec<usize>>>,
) -> Result<(), String> {
    ws.get_ref()
        .set_read_timeout(Some(Duration::from_millis(15)))
        .map_err(|e| e.to_string())?;
    let mut last_tick = Instant::now();
    let mut last_watch = Instant::now();
    let mut last_report = Instant::now();
    let mut last_frame = 0i64;
    let mut last_rendered = 0u64;
    let mut scopes = ScopeClient { shared, on: false };
    let mut midi_in = midi::Cursor::new();

    loop {
        if PARENT_GONE.load(Ordering::Relaxed) || STOP_REQUESTED.load(Ordering::Relaxed) {
            return Ok(());
        }
        if last_report.elapsed() >= Duration::from_secs(1) {
            let f = shared.frame.load(Ordering::Relaxed);
            let rendered = shared.rendered.load(Ordering::Relaxed);
            let gap = shared.max_gap_us.swap(0, Ordering::Relaxed);
            let susp = shared.suspended.swap(0, Ordering::Relaxed);
            if std::env::var_os("EDO_VERBOSE").is_some() {
                println!(
                    "[edo-host] frame {f} (+{}) audio {rendered} (+{}) gapmax {gap}us suspend {susp}",
                    f - last_frame,
                    rendered - last_rendered
                );
            }
            last_frame = f;
            last_rendered = rendered;
            last_report = Instant::now();
        }
        // A window the user closed with the red button still owns its plugin
        // view. AppKit is the only thread that may ask, so it checks there and
        // detaches the view while holding the plugins off, then reports back.
        let open_windows: Vec<(usize, usize)> = match editors.lock() {
            Ok(map) => map
                .iter()
                .map(|(key, w)| (*key, w.window as usize))
                .collect(),
            Err(_) => Vec::new(),
        };
        if !open_windows.is_empty() && last_watch.elapsed() >= Duration::from_millis(150) {
            last_watch = Instant::now();
            let windows = open_windows;
            let inbox = closed.clone();
            shell::on_main_async(move || {
                let gone: Vec<(usize, usize)> = windows
                    .into_iter()
                    .filter(|(_, win)| !shell::is_visible(*win as *mut c_void))
                    .collect();
                if gone.is_empty() {
                    return;
                }
                let shared = unsafe { &*shared_ptr.get() };
                let engine = unsafe { &mut (*host.get()).engine };
                let _hold = shared.hold_plugins();
                for (key, window) in gone {
                    if let Some(p) = editor_plugin(engine, key) {
                        p.detach_editor();
                    }
                    // The plugin's GUI is gone; now the handle can go too. On
                    // macOS the window closed itself and this is a no-op; on
                    // Windows the frame was only hidden for the detach above.
                    shell::editors::release_handle(window as *mut c_void);
                    if let Ok(mut q) = inbox.lock() {
                        q.push(key);
                    }
                }
            });
        }
        if let Ok(mut q) = closed.lock() {
            for key in q.drain(..) {
                let gone = editors
                    .lock()
                    .map(|mut map| map.remove(&key).is_some())
                    .unwrap_or(false);
                if gone {
                    println!("[edo-host] editor closed by user: instrument {key}");
                }
            }
        }
        if last_tick.elapsed() >= Duration::from_millis(35) {
            last_tick = Instant::now();
            let frame = shared.frame.load(Ordering::Relaxed);
            let mut peaks = [0f32; MAX_INST];
            for (i, p) in peaks.iter_mut().enumerate() {
                *p = f32::from_bits(shared.peaks[i].load(Ordering::Relaxed));
            }
            // Take the interval's output peak and clear it, so the next message
            // reports fresh audio rather than a held maximum.
            let master_peak = f32::from_bits(shared.out_peak.swap(0, Ordering::Relaxed));
            let msg = serde_json::json!({
                "t": "pos",
                "frame": frame,
                "playing": shared.playing.load(Ordering::Relaxed),
                "peaks": peaks,
                "masterPeak": master_peak,
                "loaded": shared.plugins_loaded.load(Ordering::Relaxed),
                // The command ring as the audio thread sees it: depth is a
                // snapshot, drops mean the UI outran a full ring.
                "cmds": shared.cmds.lock().map(|q| q.len()).unwrap_or(0),
                "dropped": shared.cmd_dropped.load(Ordering::Relaxed),
                // Plugins out of process, and how many have died: the window
                // says so instead of just going quiet.
                "sandboxes": sandbox::stats().0,
                "sandboxCrashed": sandbox::stats().1,
            });
            let _ = ws.send(Message::Text(msg.to_string()));
            let _ = ws.flush();

            // Scope views: hand over the newest ~11 ms of output as signed
            // 16-bit stereo. The callback keeps the buffer full; here we just
            // copy the tail and let the browser do the drawing.
            // Controller notes, in the order they arrived. The app decides what
            // each key means; the host only knows MIDI.
            for ev in midi_in.take() {
                let msg = midi::socket_message(&ev);
                let _ = ws.send(Message::Text(msg.to_string()));
            }
            if scopes.on {
                if let Ok(buf) = shared.scope.lock() {
                    // The analysis is the host's: the app receives a triggered
                    // trace, a spectrum and the figure's pairs, and draws them.
                    // One window per message, laid out little-endian as
                    // `[wave i16][spec f32][xy i16]`.
                    if let Some(frame) = scope::analyse(&buf) {
                        let mut bytes = Vec::with_capacity(
                            frame.wave.len() * 2 + frame.spec.len() * 4 + frame.xy.len() * 2,
                        );
                        for v in &frame.wave {
                            bytes.extend_from_slice(
                                &((v.clamp(-1.0, 1.0) * 32767.0) as i16).to_le_bytes(),
                            );
                        }
                        for v in &frame.spec {
                            bytes.extend_from_slice(&v.to_le_bytes());
                        }
                        for v in &frame.xy {
                            bytes.extend_from_slice(
                                &((v.clamp(-1.0, 1.0) * 32767.0) as i16).to_le_bytes(),
                            );
                        }
                        let msg = serde_json::json!({
                            "t": "scope",
                            "sr": sr as u32,
                            "n": frame.wave.len(),
                            "bins": frame.spec.len(),
                            "xy": frame.xy.len() / 2,
                            "d": b64_encode(&bytes),
                        });
                        let _ = ws.send(Message::Text(msg.to_string()));
                        let _ = ws.flush();
                    }
                }
            }
        }

        match ws.read() {
            Ok(Message::Text(text)) => {
                let Ok(v) = serde_json::from_str::<serde_json::Value>(&text) else {
                    continue;
                };
                let t = v.get("t").and_then(|x| x.as_str()).unwrap_or("");
                if t == "hello" {
                    // The health check a window sees first: is a device open,
                    // is the callback running, and what is loaded already.
                    let reply = serde_json::json!({
                        "t": "hello",
                        "sr": sr as u32,
                        "insts": MAX_INST,
                        "midi": midi::names(),
                        // The app stops this host by pid when it restarts it
                        // under Rosetta for an Intel-only plugin.
                        "pid": std::process::id(),
                        // Which slice is running: the app shows it, and an
                        // Intel-only editor is only drawable by the x86_64 one.
                        "arch": std::env::consts::ARCH,
                        "platform": std::env::consts::OS,
                        // On Linux the app can restart this Windows host under
                        // Wine for Windows VST2 plugins.
                        "backend": if std::env::var_os("DARUMA_WINE_HOST").is_some() {
                            "wine"
                        } else {
                            "native"
                        },
                        "device": shared.device_ok.load(Ordering::Relaxed),
                        "rendered": shared.rendered.load(Ordering::Relaxed),
                        "loaded": shared.plugins_loaded.load(Ordering::Relaxed),
                    });
                    let _ = ws.send(Message::Text(reply.to_string()));
                    let _ = ws.flush();
                    continue;
                }
                if t == "scan" {
                    // One scan serves every window: a second window asking while
                    // the first is scanning waits for that scan instead of
                    // walking the plugin folders again.
                    let list = {
                        let mut slot = cache.lock().unwrap();
                        if slot.is_none() {
                            let found = scan_all();
                            println!("[edo-host] scanned {} plugins", found.len());
                            *slot = Some(Arc::new(found));
                        }
                        slot.as_ref().unwrap().clone()
                    };
                    let reply = serde_json::json!({ "t": "plugins", "plugins": &list[..] });
                    let _ = ws.send(Message::Text(reply.to_string()));
                    let _ = ws.flush();
                    continue;
                }
                if t == "scope" {
                    let on = v.get("on").and_then(|x| x.as_bool()).unwrap_or(false);
                    scopes.set(on);
                    if on {
                        if let Ok(mut buf) = shared.scope.lock() {
                            buf.clear();
                        }
                    }
                    let reply = serde_json::json!({ "t": "scope_ok", "on": on });
                    let _ = ws.send(Message::Text(reply.to_string()));
                    let _ = ws.flush();
                    continue;
                }
                if t == "editor" {
                    let inst = ju(&v, "inst").min(MAX_INST - 1);
                    let close = v.get("close").and_then(|x| x.as_bool()).unwrap_or(false);
                    // An `fx` slot opens a hosted insert's editor instead.
                    let key = match v.get("fx").and_then(|x| x.as_u64()) {
                        Some(slot) => {
                            insert_editor_key(inst, (slot as usize).min(engine::MAX_INSERTS - 1))
                        }
                        None => inst,
                    };
                    let reply = match editors.lock() {
                        Ok(mut map) => editor_op(host, shared_ptr, &mut map, inst, key, close),
                        Err(_) => serde_json::json!({
                            "t": "editor",
                            "inst": inst,
                            "key": key,
                            "ok": false,
                            "error": "the editor list is poisoned"
                        }),
                    };
                    let _ = ws.send(Message::Text(reply.to_string()));
                    let _ = ws.flush();
                    continue;
                }
                if t == "params" {
                    // The parameter list of a plugin whose editor cannot be
                    // embedded: the values live in this process even when the
                    // view is served from another one.
                    let inst = ju(&v, "inst").min(MAX_INST - 1);
                    let key = match v.get("fx").and_then(|x| x.as_u64()) {
                        Some(slot) => {
                            insert_editor_key(inst, (slot as usize).min(engine::MAX_INSERTS - 1))
                        }
                        None => inst,
                    };
                    let reply = shell::on_main(move || {
                        let shared = unsafe { &*shared_ptr.get() };
                        // An insert that has just been queued may not have
                        // reached its slot yet. Settle the ring before the
                        // plugin gate is taken, or this reads the old one.
                        shared.wait_for_engine();
                        let engine = unsafe { &mut (*host.get()).engine };
                        let _hold = shared.hold_plugins();
                        match editor_plugin(engine, key) {
                            Some(p) => {
                                let name = p.name().to_string();
                                let list = p.parameters();
                                serde_json::json!({
                                    "t": "params",
                                    "inst": inst,
                                    "key": key,
                                    "ok": true,
                                    "name": name,
                                    "params": list,
                                })
                            }
                            None => serde_json::json!({
                                "t": "params",
                                "inst": inst,
                                "key": key,
                                "ok": false,
                                "error": "no plugin loaded here",
                            }),
                        }
                    });
                    let _ = ws.send(Message::Text(reply.to_string()));
                    let _ = ws.flush();
                    continue;
                }
                if t == "param" {
                    let inst = ju(&v, "inst").min(MAX_INST - 1);
                    let req = v.get("req").and_then(|x| x.as_u64()).unwrap_or(0);
                    let key = match v.get("fx").and_then(|x| x.as_u64()) {
                        Some(slot) => {
                            insert_editor_key(inst, (slot as usize).min(engine::MAX_INSERTS - 1))
                        }
                        None => inst,
                    };
                    let id = ju(&v, "id") as u32;
                    let value = jf(&v, "v");
                    let reply = shell::on_main(move || {
                        let shared = unsafe { &*shared_ptr.get() };
                        let engine = unsafe { &mut (*host.get()).engine };
                        let _hold = shared.hold_plugins();
                        match editor_plugin(engine, key) {
                            Some(p) => {
                                let deferred = p.parameter_set_is_deferred();
                                match p.set_parameter(id, value) {
                                    Ok(now) => serde_json::json!({
                                        "t": "param",
                                        "req": req,
                                        "inst": inst,
                                        "key": key,
                                        "id": id,
                                        "ok": true,
                                        "v": now,
                                        "deferred": deferred,
                                    }),
                                    Err(e) => serde_json::json!({
                                        "t": "param",
                                        "req": req,
                                        "inst": inst,
                                        "key": key,
                                        "id": id,
                                        "ok": false,
                                        "error": e,
                                    }),
                                }
                            }
                            None => serde_json::json!({
                                "t": "param",
                                "req": req,
                                "inst": inst,
                                "key": key,
                                "id": id,
                                "ok": false,
                                "error": "no plugin loaded here",
                            }),
                        }
                    });
                    let _ = ws.send(Message::Text(reply.to_string()));
                    let _ = ws.flush();
                    continue;
                }
                if t == "fxins" {
                    // Load (or clear) one insert slot on an instrument's chain.
                    let inst = ju(&v, "inst").min(MAX_INST - 1);
                    let slot = ju(&v, "slot").min(engine::MAX_INSERTS - 1);
                    let req = ji(&v, "req");
                    let id = v.get("plugin").and_then(|x| x.as_str()).unwrap_or("");
                    // A window showing the effect about to be replaced would be
                    // left pointing at a plugin that no longer exists, so it is
                    // closed before the slot is touched.
                    let key = insert_editor_key(inst, slot);
                    let showing = editors
                        .lock()
                        .map(|map| map.contains_key(&key))
                        .unwrap_or(false);
                    if showing {
                        if let Ok(mut map) = editors.lock() {
                            let _ = editor_op(host, shared_ptr, &mut map, inst, key, true);
                        }
                    }
                    let mut reply = serde_json::json!({
                        "t": "fxins",
                        "inst": inst,
                        "slot": slot,
                        "req": req,
                        "plugin": id,
                        "ok": true,
                        "name": "",
                    });
                    if id.is_empty() {
                        shared.push(Cmd::InsertPlugin {
                            inst,
                            slot,
                            plugin: None,
                            name: String::new(),
                        });
                        println!("[edo-host] insert cleared: inst {inst:02X} slot {slot}");
                    } else if cache
                        .lock()
                        .ok()
                        .and_then(|slot| slot.clone())
                        .and_then(|list| list.iter().find(|p| p.id == id).map(|p| !p.effect))
                        .unwrap_or(false)
                    {
                        // The scan already knows this one is an instrument, so it
                        // is refused without being instantiated: an instrument in
                        // an insert slot would swallow the bus.
                        let why = format!("{id} is an instrument, not an effect");
                        println!("[edo-host] insert refused: {why}");
                        reply["ok"] = false.into();
                        reply["error"] = why.into();
                    } else {
                        let load_id = id.to_string();
                        match shell::on_main(move || load_plugin(&load_id, sr, max_block)) {
                            Ok((plugin, name)) => {
                                if !plugin.takes_input() {
                                    // An instrument can never be an insert: it would
                                    // swallow the bus and output only its own notes.
                                    let why = format!("{name} has no audio input");
                                    println!("[edo-host] insert refused: {why}");
                                    reply["ok"] = false.into();
                                    reply["error"] = why.into();
                                } else {
                                    shared.push(Cmd::InsertPlugin {
                                        inst,
                                        slot,
                                        plugin: Some(plugin),
                                        name: name.clone(),
                                    });
                                    println!(
                                        "[edo-host] insert loaded: '{name}' on inst {inst:02X} slot {slot}"
                                    );
                                    reply["name"] = name.into();
                                }
                            }
                            Err(e) => {
                                println!("[edo-host] insert load failed: {e}");
                                reply["ok"] = false.into();
                                // A crash the probe caught is a quarantine, not a
                                // retry: the window leaves the plugin unloaded.
                                reply["crashed"] = e.contains(PROBE_CRASH).into();
                                // An Intel-only plugin needs the Rosetta host.
                                reply["intel"] = arch::needs_rosetta(&e).into();
                                reply["error"] = e.into();
                            }
                        }
                    }
                    let _ = ws.send(Message::Text(reply.to_string()));
                    let _ = ws.flush();
                    continue;
                }
                if t == "fxbypass" {
                    // One insert's bypass flag: the plugin stays loaded, the bus
                    // goes past it. Deactivating a device clears its slot instead.
                    let inst = ju(&v, "inst").min(MAX_INST - 1);
                    let slot = ju(&v, "slot").min(engine::MAX_INSERTS - 1);
                    let on = v.get("on").and_then(|x| x.as_bool()).unwrap_or(false);
                    shared.push(Cmd::InsertBypass { inst, slot, on });
                    let reply = serde_json::json!({
                        "t": "fxbypass",
                        "inst": inst,
                        "slot": slot,
                        "on": on,
                        "ok": true,
                    });
                    let _ = ws.send(Message::Text(reply.to_string()));
                    let _ = ws.flush();
                    continue;
                }
                if t == "probe" {
                    // How long work waits before the AppKit thread runs it, and
                    // the worst gap the audio callbacks saw meanwhile.
                    let n = ju(&v, "n").clamp(1, 500);
                    let mut samples: Vec<u64> = Vec::with_capacity(n);
                    for _ in 0..n {
                        let t0 = Instant::now();
                        shell::on_main(|| ());
                        samples.push(t0.elapsed().as_micros() as u64);
                        std::thread::sleep(Duration::from_millis(3));
                    }
                    samples.sort_unstable();
                    let pick = |p: f64| samples[((samples.len() - 1) as f64 * p) as usize];
                    let reply = serde_json::json!({
                        "t": "probe",
                        "n": n,
                        "appkit_p50_us": pick(0.5),
                        "appkit_p99_us": pick(0.99),
                        "appkit_max_us": samples[samples.len() - 1],
                        "audio_max_gap_us": shared.max_gap_us.swap(0, Ordering::Relaxed),
                        "suspended": shared.suspended.swap(0, Ordering::Relaxed),
                        "rendered": shared.rendered.load(Ordering::Relaxed),
                    });
                    let _ = ws.send(Message::Text(reply.to_string()));
                    let _ = ws.flush();
                    continue;
                }
                if t == "getstate" {
                    let inst = ju(&v, "inst");
                    let req = ji(&v, "req");
                    // `fx` names an insert slot: a deactivated effect's patch has
                    // to be read before its slot is cleared, and written back
                    // when it returns to the chain.
                    let fx = v
                        .get("fx")
                        .and_then(|x| x.as_u64())
                        .map(|s| (s as usize).min(engine::MAX_INSERTS - 1));
                    let out = std::sync::Arc::new(std::sync::Mutex::new(None));
                    shared.push(Cmd::SaveState {
                        inst,
                        slot: fx,
                        out: out.clone(),
                    });
                    let mut data = Vec::new();
                    for _ in 0..400 {
                        let taken = out.lock().ok().and_then(|mut g| g.take());
                        if let Some(d) = taken {
                            data = d;
                            break;
                        }
                        std::thread::sleep(Duration::from_millis(5));
                    }
                    println!(
                        "[edo-host] state for instrument {inst}: {} bytes",
                        data.len()
                    );
                    let reply = serde_json::json!({
                        "t": "state",
                        "inst": inst,
                        "fx": fx,
                        "req": req,
                        "data": b64_encode(&data),
                    });
                    let _ = ws.send(Message::Text(reply.to_string()));
                    let _ = ws.flush();
                    continue;
                }
                if t == "setstate" {
                    let inst = ju(&v, "inst");
                    let req = ji(&v, "req");
                    let fx = v
                        .get("fx")
                        .and_then(|x| x.as_u64())
                        .map(|s| (s as usize).min(engine::MAX_INSERTS - 1));
                    let raw = v.get("data").and_then(|x| x.as_str()).unwrap_or("");
                    let data = b64_decode(raw);
                    let out = std::sync::Arc::new(std::sync::Mutex::new(None));
                    shared.push(Cmd::LoadState {
                        inst,
                        slot: fx,
                        data: data.clone(),
                        out: out.clone(),
                    });
                    let mut ok = false;
                    for _ in 0..400 {
                        let taken = out.lock().ok().and_then(|mut g| g.take());
                        if let Some(v) = taken {
                            ok = v;
                            break;
                        }
                        std::thread::sleep(Duration::from_millis(5));
                    }
                    println!(
                        "[edo-host] applied {} bytes of state to instrument {inst}: {ok}",
                        data.len()
                    );
                    let reply = serde_json::json!({
                        "t": "state",
                        "inst": inst,
                        "fx": fx,
                        "req": req,
                        "ok": ok,
                    });
                    let _ = ws.send(Message::Text(reply.to_string()));
                    let _ = ws.flush();
                    continue;
                }
                if t == "render" {
                    let req = ji(&v, "req");
                    let started = Instant::now();
                    match render_request(&v, sr) {
                        Ok(bytes) => {
                            let chunk = 256 * 1024;
                            let total = bytes.len().div_ceil(chunk).max(1);
                            for (i, part) in bytes.chunks(chunk).enumerate() {
                                let msg = serde_json::json!({
                                    "t": "wav",
                                    "req": req,
                                    "seq": i,
                                    "total": total,
                                    "data": b64_encode(part),
                                });
                                let _ = ws.send(Message::Text(msg.to_string()));
                            }
                            let end = serde_json::json!({
                                "t": "wav_end",
                                "req": req,
                                "bytes": bytes.len(),
                                "ms": started.elapsed().as_millis() as u64,
                            });
                            let _ = ws.send(Message::Text(end.to_string()));
                            let _ = ws.flush();
                            println!(
                                "[edo-host] bounced req {req}: {} bytes in {} ms",
                                bytes.len(),
                                started.elapsed().as_millis()
                            );
                        }
                        Err(e) => {
                            println!("[edo-host] bounce failed: {e}");
                            let end = serde_json::json!({"t": "wav_end", "req": req, "error": e});
                            let _ = ws.send(Message::Text(end.to_string()));
                            let _ = ws.flush();
                        }
                    }
                    continue;
                }
                // A new instrument plugin retires the old one to the recycle
                // thread. Close its editor on the editor thread first, so the
                // window timer is gone and effEditClose runs before the DLL
                // unloads, never from the recycle thread.
                if t == "assign" {
                    let inst = ju(&v, "inst").min(MAX_INST - 1);
                    let showing = editors
                        .lock()
                        .map(|map| map.contains_key(&inst))
                        .unwrap_or(false);
                    if showing {
                        if let Ok(mut map) = editors.lock() {
                            let _ = editor_op(host, shared_ptr, &mut map, inst, inst, true);
                        }
                    }
                }
                // Toolkits such as JUCE bind their GUI message loop to the
                // thread that instantiates the plugin. Load instruments on the
                // main window thread, the same thread that opens editors, or a
                // later gui.create waits on a message loop that never runs.
                let messages: Vec<String> = if t == "assign" {
                    let v = v.clone();
                    let shared_load = shared.clone();
                    shell::on_main(move || {
                        let mut messages: Vec<String> = Vec::new();
                        run_message(
                            &v,
                            sr,
                            max_block,
                            &mut |cmd| shared_load.push(cmd),
                            &mut |line| messages.push(line),
                        );
                        messages
                    })
                } else {
                    let mut messages: Vec<String> = Vec::new();
                    run_message(
                        &v,
                        sr,
                        max_block,
                        &mut |cmd| shared.push(cmd),
                        &mut |line| messages.push(line),
                    );
                    messages
                };
                for line in &messages {
                    println!("[edo-host] {line}");
                    let reply = serde_json::json!({ "t": "log", "msg": line });
                    let _ = ws.send(Message::Text(reply.to_string()));
                }
                // A plugin the loader rejected for its architecture can only
                // load in a host of the other slice: tell the app so it can
                // restart this host under Rosetta and restore the session.
                if t == "assign" {
                    let plugin = v.get("plugin").and_then(|x| x.as_str()).unwrap_or("");
                    if !plugin.is_empty() {
                        if let Some(error) = messages
                            .iter()
                            .find(|m| m.starts_with("load failed:") && arch::needs_rosetta(m))
                        {
                            let reply = serde_json::json!({
                                "t": "assign",
                                "inst": ju(&v, "inst").min(MAX_INST - 1),
                                "plugin": plugin,
                                "ok": false,
                                "intel": true,
                                "error": error,
                            });
                            let _ = ws.send(Message::Text(reply.to_string()));
                        }
                    }
                }
                let _ = ws.flush();
            }
            Ok(Message::Close(_)) => return Ok(()),
            Ok(_) => {}
            Err(tungstenite::Error::Io(e))
                if e.kind() == ErrorKind::WouldBlock || e.kind() == ErrorKind::TimedOut => {}
            Err(tungstenite::Error::ConnectionClosed) | Err(tungstenite::Error::AlreadyClosed) => {
                return Ok(())
            }
            Err(e) => return Err(e.to_string()),
        }
    }
}

/// Bounce a whole song offline and return the WAV. Same `Engine` as playback,
/// fed the same protocol messages, so plugins sound as they do live.
fn render_request(v: &serde_json::Value, sr: f64) -> Result<Vec<u8>, String> {
    let max_block = 512usize;
    let mut eng = Engine::new(sr as f32, max_block);
    let mut log = |line: String| println!("[edo-host] {line}");

    if let Some(list) = v.get("insts").and_then(|x| x.as_array()) {
        for item in list {
            let inst = ju(item, "inst");
            let id = item.get("plugin").and_then(|x| x.as_str()).unwrap_or("");
            if !id.is_empty() {
                let load_id = id.to_string();
                match shell::on_main(move || load_plugin(&load_id, sr, max_block)) {
                    Ok((mut plug, name)) => {
                        let state = item.get("state").and_then(|x| x.as_str()).unwrap_or("");
                        if !state.is_empty() {
                            plug.load_state(&b64_decode(state));
                        }
                        log(format!("bounce: '{name}' on instrument {inst}"));
                        eng.apply_cmd(Cmd::SetPlugin {
                            inst,
                            plugin: Some(plug),
                            name,
                        });
                    }
                    Err(e) => log(format!("bounce: {e}")),
                }
            }
            eng.apply_cmd(Cmd::Mix {
                inst,
                gain: jf(item, "gain"),
                pan: jf(item, "pan"),
            });
        }
    }
    eng.apply_cmd(Cmd::Master(jf(v, "master")));

    if let Some(events) = v.get("events").and_then(|x| x.as_array()) {
        for m in events {
            run_message(m, sr, max_block, &mut |cmd| eng.apply_cmd(cmd), &mut log);
        }
    }

    let seconds = v
        .get("seconds")
        .and_then(|x| x.as_f64())
        .unwrap_or(2.0)
        .clamp(0.5, 1800.0);
    eng.apply_cmd(Cmd::Start);
    let total = (seconds * sr) as usize + PREROLL_FRAMES as usize;
    let mut left = vec![0.0f32; total];
    let mut right = vec![0.0f32; total];
    let mut pos = 0usize;
    while pos < total {
        let n = max_block.min(total - pos);
        eng.render(&mut left[pos..pos + n], &mut right[pos..pos + n]);
        pos += n;
    }
    let skip = PREROLL_FRAMES as usize;
    let peak = left[skip..].iter().fold(0.0f32, |a, b| a.max(b.abs()));
    log(format!("bounce: {seconds:.2}s, peak {peak:.3}"));
    Ok(wav::stereo_16_bytes(
        sr as u32,
        &left[skip..],
        &right[skip..],
    ))
}

fn render_mode(
    out: &Path,
    seconds: f64,
    script: Option<&Path>,
    plugin: Option<&str>,
    sr: f64,
) -> Result<(), String> {
    let max_block = 512usize;
    let mut eng = Engine::new(sr as f32, max_block);
    let mut log = |line: String| println!("[edo-host] {line}");

    if let Some(id) = plugin {
        let (plug, name) = load_plugin(id, sr, max_block)?;
        println!("[edo-host] rendered with '{name}'");
        eng.apply_cmd(Cmd::SetPlugin {
            inst: 0,
            plugin: Some(plug),
            name,
        });
        eng.apply_cmd(Cmd::Mix {
            inst: 0,
            gain: 1.0,
            pan: 0.5,
        });
    }

    if let Some(path) = script {
        let text = std::fs::read_to_string(path).map_err(|e| format!("{path:?}: {e}"))?;
        let msgs: Vec<serde_json::Value> =
            serde_json::from_str(&text).map_err(|e| format!("script parse: {e}"))?;
        for m in msgs {
            run_message(&m, sr, max_block, &mut |cmd| eng.apply_cmd(cmd), &mut log);
        }
    }

    eng.apply_cmd(Cmd::Start);
    let total = (seconds * sr) as usize + PREROLL_FRAMES as usize;
    let mut l = vec![0.0f32; total];
    let mut r = vec![0.0f32; total];
    let mut pos = 0usize;
    while pos < total {
        let n = max_block.min(total - pos);
        eng.render(&mut l[pos..pos + n], &mut r[pos..pos + n]);
        pos += n;
    }
    let skip = PREROLL_FRAMES as usize;
    wav::write_stereo_16(out, sr as u32, &l[skip..], &r[skip..]).map_err(|e| e.to_string())?;

    let peak = l[skip..].iter().fold(0.0f32, |a, b| a.max(b.abs()));
    if let Some(p) = eng.insts[0].plugin.as_ref() {
        if peak <= 0.0001 {
            println!(
                "[edo-host] WARNING: plugin '{}' rendered silence (status {:#x}, {} calls)",
                p.name(),
                p.last_status(),
                p.renders()
            );
        } else {
            println!(
                "[edo-host] plugin '{}' rendered {} buffers, status {:#x}",
                p.name(),
                p.renders(),
                p.last_status()
            );
        }
    }
    println!(
        "[edo-host] wrote {:?} ({:.2}s, peak {:.3})",
        out, seconds, peak
    );
    Ok(())
}



/// Dump one plugin's parameters as JSON, optionally set one parameter first and
/// save the resulting opaque state (base64) for the project to store. This is
/// the fallback parameter sheet for the Blood app, which has no WebSocket
/// client in the UI process.
fn params_mode(
    id: String,
    state: String,
    set: Option<(u32, f32)>,
    state_out: Option<PathBuf>,
) -> Result<(), String> {
    if id.is_empty() {
        return Err("--params needs a plugin id".into());
    }
    let (mut plug, name) = load_plugin(&id, 48000.0, 512)?;
    if !state.is_empty() {
        plug.load_state(&b64_decode(&state));
    }
    if let Some((pid, value)) = set {
        match plug.set_parameter(pid, value) {
            Ok(v) => println!("[params] set {pid} = {v}"),
            Err(e) => eprintln!("[params] set {pid} failed: {e}"),
        }
    }
    let list = plug.parameters();
    println!(
        "{}",
        serde_json::to_string(&serde_json::json!({ "name": name, "params": list }))
            .unwrap_or_else(|_| "{}".into())
    );
    if let Some(path) = state_out {
        let encoded = b64_encode(&plug.save_state());
        std::fs::write(&path, encoded).map_err(|e| format!("write {}: {e}", path.display()))?;
    }
    Ok(())
}

/// Standalone plugin-editor process for the Blood app: load one saved plugin
/// into an offline engine, open its native editor window on the main thread,
/// and exit when the user closes that window. No audio device is opened.
fn editor_mode(id: String, state: String) -> Result<(), String> {
    if id.is_empty() {
        return Err("--editor needs a plugin id".into());
    }
    let sr = 48000.0f64;
    let max_block = 4096usize;
    shell::ensure_app();
    let (cmd_tx, cmd_rx) = rt::ring::<Box<Cmd>>(64);
    let (dead_tx, dead_rx) = rt::ring::<engine::Retired>(256);
    let mut engine = Engine::new(sr as f32, max_block);
    engine.attach_rings(cmd_rx, dead_tx);
    std::thread::Builder::new()
        .name("edo-recycle-editor".into())
        .spawn(move || {
            let mut dead = dead_rx;
            loop {
                let mut freed = 0;
                while let Some(value) = dead.pop() {
                    drop(value);
                    freed += 1;
                }
                if freed == 0 {
                    std::thread::sleep(Duration::from_millis(2));
                }
            }
        })
        .map_err(|e| format!("recycle thread: {e}"))?;
    let (mut plug, name) = load_plugin(&id, sr, max_block)?;
    if !state.is_empty() {
        plug.load_state(&b64_decode(&state));
    }
    engine.apply_cmd(Cmd::SetPlugin {
        inst: 0,
        plugin: Some(plug),
        name: name.clone(),
    });
    let shared = Arc::new(Shared::new(cmd_tx));
    let host = Box::into_raw(Box::new(Host {
        engine,
        shared: shared.clone(),
        recorder: None,
        scratch: vec![0.0; max_block],
    }));
    let host_ptr = SendPtr(host);
    let shared_ptr = SendPtr(Arc::as_ptr(&shared) as *mut Shared);
    let editors: Arc<std::sync::Mutex<std::collections::HashMap<usize, shell::editors::EditorWindow>>> =
        Arc::new(std::sync::Mutex::new(std::collections::HashMap::new()));
    let editors_bg = editors.clone();
    let worker = std::thread::Builder::new()
        .name("edo-editor-open".into())
        .spawn(move || {
            // Give the main thread time to enter the window loop before the
            // first on_main job is queued.
            std::thread::sleep(Duration::from_millis(180));
            let opened = match editors_bg.lock() {
                Ok(mut map) => editor_op(host_ptr, shared_ptr, &mut map, 0, 0, false),
                Err(_) => serde_json::json!({ "ok": false, "error": "editor list poisoned" }),
            };
            if !opened.get("ok").and_then(|x| x.as_bool()).unwrap_or(false) {
                let err = opened
                    .get("error")
                    .and_then(|x| x.as_str())
                    .unwrap_or("could not open editor")
                    .to_string();
                eprintln!("[edo-host] editor failed: {err}");
                shell::post_stop();
                return;
            }
            let size = format!(
                "{}x{}",
                opened.get("w").and_then(|x| x.as_u64()).unwrap_or(0),
                opened.get("h").and_then(|x| x.as_u64()).unwrap_or(0)
            );
            println!("[edo-host] editor running for '{name}' ({size}) — close the window to exit");
            loop {
                std::thread::sleep(Duration::from_millis(150));
                let alive = match editors_bg.lock() {
                    Ok(map) => map.get(&0).map(|w| w.alive.load(Ordering::Relaxed)).unwrap_or(false),
                    Err(_) => false,
                };
                if !alive {
                    break;
                }
            }
            if let Ok(mut map) = editors_bg.lock() {
                let _ = editor_op(host_ptr, shared_ptr, &mut map, 0, 0, true);
            }
            println!("[edo-host] editor closed");
            shell::post_stop();
        })
        .map_err(|e| format!("editor thread: {e}"))?;
    shell::run_main();
    let _ = worker.join();
    let _ = editors.lock().map(|mut map| map.clear());
    Ok(())
}

/// Record live hardware MIDI input for a fixed number of seconds into a
/// format-0 Standard MIDI File. Works without opening the audio device.
fn midi_take_mode(out: PathBuf, seconds: f64) -> Result<(), String> {
    let secs = if seconds > 0.1 { seconds.min(600.0) } else { 4.0 };
    midi::start();
    let mut cursor = midi::Cursor::new();
    let mut notes: Vec<(f64, f64, u8, u8)> = Vec::new();
    let mut open: Vec<Option<(f64, u8)>> = vec![None; 128];
    let start = Instant::now();
    let mut last_report = 0u64;
    loop {
        let elapsed = start.elapsed().as_secs_f64();
        for ev in cursor.take() {
            if ev.cc.is_some() {
                continue;
            }
            let t = (elapsed - 0.02).max(0.0);
            let n = (ev.note as usize).min(127);
            if !ev.up {
                let vel = (ev.vel.clamp(0.0, 1.0) * 127.0).round().clamp(1.0, 127.0) as u8;
                open[n] = Some((t, vel));
            } else if let Some((st, vel)) = open[n].take() {
                notes.push((st, (t - st).max(0.02), ev.note, vel));
            }
        }
        if elapsed >= secs {
            break;
        }
        let whole = elapsed as u64;
        if whole != last_report {
            last_report = whole;
            let msg = format!("[midi-take] recording {whole}/{secs:.0}s…");
            let _ = msg;
        }
        std::thread::sleep(Duration::from_millis(4));
    }
    for (i, slot) in open.iter().enumerate() {
        if let Some((st, vel)) = *slot {
            notes.push((st, (secs - st).max(0.02), i as u8, vel));
        }
    }
    // PPQ 480 at 120 BPM: one second is 960 ticks.
    let ticks_per_sec = 960.0f64;
    let mut events: Vec<(i64, u8, u8, u8)> = Vec::new();
    for (st, dur, note, vel) in &notes {
        let on = (*st * ticks_per_sec).round().max(0.0) as i64;
        let off = ((*st + *dur) * ticks_per_sec).round().max((on + 1) as f64) as i64;
        events.push((on, 1, *note, *vel));
        events.push((off, 0, *note, 0));
    }
    events.sort_by_key(|e| (e.0, e.1));
    let mut track: Vec<u8> = Vec::new();
    let put_var = |b: &mut Vec<u8>, mut v: u64| {
        let mut buf = [0u8; 4];
        let mut n = 0;
        buf[n] = (v % 128) as u8;
        n += 1;
        v /= 128;
        while v > 0 {
            buf[n] = ((v % 128) + 128) as u8;
            n += 1;
            v /= 128;
        }
        for i in (0..n).rev() {
            b.push(buf[i]);
        }
    };
    // Tempo 120 BPM.
    put_var(&mut track, 0);
    track.extend_from_slice(&[0xFF, 0x51, 0x03, 0x07, 0xA1, 0x20]);
    let mut last = 0i64;
    for (tick, kind, note, vel) in &events {
        put_var(&mut track, (*tick - last).max(0) as u64);
        last = *tick;
        if *kind == 1 {
            track.extend_from_slice(&[0x90, *note, *vel]);
        } else {
            track.extend_from_slice(&[0x80, *note, 0]);
        }
    }
    put_var(&mut track, 0);
    track.extend_from_slice(&[0xFF, 0x2F, 0x00]);
    let mut bytes: Vec<u8> = Vec::new();
    bytes.extend_from_slice(b"MThd");
    bytes.extend_from_slice(&6u32.to_be_bytes());
    bytes.extend_from_slice(&0u16.to_be_bytes());
    bytes.extend_from_slice(&1u16.to_be_bytes());
    bytes.extend_from_slice(&480u16.to_be_bytes());
    bytes.extend_from_slice(b"MTrk");
    bytes.extend_from_slice(&(track.len() as u32).to_be_bytes());
    bytes.extend_from_slice(&track);
    std::fs::write(&out, &bytes).map_err(|e| format!("write {}: {e}", out.display()))?;
    let devs = midi::names();
    let from = if devs.is_empty() {
        "no controller detected".to_string()
    } else {
        devs.join(", ")
    };
    println!(
        "[midi-take] wrote {}: {} notes in {:.1}s ({})",
        out.display(),
        notes.len(),
        secs,
        from
    );
    Ok(())
}

fn usage() {
    #[cfg(target_os = "macos")]
    println!("edo-host — native audio + plugin host (AU, CLAP, VST3, LADSPA) for Daruma");
    #[cfg(windows)]
    println!("edo-host — native audio + plugin host (CLAP, VST2, LADSPA) for Daruma");
    #[cfg(target_os = "linux")]
    println!("edo-host — native audio + plugin host (CLAP, LADSPA) for Daruma");
    println!();
    println!("  edo-host --serve [--port 8766] [--watch-parent [--parent-pid PID]]");
    println!("  edo-host --scan");
    println!("  edo-host --clap-paths | --clap-scan");
    println!("  edo-host --editor PLUGIN_ID [--state BASE64]");
    println!("  edo-host --midi-take OUT.mid [SECONDS]");
    println!("  edo-host --capture OUT.wav [--stop-file FILE] [--max-seconds N]");
    println!("  edo-host --params PLUGIN_ID [--state BASE64] [--set ID=VALUE] [--state-out FILE]");
    println!("  edo-host --render OUT.wav SECONDS [--plugin <au:… | clap:… | vst3:… | vst2:… | ladspa:…>] [--script events.json]");
}

fn main() {
    let args: Vec<String> = std::env::args().collect();
    let flag = |name: &str| -> Option<String> {
        args.iter()
            .position(|a| a == name)
            .and_then(|i| args.get(i + 1))
            .cloned()
    };

    let result = match args.get(1).map(|s| s.as_str()) {
        Some("--scan") | Some("--list-plugins") => {
            let list = scan_all();
            println!(
                "{}",
                serde_json::to_string_pretty(&list).unwrap_or_default()
            );
            let clap_n = list.iter().filter(|p| p.format == "CLAP").count();
            #[cfg(target_os = "macos")]
            {
                let au_n = list.iter().filter(|p| p.format == "AU").count();
                let vst3_n = list.iter().filter(|p| p.format.starts_with("VST3")).count();
                println!("[edo-host] {au_n} AU, {clap_n} CLAP, {vst3_n} VST3");
            }
            #[cfg(windows)]
            {
                let vst2_n = list.iter().filter(|p| p.format.starts_with("VST2")).count();
                println!("[edo-host] {clap_n} CLAP, {vst2_n} VST2");
            }
            #[cfg(all(unix, not(target_os = "macos")))]
            println!("[edo-host] {clap_n} CLAP");
            Ok(())
        }
        #[cfg(target_os = "macos")]
        Some("--vst3-layout") => {
            print!("{}", vst3::layout_report());
            Ok(())
        }
        Some("--plugin-host") => {
            let id = args.get(2).cloned().unwrap_or_default();
            sandbox::run_child(&id)
        }
        Some("--clap-probe") => {
            let path = args.get(2).cloned().unwrap_or_default();
            clap::probe_bundle(std::path::Path::new(&path));
            Ok(())
        }
        Some("--ladspa-probe") => {
            let path = args.get(2).cloned().unwrap_or_default();
            ladspa::probe_file(std::path::Path::new(&path));
            Ok(())
        }
        #[cfg(windows)]
        Some("--vst2-probe") => {
            let path = args.get(2).cloned().unwrap_or_default();
            vst2::probe_file(std::path::Path::new(&path));
            Ok(())
        }
        #[cfg(windows)]
        Some("--vst2-paths") => {
            for root in vst2::scan_roots() {
                println!("{}", root.display());
            }
            let list = vst2::scan();
            println!(
                "{}",
                serde_json::to_string_pretty(&list).unwrap_or_default()
            );
            Ok(())
        }
        Some("--ladspa-paths") => {
            for root in ladspa::scan_roots() {
                println!("{}", root.display());
            }
            let list = ladspa::scan();
            println!("{}", serde_json::to_string_pretty(&list).unwrap_or_default());
            Ok(())
        }
        Some("--dsp-bench") => {
            // A fixed load, timed: sixteen instruments each holding eight track
            // notes, rendered as fast as the CPU can. `DSP_BENCH_SAMPLE=1` sends
            // the same notes down the sample path with no buffer, which is the
            // per-voice work without any Plaits engine in it.
            let block = 512usize;
            let sr = 48_000.0f64;
            let mut eng = Engine::new(sr as f32, block);
            eng.apply_cmd(Cmd::Start);
            for inst in 0..engine::MAX_INST {
                for trk in 0..8 {
                    eng.apply_cmd(Cmd::Event(Ev {
                        at: 0,
                        kind: EvKind::NoteOn {
                            inst,
                            trk,
                            hz: 110.0 * (1.0 + (inst % 4) as f32) * (1.0 + 0.06 * trk as f32),
                            gate: 0,
                            vel: 0.8,
                            filt: None,
                            // `DSP_BENCH_SAMPLE=1` runs the same notes through
                            // the sample path with no buffer: envelope, filter
                            // and summing without any Plaits engine, which is
                            // how the per-voice split gets measured.
                            src: std::env::var_os("DSP_BENCH_SAMPLE").is_some(),
                            sample: None,
                            cut: None,
                            tune: None,
glide: 0.0,
                        mono: false,
                        },
                    }));
                }
            }
            let mut l = vec![0.0f32; block];
            let mut r = vec![0.0f32; block];
            for _ in 0..100 {
                eng.render(&mut l, &mut r);
            }
            let iters = 2000;
            let started = Instant::now();
            for _ in 0..iters {
                eng.render(&mut l, &mut r);
            }
            let elapsed = started.elapsed();
            let per = elapsed.as_secs_f64() / iters as f64;
            let audio = iters as f64 * block as f64 / sr;
            let rms = (l
                .iter()
                .chain(r.iter())
                .map(|v| (v * v) as f64)
                .sum::<f64>()
                / (2.0 * block as f64))
                .sqrt();
            println!(
                "dsp-bench: {} instruments × 8 tracks, {iters} blocks of {block}: {:.1} µs/block, {:.0}× realtime, rms {:.4}{}",
                engine::MAX_INST,
                per * 1e6,
                audio / elapsed.as_secs_f64(),
                rms,
                if std::env::var_os("DSP_BENCH_SAMPLE").is_some() { " (sample path, no Plaits)" } else { "" }
            );
            Ok(())
        }
        Some("--clap-paths") => {
            // What the scanner looks at, and what it found there: the first
            // thing to check on a machine whose plugins do not show up.
            for root in clap::scan_roots() {
                let shown = root.display();
                if root.is_dir() {
                    println!("{shown}");
                } else {
                    println!("{shown} (missing)");
                }
            }
            Ok(())
        }
        Some("--clap-scan") => {
            // The scan as the app runs it, so it can be timed without starting
            // the engine: probes run in parallel and each has a deadline.
            let roots = clap::scan_roots();
            eprintln!(
                "[clap] {} root(s): {}",
                roots.len(),
                roots
                    .iter()
                    .map(|r| r.display().to_string())
                    .collect::<Vec<_>>()
                    .join(", ")
            );
            let started = std::time::Instant::now();
            let list = clap::scan();
            eprintln!(
                "[clap] scan: {} plugins in {:?}",
                list.len(),
                started.elapsed()
            );
            println!(
                "{}",
                serde_json::to_string(&list).unwrap_or_else(|_| "[]".into())
            );
            Ok(())
        }
        #[cfg(target_os = "macos")]
        Some("--vst3-probe") => {
            let path = args.get(2).cloned().unwrap_or_default();
            let list = vst3::probe_bundle(std::path::Path::new(&path));
            println!(
                "{}",
                serde_json::to_string(&list).unwrap_or_else(|_| "[]".into())
            );
            Ok(())
        }
        Some("--plugin-probe") => {
            // The throwaway child: instantiate one plugin, release it, quit. A
            // crash here is the point — it lands in this process, not in the
            // host that is playing audio.
            let id = args.get(2).cloned().unwrap_or_default();
            let sr: f64 = args.get(3).and_then(|s| s.parse().ok()).unwrap_or(48000.0);
            let block: usize = args.get(4).and_then(|s| s.parse().ok()).unwrap_or(512);
            match instantiate_plugin(&id, sr, block) {
                Ok((_plugin, name)) => {
                    println!("##plugin-probe##ok '{name}'");
                    Ok(())
                }
                Err(e) => {
                    println!("##plugin-probe##refused: {e}");
                    std::process::exit(PROBE_REFUSED);
                }
            }
        }
        Some("--render") => {
            let out = args.get(2).cloned().unwrap_or_default();
            let seconds: f64 = args.get(3).and_then(|s| s.parse().ok()).unwrap_or(2.0);
            let script = flag("--script");
            let plugin = flag("--plugin");
            render_mode(
                Path::new(&out),
                seconds,
                script.as_deref().map(Path::new),
                plugin.as_deref(),
                48000.0,
            )
        }
        Some("--params") => {
            let id = args.get(2).cloned().unwrap_or_default();
            let state = flag("--state").unwrap_or_default();
            let set = flag("--set").and_then(|text| {
                let (a, b) = text.split_once('=')?;
                Some((a.trim().parse::<u32>().ok()?, b.trim().parse::<f32>().ok()?))
            });
            params_mode(id, state, set, flag("--state-out").map(PathBuf::from))
        }
        Some("--editor") => {
            let id = args.get(2).cloned().unwrap_or_default();
            editor_mode(id, flag("--state").unwrap_or_default())
        }
        Some("--midi-take") => {
            let out = PathBuf::from(args.get(2).cloned().unwrap_or_else(|| "take.mid".into()));
            let seconds: f64 = args.get(3).and_then(|s| s.parse().ok()).unwrap_or(4.0);
            midi_take_mode(out, seconds)
        }
        Some("--capture") => {
            let out = PathBuf::from(args.get(2).cloned().unwrap_or_else(|| "take.wav".into()));
            let stop = flag("--stop-file").map(PathBuf::from);
            let max_seconds: f64 = flag("--max-seconds")
                .and_then(|v| v.parse().ok())
                .unwrap_or(600.0);
            capture::run(&out, stop.as_deref(), max_seconds)
        }
        Some("--serve") | None => serve(
            flag("--port").and_then(|p| p.parse().ok()).unwrap_or(8766),
            args.iter().any(|a| a == "--watch-parent"),
            flag("--parent-pid").and_then(|p| p.parse().ok()),
            flag("--record").map(PathBuf::from),
        ),
        Some("--help") | Some("-h") => {
            usage();
            Ok(())
        }
        Some(other) => {
            usage();
            Err(format!("unknown mode {other}"))
        }
    };

    if let Err(e) = result {
        eprintln!("[edo-host] error: {e}");
        std::process::exit(1);
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_routes_message_keeps_only_forward_audio_edges() {
        let v: serde_json::Value = serde_json::from_str(
            r#"{
                "t": "routes", "on": true,
                "edges": [
                    {"from": "inst:0", "to": "inst:1", "gain": 0.5},
                    {"from": "inst:1", "to": "master", "gain": 1},
                    {"from": "inst:1", "to": "inst:0", "gain": 1},
                    {"from": "return:0", "to": "inst:0", "gain": 1},
                    {"from": "return:0", "to": "return:1", "gain": 0.7},
                    {"from": "inst:0", "to": "return:2", "gain": 0.25},
                    {"from": "nope", "to": "master", "gain": 1},
                    {"from": "master", "to": "master", "gain": 1}
                ]
            }"#,
        )
        .unwrap();
        let edges = parse_routes(&v);
        assert_eq!(edges.len(), 4, "kept {}", edges.len());
        let master = engine::MAX_INST + crate::synth::MAX_RETURN;
        assert!(edges.iter().any(|e| e.from == 0 && e.to == 1 && (e.gain - 0.5).abs() < 1e-6));
        assert!(edges.iter().any(|e| e.from == 1 && e.to == master));
        assert!(edges.iter().any(|e| e.from == engine::MAX_INST && e.to == engine::MAX_INST + 1));
        assert!(edges.iter().any(|e| e.from == 0 && e.to == engine::MAX_INST + 2));
        assert!(!edges.iter().any(|e| e.from == master));
    }

    /// The chain a note message carries: stages in order, plus the kijambiya's
    /// gate. This is the wire format the UI builds, so it is worth pinning.
    #[test]
    fn a_note_message_carries_the_whole_chain() {
        let v: serde_json::Value = serde_json::from_str(
            r#"{
                "stages": [
                    {"t": 1, "fc": 260, "res": 0.4, "mod": 0.5, "ph": 0.0, "rate": 8, "gain": 2.2},
                    {"t": 1, "fc": 900, "res": 0.4, "mod": 0.5, "ph": 0.333, "rate": 8, "gain": 2.2},
                    {"t": 0, "fc": 1800, "res": 0.25, "mod": 0, "ph": 0, "rate": 0, "gain": 1}
                ],
                "gate": {"rate": 8, "depth": 1, "steps": 85}
            }"#,
        )
        .unwrap();
        let chain = parse_filter(&v).expect("a chain");
        assert_eq!(chain.stages.len(), 3);
        assert_eq!(chain.stages[0].kind, 1);
        assert_eq!(chain.stages[2].cutoff, 1800.0);
        assert_eq!(chain.stages[2].kind, 0);
        let gate = chain.gate.expect("a gate");
        assert_eq!(gate.steps, 85);
        assert_eq!(gate.depth, 1.0);
        assert_eq!(gate.rate, 8.0);
    }

    /// Only a death quarantines a plugin. A clean load lets the real load run,
    /// and so does a refusal — that plugin gets to say why in its own words.
    /// Unix encodes a signal in the raw exit status; Windows does not, so this
    /// one is checked where the encoding exists.
    #[cfg(unix)]
    #[test]
    fn a_probe_quarantines_only_a_crash() {
        use std::os::unix::process::ExitStatusExt;
        assert!(probe_outcome(std::process::ExitStatus::from_raw(0)).is_none());
        assert!(probe_outcome(std::process::ExitStatus::from_raw(PROBE_REFUSED << 8)).is_none());
        // A panic exits with 101; a segfault or abort is a signal, with no code.
        assert!(probe_outcome(std::process::ExitStatus::from_raw(101 << 8)).is_some());
        let killed = probe_outcome(std::process::ExitStatus::from_raw(11)).expect("a crash");
        assert!(killed.contains("11"), "the signal is named: {killed}");
    }

    #[test]
    fn a_voice_off_the_wire_is_clamped() {
        // An engine index past the end would fail the port's own lookup, so the
        // wire is where it is made safe. The added AUX and low-pass gate controls
        // are clamped too, and an old voice keeps the port's gate defaults.
        let m = parse_model(&serde_json::json!({
            "engine": 99,
            "harmonics": 4.0,
            "morph": -2.0,
            "aux": 4.0,
            "decay": -2.0,
            "colour": 3.0
        }))
        .expect("a voice");
        assert_eq!(m.engine, 23);
        assert_eq!(m.harmonics, 1.0);
        assert_eq!(m.morph, 0.0);
        assert_eq!(m.aux, 1.0);
        assert_eq!(m.decay, 0.0);
        assert_eq!(m.colour, 1.0);
        let old = parse_model(&serde_json::json!({"engine": 8})).expect("an old voice");
        assert_eq!((old.aux, old.decay, old.colour), (0.0, 0.5, 0.5));
    }

    #[test]
    fn a_message_with_nothing_in_it_is_no_chain() {
        assert!(parse_filter(&serde_json::json!({})).is_none());
        assert!(parse_filter(&serde_json::json!({ "stages": [] })).is_none());
        assert!(parse_filter(&serde_json::json!(null)).is_none());
        // A chain that is only a gate still counts: the kijambiya can be a gate
        // with its bands out of the way.
        assert!(parse_filter(
            &serde_json::json!({ "gate": { "rate": 8, "depth": 1, "steps": 1 } })
        )
        .is_some());
    }

    #[test]
    fn numbers_off_the_wire_are_made_safe() {
        let v = serde_json::json!({
            "stages": [{ "t": 9, "fc": 1e9, "res": 9, "mod": 9, "ph": 9, "rate": 999, "gain": 0 }],
            "gate": { "rate": -1, "depth": 5, "steps": 999 }
        });
        let chain = parse_filter(&v).unwrap();
        let s = chain.stages[0];
        assert_eq!(s.kind, 8, "the response index is clamped to the last type");
        assert_eq!(s.cutoff, 20_000.0);
        assert_eq!(s.res, 0.97);
        assert_eq!(s.lfo, 1.0);
        assert_eq!(s.phase, 1.0);
        assert_eq!(s.rate, 40.0);
        assert_eq!(s.gain, 1.0, "a zero trim falls back to unity");
        let g = chain.gate.unwrap();
        assert_eq!(g.rate, 0.0);
        assert_eq!(g.depth, 1.0);
        assert_eq!(g.steps, 999u64 as u16);
    }

    #[test]
    fn the_new_controls_survive_the_wire() {
        // A negative sweep points the other way round the cycle, so it must not
        // be clamped to zero; keytrack, the filter envelope and a band's own
        // pattern length all have to arrive intact.
        let v = serde_json::json!({
            "stages": [{
                "t": 3,
                "fc": 900,
                "mod": -0.5,
                "track": 1.25,
                "env": { "a": 0.01, "d": 0.4, "s": 0.25, "r": 0.3, "amt": -0.75 },
                "gate": { "rate": 8, "depth": 1, "steps": 1, "len": 5, "shift": 2 },
                "group": 3,
                "pan": -0.6,
                "phaser": 0.4,
                "phaserRate": 1.5,
                "phaserFb": 0.2,
                "send": 0.35,
                "wave": 8,
                "bankLead": true,
                "outDry": 0.4,
                "outDryPan": -0.2,
                "outDryDuck": 0.6,
                "outMaster": 0.8,
                "outDelayTime": 0.2,
                "outDelayFeedback": 0.4,
                "outDelayPan": 0.5
            }]
        });
        let chain = parse_filter(&v).unwrap();
        let s = chain.stages[0];
        assert_eq!(s.kind, 3, "notch is a response the host knows");
        assert_eq!(s.lfo, -0.5, "a sweep may point down");
        assert_eq!(s.track, 1.25);
        let env = s.env.expect("a filter envelope");
        assert_eq!(env.a, 0.01);
        assert_eq!(env.d, 0.4);
        assert_eq!(env.s, 0.25);
        assert_eq!(env.r, 0.3);
        assert_eq!(env.amt, -0.75);
        let gate = s.gate.expect("a band gate");
        assert_eq!(gate.len, 5);
        assert_eq!(gate.shift, 2);
        assert_eq!(s.group, 3);
        assert_eq!(s.pan, -0.6);
        assert_eq!(s.phaser, 0.4);
        assert_eq!(s.phaser_rate, 1.5);
        assert_eq!(s.phaser_fb, 0.2);
        assert_eq!(s.send, 0.35);
        assert_eq!(s.wave, 8);
        assert!(s.bank_lead);
        assert_eq!(s.out_dry, 0.4);
        assert_eq!(s.out_dry_pan, -0.2);
        assert_eq!(s.out_dry_duck, 0.6);
        assert_eq!(s.out_master, 0.8);
        assert_eq!(s.out_delay_time, 0.2);
        assert_eq!(s.out_delay_feedback, 0.4);
        assert_eq!(s.out_delay_pan, 0.5);
    }
    #[test]
    fn a_sample_message_decodes_to_the_audio() {
        // `smp` carries interleaved 32-bit floats as base64: two stereo frames of
        // (0.5, -0.25) and (0.0, 1.0), pinned to the bytes the UI sends.
        let mut bytes = Vec::new();
        for v in [0.5f32, -0.25, 0.0, 1.0] {
            bytes.extend_from_slice(&v.to_le_bytes());
        }
        let msg = serde_json::json!({
            "t": "smp",
            "id": "kick",
            "rate": 44100.0,
            "ch": 2,
            "d": b64_encode(&bytes)
        });
        let mut seen: Vec<Cmd> = Vec::new();
        let mut log = |_: String| {};
        run_message(&msg, 48_000.0, 128, &mut |c| seen.push(c), &mut log);
        match seen.first() {
            Some(Cmd::Sample { id, sample }) => {
                assert_eq!(id, "kick");
                assert_eq!(sample.rate, 44100.0);
                assert_eq!(sample.ch, 2);
                assert_eq!(sample.frames(), 2);
                assert_eq!(sample.pcm[0], 0.5);
                assert_eq!(sample.pcm[1], -0.25);
                assert_eq!(sample.pcm[2], 0.0);
                assert_eq!(sample.pcm[3], 1.0);
            }
            _ => panic!("expected a sample command"),
        }
    }

    #[test]
    fn a_note_message_carries_glide_and_mono() {
        let msg = serde_json::json!({
            "t": "on",
            "inst": 0,
            "trk": 0,
            "hz": 440.0,
            "vel": 1.0,
            "at": 0,
            "glide": 2000.0,
            "mono": true
        });
        let mut seen: Vec<Cmd> = Vec::new();
        let mut log = |_: String| {};
        run_message(&msg, 48_000.0, 128, &mut |c| seen.push(c), &mut log);
        match seen.first() {
            Some(Cmd::Event(Ev {
                kind: EvKind::NoteOn { glide, mono, .. },
                ..
            })) => {
                assert!((*glide - 2000.0).abs() < 0.01);
                assert!(*mono);
            }
            _ => panic!("expected a note-on event"),
        }
        // The live sequencer nests mono in the instrument parameters.
        let live = serde_json::json!({
            "t": "on",
            "inst": 0,
            "trk": 0,
            "hz": 440.0,
            "vel": 1.0,
            "at": 0,
            "glide": 120.0,
            "p": {"mono": true}
        });
        let mut seen: Vec<Cmd> = Vec::new();
        run_message(&live, 48_000.0, 128, &mut |c| seen.push(c), &mut log);
        match seen.first() {
            Some(Cmd::Event(Ev {
                kind: EvKind::NoteOn { glide, mono, .. },
                ..
            })) => {
                assert!((*glide - 120.0).abs() < 0.01);
                assert!(*mono);
            }
            _ => panic!("expected a note-on event"),
        }
    }

    #[test]
    #[allow(clippy::approx_constant)]
    fn a_note_message_carries_the_sample_it_plays() {
        let msg = serde_json::json!({
            "t": "on",
            "inst": 1,
            "trk": 2,
            "hz": 440.0,
            "vel": 0.8,
            "at": 1234,
            "src": 1,
            "cut": 20000.0,
            "sample": {"id": "aaa", "ratio": 1.4142, "gain": 0.5, "start": 0.1, "end": 0.9, "loop": true, "loopStart": 0.2, "loopEnd": 0.8}
        });
        let mut seen: Vec<Cmd> = Vec::new();
        let mut log = |_: String| {};
        run_message(&msg, 48_000.0, 128, &mut |c| seen.push(c), &mut log);
        match seen.first().map(|c| c) {
            Some(Cmd::Event(Ev {
                kind: EvKind::NoteOn {
                    src, sample, cut, ..
                },
                ..
            })) => {
                assert!(*src, "the note must be marked as a sample note");
                assert_eq!(*cut, Some(20_000.0));
                let s = sample.as_ref().expect("a sample spec");
                assert_eq!(s.id, "aaa");
                assert!((s.ratio - 1.4142).abs() < 1e-3);
                // The window is fractions of the buffer, which is the form a
                // lane, a command byte and the LFO all speak.
                assert!(s.win.loop_on);
                assert!((s.win.start - 0.1).abs() < 1e-6, "start {}", s.win.start);
                assert!((s.win.end - 0.9).abs() < 1e-6, "end {}", s.win.end);
                assert!((s.win.loop_start - 0.2).abs() < 1e-6);
                assert!((s.win.loop_end - 0.8).abs() < 1e-6);
                // The zone's trim travels with the note, or a muted-adjacent
                // level would be a per-track fader move instead.
                assert!((s.gain - 0.5).abs() < 1e-6, "gain {}", s.gain);
            }
            _ => panic!("expected a note-on event"),
        }
    }

    #[test]
    fn a_track_filter_message_becomes_a_timed_step_event() {
        // An empty row's G/H/I/J command reaches the notes already sounding on
        // its track, so the message must carry the track, the instrument and the
        // whole chain, stamped with the row's frame.
        let msg = serde_json::json!({
            "t": "tfilt",
            "inst": 3,
            "trk": 2,
            "at": 960,
            "filt": {"stages": [{"t": 2, "fc": 300.0, "res": 0.2}]}
        });
        let mut seen: Vec<Cmd> = Vec::new();
        let mut log = |_: String| {};
        run_message(&msg, 48_000.0, 128, &mut |c| seen.push(c), &mut log);
        match seen.first() {
            Some(Cmd::Event(Ev {
                at,
                kind: EvKind::TrackChain { inst, trk, chain },
            })) => {
                assert_eq!(*at, 960);
                assert_eq!(*inst, 3);
                assert_eq!(*trk, 2);
                let chain = chain.as_ref().expect("a chain");
                assert_eq!(chain.stages.len(), 1);
                assert_eq!(chain.stages[0].kind, 2);
                assert!((chain.stages[0].cutoff - 300.0).abs() < 1e-6);
            }
            _ => panic!("tfilt did not become a track chain event"),
        }
    }

    #[test]
    fn an_automation_chain_message_becomes_a_timed_filter_event() {
        let msg = serde_json::json!({
            "t": "chain",
            "inst": 1,
            "at": 480,
            "filt": {"stages": [{"t": 0, "fc": 640.0, "res": 0.1}], "gate": null, "duck": null}
        });
        let mut seen: Vec<Cmd> = Vec::new();
        let mut log = |_: String| {};
        run_message(&msg, 48_000.0, 128, &mut |c| seen.push(c), &mut log);
        match seen.first() {
            Some(Cmd::Event(Ev {
                at,
                kind: EvKind::InstrumentChain { inst, filt },
            })) => {
                assert_eq!(*at, 480);
                assert_eq!(*inst, 1);
                let chain = filt.as_ref().expect("a chain");
                assert_eq!(chain.stages.len(), 1);
                assert!((chain.stages[0].cutoff - 640.0).abs() < 1e-6);
            }
            _ => panic!("timed chain did not become an instrument chain event"),
        }
    }

    #[test]
    fn an_automation_window_message_becomes_a_timed_window_event() {
        let msg = serde_json::json!({
            "t": "win", "inst": 0, "at": 960,
            "start": 0.25, "end": 0.75, "loop": true, "loopStart": 0.3, "loopEnd": 0.7
        });
        let mut seen: Vec<Cmd> = Vec::new();
        let mut log = |_: String| {};
        run_message(&msg, 48_000.0, 128, &mut |c| seen.push(c), &mut log);
        match seen.first() {
            Some(Cmd::Event(Ev {
                at,
                kind: EvKind::Window { inst, win },
            })) => {
                assert_eq!(*at, 960);
                assert_eq!(*inst, 0);
                assert!(win.loop_on);
                assert!((win.start - 0.25).abs() < 1e-6);
                assert!((win.end - 0.75).abs() < 1e-6);
                assert!((win.loop_start - 0.3).abs() < 1e-6);
                assert!((win.loop_end - 0.7).abs() < 1e-6);
            }
            _ => panic!("timed win did not become a window event"),
        }
    }

    #[test]
    fn a_zero_window_end_survives_parsing() {
        let msg = serde_json::json!({
            "t": "win", "inst": 0, "at": 480,
            "start": 0.0, "end": 0.0, "loop": false, "loopStart": 0.0, "loopEnd": 0.0
        });
        let mut seen: Vec<Cmd> = Vec::new();
        let mut log = |_: String| {};
        run_message(&msg, 48_000.0, 128, &mut |c| seen.push(c), &mut log);
        match seen.first() {
            Some(Cmd::Event(Ev {
                kind: EvKind::Window { win, .. },
                ..
            })) => {
                assert!(win.end <= 0.001, "a zero end grew to {}", win.end);
                assert!(win.loop_end <= 0.001, "a zero loop end grew to {}", win.loop_end);
            }
            _ => panic!("zero-end win did not become a window event"),
        }
        let old = serde_json::json!({"start": 0.0});
        let win = parse_window(&old);
        assert!(win.end > 0.99 && win.loop_end > 0.99, "a missing window stayed full");
    }

    #[test]
    fn a_pan_message_becomes_a_timed_pan_event() {
        let msg = serde_json::json!({
            "t": "pan", "trk": 1, "inst": 0, "v": 0.25, "at": 480
        });
        let mut seen: Vec<Cmd> = Vec::new();
        let mut log = |_: String| {};
        run_message(&msg, 48_000.0, 128, &mut |c| seen.push(c), &mut log);
        match seen.first() {
            Some(Cmd::Event(Ev {
                at,
                kind: EvKind::Pan { trk, pan },
            })) => {
                assert_eq!(*at, 480);
                assert_eq!(*trk, 1);
                assert!((pan - 0.25).abs() < 1e-6);
            }
            _ => panic!("timed pan did not become a pan event"),
        }
        let live = serde_json::json!({"t": "pan", "tr": 2, "pan": 1.0});
        seen.clear();
        run_message(&live, 48_000.0, 128, &mut |c| seen.push(c), &mut log);
        match seen.first() {
            Some(Cmd::Pan { trk, pan }) => {
                assert_eq!(*trk, 2);
                assert!((pan - 1.0).abs() < 1e-6);
            }
            _ => panic!("live pan did not become an immediate pan command"),
        }
    }

    #[test]
    fn an_oscillator_note_carries_no_sample() {
        let msg = serde_json::json!({
            "t": "on", "inst": 0, "trk": 0, "hz": 220.0, "vel": 1.0, "at": 0
        });
        let mut seen: Vec<Cmd> = Vec::new();
        let mut log = |_: String| {};
        run_message(&msg, 48_000.0, 128, &mut |c| seen.push(c), &mut log);
        match seen.first() {
            Some(Cmd::Event(Ev {
                kind: EvKind::NoteOn { src, sample, .. },
                ..
            })) => {
                assert!(!*src);
                assert!(sample.is_none());
            }
            _ => panic!("expected a note-on event"),
        }
    }

    #[test]
    fn a_tuning_message_becomes_a_tuning_command() {
        let msg = serde_json::json!({
            "t": "tuning", "rootHz": 261.6256, "periodCents": 1902.0,
            "divisions": 13, "steps": null
        });
        let mut seen: Vec<Cmd> = Vec::new();
        let mut log = |_: String| {};
        run_message(&msg, 48_000.0, 128, &mut |c| seen.push(c), &mut log);
        match seen.first() {
            Some(Cmd::Tuning(t)) => {
                assert_eq!(t.root_hz, 261.6256);
                assert_eq!(t.period_cents, 1902.0);
                assert_eq!(t.divisions, 13.0);
                assert!(t.steps.is_none());
            }
            _ => panic!("expected a tuning command"),
        }
        let msg = serde_json::json!({
            "t": "tuning", "rootHz": 200.0, "steps": [0, 700, 1100]
        });
        let mut seen: Vec<Cmd> = Vec::new();
        run_message(&msg, 48_000.0, 128, &mut |c| seen.push(c), &mut log);
        match seen.first() {
            Some(Cmd::Tuning(t)) => {
                assert_eq!(t.steps.as_deref(), Some(&[0.0, 700.0, 1100.0][..]));
                assert_eq!(t.period_cents, 1200.0);
                assert_eq!(t.divisions, 12.0);
            }
            _ => panic!("expected a tuning command"),
        }
        // A tuning without a root is ignored rather than resets the host.
        let mut seen: Vec<Cmd> = Vec::new();
        let msg = serde_json::json!({"t": "tuning", "divisions": 31});
        run_message(&msg, 48_000.0, 128, &mut |c| seen.push(c), &mut log);
        assert!(seen.is_empty());
    }

    #[test]
    fn a_scheduled_note_carries_its_degree_and_sample_pitch() {
        let msg = serde_json::json!({
            "t": "on", "inst": 0, "trk": 0, "hz": 220.0, "vel": 0.8,
            "at": 480, "deg": 24.0, "sampleRoot": 12.0, "sampleTune": 100.0
        });
        let mut seen: Vec<Cmd> = Vec::new();
        let mut log = |_: String| {};
        run_message(&msg, 48_000.0, 128, &mut |c| seen.push(c), &mut log);
        match seen.first() {
            Some(Cmd::Event(Ev {
                kind: EvKind::NoteOn { tune: Some(tune), .. },
                ..
            })) => {
                assert_eq!(tune.degree, 24.0);
                assert_eq!(tune.sample_root, Some(12.0));
                assert_eq!(tune.sample_tune, 100.0);
            }
            _ => panic!("expected a note-on with its degree"),
        }
        // A live note without a degree stays outside tuning retunes.
        let msg = serde_json::json!({"t": "on", "inst": 0, "trk": 0, "hz": 220.0, "vel": 1.0, "at": 0});
        let mut seen: Vec<Cmd> = Vec::new();
        run_message(&msg, 48_000.0, 128, &mut |c| seen.push(c), &mut log);
        match seen.first() {
            Some(Cmd::Event(Ev {
                kind: EvKind::NoteOn { tune, .. },
                ..
            })) => assert!(tune.is_none()),
            _ => panic!("expected a note-on"),
        }
    }

    #[test]
    fn a_chain_message_becomes_a_chain_command() {
        // The live-edit path: a knob move arrives as a "chain" message and must
        // reach the engine as Cmd::Chain with the parsed stages.
        let msg = serde_json::json!({
            "t": "chain",
            "inst": 2,
            "model": {"engine": 10, "harmonics": 0.25, "timbre": 0.75, "morph": 0.1},
            "vector": {"shape": 2, "params": [5, 0.5, 0.45, 0.75, 0.55, 0.3, 0.72]},
            "amp": {"a": 0.02, "d": 0.3, "s": 0.5, "r": 0.4, "cutoff": 1200.0, "res": 0.25},
            "filt": {
                "stages": [{"t": 0, "fc": 500, "res": 0.1, "mod": 0, "ph": 0, "rate": 0, "gain": 1}],
                "gate": null
            }
        });
        let mut seen: Vec<Cmd> = Vec::new();
        let mut log = |_: String| {};
        run_message(&msg, 48_000.0, 128, &mut |c| seen.push(c), &mut log);
        match seen.first() {
            Some(Cmd::Chain {
                inst,
                filt,
                model,
                vector,
                amp,
                ..
            }) => {
                assert_eq!(*inst, 2);
                // The Sound card travels with the chain, or its sliders would be
                // controls the host never hears.
                let amp = amp.expect("an amp spec");
                assert!((amp.a - 0.02).abs() < 1e-6, "attack {}", amp.a);
                assert!((amp.s - 0.5).abs() < 1e-6, "sustain {}", amp.s);
                assert!((amp.cutoff - 1200.0).abs() < 1e-3, "cutoff {}", amp.cutoff);
                let chain = filt.as_ref().expect("a chain");
                assert_eq!(chain.stages.len(), 1);
                assert_eq!(chain.stages[0].cutoff, 500.0);
                // The voice travels with the chain: the host plays the Plaits
                // engine the instrument's waveform asks for.
                let voice = model.expect("a voice");
                assert_eq!(voice.engine, 10);
                assert!((voice.harmonics - 0.25).abs() < 1e-6);
                assert!((voice.timbre - 0.75).abs() < 1e-6);
                // A Sternmull source rides the same push: losing it here would
                // silently fall back to the Plaits voice on every knob move.
                let vector = vector.expect("a vector source");
                assert_eq!(vector.shape, crate::vector::SHAPE_LINE_HORIZON);
                assert_eq!(vector.params[0], 5.0);
                assert!((vector.params[3] - 0.75).abs() < 1e-6);
                // The seventh Shape edge rides the chain; dropping it would
                // bring back the old fixed edge.
                assert!((vector.params[6] - 0.72).abs() < 1e-6);
            }
            _ => panic!("expected a chain command"),
        }
    }

    #[test]
    fn a_ps_message_becomes_a_live_paulstretch_command() {
        let msg = serde_json::json!({
            "t": "ps",
            "inst": 3,
            "key": "clip:2",
            "ps": {"stretch": 16, "freeze": true, "pitchOn": true, "pitchCents": -300}
        });
        let mut seen: Vec<Cmd> = Vec::new();
        let mut log = |_: String| {};
        run_message(&msg, 48_000.0, 128, &mut |c| seen.push(c), &mut log);
        match seen.first() {
            Some(Cmd::PaulStretch { inst, tag, ps }) => {
                assert_eq!(*inst, 3);
                assert_eq!(tag, "clip:2");
                let ps = ps.as_ref().expect("paulstretch settings");
                assert!((ps.stretch - 16.0).abs() < 1e-9);
                assert!(ps.freeze);
                assert!(ps.pitch_on);
                assert!((ps.pitch_cents + 300.0).abs() < 1e-6);
            }
            _ => panic!("expected a live PaulStretch command"),
        }
        // Null settings clear the stretcher on the tagged voices.
        let clear = serde_json::json!({"t": "ps", "inst": 3, "key": "clip:2", "ps": null});
        seen.clear();
        run_message(&clear, 48_000.0, 128, &mut |c| seen.push(c), &mut log);
        match seen.first() {
            Some(Cmd::PaulStretch { ps, .. }) => assert!(ps.is_none()),
            _ => panic!("expected a PaulStretch clear command"),
        }
    }

    #[test]
    fn a_sample_payload_carries_its_paulstretch_tag() {
        let v = serde_json::json!({"id": "s", "ratio": 1, "psKey": "zone:1"});
        let spec = parse_sample_spec(&v).expect("sample spec");
        assert_eq!(spec.ps_tag, "zone:1");
        let plain = serde_json::json!({"id": "s"});
        assert_eq!(parse_sample_spec(&plain).unwrap().ps_tag, "");
    }

    #[test]
    fn a_tempo_message_is_one_song_wide_command() {
        // Studio's Base BPM, the transport field and MIDI learn all change the
        // same song value; the host must hear it without a chain for every slot.
        let msg = serde_json::json!({"t": "tempo", "bpm": 101});
        let mut seen: Vec<Cmd> = Vec::new();
        let mut log = |_: String| {};
        run_message(&msg, 48_000.0, 128, &mut |c| seen.push(c), &mut log);
        match seen.first() {
            Some(Cmd::Tempo { bpm }) => assert!((bpm - 101.0).abs() < 1e-6),
            _ => panic!("expected a tempo command"),
        }
    }

    #[test]
    fn a_tempo_with_a_frame_is_a_transport_event() {
        // Bounce events are applied before `Start`, so a tempo-lane point only
        // reaches its row if it stays frame-stamped rather than taking effect
        // while the event list is loaded.
        let msg = serde_json::json!({"t": "tempo", "bpm": 84, "at": 960});
        let mut seen: Vec<Cmd> = Vec::new();
        let mut log = |_: String| {};
        run_message(&msg, 48_000.0, 128, &mut |c| seen.push(c), &mut log);
        match seen.first() {
            Some(Cmd::Event(Ev {
                at,
                kind: EvKind::Tempo { bpm },
            })) => {
                assert_eq!(*at, 960);
                assert!((bpm - 84.0).abs() < 1e-6);
            }
            _ => panic!("expected a frame-stamped tempo event"),
        }
    }

    #[test]
    fn a_bounce_keeps_the_line_source_and_its_tempo() {
        // The offline render is a fresh engine: without the vector chain and the
        // frame-zero tempo it would silently fall back to the Plaits voice and
        // 120 BPM, so the exported file would not be the song that was heard.
        let bounce = |bpm: f32| {
            let msg = serde_json::json!({
                "seconds": 0.6,
                "master": 0.9,
                "insts": [],
                "events": [
                    {"t": "tempo", "bpm": bpm, "at": 0},
                    {
                        "t": "chain",
                        "inst": 0,
                        "vector": {
                            "shape": 2,
                            "params": [5, 0.5, 0.45, 0.75, 0.55, 0.3, 0.88]
                        }
                    },
                    {
                        "t": "on",
                        "inst": 0,
                        "trk": 0,
                        "hz": 220,
                        "vel": 1,
                        "gate": 1,
                        "at": 0
                    },
                    {"t": "off", "inst": 0, "trk": 0, "gate": 1, "at": 24_000}
                ]
            });
            render_request(&msg, 48_000.0).expect("a bounce")
        };
        let slow = bounce(60.0);
        let fast = bounce(120.0);
        let audio = &slow[44..];
        assert!(audio.iter().any(|b| *b != 0), "the line source was silent");
        assert_ne!(slow, fast, "tempo did not reach the bounce");
    }

    #[test]
    fn a_chain_message_carries_its_sidechain() {
        // A duck alone is a chain: the device has no stages, so if the message's
        // `duck` were dropped the whole sidechain would vanish on the way in.
        let chain = parse_filter(&serde_json::json!({
            "stages": [],
            "duck": {
                "key": 17,
                "threshold": 0.03,
                "depth": 0.5,
                "attack": 0.005,
                "release": 0.2
            }
        }))
        .expect("a duck on its own is still a chain");
        let duck = chain.duck.expect("the duck was dropped");
        assert_eq!(duck.key, 17, "a return bus key is past the channels");
        assert!((duck.threshold - 0.03).abs() < 1e-6);
        assert!((duck.depth - 0.5).abs() < 1e-6);
        assert!((duck.release - 0.2).abs() < 1e-6);

        // A chain with no duck is not ducked, and an out-of-range key is clamped
        // into the table rather than read out of bounds.
        let plain = parse_filter(&serde_json::json!({
            "stages": [{"t": 0, "fc": 900, "res": 0.1}]
        }))
        .expect("a plain chain");
        assert!(plain.duck.is_none());
        let wild = parse_filter(&serde_json::json!({
            "stages": [],
            "duck": {"key": 9999, "depth": 1}
        }))
        .expect("a clamped duck is still a chain");
        let wild = wild.duck.expect("duck");
        assert!(
            (0..crate::synth::KEY_COUNT as i32).contains(&wild.key),
            "key {}",
            wild.key
        );
    }
}

/// Proof that the render path never touches the allocator. Gated behind
/// `RT_PROOF=1` and meant to be run with `--test-threads=1`: the counters are
/// process-wide, so another test running at the same time would be measured
/// too. It runs the engine's own drain and render, with commands queued the
/// way the UI queues them.
#[cfg(test)]
mod rt_proof {
    use super::*;
    use std::alloc::{GlobalAlloc, Layout, System};

    static ALLOCS: AtomicU64 = AtomicU64::new(0);
    static FREES: AtomicU64 = AtomicU64::new(0);

    struct Counting;

    unsafe impl GlobalAlloc for Counting {
        unsafe fn alloc(&self, layout: Layout) -> *mut u8 {
            ALLOCS.fetch_add(1, Ordering::Relaxed);
            unsafe { System.alloc(layout) }
        }
        unsafe fn dealloc(&self, ptr: *mut u8, layout: Layout) {
            FREES.fetch_add(1, Ordering::Relaxed);
            unsafe { System.dealloc(ptr, layout) }
        }
        unsafe fn realloc(&self, ptr: *mut u8, layout: Layout, new: usize) -> *mut u8 {
            ALLOCS.fetch_add(1, Ordering::Relaxed);
            unsafe { System.realloc(ptr, layout, new) }
        }
    }

    #[global_allocator]
    static ALLOCATOR: Counting = Counting;

    fn note(i: usize) -> Cmd {
        Cmd::Event(Ev {
            at: (i as i64) * 32,
            kind: EvKind::NoteOn {
                inst: i % 8,
                trk: i % 8,
                hz: 180.0 + (i as f32) * 7.0,
                gate: 0,
                vel: 0.8,
                filt: None,
                src: false,
                sample: None,
                cut: None,
                tune: None,
glide: 0.0,
            mono: false,
            },
        })
    }

    #[test]
    fn the_render_path_neither_allocates_nor_frees() {
        if std::env::var_os("RT_PROOF").is_none() {
            return;
        }
        let (mut tx, rx) = rt::ring::<Box<Cmd>>(1024);
        let (dead_tx, mut dead_rx) = rt::ring::<engine::Retired>(1024);
        let mut eng = Engine::new(48000.0, 64);
        eng.attach_rings(rx, dead_tx);
        eng.apply_cmd(Cmd::Start);
        let mut l = vec![0.0f32; 64];
        let mut r = vec![0.0f32; 64];

        // Warm-up: the first blocks build voices and settle the mix.
        for _ in 0..16 {
            eng.drain_ring();
            eng.render(&mut l, &mut r);
        }
        // Queue the way the UI does: from the other side of the ring.
        for i in 0..96 {
            assert!(tx.push(Box::new(note(i))).is_ok());
        }
        assert!(tx
            .push(Box::new(Cmd::TrackMix { tr: 0, gain: 0.4 }))
            .is_ok());
        assert!(tx
            .push(Box::new(Cmd::TrackAudible { tr: 1, on: false }))
            .is_ok());
        // (bisect)
        assert!(tx.push(Box::new(Cmd::Master(0.7))).is_ok());

        let allocs = ALLOCS.load(Ordering::SeqCst);
        let frees = FREES.load(Ordering::SeqCst);
        for _ in 0..300 {
            eng.drain_ring();
            eng.render(&mut l, &mut r);
        }
        let allocs_after = ALLOCS.load(Ordering::SeqCst);
        let frees_after = FREES.load(Ordering::SeqCst);
        // Only now does the UI side free what the audio thread handed back, in
        // the same batches the recycler thread uses.
        let mut freed = 0;
        while dead_rx.pop().is_some() {
            freed += 1;
        }
        eprintln!(
            "render path over 300 blocks: {} allocations, {} frees; {freed} values handed back",
            allocs_after - allocs,
            frees_after - frees
        );
        assert_eq!(allocs_after - allocs, 0, "the render path allocated");
        assert_eq!(frees_after - frees, 0, "the render path freed");
        assert!(freed > 0, "nothing came back to be freed");
    }
}

#[cfg(test)]
mod ps_parse_tests {
    use super::*;

    #[test]
    fn a_paulstretch_sample_payload_parses_every_control() {
        let v = serde_json::json!({
            "id": "s",
            "ratio": 1.0,
            "gain": 1.0,
            "ps": {
                "stretch": 32.5, "mode": 1, "windowSize": 2048, "window": 4,
                "onset": 0.5, "freeze": true,
                "pitchOn": true, "pitchCents": -300.0,
                "octaveOn": true, "octave": [0.1, 0.2, 0.3, 0.4, 0.5, 0.6],
                "freqShiftOn": true, "freqShift": 12.5,
                "harmonicsOn": true, "harmonics": {"freq": 220, "bandwidth": 30, "count": 8, "gauss": true},
                "tonalOn": true, "tonal": {"preserve": -0.25, "bandwidth": 0.4},
                "spreadOn": true, "spread": 0.6,
                "filterOn": true, "filter": {"low": 100, "high": 8000, "hdamp": 0.3, "stop": true},
                "compOn": true, "compPower": 0.7,
                "freeFilter": {"enabled": true, "smooth": 0.4, "cosine": true, "points": [[0, 0.25], [1, 0.75]]},
                "stretchCurve": {"enabled": true, "smooth": 0.0, "cosine": false, "points": [[0, 0.4], [1, 0.6]]},
                "binauralOn": true, "binauralMode": 2, "binauralMono": 0.25, "binauralHz": 8.0,
                "binauralCurve": {"enabled": true, "smooth": 0.0, "cosine": false, "points": [[0, 0.1], [1, 0.5]]}
            }
        });
        let spec = parse_sample_spec(&v).expect("sample spec");
        let ps = spec.ps.expect("paulstretch settings");
        assert_eq!(ps.stretch, 32.5);
        assert_eq!(ps.mode, 1);
        assert_eq!(ps.window_size, 2048);
        assert_eq!(ps.window, 4);
        assert_eq!(ps.onset, 0.5);
        assert!(ps.freeze);
        assert!(ps.pitch_on);
        assert_eq!(ps.pitch_cents, -300.0);
        assert!(ps.octave_on);
        assert_eq!(ps.octave, [0.1, 0.2, 0.3, 0.4, 0.5, 0.6]);
        assert!(ps.freq_shift_on);
        assert_eq!(ps.freq_shift, 12.5);
        assert!(ps.harmonics_on);
        assert_eq!(ps.harmonics.freq, 220.0);
        assert_eq!(ps.harmonics.count, 8);
        assert!(ps.harmonics.gauss);
        assert!(ps.tonal_on);
        assert_eq!(ps.tonal.preserve, -0.25);
        assert!(ps.spread_on);
        assert_eq!(ps.spread, 0.6);
        assert!(ps.filter_on);
        assert!(ps.filter.stop);
        assert_eq!(ps.filter.high, 8000.0);
        assert!(ps.comp_on);
        assert_eq!(ps.comp_power, 0.7);
        assert!(ps.free_filter.enabled && ps.free_filter.cosine);
        assert_eq!(ps.free_filter.smooth, 0.4);
        assert_eq!(ps.free_filter.points, vec![(0.0, 0.25), (1.0, 0.75)]);
        assert!(ps.stretch_curve.enabled);
        assert!(ps.binaural_on);
        assert_eq!(ps.binaural_mode, 2);
        assert_eq!(ps.binaural_mono, 0.25);
        assert_eq!(ps.binaural_hz, 8.0);
        assert!(ps.binaural_curve.enabled);
    }

    #[test]
    fn a_sample_without_paulstretch_stays_plain() {
        let v = serde_json::json!({"id": "s", "ratio": 1.0});
        let spec = parse_sample_spec(&v).expect("sample spec");
        assert!(spec.ps.is_none());
    }
}
