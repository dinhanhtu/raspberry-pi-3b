// What the measurement page remembers between polls.
//
// The poll hands the card a fresh answer every few seconds; everything here
// lives in signals the card owns, so a poll never takes back a line the run is
// still writing, nor the take the microphone is holding.

use std::collections::BTreeMap;

use dioxus::prelude::*;

use super::mic::Recording;

/// What the buttons may do right now. `Busy` is claimed synchronously by the
/// handler that starts a step, so a second press (or the tap-anywhere stop the
/// same click bubbles into) finds it taken.
#[derive(Clone, Debug, PartialEq)]
pub enum Phase {
    Idle,
    Busy,
    /// The chirp file is looping on this speaker and the microphone is open.
    Chirping(String),
}

/// A chirp stream being stopped.
pub struct Stream {
    pub label: String,
    pub epoch: u32,
    pub recording: Option<Recording>,
    pub mic_error: Option<String>,
}

/// One line of the results table.
#[derive(Clone, Debug, PartialEq)]
pub struct Row {
    pub label: String,
    pub heard: String,
    pub next: String,
}

#[derive(Clone, Copy)]
pub struct Bench {
    pub phase: Signal<Phase>,
    pub log: Signal<String>,
    pub whereabouts: Signal<String>,
    /// Each speaker's own state word: `round 2`, `chirping`, `40 ms late`.
    pub states: Signal<BTreeMap<String, String>>,
    pub rows: Signal<Vec<Row>>,
    /// What each speaker was last heard at, for the table Apply writes.
    pub deltas: Signal<BTreeMap<String, f32>>,
    /// The Pi holds a run open, so solo/play/measure will be answered.
    pub open: Signal<bool>,
    pub can_apply: Signal<bool>,
    /// The microphone of a chirp stream, held until the next tap.
    pub mic: Signal<Option<Recording>>,
    /// Why the microphone would not open for the stream in flight, so the stop
    /// can still say it once the stream's own log lines have replaced it.
    pub mic_error: Signal<Option<String>>,
    /// Bumped by Start over: a step that wakes up under a newer epoch belongs to
    /// a run that no longer exists and says nothing.
    pub epoch: Signal<u32>,
    /// Bumped after each picked file so the input is rebuilt empty and the same
    /// recording can be picked again.
    pub picks: Signal<u32>,
}

impl Bench {
    pub fn new() -> Bench {
        Bench {
            phase: use_signal(|| Phase::Idle),
            log: use_signal(String::new),
            whereabouts: use_signal(String::new),
            states: use_signal(BTreeMap::new),
            rows: use_signal(Vec::new),
            deltas: use_signal(BTreeMap::new),
            open: use_signal(|| false),
            can_apply: use_signal(|| false),
            mic: use_signal(|| None),
            mic_error: use_signal(|| None),
            epoch: use_signal(|| 0),
            picks: use_signal(|| 0),
        }
    }

    pub fn say(mut self, text: impl Into<String>) {
        self.log.set(text.into());
    }

    pub fn place(mut self, text: impl Into<String>) {
        self.whereabouts.set(text.into());
    }

    pub fn state(mut self, label: &str, text: impl Into<String>) {
        self.states.write().insert(label.to_string(), text.into());
    }

    pub fn heard(mut self, label: &str, delta_ms: f32) {
        self.deltas.write().insert(label.to_string(), delta_ms);
        self.state(label, format!("{} ms late", delta_ms.round()));
    }

    /// One speaker's line, written the moment it is known.
    pub fn row(mut self, label: &str, heard: String, next: String) {
        let mut rows = self.rows.write();
        match rows.iter_mut().find(|row| row.label == label) {
            Some(row) => {
                row.heard = heard;
                row.next = next;
            }
            None => rows.push(Row {
                label: label.to_string(),
                heard,
                next,
            }),
        }
    }

    pub fn set_phase(mut self, phase: Phase) {
        self.phase.set(phase);
    }

    /// Take the page for a step, if nothing else has it.
    pub fn claim_idle(self) -> bool {
        let idle = *self.phase.peek() == Phase::Idle;
        if idle {
            self.set_phase(Phase::Busy);
        }
        idle
    }

    /// Take the page from a chirp stream, with everything the stop needs. The
    /// microphone and the epoch are taken now, not when the stop's task first
    /// runs: a Start over in the same click would have reset both by then.
    pub fn claim_chirping(mut self) -> Option<Stream> {
        let Phase::Chirping(label) = self.phase.peek().clone() else {
            return None;
        };
        self.set_phase(Phase::Busy);
        Some(Stream {
            label,
            epoch: self.epoch(),
            recording: self.mic.write().take(),
            mic_error: self.mic_error.write().take(),
        })
    }

    pub fn epoch(self) -> u32 {
        *self.epoch.peek()
    }

    /// Whether the run the caller started is still the one on screen.
    pub fn current(self, epoch: u32) -> bool {
        self.epoch() == epoch
    }

    /// Start over: forget the run, release the microphone, and hand the page
    /// back. The Pi's side is the cancel route.
    pub fn reset(mut self) {
        self.epoch += 1;
        // Replacing the recording drops it, which releases the microphone.
        self.mic.set(None);
        self.phase.set(Phase::Idle);
        self.log.set(String::new());
        self.whereabouts.set(String::new());
        self.states.write().clear();
        self.rows.write().clear();
        self.deltas.write().clear();
        self.open.set(false);
        self.can_apply.set(false);
    }
}
