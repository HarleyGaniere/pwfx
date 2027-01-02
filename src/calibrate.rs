//! Pink noise for calibrating a volume cap against a sound level meter.
//!
//! The noise is played straight to the device a chain plays to, at a known
//! level; the listener reads their meter in dB(A), and the difference between
//! that and the level LSP Autogain would measure for the noise is the chain's
//! calibration.

use std::path::PathBuf;
use std::process::Child;

use crate::{host, pipewire};

pub const RATE: u32 = 48_000;
pub const SECONDS: u32 = 60;

/// What LSP Autogain, set to A-weighting, reads for this noise playing in
/// both channels, relative to its RMS level in each channel. Measured: Autogain
/// adds the A-weighted power of the channels, less 1.1 dB, and the A-weighted
/// level of this pink noise is 4.35 dB under its RMS level.
pub const READING_OFFSET_DB: f64 = -2.45;

/// The Autogain reading for noise played at `level` dBFS RMS.
pub fn reading(level: f64) -> f64 {
    level + READING_OFFSET_DB
}

/// Pink noise (Paul Kellet's filter) at `level` dBFS RMS, the same in both
/// channels, as a 16-bit stereo WAV file.
pub fn pink_wav(level: f64, seconds: u32) -> Vec<u8> {
    let n = (RATE * seconds) as usize;
    let mut seed: u64 = 0x9E37_79B9_7F4A_7C15;
    let mut white = move || {
        seed ^= seed << 13;
        seed ^= seed >> 7;
        seed ^= seed << 17;
        (seed >> 11) as f64 / (1u64 << 53) as f64 * 2.0 - 1.0
    };
    let mut b = [0.0f64; 7];
    let mut x: Vec<f64> = (0..n)
        .map(|_| {
            let w = white();
            b[0] = 0.99886 * b[0] + w * 0.0555179;
            b[1] = 0.99332 * b[1] + w * 0.0750759;
            b[2] = 0.96900 * b[2] + w * 0.1538520;
            b[3] = 0.86650 * b[3] + w * 0.3104856;
            b[4] = 0.55000 * b[4] + w * 0.5329522;
            b[5] = -0.7616 * b[5] - w * 0.0168980;
            let out = b.iter().sum::<f64>() + w * 0.5362;
            b[6] = w * 0.115926;
            out
        })
        .collect();
    let mean = x.iter().sum::<f64>() / n as f64;
    let rms = (x.iter().map(|v| (v - mean).powi(2)).sum::<f64>() / n as f64).sqrt();
    let scale = 10f64.powf(level / 20.0) / rms;
    // Short fades, so starting and stopping don't click.
    let fade = (RATE / 20) as usize;
    for (i, v) in x.iter_mut().enumerate() {
        let edge = i.min(n - 1 - i);
        let f = if edge < fade { edge as f64 / fade as f64 } else { 1.0 };
        *v = (*v - mean) * scale * f;
    }
    let data = (n * 4) as u32;
    let mut out = Vec::with_capacity(44 + data as usize);
    out.extend_from_slice(b"RIFF");
    out.extend_from_slice(&(36 + data).to_le_bytes());
    out.extend_from_slice(b"WAVEfmt ");
    out.extend_from_slice(&16u32.to_le_bytes());
    out.extend_from_slice(&1u16.to_le_bytes());
    out.extend_from_slice(&2u16.to_le_bytes());
    out.extend_from_slice(&RATE.to_le_bytes());
    out.extend_from_slice(&(RATE * 4).to_le_bytes());
    out.extend_from_slice(&4u16.to_le_bytes());
    out.extend_from_slice(&16u16.to_le_bytes());
    out.extend_from_slice(b"data");
    out.extend_from_slice(&data.to_le_bytes());
    for v in x {
        let s = (v.clamp(-1.0, 1.0) * 32767.0).round() as i16;
        out.extend_from_slice(&s.to_le_bytes());
        out.extend_from_slice(&s.to_le_bytes());
    }
    out
}

/// A folder the host can read too, for the noise file in the Flatpak.
fn cache_dir() -> PathBuf {
    let base = std::env::var_os("XDG_CACHE_HOME")
        .map(PathBuf::from)
        .or_else(|| std::env::var_os("HOME").map(|h| PathBuf::from(h).join(".cache")))
        .unwrap_or_else(std::env::temp_dir);
    base.join("pwfx")
}

/// Calibration noise playing; stops when dropped.
pub struct Noise {
    child: Child,
    pub device: String,
}

impl Noise {
    /// Plays noise at `level` dBFS RMS to the device the running chain plays to.
    pub fn start(chain: &crate::model::Chain, level: f64) -> Result<Noise, String> {
        if !chain.is_output() {
            return Err("Calibration is for output chains.".into());
        }
        let (_, out) = pipewire::meter_taps(chain)?;
        let Some(out) = out else {
            return Err("The chain isn't playing to a device. Start the chain first.".into());
        };
        if !host::has("pw-play") {
            return Err("pw-play isn't installed. It comes with PipeWire's tools (pipewire-utils on Fedora).".into());
        }
        let dir = cache_dir();
        std::fs::create_dir_all(&dir).map_err(|e| format!("Could not create {}: {e}", dir.display()))?;
        let file = dir.join("calibration-noise.wav");
        crate::model::write_atomic(&file, &pink_wav(level, SECONDS))
            .map_err(|e| format!("Could not write {}: {e}", file.display()))?;
        let child = host::command_tied("pw-play")
            .arg("--target")
            .arg(&out.node)
            .arg("-P")
            .arg("{ node.name=pwfx-calibration node.description=\"pwfx calibration noise\" }")
            .arg(&file)
            .stdin(std::process::Stdio::null())
            .stdout(std::process::Stdio::null())
            .stderr(std::process::Stdio::null())
            .spawn()
            .map_err(|e| format!("Could not start pw-play: {e}"))?;
        Ok(Noise { child, device: out.label })
    }

    pub fn playing(&mut self) -> bool {
        matches!(self.child.try_wait(), Ok(None))
    }
}

impl Drop for Noise {
    fn drop(&mut self) {
        let _ = self.child.kill();
        let _ = self.child.wait();
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn noise_level() {
        let w = pink_wav(-30.0, 2);
        assert_eq!(&w[0..4], b"RIFF");
        assert_eq!(w.len(), 44 + 2 * RATE as usize * 4);
        // Left channel RMS, away from the fades.
        let s: Vec<f64> = w[44..]
            .chunks(4)
            .skip(RATE as usize / 4)
            .take(RATE as usize)
            .map(|c| i16::from_le_bytes([c[0], c[1]]) as f64 / 32767.0)
            .collect();
        let rms = 10.0 * (s.iter().map(|v| v * v).sum::<f64>() / s.len() as f64).log10();
        assert!((rms + 30.0).abs() < 0.5, "{rms}");
        assert_eq!(reading(-30.0), -32.45);
    }
}
