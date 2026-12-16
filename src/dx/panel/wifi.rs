// The Wi-Fi panel and the networks its last scan found.
//
// The markup is the topcoat build's, split the way its pages are: `/wifi`
// renders the panel (`src/app/frag/wifi.rs` - the link, its meter and the
// disconnect control) over the page's own networks card (`src/app/wifi.rs`).
// Both read one answer, because a scan's result is cached on the host and the
// page that follows a scan reads it from there.
//
// A join posts the same three fields the topcoat form did, from a password the
// row holds in its own signal - a poll every fifteen seconds must not take
// back what is being typed. A scan does not navigate: it would blank the link
// the browser is reading over, so the reply comes back as a flash and the
// panel keeps polling.

use dioxus::prelude::*;

use crate::dx::api;
use crate::dx::flash::{FlashSlot, settle};
use crate::dx::held::{Held, Press};
use crate::dx::nudge::Nudge;
use crate::dx::poll;
use crate::dx::post;
use crate::dx::read::wifi::Network;
use crate::dx::read::{Read, WifiRead};
use crate::dx::routes::Route;
use crate::format;

#[component]
pub fn Wifi() -> Element {
    let shown = poll::live(15, api::panel_wifi)?;
    let path = use_route::<Route>().to_string();
    rsx! {
        match shown() {
            None => rsx! {
                section { class: "card full",
                    p { class: "muted", "reading the host…" }
                }
            },
            Some(read) => rsx! {
                Panels { read, path }
            },
        }
    }
}

/// The two cards, from one answer: the link, then what the last scan found.
#[component]
fn Panels(read: Read<WifiRead>, path: String) -> Element {
    let slot = use_context::<FlashSlot>();
    let nudge = use_context::<Nudge>();
    let held = use_context::<Held>();
    let error = read.error.clone();
    let WifiRead { status, scanned } = read.value;
    // The link and the scan button draw the press, not the last poll.
    let state = held.show("wifi:link", &status.state);
    let scan_label = held.show("wifi:scan", "Scan networks");
    let ssid = status
        .ssid
        .clone()
        .unwrap_or_else(|| "not connected".to_string());
    let connected = state == "connected";
    let signal = status.signal.unwrap_or(0);
    let percent = format::signal_percent(signal);
    let meter_tone = if percent > 60.0 {
        "good"
    } else if percent > 30.0 {
        "warn"
    } else {
        "bad"
    };
    let meter_width = format!("width:{percent:.1}%");
    let ip = status.ip.clone().unwrap_or_else(|| "–".to_string());
    let state_tone = if connected { "good" } else { "bad" };
    let seen = if scanned.is_empty() {
        "scan to list".to_string()
    } else {
        format!("{} seen", scanned.len())
    };

    rsx! {
        section { class: "card full",
            div { class: "spread",
                h2 { "Wi-Fi" }
                span { class: "row",
                    span { class: "badge {state_tone}", "{state}" }
                    span { class: "badge", "{status.device}" }
                }
            }
            if let Some(text) = error {
                p { class: "banner err", "{text}" }
            }
            div { class: "hero",
                div { class: "titles",
                    div { class: "t", "{ssid}" }
                    div { class: "a mono", "{ip}" }
                }
            }
            if connected {
                div { style: "margin-top:12px",
                    div { class: "bar {meter_tone}",
                        i { style: "{meter_width}" }
                    }
                    div { class: "times",
                        span { class: "mono", "{format::signal_word(signal)}" }
                        span { class: "mono", "{signal}%" }
                    }
                }
                form {
                    method: "post",
                    action: "/act/wifi/disconnect",
                    class: "row",
                    style: "margin-top:8px",
                    onclick: {
                        let path = path.clone();
                        move |evt: MouseEvent| {
                            evt.prevent_default();
                            let press = held.ask("wifi:link", "disconnected");
                            send_fields(
                                "/act/wifi/disconnect",
                                vec![],
                                path.clone(),
                                nudge,
                                slot,
                                Some(press),
                            );
                        }
                    },
                    input { r#type: "hidden", name: "next", value: "{path}" }
                    button { r#type: "submit", class: "tiny danger", "Disconnect" }
                }
            }
            form {
                method: "post",
                action: "/act/wifi/scan",
                class: "row",
                style: "margin-top:10px",
                onclick: {
                    let path = path.clone();
                    move |evt: MouseEvent| {
                        evt.prevent_default();
                        let press = held.ask("wifi:scan", "Scanning…");
                        send_fields(
                            "/act/wifi/scan",
                            vec![("scan", "1".to_string())],
                            path.clone(),
                            nudge,
                            slot,
                            Some(press),
                        );
                    }
                },
                input { r#type: "hidden", name: "next", value: "{path}" }
                button { r#type: "submit", class: "tiny", name: "scan", value: "1", "{scan_label}" }
            }
        }
        section { class: "card full",
            div { class: "spread",
                h2 { "Networks" }
                span { class: "muted small", "{seen}" }
            }
            if scanned.is_empty() {
                p { class: "empty",
                    "No scan yet — press Scan networks above. Scanning briefly drops this link."
                }
            } else {
                ul { class: "list",
                    for network in scanned {
                        JoinRow { key: "{network.ssid}", network, path: path.clone() }
                    }
                }
            }
        }
    }
}

/// One network: what it is, what it means to this host, and the form that joins
/// it.
#[component]
fn JoinRow(network: Network, path: String) -> Element {
    let slot = use_context::<FlashSlot>();
    let nudge = use_context::<Nudge>();
    let held = use_context::<Held>();
    let join_key = format!("wifi:join:{}", network.ssid);
    let join_label = held.show(&join_key, "Connect");
    // The password this row is being typed into. It lives here, so a poll that
    // re-renders the list does not take it back.
    let mut password = use_signal(String::new);
    let ssid = network.ssid.clone();
    let open = network.security.is_empty();
    let security = if open {
        "open".to_string()
    } else {
        network.security.clone()
    };
    let word = format::signal_word(network.signal);
    let typed = password();

    rsx! {
        li {
            div { class: "spread",
                div {
                    div { class: "t", "{ssid}" }
                    div { class: "muted small", "{word} · {network.signal} dBm · {security}" }
                }
                span { class: "row tight",
                    if network.active {
                        span { class: "badge good", "connected" }
                    } else if network.saved {
                        span { class: "badge", "saved" }
                    }
                }
            }
            form {
                method: "post",
                action: "/act/wifi/connect",
                class: "row",
                style: "margin-top:6px",
                onsubmit: {
                    let ssid = ssid.clone();
                    let path = path.clone();
                    move |evt: FormEvent| {
                        evt.prevent_default();
                        let ssid = ssid.clone();
                        let path = path.clone();
                        let mut fields: Vec<(&'static str, String)> = vec![("ssid", ssid)];
                        if !open {
                            fields.push(("password", password()));
                        }
                        let press = held.ask(join_key.clone(), "Connecting…");
                        spawn(async move {
                            fields.push(("next", path));
                            let outcome = post::act("/act/wifi/connect", &fields).await;
                            let good = outcome.good();
                            settle(outcome, nudge, slot);
                            press.answered(good).await;
                        });
                    }
                },
                input { r#type: "hidden", name: "ssid", value: "{ssid}" }
                input { r#type: "hidden", name: "next", value: "{path}" }
                if open {
                    button { r#type: "submit", class: "tiny", "{join_label}" }
                } else {
                    input {
                        r#type: "password",
                        name: "password",
                        placeholder: "password",
                        autocomplete: "off",
                        value: "{typed}",
                        oninput: move |evt: FormEvent| password.set(evt.value()),
                    }
                    button { r#type: "submit", class: "tiny", "{join_label}" }
                }
            }
        }
    }
}

/// The panel rendered with one of every row, for the parity gate: a connected
/// link, and the three states a network can be in - open and active, secured
/// and saved, secured and never joined. The capture's page was the Pi's, taken
/// before any scan, so its networks card is the empty state; the rows it would
/// have drawn are held here instead.
#[cfg(all(test, feature = "server"))]
pub(crate) fn rendered_panel() -> String {
    dioxus::ssr::render_element(rsx! {
        Harness { read: one_of_every_row() }
    })
}

/// The panels without a host or a router: the two providers their forms settle
/// into are mounted empty, and the path they post back to is the page itself.
#[cfg(all(test, feature = "server"))]
#[component]
fn Harness(read: Read<WifiRead>) -> Element {
    FlashSlot::provide(crate::format::Flash::default());
    Nudge::provide();
    Held::provide();
    rsx! {
        Panels { read, path: "/wifi".to_string() }
    }
}

#[cfg(all(test, feature = "server"))]
fn one_of_every_row() -> Read<WifiRead> {
    use crate::dx::read::wifi::WifiStatus;
    Read::ok(WifiRead {
        status: WifiStatus {
            ssid: Some("home".to_string()),
            signal: Some(72),
            state: "connected".to_string(),
            ip: Some("192.168.0.104".to_string()),
            device: "wlan0".to_string(),
        },
        scanned: vec![
            Network {
                ssid: "home".to_string(),
                signal: 72,
                security: String::new(),
                active: true,
                saved: true,
            },
            Network {
                ssid: "neighbour".to_string(),
                signal: 48,
                security: "WPA2".to_string(),
                active: false,
                saved: true,
            },
            Network {
                ssid: "cafe".to_string(),
                signal: 20,
                security: "WPA1 WPA2".to_string(),
                active: false,
                saved: false,
            },
        ],
    })
}

/// One press that is only hidden fields: post them and stay where the reader
/// is. The flash the answer carries is settled into the banner the shell shows.
fn send_fields(
    action: &'static str,
    fields: Vec<(&'static str, String)>,
    path: String,
    nudge: Nudge,
    slot: FlashSlot,
    press: Option<Press>,
) {
    spawn(async move {
        let mut sent = fields;
        sent.push(("next", path));
        let outcome = post::act(action, &sent).await;
        let good = outcome.good();
        settle(outcome, nudge, slot);
        if let Some(press) = press {
            press.answered(good).await;
        }
    });
}
