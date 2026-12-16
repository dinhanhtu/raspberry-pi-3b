// The folder browser: one level of MPD's database, with a queue button on
// every folder and file.
//
// The level is the page's own - its path is the URL's `path` - so it is read once
// when the page opens and not polled: the topcoat page was not live either, and
// a list a reader is scrolling must not move under them. Walking into a folder
// is a link, which is a page load of the next level. A queue press posts in
// place and leaves the list where it is; the banner says what was queued.

use dioxus::prelude::*;

use crate::dx::api;
use crate::dx::flash::{FlashSlot, settle};
use crate::dx::held::Held;
use crate::dx::nudge::Nudge;
use crate::dx::post;
use crate::dx::read::{Browse as Level, Read};
use crate::format;

/// The folder a page was asked for. The query is decoded one component at a
/// time, so an `&` or `=` inside a folder's name survives: the router's own
/// query fields decode the whole string first and split it after.
fn level_path(query: &str) -> String {
    format::query_value(Some(query), "path").unwrap_or_default()
}

#[component]
pub fn Browse() -> Element {
    let query = use_server_future(api::page_query)?;
    let asked = level_path(
        &query()
            .and_then(std::result::Result::ok)
            .unwrap_or_default(),
    );
    let level = use_server_future(move || api::panel_browse(asked.clone()))?;
    let read = level()
        .and_then(std::result::Result::ok)
        .unwrap_or_default();
    rsx! {
        Card { read }
    }
}

fn browse_href(path: &str) -> String {
    format!("/browse?path={}", format::encode_component(path))
}

/// The links from the music root down to this level, each opening its own.
fn crumbs(path: &str) -> Vec<(String, String)> {
    let mut crumbs = vec![("music".to_string(), String::new())];
    let mut accrued = String::new();
    for part in path.split('/').filter(|part| !part.is_empty()) {
        if !accrued.is_empty() {
            accrued.push('/');
        }
        accrued.push_str(part);
        crumbs.push((part.to_string(), accrued.clone()));
    }
    crumbs
}

#[component]
fn Card(read: Read<Level>) -> Element {
    let error = read.error;
    let Level {
        path: folder,
        parent,
        directories,
        files,
    } = read.value;
    let here = browse_href(&folder);
    let shown = if folder.is_empty() {
        "/".to_string()
    } else {
        folder.clone()
    };
    let nothing = directories.is_empty() && files.is_empty();

    rsx! {
        section { class: "card full",
            div { class: "spread",
                h2 { "Browse" }
                span { class: "muted small mono", "{shown}" }
            }
            nav { class: "crumbs", "aria-label": "Path",
                for (name , target) in crumbs(&folder) {
                    a { key: "{target}", href: browse_href(&target), "{name}" }
                }
            }
            if let Some(text) = error {
                p { class: "banner warn", "{text}" }
            }
            div { class: "row",
                if let Some(parent) = parent {
                    a { class: "chip", href: browse_href(&parent), "↑ Up" }
                }
                if !folder.is_empty() {
                    QueueForm { target: folder.clone(), next: here.clone(), now: false, label: "Queue this folder" }
                }
                a { class: "chip", href: "/", "Player" }
            }
            if nothing {
                p { class: "empty", "Nothing here." }
            }
            if !directories.is_empty() {
                ul { class: "list",
                    for directory in directories {
                        li { key: "{directory.path}", class: "spread",
                            a { class: "link", href: browse_href(&directory.path), "📁 {directory.name}" }
                            QueueForm { target: directory.path.clone(), next: here.clone(), now: false, label: "Queue" }
                        }
                    }
                }
            }
            if !files.is_empty() {
                ul { class: "list",
                    for file in files {
                        li { key: "{file.path}",
                            div { class: "spread",
                                div {
                                    div { class: "t", "{file.title}" }
                                    div { class: "muted small", "{file.artist}" }
                                }
                                span { class: "muted small mono", "{format::duration(file.time as f64)}" }
                            }
                            QueueForm { target: file.path.clone(), next: here.clone(), now: true, label: "Queue" }
                        }
                    }
                }
            }
        }
    }
}

/// The add form of one entry. A file also offers "Play now" - the same post
/// with `replace=1`; a folder or the level itself only queues.
#[component]
fn QueueForm(target: String, next: String, now: bool, label: &'static str) -> Element {
    let slot = use_context::<FlashSlot>();
    let nudge = use_context::<Nudge>();
    let held = use_context::<Held>();
    let style = if now { "margin-top:6px" } else { "" };
    // Each button of each entry says what its press did, until the Pi's own
    // answer is in.
    let queue_key = format!("browse:{target}:0");
    let play_key = format!("browse:{target}:1");
    let queue_label = held.show(&queue_key, label);
    let play_label = held.show(&play_key, "Play now");
    let press = {
        let target = target.clone();
        let next = next.clone();
        move |replace: &'static str| {
            let target = target.clone();
            let next = next.clone();
            let asked = held.ask(
                format!("browse:{target}:{replace}"),
                if replace == "1" { "Playing" } else { "Queued" },
            );
            spawn(async move {
                let outcome = post::act(
                    "/act/player/add",
                    &[
                        ("path", target),
                        ("next", next),
                        ("replace", replace.to_string()),
                    ],
                )
                .await;
                let good = outcome.good();
                settle(outcome, nudge, slot);
                asked.answered(good).await;
            });
        }
    };
    let queue = press.clone();
    rsx! {
        form { method: "post", action: "/act/player/add", class: "row", style: "{style}",
            input { r#type: "hidden", name: "path", value: "{target}" }
            input { r#type: "hidden", name: "next", value: "{next}" }
            button {
                r#type: "submit",
                class: "tiny",
                name: "replace",
                value: "0",
                onclick: move |evt: MouseEvent| {
                    evt.prevent_default();
                    queue("0");
                },
                "{queue_label}"
            }
            if now {
                button {
                    r#type: "submit",
                    class: "tiny primary",
                    name: "replace",
                    value: "1",
                    onclick: move |evt: MouseEvent| {
                        evt.prevent_default();
                        press("1");
                    },
                    "{play_label}"
                }
            }
        }
    }
}

/// A level with a folder open: an entry of each kind under a path with a
/// parent, which the capture's root level never had.
#[cfg(all(test, feature = "server"))]
pub(crate) fn rendered_panel() -> String {
    dioxus::ssr::render_element(rsx! {
        Harness { read: one_of_every_row() }
    })
}

#[cfg(all(test, feature = "server"))]
#[component]
fn Harness(read: Read<Level>) -> Element {
    FlashSlot::provide(crate::format::Flash::default());
    Nudge::provide();
    Held::provide();
    rsx! {
        Card { read }
    }
}

#[cfg(all(test, feature = "server"))]
fn one_of_every_row() -> Read<Level> {
    use crate::dx::read::{BrowseDir, BrowseFile};
    Read::ok(Level {
        path: "Rock & Roll/Old".to_string(),
        parent: Some("Rock & Roll".to_string()),
        directories: vec![BrowseDir {
            path: "Rock & Roll/Old/Live".to_string(),
            name: "Live".to_string(),
        }],
        files: vec![BrowseFile {
            path: "Rock & Roll/Old/one.flac".to_string(),
            name: "one.flac".to_string(),
            title: "One".to_string(),
            artist: "Band".to_string(),
            time: 185,
        }],
    })
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_folder_with_an_ampersand_or_equals_keeps_its_name() {
        assert_eq!(
            level_path("path=Rock%20%26%20Roll%2FOld&ok=Queued%203%20tracks"),
            "Rock & Roll/Old"
        );
        assert_eq!(level_path("path=A%3DB"), "A=B");
        assert_eq!(level_path("ok=Queued"), "");
        assert_eq!(level_path(""), "");
    }
}
