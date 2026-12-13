// The page for a path the port does not answer yet.
//
// It names the path the reader asked for and points them at the panel the port
// has: a nav link the port has not reached lands here, not on a router error.

use dioxus::prelude::*;

use crate::dx::routes::Route;

#[component]
pub fn Missing(segments: Vec<String>) -> Element {
    let path = format!("/{}", segments.join("/"));
    let back: Route = Route::System {};
    rsx! {
        section { class: "panel",
            h1 { "not ported yet" }
            p { class: "muted",
                "This page is still the server-rendered one. Until its panel lands, the port answers "
                code { "{path}" }
                " with the system panel."
            }
            p { Link { to: back, "System" } }
        }
    }
}
