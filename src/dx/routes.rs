// The page routes, under one layout. Paths come from this enum, so a new page is
// a new variant beside its component and nothing else.
//
// The port lands panel by panel. A path whose panel has landed renders it; the
// rest are routes already - so the nav link, the `aria-current` and a bookmark
// all work - over a notice that names the page. A path this enum does not own
// falls to the catch-all.
use dioxus::prelude::*;

use super::panel::missing::{Missing, Soon};
use super::panel::player::Player;
use super::panel::system::System;
use super::shell::Shell;

#[derive(Routable, Clone, PartialEq, Debug)]
#[rustfmt::skip]
pub enum Route {
    #[layout(Shell)]
    #[route("/")]
    Player {},
    #[route("/library")]
    Library {},
    #[route("/browse")]
    Browse {},
    #[route("/bluetooth")]
    Bluetooth {},
    #[route("/wifi")]
    Wifi {},
    #[route("/system")]
    System {},
    #[route("/calibrate")]
    Calibrate {},
    #[route("/:..segments")]
    Missing { segments: Vec<String> },
}

/// `/library`: the panel is Phase 5 of the port (FE-009).
#[component]
fn Library() -> Element {
    rsx! { Soon { page: "Library", path: "/library" } }
}

/// `/browse`: the panel is Phase 5 (FE-009). Deeper paths are the same page.
#[component]
fn Browse() -> Element {
    rsx! { Soon { page: "Browse", path: "/browse" } }
}

/// `/bluetooth`: the adapter, its devices and their actions (FE-006).
#[component]
fn Bluetooth() -> Element {
    rsx! { super::panel::bluetooth::Bluetooth {} }
}

/// `/wifi`: the link, its meter and the networks of the last scan (FE-007).
#[component]
fn Wifi() -> Element {
    rsx! { super::panel::wifi::Wifi {} }
}

/// `/calibrate`: the panel is Phase 6 (FE-011).
#[component]
fn Calibrate() -> Element {
    rsx! { Soon { page: "Align the delays", path: "/calibrate" } }
}
