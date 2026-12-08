//! Native Sternmull vector instruments.
//!
//! The Sternmull devices are stereo vector oscillators: a phase clock walks a
//! figure and the two outputs become the left and right channels, so an XY scope
//! draws the shape. This module holds the oscillator and the shape functions;
//! `synth.rs` gives one instance to each note and the engine's normal insert,
//! envelope, mixing and scope paths do the rest.
//!
//! Five ports so far. The first is the Kepler-Bouwkamp polygon construction:
//! first polygon, polygon count, circle blend, zoom, rotation and triangle skew.
//! The second is the sincos demo: a circle, its pointer and right-triangle
//! legs, then the sine and cosine sweeps, driven by point, catheti, hypotenuse,
//! rotation, zoom and phase. The third is line horizon: a quantised stair and
//! its horizontal echo, followed by a clipped sunrise arc. The fourth is
//! Nyquist-Shannon: a sample-and-hold staircase and its analytic alias. The
//! fifth is butterfly: three cosine lobes, the largest rotated by a slow
//! flutter. The code below is an independent Rust implementation of that
//! geometry, not a copy of the Max patcher. The source devices and their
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
/// Parameter slots reserved for the vector model. Each shape uses a prefix and
/// ignores the rest, so a project can carry an unported shape without failing.
pub const PARAMS: usize = 12;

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

/// The legal range of each shape's controls, in the same order as its defaults.
/// A shape may leave the seventh slot unused; line horizon's seventh is its
/// Shape edge. `clamped` and `modulated` both read this table, so a range can
/// only change in one place; the build-time check compares it with the Voice
/// card's sliders.
const SHAPE_RANGES: [[(f32, f32); 7]; 5] = [
    // Kepler-Bouwkamp: start, count, circle blend, zoom, rotation, skew.
    [
        (3.0, 12.0),
        (1.0, 12.0),
        (0.0, 0.95),
        (0.02, 0.98),
        (-1.0, 1.0),
        (0.0, 1.0),
        (0.0, 1.0),
    ],
    // Sincos: every control is normalised.
    [
        (0.0, 1.0),
        (0.0, 1.0),
        (0.0, 1.0),
        (0.0, 1.0),
        (0.0, 1.0),
        (0.0, 1.0),
        (0.0, 1.0),
    ],
    // Line horizon: density, triangle skew, bow, split, squeeze, sunrise, shape.
    [
        (1.0, 12.0),
        (0.02, 0.98),
        (0.0, 1.0),
        (0.0, 1.0),
        (0.0, 1.0),
        (0.0, 1.0),
        (0.0, 1.0),
    ],
    // Nyquist-Shannon: frequency, pitch, sampling rate, dots, phase, artifact.
    [
        (0.0, 100.0),
        (0.0, 100.0),
        (1.0, 100.0),
        (0.0, 1.0),
        (0.0, 1.0),
        (0.0, 1.0),
        (0.0, 1.0),
    ],
    // Butterfly: round, fly, flower, speed, flutter, whiny, pitch.
    [
        (0.0, 1.0),
        (0.0, 1.0),
        (0.0, 1.0),
        (0.0, 10.0),
        (0.0, 1.0),
        (0.0, 10.0),
        (-BUTTERFLY_PITCH_FULL, BUTTERFLY_PITCH_FULL),
    ],
];

fn shape_ranges(shape: u8) -> [(f32, f32); 7] {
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
            _ => p = Self::default().params,
        }
        p
    }

    /// Keep a model from the UI or a project inside the values the renderer can
    /// actually use. A non-number falls back to the default for its slot rather
    /// than propagating a NaN into the audio thread.
    pub fn clamped(self) -> Self {
        let shape = match self.shape {
            SHAPE_KEPLER | SHAPE_SINCOS | SHAPE_LINE_HORIZON | SHAPE_NYQUIST | SHAPE_BUTTERFLY => {
                self.shape
            }
            _ => SHAPE_KEPLER,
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
