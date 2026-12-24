//! VST2 hosting.
//!
//! VST2 is a flat C ABI: a DLL exports `VSTPluginMain` (or the older `main`)
//! which returns one `AEffect` struct full of function pointers and a host
//! callback. The struct layout and opcode numbers below are the public VST 2.4
//! ABI (`aeffect.h` / `aeffectx.h`).
//!
//! The host builds only use this module on Windows, where `VSTPluginMain` is a
//! Windows DLL export. On Linux the same Windows `edo-host.exe` runs under Wine
//! and loads the Windows VST2 DLLs through Wine, while the native Linux host
//! keeps its CLAP and LADSPA support. The module itself is platform-neutral
//! Rust over `Dso`, so its table-driven helpers are also compiled and tested on
//! the other platforms.

use crate::info::{AuParameter, PluginInfo};
use crate::plugin::EditorError;
use daruma_platform::dylib::Dso;
use std::cell::{Cell, RefCell};
use std::collections::HashSet;
use std::ffi::{c_char, c_void, CStr};
use std::path::{Path, PathBuf};
use std::ptr::null_mut;
use std::sync::atomic::{AtomicBool, AtomicU32, AtomicU64, Ordering};
use std::sync::{Arc, Mutex};

const EFFECT_MAGIC: i32 = 0x5673_7450; // 'VstP'

const PROBE_TAG: &str = "##vst2-probe##";
const PROBE_TIMEOUT: std::time::Duration = std::time::Duration::from_secs(15);
const MAX_PLUGIN_FILE_BYTES: isize = 16 * 1024 * 1024;
const MAX_SCAN_FILES: usize = 2000;
const MAX_MIDI_EVENTS: usize = 512;

/* -------------------------------------------------------------- ABI types */

const EFF_FLAGS_HAS_EDITOR: i32 = 1 << 0;
const EFF_FLAGS_PROGRAM_CHUNKS: i32 = 1 << 5;
const EFF_FLAGS_IS_SYNTH: i32 = 1 << 8;

const EFF_OPEN: i32 = 0;
const EFF_CLOSE: i32 = 1;
const EFF_GET_PARAM_LABEL: i32 = 6;
const EFF_GET_PARAM_NAME: i32 = 8;
const EFF_SET_SAMPLE_RATE: i32 = 10;
const EFF_SET_BLOCK_SIZE: i32 = 11;
const EFF_MAINS_CHANGED: i32 = 12;
const EFF_EDIT_GET_RECT: i32 = 13;
const EFF_EDIT_OPEN: i32 = 14;
const EFF_EDIT_CLOSE: i32 = 15;
const EFF_EDIT_IDLE: i32 = 19;
const EFF_STOP_PROCESS: i32 = 72;
const EFF_GET_CHUNK: i32 = 23;
const EFF_SET_CHUNK: i32 = 24;
const EFF_PROCESS_EVENTS: i32 = 25;
const EFF_GET_PLUG_CATEGORY: i32 = 35;
const EFF_GET_EFFECT_NAME: i32 = 45;
const EFF_GET_VENDOR_STRING: i32 = 47;
const EFF_GET_PRODUCT_STRING: i32 = 48;
const EFF_SET_PROCESS_PRECISION: i32 = 77;

const PLUG_CATEG_SYNTH: i32 = 2;
const PLUG_CATEG_GENERATOR: i32 = 11;

const VST_VERSION: isize = 2400;

const AM_AUTOMATE: i32 = 0;
const AM_VERSION: i32 = 1;
const AM_CURRENT_ID: i32 = 2;
const AM_IDLE: i32 = 3;
const AM_GET_TIME: i32 = 7;
const AM_PROCESS_EVENTS: i32 = 8;
const AM_IO_CHANGED: i32 = 13;
const AM_SIZE_WINDOW: i32 = 15;
const AM_GET_SAMPLE_RATE: i32 = 16;
const AM_GET_BLOCK_SIZE: i32 = 17;
const AM_GET_INPUT_LATENCY: i32 = 18;
const AM_GET_OUTPUT_LATENCY: i32 = 19;
const AM_GET_CURRENT_PROCESS_LEVEL: i32 = 23;
const AM_GET_AUTOMATION_STATE: i32 = 24;
const AM_GET_VENDOR_STRING: i32 = 32;
const AM_GET_PRODUCT_STRING: i32 = 33;
const AM_GET_VENDOR_VERSION: i32 = 34;
const AM_CAN_DO: i32 = 37;
const AM_GET_LANGUAGE: i32 = 38;
const AM_UPDATE_DISPLAY: i32 = 42;
const AM_BEGIN_EDIT: i32 = 43;
const AM_END_EDIT: i32 = 44;

const TIME_TRANSPORT_PLAYING: i32 = 1 << 1;
const TIME_PPQ_VALID: i32 = 1 << 9;
const TIME_TEMPO_VALID: i32 = 1 << 10;
const TIME_BARS_VALID: i32 = 1 << 11;
const TIME_TIMESIG_VALID: i32 = 1 << 13;

type AudioMasterProc = unsafe extern "C" fn(
    *mut AEffect,
    i32,
    i32,
    isize,
    *mut c_void,
    f32,
) -> isize;
type DispatcherProc = unsafe extern "C" fn(
    *mut AEffect,
    i32,
    i32,
    isize,
    *mut c_void,
    f32,
) -> isize;
type ProcessProc = unsafe extern "C" fn(*mut AEffect, *const *mut f32, *mut *mut f32, i32);
type ProcessDoubleProc = unsafe extern "C" fn(*mut AEffect, *const *mut f64, *mut *mut f64, i32);
type SetParameterProc = unsafe extern "C" fn(*mut AEffect, i32, f32);
type GetParameterProc = unsafe extern "C" fn(*mut AEffect, i32) -> f32;
type VstMainProc = unsafe extern "C" fn(AudioMasterProc) -> *mut AEffect;

/// The one struct the host and a VST2 DLL share. Field order and pointer widths
/// are the ABI.
#[repr(C)]
pub struct AEffect {
    pub magic: i32,
    pub dispatcher: Option<DispatcherProc>,
    pub process: Option<ProcessProc>,
    pub set_parameter: Option<SetParameterProc>,
    pub get_parameter: Option<GetParameterProc>,
    pub num_programs: i32,
    pub num_params: i32,
    pub num_inputs: i32,
    pub num_outputs: i32,
    pub flags: i32,
    pub resvd1: isize,
    pub resvd2: isize,
    pub initial_delay: i32,
    pub real_qualities: i32,
    pub off_qualities: i32,
    pub io_ratio: f32,
    pub object: *mut c_void,
    pub user: *mut c_void,
    pub unique_id: i32,
    pub version: i32,
    pub process_replacing: Option<ProcessProc>,
    pub process_double_replacing: Option<ProcessDoubleProc>,
    pub future: [u8; 56],
}

#[repr(C)]
#[derive(Clone, Copy, Debug, Default)]
pub struct ERect {
    pub top: i16,
    pub left: i16,
    pub bottom: i16,
    pub right: i16,
}

#[repr(C)]
#[derive(Clone, Copy)]
struct VstMidiEvent {
    typ: i32,
    byte_size: i32,
    delta_frames: i32,
    flags: i32,
    note_length: i32,
    note_offset: i32,
    midi_data: [u8; 4],
    detune: i8,
    note_off_velocity: i8,
    reserved1: i8,
    reserved2: i8,
}

impl VstMidiEvent {
    fn new(data: [u8; 3]) -> VstMidiEvent {
        VstMidiEvent {
            typ: 1, // kVstMidiType
            byte_size: std::mem::size_of::<VstMidiEvent>() as i32,
            delta_frames: 0,
            flags: 0,
            note_length: 0,
            note_offset: 0,
            midi_data: [data[0], data[1], data[2], 0],
            detune: 0,
            note_off_velocity: 0,
            reserved1: 0,
            reserved2: 0,
        }
    }
}

#[repr(C)]
#[derive(Clone, Copy, Default)]
struct VstTimeInfo {
    sample_pos: f64,
    sample_rate: f64,
    nano_seconds: f64,
    ppq_pos: f64,
    tempo: f64,
    bar_start_pos: f64,
    cycle_start_pos: f64,
    cycle_end_pos: f64,
    time_sig_numerator: i32,
    time_sig_denominator: i32,
    smpte_offset: i32,
    smpte_frame_rate: i32,
    samples_to_next_clock: i32,
    flags: i32,
}

/* ----------------------------------------------------------- host callback */

fn pack_editor_size(w: u32, h: u32) -> u64 {
    ((w as u64) << 32) | h as u64
}

fn unpack_editor_size(v: u64) -> (u32, u32) {
    ((v >> 32) as u32, v as u32)
}

struct Vst2Shared {
    sample_rate: AtomicU32,
    block_size: AtomicU32,
    sample_pos: AtomicU64,
    num_params: AtomicU32,
    params: Mutex<Vec<f32>>,
    playing: AtomicBool,
    tempo_bpm: AtomicU32,
    /// Width and height packed in one value so two callers of
    /// audioMasterSizeWindow can never leave a mixed pair behind.
    editor_size: AtomicU64,
    /// Set by audioMasterSizeWindow and cleared when the editor thread applies
    /// the requested size to the host window.
    editor_resize_pending: AtomicBool,
}

impl Vst2Shared {
    fn new(sr: f64, block: usize) -> Vst2Shared {
        Vst2Shared {
            sample_rate: AtomicU32::new((sr as f32).to_bits()),
            block_size: AtomicU32::new(block.max(1) as u32),
            sample_pos: AtomicU64::new(0.0f64.to_bits()),
            num_params: AtomicU32::new(0),
            params: Mutex::new(Vec::new()),
            playing: AtomicBool::new(false),
            tempo_bpm: AtomicU32::new(120.0f32.to_bits()),
            editor_size: AtomicU64::new(pack_editor_size(760, 520)),
            editor_resize_pending: AtomicBool::new(false),
        }
    }

    fn sample_rate(&self) -> f32 {
        f32::from_bits(self.sample_rate.load(Ordering::Relaxed))
    }

    fn sample_pos(&self) -> f64 {
        f64::from_bits(self.sample_pos.load(Ordering::Relaxed))
    }

    fn tempo(&self) -> f64 {
        let bpm = f32::from_bits(self.tempo_bpm.load(Ordering::Relaxed));
        if bpm.is_finite() && bpm > 0.0 {
            bpm as f64
        } else {
            120.0
        }
    }
}

thread_local! {
    static CURRENT: Cell<*const Vst2Shared> = Cell::new(std::ptr::null());
    static PROCESSING: Cell<bool> = Cell::new(false);
    static TIME: RefCell<VstTimeInfo> = RefCell::new(VstTimeInfo::default());
}

/// Points at the instance being driven on this thread. It covers callbacks
/// some old plugins make with a null `AEffect*` during construction.
struct CurrentGuard {
    prev: *const Vst2Shared,
}

impl CurrentGuard {
    fn new(shared: *const Vst2Shared) -> CurrentGuard {
        let prev = CURRENT.with(|c| c.replace(shared));
        CurrentGuard { prev }
    }
}

impl Drop for CurrentGuard {
    fn drop(&mut self) {
        CURRENT.with(|c| c.set(self.prev));
    }
}

struct ProcessingGuard {
    prev: bool,
}

impl ProcessingGuard {
    fn new() -> ProcessingGuard {
        let prev = PROCESSING.with(|p| p.replace(true));
        ProcessingGuard { prev }
    }
}

impl Drop for ProcessingGuard {
    fn drop(&mut self) {
        PROCESSING.with(|p| p.set(self.prev));
    }
}

fn shared_for(effect: *mut AEffect) -> *const Vst2Shared {
    if !effect.is_null() {
        let p = unsafe { (*effect).user as *const Vst2Shared };
        if !p.is_null() {
            return p;
        }
    }
    CURRENT.with(|c| c.get())
}

fn write_cstr(ptr: *mut c_void, text: &str, max: usize) -> isize {
    if ptr.is_null() || max == 0 {
        return 0;
    }
    let bytes = text.as_bytes();
    let n = bytes.len().min(max.saturating_sub(1));
    unsafe {
        let dst = ptr as *mut u8;
        std::ptr::copy_nonoverlapping(bytes.as_ptr(), dst, n);
        *dst.add(n) = 0;
    }
    1
}

fn cstr_ptr(ptr: *const c_void) -> String {
    if ptr.is_null() {
        return String::new();
    }
    unsafe { CStr::from_ptr(ptr as *const c_char) }
        .to_string_lossy()
        .into_owned()
}

fn can_do(ptr: *const c_void) -> isize {
    match cstr_ptr(ptr).as_str() {
        // The host does not process plugin-generated MIDI events, so it must
        // not claim to receive them.
        "supplyIdle" | "sendVstTimeInfo" | "sizeWindow" | "startStopProcess" => 1,
        _ => 0,
    }
}

/// The VST2 host callback. It never panics: a panic crossing into plugin code
/// would abort the host, so every lock failure is recovered and every slice is
/// checked.
unsafe extern "C" fn vst2_master_callback(
    effect: *mut AEffect,
    opcode: i32,
    index: i32,
    value: isize,
    ptr: *mut c_void,
    opt: f32,
) -> isize {
    let shared = shared_for(effect);
    match opcode {
        AM_AUTOMATE => {
            if shared.is_null() || index < 0 {
                return 0;
            }
            let s = &*shared;
            if let Ok(mut params) = s.params.lock() {
                if let Some(slot) = params.get_mut(index as usize) {
                    *slot = opt;
                }
            }
            0
        }
        AM_VERSION => VST_VERSION,
        AM_CURRENT_ID => 0,
        AM_IDLE => 0,
        AM_GET_TIME => {
            let (sr, pos, tempo, playing) = if shared.is_null() {
                (48000.0, 0.0, 120.0, false)
            } else {
                (
                    (*shared).sample_rate() as f64,
                    (*shared).sample_pos(),
                    (*shared).tempo(),
                    (*shared).playing.load(Ordering::Relaxed),
                )
            };
            let sr = if sr > 0.0 { sr } else { 48000.0 };
            let ppq = pos / sr * (tempo / 60.0);
            let bar = (ppq / 4.0).floor() * 4.0;
            let mut flags = TIME_PPQ_VALID | TIME_TEMPO_VALID | TIME_BARS_VALID | TIME_TIMESIG_VALID;
            if playing {
                flags |= TIME_TRANSPORT_PLAYING;
            }
            TIME.with(|cell| {
                let mut t = cell.borrow_mut();
                *t = VstTimeInfo {
                    sample_pos: pos,
                    sample_rate: sr,
                    nano_seconds: 0.0,
                    ppq_pos: ppq,
                    tempo,
                    bar_start_pos: bar,
                    cycle_start_pos: 0.0,
                    cycle_end_pos: 0.0,
                    time_sig_numerator: 4,
                    time_sig_denominator: 4,
                    smpte_offset: 0,
                    smpte_frame_rate: 0,
                    samples_to_next_clock: 0,
                    flags,
                };
                &mut *t as *mut VstTimeInfo as isize
            })
        }
        AM_PROCESS_EVENTS => 0,
        AM_IO_CHANGED => 1,
        AM_SIZE_WINDOW => {
            if shared.is_null() {
                return 0;
            }
            let Some((w, h)) = editor_window_size(index as i64, value as i64) else {
                return 0;
            };
            let s = &*shared;
            s.editor_size.store(pack_editor_size(w, h), Ordering::Relaxed);
            // Only record the request here: it can come from the audio thread or
            // from a plugin window message. The editor thread applies it on its
            // next idle turn, so the GUI never blocks audio and Win32 window
            // calls always run on the thread that owns the HWND.
            s.editor_resize_pending.store(true, Ordering::Release);
            1
        }
        AM_GET_SAMPLE_RATE => {
            if shared.is_null() {
                48000
            } else {
                ((*shared).sample_rate() as f64).round() as isize
            }
        }
        AM_GET_BLOCK_SIZE => {
            if shared.is_null() {
                512
            } else {
                (*shared).block_size.load(Ordering::Relaxed) as isize
            }
        }
        AM_GET_INPUT_LATENCY | AM_GET_OUTPUT_LATENCY => 0,
        AM_GET_CURRENT_PROCESS_LEVEL => {
            if PROCESSING.with(|p| p.get()) {
                2 // kVstProcessLevelRealtime
            } else {
                1 // kVstProcessLevelUser
            }
        }
        AM_GET_AUTOMATION_STATE => 1,
        AM_GET_VENDOR_STRING => write_cstr(ptr, "Daruma", 64),
        AM_GET_PRODUCT_STRING => write_cstr(ptr, "Daruma", 64),
        AM_GET_VENDOR_VERSION => 1000,
        AM_CAN_DO => can_do(ptr),
        AM_GET_LANGUAGE => 1, // kVstLangEnglish
        AM_UPDATE_DISPLAY => 0,
        AM_BEGIN_EDIT | AM_END_EDIT => 0,
        _ => 0,
    }
}

/* --------------------------------------------------------------- ABI calls */

unsafe fn dispatch(
    effect: *mut AEffect,
    opcode: i32,
    index: i32,
    value: isize,
    ptr: *mut c_void,
    opt: f32,
) -> isize {
    if effect.is_null() {
        return 0;
    }
    match (*effect).dispatcher {
        Some(f) => unsafe { f(effect, opcode, index, value, ptr, opt) },
        None => 0,
    }
}

/// Read a NUL-terminated string the plugin writes into a host buffer.
fn dispatcher_string(effect: *mut AEffect, opcode: i32, index: i32) -> String {
    let mut buf = vec![0u8; 256];
    let _guard = CurrentGuard::new(shared_for(effect));
    unsafe {
        dispatch(
            effect,
            opcode,
            index,
            0,
            buf.as_mut_ptr() as *mut c_void,
            0.0,
        );
    }
    fixed_cstr(&buf)
}

fn fixed_cstr(buf: &[u8]) -> String {
    let end = buf.iter().position(|&b| b == 0).unwrap_or(buf.len());
    String::from_utf8_lossy(&buf[..end]).trim().to_string()
}

/// VST2 says a plugin is an instrument by its synth flag, its category, or by
/// having no audio input; everything else with input and output is an effect.
fn is_effect_plugin(flags: i32, category: i32, num_inputs: i32, num_outputs: i32) -> bool {
    let synth = flags & EFF_FLAGS_IS_SYNTH != 0
        || category == PLUG_CATEG_SYNTH
        || category == PLUG_CATEG_GENERATOR;
    !synth && num_inputs > 0 && num_outputs > 0
}

fn editor_rect_size(r: &ERect) -> Option<(u32, u32)> {
    let w = (r.right as i32 - r.left as i32).abs();
    let h = (r.bottom as i32 - r.top as i32).abs();
    if w >= 80 && h >= 60 {
        Some((w as u32, h as u32))
    } else {
        None
    }
}

/// A size a plugin may ask for through audioMasterSizeWindow. Zero or absurd
/// requests are refused (the callback returns 0), and the editor thread keeps
/// the host window within the 1..8192 range Win32 can actually show.
fn editor_window_size(w: i64, h: i64) -> Option<(u32, u32)> {
    if (1..=8192).contains(&w) && (1..=8192).contains(&h) {
        Some((w as u32, h as u32))
    } else {
        None
    }
}

/* ------------------------------------------------------------------ scanning */

fn is_windows_drive_path(s: &str) -> bool {
    let b = s.as_bytes();
    b.len() >= 2 && b[0].is_ascii_alphabetic() && b[1] == b':'
}

/// Wine maps the Unix root to `Z:\`. Linux VST folders and paths from a POSIX
/// `VST_PATH` are converted to that drive so the Windows host can open them.
fn wine_z_path(unix: &str) -> String {
    format!("Z:{}", unix.replace('/', "\\"))
}

/// Split a VST2 path list. Windows uses `;`; a Linux `VST_PATH` uses `:` and
/// arrives here unchanged when the Windows host is started under Wine. A lone
/// `C:\...` entry is never split at its drive colon.
fn parse_vst2_paths(raw: &str) -> Vec<PathBuf> {
    let semi: Vec<&str> = raw
        .split(';')
        .map(str::trim)
        .filter(|s| !s.is_empty())
        .collect();
    let parts: Vec<&str> = if semi.len() == 1 && !is_windows_drive_path(semi[0]) && semi[0].contains(':')
    {
        semi[0]
            .split(':')
            .map(str::trim)
            .filter(|s| !s.is_empty())
            .collect()
    } else {
        semi
    };
    parts
        .into_iter()
        .map(|p| {
            if p.starts_with('/') {
                PathBuf::from(wine_z_path(p))
            } else {
                PathBuf::from(p)
            }
        })
        .collect()
}

#[cfg(windows)]
fn running_under_wine() -> bool {
    #[link(name = "kernel32")]
    extern "system" {
        fn GetModuleHandleW(name: *const u16) -> *mut c_void;
        fn GetProcAddress(module: *mut c_void, name: *const c_char) -> *mut c_void;
    }
    if std::env::var_os("DARUMA_WINE_HOST").is_some() {
        return true;
    }
    let name: Vec<u16> = "ntdll.dll\0".encode_utf16().collect();
    let module = unsafe { GetModuleHandleW(name.as_ptr()) };
    if module.is_null() {
        return false;
    }
    let sym = b"wine_get_version\0";
    !unsafe { GetProcAddress(module, sym.as_ptr() as *const c_char) }.is_null()
}

#[cfg(not(windows))]
fn running_under_wine() -> bool {
    false
}

fn push_root(roots: &mut Vec<PathBuf>, path: PathBuf) {
    if !roots.contains(&path) {
        roots.push(path);
    }
}

fn push_linux_root(roots: &mut Vec<PathBuf>, path: PathBuf) {
    if !running_under_wine() {
        return;
    }
    let text = path.to_string_lossy();
    if text.starts_with('/') {
        push_root(roots, PathBuf::from(wine_z_path(&text)));
    } else {
        push_root(roots, path);
    }
}

fn prefix_program_dirs(roots: &mut Vec<PathBuf>) {
    for var in [
        "PROGRAMFILES",
        "PROGRAMFILES(X86)",
        "COMMONPROGRAMFILES",
        "COMMONPROGRAMFILES(X86)",
    ] {
        let Some(dir) = std::env::var_os(var) else {
            continue;
        };
        let dir = PathBuf::from(dir);
        for sub in [
            "VstPlugins",
            "Steinberg\\VstPlugins",
            "Steinberg\\VSTPlugins",
            "Common Files\\VST2",
            "Common Files\\Steinberg\\VST2",
        ] {
            push_root(roots, dir.join(sub));
        }
    }
    if let Some(appdata) = std::env::var_os("APPDATA") {
        push_root(roots, PathBuf::from(appdata).join("VstPlugins"));
    }
    if let Some(local) = std::env::var_os("LOCALAPPDATA") {
        push_root(roots, PathBuf::from(local).join("VstPlugins"));
    }
}

/// Every directory the Windows VST2 scan looks at. On Wine this includes the
/// usual Linux VST folders through the Z: drive and the user's `~/.vst`; the
/// Tauri shell passes the Linux home in `DARUMA_LINUX_HOME`, because Wine does
/// not always forward a POSIX `HOME`.
pub fn scan_roots() -> Vec<PathBuf> {
    let mut roots: Vec<PathBuf> = Vec::new();
    for var in ["DARUMA_VST2_PATH", "VST_PATH"] {
        if let Some(dirs) = std::env::var_os(var) {
            for p in parse_vst2_paths(&dirs.to_string_lossy()) {
                push_root(&mut roots, p);
            }
        }
    }
    prefix_program_dirs(&mut roots);
    if running_under_wine() {
        let mut homes: Vec<String> = Vec::new();
        for var in ["DARUMA_LINUX_HOME", "HOME"] {
            if let Some(h) = std::env::var_os(var) {
                let h = h.to_string_lossy().into_owned();
                if h.starts_with('/') {
                    homes.push(h);
                }
            }
        }
        if homes.is_empty() {
            if let Some(user) = std::env::var_os("USER").or_else(|| std::env::var_os("LOGNAME")) {
                let user = user.to_string_lossy();
                if !user.is_empty() && !user.contains('/') && !user.contains('\\') {
                    homes.push(format!("/home/{user}"));
                }
            }
        }
        for home in homes {
            for sub in [".vst", ".vst2", ".lxvst"] {
                push_linux_root(&mut roots, Path::new(&home).join(sub));
            }
        }
        for dir in [
            "/usr/lib/vst",
            "/usr/local/lib/vst",
            "/usr/lib/lxvst",
            "/usr/local/lib/lxvst",
            "/usr/lib/vst2",
            "/usr/local/lib/vst2",
            "/usr/lib64/vst",
            "/usr/lib/x86_64-linux-gnu/vst",
            "/usr/lib/aarch64-linux-gnu/vst",
        ] {
            push_linux_root(&mut roots, PathBuf::from(dir));
        }
    }
    roots.retain(|r| r.is_dir());
    let mut seen = HashSet::new();
    roots.retain(|r| seen.insert(r.clone()));
    roots
}

fn is_plugin_file(path: &Path) -> bool {
    path.extension()
        .and_then(|e| e.to_str())
        .is_some_and(|e| e.eq_ignore_ascii_case("dll"))
}

/// Plugin DLLs under the scan roots, three directory levels deep.
fn candidate_files() -> Vec<PathBuf> {
    let mut out = Vec::new();
    for root in scan_roots() {
        let mut dirs = vec![(root, 0usize)];
        while let Some((dir, depth)) = dirs.pop() {
            if out.len() >= MAX_SCAN_FILES {
                break;
            }
            let Ok(entries) = std::fs::read_dir(&dir) else {
                continue;
            };
            for entry in entries.flatten() {
                let path = entry.path();
                if path.is_dir() {
                    if depth < 2 && out.len() < MAX_SCAN_FILES {
                        dirs.push((path, depth + 1));
                    }
                } else if is_plugin_file(&path) && out.len() < MAX_SCAN_FILES {
                    out.push(path);
                }
            }
        }
    }
    out.sort();
    out.dedup();
    out
}

#[derive(Clone, Debug, serde::Serialize, serde::Deserialize)]
pub struct Vst2Info {
    pub id: String,
    pub name: String,
    pub format: String,
    pub vendor: String,
    pub effect: bool,
    pub editor_unsafe: bool,
}

impl Vst2Info {
    fn into_plugin_info(self) -> PluginInfo {
        PluginInfo {
            id: self.id,
            name: self.name,
            format: self.format,
            vendor: self.vendor,
            effect: self.effect,
            editor_unsafe: self.editor_unsafe,
        }
    }
}

fn open_entry(lib: &Dso) -> Option<VstMainProc> {
    for name in ["VSTPluginMain", "main", "Main"] {
        let sym = lib.sym(name);
        if !sym.is_null() {
            let f: VstMainProc = unsafe { std::mem::transmute(sym) };
            return Some(f);
        }
    }
    None
}

fn product_name(path: &Path, effect: *mut AEffect) -> String {
    let p = dispatcher_string(effect, EFF_GET_PRODUCT_STRING, 0);
    if !p.is_empty() {
        return p;
    }
    let e = dispatcher_string(effect, EFF_GET_EFFECT_NAME, 0);
    if !e.is_empty() {
        return e;
    }
    path.file_stem()
        .map(|s| s.to_string_lossy().into_owned())
        .unwrap_or_else(|| "VST2 plugin".into())
}

fn describe_effect(path: &Path, effect: *mut AEffect) -> Vst2Info {
    let flags = unsafe { (*effect).flags };
    let num_inputs = unsafe { (*effect).num_inputs };
    let num_outputs = unsafe { (*effect).num_outputs };
    let category = unsafe { dispatch(effect, EFF_GET_PLUG_CATEGORY, 0, 0, null_mut(), 0.0) } as i32;
    let effect_bool = is_effect_plugin(flags, category, num_inputs, num_outputs);
    let name = product_name(path, effect);
    let vendor = {
        let v = dispatcher_string(effect, EFF_GET_VENDOR_STRING, 0);
        if v.is_empty() {
            "Unknown".into()
        } else {
            v
        }
    };
    Vst2Info {
        id: format!("vst2:{}", path.display()),
        name,
        format: if effect_bool { "VST2" } else { "VST2i" }.into(),
        vendor,
        effect: effect_bool,
        editor_unsafe: false,
    }
}

/// Instantiate one DLL in this process, read its metadata, and close it.
/// Called only in a probe child, so a crash takes the child and not the host.
fn probe_file_info(path: &Path) -> Option<Vst2Info> {
    let lib = Dso::open(path).ok()?;
    let main = open_entry(&lib)?;
    let shared = Box::new(Vst2Shared::new(48000.0, 512));
    let _guard = CurrentGuard::new(&*shared as *const Vst2Shared);
    let effect = unsafe { main(vst2_master_callback) };
    if effect.is_null() {
        return None;
    }
    unsafe {
        if (*effect).magic != EFFECT_MAGIC {
            return None;
        }
        (*effect).user = &*shared as *const Vst2Shared as *mut c_void;
        shared
            .num_params
            .store((*effect).num_params.max(0) as u32, Ordering::Relaxed);
        dispatch(effect, EFF_OPEN, 0, 0, null_mut(), 0.0);
        dispatch(effect, EFF_SET_SAMPLE_RATE, 0, 0, null_mut(), 48000.0);
        dispatch(effect, EFF_SET_BLOCK_SIZE, 0, 512, null_mut(), 0.0);
    }
    let info = describe_effect(path, effect);
    unsafe {
        dispatch(effect, EFF_CLOSE, 0, 0, null_mut(), 0.0);
    }
    Some(info)
}

/// Run inside the probe child: print this file's plugins on one tagged line.
pub fn probe_file(path: &Path) {
    let list: Vec<Vst2Info> = probe_file_info(path).into_iter().collect();
    println!(
        "{PROBE_TAG}{}",
        serde_json::to_string(&list).unwrap_or_else(|_| "[]".into())
    );
}

fn probe_one(exe: &Path, file: &Path) -> Option<Vec<Vst2Info>> {
    use std::io::Read;
    let mut child = std::process::Command::new(exe)
        .arg("--vst2-probe")
        .arg(file)
        .stdout(std::process::Stdio::piped())
        .stderr(std::process::Stdio::null())
        .spawn()
        .ok()?;
    let mut stdout = child.stdout.take()?;
    let reader = std::thread::spawn(move || {
        let mut text = String::new();
        let _ = stdout.read_to_string(&mut text);
        text
    });
    let deadline = std::time::Instant::now() + PROBE_TIMEOUT;
    loop {
        match child.try_wait() {
            Ok(Some(status)) => {
                let text = reader.join().unwrap_or_default();
                if !status.success() {
                    return None;
                }
                let line = text.lines().rev().find(|l| l.starts_with(PROBE_TAG))?;
                return serde_json::from_str::<Vec<Vst2Info>>(&line[PROBE_TAG.len()..]).ok();
            }
            Ok(None) if std::time::Instant::now() >= deadline => {
                let _ = child.kill();
                let _ = child.wait();
                eprintln!(
                    "[vst2] {}: no answer in {:.1}s; skipped",
                    file.display(),
                    PROBE_TIMEOUT.as_secs_f64()
                );
                return None;
            }
            Ok(None) => std::thread::sleep(std::time::Duration::from_millis(20)),
            Err(_) => return None,
        }
    }
}

/// Scan every VST2 folder. Each DLL is probed in its own process so a broken
/// plugin cannot take the host down during the scan.
pub fn scan() -> Vec<PluginInfo> {
    let exe = std::env::current_exe().unwrap_or_default();
    let files = candidate_files();
    let next = std::sync::atomic::AtomicUsize::new(0);
    let results: Mutex<Vec<Vst2Info>> = Mutex::new(Vec::new());
    let workers = 4usize.min(files.len().max(1));
    std::thread::scope(|scope| {
        for _ in 0..workers {
            scope.spawn(|| loop {
                let i = next.fetch_add(1, Ordering::SeqCst);
                if i >= files.len() {
                    break;
                }
                if let Some(list) = probe_one(&exe, &files[i]) {
                    if let Ok(mut out) = results.lock() {
                        out.extend(list);
                    }
                }
            });
        }
    });
    let mut out: Vec<PluginInfo> = results
        .into_inner()
        .unwrap_or_default()
        .into_iter()
        .map(Vst2Info::into_plugin_info)
        .collect();
    out.sort_by(|a, b| a.name.to_lowercase().cmp(&b.name.to_lowercase()));
    out.dedup_by(|a, b| a.id == b.id);
    out
}

/* ------------------------------------------------------------------ instance */

/// The editor-thread half of a VST2 instance. It owns no engine lock and never
/// takes the audio gate, so `effEditIdle` and plugin-requested resizes run
/// beside the render thread instead of silencing it. The `effect` mutex makes
/// close/drop wait for an in-flight idle call (and stops later ones) before the
/// plugin is closed or unloaded. `Arc<Vst2Shared>` keeps the callback state
/// alive even while the last editor tick finishes.
pub struct Vst2EditorHandle {
    effect: Mutex<usize>,
    shared: Arc<Vst2Shared>,
}

impl Vst2EditorHandle {
    fn lock_effect(&self) -> std::sync::MutexGuard<'_, usize> {
        self.effect.lock().unwrap_or_else(|e| e.into_inner())
    }

    /// Call `effEditIdle` once on the editor thread, then hand back a resize
    /// request the plugin made through `audioMasterSizeWindow`, if any.
    pub fn idle(&self) -> Option<(u32, u32)> {
        let current = self.lock_effect();
        let effect = *current;
        if effect == 0 {
            return None;
        }
        let _guard = CurrentGuard::new(Arc::as_ptr(&self.shared));
        unsafe {
            dispatch(
                effect as *mut AEffect,
                EFF_EDIT_IDLE,
                0,
                0,
                null_mut(),
                0.0,
            );
        }
        drop(current);
        self.take_resize()
    }

    /// Take the latest pending host-window size. Safe to call from the editor
    /// thread before or after an idle turn; a second call returns None.
    pub fn take_resize(&self) -> Option<(u32, u32)> {
        if !self.shared.editor_resize_pending.swap(false, Ordering::AcqRel) {
            return None;
        }
        let (w, h) = unpack_editor_size(self.shared.editor_size.load(Ordering::Acquire));
        Some((w.clamp(1, 8192), h.clamp(1, 8192)))
    }

    /// Close the plugin editor on the thread that opened it. The effect pointer
    /// is cleared first, so a timer tick that runs after this is a no-op.
    pub fn close(&self) {
        // Hold the mutex through the dispatcher call so close cannot overlap an
        // idle callback that is already inside the plugin.
        let mut current = self.lock_effect();
        let effect = *current;
        *current = 0;
        self.shared
            .editor_resize_pending
            .store(false, Ordering::Release);
        if effect == 0 {
            return;
        }
        let _guard = CurrentGuard::new(Arc::as_ptr(&self.shared));
        unsafe {
            dispatch(
                effect as *mut AEffect,
                EFF_EDIT_CLOSE,
                0,
                0,
                null_mut(),
                0.0,
            );
        }
    }
}

pub struct Vst2Instance {
    _lib: Dso,
    effect: *mut AEffect,
    shared: Arc<Vst2Shared>,
    defaults: Vec<f32>,
    num_params: i32,
    num_inputs: i32,
    num_outputs: i32,
    flags: i32,
    has_input: bool,
    max_block: usize,
    bufs: [Vec<f32>; 2],
    mono_in: Vec<f32>,
    silence: Vec<f32>,
    extra_out: Vec<f32>,
    pending_midi: Vec<VstMidiEvent>,
    /// Present while the plugin's editor is open. The editor thread keeps its
    /// own clone for idle ticks; detach closes and invalidates it here.
    editor: Option<Arc<Vst2EditorHandle>>,
    pub name: String,
    pub id: String,
    pub editor_unsafe: bool,
    pub last_status: i32,
    pub renders: u64,
}

unsafe impl Send for Vst2Instance {}

const STATE_CHUNK: u8 = 0x01;
const STATE_PARAMS: u8 = 0x02;
const STATE_MAGIC: u8 = 0xd5;

fn encode_param_state(values: &[f32]) -> Vec<u8> {
    let mut out = Vec::with_capacity(6 + values.len() * 4);
    out.push(STATE_MAGIC);
    out.push(STATE_PARAMS);
    out.extend_from_slice(&(values.len() as u32).to_le_bytes());
    for v in values {
        out.extend_from_slice(&v.to_bits().to_le_bytes());
    }
    out
}

fn decode_param_state(bytes: &[u8]) -> Option<Vec<f32>> {
    if bytes.len() < 6 || bytes[0] != STATE_MAGIC || bytes[1] != STATE_PARAMS {
        return None;
    }
    let count = u32::from_le_bytes([bytes[2], bytes[3], bytes[4], bytes[5]]) as usize;
    if count > 16384 || bytes.len() != 6 + count * 4 {
        return None;
    }
    let mut out = Vec::with_capacity(count);
    for i in 0..count {
        let off = 6 + i * 4;
        let bits = u32::from_le_bytes([bytes[off], bytes[off + 1], bytes[off + 2], bytes[off + 3]]);
        out.push(f32::from_bits(bits));
    }
    Some(out)
}

impl Vst2Instance {
    /// Load the plugin named `id` (`vst2:<dll path>`). The library stays mapped
    /// until the instance is dropped; `effClose` runs before it is unloaded.
    pub fn load(id: &str, sr: f64, max_block: usize) -> Result<Vst2Instance, String> {
        let path_str = id
            .strip_prefix("vst2:")
            .ok_or_else(|| format!("not a VST2 id: {id}"))?;
        let path = PathBuf::from(path_str);
        let lib = Dso::open(&path).map_err(|e| format!("load failed: {e}"))?;
        let main = open_entry(&lib).ok_or("VSTPluginMain export missing")?;
        let block = max_block.max(1);
        let shared = Arc::new(Vst2Shared::new(sr, block));
        let effect = {
            let _guard = CurrentGuard::new(Arc::as_ptr(&shared));
            unsafe { main(vst2_master_callback) }
        };
        if effect.is_null() {
            return Err(format!("VSTPluginMain returned null for {}", path.display()));
        }
        unsafe {
            if (*effect).magic != EFFECT_MAGIC {
                return Err(format!("{} is not a VST2 plugin (bad magic)", path.display()));
            }
            (*effect).user = Arc::as_ptr(&shared) as *mut c_void;
        }
        let num_inputs = unsafe { (*effect).num_inputs };
        let num_outputs = unsafe { (*effect).num_outputs };
        let num_params = unsafe { (*effect).num_params }.max(0);
        let flags = unsafe { (*effect).flags };
        shared.num_params.store(num_params as u32, Ordering::Relaxed);
        let guard = CurrentGuard::new(Arc::as_ptr(&shared));
        // Open before checking the audio slots: a plugin must only be closed
        // after effOpen, never before it.
        unsafe {
            dispatch(effect, EFF_OPEN, 0, 0, null_mut(), 0.0);
        }
        let has_process = unsafe {
            (*effect).process_replacing.is_some() || (*effect).process.is_some()
        };
        if !has_process || num_outputs <= 0 {
            unsafe {
                dispatch(effect, EFF_CLOSE, 0, 0, null_mut(), 0.0);
            }
            return Err(format!("{} has no usable audio output", path.display()));
        }
        unsafe {
            dispatch(effect, EFF_SET_SAMPLE_RATE, 0, 0, null_mut(), sr as f32);
            dispatch(effect, EFF_SET_BLOCK_SIZE, 0, block as isize, null_mut(), 0.0);
            dispatch(effect, EFF_SET_PROCESS_PRECISION, 0, 0, null_mut(), 0.0);
            dispatch(effect, EFF_MAINS_CHANGED, 0, 0, null_mut(), 0.0);
            dispatch(effect, EFF_MAINS_CHANGED, 0, 1, null_mut(), 0.0);
        }
        let mut defaults = vec![0.0f32; num_params as usize];
        if let Some(get) = unsafe { (*effect).get_parameter } {
            for (i, slot) in defaults.iter_mut().enumerate() {
                let v = unsafe { get(effect, i as i32) };
                *slot = if v.is_finite() { v.clamp(0.0, 1.0) } else { 0.0 };
            }
        }
        if let Ok(mut params) = shared.params.lock() {
            *params = defaults.clone();
        }
        let info = describe_effect(&path, effect);
        drop(guard);
        let has_input = num_inputs > 0 && num_outputs > 0;
        Ok(Vst2Instance {
            _lib: lib,
            effect,
            shared,
            defaults,
            num_params,
            num_inputs,
            num_outputs,
            flags,
            has_input,
            max_block: block,
            bufs: [vec![0.0; block], vec![0.0; block]],
            mono_in: vec![0.0; block],
            silence: vec![0.0; block],
            extra_out: vec![0.0; block],
            pending_midi: Vec::new(),
            editor: None,
            name: info.name,
            id: id.to_string(),
            editor_unsafe: false,
            last_status: 0,
            renders: 0,
        })
    }

    fn push_midi(&mut self, data: [u8; 3]) {
        if self.pending_midi.len() < MAX_MIDI_EVENTS {
            self.pending_midi.push(VstMidiEvent::new(data));
        }
    }

    pub fn note_on(&mut self, ch: u8, note: u8, vel: u8) {
        self.push_midi([0x90 | (ch & 0x0f), note & 0x7f, vel & 0x7f]);
    }

    pub fn note_off(&mut self, ch: u8, note: u8) {
        self.push_midi([0x80 | (ch & 0x0f), note & 0x7f, 0]);
    }

    pub fn channel_volume(&mut self, ch: u8, v: f32) {
        let val = (v.clamp(0.0, 1.0) * 127.0) as u8;
        self.push_midi([0xB0 | (ch & 0x0f), 7, val]);
    }

    pub fn all_notes_off(&mut self, ch: u8) {
        let c = 0xB0 | (ch & 0x0f);
        self.push_midi([c, 123, 0]);
        self.push_midi([c, 120, 0]);
    }

    pub fn bend_cents(&mut self, ch: u8, cents: f32) {
        let v = (8192.0 + (cents / 200.0).clamp(-1.0, 1.0) * 8191.0) as u16;
        self.push_midi([0xE0 | (ch & 0x0f), (v & 0x7f) as u8, (v >> 7) as u8]);
    }

    /// Send the same channel reset CLAP gets: RPN 0 to ±2 semitones, then CC7
    /// and pan at their neutral values.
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
            self.push_midi(msg);
        }
    }

    /// MPE Configuration Message: channel 1 is the master and `members`
    /// channels above it carry one note each.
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
            self.push_midi(msg);
        }
    }

    pub fn reset(&mut self) {
        self.pending_midi.clear();
        for ch in 0..16u8 {
            let c = 0xB0 | ch;
            self.push_midi([c, 123, 0]);
            self.push_midi([c, 120, 0]);
        }
    }

    pub fn latency(&self) -> u32 {
        if self.effect.is_null() {
            return 0;
        }
        unsafe { (*self.effect).initial_delay.max(0) as u32 }
    }

    pub fn takes_input(&self) -> bool {
        self.has_input
    }

    /// Send queued MIDI events for the next audio block. The event array and
    /// the pointer table stay alive until the caller finishes `process`: some
    /// old plugins keep the pointers until the audio call reads them.
    fn send_events(&mut self, keep: &mut (Vec<VstMidiEvent>, Vec<usize>)) {
        if self.pending_midi.is_empty() {
            return;
        }
        let events = std::mem::take(&mut self.pending_midi);
        let mut slots: Vec<usize> = Vec::with_capacity(2 + events.len());
        slots.push(events.len() as usize);
        slots.push(0);
        for ev in &events {
            slots.push(ev as *const VstMidiEvent as usize);
        }
        let _guard = CurrentGuard::new(&*self.shared as *const Vst2Shared);
        unsafe {
            dispatch(
                self.effect,
                EFF_PROCESS_EVENTS,
                0,
                0,
                slots.as_mut_ptr() as *mut c_void,
                0.0,
            );
        }
        keep.0 = events;
        keep.1 = slots;
    }

    /// Prepare pointers for `frames` samples. Returns input and output pointer
    /// arrays. The buffers they point at live in `self` (or in `inputs`).
    fn run_process(&mut self, frames: usize, inputs: Option<(*const f32, *const f32)>) {
        if self.effect.is_null() || frames == 0 {
            return;
        }
        for b in self.bufs.iter_mut() {
            if b.len() < frames {
                b.resize(frames, 0.0);
            }
            b[..frames].fill(0.0);
        }
        if self.silence.len() < frames {
            self.silence.resize(frames, 0.0);
        }
        if self.mono_in.len() < frames {
            self.mono_in.resize(frames, 0.0);
        }
        if self.extra_out.len() < frames {
            self.extra_out.resize(frames, 0.0);
        }

        let n_in = self.num_inputs.max(0) as usize;
        let n_out = self.num_outputs.max(0) as usize;
        let mut in_ptrs: Vec<*const f32> = Vec::with_capacity(n_in.max(1));
        if let Some((il, ir)) = inputs {
            if n_in == 1 {
                for i in 0..frames {
                    let l = unsafe { *il.add(i) };
                    let r = unsafe { *ir.add(i) };
                    self.mono_in[i] = if l.is_finite() && r.is_finite() {
                        0.5 * (l + r)
                    } else {
                        0.0
                    };
                }
                in_ptrs.push(self.mono_in.as_ptr());
            } else {
                in_ptrs.push(il);
                if n_in >= 2 {
                    in_ptrs.push(ir);
                }
                for _ in 2..n_in {
                    in_ptrs.push(self.silence.as_ptr());
                }
            }
        } else {
            for _ in 0..n_in.max(1) {
                in_ptrs.push(self.silence.as_ptr());
            }
        }

        let mut kept_events: (Vec<VstMidiEvent>, Vec<usize>) = (Vec::new(), Vec::new());
        self.send_events(&mut kept_events);
        let n = frames.min(self.max_block.max(1));
        let mut done = 0usize;
        let _processing = ProcessingGuard::new();
        let _guard = CurrentGuard::new(&*self.shared as *const Vst2Shared);
        while done < frames {
            let chunk = (frames - done).min(n.max(1));
            let mut out_ptrs: Vec<*mut f32> = Vec::with_capacity(n_out.max(1));
            for i in 0..n_out.max(1) {
                let p = if i == 0 {
                    self.bufs[0][done..].as_mut_ptr()
                } else if i == 1 {
                    self.bufs[1][done..].as_mut_ptr()
                } else {
                    self.extra_out[0..].as_mut_ptr()
                };
                out_ptrs.push(p);
            }
            let mut chunk_in: Vec<*mut f32> = Vec::with_capacity(in_ptrs.len());
            for p in &in_ptrs {
                chunk_in.push(unsafe { p.add(done) } as *mut f32);
            }
            let in_ptr = if chunk_in.is_empty() {
                std::ptr::null()
            } else {
                chunk_in.as_ptr() as *const *mut f32
            };
            let out_ptr = out_ptrs.as_mut_ptr() as *mut *mut f32;
            unsafe {
                if let Some(proc) = (*self.effect).process_replacing {
                    proc(self.effect, in_ptr, out_ptr, chunk as i32);
                } else if let Some(proc) = (*self.effect).process {
                    proc(self.effect, in_ptr, out_ptr, chunk as i32);
                }
            }
            done += chunk;
        }
        self.last_status = 0;
        for b in self.bufs.iter_mut() {
            for s in b[..frames].iter_mut() {
                if !s.is_finite() {
                    *s = 0.0;
                }
            }
        }
        if n_out == 1 {
            let mono = self.bufs[0][..frames].to_vec();
            self.bufs[1][..frames].copy_from_slice(&mono);
        }
        let pos = self.shared.sample_pos() + frames as f64;
        self.shared
            .sample_pos
            .store(pos.to_bits(), Ordering::Relaxed);
    }

    pub fn render(&mut self, frames: usize) {
        if frames == 0 {
            return;
        }
        self.run_process(frames, None);
        self.renders += 1;
    }

    pub fn process_insert(&mut self, l: &mut [f32], r: &mut [f32]) -> bool {
        if !self.has_input {
            return false;
        }
        let frames = l.len().min(r.len());
        if frames == 0 {
            return true;
        }
        self.run_process(frames, Some((l.as_ptr(), r.as_ptr())));
        l[..frames].copy_from_slice(&self.bufs[0][..frames]);
        r[..frames].copy_from_slice(&self.bufs[1][..frames]);
        true
    }

    pub fn buffers(&self) -> (&[f32], &[f32]) {
        (&self.bufs[0], &self.bufs[1])
    }

    fn param_value(&self, index: usize) -> f32 {
        if index < self.num_params as usize {
            if let Some(get) = unsafe { (*self.effect).get_parameter } {
                let v = unsafe { get(self.effect, index as i32) };
                if v.is_finite() {
                    return v.clamp(0.0, 1.0);
                }
            }
            if let Ok(params) = self.shared.params.lock() {
                if let Some(&v) = params.get(index) {
                    return v.clamp(0.0, 1.0);
                }
            }
        }
        0.0
    }

    /// Every VST2 parameter, in the plugin's own order. VST2 exposes parameter
    /// values normalised to 0..1 and publishes names/labels through dispatcher
    /// calls, so there is no metadata extension to ask.
    pub fn parameters(&self) -> Vec<AuParameter> {
        let _guard = CurrentGuard::new(&*self.shared as *const Vst2Shared);
        let mut out = Vec::with_capacity(self.num_params.max(0) as usize);
        for i in 0..self.num_params.max(0) {
            let idx = i as usize;
            let mut name = dispatcher_string(self.effect, EFF_GET_PARAM_NAME, i);
            let label = dispatcher_string(self.effect, EFF_GET_PARAM_LABEL, i);
            if name.is_empty() {
                name = format!("param {}", i + 1);
            }
            if !label.is_empty() {
                name = format!("{name} ({label})");
            }
            let value = self.param_value(idx);
            let default = self.defaults.get(idx).copied().unwrap_or(value);
            out.push(AuParameter {
                id: i as u32,
                name,
                min: 0.0,
                max: 1.0,
                default,
                value,
                writable: true,
                stepped: false,
            });
        }
        out
    }

    pub fn set_parameter(&mut self, id: u32, value: f32) -> Result<f32, String> {
        if id >= self.num_params.max(0) as u32 {
            return Err(format!("VST2 plugin has no parameter {id}"));
        }
        if !value.is_finite() {
            return Err(format!("parameter {id} got a non-finite value"));
        }
        let idx = id as usize;
        let v = value.clamp(0.0, 1.0);
        let _guard = CurrentGuard::new(&*self.shared as *const Vst2Shared);
        let Some(set) = (unsafe { (*self.effect).set_parameter }) else {
            return Err("VST2 plugin has no parameter setter".into());
        };
        unsafe { set(self.effect, id as i32, v) };
        if let Ok(mut params) = self.shared.params.lock() {
            if let Some(slot) = params.get_mut(idx) {
                *slot = v;
            }
        }
        Ok(self.param_value(idx))
    }

    /// Snapshot the plugin. Chunk plugins save their program chunk (or bank
    /// chunk if the program one is empty); the rest save their parameters.
    /// The first two bytes tag which kind of snapshot follows.
    pub fn save_state(&mut self) -> Vec<u8> {
        if self.effect.is_null() {
            return Vec::new();
        }
        let _guard = CurrentGuard::new(&*self.shared as *const Vst2Shared);
        if self.flags & EFF_FLAGS_PROGRAM_CHUNKS != 0 {
            for index in [1i32, 0i32] {
                let mut ptr: *mut c_void = null_mut();
                let size = unsafe {
                    dispatch(
                        self.effect,
                        EFF_GET_CHUNK,
                        index,
                        0,
                        &mut ptr as *mut *mut c_void as *mut c_void,
                        0.0,
                    )
                };
                if size > 0 && size <= MAX_PLUGIN_FILE_BYTES && !ptr.is_null() {
                    let mut out = Vec::with_capacity(size as usize + 3);
                    out.push(STATE_MAGIC);
                    out.push(STATE_CHUNK);
                    out.push(index as u8);
                    let data = unsafe { std::slice::from_raw_parts(ptr as *const u8, size as usize) };
                    out.extend_from_slice(data);
                    return out;
                }
            }
        }
        if self.num_params <= 0 {
            return Vec::new();
        }
        let values: Vec<f32> = (0..self.num_params as usize)
            .map(|i| self.param_value(i))
            .collect();
        encode_param_state(&values)
    }

    pub fn load_state(&mut self, bytes: &[u8]) -> bool {
        if self.effect.is_null() || bytes.is_empty() {
            return false;
        }
        let _guard = CurrentGuard::new(&*self.shared as *const Vst2Shared);
        if bytes.len() >= 3 && bytes[0] == STATE_MAGIC && bytes[1] == STATE_CHUNK {
            let index = bytes[2] as i32;
            if index > 1 {
                return false;
            }
            let data = &bytes[3..];
            unsafe {
                dispatch(self.effect, EFF_MAINS_CHANGED, 0, 0, null_mut(), 0.0);
            }
            let ret = unsafe {
                dispatch(
                    self.effect,
                    EFF_SET_CHUNK,
                    index,
                    data.len() as isize,
                    data.as_ptr() as *mut c_void,
                    0.0,
                )
            };
            unsafe {
                dispatch(self.effect, EFF_MAINS_CHANGED, 0, 1, null_mut(), 0.0);
            }
            self.last_status = ret as i32;
            self.refresh_params();
            ret == 0
        } else if let Some(values) = decode_param_state(bytes) {
            unsafe {
                dispatch(self.effect, EFF_MAINS_CHANGED, 0, 0, null_mut(), 0.0);
            }
            let n = values.len().min(self.num_params.max(0) as usize);
            for (i, v) in values.iter().take(n).enumerate() {
                if let Some(set) = unsafe { (*self.effect).set_parameter } {
                    unsafe { set(self.effect, i as i32, v.clamp(0.0, 1.0)) };
                }
            }
            unsafe {
                dispatch(self.effect, EFF_MAINS_CHANGED, 0, 1, null_mut(), 0.0);
            }
            self.refresh_params();
            true
        } else {
            false
        }
    }

    fn refresh_params(&mut self) {
        let values: Vec<f32> = (0..self.num_params.max(0) as usize)
            .map(|i| self.param_value(i))
            .collect();
        if let Ok(mut params) = self.shared.params.lock() {
            *params = values;
        }
    }

    pub fn attach_editor(
        &mut self,
        parent: *mut c_void,
        _window: *mut c_void,
    ) -> Result<(u32, u32), EditorError> {
        if self.effect.is_null() {
            return Err("no plugin loaded".into());
        }
        if self.flags & EFF_FLAGS_HAS_EDITOR == 0 {
            return Err("this VST2 plugin has no editor — use the parameter sheet".into());
        }
        let _guard = CurrentGuard::new(Arc::as_ptr(&self.shared));
        // A size the plugin asked for before this open belongs to the old
        // window; start the new session clean.
        self.shared
            .editor_resize_pending
            .store(false, Ordering::Release);
        let opened = unsafe { dispatch(self.effect, EFF_EDIT_OPEN, 0, 0, parent, 0.0) };
        if opened == 0 {
            return Err("the plugin's editor did not open".into());
        }
        let mut rect: *mut ERect = null_mut();
        let got = unsafe {
            dispatch(
                self.effect,
                EFF_EDIT_GET_RECT,
                0,
                0,
                &mut rect as *mut *mut ERect as *mut c_void,
                0.0,
            )
        };
        let rect_size = if got != 0 && !rect.is_null() {
            editor_rect_size(unsafe { &*rect })
        } else {
            None
        };
        // Some plugins resize during effEditOpen through audioMasterSizeWindow;
        // that explicit request wins over the static rect they report.
        let requested = self
            .shared
            .editor_resize_pending
            .swap(false, Ordering::AcqRel);
        let saved = unpack_editor_size(self.shared.editor_size.load(Ordering::Relaxed));
        let fallback = (saved.0.max(80), saved.1.max(60));
        let (w, h) = if requested {
            unpack_editor_size(self.shared.editor_size.load(Ordering::Acquire))
        } else {
            rect_size.unwrap_or(fallback)
        };
        let (w, h) = (w.clamp(1, 8192), h.clamp(1, 8192));
        self.editor = Some(Arc::new(Vst2EditorHandle {
            effect: Mutex::new(self.effect as usize),
            shared: self.shared.clone(),
        }));
        Ok((w, h))
    }

    /// The editor-thread idle/resize handle, when the editor is open.
    pub fn editor_idle_handle(&self) -> Option<Arc<Vst2EditorHandle>> {
        self.editor.clone()
    }

    /// VST2 has no host-to-plugin resize opcode: the plugin asks the host to
    /// resize through audioMasterSizeWindow, and the editor thread applies that
    /// request to the parent HWND. Kept for the shared Plugin interface.
    pub fn resize_editor(&mut self, _w: u32, _h: u32) {}

    /// Tell the plugin whether the transport is running and the song tempo.
    pub fn set_transport(&self, playing: bool, bpm: f32) {
        self.shared.playing.store(playing, Ordering::Relaxed);
        let bpm = if bpm.is_finite() && bpm > 0.0 { bpm } else { 120.0 };
        self.shared.tempo_bpm.store(bpm.to_bits(), Ordering::Relaxed);
    }

    pub fn detach_editor(&mut self) {
        if let Some(handle) = self.editor.take() {
            handle.close();
        }
        self.shared
            .editor_resize_pending
            .store(false, Ordering::Release);
    }
}

impl Drop for Vst2Instance {
    fn drop(&mut self) {
        if self.effect.is_null() {
            return;
        }
        self.detach_editor();
        let shared = Arc::as_ptr(&self.shared);
        let _guard = CurrentGuard::new(shared);
        unsafe {
            dispatch(self.effect, EFF_STOP_PROCESS, 0, 0, null_mut(), 0.0);
            dispatch(self.effect, EFF_MAINS_CHANGED, 0, 0, null_mut(), 0.0);
            dispatch(self.effect, EFF_CLOSE, 0, 0, null_mut(), 0.0);
        }
        self.effect = null_mut();
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_vst2_path_list_understands_both_separators() {
        let win = parse_vst2_paths(r"C:\VST\One;C:\VST\Two");
        assert_eq!(win.len(), 2);
        assert_eq!(win[0], PathBuf::from(r"C:\VST\One"));
        assert_eq!(win[1], PathBuf::from(r"C:\VST\Two"));
        // One drive path has no `;` and must not be split at its colon.
        let one = parse_vst2_paths(r"D:\Plugins\Synth.dll");
        assert_eq!(one, vec![PathBuf::from(r"D:\Plugins\Synth.dll")]);
        // A POSIX VST_PATH arrives colon-separated under Wine.
        let unix = parse_vst2_paths("/home/u/.vst:/usr/lib/vst");
        assert_eq!(unix[0], PathBuf::from(r"Z:\home\u\.vst"));
        assert_eq!(unix[1], PathBuf::from(r"Z:\usr\lib\vst"));
    }

    #[test]
    fn wine_paths_map_to_the_z_drive() {
        assert_eq!(wine_z_path("/usr/lib/vst"), r"Z:\usr\lib\vst");
        assert_eq!(wine_z_path("/home/rose/.vst"), r"Z:\home\rose\.vst");
    }

    #[test]
    fn a_plugin_is_classified_as_effect_or_instrument() {
        // A synth flag wins even if the plugin declares audio inputs.
        assert!(!is_effect_plugin(
            EFF_FLAGS_IS_SYNTH,
            1,
            2,
            2
        ));
        // Category 2 is a synth even without the flag.
        assert!(!is_effect_plugin(0, PLUG_CATEG_SYNTH, 0, 2));
        // No audio input means no insert chain for it.
        assert!(!is_effect_plugin(0, 1, 0, 2));
        assert!(is_effect_plugin(0, 1, 2, 2));
    }

    #[test]
    fn editor_rect_reads_width_and_height_in_any_sign() {
        let r = ERect {
            top: 0,
            left: 0,
            bottom: 280,
            right: 420,
        };
        assert_eq!(editor_rect_size(&r), Some((420, 280)));
        let r = ERect {
            top: -10,
            left: 0,
            bottom: 50,
            right: 80,
        };
        assert_eq!(editor_rect_size(&r), Some((80, 60)));
        assert_eq!(editor_rect_size(&ERect::default()), None);
    }

    #[test]
    fn parameter_state_round_trips_and_rejects_damage() {
        let values = vec![0.0, 0.25, 0.5, 1.0];
        let bytes = encode_param_state(&values);
        assert_eq!(decode_param_state(&bytes), Some(values));
        assert_eq!(decode_param_state(&bytes[..bytes.len() - 1]), None);
        let mut bad = bytes.clone();
        bad[1] = STATE_CHUNK;
        assert_eq!(decode_param_state(&bad), None);
    }

    #[test]
    fn a_midi_event_has_the_abi_field_sizes() {
        let ev = VstMidiEvent::new([0x90, 60, 100]);
        assert_eq!(ev.typ, 1);
        assert_eq!(ev.byte_size, 32);
        assert_eq!(ev.midi_data, [0x90, 60, 100, 0]);
        assert_eq!(std::mem::size_of::<VstMidiEvent>(), 32);
    }

    #[test]
    fn the_effect_struct_matches_the_vst2_64_bit_layout() {
        // The 64-bit AEffect ends at 192 bytes (future[56] last).
        assert_eq!(std::mem::size_of::<AEffect>(), 192);
        assert_eq!(std::mem::offset_of!(AEffect, unique_id), 112);
        assert_eq!(std::mem::offset_of!(AEffect, process_replacing), 120);
    }

    #[test]
    fn fixed_strings_stop_at_the_first_nul() {
        let mut b = [0u8; 16];
        b[..5].copy_from_slice(b"Synth");
        assert_eq!(fixed_cstr(&b), "Synth");
    }

    static FAKE_IDLE_CALLS: std::sync::atomic::AtomicUsize =
        std::sync::atomic::AtomicUsize::new(0);
    static FAKE_CLOSE_CALLS: std::sync::atomic::AtomicUsize =
        std::sync::atomic::AtomicUsize::new(0);
    static FAKE_ASK_RESIZE: AtomicBool = AtomicBool::new(true);

    unsafe extern "C" fn fake_editor_dispatch(
        effect: *mut AEffect,
        opcode: i32,
        _index: i32,
        _value: isize,
        _ptr: *mut c_void,
        _opt: f32,
    ) -> isize {
        match opcode {
            EFF_EDIT_IDLE => {
                FAKE_IDLE_CALLS.fetch_add(1, Ordering::SeqCst);
                if FAKE_ASK_RESIZE.swap(false, Ordering::SeqCst) {
                    // What a plugin does from effEditIdle when its GUI resizes.
                    vst2_master_callback(effect, AM_SIZE_WINDOW, 640, 480, null_mut(), 0.0);
                }
                0
            }
            EFF_EDIT_CLOSE => {
                FAKE_CLOSE_CALLS.fetch_add(1, Ordering::SeqCst);
                0
            }
            _ => 0,
        }
    }

    #[test]
    fn the_editor_handle_idles_and_takes_a_resize_once() {
        FAKE_IDLE_CALLS.store(0, Ordering::SeqCst);
        FAKE_CLOSE_CALLS.store(0, Ordering::SeqCst);
        FAKE_ASK_RESIZE.store(true, Ordering::SeqCst);
        let shared = Arc::new(Vst2Shared::new(48000.0, 512));
        let mut effect: AEffect = unsafe { std::mem::zeroed() };
        effect.magic = EFFECT_MAGIC;
        effect.dispatcher = Some(fake_editor_dispatch);
        effect.user = Arc::as_ptr(&shared) as *mut c_void;
        let handle = Vst2EditorHandle {
            effect: Mutex::new(&mut effect as *mut AEffect as usize),
            shared: shared.clone(),
        };
        assert_eq!(handle.idle(), Some((640, 480)));
        assert_eq!(FAKE_IDLE_CALLS.load(Ordering::SeqCst), 1);
        assert_eq!(handle.idle(), None, "the resize request is consumed once");
        assert_eq!(FAKE_IDLE_CALLS.load(Ordering::SeqCst), 2);
        handle.close();
        assert_eq!(FAKE_CLOSE_CALLS.load(Ordering::SeqCst), 1);
        assert_eq!(handle.idle(), None, "idle is a no-op after close");
        assert_eq!(FAKE_IDLE_CALLS.load(Ordering::SeqCst), 2);
    }

    #[test]
    fn audio_master_size_window_records_valid_sizes_only() {
        let shared = Arc::new(Vst2Shared::new(48000.0, 512));
        let mut effect: AEffect = unsafe { std::mem::zeroed() };
        effect.user = Arc::as_ptr(&shared) as *mut c_void;
        let handle = Vst2EditorHandle {
            effect: Mutex::new(0),
            shared: shared.clone(),
        };
        unsafe {
            assert_eq!(
                vst2_master_callback(&mut effect, AM_SIZE_WINDOW, 500, 320, null_mut(), 0.0),
                1
            );
        }
        assert_eq!(handle.take_resize(), Some((500, 320)));
        assert_eq!(handle.take_resize(), None);
        unsafe {
            assert_eq!(
                vst2_master_callback(&mut effect, AM_SIZE_WINDOW, 0, 320, null_mut(), 0.0),
                0
            );
            assert_eq!(
                vst2_master_callback(&mut effect, AM_SIZE_WINDOW, 9000, 320, null_mut(), 0.0),
                0
            );
        }
        assert_eq!(handle.take_resize(), None);
        assert_eq!(
            unpack_editor_size(shared.editor_size.load(Ordering::Relaxed)),
            (500, 320)
        );
        assert_eq!(editor_window_size(640, 480), Some((640, 480)));
        assert_eq!(editor_window_size(0, 480), None);
    }
}
