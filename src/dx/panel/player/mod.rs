// The player page: the port's proof.
//
// The reference's `/` (`src/app/index.rs`) is the same four blocks in the same
// order - the player card, the queue, the audio cards, and the queue-from-the-
// library form - so this file composes the ones the port has, in that order.
// The audio cards arrive with FE-005; a card that has not landed is absent
// rather than empty, so nothing here is a placeholder.
pub mod controls;
pub mod now;

use dioxus::prelude::*;

use crate::dx::panel::queue::{FromLibrary, Queue};

#[component]
pub fn Player() -> Element {
    rsx! {
        now::NowPlaying {}
        Queue {}
        FromLibrary {}
    }
}
