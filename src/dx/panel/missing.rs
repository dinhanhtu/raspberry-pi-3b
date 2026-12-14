// The page a path lands on when the port does not own it at all.

use dioxus::prelude::*;

use crate::dx::routes::Route;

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
