// The line an action leaves behind: the Pi's own words, above the cards.
//
// One slot for the whole page, provided by the shell, because the message
// belongs to the action rather than to the card it was pressed in - a card
// switch says something about every card under it. It starts from the URL the
// page was loaded with, so a post that never hydrated (a bookmark, a stale tab,
// a browser with scripting off) still shows the reason it landed there.

use dioxus::prelude::*;

use crate::dx::nudge::Nudge;
use crate::dx::post::Outcome;
use crate::format::{self, Flash};

#[derive(Clone, Copy)]
pub struct FlashSlot(Signal<Option<Flash>>);

impl FlashSlot {
    /// Hand the slot down to every panel under this component, starting from
    /// the message the landing URL carries.
    ///
    /// The URL is read on the server, so the answer already contains the line:
    /// a browser whose client has not run - or never will - still learns why it
    /// landed here, and hydration does not print the message a second time.
    pub fn provide(landed: Flash) -> FlashSlot {
        // A page with nothing to say starts with nothing on screen, so it does
        // not gain an empty element it has to style away.
        let slot = if landed.ok.is_none() && landed.err.is_none() {
            None
        } else {
            Some(landed)
        };
        use_context_provider(|| FlashSlot(Signal::new(slot)))
    }

    /// Replace what is on screen with this outcome.
    pub fn set(self, outcome: &Outcome) {
        let flash = outcome.flash();
        let mut slot = self.0;
        if flash.ok.is_none() && flash.err.is_none() {
            slot.set(None);
        } else {
            slot.set(Some(flash));
        }
    }
}

/// Show what an action said, and ask every panel again when it worked.
///
/// A refusal is the only case where the message has to stay: it explains a
/// control that did nothing, and the next action replaces it.
pub fn settle(outcome: Outcome, nudge: Nudge, slot: FlashSlot) {
    slot.set(&outcome);
    if outcome.good() {
        nudge.bump();
    }
}

/// The banner itself: nothing at all when there is nothing to say, so the page
/// it sits on does not gain an empty element it has to style away.
#[component]
pub fn Banner() -> Element {
    let slot = use_context::<FlashSlot>();
    let shown = slot.0();
    let ok = shown.as_ref().and_then(|flash| flash.ok.clone());
    let err = shown.as_ref().and_then(|flash| flash.err.clone());
    rsx! {
        if let Some(text) = ok {
            p { class: "banner ok", "{text}" }
        }
        if let Some(text) = err {
            p { class: "banner err", "{text}" }
        }
    }
}
