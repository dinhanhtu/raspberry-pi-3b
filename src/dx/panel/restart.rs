// The restart card: one button that reboots the Pi.
//
// It takes two taps. The first arms the button and says so; it disarms by
// itself after a few seconds, so a tap that was meant for something else never
// leaves a live reboot waiting. Only the second tap posts `confirm=yes`: the
// markup carries no such field, so a form that has not hydrated cannot reboot.

use dioxus::prelude::*;

use crate::dx::flash::{FlashSlot, settle};
use crate::dx::nudge::Nudge;
use crate::dx::post;
use crate::dx::routes::Route;
use crate::dx::timer;

/// How long an armed button waits for its second tap.
const ARMED_MS: u32 = 5_000;

#[component]
pub fn Restart() -> Element {
    let path = use_route::<Route>().to_string();
    rsx! { Card { path } }
}

#[component]
fn Card(path: String) -> Element {
    let slot = use_context::<FlashSlot>();
    let nudge = use_context::<Nudge>();
    let mut armed = use_signal(|| false);
    // Each arming gets a number, so an older timer cannot disarm a newer one.
    let mut arming = use_signal(|| 0u32);
    let (class, label) = if armed() {
        ("tiny danger", "Tap again to reboot")
    } else {
        ("tiny", "Reboot")
    };
    rsx! {
        section { class: "card full",
            div { class: "spread",
                h2 { "Restart" }
                form { method: "post", action: "/act/system/reboot",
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
                                let outcome = post::act(
                                    "/act/system/reboot",
                                    &[("confirm", "yes".to_string()), ("next", path)],
                                )
                                .await;
                                settle(outcome, nudge, slot);
                            });
                        },
                        "{label}"
                    }
                }
            }
            p { class: "muted small", style: "margin-bottom:0",
                "Restarts the whole Pi. The dashboard and the music stop for about a minute."
            }
        }
    }
}

/// The card as the page draws it before anyone taps.
#[cfg(all(test, feature = "server"))]
pub(crate) fn rendered_panel() -> String {
    dioxus::ssr::render_element(rsx! { Harness {} })
}

#[cfg(all(test, feature = "server"))]
#[component]
fn Harness() -> Element {
    FlashSlot::provide(crate::format::Flash::default());
    Nudge::provide();
    rsx! { Card { path: "/system".to_string() } }
}

#[cfg(all(test, feature = "server"))]
mod tests {
    use super::*;

    #[test]
    fn the_unarmed_card_posts_a_reboot_it_cannot_confirm() {
        let body = rendered_panel();
        assert_eq!(body.matches("<form").count(), 1);
        assert!(body.contains(r#"action="/act/system/reboot""#));
        assert!(body.contains(r#"name="next""#));
        assert!(
            !body.contains("confirm"),
            "the markup must not carry the confirmation"
        );
        assert!(body.contains(">Reboot<"));
    }
}
