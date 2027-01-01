//! Small built-in polyphonic synth used for instrument slots that have no plugin
//! assigned, so a song still plays before the user maps any AU.
//!
//! The oscillator is Mutable Instruments' Plaits (see `plaits.rs`), so an
//! instrument here is a real synth voice rather than the plain saw this used to
//! be; a sample instrument reads its zone from the song's bank instead. What it
//! shares with the browser engine is the instrument's insert chain — the
//! resonant stages and gate below — so the devices in the instrument dock are not
//! inert when the host is the backend, whether the sounds come from this synth or
//! from a hosted plugin.

use crate::paulstretch::{PsInput, PsVoice, PaulStretchSpec};
use crate::plaits::{InstModel, PlaitsNote};
use crate::vector::{drive_step, VectorModel, VectorNote};
use std::sync::Arc;

const VOICES: usize = 16;

/// The sequencer's tracks. The bound lives here because this is what sums the
/// voices of a track for the mixer, and `engine` re-exports it from here.
/// Tracks the mixer can index: the song's sixteen, then the four audition
/// voices above them (`AUDITION_TRACK` in `src/backend.ts`). Keeping the
/// auditions out of 0..16 is what stops a song track's fader, mute or solo from
/// reaching a controller or the chord wheel.
pub const MAX_TRACK: usize = 20;
/// First clip lane: tracker tracks are below this and carry sample commands.
pub const CLIP_TRACK: usize = 17;
/// The song's return buses: the summed sends of every track, each through one
/// filter and back into the mix.
pub const MAX_RETURN: usize = 4;
/// The song's VCA groups: a fader that scales the faders of the tracks in it.
pub const MAX_VCA: usize = 4;

/// One stage of the insert chain as it arrives from the UI, stage for stage with
/// the worklet's: which response, where it sits, how much it rings, and how far a
/// shared LFO sweeps it.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct FilterStage {
    /// 0 lowpass, 1 bandpass, 2 highpass, 3 notch, 4 peak, 5 comb+,
    /// 6 comb-, 7 ladder lowpass, 8 ladder highpass, as `FILTER_TYPES`
    /// orders them.
    pub kind: u8,
    pub cutoff: f32,
    pub res: f32,
    /// Sweep depth in octaves at 1.0, its rate in Hz, its phase offset 0..1.
    pub lfo: f32,
    pub rate: f32,
    pub phase: f32,
    /// Level trim after the stage, so three narrow bands do not vanish.
    pub gain: f32,
    /// Drive into the stage's own soft clip, 0..1.
    pub drive: f32,
    /// How wet the stage is against its own input, 0..1 (1 is the whole filter).
    pub mix: f32,
    /// The sweep's shape, as `LFO_WAVES` orders them.
    pub wave: u8,
    /// A bypassed stage keeps its gate, drive and level but not its filter.
    pub bypass: bool,
    /// Keytrack 0..2: how far the corner follows the note, 440 Hz being 1:1.
    pub track: f32,
    /// The corner's own filter envelope, or `None` for a static corner.
    pub env: Option<StageEnv>,
    /// The band's own gate and amp envelope, or `None` for a plain stage.
    pub gate: Option<StageGate>,
    /// Parallel group: consecutive stages with the same non-zero group are the
    /// three channels of one kijambiya and run side by side. Zero is serial.
    pub group: u8,
    /// Channel position in the group, -1 left to 1 right.
    pub pan: f32,
    /// Channel phaser amount, its rate in Hz and feedback 0..1.
    pub phaser: f32,
    pub phaser_rate: f32,
    pub phaser_fb: f32,
    /// How much of this channel feeds the device's global delay.
    pub send: f32,
    /// The bank's output stage, carried on its first channel so the dry path,
    /// master and delay are applied where the device sits in the chain.
    pub bank_lead: bool,
    pub out_dry: f32,
    pub out_dry_pan: f32,
    pub out_dry_duck: f32,
    pub out_master: f32,
    pub out_delay_time: f32,
    pub out_delay_feedback: f32,
    pub out_delay_pan: f32,
}

/// A per-note filter envelope on one stage's corner: attack, decay, sustain and
/// how far it moves the corner. The note's own release fades the sound, so this
/// holds at sustain until the next note.
#[derive(Clone, Copy, Debug, PartialEq, Default)]
pub struct StageEnv {
    pub a: f32,
    pub d: f32,
    pub s: f32,
    /// Release in seconds when the stage's gate closes; 0 holds at sustain.
    pub r: f32,
    /// Sweep in octaves at 1.0, either way.
    pub amt: f32,
}

impl Default for StageGate {
    fn default() -> Self {
        Self {
            steps: 0,
            depth: 0.0,
            rate: 0.0,
            swing: 0.0,
            shift: 0,
            // Sixteen, not zero: an absent length is the whole bar, which is
            // what every pattern saved before bands had a length means.
            len: 16,
            a: 0.0,
            d: 0.0,
            r: 0.0,
        }
    }
}

/// One band's gate and amp envelope, with the clock it shares with the others:
/// Alligator's three gates follow the device's rate, shuffle and shift, but each
/// has its own pattern, depth and envelope.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct StageGate {
    pub steps: u16,
    pub depth: f32,
    pub rate: f32,
    pub swing: f32,
    pub shift: i32,
    /// Steps in the pattern, 1..16: the gate loops over this many.
    pub len: u8,
    /// Attack, decay (0 holds at full) and release, in seconds.
    pub a: f32,
    pub d: f32,
    pub r: f32,
}

impl Default for FilterStage {
    fn default() -> Self {
        Self {
            kind: 0,
            cutoff: 1_000.0,
            res: 0.0,
            lfo: 0.0,
            rate: 0.0,
            phase: 0.0,
            gain: 1.0,
            drive: 0.0,
            mix: 1.0,
            wave: 0,
            bypass: false,
            track: 0.0,
            env: None,
            gate: None,
            group: 0,
            pan: 0.0,
            phaser: 0.0,
            phaser_rate: 0.5,
            phaser_fb: 0.0,
            send: 0.0,
            bank_lead: false,
            out_dry: 0.0,
            out_dry_pan: 0.0,
            out_dry_duck: 0.0,
            out_master: 1.0,
            out_delay_time: 0.0,
            out_delay_feedback: 0.0,
            out_delay_pan: 0.0,
        }
    }
}

/// The kijambiya's amplitude gate: sixteen steps, one per `1/rate` second.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct GateSpec {
    pub rate: f32,
    pub depth: f32,
    /// Bit `n` set means step `n` is open.
    pub steps: u16,
    /// How soft a step edge is: 0 cuts in 1.5 ms, 1 ramps over ~90 ms.
    pub smooth: f32,
    /// How far the odd steps sit late, as a fraction of a step, 0..0.6.
    pub swing: f32,
}

impl Default for GateSpec {
    fn default() -> Self {
        Self {
            rate: 0.0,
            depth: 0.0,
            steps: 0,
            smooth: 0.0,
            swing: 0.0,
        }
    }
}

/// How many keys a sidechain can follow: the instrument channels, then the
/// return buses, then the master. The table is the same width everywhere, so a
/// key index means one thing in the engine, in a voice and in a plugin's runner.
pub const KEY_COUNT: usize = 32;

/// A sidechain duck: the channel's level follows a key taken from somewhere else
/// in the tree — another channel's own output, a return bus, or the master.
///
/// It rides on the chain rather than on a stage because it ducks everything the
/// channel plays, not one filter's pass through one voice. A chain carries at
/// most one: the first enabled sidechain device is the one that counts, which is
/// also why its position in the chain does not change what it does.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct DuckSpec {
    /// Index into the key table: -1 for none, 0.. a channel, then a return bus,
    /// then the master (see `engine::key_of_return` and `KEY_MASTER`).
    pub key: i32,
    /// The level the key has to pass before the duck starts, linear 0..1.
    pub threshold: f32,
    /// How far a fully open key pulls the channel down, 0..1.
    pub depth: f32,
    /// Seconds to close, and seconds to open again.
    pub attack: f32,
    pub release: f32,
}

impl Default for DuckSpec {
    fn default() -> Self {
        Self {
            key: -1,
            // −18 dB: a kick or a snare opens it, a pad never does.
            threshold: 0.126,
            depth: 0.75,
            attack: 0.004,
            release: 0.12,
        }
    }
}

/// A duck's running state. One per voice on the internal synth and one per
/// channel on a plugin's bus; both read the same key table, so a duck sounds the
/// same whichever engine is playing the instrument.
///
/// The key level arrives once per block and the gain moves sample by sample, so
/// the sidechain's reaction floor is one audio block — the same for a channel
/// keyed by a later channel as for one keyed by an earlier one.
#[derive(Clone, Copy, Debug)]
pub struct Duck {
    spec: DuckSpec,
    gain: f32,
    target: f32,
    /// Per-sample coefficients toward the target, down for closing and up for
    /// opening, so an attack and a release keep their own times.
    down: f32,
    up: f32,
}

impl Duck {
    pub fn new(spec: DuckSpec, sr: f32) -> Self {
        let att = spec.attack.clamp(0.0002, 2.0);
        let rel = spec.release.clamp(0.002, 8.0);
        let sr = sr.max(1.0);
        Self {
            spec,
            gain: 1.0,
            target: 1.0,
            down: 1.0 - (-1.0 / (att * sr)).exp(),
            up: 1.0 - (-1.0 / (rel * sr)).exp(),
        }
    }

    /// The key this duck follows, as an index into the engine's key table.
    pub fn key_index(&self) -> usize {
        if self.spec.key < 0 {
            usize::MAX
        } else {
            self.spec.key as usize
        }
    }

    /// Move the gain toward the level a key of `level` asks for. Called once per
    /// block with the source's level for that block.
    pub fn set_key(&mut self, level: f32) {
        let t = self.spec.threshold.clamp(0.0005, 1.0);
        // A ducker's knee, in dB: anything up to the threshold is ignored, 6 dB
        // over it is the full depth, and the two dB in between are a soft start
        // so a key hovering at the threshold does not switch the whole channel.
        // A key reads as RMS, which is why the reference is dB rather than a
        // level the engine's 0.22 voice trim would never reach.
        let over = (level.max(1e-6) / t).ln() / std::f32::consts::LN_2;
        self.target = 1.0 - self.spec.depth.clamp(0.0, 1.0) * over.clamp(0.0, 1.0);
    }

    pub fn reset(&mut self) {
        self.gain = 1.0;
        self.target = 1.0;
    }

    /// The gain the duck is at, so a retune can keep it.
    pub fn lev(&self) -> f32 {
        self.gain
    }

    pub fn set_gain(&mut self, gain: f32) {
        self.gain = gain.clamp(0.0, 1.0);
    }

    /// The gain for this sample, stepped toward the block's target.
    pub fn next(&mut self) -> f32 {
        let coef = if self.target < self.gain {
            self.down
        } else {
            self.up
        };
        self.gain += (self.target - self.gain) * coef;
        self.gain.clamp(0.0, 1.0)
    }
}

/// Everything the insert chain contributes to a note, in order.
#[derive(Clone, Debug, PartialEq)]
pub struct FilterChain {
    pub stages: Vec<FilterStage>,
    pub gate: Option<GateSpec>,
    /// The chain's sidechain, when it has one that is switched on.
    pub duck: Option<DuckSpec>,
}

impl Default for FilterChain {
    fn default() -> Self {
        Self {
            stages: Vec::new(),
            gate: None,
            duck: None,
        }
    }
}

impl FilterChain {
    pub fn is_empty(&self) -> bool {
        self.stages.is_empty()
            && self.gate.is_none()
            && self.duck.is_none()
    }
}

/// One voice's filter stage: the worklet's state-variable topology, coefficients
/// remade each block (the sweep moves) and its state reset at note-on. The combs
/// keep a delay line of their own and the ladders four one-pole states; those
/// are carried across a knob move just like the state-variable filter's two.
#[derive(Clone, Default)]
pub struct Stage {
    b1: f32,
    b2: f32,
    b3: f32,
    /// Damping: 2 is flat, smaller rings more.
    k: f32,
    kind: u8,
    f1: f32,
    f2: f32,
    /// The corner actually reached this block, after keytrack, sweep and env.
    fc: f32,
    /// One-pole coefficient for a ladder stage: g and g/(1+g), TPT's form.
    g: f32,
    lg: f32,
    /// A comb's delay line. Empty for every other response.
    comb: Vec<f32>,
    comb_at: usize,
    /// A four-pole ladder's one-pole states and its last feedback output.
    ladder: [f32; 4],
    ladder_fb: f32,
    base: f32,
    res: f32,
    lfo: f32,
    rate: f32,
    phase: f32,
    gain: f32,
    drive: f32,
    mix: f32,
    wave: u8,
    bypass: bool,
    track: f32,
    /// Keytrack's factor for this note and the sweep's for this block.
    key: f32,
    sweep: f32,
    sr: f32,
    env: Option<StageEnv>,
    env_val: f32,
    env_state: u8,
    env_att: f32,
    env_dec: f32,
    env_rel: f32,
    env_ctr: u32,
    gate: Option<BandGate>,
    /// The bank this stage belongs to, and where it sits in it.
    group: u8,
    pan: f32,
    /// A four-stage all-pass phaser on the channel's output.
    phaser_amt: f32,
    phaser_rate: f32,
    phaser_fb: f32,
    phaser_phase: f32,
    phaser_z: [f32; 4],
    phaser_last: f32,
    send: f32,
    out_dry: f32,
    out_dry_pan: f32,
    out_dry_duck: f32,
    out_master: f32,
    /// 1 once the stage is fully in the path; a stage added to a sounding note
    /// fades in from 0 so the insert does not pop.
    fade: f32,
    fade_coef: f32,
}

/// One band's gate state and amp envelope, the worklet's `gate` object.
#[derive(Clone, Copy, Default)]
struct BandGate {
    steps: u16,
    depth: f32,
    rate: f32,
    swing: f32,
    shift: i32,
    len: usize,
    a: f32,
    d: f32,
    r: f32,
    pos: f32,
    step: usize,
    open: bool,
    level: f32,
    /// 0 rising or closed, 1 decayed in: the envelope's own little machine.
    state: u8,
    att_inc: f32,
    dec_inc: f32,
    rel_inc: f32,
}

impl BandGate {
    fn new(spec: StageGate, sr: f32) -> Self {
        let mut gate = BandGate {
            steps: spec.steps,
            depth: spec.depth.clamp(0.0, 1.0),
            rate: spec.rate.max(0.0),
            swing: spec.swing.clamp(0.0, 0.6),
            shift: spec.shift,
            len: spec.len.clamp(1, 16) as usize,
            a: spec.a.max(0.0),
            d: spec.d.max(0.0),
            r: spec.r.max(0.0),
            pos: 0.0,
            step: 0,
            open: spec.steps & 1 == 1,
            level: 0.0,
            state: 0,
            att_inc: 1.0,
            dec_inc: 0.0,
            rel_inc: 1.0,
        };
        gate.retune(sr, 0);
        gate
    }

    /// Whether the pattern's current step is open. The filter envelope uses
    /// this to release when the channel's gate closes.
    fn is_open(&self) -> bool {
        self.open
    }

    /// The amp envelope's current level, for the dry-duck tap.
    fn level(&self) -> f32 {
        self.level
    }

    /// Clock and increments for the next block, once a block like the sweep.
    fn retune(&mut self, sr: f32, frames: usize) {
        if self.rate > 0.0 {
            self.pos += self.rate * frames as f32 / sr;
            let mut s = self.pos.floor();
            if self.swing > 0.0 && (s as i64) & 1 == 1 && self.pos - s < self.swing {
                s -= 1.0;
            }
            // The pattern loops over its own length: three steps repeat inside a
            // bar of sixteen while the other bands stay on the beat.
            let step = ((s as i64 + self.shift as i64).rem_euclid(self.len as i64)) as usize;
            if step != self.step {
                self.step = step;
                self.open = (self.steps >> step) & 1 == 1;
            }
        }
        self.att_inc = if self.a > 0.001 {
            1.0 / (self.a * sr)
        } else {
            1.0
        };
        self.dec_inc = if self.d > 0.0 {
            1.0 / (self.d * sr)
        } else {
            0.0
        };
        self.rel_inc = if self.r > 0.001 {
            1.0 / (self.r * sr)
        } else {
            1.0
        };
    }

    /// The envelope's level for this sample, before the band's own audio runs.
    fn next(&mut self) -> f32 {
        let target = if self.open { 1.0 } else { 1.0 - self.depth };
        if self.open {
            if self.state != 1 {
                self.level = (self.level + self.att_inc).min(1.0);
                if self.level >= 1.0 {
                    self.state = 1;
                }
            } else if self.dec_inc > 0.0 {
                // Alligator's decay runs to zero while the gate is open: the step
                // is a pluck, unless Decay is at its hold position.
                self.level = (self.level - self.dec_inc).max(0.0);
            }
        } else {
            self.state = 0;
            self.level = (self.level - self.rel_inc).max(target);
        }
        self.level
    }
}

/// One sweep shape, -1..1, at phase `p` (0..1): the worklet's `lfoShape`.
fn lfo_shape(wave: u8, p: f32) -> f32 {
    match wave {
        1 => 1.0 - 4.0 * (p - 0.5).abs(),
        2 => 2.0 * p - 1.0,
        3 => 1.0 - 2.0 * p,
        4 => {
            if p < 0.5 {
                1.0
            } else {
                -1.0
            }
        }
        5 => {
            let i = (p * 8.0).floor();
            let h = ((i + 1.0) * 12.9898).sin() * 43758.5453;
            (h - h.floor()) * 2.0 - 1.0
        }
        // Three more movement shapes, in the order LFO_WAVES lists them: a
        // sixteen-step random hold, a staircase and a narrow pulse train.
        6 => {
            let i = (p * 16.0).floor();
            let h = ((i + 1.0) * 37.719).sin() * 17351.31;
            (h - h.floor()) * 2.0 - 1.0
        }
        7 => {
            let i = (p * 8.0).floor();
            (i / 7.0) * 2.0 - 1.0
        }
        8 => {
            if p < 0.12 {
                1.0
            } else {
                -1.0
            }
        }
        _ => (std::f32::consts::TAU * p).sin(),
    }
}

impl Stage {
    /// A stage from a spec, coefficients already set. Used by the insert chains
    /// and by a return bus's single filter.
    pub fn new(spec: FilterStage, sr: f32) -> Self {
        let kind = spec.kind.min(8);
        // 20 Hz is the lowest comb tooth: at 48 kHz that is 2400 samples, and
        // the buffer is sized for the sample rate the stage was built at.
        let comb = if kind == 5 || kind == 6 {
            vec![0.0; (sr / 20.0).ceil() as usize + 4]
        } else {
            Vec::new()
        };
        let mut stage = Stage {
            kind,
            comb,
            base: spec.cutoff.clamp(20.0, 20_000.0),
            res: spec.res.clamp(0.0, 0.97),
            lfo: spec.lfo.clamp(-1.0, 1.0),
            rate: spec.rate.max(0.0),
            phase: spec.phase.rem_euclid(1.0),
            gain: spec.gain.max(0.0),
            drive: spec.drive.clamp(0.0, 1.0),
            mix: spec.mix.clamp(0.0, 1.0),
            wave: spec.wave.min(8),
            bypass: spec.bypass,
            track: spec.track.clamp(0.0, 2.0),
            key: 1.0,
            sweep: 1.0,
            sr,
            env: spec.env,
            env_val: 0.0,
            env_state: 0,
            env_att: 1.0,
            env_dec: 1.0,
            env_rel: 1.0,
            env_ctr: 0,
            gate: spec.gate.map(|g| BandGate::new(g, sr)),
            group: spec.group,
            pan: spec.pan.clamp(-1.0, 1.0),
            phaser_amt: spec.phaser.clamp(0.0, 1.0),
            phaser_rate: spec.phaser_rate.clamp(0.0, 12.0),
            phaser_fb: spec.phaser_fb.clamp(0.0, 0.9),
            phaser_phase: spec.phase.rem_euclid(1.0),
            phaser_z: [0.0; 4],
            phaser_last: 0.0,
            send: spec.send.clamp(0.0, 1.0),
            out_dry: spec.out_dry.clamp(0.0, 1.0),
            out_dry_pan: spec.out_dry_pan.clamp(-1.0, 1.0),
            out_dry_duck: spec.out_dry_duck.clamp(0.0, 1.0),
            out_master: spec.out_master.clamp(0.0, 1.0),
            fade: 1.0,
            fade_coef: 1.0,
            ..Default::default()
        };
        stage.retune(sr, 0, 440.0);
        stage
    }

    /// Coefficients for the next block, with the sweep where it moves. `b1 == 0`
    /// means the stage is not there and passes its input through.
    fn retune(&mut self, sr: f32, frames: usize, hz: f32) {
        if self.rate > 0.0 && self.lfo != 0.0 {
            self.phase = (self.phase + self.rate * frames as f32 / sr).fract();
        }
        self.sweep = if self.lfo != 0.0 {
            (self.lfo * 2.0 * lfo_shape(self.wave, self.phase)).exp2()
        } else {
            1.0
        };
        if self.phaser_amt > 0.0 && self.phaser_rate > 0.0 {
            self.phaser_phase = (self.phaser_phase + self.phaser_rate * frames as f32 / sr).fract();
        }
        // Keytrack: the corner follows this note, 440 Hz being 1:1.
        self.key = if self.track != 0.0 {
            (hz.max(20.0) / 440.0).powf(self.track)
        } else {
            1.0
        };
        self.sr = sr;
        self.env_ctr = 0;
        if let Some(env) = self.env {
            self.env_att = if env.a > 0.001 {
                1.0 / (env.a * sr)
            } else {
                1.0
            };
            self.env_dec = if env.d > 0.001 {
                (1.0 - env.s.clamp(0.0, 1.0)) / (env.d * sr)
            } else {
                1.0
            };
            self.env_rel = if env.r > 0.001 {
                1.0 / (env.r * sr)
            } else {
                1.0
            };
        }
        let val = self.env_val;
        self.fit(sr, val);
        // 2 ms per sample, for a stage that has just been inserted.
        self.fade_coef = 1.0 - (-1.0 / (0.002 * sr)).exp();
        if let Some(gate) = self.gate.as_mut() {
            gate.retune(sr, frames);
        }
    }

    /// Coefficients for the corner this stage has right now: its own, moved by
    /// keytrack, by the sweep and by its filter envelope.
    fn fit(&mut self, sr: f32, env_val: f32) {
        let env = match self.env {
            Some(e) if e.amt != 0.0 => (e.amt.clamp(-1.0, 1.0) * 2.0 * env_val).exp2(),
            _ => 1.0,
        };
        let fc = (self.base * self.key * self.sweep * env).clamp(20.0, sr * 0.45);
        let g = (std::f32::consts::PI * fc / sr).tan();
        let k = 2.0 - 1.94 * self.res;
        self.b1 = 1.0 / (1.0 + g * (g + k));
        self.b2 = g * self.b1;
        self.b3 = g * self.b2;
        self.k = k;
        self.fc = fc;
        self.g = g;
        self.lg = g / (1.0 + g);
    }

    /// Carry the filter's own state across a chain edit. A stage that keeps its
    /// response keeps its ring, so a knob move does not restart the filter; a
    /// different response starts clean.
    fn carry_from(&mut self, prev: &Stage) {
        self.f1 = prev.f1;
        self.f2 = prev.f2;
        self.phase = prev.phase;
        self.ladder = prev.ladder;
        self.ladder_fb = prev.ladder_fb;
        if self.comb.len() == prev.comb.len() {
            self.comb.copy_from_slice(&prev.comb);
            self.comb_at = prev.comb_at;
        }
    }

    /// One sample through a comb: the delay is one period of the corner, and
    /// feedback sets how sharp its teeth are. Positive feedback peaks on every
    /// multiple of that corner; negative feedback peaks between them.
    fn comb_sample(&mut self, x: f32) -> f32 {
        let n = self.comb.len();
        if n < 4 {
            return x;
        }
        let delay = (self.sr / self.fc.max(20.0)).clamp(2.0, (n - 2) as f32);
        let write = self.comb_at % n;
        let read = (write as f32 - delay).rem_euclid(n as f32);
        let i0 = read.floor() as usize % n;
        let i1 = (i0 + 1) % n;
        let frac = read - read.floor();
        let delayed = self.comb[i0] * (1.0 - frac) + self.comb[i1] * frac;
        let g = self.res.clamp(0.0, 0.97);
        let y = if self.kind == 5 {
            x + g * delayed
        } else {
            x - g * delayed
        };
        self.comb[write] = y;
        self.comb_at = (write + 1) % n;
        y
    }

    /// One sample through a four-pole ladder: four TPT one-poles with a tanh in
    /// the feedback path, so high resonance rings without running away. The
    /// highpass is the same cascade with each pole's lowpass taken off its input.
    fn ladder_sample(&mut self, x: f32) -> f32 {
        let k = self.res.clamp(0.0, 0.97) * 4.0;
        let input = x - k * self.ladder_fb.tanh();
        if self.kind == 7 {
            let mut v = input;
            for z in self.ladder.iter_mut() {
                let d = (v - *z) * self.lg;
                let lp = d + *z;
                *z = lp + d;
                v = lp;
            }
            self.ladder_fb = v;
            v.tanh()
        } else {
            let mut hp = input;
            for z in self.ladder.iter_mut() {
                let d = (hp - *z) * self.lg;
                let lp = d + *z;
                *z = lp + d;
                hp -= lp;
            }
            self.ladder_fb = hp;
            hp.tanh()
        }
    }

    /// One sample through the stage: filter, drive and mix, plus its own
    /// envelope and gate when it was built with them. A return bus uses the same
    /// call, so a bus filter and an insert filter cannot drift apart.
    pub fn process(&mut self, mut x: f32) -> f32 {
        // The filter envelope, per sample, refitting the corner every sixteenth
        // sample: smooth on a fast attack without a tangent for every sample.
        if let Some(env) = self.env {
            if env.amt != 0.0 {
                let open = self.gate.as_ref().map(|g| g.is_open()).unwrap_or(true);
                if !open {
                    self.env_val = (self.env_val - self.env_rel).max(0.0);
                    self.env_state = 2;
                } else if self.env_state == 0 {
                    self.env_val = (self.env_val + self.env_att).min(1.0);
                    if self.env_val >= 1.0 {
                        self.env_state = 1;
                    }
                } else if self.env_state == 1 {
                    self.env_val = (self.env_val - self.env_dec).max(env.s.clamp(0.0, 1.0));
                } else {
                    // Re-open the corner after a closed step, from wherever the
                    // release left it.
                    self.env_val = (self.env_val + self.env_att).min(1.0);
                    if self.env_val >= 1.0 {
                        self.env_state = 1;
                    }
                }
                self.env_ctr = self.env_ctr.wrapping_add(1);
                if self.env_ctr & 15 == 0 {
                    let sr = self.sr;
                    let val = self.env_val;
                    self.fit(sr, val);
                }
            }
        }
        // The band's own gate and envelope first: Alligator's three gates.
        if let Some(gate) = self.gate.as_mut() {
            x *= gate.next();
        }
        // A band with its filter switched off is still gated, driven, phased
        // and levelled.
        let out = if self.bypass || self.b1 == 0.0 {
            x
        } else if self.kind == 5 || self.kind == 6 {
            self.comb_sample(x)
        } else if self.kind >= 7 {
            self.ladder_sample(x)
        } else {
            let w = x - self.f2;
            let y1 = self.b1 * self.f1 + self.b2 * w;
            let y2 = self.f2 + self.b2 * self.f1 + self.b3 * w;
            self.f1 = 2.0 * y1 - self.f1;
            self.f2 = 2.0 * y2 - self.f2;
            // Lowpass, bandpass, highpass, and the same corner's band-reject and
            // bell: the two other answers the state-variable filter gives.
            match self.kind {
                1 => y1,
                2 => x - self.k * y1 - y2,
                3 => x - self.k * y1,
                4 => x + self.k * y1,
                _ => y2,
            }
        };
        // The same drive and mix the worklet runs: the filter's output is pushed
        // into a soft clip, and Mix blends that with the stage's own input, which
        // makes the device a parallel filter as well as a serial one.
        // A stage that has just been inserted crossfades in from its own input
        // over 2 ms: starting the filter from rest under a running signal pops.
        if self.fade < 1.0 {
            self.fade = (self.fade + self.fade_coef).min(1.0);
        }
        let wet_amt = self.fade * self.mix;
        let y = x * (1.0 - wet_amt) + out * self.gain * wet_amt;
        // Drive pushes the stage's output into a soft clip; Mix decides how much
        // of the filter is heard against the stage's own input.
        let y = if self.drive > 0.0 {
            (y * (1.0 + self.drive * 11.0)).tanh() / (1.0 + self.drive * 1.4)
        } else {
            y
        };
        self.phaser_sample(y)
    }

    /// A four-stage all-pass phaser. The amount blends it against the channel,
    /// and `phaser_last` feeds one sample back so a high feedback setting has
    /// the resonant, vocal edge Alligator's phaser has.
    fn phaser_sample(&mut self, input: f32) -> f32 {
        if self.phaser_amt <= 0.0001 {
            return input;
        }
        let sweep = ((self.phaser_phase * std::f32::consts::TAU).sin() * 0.5 + 0.5).clamp(0.0, 1.0);
        let a = 0.25 + 0.65 * sweep;
        let mut y = input + self.phaser_last * self.phaser_fb;
        for z in self.phaser_z.iter_mut() {
            let out = -a * y + *z;
            *z = y + a * out;
            y = out;
        }
        self.phaser_last = y;
        input * (1.0 - self.phaser_amt) + y * self.phaser_amt
    }
}

/// What a chain's stage run produces: the two sides after every stage and every
/// bank's own output section.
struct StageOut {
    l: f32,
    r: f32,
}

fn gate_level(stage: &Stage) -> f32 {
    stage.gate.as_ref().map(|g| g.level()).unwrap_or(0.0)
}

/// Run a chain's stages, in order, with each non-zero group summed in parallel.
/// A serial stage keeps the old behavior; the three stages of a kijambiya share
/// one input and are panned into the two sides, which is the Alligator routing.
fn run_stages_at(
    left: &mut [Stage],
    right: &mut [Stage],
    in_l: f32,
    in_r: f32,
    delays: &mut DelayBank,
    frame: usize,
) -> StageOut {
    let mut out_l = in_l;
    let mut out_r = in_r;
    let mut i = 0;
    while i < left.len() {
        let group = left[i].group;
        if group == 0 {
            out_l = left[i].process(out_l);
            out_r = right[i].process(out_r);
            i += 1;
            continue;
        }
        let bank_start = i;
        let mut sum_l = 0.0;
        let mut sum_r = 0.0;
        let mut send_l = 0.0;
        let mut send_r = 0.0;
        let mut gate: f32 = 0.0;
        // The bank takes the chain's output at its own position, not the
        // original input: a Philtermangler before it must still be heard.
        let bank_in_l = out_l;
        let bank_in_r = out_r;
        while i < left.len() && left[i].group == group {
            let yl = left[i].process(bank_in_l);
            let yr = right[i].process(bank_in_r);
            let pan = left[i].pan.clamp(-1.0, 1.0);
            let pl = ((1.0 - pan) * 0.5).sqrt();
            let pr = ((1.0 + pan) * 0.5).sqrt();
            sum_l += yl * pl;
            sum_r += yr * pr;
            send_l += yl * pl * left[i].send;
            send_r += yr * pr * right[i].send;
            gate = gate.max(gate_level(&left[i]));
            i += 1;
        }
        // The device's own output section follows its three channels, at its
        // place in the chain, rather than at the end of the whole chain.
        let lead = &left[bank_start];
        let dry = lead.out_dry.clamp(0.0, 1.0)
            * (1.0 - lead.out_dry_duck.clamp(0.0, 1.0) * gate).max(0.0);
        let dry_pan = lead.out_dry_pan.clamp(-1.0, 1.0);
        let dry_pl = ((1.0 - dry_pan) * 0.5).sqrt();
        let dry_pr = ((1.0 + dry_pan) * 0.5).sqrt();
        let mixed_l = sum_l + bank_in_l * dry * dry_pl;
        let mixed_r = sum_r + bank_in_r * dry * dry_pr;
        let master = lead.out_master.clamp(0.0, 1.0);
        delays.add(group, frame, send_l, send_r);
        out_l = mixed_l * master;
        out_r = mixed_r * master;
    }
    StageOut { l: out_l, r: out_r }
}

/// Test helper: run a chain without a delay return.
#[cfg(test)]
fn run_stages(left: &mut [Stage], right: &mut [Stage], in_l: f32, in_r: f32) -> StageOut {
    run_stages_at(left, right, in_l, in_r, &mut DelayBank::default(), 0)
}

/// A stereo delay line for the kijambiya's global delay. It is allocated only
/// when a channel sends to it, and its time is clamped to two seconds.
#[derive(Clone, Default)]
struct DelayLine {
    left: Vec<f32>,
    right: Vec<f32>,
    pos: usize,
    time: f32,
    feedback: f32,
    pan: f32,
    /// Sum of the absolute sample energy still in the buffers. It lets the
    /// engine keep rendering a tail while the line has anything left to say
    /// without scanning two seconds of samples every block.
    energy: f32,
}

impl DelayLine {
    fn new(sr: f32, time: f32, feedback: f32, pan: f32) -> Self {
        let len = ((sr * time.clamp(0.001, 2.0)).round() as usize).max(1);
        Self {
            left: vec![0.0; len],
            right: vec![0.0; len],
            pos: 0,
            time: time.clamp(0.001, 2.0),
            feedback: feedback.clamp(0.0, 0.95),
            pan: pan.clamp(-1.0, 1.0),
            energy: 0.0,
        }
    }

    fn process(&mut self, l: f32, r: f32) -> (f32, f32) {
        if self.left.is_empty() {
            return (0.0, 0.0);
        }
        let read_l = self.left[self.pos];
        let read_r = self.right[self.pos];
        let write_l = l + read_l * self.feedback;
        let write_r = r + read_r * self.feedback;
        self.energy += write_l.abs() - read_l.abs();
        self.energy += write_r.abs() - read_r.abs();
        self.left[self.pos] = write_l;
        self.right[self.pos] = write_r;
        self.pos = (self.pos + 1) % self.left.len();
        let pl = ((1.0 - self.pan) * 0.5).sqrt();
        let pr = ((1.0 + self.pan) * 0.5).sqrt();
        ((read_l + read_r) * 0.5 * pl, (read_l + read_r) * 0.5 * pr)
    }

    /// A feedback or pan move does not need a new line: the tail can keep
    /// running while the next repeat changes colour.
    fn set_params(&mut self, feedback: f32, pan: f32) {
        self.feedback = feedback.clamp(0.0, 0.95);
        self.pan = pan.clamp(-1.0, 1.0);
    }

    fn has_signal(&self) -> bool {
        self.energy.abs() > 1e-6
    }
}

/// The delay returns for every kijambiya bank in one instrument. The lines sit
/// here, not on a voice, so a repeat keeps running after the note that sent it
/// has been released, and the two sides of a bank share one stereo line. Sends
/// are collected for a block and the wet mix is added after the voices, which is
/// where an insert effect belongs.
#[derive(Default)]
struct DelayBank {
    lines: Vec<DelayEntry>,
    /// True while a line still has input or a return to render, so the engine
    /// keeps calling `render_sends` after the last voice has gone.
    active: bool,
}

struct DelayEntry {
    group: u8,
    master: f32,
    line: DelayLine,
    send_l: Vec<f32>,
    send_r: Vec<f32>,
}

impl DelayBank {
    /// Keep one line per bank, matched by group. A feedback or pan move keeps the
    /// running tail; a new delay time makes a new line, because the old buffer's
    /// length no longer fits.
    fn set(&mut self, stages: &[FilterStage], sr: f32) {
        let mut next = Vec::new();
        for spec in stages {
            if spec.group == 0 || !spec.bank_lead || spec.out_delay_time <= 0.0 {
                continue;
            }
            let time = spec.out_delay_time.clamp(0.001, 2.0);
            let old = self.lines.iter().position(|entry| entry.group == spec.group);
            let line = match old {
                Some(at) if (self.lines[at].line.time - time).abs() < 0.0001 => {
                    let mut entry = self.lines.swap_remove(at);
                    entry.line.set_params(spec.out_delay_feedback, spec.out_delay_pan);
                    entry.line
                }
                _ => DelayLine::new(sr, time, spec.out_delay_feedback, spec.out_delay_pan),
            };
            next.push(DelayEntry {
                group: spec.group,
                master: spec.out_master.clamp(0.0, 1.0),
                line,
                send_l: Vec::new(),
                send_r: Vec::new(),
            });
        }
        self.lines = next;
        if self.lines.is_empty() {
            self.active = false;
        }
    }

    /// Clear this block's sends before the voices add to them.
    fn begin(&mut self, frames: usize) {
        for entry in &mut self.lines {
            entry.send_l.resize(frames, 0.0);
            entry.send_r.resize(frames, 0.0);
            entry.send_l.fill(0.0);
            entry.send_r.fill(0.0);
        }
    }

    fn add(&mut self, group: u8, frame: usize, l: f32, r: f32) {
        if l.abs() > 1e-7 || r.abs() > 1e-7 {
            self.active = true;
        }
        if let Some(entry) = self.lines.iter_mut().find(|entry| entry.group == group) {
            if let Some(dst) = entry.send_l.get_mut(frame) {
                *dst += l;
            }
            if let Some(dst) = entry.send_r.get_mut(frame) {
                *dst += r;
            }
        }
    }

    /// Advance every line once over the block and add its wet return. This runs
    /// after all voices, so a tail outlives the note that started it.
    fn process_block(&mut self, frames: usize, out_l: &mut [f32], out_r: &mut [f32]) {
        let mut active = false;
        for entry in &mut self.lines {
            if entry.line.has_signal() {
                active = true;
            }
            for i in 0..frames {
                let l = entry.send_l.get(i).copied().unwrap_or(0.0);
                let r = entry.send_r.get(i).copied().unwrap_or(0.0);
                if l.abs() > 1e-7 || r.abs() > 1e-7 {
                    active = true;
                }
                let (wl, wr) = entry.line.process(l, r);
                let wl = wl * entry.master;
                let wr = wr * entry.master;
                if wl.abs() > 1e-7 || wr.abs() > 1e-7 {
                    active = true;
                }
                if let Some(dst) = out_l.get_mut(i) {
                    *dst += wl;
                }
                if let Some(dst) = out_r.get_mut(i) {
                    *dst += wr;
                }
            }
        }
        self.active = active;
    }

    fn clear(&mut self) {
        self.lines.clear();
        self.active = false;
    }
}


/// One voice's gate state: which step is open and how far to close for it.
struct Gate {
    rate: f32,
    depth: f32,
    steps: u16,
    /// Steps elapsed, fractional: swing needs to know where inside a step it is.
    pos: f32,
    step: usize,
    target: f32,
    gain: f32,
    coef: f32,
    swing: f32,
}

/// A step edge's smoothing coefficient: 1.5 ms at Smooth 0, a 90 ms ramp at 1.
fn gate_coef(smooth: f32, sr: f32) -> f32 {
    1.0 - (-1.0 / ((0.0015 + smooth.clamp(0.0, 1.0).powi(2) * 0.09) * sr)).exp()
}

impl Gate {
    fn new(spec: GateSpec, sr: f32) -> Self {
        let depth = spec.depth.clamp(0.0, 1.0);
        let target = if spec.steps & 1 == 1 {
            1.0
        } else {
            1.0 - depth
        };
        Self {
            rate: spec.rate.max(0.0),
            depth,
            steps: spec.steps,
            pos: 0.0,
            step: 0,
            target,
            gain: target,
            coef: gate_coef(spec.smooth, sr),
            swing: spec.swing.clamp(0.0, 0.6),
        }
    }

    fn advance(&mut self, sr: f32, frames: usize) {
        if self.rate <= 0.0 || self.depth <= 0.0 {
            return;
        }
        self.pos += self.rate * frames as f32 / sr;
        // Swing holds each odd step back by that fraction of a step, so the
        // offbeats land late and the pattern shuffles instead of trudging.
        let mut s = self.pos.floor();
        if self.swing > 0.0 && (s as usize) & 1 == 1 && self.pos - s < self.swing {
            s -= 1.0;
        }
        let step = (s as usize) % 16;
        if step != self.step {
            self.step = step;
            self.target = if (self.steps >> step) & 1 == 1 {
                1.0
            } else {
                1.0 - self.depth
            };
        }
    }

    fn next(&mut self) -> f32 {
        self.gain += (self.target - self.gain) * self.coef;
        self.gain
    }

    /// A live edit of the gate: the pattern, rate and depth change, but the gate
    /// stays where it is in its cycle so the move does not restart it.
    fn update(&mut self, spec: GateSpec, sr: f32) {
        self.rate = spec.rate.max(0.0);
        self.depth = spec.depth.clamp(0.0, 1.0);
        self.steps = spec.steps;
        self.swing = spec.swing.clamp(0.0, 0.6);
        self.coef = gate_coef(spec.smooth, sr);
        self.target = if self.rate > 0.0 && self.depth > 0.0 {
            if (self.steps >> self.step) & 1 == 1 {
                1.0
            } else {
                1.0 - self.depth
            }
        } else {
            1.0
        };
    }
}

/// A sample as the host holds it: interleaved f32 frames at the rate it was
/// recorded, exactly the audio the browser worklet gets, so both engines pitch
/// the same file identically. Shared by every note that plays it.
#[derive(Debug)]
pub struct SampleBuf {
    pub rate: f32,
    pub ch: usize,
    /// Interleaved frames: `pcm[frame * ch + channel]`.
    pub pcm: Vec<f32>,
}

impl SampleBuf {
    pub fn frames(&self) -> usize {
        if self.ch == 0 {
            0
        } else {
            self.pcm.len() / self.ch
        }
    }

    /// One channel of a sample at a fractional frame, cubic Hermite — the same
    /// curve the worklet's `sampleAt` uses.
    pub(crate) fn at(&self, channel: usize, pos: f32) -> f32 {
        let n = self.frames();
        if !(pos >= 0.0) || pos >= n as f32 {
            return 0.0;
        }
        let i = pos.floor() as isize;
        let f = pos - i as f32;
        let get = |frame: isize| -> f32 {
            if frame < 0 || frame >= n as isize {
                0.0
            } else {
                self.pcm[frame as usize * self.ch + channel.min(self.ch.saturating_sub(1))]
            }
        };
        let x0 = get(i - 1);
        let x1 = get(i);
        let x2 = get(i + 1);
        let x3 = get(i + 2);
        x1 + 0.5
            * f
            * (x2 - x0
                + f * (2.0 * x0 - 5.0 * x1 + 4.0 * x2 - x3 + f * (3.0 * (x1 - x2) + x3 - x0)))
    }

    /// Both channels averaged, which is how a stereo sample reaches a mono voice.
    fn value(&self, pos: f32) -> f32 {
        if self.ch <= 1 {
            self.at(0, pos)
        } else {
            0.5 * self.at(0, pos) + 0.5 * self.at(1, pos)
        }
    }
}

/// The window a sample voice reads, as fractions of the buffer: where it starts,
/// where it ends, and the loop it holds inside that window.
///
/// Fractions rather than frames because every modulation source speaks 0..1 — an
/// automation lane, a command byte, an LFO — and one instrument can hold zones of
/// different lengths. A lane drawn at 0.5 then means half-way into whichever
/// sample the note happened to land on, which is the only reading that survives
/// modulation. The voice turns them into frames once per block, in `fit_window`.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct SampleWindow {
    /// First frame played, 0..1 of the buffer.
    pub start: f32,
    /// One past the last frame played, 0..1 of the buffer. 1 is the end of the file.
    pub end: f32,
    pub loop_on: bool,
    /// The loop, inside the window: a loop past the end would read audio the
    /// window excludes.
    pub loop_start: f32,
    pub loop_end: f32,
}

impl SampleWindow {
    /// The whole file, no loop: what a zone that has not set a window plays.
    pub fn full() -> Self {
        Self {
            start: 0.0,
            end: 1.0,
            loop_on: false,
            loop_start: 0.0,
            loop_end: 1.0,
        }
    }

    /// Every fraction in 0..1, the end after the start, and the loop inside the
    /// window. Applied at the edges of the engine, so a lane at 1.0 or an LFO
    /// that has ridden the start past the end cannot build a backwards window.
    pub fn clamped(self) -> Self {
        let start = if self.start.is_finite() {
            self.start.clamp(0.0, 0.999_5)
        } else {
            0.0
        };
        let end = if self.end.is_finite() {
            self.end.clamp(start + 0.000_5, 1.0)
        } else {
            1.0
        };
        let loop_start = if self.loop_start.is_finite() {
            self.loop_start.clamp(start, end)
        } else {
            start
        };
        let loop_end = if self.loop_end.is_finite() {
            self.loop_end.clamp(loop_start, end)
        } else {
            end
        };
        Self {
            start,
            end,
            loop_on: self.loop_on,
            loop_start,
            loop_end,
        }
    }
}

impl Default for SampleWindow {
    fn default() -> Self {
        Self::full()
    }
}

/// Where a sample LFO pushes the window: one edge, or the whole window across the
/// buffer, which is the scrub that used to be impossible. The start is 0, the
/// default, so a dest this version does not know still moves something.
pub const SMP_DEST_END: u8 = 1;
pub const SMP_DEST_LOOP_START: u8 = 2;
pub const SMP_DEST_LOOP_END: u8 = 3;
pub const SMP_DEST_WINDOW: u8 = 4;

/// A sample window's own LFO. A lane or a command byte moves the window on a row;
/// an LFO has to move it every block, which is why this one runs in the engine
/// rather than being sampled by the sequencer.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct SmpLfo {
    /// The shape, as `LFO_WAVES` orders them upstream.
    pub wave: u8,
    /// Cycles per second.
    pub rate: f32,
    /// Travel, 0..1 of the buffer, bipolar either side of the window's setting.
    pub depth: f32,
    /// 0 start, then `SMP_DEST_END`, `SMP_DEST_LOOP_START`, `SMP_DEST_LOOP_END`,
    /// `SMP_DEST_WINDOW`.
    pub dest: u8,
}

/// The sample a note plays: which buffer, how much faster than it was recorded,
/// the window it reads, and the zone's own level trim. `id` is how the note
/// finds the buffer in the engine bank.
#[derive(Clone, Debug, PartialEq)]
pub struct SampleSpec {
    pub id: String,
    pub ratio: f32,
    pub win: SampleWindow,
    /// Linear gain from the zone's dB, so one zone can sit under another in a
    /// stack without touching the track's fader.
    pub gain: f32,
    /// PaulStretch settings. None is the ordinary sample read head.
    pub ps: Option<PaulStretchSpec>,
    /// Who owns the PaulStretch voice: a zone (`zone:<index>`) or a clip
    /// (`clip:<index>`). A live edit uses the tag to find the voices it should
    /// move and leaves the others alone.
    pub ps_tag: String,
}

/// The voice's own two-pole lowpass: the Sound card's Cutoff and Reso. A
/// topology-preserving state-variable filter, the same shape the insert stages
/// run, so a corner and a resonance mean the same thing here as in a
/// Philtermangler. At its defaults (16 kHz, no resonance) it is the transparent
/// guard the voice used to carry.
#[derive(Clone, Copy)]
struct VoiceFilter {
    ic1: f32,
    ic2: f32,
    g: f32,
    k: f32,
}

/// One modulation source. A source is per voice: every note gets its own LFO
/// phases, its own envelope and its own random value, so a chord does not move
/// as one block.
#[derive(Clone, Copy, Debug, Default)]
pub struct ModSourceSpec {
    /// 0 LFO 1, 1 LFO 2, 2 envelope, 3 random, 4 velocity.
    pub kind: u8,
    /// LFO shape, in `LFO_WAVES` order.
    pub wave: u8,
    /// Cycles per second: the LFO's rate, or how often the random source steps.
    pub rate: f32,
    /// The envelope's own A/D/S/R, in seconds and 0..1.
    pub a: f32,
    pub d: f32,
    pub s: f32,
    pub r: f32,
    /// 0..1 smoothing of the random source, so it can drift instead of stepping.
    pub smooth: f32,
    /// A bipolar source swings -1..1; a unipolar one 0..1.
    pub bipolar: bool,
}

pub const MOD_SRC_COUNT: usize = 5;

/// Destinations, in the order the matrix lists them. Kept in step with
/// `MOD_DESTS` upstream.
pub const MOD_CUTOFF: u8 = 0;
pub const MOD_RESO: u8 = 1;
pub const MOD_LEVEL: u8 = 2;
/// 3..=6 are the four return sends.
pub const MOD_SEND: u8 = 3;
pub const MOD_SAMPLE_START: u8 = 7;
pub const MOD_SAMPLE_END: u8 = 8;
/// Another modulator: the second LFO's rate, in octaves.
pub const MOD_LFO2_RATE: u8 = 9;
pub const MOD_HARMONICS: u8 = 10;
pub const MOD_TIMBRE: u8 = 11;
pub const MOD_MORPH: u8 = 12;
/// The six shape controls of the native vector figure. They are normalised
/// offsets: the shape decides what a full-depth move means in its own units.
pub const MOD_VECTOR_SHAPE: u8 = 13;
/// A plugin parameter is one destination with a target on the route. The
/// internal synth has no plugin to move, so it only reserves the index; the
/// page drives the parameter through the host.
pub const MOD_PLUGIN_PARAM: u8 = MOD_VECTOR_SHAPE + 6;
pub const MOD_DEST_MAX: u8 = MOD_PLUGIN_PARAM;

/// One route: a source, a parameter, and how far it moves it. `by` scales the
/// depth with a second source, which is how one modulator modulates another.
#[derive(Clone, Copy, Debug, Default)]
pub struct ModRouteSpec {
    /// Index into the matrix's sources; -1 is no source.
    pub src: i32,
    pub dest: u8,
    /// -1..1, in the destination's own units.
    pub amount: f32,
    /// Index of a source that scales `amount`; -1 leaves it alone.
    pub by: i32,
}

/// An instrument's whole matrix: its sources and its routes.
#[derive(Clone, Debug, Default)]
pub struct ModSpec {
    pub sources: Vec<ModSourceSpec>,
    pub routes: Vec<ModRouteSpec>,
}

impl ModSpec {
    pub fn clamped(&self) -> ModSpec {
        let mut sources = self.sources.clone();
        sources.truncate(8);
        while sources.len() < MOD_SRC_COUNT {
            sources.push(ModSourceSpec::default());
        }
        let mut routes = self.routes.clone();
        routes.truncate(24);
        for r in routes.iter_mut() {
            r.amount = r.amount.clamp(-1.0, 1.0);
            if r.src >= MOD_SRC_COUNT as i32 || r.src < -1 {
                r.src = -1;
            }
            if r.by >= MOD_SRC_COUNT as i32 || r.by < -1 {
                r.by = -1;
            }
        }
        ModSpec { sources, routes }
    }
}

/// What the matrix asks of one voice this block, before it is applied.
#[derive(Clone, Copy, Debug, Default)]
struct ModOut {
    cutoff_oct: f32,
    res: f32,
    level: f32,
    sends: [f32; 4],
    start: f32,
    end: f32,
    lfo2_oct: f32,
    harmonics: f32,
    timbre: f32,
    morph: f32,
    shape: [f32; 6],
}

/// A voice's own modulator state: phases, the random hold, the mod envelope, and
/// the smoothed values the render loop applies.
#[derive(Clone, Copy, Debug)]
struct ModVoice {
    lfo: [f32; 2],
    rand: f32,
    rand_target: f32,
    rand_phase: f32,
    env: f32,
    env_stage: u8,
    /// Level multiplier, smoothed sample by sample so a block-rate target does
    /// not zipper.
    level: f32,
    level_target: f32,
    send_mul: [f32; 4],
    send_target: [f32; 4],
    /// The second LFO's rate offset, in octaves, from the routes.
    lfo2_oct: f32,
}

impl Default for ModVoice {
    fn default() -> Self {
        Self {
            lfo: [0.0; 2],
            rand: 0.0,
            rand_target: 0.0,
            rand_phase: 0.0,
            env: 0.0,
            env_stage: 0,
            level: 1.0,
            level_target: 1.0,
            send_mul: [1.0; 4],
            send_target: [1.0; 4],
            lfo2_oct: 0.0,
        }
    }
}

impl ModVoice {
    /// Advance a source's envelope by `dt` seconds.
    fn step_env(&mut self, spec: &ModSourceSpec, dt: f32) {
        let a = spec.a.max(0.001);
        let d = spec.d.max(0.001);
        let r = spec.r.max(0.001);
        let s = spec.s.clamp(0.0, 1.0);
        match self.env_stage {
            0 => {
                self.env += dt / a;
                if self.env >= 1.0 {
                    self.env = 1.0;
                    self.env_stage = 1;
                }
            }
            1 => {
                self.env -= dt / d;
                if self.env <= s {
                    self.env = s;
                    self.env_stage = 2;
                }
            }
            2 => {
                self.env = s;
            }
            _ => {
                self.env = (self.env - dt / r).max(0.0);
            }
        }
    }

    /// One source's value this block, bipolar (-1..1) or unipolar (0..1). The
    /// phases advance by `dt`, so a block is one step of every oscillator.
    fn value(&mut self, spec: &ModSourceSpec, kind: u8, rate_oct: f32, dt: f32) -> f32 {
        let v = match kind {
            0 | 1 => {
                let i = kind as usize;
                let rate = (spec.rate.max(0.0) * 2.0f32.powf(rate_oct)).min(40.0);
                self.lfo[i] = (self.lfo[i] + rate * dt).fract();
                lfo_shape(spec.wave, self.lfo[i])
            }
            2 => {
                self.step_env(spec, dt);
                self.env
            }
            3 => {
                self.rand_phase += spec.rate.max(0.01) * dt;
                if self.rand_phase >= 1.0 {
                    self.rand_phase = self.rand_phase.fract();
                    // A cheap LCG: deterministic per voice, and no state shared
                    // between notes.
                    self.rand_target = ((self.lfo[0] * 7919.0 + 0.37).fract()) * 2.0 - 1.0;
                }
                let coef = 1.0 - (-1.0 / (0.002 + spec.smooth.clamp(0.0, 1.0) * 0.4) * dt).exp();
                self.rand += (self.rand_target - self.rand) * coef.clamp(0.0, 1.0);
                self.rand
            }
            _ => 1.0,
        };
        if spec.bipolar {
            v
        } else {
            v * 0.5 + 0.5
        }
    }
}

impl VoiceFilter {
    fn new() -> Self {
        // 16 kHz at 48 kHz: the transparent corner, until a note starts and the
        // instrument's own settings are fitted.
        Self {
            ic1: 0.0,
            ic2: 0.0,
            g: 1.732_050_8,
            k: 2.0,
        }
    }

    fn set(&mut self, sr: f32, cutoff: f32, res: f32) {
        let fc = cutoff.clamp(20.0, sr * 0.45);
        self.g = (std::f32::consts::PI * fc / sr).tan();
        // The same voicing the insert stages use: 0 is two cascaded one-poles,
        // 0.95 is a corner that rings without running away.
        self.k = 2.0 - 1.94 * res.clamp(0.0, 0.95);
    }

    fn process(&mut self, x: f32) -> f32 {
        let g = self.g;
        let v1 = (self.ic1 + g * (x - self.ic2)) / (1.0 + g * (g + self.k));
        let v2 = self.ic2 + g * v1;
        self.ic1 = 2.0 * v1 - self.ic1;
        self.ic2 = 2.0 * v2 - self.ic2;
        v2
    }
}

struct Voice {
    active: bool,
    /// The track that started this note. A track holds one note at a time, so a
    /// new note on the same track releases the one it replaces.
    trk: usize,
    /// The micro-timed gate this voice belongs to. A future note-off only
    /// releases voices holding its own gate, so stacked attacks of one cell can
    /// end independently.
    note_gate: u64,
    hz: f32,
    /// Portamento start and target, interpolated in log frequency over
    /// `glide_total` frames. `glide_total` is 0 when no glide is running.
    hz_start: f32,
    hz_target: f32,
    glide_left: f32,
    glide_total: f32,
    /// A sample's read step at the target pitch; a glide scales it.
    base_step: f32,
    vel: f32,
    /// A live level for this note from the sequencer's volume column or a step
    /// effect, relative to the velocity it started with. 1 is the note as it
    /// began; a new note starts at 1 and ignores what the row before it held.
    vol_scale: f32,
    phase: f32,
    env: f32,
    stage: u8, // 0 attack, 1 decay, 2 sustain, 3 release
    /// The Sound card's Cutoff and Reso: the voice's own lowpass. It used to be a
    /// fixed one-pole guard at 16 kHz, which is why those two controls did
    /// nothing when they were moved.
    filt: VoiceFilter,
    /// The right-hand filter and DC blocker for a stereo vector voice. The
    /// Plaits and sample paths are mono, so these stay idle for them.
    filt_r: VoiceFilter,
    /// A cutoff automation lane opens this voice's own Sound filter for the
    /// note; None uses the instrument's cutoff, as every ordinary note does.
    amp_cut: Option<f32>,
    dc_x_r: f32,
    dc_y_r: f32,
    /// DC blocker state. Several Plaits engines sit off centre (the wavefolder
    /// and the analog pair do), and sixteen voices summing a common offset would
    /// eat the headroom and thump on every note.
    dc_x: f32,
    dc_y: f32,
    age: u64,
    stages: Vec<Stage>,
    /// The right-hand insert stages for a stereo vector voice. A filter carries
    /// state, so the chain is built twice rather than shared by both channels.
    stages_r: Vec<Stage>,
    gate: Option<Gate>,
    /// The chain's sidechain gain, when it has one. Per voice, because the send
    /// tap is post-fader: a ducked channel's sends duck with it.
    duck: Option<Duck>,
    /// A sample voice reads `smp` from `pos` at `step` frames per output frame
    /// instead of running the saw. `src` is set even when the buffer is missing,
    /// which is what makes a sample note with no zone silent rather than a saw.
    src: bool,
    /// The oscillator this slot plays. Built on the slot's first note and kept,
    /// so a later note retriggers it instead of allocating another engine.
    plaits: Option<Box<PlaitsNote>>,
    /// A Sternmull vector note, when this voice is playing one. The same voice
    /// can hold both; `note_on` picks the model and clears the other, so a live
    /// switch cannot leave a stale engine sounding.
    vector: Option<Box<VectorNote>>,
    smp: Option<Arc<SampleBuf>>,
    /// The PaulStretch source, when this sample voice was started with one.
    ps: Option<Box<PsVoice>>,
    /// The zone or clip tag that owns this sample voice, for live edits.
    ps_tag: String,
    pos: f32,
    step: f32,
    /// The zone's level trim, applied where the voice's sample is read.
    smp_gain: f32,
    /// The window as the zone, a lane, a command byte or the card set it. This is
    /// the base the LFO rides on, so a scan does not walk the settings away.
    base: SampleWindow,
    /// The window this block actually reads: `base`, moved by the LFO.
    win: SampleWindow,
    /// `win` in frames, fitted to the buffer, which is what the head reads.
    start_f: f32,
    end_f: f32,
    /// Length of the one-shot end ramp, in frames. A slice can end mid-wave, so
    /// the last few milliseconds fade instead of stepping to silence.
    end_fade: f32,
    loop_on_f: bool,
    loop_start: f32,
    loop_end: f32,
    loop_xf: f32,
    /// The scan's phase in cycles. On the voice, so every note scans from its own
    /// start instead of sharing one instrument-wide clock.
    lfo_phase: f32,
    /// This note's own modulation sources and their smoothed depths.
    mods: ModVoice,
}

impl Voice {
    fn new() -> Self {
        Self {
            active: false,
            trk: 0,
            note_gate: 0,
            hz: 440.0,
            hz_start: 440.0,
            hz_target: 440.0,
            glide_left: 0.0,
            glide_total: 0.0,
            base_step: 0.0,
            vel: 0.0,
            vol_scale: 1.0,
            phase: 0.0,
            env: 0.0,
            stage: 3,
            filt: VoiceFilter::new(),
            filt_r: VoiceFilter::new(),
            amp_cut: None,
            dc_x_r: 0.0,
            dc_y_r: 0.0,
            dc_x: 0.0,
            dc_y: 0.0,
            age: 0,
            stages: Vec::new(),
            stages_r: Vec::new(),
            gate: None,
            duck: None,
            src: false,
            plaits: None,
            vector: None,
            smp: None,
            ps: None,
            ps_tag: String::new(),
            pos: 0.0,
            step: 0.0,
            smp_gain: 1.0,
            base: SampleWindow::full(),
            win: SampleWindow::full(),
            start_f: 0.0,
            end_f: 0.0,
            end_fade: 0.0,
            loop_on_f: false,
            loop_start: 0.0,
            loop_end: 0.0,
            loop_xf: 0.0,
            lfo_phase: 0.0,
            mods: ModVoice::default(),
        }
    }

    /// Lay out a sample read on this voice: rate ratio, the window the note names,
    /// and the 2 ms seam crossfade.
    fn start_sample(&mut self, spec: &SampleSpec, sample: Option<Arc<SampleBuf>>, sr: f32) {
        self.src = true;
        self.ps_tag = spec.ps_tag.clone();
        self.pos = 0.0;
        self.step = 0.0;
        self.loop_on_f = false;
        self.loop_xf = 0.0;
        self.lfo_phase = 0.0;
        self.smp = sample;
        self.smp_gain = if spec.gain.is_finite() {
            spec.gain.clamp(0.0, 4.0)
        } else {
            1.0
        };
        self.base = spec.win.clamped();
        self.win = self.base;
        let s = match self.smp.as_ref() {
            Some(s) => s,
            None => return,
        };
        if s.frames() == 0 {
            self.smp = None;
            return;
        }
        self.step = (spec.ratio * s.rate / sr).max(0.0001);
        self.fit_window(sr);
        self.pos = self.start_f;
        let input = self.ps_input();
        self.ps = spec.ps.as_ref().map(|p| Box::new(PsVoice::new(p, sr, input)));
    }

    /// The PaulStretch input description for this voice's current window.
    fn ps_input(&self) -> PsInput {
        PsInput {
            step: self.step,
            start: self.start_f,
            end: self.end_f,
            loop_on: self.loop_on_f,
            loop_start: self.loop_start,
            loop_end: self.loop_end,
        }
    }

    /// Turn the fractional window into frames of the buffer this voice holds. The
    /// loop is fitted inside the window, and a loop shorter than two frames is no
    /// loop at all — the seam crossfade would have nothing to blend.
    fn fit_window(&mut self, sr: f32) {
        let frames = match self.smp.as_ref() {
            Some(s) => s.frames(),
            None => return,
        };
        if frames == 0 {
            self.smp = None;
            return;
        }
        let len = frames as f32;
        let w = self.win.clamped();
        let start = (w.start * len).floor().clamp(0.0, (frames - 1) as f32);
        let end = (w.end * len).ceil().clamp(start + 1.0, len);
        let ls = (w.loop_start * len).clamp(start, end - 1.0);
        let le = (w.loop_end * len).clamp(ls + 1.0, end);
        self.win = w;
        self.start_f = start;
        self.end_f = end;
        // A short fade at a one-shot end, half the window at most. Loops wrap
        // through their own crossfade, so they do not need one.
        self.end_fade = (0.003 * sr).min((end - start) * 0.5);
        self.loop_on_f = w.loop_on && le - ls > 1.0;
        self.loop_start = ls;
        self.loop_end = le;
        self.loop_xf = if self.loop_on_f {
            (0.002 * sr).round().min(((le - ls) / 2.0).floor())
        } else {
            0.0
        };
    }

    /// Bring the read head inside the window it just moved to: a loop wraps into
    /// the new loop, a one-shot that is behind the start begins at the start and
    /// one that has passed the end has played out.
    fn fix_pos(&mut self) {
        if self.smp.is_none() {
            return;
        }
        if self.loop_on_f {
            let len = (self.loop_end - self.loop_start).max(1.0);
            let d = (self.pos - self.loop_start) % len;
            self.pos = self.loop_start + if d < 0.0 { d + len } else { d };
        } else if self.pos < self.start_f {
            self.pos = self.start_f;
        } else if self.pos >= self.end_f {
            self.stage = 4;
        }
    }

    /// A window move from outside the note: a drawn lane, a command byte, the
    /// card's own numbers. Heard on the note that is already sounding, which is
    /// the whole point of the sample window being a parameter rather than part of
    /// the note's launch.
    fn set_window(&mut self, win: SampleWindow, sr: f32) {
        self.base = win.clamped();
        self.win = self.base;
        self.fit_window(sr);
        self.fix_pos();
    }

    /// One block of the sample LFO. The window moves as a fraction and the head
    /// follows the fitted frames; a scan across the buffer reads the audio at the
    /// new position, which is scrub, not a pitch change.
    fn advance_window(
        &mut self,
        lfo: Option<SmpLfo>,
        sr: f32,
        frames: usize,
        start_off: f32,
        end_off: f32,
    ) {
        if self.smp.is_none() {
            return;
        }
        let mut w = self.base;
        if let Some(lfo) = lfo {
            if lfo.depth > 0.0 && lfo.rate > 0.0 {
                self.lfo_phase = (self.lfo_phase + lfo.rate * frames as f32 / sr).fract();
                let s = lfo_shape(lfo.wave, self.lfo_phase) * lfo.depth;
                match lfo.dest {
                    SMP_DEST_END => w.end += s,
                    SMP_DEST_LOOP_START => w.loop_start += s,
                    SMP_DEST_LOOP_END => w.loop_end += s,
                    SMP_DEST_WINDOW => {
                        w.start += s;
                        w.end += s;
                    }
                    _ => w.start += s,
                }
            }
        }
        // The matrix moves the edges too: the same window the zone and the scan
        // set, nudged by whatever source is routed at it.
        w.start += start_off;
        w.end += end_off;
        let w = w.clamped();
        if w != self.win {
            self.win = w;
            self.fit_window(sr);
            self.fix_pos();
        }
    }

    /// One frame of the sample this voice plays, and walk the read head. Field
    /// destructuring keeps the buffer borrow and the read-head mutation disjoint,
    /// so no clone (and no atomic increment) happens per sample.
    fn sample_out(&mut self) -> f32 {
        let Voice {
            smp,
            pos,
            step,
            loop_on_f,
            loop_start,
            loop_end,
            loop_xf,
            start_f,
            end_f,
            end_fade,
            stage,
            ..
        } = self;
        let s = match smp.as_ref() {
            Some(s) => s,
            None => return 0.0,
        };
        let frames = s.frames();
        let mut p = *pos;
        // Wrap before the end check: a loop that runs to the end of the window
        // reaches its end on every pass and must wrap, not stop.
        if *loop_on_f {
            let len = *loop_end - *loop_start;
            if p >= *loop_end {
                p = *loop_start + (p - *loop_start) % len;
            }
        }
        if p >= frames as f32 || p >= *end_f {
            *stage = 4;
            *pos = p;
            return 0.0;
        }
        if p < *start_f {
            // A forward scan can step the head over the window's start; the audio
            // there is outside the window, so the read waits at the edge.
            p = *start_f;
        }
        let mut out = s.value(p);
        // At the seam, blend the wrapped head with the tail that would have come
        // next, so the loop point itself cannot click.
        if *loop_on_f && *loop_xf > 1.0 {
            let d = p - *loop_start;
            if d >= 0.0 && d < *loop_xf {
                let tail_pos = p + (*loop_end - *loop_start);
                if tail_pos < frames as f32 && tail_pos < *end_f {
                    let w = d / *loop_xf;
                    out = out * w + s.value(tail_pos) * (1.0 - w);
                }
            }
        }
        // Fade the final few milliseconds of a one-shot, so an arbitrary slice
        // edge cannot click. The loop path above already crossfades its seam.
        if !*loop_on_f && *end_fade > 0.0 {
            let left = *end_f - p;
            if left < *end_fade {
                out *= (left / *end_fade).clamp(0.0, 1.0);
            }
        }
        *pos = p + *step;
        if !*loop_on_f && *pos >= *end_f {
            // One-shot: the note is over at the end of its window.
            *stage = 4;
        }
        out
    }
}

/// The Sound card's settings that are not the insert chain: the amplitude
/// envelope and the voice's own filter. They arrive on the same chain message the
/// cards push, so a knob move is heard on the note that is already sounding.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct AmpSpec {
    pub a: f32,
    pub d: f32,
    pub s: f32,
    pub r: f32,
    pub cutoff: f32,
    pub res: f32,
}

impl Default for AmpSpec {
    fn default() -> Self {
        // What the synth played before the panel reached it: a 4 ms attack, a
        // quarter-second decay to 0.65, a 180 ms release and the 16 kHz guard.
        Self {
            a: 0.004,
            d: 0.25,
            s: 0.65,
            r: 0.18,
            cutoff: 16_000.0,
            res: 0.0,
        }
    }
}

pub struct Synth {
    sr: f32,
    voices: Vec<Voice>,
    /// One delay return per kijambiya bank, shared by every voice of this
    /// instrument so a repeat keeps sounding after its note is released.
    delays: DelayBank,
    /// The oscillator setting notes start with: the engine and macros of the
    /// instrument this synth belongs to. Each instrument slot owns its own synth,
    /// so this is one instrument's voice rather than a global.
    model: InstModel,
    counter: u64,
    /// The instrument's envelope and filter, as the panel has them.
    amp: AmpSpec,
    att: f32,
    dec: f32,
    sus: f32,
    rel: f32,
    /// The DC blocker's pole, from its 10 Hz corner.
    dc_r: f32,
    /// One fader per track, applied where this sums the voices of a track, so a
    /// move is heard on the notes the track is already holding rather than the
    /// next note it starts.
    track_gain: [f32; MAX_TRACK],
    /// Notes one track may hold at once. 1 is a classic tracker track: a new note
    /// releases the one before it. Above that the track holds a chord, and a new
    /// note past the limit releases the oldest.
    track_voices: [usize; MAX_TRACK],
    /// A track whose sounding instrument is monophonic holds one voice.
    track_mono: [bool; MAX_TRACK],
    /// The last target pitch a track played in this instrument, for glide
    /// when the previous voice has already ended.
    last_hz: [f32; MAX_TRACK],
    /// Per-track pitch offset from the sequencer's slide, arpeggio and detune
    /// effects, in cents. Applied to every voice of that track at block rate.
    track_cents: [f32; MAX_TRACK],
    /// Per-track vibrato as (speed, depth), and each track's LFO phase.
    track_vib: [(f32, f32); MAX_TRACK],
    track_lfo: [f32; MAX_TRACK],
    /// Per-track pan, 0 left to 1 right, applied where this sums a track's
    /// voices so a pan command reaches the notes already sounding. `track_pan_on`
    /// keeps a bare Synth (tests, direct callers) unpanned until a pan arrives.
    track_pan: [f32; MAX_TRACK],
    track_pan_on: [bool; MAX_TRACK],
    /// A sample-window command or lane that moves this instrument's future
    /// notes as well as the voices it is holding. Cleared at transport start.
    window_override: Option<SampleWindow>,
    /// The instrument's modulation matrix, as the UI last sent it.
    mod_spec: ModSpec,
    /// One-pole coefficient that smooths the level and send depths per sample.
    mod_smooth: f32,
    /// One send level per track and return, post-fader, like Ardour's sends.
    send_level: [[f32; MAX_RETURN]; MAX_TRACK],
    /// Which VCA each track's fader runs through; `MAX_VCA` is none.
    track_vca: [usize; MAX_TRACK],
    /// The VCA faders themselves, applied on top of the track fader.
    vca_gain: [f32; MAX_VCA],
    /// The engine's sidechain keys, one level per source, refreshed once per
    /// block. A voice's duck reads this instead of knowing where audio lives.
    keys: [f32; KEY_COUNT],
    /// The instrument's sample scan: the one modulation of a sample window that
    /// has to run faster than a row.
    smp_lfo: Option<SmpLfo>,
    /// The native Sternmull source, or `None` for the Plaits voice.
    vector: Option<VectorModel>,
    /// The song tempo that drives the line-horizon transport ramp, and the
    /// shared ramp phase itself. It advances even between notes, so repeated
    /// notes continue the same drive instead of restarting it.
    vector_bpm: f32,
    vector_drive: f32,
}

impl Synth {
    pub fn new(sr: f32) -> Self {
        let dc_r = 1.0 - 2.0 * std::f32::consts::PI * 10.0 / sr;
        let amp = AmpSpec::default();
        let mut synth = Self {
            sr,
            voices: (0..VOICES).map(|_| Voice::new()).collect(),
            delays: DelayBank::default(),
            model: InstModel::default(),
            counter: 0,
            amp,
            att: 1.0 / (amp.a.max(0.0005) * sr),
            dec: 1.0 / (amp.d.max(0.001) * sr),
            sus: amp.s.clamp(0.0, 1.0),
            rel: 1.0 / (amp.r.max(0.001) * sr),
            dc_r,
            track_gain: [1.0; MAX_TRACK],
            track_voices: [1; MAX_TRACK],
            track_mono: [false; MAX_TRACK],
            last_hz: [0.0; MAX_TRACK],
            track_cents: [0.0; MAX_TRACK],
            track_vib: [(0.0, 0.0); MAX_TRACK],
            track_lfo: [0.0; MAX_TRACK],
            track_pan: [0.5; MAX_TRACK],
            track_pan_on: [false; MAX_TRACK],
            window_override: None,
            mod_spec: ModSpec::default(),
            mod_smooth: 1.0 - (-1.0 / (0.004 * sr)).exp(),
            send_level: [[0.0; MAX_RETURN]; MAX_TRACK],
            track_vca: [MAX_VCA; MAX_TRACK],
            vca_gain: [1.0; MAX_VCA],
            keys: [0.0; KEY_COUNT],
            smp_lfo: None,
            vector: None,
            vector_bpm: 120.0,
            vector_drive: 0.0,
        };
        // Every voice's Plaits engine is built here, on the thread that makes the
        // instrument, not on the first note: constructing one allocates its
        // buffers, and that must not happen inside the render callback.
        let model = synth.model;
        for v in synth.voices.iter_mut() {
            v.plaits = Some(Box::new(PlaitsNote::new(sr, model)));
        }
        synth
    }

    /// The level of every sidechain key for the coming block. The engine fills
    /// the table from what it rendered last, so a channel can key from a channel
    /// either side of it in the tree.
    pub fn set_keys(&mut self, keys: &[f32; KEY_COUNT]) {
        self.keys = *keys;
    }

    /// The instrument's sample LFO, or `None` for a still window. Notes already
    /// sounding follow it from the next block, which is what makes the window a
    /// destination rather than something a note decides once at launch.
    pub fn set_smp_lfo(&mut self, lfo: Option<SmpLfo>) {
        self.smp_lfo = lfo;
    }

    /// A live PaulStretch edit for one zone or clip. The voices started by that
    /// source update in place, so a stretch, effect or Freeze move is heard on
    /// the note or clip that is already sounding. `None` turns the stretcher
    /// off and lets the voice continue with the plain read head from where the
    /// stretcher had reached.
    pub fn set_paulstretch(&mut self, tag: &str, spec: Option<PaulStretchSpec>) {
        if tag.is_empty() {
            return;
        }
        let sr = self.sr;
        for v in self.voices.iter_mut() {
            if !v.active || !v.src || v.ps_tag != tag {
                continue;
            }
            match spec.as_ref() {
                Some(p) => {
                    if let Some(ps) = v.ps.as_mut() {
                        ps.set_spec(p, sr);
                    } else if let Some(sample) = v.smp.clone() {
                        if sample.frames() > 0 {
                            let mut input = v.ps_input();
                            if !input.loop_on {
                                input.start = v.pos.max(input.start).min((input.end - 1.0).max(input.start));
                            }
                            v.ps = Some(Box::new(PsVoice::new(p, sr, input)));
                        }
                    }
                }
                None => {
                    if let Some(ps) = v.ps.as_ref() {
                        v.pos = ps.position().clamp(v.start_f, v.end_f);
                    }
                    v.ps = None;
                }
            }
        }
    }

    /// A window move from a lane or a command byte: every sample voice this
    /// instrument is holding follows it now, and its future notes start there.
    pub fn set_window(&mut self, win: SampleWindow) {
        let win = win.clamped();
        self.window_override = Some(win);
        let sr = self.sr;
        for v in self.voices.iter_mut() {
            // Clips carry their own window and keep it, like their note launch.
            if v.active && v.src && v.trk < CLIP_TRACK {
                v.set_window(win, sr);
            }
        }
    }

    pub fn window_override(&self) -> Option<SampleWindow> {
        self.window_override
    }

    pub fn clear_window_override(&mut self) {
        self.window_override = None;
    }

    /// Set one track's pan, 0 left to 1 right. Every voice of that track,
    /// sounding now or started later, follows it.
    pub fn set_track_pan(&mut self, trk: usize, pan: f32) {
        if let Some(p) = self.track_pan.get_mut(trk) {
            *p = if pan.is_finite() { pan.clamp(0.0, 1.0) } else { 0.5 };
        }
        if let Some(on) = self.track_pan_on.get_mut(trk) {
            *on = true;
        }
    }

    /// Set the default pan of every track, used when an instrument loads its
    /// own pan and until a track gets a pan of its own.
    pub fn set_all_track_pan(&mut self, pan: f32) {
        let p = if pan.is_finite() { pan.clamp(0.0, 1.0) } else { 0.5 };
        self.track_pan = [p; MAX_TRACK];
        self.track_pan_on = [true; MAX_TRACK];
    }

    pub fn active(&self) -> bool {
        self.voices.iter().any(|v| v.active) || self.delays.active
    }

    /// A free voice, or the oldest one when all of them are busy.
    fn claim_voice(&mut self) -> usize {
        let mut slot = None;
        for i in 0..VOICES {
            if !self.voices[i].active {
                slot = Some(i);
                break;
            }
        }
        match slot {
            Some(i) => i,
            None => {
                let mut oldest = 0usize;
                for i in 1..VOICES {
                    if self.voices[i].age < self.voices[oldest].age {
                        oldest = i;
                    }
                }
                oldest
            }
        }
    }

    /// Set a voice up for a new note: envelope, pitch, and its insert stages.
    /// `filt` is the instrument's chain for this note, or `None` when nothing in
    /// it reaches the audio path.
    fn start_voice(
        &mut self,
        idx: usize,
        hz: f32,
        start_hz: f32,
        glide: f32,
        vel: f32,
        filt: Option<FilterChain>,
        trk: usize,
        gate: u64,
        amp_cut: Option<f32>,
    ) {
        self.counter += 1;
        let sr = self.sr;
        let v = &mut self.voices[idx];
        v.active = true;
        v.trk = trk;
        v.hz = start_hz;
        v.hz_start = start_hz;
        v.hz_target = hz;
        v.glide_total = if glide > 0.5 && (start_hz - hz).abs() > 0.0001 {
            glide
        } else {
            0.0
        };
        v.glide_left = v.glide_total;
        v.base_step = 0.0;
        v.vel = vel;
        v.vol_scale = 1.0;
        v.phase = 0.0;
        v.env = 0.0;
        v.stage = 0;
        v.amp_cut = amp_cut;
        let cutoff = amp_cut.unwrap_or(self.amp.cutoff);
        v.filt.set(sr, cutoff, self.amp.res);
        v.filt_r.set(sr, cutoff, self.amp.res);
        v.dc_x_r = 0.0;
        v.dc_y_r = 0.0;
        v.age = self.counter;
        v.stages.clear();
        v.stages_r.clear();
        v.gate = None;
        v.duck = None;
        v.src = false;
        v.smp = None;
        v.ps = None;
        v.ps_tag.clear();
        v.vector = None;
        v.note_gate = gate;
        // A note starts its modulators from the top: phases at zero, the
        // envelope at its attack, the random hold re-rolled.
        v.mods = ModVoice::default();
        if let Some(chain) = filt {
            for stage in &chain.stages {
                v.stages.push(Stage::new(*stage, sr));
                let right = Stage::new(*stage, sr);
                v.stages_r.push(right);
            }
            if let Some(gate) = chain.gate {
                v.gate = Some(Gate::new(gate, sr));
            }
            v.duck = chain.duck.filter(|d| d.key >= 0).map(|d| Duck::new(d, sr));
        }
    }

    /// Start an oscillator note.
    pub fn note_on(&mut self, hz: f32, vel: f32, filt: Option<FilterChain>, trk: usize) {
        self.note_on_gated(hz, vel, filt, trk, 0);
    }

    /// A note with an explicit gate token. The token is carried by its voice so
    /// the matching future off can release exactly this attack.
    pub fn note_on_gated(
        &mut self,
        hz: f32,
        vel: f32,
        filt: Option<FilterChain>,
        trk: usize,
        gate: u64,
    ) {
        self.note_on_gated_cut(hz, vel, filt, trk, gate, None);
    }

    /// A gated note with an optional Sound-filter cutoff for this voice only:
    /// a cutoff lane opens it so the lane's lowpass stage is the only filter.
    pub fn note_on_gated_cut(
        &mut self,
        hz: f32,
        vel: f32,
        filt: Option<FilterChain>,
        trk: usize,
        gate: u64,
        amp_cut: Option<f32>,
    ) {
        self.note_on_gated_cut_glide(hz, vel, filt, trk, gate, amp_cut, 0.0);
    }

    /// The pitch a gliding note starts from: the newest sounding voice on the
    /// track, or the last pitch the track played in this instrument. Without a
    /// previous pitch the note starts at its target.
    fn glide_start(&self, trk: usize, target: f32, glide: f32) -> f32 {
        if glide <= 0.5 || trk >= MAX_TRACK {
            return target;
        }
        let mut best_age = 0u64;
        let mut prev = 0.0f32;
        for v in self.voices.iter() {
            if v.active && v.trk == trk && v.stage < 3 && v.age >= best_age {
                best_age = v.age;
                prev = v.hz;
            }
        }
        if prev <= 0.0 {
            prev = self.last_hz.get(trk).copied().unwrap_or(0.0);
        }
        if prev > 0.0 && prev.is_finite() {
            prev
        } else {
            target
        }
    }

    /// A gated note that glides from the track's previous pitch to `hz` over
    /// `glide` frames.
    pub fn note_on_gated_cut_glide(
        &mut self,
        hz: f32,
        vel: f32,
        filt: Option<FilterChain>,
        trk: usize,
        gate: u64,
        amp_cut: Option<f32>,
        glide: f32,
    ) {
        let glide = if glide.is_finite() { glide.max(0.0) } else { 0.0 };
        let start_hz = self.glide_start(trk, hz, glide);
        let idx = self.claim_voice();
        self.limit_track(trk, idx);
        self.start_voice(idx, hz, start_hz, glide, vel, filt, trk, gate, amp_cut);
        if trk < MAX_TRACK {
            self.last_hz[trk] = hz;
        }
        let (model, vector, sr) = (self.model, self.vector, self.sr);
        if let Some(vector) = vector {
            let note = self.voices[idx]
                .vector
                .get_or_insert_with(|| Box::new(VectorNote::new(sr, vector)));
            note.restart(start_hz, vector);
        } else {
            let note = self.voices[idx]
                .plaits
                .get_or_insert_with(|| Box::new(PlaitsNote::new(sr, model)));
            note.restart(start_hz, model);
        }
    }

    /// Change the voice this instrument plays: which Plaits engine, and its three
    /// macros. Notes that are already sounding follow, so a live change is heard
    /// on them rather than only on the next note.
    pub fn set_model(&mut self, model: InstModel) {
        self.model = model.clamped();
        let model = self.model;
        for v in self.voices.iter_mut() {
            let active = v.active;
            if let Some(p) = v.plaits.as_mut() {
                if active {
                    p.apply(model);
                }
            }
        }
    }

    /// Switch the instrument's notes between the Plaits voice and a Sternmull
    /// vector source. Notes already sounding follow a new shape immediately; a
    /// shape turned off leaves those notes running until they are released, and
    /// the next note starts on Plaits.
    pub fn set_vector(&mut self, model: Option<VectorModel>) {
        self.vector = model;
        let model = model.map(|m| m.clamped());
        for v in self.voices.iter_mut() {
            if let (true, Some(note), Some(model)) = (v.active, v.vector.as_mut(), model) {
                note.apply(model);
            }
        }
    }

    /// The song tempo for line horizon's Drive ramp. The phase is shared, so a
    /// tempo change bends the ramp that is already running rather than jumping
    /// it back to the top.
    pub fn set_tempo(&mut self, bpm: f32) {
        if bpm.is_finite() {
            self.vector_bpm = bpm.clamp(20.0, 999.0);
        }
    }

    /// Start the ramp at the top of its cycle. Called with the transport, so a
    /// run always starts from the same edge instead of wherever it stopped.
    pub fn reset_transport(&mut self) {
        self.vector_drive = 0.0;
        // A new transport run must not start with the last one's echoes.
        self.delays.clear();
    }

    /// Place the ramp at the engine's transport phase before a segment. The
    /// engine owns the clock; the synth only interpolates it sample by sample.
    pub fn set_drive(&mut self, phase: f32) {
        self.vector_drive = phase.fract();
    }

    /// The instrument's modulation matrix. Held notes follow: the routes are
    /// read every block, so a depth moved in the matrix is heard on the note that
    /// is already sounding, not only on the next one.
    pub fn set_mod(&mut self, spec: ModSpec) {
        self.mod_spec = spec.clamped();
    }

    /// How many notes a track may hold at once.
    pub fn set_track_voices(&mut self, trk: usize, voices: usize) {
        if let Some(slot) = self.track_voices.get_mut(trk) {
            *slot = voices.max(1);
        }
    }

    /// A monophonic instrument keeps one voice on its track, whatever the
    /// track's voice count is.
    pub fn set_track_mono(&mut self, trk: usize, mono: bool) {
        if let Some(slot) = self.track_mono.get_mut(trk) {
            *slot = mono;
        }
    }

    /// Notes a track is holding, counting neither `keep` nor voices already in
    /// release — a releasing voice no longer occupies the track, which is what
    /// lets a new note land in its place.
    fn track_holding(&self, trk: usize, keep: usize) -> usize {
        let mut n = 0;
        for i in 0..VOICES {
            let v = &self.voices[i];
            if i != keep && v.active && v.trk == trk && v.stage < 3 {
                n += 1;
            }
        }
        n
    }

    /// Make room on a track for the note starting in `keep`. With one voice the
    /// note before it goes into release, as every tracker does; with a chord the
    /// oldest goes only once the track is full. The sequencer sends no off for a
    /// note that is being retriggered, so without this the sustain of a whole run
    /// stacked up into a chord on a mono track.
    fn limit_track(&mut self, trk: usize, keep: usize) {
        let limit = if self.track_mono.get(trk).copied().unwrap_or(false) {
            1
        } else {
            self.track_voices.get(trk).copied().unwrap_or(1).max(1)
        };
        let mut holding = self.track_holding(trk, keep);
        while holding >= limit {
            let mut oldest = usize::MAX;
            let mut age = u64::MAX;
            for i in 0..VOICES {
                let v = &self.voices[i];
                if i != keep && v.active && v.trk == trk && v.stage < 3 && v.age < age {
                    age = v.age;
                    oldest = i;
                }
            }
            if oldest == usize::MAX {
                break;
            }
            self.voices[oldest].stage = 3;
            holding -= 1;
        }
    }

    /// Release every voice one track is holding: a note-off, or a track muted or
    /// stopped, which must not touch the notes of the other tracks.
    pub fn release_track(&mut self, trk: usize) {
        for v in self.voices.iter_mut() {
            if v.active && v.trk == trk {
                v.stage = 3;
            }
        }
    }

    /// Release the voices of a track that belong to one gate. Gate 0 is the
    /// tracker's ordinary off and releases the track, whatever it holds.
    pub fn release_track_gate(&mut self, trk: usize, gate: u64) {
        for v in self.voices.iter_mut() {
            if v.active && v.trk == trk && (gate == 0 || v.note_gate == gate) {
                v.stage = 3;
            }
        }
    }

    /// Start a note that reads a sample. `sample` is `None` when the zone's
    /// buffer is not in the bank: the note is then silent, not a saw, which is
    /// what the browser engine does for an uncovered degree.
    pub fn note_on_sample(
        &mut self,
        hz: f32,
        vel: f32,
        filt: Option<FilterChain>,
        spec: &SampleSpec,
        sample: Option<Arc<SampleBuf>>,
        trk: usize,
    ) {
        self.note_on_sample_gated(hz, vel, filt, spec, sample, trk, 0);
    }

    pub fn note_on_sample_gated(
        &mut self,
        hz: f32,
        vel: f32,
        filt: Option<FilterChain>,
        spec: &SampleSpec,
        sample: Option<Arc<SampleBuf>>,
        trk: usize,
        gate: u64,
    ) {
        self.note_on_sample_gated_cut(hz, vel, filt, spec, sample, trk, gate, None);
    }

    pub fn note_on_sample_gated_cut(
        &mut self,
        hz: f32,
        vel: f32,
        filt: Option<FilterChain>,
        spec: &SampleSpec,
        sample: Option<Arc<SampleBuf>>,
        trk: usize,
        gate: u64,
        amp_cut: Option<f32>,
    ) {
        self.note_on_sample_gated_cut_glide(
            hz, vel, filt, spec, sample, trk, gate, amp_cut, 0.0,
        );
    }

    /// A sample note that glides over `glide` frames by scaling its read step.
    pub fn note_on_sample_gated_cut_glide(
        &mut self,
        hz: f32,
        vel: f32,
        filt: Option<FilterChain>,
        spec: &SampleSpec,
        sample: Option<Arc<SampleBuf>>,
        trk: usize,
        gate: u64,
        amp_cut: Option<f32>,
        glide: f32,
    ) {
        let glide = if glide.is_finite() { glide.max(0.0) } else { 0.0 };
        let start_hz = self.glide_start(trk, hz, glide);
        let idx = self.claim_voice();
        self.limit_track(trk, idx);
        self.start_voice(idx, hz, start_hz, glide, vel, filt, trk, gate, amp_cut);
        if trk < MAX_TRACK {
            self.last_hz[trk] = hz;
        }
        let sr = self.sr;
        self.voices[idx].start_sample(spec, sample, sr);
        self.voices[idx].base_step = self.voices[idx].step;
        let target = self.voices[idx].hz_target;
        if target > 0.0 {
            self.voices[idx].step *= self.voices[idx].hz / target;
        }
    }

    pub fn release_all(&mut self) {
        for v in self.voices.iter_mut() {
            if v.active {
                v.stage = 3;
            }
        }
    }

    pub fn kill_all(&mut self) {
        self.delays.clear();
        self.last_hz = [0.0; MAX_TRACK];
        self.track_cents = [0.0; MAX_TRACK];
        self.track_vib = [(0.0, 0.0); MAX_TRACK];
        self.track_lfo = [0.0; MAX_TRACK];
        for v in self.voices.iter_mut() {
            v.active = false;
            v.env = 0.0;
            // A stopped transport must not leave the next note ducked by a key
            // that stopped sounding.
            if let Some(duck) = v.duck.as_mut() {
                duck.reset();
            }
        }
    }

    /// Re-filter the notes that are already sounding, on a live knob move. The
    /// stages keep their state (and sweep phase) where the layout is unchanged,
    /// so the note that is playing glides to the new setting instead of clicking.
    /// The Sound card's envelope and filter. Rates are per sample, so a move is
    /// heard on the note that is holding rather than only on the next one.
    pub fn set_amp(&mut self, amp: AmpSpec) {
        self.amp = amp;
        let sr = self.sr;
        self.att = 1.0 / (amp.a.clamp(0.0005, 4.0) * sr);
        self.dec = 1.0 / (amp.d.clamp(0.001, 8.0) * sr);
        self.sus = amp.s.clamp(0.0, 1.0);
        self.rel = 1.0 / (amp.r.clamp(0.001, 8.0) * sr);
        for v in self.voices.iter_mut() {
            let cutoff = v.amp_cut.unwrap_or(amp.cutoff);
            v.filt.set(sr, cutoff, amp.res);
            v.filt_r.set(sr, cutoff, amp.res);
        }
    }

    pub fn set_chain(&mut self, chain: Option<FilterChain>) {
        let chain = chain.unwrap_or_default();
        let sr = self.sr;
        self.delays.set(&chain.stages, sr);
        for v in self.voices.iter_mut() {
            if !v.active {
                continue;
            }
            let old = std::mem::take(&mut v.stages);
            let old_r = std::mem::take(&mut v.stages_r);
            for (i, spec) in chain.stages.iter().enumerate() {
                let mut stage = Stage::new(*spec, sr);
                let mut right = Stage::new(*spec, sr);
                match old.get(i) {
                    Some(prev) if prev.kind == stage.kind => stage.carry_from(prev),
                    // A stage that was not there before fades in.
                    _ => stage.fade = 0.0,
                }
                match old_r.get(i) {
                    Some(prev) if prev.kind == right.kind => right.carry_from(prev),
                    _ => right.fade = 0.0,
                }
                v.stages.push(stage);
                v.stages_r.push(right);
            }
            match chain.gate {
                Some(spec) => match v.gate.as_mut() {
                    Some(gate) => gate.update(spec, sr),
                    None => {
                        let mut gate = Gate::new(spec, sr);
                        gate.gain = gate.target;
                        v.gate = Some(gate);
                    }
                },
                None => v.gate = None,
            }
            // A duck that is already running keeps the gain it has: a knob move
            // retunes the curve, it does not jump the level.
            let gain = v.duck.as_ref().map(|d| d.gain).unwrap_or(1.0);
            v.duck = chain.duck.filter(|d| d.key >= 0).map(|spec| {
                let mut duck = Duck::new(spec, sr);
                duck.gain = gain;
                duck
            });
        }
    }

    /// Pitch offset for one track, from FX 1/2/0/E. The voice keeps its own
    /// target pitch; the offset multiplies it when the block renders, so a
    /// slide moves the note that is already sounding.
    pub fn set_track_bend(&mut self, trk: usize, cents: f32) {
        if let Some(slot) = self.track_cents.get_mut(trk) {
            *slot = if cents.is_finite() { cents } else { 0.0 };
        }
    }

    /// Vibrato for one track, as FX 4xy asks for. A zero depth stops the LFO
    /// and returns its phase to the top.
    pub fn set_track_vib(&mut self, trk: usize, speed: f32, depth: f32) {
        if let Some(slot) = self.track_vib.get_mut(trk) {
            let s = if speed.is_finite() { speed.max(0.0) } else { 0.0 };
            let d = if depth.is_finite() { depth.max(0.0) } else { 0.0 };
            *slot = (s, d);
        }
        if let Some(phase) = self.track_lfo.get_mut(trk) {
            if !(depth > 0.0) {
                *phase = 0.0;
            }
        }
    }

    /// A live level for one track, from the volume column or a step effect. Each
    /// voice is scaled against its own velocity, so the note reaches the asked
    /// level instead of that level times a velocity it happened to start with.
    /// New voices start at 1 and are untouched: a held effect ends at the next
    /// note, which then has its own level from its own row.
    pub fn set_track_volume(&mut self, trk: usize, level: f32) {
        let level = level.clamp(0.0, 2.0);
        for v in self.voices.iter_mut() {
            if v.active && v.trk == trk {
                v.vol_scale = (level / v.vel.max(0.001)).clamp(0.0, 40.0);
            }
        }
    }

    /// Re-filter only the voices of one track: a step effect on a row with no
    /// note. The chain is the whole one the sequencer built for the track (the
    /// instrument's stages with the step's stage at the head), so the layout and
    /// the state carry are the live chain edit's, narrowed to one track.
    pub fn set_track_chain(&mut self, trk: usize, chain: Option<FilterChain>) {
        let chain = chain.unwrap_or_default();
        let sr = self.sr;
        for v in self.voices.iter_mut() {
            if !v.active || v.trk != trk {
                continue;
            }
            let old = std::mem::take(&mut v.stages);
            let old_r = std::mem::take(&mut v.stages_r);
            for (i, spec) in chain.stages.iter().enumerate() {
                let mut stage = Stage::new(*spec, sr);
                let mut right = Stage::new(*spec, sr);
                // The step stage is always the head, so index 0 is new and the
                // instrument's own stages keep their state one place back. A
                // carry by the same index would hand the step the first
                // instrument filter's history and shift every stage after it.
                if i == 0 {
                    stage.fade = 0.0;
                    right.fade = 0.0;
                } else {
                    match old.get(i - 1) {
                        Some(prev) if prev.kind == stage.kind => stage.carry_from(prev),
                        // A stage that was not there before fades in, as on a knob move.
                        _ => stage.fade = 0.0,
                    }
                    match old_r.get(i - 1) {
                        Some(prev) if prev.kind == right.kind => right.carry_from(prev),
                        _ => right.fade = 0.0,
                    }
                }
                v.stages.push(stage);
                v.stages_r.push(right);
            }
        }
    }

    /// One track's fader, clamped at zero in the same place the worklet clamps
    /// it, so both engines fall silent together at the bottom of the travel.
    pub fn set_track_gain(&mut self, trk: usize, gain: f32) {
        if let Some(g) = self.track_gain.get_mut(trk) {
            *g = gain.max(0.0);
        }
    }

    /// One track's fader. A plugin's audio is a single bus and cannot be split
    /// per track, so the bus of a plugin instrument follows the newest note's
    /// track — the same compromise keytrack makes with its pitch.
    pub fn track_fader(&self, trk: usize) -> f32 {
        self.track_gain.get(trk).copied().unwrap_or(1.0)
    }

    /// A track's fader with its VCA: the level its signal is tapped at for a
    /// send, and the level a plugin's single bus follows.
    pub fn track_level(&self, trk: usize) -> f32 {
        let vca = self.track_vca.get(trk).copied().unwrap_or(MAX_VCA);
        let g = if vca < MAX_VCA {
            self.vca_gain.get(vca).copied().unwrap_or(1.0)
        } else {
            1.0
        };
        self.track_fader(trk) * g.max(0.0)
    }

    /// One track's send to one return bus, post-fader. Zero closes it.
    pub fn set_send(&mut self, trk: usize, ret: usize, level: f32) {
        if let Some(levels) = self.send_level.get_mut(trk) {
            if let Some(slot) = levels.get_mut(ret) {
                *slot = level.clamp(0.0, 1.0);
            }
        }
    }

    pub fn send_level_of(&self, trk: usize, ret: usize) -> f32 {
        self.send_level
            .get(trk)
            .and_then(|levels| levels.get(ret))
            .copied()
            .unwrap_or(0.0)
    }

    /// Put a track's fader under a VCA, or take it out with `MAX_VCA`.
    pub fn set_vca(&mut self, trk: usize, vca: usize) {
        if let Some(slot) = self.track_vca.get_mut(trk) {
            *slot = if vca < MAX_VCA { vca } else { MAX_VCA };
        }
    }

    pub fn set_vca_gain(&mut self, vca: usize, gain: f32) {
        if let Some(slot) = self.vca_gain.get_mut(vca) {
            *slot = gain.max(0.0);
        }
    }

    /// Render with no sends tapped. Only the tests measure a synth on its own —
    /// playback always goes through the mixer's `render_sends` — so this does not
    /// ship.
    #[cfg(test)]
    pub fn render(&mut self, frames: usize, out_l: &mut [f32], out_r: &mut [f32]) {
        self.render_sends(frames, out_l, out_r, &mut [], 0);
    }

    /// Render, and tap every track's post-fader signal into its sends. `send` is
    /// one buffer per return, `stride` apart; empty when nothing is sent.
    pub fn render_sends(
        &mut self,
        frames: usize,
        out_l: &mut [f32],
        out_r: &mut [f32],
        send: &mut [f32],
        stride: usize,
    ) {
        let tapped = !send.is_empty();
        // Per-block chain update: the sweep moves and the gate steps here, once,
        // rather than paying for a tangent and a sine on every sample.
        let keys = self.keys;
        let lfo = self.smp_lfo;
        // The matrix, once per voice per block. Sources advance by the block's
        // own time; the depth targets are smoothed per sample below, so a
        // block-rate step does not become a zipper.
        let dt = frames as f32 / self.sr;
        let (base_cutoff, base_res) = (self.amp.cutoff, self.amp.res);
        let model = self.model;
        let spec = &self.mod_spec;
        // Track-level pitch effects: one multiplier per track for the whole
        // block, and the vibrato phase advanced by the block's own time.
        let mut track_pitch = [1.0f32; MAX_TRACK];
        let mut track_pan_gains = [(1.0f32, 1.0f32); MAX_TRACK];
        for trk in 0..MAX_TRACK {
            if self.track_pan_on[trk] {
                let p = self.track_pan[trk].clamp(0.0, 1.0) * std::f32::consts::FRAC_PI_2;
                track_pan_gains[trk] = (p.cos(), p.sin());
            }
            let (speed, depth) = self.track_vib[trk];
            let mut cents = self.track_cents[trk];
            if depth > 0.0 {
                let phase = self.track_lfo[trk] + speed * frames as f32 / self.sr;
                self.track_lfo[trk] = phase - phase.floor();
                cents += (self.track_lfo[trk] * std::f32::consts::TAU).sin() * depth;
            }
            if cents != 0.0 && cents.is_finite() {
                track_pitch[trk] = 2.0f32.powf(cents / 1200.0);
            }
        }
        self.delays.begin(frames);
        let delays = &mut self.delays;
        for v in self.voices.iter_mut() {
            if !v.active {
                continue;
            }
            if v.glide_left > 0.0 && v.glide_total > 0.0 {
                let remaining = (v.glide_left - frames as f32).max(0.0);
                let progress = 1.0 - remaining / v.glide_total;
                let ratio = (v.hz_target / v.hz_start).max(1e-6);
                v.hz = if remaining <= 0.0 {
                    v.hz_target
                } else {
                    v.hz_start * ratio.powf(progress)
                };
                v.glide_left = remaining;
                let vector = v.vector.is_some();
                if !vector {
                    if let Some(p) = v.plaits.as_mut() {
                        p.set_pitch(v.hz);
                    }
                }
                if let Some(note) = v.vector.as_mut() {
                    note.set_pitch(v.hz);
                }
                if v.smp.is_some() && v.hz_target > 0.0 {
                    v.step = v.base_step * v.hz / v.hz_target;
                }
            }
            // Track bend and vibrato multiply the voice's current pitch,
            // including any glide in progress. The oscillator, vector figure
            // and sample read step all follow the same effective frequency.
            let mul = track_pitch[v.trk.min(MAX_TRACK - 1)];
            let eff_hz = v.hz * mul;
            if v.vector.is_some() {
                if let Some(note) = v.vector.as_mut() {
                    note.set_pitch(eff_hz);
                }
            } else if let Some(p) = v.plaits.as_mut() {
                p.set_pitch(eff_hz);
            }
            if v.smp.is_some() && v.hz_target > 0.0 {
                v.step = v.base_step * eff_hz / v.hz_target;
            }
            let mut vals = [0.0f32; MOD_SRC_COUNT];
            let lfo2_oct = v.mods.lfo2_oct;
            for k in 0..MOD_SRC_COUNT {
                let src = spec.sources.get(k).copied().unwrap_or_default();
                let kind = if (src.kind as usize) < MOD_SRC_COUNT {
                    src.kind
                } else {
                    k as u8
                };
                vals[k] = if kind == 4 {
                    // Velocity is the note's own, and has no phase to advance.
                    if src.bipolar {
                        v.vel * 2.0 - 1.0
                    } else {
                        v.vel
                    }
                } else {
                    v.mods
                        .value(&src, kind, if k == 1 { lfo2_oct } else { 0.0 }, dt)
                };
            }
            let mut out = ModOut::default();
            for r in &spec.routes {
                if r.src < 0 || r.src as usize >= MOD_SRC_COUNT {
                    continue;
                }
                let mut depth = r.amount;
                if r.by >= 0 {
                    // A second source scales the depth: a modulator of a
                    // modulator, which is what `by` is for.
                    depth *= vals.get(r.by as usize).copied().unwrap_or(0.0);
                }
                let val = vals[r.src as usize] * depth;
                match r.dest {
                    MOD_CUTOFF => out.cutoff_oct += val * 5.0,
                    MOD_RESO => out.res += val,
                    MOD_LEVEL => out.level += val,
                    MOD_SAMPLE_START => out.start += val,
                    MOD_SAMPLE_END => out.end += val,
                    MOD_LFO2_RATE => out.lfo2_oct += val,
                    MOD_HARMONICS => out.harmonics += val,
                    MOD_TIMBRE => out.timbre += val,
                    MOD_MORPH => out.morph += val,
                    d if d >= MOD_VECTOR_SHAPE && d < MOD_VECTOR_SHAPE + 6 => {
                        out.shape[(d - MOD_VECTOR_SHAPE) as usize] += val;
                    }
                    d if d >= MOD_SEND && d < MOD_SEND + 4 => {
                        out.sends[(d - MOD_SEND) as usize] += val
                    }
                    _ => {}
                }
            }
            v.mods.level_target = (1.0 + out.level).clamp(0.0, 2.0);
            for r in 0..4 {
                v.mods.send_target[r] = (1.0 + out.sends[r]).clamp(0.0, 2.0);
            }
            // A LFO's own rate, moved by another source: bounded so a route
            // cannot ask for a rate the block rate could not follow.
            v.mods.lfo2_oct = out.lfo2_oct.clamp(-3.0, 3.0);
            // The voice's filter follows the matrix. Cutoff is in octaves, five
            // octaves at full depth, which spans the Sound card's own range.
            let cut_base = v.amp_cut.unwrap_or(base_cutoff);
            let cut = cut_base * 2.0f32.powf(out.cutoff_oct.clamp(-6.0, 6.0));
            let res = (base_res + out.res).clamp(0.0, 0.95);
            v.filt.set(self.sr, cut, res);
            // The oscillator's macros, when the matrix moves them. `apply` only
            // writes the patch, so a per-block call is cheap.
            if out.harmonics != 0.0 || out.timbre != 0.0 || out.morph != 0.0 {
                if let Some(p) = v.plaits.as_mut() {
                    let mut m = model;
                    m.harmonics = (model.harmonics + out.harmonics).clamp(0.0, 1.0);
                    m.timbre = (model.timbre + out.timbre).clamp(0.0, 1.0);
                    m.morph = (model.morph + out.morph).clamp(0.0, 1.0);
                    p.apply(m);
                }
            }
            // Shape controls are per note: a chord can draw six different
            // versions of the same figure, each moved by its own modulators.
            // Apply the block even when it is zero: a route that returns to
            // rest must put the figure back where the panel set it.
            if let Some(note) = v.vector.as_mut() {
                note.apply_modulation(out.shape);
            }
            // The sample scan, a block at a time: 256 frames of travel is smooth
            // enough for a window edge, and nothing per sample is worth paying
            // for a value that only moves the read head. The matrix's own window
            // nudges ride on the same call.
            v.advance_window(
                lfo,
                self.sr,
                frames,
                out.start.clamp(-1.0, 1.0),
                out.end.clamp(-1.0, 1.0),
            );
            let hz = eff_hz;
            for stage in v.stages.iter_mut() {
                stage.retune(self.sr, frames, hz);
            }
            for stage in v.stages_r.iter_mut() {
                stage.retune(self.sr, frames, hz);
            }
            if let Some(gate) = v.gate.as_mut() {
                gate.advance(self.sr, frames);
            }
            if let Some(duck) = v.duck.as_mut() {
                let level = keys.get(duck.key_index()).copied().unwrap_or(0.0);
                duck.set_key(level);
            }
        }
        // The faders, resolved once for the block: indexing an array per voice
        // per sample is cheap, but clamping sixteen of them there is not. A VCA
        // scales its members here, so a VCA move is heard on held notes too.
        let mut fader = [0.0f32; MAX_TRACK];
        for t in 0..MAX_TRACK {
            let vca = self.track_vca[t];
            let g = if vca < MAX_VCA {
                self.vca_gain[vca].max(0.0)
            } else {
                1.0
            };
            fader[t] = self.track_gain[t].max(0.0) * g;
        }
        let drive_inc = drive_step(self.vector_bpm, self.sr);
        for i in 0..frames {
            let drive = self.vector_drive;
            self.vector_drive = (self.vector_drive + drive_inc).fract();
            let mut l = 0.0f32;
            let mut r = 0.0f32;
            for v in self.voices.iter_mut() {
                if !v.active {
                    continue;
                }
                match v.stage {
                    0 => {
                        v.env += self.att;
                        if v.env >= 1.0 {
                            v.env = 1.0;
                            v.stage = 1;
                        }
                    }
                    1 => {
                        v.env -= self.dec;
                        if v.env <= self.sus {
                            v.env = self.sus;
                            v.stage = 2;
                        }
                    }
                    3 => {
                        v.env -= self.rel;
                        if v.env <= 0.0 {
                            v.env = 0.0;
                            v.active = false;
                            continue;
                        }
                    }
                    _ => {}
                }
                // A Sternmull vector voice is the one stereo source: its two
                // outputs are the figure's axes, so each side gets its own
                // filter, DC blocker and insert stages. Everything after this
                // branch (envelope, fader, sends) is shared with the mono path.
                let stereo = if let Some(note) = v.vector.as_mut() {
                    Some(note.next_frame(drive))
                } else {
                    None
                };
                if let Some((raw_l, raw_r)) = stereo {
                    let gl = v.filt.process(raw_l);
                    let gr = v.filt_r.process(raw_r);
                    let dl = gl - v.dc_x + self.dc_r * v.dc_y;
                    v.dc_x = gl;
                    v.dc_y = dl;
                    let dr = gr - v.dc_x_r + self.dc_r * v.dc_y_r;
                    v.dc_x_r = gr;
                    v.dc_y_r = dr;
                    let mut out_l = dl;
                    let mut out_r = dr;
                    let so = run_stages_at(&mut v.stages, &mut v.stages_r, out_l, out_r, delays, i);
                    out_l = so.l;
                    out_r = so.r;
                    if let Some(gate) = v.gate.as_mut() {
                        let g = gate.next();
                        out_l *= g;
                        out_r *= g;
                    }
                    if let Some(duck) = v.duck.as_mut() {
                        let g = duck.next();
                        out_l *= g;
                        out_r *= g;
                    }
                    let sm = self.mod_smooth;
                    v.mods.level += (v.mods.level_target - v.mods.level) * sm;
                    let tr = v.trk.min(MAX_TRACK - 1);
                    let level = v.env * v.vel * v.vol_scale * 0.22 * fader[tr] * v.mods.level;
                    let xl = out_l * level;
                    let xr = out_r * level;
                    if tapped {
                        let mono = (xl + xr) * 0.5;
                        for ret in 0..MAX_RETURN {
                            let level = self.send_level[tr][ret];
                            let mul = &mut v.mods.send_mul[ret];
                            *mul += (v.mods.send_target[ret] - *mul) * sm;
                            let level = level * *mul;
                            if level > 0.0 {
                                if let Some(dst) = send.get_mut(ret * stride + i) {
                                    *dst += mono * level;
                                }
                            }
                        }
                    }
                    let (pl, pr) = track_pan_gains[tr];
                    l += xl * pl;
                    r += xr * pr;
                    continue;
                }
                // A sample voice reads its buffer; an oscillator voice runs its
                // Plaits engine. A sample note with no buffer stays silent and
                // still follows its envelope.
                let (raw_l, raw_r) = if v.src {
                    // The zone's own trim, read when the note started: it trims
                    // the sample, not the track, so two zones in one stack can
                    // sit at different levels.
                    if v.ps.is_some() {
                        let Voice { smp, ps, .. } = v;
                        let (l, r, ended) = match (smp.as_ref(), ps.as_mut()) {
                            (Some(buf), Some(p)) => p.next_frame(buf),
                            _ => (0.0, 0.0, true),
                        };
                        if ended {
                            v.stage = 4;
                        }
                        (l * v.smp_gain, r * v.smp_gain)
                    } else {
                        let m = v.sample_out() * v.smp_gain;
                        (m, m)
                    }
                } else {
                    let raw = match v.plaits.as_mut() {
                        Some(p) => p.next_frame(),
                        None => 0.0,
                    };
                    let guarded = v.filt.process(raw);
                    // One-pole DC blocker at about 10 Hz, after the guard.
                    let dc = guarded - v.dc_x + self.dc_r * v.dc_y;
                    v.dc_x = guarded;
                    v.dc_y = dc;
                    (dc, dc)
                };
                // The insert chain: serial stages, with a kijambiya's three
                // channels summed side by side. The same path a sample takes.
                let so = run_stages_at(&mut v.stages, &mut v.stages_r, raw_l, raw_r, delays, i);
                let (mut out_l, mut out_r) = (so.l, so.r);
                if let Some(gate) = v.gate.as_mut() {
                    let g = gate.next();
                    out_l *= g;
                    out_r *= g;
                }
                // The sidechain, before the fader: the send tap below is
                // post-fader, so a ducked channel's sends go down with it.
                if let Some(duck) = v.duck.as_mut() {
                    let g = duck.next();
                    out_l *= g;
                    out_r *= g;
                }
                // The matrix's level and send depths, smoothed sample by sample.
                let sm = self.mod_smooth;
                v.mods.level += (v.mods.level_target - v.mods.level) * sm;
                let tr = v.trk.min(MAX_TRACK - 1);
                let level = v.env * v.vel * v.vol_scale * 0.22 * fader[tr] * v.mods.level;
                let xl = out_l * level;
                let xr = out_r * level;
                // Sends are post-fader and mono: the return decides where the
                // copy sits, so the track's own pan is not carried along.
                if tapped {
                    let x = (xl + xr) * 0.5;
                    for ret in 0..MAX_RETURN {
                        let level = self.send_level[tr][ret];
                        let mul = &mut v.mods.send_mul[ret];
                        *mul += (v.mods.send_target[ret] - *mul) * sm;
                        let level = level * *mul;
                        if level > 0.0 {
                            if let Some(dst) = send.get_mut(ret * stride + i) {
                                *dst += x * level;
                            }
                        }
                    }
                }
                let (pl, pr) = track_pan_gains[tr];
                l += xl * pl;
                r += xr * pr;
            }
            out_l[i] = l;
            out_r[i] = r;
        }
        self.delays.process_block(frames, out_l, out_r);
    }
}

/// The insert chain run over audio the host did not generate: a plugin's stereo
/// output. One stage set per channel — a filter has state, and the two sides of
/// a stereo pair must not share it — and one gate, because the kijambiya steps
/// the whole instrument, not each side.
///
/// It is the same `Stage` and `Gate` the internal synth runs, down to the 2 ms
/// fade-in of a stage and the 1.5 ms smoothing of the gate, so a Philtermangler
/// sounds the same on an AU as it does on the built-in voice.
pub struct ChainRunner {
    sr: f32,
    left: Vec<Stage>,
    right: Vec<Stage>,
    gate: Option<Gate>,
    delays: DelayBank,
    /// The pitch of the note sounding into the chain, which keytrack anchors on;
    /// 440 Hz until one arrives.
    note_hz: f32,
    /// The chain as last set, so a reset can rebuild it without waiting for
    /// another message.
    spec: Option<FilterChain>,
}

impl ChainRunner {
    pub fn new(sr: f32) -> Self {
        Self {
            sr,
            left: Vec::new(),
            right: Vec::new(),
            gate: None,
            delays: DelayBank::default(),
            note_hz: 440.0,
            spec: None,
        }
    }

    pub fn is_empty(&self) -> bool {
        self.left.is_empty() && self.gate.is_none()
    }

    /// Lay the chain out for the next block. State and sweep phase carry over for
    /// stages that sit in the same position with the same response, so a knob
    /// move on a plugin instrument glides like it does on the internal synth; a
    /// newly inserted stage fades in from its own input.
    pub fn set(&mut self, chain: Option<FilterChain>, sr: f32) {
        self.sr = sr;
        self.spec = chain.clone();
        let chain = chain.unwrap_or_default();
        self.delays.set(&chain.stages, sr);
        let mut new_left = Vec::with_capacity(chain.stages.len());
        let mut new_right = Vec::with_capacity(chain.stages.len());
        for (i, spec) in chain.stages.iter().enumerate() {
            let mut l = Stage::new(*spec, sr);
            let mut r = Stage::new(*spec, sr);
            match self.left.get(i) {
                Some(prev) if prev.kind == l.kind => {
                    l.carry_from(prev);
                    if let Some(prev_r) = self.right.get(i) {
                        r.carry_from(prev_r);
                    }
                }
                // A stage that was not there before fades in.
                _ => {
                    l.fade = 0.0;
                    r.fade = 0.0;
                }
            }
            new_left.push(l);
            new_right.push(r);
        }
        self.left = new_left;
        self.right = new_right;
        // Keytrack keeps the note it had: a knob move mid-note must not snap the
        // corner back to A440 until the next block arrives.
        let hz = self.note_hz;
        for st in self.left.iter_mut() {
            st.retune(sr, 0, hz);
        }
        for st in self.right.iter_mut() {
            st.retune(sr, 0, hz);
        }
        match chain.gate {
            Some(spec) => match self.gate.as_mut() {
                Some(gate) => gate.update(spec, sr),
                None => {
                    let mut gate = Gate::new(spec, sr);
                    gate.gain = gate.target;
                    self.gate = Some(gate);
                }
            },
            None => self.gate = None,
        }
    }

    /// Start the chain clean: filter state and gate position are dropped, so a
    /// stopped transport does not leave a plugin's audio mid-sweep or mid-gate.
    pub fn reset(&mut self) {
        let spec = self.spec.clone();
        self.left.clear();
        self.delays.clear();
        self.right.clear();
        self.gate = None;
        self.set(spec, self.sr);
    }

    /// Per-block work: move the sweeps and step the gate, once per block rather
    /// than once per sample. `hz` is the pitch of the note sounding into the
    /// chain, which keytrack follows on a plugin's audio just as it does on the
    /// built-in voice; 440 Hz is 1:1.
    pub fn prepare(&mut self, frames: usize, hz: f32) {
        self.note_hz = hz;
        for st in self.left.iter_mut() {
            st.retune(self.sr, frames, hz);
        }
        for st in self.right.iter_mut() {
            st.retune(self.sr, frames, hz);
        }
        if let Some(gate) = self.gate.as_mut() {
            gate.advance(self.sr, frames);
        }
    }

    /// One stereo frame through the chain.
    pub fn process(&mut self, l: f32, r: f32) -> (f32, f32) {
        self.delays.begin(1);
        let so = run_stages_at(&mut self.left, &mut self.right, l, r, &mut self.delays, 0);
        let (mut a, mut b) = (so.l, so.r);
        if let Some(gate) = self.gate.as_mut() {
            let g = gate.next();
            a *= g;
            b *= g;
        }
        self.delays.process_block(1, &mut [a], &mut [b]);
        (a, b)
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_glide_ramps_from_the_previous_pitch_to_the_target() {
        let mut s = Synth::new(48_000.0);
        let mut l = vec![0.0f32; 256];
        let mut r = vec![0.0f32; 256];
        s.note_on(220.0, 1.0, None, 0);
        s.render(256, &mut l, &mut r);
        s.note_on_gated_cut_glide(440.0, 1.0, None, 0, 0, None, 2400.0);
        let idx = (0..VOICES)
            .find(|&i| s.voices[i].active && s.voices[i].glide_total > 0.0)
            .expect("the gliding voice");
        assert!((s.voices[idx].hz - 220.0).abs() < 0.01);
        s.render(256, &mut l, &mut r);
        let mid = s.voices[idx].hz;
        assert!(mid > 230.0 && mid < 430.0, "mid-flight pitch {mid}");
        for _ in 0..12 {
            s.render(256, &mut l, &mut r);
        }
        assert!(
            (s.voices[idx].hz - 440.0).abs() < 0.01,
            "settled at {}",
            s.voices[idx].hz
        );
        assert_eq!(s.voices[idx].glide_left, 0.0);
    }

    #[test]
    fn a_mono_instrument_holds_one_voice_on_its_track() {
        let mut s = Synth::new(48_000.0);
        s.set_track_voices(0, 8);
        s.note_on(220.0, 1.0, None, 0);
        s.set_track_mono(0, true);
        s.note_on(330.0, 1.0, None, 0);
        let holding = (0..VOICES)
            .filter(|&i| s.voices[i].active && s.voices[i].trk == 0 && s.voices[i].stage < 3)
            .count();
        assert_eq!(holding, 1, "mono track held {holding} voices");
    }

    /// A note replacing another on the same track leaves one note holding the
    /// track and the old one releasing; a note on another track is untouched.
    #[test]
    fn a_note_on_the_same_track_releases_the_one_it_replaces() {
        let mut s = Synth::new(48000.0);
        s.note_on(220.0, 1.0, None, 3);
        s.note_on(330.0, 1.0, None, 3);
        let held = |s: &Synth, trk: usize| {
            s.voices
                .iter()
                .filter(|v| v.active && v.trk == trk && v.stage != 3)
                .count()
        };
        let releasing = s
            .voices
            .iter()
            .filter(|v| v.active && v.trk == 3 && v.stage == 3)
            .count();
        assert_eq!(held(&s, 3), 1);
        assert_eq!(releasing, 1);
        s.note_on(440.0, 1.0, None, 4);
        assert_eq!(held(&s, 3), 1);
        assert_eq!(held(&s, 4), 1);
    }

    fn rms_of(xs: &[f32]) -> f32 {
        (xs.iter().map(|v| (*v as f64) * (*v as f64)).sum::<f64>() / xs.len() as f64).sqrt() as f32
    }

    /// A matrix with one route, from one source slot.
    fn one_route(src_kind: u8, dest: u8, amount: f32) -> ModSpec {
        let mut sources = vec![ModSourceSpec::default(); MOD_SRC_COUNT];
        sources[0] = ModSourceSpec {
            kind: src_kind,
            wave: 0,
            rate: 6.0,
            a: 0.001,
            d: 0.2,
            s: 1.0,
            r: 0.2,
            smooth: 0.2,
            bipolar: true,
        };
        ModSpec {
            sources,
            routes: vec![ModRouteSpec {
                src: 0,
                dest,
                amount,
                by: -1,
            }],
        }
    }

    /// Block-by-block RMS of a held note, so a modulation is visible as movement.
    fn block_rms(synth: &mut Synth, blocks: usize) -> Vec<f32> {
        let mut l = vec![0.0f32; 512];
        let mut r = vec![0.0f32; 512];
        let mut out = Vec::with_capacity(blocks);
        for _ in 0..blocks {
            synth.render_sends(512, &mut l, &mut r, &mut [], 0);
            out.push(rms_of(&l));
        }
        out
    }

    fn steady_amp() -> AmpSpec {
        AmpSpec {
            a: 0.0005,
            d: 0.0005,
            s: 1.0,
            r: 0.3,
            cutoff: 16_000.0,
            res: 0.0,
        }
    }

    /// The matrix at Level: a LFO makes a held note breathe, and a route at zero
    /// depth leaves it exactly as flat as no matrix at all.
    #[test]
    fn a_level_route_makes_a_held_note_breathe() {
        let spread = |spec: ModSpec| {
            let mut s = Synth::new(48000.0);
            s.set_amp(steady_amp());
            s.set_mod(spec);
            s.note_on(220.0, 1.0, None, 0);
            let rms = block_rms(&mut s, 40);
            let min = rms.iter().cloned().fold(f32::MAX, f32::min);
            let max = rms.iter().cloned().fold(0.0f32, f32::max);
            (max - min) / (max.max(1e-6))
        };
        let still = spread(one_route(0, MOD_LEVEL, 0.0));
        let breathing = spread(one_route(0, MOD_LEVEL, 0.8));
        assert!(
            breathing > still * 2.0 + 0.2,
            "a level route should move the level much more than the engine's own motion: {still} vs {breathing}"
        );
    }

    /// The matrix at Filter cutoff: a full negative depth from velocity closes the
    /// filter, and the note comes out darker than the same note unmoved.
    #[test]
    fn a_cutoff_route_darkens_the_note() {
        // High-frequency energy: the mean of the sample-to-sample difference,
        // which collapses when the voice's lowpass closes.
        fn brightness(xs: &[f32]) -> f32 {
            xs.windows(2).map(|w| (w[1] - w[0]).abs()).sum::<f32>() / xs.len() as f32
        }
        let last_bright = |cutoff: f32, spec: Option<ModSpec>| {
            let mut s = Synth::new(48000.0);
            let mut amp = steady_amp();
            amp.cutoff = cutoff;
            s.set_amp(amp);
            if let Some(spec) = spec {
                s.set_mod(spec);
            }
            s.note_on(220.0, 1.0, None, 0);
            let mut l = vec![0.0f32; 512];
            let mut r = vec![0.0f32; 512];
            for _ in 0..8 {
                s.render_sends(512, &mut l, &mut r, &mut [], 0);
            }
            brightness(&l)
        };
        let bright = last_bright(16_000.0, None);
        // The same corner the card would set by hand: the matrix at full depth
        // from velocity is five octaves down, 16 kHz to 500 Hz.
        let dark = last_bright(500.0, None);
        let modded = last_bright(16_000.0, Some(one_route(4, MOD_CUTOFF, -1.0)));
        assert!(
            dark < bright * 0.9,
            "the card's own cutoff should darken the note: {bright} -> {dark}"
        );
        assert!(
            (modded - dark).abs() < (bright - dark) * 0.1,
            "cutoff modulation should reach the card's corner: open {bright},              card at 500 Hz {dark}, matrix at full depth {modded}"
        );
    }

    /// A cutoff lane opens the Sound filter for its own note only, so the lane's
    /// lowpass stage is the one filter on that note while ordinary notes keep
    /// the instrument cutoff.
    #[test]
    fn a_cutoff_lane_override_opens_only_that_voices_filter() {
        let brightness = |override_cut: Option<f32>| {
            let mut s = Synth::new(48000.0);
            let mut amp = steady_amp();
            amp.cutoff = 400.0;
            s.set_amp(amp);
            s.note_on_gated_cut(1760.0, 1.0, None, 0, 0, override_cut);
            let mut l = vec![0.0f32; 512];
            let mut r = vec![0.0f32; 512];
            s.render_sends(512, &mut l, &mut r, &mut [], 0);
            s.render_sends(512, &mut l, &mut r, &mut [], 0);
            l.windows(2).map(|w| (w[1] - w[0]).abs()).sum::<f32>() / l.len() as f32
        };
        let closed = brightness(None);
        let open = brightness(Some(20_000.0));
        assert!(
            open > closed * 2.0,
            "the voice override should open the filter: closed {closed}, open {open}"
        );
        // A live Sound-card move leaves an opened lane voice open.
        let mut s = Synth::new(48000.0);
        let mut amp = steady_amp();
        amp.cutoff = 400.0;
        s.set_amp(amp);
        s.note_on_gated_cut(1760.0, 1.0, None, 0, 0, Some(20_000.0));
        let mut l = vec![0.0f32; 512];
        let mut r = vec![0.0f32; 512];
        s.render_sends(512, &mut l, &mut r, &mut [], 0);
        s.set_amp(amp);
        s.render_sends(512, &mut l, &mut r, &mut [], 0);
        let after = l.windows(2).map(|w| (w[1] - w[0]).abs()).sum::<f32>() / l.len() as f32;
        assert!(
            after > closed * 2.0,
            "a live cutoff move should not close a lane voice: closed {closed}, after {after}"
        );
    }

    /// A route scaled by a second source is a modulator of a modulator: with the
    /// second source at zero the first moves nothing.
    #[test]
    fn a_route_scaled_by_another_source_can_be_held_still() {
        let mut spec = one_route(0, MOD_LEVEL, 0.8);
        spec.sources[1] = ModSourceSpec {
            kind: 4,
            bipolar: false,
            ..Default::default()
        };
        spec.routes[0].by = 1;
        let mut s = Synth::new(48000.0);
        s.set_amp(steady_amp());
        s.set_mod(spec);
        // Velocity 0 makes the scaling source 0, so the level route is scaled to
        // nothing and the note should be as steady as no matrix at all.
        s.note_on(220.0, 0.0, None, 0);
        let rms = block_rms(&mut s, 30);
        let max = rms.iter().cloned().fold(0.0f32, f32::max);
        let min = rms.iter().cloned().fold(f32::MAX, f32::min);
        assert!(
            max < 1e-6 || (max - min) / max < 0.05,
            "the route was not held still"
        );
    }

    /// A track with more than one voice holds a chord: the notes stay, up to the
    /// track's count, and only the oldest gives way when it is full.
    #[test]
    fn a_track_holds_a_chord_up_to_its_voice_count() {
        let mut s = Synth::new(48000.0);
        let held = |s: &Synth, trk: usize| {
            s.voices
                .iter()
                .filter(|v| v.active && v.trk == trk && v.stage != 3)
                .count()
        };
        s.set_track_voices(3, 3);
        s.note_on(220.0, 1.0, None, 3);
        s.note_on(277.18, 1.0, None, 3);
        s.note_on(329.63, 1.0, None, 3);
        assert_eq!(held(&s, 3), 3, "a three-voice track did not hold its triad");
        // A fourth note takes the oldest one's place, not the whole chord's.
        s.note_on(440.0, 1.0, None, 3);
        assert_eq!(
            held(&s, 3),
            3,
            "the chord grew past the track's voice count"
        );
        let oldest = s
            .voices
            .iter()
            .filter(|v| v.active && v.trk == 3 && v.stage == 3)
            .count();
        assert_eq!(oldest, 1, "one voice should have gone to release");
        // The track's own note-off releases the chord; another track is untouched.
        s.note_on(330.0, 1.0, None, 4);
        s.release_track(3);
        assert_eq!(held(&s, 3), 0);
        assert_eq!(held(&s, 4), 1);
    }

    #[test]
    fn an_off_releases_only_its_own_gate() {
        let mut s = Synth::new(48000.0);
        s.set_track_voices(7, 2);
        s.note_on_gated(220.0, 1.0, None, 7, 1);
        s.note_on_gated(330.0, 1.0, None, 7, 2);
        s.release_track_gate(7, 1);
        let sounding: Vec<u64> = s
            .voices
            .iter()
            .filter(|v| v.active && v.trk == 7 && v.stage != 3)
            .map(|v| v.note_gate)
            .collect();
        assert_eq!(sounding, vec![2], "the old gate released the new attack");
        s.release_track_gate(7, 2);
        assert!(
            s.voices
                .iter()
                .all(|v| !v.active || v.trk != 7 || v.stage == 3),
            "the matching gate did not release its voice"
        );
    }

    /// One voice is a classic tracker track: a new note still replaces the old.
    #[test]
    fn a_mono_track_still_replaces_its_note() {
        let mut s = Synth::new(48000.0);
        s.note_on(220.0, 1.0, None, 5);
        s.note_on(247.0, 1.0, None, 5);
        let held = s
            .voices
            .iter()
            .filter(|v| v.active && v.trk == 5 && v.stage != 3)
            .count();
        assert_eq!(held, 1, "a mono track held a chord");
    }

    #[test]
    fn a_duck_closes_on_its_key_and_opens_again() {
        let spec = DuckSpec {
            key: 0,
            threshold: 0.1,
            depth: 1.0,
            attack: 0.001,
            release: 0.05,
        };
        let mut duck = Duck::new(spec, 48_000.0);
        // A key under the threshold leaves the channel alone.
        duck.set_key(0.05);
        for _ in 0..4800 {
            duck.next();
        }
        assert!(
            (duck.lev() - 1.0).abs() < 1e-3,
            "quiet key ducked to {}",
            duck.lev()
        );
        // A key well over it closes the channel inside the attack.
        duck.set_key(0.8);
        for _ in 0..480 {
            duck.next();
        }
        assert!(duck.lev() < 0.1, "open key only reached {}", duck.lev());
        // And it opens again, not instantly: the release is what keeps a
        // sidechain from chattering between two busy sources.
        duck.set_key(0.0);
        let shut = duck.lev();
        for _ in 0..48 {
            duck.next();
        }
        let early = duck.lev();
        assert!(early > shut, "release did not open: {shut} → {early}");
        for _ in 0..9600 {
            duck.next();
        }
        assert!(duck.lev() > 0.95, "released only to {}", duck.lev());
    }

    #[test]
    fn half_depth_leaves_half_the_channel() {
        let spec = DuckSpec {
            key: 3,
            threshold: 0.0,
            depth: 0.5,
            attack: 0.0005,
            release: 0.01,
        };
        let mut duck = Duck::new(spec, 48_000.0);
        assert_eq!(
            duck.key_index(),
            3,
            "a duck follows the key it was built for"
        );
        duck.set_key(1.0);
        for _ in 0..96_000 {
            duck.next();
        }
        assert!((duck.lev() - 0.5).abs() < 0.01, "gain {}", duck.lev());
    }

    #[test]
    fn a_chain_with_only_a_duck_is_not_empty() {
        // The device carries no stages, so without this a chain of one
        // sidechain would be dropped on the way to the engine.
        let chain = FilterChain {
            duck: Some(DuckSpec {
                key: 2,
                ..Default::default()
            }),
            ..Default::default()
        };
        assert!(!chain.is_empty());
        assert!(FilterChain::default().is_empty());
    }

    /// A chain of stages and no gate, or `None` for an empty chain.
    fn chain_of(stages: Vec<FilterStage>, gate: Option<GateSpec>) -> Option<FilterChain> {
        let chain = FilterChain {
            stages,
            gate,
            duck: None,
            ..Default::default()
        };
        if chain.is_empty() {
            None
        } else {
            Some(chain)
        }
    }

    fn stage(kind: u8, cutoff: f32, res: f32) -> FilterStage {
        FilterStage {
            kind,
            cutoff,
            res,
            gain: 1.0,
            mix: 1.0,
            ..Default::default()
        }
    }

    fn lp(cutoff: f32, res: f32) -> Option<FilterChain> {
        chain_of(vec![stage(0, cutoff, res)], None)
    }

    /// RMS of `frames` of the synth, playing one note, steady part only.
    fn rms(spec: Option<FilterChain>, hz: f32, sr: f32) -> f32 {
        let mut s = Synth::new(sr);
        s.note_on(hz, 1.0, spec, 0);
        let n = 4096;
        let (mut l, mut r) = (vec![0.0; n], vec![0.0; n]);
        s.render(n, &mut l, &mut r);
        // Skip the attack/decay and measure the sustain.
        let tail = &l[n / 2..];
        (tail.iter().map(|v| v * v).sum::<f32>() / tail.len() as f32).sqrt()
    }

    #[test]
    fn a_note_without_a_device_is_unfiltered() {
        let plain = rms(None, 4_000.0, 48_000.0);
        let bypass = rms(lp(20_000.0, 0.0), 4_000.0, 48_000.0);
        // A 20 kHz lowpass at 48 kHz is above its own clamp, so it is nearly open.
        assert!(bypass > plain * 0.5, "{plain} → {bypass}");
    }

    #[test]
    fn a_lowpass_takes_the_highs_out_of_a_high_note() {
        let open = rms(None, 4_000.0, 48_000.0);
        let quiet = rms(lp(300.0, 0.2), 4_000.0, 48_000.0);
        assert!(
            quiet < open * 0.35,
            "4 kHz through 300 Hz: {open} → {quiet}"
        );
    }

    #[test]
    fn a_lowpass_leaves_a_low_note_alone() {
        let open = rms(None, 80.0, 48_000.0);
        let kept = rms(lp(300.0, 0.2), 80.0, 48_000.0);
        assert!(kept > open * 0.7, "80 Hz through 300 Hz: {open} → {kept}");
    }

    #[test]
    fn a_highpass_does_the_opposite() {
        let hp = chain_of(vec![stage(2, 2_000.0, 0.2)], None);
        let low_note = rms(hp.clone(), 80.0, 48_000.0);
        let high_note = rms(hp, 4_000.0, 48_000.0);
        assert!(
            low_note < high_note * 0.35,
            "80 Hz {low_note} vs 4 kHz {high_note}"
        );
    }

    #[test]
    fn a_bandpass_keeps_the_middle_and_both_ends_fall() {
        let bp = chain_of(vec![stage(1, 1_000.0, 0.5)], None);
        let low = rms(bp.clone(), 60.0, 48_000.0);
        let mid = rms(bp.clone(), 1_000.0, 48_000.0);
        let high = rms(bp, 8_000.0, 48_000.0);
        assert!(mid > low && mid > high, "low {low} mid {mid} high {high}");
    }

    #[test]
    fn the_filter_state_starts_clean_on_every_note() {
        // Two identical notes must measure the same: a stage that kept its last
        // state would ring differently the second time.
        let a = rms(lp(300.0, 0.2), 4_000.0, 48_000.0);
        let b = rms(lp(300.0, 0.2), 4_000.0, 48_000.0);
        assert!((a - b).abs() < 1e-6, "{a} vs {b}");
    }

    /// RMS of a sine through a chain, measured after it settles: the precise way
    /// to ask what one stage does at one frequency, without a saw's harmonics.
    fn tone_rms(stages: Vec<FilterStage>, hz: f32, sr: f32) -> f32 {
        let mut r = ChainRunner::new(sr);
        r.set(chain_of(stages, None), sr);
        let n = 8192;
        let mut out = vec![0.0; n];
        let mut ph = 0.0f32;
        for i in 0..n {
            if i % 128 == 0 {
                r.prepare(128, 440.0);
            }
            let x = (std::f32::consts::TAU * ph).sin() * 0.5;
            ph = (ph + hz / sr).fract();
            out[i] = r.process(x, x).0;
        }
        rms_slice(&out[n / 2..])
    }

    #[test]
    fn a_notch_cuts_its_corner_and_leaves_the_rest() {
        // The band-reject is the state-variable filter's other answer: the note
        // sitting on the corner nearly vanishes, one well above it does not.
        let plain = tone_rms(vec![], 1_000.0, 48_000.0);
        let at = tone_rms(vec![stage(3, 1_000.0, 0.2)], 1_000.0, 48_000.0);
        let above = tone_rms(vec![stage(3, 1_000.0, 0.2)], 4_000.0, 48_000.0);
        assert!(at < plain * 0.1, "on the corner {at} vs plain {plain}");
        assert!(
            above > plain * 0.9,
            "above the corner {above} vs plain {plain}"
        );
    }

    #[test]
    fn the_two_combs_ring_on_opposite_sets_of_teeth() {
        // A comb's teeth are one period of its corner apart. Positive feedback
        // reinforces the corner and its multiples; negative feedback reinforces
        // the half-way points and cancels the multiples.
        let plus_on = tone_rms(vec![stage(5, 500.0, 0.7)], 500.0, 48_000.0);
        let plus_between = tone_rms(vec![stage(5, 500.0, 0.7)], 750.0, 48_000.0);
        assert!(
            plus_on > plus_between * 2.0,
            "comb + did not favour its teeth: {plus_on} vs {plus_between}"
        );
        let minus_on = tone_rms(vec![stage(6, 500.0, 0.7)], 250.0, 48_000.0);
        let minus_off = tone_rms(vec![stage(6, 500.0, 0.7)], 500.0, 48_000.0);
        assert!(
            minus_on > minus_off * 2.0,
            "comb - did not favour its half-way teeth: {minus_on} vs {minus_off}"
        );
    }

    #[test]
    fn the_ladders_have_a_four_pole_slope_each_way() {
        let plain = tone_rms(vec![], 4_000.0, 48_000.0);
        let low_kept = tone_rms(vec![stage(7, 500.0, 0.2)], 80.0, 48_000.0);
        let low_cut = tone_rms(vec![stage(7, 500.0, 0.2)], 4_000.0, 48_000.0);
        assert!(
            low_cut < low_kept * 0.2,
            "ladder lowpass kept the highs: {low_cut} vs {low_kept}"
        );
        let high_kept = tone_rms(vec![stage(8, 500.0, 0.2)], 4_000.0, 48_000.0);
        let high_cut = tone_rms(vec![stage(8, 500.0, 0.2)], 80.0, 48_000.0);
        assert!(
            high_kept > high_cut * 3.0,
            "ladder highpass kept the lows: {high_kept} vs {high_cut}"
        );
        assert!(high_kept > plain * 0.5, "the highpass lost its passband");
    }

    #[test]
    fn a_peak_lifts_its_corner_without_cutting_anything_else() {
        let plain = tone_rms(vec![], 1_000.0, 48_000.0);
        let at = tone_rms(vec![stage(4, 1_000.0, 0.4)], 1_000.0, 48_000.0);
        let far = tone_rms(vec![stage(4, 1_000.0, 0.4)], 4_000.0, 48_000.0);
        assert!(at > plain * 1.2, "bell at its corner {at} vs plain {plain}");
        // Far from the corner a bell is unity, unlike a lowpass there.
        assert!(
            (far - plain).abs() < plain * 0.15,
            "bell away from its corner {far} vs {plain}"
        );
    }

    #[test]
    fn keytrack_keeps_the_corner_on_the_note() {
        let fixed = |hz: f32| rms(lp(600.0, 0.2), hz, 48_000.0);
        let tracked = |hz: f32| {
            let spec = FilterStage {
                track: 1.0,
                ..stage(0, 600.0, 0.2)
            };
            rms(chain_of(vec![spec], None), hz, 48_000.0)
        };
        let fixed_ratio = fixed(1_760.0) / fixed(110.0);
        let tracked_ratio = tracked(1_760.0) / tracked(110.0);
        // Without keytrack the high note is far quieter against the low one; with
        // it the corner travels with the note and the two land much closer.
        assert!(
            tracked_ratio > fixed_ratio * 1.35,
            "fixed {fixed_ratio} → tracked {tracked_ratio}"
        );
    }

    #[test]
    fn the_sound_card_envelope_is_the_one_that_plays() {
        // The panel's four envelope sliders used to reach nothing: the synth ran
        // a fixed 4 ms attack whatever they said. Measured 50 ms in, a long
        // attack has to be quieter than a short one, and the sustain has to be
        // the level it settles at.
        let level_after = |a: f32, frames: usize| {
            let mut s = Synth::new(48_000.0);
            s.set_amp(AmpSpec {
                a,
                d: 0.02,
                s: 0.25,
                r: 0.1,
                ..AmpSpec::default()
            });
            s.note_on(220.0, 1.0, None, 0);
            let (mut l, mut r) = (vec![0.0; frames], vec![0.0; frames]);
            s.render(frames, &mut l, &mut r);
            (l.iter().map(|x| x * x).sum::<f32>() / frames as f32).sqrt()
        };
        let fast = level_after(0.004, 2_400);
        let slow = level_after(0.400, 2_400);
        assert!(
            slow < fast * 0.4,
            "a 400 ms attack sounded as immediate as a 4 ms one: {slow} vs {fast}"
        );
        assert!(fast > 0.0, "the short attack made no sound at all");
    }

    #[test]
    fn the_sound_card_filter_darkens_the_voice() {
        let level = |cutoff: f32| {
            let mut s = Synth::new(48_000.0);
            s.set_amp(AmpSpec {
                cutoff,
                res: 0.3,
                ..AmpSpec::default()
            });
            s.note_on(1_760.0, 1.0, None, 0);
            let n = 4_800;
            let (mut l, mut r) = (vec![0.0; n], vec![0.0; n]);
            s.render(n, &mut l, &mut r);
            let tail = &l[n / 2..];
            (tail.iter().map(|x| x * x).sum::<f32>() / tail.len() as f32).sqrt()
        };
        let open = level(16_000.0);
        let dark = level(300.0);
        assert!(
            dark < open * 0.5,
            "a 300 Hz corner did not darken the voice: open {open}, dark {dark}"
        );
    }

    #[test]
    fn a_filter_envelope_opens_the_corner_on_each_note() {
        let env = StageEnv {
            a: 0.0005,
            d: 0.02,
            s: 0.0,
            r: 0.0,
            amt: 1.0,
        };
        let spec = FilterStage {
            env: Some(env),
            ..stage(0, 300.0, 0.3)
        };
        let mut s = Synth::new(48_000.0);
        s.note_on(2_000.0, 1.0, chain_of(vec![spec], None), 0);
        let n = 4096;
        let (mut l, mut r) = (vec![0.0; n], vec![0.0; n]);
        s.render(n, &mut l, &mut r);
        let early = rms_slice(&l[64..600]);
        let late = rms_slice(&l[n - 512..]);
        assert!(early > late * 2.0, "early {early} late {late}");
    }

    #[test]
    fn a_short_pattern_repeats_inside_the_bar() {
        let open_once = |len: u8| {
            let spec = StageGate {
                steps: 0b001,
                depth: 1.0,
                rate: 16.0,
                swing: 0.0,
                shift: 0,
                len,
                a: 0.0,
                d: 0.0,
                r: 0.0,
            };
            let mut gate = BandGate::new(spec, 48_000.0);
            let mut opened = 0;
            let mut was_open = gate.open;
            // A second of ten-millisecond blocks: sixteen steps at this rate.
            for _ in 0..100 {
                gate.retune(48_000.0, 480);
                if gate.open && !was_open {
                    opened += 1;
                }
                was_open = gate.open;
            }
            opened
        };
        // Every third step opens on a three-step pattern, once on sixteen.
        let short = open_once(3);
        let long = open_once(16);
        assert!(
            short >= 4 && short <= 8,
            "three-step pattern opened {short} steps"
        );
        assert!(long <= 2, "sixteen-step pattern opened {long} steps");
    }

    #[test]
    fn two_lowpasses_in_series_cut_more_than_one() {
        // The chain really is a chain: a second device is a second stage.
        let single = rms(lp(600.0, 0.2), 4_000.0, 48_000.0);
        let doubled = rms(
            chain_of(vec![stage(0, 600.0, 0.2), stage(0, 600.0, 0.2)], None),
            4_000.0,
            48_000.0,
        );
        assert!(doubled < single * 0.5, "one {single} vs two {doubled}");
    }

    #[test]
    fn a_parallel_group_sums_its_channels() {
        // Three stages with one group are three channels on one input, not a
        // chain: a constant through three unity lowpasses comes out three times
        // as loud, where a serial chain would still be about one.
        let spec = FilterStage {
            kind: 0,
            cutoff: 1_000.0,
            res: 0.1,
            gain: 1.0,
            mix: 1.0,
            group: 1,
            ..Default::default()
        };
        let mut left = vec![Stage::new(spec, 48_000.0); 3];
        let mut right = vec![Stage::new(spec, 48_000.0); 3];
        let mut out = run_stages(&mut left, &mut right, 1.0, 1.0);
        for _ in 0..4_800 {
            out = run_stages(&mut left, &mut right, 1.0, 1.0);
        }
        assert!(out.l > 1.5 && out.r > 1.5, "bank sum {} {}", out.l, out.r);
    }

    #[test]
    fn a_channel_pan_places_its_side_of_the_bank() {
        let spec = FilterStage {
            kind: 0,
            cutoff: 1_000.0,
            gain: 1.0,
            mix: 1.0,
            group: 7,
            pan: -1.0,
            ..Default::default()
        };
        let mut left = vec![Stage::new(spec, 48_000.0)];
        let mut right = vec![Stage::new(spec, 48_000.0)];
        let mut out = run_stages(&mut left, &mut right, 1.0, 1.0);
        for _ in 0..4_800 {
            out = run_stages(&mut left, &mut right, 1.0, 1.0);
        }
        assert!(out.l > 0.9, "left {}", out.l);
        assert!(out.r < 0.01, "right {}", out.r);
    }

    #[test]
    fn a_bank_takes_the_output_of_the_stage_before_it() {
        // A lowpass has already removed most of this DC; the bank's highpass
        // must see that filtered signal. If it reads the original chain input,
        // the highpass would have DC to remove and the result would be loud.
        let serial = FilterStage {
            kind: 0,
            cutoff: 200.0,
            res: 0.1,
            gain: 1.0,
            mix: 1.0,
            ..Default::default()
        };
        let bank = FilterStage {
            kind: 2,
            cutoff: 1_000.0,
            res: 0.1,
            gain: 1.0,
            mix: 1.0,
            group: 4,
            ..Default::default()
        };
        let mut left = vec![Stage::new(serial, 48_000.0), Stage::new(bank, 48_000.0)];
        let mut right = vec![Stage::new(serial, 48_000.0), Stage::new(bank, 48_000.0)];
        let mut out = run_stages(&mut left, &mut right, 1.0, 1.0);
        for _ in 0..4_800 {
            out = run_stages(&mut left, &mut right, 1.0, 1.0);
        }
        assert!(out.l.abs() < 0.05 && out.r.abs() < 0.05, "bank saw the wrong input: {} {}", out.l, out.r);
    }

    #[test]
    fn a_bank_applies_its_own_output_section() {
        // The bank's master belongs to the bank, so a gain of a quarter has to
        // be applied after its channels and before the next device.
        let spec = FilterStage {
            kind: 0,
            cutoff: 1_000.0,
            gain: 1.0,
            mix: 1.0,
            group: 9,
            bank_lead: true,
            out_master: 0.25,
            ..Default::default()
        };
        let mut left = vec![Stage::new(spec, 48_000.0)];
        let mut right = vec![Stage::new(spec, 48_000.0)];
        let mut out = run_stages(&mut left, &mut right, 1.0, 1.0);
        for _ in 0..4_800 {
            out = run_stages(&mut left, &mut right, 1.0, 1.0);
        }
        assert!(out.l > 0.1 && out.l < 0.3, "bank master {}", out.l);
    }

    #[test]
    fn two_banks_each_apply_their_own_master_in_order() {
        let bank = |group| FilterStage {
            kind: 0,
            cutoff: 1_000.0,
            gain: 1.0,
            mix: 1.0,
            group,
            bank_lead: true,
            out_master: 0.5,
            ..Default::default()
        };
        let mut left = vec![Stage::new(bank(1), 48_000.0), Stage::new(bank(2), 48_000.0)];
        let mut right = vec![Stage::new(bank(1), 48_000.0), Stage::new(bank(2), 48_000.0)];
        let mut out = run_stages(&mut left, &mut right, 1.0, 1.0);
        for _ in 0..4_800 {
            out = run_stages(&mut left, &mut right, 1.0, 1.0);
        }
        // Each bank halves the other's output; a shared master at the end would
        // have left this at a half instead of a quarter.
        assert!(out.l > 0.05 && out.l < 0.15, "two banks {}", out.l);
    }

    #[test]
    fn the_global_delay_returns_a_send_after_its_time() {
        let mut line = DelayLine::new(48_000.0, 0.01, 0.0, 0.0);
        let mut heard: f32 = 0.0;
        for i in 0..1_000 {
            let (l, _) = line.process(if i == 0 { 1.0 } else { 0.0 }, 0.0);
            heard = heard.max(l.abs());
        }
        assert!(heard > 0.01, "delay returned {heard}");
    }

    #[test]
    fn a_delay_tail_outlives_the_note_that_sent_it() {
        let spec = FilterStage {
            group: 7,
            bank_lead: true,
            out_delay_time: 0.01,
            out_delay_feedback: 0.5,
            ..Default::default()
        };
        let mut bank = DelayBank::default();
        bank.set(&[spec], 48_000.0);
        bank.begin(1);
        bank.add(7, 0, 1.0, 1.0);
        let (mut l, mut r) = ([0.0f32], [0.0f32]);
        bank.process_block(1, &mut l, &mut r);
        let mut heard: f32 = 0.0;
        // The voice has stopped; the line keeps running with no new send.
        for _ in 0..1_000 {
            bank.begin(1);
            let (mut l, mut r) = ([0.0f32], [0.0f32]);
            bank.process_block(1, &mut l, &mut r);
            heard = heard.max(l[0].abs()).max(r[0].abs());
        }
        assert!(heard > 0.01, "tail returned {heard}");
    }

    #[test]
    fn a_delay_bank_keeps_the_engine_awake_until_its_tail_drains() {
        let spec = FilterStage {
            group: 8,
            bank_lead: true,
            out_delay_time: 0.001,
            out_delay_feedback: 0.0,
            ..Default::default()
        };
        let mut bank = DelayBank::default();
        bank.set(&[spec], 48_000.0);
        bank.begin(1);
        bank.add(8, 0, 1.0, 1.0);
        let (mut l, mut r) = ([0.0f32], [0.0f32]);
        bank.process_block(1, &mut l, &mut r);
        assert!(bank.active, "the bank slept before its return");
        for _ in 0..2_000 {
            bank.begin(1);
            let (mut l, mut r) = ([0.0f32], [0.0f32]);
            bank.process_block(1, &mut l, &mut r);
        }
        assert!(!bank.active, "the bank stayed awake after an empty line");
    }

    #[test]
    fn a_synth_stays_active_for_a_tail_after_its_last_note() {
        let mut s = Synth::new(48_000.0);
        let chain = FilterChain {
            stages: vec![FilterStage {
                group: 3,
                bank_lead: true,
                send: 1.0,
                out_delay_time: 0.01,
                out_delay_feedback: 0.5,
                ..Default::default()
            }],
            ..Default::default()
        };
        s.set_chain(Some(chain.clone()));
        s.note_on(220.0, 1.0, Some(chain), 0);
        let mut l = [0.0f32; 240];
        let mut r = [0.0f32; 240];
        s.render(240, &mut l, &mut r);
        for v in s.voices.iter_mut() {
            v.active = false;
        }
        assert!(s.active(), "the synth slept before its delay return");
        let mut heard = 0.0f32;
        for _ in 0..20 {
            let mut l = [0.0f32; 240];
            let mut r = [0.0f32; 240];
            s.render(240, &mut l, &mut r);
            heard = heard.max(l.iter().fold(0.0, |m, x| m.max(x.abs())));
        }
        assert!(heard > 0.001, "the tail was silent: {heard}");
    }

    /// RMS of a slice, for measurements taken part-way through a note.
    fn rms_slice(x: &[f32]) -> f32 {
        (x.iter().map(|v| v * v).sum::<f32>() / x.len().max(1) as f32).sqrt()
    }

    #[test]
    fn a_step_volume_reaches_a_note_that_is_already_sounding() {
        // The volume column and the A effect are levels of the track, not only
        // of the next attack: a note that is holding has to follow them, and the
        // upper half of the byte has to reach 200%.
        let mut s = Synth::new(48_000.0);
        s.note_on(440.0, 1.0, None, 0);
        let n = 2048;
        let (mut l, mut r) = (vec![0.0; n], vec![0.0; n]);
        s.render(n, &mut l, &mut r);
        let full = rms_slice(&l[n / 2..]);
        s.set_track_volume(0, 0.5);
        s.render(n, &mut l, &mut r);
        let half = rms_slice(&l[n / 2..]);
        assert!((half - full * 0.5).abs() < full * 0.15, "full {full} half {half}");
        s.set_track_volume(0, 2.0);
        s.render(n, &mut l, &mut r);
        let loud = rms_slice(&l[n / 2..]);
        assert!(loud > full * 1.5, "full {full} loud {loud}");
        // A new note starts at its own level, whatever the old one held.
        for v in s.voices.iter_mut() {
            v.active = false;
        }
        s.note_on(440.0, 1.0, None, 0);
        s.render(n, &mut l, &mut r);
        let fresh = rms_slice(&l[n / 2..]);
        assert!((fresh - full).abs() < full * 0.2, "full {full} fresh {fresh}");
    }

    #[test]
    fn track_bend_and_vibrato_move_the_built_in_voice() {
        let sine = InstModel {
            engine: 13,
            harmonics: 0.0,
            timbre: 0.0,
            morph: 0.0,
            aux: 0.0,
            decay: 0.5,
            colour: 0.5,
        };
        let run = |bend: f32, vib: Option<(f32, f32)>| -> Vec<f32> {
            let mut s = Synth::new(SR);
            s.set_model(sine);
            s.set_amp(AmpSpec {
                a: 0.001,
                d: 0.01,
                s: 1.0,
                r: 3.0,
                cutoff: 16_000.0,
                res: 0.0,
            });
            s.note_on(440.0, 1.0, None, 0);
            s.set_track_bend(0, bend);
            if let Some((speed, depth)) = vib {
                s.set_track_vib(0, speed, depth);
            }
            let mut out = Vec::new();
            let (mut l, mut r) = (vec![0.0f32; 256], vec![0.0f32; 256]);
            for _ in 0..80 {
                s.render(256, &mut l, &mut r);
                out.extend_from_slice(&l);
            }
            out
        };
        let base = run(0.0, None);
        let fb = freq_of(&base[4096..]);
        assert!((fb - 440.0).abs() < 15.0, "base pitch {fb}");
        let up = run(700.0, None);
        let fu = freq_of(&up[4096..]);
        let want_up = 440.0 * 2.0f32.powf(700.0 / 1200.0);
        assert!((fu - want_up).abs() < want_up * 0.05, "bent up {fu} want {want_up}");
        let down = run(-700.0, None);
        let fd = freq_of(&down[4096..]);
        let want_down = 440.0 * 2.0f32.powf(-700.0 / 1200.0);
        assert!((fd - want_down).abs() < want_down * 0.05, "bent down {fd} want {want_down}");
        // Vibrato swings the same voice around A440 while the note holds.
        let vib = run(0.0, Some((8.0, 100.0)));
        let (mut lo, mut hi) = (f32::INFINITY, 0.0f32);
        let w = 4096usize;
        let mut i = 4096usize;
        while i + w <= vib.len() {
            let f = freq_of(&vib[i..i + w]);
            lo = lo.min(f);
            hi = hi.max(f);
            i += 2048;
        }
        assert!(hi - lo > 15.0, "vibrato stayed flat at {lo}..{hi} Hz");
    }

    #[test]
    fn a_track_step_filter_reaches_only_its_track() {
        let mut s = Synth::new(48_000.0);
        s.note_on(4_000.0, 1.0, None, 0);
        let n = 2048;
        let (mut l, mut r) = (vec![0.0; n], vec![0.0; n]);
        s.render(n, &mut l, &mut r);
        let before = rms_slice(&l[n / 2..]);
        s.set_track_chain(0, lp(300.0, 0.2));
        s.render(n, &mut l, &mut r);
        let filtered = rms_slice(&l[n / 2..]);
        assert!(filtered < before * 0.5, "before {before} filtered {filtered}");
        // A step filter on one track must not silence another track's note. The
        // same 4 kHz tone is used, so a leak would cut it by more than half, as
        // it did on track 0; the envelope's own decay stays well above that.
        let mut s = Synth::new(48_000.0);
        s.note_on(4_000.0, 1.0, None, 1);
        s.render(n, &mut l, &mut r);
        let dry = rms_slice(&l[n / 2..]);
        s.set_track_chain(0, lp(300.0, 0.2));
        s.render(n, &mut l, &mut r);
        let other = rms_slice(&l[n / 2..]);
        assert!(other > dry * 0.6, "dry {dry} other {other}");
    }

    #[test]
    fn a_step_level_can_exceed_one() {
        let mut s = Synth::new(48_000.0);
        s.note_on(220.0, 1.0, None, 0);
        s.set_track_volume(0, 2.0);
        assert!((s.voices[0].vol_scale - 2.0).abs() < 1e-4);
    }

    #[test]
    fn a_live_chain_edit_reaches_a_note_that_is_already_sounding() {
        // The note starts unfiltered. Turning a lowpass on mid-note has to take
        // effect on that same note, not only on the next one.
        let mut s = Synth::new(48_000.0);
        s.note_on(4_000.0, 1.0, None, 0);
        let n = 2048;
        let (mut l, mut r) = (vec![0.0; n], vec![0.0; n]);
        s.render(n, &mut l, &mut r);
        let before = rms_slice(&l[n / 2..]);
        s.set_chain(lp(300.0, 0.2));
        s.render(n, &mut l, &mut r);
        let after = rms_slice(&l[n / 2..]);
        assert!(after < before * 0.4, "dry {before} → live-filtered {after}");
        // A note started with the same chain measures the same, so the live path
        // is not a different sound from the one the knobs promise.
        let fresh = rms(lp(300.0, 0.2), 4_000.0, 48_000.0);
        assert!(
            (after - fresh).abs() < fresh * 0.5,
            "live {after} vs fresh {fresh}"
        );
    }

    #[test]
    fn a_live_chain_edit_does_not_click() {
        // Filter state carries across the edit, so the block after the change is
        // no more jumpy than the block before it.
        let mut s = Synth::new(48_000.0);
        s.note_on(220.0, 1.0, None, 0);
        let n = 256;
        let (mut l, mut r) = (vec![0.0; n], vec![0.0; n]);
        let span = |x: &[f32]| {
            x.windows(2)
                .map(|w| (w[1] - w[0]).abs())
                .fold(0.0f32, f32::max)
        };
        for _ in 0..8 {
            s.render(n, &mut l, &mut r);
        }
        let steady = span(&l);
        s.set_chain(lp(600.0, 0.2));
        s.render(n, &mut l, &mut r);
        let moved = span(&l);
        assert!(moved <= steady * 3.0, "before {steady} after {moved}");
    }

    #[test]
    fn a_live_chain_edit_can_switch_the_chain_off() {
        // Removing the device mid-note puts the voice back to unfiltered, on the
        // same note.
        let mut s = Synth::new(48_000.0);
        s.note_on(4_000.0, 1.0, lp(300.0, 0.2), 0);
        let n = 2048;
        let (mut l, mut r) = (vec![0.0; n], vec![0.0; n]);
        s.render(n, &mut l, &mut r);
        let filtered = rms_slice(&l[n / 2..]);
        s.set_chain(None);
        s.render(n, &mut l, &mut r);
        let open = rms_slice(&l[n / 2..]);
        assert!(open > filtered * 2.0, "filtered {filtered} → open {open}");
    }

    #[test]
    fn three_bands_and_a_gate_do_not_blow_up() {
        // The kijambiya as the UI builds it: three swept bands, then a gate.
        let stages = [260.0, 900.0, 2600.0]
            .iter()
            .enumerate()
            .map(|(i, fc)| FilterStage {
                kind: 1,
                cutoff: *fc,
                res: 0.4,
                lfo: 0.5,
                rate: 8.0,
                phase: i as f32 / 3.0,
                gain: 2.2,
                ..Default::default()
            })
            .collect();
        let gate = GateSpec {
            rate: 8.0,
            depth: 1.0,
            // Step 0 open: a note now starts on the pattern's own step, so a
            // pattern whose first step is shut opens silent, as the worklet does.
            steps: 0b1010_1011,
            ..Default::default()
        };
        let chain = chain_of(stages, Some(gate));
        let v = rms(chain, 440.0, 48_000.0);
        assert!(v.is_finite() && v > 0.0 && v < 10.0, "{v}");
    }

    #[test]
    fn a_closed_gate_silences_the_note() {
        // Every step shut: the gate has nothing to open, so almost nothing gets
        // through once the 1.5 ms smoothing has settled.
        // 200 steps a second, so the first boundary lands well inside the 4096
        // frames the measurement covers.
        let gate = GateSpec {
            rate: 200.0,
            depth: 1.0,
            steps: 0,
            ..Default::default()
        };
        let open = rms(lp(6_000.0, 0.2), 440.0, 48_000.0);
        let shut = rms(
            chain_of(vec![stage(0, 6_000.0, 0.2)], Some(gate)),
            440.0,
            48_000.0,
        );
        assert!(shut < open * 0.2, "open {open} vs shut {shut}");
    }

    /// RMS of a window of a note rendered in 128-frame blocks, the way the audio
    /// callback runs it, so the gate steps per block as it does live.
    fn rms_window(spec: Option<FilterChain>, from: usize, to: usize) -> f32 {
        let mut s = Synth::new(48_000.0);
        s.note_on(440.0, 1.0, spec, 0);
        let n = to;
        let (mut l, mut r) = (vec![0.0; n], vec![0.0; n]);
        for start in (0..n).step_by(128) {
            let end = (start + 128).min(n);
            s.render(end - start, &mut l[start..end], &mut r[start..end]);
        }
        rms_slice(&l[from..to])
    }

    #[test]
    fn drive_saturates_and_mix_passes_the_dry_signal() {
        // The same lowpass three ways: plain, driven hard, and fully dry.
        let plain = rms(lp(600.0, 0.6), 440.0, 48_000.0);
        let mut hot = stage(0, 600.0, 0.6);
        hot.drive = 1.0;
        let driven = rms(chain_of(vec![hot], None), 440.0, 48_000.0);
        let mut dry = stage(0, 600.0, 0.6);
        dry.mix = 0.0;
        let through = rms(chain_of(vec![dry], None), 440.0, 48_000.0);
        let open = rms(None, 440.0, 48_000.0);
        assert!(
            (driven - plain).abs() > plain * 0.02,
            "drive changed nothing: {plain} vs {driven}"
        );
        assert!(
            (through - open).abs() < open * 0.02,
            "mix 0 is not the dry signal: {open} vs {through}"
        );
    }

    #[test]
    fn smooth_ramps_the_gate_where_a_hard_one_cuts() {
        // Step 0 shut, step 1 open at 0.25 s (four steps a second). Just after it
        // opens, a hard gate is through and a 90 ms ramp is still coming up.
        let gate = |smooth: f32| {
            chain_of(
                vec![stage(0, 6_000.0, 0.2)],
                Some(GateSpec {
                    rate: 4.0,
                    depth: 1.0,
                    steps: 0b10,
                    smooth,
                    ..Default::default()
                }),
            )
        };
        let hard = rms_window(gate(0.0), 12_100, 14_400);
        let soft = rms_window(gate(1.0), 12_100, 14_400);
        assert!(soft < hard * 0.6, "hard {hard} soft {soft}");
    }

    #[test]
    fn swing_holds_the_offbeat_step_back() {
        // Step 0 open, step 1 shut. Without swing the gate closes at 0.25 s;
        // with it the shut step starts a hundred milliseconds later.
        let gate = |swing: f32| {
            chain_of(
                vec![stage(0, 6_000.0, 0.2)],
                Some(GateSpec {
                    rate: 4.0,
                    depth: 1.0,
                    steps: 0b01,
                    swing,
                    ..Default::default()
                }),
            )
        };
        let straight = rms_window(gate(0.0), 12_100, 14_000);
        let swung = rms_window(gate(0.4), 12_100, 14_000);
        assert!(swung > straight * 1.5, "straight {straight} swung {swung}");
    }

    /// A stage with a gate of its own, as the kijambiya sends one per band.
    fn gated_stage(cutoff: f32, gate: StageGate) -> FilterStage {
        FilterStage {
            kind: 0,
            cutoff,
            res: 0.2,
            gain: 1.0,
            mix: 1.0,
            gate: Some(gate),
            ..Default::default()
        }
    }

    #[test]
    fn each_band_runs_its_own_gate() {
        // Step 0 shut, step 1 open, four steps a second: silence, then sound.
        let gate = StageGate {
            steps: 0b10,
            depth: 1.0,
            rate: 4.0,
            a: 0.001,
            r: 0.001,
            ..Default::default()
        };
        let chain = chain_of(vec![gated_stage(6_000.0, gate)], None);
        let shut = rms_window(chain.clone(), 200, 2_000);
        let open = rms_window(chain, 12_900, 14_400);
        assert!(shut < 1e-4, "the first step is not shut: {shut}");
        assert!(open > 0.01, "the second step is not open: {open}");
    }

    #[test]
    fn the_band_attack_fades_the_gate_in() {
        let gate = |a: f32| StageGate {
            steps: 0xffff,
            depth: 1.0,
            rate: 4.0,
            a,
            r: 0.001,
            ..Default::default()
        };
        // The same fifty milliseconds, an instant attack against a 200 ms one.
        let fast = rms_window(
            chain_of(vec![gated_stage(6_000.0, gate(0.0))], None),
            2_400,
            4_800,
        );
        let slow = rms_window(
            chain_of(vec![gated_stage(6_000.0, gate(0.2))], None),
            2_400,
            4_800,
        );
        assert!(slow < fast * 0.5, "fast {fast} slow {slow}");
    }

    #[test]
    fn decay_shortens_the_band_where_hold_stays_open() {
        let gate = |d: f32| StageGate {
            steps: 0xffff,
            depth: 1.0,
            rate: 4.0,
            a: 0.001,
            d,
            r: 0.001,
            ..Default::default()
        };
        let held = rms_window(
            chain_of(vec![gated_stage(6_000.0, gate(0.0))], None),
            9_600,
            11_000,
        );
        let plucked = rms_window(
            chain_of(vec![gated_stage(6_000.0, gate(0.02))], None),
            9_600,
            11_000,
        );
        assert!(held > plucked * 2.0, "held {held} plucked {plucked}");
    }

    #[test]
    fn shift_moves_the_band_pattern() {
        // Step 0 open, step 1 shut. Shift +1 plays the shut step first, so the
        // note starts silent and opens a step later.
        let gate = |shift: i32| StageGate {
            steps: 0b01,
            depth: 1.0,
            rate: 4.0,
            shift,
            a: 0.001,
            r: 0.001,
            ..Default::default()
        };
        let straight = rms_window(
            chain_of(vec![gated_stage(6_000.0, gate(0))], None),
            200,
            2_000,
        );
        let shifted = rms_window(
            chain_of(vec![gated_stage(6_000.0, gate(1))], None),
            200,
            2_000,
        );
        assert!(
            straight > 0.01 && shifted < 1e-4,
            "straight {straight} shifted {shifted}"
        );
    }

    #[test]
    fn a_band_with_its_filter_off_still_passes() {
        let open = FilterStage {
            kind: 0,
            cutoff: 300.0,
            res: 0.2,
            gain: 1.0,
            mix: 1.0,
            bypass: true,
            ..Default::default()
        };
        let closed = FilterStage {
            kind: 0,
            cutoff: 300.0,
            res: 0.2,
            gain: 1.0,
            mix: 1.0,
            ..Default::default()
        };
        let through = rms(chain_of(vec![open], None), 440.0, 48_000.0);
        let filtered = rms(chain_of(vec![closed], None), 440.0, 48_000.0);
        // The oscillator's energy sits mostly in a few low partials, so a closed
        // filter takes a smaller share of it than it did of the old raw saw.
        assert!(
            through > filtered * 1.1,
            "bypass {through} filter {filtered}"
        );
    }

    #[test]
    fn the_gate_counts_to_sixteen_not_eight() {
        // Only the thirteenth step is open. A gate that wrapped at eight would
        // never reach it and the note would stay shut for good. The gate is
        // stepped once per block, so this renders in small blocks like the
        // audio callback rather than one long one.
        let chain = chain_of(
            vec![stage(0, 6_000.0, 0.2)],
            Some(GateSpec {
                rate: 200.0,
                depth: 1.0,
                steps: 1 << 12,
                ..Default::default()
            }),
        );
        let mut s = Synth::new(48_000.0);
        s.note_on(440.0, 1.0, chain, 0);
        let n = 12_000usize;
        let (mut l, mut r) = (vec![0.0; n], vec![0.0; n]);
        for start in (0..n).step_by(64) {
            let end = (start + 64).min(n);
            s.render(end - start, &mut l[start..end], &mut r[start..end]);
        }
        let level = |x: &[f32]| (x.iter().map(|v| v * v).sum::<f32>() / x.len() as f32).sqrt();
        let gated = level(&l[n / 2..]);
        let open = rms(lp(6_000.0, 0.2), 440.0, 48_000.0);
        assert!(gated > open * 0.1, "open {open} vs gated {gated}");
    }

    /// How much of the output is neither the note's fundamental nor one of its
    /// harmonics: for a naive saw this is aliasing, heard as a buzz.

    /* ---------------------------------------------------------- sampler */

    const SR: f32 = 48_000.0;

    fn sine_sample(hz: f32, frames: usize) -> Arc<SampleBuf> {
        let pcm: Vec<f32> = (0..frames)
            .map(|i| (std::f32::consts::TAU * hz * i as f32 / SR).sin())
            .collect();
        Arc::new(SampleBuf {
            rate: SR,
            ch: 1,
            pcm,
        })
    }

    /// A note over the whole file (`frames` = the sample's length), or over a loop
    /// given in frames of it. The engine speaks fractions; the tests read whole
    /// frame numbers, so the conversion happens here.
    fn spec(ratio: f32, frames: usize, loop_window: Option<(usize, usize)>) -> SampleSpec {
        let win = match loop_window {
            Some((a, b)) => loop_window_of(a as f32, b as f32, frames as f32),
            None => SampleWindow::full(),
        };
        SampleSpec {
            id: "s".into(),
            ratio,
            win,
            gain: 1.0,
            ps: None,
            ps_tag: String::new(),
        }
    }

    /// A window given in frames of a file of `frames` length.
    fn frames_window(start: f32, end: f32, frames: f32) -> SampleWindow {
        SampleWindow {
            start: start / frames,
            end: end / frames,
            loop_on: false,
            loop_start: 0.0,
            loop_end: 1.0,
        }
    }

    fn loop_window_of(start: f32, end: f32, frames: f32) -> SampleWindow {
        SampleWindow {
            start: 0.0,
            end: 1.0,
            loop_on: true,
            loop_start: start / frames,
            loop_end: end / frames,
        }
    }

    /// Render a sample note and return the left channel.
    fn render_sample(
        sample: Option<Arc<SampleBuf>>,
        spec: &SampleSpec,
        blocks: usize,
        filt: Option<FilterChain>,
    ) -> Vec<f32> {
        let mut synth = Synth::new(SR);
        synth.note_on_sample(440.0, 1.0, filt, spec, sample, 0);
        let mut all = Vec::with_capacity(blocks * 256);
        let mut l = vec![0.0f32; 256];
        let mut r = vec![0.0f32; 256];
        for _ in 0..blocks {
            synth.render(256, &mut l, &mut r);
            all.extend_from_slice(&l);
        }
        all
    }

    fn rms_all(x: &[f32]) -> f32 {
        if x.is_empty() {
            return 0.0;
        }
        (x.iter().map(|v| v * v).sum::<f32>() / x.len() as f32).sqrt()
    }

    /// Pitch from upward zero crossings, skipping the attack so the envelope has
    /// settled.
    fn freq_of(x: &[f32]) -> f32 {
        let mut crossings = 0usize;
        for w in x.windows(2) {
            if w[0] <= 0.0 && w[1] > 0.0 {
                crossings += 1;
            }
        }
        crossings as f32 * SR / x.len() as f32
    }

    fn max_step(x: &[f32]) -> f32 {
        let mut m = 0.0f32;
        for w in x.windows(2) {
            m = m.max((w[1] - w[0]).abs());
        }
        m
    }

    #[test]
    fn a_sample_plays_at_the_rate_it_was_recorded_at() {
        let out = render_sample(
            Some(sine_sample(440.0, 48_000)),
            &spec(1.0, 48_000, None),
            60,
            None,
        );
        let hz = freq_of(&out);
        eprintln!("sample @ ratio 1: {hz:.1} Hz, rms {:.4}", rms_all(&out));
        assert!((hz - 440.0).abs() < 12.0, "ratio 1 played {hz:.1} Hz");
        assert!(rms_all(&out) > 0.01, "the sample was silent");
    }

    #[test]
    fn the_rate_ratio_pitches_a_sample() {
        let sample = Some(sine_sample(440.0, 96_000));
        let up = freq_of(&render_sample(
            sample.clone(),
            &spec(2.0, 96_000, None),
            60,
            None,
        ));
        let down = freq_of(&render_sample(sample, &spec(0.5, 96_000, None), 60, None));
        eprintln!("sample @ ratio 2: {up:.1} Hz · @ ratio 0.5: {down:.1} Hz");
        assert!((up - 880.0).abs() < 20.0, "ratio 2 played {up:.1} Hz");
        assert!((down - 220.0).abs() < 10.0, "ratio 0.5 played {down:.1} Hz");
    }

    #[test]
    fn a_loop_keeps_sounding_past_the_buffer() {
        // 22 whole cycles in 2400 frames, so the seam is at a zero crossing.
        let hz = SR / 2400.0 * 22.0;
        let out = render_sample(
            Some(sine_sample(hz, 2400)),
            &spec(1.0, 2400, Some((0, 2400))),
            240,
            None,
        );
        let tail = &out[out.len() - 4096..];
        eprintln!(
            "loop tail: rms {:.4} over {} frames",
            rms_all(tail),
            tail.len()
        );
        assert!(rms_all(tail) > 0.05, "tail rms {:.4}", rms_all(tail));
        let measured = freq_of(tail);
        assert!(
            (measured - hz).abs() < 12.0,
            "looped pitch {measured:.1} Hz"
        );
    }

    #[test]
    fn a_loop_seam_does_not_click() {
        let mut sample = sine_sample(440.0, 4800);
        {
            let pcm = Arc::get_mut(&mut sample).expect("sole owner");
            pcm.pcm[100] = -0.9;
            pcm.pcm[2299] = 0.9;
        }
        let out = render_sample(Some(sample), &spec(1.0, 4800, Some((100, 2300))), 240, None);
        // A 440 Hz sine at a quarter gain steps by ~0.028 per frame; a seam that
        // jumped would step by the full amplitude.
        eprintln!("ragged loop max step: {:.3}", max_step(&out));
        assert!(max_step(&out) < 0.25, "seam step {:.3}", max_step(&out));
    }

    #[test]
    fn a_one_shot_stops_at_the_end_of_its_buffer() {
        let out = render_sample(
            Some(sine_sample(440.0, 2400)),
            &spec(1.0, 2400, None),
            200,
            None,
        );
        let tail = &out[out.len() - 4096..];
        eprintln!("one-shot tail rms: {:.1e}", rms_all(tail));
        assert!(rms_all(tail) < 1e-6, "tail rms {:.6}", rms_all(tail));
    }

    #[test]
    fn a_sample_note_with_no_buffer_is_silent() {
        let out = render_sample(None, &spec(1.0, 2400, None), 40, None);
        assert_eq!(
            rms_all(&out),
            0.0,
            "a missing sample must not fall back to the saw"
        );
    }

    #[test]
    fn the_insert_chain_still_filters_a_sample() {
        let sample = sine_sample(880.0, 96_000);
        let dry = rms_all(&render_sample(
            Some(sample.clone()),
            &spec(1.0, 96_000, None),
            40,
            None,
        ));
        let wet = rms_all(&render_sample(
            Some(sample),
            &spec(1.0, 96_000, None),
            40,
            lp(200.0, 0.1),
        ));
        eprintln!("sample through LP200: {wet:.4} vs dry {:.4}", dry);
        assert!(dry > 0.01, "the dry sample was silent");
        assert!(wet < dry * 0.5, "filtered {wet:.4} vs dry {dry:.4}");
    }

    /* ------------------------------------------------- sample window */

    /// A sample whose first half is silent and second half is a tone: where a
    /// window starts can then be heard as whether anything sounds at all.
    fn half_silent(frames: usize) -> Arc<SampleBuf> {
        let pcm: Vec<f32> = (0..frames)
            .map(|i| {
                if i < frames / 2 {
                    0.0
                } else {
                    (std::f32::consts::TAU * 200.0 * i as f32 / SR).sin()
                }
            })
            .collect();
        Arc::new(SampleBuf {
            rate: SR,
            ch: 1,
            pcm,
        })
    }

    /// A sample in four quarters of increasing level, for hearing a scan move.
    fn stepped(frames: usize) -> Arc<SampleBuf> {
        let pcm: Vec<f32> = (0..frames)
            .map(|i| {
                let q = (i * 4 / frames).min(3) as f32;
                let amp = 0.15 + q * 0.28;
                amp * (std::f32::consts::TAU * 300.0 * i as f32 / SR).sin()
            })
            .collect();
        Arc::new(SampleBuf {
            rate: SR,
            ch: 1,
            pcm,
        })
    }

    #[test]
    fn a_sample_starts_where_its_window_says() {
        let frames = 4800;
        // The whole file: the first blocks are the silent half.
        let whole = render_sample(Some(half_silent(frames)), &spec(1.0, frames, None), 2, None);
        // From the middle: the tone sounds from the first frame.
        let mut win = frames_window(2400.0, 4800.0, frames as f32);
        win.loop_on = false;
        let half = render_sample(
            Some(half_silent(frames)),
            &SampleSpec {
                id: "s".into(),
                ratio: 1.0,
                win,
                gain: 1.0,
                ps: None,
                ps_tag: String::new(),
            },
            2,
            None,
        );
        eprintln!(
            "start 0: rms {:.4} · start 0.5: rms {:.4}",
            rms_all(&whole),
            rms_all(&half)
        );
        assert!(rms_all(&whole) < 0.001, "the silent half sounded");
        assert!(rms_all(&half) > 0.05, "the window started in the tone");
    }

    #[test]
    fn a_zones_gain_trims_its_note() {
        let frames = 4800;
        let mut unity = spec(1.0, frames, None);
        unity.gain = 1.0;
        let mut quarter = spec(1.0, frames, None);
        quarter.gain = 0.25;
        let a = rms_all(&render_sample(
            Some(sine_sample(440.0, frames)),
            &unity,
            8,
            None,
        ));
        let b = rms_all(&render_sample(
            Some(sine_sample(440.0, frames)),
            &quarter,
            8,
            None,
        ));
        eprintln!("zone gain 1.0: {a:.4} · 0.25: {b:.4}");
        assert!(a > 0.01, "the unity note was silent");
        assert!(
            (b / a - 0.25).abs() < 0.02,
            "the trim did not scale the sample: {a:.4} vs {b:.4}"
        );
    }

    #[test]
    fn the_windows_end_stops_a_one_shot() {
        let frames = 96_000;
        let full = rms_all(&render_sample(
            Some(sine_sample(440.0, frames)),
            &spec(1.0, frames, None),
            200,
            None,
        ));
        let cut = render_sample(
            Some(sine_sample(440.0, frames)),
            &SampleSpec {
                id: "s".into(),
                ratio: 1.0,
                win: frames_window(0.0, 24_000.0, frames as f32),
                gain: 1.0,
                ps: None,
                ps_tag: String::new(),
            },
            200,
            None,
        );
        // 24 000 frames is half a second: past it the note has said all it has.
        let tail = &cut[28_000..];
        eprintln!(
            "full rms {full:.4} · windowed rms {:.4} · tail {:.6}",
            rms_all(&cut),
            rms_all(tail)
        );
        assert!(rms_all(&cut) > 0.05, "the windowed note was silent");
        assert!(
            rms_all(tail) < 0.0001,
            "the note played past its window's end: {:.6}",
            rms_all(tail)
        );
    }

    #[test]
    fn a_live_window_move_reaches_the_note_already_sounding() {
        let frames = 4800;
        let mut synth = Synth::new(SR);
        synth.note_on_sample(
            440.0,
            1.0,
            None,
            &spec(1.0, frames, None),
            Some(half_silent(frames)),
            0,
        );
        let mut l = vec![0.0f32; 256];
        let mut r = vec![0.0f32; 256];
        let mut before = Vec::new();
        for _ in 0..2 {
            synth.render(256, &mut l, &mut r);
            before.extend_from_slice(&l);
        }
        // The card (or a lane, or a command) moves the window into the tone.
        synth.set_window(frames_window(2400.0, 4800.0, frames as f32));
        let mut after = Vec::new();
        for _ in 0..2 {
            synth.render(256, &mut l, &mut r);
            after.extend_from_slice(&l);
        }
        eprintln!(
            "before the move: rms {:.5} · after: rms {:.4}",
            rms_all(&before),
            rms_all(&after)
        );
        assert!(rms_all(&before) < 0.001, "the silent half sounded");
        assert!(
            rms_all(&after) > 0.05,
            "the held note ignored the window move: {:.4}",
            rms_all(&after)
        );
    }

    #[test]
    fn a_live_window_move_leaves_clip_lane_voices_alone() {
        let frames = 4800;
        let mut synth = Synth::new(SR);
        synth.note_on_sample(
            440.0,
            1.0,
            None,
            &spec(1.0, frames, None),
            Some(half_silent(frames)),
            CLIP_TRACK + 1,
        );
        let mut l = vec![0.0f32; 256];
        let mut r = vec![0.0f32; 256];
        for _ in 0..2 {
            synth.render(256, &mut l, &mut r);
        }
        synth.set_window(frames_window(2400.0, 4800.0, frames as f32));
        let mut after = Vec::new();
        for _ in 0..2 {
            synth.render(256, &mut l, &mut r);
            after.extend_from_slice(&l);
        }
        assert!(
            rms_all(&after) < 0.001,
            "a clip voice followed the tracker window move: {:.4}",
            rms_all(&after)
        );
    }

    #[test]
    fn the_sample_lfo_scans_the_window() {
        let frames = 48_000;
        let mut scan = Synth::new(SR);
        scan.note_on_sample(
            440.0,
            1.0,
            None,
            &spec(1.0, frames, Some((0, frames))),
            Some(stepped(frames)),
            0,
        );
        scan.set_smp_lfo(Some(SmpLfo {
            wave: 0,
            rate: 2.0,
            depth: 0.4,
            dest: SMP_DEST_WINDOW,
        }));
        let mut l = vec![0.0f32; 512];
        let mut r = vec![0.0f32; 512];
        let mut levels = Vec::new();
        for _ in 0..48 {
            scan.render(512, &mut l, &mut r);
            levels.push(rms_all(&l));
        }
        let lo = levels.iter().cloned().fold(f32::INFINITY, f32::min);
        let hi = levels.iter().cloned().fold(0.0f32, f32::max);
        eprintln!(
            "scan block rms {lo:.4}..{hi:.4} over {} blocks",
            levels.len()
        );
        assert!(hi > 0.01, "the scanning voice was silent");
        // The stepped sample's quarters are at 0.15, 0.43, 0.71 and 0.99 of full
        // scale; a window riding across them changes the level by a lot.
        assert!(
            hi > lo * 2.0,
            "the scan did not move the window: {lo:.4}..{hi:.4}"
        );
    }

    /* ------------------------------------------- chain over plugin audio */

    fn stereo_sine(hz: f32, n: usize) -> (Vec<f32>, Vec<f32>) {
        let sig: Vec<f32> = (0..n)
            .map(|i| 0.5 * (std::f32::consts::TAU * hz * i as f32 / SR).sin())
            .collect();
        (sig.clone(), sig)
    }

    fn tracked(cutoff: f32, track: f32) -> FilterStage {
        FilterStage {
            kind: 0,
            cutoff,
            res: 0.2,
            track,
            ..Default::default()
        }
    }

    /// RMS of a sine through a chain told one note is sounding, so the same
    /// audio can be measured at two different notes.
    fn chain_rms_at_note(stages: Vec<FilterStage>, hz: f32, note_hz: f32, sr: f32) -> f32 {
        let mut r = ChainRunner::new(sr);
        r.set(chain_of(stages, None), sr);
        let n = 8192;
        let mut out = vec![0.0; n];
        let mut ph = 0.0f32;
        for i in 0..n {
            if i % 128 == 0 {
                r.prepare(128, note_hz);
            }
            let x = (std::f32::consts::TAU * ph).sin() * 0.5;
            ph = (ph + hz / sr).fract();
            out[i] = r.process(x, x).0;
        }
        rms_all(&out[n / 2..])
    }

    #[test]
    fn keytrack_on_plugin_audio_follows_the_note() {
        // One stage and one piece of audio (4 kHz), measured at two notes: with
        // keytrack at 1 the corner sits at twice the note, so a low note cuts the
        // audio and a high note passes it. A chain pinned to A440 would measure
        // the same at both.
        let low = chain_rms_at_note(vec![tracked(800.0, 1.0)], 4_000.0, 110.0, SR);
        let high = chain_rms_at_note(vec![tracked(800.0, 1.0)], 4_000.0, 3_520.0, SR);
        let plain = chain_rms_at_note(vec![], 4_000.0, 440.0, SR);
        eprintln!("plugin audio with keytrack: 110 Hz {low:.4}, 3520 Hz {high:.4}, dry {plain:.4}");
        assert!(plain > 0.1, "test signal too quiet: {plain:.3}");
        assert!(low < plain * 0.2, "low note left {low:.4} of {plain:.4}");
        assert!(
            high > plain * 0.75,
            "high note cut to {high:.4} of {plain:.4}"
        );

        // A chain edit mid-note keeps that note's keytrack instead of snapping
        // the corner back to A440 until the next block.
        let mut r = ChainRunner::new(SR);
        r.set(chain_of(vec![], None), SR);
        r.prepare(128, 110.0);
        r.set(chain_of(vec![tracked(800.0, 1.0)], None), SR);
        assert!(
            (r.left[0].key - 0.25).abs() < 1e-3,
            "keytrack reset to {} on a chain edit",
            r.left[0].key
        );
    }

    #[test]
    fn the_chain_filters_audio_the_host_did_not_generate() {
        let n = 4096;
        let (mut l, mut r) = stereo_sine(4000.0, n);
        let (dry_l, _) = (l.clone(), r.clone());
        let mut runner = ChainRunner::new(SR);
        runner.set(lp(300.0, 0.1), SR);
        runner.prepare(n, 440.0);
        for i in 0..n {
            let (a, b) = runner.process(l[i], r[i]);
            l[i] = a;
            r[i] = b;
        }
        let dry = rms_all(&dry_l);
        let wet = rms_all(&l);
        eprintln!(
            "plugin audio through LP300: L {wet:.4} R {:.4} vs dry {dry:.4}",
            rms_all(&r)
        );
        assert!(dry > 0.1, "test signal too quiet: {dry:.3}");
        assert!(wet < dry * 0.5, "filtered {wet:.4} vs dry {dry:.4}");
        // Both sides are filtered: a filter state shared between channels would
        // let one side through.
        assert!(rms_all(&r) < dry * 0.5, "right channel {:.4}", rms_all(&r));
    }

    #[test]
    fn the_gate_opens_and_closes_audio_the_host_did_not_generate() {
        let n = 8192;
        let mut runner = ChainRunner::new(SR);
        // Closed every step, fully.
        runner.set(
            Some(FilterChain {
                stages: Vec::new(),
                gate: Some(GateSpec {
                    rate: 8.0,
                    depth: 1.0,
                    steps: 0,
                    ..Default::default()
                }),
                ..Default::default()
            }),
            SR,
        );
        let (mut l, mut r) = stereo_sine(440.0, n);
        runner.prepare(n, 440.0);
        for i in 0..n {
            let (a, b) = runner.process(l[i], r[i]);
            l[i] = a;
            r[i] = b;
        }
        let tail = &l[n - 2048..];
        eprintln!("plugin audio, gate shut: rms {:.2e}", rms_all(tail));
        assert!(
            rms_all(tail) < 0.01,
            "closed gate left {:.4}",
            rms_all(tail)
        );

        // Open every step: back to full level within the 1.5 ms smoothing.
        runner.set(
            Some(FilterChain {
                stages: Vec::new(),
                gate: Some(GateSpec {
                    rate: 8.0,
                    depth: 1.0,
                    steps: 0xff,
                    ..Default::default()
                }),
                ..Default::default()
            }),
            SR,
        );
        let (mut l2, mut r2) = stereo_sine(440.0, n);
        runner.prepare(n, 440.0);
        for i in 0..n {
            let (a, b) = runner.process(l2[i], r2[i]);
            l2[i] = a;
            r2[i] = b;
        }
        eprintln!(
            "plugin audio, gate open: rms {:.4}",
            rms_all(&l2[n - 2048..])
        );
        assert!(rms_all(&l2[n - 2048..]) > 0.2, "open gate stayed shut");
    }

    #[test]
    fn a_chain_edit_on_plugin_audio_keeps_the_filter_state() {
        let mut runner = ChainRunner::new(SR);
        runner.set(lp(800.0, 0.2), SR);
        let (mut l, mut r) = stereo_sine(440.0, 512);
        runner.prepare(512, 440.0);
        for i in 0..512 {
            let (a, b) = runner.process(l[i], r[i]);
            l[i] = a;
            r[i] = b;
        }
        let state_l = (runner.left[0].f1, runner.left[0].f2);
        assert!(state_l != (0.0, 0.0), "the stage never ran");
        // Same layout, new cutoff: the state carries, so the audio does not jump
        // to zero and back.
        runner.set(lp(1200.0, 0.2), SR);
        assert_eq!((runner.left[0].f1, runner.left[0].f2), state_l);
    }

    /// The strongest partial of a rendered note, scanning a band around it.
    ///
    /// This replaced a test that measured inter-harmonic energy: that one only
    /// described the plain saw this synth used to play. Plaits is a macro
    /// oscillator — its classic engine runs a second oscillator a musical
    /// interval away — so partials between the harmonics are the instrument, not
    /// an error. What must hold is the pitch: the voice has to sit on the note
    /// the sequencer asked for, not an octave off and not detuned.
    fn strongest_partial(hz: f32) -> f32 {
        let mut s = Synth::new(48_000.0);
        s.note_on(hz, 1.0, None, 0);
        let n = 16384usize;
        let (mut l, mut r) = (vec![0.0; n], vec![0.0; n]);
        s.render(n, &mut l, &mut r);
        let x = &l[4096..];
        let energy = |f: f32| {
            let w = 2.0 * std::f64::consts::PI * f as f64 / 48_000.0;
            let (mut re, mut im) = (0.0f64, 0.0f64);
            for (i, v) in x.iter().enumerate() {
                let win =
                    0.5 - 0.5 * (2.0 * std::f64::consts::PI * i as f64 / x.len() as f64).cos();
                re += *v as f64 * win * (w * i as f64).cos();
                im -= *v as f64 * win * (w * i as f64).sin();
            }
            re * re + im * im
        };
        let lo = (hz * 0.4).max(20.0);
        let hi = hz * 2.5;
        let mut best = (0.0f64, hz);
        let mut f = lo;
        while f < hi {
            let e = energy(f);
            if e > best.0 {
                best = (e, f);
            }
            f += 1.0;
        }
        best.1
    }

    #[test]
    fn the_voice_sits_on_the_note() {
        // A note, its octave or its sub-octave is the note's own series; anything
        // else means the oscillator is not tracking the sequencer's pitch.
        for hz in [110.0f32, 440.0, 1240.0] {
            let peak = strongest_partial(hz);
            let ok = [hz / 2.0, hz, hz * 2.0]
                .iter()
                .any(|want| (peak - want).abs() / want < 0.03);
            assert!(ok, "{hz} Hz came out at {peak} Hz");
        }
    }

    #[test]
    fn the_stage_cannot_blow_up_at_high_resonance() {
        let v = rms(lp(200.0, 0.97), 4_000.0, 48_000.0);
        assert!(v.is_finite() && v < 10.0, "{v}");
    }

    fn render_synth(synth: &mut Synth, blocks: usize) -> Vec<f32> {
        let mut all = Vec::with_capacity(blocks * 256);
        let mut l = vec![0.0f32; 256];
        let mut r = vec![0.0f32; 256];
        for _ in 0..blocks {
            synth.render(256, &mut l, &mut r);
            all.extend_from_slice(&l);
        }
        all
    }

    #[test]
    fn a_track_fader_is_heard_on_the_notes_that_track_holds() {
        // Two notes on two tracks of one instrument. A fader is applied where
        // the voices of a track are summed, so lowering it has to fade the note
        // that track is already holding, not the next one it starts.
        let mut both = Synth::new(SR);
        both.note_on(440.0, 1.0, None, 0);
        both.note_on(660.0, 1.0, None, 1);
        both.set_track_gain(1, 0.0);
        let faded = render_synth(&mut both, 40);

        let mut one = Synth::new(SR);
        one.note_on(440.0, 1.0, None, 0);
        let only = render_synth(&mut one, 40);
        assert_eq!(faded, only, "the faded track still added to the mix");

        // And the other way round: one fader, not the whole mixer.
        let mut other = Synth::new(SR);
        other.note_on(440.0, 1.0, None, 0);
        other.note_on(660.0, 1.0, None, 1);
        other.set_track_gain(0, 0.0);
        let faded = render_synth(&mut other, 40);
        let mut two = Synth::new(SR);
        two.note_on(660.0, 1.0, None, 1);
        let only = render_synth(&mut two, 40);
        assert_eq!(faded, only, "the other track was faded too");
    }

    #[test]
    fn a_send_taps_the_track_after_its_fader() {
        // Two returns, two tracks: track 0 sends to return 1 at half, and the
        // tap is post-fader, so the fader scales the send too.
        let mut synth = Synth::new(SR);
        synth.note_on(440.0, 1.0, None, 0);
        synth.set_send(0, 1, 0.5);
        let n = 256;
        let mut l = vec![0.0f32; n];
        let mut r = vec![0.0f32; n];
        let mut send = vec![0.0f32; 2 * n];
        synth.render_sends(n, &mut l, &mut r, &mut send, n);
        let tap: f32 = send[n..].iter().map(|v| v.abs()).sum();
        let dry: f32 = l.iter().map(|v| v.abs()).sum();
        assert!(dry > 0.0, "the note was silent");
        assert!(
            (tap - dry * 0.5).abs() < 1e-3,
            "send {tap:.4} vs half of {dry:.4}"
        );
        assert_eq!(send[..n].iter().filter(|v| **v != 0.0).count(), 0);

        // A fader at the bottom takes the send with it.
        synth.set_track_gain(0, 0.0);
        let mut send = vec![0.0f32; 2 * n];
        synth.render_sends(n, &mut l, &mut r, &mut send, n);
        assert_eq!(send[n..].iter().filter(|v| **v != 0.0).count(), 0);
    }

    #[test]
    fn a_vca_scales_the_faders_of_its_members_only() {
        let mut synth = Synth::new(SR);
        synth.set_vca(0, 0);
        synth.set_vca_gain(0, 0.5);
        assert!((synth.track_level(0) - 0.5).abs() < 1e-6);
        assert_eq!(synth.track_level(1), 1.0);
        synth.set_vca_gain(0, 0.0);
        assert_eq!(synth.track_level(0), 0.0);
        // Taking the track out of the group returns it to its own fader.
        synth.set_vca(0, MAX_VCA);
        assert_eq!(synth.track_level(0), 1.0);
    }

    #[test]
    fn a_fader_is_unity_until_it_is_touched() {
        let mut synth = Synth::new(SR);
        assert_eq!(synth.track_fader(0), 1.0);
        assert_eq!(synth.track_fader(15), 1.0);
        synth.set_track_gain(2, 0.5);
        assert_eq!(synth.track_fader(2), 0.5);
        assert_eq!(synth.track_fader(1), 1.0);
        // A track index the sequencer never uses must not panic.
        synth.set_track_gain(64, 0.0);
        assert_eq!(synth.track_fader(64), 1.0);
    }

    #[test]
    fn a_vector_note_reaches_both_channels() {
        // The native source is the only stereo voice: its two outputs must land
        // on opposite sides, not be summed into a mono figure, and the right-hand
        // filter/DC path must stay independent of the left.
        let mut synth = Synth::new(SR);
        synth.set_vector(Some(VectorModel::default()));
        synth.note_on(220.0, 1.0, None, 0);
        let n = 4096;
        let mut l = vec![0.0f32; n];
        let mut r = vec![0.0f32; n];
        synth.render(n, &mut l, &mut r);
        let energy = |v: &[f32]| v.iter().map(|x| x * x).sum::<f32>();
        assert!(energy(&l) > 0.01, "the left channel was silent");
        assert!(energy(&r) > 0.01, "the right channel was silent");
        assert!(
            l.iter().zip(r.iter()).any(|(a, b)| (a - b).abs() > 1e-4),
            "the two channels were identical, so the figure was summed"
        );
    }

    #[test]
    fn each_new_vector_figure_reaches_both_channels() {
        // The figure renderers have their own range tests; this checks the other
        // half of the contract — that a newly appended shape still reaches the
        // stereo voice, with audible level on both sides and different L/R.
        for shape in [
            crate::vector::SHAPE_LINE_HORIZON,
            crate::vector::SHAPE_NYQUIST,
            crate::vector::SHAPE_BUTTERFLY,
        ] {
            let model = VectorModel {
                shape,
                params: VectorModel::default_params(shape),
            };
            let mut synth = Synth::new(SR);
            synth.set_vector(Some(model));
            synth.note_on(220.0, 1.0, None, 0);
            let n = 8192;
            let mut l = vec![0.0f32; n];
            let mut r = vec![0.0f32; n];
            synth.render(n, &mut l, &mut r);
            let tail = n / 2..;
            let left = rms_of(&l[tail.clone()]);
            let right = rms_of(&r[tail.clone()]);
            assert!(left > 0.003, "shape {shape} left was silent: {left}");
            assert!(right > 0.003, "shape {shape} right was silent: {right}");
            assert!(
                l[tail.clone()]
                    .iter()
                    .zip(&r[tail])
                    .any(|(a, b)| (a - b).abs() > 1e-4),
                "shape {shape} was summed to mono"
            );
        }
    }

    #[test]
    fn the_drive_ramp_follows_tempo_and_the_transport_clock() {
        let mut synth = Synth::new(SR);
        // A quarter note at 120 BPM is half a second, so a quarter second is
        // half a cycle.
        let n = SR as usize / 4;
        let mut l = vec![0.0f32; n];
        let mut r = vec![0.0f32; n];
        synth.set_tempo(120.0);
        synth.render(n, &mut l, &mut r);
        assert!(
            (synth.vector_drive - 0.5).abs() < 1e-3,
            "drive at 120: {}",
            synth.vector_drive
        );
        // The same span at half tempo adds only a quarter cycle; the phase is
        // bent, not restarted, so repeated notes never jump the sweep.
        synth.set_tempo(60.0);
        synth.render(n, &mut l, &mut r);
        assert!(
            (synth.vector_drive - 0.75).abs() < 1e-3,
            "drive at 60: {}",
            synth.vector_drive
        );
        // A transport start puts the ramp back at its top.
        synth.reset_transport();
        assert_eq!(synth.vector_drive, 0.0);
    }

    #[test]
    fn a_shape_route_moves_a_vector_note_and_rests_at_its_panel_value() {
        let base = VectorModel::default();
        let mut synth = Synth::new(SR);
        synth.set_vector(Some(base));
        synth.set_mod(one_route(0, MOD_VECTOR_SHAPE, 0.8));
        synth.note_on(220.0, 1.0, None, 0);
        let mut l = vec![0.0f32; 512];
        let mut r = vec![0.0f32; 512];
        for _ in 0..4 {
            synth.render(512, &mut l, &mut r);
        }
        let moved = synth.voices[0]
            .vector
            .as_ref()
            .expect("the note is a vector voice")
            .model();
        assert_ne!(moved.params[0], base.params[0], "the shape did not move");

        // Removing the depth is the same as removing the route: the block must
        // restore exactly the values the panel set, not leave the last offset.
        synth.set_mod(one_route(0, MOD_VECTOR_SHAPE, 0.0));
        synth.render(512, &mut l, &mut r);
        let rest = synth.voices[0]
            .vector
            .as_ref()
            .expect("the note is still sounding")
            .model();
        assert_eq!(rest.params, base.params);
    }
}

#[cfg(test)]
mod ps_note_tests {
    use super::*;
    use crate::paulstretch::PaulStretchSpec;

    /// A whole sampler note with PaulStretch settings: it must sound through the
    /// voice's own stereo path and then end with a one-shot window.
    #[test]
    fn a_paulstretch_sample_note_sounds_and_ends() {
        let sr = 48_000.0f32;
        let pcm: Vec<f32> = (0..48_000)
            .map(|i| (std::f32::consts::TAU * 440.0 * i as f32 / sr).sin() * 0.5)
            .collect();
        let sample = Arc::new(SampleBuf {
            rate: sr,
            ch: 1,
            pcm,
        });
        let spec = SampleSpec {
            id: "s".into(),
            ratio: 1.0,
            win: SampleWindow::full(),
            gain: 1.0,
            ps: Some(PaulStretchSpec {
                stretch: 4.0,
                window_size: 256,
                ..PaulStretchSpec::default()
            }),
            ps_tag: "zone:0".into(),
        };
        let mut synth = Synth::new(sr);
        synth.note_on_sample(440.0, 1.0, None, &spec, Some(sample), 0);
        let mut l = vec![0.0f32; 256];
        let mut r = vec![0.0f32; 256];
        let mut all = Vec::new();
        for _ in 0..1400 {
            synth.render(256, &mut l, &mut r);
            all.extend_from_slice(&l);
        }
        let head = &all[1024..48_000];
        let rms = (head.iter().map(|v| v * v).sum::<f32>() / head.len() as f32).sqrt();
        assert!(rms > 0.005, "stretched note is silent, rms {rms}");
        let tail = &all[all.len() - 1024..];
        let peak = tail.iter().fold(0.0f32, |a, &b| a.max(b.abs()));
        assert!(peak < 1e-4, "one-shot note did not end, tail peak {peak}");
    }

    /// A live PaulStretch edit finds only the voices of its zone or clip and
    /// updates them in place; another tagged voice on the same instrument keeps
    /// its own settings. Clearing the stretcher leaves the plain read head alive.
    #[test]
    fn a_live_paulstretch_edit_reaches_only_its_tagged_voices() {
        let sr = 48_000.0f32;
        let pcm: Vec<f32> = (0..96_000)
            .map(|i| (std::f32::consts::TAU * 440.0 * i as f32 / sr).sin() * 0.5)
            .collect();
        let sample = Arc::new(SampleBuf {
            rate: sr,
            ch: 2,
            pcm: pcm.iter().flat_map(|&v| [v, v * 0.8]).collect(),
        });
        let make = |tag: &str| SampleSpec {
            id: "s".into(),
            ratio: 1.0,
            win: SampleWindow::full(),
            gain: 1.0,
            ps: Some(PaulStretchSpec {
                stretch: 8.0,
                window_size: 256,
                ..PaulStretchSpec::default()
            }),
            ps_tag: tag.into(),
        };
        let mut synth = Synth::new(sr);
        synth.set_amp(AmpSpec {
            a: 0.001,
            d: 0.01,
            s: 1.0,
            r: 3.0,
            cutoff: 16_000.0,
            res: 0.0,
        });
        synth.note_on_sample(440.0, 1.0, None, &make("clip:0"), Some(sample.clone()), 0);
        synth.note_on_sample(440.0, 1.0, None, &make("clip:1"), Some(sample.clone()), 1);
        let mut l = vec![0.0f32; 256];
        let mut r = vec![0.0f32; 256];
        for _ in 0..40 {
            synth.render(256, &mut l, &mut r);
        }
        let v0 = synth
            .voices
            .iter()
            .position(|v| v.active && v.ps_tag == "clip:0")
            .expect("clip:0 voice");
        let v1 = synth
            .voices
            .iter()
            .position(|v| v.active && v.ps_tag == "clip:1")
            .expect("clip:1 voice");
        let mut edited = PaulStretchSpec {
            stretch: 2.0,
            window_size: 256,
            freeze: true,
            ..PaulStretchSpec::default()
        };
        edited.pitch_on = true;
        edited.pitch_cents = 1200.0;
        synth.set_paulstretch("clip:0", Some(edited.clone()));
        assert!(synth.voices[v0].ps.as_ref().unwrap().is_frozen());
        assert!(!synth.voices[v1].ps.as_ref().unwrap().is_frozen());
        let held = synth.voices[v0].ps.as_ref().unwrap().position();
        let moving = synth.voices[v1].ps.as_ref().unwrap().position();
        for _ in 0..40 {
            synth.render(256, &mut l, &mut r);
        }
        let held_after = synth.voices[v0].ps.as_ref().unwrap().position();
        let moving_after = synth.voices[v1].ps.as_ref().unwrap().position();
        assert!((held_after - held).abs() < 1e-3, "the frozen clip kept reading");
        assert!(moving_after > moving + 1.0, "the other clip stopped with it");
        // Clearing PaulStretch on clip:0 keeps the voice sounding on the plain head.
        synth.set_paulstretch("clip:0", None);
        assert!(synth.voices[v0].ps.is_none());
        assert!(synth.voices[v0].active);
        assert!(synth.voices[v0].pos > 0.0);
    }
}
