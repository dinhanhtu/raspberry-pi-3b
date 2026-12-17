// How a level moves on the page: the scale, how fast a bar falls, how long a
// peak is held. Pure, so it is tested without a browser.

/// The bottom of every scale. Quieter than this reads as nothing.
pub const FLOOR_DB: f32 = -48.0;
/// Where the colours change: green up to here, amber to `RED_DB`, red above.
pub const AMBER_DB: f32 = -18.0;
pub const RED_DB: f32 = -6.0;
/// How fast the bar sinks once the sound has dropped, in dB per second.
const FALL_DB_S: f32 = 36.0;
/// A peak stays this long where it landed, then sinks at `PEAK_FALL_DB_S`.
const PEAK_HOLD_MS: u32 = 1_200;
const PEAK_FALL_DB_S: f32 = 18.0;

/// A sample size (0..=32768, full scale) in dB below full scale.
pub fn db(sample: u16) -> f32 {
    if sample == 0 {
        return FLOOR_DB;
    }
    (20.0 * (f32::from(sample) / 32_768.0).log10()).max(FLOOR_DB)
}

/// Where a level sits on the scale: 0 at the floor, 1 at full scale.
pub fn fraction(db: f32) -> f32 {
    ((db - FLOOR_DB) / -FLOOR_DB).clamp(0.0, 1.0)
}

/// One channel as the page draws it, in dB: the bar and the held peak.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Channel {
    pub level: f32,
    pub peak: f32,
    hold_ms: u32,
}

impl Channel {
    pub const fn silent() -> Channel {
        Channel {
            level: FLOOR_DB,
            peak: FLOOR_DB,
            hold_ms: 0,
        }
    }

    /// Move by one answer: `rms_db` and `peak_db` are what the Pi measured over
    /// the last `dt_ms`. The bar rises at once and sinks at a fixed rate; the peak
    /// is held, then sinks slower, and never below the bar.
    pub fn step(&mut self, rms_db: f32, peak_db: f32, dt_ms: u32) {
        let dt = dt_ms as f32 / 1_000.0;
        self.level = if rms_db >= self.level {
            rms_db
        } else {
            (self.level - FALL_DB_S * dt).max(rms_db)
        };
        if peak_db >= self.peak {
            self.peak = peak_db;
            self.hold_ms = PEAK_HOLD_MS;
        } else if self.hold_ms > 0 {
            self.hold_ms = self.hold_ms.saturating_sub(dt_ms);
        } else {
            self.peak = (self.peak - PEAK_FALL_DB_S * dt).max(FLOOR_DB);
        }
        self.peak = self.peak.max(self.level);
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn full_scale_is_zero_db_and_half_scale_is_minus_six() {
        assert_eq!(db(32_768), 0.0);
        assert!((db(16_384) + 6.02).abs() < 0.01);
    }

    #[test]
    fn silence_and_a_whisper_both_sit_on_the_floor() {
        assert_eq!(db(0), FLOOR_DB);
        assert_eq!(db(1), FLOOR_DB, "-90 dB is clamped, not -inf or NaN");
        assert_eq!(fraction(FLOOR_DB), 0.0);
        assert_eq!(fraction(0.0), 1.0);
        assert_eq!(fraction(6.0), 1.0, "over full scale does not leave the bar");
    }

    #[test]
    fn a_bar_rises_at_once_and_sinks_at_a_fixed_rate() {
        let mut ch = Channel::silent();
        ch.step(-12.0, -6.0, 100);
        assert_eq!(ch.level, -12.0);
        ch.step(FLOOR_DB, FLOOR_DB, 500);
        assert!((ch.level - (-12.0 - 18.0)).abs() < 1e-4, "got {}", ch.level);
    }

    #[test]
    fn a_bar_never_sinks_below_what_is_playing() {
        let mut ch = Channel::silent();
        ch.step(-6.0, -6.0, 100);
        ch.step(-30.0, -30.0, 10_000);
        assert_eq!(ch.level, -30.0);
    }

    #[test]
    fn a_peak_is_held_then_sinks_slower_than_the_bar() {
        let mut ch = Channel::silent();
        ch.step(-30.0, -3.0, 100);
        ch.step(FLOOR_DB, FLOOR_DB, 1_000);
        assert_eq!(ch.peak, -3.0, "held for 1.2 s");
        ch.step(FLOOR_DB, FLOOR_DB, 400);
        ch.step(FLOOR_DB, FLOOR_DB, 1_000);
        assert!(ch.peak < -3.0 && ch.peak > ch.level, "got {ch:?}");
    }

    #[test]
    fn a_louder_peak_takes_the_hold_over() {
        let mut ch = Channel::silent();
        ch.step(-30.0, -10.0, 100);
        ch.step(-30.0, -2.0, 1_000);
        ch.step(-30.0, FLOOR_DB, 1_000);
        assert_eq!(ch.peak, -2.0, "the hold restarted with the new peak");
    }
}
