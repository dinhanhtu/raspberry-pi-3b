// What a network row says about the network's state to this host, and the one
// control that follows from it: a saved network that is not in use can be
// forgotten.

use dioxus::prelude::*;

use crate::dx::flash::{FlashSlot, settle};
use crate::dx::nudge::Nudge;
use crate::dx::post;
use crate::dx::read::wifi::Network;

/// The link in use is not offered: the host refuses it too, because forgetting
/// it would cut the page off.
fn can_forget(network: &Network) -> bool {
    network.saved && !network.active
}

#[component]
pub fn Tags(network: Network, path: String) -> Element {
    rsx! {
        span { class: "row tight",
            if network.active {
                span { class: "badge good", "connected" }
            } else if network.saved {
                span { class: "badge", "saved" }
            }
            if can_forget(&network) {
                Forget { ssid: network.ssid.clone(), path }
            }
        }
    }
}

/// Deleting a password is not undoable, so the first press only asks.
#[component]
fn Forget(ssid: String, path: String) -> Element {
    let slot = use_context::<FlashSlot>();
    let nudge = use_context::<Nudge>();
    let mut sure = use_signal(|| false);
    let label = if sure() { "Forget it?" } else { "Forget" };
    rsx! {
        form {
            method: "post",
            action: "/act/wifi/forget",
            onsubmit: {
                let ssid = ssid.clone();
                let path = path.clone();
                move |evt: FormEvent| {
                    evt.prevent_default();
                    if !sure() {
                        sure.set(true);
                        return;
                    }
                    sure.set(false);
                    let fields: Vec<(&'static str, String)> =
                        vec![("ssid", ssid.clone()), ("next", path.clone())];
                    spawn(async move {
                        let outcome = post::act("/act/wifi/forget", &fields).await;
                        settle(outcome, nudge, slot);
                    });
                }
            },
            input { r#type: "hidden", name: "ssid", value: "{ssid}" }
            input { r#type: "hidden", name: "next", value: "{path}" }
            button { r#type: "submit", class: "tiny danger", "{label}" }
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn network(saved: bool, active: bool) -> Network {
        Network {
            ssid: "home".to_string(),
            signal: 50,
            security: "WPA2".to_string(),
            active,
            saved,
        }
    }

    #[test]
    fn only_a_saved_network_that_is_not_in_use_can_be_forgotten() {
        assert!(can_forget(&network(true, false)));
        assert!(!can_forget(&network(true, true)));
        assert!(!can_forget(&network(false, false)));
    }
}
