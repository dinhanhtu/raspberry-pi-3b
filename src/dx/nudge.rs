// A counter an action bumps so every panel asks again now, not on its own beat.
//
// One action changes more than the card it was pressed in - a seek moves the
// progress bar in the player card and the row highlight in the queue card - and
// waiting up to three seconds to see it reads as the page being wrong. The
// counter is the whole message: panels do not know what happened, only that
// something did.
//
// Provided once by the shell, so the value outlives a page: the nudge is not a
// per-panel event but the app's.
use dioxus::prelude::*;

#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub struct Nudge(Signal<u32>);

impl Nudge {
    /// Hand the counter down to every panel under this component.
    pub fn provide() -> Nudge {
        use_context_provider(|| Nudge(Signal::new(0)))
    }

    /// The value a panel compares against to know whether it has answered.
    pub fn read(self) -> u32 {
        self.0.cloned()
    }

    /// Something changed on the Pi: every panel's next beat is now.
    pub fn bump(self) {
        let mut value = self.0;
        value += 1;
    }
}
