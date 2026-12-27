// The player page: the port's proof.
//
// The four blocks of the reference's `/` (`src/app/index.rs`): the player card,
// the queue, the queue-from-the-library form and the audio cards. The form sits
// right under the queue it adds to, and the long audio card comes last.
pub mod controls;
pub mod now;

use dioxus::prelude::*;

use crate::dx::panel::audio::Audio;
use crate::dx::panel::queue::{FromLibrary, Queue};
use crate::dx::panel::saved::Saved;

#[component]
pub fn Player() -> Element {
    rsx! {
        now::NowPlaying {}
        Queue {}
        FromLibrary {}
        Saved {}
        Audio {}
    }
}
