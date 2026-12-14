// The player page: the port's proof.
//
// The reference's `/` (`src/app/index.rs`) is the same four blocks in the same
// order - the player card, the queue, the audio cards, and the queue-from-the-
// library form - so this file composes them in that order.
pub mod controls;
pub mod now;

use dioxus::prelude::*;

use crate::dx::panel::audio::Audio;
use crate::dx::panel::queue::{FromLibrary, Queue};

#[component]
pub fn Player() -> Element {
    rsx! {
        now::NowPlaying {}
        Queue {}
        Audio {}
        FromLibrary {}
    }
}
