//! CLAP plugin hosting. CLAP is a pure C ABI, so it can be driven directly with
//! hand-written bindings (layouts taken from the official clap/*.h headers).
//!
//! The layout structs below mirror the C headers field for field: plugin code
//! reads them through raw pointers, so fields Rust never touches must stay.

use crate::au::PluginInfo;
use std::collections::HashMap;
use std::ffi::{c_char, c_void, CStr, CString};
use std::os::raw::c_int;
use std::path::{Path, PathBuf};
use std::sync::Mutex;

const RTLD_NOW: i32 = 0x2;
const RTLD_LOCAL: i32 = 0x4;

extern "C" {
    fn dlopen(path: *const c_char, mode: i32) -> *mut c_void;
    fn dlsym(handle: *mut c_void, name: *const c_char) -> *mut c_void;
    fn dlclose(handle: *mut c_void) -> i32;
    fn dlerror() -> *mut c_char;
}

/// Minimal dynamic-library handle: CLAP plugins export `clap_entry` as a struct
/// symbol, which dlopen/dlsym handles directly.
pub struct Dso(*mut c_void);

impl Dso {
    pub fn open(path: &Path) -> Result<Dso, String> {
        let c = CString::new(path.to_string_lossy().as_bytes()).map_err(|e| e.to_string())?;
        let h = unsafe { dlopen(c.as_ptr(), RTLD_NOW | RTLD_LOCAL) };
        if h.is_null() {
            let msg = unsafe {
                let e = dlerror();
                if e.is_null() {
                    "dlopen failed".to_string()
                } else {
                    CStr::from_ptr(e).to_string_lossy().into_owned()
                }
            };
            Err(msg)
        } else {
            Ok(Dso(h))
        }
    }

    pub fn sym(&self, name: &str) -> *mut c_void {
        let Ok(c) = CString::new(name) else {
            return std::ptr::null_mut();
        };
        unsafe { dlsym(self.0, c.as_ptr()) }
    }
}

impl Drop for Dso {
    fn drop(&mut self) {
        if !self.0.is_null() {
            unsafe { dlclose(self.0) };
        }
    }
}

/* ------------------------------------------------------------------- layouts */

const EVENT_NOTE_ON: u16 = 0;
const EVENT_NOTE_OFF: u16 = 1;
const EVENT_NOTE_EXPRESSION: u16 = 4;
const EVENT_PARAM_VALUE: u16 = 5;
const EVENT_MIDI: u16 = 10;

/// `clap_param_info.flags` bits used here. Params marked hidden are not for a
/// UI, and a read-only param cannot be a modulation destination.
const PARAM_IS_STEPPED: u32 = 1 << 0;
const PARAM_IS_HIDDEN: u32 = 1 << 2;
const PARAM_IS_READONLY: u32 = 1 << 3;

/// Note expression ids, from clap/events.h. Tuning is in semitones (the plugin
/// applies `100 * value` cents) and volume is a plain gain factor, 0..4.
const EXPRESSION_VOLUME: i32 = 0;
const EXPRESSION_PAN: i32 = 1;
const EXPRESSION_TUNING: i32 = 2;

/// `clap_note_dialect` bits: what a plugin's note port speaks.
const DIALECT_CLAP: u32 = 1 << 0;
const DIALECT_MIDI: u32 = 1 << 1;
const DIALECT_MIDI_MPE: u32 = 1 << 2;

/// What this host can speak. CLAP's own note events come first: they are the only
/// dialect with note ids and note expressions, which is where per-note tuning
/// and per-note level live.
const HOST_DIALECTS: u32 = DIALECT_CLAP | DIALECT_MIDI | DIALECT_MIDI_MPE;

#[repr(C)]
#[derive(Clone, Copy)]
pub struct ClapVersion {
    pub major: u32,
    pub minor: u32,
    pub revision: u32,
}

const CLAP_VERSION: ClapVersion = ClapVersion {
    major: 1,
    minor: 2,
    revision: 0,
};

#[repr(C)]
pub struct ClapEventHeader {
    pub size: u32,
    pub time: u32,
    pub space_id: u16,
    pub typ: u16,
    pub flags: u32,
}

#[repr(C)]
pub struct ClapEventNote {
    pub header: ClapEventHeader,
    pub note_id: i32,
    pub port_index: i16,
    pub channel: i16,
    pub key: i16,
    pub velocity: f64,
}

#[repr(C)]
pub struct ClapEventMidi {
    pub header: ClapEventHeader,
    pub port_index: u16,
    pub data: [u8; 3],
}

/// A note expression: a per-voice statement of tuning, pan, level or pressure,
/// addressed by the note id a note-on carried. Not cumulative — each event is
/// the value from now on.
#[repr(C)]
pub struct ClapEventNoteExpression {
    pub header: ClapEventHeader,
    pub expression_id: i32,
    pub note_id: i32,
    pub port_index: i16,
    pub channel: i16,
    pub key: i16,
    pub value: f64,
}

/// A host automation point. CLAP has no `set_value` call: the host sends this
/// event in `process`. Values are plain values from `clap_param_info`, not
/// normalised 0..1.
#[repr(C)]
pub struct ClapEventParamValue {
    pub header: ClapEventHeader,
    pub param_id: u32,
    pub cookie: *mut c_void,
    pub note_id: i32,
    pub port_index: i16,
    pub channel: i16,
    pub key: i16,
    pub value: f64,
}

/// `clap_param_info`: fixed-size strings and a plugin-owned cookie, so this
/// must stay a byte-for-byte C layout. The cookie is deliberately not cached;
/// a null cookie is valid and makes a later rescan safe.
#[repr(C)]
pub struct ClapParamInfo {
    pub id: u32,
    pub flags: u32,
    pub cookie: *mut c_void,
    pub name: [c_char; 256],
    pub module: [c_char; 1024],
    pub min_value: f64,
    pub max_value: f64,
    pub default_value: f64,
}

impl ClapParamInfo {
    fn zeroed() -> Self {
        unsafe { std::mem::zeroed() }
    }
}

/// `clap.params`: the plugin's parameter list and value accessors. `flush` is
/// accepted in the ABI but this host drives automation through `process`, where
/// sample-accurate ordering already exists.
#[repr(C)]
pub struct ClapPluginParams {
    pub count: Option<extern "C" fn(*const ClapPlugin) -> u32>,
    pub get_info: Option<extern "C" fn(*const ClapPlugin, u32, *mut ClapParamInfo) -> bool>,
    pub get_value: Option<extern "C" fn(*const ClapPlugin, u32, *mut f64) -> bool>,
    pub value_to_text: Option<extern "C" fn(*const ClapPlugin, u32, f64, *mut c_char, u32) -> bool>,
    pub text_to_value:
        Option<extern "C" fn(*const ClapPlugin, u32, *const c_char, *mut f64) -> bool>,
    pub flush:
        Option<extern "C" fn(*const ClapPlugin, *const ClapInputEvents, *const ClapOutputEvents)>,
}

/// clap.note-ports: what dialects a plugin's note port accepts.
#[repr(C)]
pub struct ClapNotePortInfo {
    pub id: u32,
    pub supported_dialects: u32,
    pub preferred_dialect: u32,
    pub name: [c_char; 256],
}

#[repr(C)]
pub struct ClapPluginNotePorts {
    pub count: Option<extern "C" fn(*const ClapPlugin, bool) -> u32>,
    pub get: Option<extern "C" fn(*const ClapPlugin, u32, bool, *mut ClapNotePortInfo) -> bool>,
}

#[repr(C)]
pub struct ClapHostNotePorts {
    pub supported_dialects: Option<extern "C" fn(*const ClapHost) -> u32>,
    pub rescan: Option<extern "C" fn(*const ClapHost, u32)>,
}

#[repr(C)]
pub struct ClapHostLog {
    pub log: Option<extern "C" fn(*const ClapHost, i32, *const c_char)>,
}

#[repr(C)]
pub struct ClapHostThreadCheck {
    pub is_main_thread: Option<extern "C" fn(*const ClapHost) -> bool>,
    pub is_audio_thread: Option<extern "C" fn(*const ClapHost) -> bool>,
}

#[repr(C)]
pub struct ClapHostLatency {
    pub changed: Option<extern "C" fn(*const ClapHost)>,
}

#[repr(C)]
pub struct ClapPluginLatency {
    pub get: Option<extern "C" fn(*const ClapPlugin) -> u32>,
}

#[repr(C)]
pub struct ClapInputEvents {
    pub ctx: *mut c_void,
    pub size: Option<extern "C" fn(*const ClapInputEvents) -> u32>,
    pub get: Option<extern "C" fn(*const ClapInputEvents, u32) -> *const ClapEventHeader>,
}

#[repr(C)]
pub struct ClapOutputEvents {
    pub ctx: *mut c_void,
    pub try_push: Option<extern "C" fn(*const ClapOutputEvents, *const ClapEventHeader) -> bool>,
}

#[repr(C)]
pub struct ClapAudioBuffer {
    pub data32: *mut *mut f32,
    pub data64: *mut *mut f64,
    pub channel_count: u32,
    pub latency: u32,
    pub constant_mask: u64,
}

#[repr(C)]
pub struct ClapProcess {
    pub steady_time: i64,
    pub frames_count: u32,
    pub transport: *const c_void,
    pub audio_inputs: *const ClapAudioBuffer,
    pub audio_outputs: *mut ClapAudioBuffer,
    pub audio_inputs_count: u32,
    pub audio_outputs_count: u32,
    pub in_events: *const ClapInputEvents,
    pub out_events: *const ClapOutputEvents,
}

#[repr(C)]
pub struct ClapPluginDescriptor {
    pub clap_version: ClapVersion,
    pub id: *const c_char,
    pub name: *const c_char,
    pub vendor: *const c_char,
    pub url: *const c_char,
    pub manual_url: *const c_char,
    pub support_url: *const c_char,
    pub version: *const c_char,
    pub description: *const c_char,
    pub features: *const *const c_char,
}

#[repr(C)]
pub struct ClapHost {
    pub clap_version: ClapVersion,
    pub host_data: *mut c_void,
    pub name: *const c_char,
    pub vendor: *const c_char,
    pub url: *const c_char,
    pub version: *const c_char,
    pub get_extension: Option<extern "C" fn(*const ClapHost, *const c_char) -> *const c_void>,
    pub request_restart: Option<extern "C" fn(*const ClapHost)>,
    pub request_process: Option<extern "C" fn(*const ClapHost)>,
    pub request_callback: Option<extern "C" fn(*const ClapHost)>,
}

#[repr(C)]
pub struct ClapPlugin {
    pub desc: *const ClapPluginDescriptor,
    pub plugin_data: *mut c_void,
    pub init: Option<extern "C" fn(*const ClapPlugin) -> bool>,
    pub destroy: Option<extern "C" fn(*const ClapPlugin)>,
    pub activate: Option<extern "C" fn(*const ClapPlugin, f64, u32, u32) -> bool>,
    pub deactivate: Option<extern "C" fn(*const ClapPlugin)>,
    pub start_processing: Option<extern "C" fn(*const ClapPlugin) -> bool>,
    pub stop_processing: Option<extern "C" fn(*const ClapPlugin)>,
    pub reset: Option<extern "C" fn(*const ClapPlugin)>,
    pub process: Option<extern "C" fn(*const ClapPlugin, *const ClapProcess) -> c_int>,
    pub get_extension: Option<extern "C" fn(*const ClapPlugin, *const c_char) -> *const c_void>,
    pub on_main_thread: Option<extern "C" fn(*const ClapPlugin)>,
}

#[repr(C)]
#[derive(Clone, Copy)]
pub struct ClapPluginEntry {
    pub clap_version: ClapVersion,
    pub init: Option<extern "C" fn(*const c_char) -> bool>,
    pub deinit: Option<extern "C" fn()>,
    pub get_factory: Option<extern "C" fn(*const c_char) -> *const c_void>,
}

#[repr(C)]
pub struct ClapPluginFactory {
    pub get_plugin_count: Option<extern "C" fn(*const ClapPluginFactory) -> u32>,
    pub get_plugin_descriptor:
        Option<extern "C" fn(*const ClapPluginFactory, u32) -> *const ClapPluginDescriptor>,
    pub create_plugin: Option<
        extern "C" fn(
            *const ClapPluginFactory,
            *const ClapHost,
            *const c_char,
        ) -> *const ClapPlugin,
    >,
}

/* ------------------------------------------------------------------ utilities */

/// Read a NUL-terminated string a plugin handed us, tolerating null and
/// non-UTF-8 text.
/// Does a CLAP descriptor's feature list contain one of its category tags?
unsafe fn has_feature(features: *const *const c_char, want: &str) -> bool {
    if features.is_null() {
        return false;
    }
    for i in 0..64 {
        let p = unsafe { *features.add(i) };
        if p.is_null() {
            return false;
        }
        if unsafe { CStr::from_ptr(p) }.to_string_lossy() == want {
            return true;
        }
    }
    false
}

fn cstr(p: *const c_char) -> String {
    if p.is_null() {
        return String::new();
    }
    unsafe { CStr::from_ptr(p) }.to_string_lossy().into_owned()
}

/// Read a fixed-size, optionally NUL-terminated C string without scanning past
/// the buffer. CLAP's parameter name and module are fixed arrays, and a plugin
/// that fills one completely is not required to leave a terminating byte.
fn fixed_cstr(buf: &[c_char]) -> String {
    let bytes: Vec<u8> = buf
        .iter()
        .take_while(|c| **c != 0)
        .map(|c| *c as u8)
        .collect();
    String::from_utf8_lossy(&bytes).into_owned()
}

fn clamp_f32(value: f64) -> f32 {
    value.clamp(f32::MIN as f64, f32::MAX as f64) as f32
}

const FACTORY_ID: &[u8] = b"clap.plugin-factory\0";

/* ------------------------------------------------------------------ scanning */

fn candidate_paths() -> Vec<PathBuf> {
    let mut out = Vec::new();
    let mut roots: Vec<PathBuf> = vec![
        PathBuf::from("/Library/Audio/Plug-Ins/CLAP"),
        PathBuf::from("/usr/local/lib/clap"),
    ];
    if let Some(home) = std::env::var_os("HOME") {
        roots.push(PathBuf::from(home).join("Library/Audio/Plug-Ins/CLAP"));
    }
    // Tests and portable installs can point the scanner somewhere else.
    if let Some(dirs) = std::env::var_os("EDO_CLAP_DIRS") {
        roots.extend(std::env::split_paths(&dirs));
    }
    for root in roots {
        let Ok(entries) = std::fs::read_dir(&root) else {
            continue;
        };
        for e in entries.flatten() {
            let path = e.path();
            let is_clap = |p: &Path| p.extension().map(|x| x == "clap").unwrap_or(false);
            if is_clap(&path) {
                out.push(path);
            } else if path.is_dir() {
                // Vendors such as u-he nest bundles one level down.
                if let Ok(inner) = std::fs::read_dir(&path) {
                    out.extend(inner.flatten().map(|c| c.path()).filter(|p| is_clap(p)));
                }
            }
        }
    }
    out
}

/// Resolve the loadable dylib inside a .clap bundle (or a bare file).
fn binary_in(path: &Path) -> Option<PathBuf> {
    if path.is_file() {
        return Some(path.to_path_buf());
    }
    std::fs::read_dir(path.join("Contents").join("MacOS"))
        .ok()?
        .flatten()
        .map(|e| e.path())
        .find(|p| p.is_file())
}

/// A bundle opened and initialised as far as its plugin factory.
struct ClapEntry {
    lib: Dso,
    entry: *const ClapPluginEntry,
    factory: *const ClapPluginFactory,
}

impl ClapEntry {
    fn open(bundle: &Path) -> Result<ClapEntry, String> {
        let bin = binary_in(bundle).ok_or("no binary in bundle")?;
        let lib = Dso::open(&bin).map_err(|e| format!("dlopen: {e}"))?;
        let sym = lib.sym("clap_entry");
        if sym.is_null() {
            return Err("clap_entry symbol missing".into());
        }
        let entry = sym as *const ClapPluginEntry;
        let path_c = CString::new(bin.to_string_lossy().as_bytes()).map_err(|e| e.to_string())?;
        let init = unsafe { (*entry).init }.ok_or("entry.init is null")?;
        if !init(path_c.as_ptr()) {
            return Err("entry init failed".into());
        }
        let get_factory = unsafe { (*entry).get_factory }.ok_or("entry.get_factory is null")?;
        let factory = get_factory(FACTORY_ID.as_ptr() as *const c_char);
        if factory.is_null() {
            return Err("no clap.plugin-factory".into());
        }
        Ok(ClapEntry {
            lib,
            entry,
            factory: factory as *const ClapPluginFactory,
        })
    }

    fn deinit(&self) {
        if let Some(deinit) = unsafe { (*self.entry).deinit } {
            deinit();
        }
    }
}

/// Prefix the probe child puts in front of its JSON, so a plugin that prints to
/// stdout while loading cannot corrupt the result.
const PROBE_TAG: &str = "##clap-probe##";

/// Enumerate every bundle, each in its own process: a plugin that crashes while
/// its factory initialises must not take the host down with it.
/// How long one bundle's probe may take before it is killed. A plugin that
/// hangs on load (Cardinal did) would otherwise hold the whole scan, and the
/// scan runs on the path to the first sound.
const PROBE_TIMEOUT: std::time::Duration = std::time::Duration::from_secs(10);

/// Probes run several at a time: each is a whole plugin load in a child process,
/// which is the slowest part of starting up, and they are independent.
const PROBE_THREADS: usize = 6;

enum Probe {
    List(Vec<PluginInfo>),
    Crashed,
    /// No answer: no probe output, a failure to start, or the deadline.
    Silent,
}

/// The plugin list a probe child printed, from its last tagged line.
fn parse_probe(text: &str) -> Option<Vec<PluginInfo>> {
    let line = text.lines().rev().find(|l| l.starts_with(PROBE_TAG))?;
    serde_json::from_str::<Vec<PluginInfo>>(&line[PROBE_TAG.len()..]).ok()
}

/// Run one bundle's probe in a child process, reading its output while it runs
/// and killing it at the deadline, so one bad plugin cannot stall the scan.
fn probe_one(exe: &Path, bundle: &Path) -> Probe {
    probe_one_with(exe, bundle, PROBE_TIMEOUT)
}

fn probe_one_with(exe: &Path, bundle: &Path, timeout: std::time::Duration) -> Probe {
    let child = std::process::Command::new(exe)
        .arg("--clap-probe")
        .arg(bundle)
        .stdout(std::process::Stdio::piped())
        .stderr(std::process::Stdio::null())
        .spawn();
    let mut child = match child {
        Ok(c) => c,
        Err(e) => {
            if std::env::var_os("EDO_VERBOSE").is_some() {
                eprintln!("[clap] {}: probe failed: {e}", bundle.display());
            }
            return Probe::Silent;
        }
    };
    let Some(stdout) = child.stdout.take() else {
        return Probe::Silent;
    };
    // The pipe is read on its own thread: a plugin that prints more than a pipe
    // buffer holds would otherwise block on write while we wait for it to exit.
    let reader = std::thread::spawn(move || {
        use std::io::Read;
        let mut text = String::new();
        let _ = std::io::BufReader::new(stdout).read_to_string(&mut text);
        text
    });
    let deadline = std::time::Instant::now() + timeout;
    loop {
        match child.try_wait() {
            Ok(Some(status)) => {
                let text = reader.join().unwrap_or_default();
                if !status.success() {
                    return Probe::Crashed;
                }
                return match parse_probe(&text) {
                    Some(list) => Probe::List(list),
                    None => {
                        if std::env::var_os("EDO_VERBOSE").is_some() {
                            eprintln!("[clap] {}: no probe output", bundle.display());
                        }
                        Probe::Silent
                    }
                };
            }
            Ok(None) if std::time::Instant::now() >= deadline => {
                let _ = child.kill();
                let _ = child.wait();
                eprintln!(
                    "[clap] {}: no answer in {:.1}s; its plugins are skipped",
                    bundle.display(),
                    timeout.as_secs_f64()
                );
                return Probe::Silent;
            }
            Ok(None) => std::thread::sleep(std::time::Duration::from_millis(20)),
            Err(_) => return Probe::Silent,
        }
    }
}

pub fn scan() -> Vec<PluginInfo> {
    let exe = std::env::current_exe().unwrap_or_default();
    let bundles = candidate_paths();
    let mut out = Vec::new();
    let mut crashed: Vec<PathBuf> = Vec::new();
    for batch in bundles.chunks(PROBE_THREADS) {
        let mut running = Vec::with_capacity(batch.len());
        for bundle in batch {
            let exe = exe.clone();
            let path = bundle.clone();
            running.push((
                path.clone(),
                std::thread::spawn(move || probe_one(&exe, &path)),
            ));
        }
        for (bundle, handle) in running {
            match handle.join() {
                Ok(Probe::List(mut list)) => out.append(&mut list),
                Ok(Probe::Crashed) => crashed.push(bundle),
                Ok(Probe::Silent) => {}
                Err(_) => crashed.push(bundle),
            }
        }
    }
    for bundle in &crashed {
        eprintln!(
            "[clap] {} crashed while scanning; its plugins were skipped",
            bundle.display()
        );
    }
    out.sort_by(|a, b| a.name.to_lowercase().cmp(&b.name.to_lowercase()));
    out.dedup_by(|a, b| a.id == b.id);
    out
}

/// Descriptors of one bundle, as JSON on stdout. Runs inside the probe child.
pub fn probe_bundle(bundle: &Path) {
    let list = describe_bundle(bundle);
    println!(
        "{PROBE_TAG}{}",
        serde_json::to_string(&list).unwrap_or_else(|_| "[]".into())
    );
}

fn describe_bundle(bundle: &Path) -> Vec<PluginInfo> {
    let verbose = std::env::var_os("EDO_VERBOSE").is_some();
    let mut out = Vec::new();
    {
        let entry = match ClapEntry::open(bundle) {
            Ok(e) => e,
            Err(e) => {
                if verbose {
                    eprintln!("[clap] {}: {e}", bundle.display());
                }
                return out;
            }
        };
        let factory = unsafe { &*entry.factory };
        if let (Some(count), Some(describe)) =
            (factory.get_plugin_count, factory.get_plugin_descriptor)
        {
            for i in 0..count(entry.factory) {
                let Some(desc) = (unsafe { describe(entry.factory, i).as_ref() }) else {
                    continue;
                };
                let id = cstr(desc.id);
                if id.is_empty() {
                    continue;
                }
                let name = cstr(desc.name);
                let vendor = cstr(desc.vendor);
                // Effects are listed apart from instruments so the chain can
                // offer them; the flag is what the plugin browser filters on.
                let effect = unsafe { has_feature(desc.features, "audio-effect") };
                out.push(PluginInfo {
                    id: format!("clap:{}|{id}", bundle.display()),
                    name: if name.is_empty() { id } else { name },
                    format: "CLAP".into(),
                    vendor: if vendor.is_empty() {
                        "Unknown".into()
                    } else {
                        vendor
                    },
                    effect,
                    editor_unsafe: false,
                });
            }
        }
        entry.deinit();
    }
    out
}

/* --------------------------------------------------------------- event arena */

/// Storage for the events handed to `process`: one aligned buffer plus the byte
/// offset of each event. Plugins read them through the vtable's `get`.
struct EventArena {
    buf: Vec<u64>,
    offsets: Vec<usize>,
    used: usize,
}

impl EventArena {
    fn new() -> Self {
        Self {
            // Large enough for a full 256-slot parameter ring plus the note
            // ring, so `push` never grows on the audio thread.
            buf: vec![0; 4096],
            offsets: Vec::with_capacity(512),
            used: 0,
        }
    }

    fn clear(&mut self) {
        self.offsets.clear();
        self.used = 0;
    }

    fn push<T>(&mut self, value: &T) {
        let bytes = std::mem::size_of::<T>();
        let start = self.used.div_ceil(8) * 8;
        let words = (start + bytes).div_ceil(8);
        if self.buf.len() < words {
            self.buf.resize(words, 0);
        }
        unsafe {
            std::ptr::copy_nonoverlapping(
                value as *const T as *const u8,
                (self.buf.as_mut_ptr() as *mut u8).add(start),
                bytes,
            );
        }
        self.offsets.push(start);
        self.used = start + bytes;
    }

    fn get(&self, i: usize) -> *const ClapEventHeader {
        match self.offsets.get(i) {
            Some(off) => unsafe {
                (self.buf.as_ptr() as *const u8).add(*off) as *const ClapEventHeader
            },
            None => std::ptr::null(),
        }
    }

    fn len(&self) -> usize {
        self.offsets.len()
    }
}

extern "C" fn in_events_size(list: *const ClapInputEvents) -> u32 {
    if list.is_null() {
        return 0;
    }
    let arena = unsafe { &*((*list).ctx as *const EventArena) };
    arena.len() as u32
}

extern "C" fn in_events_get(list: *const ClapInputEvents, index: u32) -> *const ClapEventHeader {
    if list.is_null() {
        return std::ptr::null();
    }
    let arena = unsafe { &*((*list).ctx as *const EventArena) };
    arena.get(index as usize)
}

/// Output events (parameter changes, note names) are accepted and dropped.
extern "C" fn out_events_try_push(
    _list: *const ClapOutputEvents,
    _event: *const ClapEventHeader,
) -> bool {
    true
}

/* --------------------------------------------------------------- host stubs */

thread_local! {
    /// True while this thread is inside a plugin's `process`: CLAP's audio thread
    /// is whichever thread is rendering, and the engine renders one instance at
    /// a time, so a flag is the honest answer to `is_audio_thread`.
    static IN_PROCESS: std::cell::Cell<bool> = const { std::cell::Cell::new(false) };
}

/// Run a call the spec marks `[audio-thread]` while this thread answers the
/// plugin's thread check as the audio thread. The engine already guarantees one
/// thread at a time in these calls; without the flag, plugins built on
/// clap-wrapper abort ("host called start_processing on the wrong thread").
fn as_audio_thread<T>(f: impl FnOnce() -> T) -> T {
    let previous = IN_PROCESS.with(|c| c.replace(true));
    let out = f();
    IN_PROCESS.with(|c| c.set(previous));
    out
}

/// Plugin logs go to stderr instead of nowhere: a plugin that refuses to load
/// for a reason usually says so through this extension.
extern "C" fn host_log(_: *const ClapHost, severity: i32, msg: *const c_char) {
    let debug = std::env::var_os("EDO_VERBOSE").is_some();
    if severity <= 0 && !debug {
        return;
    }
    let tag = match severity {
        0 => "debug",
        1 => "info",
        2 => "warn",
        3 => "error",
        4 => "fatal",
        5 => "host-misbehaving",
        6 => "plugin-misbehaving",
        _ => "log",
    };
    eprintln!("[clap {tag}] {}", cstr(msg));
}

extern "C" fn host_is_audio_thread(_: *const ClapHost) -> bool {
    IN_PROCESS.with(|f| f.get())
}

/// Everything that is not rendering is a control thread: the sidecar handles its
/// commands on one thread, and plugins only use this to assert where they are.
extern "C" fn host_is_main_thread(_: *const ClapHost) -> bool {
    !IN_PROCESS.with(|f| f.get())
}

extern "C" fn host_latency_changed(_: *const ClapHost) {}

extern "C" fn host_note_ports_dialects(_: *const ClapHost) -> u32 {
    HOST_DIALECTS
}

extern "C" fn host_note_ports_rescan(_: *const ClapHost, _flags: u32) {}

static HOST_LOG: ClapHostLog = ClapHostLog {
    log: Some(host_log),
};
static HOST_THREAD_CHECK: ClapHostThreadCheck = ClapHostThreadCheck {
    is_main_thread: Some(host_is_main_thread),
    is_audio_thread: Some(host_is_audio_thread),
};
static HOST_LATENCY: ClapHostLatency = ClapHostLatency {
    changed: Some(host_latency_changed),
};
static HOST_NOTE_PORTS: ClapHostNotePorts = ClapHostNotePorts {
    supported_dialects: Some(host_note_ports_dialects),
    rescan: Some(host_note_ports_rescan),
};

extern "C" fn host_get_extension(_: *const ClapHost, id: *const c_char) -> *const c_void {
    if id.is_null() {
        return std::ptr::null();
    }
    let name = unsafe { CStr::from_ptr(id) }.to_string_lossy();
    match name.as_ref() {
        "clap.log" => &HOST_LOG as *const ClapHostLog as *const c_void,
        "clap.thread-check" => &HOST_THREAD_CHECK as *const ClapHostThreadCheck as *const c_void,
        "clap.latency" => &HOST_LATENCY as *const ClapHostLatency as *const c_void,
        "clap.note-ports" => &HOST_NOTE_PORTS as *const ClapHostNotePorts as *const c_void,
        _ => std::ptr::null(),
    }
}
extern "C" fn host_request_restart(_: *const ClapHost) {}
extern "C" fn host_request_process(_: *const ClapHost) {}
extern "C" fn host_request_callback(_: *const ClapHost) {}

/// The dialect to use on a plugin's first note port: its own preference when this
/// host can speak it, otherwise the best dialect both of us support, CLAP's own
/// first. Zero when there is nothing in common (a MIDI2-only port), and then notes
/// go out the old way, as events with no note id.
fn choose_dialect(supported: u32, preferred: u32) -> u32 {
    let both = supported & HOST_DIALECTS;
    if preferred & both != 0 && preferred.count_ones() == 1 {
        return preferred;
    }
    for d in [DIALECT_CLAP, DIALECT_MIDI_MPE, DIALECT_MIDI] {
        if both & d != 0 {
            return d;
        }
    }
    0
}

/// Ask a deactivated plugin's note port 0 which dialect to speak. Zero when the
/// plugin has no note input at all, which leaves raw note events and MIDI both
/// ignored, exactly as before this extension existed.
fn detect_note_dialect(plugin: *const ClapPlugin) -> u32 {
    unsafe {
        let Some(get_ext) = (*plugin).get_extension else {
            return 0;
        };
        let ext = get_ext(plugin, b"clap.note-ports\0".as_ptr() as *const c_char);
        if ext.is_null() {
            return 0;
        }
        let ports = &*(ext as *const ClapPluginNotePorts);
        let (Some(count), Some(get)) = (ports.count, ports.get) else {
            return 0;
        };
        if count(plugin, true) == 0 {
            return 0;
        }
        let mut info = ClapNotePortInfo {
            id: 0,
            supported_dialects: 0,
            preferred_dialect: 0,
            name: [0; 256],
        };
        if !get(plugin, 0, true, &mut info) {
            return 0;
        }
        choose_dialect(info.supported_dialects, info.preferred_dialect)
    }
}

/// The plugin's reported latency in samples, read once it is active (the spec
/// only allows it to change during activation).
fn read_latency(plugin: *const ClapPlugin) -> u32 {
    unsafe {
        let Some(get_ext) = (*plugin).get_extension else {
            return 0;
        };
        let ext = get_ext(plugin, b"clap.latency\0".as_ptr() as *const c_char);
        if ext.is_null() {
            return 0;
        }
        let latency = &*(ext as *const ClapPluginLatency);
        latency.get.map(|get| get(plugin)).unwrap_or(0)
    }
}

/* --------------------------------------------------------- audio ports ext */

/// clap.audio-ports: how a plugin says what audio it takes and gives. The count
/// with `is_input = true` is what tells an effect from an instrument.
#[repr(C)]
pub struct ClapAudioPortInfo {
    pub id: u32,
    pub name: [c_char; 256],
    pub flags: u32,
    pub channel_count: u32,
    pub port_type: *const c_char,
    pub in_place_pair: u32,
}

#[repr(C)]
pub struct ClapPluginAudioPorts {
    pub count: Option<extern "C" fn(*const ClapPlugin, bool) -> u32>,
    pub get: Option<extern "C" fn(*const ClapPlugin, u32, bool, *mut ClapAudioPortInfo) -> bool>,
}

/* ---------------------------------------------------------------- instance */

/// One entry of the plugin's parameter list, cached on the main thread. Cookie
/// pointers are intentionally not stored: events with a null cookie are valid,
/// and cache entries survive a plugin rescan without becoming stale pointers.
#[derive(Clone)]
struct ClapParamMeta {
    id: u32,
    name: String,
    min: f64,
    max: f64,
    default: f64,
    writable: bool,
    stepped: bool,
}

#[derive(Clone, Copy)]
struct PendingParam {
    id: u32,
    value: f64,
}

pub struct ClapInstance {
    /// Kept alive so the plugin's code stays mapped until after `Drop` runs.
    _lib: Dso,
    _host: Box<ClapHost>,
    deinit: Option<extern "C" fn()>,
    plugin: *const ClapPlugin,
    bufs: [Vec<f32>; 2],
    arena: EventArena,
    steady: i64,
    pub name: String,
    pub last_status: i32,
    pub renders: u64,
    /// The plugin's `clap.gui` extension while an editor is open.
    gui: Option<*const ClapPluginGui>,
    /// Whether it declares an audio input port, which is what an insert needs.
    has_input: bool,
    /// The dialect chosen for note port 0, from `clap.note-ports`.
    note_dialect: u32,
    /// The plugin's `clap.params` extension, or null when it publishes no
    /// parameters. The pointer is owned by the plugin and lives as long as it.
    params: Option<*const ClapPluginParams>,
    /// Main-thread parameter metadata, built on the first UI request. The list
    /// is cached because a matrix route writes one id many times a second.
    param_meta: Mutex<Option<HashMap<u32, ClapParamMeta>>>,
    /// Parameter values waiting for the next process block. CLAP delivers
    /// automation as an event, so the control thread pushes and the audio
    /// thread pops: an SPSC ring, never a lock on the audio thread.
    pending_params: crate::rt::Producer<PendingParam>,
    param_queue: crate::rt::Consumer<PendingParam>,
    /// Latency the plugin reports, in samples.
    latency: u32,
    /// Note ids handed out. Ids never repeat within an instance.
    next_note_id: i32,
    /// Notes sounding through the CLAP dialect: channel, key, note id.
    active: Vec<(u8, u8, i32)>,
}

unsafe impl Send for ClapInstance {}

impl ClapInstance {
    pub fn load(full_id: &str, sr: f64, max_block: usize) -> Result<ClapInstance, String> {
        let rest = full_id.strip_prefix("clap:").ok_or("not a clap id")?;
        let (bundle, plugin_id) = rest.rsplit_once('|').ok_or("malformed clap id")?;
        let entry = ClapEntry::open(Path::new(bundle))?;

        let host = Box::new(ClapHost {
            clap_version: CLAP_VERSION,
            host_data: std::ptr::null_mut(),
            name: b"Daruma\0".as_ptr() as *const c_char,
            vendor: b"freebuff\0".as_ptr() as *const c_char,
            url: b"https://localhost\0".as_ptr() as *const c_char,
            version: b"0.1.0\0".as_ptr() as *const c_char,
            get_extension: Some(host_get_extension),
            request_restart: Some(host_request_restart),
            request_process: Some(host_request_process),
            request_callback: Some(host_request_callback),
        });

        let create = unsafe { (*entry.factory).create_plugin }.ok_or("create_plugin is null")?;
        let id_c = CString::new(plugin_id).map_err(|e| e.to_string())?;
        let plugin = create(entry.factory, &*host as *const ClapHost, id_c.as_ptr());
        if plugin.is_null() {
            return Err("create_plugin returned null".into());
        }
        let destroy = |plugin: *const ClapPlugin| unsafe { (*plugin).destroy.map(|d| d(plugin)) };

        let init_ok = unsafe { (*plugin).init }
            .map(|f| f(plugin))
            .unwrap_or(false);
        if !init_ok {
            destroy(plugin);
            return Err("plugin init failed".into());
        }
        // The note ports are read while the plugin is still deactivated, as the
        // spec asks: the dialect decides whether notes carry ids and expressions.
        let note_dialect = detect_note_dialect(plugin);
        let activated = match unsafe { (*plugin).activate } {
            Some(activate) => activate(plugin, sr, 1, max_block as u32),
            None => true,
        };
        if !activated {
            destroy(plugin);
            return Err("plugin activate failed".into());
        }
        if let Some(start) = unsafe { (*plugin).start_processing } {
            as_audio_thread(|| start(plugin));
        }

        let params = unsafe {
            (*plugin).get_extension.and_then(|get| {
                let ext = get(plugin, b"clap.params\0".as_ptr() as *const c_char);
                if ext.is_null() {
                    None
                } else {
                    Some(ext as *const ClapPluginParams)
                }
            })
        };
        let (pending_params, param_queue) = crate::rt::ring(256);

        let desc = unsafe { (*plugin).desc };
        let name = if desc.is_null() {
            String::new()
        } else {
            cstr(unsafe { (*desc).name })
        };

        // The audio-ports extension says whether this plugin can take audio in:
        // an effect does, an instrument does not, and only the former can host
        // in a chain.
        let has_input = unsafe {
            match (*plugin).get_extension {
                Some(get) => {
                    let ext = get(plugin, b"clap.audio-ports\0".as_ptr() as *const c_char);
                    if ext.is_null() {
                        false
                    } else {
                        let ports = &*(ext as *const ClapPluginAudioPorts);
                        ports.count.map(|c| c(plugin, true) > 0).unwrap_or(false)
                    }
                }
                None => false,
            }
        };

        let latency = read_latency(plugin);
        let deinit = unsafe { (*entry.entry).deinit };
        Ok(ClapInstance {
            _lib: entry.lib,
            _host: host,
            deinit,
            plugin,
            bufs: [vec![0.0; max_block], vec![0.0; max_block]],
            arena: EventArena::new(),
            steady: 0,
            name: if name.is_empty() {
                plugin_id.to_string()
            } else {
                name
            },
            last_status: 0,
            renders: 0,
            gui: None,
            has_input,
            note_dialect,
            params,
            param_meta: Mutex::new(None),
            pending_params,
            param_queue,
            latency,
            next_note_id: 0,
            active: Vec::new(),
        })
    }

    fn header<T>(typ: u16) -> ClapEventHeader {
        ClapEventHeader {
            size: std::mem::size_of::<T>() as u32,
            time: 0,
            space_id: 0,
            typ,
            flags: 0,
        }
    }

    fn note_event(&mut self, typ: u16, note_id: i32, ch: u8, key: u8, velocity: f64) {
        self.arena.push(&ClapEventNote {
            header: Self::header::<ClapEventNote>(typ),
            note_id,
            port_index: 0,
            channel: ch as i16,
            key: key as i16,
            velocity,
        });
    }

    /// True when the plugin takes CLAP note events with note ids and note
    /// expressions, which is what per-note tuning and per-note level need.
    pub fn per_note_notes(&self) -> bool {
        self.note_dialect == DIALECT_CLAP
    }

    /// The plugin's reported latency in samples, or zero when it reports none.
    pub fn latency(&self) -> u32 {
        self.latency
    }

    /// Current value of one parameter, read from the plugin. The sandbox uses
    /// it after a block to acknowledge the value the plugin actually holds.
    pub fn parameter_value(&self, id: u32) -> Option<f32> {
        let ext = self.ensure_param_meta()?;
        let cache = self.param_meta.lock().ok()?;
        let meta = cache.as_ref()?.get(&id).cloned()?;
        let get = unsafe { (*ext).get_value }?;
        let mut now = 0.0f64;
        (get(self.plugin, id, &mut now) && now.is_finite())
            .then(|| clamp_f32(now.clamp(meta.min, meta.max)))
    }

    /// Build the parameter list once, then borrow it for enumeration and
    /// writes. `count` and `get_info` are main-thread calls per the CLAP ABI;
    /// this host calls into plugins from its control thread only.
    fn ensure_param_meta(&self) -> Option<*const ClapPluginParams> {
        let ext = self.params?;
        let mut cache = self.param_meta.lock().ok()?;
        if cache.is_some() {
            return Some(ext);
        }
        let params = unsafe { &*ext };
        let count = params.count?;
        let get_info = params.get_info?;
        let n = count(self.plugin).min(4096);
        let mut list = HashMap::with_capacity(n as usize);
        for index in 0..n {
            let mut raw = ClapParamInfo::zeroed();
            if !get_info(self.plugin, index, &mut raw) {
                continue;
            }
            if raw.flags & PARAM_IS_HIDDEN != 0 {
                continue;
            }
            let (min, max) = (raw.min_value, raw.max_value);
            if !min.is_finite() || !max.is_finite() || max < min {
                continue;
            }
            let name = fixed_cstr(&raw.name);
            if name.is_empty() {
                continue;
            }
            let module = fixed_cstr(&raw.module);
            let name = if module.is_empty() {
                name
            } else {
                format!("{module} · {name}")
            };
            let default = if raw.default_value.is_finite() {
                raw.default_value.clamp(min, max)
            } else {
                min
            };
            list.insert(
                raw.id,
                ClapParamMeta {
                    id: raw.id,
                    name,
                    min,
                    max,
                    default,
                    writable: raw.flags & PARAM_IS_READONLY == 0,
                    stepped: raw.flags & PARAM_IS_STEPPED != 0,
                },
            );
        }
        *cache = Some(list);
        Some(ext)
    }

    /// Parameters the plugin exposes through `clap.params`, in the same shape
    /// the AU and VST3 controllers use. The list is empty, not an error, when a
    /// plugin publishes no parameter extension.
    pub fn parameters(&self) -> Vec<crate::au::AuParameter> {
        // A plugin can rescan its parameters after a preset or state change.
        // Enumerate on every list request, not once per instance, so the matrix
        // and the sheet never keep ids or ranges the plugin has retired.
        if let Ok(mut cache) = self.param_meta.lock() {
            *cache = None;
        }
        let Some(ext) = self.ensure_param_meta() else {
            return Vec::new();
        };
        let metas: Vec<ClapParamMeta> = match self.param_meta.lock() {
            Ok(cache) => cache
                .as_ref()
                .map(|list| list.values().cloned().collect())
                .unwrap_or_default(),
            Err(_) => return Vec::new(),
        };
        let get_value = unsafe { (*ext).get_value };
        let mut out = Vec::with_capacity(metas.len());
        for meta in metas {
            let mut value = meta.default;
            if let Some(get) = get_value {
                let mut now = 0.0f64;
                if get(self.plugin, meta.id, &mut now) && now.is_finite() {
                    value = now.clamp(meta.min, meta.max);
                }
            }
            out.push(crate::au::AuParameter {
                id: meta.id,
                name: meta.name,
                min: clamp_f32(meta.min),
                max: clamp_f32(meta.max),
                default: clamp_f32(meta.default),
                value: clamp_f32(value),
                writable: meta.writable,
                stepped: meta.stepped,
            });
        }
        out.sort_by(|a, b| a.name.to_lowercase().cmp(&b.name.to_lowercase()));
        out
    }

    /// Queue a plain parameter value for the next process block. CLAP has no
    /// direct setter: `clap_event_param_value` is the protocol.
    pub fn set_parameter(&mut self, id: u32, value: f32) -> Result<f32, String> {
        if !value.is_finite() {
            return Err(format!("parameter {id} got a non-finite value"));
        }
        self.ensure_param_meta()
            .ok_or_else(|| "plugin publishes no clap.params extension".to_string())?;
        let meta = match self.param_meta.lock() {
            Ok(cache) => cache
                .as_ref()
                .and_then(|list| list.get(&id))
                .cloned()
                .ok_or_else(|| format!("plugin has no parameter {id}"))?,
            Err(_) => return Err("the parameter list is poisoned".into()),
        };
        if !meta.writable {
            return Err(format!("parameter {id} is read-only"));
        }
        let mut value = (value as f64).clamp(meta.min, meta.max);
        if meta.stepped {
            // `CLAP_PARAM_IS_STEPPED` defines the integer conversion as a cast
            // (truncation), so follow the ABI rather than rounding to nearest.
            value = value.trunc().clamp(meta.min, meta.max);
        }
        self.pending_params
            .push(PendingParam { id, value })
            .map_err(|_| "the parameter queue is full".to_string())?;
        Ok(clamp_f32(value))
    }

    /// Move pending control-thread writes into the event list the plugin reads
    /// during `process`. Called on the audio thread before every block.
    fn queue_pending_params(&mut self) {
        while let Some(pending) = self.param_queue.pop() {
            self.arena
                .push(&Self::param_event(pending.id, pending.value));
        }
    }

    /// True while a control-thread write has not reached a process block. The
    /// engine uses it to wake a parked plugin for one block: CLAP has no setter
    /// outside `process`, so a parameter write must not wait for playback.
    pub fn has_pending_parameters(&self) -> bool {
        !self.pending_params.is_empty()
    }

    fn param_event(id: u32, value: f64) -> ClapEventParamValue {
        ClapEventParamValue {
            header: Self::header::<ClapEventParamValue>(EVENT_PARAM_VALUE),
            param_id: id,
            cookie: std::ptr::null_mut(),
            // A wildcard addresses the global parameter, not one voice.
            note_id: -1,
            port_index: -1,
            channel: -1,
            key: -1,
            value,
        }
    }

    fn push_expression(&mut self, note_id: i32, kind: i32, ch: u8, key: u8, value: f64) {
        self.arena.push(&ClapEventNoteExpression {
            header: Self::header::<ClapEventNoteExpression>(EVENT_NOTE_EXPRESSION),
            expression_id: kind,
            note_id,
            port_index: 0,
            channel: ch as i16,
            key: key as i16,
            value,
        });
    }

    /// A note in the CLAP dialect: its own id, its own tuning and its own level,
    /// so a microtonal degree and a per-track level reach the plugin as per-note
    /// expression rather than a channel bend and CC7 on a shared channel.
    ///
    /// False when the plugin only speaks MIDI: the caller then sends bend and
    /// channel volume, which is the only pitch path those dialects have.
    pub fn note_on_per_note(&mut self, ch: u8, key: u8, vel: f32, cents: f32, level: f32) -> bool {
        if !self.per_note_notes() {
            return false;
        }
        // Ids never repeat: a plugin may hold the voice after its note-off, and a
        // stale id would address the wrong voice.
        self.next_note_id = self.next_note_id.wrapping_add(1).max(1);
        let id = self.next_note_id;
        self.note_event(EVENT_NOTE_ON, id, ch, key, vel.clamp(0.0, 1.0) as f64);
        if cents.abs() > 0.001 {
            self.push_expression(id, EXPRESSION_TUNING, ch, key, (cents / 100.0) as f64);
        }
        if (level - 1.0).abs() > 0.001 {
            self.push_expression(
                id,
                EXPRESSION_VOLUME,
                ch,
                key,
                level.clamp(0.0001, 4.0) as f64,
            );
        }
        self.active.push((ch, key, id));
        true
    }

    /// Move one sounding note's expression without touching the other notes on
    /// its channel — the whole point of notes having ids. False when this plugin
    /// has no per-note path.
    pub fn note_expression(&mut self, ch: u8, key: u8, kind: i32, value: f64) -> bool {
        let id = self
            .active
            .iter()
            .find(|(c, k, _)| *c == ch && *k == key)
            .map(|(_, _, id)| *id);
        match id {
            Some(id) => {
                self.push_expression(id, kind, ch, key, value);
                true
            }
            None => false,
        }
    }

    /// Per-note tuning in cents, for a live retune or vibrato.
    pub fn note_tuning(&mut self, ch: u8, key: u8, cents: f32) -> bool {
        self.note_expression(ch, key, EXPRESSION_TUNING, (cents / 100.0) as f64)
    }

    /// Per-note level, as a plain gain factor (CLAP's volume expression).
    pub fn note_level(&mut self, ch: u8, key: u8, level: f32) -> bool {
        self.note_expression(ch, key, EXPRESSION_VOLUME, level.clamp(0.0, 4.0) as f64)
    }

    pub fn note_on(&mut self, ch: u8, key: u8, vel: f32) {
        self.note_event(EVENT_NOTE_ON, -1, ch, key, vel.clamp(0.0, 1.0) as f64);
    }

    pub fn note_off(&mut self, ch: u8, key: u8) {
        // A per-note plugin is released on the id its note-on carried; a MIDI
        // dialect one matches on port, channel and key.
        let id = self
            .active
            .iter()
            .rposition(|(c, k, _)| *c == ch && *k == key)
            .map(|i| self.active.remove(i).2)
            .unwrap_or(-1);
        self.note_event(EVENT_NOTE_OFF, id, ch, key, 0.0);
    }

    /// A pan expression on one sounding note, 0 left to 1 right.
    pub fn note_pan(&mut self, ch: u8, key: u8, pan: f32) -> bool {
        self.note_expression(ch, key, EXPRESSION_PAN, pan.clamp(0.0, 1.0) as f64)
    }

    /// Raw MIDI (pitch bend, CC and panic), which every CLAP synth accepts.
    pub fn midi(&mut self, data: [u8; 3]) {
        self.arena.push(&ClapEventMidi {
            header: Self::header::<ClapEventMidi>(EVENT_MIDI),
            port_index: 0,
            data,
        });
    }

    /// MPE Configuration Message as raw CC: channel 1 as the master, `members`
    /// member channels above it. Sent once, before the first note.
    pub fn mpe_start(&mut self, master: u8, members: u8) {
        let c = 0xB0 | (master & 0x0f);
        for msg in [
            [c, 101, 0],
            [c, 100, 6],
            [c, 6, members.min(15)],
            [c, 38, 0],
            [c, 101, 127],
            [c, 100, 127],
        ] {
            self.midi(msg);
        }
    }

    pub fn render(&mut self, frames: usize) {
        self.run_process(frames, None);
    }

    /// One block through the plugin. With `inputs`, the plugin reads that audio
    /// on its audio-ports input (which is what makes an effect an insert); its
    /// output always lands in `bufs`.
    fn run_process(&mut self, frames: usize, inputs: Option<[*const f32; 2]>) {
        let Some(process) = (unsafe { (*self.plugin).process }) else {
            return;
        };
        self.queue_pending_params();
        if self.bufs[0].len() < frames {
            self.bufs[0].resize(frames, 0.0);
            self.bufs[1].resize(frames, 0.0);
        }
        for b in self.bufs.iter_mut() {
            for s in b.iter_mut().take(frames) {
                *s = 0.0;
            }
        }

        let mut in_ptrs: [*mut f32; 2] = [std::ptr::null_mut(); 2];
        let mut in_audio = ClapAudioBuffer {
            data32: in_ptrs.as_mut_ptr(),
            data64: std::ptr::null_mut(),
            channel_count: 2,
            latency: 0,
            constant_mask: 0,
        };
        let mut audio_inputs_count = 0u32;
        if let Some([il, ir]) = inputs {
            in_ptrs = [il as *mut f32, ir as *mut f32];
            in_audio.data32 = in_ptrs.as_mut_ptr();
            audio_inputs_count = 1;
        }

        let mut ptrs: [*mut f32; 2] = [self.bufs[0].as_mut_ptr(), self.bufs[1].as_mut_ptr()];
        let mut out_audio = ClapAudioBuffer {
            data32: ptrs.as_mut_ptr(),
            data64: std::ptr::null_mut(),
            channel_count: 2,
            latency: 0,
            constant_mask: 0,
        };
        let in_events = ClapInputEvents {
            ctx: &mut self.arena as *mut EventArena as *mut c_void,
            size: Some(in_events_size),
            get: Some(in_events_get),
        };
        let out_events = ClapOutputEvents {
            ctx: std::ptr::null_mut(),
            try_push: Some(out_events_try_push),
        };
        let process_data = ClapProcess {
            steady_time: self.steady,
            frames_count: frames as u32,
            transport: std::ptr::null(),
            audio_inputs: if audio_inputs_count > 0 {
                &in_audio
            } else {
                std::ptr::null()
            },
            audio_outputs: &mut out_audio,
            audio_inputs_count,
            audio_outputs_count: 1,
            in_events: &in_events,
            out_events: &out_events,
        };

        IN_PROCESS.with(|f| f.set(true));
        let status = process(self.plugin, &process_data);
        IN_PROCESS.with(|f| f.set(false));
        self.last_status = status;
        self.renders += 1;
        self.steady += frames as i64;
        self.arena.clear();

        for b in self.bufs.iter_mut() {
            for s in b.iter_mut() {
                if !s.is_finite() {
                    *s = 0.0;
                }
            }
        }
    }

    pub fn buffers(&self) -> (&[f32], &[f32]) {
        (&self.bufs[0], &self.bufs[1])
    }

    /// True when the plugin declares an audio input port: it can sit in a chain.
    pub fn takes_input(&self) -> bool {
        self.has_input
    }

    /// Run one block of the instrument's audio through this effect. `l` and `r`
    /// go in and come back processed, so several can sit in a row.
    pub fn process_insert(&mut self, l: &mut [f32], r: &mut [f32]) -> bool {
        if !self.has_input {
            return false;
        }
        let frames = l.len().min(r.len());
        if frames == 0 {
            return true;
        }
        self.run_process(frames, Some([l.as_ptr(), r.as_ptr()]));
        l[..frames].copy_from_slice(&self.bufs[0][..frames]);
        r[..frames].copy_from_slice(&self.bufs[1][..frames]);
        true
    }

    pub fn reset(&mut self) {
        if let Some(reset) = unsafe { (*self.plugin).reset } {
            as_audio_thread(|| reset(self.plugin));
        }
        self.arena.clear();
        self.active.clear();
        while self.param_queue.pop().is_some() {
            // A reset starts from silence and panel values; stale knob writes
            // must not land on the first block after it.
        }
    }
}

impl Drop for ClapInstance {
    fn drop(&mut self) {
        unsafe {
            if let Some(stop) = (*self.plugin).stop_processing {
                as_audio_thread(|| stop(self.plugin));
            }
            if let Some(deactivate) = (*self.plugin).deactivate {
                deactivate(self.plugin);
            }
            if let Some(destroy) = (*self.plugin).destroy {
                destroy(self.plugin);
            }
        }
        if let Some(deinit) = self.deinit {
            deinit();
        }
        // `_lib` unloads after this body, once the plugin's own code is done.
    }
}

/* ------------------------------------------------------------ editor window */

#[repr(C)]
pub struct ClapWindow {
    pub api: *const c_char,
    /// Union of platform handles; all members are pointers, so cocoa lands here.
    pub cocoa: *mut c_void,
}

#[repr(C)]
pub struct ClapPluginGui {
    pub is_api_supported: Option<extern "C" fn(*const ClapPlugin, *const c_char, bool) -> bool>,
    pub get_preferred_api:
        Option<extern "C" fn(*const ClapPlugin, *mut *const c_char, *mut bool) -> bool>,
    pub create: Option<extern "C" fn(*const ClapPlugin, *const c_char, bool) -> bool>,
    pub destroy: Option<extern "C" fn(*const ClapPlugin)>,
    pub set_scale: Option<extern "C" fn(*const ClapPlugin, f64) -> bool>,
    pub get_size: Option<extern "C" fn(*const ClapPlugin, *mut u32, *mut u32) -> bool>,
    pub can_resize: Option<extern "C" fn(*const ClapPlugin) -> bool>,
    pub get_resize_hints: Option<extern "C" fn(*const ClapPlugin, *mut c_void) -> bool>,
    pub adjust_size: Option<extern "C" fn(*const ClapPlugin, *mut u32, *mut u32) -> bool>,
    pub set_size: Option<extern "C" fn(*const ClapPlugin, u32, u32) -> bool>,
    pub set_parent: Option<extern "C" fn(*const ClapPlugin, *const ClapWindow) -> bool>,
    pub set_transient: Option<extern "C" fn(*const ClapPlugin, *const ClapWindow) -> bool>,
    pub suggest_title: Option<extern "C" fn(*const ClapPlugin, *const c_char)>,
    pub show: Option<extern "C" fn(*const ClapPlugin) -> bool>,
    pub hide: Option<extern "C" fn(*const ClapPlugin) -> bool>,
}

impl ClapInstance {
    /// Create the plugin's GUI and parent it to an NSView.
    pub fn attach_editor(
        &mut self,
        parent: *mut c_void,
        _window: *mut c_void,
    ) -> Result<(u32, u32), crate::plugin::EditorError> {
        let get_extension = unsafe { (*self.plugin).get_extension }.ok_or("no get_extension")?;
        let ext = get_extension(self.plugin, b"clap.gui\0".as_ptr() as *const c_char);
        if ext.is_null() {
            return Err("plugin has no GUI (no clap.gui)".into());
        }
        let gui = ext as *const ClapPluginGui;
        let create = unsafe { (*gui).create }.ok_or("gui.create missing")?;
        let api = b"cocoa\0".as_ptr() as *const c_char;
        if !create(self.plugin, api, false) {
            return Err("plugin refused a cocoa GUI".into());
        }
        let win = ClapWindow { api, cocoa: parent };
        if let Some(set_parent) = unsafe { (*gui).set_parent } {
            if !set_parent(self.plugin, &win) {
                return Err("gui.set_parent failed".into());
            }
        }
        if let Some(show) = unsafe { (*gui).show } {
            show(self.plugin);
        }
        let (mut w, mut h) = (760u32, 520u32);
        if let Some(get_size) = unsafe { (*gui).get_size } {
            let (mut gw, mut gh) = (0u32, 0u32);
            if get_size(self.plugin, &mut gw, &mut gh) && gw > 0 && gh > 0 {
                w = gw;
                h = gh;
            }
        }
        self.gui = Some(gui);
        Ok((w, h))
    }

    pub fn resize_editor(&mut self, w: u32, h: u32) {
        if let Some(gui) = self.gui {
            if let Some(set_size) = unsafe { (*gui).set_size } {
                set_size(self.plugin, w, h);
            }
        }
    }

    pub fn detach_editor(&mut self) {
        let Some(gui) = self.gui.take() else { return };
        unsafe {
            if let Some(hide) = (*gui).hide {
                hide(self.plugin);
            }
            if let Some(destroy) = (*gui).destroy {
                destroy(self.plugin);
            }
        }
    }
}

/* ------------------------------------------------------------- plugin state */

#[repr(C)]
pub struct ClapOStream {
    pub ctx: *mut c_void,
    pub write: Option<extern "C" fn(*const ClapOStream, *const c_void, u64) -> i64>,
}

#[repr(C)]
pub struct ClapIStream {
    pub ctx: *mut c_void,
    pub read: Option<extern "C" fn(*const ClapIStream, *mut c_void, u64) -> i64>,
}

#[repr(C)]
pub struct ClapPluginState {
    pub save: Option<extern "C" fn(*const ClapPlugin, *const ClapOStream) -> bool>,
    pub load: Option<extern "C" fn(*const ClapPlugin, *const ClapIStream) -> bool>,
}

extern "C" fn clap_stream_write(stream: *const ClapOStream, buf: *const c_void, size: u64) -> i64 {
    if stream.is_null() || buf.is_null() {
        return 0;
    }
    let ctx = unsafe { (*stream).ctx as *mut Vec<u8> };
    if ctx.is_null() {
        return 0;
    }
    let bytes = unsafe { std::slice::from_raw_parts(buf as *const u8, size as usize) };
    unsafe { (*ctx).extend_from_slice(bytes) };
    size as i64
}

struct StreamReader<'a> {
    data: &'a [u8],
    pos: usize,
}

extern "C" fn clap_stream_read(stream: *const ClapIStream, buf: *mut c_void, size: u64) -> i64 {
    if stream.is_null() || buf.is_null() {
        return 0;
    }
    let ctx = unsafe { (*stream).ctx as *mut StreamReader };
    if ctx.is_null() {
        return 0;
    }
    let r = unsafe { &mut *ctx };
    let want = size as usize;
    let n = want.min(r.data.len().saturating_sub(r.pos));
    unsafe { std::ptr::copy_nonoverlapping(r.data.as_ptr().add(r.pos), buf as *mut u8, n) };
    r.pos += n;
    n as i64
}

impl ClapInstance {
    fn state_ext(&self) -> Option<*const ClapPluginState> {
        if self.plugin.is_null() {
            return None;
        }
        let get_extension = unsafe { (*self.plugin).get_extension }?;
        let ext = get_extension(self.plugin, b"clap.state\0".as_ptr() as *const c_char);
        if ext.is_null() {
            None
        } else {
            Some(ext as *const ClapPluginState)
        }
    }

    /// Ask the plugin to serialise itself through the clap.state extension.
    pub fn save_state(&mut self) -> Vec<u8> {
        let Some(ext) = self.state_ext() else {
            return Vec::new();
        };
        let Some(save) = (unsafe { (*ext).save }) else {
            return Vec::new();
        };
        let mut data: Vec<u8> = Vec::new();
        let stream = ClapOStream {
            ctx: &mut data as *mut Vec<u8> as *mut c_void,
            write: Some(clap_stream_write),
        };
        if save(self.plugin, &stream) {
            data
        } else {
            Vec::new()
        }
    }

    /// Hand previously saved bytes back to the plugin's clap.state extension.
    pub fn load_state(&mut self, bytes: &[u8]) -> bool {
        let Some(ext) = self.state_ext() else {
            return false;
        };
        let Some(load) = (unsafe { (*ext).load }) else {
            return false;
        };
        let mut reader = StreamReader {
            data: bytes,
            pos: 0,
        };
        let stream = ClapIStream {
            ctx: &mut reader as *mut StreamReader as *mut c_void,
            read: Some(clap_stream_read),
        };
        let loaded = load(self.plugin, &stream);
        if loaded {
            // A preset can rename, add or remove parameters. Re-enumerate on the
            // next UI request, and drop values already queued against the old
            // state so a stopped transport cannot overwrite the preset.
            if let Ok(mut cache) = self.param_meta.lock() {
                *cache = None;
            }
            while self.param_queue.pop().is_some() {}
        }
        loaded
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_dialect_is_chosen_from_what_both_sides_speak() {
        // The plugin's own preference wins whenever this host can speak it.
        assert_eq!(
            choose_dialect(DIALECT_CLAP | DIALECT_MIDI, DIALECT_CLAP),
            DIALECT_CLAP
        );
        assert_eq!(
            choose_dialect(DIALECT_CLAP | DIALECT_MIDI, DIALECT_MIDI),
            DIALECT_MIDI
        );
        assert_eq!(
            choose_dialect(DIALECT_CLAP | DIALECT_MIDI_MPE, DIALECT_MIDI_MPE),
            DIALECT_MIDI_MPE
        );
        // With no stated preference, CLAP's note events beat MPE, which beats
        // plain MIDI: ids and expressions are the reason to prefer them.
        assert_eq!(
            choose_dialect(DIALECT_MIDI | DIALECT_MIDI_MPE | DIALECT_CLAP, 0),
            DIALECT_CLAP
        );
        assert_eq!(
            choose_dialect(DIALECT_MIDI | DIALECT_MIDI_MPE, 0),
            DIALECT_MIDI_MPE
        );
        // A MIDI2-only port has nothing in common with us.
        assert_eq!(choose_dialect(1 << 3, 1 << 3), 0);
        assert_eq!(choose_dialect(0, 0), 0);
    }

    #[test]
    fn note_events_and_expressions_match_the_c_layout() {
        // The ABI is the whole contract: a wrong size is a plugin reading past
        // the event and a wrong offset is a wrong note.
        assert_eq!(std::mem::size_of::<ClapEventNote>(), 40);
        assert_eq!(std::mem::size_of::<ClapEventNoteExpression>(), 40);
        // 21 bytes of fields, rounded up to the header's 4-byte alignment.
        assert_eq!(std::mem::size_of::<ClapEventMidi>(), 24);
        // clap_event_param_value_t: the pointer in the middle forces 8-byte
        // alignment, and the plain value follows the four wildcard fields.
        assert_eq!(std::mem::size_of::<ClapEventParamValue>(), 56);
        assert_eq!(std::mem::offset_of!(ClapEventParamValue, param_id), 16);
        assert_eq!(std::mem::offset_of!(ClapEventParamValue, cookie), 24);
        assert_eq!(std::mem::offset_of!(ClapEventParamValue, value), 48);
        assert_eq!(std::mem::size_of::<ClapParamInfo>(), 1320);
        assert_eq!(std::mem::offset_of!(ClapParamInfo, name), 16);
        assert_eq!(std::mem::offset_of!(ClapParamInfo, module), 272);
        assert_eq!(std::mem::offset_of!(ClapParamInfo, min_value), 1296);
        assert_eq!(std::mem::size_of::<ClapNotePortInfo>(), 268);
        assert_eq!(std::mem::offset_of!(ClapEventNote, velocity), 32);
        assert_eq!(std::mem::offset_of!(ClapEventNoteExpression, value), 32);
        assert_eq!(
            std::mem::offset_of!(ClapEventNoteExpression, expression_id),
            16
        );
    }

    #[test]
    fn the_arena_hands_events_back_in_order_and_intact() {
        let mut arena = EventArena::new();
        arena.push(&ClapEventNote {
            header: ClapInstance::header::<ClapEventNote>(EVENT_NOTE_ON),
            note_id: 7,
            port_index: 0,
            channel: 2,
            key: 60,
            velocity: 0.5,
        });
        arena.push(&ClapEventNoteExpression {
            header: ClapInstance::header::<ClapEventNoteExpression>(EVENT_NOTE_EXPRESSION),
            expression_id: EXPRESSION_TUNING,
            note_id: 7,
            port_index: 0,
            channel: 2,
            key: 60,
            value: 0.3,
        });
        assert_eq!(arena.len(), 2);
        unsafe {
            let first = &*arena.get(0);
            assert_eq!((first.typ, first.size), (EVENT_NOTE_ON, 40));
            let second = &*arena.get(1);
            assert_eq!((second.typ, second.size), (EVENT_NOTE_EXPRESSION, 40));
            let expr = &*(arena.get(1) as *const ClapEventNoteExpression);
            assert_eq!(expr.expression_id, EXPRESSION_TUNING);
            assert_eq!(expr.note_id, 7);
            assert!((expr.value - 0.3).abs() < 1e-9);
            assert!(arena.get(2).is_null());
        }
    }

    #[test]
    fn the_arena_holds_a_full_parameter_and_note_ring_without_growing() {
        // A full parameter ring (256 x 56 bytes) plus a full note ring
        // (256 x 40) must fit the arena allocated with the instance: growing a
        // Vec inside `process` would allocate on the audio thread.
        let mut arena = EventArena::new();
        let cap = arena.buf.capacity();
        for _ in 0..256 {
            arena.push(&[0u64; 7]);
        }
        for _ in 0..256 {
            arena.push(&[0u64; 5]);
        }
        assert_eq!(arena.len(), 512);
        assert_eq!(
            arena.buf.capacity(),
            cap,
            "the arena grew on the audio thread"
        );
        assert_eq!(arena.offsets.capacity(), 512);
    }

    #[test]
    fn fixed_parameter_strings_never_run_past_the_buffer() {
        let mut full = [b'a' as c_char; 4];
        assert_eq!(fixed_cstr(&full), "aaaa");
        full[2] = 0;
        assert_eq!(fixed_cstr(&full), "aa");
        let empty = [0 as c_char; 4];
        assert_eq!(fixed_cstr(&empty), "");
    }

    #[test]
    fn a_probe_line_is_parsed_and_junk_is_ignored() {
        let line = format!(
            "something\n{PROBE_TAG}[{{\"id\":\"clap:/x|a\",\"name\":\"A\",\"format\":\"CLAP\",\"vendor\":\"V\",\"effect\":false}}]\n"
        );
        let list = parse_probe(&line).expect("the tagged line is a list");
        assert_eq!(list.len(), 1);
        assert_eq!(list[0].name, "A");
        assert!(parse_probe("no tagged line here").is_none());
        assert!(parse_probe(&format!("{PROBE_TAG}not json")).is_none());
        // A later tagged line wins: a probe may print diagnostics first.
        let two = format!("{PROBE_TAG}[]\n{PROBE_TAG}[{{\"id\":\"i\",\"name\":\"N\",\"format\":\"CLAP\",\"vendor\":\"V\",\"effect\":true}}]");
        assert_eq!(parse_probe(&two).map(|l| l.len()), Some(1));
    }

    #[test]
    fn the_host_answers_the_extensions_it_advertises() {
        let host = ClapHost {
            clap_version: CLAP_VERSION,
            host_data: std::ptr::null_mut(),
            name: b"t\0".as_ptr() as *const c_char,
            vendor: std::ptr::null(),
            url: std::ptr::null(),
            version: std::ptr::null(),
            get_extension: Some(host_get_extension),
            request_restart: Some(host_request_restart),
            request_process: Some(host_request_process),
            request_callback: Some(host_request_callback),
        };
        let h = &host as *const ClapHost;
        for name in [
            "clap.log",
            "clap.thread-check",
            "clap.latency",
            "clap.note-ports",
        ] {
            let c = CString::new(name).unwrap();
            let p = host_get_extension(h, c.as_ptr());
            assert!(!p.is_null(), "{name} was not offered");
        }
        let c = CString::new("clap.params").unwrap();
        assert!(host_get_extension(h, c.as_ptr()).is_null());
        // The dialects this host speaks are what note ports report back.
        let ports = unsafe {
            &*(host_get_extension(h, CString::new("clap.note-ports").unwrap().as_ptr())
                as *const ClapHostNotePorts)
        };
        assert_eq!(ports.supported_dialects.map(|f| f(h)), Some(HOST_DIALECTS));
        let check = unsafe {
            &*(host_get_extension(h, CString::new("clap.thread-check").unwrap().as_ptr())
                as *const ClapHostThreadCheck)
        };
        // Outside process, this thread is a control thread.
        assert_eq!(check.is_audio_thread.map(|f| f(h)), Some(false));
        assert_eq!(check.is_main_thread.map(|f| f(h)), Some(true));
    }

    /// Loads a real plugin and plays a note through the CLAP dialect, when
    /// `CLAP_LIVE_ID` names one. Gated because a machine need not have plugins.
    #[test]
    fn live_per_note_notes_reach_a_real_plugin() {
        let Ok(id) = std::env::var("CLAP_LIVE_ID") else {
            return;
        };
        let mut p = ClapInstance::load(&id, 48_000.0, 512).expect("the plugin loaded");
        // An experiment switch: force the old MIDI path on a plugin that also
        // speaks CLAP, to tell a plugin's own silence from a note-path problem.
        let force_midi = std::env::var_os("CLAP_FORCE_MIDI").is_some();
        eprintln!(
            "{}: dialect={:#b} per-note={} latency={} samples",
            p.name,
            p.note_dialect,
            p.per_note_notes(),
            p.latency()
        );
        let started = !force_midi && p.note_on_per_note(0, 60, 0.9, 25.0, 0.7);
        if !force_midi {
            assert_eq!(
                started,
                p.per_note_notes(),
                "note path agrees with the dialect"
            );
        }
        if !started {
            // A MIDI-dialect port gets the old path: bare note event, no ids.
            p.note_on(0, 60, 0.9);
        }
        let mut peak = 0.0f32;
        for _ in 0..96 {
            p.render(512);
            let (l, r) = p.buffers();
            for i in 0..512 {
                peak = peak.max(l[i].abs()).max(r[i].abs());
            }
        }
        eprintln!(
            "{}: peak {peak:.4} status={} renders={}",
            p.name, p.last_status, p.renders
        );
        // A retune of the sounding note, then its release.
        p.note_tuning(0, 60, 40.0);
        p.note_off(0, 60);
        for _ in 0..8 {
            p.render(512);
        }
        assert!(peak > 0.0001, "the plugin produced no audio for its note");
    }

    /// Enumerates a real plugin's `clap.params` extension and writes one value,
    /// when `CLAP_LIVE_ID` names one. Gated like the note test: a machine need
    /// not have plugins, but a plain `assert!` on the result keeps a plugin that
    /// claims parameters but returns a broken list from passing silently.
    #[test]
    fn live_clap_parameter_list_accepts_a_write() {
        let Ok(id) = std::env::var("CLAP_LIVE_ID") else {
            return;
        };
        let mut p = ClapInstance::load(&id, 48_000.0, 512).expect("the plugin loaded");
        let list = p.parameters();
        eprintln!("{}: {} exposed parameter(s)", p.name, list.len());
        let Some(target) = list.iter().find(|param| param.writable) else {
            eprintln!("{}: no writable parameters; nothing to write", p.name);
            return;
        };
        let span = target.max - target.min;
        let want = target.min + span * 0.25;
        let before = target.value;
        let got = p
            .set_parameter(target.id, want)
            .unwrap_or_else(|e| panic!("parameter {} refused: {e}", target.id));
        assert!(
            (got - want).abs() <= span.abs() * 0.01 + 1e-6,
            "{} did not accept the requested value: {got} vs {want}",
            target.name
        );
        // Read once before and once after a block: the first shows the value
        // is not applied on the control thread, the second that the queued
        // event reached the plugin.
        let immediate = p
            .parameters()
            .into_iter()
            .find(|param| param.id == target.id)
            .map(|param| param.value)
            .unwrap_or(got);
        eprintln!("{}: {} = {immediate} after set", p.name, target.name);
        p.render(512);
        let now = p
            .parameters()
            .into_iter()
            .find(|param| param.id == target.id)
            .map(|param| param.value)
            .expect("the written parameter is still listed");
        eprintln!("{}: {} = {now} after one block", p.name, target.name);
        assert!(now.is_finite());
        if span.abs() > 1e-6 && (want - before).abs() > span.abs() * 0.01 {
            assert!(
                (now - before).abs() > span.abs() * 0.001,
                "{} stayed at {before} after a write to {got}",
                target.name
            );
        }
    }

    #[test]
    fn a_probe_that_never_answers_is_killed() {
        // A stand-in host that hangs on load: the deadline has to end it, or one
        // plugin that wedges would hold the whole scan.
        let dir = std::env::temp_dir().join("daruma-clap-probe-deadline");
        std::fs::create_dir_all(&dir).unwrap();
        let script = dir.join("hang.sh");
        std::fs::write(&script, "#!/bin/sh\nsleep 30\n").unwrap();
        #[cfg(unix)]
        {
            use std::os::unix::fs::PermissionsExt;
            std::fs::set_permissions(&script, std::fs::Permissions::from_mode(0o755)).unwrap();
        }
        let started = std::time::Instant::now();
        let probe = probe_one_with(
            &script,
            Path::new("/nowhere"),
            std::time::Duration::from_millis(300),
        );
        assert!(
            matches!(probe, Probe::Silent),
            "a hanging probe is silent, not a plugin list"
        );
        assert!(
            started.elapsed() < std::time::Duration::from_secs(5),
            "the deadline did not end the probe: {:?}",
            started.elapsed()
        );
        let _ = std::fs::remove_dir_all(&dir);
    }
}
