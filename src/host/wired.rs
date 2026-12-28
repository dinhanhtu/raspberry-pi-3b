// Whether the wired speaker is switched on.
//
// MPD's "USB DAC" pipe is the only place the level meter can hear MPD, so that
// output stays enabled in MPD for good and "off" lives here instead: the delay
// stage still reads what MPD plays and meters it, and just does not hand it to
// the card. Switching MPD's output off would silence the meter for every
// Bluetooth speaker played on its own. Not saved: a restart turns the wired
// speaker back on, as cycling the pipe output at boot already did.
//
// AirPlay does not go through MPD, so its router asks the same switch.

use std::sync::atomic::{AtomicBool, Ordering};

use super::shape::{Ring, gain};

static MUTED: AtomicBool = AtomicBool::new(false);

pub fn muted() -> bool {
    MUTED.load(Ordering::Relaxed)
}

pub fn set_muted(muted: bool) {
    MUTED.store(muted, Ordering::Relaxed);
}

/// What the wired path does with one chunk of the AirPlay capture.
#[derive(Debug, PartialEq, Eq)]
pub enum Out {
    /// Hand these frames, held and levelled, to the card.
    Play(Vec<u8>),
    /// The speaker is off: not for the card, but the meter still follows them.
    Meter(Vec<u8>),
    /// The delay is still filling.
    Filling,
}

/// The wired path's delay line for an AirPlay session.
pub struct Line {
    ring: Ring,
    primed: bool,
    applied: usize,
}

impl Default for Line {
    fn default() -> Line {
        Line {
            ring: Ring::default(),
            primed: false,
            applied: usize::MAX,
        }
    }
}

impl Line {
    /// A new session starts the delay over rather than replaying what is left.
    pub fn reset(&mut self) {
        *self = Line::default();
    }

    /// The chunk held back by `target` frames and levelled, or, with the
    /// speaker off, just levelled: nothing is held that nobody will hear, and
    /// switching back on starts the delay fresh.
    pub fn push(&mut self, chunk: &[u8], target: usize, level: u8, muted: bool) -> Out {
        let mut out = if muted {
            self.reset();
            chunk.to_vec()
        } else if target == 0 {
            chunk.to_vec()
        } else {
            self.ring.push(chunk);
            if !self.primed {
                if self.ring.len() < target {
                    return Out::Filling;
                }
                self.primed = true;
            } else if self.applied != target {
                // The knob moved: growing prepends silence, shrinking drops the
                // oldest frames, both at a chunk boundary so nothing clicks.
                self.ring.shift_to(target);
            }
            self.applied = target;
            let ready = self.ring.drain_ready(target);
            if ready.is_empty() {
                return Out::Filling;
            }
            ready
        };
        gain(&mut out, level);
        if muted {
            Out::Meter(out)
        } else {
            Out::Play(out)
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn loud(frames: usize) -> Vec<u8> {
        (0..frames * 4).map(|i| [0x00, 0x40][i % 2]).collect()
    }

    #[test]
    fn a_switched_off_speaker_gets_the_stream_to_meter_and_none_to_play() {
        let mut line = Line::default();
        // Even with a delay set: a muted line must not sit filling it.
        let Out::Meter(heard) = line.push(&loud(64), 4_410, 50, true) else {
            panic!("muted audio must only be metered");
        };
        assert_eq!(heard.len(), 64 * 4);
        assert_eq!(
            i16::from_le_bytes([heard[0], heard[1]]),
            8_192,
            "at the stage level"
        );
    }

    #[test]
    fn switching_back_on_starts_the_delay_over() {
        let mut line = Line::default();
        assert_eq!(line.push(&loud(100), 100, 100, false), Out::Filling);
        assert!(matches!(
            line.push(&loud(100), 100, 100, false),
            Out::Play(_)
        ));
        line.push(&loud(100), 100, 100, true);
        assert_eq!(
            line.push(&loud(50), 100, 100, false),
            Out::Filling,
            "audio held from before the switch-off must not play"
        );
    }

    #[test]
    fn with_no_delay_the_chunk_passes_straight_through() {
        let mut line = Line::default();
        assert_eq!(line.push(&loud(8), 0, 100, false), Out::Play(loud(8)));
    }
}
