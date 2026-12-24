//! Uniform interface over the supported plugin formats so the engine does not
//! care which one a slot runs.
//!
//! Audio Units and VST3 exist only on macOS. On Windows the enum carries CLAP,
//! VST2 (also used by the Windows host under Wine on Linux) and sandboxed CLAP,
//! and the compiler enforces that no other branch is reachable: a match without
//! a platform's variants cannot be written by accident.

use crate::clap::ClapInstance;
use crate::ladspa::LadspaInstance;
use crate::sandbox::Sandbox;
#[cfg(target_os = "macos")]
use crate::au::AuInstance;
#[cfg(target_os = "macos")]
use crate::vst3::Vst3Instance;
#[cfg(windows)]
use crate::vst2::Vst2Instance;

/// Why a plugin's editor could not be embedded in one of this host's windows.
#[derive(Debug)]
pub struct EditorError {
    /// The reason to show the user.
    pub message: String,
    /// The editor exists, but only an Intel host can draw it here: macOS serves
    /// an Intel-only Audio Unit's view from another process to this arm64
    /// host, and that remote surface comes up blank. The same plugin loaded by
    /// a host running under Rosetta draws its own view in-process, so the app
    /// can restart the host instead of giving up on the window.
    pub intel: bool,
}

impl EditorError {
    pub fn new(message: impl Into<String>) -> Self {
        Self {
            message: message.into(),
            intel: false,
        }
    }
}

impl From<String> for EditorError {
    fn from(message: String) -> Self {
        Self::new(message)
    }
}

impl From<&str> for EditorError {
    fn from(message: &str) -> Self {
        Self::new(message)
    }
}

pub enum Plugin {
    #[cfg(target_os = "macos")]
    Au(Box<AuInstance>),
    Clap(Box<ClapInstance>),
    /// A LADSPA effect: audio in and audio out, controls, no editor.
    Ladspa(Box<LadspaInstance>),
    #[cfg(target_os = "macos")]
    Vst3(Box<Vst3Instance>),
    /// A Windows VST2 DLL: native on Windows, and through Wine in the Windows
    /// host that the Linux desktop app runs for Windows plugins.
    #[cfg(windows)]
    Vst2(Box<Vst2Instance>),
    /// A plugin living in its own process. It answers the same interface, but
    /// its audio arrives through a pipe and a crash only silences this slot.
    Sandbox(Box<Sandbox>),
}

impl Plugin {
    pub fn name(&self) -> &str {
        match self {
            #[cfg(target_os = "macos")]
            Plugin::Au(p) => &p.name,
            Plugin::Clap(p) => &p.name,
            Plugin::Ladspa(p) => &p.name,
            #[cfg(target_os = "macos")]
            Plugin::Vst3(p) => &p.name,
            #[cfg(windows)]
            Plugin::Vst2(p) => &p.name,
            Plugin::Sandbox(p) => &p.name,
        }
    }

    pub fn last_status(&self) -> i32 {
        match self {
            #[cfg(target_os = "macos")]
            Plugin::Au(p) => p.last_status,
            Plugin::Clap(p) => p.last_status,
            Plugin::Ladspa(_) => 0,
            #[cfg(target_os = "macos")]
            Plugin::Vst3(p) => p.last_status,
            #[cfg(windows)]
            Plugin::Vst2(p) => p.last_status,
            Plugin::Sandbox(_) => 0,
        }
    }

    pub fn renders(&self) -> u64 {
        match self {
            #[cfg(target_os = "macos")]
            Plugin::Au(p) => p.renders,
            Plugin::Clap(p) => p.renders,
            Plugin::Ladspa(p) => p.renders,
            #[cfg(target_os = "macos")]
            Plugin::Vst3(p) => p.renders,
            #[cfg(windows)]
            Plugin::Vst2(p) => p.renders,
            Plugin::Sandbox(_) => 0,
        }
    }

    /// Embed this plugin's editor in `parent` (an NSView on macOS, an HWND on
    /// Windows) and report its size. `window` is handed to formats that ask the
    /// host to resize their window.
    pub fn attach_editor(
        &mut self,
        parent: *mut std::ffi::c_void,
        window: *mut std::ffi::c_void,
    ) -> Result<(u32, u32), EditorError> {
        match self {
            #[cfg(target_os = "macos")]
            Plugin::Au(p) => p.attach_editor(parent, window),
            Plugin::Clap(p) => p.attach_editor(parent, window),
            Plugin::Ladspa(_) => Err(
                "LADSPA plugins have no editor — use the parameter sheet".into(),
            ),
            #[cfg(target_os = "macos")]
            Plugin::Vst3(p) => p.attach_editor(parent, window),
            #[cfg(windows)]
            Plugin::Vst2(p) => p.attach_editor(parent, window),
            Plugin::Sandbox(_) => Err(
                "this plugin runs in a separate process, so its editor cannot be embedded".into(),
            ),
        }
    }

    /// The thread-safe VST2 editor handle for idle/resize callbacks. The editor
    /// window timer uses it on the editor thread without taking the audio gate.
    #[cfg(windows)]
    pub fn editor_idle_handle(&self) -> Option<std::sync::Arc<crate::vst2::Vst2EditorHandle>> {
        match self {
            Plugin::Vst2(p) => p.editor_idle_handle(),
            _ => None,
        }
    }

    /// The parameters a plugin exposes to the app, for a plugin whose own editor
    /// cannot be embedded. Audio Units, VST3 controllers, CLAP's `clap.params`
    /// extension and a sandboxed CLAP child's handshake all use this one shape.
    pub fn parameters(&self) -> Vec<crate::info::AuParameter> {
        match self {
            #[cfg(target_os = "macos")]
            Plugin::Au(p) => p.parameters(),
            Plugin::Clap(p) => p.parameters(),
            Plugin::Ladspa(p) => p.parameters(),
            #[cfg(target_os = "macos")]
            Plugin::Vst3(p) => p.parameters(),
            #[cfg(windows)]
            Plugin::Vst2(p) => p.parameters(),
            Plugin::Sandbox(p) => p.parameters(),
        }
    }

    /// Set one parameter. AU and VST3 hand back the value the plugin reports;
    /// CLAP has no setter outside `process`, so it hands back the value queued
    /// for the next block. The sheet's next list shows the processed value.
    pub fn set_parameter(&mut self, id: u32, value: f32) -> Result<f32, String> {
        match self {
            #[cfg(target_os = "macos")]
            Plugin::Au(p) => p.set_parameter(id, value),
            Plugin::Clap(p) => p.set_parameter(id, value),
            Plugin::Ladspa(p) => p.set_parameter(id, value),
            #[cfg(target_os = "macos")]
            Plugin::Vst3(p) => p.set_parameter(id, value),
            #[cfg(windows)]
            Plugin::Vst2(p) => p.set_parameter(id, value),
            Plugin::Sandbox(p) => p.set_parameter(id, value),
        }
    }

    /// True when this format applies a write during a later process block, so
    /// the value returned by `set_parameter` is not the plugin's final value.
    pub fn parameter_set_is_deferred(&self) -> bool {
        matches!(self, Plugin::Clap(_) | Plugin::Sandbox(_))
    }

    pub fn resize_editor(&mut self, w: u32, h: u32) {
        match self {
            #[cfg(target_os = "macos")]
            Plugin::Au(p) => p.resize_editor(w, h),
            Plugin::Clap(p) => p.resize_editor(w, h),
            Plugin::Ladspa(_) => {}
            #[cfg(target_os = "macos")]
            Plugin::Vst3(p) => p.resize_editor(w, h),
            #[cfg(windows)]
            Plugin::Vst2(p) => p.resize_editor(w, h),
            Plugin::Sandbox(_) => {}
        }
    }

    pub fn detach_editor(&mut self) {
        match self {
            #[cfg(target_os = "macos")]
            Plugin::Au(p) => p.detach_editor(),
            Plugin::Clap(p) => p.detach_editor(),
            Plugin::Ladspa(_) => {}
            #[cfg(target_os = "macos")]
            Plugin::Vst3(p) => p.detach_editor(),
            #[cfg(windows)]
            Plugin::Vst2(p) => p.detach_editor(),
            Plugin::Sandbox(_) => {}
        }
    }

    /// True when this plugin can sit in a chain: an effect takes audio in.
    pub fn takes_input(&self) -> bool {
        match self {
            #[cfg(target_os = "macos")]
            Plugin::Au(p) => p.takes_input(),
            Plugin::Clap(p) => p.takes_input(),
            Plugin::Ladspa(_) => true,
            #[cfg(target_os = "macos")]
            Plugin::Vst3(p) => p.takes_input(),
            #[cfg(windows)]
            Plugin::Vst2(p) => p.takes_input(),
            Plugin::Sandbox(_) => false,
        }
    }

    /// Run one block of the instrument's audio through this plugin as an insert.
    /// False when it is not an effect, which the chain never does.
    pub fn process_insert(&mut self, l: &mut [f32], r: &mut [f32]) -> bool {
        match self {
            #[cfg(target_os = "macos")]
            Plugin::Au(p) => p.process_insert(l, r),
            Plugin::Clap(p) => p.process_insert(l, r),
            Plugin::Ladspa(p) => p.process(l, r),
            #[cfg(target_os = "macos")]
            Plugin::Vst3(p) => p.process_insert(l, r),
            #[cfg(windows)]
            Plugin::Vst2(p) => p.process_insert(l, r),
            Plugin::Sandbox(_) => false,
        }
    }

    /// Pitch bend is expressed in cents assuming a ±200 cent range, which is the
    /// MIDI default we announce to both formats.
    pub fn bend_cents(&mut self, ch: u8, cents: f32) {
        match self {
            #[cfg(target_os = "macos")]
            Plugin::Au(p) => p.bend_cents(ch, cents),
            Plugin::Clap(p) => {
                let v = (8192.0 + (cents / 200.0).clamp(-1.0, 1.0) * 8191.0) as u16;
                p.midi([0xE0 | (ch & 0x0f), (v & 0x7f) as u8, (v >> 7) as u8]);
            }
            #[cfg(target_os = "macos")]
            Plugin::Vst3(p) => p.bend_cents(ch, cents),
            #[cfg(windows)]
            Plugin::Vst2(p) => p.bend_cents(ch, cents),
            Plugin::Ladspa(_) => {}
            Plugin::Sandbox(p) => p.bend_cents(ch, cents),
        }
    }

    pub fn prepare_channel(&mut self, ch: u8) {
        match self {
            #[cfg(target_os = "macos")]
            Plugin::Au(p) => p.prepare_channel(ch),
            Plugin::Clap(p) => {
                // RPN 0 = bend range of ±2 semitones, matching the cents math in
                // `bend_cents`; CC7/CC10 start the channel at unity and centre.
                let c = 0xB0 | (ch & 0x0f);
                p.midi([c, 101, 0]);
                p.midi([c, 100, 0]);
                p.midi([c, 6, 2]);
                p.midi([c, 38, 0]);
                p.midi([c, 7, 100]);
                p.midi([c, 10, 64]);
            }
            #[cfg(target_os = "macos")]
            Plugin::Vst3(_) => {}
            #[cfg(windows)]
            Plugin::Vst2(p) => p.prepare_channel(ch),
            Plugin::Ladspa(_) => {}
            Plugin::Sandbox(p) => p.prepare_channel(ch),
        }
    }

    /// Put the plugin in MPE mode: channel 1 (index 0) becomes the master and the
    /// member channels above it carry one note each, with their own pitch bend.
    /// This is the MPE Configuration Message (RPN 6); formats without host MIDI
    /// ignore it, and VST3 gets per-note tuning instead of channels.
    pub fn enter_mpe(&mut self, members: u8) {
        match self {
            #[cfg(target_os = "macos")]
            Plugin::Au(p) => p.mpe_start(0, members),
            Plugin::Clap(p) => p.mpe_start(0, members),
            #[cfg(target_os = "macos")]
            Plugin::Vst3(_) => {}
            #[cfg(windows)]
            Plugin::Vst2(p) => p.mpe_start(0, members),
            Plugin::Ladspa(_) => {}
            Plugin::Sandbox(p) => p.enter_mpe(0, members),
        }
    }

    /// Tell the plugin whether the transport is running and the song tempo.
    pub fn set_transport(&mut self, playing: bool, bpm: f32) {
        #[cfg(windows)]
        if let Plugin::Vst2(p) = self {
            p.set_transport(playing, bpm);
            return;
        }
        let _ = (playing, bpm);
    }

    /// True when this plugin takes per-note events: CLAP's own note dialect,
    /// with note ids and note expressions.
    pub fn per_note(&self) -> bool {
        matches!(self, Plugin::Clap(p) if p.per_note_notes())
    }

    /// Start a note with its own tuning and level, per voice. False when the
    /// plugin has no per-note path, and the caller sends bend and CC7 instead.
    pub fn note_on_per_note(&mut self, ch: u8, note: u8, vel: u8, cents: f32, level: f32) -> bool {
        match self {
            Plugin::Clap(p) => p.note_on_per_note(ch, note, vel as f32 / 127.0, cents, level),
            _ => false,
        }
    }

    /// Retune one sounding note, leaving the other notes on its channel where
    /// they are. False when the plugin only has a channel bend.
    pub fn note_tuning(&mut self, ch: u8, note: u8, cents: f32) -> bool {
        match self {
            Plugin::Clap(p) => p.note_tuning(ch, note, cents),
            _ => false,
        }
    }

    /// Set one sounding note's level, as a gain factor.
    pub fn note_level(&mut self, ch: u8, note: u8, level: f32) -> bool {
        match self {
            Plugin::Clap(p) => p.note_level(ch, note, level),
            _ => false,
        }
    }

    /// Pan one sounding note, 0 left to 1 right.
    pub fn note_pan(&mut self, ch: u8, note: u8, pan: f32) -> bool {
        match self {
            Plugin::Clap(p) => p.note_pan(ch, note, pan),
            _ => false,
        }
    }

    /// Latency the plugin reports, in samples.
    pub fn latency(&self) -> u32 {
        match self {
            Plugin::Clap(p) => p.latency(),
            Plugin::Ladspa(_) => 0,
            Plugin::Sandbox(p) => p.latency_frames() as u32,
            #[cfg(windows)]
            Plugin::Vst2(p) => p.latency(),
            // The remaining formats report no latency.
            #[cfg(target_os = "macos")]
            _ => 0,
        }
    }

    pub fn note_on(&mut self, ch: u8, note: u8, vel: u8) {
        match self {
            #[cfg(target_os = "macos")]
            Plugin::Au(p) => p.note_on(ch, note, vel),
            Plugin::Clap(p) => p.note_on(ch, note, vel as f32 / 127.0),
            Plugin::Ladspa(_) => {}
            // VST3 has one mapped pitch-bend parameter per channel and no host
            // MIDI, so every note goes to channel 0 and the bend applies to all.
            #[cfg(target_os = "macos")]
            Plugin::Vst3(p) => p.note_on(0, note, vel),
            #[cfg(windows)]
            Plugin::Vst2(p) => p.note_on(ch, note, vel),
            Plugin::Sandbox(p) => p.note_on(ch, note, vel as f32 / 127.0),
        }
    }

    pub fn note_off(&mut self, ch: u8, note: u8) {
        match self {
            #[cfg(target_os = "macos")]
            Plugin::Au(p) => p.note_off(ch, note),
            Plugin::Clap(p) => p.note_off(ch, note),
            Plugin::Ladspa(_) => {}
            #[cfg(target_os = "macos")]
            Plugin::Vst3(p) => p.note_off(0, note),
            #[cfg(windows)]
            Plugin::Vst2(p) => p.note_off(ch, note),
            Plugin::Sandbox(p) => p.note_off(ch, note),
        }
    }

    pub fn channel_volume(&mut self, ch: u8, v: f32) {
        let val = (v.clamp(0.0, 1.0) * 127.0) as u8;
        match self {
            #[cfg(target_os = "macos")]
            Plugin::Au(p) => p.channel_volume(ch, v),
            Plugin::Clap(p) => p.midi([0xB0 | (ch & 0x0f), 7, val]),
            Plugin::Ladspa(_) => {}
            #[cfg(target_os = "macos")]
            Plugin::Vst3(p) => p.channel_volume(ch, v),
            #[cfg(windows)]
            Plugin::Vst2(p) => p.channel_volume(ch, v),
            Plugin::Sandbox(p) => p.channel_volume(ch, v),
        }
    }

    pub fn all_notes_off(&mut self, ch: u8) {
        match self {
            #[cfg(target_os = "macos")]
            Plugin::Au(p) => p.midi_all_notes_off(ch),
            Plugin::Clap(p) => {
                p.midi([0xB0 | (ch & 0x0f), 123, 0]);
                p.midi([0xB0 | (ch & 0x0f), 120, 0]);
            }
            #[cfg(target_os = "macos")]
            Plugin::Vst3(p) => p.all_notes_off(),
            #[cfg(windows)]
            Plugin::Vst2(p) => p.all_notes_off(ch),
            Plugin::Ladspa(_) => {}
            Plugin::Sandbox(p) => p.all_notes_off(ch),
        }
    }

    pub fn reset(&mut self) {
        match self {
            #[cfg(target_os = "macos")]
            Plugin::Au(p) => p.reset(),
            Plugin::Clap(p) => p.reset(),
            Plugin::Ladspa(_) => {}
            #[cfg(target_os = "macos")]
            Plugin::Vst3(p) => p.reset(),
            #[cfg(windows)]
            Plugin::Vst2(p) => p.reset(),
            Plugin::Sandbox(p) => p.reset(),
        }
    }

    /// Opaque, format-specific snapshot of everything the plugin needs to
    /// reproduce its current sound. Empty when the format cannot serialise.
    pub fn save_state(&mut self) -> Vec<u8> {
        match self {
            #[cfg(target_os = "macos")]
            Plugin::Au(p) => p.save_state(),
            Plugin::Clap(p) => p.save_state(),
            Plugin::Ladspa(p) => p.save_state(),
            #[cfg(target_os = "macos")]
            Plugin::Vst3(p) => p.save_state(),
            #[cfg(windows)]
            Plugin::Vst2(p) => p.save_state(),
            // The child owns the patch; nothing is carried across yet, so a
            // sandboxed plugin saves as an empty blob rather than a wrong one.
            Plugin::Sandbox(_) => Vec::new(),
        }
    }

    pub fn load_state(&mut self, data: &[u8]) -> bool {
        match self {
            #[cfg(target_os = "macos")]
            Plugin::Au(p) => p.load_state(data),
            Plugin::Clap(p) => p.load_state(data),
            Plugin::Ladspa(p) => p.load_state(data),
            #[cfg(target_os = "macos")]
            Plugin::Vst3(p) => p.load_state(data),
            #[cfg(windows)]
            Plugin::Vst2(p) => p.load_state(data),
            Plugin::Sandbox(_) => false,
        }
    }

    pub fn render(&mut self, frames: usize) {
        match self {
            #[cfg(target_os = "macos")]
            Plugin::Au(p) => p.render(frames),
            Plugin::Clap(p) => p.render(frames),
            Plugin::Ladspa(_) => {}
            #[cfg(target_os = "macos")]
            Plugin::Vst3(p) => p.render(frames),
            #[cfg(windows)]
            Plugin::Vst2(p) => p.render(frames),
            Plugin::Sandbox(p) => p.render(frames),
        }
    }

    /// True while a parameter write is waiting for a process block. CLAP has
    /// no setter outside `process`, so the engine must run one block even when
    /// the transport is parked. Other formats apply a write immediately and do
    /// not need the wake-up.
    pub fn has_pending_parameters(&self) -> bool {
        match self {
            Plugin::Clap(p) => p.has_pending_parameters(),
            Plugin::Ladspa(_) => false,
            Plugin::Sandbox(p) => p.has_pending_parameters(),
            #[cfg(windows)]
            Plugin::Vst2(_) => false,
            #[cfg(target_os = "macos")]
            _ => false,
        }
    }

    pub fn buffers(&self) -> (&[f32], &[f32]) {
        match self {
            #[cfg(target_os = "macos")]
            Plugin::Au(p) => p.buffers(),
            Plugin::Clap(p) => p.buffers(),
            Plugin::Ladspa(_) => (&[], &[]),
            #[cfg(target_os = "macos")]
            Plugin::Vst3(p) => p.buffers(),
            #[cfg(windows)]
            Plugin::Vst2(p) => p.buffers(),
            Plugin::Sandbox(p) => p.buffers(),
        }
    }

    /// True when this plugin runs in its own process.
    pub fn sandboxed(&self) -> bool {
        matches!(self, Plugin::Sandbox(_))
    }

    /// True when a sandboxed plugin's process has died. The engine keeps
    /// rendering; this slot is silence until it is loaded again.
    pub fn crashed(&self) -> bool {
        matches!(self, Plugin::Sandbox(p) if p.crashed())
    }

    /// A short, human-sized note about where a sandboxed plugin lives, for the
    /// status line.
    pub fn sandbox_note(&self) -> Option<String> {
        match self {
            Plugin::Sandbox(p) => Some(format!(
                "sandboxed · {} ms latency",
                p.latency_frames() * 1000 / 48_000
            )),
            _ => None,
        }
    }
}
