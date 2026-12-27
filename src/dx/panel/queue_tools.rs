// The small controls around the queue: Clear, remove one song, and the
// Shuffle and Repeat switches. Each posts its own `/act/queue/*` route, so one
// that has not hydrated is still a form a browser can submit.

use dioxus::prelude::*;

use crate::dx::flash::{FlashSlot, settle};
use crate::dx::held::Held;
use crate::dx::nudge::Nudge;
use crate::dx::post;
use crate::dx::timer;

/// How long an armed Clear waits for its second tap.
const ARMED_MS: u32 = 4_000;

/// Empties the queue after two taps: a queue of two hundred songs is not worth
/// losing to one stray touch. The first tap arms it and says so; the second
/// posts. A saved queue is the way back.
#[component]
pub fn Clear(path: String) -> Element {
    let slot = use_context::<FlashSlot>();
    let nudge = use_context::<Nudge>();
    let mut armed = use_signal(|| false);
    // Each arming gets a number, so an older timer cannot disarm a newer one.
    let mut arming = use_signal(|| 0u32);
    let (class, label) = if armed() {
        ("tiny danger", "Tap again to clear")
    } else {
        ("tiny", "Clear")
    };
    rsx! {
        form { method: "post", action: "/act/queue/clear",
            input { r#type: "hidden", name: "next", value: "{path}" }
            button {
                r#type: "submit",
                class: "{class}",
                onclick: move |evt: MouseEvent| {
                    evt.prevent_default();
                    arming += 1;
                    if !armed() {
                        armed.set(true);
                        let mine = arming();
                        spawn(async move {
                            timer::millis(ARMED_MS).await;
                            if arming() == mine {
                                armed.set(false);
                            }
                        });
                        return;
                    }
                    armed.set(false);
                    let path = path.clone();
                    spawn(async move {
                        let outcome = post::act("/act/queue/clear", &[("next", path)]).await;
                        settle(outcome, nudge, slot);
                    });
                },
                "{label}"
            }
        }
    }
}

/// Takes one song out of the queue.
#[component]
pub fn Remove(pos: i64, path: String) -> Element {
    let slot = use_context::<FlashSlot>();
    let nudge = use_context::<Nudge>();
    let sent = path.clone();
    rsx! {
        form {
            method: "post",
            action: "/act/queue/remove",
            onsubmit: move |evt: FormEvent| {
                evt.prevent_default();
                let path = sent.clone();
                spawn(async move {
                    let outcome = post::act(
                        "/act/queue/remove",
                        &[("pos", pos.to_string()), ("next", path)],
                    )
                    .await;
                    settle(outcome, nudge, slot);
                });
            },
            input { r#type: "hidden", name: "pos", value: "{pos}" }
            input { r#type: "hidden", name: "next", value: "{path}" }
            button { r#type: "submit", class: "rm", "aria-label": "Remove from the queue", "✕" }
        }
    }
}

/// Shuffle and Repeat. A lit button is on, and pressing it posts the opposite.
#[component]
pub fn Modes(repeat: bool, random: bool, path: String) -> Element {
    rsx! {
        div { class: "row", style: "margin-top:10px",
            Mode { mode: "random", label: "Shuffle", actual: random, path: path.clone() }
            Mode { mode: "repeat", label: "Repeat", actual: repeat, path }
        }
    }
}

#[component]
fn Mode(mode: &'static str, label: &'static str, actual: bool, path: String) -> Element {
    let slot = use_context::<FlashSlot>();
    let nudge = use_context::<Nudge>();
    let held = use_context::<Held>();
    let key = format!("mode:{mode}");
    let on = held.flag(&key, actual);
    let to = if on { "0" } else { "1" };
    let class = if on { "tiny on" } else { "tiny" };
    let next = path.clone();
    rsx! {
        form {
            method: "post",
            action: "/act/queue/mode",
            onsubmit: move |evt: FormEvent| {
                evt.prevent_default();
                let path = path.clone();
                // The switch shows the new state on the press, and the Pi's
                // answer either keeps it or gives the old one back.
                let press = held.ask(key.clone(), to);
                spawn(async move {
                    let outcome = post::act(
                        "/act/queue/mode",
                        &[
                            ("mode", mode.to_string()),
                            ("on", to.to_string()),
                            ("next", path),
                        ],
                    )
                    .await;
                    let good = outcome.good();
                    settle(outcome, nudge, slot);
                    press.answered(good).await;
                });
            },
            input { r#type: "hidden", name: "mode", value: "{mode}" }
            input { r#type: "hidden", name: "on", value: "{to}" }
            input { r#type: "hidden", name: "next", value: "{next}" }
            button { r#type: "submit", class: "{class}", "aria-pressed": "{on}", "{label}" }
        }
    }
}

#[cfg(all(test, feature = "server"))]
mod tests {
    use super::*;

    #[component]
    fn Harness(repeat: bool, random: bool) -> Element {
        FlashSlot::provide(crate::format::Flash::default());
        Nudge::provide();
        Held::provide();
        rsx! {
            Modes { repeat, random, path: "/".to_string() }
            Remove { pos: 7, path: "/".to_string() }
            Clear { path: "/".to_string() }
        }
    }

    fn page(repeat: bool, random: bool) -> String {
        dioxus::ssr::render_element(rsx! { Harness { repeat, random } })
    }

    #[test]
    fn a_lit_switch_is_on_and_posts_the_opposite() {
        let body = page(true, false);
        let repeat = &body[body.find("Repeat").unwrap() - 120..];
        assert!(repeat.contains(r#"class="tiny on""#), "{body}");
        assert!(repeat.contains(r#"aria-pressed="true""#));
        let shuffle = &body[..body.find("Shuffle").unwrap()];
        assert!(shuffle.contains(r#"class="tiny""#), "{body}");
        // The switch that is off asks for on, the one that is on asks for off.
        assert!(body.contains(r#"name="on" value="1""#));
        assert!(body.contains(r#"name="on" value="0""#));
    }

    #[test]
    fn remove_and_unarmed_clear_post_without_a_confirmation_field() {
        let body = page(false, false);
        assert!(body.contains(r#"action="/act/queue/remove""#));
        assert!(body.contains(r#"name="pos" value="7""#));
        assert!(body.contains(r#"action="/act/queue/clear""#));
        assert!(body.contains(">Clear<"));
    }
}
