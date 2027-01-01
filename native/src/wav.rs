use std::fs::File;
use std::io::{BufWriter, Result, Write};
use std::path::Path;

pub fn write_stereo_16(path: &Path, sr: u32, left: &[f32], right: &[f32]) -> Result<()> {
    let mut w = BufWriter::new(File::create(path)?);
    w.write_all(&stereo_16_bytes(sr, left, right))?;
    w.flush()
}

/// Write mono 16-bit PCM as a RIFF/WAVE file. Microphone takes use this so a
/// long recording stays half the size of a duplicated stereo file.
pub fn write_mono_16(path: &Path, sr: u32, pcm: &[f32]) -> Result<()> {
    let mut w = BufWriter::new(File::create(path)?);
    let data_size = (pcm.len() * 2) as u32;
    w.write_all(b"RIFF")?;
    w.write_all(&(36 + data_size).to_le_bytes())?;
    w.write_all(b"WAVE")?;
    w.write_all(b"fmt ")?;
    w.write_all(&16u32.to_le_bytes())?;
    w.write_all(&1u16.to_le_bytes())?;
    w.write_all(&1u16.to_le_bytes())?;
    w.write_all(&sr.to_le_bytes())?;
    w.write_all(&(sr * 2).to_le_bytes())?;
    w.write_all(&2u16.to_le_bytes())?;
    w.write_all(&16u16.to_le_bytes())?;
    w.write_all(b"data")?;
    w.write_all(&data_size.to_le_bytes())?;
    for s in pcm {
        let v = s.clamp(-1.0, 1.0);
        w.write_all(&((v * 32767.0) as i16).to_le_bytes())?;
    }
    w.flush()
}

/// The same rendering as `write_stereo_16`, in memory: a bounce goes back to the
/// UI over the socket rather than through a file.
pub fn stereo_16_bytes(sr: u32, left: &[f32], right: &[f32]) -> Vec<u8> {
    let frames = left.len().min(right.len());
    let data_size = (frames * 4) as u32;
    let mut out = Vec::with_capacity(44 + data_size as usize);

    out.extend_from_slice(b"RIFF");
    out.extend_from_slice(&(36 + data_size).to_le_bytes());
    out.extend_from_slice(b"WAVE");
    out.extend_from_slice(b"fmt ");
    out.extend_from_slice(&16u32.to_le_bytes());
    out.extend_from_slice(&1u16.to_le_bytes());
    out.extend_from_slice(&2u16.to_le_bytes());
    out.extend_from_slice(&sr.to_le_bytes());
    out.extend_from_slice(&(sr * 4).to_le_bytes());
    out.extend_from_slice(&4u16.to_le_bytes());
    out.extend_from_slice(&16u16.to_le_bytes());
    out.extend_from_slice(b"data");
    out.extend_from_slice(&data_size.to_le_bytes());

    for i in 0..frames {
        for s in [left[i], right[i]] {
            let v = s.clamp(-1.0, 1.0);
            out.extend_from_slice(&((v * 32767.0) as i16).to_le_bytes());
        }
    }
    out
}
