// The one sleep timer the Pi runs. It lives here, not on the phone, so it still
// ends the music when the phone is asleep, out of reach or switched off.
//
// A timer is a thread that counts seconds and asks each second whether it is
// still the current one: a cancel or a new timer just changes the current id.

use std::path::PathBuf;
use std::sync::Mutex;
use std::sync::atomic::{AtomicU64, Ordering};
use std::time::{Duration, Instant};

use super::{cozy, sleep, switches};
use crate::config::Config;
use crate::mpd::{actions, client};

/// Half a day: past that it is a mistake, not a bedtime.
pub const MAX_MINUTES: u32 = 720;

struct Active {
    id: u64,
    ends: Instant,
    minutes: u32,
    switches_off: bool,
}

static ACTIVE: Mutex<Option<Active>> = Mutex::new(None);
static NEXT: AtomicU64 = AtomicU64::new(1);

#[derive(Debug, Default, PartialEq, serde::Serialize)]
pub struct Status {
    pub active: bool,
    pub remaining_s: u64,
    pub minutes: u32,
    pub switches_off: bool,
}

fn guard() -> std::sync::MutexGuard<'static, Option<Active>> {
    ACTIVE
        .lock()
        .unwrap_or_else(|poisoned| poisoned.into_inner())
}

pub fn status() -> Status {
    match &*guard() {
        Some(active) => Status {
            active: true,
            remaining_s: active
                .ends
                .saturating_duration_since(Instant::now())
                .as_secs(),
            minutes: active.minutes,
            switches_off: active.switches_off,
        },
        None => Status::default(),
    }
}

pub fn cancel() {
    *guard() = None;
}

fn is_current(id: u64) -> bool {
    guard().as_ref().is_some_and(|active| active.id == id)
}

/// Starts a timer, replacing any running one.
pub fn start(cfg: Config, minutes: u32, switches_off: bool) -> Result<(), String> {
    if !(1..=MAX_MINUTES).contains(&minutes) {
        return Err(format!("a sleep timer is 1 to {MAX_MINUTES} minutes"));
    }
    let id = NEXT.fetch_add(1, Ordering::Relaxed);
    let total = u64::from(minutes) * 60;
    *guard() = Some(Active {
        id,
        ends: Instant::now() + Duration::from_secs(total),
        minutes,
        switches_off,
    });
    std::thread::spawn(move || {
        let effects = Real {
            switches: cfg.state_dir.join("switches.conf"),
            cfg,
        };
        sleep::run(&effects, total, switches_off, &|| is_current(id), &|| {
            std::thread::sleep(Duration::from_secs(1))
        });
        let mut active = guard();
        if active.as_ref().is_some_and(|active| active.id == id) {
            *active = None;
        }
    });
    Ok(())
}

struct Real {
    cfg: Config,
    switches: PathBuf,
}

impl sleep::Effects for Real {
    fn volume(&self) -> Option<i64> {
        client::player(&self.cfg)
            .ok()
            .map(|state| state.volume)
            .filter(|volume| *volume >= 0)
    }

    fn set_volume(&self, level: i64) {
        if let Err(err) = actions::set_volume(&self.cfg, level) {
            eprintln!("sleep timer: cannot set the volume: {err}");
        }
    }

    fn pause(&self) {
        if let Err(err) = actions::simple(&self.cfg, "pause") {
            eprintln!("sleep timer: cannot pause: {err}");
        }
    }

    fn switches_off(&self) {
        // Read now, not when the timer was set: a switch added since still goes off.
        for saved in switches::load(&self.switches) {
            if let Err(err) = cozy::set_power(cozy::at(saved.ip), false) {
                eprintln!("sleep timer: {}: {err}", saved.name);
            }
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    /// One test: the timer is process-wide state, so two tests would trample each other.
    #[test]
    fn a_timer_reports_its_time_and_a_cancel_or_a_bad_length_clears_it() {
        assert!(start(Config::from_env(), 0, false).is_err());
        assert!(start(Config::from_env(), MAX_MINUTES + 1, false).is_err());
        assert!(!status().active);

        start(Config::from_env(), 30, true).unwrap();
        let running = status();
        assert!(running.active && running.minutes == 30 && running.switches_off);
        assert!(running.remaining_s > 29 * 60 && running.remaining_s <= 30 * 60);

        start(Config::from_env(), 45, false).unwrap();
        assert_eq!(status().minutes, 45);

        cancel();
        assert_eq!(status(), Status::default());
    }
}
