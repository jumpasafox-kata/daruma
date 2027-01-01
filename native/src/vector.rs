//! Native Sternmull vector instruments.
//!
//! The Sternmull devices are stereo vector oscillators: a phase clock walks a
//! figure and the two outputs become the left and right channels, so an XY scope
//! draws the shape. This module holds the oscillator and the shape functions;
//! `synth.rs` gives one instance to each note and the engine's normal insert,
//! envelope, mixing and scope paths do the rest.
//!
//! Fifteen figures so far. The first five are close readings of the geometry in
//! Sternmull's Kepler-Bouwkamp, sincos demo, line horizon, Nyquist-Shannon and
//! butterfly devices: nested polygons, triangle and circle sweeps, a quantised
//! horizon, a sampled staircase and a fluttering cosine body. The next ten are
//! creative reinterpretations inspired by Sternmull's other devices: spore
//! garden (mushrooms), bubble raft (blubb), tropic rings (trop), wirdo spirals,
//! boing ball (Boing), radar sweep, fractal spiral, glyph writer (text),
//! starfield and harmonic bloom (an original eight-partial bank inspired by
//! sincos 4001, not a port of its graph). They reuse the device ideas, not the
//! patches: every line below is original Rust. The source devices and their
//! licences are recorded in `research/sternmull/INVENTORY.md`; they are
//! reference material and are not bundled with the app.

use std::f32::consts::PI;

/// Shapes implemented so far. The number is stored in the song, so new shapes
/// must be appended rather than inserted.
pub const SHAPE_KEPLER: u8 = 0;
/// The sincos demo. Appended after Kepler so every song that already names a
/// shape keeps its numbering.
pub const SHAPE_SINCOS: u8 = 1;
/// Line horizon: the quantised line figure and its sunrise arc.
pub const SHAPE_LINE_HORIZON: u8 = 2;
/// Nyquist-Shannon: a sampled staircase and its analytic alias.
pub const SHAPE_NYQUIST: u8 = 3;
/// Butterfly: three cosine lobes and their flutter.
pub const SHAPE_BUTTERFLY: u8 = 4;
/// Spore garden: mushroom glyphs on a phase staircase (inspired by mushrooms).
pub const SHAPE_MUSHROOMS: u8 = 5;
/// Bubble raft: rising, wobbling bubble rings (inspired by blubb).
pub const SHAPE_BLUBB: u8 = 6;
/// Tropic rings: circle formations around one centre (inspired by trop).
pub const SHAPE_TROP: u8 = 7;
/// Wirdo spirals: skewed, echoed phase spirals (inspired by wirdo spirals).
pub const SHAPE_WIRDO: u8 = 8;
/// Boing ball: a squashing bounce on a lissajous path (inspired by Boing).
pub const SHAPE_BOING: u8 = 9;
/// Radar sweep: a rotating beam with rings and echoes (inspired by radar).
pub const SHAPE_RADAR: u8 = 10;
/// Fractal spiral: a small recursive stack of turning arms (inspired by fractal
/// spiral 1.8).
pub const SHAPE_FRACTAL: u8 = 11;
/// Glyph writer: a pen walking short abstract strokes (inspired by text).
pub const SHAPE_GLYPH: u8 = 12;
/// Starfield: drifting radial star streaks (inspired by starfield simulation).
pub const SHAPE_STARFIELD: u8 = 13;
/// Harmonic bloom: an original eight-partial stereo bank inspired by the idea
/// of sincos 4001, not a port of its graph.
pub const SHAPE_HARMONICS: u8 = 14;
/// Number of shapes the native host knows. Kept in step with
/// `VECTOR_SHAPES` by `scripts/check-vector.ts`.
pub const SHAPES: usize = 15;
/// Parameter slots in the vector model. Each shape uses a prefix and ignores
/// the rest, so a project can carry a shape with more controls than the UI
/// currently shows without failing. The modulation matrix always routes the
/// first six controls, as it does for every shape.
pub const PARAMS: usize = 24;

/// The sincos demo's defaults, in its control order: point, catheti,
/// hypotenuse, rotation, zoom, phase.
const SINCOS_DEFAULTS: [f32; 6] = [0.5, 0.5, 0.5, 0.25, 0.5, 0.25];
/// Line horizon's defaults: density, triangle skew, bow, split, squeeze,
/// sunrise and Shape (the sunrise edge clip). Shape opens the arc at 0.88, the
/// position the port used while it had only six slots; Drive is the transport
/// ramp shared by every line-horizon note.
const LINE_DEFAULTS: [f32; 7] = [5.0, 0.5, 0.45, 0.75, 0.55, 0.3, 0.88];
/// Nyquist-Shannon's defaults: frequency, pitch multiplier, samples, dots,
/// phase, artifact. These are the device's saved dial positions in its control
/// order: its `unpack 9.5 20 0.2 0 5 0 100` sends frequency, sampling rate,
/// sample dots, phase, pitch and artifact, so the frequency/pitch pair reads
/// 9.5 and 5 here even though they sit on either side of the sample controls.
/// The note is still what sets the voice's actual pitch.
const NYQUIST_DEFAULTS: [f32; 6] = [9.5, 5.0, 20.0, 0.2, 0.0, 0.0];
/// The Nyquist-Shannon scan-rate adapter. The patcher's frequency and pitch
/// dials multiply to 47.5 at their saved positions; the note supplies the base
/// rate, so the port divides that product by five and clamps it to 48 scans per
/// note. The Voice card carries the same two numbers for its live readout.
const NYQUIST_RATE_DIVISOR: f32 = 5.0;
const NYQUIST_MAX_SCAN: f32 = 48.0;
/// The patcher's `pitch` dial runs from −12 to 12 for this gate; negative values
/// freeze the phase, and 12 is the port's compatibility default so an existing
/// Butterfly keeps its old full-depth gate until the player asks for the
/// patcher's attenuation.
const BUTTERFLY_PITCH_FULL: f32 = 12.0;
/// Butterfly's defaults: round, fly, flower, speed, flutter, whiny, pitch. The
/// last is the patcher's pitch dial as a gate amount; the tracker note still
/// sets the oscillator's actual pitch.
const BUTTERFLY_DEFAULTS: [f32; 7] = [0.5, 0.5, 0.5, 0.5, 0.03, 0.5, BUTTERFLY_PITCH_FULL];

// The ten reinterpretations. Each default list is in its own control order;
// the same numbers live beside the sliders in `src/song.ts`, and the check
// script compares both sides.
const MUSHROOMS_DEFAULTS: [f32; 10] = [0.5, 5.0, 0.45, 0.6, 0.5, 0.5, 0.3, 0.5, 0.5, 0.2];
const BLUBB_DEFAULTS: [f32; 8] = [0.4, 1.5, 4.0, 0.5, 0.4, 0.3, 0.5, 0.4];
const TROP_DEFAULTS: [f32; 8] = [4.0, 5.0, 0.6, 0.3, 0.7, 0.5, 0.3, 0.2];
const WIRDO_DEFAULTS: [f32; 8] = [3.0, 3.0, 0.5, 0.2, 0.4, 0.3, 0.7, 0.5];
const BOING_DEFAULTS: [f32; 8] = [3.0, 0.5, 0.4, 2.5, 0.4, 0.3, 0.3, 0.5];
const RADAR_DEFAULTS: [f32; 10] = [1.2, 4.0, 3.0, 0.7, 0.5, 0.5, 0.4, 0.5, 0.2, 0.2];
const FRACTAL_DEFAULTS: [f32; 9] = [3.0, 2.0, 0.55, 0.35, 2.0, 0.3, 0.4, 0.3, 0.2];
const GLYPH_DEFAULTS: [f32; 8] = [0.0, 0.7, 0.25, 0.5, 3.0, 0.1, 0.5, 0.2];
const STARFIELD_DEFAULTS: [f32; 8] = [24.0, 1.2, 0.7, 0.5, 0.3, 0.4, 0.1, 0.3];
const HARMONICS_DEFAULTS: [f32; 10] = [0.4, 0.5, 0.6, 0.4, 0.5, 0.25, 0.2, 0.5, 0.5, 0.3];

/// The legal range of each shape's controls, in the same order as its defaults.
/// `clamped` and `modulated` both read this table, so a range can only change
/// in one place; the build-time check compares it with the Voice card's
/// sliders. A row's length is the shape's control count.
const SHAPE_RANGES: [&[(f32, f32)]; SHAPES] = [
    // Kepler-Bouwkamp: start, count, circle blend, zoom, rotation, skew.
    &[(3.0, 12.0), (1.0, 12.0), (0.0, 0.95), (0.02, 0.98), (-1.0, 1.0), (0.0, 1.0)],
    // Sincos: every control is normalised.
    &[(0.0, 1.0), (0.0, 1.0), (0.0, 1.0), (0.0, 1.0), (0.0, 1.0), (0.0, 1.0)],
    // Line horizon: density, triangle skew, bow, split, squeeze, sunrise, shape.
    &[(1.0, 12.0), (0.02, 0.98), (0.0, 1.0), (0.0, 1.0), (0.0, 1.0), (0.0, 1.0), (0.0, 1.0)],
    // Nyquist-Shannon: frequency, pitch, sampling rate, dots, phase, artifact.
    &[(0.0, 100.0), (0.0, 100.0), (1.0, 100.0), (0.0, 1.0), (0.0, 1.0), (0.0, 1.0)],
    // Butterfly: round, fly, flower, speed, flutter, whiny, pitch.
    &[(0.0, 1.0), (0.0, 1.0), (0.0, 1.0), (0.0, 10.0), (0.0, 1.0), (0.0, 10.0), (-BUTTERFLY_PITCH_FULL, BUTTERFLY_PITCH_FULL)],
    // Spore garden: grow, count, width, cap, stem, spread, wobble, speed, sharp, kick.
    &[(0.0, 1.0), (1.0, 12.0), (0.02, 1.0), (0.0, 1.0), (0.0, 1.0), (0.0, 1.0), (0.0, 1.0), (0.0, 4.0), (0.0, 1.0), (0.0, 1.0)],
    // Bubble raft: size, rate, density, rise, wobble, swirl, bright, scatter.
    &[(0.05, 1.0), (0.1, 8.0), (1.0, 10.0), (0.0, 1.0), (0.0, 1.0), (0.0, 1.0), (0.0, 1.0), (0.0, 1.0)],
    // Tropic rings: rings, count, radius, twist, orbit, spread, pulse, spin.
    &[(1.0, 8.0), (1.0, 12.0), (0.1, 1.0), (0.0, 1.0), (0.0, 2.0), (0.0, 1.0), (0.0, 1.0), (-1.0, 1.0)],
    // Wirdo spirals: arms, twist, curl, skew, warp, echo, zoom, spin.
    &[(1.0, 8.0), (0.5, 12.0), (0.0, 1.0), (-1.0, 1.0), (0.0, 1.0), (0.0, 1.0), (0.1, 1.0), (-2.0, 2.0)],
    // Boing ball: bounce, drop, elastic, ratio, squash, spin, damping, gravity.
    &[(1.0, 8.0), (0.0, 1.0), (0.0, 1.0), (1.0, 8.0), (0.0, 1.0), (0.0, 1.0), (0.0, 1.0), (0.0, 1.0)],
    // Radar sweep: sweep, rings, tunnels, beam, trail, spread, pulse, fade, kick, spin.
    &[(0.1, 6.0), (1.0, 8.0), (1.0, 8.0), (0.0, 1.0), (0.0, 1.0), (0.0, 1.0), (0.0, 1.0), (0.0, 1.0), (0.0, 1.0), (-1.0, 1.0)],
    // Fractal spiral: depth, twist, scale, rotate, branches, drift, echo, warp, spin.
    &[(1.0, 5.0), (0.25, 8.0), (0.2, 0.9), (0.0, 1.0), (1.0, 4.0), (0.0, 1.0), (0.0, 1.0), (0.0, 1.0), (-1.0, 1.0)],
    // Glyph writer: glyph, size, slant, space, repeat, jitter, weight, echo.
    &[(0.0, 5.0), (0.2, 1.0), (-1.0, 1.0), (0.1, 1.0), (1.0, 6.0), (0.0, 1.0), (0.0, 1.0), (0.0, 1.0)],
    // Starfield: stars, speed, spread, depth, warp, twinkle, spin, jitter.
    &[(4.0, 64.0), (0.1, 6.0), (0.2, 1.0), (0.0, 1.0), (0.0, 1.0), (0.0, 1.0), (-1.0, 1.0), (0.0, 1.0)],
    // Harmonic bloom: spread, fine, odd, even, tilt, phase, shimmer, stereo, focus, bloom.
    &[(0.0, 1.0), (0.0, 1.0), (0.0, 1.0), (0.0, 1.0), (0.0, 1.0), (0.0, 1.0), (0.0, 1.0), (0.0, 1.0), (0.0, 1.0), (0.0, 1.0)],
];

fn shape_ranges(shape: u8) -> &'static [(f32, f32)] {
    SHAPE_RANGES
        .get(shape as usize)
        .copied()
        .unwrap_or(SHAPE_RANGES[SHAPE_KEPLER as usize])
}

/// What makes a vector note: a shape and its normalised controls.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct VectorModel {
    pub shape: u8,
    /// The shape's own controls, in its own units, then unused slots. Values are
    /// clamped by `clamped`; each shape's first controls are documented beside
    /// its renderer.
    pub params: [f32; PARAMS],
}

impl Default for VectorModel {
    fn default() -> Self {
        Self {
            shape: SHAPE_KEPLER,
            params: [
                3.0,  // start at a triangle
                7.0,  // seven nested polygons
                0.15, // mostly polygon, a little circle return
                0.5,  // halfway between the inscribed and outer radius
                0.0,  // no rotation
                0.5,  // symmetric triangle
                0.0, 0.0, 0.0, 0.0, 0.0, 0.0,
                0.0, 0.0, 0.0, 0.0, 0.0, 0.0,
                0.0, 0.0, 0.0, 0.0, 0.0, 0.0,
            ],
        }
    }
}

impl VectorModel {
    /// The defaults a given shape starts from. The wire parser uses this so a
    /// chain that names a shape but omits its params starts on that shape's own
    /// figure, not on Kepler's clamped polygon numbers.
    pub fn default_params(shape: u8) -> [f32; PARAMS] {
        let mut p = [0.0; PARAMS];
        match shape {
            SHAPE_SINCOS => p[..SINCOS_DEFAULTS.len()].copy_from_slice(&SINCOS_DEFAULTS),
            SHAPE_LINE_HORIZON => p[..LINE_DEFAULTS.len()].copy_from_slice(&LINE_DEFAULTS),
            SHAPE_NYQUIST => p[..NYQUIST_DEFAULTS.len()].copy_from_slice(&NYQUIST_DEFAULTS),
            SHAPE_BUTTERFLY => p[..BUTTERFLY_DEFAULTS.len()].copy_from_slice(&BUTTERFLY_DEFAULTS),
            SHAPE_MUSHROOMS => p[..MUSHROOMS_DEFAULTS.len()].copy_from_slice(&MUSHROOMS_DEFAULTS),
            SHAPE_BLUBB => p[..BLUBB_DEFAULTS.len()].copy_from_slice(&BLUBB_DEFAULTS),
            SHAPE_TROP => p[..TROP_DEFAULTS.len()].copy_from_slice(&TROP_DEFAULTS),
            SHAPE_WIRDO => p[..WIRDO_DEFAULTS.len()].copy_from_slice(&WIRDO_DEFAULTS),
            SHAPE_BOING => p[..BOING_DEFAULTS.len()].copy_from_slice(&BOING_DEFAULTS),
            SHAPE_RADAR => p[..RADAR_DEFAULTS.len()].copy_from_slice(&RADAR_DEFAULTS),
            SHAPE_FRACTAL => p[..FRACTAL_DEFAULTS.len()].copy_from_slice(&FRACTAL_DEFAULTS),
            SHAPE_GLYPH => p[..GLYPH_DEFAULTS.len()].copy_from_slice(&GLYPH_DEFAULTS),
            SHAPE_STARFIELD => p[..STARFIELD_DEFAULTS.len()].copy_from_slice(&STARFIELD_DEFAULTS),
            SHAPE_HARMONICS => p[..HARMONICS_DEFAULTS.len()].copy_from_slice(&HARMONICS_DEFAULTS),
            _ => p = Self::default().params,
        }
        p
    }

    /// Keep a model from the UI or a project inside the values the renderer can
    /// actually use. A non-number falls back to the default for its slot rather
    /// than propagating a NaN into the audio thread.
    pub fn clamped(self) -> Self {
        let shape = if (self.shape as usize) < SHAPES {
            self.shape
        } else {
            SHAPE_KEPLER
        };
        let defaults = Self::default_params(shape);
        let mut p = self.params;
        for i in 0..PARAMS {
            if !p[i].is_finite() {
                p[i] = defaults[i];
            }
        }
        for (i, &(lo, hi)) in shape_ranges(shape).iter().enumerate() {
            p[i] = p[i].clamp(lo, hi);
        }
        Self { shape, params: p }
    }
}

/// One note's vector oscillator. It carries its own phase, so a chord draws
/// every note's figure at its own pitch and speed.
pub struct VectorNote {
    sr: f32,
    phase: f32,
    step: f32,
    /// Seconds since the note started, for butterfly's slow flutter and Whiny
    /// gate. Line horizon's Drive is shared by the whole instrument instead, so
    /// it follows the transport tempo rather than restarting on every note.
    clock: f32,
    /// The shape as the panel set it, before the modulation matrix moves it.
    base: VectorModel,
    /// The shape this block draws: `base` with the matrix's offsets applied.
    model: VectorModel,
}

impl VectorNote {
    pub fn new(sr: f32, model: VectorModel) -> Self {
        let mut note = Self {
            sr: sr.max(1.0),
            phase: 0.0,
            step: 0.0,
            clock: 0.0,
            base: model.clamped(),
            model: model.clamped(),
        };
        note.set_step(440.0);
        note
    }

    /// Start this note: fresh phase, new pitch and a possibly new shape.
    pub fn restart(&mut self, hz: f32, model: VectorModel) {
        self.apply(model);
        self.phase = 0.0;
        self.clock = 0.0;
        self.set_step(hz);
    }

    /// Retune this note without restarting its phase, for portamento.
    pub fn set_pitch(&mut self, hz: f32) {
        self.set_step(hz);
    }

    /// A live edit of the shape's controls reaches the note that is sounding.
    pub fn apply(&mut self, model: VectorModel) {
        self.base = model.clamped();
        self.model = self.base;
    }

    /// Move the figure's six controls by the matrix's normalised offsets. The
    /// offsets are relative to the panel's settings, so a route that returns to
    /// zero returns the figure to exactly where it was set.
    pub fn apply_modulation(&mut self, offsets: [f32; 6]) {
        self.model = modulated(self.base, offsets);
    }

    /// The figure as the current block draws it. This is the panel value with
    /// the matrix's offsets applied, exposed for the synth's route tests.
    #[cfg(test)]
    pub fn model(&self) -> VectorModel {
        self.model
    }

    fn set_step(&mut self, hz: f32) {
        // A vector figure is read as an audio-rate waveform. Above Nyquist the
        // phase would alias into a different figure, so hold it at the edge;
        // musical notes never reach this.
        let s = if hz.is_finite() && hz > 0.0 {
            (hz / self.sr).clamp(0.0, 0.45)
        } else {
            0.0
        };
        self.step = s;
    }

    /// One stereo frame. The two outputs are the figure's X and Y, at a level
    /// that leaves room for the voice envelope and the instrument fader.
    pub fn next_frame(&mut self, drive: f32) -> (f32, f32) {
        let m = self.model;
        // Butterfly's Whiny is a phase gate: the original patch multiplies the
        // oscillator's frequency by a slow, rectified cosine, so the figure
        // holds and resumes rather than changing the note's pitch. Every other
        // shape advances at the note's own step.
        let gate = if m.shape == SHAPE_BUTTERFLY {
            butterfly_gate(m.params, self.clock)
        } else {
            1.0
        };
        let p = self.phase;
        self.phase += self.step * gate;
        if self.phase >= 1.0 {
            self.phase -= self.phase.floor();
        }
        let t = self.clock;
        // Keep wall time short enough that f32 still resolves the slow LFOs;
        // one hour is many times longer than any note.
        self.clock = (self.clock + 1.0 / self.sr) % 3600.0;
        match m.shape {
            SHAPE_KEPLER => kepler(m.params, p),
            SHAPE_SINCOS => sincos(m.params, p),
            SHAPE_LINE_HORIZON => line_horizon(m.params, p, drive),
            SHAPE_NYQUIST => nyquist(m.params, p),
            SHAPE_BUTTERFLY => butterfly(m.params, p, t),
            SHAPE_MUSHROOMS => mushrooms(m.params, p, t),
            SHAPE_BLUBB => blubb(m.params, p, t),
            SHAPE_TROP => trop(m.params, p, t),
            SHAPE_WIRDO => wirdo(m.params, p, t),
            SHAPE_BOING => boing(m.params, p, t),
            SHAPE_RADAR => radar(m.params, p, t),
            SHAPE_FRACTAL => fractal(m.params, p, t),
            SHAPE_GLYPH => glyph(m.params, p, t),
            SHAPE_STARFIELD => starfield(m.params, p, t),
            SHAPE_HARMONICS => harmonics(m.params, p, t),
            _ => (0.0, 0.0),
        }
    }
}

/// One frame of the line-horizon Drive ramp at a song tempo. The source runs a
/// `phasor~ 4n` locked to the transport: one ramp per quarter note, so 120 BPM
/// is two cycles a second. The synth integrates this step once per sample and
/// hands the same phase to every vector voice.
pub fn drive_step(bpm: f32, sr: f32) -> f32 {
    (bpm.clamp(20.0, 999.0) / 60.0 / sr.max(1.0)).clamp(0.0, 0.5)
}

/// A vector shape with six normalised modulation offsets applied. Each shape
/// owns its own units, so a full-depth route covers the same fraction of each
/// control rather than adding one raw unit to a polygon count and a zoom alike.
fn modulated(base: VectorModel, offsets: [f32; 6]) -> VectorModel {
    let base = base.clamped();
    let mut p = base.params;
    let ranges = shape_ranges(base.shape);
    for i in 0..6 {
        let (lo, hi) = ranges[i];
        p[i] = (p[i] + offsets[i] * (hi - lo)).clamp(lo, hi);
    }
    VectorModel {
        shape: base.shape,
        params: p,
    }
    .clamped()
}

/// A skewed triangle from 0 to 1: `shape` 0.5 is symmetric, lower values make
/// the rising edge shorter, and 0 or 1 collapse to a saw-ish edge.
fn triangle(mut phase: f32, shape: f32) -> f32 {
    phase = phase - phase.floor();
    let s = shape.clamp(0.001, 0.999);
    if phase < s {
        phase / s
    } else {
        (1.0 - phase) / (1.0 - s)
    }
}

fn clip(v: f32, lo: f32, hi: f32) -> f32 {
    v.max(lo).min(hi)
}

fn sign(v: f32) -> f32 {
    if v > 0.0 {
        1.0
    } else if v < 0.0 {
        -1.0
    } else {
        0.0
    }
}

/// Draw the Kepler-Bouwkamp construction: a regular polygon whose side is
/// followed by a line, with a circular return to the next inscribed polygon.
/// The phase walks the complete sequence; the two returns become X and Y.
///
/// `p[0]` first polygon, `p[1]` polygon count, `p[2]` circle blend, `p[3]`
/// zoom, `p[4]` rotation, `p[5]` triangle skew.
fn kepler(p: [f32; PARAMS], phase: f32) -> (f32, f32) {
    let start = p[0].clamp(3.0, 12.0);
    let count = p[1].clamp(1.0, 12.0);
    let blend = p[2].clamp(0.0, 0.95);
    let zoom = p[3].clamp(0.02, 0.98);
    let rotation = p[4].clamp(-1.0, 1.0);
    let skew = p[5].clamp(0.0, 1.0);

    let f = triangle(phase, skew);
    let step_phase = (f * count).fract();
    let polygon = (f * count - step_phase + start).clamp(3.0, 14.0);
    let polygon_phase = clip((step_phase - blend) / (1.0 - blend), 0.0, 1.0);
    let mut circle_phase = clip(step_phase / blend.max(0.0001), 0.0, 1.0);
    if step_phase > blend {
        circle_phase = 0.0;
    }

    let rad_in = (PI / polygon).cos();
    let mut rad_prev = 1.0f32;
    if polygon > start {
        // The radius of the previous polygon, through the same inscribed
        // product. The loops are bounded by the twelve-figure limit above.
        let mut i = polygon as i32;
        while i > start as i32 {
            rad_prev *= (PI / (i - 1) as f32).cos();
            i -= 1;
        }
    }
    let mut rad_next = 1.0f32;
    let mut i = polygon as i32;
    while (i as f32) < start + count - 1.0 {
        rad_next *= (PI / (i + 1) as f32).cos();
        i += 1;
    }

    let first = (polygon - start).abs() < 0.001;
    let not_first = if first { 0.0 } else { 1.0 };
    let mut wave_x = 0.0f32;
    let mut wave_y = 0.0f32;

    if circle_phase > 0.0 {
        // The circular return bends to meet the next polygon's corner. When
        // `first` is set the figure starts on the polygon itself, so the offset
        // terms drop out.
        let mut c = circle_phase;
        if !first {
            let half = 0.5 / polygon.max(1.0);
            if c > 1.0 - half {
                let bent = triangle((c - (1.0 - half)) / half, 0.5 + 0.5 * blend);
                c = bent * half + 1.0 - half;
            }
        }
        let angle = (c + not_first * (1.0 - zoom) * 0.5 / (polygon - 1.0)
            - zoom * if first { 0.5 / polygon } else { 0.0 })
            * 2.0
            * PI;
        let radius = rad_in + zoom * (1.0 - rad_in);
        wave_x = -angle.sin() * radius;
        wave_y = angle.cos() * radius;
    }

    if polygon_phase > 0.0 {
        let pp = (polygon_phase + 1.0 - (1.0 - zoom) * 0.5 / polygon).fract();
        let mut line_phase = (pp * polygon).fract();
        let line_number = (pp * polygon).floor() + if (pp * polygon) > 0.0 { 1.0 } else { 0.0 };
        // On the last edge of a polygon, bend the return so it does not cut
        // across the next polygon's start.
        if polygon < start + count - 1.0
            && (line_number - polygon).abs() < 0.001
            && line_phase > 0.5 * zoom
            && line_phase < 0.5 + 0.5 * zoom
        {
            line_phase = triangle((line_phase - 0.5 * zoom) * 2.0, 1.0 - blend) / 2.0 + 0.5 * zoom;
        }
        let line = (line_phase * 2.0 - 1.0) * (PI / polygon).sin();
        let corner = line_number / polygon * 2.0 * PI;
        wave_x = line * corner.cos() + rad_in * corner.sin();
        wave_y = rad_in * corner.cos() - line * corner.sin();
    }

    let radius = zoom * rad_prev + (1.0 - zoom) * rad_next;
    wave_x *= radius;
    wave_y *= radius;
    let angle = rotation * (polygon - start) * 2.0 * PI;
    let x = wave_x * angle.cos() + wave_y * angle.sin();
    let y = wave_y * angle.cos() - wave_x * angle.sin();
    // The device's output is a full-scale stereo waveform. Leave a little
    // headroom so a dense figure does not clip the insert chain before the
    // voice envelope has shaped it.
    (x * 0.62, y * 0.62)
}

/// Draw the sincos demo: the phase is split between a circle, the pointer from
/// its centre, the two legs of the right triangle at the pointer's angle, and
/// two sweeps of a sine and cosine wave. The controls shorten each part and
/// rotate the second sweep, so the figure reads as the trigonometry it is.
///
/// `p[0]` point (the circle's arc), `p[1]` catheti (the pointer's duration),
/// `p[2]` hypotenuse (the cosine leg's duration), `p[3]` rotation, `p[4]` zoom,
/// `p[5]` the pointer's phase/angle.
fn sincos(p: [f32; PARAMS], phase: f32) -> (f32, f32) {
    let point = p[0].clamp(0.0, 1.0);
    let pointer_int = p[1].clamp(0.0, 1.0) * 0.2;
    let triangle_int = p[2].clamp(0.0, 1.0) * 0.2;
    let crot = p[3].clamp(0.0, 1.0);
    let zoom = 0.75 * p[4].clamp(0.0, 1.0);
    let pos = p[5].clamp(0.0, 1.0);

    let phas = phase - phase.floor();
    let int1 = 1.0;
    let int2 = pointer_int;
    let int3 = triangle_int;
    let int4 = zoom / (1.01 - zoom);
    let int5 = int4;
    let total = int1 + int2 + int3 + int4 + int5;
    let t1 = int1 / total;
    let t2 = (int1 + int2) / total;
    let t3 = (int1 + int2 + int3) / total;
    let t4 = (int1 + int2 + int3 + int4) / total;
    let t5 = 1.0;

    let cx = (2.0 * PI * pos).cos();
    let sy = (2.0 * PI * pos).sin();

    let mut wx = 0.0f32;
    let mut wy = 0.0f32;
    let mut z = 1.0f32;

    if phas < t1 {
        let phas1 = phas / t1;
        let c = (phas1 * (1.0 + point) - point / 2.0).clamp(0.0, 1.0);
        wx = (2.0 * PI * (c + pos)).cos();
        wy = (2.0 * PI * (c + pos)).sin();
    } else if phas < t2 {
        let phas2 = (phas - t1) / (t2 - t1);
        let hyp_shape = if triangle_int > 0.0 { 1.0 } else { 0.5 };
        let line = 1.0 - triangle(phas2, hyp_shape);
        wx = line * cx;
        wy = line * sy;
    } else if phas < t3 {
        let phas3 = (phas - t2) / (t3 - t2);
        let leg_shape = if pointer_int > 0.0 { 0.0 } else { 0.5 };
        let phas3 = 1.0 - triangle(phas3, leg_shape);
        let sum = cx.abs() + sy.abs();
        let ax = (cx / sum).abs();
        let ay = (sy / sum).abs();
        if phas3 < ax {
            wx = phas3 / ax * cx;
            wy = 0.0;
        } else {
            wy = if ay > 1e-9 {
                (phas3 - ax) / ay * sy
            } else {
                0.0
            };
            wx = cx;
        }
    } else if phas < t4 {
        let phas4 = triangle((phas - t3) / (t4 - t3), 0.5);
        let line_len = 1.0 - cx;
        let kk = 2.0 + 18.0 * zoom;
        if phas4 * kk < line_len {
            wx = 1.0 - line_len + phas4 * kk;
            wy = sy;
        } else {
            z = 0.0;
            let phes = if (kk - line_len).abs() > 1e-9 {
                (phas4 * kk - line_len) / (kk - line_len)
            } else {
                0.0
            };
            wx = 1.0 - 2.0 * zoom + phes * 2.0 * zoom;
            wy = -zoom
                - (1.0 - zoom) * (-2.0 * PI * pos + 2.0 * zoom * PI * phes / (1.0 - zoom)).sin();
        }
    } else if phas < t5 {
        let phas5 = triangle((phas - t4) / (t5 - t4), 0.5);
        let line_len = 1.0 - sy;
        let cret = crot * (1.0 - cx);
        let line_time = line_len + cret;
        let kk = 2.0 + 18.0 * zoom;
        if phas5 * kk < line_time {
            wx = cx;
            wy = 1.0 - line_len + phas5 * kk;
            if phas5 * kk >= line_len && crot > 1e-6 && (1.0 - cx) > 1e-6 {
                // The return bends through a quarter circle into the next
                // figure; crot/cret is 1/(1-cx), so this radius form is stable.
                let bend = 1.0 - cx;
                let v = (wy - 1.0) / bend;
                wx = -(PI / 2.0 * v).cos() * bend + 1.0;
                wy = (PI / 2.0 * v).sin() * bend + 1.0;
            }
        } else {
            z = 0.0;
            let denom = kk - line_len - cret;
            let phes = if denom.abs() > 1e-9 {
                (phas5 * kk - line_len - cret) / denom
            } else {
                0.0
            };
            let x1 = ((-2.0 * PI * pos + 2.0 * zoom * PI * phes / (1.0 - zoom)).cos() - 1.0)
                * (1.0 - zoom);
            let y1 = phes * 2.0 * zoom;
            let ang = PI / 2.0 * crot;
            wx = x1 * ang.cos() + y1 * ang.sin() + 1.0 - 2.0 * zoom;
            wy = y1 * ang.cos() - x1 * ang.sin() + 1.0 - 2.0 * zoom;
        }
    }

    let x = wx * (1.0 - z * zoom) - z * zoom;
    let y = wy * (1.0 - z * zoom) - z * zoom;
    // Leave headroom before the voice envelope and inserts, as Kepler does; the
    // cosine sweep's rotated return is the tallest point of the figure.
    (x * 0.55, y * 0.55)
}

/// Draw line horizon: a triangle phase drives a quantised vertical stair and a
/// horizontal echo of the same stair. The sunrise arc takes over only in the
/// overshoot above one (about the last 13% at the saved Sunrise 0.3), clipped
/// at the device's Shape edge. The Max patch drives `vdrive` with a
/// transport-locked `phasor~ 4n`; `drive` is that ramp, advanced by the synth
/// once per sample from the song tempo so every note shares its phase.
///
/// `p[0]` density, `p[1]` triangle skew, `p[2]` bow, `p[3]` split, `p[4]`
/// squeeze, `p[5]` sunrise, `p[6]` Shape edge.
fn line_horizon(p: [f32; PARAMS], phase: f32, drive: f32) -> (f32, f32) {
    let dens = p[0].clamp(1.0, 12.0);
    let skew = p[1].clamp(0.02, 0.98);
    let bow = p[2].clamp(0.0, 1.0);
    let split = p[3].clamp(0.0, 1.0);
    // The device's gen~ does `squeez = 1 - in7`, so the saved dial position
    // reads as the lighter squeeze; apply the same inversion here.
    let squeeze = 1.0 - p[4].clamp(0.0, 1.0);
    let sunrise = p[5].clamp(0.0, 1.0);
    let edge = p[6].clamp(0.0, 1.0);

    let phas = triangle(phase, skew) * (1.0 + sunrise * 0.5);
    let sun_angle = (clip(phas, 1.0, 2.0) - sunrise * 0.25) * 4.0 * PI;
    let mut sun_x = sun_angle.cos();
    let mut sun_y = sun_angle.sin();
    sun_x = clip(
        (clip(sun_x, -edge, edge) - (1.0 + (sunrise * PI).cos())) * split,
        -split,
        1.0,
    );
    sun_y = clip(sun_y, -edge, edge) * split;

    let mut vphas = clip(phas, 0.0, 1.0) * 2.0 - 1.0;
    let mut hphas = triangle((vphas * dens * 0.5).fract(), 0.5) * 2.0 - 1.0;
    if phas > 1.0 {
        // The sunrise takes over for the rest of the cycle.
        vphas = 0.0;
        hphas = 0.0;
    } else {
        sun_x = 0.0;
        sun_y = 0.0;
    }

    let s = sign(vphas);
    let vcut = (vphas * dens).trunc() / dens;
    let vdrive = vcut + s * drive / dens;
    let vbow = (1.0 - bow) * vdrive + bow * vdrive * vdrive * vdrive;
    let vsplit = sign(vbow) * split + (1.0 - split) * vbow;
    let hsqueez = (1.0 - squeeze) * hphas + squeeze * hphas * vbow.abs();

    // The sum of the two parts and the cubic bow can leave the nominal range
    // at extreme settings; keep the voice inside the chain's headroom.
    let x = clip((hsqueez + sun_y) * 0.8, -1.0, 1.0);
    let y = clip((vsplit + sun_x) * 0.8, -1.0, 1.0);
    (x, y)
}

/// Draw Nyquist-Shannon: the phase is sampled into a staircase and the
/// unsampled analytic curve is drawn beside it. Where the two disagree is the
/// aliasing the device is named for. Gen's `change()` is the sign of the
/// derivative, so the Max patch uses the first, direct sine while the triangle
/// is rising and the analytic alias while it is falling. The two forms meet at
/// the triangle's peak, so the switch is continuous.
///
/// `p[0]` frequency, `p[1]` pitch multiplier, `p[2]` samples per cycle,
/// `p[3]` dots (how hard the sample staircase is blended), `p[4]` phase,
/// `p[5]` artifact (triangle skew). The device's frequency and pitch dials
/// multiply to its absolute scan rate in Hz (47.5 at the saved positions); a
/// tracker note already supplies the base rate, so the port divides that
/// product by five to put the saved 47.5 at 9.5 scans per note.
fn nyquist(p: [f32; PARAMS], phase: f32) -> (f32, f32) {
    let freq = p[0].clamp(0.0, 100.0);
    let rate = (freq * p[1].clamp(0.0, 100.0) / NYQUIST_RATE_DIVISOR)
        .clamp(0.0, NYQUIST_MAX_SCAN);
    let samples = p[2].clamp(1.0, 100.0);
    let dots = p[3].clamp(0.0, 1.0);
    let ps = 1.0 - p[4].clamp(0.0, 1.0);
    let skew = 1.0 - p[5].clamp(0.0, 1.0);

    let cycle = (phase * rate).fract();
    let fphas = triangle(cycle, skew);
    let blend = 1.0 / (1.0 - dots + 0.001);
    let stair = (fphas * samples).trunc() / samples;
    let step = ((fphas * samples).fract() * blend).clamp(0.0, 1.0) / samples;
    let q = stair + step;

    let x = (q * 2.0 - 1.0) * 0.85;
    // `change(fphas) == 1` is true on the triangle's rising edge. On the
    // falling edge the device draws the analytic, aliased branch.
    let y = if cycle < skew {
        (freq * 2.0 * PI * q + ps * PI).sin()
    } else {
        -(samples * PI * q + PI / 2.0).sin()
            * (q * (samples * 0.5 - freq) * 2.0 * PI - ps * PI).sin()
    };
    (x.clamp(-1.0, 1.0), (y * 0.85).clamp(-1.0, 1.0))
}

/// Draw butterfly: a twelve-times cosine lobe, a forty-eight-times cosine
/// fringe and a fifth-power sine, mixed and then swept around the stereo field
/// by a flutter phasor. The Max device weights those three terms with `fly`,
/// `flower` and `round` respectively, each over three, and rotates the result
/// by `12 + 12 * flutter * cos(speed)`. Speed and flutter are the slow rotation.
/// Its `whiny` phase gate is applied by `VectorNote`, not by this pure shape
/// function.
///
/// `p[0]` round (fifth-power sine), `p[1]` fly (twelve-times cosine), `p[2]`
/// flower (forty-eight-times cosine), `p[3]` speed (Hz), `p[4]` flutter, `p[5]`
/// whiny, then `p[6]` pitch: the patcher's pitch dial, as a gate amount rather
/// than a tuning offset. Whiny gates the phase instead of the output, as the
/// original's frequency multiply does; it is not a pitch offset.
fn butterfly(p: [f32; PARAMS], phase: f32, seconds: f32) -> (f32, f32) {
    let round = p[0].clamp(0.0, 1.0);
    let fly = p[1].clamp(0.0, 1.0);
    let flower = p[2].clamp(0.0, 1.0);
    let speed = p[3].clamp(0.0, 10.0);
    let flutter = p[4].clamp(0.0, 1.0);

    let a = 2.0 * PI * phase;
    let twelve = (12.0 * a).cos().max(0.0).powf(2.714);
    let forty_eight = (48.0 * a).cos();
    let fifth = a.sin().powi(5);
    let body = (fly / 3.0) * twelve - (flower / 3.0) * 2.0 * forty_eight - (round / 3.0) * fifth;

    let angle = phase * (12.0 + 12.0 * flutter * (2.0 * PI * speed * seconds).cos());
    let x = (body * (2.0 * PI * angle).sin() * 1.1).clamp(-1.0, 1.0);
    let y = (body * (2.0 * PI * angle).cos() * 1.1).clamp(-1.0, 1.0);
    (x, y)
}

/// Butterfly's slow pitch gate. The Max device multiplies the oscillator's
/// frequency by a rectified cosine at the Whiny rate and scales that gate by its
/// separate pitch dial; keeping the phase still is the exact equivalent for a
/// fixed note. The tracker note still sets the voice's pitch, so `p[6]` is used
/// only as the gate amount, matching the patcher's `pitch / 12` factor without
/// retuning the oscillator. Negative Pitch freezes, as the patcher's clamp does.
/// The port keeps Whiny zero open (the effect switched off); the patcher's
/// selector closes the gate at zero, which is the documented difference shown in
/// the Voice card.
fn butterfly_gate(p: [f32; PARAMS], seconds: f32) -> f32 {
    let whiny = p[5].clamp(0.0, 10.0);
    if whiny <= 0.001 {
        1.0
    } else {
        let pitch = (p[6] / BUTTERFLY_PITCH_FULL).clamp(0.0, 1.0);
        (2.0 * PI * whiny * seconds).cos().max(0.0).sqrt() * pitch.sqrt()
    }
}

/* ------------------------------------------ reinterpretations, shapes 5-14 */

/// A deterministic hash to 0..1. The later figures use scatter and twinkle
/// without carrying a random generator: the same phase and clock always give
/// the same frame, so an offline bounce matches what the scope shows.
fn hash01(n: u32) -> f32 {
    let mut x = n.wrapping_mul(747_796_405).wrapping_add(2_891_336_453);
    x = ((x >> ((x >> 28) + 4)) ^ x).wrapping_mul(277_803_737);
    x = (x >> 22) ^ x;
    (x & 0xffff) as f32 / 65535.0
}

/// Spore garden, inspired by Sternmull's mushrooms: a row of mushroom glyphs
/// walking a phase staircase. Each cell draws a stem and then an arched cap;
/// Grow lifts the cap, Count sets the row, Spread pushes the cells into a
/// staircase, Wobble sways them with the clock, and Kick adds a short bounce at
/// the start of every cell. Original geometry, not a copy of the device.
fn mushrooms(p: [f32; PARAMS], phase: f32, seconds: f32) -> (f32, f32) {
    let grow = p[0].clamp(0.0, 1.0);
    let count = p[1].round().clamp(1.0, 12.0);
    let width = p[2].clamp(0.02, 1.0);
    let cap = p[3].clamp(0.0, 1.0);
    let stem = p[4].clamp(0.0, 1.0);
    let spread = p[5].clamp(0.0, 1.0);
    let wobble = p[6].clamp(0.0, 1.0);
    let speed = p[7].clamp(0.0, 4.0);
    let sharp = p[8].clamp(0.0, 1.0);
    let kick = p[9].clamp(0.0, 1.0);

    let scaled = phase * count;
    let index = scaled.floor() as u32;
    let u = scaled.fract();
    let dir = if index % 2 == 0 { 1.0f32 } else { -1.0 };
    let sway = wobble * (2.0 * PI * speed * seconds + index as f32 * 1.7).sin();
    let stair = if count > 1.0 {
        (index as f32 / (count - 1.0)) * 2.0 - 1.0
    } else {
        0.0
    };
    let base_x = dir * spread * 0.45 * stair + sway * 0.12;
    let base_y = -0.25 + 0.22 * spread * ((index % 3) as f32 - 1.0);
    let grow_scale = 0.4 + 0.6 * grow;
    let stem_h = (0.25 + 0.55 * stem) * 0.7;
    let cap_w = width * (0.55 + 0.45 * cap) * grow_scale;

    let (x, mut y) = if u < 0.5 {
        // The stem rises from the foot to the cap.
        let v = u / 0.5;
        (
            base_x + sway * 0.06 * v,
            base_y - stem_h * 0.5 + stem_h * v,
        )
    } else {
        // The cap: a half arch from left to right, with a sharper crown when
        // Sharp is high.
        let v = (u - 0.5) / 0.5;
        let angle = PI * v;
        (
            base_x + cap_w * (-angle.cos()) * 0.85,
            base_y + stem_h * 0.5 + cap * 0.6 * grow_scale * angle.sin().powf(0.55 + sharp * 0.9),
        )
    };
    let bounce = (-9.0 * u).exp() * kick;
    y += bounce * 0.2;
    (clip(x * grow_scale * 1.1, -1.0, 1.0), clip(y * 0.95 + 0.1, -1.0, 1.0))
}

/// Bubble raft, inspired by Sternmull's blubb: several bubbles rise, wobble and
/// pop. Each bubble has a deterministic identity (spread, phase offset and rate)
/// so the figure shimmers without a random generator. Size sets the bubble
/// radius, Density the count, Rise the travel, Bright the inner ring, Scatter
/// the horizontal spread. Original geometry, not a copy of the device.
fn blubb(p: [f32; PARAMS], phase: f32, seconds: f32) -> (f32, f32) {
    let size = p[0].clamp(0.05, 1.0);
    let rate = p[1].clamp(0.1, 8.0);
    let density = p[2].round().clamp(1.0, 10.0) as u32;
    let rise = p[3].clamp(0.0, 1.0);
    let wobble = p[4].clamp(0.0, 1.0);
    let swirl = p[5].clamp(0.0, 1.0);
    let bright = p[6].clamp(0.0, 1.0);
    let scatter = p[7].clamp(0.0, 1.0);

    let mut x = 0.0f32;
    let mut y = 0.0f32;
    let mut weight = 0.0f32;
    for i in 0..density {
        let h1 = hash01(i * 31 + 3);
        let h2 = hash01(i * 31 + 7);
        let h3 = hash01(i * 31 + 11);
        let speed = rate * (0.55 + 0.9 * h1);
        let life = (seconds * speed + h2).fract();
        let env = (PI * life).sin().max(0.0).powf(0.7) * (-1.1 * life).exp();
        let bx = (h3 * 2.0 - 1.0) * (0.25 + 0.75 * scatter)
            + wobble * 0.18 * (2.0 * PI * (seconds * speed * 2.3 + h1)).sin();
        let by = (life - 0.5) * (0.8 + rise * 0.9);
        let r = size * env * (0.35 + 0.5 * h2);
        let ring = 2.0 * PI * phase * (1.0 + bright * 2.5) + life * 9.0 + i as f32;
        let turn = swirl * 4.0 * PI * life;
        x += bx * env + r * ring.cos() + r * 0.4 * turn.cos();
        y += by * env + r * ring.sin() + r * 0.4 * turn.sin();
        weight += env + 0.15;
    }
    let norm = 1.0 / weight.max(0.1);
    (clip(x * norm * 2.2, -1.0, 1.0), clip(y * norm * 2.2, -1.0, 1.0))
}

/// Tropic rings, inspired by Sternmull's trop: circle formations around one
/// centre. Rings is how many circles are stacked; each one turns faster and
/// smaller, so their sum draws a rosette. Twist turns the stack, Orbit adds a
/// slow wobble to each turn, Pulse breathes the radius, Spin rotates the whole
/// figure on the clock. Original geometry, not a copy of the device.
fn trop(p: [f32; PARAMS], phase: f32, seconds: f32) -> (f32, f32) {
    let rings = p[0].round().clamp(1.0, 8.0) as u32;
    let count = p[1].round().clamp(1.0, 12.0);
    let radius = p[2].clamp(0.1, 1.0);
    let twist = p[3].clamp(0.0, 1.0);
    let orbit = p[4].clamp(0.0, 2.0);
    let spread = p[5].clamp(0.0, 1.0);
    let pulse = p[6].clamp(0.0, 1.0);
    let spin = p[7].clamp(-1.0, 1.0);

    let mut x = 0.0f32;
    let mut y = 0.0f32;
    // The stack's relative amplitudes start at one; Radius scales the result
    // after normalising, so it sets the size instead of cancelling out.
    let mut amp = 1.0f32;
    let mut norm = 0.0f32;
    for k in 0..rings {
        let fk = k as f32;
        let angle = 2.0 * PI
            * (phase * count * (1.0 + fk * 0.41) + twist * fk * 0.33 + orbit * fk * 0.07
                + (2.0 * PI * seconds * 0.13).sin() * orbit * 0.05)
            + 2.0 * PI * spin * seconds;
        let breath = 1.0 - pulse * 0.45 * (0.5 + 0.5 * (2.0 * PI * (phase * count + seconds * 0.4)).sin());
        let r = amp * breath;
        x += r * angle.cos();
        y += r * angle.sin();
        // Pulse breathes the radius, so the normaliser keeps the un-breathed
        // amplitude; dividing by r would cancel the breath out.
        norm += amp;
        amp *= 0.55 + 0.3 * twist + 0.2 * spread;
    }
    let scale = 0.85 * radius / norm.max(0.25);
    (clip(x * scale, -1.0, 1.0), clip(y * scale, -1.0, 1.0))
}

/// Wirdo spirals, inspired by Sternmull's wirdo spirals: an arm walks outward
/// while it turns, with a second echoed arm and a skewed warp. Arms sets how
/// many arms the phase divides into, Twist the turns per arm, Curl the radius
/// growth, Skew a lateral bend, Warp a sinusoidal ripple, Echo the second arm,
/// Zoom the size and Spin the wall-clock rotation. Original geometry.
fn wirdo(p: [f32; PARAMS], phase: f32, seconds: f32) -> (f32, f32) {
    let arms = p[0].round().clamp(1.0, 8.0);
    let twist = p[1].clamp(0.5, 12.0);
    let curl = p[2].clamp(0.0, 1.0);
    let skew = p[3].clamp(-1.0, 1.0);
    let warp = p[4].clamp(0.0, 1.0);
    let echo = p[5].clamp(0.0, 1.0);
    let zoom = p[6].clamp(0.1, 1.0);
    let spin = p[7].clamp(-2.0, 2.0);

    let scaled = phase * arms;
    let arm = scaled.floor();
    let u = scaled.fract();
    let angle = 2.0 * PI * (twist * u + spin * seconds) + arm * 2.0 * PI / arms;
    let r = zoom * (0.12 + 0.88 * u.powf(1.0 + curl * 2.2));
    let ripple = warp * 0.35 * (2.0 * PI * (twist * 2.0 * u + seconds * 0.35)).sin() * r;
    let mut x = r * angle.cos() - ripple * angle.sin() + skew * 0.22 * (2.0 * PI * u).sin();
    let mut y = r * angle.sin() + ripple * angle.cos() + skew * 0.12 * u;
    let turn = 0.35 + 0.65 * echo;
    let r2 = r * (0.55 + 0.25 * echo);
    x += echo * 0.75 * r2 * (angle + PI * turn).cos();
    y += echo * 0.75 * r2 * (angle + PI * turn).sin();
    (clip(x * 0.8, -1.0, 1.0), clip(y * 0.8, -1.0, 1.0))
}

/// Boing ball, inspired by Sternmull's Boing: a ball bounces on a floor while
/// it travels along a lissajous path. Bounce sets the bounces per phase,
/// Gravity flattens the arc, Drop makes the apex sharp, Squash widens the ball
/// at impact, Elastic adds a ring after impact, Damping lowers later bounces,
/// Ratio sets the sideways frequency and Spin lets the path turn on the clock.
/// Original geometry, not a copy of the device.
fn boing(p: [f32; PARAMS], phase: f32, seconds: f32) -> (f32, f32) {
    let bounce = p[0].round().clamp(1.0, 8.0);
    let drop = p[1].clamp(0.0, 1.0);
    let elastic = p[2].clamp(0.0, 1.0);
    let ratio = p[3].clamp(1.0, 8.0);
    let squash = p[4].clamp(0.0, 1.0);
    let spin = p[5].clamp(0.0, 1.0);
    let damping = p[6].clamp(0.0, 1.0);
    let gravity = p[7].clamp(0.0, 1.0);

    let travel = (phase * bounce).fract();
    let arc = (PI * travel).sin().max(0.0).powf(0.65 + drop * 0.9);
    let floor = -0.62;
    let damp = 1.0 - damping * 0.55 * travel;
    let height = (0.65 + gravity * 0.35) * arc * damp;
    let impact = (-11.0 * travel).exp() + (-11.0 * (1.0 - travel)).exp();
    let y = floor + height * (1.0 - squash * 0.4 * impact);
    let side = (2.0 * PI * (phase * ratio + spin * seconds) + 0.6).sin();
    let mut x = side * (0.48 + 0.32 * drop) * (1.0 + squash * 0.4 * impact);
    x += elastic * 0.2 * (2.0 * PI * (phase * ratio * 3.0 + seconds * 0.5)).sin() * impact;
    (clip(x * 0.9, -1.0, 1.0), clip((y + 0.12) * 0.95, -1.0, 1.0))
}

/// Radar sweep, inspired by Sternmull's radar: a rotating beam, range rings and
/// a tunnel echo. Sweep sets the beam speed in Hz, Rings the radial ripple,
/// Tunnels the beams per phase, Beam the brightness of the blip, Trail an
/// echoed beam, Spread the radius, Pulse the breathing radius, Fade the ring
/// depth, Kick a sharp attack and Spin the phase-driven turn. Original geometry.
fn radar(p: [f32; PARAMS], phase: f32, seconds: f32) -> (f32, f32) {
    let sweep = p[0].clamp(0.1, 6.0);
    let rings = p[1].round().clamp(1.0, 8.0);
    let tunnels = p[2].round().clamp(1.0, 8.0);
    let beam = p[3].clamp(0.0, 1.0);
    let trail = p[4].clamp(0.0, 1.0);
    let spread = p[5].clamp(0.0, 1.0);
    let pulse = p[6].clamp(0.0, 1.0);
    let fade = p[7].clamp(0.0, 1.0);
    let kick = p[8].clamp(0.0, 1.0);
    let spin = p[9].clamp(-1.0, 1.0);

    let angle = 2.0 * PI * (sweep * seconds + spin * phase);
    let breath = 0.6 + 0.4 * (2.0 * PI * (phase * rings + pulse * seconds * 0.5)).sin();
    let radius = spread * (0.35 + 0.55 * breath);
    let mut x = radius * angle.cos();
    let mut y = radius * angle.sin();
    // A short beam blip at every tunnel crossing.
    let cross = (phase * tunnels).fract();
    let blip = vertex_blip(cross, 8.0 + beam * 22.0) * beam;
    x += blip * 0.45 * angle.cos();
    y += blip * 0.45 * angle.sin();
    // The trail is an echo of the radius a little behind the beam.
    let behind = angle - 0.4 - trail * 1.3;
    x += radius * trail * 0.45 * behind.cos();
    y += radius * trail * 0.45 * behind.sin();
    // Range rings ripple along the radius and fade with distance.
    let ring = (2.0 * PI * (phase * rings + seconds * sweep * 0.7)).sin() * fade * 0.22;
    x += ring * angle.cos();
    y += ring * angle.sin();
    // Kick: a short radial push along the beam at the start of each tunnel crossing.
    let push = (-14.0 * cross).exp() * kick * 0.35;
    x += push * angle.cos();
    y += push * angle.sin();
    (clip(x * 0.95, -1.0, 1.0), clip(y * 0.95, -1.0, 1.0))
}

fn vertex_blip(u: f32, sharpness: f32) -> f32 {
    (-sharpness * u).exp()
}

/// Fractal spiral, inspired by Sternmull's fractal spiral 1.8: a recursive
/// stack of turning arms. Depth is the number of levels, Twist turns each arm,
/// Scale shrinks each level, Rotate turns each level against the last, Branches
/// fans each level into several weighted arms, Drift lets the levels wander on
/// the clock, Echo layers a rotated copy, Warp ripples the angle and Spin turns
/// the whole figure. Original geometry, not a copy of the device.
fn fractal(p: [f32; PARAMS], phase: f32, seconds: f32) -> (f32, f32) {
    let depth = p[0].round().clamp(1.0, 5.0) as u32;
    let twist = p[1].clamp(0.25, 8.0);
    let scale = p[2].clamp(0.2, 0.9);
    let rotate = p[3].clamp(0.0, 1.0);
    let branches = p[4].round().clamp(1.0, 4.0) as u32;
    let drift = p[5].clamp(0.0, 1.0);
    let echo = p[6].clamp(0.0, 1.0);
    let warp = p[7].clamp(0.0, 1.0);
    let spin = p[8].clamp(-1.0, 1.0);

    let mut x = 0.0f32;
    let mut y = 0.0f32;
    let mut radius = 0.8f32;
    let mut norm = 0.0f32;
    for level in 0..depth {
        let lf = level as f32;
        for branch in 0..branches {
            let bf = branch as f32;
            // Branches are weighted unevenly so two arms never cancel exactly.
            let weight = 1.0 - 0.35 * bf / branches as f32;
            let angle = 2.0 * PI
                * (phase * twist * (1.0 + lf * 0.35)
                    + rotate * lf * 0.5
                    + spin * seconds
                    + drift * 0.11 * seconds
                    + bf * 0.37)
                + lf * 0.6;
            let ripple = warp * 0.28 * (2.0 * PI * (phase * (2.0 + lf) + seconds * 0.4)).sin();
            let r = radius * weight;
            x += r * (angle + ripple).cos();
            y += r * (angle + ripple).sin();
            norm += r;
        }
        radius *= scale;
    }
    let inv = 0.85 / norm.max(0.25);
    x *= inv;
    y *= inv;
    let turn = 0.5 + 0.7 * warp;
    let ox = x;
    let oy = y;
    x += echo * 0.35 * (ox * turn.cos() - oy * turn.sin());
    y += echo * 0.35 * (ox * turn.sin() + oy * turn.cos());
    (clip(x, -1.0, 1.0), clip(y, -1.0, 1.0))
}

/// Six short stroke figures for the glyph writer: a zigzag, a box, a wave, a
/// loop, a cross and a rune. Each is a list of pen points in a 0..1 square.
const GLYPHS: [&[(f32, f32)]; 6] = [
    &[(0.0, 0.0), (0.2, 1.0), (0.5, 0.2), (0.8, 1.0), (1.0, 0.0)],
    &[(1.0, 0.1), (0.1, 0.1), (0.1, 0.9), (1.0, 0.9)],
    &[(0.0, 0.5), (0.25, 1.0), (0.5, 0.5), (0.75, 0.0), (1.0, 0.5)],
    &[(0.5, 0.1), (0.9, 0.5), (0.5, 0.9), (0.1, 0.5), (0.5, 0.1)],
    &[(0.0, 0.0), (1.0, 1.0), (0.5, 0.5), (1.0, 0.0), (0.0, 1.0)],
    &[(0.2, 0.0), (0.2, 1.0), (0.8, 0.6), (0.2, 0.3), (1.0, 0.0)],
];

/// Glyph writer, inspired by Sternmull's text device: a pen walks short abstract
/// strokes across the figure. Glyph selects one of six strokes, Repeat how many
/// copies fit in the cycle, Space spreads them, Slant shears the pen, Size
/// scales it, Jitter offsets each copy a little, Weight wobbles the stroke and
/// Echo layers a faint copy. It writes shapes, not readable text, so it stays a
/// sound figure rather than a font. Original geometry.
fn glyph(p: [f32; PARAMS], phase: f32, seconds: f32) -> (f32, f32) {
    let choice = p[0].round().clamp(0.0, 5.0) as usize;
    let size = p[1].clamp(0.2, 1.0);
    let slant = p[2].clamp(-1.0, 1.0);
    let space = p[3].clamp(0.1, 1.0);
    let repeat = p[4].round().clamp(1.0, 6.0);
    let jitter = p[5].clamp(0.0, 1.0);
    let weight = p[6].clamp(0.0, 1.0);
    let echo = p[7].clamp(0.0, 1.0);

    let scaled = phase * repeat;
    let copy = scaled.floor() as u32;
    let u = scaled.fract();
    let stroke = GLYPHS[choice % GLYPHS.len()];
    let segments = (stroke.len() - 1).max(1);
    let along = u * segments as f32;
    let seg = (along.floor() as usize).min(segments - 1);
    let seg_u = along - seg as f32;
    let a = stroke[seg];
    let b = stroke[seg + 1];
    let gx = a.0 + (b.0 - a.0) * seg_u;
    let gy = a.1 + (b.1 - a.1) * seg_u;

    let spread = 0.45 + 0.55 * space;
    let base_x = (copy as f32 / repeat.max(1.0) * 2.0 - 1.0) * 1.15 * spread;
    let jx = (hash01(copy * 17 + 1) - 0.5) * jitter * 0.25;
    let jy = (hash01(copy * 17 + 5) - 0.5) * jitter * 0.2;
    let x0 = base_x + (gx - 0.5) * size * 1.25 + slant * (gy - 0.5) * size * 0.55;
    let y0 = (gy - 0.5) * size * 1.1;
    let wobble = weight * 0.07 * (2.0 * PI * (phase * repeat * 3.0 + gx * 2.0 + seconds * 0.25)).sin();
    let mut x = x0 + jx + wobble;
    let mut y = y0 + jy + wobble * 0.4;
    let ex = x0 * 0.7 - y0 * 0.5 + 0.25;
    let ey = y0 * 0.7 + x0 * 0.5;
    x += echo * 0.45 * ex;
    y += echo * 0.45 * ey;
    (clip(x * 0.8, -1.0, 1.0), clip(y * 0.85, -1.0, 1.0))
}

/// Starfield, inspired by Sternmull's starfield simulation: a radial drift of
/// star streaks. Each star has a fixed angle and rate from a hash; Stars is the
/// count, Speed the drift rate, Spread the size, Depth the radial curve, Warp
/// the bending angle, Twinkle the brightness pulse, Spin the turn of the field
/// and Jitter the tiny shimmer. It is stable per phase and clock, not a random
/// stream. Original geometry.
fn starfield(p: [f32; PARAMS], phase: f32, seconds: f32) -> (f32, f32) {
    let stars = p[0].round().clamp(4.0, 64.0) as u32;
    let speed = p[1].clamp(0.1, 6.0);
    let spread = p[2].clamp(0.2, 1.0);
    let depth = p[3].clamp(0.0, 1.0);
    let warp = p[4].clamp(0.0, 1.0);
    let twinkle = p[5].clamp(0.0, 1.0);
    let spin = p[6].clamp(-1.0, 1.0);
    let jitter = p[7].clamp(0.0, 1.0);

    let count = stars;
    let mut x = 0.0f32;
    let mut y = 0.0f32;
    for i in 0..count {
        let h1 = hash01(i * 41 + 1);
        let h2 = hash01(i * 41 + 2);
        let h3 = hash01(i * 41 + 3);
        let h4 = hash01(i * 41 + 4);
        let rate = speed * (0.35 + 0.9 * h1);
        let z = (seconds * rate + h2).fract();
        let radius = spread * z.powf(1.0 + depth * 1.4);
        let angle = h3 * 2.0 * PI
            + 2.0 * PI * spin * seconds
            + warp * 0.9 * (2.0 * PI * (z * 2.0 + h4 * 3.0) + phase).sin();
        let glow = 1.0
            - twinkle * 0.65 * (0.5 + 0.5 * (2.0 * PI * (seconds * rate * (2.0 + h4 * 3.0) + h1)).sin());
        let jx = (hash01(i * 41 + 9 + (seconds * rate * 6.0) as u32) - 0.5) * jitter * 0.06;
        let jy = (hash01(i * 41 + 13 + (seconds * rate * 6.0) as u32) - 0.5) * jitter * 0.06;
        x += radius * angle.cos() * glow + jx;
        y += radius * angle.sin() * glow + jy;
    }
    let norm = 1.0 / (1.0 + count as f32 * 0.045);
    (clip(x * norm * 1.15, -1.0, 1.0), clip(y * norm * 1.15, -1.0, 1.0))
}

/// Harmonic bloom: an original eight-partial stereo bank inspired by the idea of
/// Sternmull's sincos 4001, not a port of its graph. Each partial has a level
/// from Odd/Even and Tilt, a small detune from Spread and Fine, a slow shimmer,
/// and a side offset between X and Y from Stereo and Focus. Phase sets the
/// starting angle of the partials and Bloom swells the upper ones. It makes a
/// harmonic lissajous figure rather than a literal copy of the device's bank.
fn harmonics(p: [f32; PARAMS], phase: f32, seconds: f32) -> (f32, f32) {
    let spread = p[0].clamp(0.0, 1.0);
    let fine = p[1].clamp(0.0, 1.0);
    let odd = p[2].clamp(0.0, 1.0);
    let even = p[3].clamp(0.0, 1.0);
    let tilt = p[4].clamp(0.0, 1.0);
    let phase0 = p[5].clamp(0.0, 1.0);
    let shimmer = p[6].clamp(0.0, 1.0);
    let stereo = p[7].clamp(0.0, 1.0);
    let focus = p[8].clamp(0.0, 1.0);
    let bloom = p[9].clamp(0.0, 1.0);

    let mut x = 0.0f32;
    let mut y = 0.0f32;
    let mut norm = 0.0f32;
    let tilt_base = 0.3 + 0.7 * tilt;
    for n in 1..=8u32 {
        let nf = n as f32;
        let parity = if n % 2 == 1 { odd } else { even };
        let level = parity * tilt_base.powi(n as i32 - 1) / nf.sqrt()
            * (0.4 + 0.6 * bloom * (nf / 8.0).sqrt());
        let detune = 1.0 + spread * 0.035 * (nf - 4.5) + (fine - 0.5) * 0.02 * nf;
        let shim = shimmer * 0.3 * (2.0 * PI * (seconds * (0.4 + nf * 0.23) + nf * 0.17)).sin();
        let angle = 2.0 * PI * (phase * nf * detune + phase0 * nf) + shim;
        let side = stereo * nf * 0.55;
        x += level * (angle + side * 0.5).cos();
        y += level * (angle + PI * (0.35 + 0.4 * focus) + side).sin();
        norm += level;
    }
    let inv = 0.9 / norm.max(0.2);
    (clip(x * inv, -1.0, 1.0), clip(y * inv, -1.0, 1.0))
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn the_default_figure_is_finite_and_stereo() {
        let model = VectorModel::default();
        let mut note = VectorNote::new(48_000.0, model);
        note.restart(220.0, model);
        let mut x_min = f32::INFINITY;
        let mut x_max = f32::NEG_INFINITY;
        let mut different = false;
        for i in 0..48_000 {
            let (x, y) = note.next_frame(0.0);
            assert!(x.is_finite() && y.is_finite(), "frame {i} was not a number");
            x_min = x_min.min(x);
            x_max = x_max.max(x);
            if (x - y).abs() > 1e-5 {
                different = true;
            }
        }
        assert!(x_max - x_min > 0.1, "the figure was flat");
        assert!(different, "the two channels were identical");
        assert!(x_min >= -1.0 && x_max <= 1.0, "the figure left its range");
    }

    #[test]
    fn the_pitch_sets_the_speed_and_restart_resets_the_phase() {
        let model = VectorModel::default();
        let mut slow = VectorNote::new(48_000.0, model);
        slow.restart(110.0, model);
        let mut fast = VectorNote::new(48_000.0, model);
        fast.restart(440.0, model);
        let (s0, _) = slow.next_frame(0.0);
        let (f0, _) = fast.next_frame(0.0);
        assert_eq!(s0, f0);
        for _ in 0..100 {
            slow.next_frame(0.0);
            fast.next_frame(0.0);
        }
        let (s1, _) = slow.next_frame(0.0);
        let (f1, _) = fast.next_frame(0.0);
        assert_ne!(s1, f1, "the pitch did not move the phase");
        slow.restart(440.0, model);
        let (again, _) = slow.next_frame(0.0);
        assert_eq!(again, f0);
    }

    #[test]
    fn an_out_of_range_model_is_clamped() {
        let m = VectorModel {
            shape: 99,
            params: [f32::NAN; PARAMS],
        }
        .clamped();
        assert_eq!(m.shape, SHAPE_KEPLER);
        assert_eq!(m.params[0], 3.0);
        assert_eq!(m.params[1], 7.0);
        assert_eq!(m.params[2], 0.15);
    }

    #[test]
    fn the_sincos_figure_is_finite_stereo_and_in_range() {
        let model = VectorModel {
            shape: SHAPE_SINCOS,
            params: VectorModel::default_params(SHAPE_SINCOS),
        };
        let mut note = VectorNote::new(48_000.0, model);
        note.restart(220.0, model);
        let mut x_min = f32::INFINITY;
        let mut x_max = f32::NEG_INFINITY;
        let mut y_min = f32::INFINITY;
        let mut y_max = f32::NEG_INFINITY;
        let mut different = false;
        for i in 0..48_000 {
            let (x, y) = note.next_frame(0.0);
            assert!(x.is_finite() && y.is_finite(), "frame {i} was not a number");
            assert!(x >= -1.0 && x <= 1.0, "x left its range at {i}: {x}");
            assert!(y >= -1.0 && y <= 1.0, "y left its range at {i}: {y}");
            x_min = x_min.min(x);
            x_max = x_max.max(x);
            y_min = y_min.min(y);
            y_max = y_max.max(y);
            if (x - y).abs() > 1e-5 {
                different = true;
            }
        }
        assert!(x_max - x_min > 0.4, "the figure was flat in x");
        assert!(y_max - y_min > 0.4, "the figure was flat in y");
        assert!(different, "the two channels were identical");
    }

    #[test]
    fn sincos_has_its_own_clamped_defaults() {
        let d = VectorModel::default_params(SHAPE_SINCOS);
        assert_eq!(&d[..SINCOS_DEFAULTS.len()], &SINCOS_DEFAULTS);
        let m = VectorModel {
            shape: SHAPE_SINCOS,
            params: [f32::NAN; PARAMS],
        }
        .clamped();
        assert_eq!(m.shape, SHAPE_SINCOS);
        assert_eq!(&m.params[..SINCOS_DEFAULTS.len()], &SINCOS_DEFAULTS);
        let wild = VectorModel {
            shape: SHAPE_SINCOS,
            params: [2.0; PARAMS],
        }
        .clamped();
        assert_eq!(&wild.params[..SINCOS_DEFAULTS.len()], &[1.0; 6]);
    }

    #[test]
    fn sincos_survives_its_extreme_controls() {
        let extremes = [
            [0.0, 0.0, 0.0, 0.0, 0.0, 0.0],
            [1.0, 1.0, 1.0, 1.0, 1.0, 1.0],
            [0.0, 1.0, 0.0, 0.0, 1.0, 0.0],
            [1.0, 0.0, 1.0, 1.0, 0.0, 1.0],
        ];
        for values in extremes {
            let mut params = VectorModel::default_params(SHAPE_SINCOS);
            params[..values.len()].copy_from_slice(&values);
            let model = VectorModel {
                shape: SHAPE_SINCOS,
                params,
            }
            .clamped();
            for k in 0..4096 {
                let (x, y) = sincos(model.params, k as f32 / 4096.0);
                assert!(
                    x.is_finite() && y.is_finite(),
                    "extreme {values:?} at {k}: {x}, {y}"
                );
                assert!(x.abs() <= 1.0 && y.abs() <= 1.0, "range at {k}: {x}, {y}");
            }
        }
    }

    #[test]
    fn matrix_offsets_move_the_figure_and_return_to_the_panel_value() {
        let model = VectorModel {
            shape: SHAPE_SINCOS,
            params: VectorModel::default_params(SHAPE_SINCOS),
        };
        let mut note = VectorNote::new(48_000.0, model);
        let before = note.model.params;
        note.apply_modulation([0.25, -0.25, 0.0, 0.0, 0.25, 0.0]);
        assert!((note.model.params[0] - (before[0] + 0.25)).abs() < 1e-6);
        assert!((note.model.params[1] - (before[1] - 0.25)).abs() < 1e-6);
        assert!((note.model.params[4] - (before[4] + 0.25)).abs() < 1e-6);
        note.apply_modulation([0.0; 6]);
        assert_eq!(note.model.params[..6], before[..6]);
    }

    #[test]
    fn each_new_figure_is_finite_stereo_and_in_range() {
        let shapes = [
            (SHAPE_LINE_HORIZON, LINE_DEFAULTS.as_slice()),
            (SHAPE_NYQUIST, NYQUIST_DEFAULTS.as_slice()),
            (SHAPE_BUTTERFLY, BUTTERFLY_DEFAULTS.as_slice()),
        ];
        for (shape, defaults) in shapes {
            let model = VectorModel {
                shape,
                params: VectorModel::default_params(shape),
            };
            assert_eq!(&model.params[..defaults.len()], defaults);
            let mut note = VectorNote::new(48_000.0, model);
            note.restart(220.0, model);
            let mut x_min = f32::INFINITY;
            let mut x_max = f32::NEG_INFINITY;
            let mut y_min = f32::INFINITY;
            let mut y_max = f32::NEG_INFINITY;
            let mut different = false;
            for i in 0..48_000 {
                let (x, y) = note.next_frame(0.0);
                assert!(
                    x.is_finite() && y.is_finite(),
                    "shape {shape} frame {i} was not a number"
                );
                assert!(x >= -1.0 && x <= 1.0, "shape {shape} x at {i}: {x}");
                assert!(y >= -1.0 && y <= 1.0, "shape {shape} y at {i}: {y}");
                x_min = x_min.min(x);
                x_max = x_max.max(x);
                y_min = y_min.min(y);
                y_max = y_max.max(y);
                if (x - y).abs() > 1e-5 {
                    different = true;
                }
            }
            assert!(x_max - x_min > 0.1, "shape {shape} was flat in x");
            assert!(y_max - y_min > 0.1, "shape {shape} was flat in y");
            assert!(different, "shape {shape} had identical channels");
        }
    }

    #[test]
    fn each_new_figure_survives_its_extreme_controls() {
        let shapes = [SHAPE_LINE_HORIZON, SHAPE_NYQUIST, SHAPE_BUTTERFLY];
        for shape in shapes {
            let defaults = VectorModel::default_params(shape);
            let mut extremes = vec![[0.0; PARAMS], [1.0; PARAMS], defaults];
            let mut alternating = defaults;
            for (i, value) in alternating.iter_mut().enumerate() {
                *value = if i % 2 == 0 { 0.0 } else { 1.0 };
            }
            extremes.push(alternating);
            for params in extremes {
                let model = VectorModel { shape, params }.clamped();
                for k in 0..8192 {
                    let phase = (k as f32 / 8192.0 * 7.0).fract();
                    let seconds = k as f32 / 8192.0;
                    let (x, y) = match shape {
                        SHAPE_LINE_HORIZON => line_horizon(model.params, phase, seconds),
                        SHAPE_NYQUIST => nyquist(model.params, phase),
                        SHAPE_BUTTERFLY => butterfly(model.params, phase, seconds),
                        _ => unreachable!(),
                    };
                    assert!(
                        x.is_finite() && y.is_finite(),
                        "shape {shape} extreme at {k}: {x}, {y}"
                    );
                    assert!(
                        x.abs() <= 1.0 && y.abs() <= 1.0,
                        "shape {shape} range at {k}: {x}, {y}"
                    );
                }
            }
        }
    }

    #[test]
    fn each_new_figure_has_its_own_defaults_and_clamps_nan() {
        let shapes = [
            (SHAPE_LINE_HORIZON, LINE_DEFAULTS.as_slice()),
            (SHAPE_NYQUIST, NYQUIST_DEFAULTS.as_slice()),
            (SHAPE_BUTTERFLY, BUTTERFLY_DEFAULTS.as_slice()),
        ];
        for (shape, defaults) in shapes {
            let m = VectorModel {
                shape,
                params: [f32::NAN; PARAMS],
            }
            .clamped();
            assert_eq!(m.shape, shape);
            assert_eq!(&m.params[..defaults.len()], defaults);
        }
    }

    #[test]
    fn the_new_figures_match_the_patcher_reference_samples() {
        // Fixed phases, independent values from the patcher equations. Generic
        // finite/range tests cannot catch a swapped control or a missing branch;
        // these can. The butterfly uses distinct weights so its three terms are
        // not accidentally equal and the mapping is actually exercised.
        let mut line_params = [0.0; PARAMS];
        line_params[..LINE_DEFAULTS.len()].copy_from_slice(&LINE_DEFAULTS);
        let line_expected = [
            (0.828_148, -0.815_637_8),
            (0.134_021_2, -0.693_993),
            (-0.400_280_7, 0.656_066_6),
            (-0.292_409_9, 0.693_993),
            (-0.032_455_2, -0.656_066_6),
        ];
        for (phase, (x, y)) in [0.0, 0.07, 0.31, 0.62, 0.89].into_iter().zip(line_expected) {
            let (gx, gy) = line_horizon(line_params, phase, 0.2);
            assert!(
                (gx - x).abs() < 1e-4 && (gy - y).abs() < 1e-4,
                "line at {phase}: got {gx}, {gy}; expected {x}, {y}"
            );
        }

        let mut nyquist_params = [0.0; PARAMS];
        nyquist_params[..NYQUIST_DEFAULTS.len()].copy_from_slice(&NYQUIST_DEFAULTS);
        let nyquist_expected = [
            (-0.85, 0.0),
            (0.288_248, -0.652_213),
            (0.765, -0.132_969_3),
            (0.68, 0.262_664_4),
            (-0.073_421_6, -0.718_528_4),
        ];
        for (phase, (x, y)) in [0.0, 0.07, 0.31, 0.62, 0.89]
            .into_iter()
            .zip(nyquist_expected)
        {
            let (gx, gy) = nyquist(nyquist_params, phase);
            assert!(
                (gx - x).abs() < 1e-4 && (gy - y).abs() < 1e-4,
                "nyquist at {phase}: got {gx}, {gy}; expected {x}, {y}"
            );
        }

        let mut butterfly_params = [0.0; PARAMS];
        butterfly_params[..5].copy_from_slice(&[0.9, 0.2, 0.7, 0.5, 0.03]);
        let butterfly_expected = [
            (0.0, -0.44),
            (-0.274_613_63, 0.193_743_03),
            (0.603_265_56, -0.017_009_495),
            (-0.000_978_916_6, -0.017_345_524),
            (-0.128_746_55, 0.023_729_9),
        ];
        for (phase, (x, y)) in [0.0, 0.07, 0.31, 0.62, 0.89]
            .into_iter()
            .zip(butterfly_expected)
        {
            let (gx, gy) = butterfly(butterfly_params, phase, 0.4);
            assert!(
                (gx - x).abs() < 1e-4 && (gy - y).abs() < 1e-4,
                "butterfly at {phase}: got {gx}, {gy}; expected {x}, {y}"
            );
        }
    }

    #[test]
    fn butterfly_gate_freezes_and_resumes_the_phase() {
        let mut p = VectorModel::default_params(SHAPE_BUTTERFLY);
        p[5] = 0.0;
        assert_eq!(butterfly_gate(p, 0.5), 1.0, "Whiny zero must be open");
        p[5] = 1.0;
        assert!((butterfly_gate(p, 0.0) - 1.0).abs() < 1e-6);
        assert!((butterfly_gate(p, 0.125) - 0.840_896_4).abs() < 1e-5);
        assert_eq!(
            butterfly_gate(p, 0.5),
            0.0,
            "the gate must close at its trough"
        );
    }

    #[test]
    fn butterfly_gate_uses_pitch_as_its_gate_amount() {
        let mut p = VectorModel::default_params(SHAPE_BUTTERFLY);
        p[5] = 1.0;
        p[6] = 3.0;
        assert!((butterfly_gate(p, 0.0) - 0.5).abs() < 1e-6);
        p[6] = 0.0;
        assert_eq!(butterfly_gate(p, 0.0), 0.0, "Pitch zero freezes the phase");
        p[6] = -3.0;
        assert_eq!(butterfly_gate(p, 0.0), 0.0, "negative Pitch freezes too");
        p[6] = 12.0;
        assert!((butterfly_gate(p, 0.0) - 1.0).abs() < 1e-6);
    }

    #[test]
    fn a_non_default_whiny_pitch_keeps_both_butterfly_channels_alive() {
        let mut model = VectorModel {
            shape: SHAPE_BUTTERFLY,
            params: VectorModel::default_params(SHAPE_BUTTERFLY),
        };
        model.params[5] = 1.0;
        model.params[6] = 3.0;
        let mut note = VectorNote::new(48_000.0, model);
        note.restart(220.0, model);
        let (mut x_min, mut x_max) = (f32::INFINITY, f32::NEG_INFINITY);
        let (mut y_min, mut y_max) = (f32::INFINITY, f32::NEG_INFINITY);
        let mut different = false;
        for i in 0..48_000 {
            let (x, y) = note.next_frame(0.0);
            assert!(x.is_finite() && y.is_finite(), "frame {i} was not a number");
            assert!(x >= -1.0 && x <= 1.0, "x at {i}: {x}");
            assert!(y >= -1.0 && y <= 1.0, "y at {i}: {y}");
            x_min = x_min.min(x);
            x_max = x_max.max(x);
            y_min = y_min.min(y);
            y_max = y_max.max(y);
            different |= (x - y).abs() > 1e-5;
        }
        assert!(x_max - x_min > 0.1, "X went flat");
        assert!(y_max - y_min > 0.1, "Y went flat");
        assert!(different, "the channels became identical");
    }

    #[test]
    fn line_horizon_shape_and_drive_move_the_figure() {
        let mut p = VectorModel::default_params(SHAPE_LINE_HORIZON);
        p[6] = 0.0;
        let clipped = line_horizon(p, 0.46, 0.0);
        p[6] = 1.0;
        let open = line_horizon(p, 0.46, 0.0);
        assert!(
            (clipped.0 - open.0).abs() + (clipped.1 - open.1).abs() > 0.01,
            "Shape did not move the sunrise: {clipped:?} vs {open:?}"
        );

        p[6] = 0.88;
        let rest = line_horizon(p, 0.1, 0.0);
        let driven = line_horizon(p, 0.1, 0.25);
        assert!(
            (rest.0 - driven.0).abs() + (rest.1 - driven.1).abs() > 0.01,
            "Drive did not move the stair: {rest:?} vs {driven:?}"
        );
    }

    #[test]
    fn drive_step_is_one_cycle_per_quarter_note() {
        // 120 BPM is two cycles a second, so 24,000 frames at 48 kHz are one
        // full ramp; 60 BPM takes twice as long.
        assert!((drive_step(120.0, 48_000.0) * 24_000.0 - 1.0).abs() < 1e-5);
        assert!((drive_step(60.0, 48_000.0) * 48_000.0 - 1.0).abs() < 1e-5);
    }

    #[test]
    fn matrix_offsets_move_each_new_figure() {
        for shape in [SHAPE_LINE_HORIZON, SHAPE_NYQUIST, SHAPE_BUTTERFLY] {
            let model = VectorModel {
                shape,
                params: VectorModel::default_params(shape),
            };
            let mut note = VectorNote::new(48_000.0, model);
            let before = note.model.params;
            note.apply_modulation([0.2, -0.2, 0.0, 0.0, 0.0, 0.0]);
            assert_ne!(
                note.model.params[0], before[0],
                "shape {shape} did not move"
            );
            assert_ne!(
                note.model.params[1], before[1],
                "shape {shape} did not move"
            );
            note.apply_modulation([0.0; 6]);
            assert_eq!(note.model.params[..6], before[..6]);
        }
    }
}

#[cfg(test)]
mod reinterpretation_tests {
    use super::*;

    fn frame(shape: u8, p: [f32; PARAMS], phase: f32, seconds: f32) -> (f32, f32) {
        match shape {
            SHAPE_MUSHROOMS => mushrooms(p, phase, seconds),
            SHAPE_BLUBB => blubb(p, phase, seconds),
            SHAPE_TROP => trop(p, phase, seconds),
            SHAPE_WIRDO => wirdo(p, phase, seconds),
            SHAPE_BOING => boing(p, phase, seconds),
            SHAPE_RADAR => radar(p, phase, seconds),
            SHAPE_FRACTAL => fractal(p, phase, seconds),
            SHAPE_GLYPH => glyph(p, phase, seconds),
            SHAPE_STARFIELD => starfield(p, phase, seconds),
            SHAPE_HARMONICS => harmonics(p, phase, seconds),
            _ => unreachable!(),
        }
    }

    const NEW_SHAPES: [u8; 10] = [
        SHAPE_MUSHROOMS,
        SHAPE_BLUBB,
        SHAPE_TROP,
        SHAPE_WIRDO,
        SHAPE_BOING,
        SHAPE_RADAR,
        SHAPE_FRACTAL,
        SHAPE_GLYPH,
        SHAPE_STARFIELD,
        SHAPE_HARMONICS,
    ];

    #[test]
    fn every_reinterpretation_is_finite_stereo_and_in_range() {
        for shape in NEW_SHAPES {
            let model = VectorModel {
                shape,
                params: VectorModel::default_params(shape),
            };
            let mut note = VectorNote::new(48_000.0, model);
            note.restart(220.0, model);
            let (mut x_min, mut x_max) = (f32::INFINITY, f32::NEG_INFINITY);
            let (mut y_min, mut y_max) = (f32::INFINITY, f32::NEG_INFINITY);
            let mut different = false;
            for i in 0..24_000 {
                let (x, y) = note.next_frame(0.0);
                assert!(x.is_finite() && y.is_finite(), "shape {shape} frame {i}: {x}, {y}");
                assert!(x >= -1.0 && x <= 1.0, "shape {shape} x at {i}: {x}");
                assert!(y >= -1.0 && y <= 1.0, "shape {shape} y at {i}: {y}");
                x_min = x_min.min(x);
                x_max = x_max.max(x);
                y_min = y_min.min(y);
                y_max = y_max.max(y);
                different |= (x - y).abs() > 1e-4;
            }
            assert!(x_max - x_min > 0.1, "shape {shape} was flat in x");
            assert!(y_max - y_min > 0.1, "shape {shape} was flat in y");
            assert!(different, "shape {shape} had identical channels");
        }
    }

    #[test]
    fn every_reinterpretation_survives_its_extremes() {
        for shape in NEW_SHAPES {
            let defaults = VectorModel::default_params(shape);
            let mut alternating = defaults;
            for (i, value) in alternating.iter_mut().enumerate() {
                *value = if i % 2 == 0 { 0.0 } else { 1.0 };
            }
            for params in [[0.0; PARAMS], [1.0; PARAMS], defaults, alternating] {
                let model = VectorModel { shape, params }.clamped();
                for k in 0..2048 {
                    let phase = (k as f32 / 2048.0 * 5.0).fract();
                    let seconds = k as f32 / 2048.0;
                    let (x, y) = frame(shape, model.params, phase, seconds);
                    assert!(x.is_finite() && y.is_finite(), "shape {shape} extreme at {k}: {x}, {y}");
                    assert!(x.abs() <= 1.0 && y.abs() <= 1.0, "shape {shape} range at {k}: {x}, {y}");
                }
            }
        }
    }

    #[test]
    fn every_reinterpretation_clamps_nan_to_its_defaults() {
        for shape in NEW_SHAPES {
            let m = VectorModel {
                shape,
                params: [f32::NAN; PARAMS],
            }
            .clamped();
            assert_eq!(m.shape, shape);
            assert_eq!(m.params, VectorModel::default_params(shape));
        }
    }

    #[test]
    fn a_shape_route_moves_a_reinterpretation_and_returns() {
        for shape in NEW_SHAPES {
            let model = VectorModel {
                shape,
                params: VectorModel::default_params(shape),
            };
            let mut note = VectorNote::new(48_000.0, model);
            let before = note.model.params;
            note.apply_modulation([0.2, -0.2, 0.0, 0.0, 0.0, 0.0]);
            assert_ne!(note.model.params[0], before[0], "shape {shape} did not move");
            note.apply_modulation([0.0; 6]);
            assert_eq!(note.model.params[..6], before[..6]);
        }
    }

    #[test]
    fn every_control_of_every_reinterpretation_changes_the_figure() {
        let phases = [0.07f32, 0.31, 0.62];
        let clocks = [0.13f32, 0.42];
        for shape in NEW_SHAPES {
            let defaults = VectorModel::default_params(shape);
            let count = shape_ranges(shape).len();
            for i in 0..count {
                let (lo, hi) = shape_ranges(shape)[i];
                let mut moved = false;
                for target in [lo, hi] {
                    let mut p = defaults;
                    p[i] = target;
                    for &phase in &phases {
                        for &clock in &clocks {
                            let a = frame(shape, defaults, phase, clock);
                            let b = frame(shape, p, phase, clock);
                            moved |= (a.0 - b.0).abs() + (a.1 - b.1).abs() > 1e-4;
                        }
                    }
                }
                assert!(
                    moved,
                    "shape {shape} control {i} did not change the figure"
                );
            }
        }
    }

    #[test]
    fn starfield_counts_every_star_up_to_sixty_four() {
        let mut low = VectorModel::default_params(SHAPE_STARFIELD);
        let mut high = low;
        low[0] = 40.0;
        high[0] = 64.0;
        let (lx, ly) = starfield(low, 0.31, 0.42);
        let (hx, hy) = starfield(high, 0.31, 0.42);
        assert!(
            (lx - hx).abs() + (ly - hy).abs() > 1e-4,
            "Stars above 32 did not change the figure"
        );
    }

    #[test]
    fn radar_kick_pushes_along_the_beam_in_both_channels() {
        let mut off = VectorModel::default_params(SHAPE_RADAR);
        let mut on = off;
        off[8] = 0.0;
        on[8] = 1.0;
        let (ox, oy) = radar(off, 0.05, 0.1);
        let (nx, ny) = radar(on, 0.05, 0.1);
        assert!(ox.is_finite() && oy.is_finite() && nx.is_finite() && ny.is_finite());
        assert!(
            (ox - nx).abs() > 1e-4,
            "Radar Kick did not move the horizontal channel"
        );
        assert!(
            (oy - ny).abs() > 1e-4,
            "Radar Kick did not move the vertical channel"
        );
    }
}
