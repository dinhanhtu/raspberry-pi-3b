// The sleep timer's run: wait out the minutes, turn the music down over the last
// half minute so it does not stop with a jolt, pause it, put the volume back for
// the morning, and then (if asked) switch the Wi-Fi switches off.
//
// What it touches is behind `Effects` and its clock behind `wait`, so the run is
// tested without MPD, a switch or a second of real time.

/// How long the music takes to fade, and how often the volume is moved on the way down.
pub const FADE_S: u64 = 30;
const STEP_S: u64 = 2;

pub trait Effects {
    /// MPD's volume, or None when it has no mixer to move.
    fn volume(&self) -> Option<i64>;
    fn set_volume(&self, level: i64);
    fn pause(&self);
    fn switches_off(&self);
}

pub enum Ended {
    Finished,
    /// Cancelled or replaced; the volume is back where it was.
    Cancelled,
}

/// The volume `into` seconds into a fade that started at `from`.
fn level(from: i64, into: u64) -> i64 {
    from * (FADE_S.saturating_sub(into)) as i64 / FADE_S as i64
}

/// Runs a timer of `total_s` seconds. `live` says whether this timer is still the wanted one;
/// `wait` sleeps one second.
pub fn run(
    effects: &dyn Effects,
    total_s: u64,
    switches_off: bool,
    live: &dyn Fn() -> bool,
    wait: &dyn Fn(),
) -> Ended {
    let fade_from = total_s.saturating_sub(FADE_S);
    // Taken when the fade starts, not when the timer is set: the person may have turned it up since.
    let mut before: Option<i64> = None;
    let restore = |before: Option<i64>| {
        if let Some(volume) = before {
            effects.set_volume(volume);
        }
    };
    for second in 0..total_s {
        if !live() {
            restore(before);
            return Ended::Cancelled;
        }
        if second >= fade_from {
            let into = second - fade_from;
            if second == fade_from {
                before = effects.volume().filter(|volume| *volume > 0);
            }
            if let Some(volume) = before
                && into % STEP_S == 0
            {
                effects.set_volume(level(volume, into));
            }
        }
        wait();
    }
    if !live() {
        restore(before);
        return Ended::Cancelled;
    }
    effects.pause();
    restore(before);
    if switches_off {
        effects.switches_off();
    }
    Ended::Finished
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::cell::{Cell, RefCell};

    struct Fake {
        volume: Option<i64>,
        calls: RefCell<Vec<String>>,
    }

    impl Fake {
        fn new(volume: Option<i64>) -> Fake {
            Fake {
                volume,
                calls: RefCell::new(Vec::new()),
            }
        }
    }

    impl Effects for Fake {
        fn volume(&self) -> Option<i64> {
            self.volume
        }
        fn set_volume(&self, level: i64) {
            self.calls.borrow_mut().push(format!("vol {level}"));
        }
        fn pause(&self) {
            self.calls.borrow_mut().push("pause".into());
        }
        fn switches_off(&self) {
            self.calls.borrow_mut().push("off".into());
        }
    }

    #[test]
    fn the_fade_goes_down_in_even_steps_to_silence() {
        assert_eq!(level(80, 0), 80);
        assert_eq!(level(80, 15), 40);
        assert_eq!(level(80, 30), 0);
        assert_eq!(level(80, 99), 0);
    }

    #[test]
    fn a_full_run_fades_pauses_restores_the_volume_then_switches_off() {
        let fake = Fake::new(Some(60));
        let ended = run(&fake, 40, true, &|| true, &|| {});
        assert!(matches!(ended, Ended::Finished));
        let calls = fake.calls.borrow();
        assert_eq!(calls.first().unwrap(), "vol 60");
        assert_eq!(calls[calls.len() - 3..], ["pause", "vol 60", "off"]);
        // 15 steps of the fade, then pause, restore, off.
        assert_eq!(calls.len(), 15 + 3);
    }

    #[test]
    fn a_timer_shorter_than_the_fade_still_ends_with_the_pause() {
        let fake = Fake::new(Some(60));
        run(&fake, 10, false, &|| true, &|| {});
        assert_eq!(fake.calls.borrow().last().unwrap(), "vol 60");
        assert!(fake.calls.borrow().contains(&"pause".to_string()));
        assert!(!fake.calls.borrow().contains(&"off".to_string()));
    }

    #[test]
    fn cancelling_mid_fade_puts_the_volume_back_and_pauses_nothing() {
        let fake = Fake::new(Some(60));
        let seconds = Cell::new(0);
        let ended = run(&fake, 40, true, &|| seconds.get() < 20, &|| {
            seconds.set(seconds.get() + 1)
        });
        assert!(matches!(ended, Ended::Cancelled));
        let calls = fake.calls.borrow();
        assert_eq!(calls.last().unwrap(), "vol 60");
        assert!(!calls.contains(&"pause".to_string()) && !calls.contains(&"off".to_string()));
    }

    #[test]
    fn cancelling_before_the_fade_touches_nothing() {
        let fake = Fake::new(Some(60));
        let seconds = Cell::new(0);
        run(&fake, 100, true, &|| seconds.get() < 5, &|| {
            seconds.set(seconds.get() + 1)
        });
        assert!(fake.calls.borrow().is_empty());
    }

    #[test]
    fn a_player_without_a_mixer_is_paused_without_a_fade() {
        let fake = Fake::new(None);
        run(&fake, 40, false, &|| true, &|| {});
        assert_eq!(*fake.calls.borrow(), ["pause"]);
    }
}
