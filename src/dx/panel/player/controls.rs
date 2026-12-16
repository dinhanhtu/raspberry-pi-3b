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

use crate::dx::debounce::{SETTLE_MS, use_debounce};
use crate::dx::draft::Draft;
use crate::dx::flash::{FlashSlot, settle};
use crate::dx::icons::Icon;
use crate::dx::nudge::Nudge;
use crate::dx::post;
use crate::dx::timer;

/// How long a press is believed before the Pi's own answer is: a track that
/// cannot start (an empty queue) must not leave the button lying.
const HOLD_MS: u32 = 3000;

/// A press the page shows before the Pi has answered: the state the reader had
/// (`from`) and the one the press asks for (`to`). It holds only while the
/// player still reports `from`, so the Pi's answer replaces it without a reset.
type Asked = Signal<Option<(bool, bool)>>;

/// The transport: previous, play/pause, stop, next.
#[component]
pub fn Transport(playing: bool, path: String) -> Element {
    let asked: Asked = use_signal(|| None);
    let actual = playing;
    let playing = match asked() {
        Some((from, to)) if from == actual => to,
        _ => actual,
    };
    let transport = if playing { "pause" } else { "play" };
    // The reader a screen reader announces says what the press does, in the
    // same voice as the three beside it.
    let named = if playing { "Pause" } else { "Play" };
    rsx! {
        form {
            method: "post",
            action: "/act/player/command",
            class: "transport",
            onsubmit: move |evt: FormEvent| evt.prevent_default(),
            Command { command: "previous", icon: "previous", aria: "Previous", path: path.clone(), actual, asked }
            Command {
                command: transport,
                icon: transport,
                aria: named,
                class: "primary play",
                path: path.clone(),
                actual,
                asked,
            }
            Command { command: "stop", icon: "stop", aria: "Stop", path: path.clone(), actual, asked }
            Command { command: "next", icon: "next", aria: "Next", path: path.clone(), actual, asked }
            input { r#type: "hidden", name: "next", value: "{path}" }
        }
    }
}

/// One transport button: a submit button for the no-client path, a post of the
/// same field for the client.
#[component]
fn Command(
    command: String,
    icon: String,
    aria: String,
    #[props(default)] class: String,
    path: String,
    actual: bool,
    asked: Asked,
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
                // The icon moves on the press; the Pi is told after.
                let target = match command.as_str() {
                    "play" => Some(true),
                    "pause" | "stop" => Some(false),
                    _ => None,
                };
                let press = target.map(|to| (actual, to));
                if press.is_some() {
                    asked.set(press);
                }
                spawn(async move {
                    let outcome = post::act(
                        "/act/player/command",
                        &[("command", command), ("next", path)],
                    )
                    .await;
                    let good = outcome.good();
                    settle(outcome, nudge, slot);
                    if press.is_some() {
                        if good {
                            timer::millis(HOLD_MS).await;
                        }
                        // A later press owns the slot now; leave its answer be.
                        if *asked.peek() == press {
                            asked.set(None);
                        }
                    }
                });
            },
            Icon { name: icon }
        }
    }
}

/// MPD's own volume, which is the player's gain and not the Pi's mixer: the two
/// are separate controls because a card can be loud while MPD is quiet.
#[component]
pub fn Volume(volume: i64, level: Signal<Draft<i64>>, path: String) -> Element {
    let slot = use_context::<FlashSlot>();
    let nudge = use_context::<Nudge>();
    let debounce = use_debounce();
    let shown = *level.cloned().show();
    // A player that has no volume to report (-1) shows the slider at zero; the
    // draft takes over as soon as the reader moves it.
    let value = if volume >= 0 { shown } else { 0 };
    let submit_path = path.clone();
    let input_path = path.clone();
    rsx! {
        form {
            method: "post",
            action: "/act/player/volume",
            class: "row",
            onsubmit: move |evt: FormEvent| {
                evt.prevent_default();
                send_level(level, submit_path.clone(), nudge, slot);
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
                // The level goes out once the slider rests: no button to press.
                oninput: move |evt| {
                    let value = evt.value().parse().unwrap_or(0);
                    level.with_mut(|draft| draft.edited(value));
                    let path = input_path.clone();
                    debounce.after(SETTLE_MS, move || send_level(level, path, nudge, slot));
                },
            }
            input { r#type: "hidden", name: "next", value: "{path}" }
        }
    }
}

/// Send what the slider shows now and keep it there until the Pi answers; a
/// refusal gives the slider back to the value the player holds.
fn send_level(mut level: Signal<Draft<i64>>, path: String, nudge: Nudge, slot: FlashSlot) {
    let value = *level.peek().show();
    spawn(async move {
        let outcome = post::act(
            "/act/player/volume",
            &[("level", value.to_string()), ("next", path)],
        )
        .await;
        level.with_mut(|draft| {
            if outcome.good() {
                draft.submitted(value)
            } else {
                draft.rejected()
            }
        });
        settle(outcome, nudge, slot);
    });
}
