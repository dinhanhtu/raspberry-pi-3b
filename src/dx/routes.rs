// The page routes, under one layout. Paths come from this enum, so a new page is
// a new variant beside its component and nothing else.
//
// The port lands panel by panel: `/system` is the panel the port has, so the
// root redirects there until Phase 3 gives `/` its player, and any other path
// answers the "not ported yet" page rather than a router error.

use dioxus::prelude::*;

use super::panel::missing::Missing;
use super::panel::system::System;
use super::shell::Shell;

#[derive(Routable, Clone, PartialEq, Debug)]
#[rustfmt::skip]
pub enum Route {
    #[layout(Shell)]
        #[redirect("/", || Route::System {})]
        #[route("/system")]
        System {},
        #[route("/:..segments")]
        Missing { segments: Vec<String> },
}
