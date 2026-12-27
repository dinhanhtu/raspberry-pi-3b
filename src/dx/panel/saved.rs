// Saved queues: keep the queue under a name, and bring one back later.
//
// MPD stores each as a playlist file, so a saved queue survives a restart and
// a reload of the queue is one tap. Loading replaces the queue and starts it.

use dioxus::prelude::*;

use crate::dx::api;
use crate::dx::flash::{FlashSlot, settle};
use crate::dx::nudge::Nudge;
use crate::dx::poll;
use crate::dx::post;
use crate::dx::routes::Route;

/// Post one form in place and say whether the Pi took it.
async fn send(
    url: &'static str,
    fields: Vec<(&'static str, String)>,
    nudge: Nudge,
    slot: FlashSlot,
) -> bool {
    let outcome = post::act(url, &fields).await;
    let good = outcome.good();
    settle(outcome, nudge, slot);
    good
}

#[component]
pub fn Saved() -> Element {
    let shown = poll::live(10, api::panel_saved)?;
    let path = use_route::<Route>().to_string();
    let slot = use_context::<FlashSlot>();
    let nudge = use_context::<Nudge>();
    let mut name = use_signal(String::new);
    let read = shown().unwrap_or_default();
    let save_path = path.clone();

    rsx! {
        section { class: "card",
            h2 { "Saved queues" }
            form {
                method: "post",
                action: "/act/queue/save",
                class: "row",
                onsubmit: move |evt: FormEvent| {
                    evt.prevent_default();
                    let fields = vec![("name", name()), ("next", save_path.clone())];
                    spawn(async move {
                        if send("/act/queue/save", fields, nudge, slot).await {
                            name.set(String::new());
                        }
                    });
                },
                input {
                    r#type: "text",
                    name: "name",
                    maxlength: "64",
                    placeholder: "Friday mix",
                    "aria-label": "Name for the queue",
                    value: "{name}",
                    oninput: move |evt| name.set(evt.value()),
                }
                input { r#type: "hidden", name: "next", value: "{path}" }
                button { class: "tiny primary", "Save queue" }
            }
            if let Some(text) = read.error.clone() {
                p { class: "banner err", "{text}" }
            }
            if read.value.is_empty() {
                p { class: "empty", style: "margin-top:10px",
                    "Nothing saved yet. Save the queue under a name to load it again later."
                }
            } else {
                ul { class: "list", style: "margin-top:10px",
                    for saved in read.value.clone() {
                        li { key: "{saved}", class: "spread",
                            span { class: "t", "{saved}" }
                            div { class: "row tight",
                                Named { url: "/act/queue/restore", label: "Load", class: "tiny primary", name: saved.clone(), path: path.clone() }
                                Named { url: "/act/queue/forget", label: "Delete", class: "tiny danger", name: saved.clone(), path: path.clone() }
                            }
                        }
                    }
                }
            }
        }
    }
}

/// One button that posts a saved queue's name to `url`.
#[component]
fn Named(
    url: &'static str,
    label: &'static str,
    class: &'static str,
    name: String,
    path: String,
) -> Element {
    let slot = use_context::<FlashSlot>();
    let nudge = use_context::<Nudge>();
    let (sent_name, sent_path) = (name.clone(), path.clone());
    rsx! {
        form {
            method: "post",
            action: "{url}",
            onsubmit: move |evt: FormEvent| {
                evt.prevent_default();
                let fields = vec![("name", sent_name.clone()), ("next", sent_path.clone())];
                spawn(async move {
                    send(url, fields, nudge, slot).await;
                });
            },
            input { r#type: "hidden", name: "name", value: "{name}" }
            input { r#type: "hidden", name: "next", value: "{path}" }
            button { class: "{class}", "{label}" }
        }
    }
}

#[cfg(all(test, feature = "server"))]
mod tests {
    use super::*;

    #[component]
    fn Harness() -> Element {
        FlashSlot::provide(crate::format::Flash::default());
        Nudge::provide();
        rsx! {
            Named { url: "/act/queue/restore", label: "Load", class: "tiny primary", name: "Rock & \"Roll\"".to_string(), path: "/".to_string() }
        }
    }

    #[test]
    fn a_saved_name_is_escaped_into_the_form_it_posts() {
        let body = dioxus::ssr::render_element(rsx! { Harness {} });
        assert!(body.contains(r#"action="/act/queue/restore""#));
        assert!(body.contains("Rock &#38; &#34;Roll&#34;"), "{body}");
        assert!(!body.contains(r#"value="Rock & "Roll"""#));
    }
}
