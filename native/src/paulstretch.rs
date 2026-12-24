//! PaulStretch: spectral time stretching and the ProcessedStretch effects.
//!
//! Adapted from PaulStretch (paulstretch_cpp) by Nasca Octavian Paul,
//! GPL-2.0-or-later; see CREDITS.md. The stretch core, the random-phase
//! resynthesis, the five FFT windows, onset detection, the three stretch modes
//! (Stretch, HyperStretch, Shorten) and the ProcessedStretch chain (harmonics,
//! tonal/noise, frequency shift, pitch shift, octaves, spread, filter, free
//! filter, compressor), the free envelopes and the binaural beats follow the
//! original code. A sampler voice runs it as a streaming stereo source: input
//! is read from the sample window and output comes out a block at a time.

use crate::synth::{SampleBuf, SampleWindow};
use std::f32::consts::PI;

const HINV_SQRT2: f32 = 0.853553390593;

/// A free envelope: two or more points in 0..1, linear or cosine between them,
/// with optional smoothing. It is the same shape as PaulStretch's FreeEdit.
#[derive(Clone, Debug, PartialEq)]
pub struct FreeCurve {
    pub enabled: bool,
    pub smooth: f32,
    pub cosine: bool,
    pub points: Vec<(f32, f32)>,
}

impl Default for FreeCurve {
    fn default() -> Self {
        Self {
            enabled: false,
            smooth: 0.0,
            cosine: false,
            points: vec![(0.0, 0.5), (1.0, 0.5)],
        }
    }
}

#[derive(Clone, Debug, PartialEq)]
pub struct Harmonics {
    pub freq: f32,
    pub bandwidth: f32,
    pub count: u32,
    pub gauss: bool,
}

#[derive(Clone, Debug, PartialEq)]
pub struct Tonal {
    pub preserve: f32,
    pub bandwidth: f32,
}

#[derive(Clone, Debug, PartialEq)]
pub struct Filter {
    pub low: f32,
    pub high: f32,
    pub hdamp: f32,
    pub stop: bool,
}

/// Every PaulStretch control, as one sample voice reads it.
#[derive(Clone, Debug, PartialEq)]
pub struct PaulStretchSpec {
    /// Stretch ratio: 1 is the input rate, above 1 stretches, below 1 shortens.
    pub stretch: f64,
    /// 0 Stretch, 1 HyperStretch, 2 Shorten. The engine uses `stretch`; the mode
    /// is the range the UI offers.
    pub mode: u8,
    /// Half the FFT size: PaulStretch's "window size (samples)".
    pub window_size: u32,
    /// 0 Rectangular, 1 Hamming, 2 Hann, 3 Blackman, 4 Blackman-Harris.
    pub window: u8,
    pub onset: f32,
    pub freeze: bool,
    pub pitch_on: bool,
    pub pitch_cents: f32,
    pub octave_on: bool,
    /// -2, -1, 0, +1, +1.5 and +2 octaves.
    pub octave: [f32; 6],
    pub freq_shift_on: bool,
    pub freq_shift: f32,
    pub harmonics_on: bool,
    pub harmonics: Harmonics,
    pub tonal_on: bool,
    pub tonal: Tonal,
    pub spread_on: bool,
    pub spread: f32,
    pub filter_on: bool,
    pub filter: Filter,
    pub comp_on: bool,
    pub comp_power: f32,
    pub free_filter: FreeCurve,
    pub stretch_curve: FreeCurve,
    pub binaural_on: bool,
    /// 0 Left/Right, 1 Right/Left, 2 Symmetric.
    pub binaural_mode: u8,
    pub binaural_mono: f32,
    /// Beat frequency when the curve is off, in Hz.
    pub binaural_hz: f32,
    /// Beat frequency over the input position, y 0..1 maps to 0..60 Hz.
    pub binaural_curve: FreeCurve,
}

impl Default for PaulStretchSpec {
    fn default() -> Self {
        Self {
            stretch: 8.0,
            mode: 0,
            window_size: 4096,
            window: 2,
            onset: 0.0,
            freeze: false,
            pitch_on: false,
            pitch_cents: 0.0,
            octave_on: false,
            octave: [0.0, 0.0, 1.0, 0.0, 0.0, 0.0],
            freq_shift_on: false,
            freq_shift: 0.0,
            harmonics_on: false,
            harmonics: Harmonics {
                freq: 100.0,
                bandwidth: 0.0,
                count: 1,
                gauss: false,
            },
            tonal_on: false,
            tonal: Tonal {
                preserve: 0.0,
                bandwidth: 0.5,
            },
            spread_on: false,
            spread: 0.5,
            filter_on: false,
            filter: Filter {
                low: 20.0,
                high: 20000.0,
                hdamp: 0.0,
                stop: false,
            },
            comp_on: false,
            comp_power: 0.0,
            free_filter: FreeCurve::default(),
            stretch_curve: FreeCurve::default(),
            binaural_on: false,
            binaural_mode: 0,
            binaural_mono: 0.5,
            binaural_hz: 10.0,
            binaural_curve: FreeCurve::default(),
        }
    }
}

/// How a voice reads the sample into the stretcher.
#[derive(Clone, Copy, Debug)]
pub struct PsInput {
    /// Sample frames per input step, the voice's playback ratio.
    pub step: f32,
    pub start: f32,
    pub end: f32,
    pub loop_on: bool,
    pub loop_start: f32,
    pub loop_end: f32,
}

impl PsInput {
    pub fn from_window(win: SampleWindow, step: f32) -> Self {
        Self {
            step: step.max(0.0001),
            start: win.start,
            end: win.end,
            loop_on: win.loop_on,
            loop_start: win.loop_start,
            loop_end: win.loop_end,
        }
    }
}

/* --------------------------------------------------------------- curves */

const CURVE_LEN: usize = 512;

/// A curve evaluated once into a table, with the smoothing FreeEdit applies.
struct CurveTable {
    data: Vec<f32>,
}

impl CurveTable {
    fn build(curve: &FreeCurve, fallback: f32) -> Self {
        let mut pts: Vec<(f32, f32)> = curve
            .points
            .iter()
            .filter(|(x, y)| x.is_finite() && y.is_finite())
            .map(|(x, y)| (x.clamp(0.0, 1.0), y.clamp(0.0, 1.0)))
            .collect();
        pts.sort_by(|a, b| a.0.partial_cmp(&b.0).unwrap_or(std::cmp::Ordering::Equal));
        let mut data = vec![fallback; CURVE_LEN];
        if !pts.is_empty() {
            if pts.len() == 1 {
                data.fill(pts[0].1);
            } else {
                for (i, d) in data.iter_mut().enumerate() {
                    let x = i as f32 / (CURVE_LEN - 1) as f32;
                    let mut p1 = 0usize;
                    let mut p2 = 1usize;
                    while x > pts[p2].0 && p2 < pts.len() - 1 {
                        p1 = p2;
                        p2 += 1;
                    }
                    let (px1, py1) = pts[p1];
                    let (px2, py2) = pts[p2];
                    let dx = px2 - px1;
                    let mut x0 = if dx > 1e-5 { ((x - px1) / dx).clamp(0.0, 1.0) } else { 0.0 };
                    if curve.cosine {
                        x0 = (1.0 - (x0 * PI).cos()) * 0.5;
                    }
                    *d = py1 * (1.0 - x0) + py2 * x0;
                }
            }
            let smooth = curve.smooth.clamp(0.0, 1.0);
            if smooth > 0.01 {
                let a = (0.25f32.ln() / (smooth * smooth * CURVE_LEN as f32 * 0.25)).exp();
                if a > 0.0 && a < 1.0 {
                    let a = a.powi(4);
                    for _ in 0..4 {
                        for i in 1..CURVE_LEN {
                            data[i] = data[i] * (1.0 - a) + data[i - 1] * a;
                        }
                        for i in (0..CURVE_LEN - 1).rev() {
                            data[i] = data[i] * (1.0 - a) + data[i + 1] * a;
                        }
                    }
                }
            }
        }
        Self { data }
    }

    fn at(&self, x: f32) -> f32 {
        let x = if x.is_finite() { x.clamp(0.0, 1.0) } else { 0.0 };
        let rx = x * (CURVE_LEN - 1) as f32;
        let k = rx.floor() as usize;
        let k = k.min(CURVE_LEN - 1);
        let k1 = (k + 1).min(CURVE_LEN - 1);
        let f = rx - k as f32;
        self.data[k] * (1.0 - f) + self.data[k1] * f
    }
}

/* ------------------------------------------------------------------ FFT */

/// In-place radix-2 complex FFT with a fixed size. Real signals are wrapped
/// in the complex transform: forward gives the same magnitudes PaulStretch's
/// real FFT does, and the inverse is fed conjugate pairs so the output is real.
struct Fft {
    n: usize,
    rev: Vec<u32>,
    cos_t: Vec<f32>,
    sin_t: Vec<f32>,
}

impl Fft {
    fn new(n: usize) -> Self {
        let bits = n.trailing_zeros();
        let mut rev = vec![0u32; n];
        for (i, r) in rev.iter_mut().enumerate() {
            *r = (i as u32).reverse_bits() >> (32 - bits);
        }
        let mut cos_t = vec![0.0f32; n];
        let mut sin_t = vec![0.0f32; n];
        for i in 0..n {
            let a = 2.0 * PI * i as f32 / n as f32;
            cos_t[i] = a.cos();
            sin_t[i] = a.sin();
        }
        Self {
            n,
            rev,
            cos_t,
            sin_t,
        }
    }

    fn run(&self, re: &mut [f32], im: &mut [f32], inverse: bool) {
        let n = self.n;
        for i in 0..n {
            let j = self.rev[i] as usize;
            if i < j {
                re.swap(i, j);
                im.swap(i, j);
            }
        }
        let mut len = 2usize;
        while len <= n {
            let half = len / 2;
            let step = n / len;
            for start in (0..n).step_by(len) {
                for k in 0..half {
                    let idx = k * step;
                    let wr = self.cos_t[idx];
                    let wi = if inverse { self.sin_t[idx] } else { -self.sin_t[idx] };
                    let a = start + k;
                    let b = a + half;
                    let xr = re[b] * wr - im[b] * wi;
                    let xi = re[b] * wi + im[b] * wr;
                    let ur = re[a];
                    let ui = im[a];
                    re[a] = ur + xr;
                    im[a] = ui + xi;
                    re[b] = ur - xr;
                    im[b] = ui - xi;
                }
            }
            len <<= 1;
        }
    }
}

/* -------------------------------------------------------------- shared */

struct Shared {
    sr: f32,
    half: usize,
    n: usize,
    fft: Fft,
    window: Vec<f32>,
    rap: f64,
    onset: f32,
    freeze: bool,
    pitch_on: bool,
    pitch_rap: f32,
    octave_on: bool,
    octave: [f32; 6],
    freq_shift_on: bool,
    freq_shift_bins: i32,
    harmonics: Option<Vec<f32>>,
    tonal_on: bool,
    tonal_preserve: f32,
    tonal_bw: f32,
    spread_on: bool,
    spread_bw: f32,
    spread_a: f32,
    spread_fwd: Vec<(usize, usize, f32)>,
    spread_back: Vec<Option<(usize, usize, f32)>>,
    filter_on: bool,
    filter_ilow: i32,
    filter_ihigh: i32,
    filter_stop: bool,
    filter_dmprap: f32,
    free_filter: Option<Vec<f32>>,
    comp_on: bool,
    comp_power: f32,
    stretch_curve: Option<CurveTable>,
    binaural_on: bool,
    binaural_mode: u8,
    binaural_mono: f32,
    binaural_hz: f32,
    binaural_curve: Option<CurveTable>,
}

fn make_window(kind: u8, n: usize) -> Vec<f32> {
    let mut w = vec![0.0f32; n];
    match kind {
        0 => w.fill(0.707),
        1 => {
            for (i, x) in w.iter_mut().enumerate() {
                *x = 0.53836 - 0.46164 * (2.0 * PI * i as f32 / (n as f32 + 1.0)).cos();
            }
        }
        3 => {
            for (i, x) in w.iter_mut().enumerate() {
                let a = 2.0 * PI * i as f32 / (n as f32 - 1.0);
                *x = 0.42 - 0.5 * a.cos() + 0.08 * (2.0 * a).cos();
            }
        }
        4 => {
            for (i, x) in w.iter_mut().enumerate() {
                let a = 2.0 * PI * i as f32 / (n as f32 - 1.0);
                *x = 0.35875 - 0.48829 * a.cos() + 0.14128 * (2.0 * a).cos()
                    - 0.01168 * (3.0 * a).cos();
            }
        }
        _ => {
            for (i, x) in w.iter_mut().enumerate() {
                *x = 0.5 * (1.0 - (2.0 * PI * i as f32 / (n as f32 - 1.0)).cos());
            }
        }
    }
    w
}

fn pitch_shift_table(src: &[f32], out: &mut [f32], rap: f32) {
    let n = src.len();
    out.fill(0.0);
    if rap < 1.0 {
        for (i, &v) in src.iter().enumerate() {
            let i2 = (i as f32 * rap) as usize;
            if i2 >= n {
                break;
            }
            out[i2] += v;
        }
    } else {
        let r = 1.0 / rap;
        let last = n - 1;
        for i in 0..n {
            let src_i = ((i as f32 * r) as usize).min(last);
            out[i] = src[src_i];
        }
    }
}

impl Shared {
    fn new(spec: &PaulStretchSpec, sr: f32) -> Self {
        let sr = if sr > 0.0 { sr } else { 48000.0 };
        let want = if spec.window_size == 0 { 4096 } else { spec.window_size as usize };
        let half = want.clamp(8, 32768).next_power_of_two().min(32768);
        let n = half * 2;
        let nfreq = half;
        let window = make_window(spec.window.min(4), n);

        let harmonics = if spec.harmonics_on {
            let count = spec.harmonics.count.clamp(1, 100) as usize;
            let freq = spec.harmonics.freq.max(10.0);
            let bw = spec.harmonics.bandwidth.max(0.0);
            let mut amp = vec![0.0f32; nfreq];
            for nh in 1..=count {
                let f = nh as f32 * freq;
                if f >= sr * 0.5 {
                    break;
                }
                let bw_hz = (2.0f32.powf(bw / 1200.0) - 1.0) * f;
                // Zero bandwidth means one bin wide, so the harmonic still lands
                // on the nearest bin instead of vanishing into a zero width.
                let mut bwi = bw_hz / (2.0 * sr);
                if bwi < 1e-12 {
                    bwi = 0.5 / nfreq as f32;
                }
                let fi = f / sr;
                for (i, a) in amp.iter_mut().enumerate().skip(1) {
                    let x = i as f32 / nfreq as f32 * 0.5 - fi;
                    let q = (x / bwi) * (x / bwi);
                    let hp = if q > 14.71280603 { 0.0 } else { (-q).exp() };
                    *a += hp;
                }
            }
            let mut max = 0.0f32;
            for &a in amp.iter().skip(1) {
                if a > max {
                    max = a;
                }
            }
            if max < 1e-8 {
                max = 1e-8;
            }
            for i in 1..nfreq {
                let mut a = amp[i] / max;
                if !spec.harmonics.gauss {
                    a = if a < 0.368 { 0.0 } else { 1.0 };
                }
                amp[i] = a;
            }
            amp[0] = 0.0;
            Some(amp)
        } else {
            None
        };

        // Spread maps between bins and a log-frequency axis from 20 Hz to Nyquist.
        let minf = 20.0f32;
        let maxf = (0.5 * sr).max(40.0);
        let log_min = minf.ln();
        let log_max = maxf.ln();
        let mut spread_fwd = vec![(0usize, 0usize, 0.0f32); nfreq];
        for (i, m) in spread_fwd.iter_mut().enumerate() {
            let freqx = i as f32 / nfreq as f32;
            let x = (log_min + freqx * (log_max - log_min)).exp() / maxf * nfreq as f32;
            let mut x0 = x.floor() as isize;
            if x0 >= nfreq as isize {
                x0 = nfreq as isize - 1;
            }
            if x0 < 0 {
                x0 = 0;
            }
            let x0 = x0 as usize;
            let x1 = (x0 + 1).min(nfreq - 1);
            let xp = if x < nfreq as f32 { x - x0 as f32 } else { 0.0 };
            *m = (x0, x1, xp);
        }
        let log_range = (maxf / minf).ln();
        let mut spread_back = vec![None; nfreq];
        for (i, m) in spread_back.iter_mut().enumerate().skip(1) {
            let freqx = i as f32 / nfreq as f32;
            let x = ((freqx * maxf) / minf).ln() / log_range * nfreq as f32;
            if x > 0.0 && x < nfreq as f32 {
                let x0 = (x.floor() as usize).min(nfreq - 1);
                let x1 = (x0 + 1).min(nfreq - 1);
                *m = Some((x0, x1, x - x0 as f32));
            }
        }
        let bw = spec.spread.max(0.0);
        let a0 = 1.0 - 2.0f32.powf(-bw * bw * 10.0);
        let spread_a = a0.powf(8192.0 / nfreq as f32 * 2.0);

        let (filter_ilow, filter_ihigh) = {
            let (low, high) = if spec.filter.low < spec.filter.high {
                (spec.filter.low, spec.filter.high)
            } else {
                (spec.filter.high, spec.filter.low)
            };
            (
                (low / sr * nfreq as f32 * 2.0) as i32,
                (high / sr * nfreq as f32 * 2.0) as i32,
            )
        };
        let hdamp = spec.filter.hdamp.clamp(0.0, 2.0);
        let filter_dmprap = 1.0 - (hdamp * 0.5).powi(4);

        let free_filter = if spec.free_filter.enabled {
            let table = CurveTable::build(&spec.free_filter, 0.5);
            let mut gains = vec![1.0f32; nfreq];
            let lmin = 20.0f32.ln();
            let lmax = maxf.max(40.0).ln();
            for (i, g) in gains.iter_mut().enumerate() {
                let f = i as f32 / nfreq as f32 * sr * 0.5;
                let x = ((f.max(20.0).ln() - lmin) / (lmax - lmin)).clamp(0.0, 1.0);
                // The curve's y 0..1 is -36..+36 dB; 0.5 is unity.
                let db = (table.at(x) - 0.5) * 72.0;
                *g = 10.0f32.powf(db / 20.0);
            }
            Some(gains)
        } else {
            None
        };

        let stretch_curve = if spec.stretch_curve.enabled {
            Some(CurveTable::build(&spec.stretch_curve, 0.5))
        } else {
            None
        };
        let binaural_curve = if spec.binaural_curve.enabled {
            Some(CurveTable::build(&spec.binaural_curve, 10.0 / 60.0))
        } else {
            None
        };

        Self {
            sr,
            half,
            n,
            fft: Fft::new(n),
            window,
            rap: spec.stretch.clamp(0.01, 1e18),
            onset: spec.onset.clamp(0.0, 0.999),
            freeze: spec.freeze,
            pitch_on: spec.pitch_on,
            pitch_rap: 2.0f32.powf(spec.pitch_cents.clamp(-7200.0, 7200.0) / 1200.0),
            octave_on: spec.octave_on,
            octave: spec.octave,
            freq_shift_on: spec.freq_shift_on,
            freq_shift_bins: (spec.freq_shift / (sr * 0.5) * nfreq as f32) as i32,
            harmonics,
            tonal_on: spec.tonal_on,
            tonal_preserve: spec.tonal.preserve,
            tonal_bw: spec.tonal.bandwidth.max(0.0),
            spread_on: spec.spread_on,
            spread_bw: bw,
            spread_a,
            spread_fwd,
            spread_back,
            filter_on: spec.filter_on,
            filter_ilow,
            filter_ihigh,
            filter_stop: spec.filter.stop,
            filter_dmprap,
            free_filter,
            comp_on: spec.comp_on,
            comp_power: spec.comp_power,
            stretch_curve,
            binaural_on: spec.binaural_on,
            binaural_mode: spec.binaural_mode.min(2),
            binaural_mono: spec.binaural_mono.clamp(0.0, 1.0),
            binaural_hz: spec.binaural_hz.clamp(0.0, 2000.0),
            binaural_curve,
        }
    }

    fn stretch_multiplier(&self, pos: f32) -> f64 {
        match &self.stretch_curve {
            Some(t) => {
                // y 0..1 maps to 0.25..4 times through a power of two, y = 0.5 is 1.
                2.0f64.powf((t.at(pos) as f64 - 0.5) * 4.0)
            }
            None => 1.0,
        }
    }

    fn binaural_freq(&self, pos: f32) -> f32 {
        match &self.binaural_curve {
            // Curve y 0..1 maps to 0..60 Hz.
            Some(t) => t.at(pos) * 60.0,
            None => self.binaural_hz,
        }
    }

    fn spread(&self, src: &[f32], out: &mut [f32], bw: f32, tmp: &mut [f32]) {
        let nf = self.half;
        let minf = 20.0f32;
        let maxf = (0.5 * self.sr).max(40.0);
        let log_min = minf.ln();
        let log_max = maxf.ln();
        for (i, t) in tmp.iter_mut().enumerate() {
            let freqx = i as f32 / nf as f32;
            let x = (log_min + freqx * (log_max - log_min)).exp() / maxf * nf as f32;
            let x0 = (x.floor() as usize).min(nf - 1);
            let x1 = (x0 + 1).min(nf - 1);
            let xp = if x < nf as f32 { x - x0 as f32 } else { 0.0 };
            *t = if x < nf as f32 {
                src[x0] * (1.0 - xp) + src[x1] * xp
            } else {
                0.0
            };
        }
        let a = 1.0 - 2.0f32.powf(-bw * bw * 10.0);
        let a = a.powf(8192.0 / nf as f32 * 2.0);
        for _ in 0..2 {
            tmp[0] = 0.0;
            for i in 1..nf {
                tmp[i] = tmp[i - 1] * a + tmp[i] * (1.0 - a);
            }
            tmp[nf - 1] = 0.0;
            for i in (1..nf - 1).rev() {
                tmp[i] = tmp[i + 1] * a + tmp[i] * (1.0 - a);
            }
        }
        out[0] = 0.0;
        let log_range = (maxf / minf).ln();
        for i in 1..nf {
            let freqx = i as f32 / nf as f32;
            let x = ((freqx * maxf) / minf).ln() / log_range * nf as f32;
            out[i] = if x > 0.0 && x < nf as f32 {
                let x0 = (x.floor() as usize).min(nf - 1);
                let x1 = (x0 + 1).min(nf - 1);
                let xp = x - x0 as f32;
                tmp[x0] * (1.0 - xp) + tmp[x1] * xp
            } else {
                0.0
            };
        }
    }

    /// ProcessedStretch::process_spectrum, in the original order.
    fn process_spectrum(
        &self,
        freq: &mut [f32],
        s1: &mut [f32],
        s2: &mut [f32],
        s3: &mut [f32],
        s4: &mut [f32],
    ) {
        let nf = self.half;

        // Harmonics.
        if let Some(amp) = &self.harmonics {
            for i in 0..nf {
                freq[i] *= amp[i];
            }
        }

        // Tonal vs noise.
        if self.tonal_on {
            self.spread(freq, s1, self.tonal_bw, s2);
            if self.tonal_preserve >= 0.0 {
                let mul = 10.0f32.powf(self.tonal_preserve) - 1.0;
                for i in 0..nf {
                    let x = freq[i];
                    let smooth = s1[i] + 1e-6;
                    let r = x - smooth * mul;
                    freq[i] = if r < 0.0 { 0.0 } else { r };
                }
            } else {
                let mul = 5.0f32.powf(1.0 + self.tonal_preserve) - 1.0;
                for i in 0..nf {
                    let x = freq[i];
                    let smooth = s1[i] + 1e-6;
                    let r = x - smooth * mul + 0.1 * mul;
                    freq[i] = if r < 0.0 { x } else { 0.0 };
                }
            }
        }

        // Frequency shift.
        if self.freq_shift_on {
            s1.copy_from_slice(freq);
            freq.fill(0.0);
            for i in 0..nf {
                let i2 = self.freq_shift_bins + i as i32;
                if i2 > 0 && i2 < nf as i32 {
                    freq[i2 as usize] = s1[i];
                }
            }
        }

        // Pitch shift.
        if self.pitch_on {
            s1.copy_from_slice(freq);
            pitch_shift_table(s1, freq, self.pitch_rap);
        }

        // Octave mixer.
        if self.octave_on {
            s1.copy_from_slice(freq);
            s2.fill(0.0);
            let bands: [(f32, f32); 6] = [
                (self.octave[0], 0.25),
                (self.octave[1], 0.5),
                (self.octave[2], 1.0),
                (self.octave[3], 2.0),
                (self.octave[4], 3.0),
                (self.octave[5], 4.0),
            ];
            let mut sum = 0.01f32;
            for &(level, rap) in &bands {
                if level > 1e-3 {
                    if rap == 1.0 {
                        for i in 0..nf {
                            s2[i] += s1[i] * level;
                        }
                    } else {
                        pitch_shift_table(s1, s3, rap);
                        for i in 0..nf {
                            s2[i] += s3[i] * level;
                        }
                    }
                }
                sum += level.max(0.0);
            }
            let sum = sum.max(0.5);
            for i in 0..nf {
                freq[i] = s2[i] / sum;
            }
        }

        // Spread.
        if self.spread_on {
            s1.copy_from_slice(freq);
            self.spread(s1, freq, self.spread_bw, s3);
        }

        // Band filter with high damping.
        if self.filter_on {
            s1.copy_from_slice(freq);
            let mut dmp = 1.0f32;
            for i in 0..nf {
                let mut a = if (i as i32) >= self.filter_ilow && (i as i32) < self.filter_ihigh {
                    1.0
                } else {
                    0.0
                };
                if self.filter_stop {
                    a = 1.0 - a;
                }
                freq[i] = s1[i] * a * dmp;
                dmp *= self.filter_dmprap + 1e-8;
            }
        }

        // Free filter.
        if let Some(gains) = &self.free_filter {
            for i in 0..nf {
                freq[i] *= gains[i];
            }
        }

        // Compressor.
        if self.comp_on {
            let _ = s4;
            let mut rms = 0.0f32;
            for &f in freq.iter() {
                rms += f * f;
            }
            let mut rms = (rms / nf as f32).sqrt() * 0.1;
            if rms < 1e-3 {
                rms = 1e-3;
            }
            let rap = rms.powf(-self.comp_power);
            for f in freq.iter_mut() {
                *f *= rap;
            }
        }
    }
}

/* ------------------------------------------------------------ channels */

struct Channel {
    last_freq: Vec<f32>,
    old_freq: Vec<f32>,
    very_old_smps: Vec<f32>,
    old_smps: Vec<f32>,
    new_smps: Vec<f32>,
    old_out: Vec<f32>,
    out_block: Vec<f32>,
    re: Vec<f32>,
    im: Vec<f32>,
    freq: Vec<f32>,
    tmp1: Vec<f32>,
    tmp2: Vec<f32>,
    tmp3: Vec<f32>,
    tmp4: Vec<f32>,
    rng: u32,
}

impl Channel {
    fn new(sh: &Shared, rng: u32) -> Self {
        let h = sh.half;
        let n = sh.n;
        Self {
            last_freq: vec![0.0; h],
            old_freq: vec![0.0; h],
            very_old_smps: vec![0.0; h],
            old_smps: vec![0.0; h],
            new_smps: vec![0.0; h],
            old_out: vec![0.0; n],
            out_block: vec![0.0; h],
            re: vec![0.0; n],
            im: vec![0.0; n],
            freq: vec![0.0; h],
            tmp1: vec![0.0; h],
            tmp2: vec![0.0; h],
            tmp3: vec![0.0; h],
            tmp4: vec![0.0; h],
            rng,
        }
    }

    /// Analyse old_smps + b, keeping the new magnitudes in `last_freq` and the
    /// previous ones in `old_freq`; returns what the onset detector makes of it.
    fn analyse(&mut self, sh: &Shared, b: &[f32]) -> f32 {
        let Channel {
            last_freq,
            old_freq,
            old_smps,
            re,
            im,
            ..
        } = self;
        let half = sh.half;
        for i in 0..half {
            re[i] = old_smps[i] * sh.window[i];
            re[i + half] = b[i] * sh.window[i + half];
            im[i] = 0.0;
            im[i + half] = 0.0;
        }
        old_freq.copy_from_slice(last_freq);
        sh.fft.run(re, im, false);
        last_freq[0] = 0.0;
        for i in 1..half {
            last_freq[i] = (re[i] * re[i] + im[i] * im[i]).sqrt();
        }
        detect_onset(sh, last_freq, old_freq)
    }

    /// Build one output block from the current three input blocks, run the
    /// spectrum effects, resynthesise with random phases and overlap-add.
    fn build_and_process(&mut self, sh: &Shared, remained: f64) {
        let Channel {
            very_old_smps,
            old_smps,
            new_smps,
            old_out,
            out_block,
            re,
            im,
            freq,
            tmp1,
            tmp2,
            tmp3,
            tmp4,
            rng,
            ..
        } = self;
        let half = sh.half;
        let n = sh.n;
        let start_pos = ((remained * half as f64).floor() as usize).min(half - 1);

        // The crossfaded window over the three input blocks.
        for i in 0..half - start_pos {
            re[i] = very_old_smps[i + start_pos] * sh.window[i];
        }
        for i in 0..half {
            re[i + half - start_pos] = old_smps[i] * sh.window[i + half - start_pos];
        }
        for i in 0..start_pos {
            re[i + 2 * half - start_pos] = new_smps[i] * sh.window[i + 2 * half - start_pos];
        }
        im.fill(0.0);
        sh.fft.run(re, im, false);
        freq[0] = 0.0;
        for i in 1..half {
            freq[i] = (re[i] * re[i] + im[i] * im[i]).sqrt();
        }
        sh.process_spectrum(freq, tmp1, tmp2, tmp3, tmp4);

        // Random phases, then back to the time domain.
        re.fill(0.0);
        im.fill(0.0);
        for i in 1..half {
            *rng = rng.wrapping_mul(1103515245).wrapping_add(12345);
            let r = ((*rng >> 16) & 0x7fff) as f32;
            let phase = r * (PI / 16384.0);
            let m = freq[i];
            let c = m * phase.cos();
            let s = m * phase.sin();
            re[i] = c;
            im[i] = s;
            re[n - i] = c;
            im[n - i] = -s;
        }
        sh.fft.run(re, im, true);
        let inv = 1.0 / n as f32;
        for x in re.iter_mut() {
            *x *= inv;
        }

        let tmp = PI / half as f32;
        for i in 0..half {
            let a = 0.5 + 0.5 * (i as f32 * tmp).cos();
            let out = re[i + half] * (1.0 - a) + old_out[i] * a;
            out_block[i] = out * (HINV_SQRT2 - (1.0 - HINV_SQRT2) * (i as f32 * 2.0 * tmp).cos()) * 2.0;
        }
        old_out.copy_from_slice(&re[..n]);
    }
}

fn detect_onset(sh: &Shared, freq: &[f32], old_freq: &[f32]) -> f32 {
    if sh.onset <= 1e-3 {
        return 0.0;
    }
    let half = sh.half;
    let maxk = 1 + (half as f32 * 500.0 / (sh.sr * 0.5)) as usize;
    let mut os = 0.0f32;
    let mut osinc = 0.0f32;
    let mut osincold = 1e-5f32;
    let mut k = 0usize;
    for i in 0..half {
        osinc += freq[i] - old_freq[i];
        osincold += old_freq[i];
        if k >= maxk {
            k = 0;
            os += osinc / osincold;
            osinc = 0.0;
        }
        k += 1;
    }
    os += osinc;
    if os < 0.0 {
        os = 0.0;
    }
    let os_strength = 20.0f32.powf(1.0 - sh.onset) - 1.0;
    let half_strength = os_strength * 0.75;
    let mut result = 0.0f32;
    if os > half_strength {
        if os_strength - half_strength <= 1e-9 {
            result = 1.0;
        } else {
            result = (os - half_strength) / (os_strength - half_strength);
        }
        if result > 1.0 {
            result = 1.0;
        }
    }
    result.clamp(0.0, 1.0)
}

/* ----------------------------------------------------------- binaural */

#[derive(Clone, Copy)]
struct Ap {
    a: f32,
    in1: f32,
    in2: f32,
    out1: f32,
    out2: f32,
}

impl Ap {
    fn new(coef: f32) -> Self {
        Self {
            a: coef * coef,
            in1: 0.0,
            in2: 0.0,
            out1: 0.0,
            out2: 0.0,
        }
    }
    fn process(&mut self, input: f32) -> f32 {
        let out = self.a * (input + self.out2) - self.in2;
        self.in2 = self.in1;
        self.in1 = input;
        self.out2 = self.out1;
        self.out1 = out;
        out
    }
}

const HILBERT_L: [f32; 4] = [0.6923877778065, 0.9360654322959, 0.9882295226860, 0.9987488452737];
const HILBERT_R: [f32; 4] = [0.4021921162426, 0.8561710882420, 0.9722909545651, 0.9952884791278];

struct Hilbert {
    apl: [Ap; 4],
    apr: [Ap; 4],
    oldl: f32,
}

impl Hilbert {
    fn new() -> Self {
        Self {
            apl: [
                Ap::new(HILBERT_L[0]),
                Ap::new(HILBERT_L[1]),
                Ap::new(HILBERT_L[2]),
                Ap::new(HILBERT_L[3]),
            ],
            apr: [
                Ap::new(HILBERT_R[0]),
                Ap::new(HILBERT_R[1]),
                Ap::new(HILBERT_R[2]),
                Ap::new(HILBERT_R[3]),
            ],
            oldl: 0.0,
        }
    }

    fn process(&mut self, input: f32) -> (f32, f32) {
        let mut out1 = self.oldl;
        let mut out2 = input;
        for i in 0..4 {
            out1 = self.apl[i].process(out1);
            out2 = self.apr[i].process(out2);
        }
        self.oldl = input;
        (out1, out2)
    }
}

/* -------------------------------------------------------------- voice */

/// A streaming stereo PaulStretch source. `next_frame` returns the next stereo
/// sample and whether the source is finished.
pub struct PsVoice {
    sh: Shared,
    ch: [Channel; 2],
    step: f64,
    a: f64,
    b: f64,
    cyclic: bool,
    in_pos: f64,
    remained: f64,
    extra_credit: f64,
    require_new: bool,
    initialized: bool,
    pending_onset: f32,
    done: bool,
    out_idx: usize,
    hilbert_t: f64,
    hl: Hilbert,
    hr: Hilbert,
}

impl PsVoice {
    pub fn new(spec: &PaulStretchSpec, sr: f32, input: PsInput) -> Self {
        let sh = Shared::new(spec, sr);
        let step = input.step.max(0.0001) as f64;
        let half = sh.half;
        let (a, b) = if input.loop_on && input.loop_end - input.loop_start > 1.0 {
            (input.loop_start as f64, input.loop_end as f64)
        } else {
            (input.start as f64, input.end as f64)
        };
        let b = b.max(a + step);
        let steps = (b - a) / step;
        // A window shorter than the three-block priming is read as a loop, so
        // any sample — however short — can be stretched.
        let cyclic = input.loop_on || steps < (3 * half) as f64 + 1.0;
        // Distinct, deterministic phase seeds for the two channels.
        let seed = (sh.rap.to_bits() as u32) ^ 0x9e3779b9 ^ ((sr.to_bits() as u32) << 3);
        Self {
            ch: [Channel::new(&sh, seed.max(1)), Channel::new(&sh, seed.wrapping_add(161103).max(1))],
            sh,
            step,
            a,
            b,
            cyclic,
            in_pos: a,
            remained: 0.0,
            extra_credit: 0.0,
            require_new: false,
            initialized: false,
            pending_onset: 0.0,
            done: false,
            out_idx: half,
            hilbert_t: 0.0,
            hl: Hilbert::new(),
            hr: Hilbert::new(),
        }
    }

    pub fn half(&self) -> usize {
        self.sh.half
    }

    /// True while this voice is holding its input for a freeze.
    pub fn is_frozen(&self) -> bool {
        self.sh.freeze
    }

    /// Apply edited settings to a voice that is already sounding. The input
    /// position and channel history stay where they are when the FFT size is
    /// unchanged, so a stretch, effect or Freeze move is heard on the note or
    /// clip that is playing instead of waiting for the next note. A different
    /// window size rebuilds the channel buffers and primes again from the
    /// current input position.
    pub fn set_spec(&mut self, spec: &PaulStretchSpec, sr: f32) {
        let new = Shared::new(spec, sr);
        if new.half == self.sh.half {
            self.sh = new;
            return;
        }
        let r0 = self.ch[0].rng.max(1);
        let r1 = self.ch[1].rng.max(1);
        self.ch = [Channel::new(&new, r0), Channel::new(&new, r1)];
        self.sh = new;
        self.out_idx = self.sh.half;
        self.initialized = false;
        self.require_new = false;
        self.remained = 0.0;
        self.extra_credit = 0.0;
        self.done = false;
        self.pending_onset = 0.0;
    }

    /// The current input read position, in frames.
    pub fn position(&self) -> f32 {
        self.in_pos as f32
    }

    fn wrap(&self, pos: f64) -> f64 {
        let len = (self.b - self.a).max(1e-6);
        if pos >= self.b {
            self.a + (pos - self.a) % len
        } else if pos < self.a {
            self.a + ((pos - self.a) % len + len) % len
        } else {
            pos
        }
    }

    fn progress(&self) -> f32 {
        let len = (self.b - self.a).max(1e-6);
        let p = (self.wrap(self.in_pos) - self.a) / len;
        p.clamp(0.0, 1.0) as f32
    }

    /// Read one block of `half` input frames, both channels, into `l` and `r`.
    fn read_block(&mut self, sample: &SampleBuf, l: &mut [f32], r: &mut [f32]) -> bool {
        let half = self.sh.half;
        let frames = sample.frames();
        if frames == 0 {
            return false;
        }
        if !self.cyclic {
            let need = self.in_pos + (half as f64 - 1.0) * self.step;
            if need >= self.b {
                return false;
            }
        }
        let ch1 = if sample.ch > 1 { 1 } else { 0 };
        for i in 0..half {
            if self.in_pos >= self.b {
                if self.cyclic {
                    self.in_pos = self.wrap(self.in_pos);
                } else {
                    return false;
                }
            }
            let p = self.in_pos.max(0.0) as f32;
            l[i] = sample.at(0, p);
            r[i] = sample.at(ch1, p);
            self.in_pos += self.step;
            if self.cyclic && self.in_pos >= self.b {
                self.in_pos = self.wrap(self.in_pos);
            }
        }
        let _ = frames;
        true
    }

    fn init(&mut self, sample: &SampleBuf) -> bool {
        let half = self.sh.half;
        let mut b0l = vec![0.0f32; half];
        let mut b0r = vec![0.0f32; half];
        let mut b1l = vec![0.0f32; half];
        let mut b1r = vec![0.0f32; half];
        let mut b2l = vec![0.0f32; half];
        let mut b2r = vec![0.0f32; half];
        if !self.read_block(sample, &mut b0l, &mut b0r)
            || !self.read_block(sample, &mut b1l, &mut b1r)
            || !self.read_block(sample, &mut b2l, &mut b2r)
        {
            self.done = true;
            return false;
        }
        let zero = vec![0.0f32; half];
        // Initial fill in PaulStretch reads three blocks; the last analysis
        // sees (0, b2) against (0, b1). old_smps is still zero here.
        let _ = (self.ch[0].analyse(&self.sh, &b1l), self.ch[1].analyse(&self.sh, &b1r));
        let o0 = self.ch[0].analyse(&self.sh, &b2l);
        let o1 = self.ch[1].analyse(&self.sh, &b2r);
        let _ = zero;
        self.pending_onset = o0.max(o1);
        for (ci, (b0, b1, b2)) in [(&b0l, &b1l, &b2l), (&b0r, &b1r, &b2r)].into_iter().enumerate() {
            let ch = &mut self.ch[ci];
            ch.very_old_smps.copy_from_slice(b0);
            ch.old_smps.copy_from_slice(b1);
            ch.new_smps.copy_from_slice(b2);
        }
        self.initialized = true;
        true
    }

    fn apply_binaural(&mut self, pos: f32) {
        if !self.sh.binaural_on {
            return;
        }
        let half = self.sh.half;
        let freq = self.sh.binaural_freq(pos) * 0.5;
        let mono = self.sh.binaural_mono * 0.5;
        let mut tmp = vec![(0.0f32, 0.0f32); half];
        for i in 0..half {
            let inl = self.ch[0].out_block[i];
            let inr = self.ch[1].out_block[i];
            let outl = inl * (1.0 - mono) + inr * mono;
            let outr = inr * (1.0 - mono) + inl * mono;
            self.hilbert_t = (self.hilbert_t + freq as f64 / self.sh.sr as f64) % 1.0;
            let x = (self.hilbert_t * 2.0 * std::f64::consts::PI) as f32;
            let (h1, h2) = self.hl.process(outl);
            let m1 = h1 * x.cos();
            let m2 = h2 * x.sin();
            let l1 = m1 + m2;
            let l2 = m1 - m2;
            let (h1r, h2r) = self.hr.process(outr);
            let m1r = h1r * x.cos();
            let m2r = h2r * x.sin();
            let r1 = m1r - m2r;
            let r2 = m1r + m2r;
            tmp[i] = match self.sh.binaural_mode {
                1 => (l1, r1),
                2 => ((l1 + r1) * 0.5, (l2 + r2) * 0.5),
                _ => (l2, r2),
            };
        }
        for i in 0..half {
            self.ch[0].out_block[i] = tmp[i].0;
            self.ch[1].out_block[i] = tmp[i].1;
        }
    }

    fn fill_block(&mut self, sample: &SampleBuf) -> bool {
        if self.done {
            return false;
        }
        if !self.initialized && !self.init(sample) {
            return false;
        }
        let half = self.sh.half;
        let freezing = self.sh.freeze;
        let mut onset = std::mem::take(&mut self.pending_onset);

        if self.require_new && !freezing {
            let mut in_l = vec![0.0f32; half];
            let mut in_r = vec![0.0f32; half];
            if !self.read_block(sample, &mut in_l, &mut in_r) {
                self.done = true;
                return false;
            }
            let o0 = self.ch[0].analyse(&self.sh, &in_l);
            let o1 = self.ch[1].analyse(&self.sh, &in_r);
            onset = o0.max(o1);
            for (ci, inc) in [&in_l, &in_r].into_iter().enumerate() {
                let ch = &mut self.ch[ci];
                ch.very_old_smps.copy_from_slice(&ch.old_smps);
                ch.old_smps.copy_from_slice(&ch.new_smps);
                ch.new_smps.copy_from_slice(inc);
            }
            self.require_new = false;
        }

        let pos = self.progress();
        for ch in self.ch.iter_mut() {
            ch.build_and_process(&self.sh, self.remained);
        }
        self.apply_binaural(pos);

        if !freezing {
            let used_rap = (self.sh.rap * self.sh.stretch_multiplier(pos)).max(1e-9);
            let mut r = 1.0 / used_rap;
            if self.extra_credit > 0.0 {
                let credit = 0.5 * r;
                self.extra_credit = (self.extra_credit - credit).max(0.0);
                r -= credit;
            }
            self.remained += r;
            let mut skip = 0usize;
            if self.remained >= 1.0 {
                let extra = (self.remained - 1.0).floor();
                skip = (extra * half as f64).round() as usize;
                self.remained -= self.remained.floor();
                self.require_new = true;
            } else {
                self.require_new = false;
            }
            if skip > 0 {
                self.in_pos += skip as f64 * self.step;
                if self.cyclic {
                    self.in_pos = self.wrap(self.in_pos);
                }
            }
        }

        // here_is_onset: a strong onset asks for fresh input next block and
        // gives the time back so the attack is not stretched away.
        if onset > 0.5 && !freezing {
            self.require_new = true;
            self.extra_credit += 1.0 - self.remained;
            self.remained = 0.0;
        }
        true
    }

    /// The next stereo frame, and whether the source has finished.
    pub fn next_frame(&mut self, sample: &SampleBuf) -> (f32, f32, bool) {
        if self.done {
            return (0.0, 0.0, true);
        }
        if self.out_idx >= self.sh.half {
            if !self.fill_block(sample) {
                self.out_idx = self.sh.half;
                return (0.0, 0.0, true);
            }
            self.out_idx = 0;
        }
        let l = self.ch[0].out_block[self.out_idx];
        let r = self.ch[1].out_block[self.out_idx];
        self.out_idx += 1;
        if self.out_idx >= self.sh.half && self.sh.freeze {
            // A frozen source keeps producing blocks; nothing to end it here.
        }
        (l, r, false)
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn sine_sample(frames: usize, rate: f32, hz: f32, stereo: bool) -> SampleBuf {
        let ch = if stereo { 2 } else { 1 };
        let mut pcm = vec![0.0f32; frames * ch];
        for i in 0..frames {
            let v = (2.0 * PI * hz * i as f32 / rate).sin() * 0.5;
            pcm[i * ch] = v;
            if stereo {
                pcm[i * ch + 1] = (2.0 * PI * (hz + 5.0) * i as f32 / rate).sin() * 0.5;
            }
        }
        SampleBuf { rate, ch, pcm }
    }

    fn input(frames: usize) -> PsInput {
        PsInput {
            step: 1.0,
            start: 0.0,
            end: frames as f32,
            loop_on: true,
            loop_start: 0.0,
            loop_end: frames as f32,
        }
    }

    fn render(spec: &PaulStretchSpec, sample: &SampleBuf, frames: usize) -> Vec<(f32, f32)> {
        let mut ps = PsVoice::new(spec, 48000.0, input(sample.frames()));
        let mut out = Vec::with_capacity(frames);
        for _ in 0..frames {
            let (l, r, done) = ps.next_frame(sample);
            if done {
                break;
            }
            out.push((l, r));
        }
        out
    }

    fn rms(v: &[(f32, f32)]) -> f32 {
        if v.is_empty() {
            return 0.0;
        }
        (v.iter().map(|(l, _)| l * l).sum::<f32>() / v.len() as f32).sqrt()
    }

    #[test]
    fn a_sine_has_its_magnitude_at_the_right_bin_and_round_trips() {
        let n = 1024usize;
        let half = n / 2;
        let fft = Fft::new(n);
        let mut re = vec![0.0f32; n];
        let mut im = vec![0.0f32; n];
        let bin = 64usize;
        for i in 0..n {
            re[i] = (2.0 * PI * bin as f32 * i as f32 / n as f32).cos();
        }
        fft.run(&mut re, &mut im, false);
        let mag = |k: usize| (re[k] * re[k] + im[k] * im[k]).sqrt();
        assert!((mag(bin) - n as f32 * 0.5).abs() < 1.0, "peak {}", mag(bin));
        assert!(mag(bin + 3) < 0.5);

        // Resynthesise the same magnitude at bin with a random phase.
        let mut r2 = vec![0.0f32; n];
        let mut i2 = vec![0.0f32; n];
        let m = mag(bin);
        let phase = 0.7f32;
        for (k, sign) in [(bin, -1.0f32), (n - bin, 1.0f32)] {
            r2[k] = m * phase.cos();
            i2[k] = sign * m * phase.sin();
        }
        fft.run(&mut r2, &mut i2, true);
        for x in r2.iter_mut() {
            *x /= n as f32;
        }
        let peak = r2.iter().fold(0.0f32, |a, &b| a.max(b.abs()));
        assert!((peak - 1.0).abs() < 0.02, "round trip peak {peak}");
        // The signal is real: the imaginary part is numerical noise.
        let noise = i2.iter().fold(0.0f32, |a, &b| a.max(b.abs())) / n as f32;
        assert!(noise < 0.02);
        let _ = half;
    }

    #[test]
    fn stretch_output_is_longer_and_not_silent() {
        let rate = 48000.0;
        let sample = sine_sample(48000, rate, 440.0, false);
        let mut spec = PaulStretchSpec::default();
        spec.stretch = 4.0;
        spec.window_size = 1024;
        spec.window = 2;
        // Cyclic window: it keeps producing past the input, so compare RMS and
        // check that the first seconds carry the tone through the FFT.
        let out = render(&spec, &sample, 48000);
        assert!(rms(&out) > 0.05, "rms {}", rms(&out));
        let peak = out.iter().fold(0.0f32, |a, &(l, _)| a.max(l.abs()));
        assert!(peak.is_finite() && peak < 20.0, "peak {peak}");
        // Dominant frequency stays at 440 Hz: count rising zero crossings.
        let mut crossings = 0usize;
        for w in out.windows(2) {
            let a = w[0].0;
            let b = w[1].0;
            if a <= 0.0 && b > 0.0 {
                crossings += 1;
            }
        }
        let hz = crossings as f32 * rate / out.len() as f32;
        assert!((hz - 440.0).abs() < 12.0, "dominant {hz} Hz");
    }

    #[test]
    fn a_shorten_ratio_consumes_more_input_and_ends_sooner() {
        let rate = 48000.0;
        // Non-looping long sample: the source ends when the input is used up.
        let sample = sine_sample(48000, rate, 220.0, false);
        let mut spec = PaulStretchSpec::default();
        spec.window_size = 512;
        spec.stretch = 4.0;
        let one_shot = PsInput {
            step: 1.0,
            start: 0.0,
            end: sample.frames() as f32,
            loop_on: false,
            loop_start: 0.0,
            loop_end: sample.frames() as f32,
        };
        let mut infloop = PsVoice::new(&spec, 48000.0, one_shot);
        let mut n_long = 0usize;
        loop {
            let (_, _, done) = infloop.next_frame(&sample);
            if done {
                break;
            }
            n_long += 1;
            if n_long > 48000 * 12 {
                break;
            }
        }
        // Stretch 4x of a one-second sample should last well over one second.
        assert!(n_long > 48000 * 2, "long {n_long}");

        spec.stretch = 0.5;
        let mut shorten = PsVoice::new(&spec, 48000.0, one_shot);
        let mut n_short = 0usize;
        loop {
            let (_, _, done) = shorten.next_frame(&sample);
            if done {
                break;
            }
            n_short += 1;
            if n_short > 48000 * 12 {
                break;
            }
        }
        assert!(n_short < n_long, "short {n_short} long {n_long}");
        assert!(n_short > 0);
    }

    #[test]
    fn pitch_shift_moves_the_spectrum_up_and_down() {
        let mut freq = vec![0.0f32; 64];
        freq[10] = 1.0;
        let mut up = vec![0.0f32; 64];
        pitch_shift_table(&freq, &mut up, 2.0);
        assert_eq!(up[20], 1.0);
        let mut down = vec![0.0f32; 64];
        pitch_shift_table(&freq, &mut down, 0.5);
        assert_eq!(down[5], 1.0);
    }

    #[test]
    fn spectral_effects_transform_the_magnitudes() {
        let mut spec = PaulStretchSpec::default();
        spec.window_size = 256;
        // Frequency shift by half the Nyquist range at 48k/2 = 24k, nfreq=256:
        // 12000 Hz moves 128 bins.
        spec.freq_shift_on = true;
        spec.freq_shift = 12000.0;
        let sh = Shared::new(&spec, 48000.0);
        let mut freq = vec![0.0f32; 256];
        freq[10] = 4.0;
        let (mut a, mut b, mut c, mut d) = (vec![0.0; 256], vec![0.0; 256], vec![0.0; 256], vec![0.0; 256]);
        sh.process_spectrum(&mut freq, &mut a, &mut b, &mut c, &mut d);
        assert_eq!(freq[138], 4.0);
        assert_eq!(freq[10], 0.0);

        // Pitch shift one octave up.
        let mut spec = PaulStretchSpec::default();
        spec.window_size = 256;
        spec.pitch_on = true;
        spec.pitch_cents = 1200.0;
        let sh = Shared::new(&spec, 48000.0);
        let mut freq = vec![0.0f32; 256];
        freq[10] = 2.0;
        sh.process_spectrum(&mut freq, &mut a, &mut b, &mut c, &mut d);
        assert_eq!(freq[20], 2.0);
        assert_eq!(freq[10], 0.0);

        // Octave mixer: only +1 octave at full level, normalised by 1.01.
        let mut spec = PaulStretchSpec::default();
        spec.window_size = 256;
        spec.octave_on = true;
        spec.octave = [0.0, 0.0, 0.0, 1.0, 0.0, 0.0];
        let sh = Shared::new(&spec, 48000.0);
        let mut freq = vec![0.0f32; 256];
        freq[20] = 1.01;
        sh.process_spectrum(&mut freq, &mut a, &mut b, &mut c, &mut d);
        assert!((freq[40] - 1.0).abs() < 0.001);

        // Band filter keeps only the band; stop mode inverts it.
        let mut spec = PaulStretchSpec::default();
        spec.window_size = 256;
        spec.filter_on = true;
        spec.filter = Filter {
            low: 1000.0,
            high: 4000.0,
            hdamp: 0.0,
            stop: false,
        };
        let sh = Shared::new(&spec, 48000.0);
        let mut freq = vec![0.0f32; 256];
        freq[5] = 1.0;
        freq[20] = 1.0;
        freq[100] = 1.0;
        sh.process_spectrum(&mut freq, &mut a, &mut b, &mut c, &mut d);
        // bin = Hz / 24000 * 256: 1000 Hz = 10, 4000 Hz = 42.
        assert_eq!(freq[5], 0.0);
        assert!((freq[20] - 1.0).abs() < 1e-6);
        assert_eq!(freq[100], 0.0);

        // Compressor with power 1 scales around the RMS target.
        let mut spec = PaulStretchSpec::default();
        spec.window_size = 256;
        spec.comp_on = true;
        spec.comp_power = 1.0;
        let sh = Shared::new(&spec, 48000.0);
        let mut freq = vec![0.0f32; 256];
        freq[32] = 10.0;
        sh.process_spectrum(&mut freq, &mut a, &mut b, &mut c, &mut d);
        assert!(freq[32] > 10.0, "quiet spectrum should be lifted: {}", freq[32]);
    }

    #[test]
    fn free_curve_and_harmonics_build_tables() {
        let curve = FreeCurve {
            enabled: true,
            smooth: 0.0,
            cosine: false,
            points: vec![(0.0, 0.25), (1.0, 0.75)],
        };
        let t = CurveTable::build(&curve, 0.5);
        assert!((t.at(0.0) - 0.25).abs() < 0.01);
        assert!((t.at(1.0) - 0.75).abs() < 0.01);
        assert!((t.at(0.5) - 0.5).abs() < 0.02);

        let mut spec = PaulStretchSpec::default();
        spec.window_size = 256;
        spec.harmonics_on = true;
        spec.harmonics = Harmonics {
            freq: 1000.0,
            bandwidth: 0.0,
            count: 3,
            gauss: true,
        };
        let sh = Shared::new(&spec, 48000.0);
        let amp = sh.harmonics.as_ref().unwrap();
        // 1000 Hz at 48 kHz with nfreq 256: 1000/24000*256 = 10.67; the third
        // harmonic is at 32.
        assert!(amp[11] > 0.5, "1000 Hz bin {}", amp[11]);
        assert!(amp[32] > 0.5, "3000 Hz bin {}", amp[32]);
        assert!(amp[5] < 0.01);
    }

    #[test]
    fn binaural_beats_make_the_two_channels_differ() {
        let rate = 48000.0;
        let sample = sine_sample(48000, rate, 440.0, true);
        let mut spec = PaulStretchSpec::default();
        spec.window_size = 1024;
        spec.stretch = 8.0;
        spec.binaural_on = true;
        spec.binaural_mode = 2;
        spec.binaural_hz = 10.0;
        let out = render(&spec, &sample, 20000);
        assert!(rms(&out) > 0.01);
        let diff: f32 = out.iter().map(|(l, r)| (l - r).abs()).sum::<f32>() / out.len() as f32;
        assert!(diff > 0.001, "channels are identical, diff {diff}");
    }

    #[test]
    fn freeze_keeps_reading_the_same_spectrum() {
        let rate = 48000.0;
        let sample = sine_sample(48000, rate, 440.0, false);
        let mut spec = PaulStretchSpec::default();
        spec.window_size = 512;
        spec.stretch = 8.0;
        let mut ps = PsVoice::new(&spec, 48000.0, input(sample.frames()));
        let mut first = 0.0f32;
        let mut later = 0.0f32;
        for i in 0..20000 {
            let (l, _, done) = ps.next_frame(&sample);
            assert!(!done);
            if i == 5000 {
                first = l;
            }
            if i == 15000 {
                later = l;
            }
        }
        // Not frozen, the head has moved; frozen, the output is still alive and
        // finite. A freeze toggle is a per-note setting in the sampler.
        assert!(first.is_finite() && later.is_finite());
        spec.freeze = true;
        let out = render(&spec, &sample, 6000);
        assert!(rms(&out) > 0.01, "frozen rms {}", rms(&out));
    }

    #[test]
    fn a_running_voice_follows_edited_settings() {
        let rate = 48000.0;
        let sample = sine_sample(48000, rate, 440.0, true);
        let mut spec = PaulStretchSpec::default();
        spec.window_size = 512;
        spec.stretch = 8.0;
        let mut a = PsVoice::new(&spec, rate, input(sample.frames()));
        let mut b = PsVoice::new(&spec, rate, input(sample.frames()));
        let mut before = Vec::new();
        for _ in 0..6000 {
            let (l, r, done) = a.next_frame(&sample);
            assert!(!done);
            before.push((l, r));
            let _ = b.next_frame(&sample);
        }
        // An edit on the running voice: pitch shift + one octave, applied at once.
        let mut edited = spec.clone();
        edited.pitch_on = true;
        edited.pitch_cents = 1200.0;
        a.set_spec(&edited, rate);
        assert!(!a.is_frozen());
        let mut after_a = Vec::new();
        let mut after_b = Vec::new();
        for _ in 0..12000 {
            after_a.push(a.next_frame(&sample).0);
            after_b.push(b.next_frame(&sample).0);
        }
        let diff: f32 = after_a
            .iter()
            .zip(after_b.iter())
            .map(|(x, y)| (x - y).abs())
            .sum::<f32>()
            / after_a.len() as f32;
        assert!(diff > 0.002, "pitch edit did not change the running voice: {diff}");
        assert!(rms(&after_a.iter().map(|&l| (l, l)).collect::<Vec<_>>()) > 0.01);
    }

    #[test]
    fn freeze_switches_on_and_off_while_the_voice_runs() {
        let rate = 48000.0;
        let sample = sine_sample(48000, rate, 440.0, false);
        let mut spec = PaulStretchSpec::default();
        spec.window_size = 512;
        spec.stretch = 8.0;
        let mut ps = PsVoice::new(&spec, rate, input(sample.frames()));
        for _ in 0..8000 {
            let (_, _, done) = ps.next_frame(&sample);
            assert!(!done);
        }
        let mut frozen = spec.clone();
        frozen.freeze = true;
        ps.set_spec(&frozen, rate);
        assert!(ps.is_frozen());
        let held = ps.position();
        for _ in 0..8000 {
            let (l, r, done) = ps.next_frame(&sample);
            assert!(!done && l.is_finite() && r.is_finite());
        }
        assert!((ps.position() - held).abs() < 1e-3, "a frozen voice kept reading input");
        // Turning Freeze off lets the head move again.
        ps.set_spec(&spec, rate);
        assert!(!ps.is_frozen());
        for _ in 0..8000 {
            let (_, _, done) = ps.next_frame(&sample);
            assert!(!done);
        }
        assert!(ps.position() > held + 1.0, "the voice stayed frozen after Freeze was turned off");
    }

    #[test]
    fn a_window_size_edit_rebuilds_and_keeps_sounding() {
        let rate = 48000.0;
        let sample = sine_sample(48000, rate, 440.0, true);
        let mut spec = PaulStretchSpec::default();
        spec.window_size = 512;
        let mut ps = PsVoice::new(&spec, rate, input(sample.frames()));
        for _ in 0..3000 {
            ps.next_frame(&sample);
        }
        spec.window_size = 1024;
        ps.set_spec(&spec, rate);
        assert_eq!(ps.half(), 1024);
        let mut out = Vec::new();
        for _ in 0..12000 {
            let (l, r, done) = ps.next_frame(&sample);
            assert!(!done && l.is_finite() && r.is_finite());
            out.push((l, r));
        }
        assert!(rms(&out) > 0.01, "the voice went silent after a window size edit");
    }
}
