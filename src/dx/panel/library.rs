// The library panel: what minidlna indexed, whether the services that serve it
// are up, and the folders to start browsing from.
//
// The markup is `src/app/frag/library.rs`'s - the same card, the same four
// stats, the same four service badges and the same folder chips - polled at the
// topcoat panel's own fifteen seconds. A folder chip is a plain link: the
// browser page it opens is a page of its own, not a state of this card.

use dioxus::prelude::*;

use crate::dx::api;
use crate::dx::flash::{FlashSlot, settle};
use crate::dx::held::Held;
use crate::dx::nudge::Nudge;
use crate::dx::poll;
use crate::dx::post;
use crate::dx::read::{LibraryRead, Read};
use crate::dx::routes::Route;
use crate::format;

#[component]
pub fn Library() -> Element {
    let shown = poll::live(15, api::panel_library)?;
    let path = use_route::<Route>().to_string();
    rsx! {
        match shown() {
            None => rsx! {
                section { class: "card full",
                    p { class: "muted", "reading the host…" }
                }
            },
            Some(read) => rsx! {
                Card { read, path }
            },
        }
    }
}

#[component]
fn Card(read: Read<LibraryRead>, path: String) -> Element {
    let slot = use_context::<FlashSlot>();
    let nudge = use_context::<Nudge>();
    let held = use_context::<Held>();
    let rescan_label = held.show("library:rescan", "Rescan minidlna");
    let LibraryRead { status, folders } = read.value;
    let stats = status.stats;
    let source_tone = if stats.source == "minidlna db" {
        "good"
    } else {
        "warn"
    };
    let count = |value: Option<i64>| value.map_or_else(|| "–".to_string(), |n| n.to_string());
    let tiles = [
        ("Tracks", stats.tracks.to_string()),
        ("Size", format::bytes(stats.bytes)),
        ("Artists", count(stats.artists)),
        ("Albums", count(stats.albums)),
    ];
    let services = [
        ("minidlna", status.services.minidlna),
        ("mpd", status.services.mpd),
        ("upmpdcli", status.services.upmpdcli),
        ("smbd", status.services.smbd),
    ];

    rsx! {
        section { class: "card full",
            div { class: "spread",
                h2 { "Library" }
                span { class: "row",
                    span { class: "badge {source_tone}", "{stats.source}" }
                    span { class: "muted small", "{status.scanned}" }
                }
            }
            div { class: "grid",
                for (key , value) in tiles {
                    div { key: "{key}", class: "stat",
                        div { class: "k", "{key}" }
                        div { class: "v", "{value}" }
                    }
                }
            }
            div { class: "row", style: "margin-top:12px",
                for (label , state) in services {
                    span { key: "{label}", class: "row tight",
                        span { class: "muted small", "{label}" }
                        span {
                            class: if state == "active" { "badge good" } else { "badge bad" },
                            "{state}"
                        }
                    }
                }
            }
            form {
                method: "post",
                action: "/act/library/rescan",
                class: "row",
                style: "margin-top:10px",
                onsubmit: {
                    let path = path.clone();
                    move |evt: FormEvent| {
                        evt.prevent_default();
                        let path = path.clone();
                        let press = held.ask("library:rescan", "Rescanning…");
                        spawn(async move {
                            let outcome = post::act("/act/library/rescan", &[("next", path)]).await;
                            let good = outcome.good();
                            settle(outcome, nudge, slot);
                            press.answered(good).await;
                        });
                    }
                },
                input { r#type: "hidden", name: "next", value: "{path}" }
                button { r#type: "submit", class: "tiny", "{rescan_label}" }
            }
            h2 { style: "margin-top:18px", "Folders" }
            if folders.is_empty() {
                p { class: "empty", "No folders in the music directory." }
            } else {
                div { class: "chips",
                    for folder in folders {
                        a {
                            key: "{folder.name}",
                            class: "chip",
                            href: "/browse?path={format::encode_component(&folder.name)}",
                            span { "{folder.name}" }
                            span { class: "muted small mono", "{folder.count}" }
                        }
                    }
                }
            }
            p { class: "muted small", style: "margin-bottom:0", "{status.music_dir}" }
            a { class: "link small", href: "/browse", "Open the browser" }
        }
    }
}

/// The card with every state its markup branches on: a fallback index with a
/// service down and a missing artist count, over two folders.
#[cfg(all(test, feature = "server"))]
pub(crate) fn rendered_panel() -> String {
    dioxus::ssr::render_element(rsx! {
        Harness { read: one_of_every_state() }
    })
}

#[cfg(all(test, feature = "server"))]
#[component]
fn Harness(read: Read<LibraryRead>) -> Element {
    FlashSlot::provide(crate::format::Flash::default());
    Nudge::provide();
    Held::provide();
    rsx! {
        Card { read, path: "/library".to_string() }
    }
}

#[cfg(all(test, feature = "server"))]
fn one_of_every_state() -> Read<LibraryRead> {
    use crate::dx::read::library::{Folder, LibraryStats, LibraryStatus, Services};
    Read::ok(LibraryRead {
        status: LibraryStatus {
            stats: LibraryStats {
                tracks: 1234,
                bytes: 5_000_000_000,
                artists: None,
                albums: Some(80),
                source: "filesystem walk".to_string(),
            },
            music_dir: "/mnt/data/music".to_string(),
            scanned: "3 h ago".to_string(),
            services: Services {
                minidlna: "active".to_string(),
                mpd: "inactive".to_string(),
                upmpdcli: "active".to_string(),
                smbd: "failed".to_string(),
            },
        },
        folders: vec![
            Folder {
                name: "Rock & Roll".to_string(),
                count: 12,
            },
            Folder {
                name: "Dance".to_string(),
                count: 3,
            },
        ],
    })
}
