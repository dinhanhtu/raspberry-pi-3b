// AirPlay boost: gain for a sender whose volume slider has to sit near the top.
//
// AirPlay's own volume only ever attenuates, so a quiet source or speaker cannot
// be made louder from the iPad. The router adds the gain after the capture, for
// the card and every Bluetooth speaker alike, and a look-ahead limiter keeps the
// boosted peaks inside full scale: plain gain would clip, and a hard clip is
// what a loud master turns into at +10 dB.
//
// The limiter turns the gain down *before* a peak arrives, by delaying the audio
// a few milliseconds and looking at what is coming. Per frame: the gain a frame
// would need to stay under the ceiling; the lowest of those over the next
// `LOOKAHEAD` frames; that, allowed to recover only slowly; and the mean of the
// last `LOOKAHEAD` of that, so the gain slides instead of stepping. Every frame
// is inside the window of the `LOOKAHEAD` values averaged for it, so the average
// is never above what it needs - the ceiling holds, it is not approximated.

use std::collections::VecDeque;
use std::path::{Path, PathBuf};
use std::sync::OnceLock;
use std::sync::atomic::{AtomicUsize, Ordering};

use crate::host::shape::{FRAME, RATE};

pub struct Step {
    pub id: &'static str,
    pub label: &'static str,
    pub db: f32,
}

pub const STEPS: [Step; 4] = [
    Step {
        id: "off",
        label: "Off",
        db: 0.0,
    },
    Step {
        id: "6",
        label: "+6 dB",
        db: 6.0,
    },
    Step {
        id: "10",
        label: "+10 dB",
        db: 10.0,
    },
    Step {
        id: "14",
        label: "+14 dB",
        db: 14.0,
    },
];

/// Frames looked ahead (about 3 ms), which is also the delay the audio gets.
const LOOKAHEAD: usize = 128;
/// The loudest a boosted sample may be, as a fraction of full scale.
const CEILING: f32 = 0.98;
/// How long a reduction takes to give back all of itself.
const RELEASE_SECONDS: f32 = 0.15;

static CURRENT: AtomicUsize = AtomicUsize::new(0);
static FILE: OnceLock<PathBuf> = OnceLock::new();

fn index_of(id: &str) -> Option<usize> {
    STEPS.iter().position(|step| step.id == id)
}

/// Load the saved step; a missing or unknown file means Off.
pub fn start(file: &Path) {
    let saved = std::fs::read_to_string(file)
        .ok()
        .and_then(|text| index_of(text.trim()))
        .unwrap_or(0);
    CURRENT.store(saved, Ordering::Relaxed);
    let _ = FILE.set(file.to_path_buf());
}

pub fn current() -> &'static Step {
    &STEPS[CURRENT.load(Ordering::Relaxed).min(STEPS.len() - 1)]
}

pub fn set(id: &str) -> Result<(), String> {
    let index = index_of(id).ok_or_else(|| format!("no boost named {id:?}"))?;
    if let Some(path) = FILE.get() {
        if let Some(parent) = path.parent() {
            let _ = std::fs::create_dir_all(parent);
        }
        std::fs::write(path, STEPS[index].id)
            .map_err(|err| format!("{}: {err}", path.display()))?;
    }
    CURRENT.store(index, Ordering::Relaxed);
    Ok(())
}

/// Gain with a look-ahead limiter over S16_LE stereo frames. Output is the
/// input delayed by `LOOKAHEAD - 1` frames (the line starts as silence, so
/// every call returns as many bytes as it was given).
pub struct Limiter {
    delay: VecDeque<[i16; 2]>,
    /// The needed gain of the last frames, as a rising-index monotonic queue
    /// of `(index, value)`: its front is the window minimum.
    lows: VecDeque<(u64, f32)>,
    /// The released gains of the last `LOOKAHEAD` frames, and their sum.
    smooth: VecDeque<f32>,
    sum: f32,
    released: f32,
    seen: u64,
}

impl Default for Limiter {
    fn default() -> Limiter {
        Limiter {
            delay: std::iter::repeat_n([0, 0], LOOKAHEAD - 1).collect(),
            lows: VecDeque::new(),
            smooth: std::iter::repeat_n(1.0, LOOKAHEAD).collect(),
            sum: LOOKAHEAD as f32,
            released: 1.0,
            seen: 0,
        }
    }
}

impl Limiter {
    /// Back to silence; free while nothing has gone through (the Off state
    /// calls this on every pass).
    pub fn reset(&mut self) {
        if self.seen > 0 {
            *self = Limiter::default();
        }
    }

    /// `bytes` boosted by `gain` (linear), whole frames only.
    pub fn process(&mut self, bytes: &[u8], gain: f32) -> Vec<u8> {
        let release = 1.0 / (RELEASE_SECONDS * RATE as f32);
        let mut out = Vec::with_capacity(bytes.len());
        for frame in bytes.chunks_exact(FRAME) {
            let left = i16::from_le_bytes([frame[0], frame[1]]);
            let right = i16::from_le_bytes([frame[2], frame[3]]);
            let peak = f32::from(left).abs().max(f32::from(right).abs()) / 32768.0;
            let need = if peak * gain > CEILING {
                CEILING / (peak * gain)
            } else {
                1.0
            };

            while self.lows.back().is_some_and(|&(_, low)| low >= need) {
                self.lows.pop_back();
            }
            self.lows.push_back((self.seen, need));
            while self
                .lows
                .front()
                .is_some_and(|&(at, _)| at + LOOKAHEAD as u64 <= self.seen)
            {
                self.lows.pop_front();
            }
            self.seen += 1;
            let window_low = self.lows.front().map_or(1.0, |&(_, low)| low);

            self.released = window_low.min(self.released + release);
            self.sum += self.released - self.smooth.pop_front().unwrap_or(1.0);
            self.smooth.push_back(self.released);
            let applied = gain * self.sum / LOOKAHEAD as f32;

            self.delay.push_back([left, right]);
            let [l, r] = self.delay.pop_front().unwrap_or([0, 0]);
            for sample in [l, r] {
                let value = (f32::from(sample) * applied)
                    .round()
                    .clamp(f32::from(i16::MIN), f32::from(i16::MAX));
                out.extend_from_slice(&(value as i16).to_le_bytes());
            }
        }
        out
    }
}

/// Linear gain for a step in dB.
pub fn linear(db: f32) -> f32 {
    10f32.powf(db / 20.0)
}

#[cfg(test)]
mod tests {
    use super::*;

    fn tone(amplitude: f32, hz: f32, frames: usize) -> Vec<u8> {
        let mut out = Vec::new();
        for n in 0..frames {
            let phase = 2.0 * std::f32::consts::PI * hz * n as f32 / RATE as f32;
            let sample = (amplitude * 32767.0 * phase.sin()) as i16;
            out.extend_from_slice(&sample.to_le_bytes());
            out.extend_from_slice(&sample.to_le_bytes());
        }
        out
    }

    fn peak(bytes: &[u8]) -> i32 {
        bytes
            .chunks_exact(2)
            .map(|pair| i32::from(i16::from_le_bytes([pair[0], pair[1]])).abs())
            .max()
            .unwrap_or(0)
    }

    #[test]
    fn a_loud_signal_never_passes_the_ceiling() {
        let mut limiter = Limiter::default();
        let loud = tone(1.0, 220.0, 44_100);
        let out = limiter.process(&loud, linear(14.0));
        assert!(
            peak(&out) as f32 <= CEILING * 32768.0 + 1.0,
            "peak {}",
            peak(&out)
        );
        assert_eq!(out.len(), loud.len());
    }

    #[test]
    fn a_sudden_burst_after_quiet_is_caught_before_it_arrives() {
        let mut limiter = Limiter::default();
        let mut input = tone(0.02, 440.0, 8_000);
        input.extend(tone(1.0, 100.0, 4_000));
        let out = limiter.process(&input, linear(14.0));
        assert!(
            peak(&out) as f32 <= CEILING * 32768.0 + 1.0,
            "peak {}",
            peak(&out)
        );
    }

    #[test]
    fn a_quiet_signal_gets_exactly_the_gain_once_settled() {
        let mut limiter = Limiter::default();
        let quiet = tone(0.05, 440.0, 20_000);
        let out = limiter.process(&quiet, linear(6.0));
        let tail = &out[out.len() - 4_000..];
        let wanted = 0.05 * 32767.0 * linear(6.0);
        assert!(
            (peak(tail) as f32 - wanted).abs() < 2.0,
            "peak {}",
            peak(tail)
        );
    }

    #[test]
    fn a_split_stream_gives_the_same_bytes() {
        let input = tone(0.9, 330.0, 5_000);
        let whole = Limiter::default().process(&input, linear(10.0));
        let mut limiter = Limiter::default();
        let mut parts = Vec::new();
        for piece in input.chunks(FRAME * 333) {
            parts.extend(limiter.process(piece, linear(10.0)));
        }
        assert_eq!(whole, parts);
    }

    #[test]
    fn the_gain_recovers_after_a_peak() {
        let mut limiter = Limiter::default();
        let mut input = tone(1.0, 100.0, 2_000);
        input.extend(tone(0.05, 440.0, 30_000));
        let out = limiter.process(&input, linear(10.0));
        let tail = &out[out.len() - 4_000..];
        let wanted = 0.05 * 32767.0 * linear(10.0);
        assert!(
            (peak(tail) as f32 - wanted).abs() < 2.0,
            "peak {}",
            peak(tail)
        );
    }

    #[test]
    fn the_choices_are_off_first_and_look_up_by_id() {
        assert_eq!(STEPS[0].id, "off");
        assert_eq!(index_of("10"), Some(2));
        assert_eq!(index_of("11"), None);
    }
}
