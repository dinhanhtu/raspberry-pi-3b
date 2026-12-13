// The page routes, under one layout. Paths come from this enum, so a new page is
// a new variant beside its component and nothing else.
//
// The port lands panel by panel: `/` and `/system` are the panels it has, and
// any other path answers the "not ported yet" page rather than a router error.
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
    #[route("/system")]
    System {},
    #[route("/:..segments")]
    Missing { segments: Vec<String> },
}
