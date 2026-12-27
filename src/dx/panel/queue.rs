// The queue card and the way into the library.
//
// The window is the server's choice (a hundred-odd entries around the current
// song), so the card draws rows and posts a position: nothing here walks the
// playlist. The row's own form is the play action, so a row is a link a browser
// without the client can follow.
//
// The library form below it is the reference's "Queue from the library" card
// (`src/app/index.rs`): a path relative to the music directory, and a checkbox
// that empties the queue first.

use dioxus::prelude::*;

use crate::dx::api;
use crate::dx::draft::Draft;
use crate::dx::flash::{FlashSlot, settle};
use crate::dx::held::Held;
use crate::dx::nudge::Nudge;
use crate::dx::panel::queue_tools::{Clear, Remove};
use crate::dx::poll;
use crate::dx::post;
use crate::dx::read::{QueueEntry, QueueRead};
use crate::dx::routes::Route;
use crate::format;

#[component]
pub fn Queue() -> Element {
    let shown = poll::live(5, api::panel_queue)?;
    let path = use_route::<Route>().to_string();
    let held = use_context::<Held>();
    use_effect(move || {
        if let Some(read) = shown() {
            held.remember(&read.value.entries);
        }
    });

    rsx! {
        match shown() {
            None => rsx! {
                section { class: "card full", p { class: "muted", "reading the host…" } }
            },
            Some(read) => rsx! {
                section { class: "card full",
                    div { class: "spread",
                        h2 { "Queue" }
                        if read.value.length > 0 {
                            span { class: "muted small mono", "{window(&read.value)}" }
                            Clear { path: path.clone() }
                        }
                    }
                    if let Some(text) = read.error.clone() {
                        p { class: "banner err", "{text}" }
                    }
                    if read.value.entries.is_empty() {
                        p { class: "empty",
                            "The queue is empty — queue a folder from the form below."
                        }
                    } else {
                        ul { class: "queue",
                            for entry in read.value.entries.clone() {
                                Row {
                                    current: entry.pos.to_string() == held.show("queue:pos", &read.value.pos.to_string()),
                                    entry,
                                    path: path.clone(),
                                }
                            }
                        }
                    }
                }
            },
        }
    }
}

/// `first–last of total`, so a window says how much of the playlist it is.
fn window(queue: &QueueRead) -> String {
    if queue.entries.is_empty() {
        return String::new();
    }
    let first = queue.entries.first().map_or(0, |entry| entry.pos);
    let last = queue.entries.last().map_or(0, |entry| entry.pos + 1);
    format!("{first}–{last} of {}", queue.length)
}

#[component]
fn Row(current: bool, entry: QueueEntry, path: String) -> Element {
    let slot = use_context::<FlashSlot>();
    let nudge = use_context::<Nudge>();
    let held = use_context::<Held>();
    let tone = if current { "cur" } else { "" };
    let time = format::duration(entry.time as f64);
    let pos = entry.pos;
    let detail = if entry.artist.is_empty() {
        time
    } else {
        format!("{} · {time}", entry.artist)
    };
    let title = entry.title.clone();
    let submit_path = path.clone();
    rsx! {
        li { key: "{pos}", class: "{tone}",
            form {
                method: "post",
                action: "/act/player/play",
                onsubmit: move |evt: FormEvent| {
                    evt.prevent_default();
                    let path = submit_path.clone();
                    // The highlight moves to this row on the press.
                    let press = held.ask("queue:pos", pos.to_string());
                    spawn(async move {
                        let outcome = post::act(
                            "/act/player/play",
                            &[("pos", pos.to_string()), ("next", path)],
                        )
                        .await;
                        let good = outcome.good();
                        settle(outcome, nudge, slot);
                        press.answered(good).await;
                    });
                },
                input { r#type: "hidden", name: "pos", value: "{pos}" }
                input { r#type: "hidden", name: "next", value: "{path}" }
                button { r#type: "submit",
                    span { class: "title", "{title}" }
                    span { class: "time", "{detail}" }
                }
            }
            Remove { pos, path: path.clone() }
        }
    }
}

/// Queue a folder, or the whole library.
#[component]
pub fn FromLibrary() -> Element {
    let path = use_route::<Route>().to_string();
    let slot = use_context::<FlashSlot>();
    let nudge = use_context::<Nudge>();
    let held = use_context::<Held>();
    let mut folder = use_signal(|| Draft::new(String::new()));
    let mut replace = use_signal(|| false);

    let add_path = path.clone();
    let queue = move || {
        let typed = folder.cloned();
        let wanted = typed.show().clone();
        let replace = replace.cloned();
        let next = add_path.clone();
        let press = held.ask("queue:add", "Queued");
        spawn(async move {
            let mut fields = vec![("path", wanted)];
            if replace {
                fields.push(("replace", "1".to_string()));
            }
            fields.push(("next", next));
            let outcome = post::act("/act/player/add", &fields).await;
            let good = outcome.good();
            folder.with_mut(|draft| {
                if outcome.good() {
                    // The folder is in the queue: the field is empty again so a
                    // second press does not queue it twice by accident.
                    draft.submitted(String::new())
                } else {
                    draft.rejected()
                }
            });
            settle(outcome, nudge, slot);
            press.answered(good).await;
        });
    };

    let load_path = path.clone();
    let load = move || {
        let next = load_path.clone();
        let press = held.ask("queue:load", "Queued");
        spawn(async move {
            let outcome = post::act("/act/player/load", &[("next", next)]).await;
            let good = outcome.good();
            settle(outcome, nudge, slot);
            press.answered(good).await;
        });
    };
    let shown = folder.cloned().show().clone();
    let add_label = held.show("queue:add", "Queue");
    let load_label = held.show("queue:load", "Queue the whole library");

    rsx! {
        section { class: "card",
            h2 { "Queue from the library" }
            form {
                method: "post",
                action: "/act/player/add",
                class: "stack",
                onsubmit: move |evt: FormEvent| {
                    evt.prevent_default();
                    queue();
                },
                input {
                    r#type: "text",
                    name: "path",
                    placeholder: "Rock/Old",
                    "aria-label": "Folder or file relative to the music directory",
                    value: "{shown}",
                    oninput: move |evt| {
                        let value = evt.value();
                        folder.with_mut(|draft| draft.edited(value));
                    },
                }
                div { class: "row",
                    label { class: "check",
                        input {
                            r#type: "checkbox",
                            name: "replace",
                            value: "1",
                            checked: replace(),
                            onchange: move |evt: FormEvent| replace.set(evt.checked()),
                        }
                        " replace the queue"
                    }
                    button { class: "primary", "{add_label}" }
                }
                input { r#type: "hidden", name: "next", value: "{path}" }
            }
            form {
                method: "post",
                action: "/act/player/load",
                class: "row",
                style: "margin-top:10px",
                onsubmit: move |evt: FormEvent| {
                    evt.prevent_default();
                    load();
                },
                input { r#type: "hidden", name: "next", value: "{path}" }
                button { class: "tiny", "{load_label}" }
            }
        }
    }
}
