// Gives audio that reached the stage in a burst back its own length of time.
//
// MPD hands its pipe output about a second and a half of audio at once, then
// nothing, because its pace is set by the Bluetooth outputs. The speakers play
// that smoothly, but a meter fed at arrival would sit still and then jump. This
// holds each chunk until the moment it would be played if the stream had run at
// the sample rate since the burst began.

use std::collections::VecDeque;
use std::sync::Mutex;
use std::time::{Duration, Instant};

use super::shape::{FRAME, RATE};

/// A chunk this far past the end of the last one still follows it, so the
/// small gap between two bursts does not show up as silence.
const SLACK: Duration = Duration::from_millis(150);

/// Chunks due this soon are let go now: a few milliseconds of earliness is
/// invisible and keeps a lone short chunk from being held back.
const EARLY: Duration = Duration::from_millis(25);

#[derive(Default)]
pub struct Pacer {
    end: Option<Instant>,
    queue: VecDeque<(Instant, Vec<u8>)>,
}

impl Pacer {
    pub const fn new() -> Pacer {
        Pacer {
            end: None,
            queue: VecDeque::new(),
        }
    }

    pub fn push(&mut self, now: Instant, bytes: &[u8]) {
        let span =
            Duration::from_micros((bytes.len() / FRAME) as u64 * 1_000_000 / u64::from(RATE));
        let start = match self.end {
            Some(end) if now <= end + SLACK => end,
            _ => now,
        };
        self.end = Some(start + span);
        self.queue.push_back((start, bytes.to_vec()));
    }

    /// The chunks whose time has come, oldest first.
    pub fn take_due(&mut self, now: Instant) -> Vec<Vec<u8>> {
        let mut due = Vec::new();
        while self.queue.front().is_some_and(|(at, _)| *at <= now + EARLY) {
            due.extend(self.queue.pop_front().map(|(_, bytes)| bytes));
        }
        due
    }
}

static PACER: Mutex<Pacer> = Mutex::new(Pacer::new());

/// The process's one pacer: add `new` if there is any, and take what is due.
pub fn release(new: Option<&[u8]>) -> Vec<Vec<u8>> {
    let mut pacer = PACER.lock().expect("pacer lock");
    let now = Instant::now();
    if let Some(bytes) = new {
        pacer.push(now, bytes);
    }
    pacer.take_due(now)
}

#[cfg(test)]
mod tests {
    use super::*;

    const CHUNK: usize = 2_048 * FRAME;

    fn burst(pacer: &mut Pacer, at: Instant, chunks: usize) {
        for _ in 0..chunks {
            pacer.push(at, &vec![0; CHUNK]);
        }
    }

    /// 30 chunks of 46 ms arriving together must come out one per 46 ms, not at once.
    #[test]
    fn a_burst_is_spread_over_the_time_it_takes_to_play() {
        let t0 = Instant::now();
        let mut pacer = Pacer::new();
        burst(&mut pacer, t0, 30);
        let first = pacer.take_due(t0).len();
        assert!((1..=2).contains(&first), "{first} chunks at once");
        let after_half_second = pacer.take_due(t0 + Duration::from_millis(500)).len();
        assert!((9..=12).contains(&after_half_second), "{after_half_second}");
        let rest = pacer.take_due(t0 + Duration::from_secs(2)).len();
        assert_eq!(first + after_half_second + rest, 30);
    }

    /// The next burst lands 50 ms after the last chunk ended; it must carry on
    /// from there rather than start a new gap.
    #[test]
    fn a_short_gap_between_bursts_is_not_a_new_start() {
        let t0 = Instant::now();
        let mut pacer = Pacer::new();
        burst(&mut pacer, t0, 10);
        let ends = t0 + Duration::from_micros(10 * 2_048 * 1_000_000 / 44_100);
        burst(&mut pacer, ends + Duration::from_millis(50), 10);
        let due = pacer.take_due(ends + Duration::from_millis(50)).len();
        assert!(
            due >= 10,
            "{due} chunks released, the first burst is not done"
        );
        assert!(
            due <= 12,
            "{due} chunks released, the second burst was not held"
        );
    }

    #[test]
    fn a_long_silence_starts_the_clock_again() {
        let t0 = Instant::now();
        let mut pacer = Pacer::new();
        burst(&mut pacer, t0, 2);
        pacer.take_due(t0 + Duration::from_secs(1));
        let later = t0 + Duration::from_secs(10);
        burst(&mut pacer, later, 3);
        assert!(!pacer.take_due(later).is_empty(), "held back after a pause");
    }
}
