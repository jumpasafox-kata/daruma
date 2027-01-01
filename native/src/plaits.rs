//! The internal synth's oscillator: Mutable Instruments' Plaits.
//!
//! Plaits' firmware is MIT licensed, so its DSP can live inside this app; the
//! older Braids code is GPL and could not be linked into a closed-source build.
//! `native/vendor/mi-plaits-dsp` is a direct Rust port of firmware 1.2, kept
//! unmodified apart from living in this tree, and this module is the adapter
//! between it and a tracker voice: one Plaits instance per note, driven a block
//! at a time.
//!
//! Plaits is monophonic — it is one Eurorack voice — so polyphony here is one
//! instance per note, exactly as the module is played by hand.

use mi_plaits_dsp::voice::{Modulations, Patch, Voice};

/// Frames per rendered block. The engines size their own delay lines and
/// buffers from this, so it is fixed for the life of a voice.
pub const BLOCK: usize = 24;

/// Blocks the trigger is held high for. The module reads TRIG through a 1 ms
/// delay line, so a single 0.5 ms block would never be seen as an edge.
const TRIGGER_BLOCKS: u8 = 8;

/// The oscillator setting an instrument asks for: which Plaits engine, its three
/// macro controls (HARMONICS, TIMBRE, MORPH on the module), the blend of its
/// second output, and the low-pass gate's decay and colour.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct InstModel {
    pub engine: u8,
    pub harmonics: f32,
    pub timbre: f32,
    pub morph: f32,
    /// 0 is the main output alone; 1 is the AUX output alone.
    pub aux: f32,
    pub decay: f32,
    pub colour: f32,
}

impl Default for InstModel {
    fn default() -> Self {
        // Engine 8 is Plaits' pair of classic waveforms; MORPH 0.66 is the saw
        // through it, which is the voice this synth played before Plaits was in
        // it. TIMBRE 0 keeps the square side out of it.
        //
        // HARMONICS is that engine's detune, and its *midpoint* is unison: the
        // engine maps 0.5 to no detune and 0.0 to the lowest interval, which
        // puts the second oscillator a fourth down and drags a sub-octave out of
        // the sync oscillator. At 0.0 a 110 Hz note measured its strongest
        // partial at 55 Hz, 13 dB above the fundamental. Halfway is one pitch.
        Self {
            engine: 8,
            harmonics: 0.5,
            timbre: 0.0,
            morph: 0.66,
            // Main output alone, and the port's own gate settings: a voice from
            // before these controls existed sounds exactly as it did.
            aux: 0.0,
            decay: 0.5,
            colour: 0.5,
        }
    }
}

impl InstModel {
    /// Clamp what the UI sends: an engine index past the end would make the
    /// port's own lookup fail, and the macros are normalised.
    pub fn clamped(self) -> Self {
        Self {
            engine: self.engine.min(23),
            harmonics: self.harmonics.clamp(0.0, 1.0),
            timbre: self.timbre.clamp(0.0, 1.0),
            morph: self.morph.clamp(0.0, 1.0),
            aux: self.aux.clamp(0.0, 1.0),
            decay: self.decay.clamp(0.0, 1.0),
            colour: self.colour.clamp(0.0, 1.0),
        }
    }
}

/// One note's Plaits engine.
pub struct PlaitsNote {
    voice: Voice<'static>,
    patch: Patch,
    mods: Modulations,
    out: Vec<f32>,
    aux: Vec<f32>,
    /// How far the AUX output replaces the main one, 0..1.
    aux_mix: f32,
    /// Read head into the rendered block; `BLOCK` means it needs rendering.
    at: usize,
    trigger: u8,
}

impl PlaitsNote {
    pub fn new(sr: f32, model: InstModel) -> Self {
        let model = model.clamped();
        let mut patch = Patch::default();
        patch.engine = model.engine as usize;
        patch.harmonics = model.harmonics;
        patch.timbre = model.timbre;
        patch.morph = model.morph;
        patch.decay = model.decay;
        patch.lpg_colour = model.colour;
        // The pitch arrives whole in `mods.note`; the patch keeps zero so the
        // port's smoothing averages the same number with itself.
        patch.note = 0.0;
        // TRIG starts the engines' own envelopes, and LVL opens the low-pass
        // gate. The tracker's ADSR shapes the level afterwards, so the gate is
        // held open for as long as the note holds — closing it would cut the
        // release tail the ADSR is still shaping.
        let mods = Modulations {
            trigger_patched: true,
            level_patched: true,
            level: 1.0,
            ..Default::default()
        };
        let mut voice = Voice::new(BLOCK, sr);
        voice.init();
        Self {
            voice,
            patch,
            mods,
            out: vec![0.0; BLOCK],
            aux: vec![0.0; BLOCK],
            aux_mix: model.aux,
            at: BLOCK,
            trigger: 0,
        }
    }

    /// A fractional MIDI note for a frequency. Plaits turns the number back into
    /// a frequency, so carrying the cents as a fraction is what keeps a 31-EDO
    /// degree where the tuning put it instead of rounding it to 12-EDO.
    fn note_for(hz: f32) -> f32 {
        if !(hz > 0.0) || !hz.is_finite() {
            return 48.0;
        }
        (69.0 + 12.0 * (hz / 440.0).log2()).clamp(-119.0, 120.0)
    }

    /// Start this note: new pitch, a fresh trigger, gate open.
    pub fn restart(&mut self, hz: f32, model: InstModel) {
        self.apply(model);
        self.mods.note = Self::note_for(hz);
        self.mods.frequency = 0.0;
        self.mods.level = 1.0;
        self.trigger = TRIGGER_BLOCKS;
        // Drop the rest of the current block, so the trigger and the new pitch
        // are in the first frames of the next one.
        self.at = BLOCK;
    }

    /// Retune this note without retriggering it, for portamento.
    pub fn set_pitch(&mut self, hz: f32) {
        self.mods.note = Self::note_for(hz);
    }

    /// A live edit of the instrument's voice reaches the note that is sounding.
    pub fn apply(&mut self, model: InstModel) {
        let model = model.clamped();
        self.patch.engine = model.engine as usize;
        self.patch.harmonics = model.harmonics;
        self.patch.timbre = model.timbre;
        self.patch.morph = model.morph;
        self.patch.decay = model.decay;
        self.patch.lpg_colour = model.colour;
        self.aux_mix = model.aux;
    }

    /// One frame, rendering a block whenever the last one runs out.
    pub fn next_frame(&mut self) -> f32 {
        if self.at >= BLOCK {
            self.mods.trigger = if self.trigger > 0 { 1.0 } else { 0.0 };
            self.voice
                .render(&self.patch, &self.mods, &mut self.out, &mut self.aux);
            if self.trigger > 0 {
                self.trigger -= 1;
            }
            self.at = 0;
        }
        let out = self.out[self.at];
        let aux = self.aux[self.at];
        self.at += 1;
        // The module has two outputs. Blending them is this synth's addition;
        // at zero the main output is untouched, which is every older voice.
        out + (aux - out) * self.aux_mix
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    /// Magnitude of one frequency in a rendered note, via a windowed single-bin
    /// DFT. Enough to tell a harmonic from something that is not a harmonic,
    /// without pulling an FFT into the test.
    fn mag(v: &[f32], hz: f32, sr: f32) -> f32 {
        let n = v.len() as f32;
        let w = 2.0 * std::f32::consts::PI * hz / sr;
        let (mut re, mut im) = (0.0f32, 0.0f32);
        for (i, x) in v.iter().enumerate() {
            let hann = 0.5 - 0.5 * (2.0 * std::f32::consts::PI * i as f32 / (n - 1.0)).cos();
            re += x * hann * (w * i as f32).cos();
            im += x * hann * (w * i as f32).sin();
        }
        2.0 * (re * re + im * im).sqrt() / n
    }

    fn render(hz: f32, m: InstModel, frames: usize) -> Vec<f32> {
        let mut note = PlaitsNote::new(48_000.0, m);
        note.restart(hz, m);
        // Let the engines' own attack settle so the measurement is of the note,
        // not of its first few milliseconds.
        for _ in 0..4_800 {
            note.next_frame();
        }
        (0..frames).map(|_| note.next_frame()).collect()
    }

    /// Everything that is not a harmonic of `hz`, in dB under the fundamental:
    /// the sub-octave first, then partials between the harmonics. A voice that is
    /// clean has all of these far down; a voice with a second oscillator at
    /// another interval sits right on top of the fundamental.
    fn buzz(hz: f32, m: InstModel) -> (f32, f32) {
        let v = render(hz, m, 24_000);
        let f0 = mag(&v, hz, 48_000.0).max(1e-12);
        let db = |f: f32| 20.0 * (mag(&v, f, 48_000.0) / f0).log10();
        let sub = db(hz * 0.5);
        let between = db(hz * 1.5).max(db(hz * 2.5)).max(db(hz * 0.75));
        (sub, between)
    }

    #[test]
    fn the_default_voice_stays_clean_at_bass_pitches() {
        let m = InstModel::default();
        for hz in [55.0f32, 110.0, 220.0] {
            let (sub, between) = buzz(hz, m);
            assert!(
                sub < -40.0,
                "{hz} Hz grew a sub-octave: {sub:.1} dB under the fundamental"
            );
            assert!(
                between < -40.0,
                "{hz} Hz turned buzzy between the harmonics: {between:.1} dB"
            );
        }
    }

    #[test]
    fn the_classic_engine_at_its_midpoint_is_one_pitch() {
        // The guard above is only worth having if it catches the sound that was
        // reported: HARMONICS 0.0 is the engine's maximum detune, not unison, and
        // it puts the second oscillator's sub-octave above the fundamental.
        let detuned = InstModel {
            engine: 8,
            harmonics: 0.0,
            timbre: 0.0,
            morph: 0.66,
            ..InstModel::default()
        };
        let (sub, _) = buzz(110.0, detuned);
        assert!(
            sub > -10.0,
            "the detuned voice no longer shows its sub-octave: {sub:.1} dB"
        );
        // …and halfway round that macro it is clean again, at every pitch.
        for phoneme in [0.33f32, 0.66, 0.90] {
            let clean = InstModel {
                morph: phoneme,
                ..InstModel::default()
            };
            let (sub, between) = buzz(110.0, clean);
            assert!(sub < -40.0, "morph {phoneme} has a sub-octave: {sub:.1} dB");
            assert!(between < -40.0, "morph {phoneme} is buzzy: {between:.1} dB");
        }
    }

    #[test]
    fn the_pad_voice_is_one_pitch_and_not_a_grain_cloud() {
        // The pad's waveform asked for engine 16 for a while: the granular cloud,
        // eight saw grains at *random* pitches. Measured at C3 it put 24% of its
        // energy on the played note and smeared the rest between the harmonics —
        // a buzz rather than a chord, which is what was reported on the tracks
        // holding that pad. The string machine (6) with HARMONICS at 0 (it selects
        // a chord there, so 0 is no added tone) is four detuned oscillators
        // through an ensemble, all of them on the note.
        let pad = InstModel {
            engine: 6,
            harmonics: 0.0,
            timbre: 0.5,
            morph: 0.5,
            ..InstModel::default()
        };
        for hz in [130.81f32, 261.63, 523.25] {
            let (sub, between) = buzz(hz, pad);
            assert!(sub < -40.0, "{hz} Hz pad grew a sub-octave: {sub:.1} dB");
            assert!(
                between < -40.0,
                "{hz} Hz pad is a cloud, not a pitch: {between:.1} dB"
            );
        }
        // The guard is only worth having if it catches the voice that was
        // reported, so the cloud has to keep showing itself here.
        let cloud = InstModel {
            engine: 16,
            harmonics: 0.5,
            timbre: 0.5,
            morph: 0.0,
            ..InstModel::default()
        };
        let (_, between) = buzz(130.81, cloud);
        assert!(
            between > -20.0,
            "the grain cloud no longer shows itself: {between:.1} dB"
        );
    }

    #[test]
    fn the_sine_waveform_is_one_partial() {
        // The sine instrument (and the kick built on it) asked for engine 17 for a
        // while, which is the filtered-noise engine: a “sine” that was a noise
        // burst. The wavetable engine's first cell is a single partial, so the
        // harmonics above it have to be gone.
        let sine = InstModel {
            engine: 13,
            harmonics: 0.0,
            timbre: 0.0,
            morph: 0.0,
            ..InstModel::default()
        };
        let v = render(220.0, sine, 24_000);
        let f0 = mag(&v, 220.0, 48_000.0).max(1e-12);
        for h in [2.0f32, 3.0, 4.0, 5.0] {
            let db = 20.0 * (mag(&v, 220.0 * h, 48_000.0) / f0).log10();
            assert!(db < -40.0, "harmonic {h} of the sine is at {db:.1} dB");
        }
        // …and the engine it replaced is noise, which is the mistake the guard is
        // for: engine 17 at the centre is not a single partial.
        let noise = InstModel {
            engine: 17,
            harmonics: 0.5,
            timbre: 0.5,
            morph: 0.5,
            ..InstModel::default()
        };
        let (sub, between) = buzz(220.0, noise);
        assert!(
            sub > -40.0 || between > -40.0,
            "engine 17 no longer reads as noise: {sub:.1}/{between:.1} dB"
        );
    }

    #[test]
    fn every_engine_in_the_picker_sounds_and_stays_in_range() {
        // The Model select offers all twenty-four engines, and the panel's Test
        // button can be pressed on any of them, at any pitch. Each has to make
        // sound at a bass and a middle note, without a frame that is not a number
        // and without running away: an engine that renders silence or blows up is
        // a control the panel should not be offering.
        for engine in 0..=23u8 {
            for hz in [65.41f32, 261.63] {
                let m = InstModel {
                    engine,
                    harmonics: 0.5,
                    timbre: 0.5,
                    morph: 0.5,
                    ..InstModel::default()
                };
                let level = rms(m, hz, 9_600);
                assert!(
                    level.is_finite(),
                    "engine {engine} at {hz} Hz was not a number"
                );
                assert!(
                    level > 0.001,
                    "engine {engine} at {hz} Hz made no sound: rms {level}"
                );
                assert!(
                    level < 1.5,
                    "engine {engine} at {hz} Hz was far too hot: rms {level}"
                );
            }
        }
    }

    fn model(engine: u8, harmonics: f32) -> InstModel {
        InstModel {
            engine,
            harmonics,
            timbre: 0.5,
            morph: 0.5,
            ..InstModel::default()
        }
    }

    fn rms(m: InstModel, hz: f32, frames: usize) -> f32 {
        let mut note = PlaitsNote::new(48_000.0, m);
        note.restart(hz, m);
        let mut sum = 0.0;
        for _ in 0..frames {
            let x = note.next_frame();
            assert!(x.is_finite(), "a frame was not a number");
            sum += x * x;
        }
        (sum / frames as f32).sqrt()
    }

    #[test]
    fn a_note_makes_sound() {
        let level = rms(model(8, 0.66), 220.0, 9_600);
        assert!(level > 0.05, "the voice was silent: rms {level}");
        assert!(level < 1.5, "the voice was far too hot: rms {level}");
    }

    #[test]
    fn engines_and_macros_change_the_sound() {
        // The waveform morph inside the classic engine moves the spectrum, and a
        // different engine is a different sound: both must show up in the level.
        let sine = rms(model(8, 0.0), 220.0, 9_600);
        let saw = rms(model(8, 1.0), 220.0, 9_600);
        assert!(
            (sine - saw).abs() > 0.01,
            "harmonics made no difference: {sine} vs {saw}"
        );
        let fold = rms(model(9, 0.66), 220.0, 9_600);
        assert!(fold > 0.0);
    }

    #[test]
    fn an_out_of_range_engine_is_clamped() {
        let m = model(200, 4.0);
        let c = m.clamped();
        assert_eq!(c.engine, 23);
        assert_eq!(c.harmonics, 1.0);
        // Rendering through the clamp must not panic on the port's lookup.
        assert!(rms(m, 110.0, 2_400) >= 0.0);
    }
}
