//! The instrument rack and mixer. Lives on the audio thread (in realtime mode)
//! or on the main thread (offline render mode).
//!
//! Timing model: every event carries an absolute song frame. The frame counter
//! starts at a small negative preroll when playback starts so that events the
//! UI sends a few milliseconds late still land on frame 0.

use crate::plaits::InstModel;
use crate::plugin::Plugin;
use crate::rt::{Consumer, Producer};
use crate::synth::{
    AmpSpec, ChainRunner, Duck, FilterChain, FilterStage, SampleBuf, SampleSpec, SampleWindow, CLIP_TRACK,
    SmpLfo, Stage, Synth, MAX_RETURN,
};
use crate::vector::{drive_step, VectorModel};
use std::collections::HashMap;
use std::sync::atomic::Ordering;
use std::sync::{Arc, Mutex};

pub const MAX_INST: usize = 16;
/// The sequencer's tracks, defined where the mixer sums them.
pub use crate::synth::MAX_TRACK;
/// Insert slots per instrument: enough for a small chain of hosted effects.
pub const MAX_INSERTS: usize = 4;
pub const PREROLL_FRAMES: i64 = 2400; // 50 ms at 48 kHz

/// Where a sidechain's key sits in the engine's table: a channel's own output
/// first, then the return buses, then the master. The same table is handed to
/// every synth each block, so an index means the same thing in a voice and on a
/// plugin's bus.
pub use crate::synth::KEY_COUNT;
pub const KEY_MASTER: usize = MAX_INST + MAX_RETURN;

/// The key index for one instrument channel.
pub fn key_of_inst(inst: usize) -> usize {
    inst.min(MAX_INST - 1)
}

/// The key index for one return bus.
pub fn key_of_return(r: usize) -> usize {
    MAX_INST + r.min(MAX_RETURN - 1)
}

/// A block's level as a sidechain reads it: RMS over both channels, so a source
/// measured the same whether it is a mono voice or a wide plugin.
fn block_level(l: &[f32], r: &[f32]) -> f32 {
    let n = l.len().min(r.len());
    if n == 0 {
        return 0.0;
    }
    let mut e = 0.0f64;
    for i in 0..n {
        e += (l[i] * l[i] + r[i] * r[i]) as f64;
    }
    (e / (2.0 * n as f64)).sqrt() as f32
}

#[derive(Clone, Debug)]
pub enum EvKind {
    NoteOn {
        inst: usize,
        trk: usize,
        hz: f32,
        vel: f32,
        /// The micro-timed gate this attack belongs to. 0 means the tracker's
        /// ordinary sustain rule; a later future off with an older gate is
        /// ignored, so an explicit length never cuts a newer note.
        gate: u64,
        /// The note's insert chain, when anything in it reaches the audio path.
        filt: Option<FilterChain>,
        /// True for an instrument made of samples. `sample` then names the zone's
        /// buffer and the rate to read it at; `None` means no zone covered this
        /// degree, which is silence rather than a synth note.
        src: bool,
        sample: Option<SampleSpec>,
        /// A cutoff automation lane opens this voice's own Sound filter for the
        /// note; `None` keeps the instrument cutoff.
        cut: Option<f32>,
        /// Portamento length in frames; 0 starts at the target pitch.
        glide: f32,
        /// True when the instrument is monophonic: the note replaces the track's
        /// older notes.
        mono: bool,
        /// Degree and sample-zone pitch for a scheduled note. A tuning change
        /// re-pitches queued notes through this; live notes have no degree.
        tune: Option<NoteTune>,
    },
    NoteOff {
        inst: usize,
        trk: usize,
        /// 0 releases the track, whatever it holds. Non-zero releases only if
        /// the track is still holding that exact attack.
        gate: u64,
    },
    // Pitch, vibrato and volume are per *track* in the sequencer, so they carry
    // the track with them: one track's slide must not detune another track that
    // happens to share an instrument.
    Bend {
        inst: usize,
        trk: usize,
        cents: f32,
    },
    Vib {
        inst: usize,
        trk: usize,
        speed: f32,
        depth: f32,
    },
    Vol {
        inst: usize,
        trk: usize,
        v: f32,
    },
    /// Per-track pan, 0 left to 1 right, from a tracker pan command or reset.
    Pan {
        trk: usize,
        pan: f32,
    },
    /// A step filter or drive for one track, on a row with no note: the voices
    /// it is already holding are re-filtered in place. Only the internal synth
    /// takes it; a hosted plugin renders its own audio through the instrument's
    /// chain, which is not a track's.
    TrackChain {
        inst: usize,
        trk: usize,
        chain: Option<FilterChain>,
    },
    /// A scheduled insert-chain move from a filter lane on an instrument: the
    /// notes that instrument is holding, and its plugin bus, follow it on the
    /// row. The voice model and amp are left untouched.
    InstrumentChain {
        inst: usize,
        filt: Option<FilterChain>,
    },
    /// A scheduled sample-window move from a window lane: held sample voices of
    /// this instrument retarget on the row.
    Window {
        inst: usize,
        win: SampleWindow,
    },
    // Mixer lanes are not a voice's: a fader or a send belongs to the mix the
    // synths sum, so these carry a track and the engine applies them before it
    // ever looks for an instrument slot. They are timed events, so a drawn curve
    // moves the fader on its row rather than a pump horizon early.
    TrackGain {
        tr: usize,
        gain: f32,
    },
    Send {
        tr: usize,
        ret: usize,
        level: f32,
    },
    /// A frame-stamped tempo change in the transport stream, so an offline
    /// bounce hears the same tempo-lane points as playback.
    Tempo {
        bpm: f32,
    },
}

/// The pitch source of one scheduled note: its tracker degree, and for a
/// sample note the zone root degree and tune whose ratio the tuning resolves.
#[derive(Clone, Debug)]
pub struct NoteTune {
    pub degree: f64,
    pub sample_root: Option<f64>,
    pub sample_tune: f64,
}

/// The song's tuning, reduced to what a queued note needs to find its pitch
/// again after a preset, root, period or division change.
#[derive(Clone, Debug, PartialEq)]
pub struct Tuning {
    pub root_hz: f64,
    pub period_cents: f64,
    pub divisions: f64,
    pub steps: Option<Vec<f64>>,
}

impl Default for Tuning {
    fn default() -> Self {
        Self {
            root_hz: 16.351597831287414,
            period_cents: 1200.0,
            divisions: 12.0,
            steps: None,
        }
    }
}

impl Tuning {
    /// Cents above degree 0, using the same formula as the tracker's tuning
    /// engine: equal divisions of the period, or interpolated Scala steps.
    pub fn cents_of(&self, degree: f64) -> Option<f64> {
        if !degree.is_finite() || !(self.period_cents > 0.0) || !(self.divisions > 0.0) {
            return None;
        }
        let cents = match self.steps.as_ref().filter(|s| !s.is_empty()) {
            Some(steps) => {
                let n = steps.len() as f64;
                let oct = (degree / n).floor();
                let rel = degree - oct * n;
                let i = rel.floor();
                let frac = rel - i;
                let idx = (i.max(0.0) as usize).min(steps.len() - 1);
                let a = steps.get(idx).copied().unwrap_or(0.0);
                let b = if idx + 1 < steps.len() {
                    steps[idx + 1]
                } else {
                    self.period_cents
                };
                oct * self.period_cents + a + (b - a) * frac
            }
            None => degree * self.period_cents / self.divisions,
        };
        cents.is_finite().then_some(cents)
    }

    /// Pitch of one degree under this tuning, or `None` when the tuning or
    /// degree cannot make a usable frequency.
    pub fn hz_of(&self, degree: f64) -> Option<f32> {
        if !(self.root_hz > 0.0) || !self.root_hz.is_finite() {
            return None;
        }
        let cents = self.cents_of(degree)?;
        let hz = self.root_hz * 2f64.powf(cents / 1200.0);
        let as_f32 = hz as f32;
        (hz.is_finite() && hz > 0.0 && as_f32.is_finite() && as_f32 > 0.0).then_some(as_f32)
    }

    /// Sample read ratio for one degree against a zone root: how much faster
    /// than the recorded buffer the sample plays.
    pub fn sample_ratio(&self, degree: f64, root_degree: f64, tune_cents: f64) -> Option<f32> {
        let hz = self.hz_of(degree)? as f64;
        let root_hz = self.hz_of(root_degree)? as f64;
        let ratio = (hz / root_hz) * 2f64.powf(tune_cents.clamp(-2400.0, 2400.0) / 1200.0);
        (ratio.is_finite() && ratio > 0.0).then_some(ratio as f32)
    }
}

impl EvKind {
    fn inst(&self) -> Option<usize> {
        match self {
            EvKind::NoteOn { inst, .. }
            | EvKind::NoteOff { inst, .. }
            | EvKind::Bend { inst, .. }
            | EvKind::Vib { inst, .. }
            | EvKind::Vol { inst, .. } => Some(*inst),
            EvKind::TrackGain { .. }
            | EvKind::Send { .. }
            | EvKind::Tempo { .. }
            | EvKind::TrackChain { .. }
            | EvKind::InstrumentChain { .. }
            | EvKind::Window { .. }
            | EvKind::Pan { .. } => None,
        }
    }
}

#[derive(Clone, Debug)]
pub struct Ev {
    pub at: i64,
    pub kind: EvKind,
}

/// A value the audio thread has finished with. It travels to a control thread
/// that frees it, because the render callback must not.
#[allow(dead_code)]
// The fields are never read: the point of a `Retired` is that it is dropped
// whole on the thread that receives it.
pub enum Retired {
    Command(Box<Cmd>),
    Plugin(Plugin),
    Event(Ev),
    Tuning(Tuning),
}

/// One audio edge in the modular graph. Nodes are numbered in signal order:
/// instruments first, then return buses, then the master. An edge only points
/// forward, so the graph is always acyclic and needs no delay or solver.
pub struct AudioRoute {
    pub from: usize,
    pub to: usize,
    pub gain: f32,
}

pub enum Cmd {
    SetPlugin {
        inst: usize,
        plugin: Option<Plugin>,
        name: String,
    },
    Mix {
        inst: usize,
        gain: f32,
        pan: f32,
    },
    /// The song's tempo. Drive ramps and any tempo-locked figure read it, so a
    /// tempo edit reaches every instrument instead of one chain at a time.
    Tempo {
        bpm: f32,
    },
    /// The song's tuning. Queued note-ons with a degree are re-pitched in
    /// place, so a tuning edit reaches the next note without a new Play.
    Tuning(Tuning),
    /// A tracker track is audible (not muted, or soloed while a solo is active).
    TrackAudible {
        tr: usize,
        on: bool,
    },
    /// An instrument's modulation matrix: sources and the routes between them
    /// and the parameters. Held notes follow, because the matrix is read every
    /// block.
    SetMod {
        inst: usize,
        spec: crate::synth::ModSpec,
    },
    /// How many notes a track sounds at once. The host holds the oldest of a
    /// track's voices back once this many are already sounding, which is what
    /// makes a cell's chord a chord and a mono track mono.
    TrackVoices {
        tr: usize,
        voices: usize,
    },
    /// A track's fader, applied where the track's voices are summed, so a move
    /// reaches the notes the track is already holding.
    TrackMix {
        tr: usize,
        gain: f32,
    },
    /// One track's send to one return bus, post-fader. Zero closes it.
    Send {
        tr: usize,
        ret: usize,
        level: f32,
    },
    /// One track's pan, 0 left to 1 right, applied live and to future notes.
    Pan {
        trk: usize,
        pan: f32,
    },
    /// Which VCA a track's fader runs through; `MAX_VCA` or more is none.
    Vca {
        tr: usize,
        vca: usize,
    },
    /// A VCA's own fader, applied on top of the faders of its members.
    VcaGain {
        vca: usize,
        gain: f32,
    },
    /// A return bus: its level, its pan, and the one filter stage its sends run
    /// through before they come back into the mix.
    Return {
        r: usize,
        gain: f32,
        pan: f32,
        filt: Option<FilterStage>,
    },
    /// Read an instrument's plugin state. Runs inside the audio-thread command
    /// drain, so it is serialised with rendering like every other plugin call.
    /// `slot` names an insert on the chain instead of the instrument's own
    /// plugin, so a deactivated effect can be parked and brought back.
    SaveState {
        inst: usize,
        slot: Option<usize>,
        out: Arc<Mutex<Option<Vec<u8>>>>,
    },
    /// Acknowledge every command queued before it. The socket thread uses
    /// this to read a slot only after an insert load ahead of it has reached
    /// the engine; commands and the acknowledgement share one FIFO.
    Barrier {
        out: Arc<Mutex<bool>>,
    },
    /// Apply previously captured plugin state.
    LoadState {
        inst: usize,
        slot: Option<usize>,
        data: Vec<u8>,
        out: Arc<Mutex<Option<bool>>>,
    },
    /// Bypass one insert: the plugin stays loaded, but the bus passes it by. It
    /// costs its CPU either way — deactivating is what frees that.
    InsertBypass {
        inst: usize,
        slot: usize,
        on: bool,
    },
    /// A live edit of an instrument's insert chain: the notes it is already
    /// sounding are re-filtered in place, and a plugin's output goes through the
    /// new chain from the next block.
    Chain {
        inst: usize,
        filt: Option<FilterChain>,
        /// The instrument's voice. Sent with every chain push, so a song load
        /// sets it and a live edit changes what the held notes play.
        model: Option<InstModel>,
        /// A Sternmull vector source, or `None` for the Plaits voice. This is
        /// sent with the chain so switching shapes, or turning the native
        /// source off, reaches the notes the slot is already holding.
        vector: Option<VectorModel>,
        /// The Sound card's envelope and voice filter, which travel with the
        /// chain because they are the same push: the panel is one instrument.
        amp: Option<AmpSpec>,
        /// The sample scan, which rides the same push: `None` is a still window.
        smp_lfo: Option<SmpLfo>,
    },
    /// A window move on an instrument's sample voices, from a drawn lane, a
    /// command byte or the card. Held notes follow it; there is no waiting for
    /// the next note-on.
    Window {
        inst: usize,
        win: SampleWindow,
    },
    /// A live PaulStretch edit for one zone or clip on an instrument. The
    /// sounding voices with this tag update in place; `None` turns the stretcher
    /// off.
    PaulStretch {
        inst: usize,
        tag: String,
        ps: Option<crate::paulstretch::PaulStretchSpec>,
    },
    /// A host effect plugin put into one of an instrument's insert slots, or
    /// cleared with `plugin: None`. Slots are fixed, so an index stays valid
    /// while the chain around it is edited.
    InsertPlugin {
        inst: usize,
        slot: usize,
        plugin: Option<Plugin>,
        name: String,
    },
    /// One sample of the song's bank, decoded on the control thread. The audio
    /// arrives once and is shared by every note that names it.
    Sample {
        id: String,
        sample: Arc<SampleBuf>,
    },
    Master(f32),
    /// Replace the audio graph. `false` restores the fixed mixer: every
    /// instrument to the master and every return to the master.
    Routes { on: bool, edges: Vec<AudioRoute> },
    Start,
    Stop,
    Panic,
    Event(Ev),
}

#[derive(Clone, Copy)]
struct ChanNote {
    chan: u8,
    note: u8,
    /// Residual of the exact pitch above `note`, in cents.
    cents: f32,
    trk: usize,
    /// The explicit gate that started this note; 0 is the tracker's own.
    gate: u64,
}

pub struct InstSlot {
    pub name: String,
    pub plugin: Option<Plugin>,
    synth: Synth,
    sr: f32,
    /// The insert chain for a plugin's output: the same stages and gate the
    /// internal synth runs, over audio the host did not generate.
    plugin_chain: ChainRunner,
    /// The pitch of the newest note, which keytracks the chain over a plugin's
    /// audio; 440 Hz until a note arrives.
    note_hz: f32,
    /// The track of the newest note, which is the one the single bus of a plugin
    /// instrument follows for its fader — a bus cannot be split per track.
    note_trk: usize,
    /// Hosted effect plugins in the chain, one per slot, run in order on this
    /// instrument's bus after the sound source.
    pub inserts: Vec<Option<Plugin>>,
    /// Per-slot bypass: the plugin is loaded and its state is live, but the bus
    /// skips it. A deactivated device is not here at all — its slot is empty.
    pub insert_bypass: [bool; MAX_INSERTS],
    pub insert_names: [String; MAX_INSERTS],
    /// The chain as the UI last sent it, so a newly loaded plugin starts with it
    /// already in place.
    chain_spec: Option<FilterChain>,
    /// The chain's sidechain, for the audio a plugin renders: one bus, so the
    /// duck sits on it. The internal synth's duck runs per voice instead, before
    /// its send tap.
    duck: Option<Duck>,
    /// The oscillator the internal synth plays: which Plaits engine and its
    /// macros. Kept here as well as in the synth, so a note that adopts a chain
    /// does not lose the voice it was sent with.
    model: InstModel,
    /// The native Sternmull source, when the slot is playing one. `None` is the
    /// Plaits voice, which is what every older song is.
    vector: Option<VectorModel>,
    notes: Vec<ChanNote>,
    /// Per-track pitch offset from the sequencer's pitch messages, in cents.
    track_cents: [f32; MAX_TRACK],
    /// Per-track vibrato as (speed, depth), and the phase of each track's LFO.
    track_vib: [(f32, f32); MAX_TRACK],
    track_lfo: [f32; MAX_TRACK],
    /// Per-track channel volume, matching the sequencer's volume column/FX.
    track_vol: [f32; MAX_TRACK],
    /// The MPE Configuration Message goes out once, before the first note.
    mpe_ready: bool,
    vol: f32,
    gain: f32,
    pan: f32,
    peak: f32,
    scratch_l: Vec<f32>,
    scratch_r: Vec<f32>,
}

/// Nearest equal-tempered note and the residual pitch above it, in cents. The
/// residual is always inside ±50 cents, which is why a ±2 semitone bend range is
/// enough to play any EDO exactly.
fn nearest_note(hz: f32) -> (u8, f32) {
    if !(hz > 0.0) || !hz.is_finite() {
        return (0, 0.0);
    }
    let midi_float = 69.0 + 12.0 * (hz as f64 / 440.0).log2();
    let note = midi_float.round().clamp(0.0, 127.0) as u8;
    let cents = ((midi_float - note as f64) * 100.0) as f32;
    (note, cents)
}

fn pan_gains(pan: f32) -> (f32, f32) {
    let p = pan.clamp(0.0, 1.0) * std::f32::consts::FRAC_PI_2;
    (p.cos(), p.sin())
}

/// Where the output limiter starts working: below this it is exactly unity.
const LIMIT_KNEE: f32 = 0.8;

/// Ceiling of the limiter: full scale short of a thousandth, so no sample rounds
/// to exactly ±1 and the 16-bit writer never has to clamp one.
const LIMIT_CEILING: f32 = 0.999;

/// Output trim, applied before the limiter — the same constant the worklet uses.
/// The curve this replaced attenuated everything by roughly this much at the
/// level existing songs peak at, so they still play at their old level.
const OUTPUT_TRIM: f32 = 0.9;

/// The output limiter, the same curve as the worklet's `softLimit`. Below the
/// knee the signal passes untouched; above it the curve approaches full scale
/// exponentially, with the same value and slope on both sides of the knee:
///
///     y = K + (C - K) * (1 - e^(-(a - K) / (C - K)))      for a = |x| > K
///
/// C is an asymptote, so the output can never leave ±C however hot the mix is.
fn soft_limit(x: f32) -> f32 {
    let a = x.abs();
    if a <= LIMIT_KNEE {
        return x;
    }
    let span = LIMIT_CEILING - LIMIT_KNEE;
    let y = LIMIT_KNEE + span * (1.0 - (-(a - LIMIT_KNEE) / span).exp());
    if x < 0.0 {
        -y
    } else {
        y
    }
}

impl InstSlot {
    fn new(sr: f32, max_block: usize) -> Self {
        let mut synth = Synth::new(sr);
        // The engine applied the instrument pan on the bus before the internal
        // synth took over per-track panning; start every track at centre pan
        // gains in both places so a bare engine matches the old level.
        synth.set_all_track_pan(0.5);
        Self {
            name: "Internal synth".into(),
            plugin: None,
            synth,
            sr,
            plugin_chain: ChainRunner::new(sr),
            note_hz: 440.0,
            note_trk: 0,
            inserts: (0..MAX_INSERTS).map(|_| None).collect(),
            insert_bypass: [false; MAX_INSERTS],
            insert_names: Default::default(),
            chain_spec: None,
            duck: None,
            model: InstModel::default(),
            vector: None,
            notes: Vec::with_capacity(16),
            track_cents: [0.0; MAX_TRACK],
            track_vib: [(0.0, 0.0); MAX_TRACK],
            track_lfo: [0.0; MAX_TRACK],
            track_vol: [0.8; MAX_TRACK],
            mpe_ready: false,
            vol: 0.8,
            gain: 0.85,
            pan: 0.5,
            peak: 0.0,
            scratch_l: vec![0.0; max_block],
            scratch_r: vec![0.0; max_block],
        }
    }

    /// Claim a member channel for a new note. MPE reserves channel 1 (index 0)
    /// as the master, so notes start at index 1 and fifteen are available; when
    /// they are all busy the oldest note is released and its channel reused, so
    /// no note is ever left hanging.
    fn claim_chan(&mut self) -> (u8, Option<ChanNote>) {
        for c in 1..=15u8 {
            if !self.notes.iter().any(|n| n.chan == c) {
                return (c, None);
            }
        }
        match self.notes.first().copied() {
            Some(old) => {
                self.notes.remove(0);
                (old.chan, Some(old))
            }
            None => (1, None),
        }
    }

    /// True while any hosted plugin in this slot has a parameter write waiting
    /// for a process block. A parked engine still renders in that case: CLAP
    /// applies parameter events only inside `process`.
    fn has_pending_parameters(&self) -> bool {
        self.plugin
            .as_ref()
            .is_some_and(Plugin::has_pending_parameters)
            || self
                .inserts
                .iter()
                .flatten()
                .any(Plugin::has_pending_parameters)
    }

    /// Apply a live chain edit. The internal synth re-filters its own voices; a
    /// plugin's output is filtered as it is mixed, and the change reaches it on
    /// the next block, state and sweep phase intact where the layout matches.
    /// A chain edit carries no tempo: the song's tempo has its own message so
    /// Studio, the transport and the tempo lane all share one owner.
    pub fn set_chain(
        &mut self,
        filt: Option<FilterChain>,
        model: Option<InstModel>,
        vector: Option<VectorModel>,
    ) {
        // A duck that is already running keeps its gain: a knob move retunes the
        // curve, it does not jump the channel's level.
        let gain = self.duck.as_ref().map(|d| d.lev()).unwrap_or(1.0);
        self.duck = filt
            .as_ref()
            .and_then(|c| c.duck)
            .filter(|d| d.key >= 0)
            .map(|spec| {
                let mut duck = Duck::new(spec, self.sr);
                duck.set_gain(gain);
                duck
            });
        self.chain_spec = filt.clone();
        if let Some(model) = model {
            self.model = model.clamped();
        }
        self.vector = vector;
        // Both paths are kept armed: the plugin's runner now, and the internal
        // synth's own stages when that is what the slot is playing.
        self.plugin_chain.set(filt.clone(), self.sr);
        if self.plugin.is_none() {
            self.synth.set_chain(filt);
            self.synth.set_model(self.model);
            self.synth.set_vector(self.vector);
        }
    }

    /// Apply a filter-lane chain move without touching the slot's voice model,
    /// vector source, amp or sample scan: only the insert chain and its duck
    /// change, so held notes sweep while the rest of the patch stays in place.
    pub fn set_filter_chain(&mut self, filt: Option<FilterChain>) {
        let gain = self.duck.as_ref().map(|d| d.lev()).unwrap_or(1.0);
        self.duck = filt
            .as_ref()
            .and_then(|c| c.duck)
            .filter(|d| d.key >= 0)
            .map(|spec| {
                let mut duck = Duck::new(spec, self.sr);
                duck.set_gain(gain);
                duck
            });
        self.chain_spec = filt.clone();
        self.plugin_chain.set(filt.clone(), self.sr);
        if self.plugin.is_none() {
            self.synth.set_chain(filt);
        }
    }

    pub fn note_on(
        &mut self,
        hz: f32,
        vel: f32,
        trk: usize,
        gate: u64,
        filt: Option<FilterChain>,
        src: bool,
        spec: Option<SampleSpec>,
        sample: Option<Arc<SampleBuf>>,
        cut: Option<f32>,
        glide: f32,
        mono: bool,
    ) {
        if mono && self.plugin.is_some() {
            self.note_off_gate(Some(trk), 0);
        }
        self.synth.set_track_mono(trk, mono);
        // The note sounding is what keytrack follows, on the plugin's audio as
        // much as on the built-in voice.
        self.note_hz = hz;
        self.note_trk = trk;
        // A slot in sample mode never falls back to the saw: a degree no zone
        // covers is silence, in both engines.
        // A window command on this instrument moves future tracker notes too.
        // Clip lanes (17 and above) carry their own window and keep it.
        let mut spec = spec;
        if trk < CLIP_TRACK {
            if let Some(win) = self.synth.window_override() {
                if let Some(s) = spec.as_mut() {
                    s.win = win;
                }
            }
        }
        if src {
            match spec {
                Some(spec) => self
                    .synth
                    .note_on_sample_gated_cut_glide(hz, vel, filt, &spec, sample, trk, gate, cut, glide),
                None => self.synth.note_on_sample_gated_cut_glide(
                    hz,
                    vel,
                    filt,
                    &SampleSpec {
                        id: String::new(),
                        ratio: 1.0,
                        win: SampleWindow::full(),
                        gain: 1.0,
                        ps: None,
                        ps_tag: String::new(),
                    },
                    None,
                    trk,
                    gate,
                    cut,
                    glide,
                ),
            }
            return;
        }
        // The internal synth is the fallback only: a slot with a plugin must not
        // also sound the built-in voice.
        if self.plugin.is_none() {
            self.synth
                .note_on_gated_cut_glide(hz, vel, filt, trk, gate, cut, glide);
            return;
        }
        // A project loaded without a chain push still gets its devices on the
        // plugin: adopt the chain the first note arrives with.
        if self.chain_spec.is_none() && filt.is_some() {
            self.set_chain(filt.clone(), None, None);
        }
        let (note, residual) = nearest_note(hz);
        let (chan, stolen) = self.claim_chan();
        let tc = self.track_cents.get(trk).copied().unwrap_or(0.0);
        let vol = self.track_vol.get(trk).copied().unwrap_or(self.vol);
        // A note-on with velocity 0 is a note-off in MIDI, which would leave a
        // voice recorded here that never sounded; keep it at 1 or above.
        let velocity = (vel.clamp(0.0, 1.0) * 127.0).round().clamp(1.0, 127.0) as u8;
        if let Some(p) = self.plugin.as_mut() {
            if let Some(old) = stolen {
                p.note_off(old.chan, old.note);
            }
            // CLAP's own note dialect carries the tuning and the level with the
            // note, per voice, so no channel bend and no CC7 are needed; the
            // MIDI dialects get exactly the old path.
            if !p.note_on_per_note(chan, note, velocity, residual + tc, vol) {
                if !self.mpe_ready {
                    p.enter_mpe(15);
                    self.mpe_ready = true;
                }
                p.prepare_channel(chan);
                p.bend_cents(chan, residual + tc);
                p.channel_volume(chan, vol);
                p.note_on(chan, note, velocity);
            }
        }
        self.notes.push(ChanNote {
            chan,
            note,
            cents: residual,
            trk,
            gate,
        });
    }

    /// Release the voices of one track, or every voice when `trk` is `None`.
    pub fn note_off(&mut self, trk: Option<usize>) {
        self.note_off_gate(trk, 0);
    }

    /// Release only the notes of a track that belong to a gate. Gate 0 releases
    /// the track, preserving the tracker's ordinary note-off rule.
    pub fn note_off_gate(&mut self, trk: Option<usize>, gate: u64) {
        // In place: this runs on the audio thread (a track was muted, or the
        // transport stopped) and must not build a second list to swap in.
        let mut i = 0;
        while i < self.notes.len() {
            let n = &self.notes[i];
            let hit = trk.map(|t| n.trk == t).unwrap_or(true) && (gate == 0 || n.gate == gate);
            if hit {
                let n = self.notes.swap_remove(i);
                if let Some(p) = self.plugin.as_mut() {
                    p.note_off(n.chan, n.note);
                }
            } else {
                i += 1;
            }
        }
        // The built-in synth has no per-note release, so it is released by track:
        // one track's note-off must not silence a chord another track holds.
        if self.plugin.is_none() {
            match trk {
                Some(t) if gate != 0 => self.synth.release_track_gate(t, gate),
                Some(t) => self.synth.release_track(t),
                None => self.synth.release_all(),
            }
        }
    }

    /// Pitch offset for one track. Only that track's notes are re-bent: another
    /// track sharing the instrument keeps its own pitch.
    pub fn bend(&mut self, trk: usize, cents: f32) {
        if let Some(slot) = self.track_cents.get_mut(trk) {
            *slot = cents;
        }
        self.synth.set_track_bend(trk, cents);
        let m = self.vib_offset(trk);
        let notes = &self.notes;
        if let Some(p) = self.plugin.as_mut() {
            for n in notes.iter().filter(|n| n.trk == trk) {
                // A per-note plugin retunes the voice itself; a channel-bend one
                // moves the whole channel, which is why MPE gives each note one.
                if !p.note_tuning(n.chan, n.note, n.cents + cents + m) {
                    p.bend_cents(n.chan, n.cents + cents + m);
                }
            }
        }
    }

    /// Vibrato for one track, as FX 4xy asks for.
    pub fn vib(&mut self, trk: usize, speed: f32, depth: f32) {
        if let Some(v) = self.track_vib.get_mut(trk) {
            *v = (speed, depth.max(0.0));
        }
        self.synth.set_track_vib(trk, speed, depth);
        if let Some(phase) = self.track_lfo.get_mut(trk) {
            if depth <= 0.0 {
                *phase = 0.0;
            }
        }
        let cents = self.track_cents.get(trk).copied().unwrap_or(0.0);
        let m = if depth > 0.0 {
            0.0
        } else {
            self.vib_offset(trk)
        };
        let notes = &self.notes;
        if let Some(p) = self.plugin.as_mut() {
            for n in notes.iter().filter(|n| n.trk == trk) {
                if !p.note_tuning(n.chan, n.note, n.cents + cents + m) {
                    p.bend_cents(n.chan, n.cents + cents + m);
                }
            }
        }
    }

    /// Volume for one track.
    pub fn volume(&mut self, trk: usize, v: f32) {
        // 200% is a tracker level, not a MIDI one: the internal synth takes the
        // whole range, and the plugin path keeps its own ceiling at 127.
        let v = v.clamp(0.0, 2.0);
        if let Some(slot) = self.track_vol.get_mut(trk) {
            *slot = v;
        }
        self.synth.set_track_volume(trk, v);
        let notes = &self.notes;
        let pv = v.min(1.0);
        if let Some(p) = self.plugin.as_mut() {
            for n in notes.iter().filter(|n| n.trk == trk) {
                if !p.note_level(n.chan, n.note, pv) {
                    p.channel_volume(n.chan, pv);
                }
            }
        }
    }

    /// Current vibrato offset of one track, in cents.
    fn vib_offset(&self, trk: usize) -> f32 {
        let (_, depth) = self.track_vib.get(trk).copied().unwrap_or((0.0, 0.0));
        if depth <= 0.0 {
            return 0.0;
        }
        let phase = self.track_lfo.get(trk).copied().unwrap_or(0.0);
        (phase * std::f32::consts::TAU).sin() * depth
    }

    pub fn panic(&mut self) {
        if let Some(p) = self.plugin.as_mut() {
            for n in self.notes.iter() {
                p.note_off(n.chan, n.note);
            }
            for c in 0..16u8 {
                p.all_notes_off(c);
            }
            p.reset();
        }
        self.notes.clear();
        self.synth.kill_all();
        // The filter and gate over a plugin's audio start clean too, or a stopped
        // transport would leave the next note mid-sweep.
        self.plugin_chain.reset();
        if let Some(duck) = self.duck.as_mut() {
            duck.reset();
        }
        self.note_hz = 440.0;
        self.track_cents = [0.0; MAX_TRACK];
        self.track_vib = [(0.0, 0.0); MAX_TRACK];
        self.track_lfo = [0.0; MAX_TRACK];
    }
}

/// A return bus: the summed sends of every track, through one filter stage and
/// back into the mix. The stage is the same filter the insert chains run, so a
/// send can be a lowpassed or bandpassed parallel copy of the song.
struct ReturnBus {
    stage: Option<Stage>,
    gain: f32,
    pan: f32,
}

pub struct Engine {
    pub sr: f32,
    pub frame: i64,
    pub playing: bool,
    pub insts: Vec<InstSlot>,
    pending: Vec<Ev>,
    block: Vec<Ev>,
    /// Commands from the UI, popped without a lock. `None` until the host
    /// attaches the rings, which keeps `Engine::new` usable on its own (tests,
    /// offline bounces).
    cmd_rx: Option<Consumer<Box<Cmd>>>,
    /// What the audio thread is done with but will not free: it goes back to a
    /// control thread that drops it.
    dead: Option<Producer<Retired>>,
    /// Dead values that found the ring full. Retried at the top of the next
    /// drain, so the ring never has to grow.
    spill: Vec<Retired>,
    master: f32,
    returns: Vec<ReturnBus>,
    /// One buffer per return, `max_block` frames apart: where the sends land
    /// before the return filters them.
    send_mix: Vec<f32>,
    /// Per-instrument post-insert stereo buses and per-return routed inputs,
    /// used when a modular route table is active.
    bus_l: Vec<f32>,
    bus_r: Vec<f32>,
    ret_l: Vec<f32>,
    ret_r: Vec<f32>,
    routes: Vec<AudioRoute>,
    routes_active: bool,
    pub peaks: [f32; MAX_INST],
    /// The song's samples, decoded once and shared by every note that names one.
    samples: HashMap<String, Arc<SampleBuf>>,
    /// Per-track mute/solo result, as computed by the UI.
    pub track_audible: [bool; MAX_TRACK],
    /// Per-track pan overrides from pan messages. `None` follows the
    /// instrument's own pan, as the sequencer resets a track to.
    track_pan: [Option<f32>; MAX_TRACK],
    /// The gate token each track's current attack was scheduled with. A future
    /// note-off carrying an older token is ignored by `apply_ev`.
    pub gates: [u64; MAX_TRACK],
    /// Frames of stopped-transport rendering still owed after the last live
    /// note, so a release tail is heard to its end instead of being cut when
    /// the note stops. Zero means the idle engine has nothing to render.
    live_frames: i64,
    max_block: usize,
    /// The song's tempo and the one transport-locked Drive phase. Every synth
    /// is placed on this phase before its segment; the engine steps it once per
    /// segment, whether or not any voice is sounding.
    tempo_bpm: f32,
    transport_drive: f32,
    /// The sidechain key levels: what each channel, return and the master
    /// measured on the last block they rendered. A duck reads this, so its
    /// reaction floor is one block — and a channel can key from a channel either
    /// side of it in the tree.
    keys: [f32; KEY_COUNT],
    /// The tuning that queued scheduled notes are re-pitched against when the
    /// song's tuning changes during playback.
    tuning: Tuning,
}

impl Engine {
    /// Pan for one track, 0 left to 1 right. Every instrument synth keeps a
    /// per-track pan, so the command reaches the track's held voices whatever
    /// instrument slot they live in; a plugin's single bus follows its newest
    /// note's track.
    pub fn set_track_pan(&mut self, trk: usize, pan: f32) {
        if trk >= MAX_TRACK {
            return;
        }
        let pan = if pan.is_finite() { pan.clamp(0.0, 1.0) } else { 0.5 };
        self.track_pan[trk] = Some(pan);
        for slot in self.insts.iter_mut() {
            slot.synth.set_track_pan(trk, pan);
        }
    }

    pub fn new(sr: f32, max_block: usize) -> Self {
        Self {
            sr,
            frame: 0,
            playing: false,
            insts: (0..MAX_INST)
                .map(|_| InstSlot::new(sr, max_block))
                .collect(),
            pending: Vec::with_capacity(8192),
            block: Vec::with_capacity(512),
            cmd_rx: None,
            dead: None,
            spill: Vec::with_capacity(1024),
            master: 0.9,
            returns: (0..MAX_RETURN)
                .map(|_| ReturnBus {
                    stage: None,
                    gain: 0.85,
                    pan: 0.5,
                })
                .collect(),
            send_mix: vec![0.0; MAX_RETURN * max_block],
            bus_l: vec![0.0; MAX_INST * max_block],
            bus_r: vec![0.0; MAX_INST * max_block],
            ret_l: vec![0.0; MAX_RETURN * max_block],
            ret_r: vec![0.0; MAX_RETURN * max_block],
            routes: Vec::new(),
            routes_active: false,
            peaks: [0.0; MAX_INST],
            samples: HashMap::new(),
            track_audible: [true; MAX_TRACK],
            track_pan: [None; MAX_TRACK],
            gates: [0; MAX_TRACK],
            live_frames: 0,
            max_block,
            tempo_bpm: 120.0,
            transport_drive: 0.0,
            keys: [0.0; KEY_COUNT],
            tuning: Tuning::default(),
        }
    }

    pub fn push_ev(&mut self, ev: Ev) {
        // Events arrive in order in practice; binary-search insert keeps that
        // guarantee cheap when they do not. Equal timestamps keep arrival order:
        // a note-on and its explicit off can share a frame, and a later attack
        // at the same frame must own the gate after the earlier one was queued.
        let pos = match self.pending.binary_search_by_key(&ev.at, |e| e.at) {
            Ok(p) => {
                let mut after = p;
                while after < self.pending.len() && self.pending[after].at == ev.at {
                    after += 1;
                }
                after
            }
            Err(p) => p,
        };
        self.pending.insert(pos, ev);
    }

    pub fn apply_cmd(&mut self, cmd: Cmd) {
        match cmd {
            Cmd::Barrier { out } => {
                if let Ok(mut g) = out.lock() {
                    *g = true;
                }
            }
            Cmd::SaveState { inst, slot, out } => {
                let data = match self.insts.get_mut(inst).and_then(|s| match slot {
                    Some(at) => s.inserts.get_mut(at).and_then(|o| o.as_mut()),
                    None => s.plugin.as_mut(),
                }) {
                    Some(p) => p.save_state(),
                    None => Vec::new(),
                };
                if let Ok(mut g) = out.lock() {
                    *g = Some(data);
                }
            }
            Cmd::LoadState {
                inst,
                slot,
                data,
                out,
            } => {
                let mut ok = false;
                let target = self.insts.get_mut(inst).and_then(|s| match slot {
                    Some(at) => s.inserts.get_mut(at).and_then(|o| o.as_mut()),
                    None => s.plugin.as_mut(),
                });
                if let Some(p) = target {
                    ok = p.load_state(&data);
                    if ok {
                        // The new patch may have a different voice layout, so
                        // drop anything the previous one left sounding.
                        p.reset();
                    }
                }
                if let Ok(mut g) = out.lock() {
                    *g = Some(ok);
                }
            }
            Cmd::Chain {
                inst,
                filt,
                model,
                vector,
                amp,
                smp_lfo,
            } => {
                if let Some(slot) = self.insts.get_mut(inst) {
                    slot.set_chain(filt, model, vector);
                    if let Some(amp) = amp {
                        slot.synth.set_amp(amp);
                    }
                    slot.synth.set_smp_lfo(smp_lfo);
                }
            }
            Cmd::Tempo { bpm } => {
                if bpm.is_finite() {
                    self.tempo_bpm = bpm.clamp(20.0, 999.0);
                }
                for i in 0..MAX_INST {
                    self.insts[i].synth.set_tempo(bpm);
                }
            }
            Cmd::Tuning(tuning) => {
                self.set_tuning(tuning);
            }
            Cmd::Window { inst, win } => {
                if let Some(slot) = self.insts.get_mut(inst) {
                    slot.synth.set_window(win);
                }
            }
            Cmd::PaulStretch { inst, tag, ps } => {
                if let Some(slot) = self.insts.get_mut(inst) {
                    slot.synth.set_paulstretch(&tag, ps);
                }
            }
            Cmd::InsertPlugin {
                inst,
                slot: at,
                plugin,
                name,
            } => {
                if let Some(slot) = self.insts.get_mut(inst) {
                    if at < slot.inserts.len() {
                        slot.inserts[at] = plugin;
                        slot.insert_names[at] = name;
                    }
                }
            }
            Cmd::InsertBypass { inst, slot: at, on } => {
                if let Some(slot) = self.insts.get_mut(inst) {
                    if at < slot.insert_bypass.len() {
                        slot.insert_bypass[at] = on;
                    }
                }
            }
            Cmd::Sample { id, sample } => {
                // Insert once, on the control-thread drain; notes take an Arc, so
                // no audio is copied in the render path.
                self.samples.insert(id, sample);
            }
            Cmd::SetPlugin { inst, plugin, name } => {
                if inst < self.insts.len() {
                    let slot = &mut self.insts[inst];
                    slot.panic();
                    slot.name = name.clone();
                    let had_plugin = slot.plugin.is_some();
                    slot.plugin = plugin;
                    // A different plugin (or back to the internal synth) means a
                    // fresh chain state, but the chain itself stays armed.
                    if had_plugin || slot.plugin.is_some() {
                        let spec = slot.chain_spec.clone();
                        slot.plugin_chain.set(spec, slot.sr);
                    }
                }
            }
            Cmd::Mix { inst, gain, pan } => {
                if let Some(slot) = self.insts.get_mut(inst) {
                    slot.gain = gain.clamp(0.0, 2.0);
                    slot.pan = pan.clamp(0.0, 1.0);
                    // The internal synth pans each voice per track, so its
                    // default track pan is the instrument pan. A track that
                    // already has its own pan keeps it.
                    for trk in 0..MAX_TRACK {
                        let p = self.track_pan[trk].unwrap_or(slot.pan);
                        slot.synth.set_track_pan(trk, p);
                    }
                }
            }
            Cmd::Pan { trk, pan } => self.set_track_pan(trk, pan),
            Cmd::TrackAudible { tr, on } => {
                if tr < MAX_TRACK {
                    let was = self.track_audible[tr];
                    self.track_audible[tr] = on;
                    if was && !on {
                        // Cut whatever this track already has sounding.
                        for slot in self.insts.iter_mut() {
                            slot.note_off(Some(tr));
                        }
                    }
                }
            }
            Cmd::SetMod { inst, spec } => {
                if let Some(slot) = self.insts.get_mut(inst) {
                    slot.synth.set_mod(spec);
                }
            }
            Cmd::TrackVoices { tr, voices } => {
                // A track is a property of the song, not of one instrument: any
                // instrument can hold its notes, so every slot is told.
                for slot in self.insts.iter_mut() {
                    slot.synth.set_track_voices(tr, voices);
                }
            }
            Cmd::TrackMix { tr, gain } => {
                // Any instrument can hold a note of any track, so the fader goes
                // to every one of them; each sums its voices per track.
                for slot in self.insts.iter_mut() {
                    slot.synth.set_track_gain(tr, gain);
                }
            }
            Cmd::Send { tr, ret, level } => {
                for slot in self.insts.iter_mut() {
                    slot.synth.set_send(tr, ret, level);
                }
            }
            Cmd::Vca { tr, vca } => {
                for slot in self.insts.iter_mut() {
                    slot.synth.set_vca(tr, vca);
                }
            }
            Cmd::VcaGain { vca, gain } => {
                for slot in self.insts.iter_mut() {
                    slot.synth.set_vca_gain(vca, gain);
                }
            }
            Cmd::Return { r, gain, pan, filt } => {
                if let Some(bus) = self.returns.get_mut(r) {
                    bus.gain = gain.clamp(0.0, 2.0);
                    bus.pan = pan.clamp(0.0, 1.0);
                    // `Stage::new` retunes as it builds, so a return's filter
                    // is ready on the block it arrives: no note to keytrack
                    // from and no sweep to run.
                    bus.stage = filt.map(|spec| Stage::new(spec, self.sr));
                }
            }
            Cmd::Master(v) => self.master = v.clamp(0.0, 2.0),
            Cmd::Routes { on, edges } => {
                self.routes_active = on;
                self.routes = edges;
            }
            Cmd::Start => {
                self.frame = -PREROLL_FRAMES;
                self.playing = true;
                self.live_frames = 0;
                self.transport_drive = 0.0;
                for i in 0..MAX_INST {
                    self.insts[i].panic();
                    // The source's ramp is locked to the transport; start it at
                    // the top on every run rather than wherever it was parked.
                    self.insts[i].synth.reset_transport();
                    // A command window and pan belong to the run that sent them.
                    // Timed events arrive after Start, so offline scripts seed
                    // fresh; a later Mix restores each instrument's own pan.
                    self.insts[i].synth.clear_window_override();
                    self.insts[i].synth.set_all_track_pan(0.5);
                }
                self.track_pan = [None; MAX_TRACK];
            }
            Cmd::Stop => {
                self.playing = false;
                self.frame = 0;
                self.live_frames = 0;
                while !self.pending.is_empty() {
                    let ev = self.pending.remove(0);
                    self.retire(Retired::Event(ev));
                }
                for i in 0..MAX_INST {
                    self.insts[i].panic();
                }
            }
            Cmd::Panic => {
                for i in 0..MAX_INST {
                    self.insts[i].panic();
                }
            }
            Cmd::Event(ev) => self.push_ev(ev),
        }
    }

    /// Hand the engine the audio-side ring and the road back for memory it must
    /// not free itself.
    pub fn attach_rings(&mut self, cmds: Consumer<Box<Cmd>>, dead: Producer<Retired>) {
        self.cmd_rx = Some(cmds);
        self.dead = Some(dead);
    }

    /// Give a value back to a control thread to drop. Never blocks and never
    /// allocates: if the road back is full, it waits in `spill` for the next
    /// block.
    fn retire(&mut self, value: Retired) {
        let mut value = value;
        if let Some(dead) = self.dead.as_mut() {
            match dead.push(value) {
                Ok(()) => return,
                Err(back) => value = back,
            }
        }
        if self.spill.len() < self.spill.capacity() {
            self.spill.push(value);
        } else {
            // Losing a value leaks a command-sized allocation rather than
            // freeing it here, which is the lesser evil on an audio thread.
            std::mem::forget(value);
        }
    }

    fn retry_spill(&mut self) {
        while let Some(dead) = self.dead.as_mut() {
            let Some(value) = self.spill.pop() else {
                break;
            };
            match dead.push(value) {
                Ok(()) => {}
                Err(back) => {
                    self.spill.push(back);
                    break;
                }
            }
        }
    }

    /// Drain everything the UI has queued, without locking and without
    /// allocating. Each command is moved out of its box and the empty box goes
    /// back to be freed there, so nothing here touches the allocator.
    pub fn drain_ring(&mut self) {
        self.retry_spill();
        loop {
            let Some(mut boxed) = self.cmd_rx.as_mut().and_then(|rx| rx.pop()) else {
                break;
            };
            let cmd = std::mem::replace(&mut *boxed, Cmd::Panic);
            self.apply_retiring(cmd);
            self.retire(Retired::Command(boxed));
        }
    }

    /// Re-pitch every queued note-on that carries a degree. Events already
    /// played are untouched; notes within the current block are still pending,
    /// because commands drain before the render pulls them.
    fn repitch_pending(&mut self, tuning: &Tuning) {
        for ev in self.pending.iter_mut() {
            let EvKind::NoteOn {
                hz, tune, sample, ..
            } = &mut ev.kind
            else {
                continue;
            };
            let Some(tune) = tune.as_ref() else {
                continue;
            };
            let Some(new_hz) = tuning.hz_of(tune.degree) else {
                continue;
            };
            if let Some(spec) = sample.as_mut() {
                // A sample needs its zone root to rebuild the ratio under a new
                // period or division count. Without that metadata the note is
                // left exactly as scheduled rather than played at a wrong rate.
                let Some(root) = tune.sample_root else {
                    continue;
                };
                let Some(ratio) = tuning.sample_ratio(tune.degree, root, tune.sample_tune) else {
                    continue;
                };
                spec.ratio = ratio;
            }
            *hz = new_hz;
        }
    }

    /// Store the song's tuning and re-pitch queued notes against it. Returns
    /// the old tuning so a realtime drain can hand it back for freeing.
    fn set_tuning(&mut self, tuning: Tuning) -> Tuning {
        self.repitch_pending(&tuning);
        std::mem::replace(&mut self.tuning, tuning)
    }

    /// Apply a command whose heap pieces are handed over, keeping the ownership
    /// moves out of `apply_cmd` so the audio thread retires them instead of
    /// dropping them.
    fn apply_retiring(&mut self, cmd: Cmd) {
        match cmd {
            Cmd::SetPlugin { inst, plugin, name } => {
                if inst < self.insts.len() {
                    let slot = &mut self.insts[inst];
                    slot.panic();
                    slot.name = name;
                    let had_plugin = slot.plugin.is_some();
                    let old = std::mem::replace(&mut slot.plugin, plugin);
                    if had_plugin || slot.plugin.is_some() {
                        let spec = slot.chain_spec.clone();
                        slot.plugin_chain.set(spec, slot.sr);
                    }
                    if let Some(old) = old {
                        self.retire(Retired::Plugin(old));
                    }
                }
            }
            Cmd::InsertPlugin {
                inst,
                slot: at,
                plugin,
                name,
            } => {
                if let Some(slot) = self.insts.get_mut(inst) {
                    if at < slot.inserts.len() {
                        let old = std::mem::replace(&mut slot.inserts[at], plugin);
                        slot.insert_names[at] = name;
                        if let Some(old) = old {
                            self.retire(Retired::Plugin(old));
                        }
                    }
                }
            }
            // An event moves into the pending queue here and is retired when it
            // leaves it, so its sample name is freed on the control thread.
            Cmd::Event(ev) => self.push_ev(ev),
            Cmd::Tuning(tuning) => {
                let old = self.set_tuning(tuning);
                self.retire(Retired::Tuning(old));
            }
            other => self.apply_cmd(other),
        }
    }

    fn apply_ev(&mut self, ev: &Ev) {
        // A muted track (or a non-soloed one while another track is soloed) must
        // not start notes at all, so its instruments stay silent.
        if let EvKind::NoteOn { trk, .. } = &ev.kind {
            if !self.track_audible.get(*trk).copied().unwrap_or(true) {
                return;
            }
        }
        // Mixer lanes go to every synth's track state, which is exactly where a
        // fader move from the mixer strip lands: any instrument may be holding a
        // note of that track.
        match &ev.kind {
            EvKind::TrackGain { tr, gain } => {
                // The mute/solo gate is read when the row lands, not when the
                // lane measured it: a solo clicked while this event was in the
                // pump's quarter-second lead must silence the track on the row
                // it names, and clearing the solo must hand the lane back.
                let gain = if self.track_audible.get(*tr).copied().unwrap_or(true) {
                    *gain
                } else {
                    0.0
                };
                for slot in self.insts.iter_mut() {
                    slot.synth.set_track_gain(*tr, gain);
                }
                return;
            }
            EvKind::Send { tr, ret, level } => {
                for slot in self.insts.iter_mut() {
                    slot.synth.set_send(*tr, *ret, *level);
                }
                return;
            }
            EvKind::Tempo { bpm } => {
                if bpm.is_finite() {
                    self.tempo_bpm = bpm.clamp(20.0, 999.0);
                }
                for slot in self.insts.iter_mut() {
                    slot.synth.set_tempo(*bpm);
                }
                return;
            }
            EvKind::TrackChain { inst, trk, chain } => {
                if let Some(slot) = self.insts.get_mut(*inst) {
                    slot.synth.set_track_chain(*trk, chain.clone());
                }
                return;
            }
            EvKind::InstrumentChain { inst, filt } => {
                if let Some(slot) = self.insts.get_mut(*inst) {
                    slot.set_filter_chain(filt.clone());
                }
                return;
            }
            EvKind::Window { inst, win } => {
                if let Some(slot) = self.insts.get_mut(*inst) {
                    slot.synth.set_window(*win);
                }
                return;
            }
            EvKind::Pan { trk, pan } => {
                self.set_track_pan(*trk, *pan);
                return;
            }
            _ => {}
        }
        let Some(inst) = ev.kind.inst() else { return };
        // Gate bookkeeping comes before the instrument slot is borrowed. A
        // future note-off for an older attack is dropped here, not handed to
        // the synth, so an explicit length cannot cut the note that replaced it.
        match &ev.kind {
            EvKind::NoteOn { trk, gate, .. } => {
                if *trk >= self.gates.len() {
                    return;
                }
                self.gates[*trk] = *gate;
            }
            EvKind::NoteOff { trk, gate, .. } => {
                if *trk >= self.gates.len() {
                    return;
                }
                // An off for an older attack is not stale in a polyphonic
                // track: it releases its own voices and leaves the newer gate
                // sounding. Only the bookkeeping token is left alone.
                if *gate == 0 || self.gates[*trk] == *gate {
                    self.gates[*trk] = 0;
                }
            }
            _ => {}
        }
        // Resolve the note's buffer before the slot borrow: a note only carries
        // an id, and the audio itself lives once in the song bank.
        let (src, spec, sample) = match &ev.kind {
            EvKind::NoteOn { src, sample, .. } => {
                let smp = sample
                    .as_ref()
                    .and_then(|s| self.samples.get(&s.id).cloned());
                (*src, sample.clone(), smp)
            }
            _ => (false, None, None),
        };
        let slot = match self.insts.get_mut(inst) {
            Some(s) => s,
            None => return,
        };
        match &ev.kind {
            EvKind::NoteOn {
                hz,
                vel,
                trk,
                gate,
                filt,
                cut,
                glide,
                mono,
                ..
            } => slot.note_on(
                *hz,
                *vel,
                *trk,
                *gate,
                filt.clone(),
                src,
                spec,
                sample,
                *cut,
                *glide,
                *mono,
            ),
            EvKind::NoteOff { trk, gate, .. } => slot.note_off_gate(Some(*trk), *gate),
            EvKind::Bend { trk, cents, .. } => slot.bend(*trk, *cents),
            EvKind::Vib {
                trk, speed, depth, ..
            } => slot.vib(*trk, *speed, *depth),
            EvKind::Vol { trk, v, .. } => slot.volume(*trk, *v),
            // Handled above, before there was a slot to hand them to.
            EvKind::TrackGain { .. }
            | EvKind::Send { .. }
            | EvKind::Tempo { .. }
            | EvKind::TrackChain { .. }
            | EvKind::InstrumentChain { .. }
            | EvKind::Window { .. }
            | EvKind::Pan { .. } => {}
        }
    }

    pub fn render(&mut self, out_l: &mut [f32], out_r: &mut [f32]) {
        let frames = out_l.len().min(out_r.len()).min(self.max_block);
        for i in 0..frames {
            out_l[i] = 0.0;
            out_r[i] = 0.0;
        }
        if !self.playing {
            // The transport is parked, but the synths are not: a controller, a
            // piano key or the chord wheel still has to sound. Stop clears the
            // queue, so anything left in it here is a live note — played on the
            // block it arrives rather than waiting on a clock that never moves.
            if !self.pending.is_empty() {
                // Retired, not dropped: an event's sample name is heap memory.
                while !self.pending.is_empty() {
                    let ev = self.pending.remove(0);
                    self.apply_ev(&ev);
                    self.retire(Retired::Event(ev));
                }
                // A held note keeps the synths active on its own; a release tail
                // lives inside them, so give it three seconds to finish before
                // the idle engine goes quiet again. Nothing is rendered while
                // nothing sounds, which is what keeps a rack of plugins asleep.
                self.live_frames = 3 * self.sr as i64;
            }
            let sounding = self.live_frames > 0
                || self
                    .insts
                    .iter()
                    .any(|s| s.synth.active() || !s.notes.is_empty())
                || self.insts.iter().any(InstSlot::has_pending_parameters);
            if sounding {
                self.live_frames = (self.live_frames - frames as i64).max(0);
                self.render_segment(0, frames, out_l, out_r, self.frame);
            }
            self.collect_peaks();
            return;
        }

        // Collect every event that falls inside this block.
        self.block.clear();
        let horizon = self.frame + frames as i64;
        while self
            .pending
            .first()
            .map(|ev| ev.at < horizon)
            .unwrap_or(false)
        {
            // Moved, not cloned: a clone of an event with a sample allocates.
            let ev = self.pending.remove(0);
            self.block.push(ev);
        }

        let mut pos = 0usize;
        let mut idx = 0usize;
        while pos < frames {
            while idx < self.block.len() && self.block[idx].at <= self.frame + pos as i64 {
                let ev = std::mem::replace(
                    &mut self.block[idx],
                    Ev {
                        at: i64::MAX,
                        kind: EvKind::NoteOff {
                            inst: 0,
                            trk: 0,
                            gate: 0,
                        },
                    },
                );
                self.apply_ev(&ev);
                self.retire(Retired::Event(ev));
                idx += 1;
            }
            let next_at = if idx < self.block.len() {
                (self.block[idx].at - self.frame).clamp(0, frames as i64) as usize
            } else {
                frames
            };
            let mut n = if next_at > pos { next_at - pos } else { 1 };
            n = n.min(frames - pos);
            self.render_segment(pos, n, out_l, out_r, self.frame + pos as i64);
            pos += n;
        }

        self.frame += frames as i64;
        self.collect_peaks();
    }

    /// Publish per-instrument peaks for the UI meters, then decay them. Shared
    /// by playback and by the audition path, which renders without a clock.
    fn collect_peaks(&mut self) {
        for i in 0..self.insts.len() {
            if self.insts[i].peak > self.peaks[i] {
                self.peaks[i] = self.insts[i].peak;
            }
            self.insts[i].peak = 0.0;
            self.peaks[i] *= 0.85;
        }
    }

    fn render_segment(
        &mut self,
        start: usize,
        n: usize,
        out_l: &mut [f32],
        out_r: &mut [f32],
        at_frame: i64,
    ) {
        let sr = self.sr;
        let master = self.master;
        let stride = self.max_block;
        // Every segment starts with empty returns; the tracks add into them as
        // they are summed.
        for r in 0..MAX_RETURN {
            let at = r * stride;
            self.send_mix[at..at + n].fill(0.0);
            let ret_at = r * stride;
            self.ret_l[ret_at..ret_at + n].fill(0.0);
            self.ret_r[ret_at..ret_at + n].fill(0.0);
        }
        out_l[start..start + n].fill(0.0);
        out_r[start..start + n].fill(0.0);
        for inst in 0..MAX_INST {
            let at = inst * stride;
            self.bus_l[at..at + n].fill(0.0);
            self.bus_r[at..at + n].fill(0.0);
        }
        // Drive is a transport ramp, not a side effect of a sounding voice: put
        // every synth on the engine's phase before the idle slots are skipped.
        for slot in self.insts.iter_mut() {
            slot.synth.set_drive(self.transport_drive);
        }
        let send_mix: &mut [f32] = &mut self.send_mix;
        let routes = &self.routes;
        let routes_on = self.routes_active;
        let bus_l = &mut self.bus_l;
        let bus_r = &mut self.bus_r;
        let ret_l = &mut self.ret_l;
        let ret_r = &mut self.ret_r;
        // The key table as the last segment left it: every duck in this segment
        // follows that. What this segment renders becomes the next segment's
        // keys, so a channel can key from a channel either side of it.
        let keys = self.keys;
        let playing = self.playing;
        let tempo_bpm = self.tempo_bpm;
        let track_pan = self.track_pan;
        let mut next_keys = [0.0f32; KEY_COUNT];
        for (inst, slot) in self.insts.iter_mut().enumerate() {
            slot.synth.set_keys(&keys);
            let has_plugin = slot.plugin.is_some();
            let pending = slot.has_pending_parameters();
            if !has_plugin && !slot.synth.active() && !pending {
                continue;
            }
            // A pending parameter write still needs its block even when the
            // channel is faded out, or the plugin never receives the event.
            if slot.gain <= 0.0001 && !pending {
                continue;
            }
            let gain = slot.gain;
            // The internal synth applies its per-track pan while summing its
            // voices, so its bus keeps unity here. A plugin's single bus follows
            // the newest note's track pan, or the instrument pan until one is set.
            let (gl, gr) = if has_plugin {
                let p = track_pan[slot.note_trk.min(MAX_TRACK - 1)].unwrap_or(slot.pan);
                pan_gains(p)
            } else {
                (1.0, 1.0)
            };

            // Vibrato is applied to the pitch bend at block rate, which is far
            // above any musical LFO rate. Each track runs its own LFO, because
            // the sequencer's vibrato is per track, not per instrument.
            if has_plugin {
                for trk in 0..MAX_TRACK {
                    let (speed, depth) = slot.track_vib[trk];
                    if depth <= 0.0 {
                        continue;
                    }
                    let phase = slot.track_lfo[trk] + speed * n as f32 / sr;
                    slot.track_lfo[trk] = phase - phase.floor();
                    let m = (slot.track_lfo[trk] * std::f32::consts::TAU).sin() * depth;
                    let tc = slot.track_cents[trk];
                    let notes = &slot.notes;
                    if let Some(p) = slot.plugin.as_mut() {
                        for nt in notes.iter().filter(|nt| nt.trk == trk) {
                            p.bend_cents(nt.chan, nt.cents + tc + m);
                        }
                    }
                }
            }

            if slot.plugin.is_some() {
                let InstSlot {
                    plugin,
                    plugin_chain,
                    note_hz,
                    note_trk,
                    synth,
                    inserts,
                    insert_bypass,
                    duck,
                    scratch_l,
                    scratch_r,
                    ..
                } = slot;
                // A plugin's audio is one bus, so its fader, VCA and sends are
                // the newest note's track's — the compromise keytrack makes
                // with the pitch.
                let fader = synth.track_level(*note_trk);
                // The plugin's own audio goes through the instrument's insert
                // chain before it is mixed: Philtermangler and kijambiya are not
                // inert for a hosted plugin. Nothing is allocated here — the
                // stage state is built when the chain message arrives.
                let chained = !plugin_chain.is_empty();
                if chained {
                    plugin_chain.prepare(n, *note_hz);
                }
                let p = plugin.as_mut().expect("checked above");
                p.set_transport(playing, tempo_bpm);
                p.render(n);
                let (bl, br) = p.buffers();
                scratch_l[..n].copy_from_slice(&bl[..n]);
                scratch_r[..n].copy_from_slice(&br[..n]);
                // Hosted effects first, in slot order, then the built-in stages.
                // A bypassed slot is skipped without being called: the bus goes
                // on untouched, which is what a bypass means. A deactivated
                // device has no plugin in its slot at all.
                for (at, effect) in inserts.iter_mut().enumerate() {
                    if let Some(effect) = effect {
                        effect.set_transport(playing, tempo_bpm);
                        if insert_bypass[at] {
                            // Bypass skips the audio, not a parameter write:
                            // CLAP applies writes only inside process, and a
                            // pending write must not leave the parked engine
                            // rendering forever.
                            if effect.has_pending_parameters() {
                                effect.render(n);
                            }
                        } else if !effect.process_insert(&mut scratch_l[..n], &mut scratch_r[..n])
                            && effect.has_pending_parameters()
                        {
                            effect.render(n);
                        }
                    }
                }
                // What this channel keyed on the last block, before its own
                // duck: a sidechain follows the source at unity, so a fader move
                // on the key channel does not change how hard it ducks.
                next_keys[key_of_inst(inst)] = block_level(&scratch_l[..n], &scratch_r[..n]);
                if let Some(d) = duck.as_mut() {
                    d.set_key(keys.get(d.key_index()).copied().unwrap_or(0.0));
                }
                let mut peak = 0.0f32;
                for i in 0..n {
                    let (cl, cr) = if chained {
                        plugin_chain.process(scratch_l[i], scratch_r[i])
                    } else {
                        (scratch_l[i], scratch_r[i])
                    };
                    let ducked = match duck {
                        Some(d) => d.next(),
                        None => 1.0,
                    };
                    let xl = cl * ducked * gain * gl * fader;
                    let xr = cr * ducked * gain * gr * fader;
                    bus_l[inst * stride + i] += xl;
                    bus_r[inst * stride + i] += xr;
                    // Sends are mono, so a stereo plugin's copy is summed down.
                    let mono = (xl + xr) * 0.5;
                    for ret in 0..MAX_RETURN {
                        let level = synth.send_level_of(*note_trk, ret);
                        if level > 0.0 {
                            if let Some(dst) = send_mix.get_mut(ret * stride + i) {
                                *dst += mono * level;
                            }
                        }
                    }
                    let a = xl.abs().max(xr.abs());
                    if a > peak {
                        peak = a;
                    }
                }
                if peak > slot.peak {
                    slot.peak = peak;
                }
            } else {
                let InstSlot {
                    synth,
                    scratch_l,
                    scratch_r,
                    inserts,
                    insert_bypass,
                    peak,
                    ..
                } = slot;
                synth.render_sends(n, scratch_l, scratch_r, send_mix, stride);
                // The internal synth's own stages are per voice; a hosted effect
                // sits after them, on the instrument's bus. A bypassed slot is
                // passed by, and a deactivated device is not loaded at all.
                for (at, effect) in inserts.iter_mut().enumerate() {
                    if let Some(effect) = effect {
                        effect.set_transport(playing, tempo_bpm);
                        if insert_bypass[at] {
                            if effect.has_pending_parameters() {
                                effect.render(n);
                            }
                        } else if !effect.process_insert(&mut scratch_l[..n], &mut scratch_r[..n])
                            && effect.has_pending_parameters()
                        {
                            effect.render(n);
                        }
                    }
                }
                // The internal synth's own duck runs per voice, ahead of the
                // send tap; what the channel keys is its post-insert level.
                next_keys[key_of_inst(inst)] = block_level(&scratch_l[..n], &scratch_r[..n]);
                let mut mx = 0.0f32;
                for i in 0..n {
                    let xl = scratch_l[i] * gain * gl;
                    let xr = scratch_r[i] * gain * gr;
                    bus_l[inst * stride + i] += xl;
                    bus_r[inst * stride + i] += xr;
                    let a = xl.abs().max(xr.abs());
                    if a > mx {
                        mx = a;
                    }
                }
                if mx > *peak {
                    *peak = mx;
                }
            }
        }

        // Modular routing: each instrument's post-insert, post-fader audio
        // sits in its own bus. Without a route table the buses go straight to
        // the master and the returns come back as before. With one, every
        // edge is taken from the table: instruments can feed other
        // instruments, returns or the master, and returns can feed later
        // returns or the master. Forward-only edges keep the graph acyclic.
        let master_node = MAX_INST + MAX_RETURN;
        for src in 0..MAX_INST {
            let src_at = src * stride;
            if routes_on {
                for edge in routes.iter().filter(|e| e.from == src) {
                    let g = edge.gain;
                    if g <= 0.0001 {
                        continue;
                    }
                    if edge.to == master_node {
                        for i in 0..n {
                            out_l[start + i] += bus_l[src_at + i] * g;
                            out_r[start + i] += bus_r[src_at + i] * g;
                        }
                    } else if edge.to < MAX_INST {
                        if edge.to > src {
                            let dst = edge.to * stride;
                            for i in 0..n {
                                bus_l[dst + i] += bus_l[src_at + i] * g;
                                bus_r[dst + i] += bus_r[src_at + i] * g;
                            }
                        }
                    } else if edge.to < master_node {
                        let dst = (edge.to - MAX_INST) * stride;
                        for i in 0..n {
                            ret_l[dst + i] += bus_l[src_at + i] * g;
                            ret_r[dst + i] += bus_r[src_at + i] * g;
                        }
                    }
                }
            } else {
                for i in 0..n {
                    out_l[start + i] += bus_l[src_at + i];
                    out_r[start + i] += bus_r[src_at + i];
                }
            }
        }
        // The return buses come back in here, after every track has added its
        // sends: routed inputs and sends sum to mono, pass one filter stage,
        // then the bus level and pan.
        for r in 0..MAX_RETURN {
            let bus = &mut self.returns[r];
            if bus.gain <= 0.0001 {
                continue;
            }
            let (rgl, rgr) = pan_gains(bus.pan);
            let gain = bus.gain;
            let rat = r * stride;
            // A bus can be a key too, so what it returns is what a duck reading
            // it follows.
            let mut el = 0.0f64;
            let mut er = 0.0f64;
            for i in 0..n {
                let x = send_mix[rat + i] + 0.5 * (ret_l[rat + i] + ret_r[rat + i]);
                let y = match bus.stage.as_mut() {
                    Some(stage) => stage.process(x),
                    None => x,
                };
                let a = y * gain * rgl;
                let b = y * gain * rgr;
                if routes_on {
                    for edge in routes.iter().filter(|e| e.from == MAX_INST + r) {
                        if edge.gain <= 0.0001 {
                            continue;
                        }
                        if edge.to == master_node {
                            out_l[start + i] += a * edge.gain;
                            out_r[start + i] += b * edge.gain;
                        } else if edge.to > MAX_INST + r && edge.to < master_node {
                            let dst = (edge.to - MAX_INST) * stride;
                            ret_l[dst + i] += a * edge.gain;
                            ret_r[dst + i] += b * edge.gain;
                        }
                    }
                } else {
                    out_l[start + i] += a;
                    out_r[start + i] += b;
                }
                el += (a * a) as f64;
                er += (b * b) as f64;
            }
            next_keys[key_of_return(r)] = ((el + er) / (2.0 * n.max(1) as f64)).sqrt() as f32;
        }

        // The output stage: master, trim, limiter — the worklet's outputSample.
        let m = master * OUTPUT_TRIM;
        for i in 0..n {
            out_l[start + i] = soft_limit(out_l[start + i] * m);
            out_r[start + i] = soft_limit(out_r[start + i] * m);
        }
        // The master as a key: what the song actually outputs, limiter and all.
        next_keys[KEY_MASTER] = block_level(&out_l[start..start + n], &out_r[start..start + n]);
        self.keys = next_keys;
        // Step the one transport phase after the voices have rendered. The
        // preroll only exists to settle envelopes, so it does not move the ramp:
        // a note at frame zero starts on the top of the cycle.
        if self.playing {
            let first = at_frame.max(0);
            let last = (at_frame + n as i64).max(0);
            if last > first {
                let inc = drive_step(self.tempo_bpm, self.sr);
                self.transport_drive = (self.transport_drive + inc * (last - first) as f32).fract();
            }
        }
    }

    pub fn publish(&self, shared: &crate::Shared) {
        shared.frame.store(self.frame, Ordering::Relaxed);
        shared.playing.store(self.playing, Ordering::Relaxed);
        // What the status line reports as loaded: the instances the engine
        // actually holds, so a plugin that failed to load shows as absent.
        let loaded: u32 = self
            .insts
            .iter()
            .map(|i| {
                u32::from(i.plugin.is_some())
                    + i.inserts.iter().filter(|slot| slot.is_some()).count() as u32
            })
            .sum();
        shared.plugins_loaded.store(loaded, Ordering::Relaxed);
        for i in 0..MAX_INST {
            shared.peaks[i].store(self.peaks[i].to_bits(), Ordering::Relaxed);
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    /// CLAP has no setter outside `process`, and the transport is usually
    /// parked while a matrix or parameter sheet is being edited. A write must
    /// wake one block even when no note is sounding.
    #[test]
    fn a_parked_engine_applies_a_clap_parameter_write() {
        let Ok(id) = std::env::var("CLAP_LIVE_ID") else {
            return;
        };
        let plugin = crate::clap::ClapInstance::load(&id, 48_000.0, 512)
            .expect("the live CLAP plugin loaded");
        let target = plugin
            .parameters()
            .into_iter()
            .find(|p| p.writable)
            .expect("a writable plugin parameter");
        let before = target.value;
        let want = target.min + (target.max - target.min) * 0.25;
        let mut eng = Engine::new(48_000.0, 256);
        eng.insts[0].plugin = Some(Plugin::Clap(Box::new(plugin)));
        let slot = eng.insts[0].plugin.as_mut().expect("plugin attached");
        slot.set_parameter(target.id, want)
            .expect("the parameter write was accepted");
        assert!(
            eng.insts[0].has_pending_parameters(),
            "a parked engine did not see the pending write"
        );
        let mut l = [0.0f32; 256];
        let mut r = [0.0f32; 256];
        assert!(!eng.playing, "the engine is parked for this test");
        eng.render(&mut l, &mut r);
        let after = eng.insts[0]
            .plugin
            .as_ref()
            .expect("plugin still attached")
            .parameters()
            .into_iter()
            .find(|p| p.id == target.id)
            .expect("the parameter is still listed")
            .value;
        assert!(
            (after - before).abs() > 1e-6 || (want - before).abs() <= 1e-6,
            "the parked block did not reach the plugin: {before} -> {after}"
        );
        assert!(
            (after - want).abs() <= (target.max - target.min).abs() * 0.01 + 1e-6,
            "the plugin saw {after}, not {want}"
        );
    }

    #[test]
    fn the_drive_ramp_advances_with_the_transport_even_with_no_voice() {
        // The line-horizon ramp is a transport clock, not something a sounding
        // voice drags along: an idle instrument must still arrive at the next
        // figure at the right phase when its first note comes in.
        let mut eng = Engine::new(48_000.0, 2400);
        eng.apply_cmd(Cmd::Tempo { bpm: 120.0 });
        eng.apply_cmd(Cmd::Start);
        assert_eq!(eng.transport_drive, 0.0);
        let mut l = vec![0.0f32; 2400];
        let mut r = vec![0.0f32; 2400];
        // The preroll settles envelopes but must not move the ramp: frame zero
        // is still the top of the cycle.
        eng.render(&mut l, &mut r);
        assert_eq!(eng.frame, 0);
        assert_eq!(eng.transport_drive, 0.0);
        // A quarter second at 120 BPM is half a cycle, even with no voice.
        for _ in 0..5 {
            eng.render(&mut l, &mut r);
        }
        assert!((eng.transport_drive - 0.5).abs() < 1e-4);
    }

    /// An effect in an insert has no synth of its own. A parked engine must
    /// still run its block for a parameter write, and a bypassed insert must
    /// drain the write rather than keep the engine awake forever.
    #[test]
    fn a_parked_engine_delivers_a_clap_insert_parameter() {
        let Ok(id) = std::env::var("CLAP_LIVE_FX_ID") else {
            return;
        };
        let effect = crate::clap::ClapInstance::load(&id, 48_000.0, 512)
            .expect("the live CLAP effect loaded");
        let target = effect
            .parameters()
            .into_iter()
            .find(|p| p.writable)
            .expect("a writable effect parameter");
        let before = target.value;
        let want = target.min + (target.max - target.min) * 0.75;
        let mut eng = Engine::new(48_000.0, 256);
        eng.insts[0].inserts[0] = Some(Plugin::Clap(Box::new(effect)));
        let slot = eng.insts[0].inserts[0].as_mut().expect("effect attached");
        slot.set_parameter(target.id, want)
            .expect("the effect accepted the parameter");
        assert!(
            eng.insts[0].has_pending_parameters(),
            "a parked engine did not see the insert write"
        );
        let mut l = [0.0f32; 256];
        let mut r = [0.0f32; 256];
        eng.render(&mut l, &mut r);
        let after = eng.insts[0].inserts[0]
            .as_ref()
            .expect("effect still attached")
            .parameters()
            .into_iter()
            .find(|p| p.id == target.id)
            .expect("the effect parameter is still listed")
            .value;
        assert!(
            (after - before).abs() > 1e-6 || (want - before).abs() <= 1e-6,
            "the parked block did not reach the effect: {before} -> {after}"
        );
        assert!(
            (after - want).abs() <= (target.max - target.min).abs() * 0.01 + 1e-6,
            "the effect saw {after}, not {want}"
        );

        // Bypass must skip audio but still drain a write, or the engine would
        // keep rendering a pending parameter that can never reach the plugin.
        eng.insts[0].insert_bypass[0] = true;
        let again = target.min + (target.max - target.min) * 0.4;
        let slot = eng.insts[0].inserts[0].as_mut().expect("effect attached");
        slot.set_parameter(target.id, again)
            .expect("the bypassed effect accepted the parameter");
        assert!(eng.insts[0].has_pending_parameters());
        eng.render(&mut l, &mut r);
        assert!(
            !eng.insts[0].has_pending_parameters(),
            "a bypassed insert left its parameter pending"
        );
    }

    fn rms_slice(x: &[f32]) -> f32 {
        if x.is_empty() {
            return 0.0;
        }
        (x.iter().map(|v| v * v).sum::<f32>() / x.len() as f32).sqrt()
    }

    #[test]
    fn modular_routes_replace_the_fixed_mixer_graph() {
        // One note on instrument 0, rendered under a chosen audio graph. The
        // tail RMS is compared between graphs, so the same envelope and
        // limiter are in play for every case.
        fn tail(edges: Option<Vec<AudioRoute>>) -> f32 {
            let mut eng = Engine::new(48_000.0, 256);
            eng.apply_cmd(Cmd::Master(1.0));
            eng.apply_cmd(Cmd::Mix { inst: 0, gain: 1.0, pan: 0.5 });
            eng.apply_cmd(Cmd::Mix { inst: 1, gain: 1.0, pan: 0.5 });
            if let Some(edges) = edges {
                eng.apply_cmd(Cmd::Routes { on: true, edges });
            }
            eng.apply_cmd(Cmd::Start);
            eng.push_ev(Ev {
                at: 0,
                kind: EvKind::NoteOn {
                    inst: 0,
                    trk: 0,
                    hz: 220.0,
                    vel: 1.0,
                    gate: 0,
                    filt: None,
                    src: false,
                    sample: None,
                    cut: None,
                    tune: None,
glide: 0.0,
                mono: false,
                },
            });
            let mut l = vec![0.0f32; 256];
            let mut r = vec![0.0f32; 256];
            let mut out = Vec::new();
            for block in 0..48 {
                l.fill(0.0);
                r.fill(0.0);
                eng.render(&mut l, &mut r);
                if block >= 30 {
                    out.extend_from_slice(&l);
                }
            }
            rms_slice(&out)
        }
        let master = MAX_INST + MAX_RETURN;
        let base = tail(None);
        assert!(base > 0.001, "dry note is silent: {base}");
        let empty = tail(Some(Vec::new()));
        assert!(
            empty < base * 0.05,
            "an empty route graph still made sound: {empty} vs {base}"
        );
        let half = tail(Some(vec![AudioRoute {
            from: 0,
            to: master,
            gain: 0.5,
        }]));
        assert!(
            half > base * 0.4 && half < base * 0.6,
            "edge gain 0.5 gave {half} against {base}"
        );
        // Instrument 0 into instrument 1, then instrument 1 into the master:
        // the chain carries the same signal at unity.
        let chained = tail(Some(vec![
            AudioRoute { from: 0, to: 1, gain: 1.0 },
            AudioRoute { from: 1, to: master, gain: 1.0 },
        ]));
        assert!(
            (chained - base).abs() < base * 0.05,
            "instrument chain changed the level: {chained} vs {base}"
        );
        // Through return bus 0 instead of straight to the master.
        let via_return = tail(Some(vec![
            AudioRoute { from: 0, to: MAX_INST, gain: 1.0 },
            AudioRoute { from: MAX_INST, to: master, gain: 1.0 },
        ]));
        assert!(via_return > 0.001, "return route is silent: {via_return}");
    }

    #[test]
    fn a_sidechain_ducks_one_channel_from_another_channels_key() {
        // The whole point of the device: channel 1 ducks itself when channel 0
        // plays, and comes back when it stops. The key is channel 0's own
        // output, read from the block before.
        let sr = 48_000.0;
        let mut eng = Engine::new(sr, 256);
        let duck = crate::synth::DuckSpec {
            key: key_of_inst(0) as i32,
            threshold: 0.02,
            depth: 1.0,
            attack: 0.002,
            release: 0.03,
        };
        let chain = FilterChain {
            duck: Some(duck),
            ..Default::default()
        };
        eng.apply_cmd(Cmd::Start);
        eng.push_ev(Ev {
            at: 0,
            kind: EvKind::NoteOn {
                inst: 1,
                trk: 1,
                hz: 220.0,
                gate: 0,
                vel: 0.9,
                filt: Some(chain),
                src: false,
                sample: None,
                cut: None,
                tune: None,
glide: 0.0,
            mono: false,
            },
        });
        // Level of what the song outputs over a stretch of blocks.
        let level = |eng: &mut Engine, blocks: usize| -> f32 {
            let mut l = vec![0.0f32; 256];
            let mut r = vec![0.0f32; 256];
            let mut acc = 0.0f64;
            for _ in 0..blocks {
                eng.render(&mut l, &mut r);
                for i in 0..256 {
                    acc += (l[i] * l[i] + r[i] * r[i]) as f64;
                }
            }
            (acc / (blocks * 512) as f64).sqrt() as f32
        };
        let alone = level(&mut eng, 20);
        assert!(alone > 0.01, "the pad is not sounding: {alone:.4}");

        // Channel 0 opens the key. Its own audio is turned down to nothing so
        // what is measured is the pad alone: a key is read before its channel's
        // gain, so it still reads at full strength.
        eng.apply_cmd(Cmd::Mix {
            inst: 0,
            gain: 0.002,
            pan: 0.5,
        });
        eng.push_ev(Ev {
            at: eng.frame + 256,
            kind: EvKind::NoteOn {
                inst: 0,
                trk: 0,
                hz: 110.0,
                gate: 0,
                vel: 1.0,
                filt: None,
                src: false,
                sample: None,
                cut: None,
                tune: None,
glide: 0.0,
            mono: false,
            },
        });
        let keyed = level(&mut eng, 30);
        // The key really reached the table: without this the duck below could be
        // passing only because nothing ever asked it to close.
        assert!(
            eng.keys[key_of_inst(0)] > 0.01,
            "channel 0 keyed nothing: {}",
            eng.keys[key_of_inst(0)]
        );
        assert!(
            keyed < alone * 0.5,
            "key did not duck: {alone:.4} alone, {keyed:.4} keyed"
        );
    }

    #[test]
    fn the_limiter_is_exactly_unity_below_the_knee() {
        assert_eq!(soft_limit(0.0), 0.0);
        assert_eq!(soft_limit(0.5), 0.5);
        assert_eq!(soft_limit(-0.8), -0.8);
    }

    #[test]
    fn the_limiter_approaches_but_never_reaches_full_scale() {
        for &x in &[0.81f32, 1.0, 1.5, 4.0, 20.0, 1e6] {
            let up = soft_limit(x);
            let down = soft_limit(-x);
            assert!(up > LIMIT_KNEE && up <= LIMIT_CEILING, "x {x} → {up}");
            assert!(
                down >= -LIMIT_CEILING && down < -LIMIT_KNEE,
                "x {x} → {down}"
            );
        }
        assert_eq!(soft_limit(f32::INFINITY), LIMIT_CEILING);
        assert_eq!(soft_limit(f32::NEG_INFINITY), -LIMIT_CEILING);
    }

    #[test]
    fn the_limiter_has_no_step_at_the_knee_and_never_turns_back() {
        let below = soft_limit(LIMIT_KNEE - 1e-4);
        let above = soft_limit(LIMIT_KNEE + 1e-4);
        assert!((above - below).abs() < 1e-3, "{below} → {above}");
        let mut prev = -2.0;
        let mut x = -4.0f32;
        while x <= 4.0 {
            let y = soft_limit(x);
            assert!(y >= prev, "fell at {x}: {prev} → {y}");
            prev = y;
            x += 0.01;
        }
    }

    #[test]
    fn a_chain_edit_reaches_a_plugin_slot_before_anything_is_loaded() {
        // A knob move on a plugin instrument has to arm the filter that runs over
        // the plugin's own audio: it is set up when the message arrives, not per
        // sample and not only once a plugin happens to be loaded.
        let mut slot = InstSlot::new(48_000.0, 256);
        let chain = FilterChain {
            stages: vec![crate::synth::FilterStage {
                kind: 0,
                cutoff: 300.0,
                res: 0.1,
                gain: 1.0,
                mix: 1.0,
                ..Default::default()
            }],
            ..Default::default()
        };
        slot.set_chain(Some(chain.clone()), None, None);
        assert!(slot.chain_spec.is_some(), "the slot forgot the chain");
        assert!(
            !slot.plugin_chain.is_empty(),
            "the plugin path was not armed"
        );

        // The exact loop the plugin mix runs: prepare once per block, then one
        // stereo frame at a time.
        let n = 4096;
        let sig: Vec<f32> = (0..n)
            .map(|i| 0.5 * (std::f32::consts::TAU * 4000.0 * i as f32 / 48_000.0).sin())
            .collect();
        let mut l = sig.clone();
        let mut r = sig.clone();
        slot.plugin_chain.prepare(n, 440.0);
        for i in 0..n {
            let (a, b) = slot.plugin_chain.process(l[i], r[i]);
            l[i] = a;
            r[i] = b;
        }
        let dry = rms_slice(&sig);
        let wet = rms_slice(&l);
        assert!(dry > 0.1, "test signal too quiet: {dry:.3}");
        assert!(
            wet < dry * 0.5,
            "plugin audio filtered {wet:.4} vs dry {dry:.4}"
        );
    }

    #[test]
    fn a_note_sets_the_pitch_the_plugin_chain_keytracks() {
        // The pitch the slot is playing is what the chain over a plugin's audio
        // keytracks, so the same 4 kHz signal is cut on a low note and passed on
        // a high one. A chain still pinned to A440 would measure the same at both.
        let mut slot = InstSlot::new(48_000.0, 256);
        slot.set_chain(
            Some(FilterChain {
                stages: vec![crate::synth::FilterStage {
                    kind: 0,
                    cutoff: 800.0,
                    res: 0.1,
                    track: 1.0,
                    ..Default::default()
                }],
                ..Default::default()
            }),
            None,
            None,
        );
        let n = 4096;
        let sig: Vec<f32> = (0..n)
            .map(|i| 0.5 * (std::f32::consts::TAU * 4000.0 * i as f32 / 48_000.0).sin())
            .collect();

        // The exact loop the plugin mix runs, with the note the slot last took.
        let run = |slot: &mut InstSlot| {
            let mut l = sig.clone();
            let mut r = sig.clone();
            slot.plugin_chain.prepare(n, slot.note_hz);
            for i in 0..n {
                let (a, b) = slot.plugin_chain.process(l[i], r[i]);
                l[i] = a;
                r[i] = b;
            }
            rms_slice(&l[n / 2..])
        };
        let dry = rms_slice(&sig[n / 2..]);
        slot.note_on(110.0, 1.0, 0, 0, None, false, None, None, None, 0.0, false);
        let low = run(&mut slot);
        slot.plugin_chain.reset();
        slot.note_on(3_520.0, 1.0, 0, 0, None, false, None, None, None, 0.0, false);
        let high = run(&mut slot);
        eprintln!("plugin loop keytrack: 110 Hz {low:.4}, 3520 Hz {high:.4}, dry {dry:.4}");
        assert!(low < dry * 0.2, "low note left {low:.4} of {dry:.4}");
        assert!(high > dry * 0.75, "high note cut to {high:.4} of {dry:.4}");

        // The transport stop puts the pitch back where a chain with no note goes.
        slot.panic();
        assert_eq!(slot.note_hz, 440.0);
    }

    #[test]
    fn nearest_note_is_exact_on_the_equal_tempered_grid() {
        assert_eq!(nearest_note(440.0), (69, 0.0));
        let (note, cents) = nearest_note(261.625_58);
        assert_eq!(note, 60);
        assert!(cents.abs() < 0.01, "C4 residual {cents}");
    }

    #[test]
    fn a_microtonal_pitch_keeps_its_residual_inside_the_bend_range() {
        // One 31-EDO step (38.71 cents) above A4.
        let hz = 440.0 * 2f32.powf(38.71 / 1200.0);
        let (note, cents) = nearest_note(hz);
        assert_eq!(note, 69);
        assert!((cents - 38.71).abs() < 0.02, "residual {cents}");
        assert!(cents.abs() <= 50.0);

        // And one step below.
        let hz = 440.0 * 2f32.powf(-38.71 / 1200.0);
        let (note, cents) = nearest_note(hz);
        assert_eq!(note, 69);
        assert!((cents + 38.71).abs() < 0.02, "residual {cents}");
    }

    #[test]
    fn a_pan_event_moves_a_tracks_voices_left_and_right() {
        fn sides(pan: Option<f32>) -> (f32, f32) {
            let mut eng = Engine::new(48_000.0, 256);
            eng.apply_cmd(Cmd::Master(1.0));
            eng.apply_cmd(Cmd::Mix { inst: 0, gain: 1.0, pan: 0.5 });
            eng.apply_cmd(Cmd::Start);
            eng.push_ev(Ev {
                at: 0,
                kind: EvKind::NoteOn {
                    inst: 0,
                    trk: 0,
                    hz: 220.0,
                    vel: 1.0,
                    gate: 0,
                    filt: None,
                    src: false,
                    sample: None,
                    cut: None,
                    glide: 0.0,
                    mono: false,
                    tune: None,
                },
            });
            if let Some(p) = pan {
                eng.push_ev(Ev {
                    at: 0,
                    kind: EvKind::Pan { trk: 0, pan: p },
                });
            }
            let mut l = vec![0.0f32; 256];
            let mut r = vec![0.0f32; 256];
            let mut left = Vec::new();
            let mut right = Vec::new();
            for block in 0..40 {
                l.fill(0.0);
                r.fill(0.0);
                eng.render(&mut l, &mut r);
                if block >= 20 {
                    left.extend_from_slice(&l);
                    right.extend_from_slice(&r);
                }
            }
            (rms_slice(&left), rms_slice(&right))
        }
        let (centre_l, centre_r) = sides(None);
        assert!(centre_l > 0.001);
        assert!(
            (centre_l - centre_r).abs() < centre_l * 0.01,
            "centre should be balanced: {centre_l} vs {centre_r}"
        );
        let (left_l, left_r) = sides(Some(0.0));
        assert!(
            left_l > centre_l * 0.5 && left_r < left_l * 0.01,
            "hard left: {left_l} vs {left_r}, centre {centre_l}"
        );
        let (right_l, right_r) = sides(Some(1.0));
        assert!(
            right_r > centre_r * 0.5 && right_l < right_r * 0.01,
            "hard right: {right_l} vs {right_r}, centre {centre_r}"
        );
    }

    #[test]
    fn a_silent_or_zero_pitch_does_not_produce_nan() {
        assert_eq!(nearest_note(0.0), (0, 0.0));
        assert_eq!(nearest_note(f32::NAN), (0, 0.0));
    }

    #[test]
    fn notes_claim_member_channels_and_never_the_master() {
        let mut slot = InstSlot::new(48000.0, 256);
        for _ in 0..15 {
            let (chan, stolen) = slot.claim_chan();
            assert!(chan >= 1, "channel {chan} is the MPE master channel");
            assert!(stolen.is_none());
            slot.notes.push(ChanNote {
                chan,
                note: 60,
                cents: 0.0,
                trk: 0,
                gate: 0,
            });
        }
        assert_eq!(slot.notes.len(), 15);
        // All fifteen are busy: the oldest is released and its channel reused.
        let (chan, stolen) = slot.claim_chan();
        assert_eq!(chan, 1);
        assert_eq!(stolen.map(|n| n.chan), Some(1));
        assert_eq!(slot.notes.len(), 14);
    }

    #[test]
    fn vibrato_is_per_track() {
        let mut slot = InstSlot::new(48000.0, 256);
        slot.vib(0, 5.0, 20.0);
        slot.track_lfo[0] = 0.25; // sin(pi/2) = 1, so the offset is the depth
        assert!((slot.vib_offset(0) - 20.0).abs() < 0.001);
        assert_eq!(slot.vib_offset(1), 0.0);
    }

    #[test]
    fn pitch_and_volume_are_remembered_per_track() {
        let mut slot = InstSlot::new(48000.0, 256);
        slot.bend(0, 30.0);
        slot.bend(1, -12.0);
        slot.volume(0, 0.25);
        assert_eq!(slot.track_cents[0], 30.0);
        assert_eq!(slot.track_cents[1], -12.0);
        assert_eq!(slot.track_vol[0], 0.25);
        assert!((slot.track_vol[1] - 0.8).abs() < 1e-6);
        slot.panic();
        assert_eq!(slot.track_cents[0], 0.0);
        assert_eq!(slot.track_vib[0], (0.0, 0.0));
    }

    #[test]
    fn a_send_comes_back_through_its_return_and_follows_a_vca() {
        // One note on track 1, sent to return 0: the return is a parallel copy of
        // the track, so the mix grows by it, and a VCA at zero takes both down.
        let run = |send: f32, vca: f32| -> f32 {
            let mut eng = Engine::new(48_000.0, 256);
            eng.apply_cmd(Cmd::Start);
            eng.apply_cmd(Cmd::Return {
                r: 0,
                gain: 1.0,
                pan: 0.5,
                filt: None,
            });
            eng.apply_cmd(Cmd::Vca { tr: 1, vca: 0 });
            eng.apply_cmd(Cmd::VcaGain { vca: 0, gain: vca });
            eng.apply_cmd(Cmd::Send {
                tr: 1,
                ret: 0,
                level: send,
            });
            eng.push_ev(Ev {
                at: 0,
                kind: EvKind::NoteOn {
                    inst: 0,
                    trk: 1,
                    hz: 220.0,
                    gate: 0,
                    vel: 1.0,
                    filt: None,
                    src: false,
                    sample: None,
                    cut: None,
                    tune: None,
glide: 0.0,
                mono: false,
                },
            });
            let mut l = [0.0f32; 256];
            let mut r = [0.0f32; 256];
            let mut peak = 0.0f32;
            for _ in 0..20 {
                eng.render(&mut l, &mut r);
                peak = peak.max(rms_slice(&l));
            }
            peak
        };
        let dry = run(0.0, 1.0);
        let wet = run(1.0, 1.0);
        let vca_down = run(1.0, 0.0);
        eprintln!("send: dry {dry:.4}, through return {wet:.4}, vca down {vca_down:.4}");
        assert!(dry > 0.01, "the note was silent: {dry}");
        assert!(
            wet > dry * 1.6,
            "the send added nothing: {wet:.4} vs {dry:.4}"
        );
        assert!(
            vca_down < 1e-6,
            "the VCA did not silence the mix: {vca_down}"
        );
    }

    #[test]
    fn a_track_fader_reaches_the_mixer_and_is_heard_on_the_held_note() {
        // The fader is applied where the track's voices are summed, so it must
        // be heard on a note that is already sounding, not on the next one.
        let mut eng = Engine::new(48_000.0, 256);
        eng.apply_cmd(Cmd::Start);
        let note = |inst| Ev {
            at: 0,
            kind: EvKind::NoteOn {
                inst,
                trk: 1,
                hz: 220.0,
                gate: 0,
                vel: 1.0,
                filt: None,
                src: false,
                sample: None,
                cut: None,
                tune: None,
glide: 0.0,
            mono: false,
            },
        };
        eng.push_ev(note(0));
        eng.push_ev(note(1));
        let mut l = [0.0f32; 256];
        let mut r = [0.0f32; 256];
        let mut heard = 0.0f32;
        for _ in 0..20 {
            eng.render(&mut l, &mut r);
            heard = heard.max(rms_slice(&l));
        }
        assert!(heard > 0.01, "the note was silent: {heard}");
        // Two instruments hold a note of track 1, and the one command has to
        // reach both of them, because either may be the one sounding.
        eng.apply_cmd(Cmd::TrackMix { tr: 1, gain: 0.0 });
        let mut quiet = 0.0f32;
        for _ in 0..20 {
            eng.render(&mut l, &mut r);
            quiet = quiet.max(rms_slice(&l));
        }
        eprintln!("track fader: held note {heard:.4}, faded {quiet:.6}");
        assert!(quiet < 1e-6, "the faded track still sounded at {quiet}");
    }

    /// Where `src/backend.ts` puts a controller or the wheel: the first track
    /// above the song's sixteen, one per voice.
    const AUDITION_TRACK: usize = 16;
    const AUDITION_VOICES: usize = 4;

    #[test]
    fn an_old_explicit_gate_off_cannot_cut_the_attack_that_replaced_it() {
        let mut eng = Engine::new(48_000.0, 256);
        eng.apply_cmd(Cmd::Start);
        let note = |gate| Ev {
            at: 0,
            kind: EvKind::NoteOn {
                inst: 0,
                trk: 1,
                hz: 220.0,
                gate,
                vel: 1.0,
                filt: None,
                src: false,
                sample: None,
                cut: None,
                tune: None,
glide: 0.0,
            mono: false,
            },
        };
        eng.push_ev(note(1));
        eng.push_ev(note(2));
        // The off for the first attack arrives ahead of the second attack's
        // own gate. It must not release the track.
        eng.push_ev(Ev {
            at: 256,
            kind: EvKind::NoteOff {
                inst: 0,
                trk: 1,
                gate: 1,
            },
        });
        let mut l = [0.0f32; 256];
        let mut r = [0.0f32; 256];
        let mut heard = 0.0f32;
        for _ in 0..20 {
            eng.render(&mut l, &mut r);
            heard = heard.max(rms_slice(&l));
        }
        assert!(
            heard > 0.01,
            "the stale off released the new attack: {heard}"
        );
        assert_eq!(
            eng.gates[1], 2,
            "the current gate was replaced by an old one"
        );
        eng.push_ev(Ev {
            at: eng.frame + 16,
            kind: EvKind::NoteOff {
                inst: 0,
                trk: 1,
                gate: 2,
            },
        });
        for _ in 0..40 {
            eng.render(&mut l, &mut r);
        }
        assert!(
            rms_slice(&l) < 1e-4,
            "the matching off did not release the note"
        );
    }

    /// A note held across a scheduler's worth of blocks, for the lane tests.
    fn held_note() -> Ev {
        Ev {
            at: 0,
            kind: EvKind::NoteOn {
                inst: 0,
                trk: 1,
                hz: 220.0,
                gate: 0,
                vel: 1.0,
                filt: None,
                src: false,
                sample: None,
                cut: None,
                tune: None,
glide: 0.0,
            mono: false,
            },
        }
    }

    #[test]
    fn a_fader_lane_moves_its_fader_on_the_frame_it_names() {
        // The sequencer queues a row's fader work ahead of time. If the engine
        // took it the moment it arrived, the whole curve would run early; the
        // note is therefore measured either side of the frame the lane names.
        let block = 256i64;
        let mut eng = Engine::new(48_000.0, 256);
        eng.apply_cmd(Cmd::Start);
        // Playback begins at a negative preroll, so the lane's frame is counted
        // from where the clock actually sits rather than from zero.
        let down_at = eng.frame + 30_000;
        eng.push_ev(held_note());
        eng.push_ev(Ev {
            at: down_at,
            kind: EvKind::TrackGain { tr: 1, gain: 0.0 },
        });
        let mut l = [0.0f32; 256];
        let mut r = [0.0f32; 256];
        let mut before = 0.0f32;
        let mut after = 0.0f32;
        loop {
            let frame = eng.frame;
            eng.render(&mut l, &mut r);
            if frame + block <= down_at {
                before = before.max(rms_slice(&l));
            } else if frame >= down_at {
                after = after.max(rms_slice(&l));
            }
            if frame >= down_at + 4 * block {
                break;
            }
        }
        eprintln!("laned fader: before {before:.4}, after {after:.6} (moved at {down_at})");
        assert!(before > 0.01, "the note never sounded: {before}");
        assert!(after < 1e-6, "the fader missed its frame: {after}");
    }

    #[test]
    fn a_send_lane_opens_its_bus_on_its_own_frame() {
        let block = 256i64;
        let mut eng = Engine::new(48_000.0, 256);
        eng.apply_cmd(Cmd::Start);
        let open_at = eng.frame + 30_000;
        eng.apply_cmd(Cmd::Return {
            r: 0,
            gain: 1.0,
            pan: 0.5,
            filt: None,
        });
        eng.apply_cmd(Cmd::Send {
            tr: 1,
            ret: 0,
            level: 0.0,
        });
        eng.push_ev(held_note());
        eng.push_ev(Ev {
            at: open_at,
            kind: EvKind::Send {
                tr: 1,
                ret: 0,
                level: 1.0,
            },
        });
        let mut l = [0.0f32; 256];
        let mut r = [0.0f32; 256];
        let mut before = 0.0f32;
        let mut after = 0.0f32;
        loop {
            let frame = eng.frame;
            eng.render(&mut l, &mut r);
            if frame + block <= open_at {
                before = before.max(rms_slice(&l));
            } else if frame >= open_at {
                after = after.max(rms_slice(&l));
            }
            if frame >= open_at + 4 * block {
                break;
            }
        }
        eprintln!("laned send: dry {before:.4}, with the bus {after:.4} (opened at {open_at})");
        assert!(before > 0.01, "the note never sounded: {before}");
        // A centred return adds roughly half the dry level back, so a quarter is
        // the safe margin for "the lane opened it, on its own frame".
        assert!(
            after > before * 1.25,
            "the send lane never opened its bus: {after:.4} vs {before:.4}"
        );
    }

    /// A lane row queued while a track is gated, then the gate lifted and a note
    /// played. The track's fader is 0.2 throughout; the lane asks for 1.0. With
    /// `reread`, the row after the gate lifts also lands, as the next row would.
    fn lane_over_a_mute(lane: Option<f32>, muted: bool, reread: bool) -> f32 {
        let block = 256i64;
        let mut eng = Engine::new(48_000.0, 256);
        eng.apply_cmd(Cmd::Start);
        eng.apply_cmd(Cmd::TrackMix { tr: 1, gain: 0.2 });
        if muted {
            eng.apply_cmd(Cmd::TrackAudible { tr: 1, on: false });
        }
        let down_at = eng.frame + 8_000;
        if let Some(gain) = lane {
            eng.push_ev(Ev {
                at: down_at,
                kind: EvKind::TrackGain { tr: 1, gain },
            });
        }
        let mut l = [0.0f32; 256];
        let mut r = [0.0f32; 256];
        // Let the queued row land in the engine while the gate is where it was.
        while eng.frame < down_at + block {
            eng.render(&mut l, &mut r);
        }
        // The solo button, a quarter second after the row was queued.
        eng.apply_cmd(Cmd::TrackAudible { tr: 1, on: true });
        if reread {
            if let Some(gain) = lane {
                eng.push_ev(Ev {
                    at: eng.frame,
                    kind: EvKind::TrackGain { tr: 1, gain },
                });
            }
        }
        // One block of silence before the note, so the row above is never
        // measured as part of it.
        eng.push_ev(Ev {
            at: eng.frame + block,
            kind: EvKind::NoteOn {
                inst: 0,
                trk: 1,
                hz: 220.0,
                gate: 0,
                vel: 1.0,
                filt: None,
                src: false,
                sample: None,
                cut: None,
                tune: None,
glide: 0.0,
            mono: false,
            },
        });
        eng.render(&mut l, &mut r);
        let mut peak = 0.0f32;
        for _ in 0..8 {
            eng.render(&mut l, &mut r);
            peak = peak.max(rms_slice(&l));
        }
        peak
    }

    #[test]
    fn a_fader_lane_cannot_write_over_the_mute_gate() {
        // The sequencer bakes a lane's value into a timed event and queues it a
        // quarter second ahead of the row. A solo clicked in that lead must not
        // be undone by the row already in flight, and the row after it must be
        // allowed through once the solo is gone.
        let quiet = lane_over_a_mute(None, true, false);
        let gated = lane_over_a_mute(Some(1.0), true, false);
        let restored = lane_over_a_mute(Some(1.0), true, true);
        let loud = lane_over_a_mute(Some(1.0), false, false);
        eprintln!(
            "mute gate: fader 0.2 alone {quiet:.4}, lane 1.0 queued while muted {gated:.4}, \
             its next row after the solo cleared {restored:.4}, the same lane on an open \
             track {loud:.4}"
        );
        assert!(quiet > 0.005, "the note never sounded: {quiet:.6}");
        assert!(
            loud > quiet * 2.0,
            "the lane never reached the fader at all: {loud:.4} vs {quiet:.4}"
        );
        assert!(
            gated < 1e-6,
            "a muted track's fader was restored by its lane: {gated:.4}"
        );
        assert!(
            (restored - loud).abs() < loud * 0.02,
            "the lane did not come back once the gate lifted: {restored:.4} vs {loud:.4}"
        );
    }

    #[test]
    fn an_audition_sounds_with_the_transport_stopped() {
        // The wheel and the keyboard play while the song is parked. The engine
        // used to hand back silence unless the transport ran, so nothing outside
        // playback could be heard, and the queued notes never left the pump.
        let mut eng = Engine::new(48_000.0, 256);
        eng.push_ev(held_note());
        let mut l = [0.0f32; 256];
        let mut r = [0.0f32; 256];
        let mut peak = 0.0f32;
        for _ in 0..8 {
            eng.render(&mut l, &mut r);
            peak = peak.max(rms_slice(&l));
        }
        eprintln!("audition while stopped: {peak:.4}, clock at {}", eng.frame);
        assert!(
            peak > 0.01,
            "the audition was silent with the transport parked"
        );
        assert_eq!(eng.frame, 0, "the song clock moved while it was stopped");
    }

    #[test]
    fn an_audition_does_not_run_through_a_song_tracks_fader() {
        // The audition tracks sit above the song's sixteen. Clamped onto the last
        // one, as they used to be, they ran through its fader: a quiet or muted
        // top track silenced the wheel and the controller along with it.
        let mut eng = Engine::new(48_000.0, 256);
        eng.apply_cmd(Cmd::TrackMix { tr: 15, gain: 0.0 });
        eng.push_ev(Ev {
            at: 0,
            kind: EvKind::NoteOn {
                inst: 0,
                trk: AUDITION_TRACK,
                hz: 220.0,
                gate: 0,
                vel: 1.0,
                filt: None,
                src: false,
                sample: None,
                cut: None,
                tune: None,
glide: 0.0,
            mono: false,
            },
        });
        let mut l = [0.0f32; 256];
        let mut r = [0.0f32; 256];
        let mut peak = 0.0f32;
        for _ in 0..8 {
            eng.render(&mut l, &mut r);
            peak = peak.max(rms_slice(&l));
        }
        eprintln!("audition over a zeroed track 15: {peak:.4}");
        assert!(
            AUDITION_TRACK + AUDITION_VOICES <= crate::synth::MAX_TRACK,
            "the audition tracks do not fit the mixer"
        );
        assert!(peak > 0.01, "a song track's fader reached the audition");
    }

    #[test]
    fn a_tuning_change_repitches_queued_notes_and_sample_ratios() {
        let old = Tuning::default();
        assert!((old.hz_of(57.0).unwrap() - 440.0).abs() < 0.01);
        let mut eng = Engine::new(48_000.0, 64);
        eng.apply_cmd(Cmd::Start);
        let old_hz = old.hz_of(24.0).unwrap();
        let sample = SampleSpec {
            id: "smp".into(),
            ratio: 2.0,
            win: SampleWindow::full(),
            gain: 1.0,
            ps: None,
            ps_tag: String::new(),
        };
        // A synth note, a sample note and a live note with no degree.
        eng.push_ev(Ev {
            at: 500,
            kind: EvKind::NoteOn {
                inst: 0,
                trk: 0,
                hz: old_hz,
                vel: 1.0,
                gate: 0,
                filt: None,
                src: false,
                sample: None,
                cut: None,
                tune: Some(NoteTune {
                    degree: 24.0,
                    sample_root: None,
                    sample_tune: 0.0,
                }),
glide: 0.0,
            mono: false,
            },
        });
        eng.push_ev(Ev {
            at: 600,
            kind: EvKind::NoteOn {
                inst: 0,
                trk: 1,
                hz: old_hz,
                vel: 1.0,
                gate: 0,
                filt: None,
                src: true,
                sample: Some(sample),
                cut: None,
                tune: Some(NoteTune {
                    degree: 24.0,
                    sample_root: Some(12.0),
                    sample_tune: 0.0,
                }),
glide: 0.0,
            mono: false,
            },
        });
        eng.push_ev(Ev {
            at: 700,
            kind: EvKind::NoteOn {
                inst: 0,
                trk: 2,
                hz: 123.0,
                vel: 1.0,
                gate: 0,
                filt: None,
                src: false,
                sample: None,
                cut: None,
                tune: None,
glide: 0.0,
            mono: false,
            },
        });

        let doubled = Tuning {
            divisions: 24.0,
            ..old.clone()
        };
        eng.apply_cmd(Cmd::Tuning(doubled.clone()));
        let want = doubled.hz_of(24.0).unwrap();
        assert!((want - 32.703).abs() < 0.01, "24-EDO degree 24 = {want}");
        let hz: Vec<f32> = eng
            .pending
            .iter()
            .filter_map(|ev| match &ev.kind {
                EvKind::NoteOn { hz, .. } => Some(*hz),
                _ => None,
            })
            .collect();
        assert_eq!(hz.len(), 3);
        assert!((hz[0] - want).abs() < 1e-4, "synth note stayed at {}", hz[0]);
        assert!((hz[1] - want).abs() < 1e-4, "sample note stayed at {}", hz[1]);
        assert_eq!(hz[2], 123.0, "a live note without a degree moved");
        match &eng.pending[1].kind {
            EvKind::NoteOn { sample, .. } => {
                let ratio = sample.as_ref().unwrap().ratio;
                let expect = doubled.sample_ratio(24.0, 12.0, 0.0).unwrap();
                assert!(
                    (ratio - expect).abs() < 1e-4,
                    "sample ratio {ratio} was not rebuilt to {expect}"
                );
                assert!((ratio - std::f32::consts::SQRT_2).abs() < 1e-4);
            }
            _ => panic!("the sample note left the queue"),
        }

        // Root and period changes follow the same formula; the sample ratio does
        // not move for a pure root change, because the zone root rises with it.
        let moved = Tuning {
            root_hz: old.root_hz * 2.0,
            period_cents: 1902.0,
            divisions: 13.0,
            steps: None,
        };
        eng.apply_cmd(Cmd::Tuning(moved.clone()));
        match &eng.pending[0].kind {
            EvKind::NoteOn { hz, .. } => {
                assert!((*hz - moved.hz_of(24.0).unwrap()).abs() < 1e-4)
            }
            _ => panic!("the synth note left the queue"),
        }
        match &eng.pending[1].kind {
            EvKind::NoteOn { sample, .. } => {
                let ratio = sample.as_ref().unwrap().ratio;
                let expect = moved.sample_ratio(24.0, 12.0, 0.0).unwrap();
                assert!((ratio - expect).abs() < 1e-4);
            }
            _ => panic!("the sample note left the queue"),
        }

        // Scala steps interpolate between neighbouring entries.
        let steps = Tuning {
            root_hz: 200.0,
            period_cents: 1200.0,
            divisions: 3.0,
            steps: Some(vec![0.0, 700.0, 1100.0]),
        };
        assert!((steps.hz_of(1.0).unwrap() - 200.0 * 2f32.powf(700.0 / 1200.0)).abs() < 0.01);
        assert!(steps.hz_of(f64::NAN).is_none());
        let bad = Tuning {
            divisions: 0.0,
            ..steps
        };
        assert!(bad.hz_of(1.0).is_none());
    }
}
