//! Peak level meters for a chain's input and output.
//!
//! Each side records with `pw-record` as a passive stream, so it never keeps a
//! device awake, and reads the samples it writes to a pipe. Only peaks are
//! kept: the highest sample per channel since the last look, the highest since
//! the last reset, and how many samples reached full scale.

use crate::host;
use crate::pipewire::Tap;
use std::io::Read;
use std::process::{Child, Stdio};
use std::sync::{Arc, Mutex};
use std::thread;

/// Samples at or above this reach full scale, and are clipped when they are
/// converted for the device.
const FULL_SCALE: f32 = 1.0;

#[derive(Default)]
struct Levels {
    /// Highest |sample| per channel since the last `take`.
    recent: Vec<f32>,
    /// Samples at or above full scale since the last `take`.
    overs: u64,
    ended: bool,
}

impl Levels {
    fn add(&mut self, frame: &[f32]) {
        if self.recent.len() < frame.len() {
            self.recent.resize(frame.len(), 0.0);
        }
        for (r, &s) in self.recent.iter_mut().zip(frame) {
            let a = s.abs();
            if !a.is_finite() {
                continue;
            }
            *r = r.max(a);
            if a >= FULL_SCALE {
                self.overs += 1;
            }
        }
    }
}

/// One running recorder.
pub struct Recorder {
    child: Child,
    levels: Arc<Mutex<Levels>>,
    pub tap: Tap,
}

/// Levels since the last `take`: peaks per channel in dBFS, and how many
/// samples reached full scale.
pub struct Reading {
    pub recent: Vec<f64>,
    pub overs: u64,
}

pub fn db(v: f32) -> f64 {
    if v > 0.0 { 20.0 * f64::from(v).log10() } else { -120.0 }
}

/// Reads interleaved f32 samples, skipping a WAV header if the recorder
/// writes one.
fn read_samples(mut input: impl Read, channels: usize, levels: &Mutex<Levels>) {
    let mut buf = vec![0u8; 4096 * 4 * channels];
    let mut pending: Vec<u8> = Vec::new();
    let mut header_checked = false;
    loop {
        let n = match input.read(&mut buf) {
            Ok(0) | Err(_) => break,
            Ok(n) => n,
        };
        pending.extend_from_slice(&buf[..n]);
        if !header_checked {
            if pending.len() < 12 {
                continue;
            }
            if &pending[..4] == b"RIFF" {
                // Skip chunks up to and including the "data" chunk header.
                let mut pos = 12;
                let mut found = None;
                while pos + 8 <= pending.len() {
                    let size = u32::from_le_bytes(pending[pos + 4..pos + 8].try_into().unwrap()) as usize;
                    if &pending[pos..pos + 4] == b"data" {
                        found = Some(pos + 8);
                        break;
                    }
                    pos += 8 + size;
                }
                match found {
                    Some(start) => {
                        pending.drain(..start);
                    }
                    None if pending.len() < 4096 => continue,
                    None => break,
                }
            }
            header_checked = true;
        }
        let frame_bytes = 4 * channels;
        let whole = pending.len() / frame_bytes * frame_bytes;
        if whole == 0 {
            continue;
        }
        {
            let mut l = levels.lock().unwrap();
            let mut frame = vec![0f32; channels];
            for chunk in pending[..whole].chunks_exact(frame_bytes) {
                for (f, b) in frame.iter_mut().zip(chunk.chunks_exact(4)) {
                    *f = f32::from_le_bytes(b.try_into().unwrap());
                }
                l.add(&frame);
            }
        }
        pending.drain(..whole);
    }
    levels.lock().unwrap().ended = true;
}

impl Recorder {
    pub fn start(tap: &Tap, channels: usize, role: &str) -> Result<Self, String> {
        let props = format!(
            "{{ node.name = \"pwfx-meter-{role}\" node.description = \"pwfx level meter\" media.name = \"pwfx level meter\" \
             application.name = \"pwfx\" node.passive = true node.dont-reconnect = true stream.capture.sink = {} }}",
            tap.monitor
        );
        let mut child = host::command_tied("pw-record")
            .args(["--target", &tap.node, "-P", &props, "--format", "f32", "--rate", "48000"])
            .args(["--channels", &channels.to_string(), "--latency", "20ms", "-"])
            .stdin(Stdio::null())
            .stdout(Stdio::piped())
            .stderr(Stdio::null())
            .spawn()
            .map_err(|e| format!("Could not start pw-record: {e}"))?;
        let stdout = child.stdout.take().ok_or("pw-record has no output")?;
        let levels = Arc::new(Mutex::new(Levels::default()));
        let l = levels.clone();
        thread::spawn(move || read_samples(stdout, channels, &l));
        Ok(Recorder { child, levels, tap: tap.clone() })
    }

    /// Levels since the last call.
    pub fn take(&mut self) -> Reading {
        let mut l = self.levels.lock().unwrap();
        let recent = l.recent.iter().map(|&v| db(v)).collect();
        l.recent.iter_mut().for_each(|v| *v = 0.0);
        let overs = std::mem::take(&mut l.overs);
        Reading { recent, overs }
    }

    /// Whether the recorder stopped, for example because its device went away.
    pub fn ended(&mut self) -> bool {
        self.levels.lock().unwrap().ended || matches!(self.child.try_wait(), Ok(Some(_)))
    }
}

impl Drop for Recorder {
    fn drop(&mut self) {
        let _ = self.child.kill();
        let _ = self.child.wait();
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn bytes(samples: &[f32]) -> Vec<u8> {
        samples.iter().flat_map(|s| s.to_le_bytes()).collect()
    }

    #[test]
    fn raw_samples() {
        let l = Mutex::new(Levels::default());
        read_samples(&bytes(&[0.5, -0.25, -1.2, 0.1, 0.0, 0.9])[..], 2, &l);
        let l = l.lock().unwrap();
        assert_eq!(l.recent, vec![1.2, 0.9]);
        assert_eq!(l.overs, 1);
        assert!(l.ended);
    }

    #[test]
    fn wav_header_is_skipped() {
        let mut wav = b"RIFF\0\0\0\0WAVEfmt ".to_vec();
        wav.extend_from_slice(&16u32.to_le_bytes());
        wav.extend_from_slice(&[0u8; 16]);
        wav.extend_from_slice(b"data");
        wav.extend_from_slice(&0u32.to_le_bytes());
        wav.extend(bytes(&[0.25, 0.5]));
        let l = Mutex::new(Levels::default());
        read_samples(&wav[..], 2, &l);
        assert_eq!(l.lock().unwrap().recent, vec![0.25, 0.5]);
    }

    #[test]
    fn decibels() {
        assert_eq!(db(1.0), 0.0);
        assert!((db(0.5) + 6.02).abs() < 0.01);
        assert_eq!(db(0.0), -120.0);
    }
}

/// A meter on one chain: what it records, and the totals since the last reset.
#[derive(Default)]
pub struct Side {
    pub recorder: Option<Recorder>,
    /// Highest peak since the last reset, in dBFS.
    pub max: f64,
    pub overs: u64,
}

impl Side {
    pub fn poll(&mut self) -> Vec<f64> {
        let Some(r) = self.recorder.as_mut() else { return Vec::new() };
        let reading = r.take();
        for &v in &reading.recent {
            self.max = self.max.max(v);
        }
        self.overs += reading.overs;
        reading.recent
    }

    pub fn reset(&mut self) {
        self.max = -120.0;
        self.overs = 0;
    }
}

pub struct ChainMeter {
    pub chain_id: String,
    pub input: Side,
    pub output: Side,
    pub next_try: std::time::Instant,
}

impl ChainMeter {
    pub fn new(chain_id: &str) -> Self {
        let mut m = ChainMeter {
            chain_id: chain_id.to_string(),
            input: Side::default(),
            output: Side::default(),
            next_try: std::time::Instant::now(),
        };
        m.input.reset();
        m.output.reset();
        m
    }
}
