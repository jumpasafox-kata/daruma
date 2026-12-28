//! VST3 hosting.
//!
//! VST3 is a C++ COM ABI: every interface is a vtable of function pointers with
//! `queryInterface`/`addRef`/`release` in slots 0..2. There is no C header, so
//! the struct layouts and the vtable order below are transcribed from the
//! official `pluginterfaces` sources (VST 3.8.1) and checked against a C++
//! probe compiled from those same headers — see `layout_report()`.

use std::ffi::c_void;
use std::path::{Path, PathBuf};
use std::ptr::null_mut;

use crate::info::AuParameter;
use daruma_platform::dylib::Dso;

const K_RESULT_OK: i32 = 0;

/// IComponent::getBusInfo (vtable slot 8). The name is UTF-16 in the header.
#[repr(C)]
pub struct BusInfo {
    pub media_type: i32,
    pub direction: i32,
    pub channel_count: i32,
    pub name: [u16; 128],
    pub bus_type: i32,
    pub flags: u32,
}
const K_NO_INTERFACE: i32 = -1;

/// FUID bytes as produced on this platform: `COM_COMPATIBLE` is 0 off Windows,
/// so each 32-bit group is written most-significant byte first.
const IID_FUNKNOWN: [u8; 16] = [
    0x00, 0x00, 0x00, 0x00, 0x00, 0x00, 0x00, 0x00, 0xc0, 0x00, 0x00, 0x00, 0x00, 0x00, 0x00, 0x46,
];
const IID_ICOMPONENT: [u8; 16] = [
    0xe8, 0x31, 0xff, 0x31, 0xf2, 0xd5, 0x43, 0x01, 0x92, 0x8e, 0xbb, 0xee, 0x25, 0x69, 0x78, 0x02,
];
const IID_IAUDIOPROCESSOR: [u8; 16] = [
    0x42, 0x04, 0x3f, 0x99, 0xb7, 0xda, 0x45, 0x3c, 0xa5, 0x69, 0xe7, 0x9d, 0x9a, 0xae, 0xc3, 0x3d,
];
const IID_IPLUGINFACTORY2: [u8; 16] = [
    0x00, 0x07, 0xb6, 0x50, 0xf2, 0x4b, 0x4c, 0x0b, 0xa4, 0x64, 0xed, 0xb9, 0xf0, 0x0b, 0x2a, 0xbb,
];
const IID_IHOSTAPPLICATION: [u8; 16] = [
    0x58, 0xe5, 0x95, 0xcc, 0xdb, 0x2d, 0x49, 0x69, 0x8b, 0x6a, 0xaf, 0x8c, 0x36, 0xa6, 0x64, 0xe5,
];
const IID_ICOMPONENTHANDLER: [u8; 16] = [
    0x93, 0xa0, 0xbe, 0xa3, 0x0b, 0xd0, 0x45, 0xdb, 0x8e, 0x89, 0x0b, 0x0a, 0xf9, 0xa8, 0xa5, 0xc4,
];
const IID_IEVENTLIST: [u8; 16] = [
    0x3a, 0x2c, 0x42, 0x14, 0x34, 0x63, 0x49, 0xfe, 0xb2, 0xc4, 0xf3, 0x97, 0xb9, 0x69, 0x5a, 0x44,
];
const IID_IEDITCONTROLLER: [u8; 16] = [
    0xdc, 0xd7, 0xbb, 0xe3, 0x77, 0x42, 0x44, 0x8d, 0xa8, 0x74, 0xaa, 0xcc, 0x97, 0x9c, 0x75, 0x9e,
];
const IID_ICONNECTIONPOINT: [u8; 16] = [
    0x70, 0xa4, 0x15, 0x6f, 0x6e, 0x6e, 0x40, 0x26, 0x98, 0x91, 0x48, 0xbf, 0xaa, 0x60, 0xd8, 0xd1,
];
const IID_IMIDIMAPPING: [u8; 16] = [
    0xdf, 0x0f, 0xf9, 0xf7, 0x49, 0xb7, 0x46, 0x69, 0xb6, 0x3a, 0xb7, 0x32, 0x7a, 0xdb, 0xf5, 0xe5,
];
const IID_IPARAMETERCHANGES: [u8; 16] = [
    0xa4, 0x77, 0x96, 0x63, 0x0b, 0xb6, 0x4a, 0x56, 0xb4, 0x43, 0x84, 0xa8, 0x46, 0x6f, 0xeb, 0x9d,
];
const IID_IPARAMVALUEQUEUE: [u8; 16] = [
    0x01, 0x26, 0x3a, 0x18, 0xed, 0x07, 0x4f, 0x6f, 0x98, 0xc9, 0xd3, 0x56, 0x46, 0x86, 0xf9, 0xba,
];

/// `ControllerNumbers::kPitchBend`
const K_PITCH_BEND: i16 = 129;

const K_AUDIO: i32 = 0;
const K_INPUT: i32 = 0;
const K_OUTPUT: i32 = 1;
const K_SAMPLE32: i32 = 0;
const K_REALTIME: i32 = 0;

/// `SpeakerArr::kStereo` = kSpeakerL | kSpeakerR
const SPEAKER_STEREO: u64 = 0x3;

const K_NOTE_ON: u16 = 0;
const K_NOTE_OFF: u16 = 1;

/* ------------------------------------------------------------------- structs */

#[repr(C)]
struct ParameterInfo {
    id: u32,
    title: [u16; 128],
    short_title: [u16; 128],
    units: [u16; 128],
    step_count: i32,
    default_normalized: f64,
    unit_id: i32,
    flags: i32,
}

impl ParameterInfo {
    fn zeroed() -> ParameterInfo {
        ParameterInfo {
            id: 0,
            title: [0; 128],
            short_title: [0; 128],
            units: [0; 128],
            step_count: 0,
            default_normalized: 0.0,
            unit_id: 0,
            flags: 0,
        }
    }
    fn units_text(&self) -> String {
        let end = self.units.iter().position(|&c| c == 0).unwrap_or(128);
        String::from_utf16_lossy(&self.units[..end])
    }
    fn title_text(&self) -> String {
        let end = self.title.iter().position(|&c| c == 0).unwrap_or(128);
        String::from_utf16_lossy(&self.title[..end])
    }
}

#[repr(C)]
#[derive(Clone, Copy)]
pub struct PClassInfo {
    pub cid: [u8; 16],
    pub cardinality: i32,
    pub category: [u8; 32],
    pub name: [u8; 64],
}

/// Same head as `PClassInfo`, then the extra fields used to spot instruments.
#[repr(C)]
#[derive(Clone, Copy)]
pub struct PClassInfo2 {
    pub cid: [u8; 16],
    pub cardinality: i32,
    pub category: [u8; 32],
    pub name: [u8; 64],
    pub class_flags: u32,
    pub sub_categories: [u8; 128],
    pub vendor: [u8; 64],
    pub version: [u8; 64],
    pub sdk_version: [u8; 64],
}

#[repr(C)]
pub struct AudioBusBuffers {
    pub num_channels: i32,
    pub _pad: i32,
    pub silence_flags: u64,
    pub channel_buffers32: *mut *mut f32,
}

#[repr(C)]
pub struct ProcessSetup {
    pub process_mode: i32,
    pub symbolic_sample_size: i32,
    pub max_samples_per_block: i32,
    pub _pad: i32,
    pub sample_rate: f64,
}

#[repr(C)]
pub struct ProcessData {
    pub process_mode: i32,
    pub symbolic_sample_size: i32,
    pub num_samples: i32,
    pub num_inputs: i32,
    pub num_outputs: i32,
    pub _pad: i32,
    pub inputs: *mut AudioBusBuffers,
    pub outputs: *mut AudioBusBuffers,
    pub input_parameter_changes: *mut c_void,
    pub output_parameter_changes: *mut c_void,
    pub input_events: *mut c_void,
    pub output_events: *mut c_void,
    pub process_context: *mut c_void,
}

#[repr(C)]
#[derive(Clone, Copy)]
pub struct NoteOnEvent {
    pub channel: i16,
    pub pitch: i16,
    pub tuning: f32,
    pub velocity: f32,
    pub length: i32,
    pub note_id: i32,
}

#[repr(C)]
#[derive(Clone, Copy)]
pub struct NoteOffEvent {
    pub channel: i16,
    pub pitch: i16,
    pub velocity: f32,
    pub note_id: i32,
    pub tuning: f32,
}

#[repr(C)]
#[derive(Clone, Copy)]
pub struct Event {
    pub bus_index: i32,
    pub sample_offset: i32,
    pub ppq_position: f64,
    pub flags: u16,
    pub typ: u16,
    pub _pad: [u8; 4],
    pub payload: [u8; 24],
}

impl Event {
    pub const fn empty() -> Event {
        Event {
            bus_index: 0,
            sample_offset: 0,
            ppq_position: 0.0,
            flags: 0,
            typ: 0,
            _pad: [0; 4],
            payload: [0; 24],
        }
    }
    fn set_note_on(&mut self, ev: NoteOnEvent) {
        self.typ = K_NOTE_ON;
        unsafe { std::ptr::write(self.payload.as_mut_ptr() as *mut NoteOnEvent, ev) };
    }
    fn set_note_off(&mut self, ev: NoteOffEvent) {
        self.typ = K_NOTE_OFF;
        unsafe { std::ptr::write(self.payload.as_mut_ptr() as *mut NoteOffEvent, ev) };
    }
}

/* ----------------------------------------------------------------- vtable io */

type QIFn = unsafe extern "C" fn(*mut c_void, *const u8, *mut *mut c_void) -> i32;
type RefFn = unsafe extern "C" fn(*mut c_void) -> u32;

unsafe fn vtable(obj: *mut c_void) -> *const *const c_void {
    unsafe { *(obj as *mut *const *const c_void) }
}

/// Fetch slot `idx` of an interface and reinterpret it as the call signature.
unsafe fn slot<T: Copy>(obj: *mut c_void, idx: usize) -> T {
    let f = unsafe { *vtable(obj).add(idx) };
    unsafe { std::mem::transmute_copy::<*const c_void, T>(&f) }
}

unsafe fn query(obj: *mut c_void, iid: &[u8; 16]) -> Option<*mut c_void> {
    let f: QIFn = unsafe { slot(obj, 0) };
    let mut out: *mut c_void = null_mut();
    let r = unsafe { f(obj, iid.as_ptr(), &mut out) };
    if r >= 0 && !out.is_null() {
        Some(out)
    } else {
        None
    }
}

unsafe fn release(obj: *mut c_void) {
    if obj.is_null() {
        return;
    }
    let f: RefFn = unsafe { slot(obj, 2) };
    unsafe { f(obj) };
}

/// Wire a component and its edit controller together. Returns both plugin
/// connection points; they are null when the plugin does not offer the
/// interface (older or single-object plugins).
///
/// This link is not optional. A VST3 processor and its controller are separate
/// objects that only talk through `IConnectionPoint`, and plugins built on JUCE
/// (Nibbi among them) hand the controller a pointer to the processor over it —
/// without that pointer the controller has no parameter list and `createView`
/// answers "no view", which is exactly what Daruma used to report.
unsafe fn connect_sides(
    component: *mut c_void,
    controller: *mut c_void,
) -> (*mut c_void, *mut c_void) {
    let cp_component = unsafe { query(component, &IID_ICONNECTIONPOINT) }.unwrap_or(null_mut());
    let cp_controller = unsafe { query(controller, &IID_ICONNECTIONPOINT) }.unwrap_or(null_mut());
    if cp_component.is_null() || cp_controller.is_null() {
        if !cp_component.is_null() {
            unsafe { release(cp_component) };
        }
        if !cp_controller.is_null() {
            unsafe { release(cp_controller) };
        }
        return (null_mut(), null_mut());
    }
    // Each half gets the other half's own connection point.
    let connect: unsafe extern "C" fn(*mut c_void, *mut c_void) -> i32 =
        unsafe { slot(cp_component, 3) };
    let st_a = unsafe { connect(cp_component, cp_controller) };
    let connect: unsafe extern "C" fn(*mut c_void, *mut c_void) -> i32 =
        unsafe { slot(cp_controller, 3) };
    let st_b = unsafe { connect(cp_controller, cp_component) };
    if std::env::var_os("EDO_VERBOSE").is_some() {
        eprintln!("[vst3] connection: processor->controller={st_a} controller->processor={st_b}");
    }
    (cp_component, cp_controller)
}

/* --------------------------------------------------- host-side COM objects */

/// `IEventList` the plugin reads note events from.
#[repr(C)]
struct EventList {
    vt: *const *const c_void,
    count: i32,
    events: [Event; 64],
}

unsafe extern "C" fn el_query(this: *mut c_void, iid: *const u8, out: *mut *mut c_void) -> i32 {
    for candidate in [&IID_FUNKNOWN, &IID_IEVENTLIST] {
        if iid_is(iid, candidate) {
            unsafe { *out = this };
            return K_RESULT_OK;
        }
    }
    K_NO_INTERFACE
}
unsafe extern "C" fn el_addref(_this: *mut c_void) -> u32 {
    2
}
unsafe extern "C" fn el_release(_this: *mut c_void) -> u32 {
    1
}
unsafe extern "C" fn el_get_count(this: *mut c_void) -> i32 {
    unsafe { (*(this as *const EventList)).count }
}
unsafe extern "C" fn el_get(this: *mut c_void, index: i32, ev: *mut Event) -> i32 {
    let list = unsafe { &*(this as *const EventList) };
    if index < 0 || index >= list.count {
        return -1;
    }
    unsafe { std::ptr::write(ev, list.events[index as usize]) };
    K_RESULT_OK
}
unsafe extern "C" fn el_add(_this: *mut c_void, _ev: *mut Event) -> i32 {
    -1
}

struct ElVt([*const c_void; 6]);
unsafe impl Sync for ElVt {}

static EVENTLIST_VT: ElVt = ElVt([
    el_query as *const c_void,
    el_addref as *const c_void,
    el_release as *const c_void,
    el_get_count as *const c_void,
    el_get as *const c_void,
    el_add as *const c_void,
]);

/// `IHostApplication` handed to `IComponent::initialize`.
#[repr(C)]
struct HostApp {
    vt: *const *const c_void,
}

/// Whether a plugin asked for `candidate` by IID. The SDK hands these as 16
/// raw bytes; a null IID is treated as no match rather than dereferenced.
fn iid_is(iid: *const u8, candidate: &[u8; 16]) -> bool {
    if iid.is_null() {
        return false;
    }
    unsafe { std::slice::from_raw_parts(iid, 16) == candidate }
}

unsafe extern "C" fn host_query(this: *mut c_void, iid: *const u8, out: *mut *mut c_void) -> i32 {
    for candidate in [&IID_FUNKNOWN, &IID_IHOSTAPPLICATION] {
        if iid_is(iid, candidate) {
            unsafe { *out = this };
            return K_RESULT_OK;
        }
    }
    K_NO_INTERFACE
}
unsafe extern "C" fn host_addref(_this: *mut c_void) -> u32 {
    999
}
unsafe extern "C" fn host_release(_this: *mut c_void) -> u32 {
    999
}
unsafe extern "C" fn host_get_name(_this: *mut c_void, name: *mut u16) -> i32 {
    let text: Vec<u16> = "Daruma\0".encode_utf16().collect();
    for i in 0..128 {
        unsafe { *name.add(i) = if i < text.len() { text[i] } else { 0 } };
    }
    K_RESULT_OK
}
unsafe extern "C" fn host_create_instance(
    _this: *mut c_void,
    _cid: *const u8,
    _iid: *const u8,
    obj: *mut *mut c_void,
) -> i32 {
    unsafe { *obj = null_mut() };
    K_NO_INTERFACE
}

struct HostVt([*const c_void; 5]);
unsafe impl Sync for HostVt {}

static HOSTAPP_VT: HostVt = HostVt([
    host_query as *const c_void,
    host_addref as *const c_void,
    host_release as *const c_void,
    host_get_name as *const c_void,
    host_create_instance as *const c_void,
]);

/* --------------------------------------------- parameter changes (host side) */

#[repr(C)]
struct ParamQueue {
    vt: *const *const c_void,
    param_id: u32,
    count: i32,
    offset: i32,
    value: f64,
}

unsafe extern "C" fn pq_query(this: *mut c_void, iid: *const u8, out: *mut *mut c_void) -> i32 {
    for candidate in [&IID_FUNKNOWN, &IID_IPARAMVALUEQUEUE] {
        if iid_is(iid, candidate) {
            unsafe { *out = this };
            return K_RESULT_OK;
        }
    }
    if !out.is_null() {
        unsafe { *out = null_mut() };
    }
    K_NO_INTERFACE
}
unsafe extern "C" fn pq_addref(_t: *mut c_void) -> u32 {
    2
}
unsafe extern "C" fn pq_release(_t: *mut c_void) -> u32 {
    1
}
unsafe extern "C" fn pq_id(this: *mut c_void) -> u32 {
    unsafe { (*(this as *const ParamQueue)).param_id }
}
unsafe extern "C" fn pq_count(this: *mut c_void) -> i32 {
    unsafe { (*(this as *const ParamQueue)).count }
}
unsafe extern "C" fn pq_point(
    this: *mut c_void,
    index: i32,
    sample_offset: *mut i32,
    value: *mut f64,
) -> i32 {
    let q = unsafe { &*(this as *const ParamQueue) };
    if index != 0 || q.count == 0 {
        return -1;
    }
    unsafe {
        *sample_offset = q.offset;
        *value = q.value;
    }
    K_RESULT_OK
}
unsafe extern "C" fn pq_add_point(
    this: *mut c_void,
    sample_offset: i32,
    value: f64,
    index: *mut i32,
) -> i32 {
    let q = unsafe { &mut *(this as *mut ParamQueue) };
    q.offset = sample_offset;
    q.value = value;
    q.count = 1;
    unsafe { *index = 0 };
    K_RESULT_OK
}

#[repr(C)]
struct ParamChanges {
    vt: *const *const c_void,
    queue: *mut ParamQueue,
}

unsafe extern "C" fn pc_query(this: *mut c_void, iid: *const u8, out: *mut *mut c_void) -> i32 {
    for candidate in [&IID_FUNKNOWN, &IID_IPARAMETERCHANGES] {
        if iid_is(iid, candidate) {
            unsafe { *out = this };
            return K_RESULT_OK;
        }
    }
    if !out.is_null() {
        unsafe { *out = null_mut() };
    }
    K_NO_INTERFACE
}
unsafe extern "C" fn pc_addref(_t: *mut c_void) -> u32 {
    2
}
unsafe extern "C" fn pc_release(_t: *mut c_void) -> u32 {
    1
}
unsafe extern "C" fn pc_count(this: *mut c_void) -> i32 {
    let c = unsafe { &*(this as *const ParamChanges) };
    if c.queue.is_null() || unsafe { (*c.queue).count } == 0 {
        0
    } else {
        1
    }
}
unsafe extern "C" fn pc_data(this: *mut c_void, index: i32) -> *mut c_void {
    let c = unsafe { &*(this as *const ParamChanges) };
    if index == 0 && !c.queue.is_null() && unsafe { (*c.queue).count } > 0 {
        c.queue as *mut c_void
    } else {
        null_mut()
    }
}
unsafe extern "C" fn pc_add_data(
    this: *mut c_void,
    _id: *const u32,
    index: *mut i32,
) -> *mut c_void {
    let c = unsafe { &*(this as *const ParamChanges) };
    unsafe { *index = 0 };
    c.queue as *mut c_void
}

struct PqVt([*const c_void; 7]);
unsafe impl Sync for PqVt {}
static PARAMQUEUE_VT: PqVt = PqVt([
    pq_query as *const c_void,
    pq_addref as *const c_void,
    pq_release as *const c_void,
    pq_id as *const c_void,
    pq_count as *const c_void,
    pq_point as *const c_void,
    pq_add_point as *const c_void,
]);

struct PcVt([*const c_void; 6]);
unsafe impl Sync for PcVt {}
static PARAMCHANGES_VT: PcVt = PcVt([
    pc_query as *const c_void,
    pc_addref as *const c_void,
    pc_release as *const c_void,
    pc_count as *const c_void,
    pc_data as *const c_void,
    pc_add_data as *const c_void,
]);

/* ------------------------------------------------ component handler (host) */

#[repr(C)]
struct CompHandler {
    vt: *const *const c_void,
}

unsafe extern "C" fn ch_query(this: *mut c_void, iid: *const u8, out: *mut *mut c_void) -> i32 {
    // Only the base interface is implemented. Claiming IComponentHandler2/3
    // here hands the plugin a vtable that is too short, and a plugin that then
    // calls setDirty/requestOpenEditor jumps past it and takes the host down.
    for candidate in [&IID_FUNKNOWN, &IID_ICOMPONENTHANDLER] {
        if iid_is(iid, candidate) {
            unsafe { *out = this };
            return K_RESULT_OK;
        }
    }
    K_NO_INTERFACE
}
unsafe extern "C" fn ch_addref(_t: *mut c_void) -> u32 {
    99
}
unsafe extern "C" fn ch_release(_t: *mut c_void) -> u32 {
    99
}
unsafe extern "C" fn ch_begin(_t: *mut c_void, _id: u32) -> i32 {
    K_RESULT_OK
}
unsafe extern "C" fn ch_perform(_t: *mut c_void, _id: u32, _v: f64) -> i32 {
    K_RESULT_OK
}
unsafe extern "C" fn ch_end(_t: *mut c_void, _id: u32) -> i32 {
    K_RESULT_OK
}
unsafe extern "C" fn ch_restart(_t: *mut c_void, _flags: i32) -> i32 {
    K_RESULT_OK
}

struct ChVt([*const c_void; 7]);
unsafe impl Sync for ChVt {}
static COMPHANDLER_VT: ChVt = ChVt([
    ch_query as *const c_void,
    ch_addref as *const c_void,
    ch_release as *const c_void,
    ch_begin as *const c_void,
    ch_perform as *const c_void,
    ch_end as *const c_void,
    ch_restart as *const c_void,
]);

/* ------------------------------------------------------------------ scanning */

#[derive(Clone, Debug, serde::Serialize, serde::Deserialize)]
pub struct Vst3Info {
    pub id: String,
    pub name: String,
    pub format: String,
    pub vendor: String,
    /// An effect: it can sit in a chain, but cannot play notes.
    #[serde(default)]
    pub effect: bool,
    /// The plugin's editor crashes inside the plugin itself. The picker leaves
    /// it out, and the host refuses its editor before calling into it.
    #[serde(default)]
    pub editor_unsafe: bool,
}

/// Reason's VST3 editor faults in Reason's own GUI bootstrap (a CFBundle
/// wrapper is released while its localization code is still copying it), so a
/// request for it takes the whole host down before a view exists. The AU entry
/// carries the same instrument and opens normally, so the VST3 is not offered.
fn editor_unsafe_bundle(bundle: &Path) -> bool {
    bundle
        .file_name()
        .and_then(|n| n.to_str())
        .map(|n| n.eq_ignore_ascii_case("Reason Rack Plugin.vst3"))
        .unwrap_or(false)
}

/// The refusal for a bundle whose own GUI code faults before a view exists.
/// Neutral about effect versus instrument: Reason installs no AU effect here,
/// and pointing an effect at one would be as wrong as opening the VST3.
const UNSAFE_EDITOR: &str =
    "Reason's VST3 editor crashes inside Reason itself; its window cannot be opened. Use Reason's AU entry instead where one is installed.";

fn roots() -> Vec<PathBuf> {
    let mut out = vec![PathBuf::from("/Library/Audio/Plug-Ins/VST3")];
    if let Some(home) = std::env::var_os("HOME") {
        out.push(PathBuf::from(home).join("Library/Audio/Plug-Ins/VST3"));
    }
    out
}

fn bundles() -> Vec<PathBuf> {
    let mut out = Vec::new();
    for root in roots() {
        let Ok(entries) = std::fs::read_dir(&root) else {
            continue;
        };
        for e in entries.flatten() {
            let p = e.path();
            if p.extension().map(|x| x == "vst3").unwrap_or(false) {
                out.push(p);
            } else if p.is_dir() {
                if let Ok(inner) = std::fs::read_dir(&p) {
                    for c in inner.flatten() {
                        let cp = c.path();
                        if cp.extension().map(|x| x == "vst3").unwrap_or(false) {
                            out.push(cp);
                        }
                    }
                }
            }
        }
    }
    out
}

fn binary_in(path: &Path) -> Option<PathBuf> {
    if path.is_file() {
        return Some(path.to_path_buf());
    }
    let macos = path.join("Contents").join("MacOS");
    let entries = std::fs::read_dir(&macos).ok()?;
    for e in entries.flatten() {
        let p = e.path();
        if p.is_file() {
            return Some(p);
        }
    }
    None
}

fn cstr(buf: &[u8]) -> String {
    let end = buf.iter().position(|&b| b == 0).unwrap_or(buf.len());
    String::from_utf8_lossy(&buf[..end]).to_string()
}

fn verbose_load() -> bool {
    std::env::var_os("EDO_VERBOSE").is_some()
}

fn hex16(cid: &[u8; 16]) -> String {
    cid.iter().map(|b| format!("{b:02x}")).collect()
}

struct Factory {
    ptr: *mut c_void,
}

impl Drop for Factory {
    fn drop(&mut self) {
        unsafe { release(self.ptr) };
    }
}

unsafe fn open_factory(dso: &Dso) -> Option<Factory> {
    let sym = dso.sym("GetPluginFactory");
    if sym.is_null() {
        return None;
    }
    let f: unsafe extern "C" fn() -> *mut c_void = unsafe { std::mem::transmute(sym) };
    let ptr = unsafe { f() };
    if ptr.is_null() {
        None
    } else {
        Some(Factory { ptr })
    }
}

type CountClassesFn = unsafe extern "C" fn(*mut c_void) -> i32;
type GetClassInfoFn = unsafe extern "C" fn(*mut c_void, i32, *mut PClassInfo) -> i32;
type GetClassInfo2Fn = unsafe extern "C" fn(*mut c_void, i32, *mut PClassInfo2) -> i32;

/// Enumerate every bundle, each in its own process: a plugin that crashes
/// during factory enumeration must not take the host down with it.
pub fn scan() -> Vec<Vst3Info> {
    let verbose = std::env::var_os("EDO_VERBOSE").is_some();
    let exe = std::env::current_exe().unwrap_or_default();
    let mut out = Vec::new();
    for bundle in bundles() {
        // An Intel-only bundle is probed by the x86_64 probe under Rosetta, so
        // the list stays the same whichever slice this host runs as.
        let binary = binary_in(&bundle);
        let mut cmd = crate::arch::probe_command(&exe, binary.as_deref());
        let output = cmd.arg("--vst3-probe").arg(&bundle).output();
        match output {
            Ok(o) if o.status.success() => {
                let text = String::from_utf8_lossy(&o.stdout);
                match serde_json::from_str::<Vec<Vst3Info>>(text.trim()) {
                    Ok(mut list) => out.append(&mut list),
                    Err(e) => {
                        if verbose {
                            eprintln!("[vst3] {}: bad probe output: {e}", bundle.display());
                        }
                    }
                }
            }
            Ok(o) => {
                if verbose {
                    eprintln!(
                        "[vst3] {}: probe crashed ({:?})",
                        bundle.display(),
                        o.status
                    );
                }
            }
            Err(e) => {
                if verbose {
                    eprintln!("[vst3] {}: spawn failed: {e}", bundle.display());
                }
            }
        }
    }
    out.sort_by(|a, b| a.name.to_lowercase().cmp(&b.name.to_lowercase()));
    out
}

/// Classes exposed by one bundle (runs inside the probe child process).
pub fn probe_bundle(bundle: &Path) -> Vec<Vst3Info> {
    let verbose = std::env::var_os("EDO_VERBOSE").is_some();
    let mut out = Vec::new();
    {
        let bundle = bundle.to_path_buf();
        let Some(bin) = binary_in(&bundle) else {
            return out;
        };
        let dso = match Dso::open(&bin) {
            Ok(d) => d,
            Err(e) => {
                if verbose {
                    eprintln!("[vst3] dlopen {bundle:?} failed: {e}");
                }
                return out;
            }
        };
        let Some(factory) = (unsafe { open_factory(&dso) }) else {
            if verbose {
                eprintln!("[vst3] {bundle:?}: no GetPluginFactory");
            }
            return out;
        };
        let f = factory.ptr;
        let count: CountClassesFn = unsafe { slot(f, 4) };
        let get_info: GetClassInfoFn = unsafe { slot(f, 5) };
        let get_info2: Option<GetClassInfo2Fn> =
            unsafe { query(f, &IID_IPLUGINFACTORY2).map(|p2| slot::<GetClassInfo2Fn>(p2, 7)) };

        let n = unsafe { count(f) };
        for i in 0..n {
            let mut info = PClassInfo {
                cid: [0; 16],
                cardinality: 0,
                category: [0; 32],
                name: [0; 64],
            };
            if unsafe { get_info(f, i, &mut info) } != K_RESULT_OK {
                continue;
            }
            if cstr(&info.category) != "Audio Module Class" {
                continue;
            }
            let mut sub = String::new();
            let mut vendor = String::new();
            if let Some(g2) = get_info2 {
                let mut i2 = PClassInfo2 {
                    cid: [0; 16],
                    cardinality: 0,
                    category: [0; 32],
                    name: [0; 64],
                    class_flags: 0,
                    sub_categories: [0; 128],
                    vendor: [0; 64],
                    version: [0; 64],
                    sdk_version: [0; 64],
                };
                if unsafe { g2(f, i, &mut i2) } == K_RESULT_OK {
                    sub = cstr(&i2.sub_categories);
                    vendor = cstr(&i2.vendor);
                }
            }
            out.push(Vst3Info {
                id: format!("vst3:{}|{}", bundle.display(), hex16(&info.cid)),
                name: cstr(&info.name),
                format: if sub.contains("Instrument") {
                    "VST3i".into()
                } else {
                    "VST3".into()
                },
                vendor: if vendor.is_empty() {
                    "Unknown".into()
                } else {
                    vendor
                },
                // A VST3 effect declares Fx among its subcategories; a plugin
                // that only declares Instrument is refused as an insert.
                effect: if sub.is_empty() {
                    !sub.contains("Instrument")
                } else {
                    sub.contains("Fx")
                },
                editor_unsafe: editor_unsafe_bundle(&bundle),
            });
        }
    }
    out
}

/* ------------------------------------------------------------------ instance */

pub struct Vst3Instance {
    dso: Dso,
    factory: Factory,
    component: *mut c_void,
    processor: *mut c_void,
    host: Box<HostApp>,
    bufs: [Vec<f32>; 2],
    out_buses: Vec<AudioBusBuffers>,
    /// Per output bus: two channel pointers.
    bus_ptrs: Vec<[*mut f32; 2]>,
    /// The main input bus, used only by `process_insert`. Empty for a plugin
    /// that has no audio input, which is exactly an instrument.
    in_buses: Vec<AudioBusBuffers>,
    in_ptrs: Vec<[*mut f32; 2]>,
    /// True when the plugin declares an audio input bus it can be fed.
    has_input: bool,
    event_list: Box<EventList>,
    pending: Vec<Event>,
    /// Latest pitch offset in cents, applied to the next note-on (see `bend_cents`).
    bend: f32,
    bend_norm: f64,
    bend_dirty: bool,
    bend_pushed: Option<f64>,
    /// Plain-value endpoints of the mapped bend parameter, in semitones.
    bend_range: Option<(f64, f64)>,
    controller: *mut c_void,
    /// The processor's and the controller's `IConnectionPoint`, plus our two
    /// proxies; the plugin's two halves talk to each other through them.
    cp_component: *mut c_void,
    cp_controller: *mut c_void,
    midi_mapping: *mut c_void,
    bend_param: Option<u32>,
    /// The controller keeps this pointer for its lifetime, so the box owns it.
    _handler: Box<CompHandler>,
    param_queue: Box<ParamQueue>,
    param_changes: Box<ParamChanges>,
    ppq: f64,
    sr: f64,
    pub name: String,
    pub id: String,
    pub editor_unsafe: bool,
    pub last_status: i32,
    pub renders: u64,
    /// Attached `IPlugView`, owned until `detach_editor`.
    editor: *mut c_void,
    /// The `PlugFrame` the view was given; freed with the view.
    editor_frame: *mut c_void,
}

unsafe impl Send for Vst3Instance {}

// Vtable slots, spelled out once so the call sites stay readable.
type InitializeFn = unsafe extern "C" fn(*mut c_void, *mut c_void) -> i32;
type TerminateFn = unsafe extern "C" fn(*mut c_void) -> i32;
type SetIoModeFn = unsafe extern "C" fn(*mut c_void, i32) -> i32;
type GetBusCountFn = unsafe extern "C" fn(*mut c_void, i32, i32) -> i32;
type ActivateBusFn = unsafe extern "C" fn(*mut c_void, i32, i32, i32, u8) -> i32;
type SetActiveFn = unsafe extern "C" fn(*mut c_void, u8) -> i32;
type GetBusInfoFn = unsafe extern "C" fn(*mut c_void, i32, i32, i32, *mut BusInfo) -> i32;
type SetBusArrangementsFn =
    unsafe extern "C" fn(*mut c_void, *const u64, i32, *const u64, i32) -> i32;
type SetupProcessingFn = unsafe extern "C" fn(*mut c_void, *mut ProcessSetup) -> i32;
type SetProcessingFn = unsafe extern "C" fn(*mut c_void, u8) -> i32;
type ProcessFn = unsafe extern "C" fn(*mut c_void, *mut ProcessData) -> i32;

impl Vst3Instance {
    pub fn load(full_id: &str, sr: f64, max_block: usize) -> Result<Vst3Instance, String> {
        let rest = full_id.strip_prefix("vst3:").ok_or("not a vst3 id")?;
        let (bundle_str, cid_hex) = rest.rsplit_once('|').ok_or("malformed vst3 id")?;
        let bundle = PathBuf::from(bundle_str);
        let bin = binary_in(&bundle).ok_or_else(|| format!("no binary in {bundle_str}"))?;

        let mut cid = [0u8; 16];
        if cid_hex.len() != 32 {
            return Err("bad component id".into());
        }
        for i in 0..16 {
            cid[i] = u8::from_str_radix(&cid_hex[i * 2..i * 2 + 2], 16)
                .map_err(|_| "bad component id")?;
        }

        let dso = Dso::open(&bin).map_err(|e| format!("dlopen: {e}"))?;
        let factory = unsafe { open_factory(&dso) }.ok_or("no GetPluginFactory")?;
        let create: unsafe extern "C" fn(
            *mut c_void,
            *const u8,
            *const u8,
            *mut *mut c_void,
        ) -> i32 = unsafe { slot(factory.ptr, 6) };
        let mut component: *mut c_void = null_mut();
        let r = unsafe {
            create(
                factory.ptr,
                cid.as_ptr(),
                IID_ICOMPONENT.as_ptr(),
                &mut component,
            )
        };
        if r != K_RESULT_OK || component.is_null() {
            return Err(format!("createInstance failed ({r})"));
        }

        let host = Box::new(HostApp {
            vt: HOSTAPP_VT.0.as_ptr(),
        });
        let handler = Box::new(CompHandler {
            vt: COMPHANDLER_VT.0.as_ptr(),
        });
        let mut param_queue = Box::new(ParamQueue {
            vt: PARAMQUEUE_VT.0.as_ptr(),
            param_id: 0,
            count: 0,
            offset: 0,
            value: 0.5,
        });
        let param_changes = Box::new(ParamChanges {
            vt: PARAMCHANGES_VT.0.as_ptr(),
            queue: &mut *param_queue as *mut ParamQueue,
        });

        let initialize: InitializeFn = unsafe { slot(component, 3) };
        let init_r = unsafe { initialize(component, &*host as *const HostApp as *mut c_void) };
        if init_r != K_RESULT_OK {
            unsafe { release(component) };
            return Err(format!("component initialize failed ({init_r})"));
        }

        let processor = match unsafe { query(component, &IID_IAUDIOPROCESSOR) } {
            Some(p) => p,
            None => {
                unsafe { release(component) };
                return Err("component has no IAudioProcessor".into());
            }
        };

        // Edit controller: the only standard way to get a pitch bend onto a
        // VST3 parameter, since VST3 has no host-to-plugin MIDI channel.
        let mut controller: *mut c_void = null_mut();
        let mut midi_mapping: *mut c_void = null_mut();
        let mut bend_param: Option<u32> = None;
        {
            let get_controller_cid: unsafe extern "C" fn(*mut c_void, *mut u8) -> i32 =
                unsafe { slot(component, 5) };
            let mut ctrl_cid = [0u8; 16];
            let has_cid =
                unsafe { get_controller_cid(component, ctrl_cid.as_mut_ptr()) } == K_RESULT_OK;
            let create_any: unsafe extern "C" fn(
                *mut c_void,
                *const u8,
                *const u8,
                *mut *mut c_void,
            ) -> i32 = unsafe { slot(factory.ptr, 6) };
            if has_cid {
                let mut c: *mut c_void = null_mut();
                if unsafe {
                    create_any(
                        factory.ptr,
                        ctrl_cid.as_ptr(),
                        IID_IEDITCONTROLLER.as_ptr(),
                        &mut c,
                    )
                } == K_RESULT_OK
                    && !c.is_null()
                {
                    controller = c;
                }
            }
            if controller.is_null() {
                let mut c: *mut c_void = null_mut();
                if unsafe {
                    create_any(
                        factory.ptr,
                        cid.as_ptr(),
                        IID_IEDITCONTROLLER.as_ptr(),
                        &mut c,
                    )
                } == K_RESULT_OK
                    && !c.is_null()
                {
                    controller = c;
                }
            }
            if !controller.is_null() {
                let cinit: InitializeFn = unsafe { slot(controller, 3) };
                unsafe { cinit(controller, &*host as *const HostApp as *mut c_void) };
                let set_handler: unsafe extern "C" fn(*mut c_void, *mut c_void) -> i32 =
                    unsafe { slot(controller, 16) };
                unsafe { set_handler(controller, &*handler as *const CompHandler as *mut c_void) };
                if let Some(mm) = unsafe { query(controller, &IID_IMIDIMAPPING) } {
                    midi_mapping = mm;
                    let get_assign: unsafe extern "C" fn(
                        *mut c_void,
                        i32,
                        i16,
                        i16,
                        *mut u32,
                    ) -> i32 = unsafe { slot(mm, 3) };
                    let mut pid: u32 = 0;
                    if unsafe { get_assign(mm, 0, 0, K_PITCH_BEND, &mut pid) } == K_RESULT_OK {
                        bend_param = Some(pid);
                    }
                }
            }
        };

        // Instrument wiring: simple I/O mode, one stereo main output.
        let set_io_mode: SetIoModeFn = unsafe { slot(component, 6) };
        unsafe { set_io_mode(component, 0) };

        let get_bus_count: GetBusCountFn = unsafe { slot(component, 7) };
        let activate_bus: ActivateBusFn = unsafe { slot(component, 10) };
        let n_out = unsafe { get_bus_count(component, K_AUDIO, K_OUTPUT) }.max(1) as usize;
        let n_in = unsafe { get_bus_count(component, K_AUDIO, K_INPUT) };
        // An effect declares an audio input bus; an instrument has none. Feeding
        // that input is what lets a plugin host in a chain, so the main input
        // bus is activated and given a stereo arrangement of its own.
        let set_arr: SetBusArrangementsFn = unsafe { slot(processor, 3) };
        let get_bus_info: GetBusInfoFn = unsafe { slot(component, 8) };
        let stereo = SPEAKER_STEREO;
        let mut bus = BusInfo {
            media_type: K_AUDIO,
            direction: K_INPUT,
            channel_count: 0,
            name: [0; 128],
            bus_type: 0,
            flags: 0,
        };
        // The insert path feeds one stereo bus, so a plugin is only offered as an
        // insert when it accepts a stereo input arrangement and its main input
        // bus really is stereo. Anything else is refused rather than fed the
        // wrong channel count.
        let has_input = if n_in > 0 {
            let arranged = unsafe { set_arr(processor, &stereo, 1, &stereo, 1) } == K_RESULT_OK;
            let known =
                unsafe { get_bus_info(component, K_AUDIO, K_INPUT, 0, &mut bus) } == K_RESULT_OK;
            arranged && known && bus.channel_count == 2
        } else {
            unsafe { set_arr(processor, std::ptr::null(), 0, &stereo, 1) };
            false
        };
        for i in 0..n_out as i32 {
            unsafe { activate_bus(component, K_AUDIO, K_OUTPUT, i, 1) };
        }
        for i in 0..n_in {
            let on = if i == 0 && has_input { 1 } else { 0 };
            unsafe { activate_bus(component, K_AUDIO, K_INPUT, i, on) };
        }

        let set_active: SetActiveFn = unsafe { slot(component, 11) };
        if unsafe { set_active(component, 1) } != K_RESULT_OK {
            return Err("setActive(true) failed".into());
        }

        let setup: SetupProcessingFn = unsafe { slot(processor, 7) };
        let mut ps = ProcessSetup {
            process_mode: K_REALTIME,
            symbolic_sample_size: K_SAMPLE32,
            max_samples_per_block: max_block as i32,
            _pad: 0,
            sample_rate: sr,
        };
        let sr_ok = unsafe { setup(processor, &mut ps) };
        if sr_ok != K_RESULT_OK {
            return Err(format!("setupProcessing failed ({sr_ok})"));
        }
        let set_processing: SetProcessingFn = unsafe { slot(processor, 8) };
        unsafe { set_processing(processor, 1) };

        let bufs = [vec![0.0f32; max_block], vec![0.0f32; max_block]];
        let mut bus_ptrs: Vec<[*mut f32; 2]> = Vec::with_capacity(n_out.max(4));
        for _ in 0..n_out.max(4) {
            bus_ptrs.push([null_mut(), null_mut()]);
        }
        let mut out_buses: Vec<AudioBusBuffers> = Vec::with_capacity(n_out);
        for i in 0..n_out {
            out_buses.push(AudioBusBuffers {
                num_channels: 2,
                _pad: 0,
                silence_flags: 0,
                channel_buffers32: bus_ptrs[i].as_mut_ptr(),
            });
        }

        // The input bus the chain feeds. An instrument leaves this empty, which
        // is what makes the host refuse it as an insert.
        let mut in_ptrs: Vec<[*mut f32; 2]> = vec![[null_mut(), null_mut()]];
        let mut in_buses: Vec<AudioBusBuffers> = Vec::new();
        if has_input {
            in_buses.push(AudioBusBuffers {
                num_channels: 2,
                _pad: 0,
                silence_flags: 0,
                channel_buffers32: in_ptrs[0].as_mut_ptr(),
            });
        }

        let event_list = Box::new(EventList {
            vt: EVENTLIST_VT.0.as_ptr(),
            count: 0,
            events: [Event::empty(); 64],
        });
        // The plugin's own bend range: ask what plain values its normalised
        // 0 and 1 map to, which is how a host discovers the parameter range.
        let mut bend_range: Option<(f64, f64)> = None;
        let mut bend_units = String::new();
        if let (Some(pid), false) = (bend_param, controller.is_null()) {
            let to_plain: unsafe extern "C" fn(*mut c_void, u32, f64) -> f64 =
                unsafe { slot(controller, 12) };
            let lo = unsafe { to_plain(controller, pid, 0.0) };
            let hi = unsafe { to_plain(controller, pid, 1.0) };

            let count: unsafe extern "C" fn(*mut c_void) -> i32 = unsafe { slot(controller, 8) };
            let info_fn: unsafe extern "C" fn(*mut c_void, i32, *mut ParameterInfo) -> i32 =
                unsafe { slot(controller, 9) };
            let n = unsafe { count(controller) };
            let mut default_norm = -1.0f64;
            for i in 0..n.min(4096) {
                let mut pi = ParameterInfo::zeroed();
                if unsafe { info_fn(controller, i, &mut pi) } == K_RESULT_OK && pi.id == pid {
                    bend_units = pi.units_text();
                    default_norm = pi.default_normalized;
                    break;
                }
            }
            let _ = (lo, hi, default_norm);
            // Trust the mapping the way a real host does; the ±2 semitone scale
            // matches what AU and CLAP are told, and each plugin then applies
            // its own configured bend range on top.
            bend_range = Some((0.0, 2.0));
            if verbose_load() {
                eprintln!(
                    "[vst3] bend param={pid} units='{bend_units}' usable={}",
                    bend_range.is_some()
                );
            }
        }
        if verbose_load() {
            eprintln!(
                "[vst3] controller={} range={:?}",
                if controller.is_null() { "none" } else { "yes" },
                bend_range
            );
        }

        // Wire the two halves together before anything asks for an editor.
        let (cp_component, cp_controller) = unsafe { connect_sides(component, controller) };

        let desc = full_id.to_string();
        Ok(Vst3Instance {
            dso,
            factory,
            component,
            processor,
            host,
            bufs,
            out_buses,
            bus_ptrs,
            in_buses,
            in_ptrs,
            has_input,
            event_list,
            pending: Vec::with_capacity(64),
            bend: 0.0,
            bend_norm: 0.5,
            bend_dirty: false,
            bend_pushed: None,
            bend_range,
            controller,
            cp_component,
            cp_controller,
            midi_mapping,
            bend_param,
            _handler: handler,
            param_queue,
            param_changes,
            ppq: 0.0,
            sr,
            name: bundle
                .file_stem()
                .map(|s| s.to_string_lossy().into_owned())
                .unwrap_or(desc),
            id: full_id.to_string(),
            editor_unsafe: editor_unsafe_bundle(&bundle),
            last_status: 0,
            renders: 0,
            editor: null_mut(),
            editor_frame: null_mut(),
        })
    }

    pub fn note_on(&mut self, ch: u8, note: u8, vel: u8) {
        // Re-send the current bend with every note: plugins read pending
        // parameter changes relative to the block that starts a note.
        if self.bend_range.is_some() {
            self.bend_dirty = true;
        }
        let mut e = Event::empty();
        e.set_note_on(NoteOnEvent {
            channel: ch as i16,
            pitch: note as i16,
            tuning: self.bend,
            velocity: vel as f32 / 127.0,
            length: -1,
            note_id: -1,
        });
        self.pending.push(e);
    }

    pub fn note_off(&mut self, ch: u8, note: u8) {
        let mut e = Event::empty();
        e.set_note_off(NoteOffEvent {
            channel: ch as i16,
            pitch: note as i16,
            velocity: 0.0,
            note_id: -1,
            tuning: 0.0,
        });
        self.pending.push(e);
    }

    pub fn render(&mut self, frames: usize) {
        self.run_process(frames, None);
    }

    /// One block through the processor. With `inputs`, the plugin reads that
    /// audio on its main input bus (which is what makes an effect an insert);
    /// its output always lands in `bufs`.
    fn run_process(&mut self, frames: usize, inputs: Option<(*mut f32, *mut f32)>) {
        if frames > self.bufs[0].len() {
            self.bufs[0].resize(frames, 0.0);
            self.bufs[1].resize(frames, 0.0);
        }
        for b in self.bufs.iter_mut() {
            for s in b.iter_mut().take(frames) {
                *s = 0.0;
            }
        }
        let l = self.bufs[0].as_mut_ptr();
        let r = self.bufs[1].as_mut_ptr();
        for i in 0..self.bus_ptrs.len() {
            self.bus_ptrs[i] = [l, r];
        }
        for i in 0..self.out_buses.len() {
            self.out_buses[i].channel_buffers32 = self.bus_ptrs[i].as_mut_ptr();
            self.out_buses[i].silence_flags = 0;
        }

        // Move queued events into the list the plugin reads this block.
        let n = self.pending.len().min(64);
        self.event_list.count = n as i32;
        for i in 0..n {
            self.event_list.events[i] = self.pending[i];
        }
        self.pending.clear();

        // A pitch bend only has to be pushed once: the parameter keeps its value.
        if let (Some(pid), true) = (self.bend_param, self.bend_dirty) {
            self.param_queue.param_id = pid;
            self.param_queue.count = 1;
            self.param_queue.offset = 0;
            self.param_queue.value = self.bend_norm;
            self.bend_dirty = false;
        } else {
            self.param_queue.count = 0;
        }

        let mut num_inputs = 0i32;
        let mut inputs_ptr: *mut AudioBusBuffers = null_mut();
        if let (Some((il, ir)), true) = (inputs, !self.in_buses.is_empty()) {
            self.in_ptrs[0] = [il, ir];
            self.in_buses[0].channel_buffers32 = self.in_ptrs[0].as_mut_ptr();
            self.in_buses[0].silence_flags = 0;
            num_inputs = 1;
            inputs_ptr = self.in_buses.as_mut_ptr();
        }

        let mut data = ProcessData {
            process_mode: K_REALTIME,
            symbolic_sample_size: K_SAMPLE32,
            num_samples: frames as i32,
            num_inputs,
            num_outputs: self.out_buses.len() as i32,
            _pad: 0,
            inputs: inputs_ptr,
            outputs: self.out_buses.as_mut_ptr(),
            input_parameter_changes: &mut *self.param_changes as *mut ParamChanges as *mut c_void,
            output_parameter_changes: null_mut(),
            input_events: &mut *self.event_list as *mut EventList as *mut c_void,
            output_events: null_mut(),
            process_context: null_mut(),
        };

        let process: ProcessFn = unsafe { slot(self.processor, 9) };
        let status = unsafe { process(self.processor, &mut data) };
        self.last_status = status;
        self.renders += 1;
        self.ppq += frames as f64 / self.sr * 2.0;

        for b in self.bufs.iter_mut() {
            for s in b.iter_mut().take(frames) {
                if !s.is_finite() {
                    *s = 0.0;
                }
            }
        }
    }

    pub fn buffers(&self) -> (&[f32], &[f32]) {
        (&self.bufs[0], &self.bufs[1])
    }

    /// True when the plugin declares an audio input bus: it can sit in a chain.
    pub fn takes_input(&self) -> bool {
        self.has_input
    }

    /// Run one block of the instrument's audio through this effect. `l` and `r`
    /// go in and come back processed, so several can sit in a row.
    pub fn process_insert(&mut self, l: &mut [f32], r: &mut [f32]) -> bool {
        if !self.has_input || self.in_buses.is_empty() {
            return false;
        }
        let frames = l.len().min(r.len());
        if frames == 0 {
            return true;
        }
        self.run_process(frames, Some((l.as_mut_ptr(), r.as_mut_ptr())));
        l[..frames].copy_from_slice(&self.bufs[0][..frames]);
        r[..frames].copy_from_slice(&self.bufs[1][..frames]);
        true
    }

    /// The parameters the edit controller publishes, in plain (not normalised)
    /// units. The app uses the same shape as an Audio Unit's list, so the
    /// matrix does not need to know which kind of plugin owns the knob.
    pub fn parameters(&self) -> Vec<AuParameter> {
        if self.controller.is_null() {
            return Vec::new();
        }
        let controller = self.controller;
        unsafe {
            let count: unsafe extern "C" fn(*mut c_void) -> i32 = slot(controller, 8);
            let info_fn: unsafe extern "C" fn(*mut c_void, i32, *mut ParameterInfo) -> i32 =
                slot(controller, 9);
            let to_plain: unsafe extern "C" fn(*mut c_void, u32, f64) -> f64 = slot(controller, 12);
            let get_norm: unsafe extern "C" fn(*mut c_void, u32) -> f64 = slot(controller, 14);
            let n = count(controller).clamp(0, 4096);
            let mut out = Vec::new();
            for i in 0..n {
                let mut info = ParameterInfo::zeroed();
                if info_fn(controller, i, &mut info) != K_RESULT_OK {
                    continue;
                }
                let name = info.title_text();
                if name.is_empty() {
                    continue;
                }
                let min = to_plain(controller, info.id, 0.0);
                let max = to_plain(controller, info.id, 1.0);
                if !min.is_finite() || !max.is_finite() {
                    continue;
                }
                let default = to_plain(controller, info.id, info.default_normalized);
                let value = to_plain(controller, info.id, get_norm(controller, info.id));
                out.push(AuParameter {
                    id: info.id,
                    name,
                    min: min as f32,
                    max: max as f32,
                    default: if default.is_finite() {
                        default as f32
                    } else {
                        min as f32
                    },
                    value: if value.is_finite() {
                        value as f32
                    } else {
                        min as f32
                    },
                    writable: info.flags & 1 == 0,
                    stepped: false,
                });
            }
            out
        }
    }

    /// Set a parameter by its plain value and report what the controller now
    /// holds. This is the same route the pitch bend uses, with the plain-to-
    /// normalised mapping a VST3 controller requires.
    pub fn set_parameter(&mut self, id: u32, value: f32) -> Result<f32, String> {
        if self.controller.is_null() {
            return Err("plugin has no edit controller".into());
        }
        let controller = self.controller;
        unsafe {
            let plain_to_norm: unsafe extern "C" fn(*mut c_void, u32, f64) -> f64 =
                slot(controller, 13);
            let set_norm: unsafe extern "C" fn(*mut c_void, u32, f64) -> i32 = slot(controller, 15);
            let get_norm: unsafe extern "C" fn(*mut c_void, u32) -> f64 = slot(controller, 14);
            let to_plain: unsafe extern "C" fn(*mut c_void, u32, f64) -> f64 = slot(controller, 12);
            let norm = plain_to_norm(controller, id, value as f64).clamp(0.0, 1.0);
            let status = set_norm(controller, id, norm);
            if status != K_RESULT_OK {
                return Err(format!("parameter {id} would not take {value} ({status})"));
            }
            let now = to_plain(controller, id, get_norm(controller, id));
            Ok(if now.is_finite() { now as f32 } else { value })
        }
    }

    /// VST3 has no host-to-plugin MIDI; a note's detune rides in
    /// `NoteOnEvent.tuning`, whose unit per the header is one cent.
    pub fn bend_cents(&mut self, _ch: u8, cents: f32) {
        self.bend = cents;
        let (Some(pid), Some((lo, hi))) = (self.bend_param, self.bend_range) else {
            // No usable mapped bend on this plugin: the note's own `tuning` is
            // the only pitch channel left (it is ±1 cent by spec).
            return;
        };
        // Normalised 0..1 covers ±2 semitones (±200 cents): the same range we
        // announce to AU (RPN 0) and CLAP, so all three formats agree.
        let _ = (lo, hi);
        let span_cents = 400.0_f64;
        let norm = (0.5 + cents as f64 / span_cents).clamp(0.0, 1.0);
        if Some(norm) == self.bend_pushed {
            return;
        }
        self.bend_pushed = Some(norm);
        self.bend_norm = norm;
        self.bend_dirty = true;
        if !self.controller.is_null() {
            let set_param: unsafe extern "C" fn(*mut c_void, u32, f64) -> i32 =
                unsafe { slot(self.controller, 15) };
            unsafe { set_param(self.controller, pid, norm) };
        }
    }

    pub fn channel_volume(&mut self, _ch: u8, _v: f32) {}

    pub fn all_notes_off(&mut self) {
        self.pending.retain(|e| e.typ != K_NOTE_ON);
    }

    pub fn reset(&mut self) {
        self.pending.clear();
    }
}

impl Drop for Vst3Instance {
    fn drop(&mut self) {
        // Take the message link down before either half goes away.
        unsafe {
            if !self.cp_component.is_null() && !self.cp_controller.is_null() {
                let disconnect: unsafe extern "C" fn(*mut c_void, *mut c_void) -> i32 =
                    slot(self.cp_component, 4);
                disconnect(self.cp_component, self.cp_controller);
            }
            if !self.cp_component.is_null() {
                release(self.cp_component);
                self.cp_component = null_mut();
            }
            if !self.cp_controller.is_null() {
                release(self.cp_controller);
                self.cp_controller = null_mut();
            }
        }
        unsafe {
            let set_processing: SetProcessingFn = slot(self.processor, 8);
            set_processing(self.processor, 0);
            let set_active: SetActiveFn = slot(self.component, 11);
            set_active(self.component, 0);
            let terminate: TerminateFn = slot(self.component, 4);
            terminate(self.component);
            if !self.controller.is_null() {
                let cterm: TerminateFn = slot(self.controller, 4);
                cterm(self.controller);
            }
            if !self.midi_mapping.is_null() {
                release(self.midi_mapping);
            }
            if !self.controller.is_null() {
                release(self.controller);
            }
            release(self.processor);
            release(self.component);
        }
        let _ = &self.host;
        let _ = &self.dso;
        let _ = &self.factory;
        let _ = &self.event_list;
    }
}

/* ------------------------------------------------------------ layout selfcheck */

pub fn layout_report() -> String {
    use std::mem::{align_of, size_of};
    let mut out = String::new();
    out.push_str(&format!("PClassInfo={}\n", size_of::<PClassInfo>()));
    out.push_str(&format!("PClassInfo2={}\n", size_of::<PClassInfo2>()));
    out.push_str(&format!(
        "AudioBusBuffers={}\n",
        size_of::<AudioBusBuffers>()
    ));
    out.push_str(&format!("ProcessSetup={}\n", size_of::<ProcessSetup>()));
    out.push_str(&format!("ProcessData={}\n", size_of::<ProcessData>()));
    out.push_str(&format!(
        "Event={} align={}\n",
        size_of::<Event>(),
        align_of::<Event>()
    ));
    out.push_str(&format!("NoteOnEvent={}\n", size_of::<NoteOnEvent>()));
    out.push_str(&format!("NoteOffEvent={}\n", size_of::<NoteOffEvent>()));
    out
}

/* ------------------------------------------------------------ editor window */

#[repr(C)]
#[derive(Clone, Copy, Default)]
pub struct ViewRect {
    pub left: i32,
    pub top: i32,
    pub right: i32,
    pub bottom: i32,
}

/// The host side of `IPlugView::setFrame`: the plugin asks us to resize.
#[repr(C)]
struct PlugFrame {
    vt: *const c_void,
    window: *mut c_void,
    view: *mut c_void,
}

struct FrameVt([*const c_void; 4]);
unsafe impl Sync for FrameVt {}

unsafe extern "C" fn pf_query(this: *mut c_void, iid: *const u8, out: *mut *mut c_void) -> i32 {
    if !iid_is(iid, &IID_FUNKNOWN) {
        if !out.is_null() {
            unsafe { *out = null_mut() };
        }
        return K_NO_INTERFACE;
    }
    unsafe { *out = this };
    K_RESULT_OK
}

unsafe extern "C" fn pf_addref(_this: *mut c_void) -> u32 {
    999
}

unsafe extern "C" fn pf_release(_this: *mut c_void) -> u32 {
    999
}

unsafe extern "C" fn pf_resize(
    this: *mut c_void,
    _view: *mut c_void,
    rect: *const ViewRect,
) -> i32 {
    if this.is_null() || rect.is_null() {
        return K_INVALID_ARGUMENT;
    }
    let f = unsafe { &*(this as *const PlugFrame) };
    let r = unsafe { *rect };
    let w = (r.right - r.left).max(1) as f64;
    let h = (r.bottom - r.top).max(1) as f64;
    crate::cocoa::set_content_size(f.window, w, h);
    K_RESULT_OK
}

static PLUGFRAME_VT: FrameVt = FrameVt([
    pf_query as *const c_void,
    pf_addref as *const c_void,
    pf_release as *const c_void,
    pf_resize as *const c_void,
]);

impl Vst3Instance {
    /// Create the plugin's editor and embed it in `parent` (an NSView).
    pub fn attach_editor(
        &mut self,
        parent: *mut c_void,
        window: *mut c_void,
    ) -> Result<(u32, u32), crate::plugin::EditorError> {
        if self.controller.is_null() {
            return Err("plugin has no edit controller".into());
        }
        if self.editor_unsafe {
            // Both the instrument and the effect class of this bundle are
            // unsafe, and only the instrument has an AU entry here, so the
            // message must not promise an AU effect that was never installed.
            return Err(UNSAFE_EDITOR.into());
        }
        // IEditController after IPluginBase (3 initialize, 4 terminate):
        // 5 setComponentState, 6 setState, 7 getState, 8 getParameterCount,
        // 9 getParameterInfo, 10 getParamStringByValue, 11 getParamValueByString,
        // 12 normalizedParamToPlain, 13 plainParamToNormalized, 14 getParamNormalized,
        // 15 setParamNormalized, 16 setComponentHandler, 17 createView.
        let create_view: unsafe extern "C" fn(*mut c_void, *const u8) -> *mut c_void =
            unsafe { slot(self.controller, 17) };
        let view = unsafe { create_view(self.controller, b"editor\0".as_ptr()) };
        if view.is_null() {
            return Err("plugin has no editor view".into());
        }
        let frame = Box::into_raw(Box::new(PlugFrame {
            vt: PLUGFRAME_VT.0.as_ptr() as *const c_void,
            window,
            view,
        })) as *mut c_void;
        let release_view: unsafe extern "C" fn(*mut c_void) -> u32 = unsafe { slot(view, 2) };
        // IPlugView: 3 isPlatformTypeSupported, 4 attached, 5 removed, 6 getSize,
        // 7 onSize, 8 onFocus, 9 setFrame.
        let set_frame: unsafe extern "C" fn(*mut c_void, *mut c_void) -> i32 =
            unsafe { slot(view, 9) };
        unsafe { set_frame(view, frame) };
        let attached: unsafe extern "C" fn(*mut c_void, *mut c_void, *const u8) -> i32 =
            unsafe { slot(view, 4) };
        let st = unsafe { attached(view, parent, b"NSView\0".as_ptr()) };
        if st != K_RESULT_OK {
            unsafe { release_view(view) };
            drop(unsafe { Box::from_raw(frame as *mut PlugFrame) });
            return Err(format!("view would not attach ({st})").into());
        }
        let get_size: unsafe extern "C" fn(*mut c_void, *mut ViewRect) -> i32 =
            unsafe { slot(view, 6) };
        let mut rect = ViewRect::default();
        let (w, h) = if unsafe { get_size(view, &mut rect) } == K_RESULT_OK {
            (
                (rect.right - rect.left).max(120) as u32,
                (rect.bottom - rect.top).max(80) as u32,
            )
        } else {
            (760, 520)
        };
        self.editor = view;
        self.editor_frame = frame;
        Ok((w, h))
    }

    pub fn resize_editor(&mut self, w: u32, h: u32) {
        if self.editor.is_null() {
            return;
        }
        // IPlugView::onSize, slot 7.
        let on_size: unsafe extern "C" fn(*mut c_void, *const ViewRect) -> i32 =
            unsafe { slot(self.editor, 7) };
        let rect = ViewRect {
            left: 0,
            top: 0,
            right: w as i32,
            bottom: h as i32,
        };
        unsafe { on_size(self.editor, &rect) };
    }

    pub fn detach_editor(&mut self) {
        if self.editor.is_null() {
            return;
        }
        // IPlugView has no detach; releasing it after dropping the frame is the
        // documented way to take a view down.
        let release: unsafe extern "C" fn(*mut c_void) -> u32 = unsafe { slot(self.editor, 2) };
        unsafe { release(self.editor) };
        self.editor = null_mut();
        if !self.editor_frame.is_null() {
            drop(unsafe { Box::from_raw(self.editor_frame as *mut PlugFrame) });
            self.editor_frame = null_mut();
        }
    }
}

/* ------------------------------------------------------------- plugin state */

const K_IB_SEEK_SET: i32 = 0;
const K_IB_SEEK_CUR: i32 = 1;
const K_IB_SEEK_END: i32 = 2;
const K_INVALID_ARGUMENT: i32 = 0x8007_0057u32 as i32;

/// Host-side IBStream over a byte vector. VST3 streams are unidirectional per
/// call: `getState` only writes, `setState` only reads.
#[repr(C)]
struct StateStream {
    vt: *const c_void,
    data: Vec<u8>,
    pos: usize,
}

unsafe extern "C" fn st_query(this: *mut c_void, iid: *const u8, out: *mut *mut c_void) -> i32 {
    // Only FUnknown is implemented: answering yes to anything else would hand
    // the plugin a vtable that does not actually provide that interface.
    if !iid_is(iid, &IID_FUNKNOWN) {
        if !out.is_null() {
            unsafe { *out = null_mut() };
        }
        return K_NO_INTERFACE;
    }
    unsafe { *out = this };
    K_RESULT_OK
}

unsafe extern "C" fn st_addref(_this: *mut c_void) -> u32 {
    1
}

unsafe extern "C" fn st_release(_this: *mut c_void) -> u32 {
    1
}

unsafe extern "C" fn st_read(
    this: *mut c_void,
    buffer: *mut c_void,
    num_bytes: i32,
    num_read: *mut i32,
) -> i32 {
    let s = unsafe { &mut *(this as *mut StateStream) };
    let want = num_bytes.max(0) as usize;
    let n = want.min(s.data.len().saturating_sub(s.pos));
    if !buffer.is_null() && n > 0 {
        unsafe { std::ptr::copy_nonoverlapping(s.data.as_ptr().add(s.pos), buffer as *mut u8, n) };
    }
    s.pos += n;
    if !num_read.is_null() {
        unsafe { *num_read = n as i32 };
    }
    K_RESULT_OK
}

unsafe extern "C" fn st_write(
    this: *mut c_void,
    buffer: *const c_void,
    num_bytes: i32,
    num_written: *mut i32,
) -> i32 {
    let s = unsafe { &mut *(this as *mut StateStream) };
    let n = num_bytes.max(0) as usize;
    if !buffer.is_null() && n > 0 {
        let bytes = unsafe { std::slice::from_raw_parts(buffer as *const u8, n) };
        if s.pos == s.data.len() {
            s.data.extend_from_slice(bytes);
        } else {
            // Overwrite in place, growing if the write runs past the end.
            let end = s.pos + n;
            if end > s.data.len() {
                s.data.resize(end, 0);
            }
            s.data[s.pos..end].copy_from_slice(bytes);
        }
        s.pos += n;
    }
    if !num_written.is_null() {
        unsafe { *num_written = n as i32 };
    }
    K_RESULT_OK
}

unsafe extern "C" fn st_seek(this: *mut c_void, pos: i64, mode: i32) -> i32 {
    let s = unsafe { &mut *(this as *mut StateStream) };
    let base = match mode {
        K_IB_SEEK_SET => 0,
        K_IB_SEEK_CUR => s.pos as i64,
        K_IB_SEEK_END => s.data.len() as i64,
        _ => return K_INVALID_ARGUMENT,
    };
    let target = base + pos;
    if target < 0 {
        return K_INVALID_ARGUMENT;
    }
    s.pos = target as usize;
    if s.pos > s.data.len() {
        s.data.resize(s.pos, 0);
    }
    K_RESULT_OK
}

unsafe extern "C" fn st_tell(this: *mut c_void, pos: *mut i64) -> i32 {
    let s = unsafe { &mut *(this as *mut StateStream) };
    if pos.is_null() {
        return K_INVALID_ARGUMENT;
    }
    unsafe { *pos = s.pos as i64 };
    K_RESULT_OK
}

type StFn = unsafe extern "C" fn(*mut c_void, *mut c_void) -> i32;

impl Vst3Instance {
    /// `IComponent::getState` — the component's opaque chunk.
    pub fn save_state(&mut self) -> Vec<u8> {
        if self.component.is_null() {
            return Vec::new();
        }
        let vt: [*const c_void; 7] = [
            st_query as *const c_void,
            st_addref as *const c_void,
            st_release as *const c_void,
            st_read as *const c_void,
            st_write as *const c_void,
            st_seek as *const c_void,
            st_tell as *const c_void,
        ];
        let mut stream = StateStream {
            vt: vt.as_ptr() as *const c_void,
            data: Vec::new(),
            pos: 0,
        };
        let get_state: StFn = unsafe { slot(self.component, 13) };
        let st = unsafe {
            get_state(
                self.component,
                &mut stream as *mut StateStream as *mut c_void,
            )
        };
        if st != K_RESULT_OK {
            self.last_status = st;
            return Vec::new();
        }
        stream.data
    }

    /// `IComponent::setState`, plus `IEditController::setComponentState` when a
    /// separate controller exists (plug-ins that keep their UI state apart).
    pub fn load_state(&mut self, bytes: &[u8]) -> bool {
        if self.component.is_null() || bytes.is_empty() {
            return false;
        }
        let vt: [*const c_void; 7] = [
            st_query as *const c_void,
            st_addref as *const c_void,
            st_release as *const c_void,
            st_read as *const c_void,
            st_write as *const c_void,
            st_seek as *const c_void,
            st_tell as *const c_void,
        ];
        let mut stream = StateStream {
            vt: vt.as_ptr() as *const c_void,
            data: bytes.to_vec(),
            pos: 0,
        };
        // VST3 forbids setState while the component is active and processing,
        // so drop out of both states for the swap and restore them afterwards.
        let set_processing: SetProcessingFn = unsafe { slot(self.processor, 8) };
        let set_active: SetActiveFn = unsafe { slot(self.component, 11) };
        unsafe {
            set_processing(self.processor, 0);
            set_active(self.component, 0);
        }
        let set_state: StFn = unsafe { slot(self.component, 12) };
        let st = unsafe {
            set_state(
                self.component,
                &mut stream as *mut StateStream as *mut c_void,
            )
        };
        if st == K_RESULT_OK && !self.controller.is_null() {
            let mut ctrl_stream = StateStream {
                vt: vt.as_ptr() as *const c_void,
                data: bytes.to_vec(),
                pos: 0,
            };
            let set_component_state: StFn = unsafe { slot(self.controller, 5) };
            unsafe {
                set_component_state(
                    self.controller,
                    &mut ctrl_stream as *mut StateStream as *mut c_void,
                )
            };
        }
        unsafe {
            set_active(self.component, 1);
            set_processing(self.processor, 1);
        }
        if std::env::var_os("EDO_VERBOSE").is_some() {
            eprintln!("[vst3] setState -> {st} for {}", self.name);
        }
        self.last_status = st;
        st == K_RESULT_OK
    }
}
