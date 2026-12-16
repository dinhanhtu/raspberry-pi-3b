// What a press shows before the Pi has answered it.
//
// A tap that waits for the Pi to apply it and for the next poll to read it back
// looks like a tap that did nothing. The page keeps one answer per control, by
// the control's name: the state the press asked for. A control draws that in
// place of what the last poll said, so it changes on the tap and the post goes
// out behind it.
//
// An answer is dropped when the post is refused (at once, so the control goes
// back to what the Pi holds and the refusal says why) or a moment after it
// succeeded (by then a poll has read the real state, and a press the Pi did
// not act on - a track that cannot start - must not leave the control lying).
// A later press on the same control owns the answer from then on.
//
// Provided once by the shell, like the nudge: the answer belongs to the app,
// not to the card, so a card that is rebuilt by a poll keeps it.

use std::collections::BTreeMap;

use dioxus::prelude::*;

use crate::dx::read::QueueEntry;
use crate::dx::timer;

/// How long a press that worked is believed before the Pi's own answer is.
pub const HOLD_MS: u32 = 3000;

#[derive(Default)]
struct Answers {
    /// Control name -> (the state asked for, which press asked).
    asked: BTreeMap<String, (String, u64)>,
    presses: u64,
    /// The queue rows the page last read, so a jump to a neighbouring song can
    /// show that song's title before the Pi has moved.
    queue: Vec<QueueEntry>,
}

#[derive(Clone, Copy)]
pub struct Held(Signal<Answers>);

/// One press, to be told how the Pi answered it.
pub struct Press {
    held: Held,
    key: String,
    serial: u64,
}

impl Held {
    /// Hand the answers down to every card under this component.
    pub fn provide() -> Held {
        use_context_provider(|| Held(Signal::new(Answers::default())))
    }

    /// What `key` shows: the state its last press asked for, else `actual`.
    pub fn show(self, key: &str, actual: &str) -> String {
        self.0
            .read()
            .asked
            .get(key)
            .map_or_else(|| actual.to_string(), |(to, _)| to.clone())
    }

    /// A two-state control's `show`: `true` is asked for as `"1"`.
    pub fn flag(self, key: &str, actual: bool) -> bool {
        self.show(key, if actual { "1" } else { "0" }) == "1"
    }

    /// Remember the queue rows the page last read.
    pub fn remember(self, entries: &[QueueEntry]) {
        if self.0.peek().queue != entries {
            let mut answers = self.0;
            answers.write().queue = entries.to_vec();
        }
    }

    /// The remembered queue row at `pos`, if the window held it.
    pub fn entry(self, pos: i64) -> Option<QueueEntry> {
        self.0
            .read()
            .queue
            .iter()
            .find(|row| row.pos == pos)
            .cloned()
    }

    /// Record that `key` was pressed to become `to`; it shows `to` from now.
    pub fn ask(self, key: impl Into<String>, to: impl Into<String>) -> Press {
        let key = key.into();
        let mut answers = self.0;
        let mut answers = answers.write();
        answers.presses += 1;
        let serial = answers.presses;
        answers.asked.insert(key.clone(), (to.into(), serial));
        Press {
            held: self,
            key,
            serial,
        }
    }
}

impl Press {
    /// The Pi has answered: a refusal gives the control back at once, a success
    /// after a moment. A newer press on the same control is left alone.
    pub async fn answered(self, good: bool) {
        if good {
            timer::millis(HOLD_MS).await;
        }
        let mut answers = self.held.0;
        let mut answers = answers.write();
        if answers
            .asked
            .get(&self.key)
            .is_some_and(|(_, serial)| *serial == self.serial)
        {
            answers.asked.remove(&self.key);
        }
    }
}
