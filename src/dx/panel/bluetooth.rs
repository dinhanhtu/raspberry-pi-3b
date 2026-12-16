// The Bluetooth panel: the adapter, its power and scan controls, and every
// known device with the actions its state allows. It only manages connections;
// a speaker's level is in the audio panel, beside that speaker's delay.
//
// The markup is the one the deployed dashboard showed - the same card, the
// same badges in the same order, the same forms carrying the same field
// names - so the parity gate can hold the port to the capture.
//
// A device's action is a submit button that names itself: the browser would
// send `action=<value>` with the form, so the hydrated press posts the same
// three fields and stays where the reader is.

use dioxus::prelude::*;

use crate::dx::api;
use crate::dx::flash::{FlashSlot, settle};
use crate::dx::held::{Held, Press};
use crate::dx::nudge::Nudge;
use crate::dx::poll;
use crate::dx::post;
use crate::dx::read::bluetooth::Device;
use crate::dx::read::{BluetoothRead, Read};
use crate::dx::routes::Route;

#[component]
pub fn Bluetooth() -> Element {
    let shown = poll::live(10, api::panel_bluetooth)?;
    let path = use_route::<Route>().to_string();
    rsx! {
        match shown() {
            None => rsx! {
                section { class: "card full",
                    p { class: "muted", "reading the host…" }
                }
            },
            Some(read) => rsx! {
                Card { read, path }
            },
        }
    }
}

/// The card itself, split from the poll so the markup reads as the page does.
#[component]
fn Card(read: Read<BluetoothRead>, path: String) -> Element {
    let slot = use_context::<FlashSlot>();
    let nudge = use_context::<Nudge>();
    let held = use_context::<Held>();
    let error = read.error.clone();
    let BluetoothRead { status } = read.value;

    let controller = status.controller;
    // The adapter's power and the scan button draw the press, not the last poll.
    let powered = held.flag("bluetooth:power", controller.powered);
    let scan_label = held.show("bluetooth:scan", "Scan");
    let adapter = if controller.name.is_empty() {
        "no adapter".to_string()
    } else {
        controller.name.clone()
    };
    let adapter_tone = if controller.available { "good" } else { "bad" };
    let power_state = if powered { "powered" } else { "off" };
    let power_tone = if powered { "good" } else { "warn" };
    let power_target = if powered { "0" } else { "1" };
    let power_label = if powered { "Power off" } else { "Power on" };
    // The scan length the reader picked. A select keeps its own value in the
    // browser only until the next render, so the choice is held here.
    let mut seconds = use_signal(|| "10".to_string());
    let chosen = seconds();

    rsx! {
        section { class: "card full",
            div { class: "spread",
                h2 { "Bluetooth" }
                span { class: "row",
                    span { class: "badge {adapter_tone}", "{adapter}" }
                    span { class: "badge {power_tone}", "{power_state}" }
                    if controller.discovering {
                        span { class: "badge warn", "discovering" }
                    }
                    if controller.discoverable {
                        span { class: "badge warn", "discoverable" }
                    }
                }
            }
            if let Some(text) = error {
                p { class: "banner err", "{text}" }
            }
            if !controller.available {
                p { class: "banner err",
                    "No Bluetooth controller answered — check the bluez package and `rfkill list`."
                }
            }
            div { class: "row toolbar",
                form { method: "post", action: "/act/bluetooth/power",
                    input { r#type: "hidden", name: "on", value: "{power_target}" }
                    input { r#type: "hidden", name: "next", value: "{path}" }
                    button {
                        r#type: "submit",
                        class: "tiny",
                        onclick: {
                            let path = path.clone();
                            move |evt: MouseEvent| {
                                evt.prevent_default();
                                let press = held.ask("bluetooth:power", power_target);
                                send_fields(
                                    "/act/bluetooth/power",
                                    vec![("on", power_target.to_string())],
                                    path.clone(),
                                    nudge,
                                    slot,
                                    Some(press),
                                );
                            }
                        },
                        "{power_label}"
                    }
                }
                form { method: "post", action: "/act/bluetooth/scan", class: "row",
                    select {
                        name: "seconds",
                        "aria-label": "Scan duration",
                        value: "{chosen}",
                        onchange: move |evt: FormEvent| seconds.set(evt.value()),
                        option { value: "5", "5 s" }
                        option { value: "10", "10 s" }
                        option { value: "15", "15 s" }
                    }
                    input { r#type: "hidden", name: "next", value: "{path}" }
                    button {
                        r#type: "submit",
                        class: "tiny",
                        onclick: {
                            let path = path.clone();
                            move |evt: MouseEvent| {
                                evt.prevent_default();
                                let length = seconds();
                                let press = held.ask("bluetooth:scan", "Scanning…");
                                send_fields(
                                    "/act/bluetooth/scan",
                                    vec![("seconds", length)],
                                    path.clone(),
                                    nudge,
                                    slot,
                                    Some(press),
                                );
                            }
                        },
                        "{scan_label}"
                    }
                }
            }
            if status.devices.is_empty() {
                p { class: "empty", "No devices known. Power on the adapter and scan." }
            } else {
                ul { class: "list", style: "margin-top:8px",
                    for device in status.devices.into_iter().filter(|device| !held.flag(&device_key(&device.mac, "gone"), false)) {
                        li { key: "{device.mac}",
                            DeviceRow { device, path: path.clone() }
                        }
                    }
                }
            }
        }
    }
}

/// One known device: what it is, where it stands, and the actions that state
/// allows - the same four buttons in the same order as the topcoat panel.
#[component]
fn DeviceRow(device: Device, path: String) -> Element {
    let held = use_context::<Held>();
    let device = Device {
        connected: held.flag(&device_key(&device.mac, "connected"), device.connected),
        paired: held.flag(&device_key(&device.mac, "paired"), device.paired),
        trusted: held.flag(&device_key(&device.mac, "trusted"), device.trusted),
        ..device
    };
    let title = if device.name.is_empty() {
        device.mac.clone()
    } else {
        device.name.clone()
    };
    let state = if device.connected {
        "connected"
    } else if device.paired {
        "paired"
    } else {
        "seen"
    };
    let tone = if device.connected { "good" } else { "" };
    rsx! {
        div { class: "spread",
            div {
                div { class: "t", "{title}" }
                div { class: "muted small mono", "{device.mac}" }
            }
            span { class: "row tight",
                span { class: "badge {tone}", "{state}" }
                if device.trusted {
                    span { class: "badge", "trusted" }
                }
            }
        }
        form {
            method: "post",
            action: "/act/bluetooth/action",
            class: "row",
            style: "margin-top:6px",
            input { r#type: "hidden", name: "mac", value: "{device.mac}" }
            input { r#type: "hidden", name: "next", value: "{path}" }
            if device.connected {
                ActionButton {
                    mac: device.mac.clone(),
                    path: path.clone(),
                    action: "disconnect",
                    label: "Disconnect",
                    danger: false,
                }
            } else {
                ActionButton {
                    mac: device.mac.clone(),
                    path: path.clone(),
                    action: "connect",
                    label: "Connect",
                    danger: false,
                }
            }
            if !device.paired {
                ActionButton {
                    mac: device.mac.clone(),
                    path: path.clone(),
                    action: "pair",
                    label: "Pair",
                    danger: false,
                }
            }
            if device.trusted {
                ActionButton {
                    mac: device.mac.clone(),
                    path: path.clone(),
                    action: "untrust",
                    label: "Untrust",
                    danger: false,
                }
            } else {
                ActionButton {
                    mac: device.mac.clone(),
                    path: path.clone(),
                    action: "trust",
                    label: "Trust",
                    danger: false,
                }
            }
            ActionButton {
                mac: device.mac.clone(),
                path: path.clone(),
                action: "remove",
                label: "Remove",
                danger: true,
            }
        }
    }
}

/// The name one fact about one device is held under.
fn device_key(mac: &str, field: &str) -> String {
    format!("bluetooth:{mac}:{field}")
}

/// One action on one device. The button names itself with `action=<value>`, as
/// the topcoat form did, and the hydrated press posts that name with the rest.
#[component]
fn ActionButton(
    mac: String,
    path: String,
    action: &'static str,
    label: &'static str,
    danger: bool,
) -> Element {
    let slot = use_context::<FlashSlot>();
    let nudge = use_context::<Nudge>();
    let held = use_context::<Held>();
    let class = if danger { "tiny danger" } else { "tiny" };
    rsx! {
        button {
            r#type: "submit",
            class: "{class}",
            name: "action",
            value: "{action}",
            onclick: move |evt: MouseEvent| {
                evt.prevent_default();
                let mac = mac.clone();
                let path = path.clone();
                let action = action.to_string();
                // The device's badges and buttons move on the press.
                let press = match action.as_str() {
                    "connect" => Some(("connected", "1")),
                    "disconnect" => Some(("connected", "0")),
                    "pair" => Some(("paired", "1")),
                    "trust" => Some(("trusted", "1")),
                    "untrust" => Some(("trusted", "0")),
                    "remove" => Some(("gone", "1")),
                    _ => None,
                }
                .map(|(field, to)| held.ask(device_key(&mac, field), to));
                spawn(async move {
                    let outcome = post::act(
                        "/act/bluetooth/action",
                        &[("mac", mac), ("action", action), ("next", path)],
                    )
                    .await;
                    let good = outcome.good();
                    settle(outcome, nudge, slot);
                    if let Some(press) = press {
                        press.answered(good).await;
                    }
                });
            },
            "{label}"
        }
    }
}

/// The panel rendered with one of every row, for the parity gate. A machine
/// with no bluez has no device action to post from, and the capture's page was
/// the Pi's, which had one - so the gate reads the panel itself rather than a
/// page whose rows belong to the host it runs on.
#[cfg(all(test, feature = "server"))]
pub(crate) fn rendered_panel() -> String {
    dioxus::ssr::render_element(rsx! {
        Harness { read: one_of_every_row() }
    })
}

/// The read the gate renders: a powered adapter that is scanning and
/// advertising, a connected and trusted speaker, and a device seen once and
/// never paired - so every state's buttons are in the markup.
#[cfg(all(test, feature = "server"))]
fn one_of_every_row() -> Read<BluetoothRead> {
    use crate::dx::read::bluetooth::{BluetoothStatus, Controller, Device};
    Read::ok(BluetoothRead {
        status: BluetoothStatus {
            controller: Controller {
                available: true,
                name: "hci0".to_string(),
                powered: true,
                discoverable: true,
                discovering: true,
            },
            devices: vec![
                Device {
                    mac: "AA:BB:CC:DD:EE:01".to_string(),
                    name: "hoco HC3".to_string(),
                    paired: true,
                    connected: true,
                    trusted: true,
                },
                Device {
                    mac: "AA:BB:CC:DD:EE:02".to_string(),
                    name: String::new(),
                    paired: false,
                    connected: false,
                    trusted: false,
                },
            ],
        },
    })
}

/// The panel without a host or a router: the two providers its controls
/// settle into are mounted empty, and the path it would post back to is the
/// page the panel lives on.
#[cfg(all(test, feature = "server"))]
#[component]
fn Harness(read: Read<BluetoothRead>) -> Element {
    FlashSlot::provide(crate::format::Flash::default());
    Nudge::provide();
    Held::provide();
    rsx! {
        Card { read, path: "/bluetooth".to_string() }
    }
}

/// One press that is only hidden fields: post them and stay where the reader
/// is.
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
