//! Sampler audio helpers: decode and encode the project's inline sample bank
//! (base64 of interleaved 32-bit float frames), destructive waveform edits,
//! and a small WAV reader for importing files into the bank.
//!
//! The bank format is the one the audio host reads (`parse_sample` in
//! `native/src/main.rs`): `{ name, rate, ch, d }`, `d` base64 of little-endian
//! f32 frames.

use serde_json::{json, Value};

/// What a destructive waveform tool does to the selected range (or the whole
/// sample for the gain, normalise, reverse and mono tools).
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum SampleOp {
    Trim,
    FadeIn,
    FadeOut,
    Normalize,
    Reverse,
    Mono,
    GainDown,
    GainUp,
}

impl SampleOp {
    pub fn label(self) -> &'static str {
        match self {
            SampleOp::Trim => "trim",
            SampleOp::FadeIn => "fade in",
            SampleOp::FadeOut => "fade out",
            SampleOp::Normalize => "normalize",
            SampleOp::Reverse => "reverse",
            SampleOp::Mono => "mono",
            SampleOp::GainDown => "-3 dB",
            SampleOp::GainUp => "+3 dB",
        }
    }
}

/// Decoded PCM: interleaved float frames at the sample's own rate.
#[derive(Clone, Debug)]
pub struct SampleAudio {
    pub name: String,
    pub rate: f64,
    pub ch: usize,
    pub data: Vec<f32>,
}

impl SampleAudio {
    pub fn frames(&self) -> usize {
        if self.ch == 0 {
            0
        } else {
            self.data.len() / self.ch
        }
    }

    pub fn duration(&self) -> f64 {
        self.frames() as f64 / self.rate.max(1.0)
    }

    /// Loudest absolute value across every channel.
    pub fn peak(&self) -> f32 {
        let mut peak = 0.0f32;
        for v in &self.data {
            let a = v.abs();
            if a > peak {
                peak = a;
            }
        }
        peak
    }

    /// Lowest and highest value over a range of frames, for one waveform
    /// column. Long ranges are strided so a long sample stays cheap to draw.
    pub fn minmax(&self, from: usize, to: usize) -> Option<(f32, f32)> {
        let frames = self.frames();
        if frames == 0 || self.ch == 0 {
            return None;
        }
        let a = from.min(frames);
        let b = to.min(frames).max(a + 1).min(frames);
        if a >= b {
            return None;
        }
        let step = ((b - a) / 512).max(1);
        let mut lo = f32::INFINITY;
        let mut hi = f32::NEG_INFINITY;
        let mut i = a;
        while i < b {
            for c in 0..self.ch {
                let v = self.data[i * self.ch + c];
                if v < lo {
                    lo = v;
                }
                if v > hi {
                    hi = v;
                }
            }
            i += step;
        }
        if lo > hi {
            None
        } else {
            Some((lo, hi))
        }
    }

    /// Keep only frames `a..b`.
    pub fn trim(&mut self, a: usize, b: usize) -> bool {
        let frames = self.frames();
        let a = a.min(frames);
        let b = b.min(frames);
        if b <= a || self.ch == 0 {
            return false;
        }
        self.data = self.data[a * self.ch..b * self.ch].to_vec();
        true
    }

    /// Linear fade over frames `a..b`. `out` fades to silence, otherwise the
    /// range fades up from silence.
    pub fn fade(&mut self, a: usize, b: usize, out: bool) -> bool {
        let frames = self.frames();
        let a = a.min(frames);
        let b = b.min(frames);
        let n = b.saturating_sub(a);
        if n < 2 || self.ch == 0 {
            return false;
        }
        let last = (n - 1) as f32;
        for i in 0..n {
            let w = if out {
                1.0 - i as f32 / last
            } else {
                i as f32 / last
            };
            for c in 0..self.ch {
                self.data[(a + i) * self.ch + c] *= w;
            }
        }
        true
    }

    /// Scale the whole sample by a gain in decibels.
    pub fn gain_db(&mut self, db: f64) -> bool {
        if !db.is_finite() {
            return false;
        }
        let g = 10f64.powf(db / 20.0) as f32;
        for v in &mut self.data {
            *v = (*v * g).clamp(-1.0, 1.0);
        }
        true
    }

    /// Bring the loudest peak to 0.99.
    pub fn normalize(&mut self) -> bool {
        let peak = self.peak();
        if peak <= 1e-6 {
            return false;
        }
        self.gain_db(20.0 * (0.99 / peak as f64).log10())
    }

    /// Play the sample backwards: frames reverse, channels stay in place.
    pub fn reverse(&mut self) -> bool {
        let frames = self.frames();
        let ch = self.ch;
        if frames < 2 || ch == 0 {
            return false;
        }
        for i in 0..frames / 2 {
            let j = frames - 1 - i;
            for c in 0..ch {
                self.data.swap(i * ch + c, j * ch + c);
            }
        }
        true
    }

    /// Mix every channel down to one, averaged.
    pub fn mono(&mut self) -> bool {
        if self.ch < 2 {
            return false;
        }
        let frames = self.frames();
        let mut out = Vec::with_capacity(frames);
        for i in 0..frames {
            let base = i * self.ch;
            let mut sum = 0.0f32;
            for c in 0..self.ch {
                sum += self.data[base + c];
            }
            out.push(sum / self.ch as f32);
        }
        self.data = out;
        self.ch = 1;
        true
    }
}

/// Base64 alphabet (RFC 4648) for the bank's float frames.
const B64: &[u8; 64] = b"ABCDEFGHIJKLMNOPQRSTUVWXYZabcdefghijklmnopqrstuvwxyz0123456789+/";

pub fn b64_encode(bytes: &[u8]) -> String {
    let mut out = String::with_capacity(bytes.len().div_ceil(3) * 4);
    for chunk in bytes.chunks(3) {
        let b0 = chunk[0] as u32;
        let b1 = *chunk.get(1).unwrap_or(&0) as u32;
        let b2 = *chunk.get(2).unwrap_or(&0) as u32;
        let n = (b0 << 16) | (b1 << 8) | b2;
        out.push(B64[((n >> 18) & 63) as usize] as char);
        out.push(B64[((n >> 12) & 63) as usize] as char);
        out.push(if chunk.len() > 1 {
            B64[((n >> 6) & 63) as usize] as char
        } else {
            '='
        });
        out.push(if chunk.len() > 2 {
            B64[(n & 63) as usize] as char
        } else {
            '='
        });
    }
    out
}

fn b64_val(c: u8) -> Option<u8> {
    match c {
        b'A'..=b'Z' => Some(c - b'A'),
        b'a'..=b'z' => Some(c - b'a' + 26),
        b'0'..=b'9' => Some(c - b'0' + 52),
        b'+' => Some(62),
        b'/' => Some(63),
        _ => None,
    }
}

pub fn b64_decode(s: &str) -> Vec<u8> {
    let mut out = Vec::with_capacity(s.len() / 4 * 3);
    let mut buf: u32 = 0;
    let mut bits: u32 = 0;
    for &c in s.as_bytes() {
        let Some(v) = b64_val(c) else {
            continue;
        };
        buf = (buf << 6) | v as u32;
        bits += 6;
        if bits >= 8 {
            bits -= 8;
            out.push(((buf >> bits) & 0xFF) as u8);
            buf &= (1u32 << bits) - 1;
        }
    }
    out
}

fn encode_floats(data: &[f32]) -> String {
    let mut bytes = Vec::with_capacity(data.len() * 4);
    for v in data {
        bytes.extend_from_slice(&v.to_le_bytes());
    }
    b64_encode(&bytes)
}

/// Decode one bank entry. `None` when it has no audio or no frames.
pub fn decode_sample(v: &Value) -> Option<SampleAudio> {
    let ch = v
        .get("ch")
        .and_then(|x| x.as_u64())
        .unwrap_or(1)
        .clamp(1, 2) as usize;
    let rate = v
        .get("rate")
        .and_then(|x| x.as_f64())
        .filter(|r| r.is_finite() && *r > 0.0)
        .unwrap_or(48_000.0);
    let bytes = b64_decode(v.get("d").and_then(|x| x.as_str()).unwrap_or(""));
    let frames = bytes.len() / (4 * ch);
    if frames == 0 {
        return None;
    }
    let mut data = Vec::with_capacity(frames * ch);
    for i in 0..frames * ch {
        let b = &bytes[i * 4..i * 4 + 4];
        let x = f32::from_le_bytes([b[0], b[1], b[2], b[3]]);
        data.push(if x.is_finite() { x } else { 0.0 });
    }
    Some(SampleAudio {
        name: v
            .get("name")
            .and_then(|x| x.as_str())
            .unwrap_or("Sample")
            .to_string(),
        rate,
        ch,
        data,
    })
}

/// Write edited audio back into a copy of a bank entry, keeping its id, name
/// and any unknown keys.
pub fn store_sample(prev: &Value, audio: &SampleAudio) -> Value {
    let mut v = if prev.is_object() {
        prev.clone()
    } else {
        json!({})
    };
    v["rate"] = json!(audio.rate);
    v["ch"] = json!(audio.ch.max(1));
    v["d"] = json!(encode_floats(&audio.data));
    if v.get("name")
        .and_then(|x| x.as_str())
        .is_none_or(|n| n.trim().is_empty())
    {
        v["name"] = json!(audio.name);
    }
    v
}

fn le_u16(b: &[u8]) -> u16 {
    u16::from_le_bytes([b[0], b[1]])
}

fn le_u32(b: &[u8]) -> u32 {
    u32::from_le_bytes([b[0], b[1], b[2], b[3]])
}

/// Read a RIFF WAVE file: PCM 8/16/24/32-bit or float 32/64-bit, mono or
/// stereo (extra channels are dropped). The first channels become interleaved
/// float frames, clamped to -1..1.
pub fn decode_wav(bytes: &[u8]) -> Result<SampleAudio, String> {
    if bytes.len() < 12 || &bytes[0..4] != b"RIFF" || &bytes[8..12] != b"WAVE" {
        return Err("Not a RIFF WAVE file".into());
    }
    let mut fmt: Option<(u16, usize, u32, u16)> = None;
    let mut data: Option<&[u8]> = None;
    let mut at = 12usize;
    while at + 8 <= bytes.len() {
        let id = &bytes[at..at + 4];
        let size = le_u32(&bytes[at + 4..at + 8]) as usize;
        let body_start = at + 8;
        let body_end = body_start.saturating_add(size).min(bytes.len());
        let body = &bytes[body_start..body_end];
        if id == b"fmt " {
            if body.len() < 16 {
                return Err("WAV fmt chunk is too short".into());
            }
            let mut tag = le_u16(body);
            let ch = le_u16(&body[2..4]) as usize;
            let rate = le_u32(&body[4..8]);
            let bits = le_u16(&body[14..16]);
            // WAVE_FORMAT_EXTENSIBLE carries the real format tag in the first
            // two bytes of its SubFormat GUID, after the 24-byte base header.
            if tag == 0xFFFE && body.len() >= 26 {
                tag = le_u16(&body[24..26]);
            }
            fmt = Some((tag, ch, rate, bits));
        } else if id == b"data" {
            data = Some(body);
        }
        let advance = 8usize.saturating_add(size).saturating_add(size & 1);
        at = at.saturating_add(advance);
    }
    let (tag, channels, rate, bits) = fmt.ok_or_else(|| "WAV has no fmt chunk".to_string())?;
    let data = data.ok_or_else(|| "WAV has no data chunk".to_string())?;
    if channels == 0 {
        return Err("WAV has no channels".into());
    }
    if rate == 0 {
        return Err("WAV has no sample rate".into());
    }
    let ok_format = matches!(
        (tag, bits),
        (1, 8) | (1, 16) | (1, 24) | (1, 32) | (3, 32) | (3, 64)
    );
    if !ok_format {
        return Err(format!("Unsupported WAV format ({tag}, {bits}-bit)"));
    }
    let bytes_per = (bits as usize).div_ceil(8);
    let block = channels.saturating_mul(bytes_per);
    if block == 0 {
        return Err("WAV has no sample width".into());
    }
    let frames = data.len() / block;
    if frames == 0 {
        return Err("WAV has no audio frames".into());
    }
    let keep = channels.min(2);
    let mut out = Vec::with_capacity(frames * keep);
    for i in 0..frames {
        let base = i * block;
        for c in 0..keep {
            let b = &data[base + c * bytes_per..base + (c + 1) * bytes_per];
            let v = match (tag, bits) {
                (1, 8) => (b[0] as f32 - 128.0) / 128.0,
                (1, 16) => i16::from_le_bytes([b[0], b[1]]) as f32 / 32_768.0,
                (1, 24) => {
                    let raw = (b[0] as i32) | ((b[1] as i32) << 8) | ((b[2] as i32) << 16);
                    (raw << 8 >> 8) as f32 / 8_388_608.0
                }
                (1, 32) => {
                    i32::from_le_bytes([b[0], b[1], b[2], b[3]]) as f32 / 2_147_483_648.0
                }
                (3, 32) => f32::from_le_bytes([b[0], b[1], b[2], b[3]]),
                (3, 64) => {
                    f64::from_le_bytes([b[0], b[1], b[2], b[3], b[4], b[5], b[6], b[7]]) as f32
                }
                _ => 0.0,
            };
            out.push(if v.is_finite() {
                v.clamp(-1.0, 1.0)
            } else {
                0.0
            });
        }
    }
    Ok(SampleAudio {
        name: String::new(),
        rate: rate as f64,
        ch: keep,
        data: out,
    })
}

fn mono_at(audio: &SampleAudio, frame: usize) -> f32 {
    if audio.ch == 0 {
        return 0.0;
    }
    let mut sum = 0.0f32;
    for c in 0..audio.ch {
        sum += audio.data.get(frame * audio.ch + c).copied().unwrap_or(0.0);
    }
    sum / audio.ch as f32
}

/// Attack points in a sample range, following the rise of a short RMS
/// envelope in decibels: the same detector as `detectTransients` in
/// `src/samples.ts`. The first point is always `start`; hits stay at least
/// 50 ms apart and move back to the quietest frame before the rise.
/// `sensitivity` is 0..1: a higher value finds more hits.
pub fn detect_transients(
    audio: &SampleAudio,
    start: usize,
    end: usize,
    sensitivity: f64,
) -> Vec<usize> {
    let frames = audio.frames();
    let from = start.min(end).min(frames);
    let to = start.max(end).min(frames);
    if to.saturating_sub(from) < 2 {
        return vec![from];
    }
    let rate = audio.rate.max(1.0);
    let window = ((rate / 200.0).round() as usize).max(16);
    if to - from < window * 3 {
        return vec![from];
    }
    let hop = (window / 2).max(1);
    let count = (to - from - window) / hop + 1;
    if count < 3 {
        return vec![from];
    }
    let mut energy = vec![0f32; count];
    for (w, e) in energy.iter_mut().enumerate() {
        let at = from + w * hop;
        let mut sum = 0f32;
        for i in at..(at + window).min(frames) {
            let v = mono_at(audio, i);
            sum += v * v;
        }
        let rms = (sum / window as f32).sqrt();
        *e = 20.0 * rms.max(1e-6).log10();
    }
    let mut rise = vec![0f32; count];
    for i in 1..count {
        rise[i] = (energy[i] - energy[i - 1]).max(0.0);
    }
    let sens = sensitivity.clamp(0.0, 1.0) as f32;
    let quiet = (1.0 - sens) * (1.0 - sens);
    let local_factor = 1.0 + 3.0 * quiet;
    let floor_db = 1.0 + 12.0 * quiet;
    let local_half = (((rate / 10.0) / hop as f64).round() as usize).max(2);
    let min_gap = ((rate / 20.0).round() as usize).max(1);
    let mut points = vec![from];
    let mut last = from;
    for i in 1..count.saturating_sub(1) {
        let value = rise[i];
        if value < floor_db {
            continue;
        }
        if value < rise[i - 1] || value < rise[i + 1] {
            continue;
        }
        let lo = i.saturating_sub(local_half);
        let hi = (i + local_half).min(count - 1);
        let mut local_sum = 0f32;
        let mut local_count = 0usize;
        for j in lo..=hi {
            local_sum += rise[j];
            local_count += 1;
        }
        if value < (local_sum / local_count.max(1) as f32) * local_factor {
            continue;
        }
        let hit = from + i * hop;
        if hit <= last + min_gap || hit >= to {
            continue;
        }
        let mut onset = hit;
        let mut quietest = f32::INFINITY;
        let search_from = hit.saturating_sub(window).max(last + 1).max(from);
        let step = (window / 32).max(1);
        let mut f = search_from;
        while f <= hit {
            let amp = mono_at(audio, f).abs();
            if amp < quietest {
                quietest = amp;
                onset = f;
            }
            f += step;
        }
        if onset <= last + min_gap / 2 {
            continue;
        }
        points.push(onset);
        last = onset;
        if points.len() >= 128 {
            break;
        }
    }
    points
}

/// Divide a frame range into playable spans. Equal mode uses `count` spans;
/// transient mode follows the detected attacks. The spans cover the range
/// exactly, in order, with no gaps or overlaps.
pub fn plan_slices(
    audio: &SampleAudio,
    start: usize,
    end: usize,
    transient: bool,
    count: usize,
    sensitivity: f64,
) -> Vec<(usize, usize)> {
    let frames = audio.frames();
    let a = start.min(end).min(frames);
    let b = start.max(end).min(frames);
    if b <= a + 1 {
        return Vec::new();
    }
    let mut bounds = if transient {
        let mut v = detect_transients(audio, a, b, sensitivity);
        v.push(b);
        v
    } else {
        let n = count.clamp(2, 64);
        let mut v = vec![a];
        for i in 1..n {
            v.push(a + ((b - a) * i) / n);
        }
        v.push(b);
        v
    };
    bounds.sort_unstable();
    bounds.dedup();
    let mut out = Vec::new();
    for pair in bounds.windows(2) {
        if pair[1] > pair[0] {
            out.push((pair[0], pair[1]));
        }
    }
    out
}

#[cfg(test)]
mod tests {
    use super::*;

    fn ramp(frames: usize, ch: usize) -> SampleAudio {
        let mut data = Vec::with_capacity(frames * ch);
        for i in 0..frames {
            for c in 0..ch {
                data.push((i as f32 + c as f32 * 0.25) / 100.0);
            }
        }
        SampleAudio {
            name: "Ramp".into(),
            rate: 48_000.0,
            ch,
            data,
        }
    }

    #[test]
    fn base64_round_trips_every_length() {
        for len in 0..8 {
            let bytes: Vec<u8> = (0..len).map(|i| (i as u8 * 37 + 11) & 0xFF).collect();
            assert_eq!(b64_decode(&b64_encode(&bytes)), bytes);
        }
        // Whitespace and a missing pad run are tolerated.
        assert_eq!(b64_decode(" QUJD\n"), b"ABC");
        assert_eq!(b64_decode("QQ"), b"A");
    }

    #[test]
    fn sample_bank_entry_round_trips_float_frames() {
        let audio = ramp(7, 2);
        let v = store_sample(&json!({ "name": "Kept", "extra": 1 }), &audio);
        assert_eq!(v["name"], "Kept");
        assert_eq!(v["ch"], 2);
        assert_eq!(v["rate"], 48_000.0);
        assert_eq!(v["extra"], 1);
        let back = decode_sample(&v).unwrap();
        assert_eq!(back.frames(), 7);
        assert_eq!(back.ch, 2);
        assert_eq!(back.data, audio.data);
        assert!(decode_sample(&json!({ "d": "" })).is_none());
    }

    fn wav_bytes(tag: u16, bits: u16, ch: u16, rate: u32, data: &[u8]) -> Vec<u8> {
        let block = ch * bits.div_ceil(8);
        let mut out = Vec::new();
        out.extend_from_slice(b"RIFF");
        out.extend_from_slice(&(36u32 + data.len() as u32).to_le_bytes());
        out.extend_from_slice(b"WAVE");
        out.extend_from_slice(b"fmt ");
        out.extend_from_slice(&16u32.to_le_bytes());
        out.extend_from_slice(&tag.to_le_bytes());
        out.extend_from_slice(&ch.to_le_bytes());
        out.extend_from_slice(&rate.to_le_bytes());
        out.extend_from_slice(&(rate * block as u32).to_le_bytes());
        out.extend_from_slice(&(block as u16).to_le_bytes());
        out.extend_from_slice(&bits.to_le_bytes());
        out.extend_from_slice(b"data");
        out.extend_from_slice(&(data.len() as u32).to_le_bytes());
        out.extend_from_slice(data);
        out
    }

    #[test]
    fn wav_reader_decodes_pcm_and_float() {
        // 16-bit stereo: two frames.
        let mut pcm = Vec::new();
        for v in [0i16, 32767, -32768, 16384] {
            pcm.extend_from_slice(&v.to_le_bytes());
        }
        let wav = wav_bytes(1, 16, 2, 44_100, &pcm);
        let a = decode_wav(&wav).unwrap();
        assert_eq!((a.rate, a.ch, a.frames()), (44_100.0, 2, 2));
        assert!((a.data[0]).abs() < 1e-6);
        assert!((a.data[1] - 0.99997).abs() < 1e-3);
        assert_eq!(a.data[2], -1.0);
        assert!((a.data[3] - 0.5).abs() < 1e-6);

        // 24-bit little-endian mono: 0x7FFFFF is full scale.
        let raw24 = [0x00u8, 0x00, 0x80, 0xFF, 0xFF, 0x7F];
        let a = decode_wav(&wav_bytes(1, 24, 1, 48_000, &raw24)).unwrap();
        assert_eq!(a.frames(), 2);
        assert!((a.data[0] + 1.0).abs() < 1e-6);
        assert!((a.data[1] - 1.0).abs() < 1e-6);

        // 32-bit float stereo.
        let mut flt = Vec::new();
        for v in [0.25f32, -0.5] {
            flt.extend_from_slice(&v.to_le_bytes());
        }
        let a = decode_wav(&wav_bytes(3, 32, 2, 96_000, &flt)).unwrap();
        assert_eq!(a.data, vec![0.25, -0.5]);
        assert_eq!(a.rate, 96_000.0);

        assert!(decode_wav(b"not a wav").is_err());
        assert!(decode_wav(&wav_bytes(1, 16, 2, 48_000, &[])).is_err());
    }

    #[test]
    fn waveform_edits_change_only_what_they_name() {
        let mut a = ramp(10, 1);
        assert!(a.fade(2, 6, true));
        assert!((a.data[2] - 0.02).abs() < 1e-6);
        assert!((a.data[3] - 0.03 * 2.0 / 3.0).abs() < 1e-6);
        assert!(a.data[5].abs() < 1e-6);
        assert!((a.data[6] - 0.06).abs() < 1e-6);
        assert!(a.fade(0, 2, false));
        assert_eq!(a.data[0], 0.0);
        assert!((a.data[1] - 0.01).abs() < 1e-6);

        let mut a = ramp(10, 2);
        assert!(a.trim(2, 5));
        assert_eq!(a.frames(), 3);
        assert!((a.data[0] - 0.02).abs() < 1e-6);
        assert!((a.data[1] - 0.0225).abs() < 1e-6);
        assert!((a.data[4] - 0.04).abs() < 1e-6);

        let mut a = ramp(5, 2);
        assert!(a.normalize());
        assert!((a.peak() - 0.99).abs() < 1e-4);
        assert!(a.gain_db(-6.0));
        assert!((a.peak() - 0.99 * 0.501187).abs() < 1e-3);

        let mut a = SampleAudio {
            name: "test".into(),
            rate: 1000.0,
            ch: 2,
            data: vec![1.0, 2.0, 3.0, 4.0, 5.0, 6.0],
        };
        assert!(a.reverse());
        assert_eq!(a.data, vec![5.0, 6.0, 3.0, 4.0, 1.0, 2.0]);
        assert!(a.mono());
        assert_eq!(a.ch, 1);
        assert_eq!(a.data, vec![5.5, 3.5, 1.5]);
        assert!(!a.mono());
        assert!(!a.trim(2, 2));
        assert!(!a.fade(0, 1, true));
    }

    #[test]
    fn slice_planning_covers_the_range_by_count_or_by_attacks() {
        let audio = ramp(480, 1);
        let equal = plan_slices(&audio, 0, 480, false, 4, 0.5);
        assert_eq!(equal, vec![(0, 120), (120, 240), (240, 360), (360, 480)]);
        // Two silent gaps between three loud bursts; each burst starts a slice.
        let mut hits = SampleAudio {
            name: "hits".into(),
            rate: 48_000.0,
            ch: 1,
            data: vec![0.0; 48_000],
        };
        for start in [2400usize, 12_000, 24_000, 36_000] {
            for i in start..start + 400 {
                hits.data[i] = if i % 2 == 0 { 0.9 } else { -0.9 };
            }
        }
        let spans = plan_slices(&hits, 0, 48_000, true, 8, 0.5);
        assert!(spans.len() >= 3, "found {} slices", spans.len());
        assert_eq!(spans.first().unwrap().0, 0);
        assert_eq!(spans.last().unwrap().1, 48_000);
        for pair in spans.windows(2) {
            assert_eq!(pair[0].1, pair[1].0);
        }
        // Too short to slice.
        assert!(plan_slices(&audio, 10, 11, false, 4, 0.5).is_empty());
    }

    #[test]
    fn minmax_reads_a_column() {
        let a = ramp(100, 2);
        let (lo, hi) = a.minmax(0, 100).unwrap();
        assert!((lo - 0.0).abs() < 1e-6);
        assert!((hi - 0.9925).abs() < 1e-6);
        assert!(a.minmax(50, 70).is_some());
        assert!(a.minmax(200, 300).is_none());
    }
}
