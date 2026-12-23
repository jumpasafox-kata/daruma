//! LADSPA effect hosting.
//!
//! LADSPA is the small C plugin standard that ships with thousands of free
//! effects (the same format Radium bundles). A LADSPA plugin has audio ports and
//! control ports and no note input, so every plugin here is an insert effect,
//! offered beside CLAP, AU and VST3 in the same chain.
//!
//! Scanning runs in a child process, as CLAP and VST3 do: one broken library
//! must not take the audio host down. The descriptor layout and constants follow
//! the public `ladspa.h` header.

use crate::info::{AuParameter, PluginInfo};
use daruma_platform::dylib::Dso;
use std::ffi::{c_char, c_int, c_ulong, c_void, CStr};
use std::path::{Path, PathBuf};

const PORT_INPUT: c_int = 0x1;
const PORT_OUTPUT: c_int = 0x2;
const PORT_CONTROL: c_int = 0x4;
const PORT_AUDIO: c_int = 0x8;

const HINT_BOUNDED_BELOW: c_int = 0x1;
const HINT_BOUNDED_ABOVE: c_int = 0x2;
const HINT_TOGGLED: c_int = 0x4;
const HINT_SAMPLE_RATE: c_int = 0x8;
const HINT_INTEGER: c_int = 0x20;
const HINT_DEFAULT_MASK: c_int = 0x3C0;
const HINT_DEFAULT_MINIMUM: c_int = 0x40;
const HINT_DEFAULT_LOW: c_int = 0x80;
const HINT_DEFAULT_MIDDLE: c_int = 0xC0;
const HINT_DEFAULT_HIGH: c_int = 0x100;
const HINT_DEFAULT_MAXIMUM: c_int = 0x140;
const HINT_DEFAULT_0: c_int = 0x200;
const HINT_DEFAULT_1: c_int = 0x240;
const HINT_DEFAULT_100: c_int = 0x280;
const HINT_DEFAULT_440: c_int = 0x2C0;

const PROBE_TAG: &str = "##ladspa-probe##";
const MAX_PORTS: usize = 256;
const MAX_DESCRIPTORS: usize = 512;

#[repr(C)]
struct PortRangeHint {
    hint_descriptor: c_int,
    lower_bound: f32,
    upper_bound: f32,
}

#[repr(C)]
struct Descriptor {
    unique_id: c_ulong,
    label: *const c_char,
    properties: c_int,
    name: *const c_char,
    maker: *const c_char,
    copyright: *const c_char,
    port_count: c_ulong,
    port_descriptors: *const c_int,
    port_range_hints: *const PortRangeHint,
    implementation_data: *mut c_void,
    instantiate: Option<unsafe extern "C" fn(*const Descriptor, c_ulong) -> *mut c_void>,
    connect_port: Option<unsafe extern "C" fn(*mut c_void, c_ulong, *mut c_void)>,
    activate: Option<unsafe extern "C" fn(*mut c_void)>,
    run: Option<unsafe extern "C" fn(*mut c_void, c_ulong)>,
    run_adding: Option<unsafe extern "C" fn(*mut c_void, c_ulong)>,
    set_run_adding_gain: Option<unsafe extern "C" fn(*mut c_void, f32)>,
    deactivate: Option<unsafe extern "C" fn(*mut c_void)>,
    cleanup: Option<unsafe extern "C" fn(*mut c_void)>,
}

type DescriptorFn = unsafe extern "C" fn(c_ulong) -> *const Descriptor;

fn cstr(ptr: *const c_char) -> String {
    if ptr.is_null() {
        return String::new();
    }
    unsafe { CStr::from_ptr(ptr) }
        .to_string_lossy()
        .into_owned()
}

/// Every directory the scan looks at.
pub fn scan_roots() -> Vec<PathBuf> {
    let mut roots: Vec<PathBuf> = Vec::new();
    if let Some(dirs) = std::env::var_os("LADSPA_PATH") {
        roots.extend(std::env::split_paths(&dirs));
    }
    if let Some(dirs) = std::env::var_os("EDO_LADSPA_DIRS") {
        roots.extend(std::env::split_paths(&dirs));
    }
    if let Some(home) = std::env::var_os("HOME") {
        let home = PathBuf::from(home);
        #[cfg(target_os = "macos")]
        roots.push(home.join("Library/Audio/Plug-Ins/LADSPA"));
        #[cfg(target_os = "linux")]
        roots.push(home.join(".ladspa"));
    }
    #[cfg(target_os = "macos")]
    roots.push(PathBuf::from("/Library/Audio/Plug-Ins/LADSPA"));
    #[cfg(target_os = "linux")]
    {
        for dir in [
            "/usr/lib/ladspa",
            "/usr/local/lib/ladspa",
            "/usr/lib64/ladspa",
            "/usr/lib/x86_64-linux-gnu/ladspa",
            "/usr/lib/aarch64-linux-gnu/ladspa",
        ] {
            roots.push(PathBuf::from(dir));
        }
    }
    #[cfg(windows)]
    {
        for var in ["COMMONPROGRAMFILES", "PROGRAMFILES"] {
            if let Some(dir) = std::env::var_os(var) {
                roots.push(PathBuf::from(dir).join("LADSPA"));
            }
        }
    }
    roots.retain(|r| r.is_dir());
    let mut seen = std::collections::HashSet::new();
    roots.retain(|r| seen.insert(r.clone()));
    roots
}

fn is_plugin_file(path: &Path) -> bool {
    let ext = path
        .extension()
        .and_then(|e| e.to_str())
        .map(|e| e.to_ascii_lowercase());
    matches!(ext.as_deref(), Some("so") | Some("dylib") | Some("dll"))
}

/// Plugin files under the scan roots, two directory levels deep.
fn candidate_files() -> Vec<PathBuf> {
    let mut out = Vec::new();
    for root in scan_roots() {
        let mut dirs = vec![(root, 0usize)];
        while let Some((dir, depth)) = dirs.pop() {
            let Ok(entries) = std::fs::read_dir(&dir) else {
                continue;
            };
            for entry in entries.flatten() {
                let path = entry.path();
                if path.is_dir() {
                    if depth < 1 {
                        dirs.push((path, depth + 1));
                    }
                } else if is_plugin_file(&path) {
                    out.push(path);
                }
            }
        }
    }
    out.sort();
    out.dedup();
    out
}

/// One descriptor as the scan reports it, before it becomes a `PluginInfo`.
struct Found {
    info: PluginInfo,
}

fn label_for(desc: &Descriptor) -> String {
    cstr(desc.label)
}

/// Read a descriptor's ports and check that it is an effect: audio in and audio
/// out are what an insert chain needs. A generator (no audio input) is skipped
/// because LADSPA has no note input to drive it.
unsafe fn describe(path: &Path, desc: *const Descriptor) -> Option<Found> {
    let d = &*desc;
    let ports = d.port_count as usize;
    if ports == 0 || ports > MAX_PORTS {
        return None;
    }
    if d.port_descriptors.is_null() || d.port_range_hints.is_null() {
        return None;
    }
    let mut audio_in = 0;
    let mut audio_out = 0;
    for i in 0..ports {
        let p = *d.port_descriptors.add(i);
        if p & PORT_AUDIO != 0 {
            if p & PORT_INPUT != 0 {
                audio_in += 1;
            }
            if p & PORT_OUTPUT != 0 {
                audio_out += 1;
            }
        }
    }
    if audio_in == 0 || audio_out == 0 {
        return None;
    }
    let name = cstr(d.name);
    let label = label_for(d);
    let display = if name.is_empty() {
        label.clone()
    } else if label.is_empty() {
        name.clone()
    } else {
        format!("{name} ({label})")
    };
    let maker = cstr(d.maker);
    let unique = d.unique_id;
    Some(Found {
        info: PluginInfo {
            id: format!("ladspa:{}|{}", path.display(), unique),
            name: display,
            format: "LADSPA".into(),
            vendor: maker,
            effect: true,
            editor_unsafe: false,
        },
    })
}

/// Every plugin in one library, as the probe sees it.
fn describe_file(path: &Path) -> Vec<Found> {
    let mut out = Vec::new();
    let Ok(lib) = Dso::open(path) else {
        return out;
    };
    let sym = lib.sym("ladspa_descriptor");
    if sym.is_null() {
        return out;
    }
    let descriptor: DescriptorFn = unsafe { std::mem::transmute(sym) };
    for index in 0..MAX_DESCRIPTORS {
        let desc = unsafe { descriptor(index as c_ulong) };
        if desc.is_null() {
            break;
        }
        if let Some(found) = unsafe { describe(path, desc) } {
            out.push(found);
        }
    }
    out
}

/// Run inside the probe child: print this file's plugins on one tagged line.
pub fn probe_file(path: &Path) {
    let list: Vec<PluginInfo> = describe_file(path)
        .into_iter()
        .map(|f| f.info)
        .collect();
    println!(
        "{PROBE_TAG}{}",
        serde_json::to_string(&list).unwrap_or_else(|_| "[]".into())
    );
}

const PROBE_TIMEOUT: std::time::Duration = std::time::Duration::from_secs(10);

fn probe_one(exe: &Path, file: &Path) -> Option<Vec<PluginInfo>> {
    use std::io::Read;
    let mut child = std::process::Command::new(exe)
        .arg("--ladspa-probe")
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
                return serde_json::from_str::<Vec<PluginInfo>>(&line[PROBE_TAG.len()..]).ok();
            }
            Ok(None) if std::time::Instant::now() >= deadline => {
                let _ = child.kill();
                let _ = child.wait();
                eprintln!(
                    "[ladspa] {}: no answer in {:.1}s; skipped",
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

/// Scan every LADSPA plugin folder. Each file is described in its own child
/// so a broken plugin cannot take the host down during the scan.
pub fn scan() -> Vec<PluginInfo> {
    let exe = std::env::current_exe().unwrap_or_default();
    let mut out = Vec::new();
    for file in candidate_files() {
        if let Some(mut list) = probe_one(&exe, &file) {
            out.append(&mut list);
        }
    }
    out.sort_by(|a, b| a.name.to_lowercase().cmp(&b.name.to_lowercase()));
    out.dedup_by(|a, b| a.id == b.id);
    out
}

/* ------------------------------------------------------------------ instance */

#[derive(Clone, Copy)]
struct Port {
    input: bool,
    output: bool,
    control: bool,
    audio: bool,
    stepped: bool,
    min: f32,
    max: f32,
    default: f32,
}

fn range_of(hint: c_int, lower: f32, upper: f32, sr: f32) -> (f32, f32, f32, bool) {
    if hint == 0 {
        return (-1.0, 1.0, 0.0, false);
    }
    let scale = if hint & HINT_SAMPLE_RATE != 0 { sr } else { 1.0 };
    let bounded_below = hint & HINT_BOUNDED_BELOW != 0;
    let bounded_above = hint & HINT_BOUNDED_ABOVE != 0;
    let mut min = if bounded_below { lower * scale } else { -1.0 };
    let mut max = if bounded_above { upper * scale } else { 1.0 };
    if !min.is_finite() {
        min = -1.0;
    }
    if !max.is_finite() {
        max = 1.0;
    }
    if max <= min {
        max = min + 1.0;
    }
    let toggled = hint & HINT_TOGGLED != 0 || hint & HINT_INTEGER != 0;
    let span = max - min;
    let mut default = match hint & HINT_DEFAULT_MASK {
        HINT_DEFAULT_MINIMUM => min,
        HINT_DEFAULT_LOW => min + span * 0.25,
        HINT_DEFAULT_MIDDLE => min + span * 0.5,
        HINT_DEFAULT_HIGH => min + span * 0.75,
        HINT_DEFAULT_MAXIMUM => max,
        HINT_DEFAULT_0 => 0.0,
        HINT_DEFAULT_1 => 1.0,
        HINT_DEFAULT_100 => 100.0,
        HINT_DEFAULT_440 => 440.0,
        _ => 0.0,
    };
    default = default.clamp(min, max);
    if toggled {
        default = default.round();
        min = if bounded_below { min } else { 0.0 };
        max = if bounded_above { max } else { 1.0 };
    }
    (min, max, default, toggled)
}

pub struct LadspaInstance {
    /// Kept alive until after `Drop` calls cleanup.
    _lib: Dso,
    desc: *const Descriptor,
    handle: *mut c_void,
    pub name: String,
    pub renders: u64,
    ports: Vec<Port>,
    /// Control values by port index. The plugin writes output controls here too;
    /// input controls are written by the parameter sheet and by the host.
    values: Vec<f32>,
    in_l: Vec<f32>,
    in_r: Vec<f32>,
    out_l: Vec<f32>,
    out_r: Vec<f32>,
    silence: Vec<f32>,
    audio_inputs: usize,
    audio_outputs: usize,
    max_block: usize,
    activated: bool,
}

// The instance is moved to the audio thread as part of an insert slot; the
// plugin handle is only touched while the engine holds the slot.
unsafe impl Send for LadspaInstance {}

impl LadspaInstance {
    /// Load the plugin named `id` (`ladspa:<path>|<unique id>`).
    pub fn load(id: &str, sr: f64, max_block: usize) -> Result<LadspaInstance, String> {
        let rest = id
            .strip_prefix("ladspa:")
            .ok_or_else(|| format!("not a LADSPA id: {id}"))?;
        let (path, unique) = rest
            .rsplit_once('|')
            .ok_or_else(|| format!("missing LADSPA unique id: {id}"))?;
        let unique: c_ulong = unique
            .parse()
            .map_err(|_| format!("bad LADSPA unique id: {id}"))?;
        let path = PathBuf::from(path);
        let lib = Dso::open(&path).map_err(|e| format!("load failed: {e}"))?;
        let sym = lib.sym("ladspa_descriptor");
        if sym.is_null() {
            return Err("ladspa_descriptor symbol missing".into());
        }
        let descriptor: DescriptorFn = unsafe { std::mem::transmute(sym) };
        let mut desc: *const Descriptor = std::ptr::null();
        for index in 0..MAX_DESCRIPTORS {
            let d = unsafe { descriptor(index as c_ulong) };
            if d.is_null() {
                break;
            }
            if unsafe { (*d).unique_id } == unique {
                desc = d;
                break;
            }
        }
        if desc.is_null() {
            return Err(format!("LADSPA plugin {unique} not found in {}", path.display()));
        }
        let d = unsafe { &*desc };
        let port_count = d.port_count as usize;
        if port_count == 0 || port_count > MAX_PORTS {
            return Err("LADSPA plugin has no usable ports".into());
        }
        let instantiate = d.instantiate.ok_or("LADSPA instantiate is missing")?;
        let connect_port = d.connect_port.ok_or("LADSPA connect_port is missing")?;
        if d.run.is_none() {
            return Err("LADSPA run is missing".into());
        }

        let mut ports = Vec::with_capacity(port_count);
        let mut values = vec![0.0f32; port_count];
        for i in 0..port_count {
            let props = unsafe { *d.port_descriptors.add(i) };
            let hint = unsafe { &*d.port_range_hints.add(i) };
            let input = props & PORT_INPUT != 0;
            let output = props & PORT_OUTPUT != 0;
            let control = props & PORT_CONTROL != 0;
            let audio = props & PORT_AUDIO != 0;
            let (min, max, default, stepped) = if control && input {
                range_of(
                    hint.hint_descriptor,
                    hint.lower_bound,
                    hint.upper_bound,
                    sr as f32,
                )
            } else if control {
                (0.0, 1.0, 0.0, false)
            } else {
                (-1.0, 1.0, 0.0, false)
            };
            if control && input {
                values[i] = default;
            }
            ports.push(Port {
                input,
                output,
                control,
                audio,
                stepped,
                min,
                max,
                default,
            });
        }
        let audio_inputs = ports.iter().filter(|p| p.audio && p.input).count();
        let audio_outputs = ports.iter().filter(|p| p.audio && p.output).count();
        if audio_inputs == 0 || audio_outputs == 0 {
            return Err("LADSPA plugin is not an effect (no audio input or output)".into());
        }
        let handle = unsafe { instantiate(desc, sr.round() as c_ulong) };
        if handle.is_null() {
            return Err("LADSPA instantiate returned null".into());
        }
        let block = max_block.max(1);
        let name = {
            let n = cstr(d.name);
            let l = label_for(d);
            if n.is_empty() {
                l
            } else if l.is_empty() {
                n
            } else {
                format!("{n} ({l})")
            }
        };
        let mut inst = LadspaInstance {
            _lib: lib,
            desc,
            handle,
            name,
            renders: 0,
            ports,
            values,
            in_l: vec![0.0; block],
            in_r: vec![0.0; block],
            out_l: vec![0.0; block],
            out_r: vec![0.0; block],
            silence: vec![0.0; block],
            audio_inputs,
            audio_outputs,
            max_block: block,
            activated: false,
        };
        // Wire every port once. Control pointers address `values`, audio
        // pointers address the fixed scratch buffers; neither reallocates after
        // this point.
        let mut next_in = 0usize;
        let mut next_out = 0usize;
        for i in 0..port_count {
            let p = inst.ports[i];
            let ptr: *mut f32 = if p.audio {
                if p.input {
                    let slot = next_in;
                    next_in += 1;
                    if slot == 0 {
                        inst.in_l.as_mut_ptr()
                    } else if slot == 1 {
                        inst.in_r.as_mut_ptr()
                    } else {
                        inst.silence.as_mut_ptr()
                    }
                } else {
                    let slot = next_out;
                    next_out += 1;
                    if slot == 0 {
                        inst.out_l.as_mut_ptr()
                    } else if slot == 1 {
                        inst.out_r.as_mut_ptr()
                    } else {
                        inst.silence.as_mut_ptr()
                    }
                }
            } else {
                inst.values.as_mut_ptr().wrapping_add(i)
            };
            unsafe { connect_port(inst.handle, i as c_ulong, ptr as *mut c_void) };
        }
        if let Some(activate) = d.activate {
            unsafe { activate(inst.handle) };
            inst.activated = true;
        }
        Ok(inst)
    }

    fn descriptor(&self) -> &Descriptor {
        unsafe { &*self.desc }
    }

    /// One stereo block through the effect. A mono plugin is fed the average of
    /// the two channels, and its single output is copied to both.
    pub fn process(&mut self, l: &mut [f32], r: &mut [f32]) -> bool {
        let n = l.len().min(r.len()).min(self.max_block);
        if n == 0 {
            return true;
        }
        if self.audio_inputs == 1 {
            for i in 0..n {
                self.in_l[i] = 0.5 * (l[i] + r[i]);
                self.in_r[i] = 0.0;
            }
        } else {
            self.in_l[..n].copy_from_slice(&l[..n]);
            self.in_r[..n].copy_from_slice(&r[..n]);
        }
        let Some(run) = self.descriptor().run else {
            return false;
        };
        unsafe { run(self.handle, n as c_ulong) };
        if self.audio_outputs == 1 {
            l[..n].copy_from_slice(&self.out_l[..n]);
            r[..n].copy_from_slice(&self.out_l[..n]);
        } else {
            l[..n].copy_from_slice(&self.out_l[..n]);
            r[..n].copy_from_slice(&self.out_r[..n]);
        }
        self.renders += 1;
        true
    }

    /// Every input control port, in port order.
    pub fn parameters(&self) -> Vec<AuParameter> {
        let mut out = Vec::new();
        for (i, p) in self.ports.iter().enumerate() {
            if !p.control || !p.input {
                continue;
            }
            out.push(AuParameter {
                id: i as u32,
                name: format!("control {}", i + 1),
                min: p.min,
                max: p.max,
                default: p.default,
                value: self.values[i],
                writable: true,
                stepped: p.stepped,
            });
        }
        out
    }

    pub fn set_parameter(&mut self, id: u32, value: f32) -> Result<f32, String> {
        let i = id as usize;
        let Some(p) = self.ports.get(i).copied() else {
            return Err(format!("LADSPA has no control {id}"));
        };
        if !p.control || !p.input {
            return Err(format!("LADSPA control {id} is not an input"));
        }
        let mut v = if value.is_finite() {
            value.clamp(p.min, p.max)
        } else {
            p.default
        };
        if p.stepped {
            v = v.round();
        }
        self.values[i] = v;
        Ok(v)
    }

    pub fn save_state(&self) -> Vec<u8> {
        let mut out = Vec::new();
        for (i, p) in self.ports.iter().enumerate() {
            if !p.control || !p.input {
                continue;
            }
            out.extend_from_slice(&(i as u32).to_le_bytes());
            out.extend_from_slice(&self.values[i].to_le_bytes());
        }
        out
    }

    pub fn load_state(&mut self, data: &[u8]) -> bool {
        if data.len() % 8 != 0 {
            return false;
        }
        let mut any = false;
        for chunk in data.chunks_exact(8) {
            let id = u32::from_le_bytes([chunk[0], chunk[1], chunk[2], chunk[3]]) as usize;
            let v = f32::from_le_bytes([chunk[4], chunk[5], chunk[6], chunk[7]]);
            if let Some(p) = self.ports.get(id).copied() {
                if p.control && p.input {
                    let mut clamped = if v.is_finite() {
                        v.clamp(p.min, p.max)
                    } else {
                        p.default
                    };
                    if p.stepped {
                        clamped = clamped.round();
                    }
                    self.values[id] = clamped;
                    any = true;
                }
            }
        }
        any
    }
}

impl Drop for LadspaInstance {
    fn drop(&mut self) {
        let d = self.descriptor();
        if self.activated {
            if let Some(deactivate) = d.deactivate {
                unsafe { deactivate(self.handle) };
            }
        }
        if let Some(cleanup) = d.cleanup {
            unsafe { cleanup(self.handle) };
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn ranges_follow_the_ladspa_hints() {
        let (min, max, default, stepped) = range_of(0i32, 0.0, 0.0, 48000.0);
        assert_eq!((min, max, default, stepped), (-1.0, 1.0, 0.0, false));
        let hint = HINT_BOUNDED_BELOW
            | HINT_BOUNDED_ABOVE
            | HINT_DEFAULT_MIDDLE
            | HINT_INTEGER;
        let (min, max, default, stepped) = range_of(hint, 0.0, 10.0, 48000.0);
        assert_eq!((min, max), (0.0, 10.0));
        assert_eq!(default, 5.0);
        assert!(stepped);
        let hint = HINT_BOUNDED_BELOW | HINT_BOUNDED_ABOVE | HINT_SAMPLE_RATE | HINT_DEFAULT_100;
        let (min, max, default, _) = range_of(hint, 0.001, 0.01, 48000.0);
        assert_eq!(default, 100.0);
        assert!((min - 48.0).abs() < 0.01 && (max - 480.0).abs() < 0.01);
    }

    #[test]
    fn a_fixture_plugin_scans_loads_and_gains() {
        // Optional live check: set DARUMA_LADSPA_FIXTURE to a built
        // native/tests/fixtures/daruma-test-ladspa.c library.
        let Ok(path) = std::env::var("DARUMA_LADSPA_FIXTURE") else {
            return;
        };
        let found = describe_file(Path::new(&path));
        assert_eq!(found.len(), 1, "the fixture describes one effect");
        let id = found[0].info.id.clone();
        assert!(found[0].info.effect);
        let mut inst = LadspaInstance::load(&id, 48000.0, 64).expect("fixture loads");
        let params = inst.parameters();
        assert_eq!(params.len(), 1, "the fixture has one gain control");
        assert_eq!(params[0].max, 2.0);
        let v = inst.set_parameter(params[0].id, 0.5).expect("gain is writable");
        assert_eq!(v, 0.5);
        let mut l = vec![0.8f32; 32];
        let mut r = vec![-0.4f32; 32];
        assert!(inst.process(&mut l, &mut r));
        assert!((l[0] - 0.4).abs() < 1e-4, "left is gained: {}", l[0]);
        assert!((r[0] + 0.2).abs() < 1e-4, "right is gained: {}", r[0]);
        let state = inst.save_state();
        assert_eq!(state.len(), 8);
        assert!(inst.load_state(&state));
        assert!(inst.set_parameter(params[0].id, 9.0).expect("clamps") == 2.0);
    }
}
