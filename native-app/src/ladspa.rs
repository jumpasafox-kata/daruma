//! LADSPA browsing and hosting for Daruma Native.
//!
//! The plugin ABI follows the public `ladspa.h` header (LGPL-2.1-or-later).
//! This module is a port of the project's own `native/src/ladspa.rs` binding
//! (GPL-3.0-or-later) and loads libraries through `daruma_platform::dylib::Dso`
//! (`dlopen` on Unix, `LoadLibraryExW` on Windows). No third-party host code is
//! copied.
//!
//! Scanning runs each library in a child process (`--ladspa-probe FILE`), so a
//! broken `.so` cannot take the native app down. The app's plugin browser and
//! audio hosting go through `edo-host` (see `plugins.rs`); this module keeps
//! the standalone LADSPA scanner and the in-process loader for `--ladspa-*`
//! checks and the fixture test.

use daruma_platform::clap_paths::Platform;
use daruma_platform::dylib::Dso;
use serde::{Deserialize, Serialize};
use std::ffi::{c_char, c_int, c_ulong, c_void, CStr};
use std::path::{Path, PathBuf};
use std::time::{Duration, Instant};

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
const PROBE_TIMEOUT: Duration = Duration::from_secs(10);
const MAX_PORTS: usize = 256;
const MAX_DESCRIPTORS: usize = 512;
const DISPLAY_SAMPLE_RATE: f32 = 48_000.0;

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

/// One port of a LADSPA descriptor.
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
pub struct PortInfo {
    pub index: u32,
    pub audio: bool,
    pub control: bool,
    pub input: bool,
    pub output: bool,
    pub min: f32,
    pub max: f32,
    pub default: f32,
    pub stepped: bool,
}

#[allow(dead_code)]
impl PortInfo {
    /// The port kind in words. LADSPA has no port-name field, only these bits.
    pub fn kind(&self) -> String {
        match (self.audio, self.control, self.input, self.output) {
            (true, _, true, _) => "Audio in".into(),
            (true, _, _, true) => "Audio out".into(),
            (_, true, true, _) => "Control in".into(),
            (_, true, _, true) => "Control out".into(),
            _ => "Other".into(),
        }
    }
}

/// One plugin descriptor as the browser shows it.
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
pub struct PluginDescriptor {
    pub id: String,
    pub path: String,
    pub unique_id: u64,
    pub label: String,
    pub name: String,
    pub maker: String,
    pub copyright: String,
    pub properties: i32,
    pub ports: Vec<PortInfo>,
    pub effect: bool,
}

impl PluginDescriptor {
    /// "Name (label)" as the plugin lists show it.
    pub fn display_name(&self) -> String {
        if self.name.is_empty() {
            self.label.clone()
        } else if self.label.is_empty() {
            self.name.clone()
        } else {
            format!("{} ({})", self.name, self.label)
        }
    }

    pub fn audio_inputs(&self) -> usize {
        self.ports.iter().filter(|p| p.audio && p.input).count()
    }

    pub fn audio_outputs(&self) -> usize {
        self.ports.iter().filter(|p| p.audio && p.output).count()
    }

    pub fn controls(&self) -> usize {
        self.ports.iter().filter(|p| p.control && p.input).count()
    }
}

/// Split a path list with one platform's separator.
pub fn split_list(raw: &str, platform: Platform) -> Vec<PathBuf> {
    raw.split(platform.list_separator())
        .map(str::trim)
        .filter(|s| !s.is_empty())
        .map(PathBuf::from)
        .collect()
}

/// The stock LADSPA folders for one platform.
pub fn stock_roots(
    platform: Platform,
    env: &dyn Fn(&str) -> Option<std::ffi::OsString>,
    home: Option<&Path>,
) -> Vec<PathBuf> {
    let mut out = Vec::new();
    match platform {
        Platform::MacOs => {
            out.push(PathBuf::from("/Library/Audio/Plug-Ins/LADSPA"));
            if let Some(home) = home {
                out.push(home.join("Library/Audio/Plug-Ins/LADSPA"));
            }
        }
        Platform::Windows => {
            for var in ["COMMONPROGRAMFILES", "PROGRAMFILES"] {
                if let Some(dir) = env(var) {
                    out.push(PathBuf::from(dir).join("LADSPA"));
                }
            }
        }
        Platform::Linux => {
            if let Some(home) = home {
                out.push(home.join(".ladspa"));
            }
            for dir in [
                "/usr/lib/ladspa",
                "/usr/local/lib/ladspa",
                "/usr/lib64/ladspa",
                "/usr/lib/x86_64-linux-gnu/ladspa",
                "/usr/lib/aarch64-linux-gnu/ladspa",
            ] {
                out.push(PathBuf::from(dir));
            }
        }
    }
    out
}

fn home_dir(platform: Platform) -> Option<PathBuf> {
    let key = match platform {
        Platform::Windows => "USERPROFILE",
        Platform::MacOs | Platform::Linux => "HOME",
    };
    std::env::var_os(key)
        .map(PathBuf::from)
        .filter(|p| !p.as_os_str().is_empty())
}

/// Every scan root in order, without repeats. The platform, environment and
/// the two path variables are parameters so tests can check all three OS rules.
pub fn roots_with(
    platform: Platform,
    env: &dyn Fn(&str) -> Option<std::ffi::OsString>,
    home: Option<&Path>,
    ladspa_path: Option<std::ffi::OsString>,
    edo_dirs: Option<std::ffi::OsString>,
) -> Vec<PathBuf> {
    let mut out = stock_roots(platform, env, home);
    if let Some(raw) = ladspa_path {
        out.extend(split_list(&raw.to_string_lossy(), platform));
    }
    if let Some(raw) = edo_dirs {
        out.extend(split_list(&raw.to_string_lossy(), platform));
    }
    let mut seen = std::collections::HashSet::new();
    out.retain(|p| seen.insert(p.clone()));
    out
}

/// The directories this machine scans, keeping only folders that exist.
pub fn scan_roots() -> Vec<PathBuf> {
    let platform = daruma_platform::clap_paths::HOST;
    let home = home_dir(platform);
    let mut roots = roots_with(
        platform,
        &|k| std::env::var_os(k),
        home.as_deref(),
        std::env::var_os("LADSPA_PATH"),
        std::env::var_os("EDO_LADSPA_DIRS"),
    );
    roots.retain(|r| r.is_dir());
    roots
}

/// Whether a file name is a loadable plugin library on any of the three OSes.
pub fn is_plugin_file(path: &Path) -> bool {
    path.extension()
        .and_then(|e| e.to_str())
        .map(|e| e.to_ascii_lowercase())
        .is_some_and(|e| matches!(e.as_str(), "so" | "dylib" | "dll"))
}

/// Plugin files under these roots, two directory levels deep.
pub fn candidate_files_in(roots: &[PathBuf]) -> Vec<PathBuf> {
    let mut out = Vec::new();
    for root in roots {
        let mut dirs = vec![(root.clone(), 0usize)];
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

fn candidate_files() -> Vec<PathBuf> {
    candidate_files_in(&scan_roots())
}

fn port_info(index: usize, props: c_int, hint: &PortRangeHint) -> PortInfo {
    let input = props & PORT_INPUT != 0;
    let output = props & PORT_OUTPUT != 0;
    let control = props & PORT_CONTROL != 0;
    let audio = props & PORT_AUDIO != 0;
    let (min, max, default, stepped) = if control && input {
        range_of(
            hint.hint_descriptor,
            hint.lower_bound,
            hint.upper_bound,
            DISPLAY_SAMPLE_RATE,
        )
    } else if control {
        (0.0, 1.0, 0.0, false)
    } else {
        (-1.0, 1.0, 0.0, false)
    };
    PortInfo {
        index: index as u32,
        audio,
        control,
        input,
        output,
        min,
        max,
        default,
        stepped,
    }
}

/// Read every descriptor in one library, in process. The browser calls this
/// only through the probe child; tests call it directly.
pub fn describe_file(path: &Path) -> Vec<PluginDescriptor> {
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
        let d = unsafe { &*desc };
        let port_count = d.port_count as usize;
        if port_count == 0
            || port_count > MAX_PORTS
            || d.port_descriptors.is_null()
            || d.port_range_hints.is_null()
        {
            continue;
        }
        let mut ports = Vec::with_capacity(port_count);
        for i in 0..port_count {
            let props = unsafe { *d.port_descriptors.add(i) };
            let hint = unsafe { &*d.port_range_hints.add(i) };
            ports.push(port_info(i, props, hint));
        }
        let audio_in = ports.iter().filter(|p| p.audio && p.input).count();
        let audio_out = ports.iter().filter(|p| p.audio && p.output).count();
        out.push(PluginDescriptor {
            id: format!("ladspa:{}|{}", path.display(), d.unique_id),
            path: path.display().to_string(),
            unique_id: d.unique_id as u64,
            label: cstr(d.label),
            name: cstr(d.name),
            maker: cstr(d.maker),
            copyright: cstr(d.copyright),
            properties: d.properties,
            ports,
            effect: audio_in > 0 && audio_out > 0,
        });
    }
    out
}

/// Run inside the probe child: print this file's descriptors on one tagged line.
pub fn probe_file(path: &Path) {
    let list = describe_file(path);
    println!(
        "{PROBE_TAG}{}",
        serde_json::to_string(&list).unwrap_or_else(|_| "[]".into())
    );
}

/// Parse the tagged line a probe child prints.
pub fn parse_probe_output(text: &str) -> Option<Vec<PluginDescriptor>> {
    let line = text.lines().rev().find(|l| l.starts_with(PROBE_TAG))?;
    serde_json::from_str::<Vec<PluginDescriptor>>(&line[PROBE_TAG.len()..]).ok()
}

/// Ask one probe child to describe one file, with a timeout.
pub fn probe_one(exe: &Path, file: &Path) -> Option<Vec<PluginDescriptor>> {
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
    let deadline = Instant::now() + PROBE_TIMEOUT;
    loop {
        match child.try_wait() {
            Ok(Some(status)) => {
                let text = reader.join().unwrap_or_default();
                if !status.success() {
                    return None;
                }
                return parse_probe_output(&text);
            }
            Ok(None) if Instant::now() >= deadline => {
                let _ = child.kill();
                let _ = child.wait();
                return None;
            }
            Ok(None) => std::thread::sleep(Duration::from_millis(20)),
            Err(_) => return None,
        }
    }
}

/// Scan every LADSPA folder in child processes.
pub fn scan() -> Vec<PluginDescriptor> {
    let exe = std::env::current_exe().unwrap_or_default();
    scan_with(&exe, &candidate_files())
}

/// Scan these files with this probe executable.
pub fn scan_with(exe: &Path, files: &[PathBuf]) -> Vec<PluginDescriptor> {
    let mut out = Vec::new();
    for file in files {
        if let Some(mut list) = probe_one(exe, file) {
            out.append(&mut list);
        }
    }
    out.sort_by(|a, b| a.display_name().to_lowercase().cmp(&b.display_name().to_lowercase()));
    out.dedup_by(|a, b| a.id == b.id);
    out
}

/* ------------------------------------------------------------------ instance */

#[derive(Clone, Copy)]
#[allow(dead_code)]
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

/// A control input as the parameter sheet sees it.
#[derive(Clone, Debug, PartialEq)]
#[allow(dead_code)]
pub struct ControlInfo {
    pub id: u32,
    pub name: String,
    pub min: f32,
    pub max: f32,
    pub default: f32,
    pub value: f32,
    pub stepped: bool,
}

/// What one test tone measured.
#[derive(Clone, Debug, PartialEq)]
#[allow(dead_code)]
pub struct TestReport {
    pub frames: usize,
    pub in_rms: f32,
    pub out_rms: f32,
    pub out_peak: f32,
    pub renders: u64,
}

/// A loaded LADSPA effect. Dropping it calls `deactivate` and `cleanup`.
#[allow(dead_code)]
pub struct LadspaInstance {
    /// Kept alive until after `Drop` calls cleanup.
    _lib: Dso,
    desc: *const Descriptor,
    handle: *mut c_void,
    pub name: String,
    pub renders: u64,
    ports: Vec<Port>,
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

#[allow(dead_code)]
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
            let info = port_info(i, props, hint);
            if info.control && info.input {
                values[i] = info.default;
            }
            ports.push(Port {
                input: info.input,
                output: info.output,
                control: info.control,
                audio: info.audio,
                stepped: info.stepped,
                min: info.min,
                max: info.max,
                default: info.default,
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
            let l = cstr(d.label);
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
    pub fn parameters(&self) -> Vec<ControlInfo> {
        let mut out = Vec::new();
        for (i, p) in self.ports.iter().enumerate() {
            if !p.control || !p.input {
                continue;
            }
            out.push(ControlInfo {
                id: i as u32,
                name: format!("Control {}", i + 1),
                min: p.min,
                max: p.max,
                default: p.default,
                value: self.values[i],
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

    /// Play 0.25 s of a 440 Hz stereo tone through the effect and measure it.
    pub fn run_test_tone(&mut self) -> TestReport {
        let frames = 12_000usize;
        let mut l = vec![0.0f32; frames];
        let mut r = vec![0.0f32; frames];
        for i in 0..frames {
            let s = (std::f32::consts::TAU * 440.0 * i as f32 / 48_000.0).sin() * 0.25;
            l[i] = s;
            r[i] = s;
        }
        let in_rms = rms(&l);
        for start in (0..frames).step_by(self.max_block) {
            let end = (start + self.max_block).min(frames);
            self.process(&mut l[start..end], &mut r[start..end]);
        }
        let out_rms = rms(&l);
        let out_peak = l.iter().fold(0.0f32, |m, v| m.max(v.abs()));
        TestReport {
            frames,
            in_rms,
            out_rms,
            out_peak,
            renders: self.renders,
        }
    }
}

#[allow(dead_code)]
fn rms(samples: &[f32]) -> f32 {
    if samples.is_empty() {
        return 0.0;
    }
    (samples.iter().map(|s| s * s).sum::<f32>() / samples.len() as f32).sqrt()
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
    use std::collections::HashMap;
    use std::ffi::OsString;

    fn env_of(pairs: &[(&str, &str)]) -> impl Fn(&str) -> Option<OsString> {
        let map: HashMap<String, String> = pairs
            .iter()
            .map(|(k, v)| (k.to_string(), v.to_string()))
            .collect();
        move |k| map.get(k).map(OsString::from)
    }

    #[test]
    fn each_platform_has_its_own_ladspa_roots() {
        let mac = stock_roots(
            Platform::MacOs,
            &env_of(&[]),
            Some(Path::new("/Users/me")),
        );
        assert_eq!(
            mac,
            vec![
                PathBuf::from("/Library/Audio/Plug-Ins/LADSPA"),
                PathBuf::from("/Users/me/Library/Audio/Plug-Ins/LADSPA"),
            ]
        );
        let win = stock_roots(
            Platform::Windows,
            &env_of(&[
                ("COMMONPROGRAMFILES", "C:\\Program Files\\Common Files"),
                ("PROGRAMFILES", "C:\\Program Files"),
            ]),
            Some(Path::new("C:\\Users\\me")),
        );
        assert_eq!(
            win,
            vec![
                PathBuf::from("C:\\Program Files\\Common Files").join("LADSPA"),
                PathBuf::from("C:\\Program Files").join("LADSPA"),
            ]
        );
        let linux = stock_roots(Platform::Linux, &env_of(&[]), Some(Path::new("/home/me")));
        assert_eq!(linux[0], PathBuf::from("/home/me/.ladspa"));
        assert!(linux.contains(&PathBuf::from("/usr/lib/ladspa")));
    }

    #[test]
    fn path_lists_split_per_platform_and_are_deduped() {
        assert_eq!(
            split_list("/one:/two", Platform::Linux),
            vec![PathBuf::from("/one"), PathBuf::from("/two")]
        );
        assert_eq!(
            split_list("C:\\one;D:\\two", Platform::Windows),
            vec![PathBuf::from("C:\\one"), PathBuf::from("D:\\two")]
        );
        let roots = roots_with(
            Platform::MacOs,
            &env_of(&[]),
            Some(Path::new("/Users/me")),
            Some(OsString::from("/only/once:/Library/Audio/Plug-Ins/LADSPA")),
            Some(OsString::from("/edo/dir")),
        );
        assert_eq!(
            roots
                .iter()
                .filter(|p| **p == PathBuf::from("/Library/Audio/Plug-Ins/LADSPA"))
                .count(),
            1
        );
        assert!(roots.contains(&PathBuf::from("/only/once")));
        assert!(roots.contains(&PathBuf::from("/edo/dir")));
    }

    #[test]
    fn plugin_files_are_found_two_levels_deep() {
        let root = std::env::temp_dir().join(format!("daruma-ladspa-walk-{}", std::process::id()));
        let _ = std::fs::remove_dir_all(&root);
        std::fs::create_dir_all(root.join("vendor")).unwrap();
        std::fs::create_dir_all(root.join("a/b/c")).unwrap();
        std::fs::write(root.join("top.so"), b"x").unwrap();
        std::fs::write(root.join("vendor/mid.dylib"), b"x").unwrap();
        std::fs::write(root.join("a/deep.so"), b"x").unwrap();
        std::fs::write(root.join("a/b/c/too_deep.so"), b"x").unwrap();
        std::fs::write(root.join("readme.txt"), b"x").unwrap();
        let found = candidate_files_in(&[root.clone()]);
        let names: Vec<String> = found
            .iter()
            .map(|p| p.file_name().unwrap().to_string_lossy().into_owned())
            .collect();
        assert!(names.contains(&"top.so".to_string()));
        assert!(names.contains(&"mid.dylib".to_string()));
        assert!(names.contains(&"deep.so".to_string()));
        assert!(!names.iter().any(|n| n == "too_deep.so"));
        assert!(!names.iter().any(|n| n == "readme.txt"));
        assert!(is_plugin_file(Path::new("/x/Thing.SO")));
        assert!(!is_plugin_file(Path::new("/x/Thing.txt")));
        let _ = std::fs::remove_dir_all(&root);
    }

    #[test]
    fn ranges_follow_the_ladspa_hints() {
        let (min, max, default, stepped) = range_of(0i32, 0.0, 0.0, 48_000.0);
        assert_eq!((min, max, default, stepped), (-1.0, 1.0, 0.0, false));
        let hint = HINT_BOUNDED_BELOW | HINT_BOUNDED_ABOVE | HINT_DEFAULT_MIDDLE | HINT_INTEGER;
        let (min, max, default, stepped) = range_of(hint, 0.0, 10.0, 48_000.0);
        assert_eq!((min, max), (0.0, 10.0));
        assert_eq!(default, 5.0);
        assert!(stepped);
        let hint = HINT_BOUNDED_BELOW | HINT_BOUNDED_ABOVE | HINT_SAMPLE_RATE | HINT_DEFAULT_100;
        let (min, max, default, _) = range_of(hint, 0.001, 0.01, 48_000.0);
        assert_eq!(default, 100.0);
        assert!((min - 48.0).abs() < 0.01 && (max - 480.0).abs() < 0.01);
    }

    fn fixture_library() -> Option<PathBuf> {
        if let Ok(path) = std::env::var("DARUMA_LADSPA_FIXTURE") {
            return Some(PathBuf::from(path));
        }
        #[cfg(unix)]
        {
            let ext = if cfg!(target_os = "macos") { "dylib" } else { "so" };
            let out = std::env::temp_dir().join(format!(
                "daruma-test-ladspa-{}.{ext}",
                std::process::id()
            ));
            let src = Path::new(env!("CARGO_MANIFEST_DIR"))
                .join("../native/tests/fixtures/daruma-test-ladspa.c");
            let status = std::process::Command::new("cc")
                .arg("-shared")
                .arg("-fPIC")
                .arg("-o")
                .arg(&out)
                .arg(&src)
                .status()
                .ok();
            if status.is_some_and(|s| s.success()) {
                return Some(out);
            }
        }
        None
    }

    #[test]
    fn a_fixture_plugin_exposes_descriptor_ports_and_hosts() {
        let Some(path) = fixture_library() else {
            eprintln!("no C compiler for the LADSPA fixture; skipped");
            return;
        };
        let found = describe_file(&path);
        assert_eq!(found.len(), 1, "the fixture has one descriptor");
        let desc = &found[0];
        assert_eq!(desc.name, "Daruma Test Gain");
        assert_eq!(desc.label, "daruma-test-gain");
        assert_eq!(desc.maker, "Daruma");
        assert_eq!(desc.copyright, "GPL");
        assert_eq!(desc.unique_id, 90001);
        assert!(desc.effect);
        assert_eq!(desc.ports.len(), 5);
        assert_eq!(desc.audio_inputs(), 2);
        assert_eq!(desc.audio_outputs(), 2);
        assert_eq!(desc.controls(), 1);
        let gain = desc.ports.last().unwrap();
        assert_eq!(gain.kind(), "Control in");
        assert_eq!((gain.min, gain.max, gain.default), (0.0, 2.0, 1.0));

        let mut inst = LadspaInstance::load(&desc.id, 48_000.0, 64).expect("fixture loads");
        let params = inst.parameters();
        assert_eq!(params.len(), 1);
        assert_eq!(inst.set_parameter(params[0].id, 0.5).unwrap(), 0.5);
        let mut l = vec![0.8f32; 32];
        let mut r = vec![-0.4f32; 32];
        assert!(inst.process(&mut l, &mut r));
        assert!((l[0] - 0.4).abs() < 1e-4);
        assert!((r[0] + 0.2).abs() < 1e-4);
        assert_eq!(inst.set_parameter(params[0].id, 9.0).unwrap(), 2.0);
        let report = inst.run_test_tone();
        assert_eq!(report.frames, 12_000);
        assert!(report.in_rms > 0.1 && report.out_rms > 0.1);
        assert!(report.out_peak > 0.1);
        let _ = std::fs::remove_file(&path);
    }

    #[test]
    fn probe_output_parses_and_rejects_bad_lines() {
        let desc = PluginDescriptor {
            id: "ladspa:/x/a.so|1".into(),
            path: "/x/a.so".into(),
            unique_id: 1,
            label: "a".into(),
            name: "A".into(),
            maker: "M".into(),
            copyright: "GPL".into(),
            properties: 0,
            ports: vec![],
            effect: true,
        };
        let line = format!("noise\n{PROBE_TAG}{}\n", serde_json::to_string(&[&desc]).unwrap());
        assert_eq!(parse_probe_output(&line).unwrap(), vec![desc]);
        assert!(parse_probe_output("nothing useful").is_none());
        assert!(parse_probe_output(&format!("{PROBE_TAG}not json")).is_none());
    }
}
