//! Audio Unit instrument hosting: discovery, instantiation, MIDI, rendering.

use crate::cocoa;
use crate::ffi::*;
use crate::plugin::EditorError;
use std::ffi::{c_void, CStr};
use std::os::raw::c_char;

#[derive(Clone, Debug, serde::Serialize, serde::Deserialize)]
pub struct PluginInfo {
    pub id: String,
    pub name: String,
    pub format: String,
    pub vendor: String,
    /// An effect: it can be an insert in a chain, but cannot play notes.
    #[serde(default)]
    pub effect: bool,
    /// The plugin's editor crashes inside the plugin itself; the host refuses
    /// that editor and the pickers do not offer the plugin. Set by the VST3
    /// scanner for Reason's bundle.
    #[serde(default)]
    pub editor_unsafe: bool,
}

/// What an effect unit reads on the render callback: the block the chain hands
/// it. The callback gets this through its refCon, so it never touches the
/// instance while it is being borrowed.
#[repr(C)]
struct AuInput {
    l: *const f32,
    r: *const f32,
    frames: u32,
}

/// The render callback an effect unit pulls its input through. `in_ref` is the
/// instance's `AuInput`, filled by `process_insert` just before the render.
extern "C" fn au_input(
    in_ref: *mut c_void,
    _flags: *mut u32,
    _ts: *const AudioTimeStamp,
    _bus: u32,
    frames: u32,
    io_data: *mut AudioBufferList2,
) -> i32 {
    if io_data.is_null() {
        return 0;
    }
    let src = if in_ref.is_null() {
        None
    } else {
        Some(unsafe { &*(in_ref as *const AuInput) })
    };
    let n = src.map(|s| frames.min(s.frames) as usize).unwrap_or(0);
    let list = unsafe { &mut *io_data };
    let buffers = list.mBuffers.as_mut_ptr();
    if n == 0 || src.map(|s| s.l.is_null() || s.r.is_null()).unwrap_or(true) {
        // Nothing to copy in — an instrument's inputs are fed silence, and the
        // block the plugin hands over is whatever was in memory. Zeroing it is
        // the difference between silence and noise it would otherwise render.
        for ch in 0..list.mNumberBuffers as usize {
            let buf = unsafe { &mut *buffers.add(ch) };
            if buf.mData.is_null() {
                continue;
            }
            unsafe {
                std::ptr::write_bytes(buf.mData as *mut u8, 0, buf.mDataByteSize as usize);
            }
        }
        return 0;
    }
    let src = src.expect("checked above");
    // A mono input bus hands over one buffer, a stereo one two: never write a
    // second buffer that the bus does not have.
    for ch in 0..(list.mNumberBuffers as usize).min(2) {
        let buf = unsafe { &mut *buffers.add(ch) };
        if buf.mData.is_null() {
            continue;
        }
        let side = if ch == 0 { src.l } else { src.r };
        let src_slice = unsafe { std::slice::from_raw_parts(side, n) };
        let out = unsafe { std::slice::from_raw_parts_mut(buf.mData as *mut f32, n) };
        out.copy_from_slice(src_slice);
    }
    0
}

/// Copy a CFString the caller owns: released after reading.
unsafe fn cfstring_to_string(s: CFStringRef) -> String {
    let out = unsafe { cfstring_borrow(s) };
    if !s.is_null() {
        unsafe { CFRelease(s) };
    }
    out
}

/// Copy a CFString the caller does **not** own. Releasing one of these corrupts
/// the unit's memory — a parameter name without
/// `kAudioUnitParameterFlag_CFNameRelease` is exactly this case, and releasing it
/// crashed the host on the second parameter read.
unsafe fn cfstring_borrow(s: CFStringRef) -> String {
    if s.is_null() {
        return String::new();
    }
    let len = unsafe { CFStringGetLength(s) };
    let mut buf = vec![0u8; (len as usize) * 4 + 16];
    let ok = unsafe {
        CFStringGetCString(
            s,
            buf.as_mut_ptr() as *mut c_char,
            buf.len() as CFIndex,
            K_CF_STRING_ENCODING_UTF8,
        )
    };
    if ok != 0 {
        unsafe { CStr::from_ptr(buf.as_ptr() as *const c_char) }
            .to_string_lossy()
            .into_owned()
    } else {
        String::new()
    }
}

/// Enumerate every installed Audio Unit: instruments first, then effects, so a
/// chain can offer the effects and the Sound device the instruments.
pub fn scan() -> Vec<PluginInfo> {
    let mut out = scan_type(K_AUDIO_UNIT_TYPE_MUSIC_DEVICE, false);
    out.extend(scan_type(K_AUDIO_UNIT_TYPE_EFFECT, true));
    out.sort_by(|a, b| a.name.to_lowercase().cmp(&b.name.to_lowercase()));
    out.dedup_by(|a, b| a.id == b.id);
    out
}

/// Every unit of one component type.
fn scan_type(component_type: u32, effect: bool) -> Vec<PluginInfo> {
    let mut out = Vec::new();
    let want = AudioComponentDescription {
        componentType: component_type,
        componentSubType: 0,
        componentManufacturer: 0,
        componentFlags: 0,
        componentFlagsMask: 0,
    };
    let mut comp: AudioComponent = std::ptr::null_mut();
    loop {
        comp = unsafe { AudioComponentFindNext(comp, &want) };
        if comp.is_null() {
            break;
        }
        let mut desc = AudioComponentDescription::default();
        let st = unsafe { AudioComponentGetDescription(comp, &mut desc) };
        if st != 0 {
            continue;
        }
        let mut name_ref: CFStringRef = std::ptr::null();
        let st = unsafe { AudioComponentCopyName(comp, &mut name_ref) };
        let name = if st == 0 {
            unsafe { cfstring_to_string(name_ref) }
        } else {
            String::new()
        };
        let (short, vendor) = split_component_name(&name, &desc);
        out.push(PluginInfo {
            id: format!(
                "au:{:08x}:{:08x}:{:08x}",
                desc.componentType, desc.componentSubType, desc.componentManufacturer
            ),
            name: short,
            format: "AU".into(),
            vendor,
            effect,
            editor_unsafe: false,
        });
    }
    out.sort_by(|a, b| a.name.to_lowercase().cmp(&b.name.to_lowercase()));
    out.dedup_by(|a, b| a.id == b.id);
    out
}

/// Component names come back as "/Library/.../Karp.component: Karp" or
/// "Apple: DLSMusicDevice". Turn that into (display name, vendor).
fn split_component_name(raw: &str, desc: &AudioComponentDescription) -> (String, String) {
    let mut vendor = fourcc(desc.componentManufacturer);
    let mut name = raw.to_string();
    if let Some(idx) = raw.rfind(':') {
        let (left, right) = raw.split_at(idx);
        let right = right.trim_start_matches(':').trim();
        if !right.is_empty() {
            name = right.to_string();
        }
        if left.contains('/') {
            // path prefix, no vendor info
        } else if !left.trim().is_empty() {
            vendor = left.trim().to_string();
        }
    }
    if vendor.is_empty() || vendor == "????" {
        vendor = "Unknown".into();
    }
    (name, vendor)
}

pub fn parse_id(id: &str) -> Option<AudioComponentDescription> {
    let mut parts = id.split(':');
    if parts.next()? != "au" {
        return None;
    }
    let t = u32::from_str_radix(parts.next()?, 16).ok()?;
    let s = u32::from_str_radix(parts.next()?, 16).ok()?;
    let m = u32::from_str_radix(parts.next()?, 16).ok()?;
    Some(AudioComponentDescription {
        componentType: t,
        componentSubType: s,
        componentManufacturer: m,
        componentFlags: 0,
        componentFlagsMask: 0,
    })
}

pub struct AuInstance {
    unit: AudioUnit,
    pub name: String,
    pub id: String,
    buf_l: Vec<f32>,
    buf_r: Vec<f32>,
    pub latency_frames: u32,
    pub last_status: i32,
    pub renders: u64,
    sample_time: f64,
    /// The view the plugin made for us, and the object that made it. Both are
    /// retained while the window is up; only touched on the AppKit thread.
    editor_view: cocoa::Id,
    /// The `NSViewController` wrapping the view, for the newer entry point.
    editor_controller: cocoa::Id,
    editor_obj: cocoa::Id,
    /// The factory object when `initWithAudioUnit:withContext:` returned a
    /// different one: the view can be owned by it, so it lives as long as the
    /// window does.
    editor_factory: cocoa::Id,
    /// The plugin's editor bundle, kept loaded for the life of the instance:
    /// unloading a bundle AppKit has already cached classes from is a crash.
    editor_bundle: CFBundleRef,
    /// True for an effect unit: it takes audio in, so it can be an insert.
    pub effect: bool,
    /// The block handed to the effect's render callback, at a fixed address the
    /// callback keeps as its refCon.
    in_state: Box<AuInput>,
}

// The AU is created on the control thread and rendered on the audio thread.
// Audio Unit v2 has no thread affinity requirement for render vs. instantiation;
// calls are serialised by construction (only one thread ever renders at a time).
unsafe impl Send for AuInstance {}

impl AuInstance {
    pub fn load(id: &str, sr: f64, max_block: usize) -> Result<AuInstance, String> {
        let desc = parse_id(id).ok_or_else(|| format!("bad AU id {id}"))?;
        let comp = unsafe { AudioComponentFindNext(std::ptr::null_mut(), &desc) };
        if comp.is_null() {
            return Err(format!("AU component not found: {id}"));
        }
        let mut unit: AudioUnit = std::ptr::null_mut();
        let st = unsafe { AudioComponentInstanceNew(comp, &mut unit) };
        if st != 0 || unit.is_null() {
            return Err(format!("AudioComponentInstanceNew failed ({st})"));
        }

        let mut name_ref: CFStringRef = std::ptr::null();
        let mut name = String::from("AU");
        if unsafe { AudioComponentCopyName(comp, &mut name_ref) } == 0 {
            let raw = unsafe { cfstring_to_string(name_ref) };
            name = split_component_name(&raw, &desc).0;
        }

        let effect = desc.componentType == K_AUDIO_UNIT_TYPE_EFFECT;
        let asbd = AudioStreamBasicDescription::float_stereo(sr);
        let st = unsafe {
            AudioUnitSetProperty(
                unit,
                K_AUDIO_UNIT_PROPERTY_STREAM_FORMAT,
                K_AUDIO_UNIT_SCOPE_OUTPUT,
                0,
                &asbd as *const _ as *const c_void,
                std::mem::size_of::<AudioStreamBasicDescription>() as u32,
            )
        };
        if st != 0 {
            unsafe { AudioComponentInstanceDispose(unit) };
            return Err(format!("{name}: setting output format failed ({st})"));
        }

        // Audio in. An effect has input buses by definition; an instrument may
        // have them too — Reason Rack Plugin is one instrument with two, and
        // until each carries a format and a render callback it answers every
        // render with "no connection" and stays silent. The callback is fed the
        // chain's block for an effect and silence for an instrument.
        let mut in_state: Box<AuInput> = Box::new(AuInput {
            l: std::ptr::null(),
            r: std::ptr::null(),
            frames: 0,
        });
        let mut in_buses: u32 = 0;
        let mut buses_size = std::mem::size_of::<u32>() as u32;
        let counted = unsafe {
            AudioUnitGetProperty(
                unit,
                K_AUDIO_UNIT_PROPERTY_ELEMENT_COUNT,
                K_AUDIO_UNIT_SCOPE_INPUT,
                0,
                &mut in_buses as *mut u32 as *mut c_void,
                &mut buses_size,
            )
        } == 0;
        if !counted {
            in_buses = if effect { 1 } else { 0 };
        }
        for bus in 0..in_buses {
            let mut set = unsafe {
                AudioUnitSetProperty(
                    unit,
                    K_AUDIO_UNIT_PROPERTY_STREAM_FORMAT,
                    K_AUDIO_UNIT_SCOPE_INPUT,
                    bus,
                    &asbd as *const _ as *const c_void,
                    std::mem::size_of::<AudioStreamBasicDescription>() as u32,
                )
            };
            if set != 0 {
                // A mono input bus takes the same format one channel wide.
                let mut mono = asbd;
                mono.mChannelsPerFrame = 1;
                mono.mBytesPerPacket = 4;
                mono.mBytesPerFrame = 4;
                set = unsafe {
                    AudioUnitSetProperty(
                        unit,
                        K_AUDIO_UNIT_PROPERTY_STREAM_FORMAT,
                        K_AUDIO_UNIT_SCOPE_INPUT,
                        bus,
                        &mono as *const _ as *const c_void,
                        std::mem::size_of::<AudioStreamBasicDescription>() as u32,
                    )
                };
            }
            let cb = AURenderCallbackStruct {
                inputProc: Some(au_input),
                inputProcRefCon: &mut *in_state as *mut AuInput as *mut c_void,
            };
            let cb_st = unsafe {
                AudioUnitSetProperty(
                    unit,
                    K_AUDIO_UNIT_PROPERTY_SET_RENDER_CALLBACK,
                    K_AUDIO_UNIT_SCOPE_INPUT,
                    bus,
                    &cb as *const _ as *const c_void,
                    std::mem::size_of::<AURenderCallbackStruct>() as u32,
                )
            };
            if effect && (set != 0 || cb_st != 0) {
                unsafe { AudioComponentInstanceDispose(unit) };
                return Err(format!(
                    "{name}: this effect refused an input bus ({set}/{cb_st})"
                ));
            }
            // An instrument's bus that will not take the format is left alone:
            // a refused side input is not a reason to drop the whole device.
        }

        let max_frames: u32 = max_block.max(512) as u32;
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
            return Err(format!("{name}: AudioUnitInitialize failed ({st})"));
        }

        let mut latency: u32 = 0;
        let mut size = std::mem::size_of::<u32>() as u32;
        unsafe {
            AudioUnitGetProperty(
                unit,
                K_AUDIO_UNIT_PROPERTY_LATENCY,
                K_AUDIO_UNIT_SCOPE_GLOBAL,
                0,
                &mut latency as *mut _ as *mut c_void,
                &mut size,
            );
        }

        Ok(AuInstance {
            unit,
            name,
            id: id.to_string(),
            buf_l: vec![0.0; max_block],
            buf_r: vec![0.0; max_block],
            latency_frames: latency,
            last_status: 0,
            renders: 0,
            sample_time: 0.0,
            editor_view: std::ptr::null_mut(),
            editor_controller: std::ptr::null_mut(),
            editor_obj: std::ptr::null_mut(),
            editor_factory: std::ptr::null_mut(),
            editor_bundle: std::ptr::null(),
            effect,
            in_state,
        })
    }

    /// True when this unit takes audio in, which is what an insert needs.
    pub fn takes_input(&self) -> bool {
        self.effect
    }

    /// Run one block of the instrument's audio through this effect. `l` and `r`
    /// go in and come back processed, so the chain can put several in a row.
    pub fn process_insert(&mut self, l: &mut [f32], r: &mut [f32]) -> bool {
        if !self.effect {
            return false;
        }
        let frames = l.len().min(r.len()).min(self.buf_l.len());
        if frames == 0 {
            return true;
        }
        // The render callback reads this through the refCon set at load time.
        unsafe {
            let st = &mut *self.in_state as *mut AuInput;
            (*st).l = l.as_ptr();
            (*st).r = r.as_ptr();
            (*st).frames = frames as u32;
        }
        self.render(frames);
        l[..frames].copy_from_slice(&self.buf_l[..frames]);
        r[..frames].copy_from_slice(&self.buf_r[..frames]);
        unsafe {
            let st = &mut *self.in_state as *mut AuInput;
            (*st).l = std::ptr::null();
            (*st).r = std::ptr::null();
            (*st).frames = 0;
        }
        true
    }

    fn midi(&self, status: u8, d1: u8, d2: u8) {
        unsafe {
            MusicDeviceMIDIEvent(self.unit, status as u32, d1 as u32, d2 as u32, 0);
        }
    }

    /// Tell the plugin the bend range is ±2 semitones (the MIDI default we assume).
    pub fn prepare_channel(&self, ch: u8) {
        let c = 0xB0 | (ch & 0x0f);
        self.midi(c, 101, 0); // RPN 0
        self.midi(c, 100, 0);
        self.midi(c, 6, 2); // semitones
        self.midi(c, 38, 0); // cents
        self.midi(c, 7, 100); // channel volume
        self.midi(c, 10, 64); // pan centre
    }

    /// MPE Configuration Message: channel 1 as the master, `members` member
    /// channels above it. Sent once, before the first note.
    pub fn mpe_start(&self, master: u8, members: u8) {
        let c = 0xB0 | (master & 0x0f);
        self.midi(c, 101, 0); // RPN MSB
        self.midi(c, 100, 6); // RPN LSB 6 = MPE Configuration
        self.midi(c, 6, members.min(15)); // member channel count
        self.midi(c, 38, 0);
        self.midi(c, 101, 127); // RPN null
        self.midi(c, 100, 127);
    }

    pub fn note_on(&self, ch: u8, note: u8, vel: u8) {
        self.midi(0x90 | (ch & 0x0f), note & 0x7f, vel.clamp(1, 127));
    }

    pub fn note_off(&self, ch: u8, note: u8) {
        self.midi(0x80 | (ch & 0x0f), note & 0x7f, 64);
    }

    /// Cents offset applied as a 14-bit pitch bend assuming a ±200 cent range.
    pub fn bend_cents(&self, ch: u8, cents: f32) {
        let norm = (cents / 200.0).clamp(-1.0, 1.0);
        let v = (8192.0 + norm * 8191.0).clamp(0.0, 16383.0) as u32;
        let lsb = (v & 0x7f) as u8;
        let msb = ((v >> 7) & 0x7f) as u8;
        self.midi(0xE0 | (ch & 0x0f), lsb, msb);
    }

    pub fn channel_volume(&self, ch: u8, v: f32) {
        self.midi(0xB0 | (ch & 0x0f), 7, (v.clamp(0.0, 1.0) * 127.0) as u8);
    }

    pub fn midi_all_notes_off(&self, ch: u8) {
        self.midi(0xB0 | (ch & 0x0f), 123, 0);
        self.midi(0xB0 | (ch & 0x0f), 120, 0);
    }

    pub fn render(&mut self, frames: usize) {
        if frames > self.buf_l.len() {
            self.buf_l.resize(frames, 0.0);
            self.buf_r.resize(frames, 0.0);
        }
        for i in 0..frames {
            self.buf_l[i] = 0.0;
            self.buf_r[i] = 0.0;
        }

        let mut abl = AudioBufferList2 {
            mNumberBuffers: 2,
            mBuffers: [
                AudioBuffer {
                    mNumberChannels: 1,
                    mDataByteSize: (frames * 4) as u32,
                    mData: self.buf_l.as_mut_ptr() as *mut c_void,
                },
                AudioBuffer {
                    mNumberChannels: 1,
                    mDataByteSize: (frames * 4) as u32,
                    mData: self.buf_r.as_mut_ptr() as *mut c_void,
                },
            ],
        };

        let mut flags: u32 = 0;
        // A valid, advancing sample time matters: AUv2 plugins (notably DPF and
        // Apple's own generators) use it as their block timebase and stay silent
        // if the timestamp is marked invalid.
        let mut ts = AudioTimeStamp::default();
        ts.mSampleTime = self.sample_time;
        ts.mFlags = K_AUDIO_TIME_STAMP_SAMPLE_TIME_VALID;
        let st = unsafe {
            AudioUnitRender(
                self.unit,
                &mut flags,
                &ts,
                0,
                frames as u32,
                &mut abl as *mut AudioBufferList2 as *mut AudioBufferList,
            )
        };
        self.last_status = st;
        self.renders += 1;
        self.sample_time += frames as f64;
        if st != 0 {
            // Leave the (already zeroed) buffers silent rather than emit garbage.
            return;
        }
        // Some instruments ignore the requested format and write nothing; NaN
        // guard keeps a misbehaving plugin from poisoning the mix.
        for i in 0..frames {
            if !self.buf_l[i].is_finite() {
                self.buf_l[i] = 0.0;
            }
            if !self.buf_r[i].is_finite() {
                self.buf_r[i] = 0.0;
            }
        }
    }

    pub fn buffers(&self) -> (&[f32], &[f32]) {
        (&self.buf_l, &self.buf_r)
    }

    pub fn reset(&self) {
        unsafe {
            AudioUnitReset(self.unit, K_AUDIO_UNIT_SCOPE_GLOBAL, 0);
            AudioUnitReset(self.unit, K_AUDIO_UNIT_SCOPE_INPUT, 0);
            AudioUnitReset(self.unit, K_AUDIO_UNIT_SCOPE_OUTPUT, 0);
        }
    }
}

impl Drop for AuInstance {
    fn drop(&mut self) {
        unsafe {
            AudioUnitUninitialize(self.unit);
            AudioComponentInstanceDispose(self.unit);
        }
    }
}

/// One parameter, as the app needs it: the id to set, the name to show, the
/// range to draw a slider over, and where it stands now. A plugin whose editor
/// cannot be embedded is still playable through these.
#[derive(Clone, serde::Serialize, serde::Deserialize)]
pub struct AuParameter {
    pub id: u32,
    pub name: String,
    pub min: f32,
    pub max: f32,
    pub default: f32,
    pub value: f32,
    pub writable: bool,
    /// Values land on integers. CLAP's `PARAM_IS_STEPPED` is the only format
    /// that publishes this; AU and VST3 leave it false.
    #[serde(default)]
    pub stepped: bool,
}

/// `AudioUnitParameterInfo`, declared by hand like the rest of the FFI. The
/// layout is AudioToolbox's: a fixed 52-byte C string first, then the CFString
/// fields (which is why the struct is `repr(C)` and not a plain struct of
/// lengths).
#[repr(C)]
struct AuParameterInfoRaw {
    name: [c_char; 52],
    unit_name: CFStringRef,
    clump_id: u32,
    cf_name: CFStringRef,
    unit: u32,
    min: f32,
    max: f32,
    default: f32,
    flags: u32,
}

impl AuParameterInfoRaw {
    fn zeroed() -> Self {
        AuParameterInfoRaw {
            name: [0; 52],
            unit_name: std::ptr::null(),
            clump_id: 0,
            cf_name: std::ptr::null(),
            unit: 0,
            min: 0.0,
            max: 1.0,
            default: 0.0,
            flags: 0,
        }
    }
}

/* ------------------------------------------------------------- plugin state */

impl AuInstance {
    /// Audio Units advertise their editor through `kAudioUnitProperty_CocoaUI`:
    /// the property hands back the URL of a bundle that contains a view class,
    /// and the host loads that bundle, instantiates the class and embeds the
    /// `NSView` it produces. Must run on the AppKit thread.
    pub fn attach_editor(
        &mut self,
        parent: *mut c_void,
        _window: *mut c_void,
    ) -> Result<(u32, u32), EditorError> {
        if !self.editor_view.is_null() {
            self.detach_editor();
        }
        // A factory left over from an attach that failed after it was made.
        if !self.editor_factory.is_null() {
            cocoa::release_obj(self.editor_factory);
            self.editor_factory = std::ptr::null_mut();
        }

        let mut info = AudioUnitCocoaViewInfo {
            mCocoaAUViewBundleLocation: std::ptr::null(),
            mCocoaAUViewClass: [std::ptr::null()],
        };
        let mut size = std::mem::size_of::<AudioUnitCocoaViewInfo>() as u32;
        let st = unsafe {
            AudioUnitGetProperty(
                self.unit,
                K_AUDIO_UNIT_PROPERTY_COCOA_UI,
                K_AUDIO_UNIT_SCOPE_GLOBAL,
                0,
                &mut info as *mut _ as *mut c_void,
                &mut size,
            )
        };
        if st != 0 || info.mCocoaAUViewBundleLocation.is_null() {
            return Err(format!(
                "{}: no in-process Cocoa editor (kAudioUnitProperty_CocoaUI returned {st})",
                self.name
            )
            .into());
        }

        // The property's CF values are ours to release; take copies of what we
        // need from them first so the error paths all release exactly once.
        let path = unsafe {
            cfstring_to_string(CFURLCopyFileSystemPath(
                info.mCocoaAUViewBundleLocation,
                K_CF_URL_POSIX_PATH_STYLE,
            ))
        };
        let class = unsafe { cfstring_to_string(info.mCocoaAUViewClass[0]) };

        // macOS serves some AUs' editors from another process: a plugin with
        // no arm64 slice cannot be loaded into this host, so the system runs
        // it in `AUHostingServiceXPC` and hands back a factory for a remote
        // view. That surface does not draw in one of our windows (Reason's was
        // black at every size; another remote editor, LIRA-8, paints, so this
        // is not a property of remote views as such). An Intel host draws the
        // same plugin's own view in-process, which is why the error says so:
        // the app can restart the host under Rosetta and try again. Check this
        // before loading the bundle: the remote factory has nothing to load
        // here, and `intel` is only set when switching arches is possible.
        if class == "_RemoteAUv2ViewFactory" || path.contains("AudioToolboxCore.framework") {
            unsafe { CFRelease(info.mCocoaAUViewBundleLocation) };
            let intel = cfg!(target_arch = "aarch64");
            return Err(EditorError {
                message: if intel {
                    format!(
                        "{}: this AU's editor is Intel-only, so macOS serves it from another process; a Rosetta host opens it in-process",
                        self.name
                    )
                } else {
                    format!(
                        "{}: this AU's editor is served from another process; its remote view is not usable in a window here",
                        self.name
                    )
                },
                intel,
            });
        }

        if self.editor_bundle.is_null() {
            let bundle =
                unsafe { CFBundleCreate(std::ptr::null(), info.mCocoaAUViewBundleLocation) };
            if bundle.is_null() {
                unsafe { CFRelease(info.mCocoaAUViewBundleLocation) };
                return Err(format!("{}: cannot open editor bundle {path}", self.name).into());
            }
            // Loading runs the bundle's initialisers, which is what registers
            // the view class the property just named.
            if unsafe { CFBundleLoadExecutable(bundle) } == 0 {
                unsafe { CFRelease(bundle) };
                unsafe { CFRelease(info.mCocoaAUViewBundleLocation) };
                return Err(format!("{}: editor bundle would not load: {path}", self.name).into());
            }
            self.editor_bundle = bundle;
        }
        unsafe { CFRelease(info.mCocoaAUViewBundleLocation) };

        if class.is_empty() {
            return Err(format!("{}: editor bundle {path} names no view class", self.name).into());
        }
        println!("[edo-host] editor bundle {path}, view class '{class}'");
        let cls = cocoa::class_named(&class);
        if cls.is_null() {
            return Err(format!("{}: view class '{class}' missing from {path}", self.name).into());
        }

        let mut obj = cocoa::new_instance(cls);
        if obj.is_null() {
            return Err(format!("{}: '{class}' would not instantiate", self.name).into());
        }
        // The factory can take seconds (or wait on a plugin's own first-run
        // dialog), so these two lines say which step a slow editor is on.
        println!("[edo-host] editor: '{class}' instantiated");
        // Three shapes are in the wild, and the factory can offer more than one:
        // `uiViewForAudioUnit:withSize:` (newest, returns a view or a view
        // controller), the classic `AUCocoaUIBase` factory told its Audio Unit
        // through `initWithAudioUnit:withContext:`, and NSViewController-based
        // views with an `audioUnit` property. All three end at an NSView.
        let mut how = "uiViewForAudioUnit:withSize:";
        let (view, controller): (cocoa::Id, cocoa::Id) =
            if cocoa::responds(obj, "uiViewForAudioUnit:withSize:") {
                let made = cocoa::call_id_ptr_size(
                    obj,
                    "uiViewForAudioUnit:withSize:",
                    self.unit,
                    760.0,
                    520.0,
                );
                if !made.is_null() && cocoa::is_kind_of(made, "NSViewController") {
                    (cocoa::call_id0(made, "view"), made)
                } else {
                    (made, std::ptr::null_mut())
                }
            } else {
                how = "classic";
                if cocoa::responds(obj, "initWithAudioUnit:withContext:") {
                    let made = cocoa::call_id2_ptr(
                        obj,
                        "initWithAudioUnit:withContext:",
                        self.unit,
                        std::ptr::null_mut(),
                    );
                    println!(
                        "[edo-host] editor: init returned {}, factory {}",
                        cocoa::class_name(made),
                        if made == obj {
                            "itself"
                        } else {
                            "a new object"
                        }
                    );
                    if !made.is_null() && made != obj {
                        // The view can be owned by the factory, so it lives as
                        // long as the window does instead of being released.
                        self.editor_factory = obj;
                        obj = made;
                    }
                } else if cocoa::responds(obj, "setAudioUnit:") {
                    cocoa::set_ptr(obj, "setAudioUnit:", self.unit);
                }
                let view = if cocoa::responds(obj, "interfaceView") {
                    cocoa::call_id0(obj, "interfaceView")
                } else if cocoa::responds(obj, "view") {
                    cocoa::call_id0(obj, "view")
                } else if cocoa::is_kind_of(obj, "NSView") {
                    obj
                } else {
                    std::ptr::null_mut()
                };
                (view, std::ptr::null_mut())
            };
        if view.is_null() {
            cocoa::release_obj(obj);
            if !self.editor_factory.is_null() {
                cocoa::release_obj(self.editor_factory);
                self.editor_factory = std::ptr::null_mut();
            }
            return Err(format!("{}: '{class}' produced no NSView", self.name).into());
        }
        println!(
            "[edo-host] editor: '{class}' returned a view via {how}: view class '{}', holder '{}'",
            cocoa::class_name(view),
            cocoa::class_name(obj)
        );

        cocoa::retain_obj(view);
        if !controller.is_null() {
            cocoa::retain_obj(controller);
            self.editor_controller = controller;
        }
        let (mut w, mut h) = cocoa::frame_of(view);
        if w < 2.0 || h < 2.0 {
            // An editor that has not laid out yet still needs a sane window.
            w = 760.0;
            h = 520.0;
        }
        cocoa::embed_view(parent, view, w, h);
        self.editor_view = view;
        self.editor_obj = obj;
        Ok((w.round() as u32, h.round() as u32))
    }

    /// Every parameter the unit advertises, in the order it lists them. This is
    /// how a plugin whose editor is served out of process — an Intel-only AU on
    /// Apple silicon, for one — can still be edited from the app: the
    /// parameters live in this process even when the view does not.
    pub fn parameters(&self) -> Vec<AuParameter> {
        let mut size: u32 = 0;
        let st = unsafe {
            AudioUnitGetProperty(
                self.unit,
                K_AUDIO_UNIT_PROPERTY_PARAMETER_LIST,
                K_AUDIO_UNIT_SCOPE_GLOBAL,
                0,
                std::ptr::null_mut(),
                &mut size,
            )
        };
        if st != 0 || size < 4 {
            println!(
                "[edo-host] parameter list for '{}': status {st}, {} bytes",
                self.name, size
            );
            return Vec::new();
        }
        let n = size as usize / std::mem::size_of::<u32>();
        let mut ids = vec![0u32; n];
        let st = unsafe {
            AudioUnitGetProperty(
                self.unit,
                K_AUDIO_UNIT_PROPERTY_PARAMETER_LIST,
                K_AUDIO_UNIT_SCOPE_GLOBAL,
                0,
                ids.as_mut_ptr() as *mut c_void,
                &mut size,
            )
        };
        if st != 0 {
            return Vec::new();
        }
        ids.truncate(size as usize / std::mem::size_of::<u32>());
        let out: Vec<AuParameter> = ids.iter().filter_map(|id| self.parameter(*id)).collect();
        println!(
            "[edo-host] parameters for '{}': {} ids, {} described",
            self.name,
            ids.len(),
            out.len()
        );
        out
    }

    /// One parameter's name, range and current value, or None if the unit will
    /// not describe it (some hosts expose ids without info).
    fn parameter(&self, id: u32) -> Option<AuParameter> {
        let mut info = AuParameterInfoRaw::zeroed();
        let mut size = std::mem::size_of::<AuParameterInfoRaw>() as u32;
        let st = unsafe {
            AudioUnitGetProperty(
                self.unit,
                K_AUDIO_UNIT_PROPERTY_PARAMETER_INFO,
                K_AUDIO_UNIT_SCOPE_GLOBAL,
                id,
                &mut info as *mut AuParameterInfoRaw as *mut c_void,
                &mut size,
            )
        };
        if st != 0 {
            return None;
        }
        // The CFString name is the display name when the unit gives one; the
        // fixed C string is the fallback every old unit still fills in.
        let name = if info.cf_name.is_null() {
            unsafe { CStr::from_ptr(info.name.as_ptr()) }
                .to_string_lossy()
                .into_owned()
        } else if info.flags & K_AUDIO_UNIT_PARAMETER_FLAG_CF_NAME_RELEASE != 0 {
            // This one the unit handed over: reading it releases it.
            unsafe { cfstring_to_string(info.cf_name) }
        } else {
            unsafe { cfstring_borrow(info.cf_name) }
        };
        let mut value = 0f32;
        let st = unsafe {
            AudioUnitGetParameter(self.unit, id, K_AUDIO_UNIT_SCOPE_GLOBAL, 0, &mut value)
        };
        if st != 0 {
            value = info.default;
        }
        // Apple's own units (AUDelay among them) leave the access flags at
        // zero even though their parameters accept sets. An absent access
        // level means "not described", so only an explicitly readable but
        // not writable parameter is read-only; flagless units stay usable.
        let writable = info.flags & K_AUDIO_UNIT_PARAMETER_FLAG_WRITABLE != 0
            || info.flags & K_AUDIO_UNIT_PARAMETER_FLAG_READABLE == 0;
        Some(AuParameter {
            id,
            name,
            min: info.min,
            max: info.max,
            default: info.default,
            value,
            writable,
            stepped: false,
        })
    }

    /// Set one parameter and hand back the value the unit reports afterwards,
    /// which is what a slider should show (units clamp and quantise).
    pub fn set_parameter(&self, id: u32, value: f32) -> Result<f32, String> {
        let st =
            unsafe { AudioUnitSetParameter(self.unit, id, K_AUDIO_UNIT_SCOPE_GLOBAL, 0, value, 0) };
        if st != 0 {
            return Err(format!(
                "{}: parameter {id} would not take {value} ({st})",
                self.name
            ));
        }
        let mut now = 0f32;
        unsafe { AudioUnitGetParameter(self.unit, id, K_AUDIO_UNIT_SCOPE_GLOBAL, 0, &mut now) };
        Ok(now)
    }

    /// The view resizes with its window (`embed_view` sets the mask); this keeps
    /// a plugin that lays out from its own frame in step with the window size.
    pub fn resize_editor(&mut self, w: u32, h: u32) {
        if !self.editor_view.is_null() {
            cocoa::set_frame(self.editor_view, w as f64, h as f64);
        }
    }

    pub fn detach_editor(&mut self) {
        if !self.editor_view.is_null() {
            cocoa::take_out_of_view(self.editor_view);
            cocoa::release_obj(self.editor_view); // our retain
            self.editor_view = std::ptr::null_mut();
        }
        if !self.editor_obj.is_null() {
            cocoa::release_obj(self.editor_obj);
            self.editor_obj = std::ptr::null_mut();
        }
        if !self.editor_factory.is_null() {
            cocoa::release_obj(self.editor_factory);
            self.editor_factory = std::ptr::null_mut();
        }
        if !self.editor_controller.is_null() {
            cocoa::release_obj(self.editor_controller);
            self.editor_controller = std::ptr::null_mut();
        }
        // The bundle reference stays with the instance: see `editor_bundle`.
    }

    /// Serialise the AU's full state (kAudioUnitProperty_ClassInfo) as an XML plist.
    pub fn save_state(&mut self) -> Vec<u8> {
        let mut plist: CFTypeRef = std::ptr::null();
        let mut size = std::mem::size_of::<CFTypeRef>() as u32;
        let st = unsafe {
            AudioUnitGetProperty(
                self.unit,
                K_AUDIO_UNIT_PROPERTY_CLASS_INFO,
                K_AUDIO_UNIT_SCOPE_GLOBAL,
                0,
                &mut plist as *mut CFTypeRef as *mut c_void,
                &mut size,
            )
        };
        if st != 0 || plist.is_null() {
            self.last_status = st;
            return Vec::new();
        }
        let data = unsafe {
            CFPropertyListCreateData(
                std::ptr::null(),
                plist,
                K_CF_PROPERTY_LIST_XML_FORMAT,
                0,
                std::ptr::null_mut(),
            )
        };
        unsafe { CFRelease(plist) };
        if data.is_null() {
            return Vec::new();
        }
        let len = unsafe { CFDataGetLength(data) } as usize;
        let ptr = unsafe { CFDataGetBytePtr(data) };
        let out = if ptr.is_null() || len == 0 {
            Vec::new()
        } else {
            unsafe { std::slice::from_raw_parts(ptr, len) }.to_vec()
        };
        unsafe { CFRelease(data) };
        out
    }

    /// Replace the AU's state from bytes produced by `save_state`.
    pub fn load_state(&mut self, bytes: &[u8]) -> bool {
        if bytes.is_empty() {
            return false;
        }
        let cf = unsafe { CFDataCreate(std::ptr::null(), bytes.as_ptr(), bytes.len() as CFIndex) };
        if cf.is_null() {
            return false;
        }
        let plist = unsafe {
            CFPropertyListCreateWithData(
                std::ptr::null(),
                cf,
                0,
                std::ptr::null_mut(),
                std::ptr::null_mut(),
            )
        };
        unsafe { CFRelease(cf) };
        if plist.is_null() {
            return false;
        }
        let st = unsafe {
            AudioUnitSetProperty(
                self.unit,
                K_AUDIO_UNIT_PROPERTY_CLASS_INFO,
                K_AUDIO_UNIT_SCOPE_GLOBAL,
                0,
                &plist as *const CFTypeRef as *const c_void,
                std::mem::size_of::<CFTypeRef>() as u32,
            )
        };
        unsafe { CFRelease(plist) };
        self.last_status = st;
        st == 0
    }
}

#[cfg(test)]
mod insert_tests {
    use super::*;

    /// Apple's own effects are on every macOS install, so the insert path can be
    /// exercised for real: audio in, processed audio out.
    fn apple_effect() -> Option<AuInstance> {
        for id in [
            "au:61756678:64636d70:6170706c", // AUDynamicsProcessor
            "au:61756678:64656c79:6170706c", // AUDelay
        ] {
            if let Ok(p) = AuInstance::load(id, 48000.0, 1024) {
                return Some(p);
            }
        }
        None
    }

    /// Apple's units do not set IsWritable, so the host used to hide every
    /// parameter of AUDelay from the modulation matrix. They can still be set.
    #[test]
    fn an_apple_effect_publishes_writable_parameters() {
        let Some(fx) = apple_effect() else {
            return;
        };
        let params = fx.parameters();
        assert!(!params.is_empty(), "the effect published no parameters");
        assert!(
            params.iter().any(|p| p.writable),
            "every parameter of Apple's own effect was marked read-only"
        );
    }

    #[test]
    fn an_effect_takes_audio_in_and_returns_it() {
        let Some(mut fx) = apple_effect() else {
            eprintln!("no Apple effect installed to test with");
            return;
        };
        assert!(fx.takes_input(), "an effect unit must take audio in");
        let n = 512;
        let mut l: Vec<f32> = (0..n).map(|i| (i as f32 * 0.05).sin() * 0.7).collect();
        let mut r = l.clone();
        assert!(
            fx.process_insert(&mut l, &mut r),
            "an effect must accept a block"
        );
        let energy: f32 = l.iter().chain(r.iter()).map(|s| s * s).sum();
        assert!(energy > 1.0, "the effect returned silence: energy {energy}");
        assert!(
            l.iter().chain(r.iter()).all(|s| s.is_finite()),
            "the effect returned a non-finite sample"
        );

        // Silence in, silence out: what came back was our block, not a tone the
        // unit made up on its own. Effects with lookahead keep ringing for a few
        // blocks, so this runs long enough for their tail to drain.
        let mut last = 0.0f32;
        for _ in 0..40 {
            let mut zl = vec![0.0f32; n];
            let mut zr = vec![0.0f32; n];
            fx.process_insert(&mut zl, &mut zr);
            last = zl.iter().chain(zr.iter()).map(|s| s.abs()).sum();
        }
        assert!(last < 1e-3, "an effect with no input still output {last}");
    }

    #[test]
    fn scan_lists_effects_apart_from_instruments() {
        let list = scan();
        assert!(list.iter().any(|p| p.effect), "no effect units in the scan");
        assert!(list.iter().any(|p| !p.effect), "no instruments in the scan");
    }

    #[test]
    fn an_instrument_is_not_an_insert() {
        let id = "au:61756d75:646c736d:6170706c"; // DLSMusicDevice
        if let Ok(mut p) = AuInstance::load(id, 48000.0, 1024) {
            assert!(
                !p.takes_input(),
                "an instrument must not claim an audio input"
            );
            let mut l = vec![0.5f32; 64];
            let mut r = vec![0.5f32; 64];
            assert!(
                !p.process_insert(&mut l, &mut r),
                "an instrument must not swallow a bus"
            );
        }
    }
}
