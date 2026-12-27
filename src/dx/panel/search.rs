// Library search: a GET form that reloads /browse with `q`, and the songs it
// found. Each result queues or plays like a file in the folder browser, so a
// song can be found by what it is called rather than where it lives.
//
// The form has no `action`: it submits to the page it is on, which is what
// makes it a plain link a browser without the client can follow.

use dioxus::prelude::*;

use super::browse::QueueForm;
use crate::dx::read::{Browse as Found, BrowseFile, Read};
use crate::format;

/// The search box, and under it the answer when one was asked for.
#[component]
pub fn Search(q: String, read: Read<Found>) -> Element {
    let here = format!("/browse?q={}", format::encode_component(&q));
    let hits = read.value.files;
    rsx! {
        section { class: "card full",
            h2 { "Search" }
            form { method: "get", class: "row",
                input {
                    r#type: "text",
                    name: "q",
                    value: "{q}",
                    placeholder: "Title, artist or album",
                    autocomplete: "off",
                    enterkeyhint: "search",
                    "aria-label": "Search the library",
                }
                button { class: "tiny primary", "Search" }
                if !q.is_empty() {
                    a { class: "chip", href: "/browse", "Browse folders" }
                }
            }
            if let Some(text) = read.error {
                p { class: "banner warn", "{text}" }
            } else if !q.is_empty() && hits.is_empty() {
                p { class: "empty", "No songs match “{q}”." }
            }
            if !hits.is_empty() {
                p { class: "muted small", style: "margin:10px 0 0", "{hits.len()} shown" }
                ul { class: "list",
                    for file in hits {
                        FileRow { key: "{file.path}", file, next: here.clone() }
                    }
                }
            }
        }
    }
}

/// One song with its Queue and Play now buttons.
#[component]
pub fn FileRow(file: BrowseFile, next: String) -> Element {
    // An untagged file has no title; its name is the only thing to tap.
    let title = if file.title.is_empty() {
        &file.name
    } else {
        &file.title
    };
    rsx! {
        li {
            div { class: "spread",
                div {
                    div { class: "t", "{title}" }
                    div { class: "muted small", "{file.artist}" }
                }
                span { class: "muted small mono", "{format::duration(file.time as f64)}" }
            }
            QueueForm { target: file.path.clone(), next, now: true, label: "Queue" }
        }
    }
}
