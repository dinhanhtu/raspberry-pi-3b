// What the wired output is playing, as a spectrum.
//
// It listens where the level meter does, keeps the newest 2048 frames as mono,
// and turns them into log-spaced bands only when a phone asks: nobody asking
// costs a mix-down, and the audio thread never waits on the transform.
//
// The wire carries amplitude in sample units (a full-scale sine reads 32768 in
// its band), as the meter's do; the dB scale and any tilt belong to the screen.

use std::sync::{LazyLock, Mutex};
use std::time::{Duration, Instant};

use crate::host::fft::{fft, hann, twiddles};
use crate::host::shape::FRAME;

pub const BANDS: usize = 24;
/// 46 ms at 44.1 kHz: bins 21.5 Hz apart, fine enough to tell the low bands apart.
const WINDOW: usize = 2048;
const RATE: f32 = 44_100.0;
const LOW_HZ: f32 = 40.0;
const HIGH_HZ: f32 = 16_000.0;
/// Older audio is not "now": stopped music reads as silence, not its last sound.
const STALE: Duration = Duration::from_millis(250);

#[derive(Clone, Copy, Debug, PartialEq, Eq, serde::Serialize)]
pub struct Reading {
    pub bands: [u16; BANDS],
}

/// The newest mono frames in a ring, and when they arrived.
struct Tail {
    samples: [i16; WINDOW],
    head: usize,
    at: Option<Instant>,
}

static TAIL: Mutex<Tail> = Mutex::new(Tail::new());

impl Tail {
    const fn new() -> Tail {
        Tail {
            samples: [0; WINDOW],
            head: 0,
            at: None,
        }
    }

    fn push(&mut self, bytes: &[u8], now: Instant) {
        // A chunk longer than the window only needs its end.
        let keep = (bytes.len() / FRAME).min(WINDOW) * FRAME;
        for frame in bytes[bytes.len() - bytes.len() % FRAME - keep..][..keep].chunks_exact(FRAME) {
            let left = i32::from(i16::from_le_bytes([frame[0], frame[1]]));
            let right = i32::from(i16::from_le_bytes([frame[2], frame[3]]));
            self.samples[self.head] = ((left + right) / 2) as i16;
            self.head = (self.head + 1) % WINDOW;
        }
        if keep > 0 {
            self.at = Some(now);
        }
    }

    /// Oldest first, or nothing if the sound has stopped.
    fn window(&self, now: Instant) -> Option<Vec<f32>> {
        let at = self.at?;
        if now.duration_since(at) > STALE {
            return None;
        }
        let (newer, older) = self.samples.split_at(self.head);
        Some(older.iter().chain(newer).map(|&s| f32::from(s)).collect())
    }
}

/// What does not change between asks: the taper, the transform's twiddles, and which bins each band covers.
struct Plan {
    taper: Vec<f32>,
    twiddle: Vec<(f32, f32)>,
    bins: [(usize, usize); BANDS],
}

static PLAN: LazyLock<Plan> = LazyLock::new(Plan::new);

impl Plan {
    fn new() -> Plan {
        let taper = hann(WINDOW);
        let twiddle = twiddles(WINDOW);
        let resolution = RATE / WINDOW as f32;
        let edge = |i: usize| LOW_HZ * (HIGH_HZ / LOW_HZ).powf(i as f32 / BANDS as f32);
        let mut bins = [(0, 0); BANDS];
        for (i, range) in bins.iter_mut().enumerate() {
            let lo = (edge(i) / resolution) as usize;
            // The lowest bands are narrower than a bin: they share it rather than read nothing.
            let hi = ((edge(i + 1) / resolution).ceil() as usize).max(lo + 1);
            *range = (lo, hi.min(WINDOW / 2));
        }
        Plan {
            taper,
            twiddle,
            bins,
        }
    }

    fn analyse(&self, window: &[f32]) -> [u16; BANDS] {
        let mut re: Vec<f32> = window.iter().zip(&self.taper).map(|(s, w)| s * w).collect();
        let mut im = vec![0.0; WINDOW];
        fft(&mut re, &mut im, &self.twiddle);
        // 2/sum(taper) makes a sine of amplitude A read A in its bin.
        let scale = 2.0 / (WINDOW as f32 / 2.0);
        let mut out = [0u16; BANDS];
        for (value, &(lo, hi)) in out.iter_mut().zip(&self.bins) {
            let loudest = (lo..hi).map(|k| re[k].hypot(im[k])).fold(0.0f32, f32::max);
            *value = (loudest * scale).min(32768.0) as u16;
        }
        out
    }
}

/// Note the S16_LE stereo frames the card is about to get.
pub fn record(bytes: &[u8]) {
    TAIL.lock()
        .expect("spectrum lock")
        .push(bytes, Instant::now());
}

/// The bands of the last few tens of milliseconds, all zero if nothing has played lately.
pub fn read() -> Reading {
    let window = TAIL.lock().expect("spectrum lock").window(Instant::now());
    Reading {
        bands: window.map_or([0; BANDS], |w| PLAN.analyse(&w)),
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::f32::consts::PI;

    fn tone(hz: f32, amplitude: f32, frames: usize) -> Vec<u8> {
        (0..frames)
            .flat_map(|i| {
                let s = (amplitude * (2.0 * PI * hz * i as f32 / RATE).sin()) as i16;
                let b = s.to_le_bytes();
                [b[0], b[1], b[0], b[1]]
            })
            .collect()
    }

    fn analysed(bytes: &[u8]) -> [u16; BANDS] {
        let now = Instant::now();
        let mut tail = Tail::new();
        tail.push(bytes, now);
        PLAN.analyse(&tail.window(now).expect("fresh"))
    }

    #[test]
    fn a_tone_lights_its_own_band_at_about_its_amplitude() {
        let bands = analysed(&tone(1000.0, 16384.0, 4096));
        let top = (0..BANDS).max_by_key(|&i| bands[i]).expect("bands");
        let bin = (1000.0 / (RATE / WINDOW as f32)).round() as usize;
        let (lo, hi) = PLAN.bins[top];
        assert!(
            (lo..hi).contains(&bin),
            "band {top} is bins {lo}..{hi}, not {bin}"
        );
        // The taper scallops a tone between two bins by up to 1.4 dB.
        assert!((13_900..=16_500).contains(&bands[top]), "{}", bands[top]);
        let far = bands[top.saturating_sub(5)].max(bands[(top + 5).min(BANDS - 1)]);
        assert!(far < bands[top] / 10, "{bands:?}");
    }

    #[test]
    fn silence_and_stopped_music_read_as_zeros() {
        assert_eq!(analysed(&vec![0u8; 8192]), [0; BANDS]);
        let now = Instant::now();
        let mut tail = Tail::new();
        assert!(tail.window(now).is_none());
        tail.push(&tone(440.0, 8000.0, 512), now);
        assert!(tail.window(now + STALE / 2).is_some());
        assert!(
            tail.window(now + STALE * 2).is_none(),
            "an old window is not now"
        );
    }

    #[test]
    fn a_long_chunk_leaves_only_its_end() {
        let mut loud_then_quiet = tone(1000.0, 20000.0, 3000);
        loud_then_quiet.extend(vec![0u8; WINDOW * FRAME]);
        assert_eq!(analysed(&loud_then_quiet), [0; BANDS]);
    }

    #[test]
    fn every_band_reads_at_least_one_bin_and_they_climb() {
        let mut before = 0;
        for &(lo, hi) in &PLAN.bins {
            assert!(hi > lo && lo >= before, "{lo}..{hi} after {before}");
            before = lo;
        }
        assert!(PLAN.bins[BANDS - 1].1 <= WINDOW / 2);
    }
}
