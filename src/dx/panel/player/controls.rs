// Transport and MPD volume: the buttons a reader presses between tracks.
//
// Every button is a submit button of one form, so the browser's own answer -
// a form post to `/act/player/command` - is the page working without the
// client. With the client running, the press posts the same fields through
// `post::act` and the page stays where it is.
//
// `shuffle` and `repeat` exist in the MPD status the read carries, but the
// reference dashboard has no control for either (`src/app/frag/now.rs`), so the
// port does not invent one: parity first, flags as they come.

use dioxus::prelude::*;

use crate::dx::draft::Draft;
use crate::dx::flash::{FlashSlot, settle};
use crate::dx::nudge::Nudge;
use crate::dx::post;

/// The transport: previous, play/pause, stop, next.
#[component]
pub fn Transport(playing: bool, path: String) -> Element {
    let transport = if playing { "pause" } else { "play" };
    let icon = if playing { "⏸" } else { "▶" };
    // The reader a screen reader announces says what the press does, in the
    // same voice as the three beside it.
    let named = if playing { "Pause" } else { "Play" };
    rsx! {
        form {
            method: "post",
            action: "/act/player/command",
            class: "transport",
            onsubmit: move |evt: FormEvent| evt.prevent_default(),
            Command { command: "previous", label: "⏮", aria: "Previous", path: path.clone() }
            Command {
                command: transport,
                label: icon,
                aria: named,
                class: "primary play",
                path: path.clone(),
            }
            Command { command: "stop", label: "⏹", aria: "Stop", path: path.clone() }
            Command { command: "next", label: "⏭", aria: "Next", path: path.clone() }
            input { r#type: "hidden", name: "next", value: "{path}" }
        }
    }
}

/// One transport button: a submit button for the no-client path, a post of the
/// same field for the client.
#[component]
fn Command(
    command: String,
    label: String,
    aria: String,
    #[props(default)] class: String,
    path: String,
) -> Element {
    let slot = use_context::<FlashSlot>();
    let nudge = use_context::<Nudge>();
    rsx! {
        button {
            r#type: "submit",
            name: "command",
            value: "{command}",
            class: "{class}",
            "aria-label": "{aria}",
            onclick: move |evt: MouseEvent| {
                evt.prevent_default();
                let command = command.clone();
                let path = path.clone();
                spawn(async move {
                    let outcome = post::act(
                        "/act/player/command",
                        &[("command", command), ("next", path)],
                    )
                    .await;
                    settle(outcome, nudge, slot);
                });
            },
            "{label}"
        }
    }
}

/// MPD's own volume, which is the player's gain and not the Pi's mixer: the two
/// are separate controls because a card can be loud while MPD is quiet.
#[component]
pub fn Volume(volume: i64, level: Signal<Draft<i64>>, path: String) -> Element {
    let slot = use_context::<FlashSlot>();
    let nudge = use_context::<Nudge>();
    let shown = *level.cloned().show();
    // A player that has no volume to report (-1) shows the slider at zero; the
    // draft takes over as soon as the reader moves it.
    let value = if volume >= 0 { shown } else { 0 };
    let send_path = path.clone();
    let send = move || {
        let path = send_path.clone();
        spawn(async move {
            let outcome = post::act(
                "/act/player/volume",
                &[("level", shown.to_string()), ("next", path)],
            )
            .await;
            level.with_mut(|draft| {
                if outcome.good() {
                    draft.submitted(shown)
                } else {
                    draft.rejected()
                }
            });
            settle(outcome, nudge, slot);
        });
    };
    rsx! {
        form {
            method: "post",
            action: "/act/player/volume",
            class: "row",
            onsubmit: move |evt: FormEvent| {
                evt.prevent_default();
                send();
            },
            label { r#for: "mpd-level", "MPD volume" }
            input {
                id: "mpd-level",
                r#type: "range",
                name: "level",
                min: "0",
                max: "100",
                // The reader's value while unsent: the same number under the
                // finger as the one the badge shows, once it is sent.
                value: "{value}",
                oninput: move |evt| {
                    let value = evt.value().parse().unwrap_or(0);
                    level.with_mut(|draft| draft.edited(value));
                },
            }
            button { class: "tiny", "Set" }
            input { r#type: "hidden", name: "next", value: "{path}" }
        }
    }
}
