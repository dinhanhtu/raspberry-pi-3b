// The two pages a path can land on before the port answers it.
//
// `Soon` is a route the port owns with no panel behind it yet: the nav link
// works, the path is in the router, and the page says which page it is. `Missing`
// is a path the port does not own at all.

use dioxus::prelude::*;

use crate::dx::routes::Route;

#[component]
pub fn Soon(page: &'static str, path: &'static str) -> Element {
    let back: Route = Route::Player {};
    rsx! {
        section { class: "panel",
            h1 { "{page}" }
            p { class: "muted",
                "This page is still the server-rendered one. Until its panel lands, the port answers "
                code { "{path}" }
                " with this notice."
            }
            p { Link { to: back, "Player" } }
        }
    }
}

#[component]
pub fn Missing(segments: Vec<String>) -> Element {
    let path = format!("/{}", segments.join("/"));
    let back: Route = Route::Player {};
    rsx! {
        section { class: "panel",
            h1 { "not ported yet" }
            p { class: "muted",
                "This page is still the server-rendered one. Until its panel lands, the port answers "
                code { "{path}" }
                " with this notice."
            }
            p { Link { to: back, "Player" } }
        }
    }
}
