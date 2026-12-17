// The shell: sidebar rail from 860px, bottom tab bar below it. Every page is
// wrapped by this layout, so the nav exists once.
//
// The markup and the class names are the ones `assets/style.css` already
// styles, and the nav is the same six entries the topcoat layout carries; the
// head is the index template the server renders around this tree.

use dioxus::prelude::*;

use super::api;
use super::assets;
use super::flash::{Banner, FlashSlot};
use super::held::Held;
use super::icons::Icon;
use super::nudge::Nudge;
use super::panel::meter::StereoMeter;
use super::routes::Route;
use crate::format;

const NAV: [(&str, &str, &str); 6] = [
    ("/", "Player", "player"),
    ("/library", "Library", "library"),
    ("/browse", "Browse", "browse"),
    ("/bluetooth", "Bluetooth", "bluetooth"),
    ("/wifi", "WiFi", "wifi"),
    ("/system", "System", "system"),
];

/// Whether a section's link is the page being shown. A section keeps its link
/// for every path under it, so `/browse/Rock` still lights Browse.
pub fn is_current(path: &str, href: &str) -> bool {
    if href == "/" {
        path == "/"
    } else {
        path == href || path.starts_with(&format!("{href}/"))
    }
}

#[component]
pub fn Shell() -> Element {
    // Two values outlive a page: the action nudge every panel watches, and the
    // line the last action left. Both belong to the app rather than to a card,
    // because one action changes several cards at once.
    //
    // The line starts from the URL this page was requested with, so a landed
    // `303` says what happened in the markup the server sends.
    Nudge::provide();
    Held::provide();
    let query = use_server_future(api::page_query)?;
    let landed = query()
        .and_then(std::result::Result::ok)
        .unwrap_or_default();
    FlashSlot::provide(format::flash(Some(landed.trim_start_matches('?'))));
    let route: Route = use_route();
    let path = route.to_string();
    let path = path.split(['?', '#']).next().unwrap_or("/").to_string();
    rsx! {
        document::Title { "pi-dash" }
        document::Meta {
            name: "viewport",
            content: "width=device-width, initial-scale=1, viewport-fit=cover",
        }
        document::Meta { name: "theme-color", content: "#0b0e13" }
        document::Meta { name: "color-scheme", content: "dark light" }
        document::Meta { name: "mobile-web-app-capable", content: "yes" }
        document::Meta { name: "apple-mobile-web-app-capable", content: "yes" }
        document::Meta {
            name: "apple-mobile-web-app-status-bar-style",
            content: "black-translucent",
        }
        document::Link { rel: "stylesheet", href: assets::style_url() }
        document::Link { rel: "icon", href: "/icon-192.png" }
        document::Link { rel: "manifest", href: "/manifest.webmanifest" }
        document::Link { rel: "apple-touch-icon", href: "/icon-192.png" }
        div { class: "shell",
            aside { class: "sidebar",
                div { class: "brand",
                    "pi-dash"
                    small { "raspberry pi 3b" }
                }
                for (href , label , icon) in NAV {
                    a {
                        href: "{href}",
                        "aria-current": if is_current(&path, href) { "page" } else { "false" },
                        span { class: "icon", Icon { name: icon } }
                        span { "{label}" }
                    }
                }
            }
            main {
                StereoMeter {}
                Banner {}
                Outlet::<Route> {}
            }
            nav { class: "tabbar", "aria-label": "Sections",
                for (href , label , icon) in NAV {
                    a {
                        href: "{href}",
                        "aria-current": if is_current(&path, href) { "page" } else { "false" },
                        span { class: "icon", Icon { name: icon } }
                        span { "{label}" }
                    }
                }
            }
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn nav_highlight_matches_section_paths() {
        assert!(is_current("/", "/"));
        assert!(!is_current("/library", "/"));
        assert!(is_current("/library", "/library"));
        assert!(is_current("/browse/Rock", "/browse"));
        assert!(!is_current("/browsex", "/browse"));
    }
}
