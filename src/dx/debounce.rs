// Send once the reader stops moving.
//
// A slider fires an input event for every pixel of a drag. A control that
// applies as it goes waits for a quiet moment instead of posting each step, so
// the Pi gets the value the reader settled on and the button that used to say
// "Set" is not needed.

use dioxus::prelude::*;

use crate::dx::timer;

/// How long a slider rests before its value is sent.
pub const SETTLE_MS: u32 = 350;

/// How long a volume slider rests before its level is sent: short, because the
/// reader is listening for the change.
pub const VOLUME_SETTLE_MS: u32 = 120;

/// One control's pending send. Each `after` supersedes the one before it.
#[derive(Clone, Copy)]
pub struct Debounce {
    latest: Signal<u64>,
}

/// A debounce owned by the calling component.
pub fn use_debounce() -> Debounce {
    Debounce {
        latest: use_signal(|| 0),
    }
}

impl Debounce {
    /// Run `run` after `ms` unless `after` is called again first.
    pub fn after(self, ms: u32, run: impl FnOnce() + 'static) {
        let mut latest = self.latest;
        let ticket = {
            let mut next = latest.write();
            *next += 1;
            *next
        };
        spawn(async move {
            timer::millis(ms).await;
            if *latest.peek() == ticket {
                run();
            }
        });
    }
}
