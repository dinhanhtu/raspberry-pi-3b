// The page routes, under one layout. Paths come from this enum, so a new page is
// a new variant beside its component and nothing else.
//
// The port lands panel by panel. A path whose panel has landed renders it; the
// rest are routes already - so the nav link, the `aria-current` and a bookmark
// all work - over a notice that names the page. A path this enum does not own
// falls to the catch-all.
//
// The derive parses the catch-all's segments with an `Infallible` error, then
// passes that error to a constructor: rustc calls it unreachable. The warning is
// raised inside the generated impl, which an attribute on the enum does not
// reach, and nothing else in this file is more than a one-line wrapper.
#![allow(unreachable_code)]

use dioxus::prelude::*;

use super::panel::missing::Missing;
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

/// `/library`: the index, the services and the folders to start from (FE-009).
#[component]
fn Library() -> Element {
    rsx! { super::panel::library::Library {} }
}

/// `/browse?path=`: one level of the database (FE-009). The path is not a route
/// field: the router splits a query on `&` after decoding it, so a folder called
/// "Kenny Rogers & Dolly Parton" would arrive as "Kenny Rogers ".
#[component]
fn Browse() -> Element {
    rsx! { super::panel::browse::Browse {} }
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

/// `/calibrate`: the delays, measured with the phone's microphone (FE-011).
#[component]
fn Calibrate() -> Element {
    rsx! { super::panel::calibrate::Calibrate {} }
}
