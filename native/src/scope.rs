//! The scope views' analysis, done here so the app only draws.
//!
//! The three views are one window of the output: a waveform triggered on a
//! rising zero crossing so a steady tone stands still, the spectrum of the same
//! window, and the left/right pairs the figure is drawn from. They were computed
//! in the browser until this module existed, which made the scopes the last piece
//! of DSP outside the engine; now the app receives numbers and paints them.
//!
//! Sizes are fixed, so the frame a client receives is always the same length:
//! [`WAVE`] trace samples, [`BINS`] spectrum bins and [`XY`] stereo pairs.

/// Samples in the trace, and the length of the window the spectrum is taken
/// from. A power of two, because the FFT is radix 2.
pub const WAVE: usize = 512;

/// Spectrum bins, linear from DC to Nyquist: bin `k` covers `k * sr / WAVE`.
pub const BINS: usize = 256;

/// Left/right pairs for the figure — [`XY`] frames from the triggered stretch, so
/// a changing figure smears across the view instead of flickering.
pub const XY: usize = 256;

/// One analysed window: what the three views need, and nothing else.
pub struct Frame {
    /// The triggered trace, already mono.
    pub wave: Vec<f32>,
    /// Magnitude per bin, normalised by half the window so a full-scale sine
    /// reads 1.0 at its own bin.
    pub spec: Vec<f32>,
    /// Left and right, interleaved, both at display deflection.
    pub xy: Vec<f32>,
}

/// Analyse the newest output in `interleaved` (left, right, left, right …).
/// Returns `None` until there is a whole window to look at.
pub fn analyse(interleaved: &[f32]) -> Option<Frame> {
    // Two windows of mono: the trigger is looked for in the first one, so there
    // is always a full trace left to read after wherever it lands.
    const SPAN: usize = WAVE * 2;
    if interleaved.len() < SPAN * 2 {
        return None;
    }
    let window = &interleaved[interleaved.len() - SPAN * 2..];

    // AC coupling, as a scope's input has: a pulse wave at 71 % sits on a DC
    // offset nearly half its height, which pushed the trace and the figure off the
    // middle of the view and made the wave's two sides unequal.
    let mut mean_l = 0.0f32;
    let mut mean_r = 0.0f32;
    for i in 0..SPAN {
        mean_l += window[i * 2];
        mean_r += window[i * 2 + 1];
    }
    mean_l /= SPAN as f32;
    mean_r /= SPAN as f32;

    let mut mono = vec![0.0f32; SPAN];
    for i in 0..SPAN {
        mono[i] = (window[i * 2] - mean_l + window[i * 2 + 1] - mean_r) * 0.5;
    }

    // A scope is a display, and the engine runs quiet by design — a voice peaks
    // near 0.05 — so an untouched window draws a dot in the middle of the view.
    // The trace is brought up to a fixed deflection instead; the spectrum keeps
    // its own scaling, because it is read as levels and not as a shape. The gain
    // is capped so a silent window does not amplify its noise.
    let peak = mono.iter().fold(0.0f32, |m, s| m.max(s.abs()));
    let gain = if peak > 1e-5 {
        (0.9 / peak).min(64.0)
    } else {
        1.0
    };

    // Trigger: the first rising zero crossing in the front window. A window with
    // no crossing (silence, DC, or a note too low to cross) starts at its
    // beginning.
    let mut start = 0usize;
    for i in 1..WAVE {
        if mono[i - 1] <= 0.0 && mono[i] > 0.0 {
            start = i;
            break;
        }
    }
    let trace = &mono[start..start + WAVE];
    let wave: Vec<f32> = trace.iter().map(|s| s * gain).collect();

    // The spectrum is of the same window as the trace, so the three views are
    // looking at one stretch of audio. Hann-weighted, so the edges do not ring.
    let mut re = vec![0.0f32; WAVE];
    let mut im = vec![0.0f32; WAVE];
    for i in 0..WAVE {
        let hann = 0.5 - 0.5 * (2.0 * std::f32::consts::PI * i as f32 / (WAVE - 1) as f32).cos();
        re[i] = trace[i] * hann;
    }
    fft(&mut re, &mut im);
    let scale = 2.0 / WAVE as f32;
    let spec: Vec<f32> = (0..BINS)
        .map(|k| (re[k] * re[k] + im[k] * im[k]).sqrt() * scale)
        .collect();

    // The figure is drawn from the same stretch as the trace — the tail of a
    // decayed note is far quieter than the window's peak, and a figure taken from
    // there sat next to a full-size trace at half its size — and is given its own
    // deflection, since a figure is looked at as a shape. Both channels share the
    // one factor, so the balance between them is what the figure shows.
    let mut figure = 0.0f32;
    for i in start..start + XY {
        figure = figure
            .max((window[i * 2] - mean_l).abs())
            .max((window[i * 2 + 1] - mean_r).abs());
    }
    let figure_gain = if figure > 1e-5 {
        (0.9 / figure).min(64.0)
    } else {
        1.0
    };
    let mut xy = Vec::with_capacity(XY * 2);
    for i in start..start + XY {
        xy.push((window[i * 2] - mean_l) * figure_gain);
        xy.push((window[i * 2 + 1] - mean_r) * figure_gain);
    }

    Some(Frame { wave, spec, xy })
}

/// In-place radix-2 FFT. Length must be a power of two.
fn fft(re: &mut [f32], im: &mut [f32]) {
    let n = re.len();
    debug_assert!(n.is_power_of_two());

    let mut j = 0usize;
    for i in 1..n {
        let mut bit = n >> 1;
        while j & bit != 0 {
            j ^= bit;
            bit >>= 1;
        }
        j |= bit;
        if i < j {
            re.swap(i, j);
            im.swap(i, j);
        }
    }

    let mut len = 2;
    while len <= n {
        let angle = -2.0 * std::f32::consts::PI / len as f32;
        let (wr, wi) = (angle.cos(), angle.sin());
        let half = len / 2;
        let mut i = 0;
        while i < n {
            let (mut cr, mut ci) = (1.0f32, 0.0f32);
            for k in 0..half {
                let a = i + k;
                let b = a + half;
                let vr = re[b] * cr - im[b] * ci;
                let vi = re[b] * ci + im[b] * cr;
                re[b] = re[a] - vr;
                im[b] = im[a] - vi;
                re[a] += vr;
                im[a] += vi;
                let next = cr * wr - ci * wi;
                ci = cr * wi + ci * wr;
                cr = next;
            }
            i += len;
        }
        len <<= 1;
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn sine(sr: f32, hz: f32, frames: usize, phase: f32) -> Vec<f32> {
        let mut out = Vec::with_capacity(frames * 2);
        for i in 0..frames {
            let v = (2.0 * std::f32::consts::PI * hz * (i as f32 + phase) / sr).sin() * 0.5;
            out.push(v);
            out.push(v);
        }
        out
    }

    #[test]
    fn a_sine_peaks_at_its_own_bin() {
        let sr = 48000.0;
        let frames = sine(sr, 1000.0, 2048, 0.0);
        let frame = analyse(&frames).expect("a full window");
        let peak = frame
            .spec
            .iter()
            .enumerate()
            .max_by(|a, b| a.1.partial_cmp(b.1).unwrap())
            .map(|(k, _)| k)
            .unwrap();
        let hz = peak as f32 * sr / WAVE as f32;
        assert!((hz - 1000.0).abs() < 100.0, "peak landed at {hz} Hz");
        assert_eq!(frame.wave.len(), WAVE);
        assert_eq!(frame.spec.len(), BINS);
        assert_eq!(frame.xy.len(), XY * 2);
    }

    #[test]
    fn the_trace_starts_on_a_rising_crossing() {
        // Half a cycle of offset so the window opens on the falling half: the
        // trigger has to find the next way up rather than cut mid-slope.
        let frames = sine(48000.0, 100.0, 2048, 0.5);
        let frame = analyse(&frames).expect("a full window");
        // A rising crossing means the first samples are near zero and climbing.
        assert!(
            frame.wave[0].abs() < 0.08,
            "first sample {} is not near zero",
            frame.wave[0]
        );
        assert!(
            frame.wave[3] > frame.wave[0],
            "the trace is not rising at its start"
        );
    }

    #[test]
    fn silence_is_flat() {
        let frame = analyse(&vec![0.0f32; 4096]).expect("a full window");
        assert!(frame.wave.iter().all(|v| *v == 0.0));
        assert!(frame.spec.iter().all(|v| *v < 1e-6));
        assert!(frame.xy.iter().all(|v| *v == 0.0));
    }

    #[test]
    fn a_short_buffer_is_not_analysed() {
        assert!(analyse(&[0.0; 64]).is_none());
        assert!(analyse(&[]).is_none());
    }

    #[test]
    fn the_figure_keeps_the_two_channels_apart() {
        // Left only: every pair has a silent right side.
        let mut frames = Vec::new();
        for i in 0..2048 {
            frames.push((i as f32 * 0.01).sin() * 0.5);
            frames.push(0.0);
        }
        let frame = analyse(&frames).expect("a full window");
        assert!(frame.xy.chunks(2).all(|p| p[1] == 0.0));
        assert!(frame.xy.chunks(2).any(|p| p[0] != 0.0));
    }
}
