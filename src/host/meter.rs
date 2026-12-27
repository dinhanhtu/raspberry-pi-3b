// What the wired output is playing, as two levels.
//
// The delay stage already holds every frame that reaches the card, so the
// meter reads there, after the delay and the level: the needle moves when the
// speakers do, not when MPD decoded the sample. With the wired speaker switched
// off the stage meters MPD's stream as it arrives, so a Bluetooth speaker played
// alone still moves it. Audio that never passes the stage and the wired path
// (Bluetooth outputs of an AirPlay session) is not metered.
//
// A phone asks a few times a second, and a chunk is a few dozen milliseconds,
// so an answer covers every chunk since the one the phone saw last: a peak
// between two asks is still reported, and nothing is counted twice.

use std::collections::VecDeque;
use std::sync::Mutex;

use crate::host::shape::FRAME;

/// Chunks kept. A phone that was away longer than this misses the oldest.
const KEEP: usize = 64;

/// One chunk's levels per channel, in sample units (0..=32768).
#[derive(Clone, Copy, Debug, Default, PartialEq)]
struct Chunk {
    peak: [u16; 2],
    mean_square: [f64; 2],
}

/// What the phone is told: the newest chunk it has now seen, and the loudest
/// peak and the energy-averaged RMS over the chunks it had not seen.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub struct Reading {
    pub seq: u64,
    pub peak: [u16; 2],
    pub rms: [u16; 2],
}

/// The counter and the recent chunks. The process has one, behind [`record`]
/// and [`since`]; a test makes its own so the shared counter cannot move under it.
struct Meter {
    seq: u64,
    chunks: VecDeque<(u64, Chunk)>,
}

static METER: Mutex<Meter> = Mutex::new(Meter::new());

fn measure(bytes: &[u8]) -> Option<Chunk> {
    let frames = bytes.len() / FRAME;
    if frames == 0 {
        return None;
    }
    let mut chunk = Chunk::default();
    for frame in bytes.chunks_exact(FRAME) {
        for channel in 0..2 {
            let at = channel * 2;
            let sample = i16::from_le_bytes([frame[at], frame[at + 1]]);
            let size = sample.unsigned_abs();
            chunk.peak[channel] = chunk.peak[channel].max(size);
            chunk.mean_square[channel] += f64::from(size) * f64::from(size);
        }
    }
    for square in &mut chunk.mean_square {
        *square /= frames as f64;
    }
    Some(chunk)
}

impl Meter {
    const fn new() -> Meter {
        Meter {
            seq: 0,
            chunks: VecDeque::new(),
        }
    }

    fn record(&mut self, bytes: &[u8]) {
        let Some(chunk) = measure(bytes) else {
            return;
        };
        self.seq += 1;
        self.chunks.push_back((self.seq, chunk));
        while self.chunks.len() > KEEP {
            self.chunks.pop_front();
        }
    }

    fn since(&self, since: u64) -> Reading {
        // A `since` from before a restart of this process is ahead of the
        // counter, and means "from the start".
        let since = if since > self.seq { 0 } else { since };
        let mut peak = [0u16; 2];
        let mut sum = [0f64; 2];
        let mut count = 0u32;
        for (_, chunk) in self.chunks.iter().filter(|(seq, _)| *seq > since) {
            count += 1;
            for channel in 0..2 {
                peak[channel] = peak[channel].max(chunk.peak[channel]);
                sum[channel] += chunk.mean_square[channel];
            }
        }
        let rms = if count == 0 {
            [0; 2]
        } else {
            sum.map(|total| (total / f64::from(count)).sqrt() as u16)
        };
        Reading {
            seq: self.seq,
            peak,
            rms,
        }
    }
}

/// Note the S16_LE stereo frames the card is about to get (the spectrum listens at the same spot).
pub fn record(bytes: &[u8]) {
    super::spectrum::record(bytes);
    METER.lock().expect("meter lock").record(bytes);
}

/// Everything after `since`.
pub fn since(since: u64) -> Reading {
    METER.lock().expect("meter lock").since(since)
}

#[cfg(test)]
mod tests {
    use super::*;

    fn frames(left: i16, right: i16, count: usize) -> Vec<u8> {
        let mut out = Vec::new();
        for _ in 0..count {
            out.extend(left.to_le_bytes());
            out.extend(right.to_le_bytes());
        }
        out
    }

    #[test]
    fn each_channel_is_measured_on_its_own() {
        let chunk = measure(&frames(1000, -4000, 8)).expect("frames");
        assert_eq!(chunk.peak, [1000, 4000]);
        assert_eq!(chunk.mean_square, [1_000_000.0, 16_000_000.0]);
    }

    #[test]
    fn the_most_negative_sample_does_not_overflow() {
        let chunk = measure(&frames(i16::MIN, 0, 1)).expect("frames");
        assert_eq!(chunk.peak[0], 32768);
    }

    #[test]
    fn a_run_shorter_than_a_frame_is_nothing() {
        assert_eq!(measure(&[1, 2, 3]), None);
    }

    #[test]
    fn a_peak_between_two_asks_is_still_reported_and_not_twice() {
        let mut meter = Meter::new();
        meter.record(&frames(100, 100, 4));
        let seen = meter.since(0).seq;
        meter.record(&frames(30_000, 200, 4));
        meter.record(&frames(100, 100, 4));
        let reading = meter.since(seen);
        assert_eq!(reading.peak, [30_000, 200]);
        assert_eq!(reading.seq, seen + 2);
        let quiet = meter.since(reading.seq);
        assert_eq!((quiet.peak, quiet.rms), ([0; 2], [0; 2]));
        assert_eq!(quiet.seq, reading.seq, "silence keeps the counter");
    }

    #[test]
    fn rms_is_the_energy_average_of_the_chunks_not_their_peak() {
        let mut meter = Meter::new();
        meter.record(&frames(0, 0, 4));
        meter.record(&frames(2000, 2000, 4));
        // sqrt((0 + 2000^2) / 2)
        assert_eq!(meter.since(0).rms, [1414, 1414]);
    }

    #[test]
    fn a_counter_from_before_a_restart_reads_from_the_start() {
        let mut meter = Meter::new();
        meter.record(&frames(500, 500, 4));
        assert_eq!(meter.since(u64::MAX).peak, [500, 500]);
    }

    #[test]
    fn only_the_newest_chunks_are_kept() {
        let mut meter = Meter::new();
        for _ in 0..KEEP + 10 {
            meter.record(&frames(1, 1, 1));
        }
        assert_eq!(meter.chunks.len(), KEEP);
    }
}
