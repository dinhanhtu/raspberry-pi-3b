// The Bluetooth panel: the adapter, its power and scan controls, the level of
// every speaker whose link is open, and every known device with the actions its
// state allows.
//
// The markup is the one the deployed dashboard showed - the same card, the
// same badges in the same order, the same five forms carrying the
// same field names - so the parity gate can hold the port to the capture.
//
// A device's action is a submit button that names itself: the browser would
// send `action=<value>` with the form, so the hydrated press posts the same
// three fields and stays where the reader is. A speaker's level is a `Draft`,
// because this panel polls every ten seconds and the speaker's own AVRCP level
// is what a poll would otherwise pull back under the finger.

use std::collections::BTreeMap;

use dioxus::prelude::*;

use crate::dx::api;
use crate::dx::debounce::{SETTLE_MS, use_debounce};
use crate::dx::draft::Draft;
use crate::dx::flash::{FlashSlot, settle};
use crate::dx::nudge::Nudge;
use crate::dx::poll;
use crate::dx::post;
use crate::dx::read::bluetooth::Device;
use crate::dx::read::{BluetoothRead, Read};
use crate::dx::routes::Route;

#[component]
pub fn Bluetooth() -> Element {
    let shown = poll::live(10, api::panel_bluetooth)?;
    // Seeded from the first answer, so the served markup already carries the
    // levels the speakers report.
    let boot = shown().map(|read| read.value).unwrap_or_default();
    let mut levels = use_signal(|| drafts(&boot));

    // Every answer feeds the sliders, and only the ones nobody is editing
    // move: `heard` is the rule, applied in one place.
    use_effect(move || {
        if let Some(read) = shown() {
            levels.with_mut(|map| {
                for control in &read.value.levels {
                    let value = control.level.unwrap_or(100);
                    match map.get_mut(&control.name) {
                        Some(draft) => draft.heard(value),
                        None => {
                            map.insert(control.name.clone(), Draft::new(value));
                        }
                    }
                }
            });
        }
    });

    let path = use_route::<Route>().to_string();
    rsx! {
        match shown() {
            None => rsx! {
                section { class: "card full",
                    p { class: "muted", "reading the host…" }
                }
            },
            Some(read) => rsx! {
                Card { read, levels, path }
            },
        }
    }
}

/// The card itself, split from the poll so the markup reads as the page does.
#[component]
fn Card(
    read: Read<BluetoothRead>,
    levels: Signal<BTreeMap<String, Draft<i64>>>,
    path: String,
) -> Element {
    let slot = use_context::<FlashSlot>();
    let nudge = use_context::<Nudge>();
    let error = read.error.clone();
    let BluetoothRead {
        status,
        levels: controls,
    } = read.value;

    let controller = status.controller;
    let adapter = if controller.name.is_empty() {
        "no adapter".to_string()
    } else {
        controller.name.clone()
    };
    let adapter_tone = if controller.available { "good" } else { "bad" };
    let power_state = if controller.powered { "powered" } else { "off" };
    let power_tone = if controller.powered { "good" } else { "warn" };
    let power_target = if controller.powered { "0" } else { "1" };
    let power_label = if controller.powered {
        "Power off"
    } else {
        "Power on"
    };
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
            div { class: "row",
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
                                send_fields(
                                    "/act/bluetooth/power",
                                    vec![("on", power_target.to_string())],
                                    path.clone(),
                                    nudge,
                                    slot,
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
                                send_fields(
                                    "/act/bluetooth/scan",
                                    vec![("seconds", length)],
                                    path.clone(),
                                    nudge,
                                    slot,
                                );
                            }
                        },
                        "Scan"
                    }
                }
            }
            if controls.is_empty() {
                p { class: "muted small", style: "margin-top:12px",
                    "Each connected speaker has its own level here while its link is open — play to it once and the slider appears."
                }
            } else {
                div { class: "stack", style: "margin-top:12px",
                    for control in controls {
                        VolumeRow {
                            key: "{control.name}",
                            name: control.name.clone(),
                            level: drafts_of(&levels, &control.name, control.level.unwrap_or(100)),
                            path: path.clone(),
                            on_input: {
                                let name = control.name.clone();
                                move |value: i64| {
                                    levels.with_mut(|map| match map.get_mut(&name) {
                                        Some(draft) => draft.edited(value),
                                        None => {
                                            let mut draft = Draft::new(value);
                                            draft.edited(value);
                                            map.insert(name.clone(), draft);
                                        }
                                    });
                                }
                            },
                            on_submit: {
                                let name = control.name.clone();
                                let path = path.clone();
                                move |value: i64| {
                                    let name = name.clone();
                                    let path = path.clone();
                                    spawn(async move {
                                        let outcome = post::act(
                                            "/act/bluetooth/volume",
                                            &[
                                                ("control", name),
                                                ("level", value.to_string()),
                                                ("next", path),
                                            ],
                                        )
                                        .await;
                                        settle(outcome, nudge, slot);
                                    });
                                }
                            },
                        }
                    }
                }
            }
            if status.devices.is_empty() {
                p { class: "empty", "No devices known. Power on the adapter and scan." }
            } else {
                ul { class: "list", style: "margin-top:12px",
                    for device in status.devices {
                        li { key: "{device.mac}",
                            DeviceRow { device, path: path.clone() }
                        }
                    }
                }
            }
        }
    }
}

/// One speaker's level: the row the panel shows while its link is open.
#[component]
fn VolumeRow(
    name: String,
    level: i64,
    path: String,
    on_input: EventHandler<i64>,
    on_submit: EventHandler<i64>,
) -> Element {
    let debounce = use_debounce();
    rsx! {
        form {
            method: "post",
            action: "/act/bluetooth/volume",
            class: "row",
            onsubmit: move |evt: FormEvent| {
                evt.prevent_default();
                on_submit.call(level);
            },
            input { r#type: "hidden", name: "control", value: "{name}" }
            input { r#type: "hidden", name: "next", value: "{path}" }
            span { class: "small", "{name}" }
            input {
                r#type: "range",
                name: "level",
                min: "0",
                max: "100",
                step: "5",
                value: "{level}",
                "aria-label": "Speaker level",
                // The level goes out once the slider rests: no button to press.
                oninput: move |evt: FormEvent| {
                    let value = evt.value().parse().unwrap_or(100);
                    on_input.call(value);
                    debounce.after(SETTLE_MS, move || on_submit.call(value));
                },
            }
        }
    }
}

/// One known device: what it is, where it stands, and the actions that state
/// allows - the same four buttons in the same order as the topcoat panel.
#[component]
fn DeviceRow(device: Device, path: String) -> Element {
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
                spawn(async move {
                    let outcome = post::act(
                        "/act/bluetooth/action",
                        &[("mac", mac), ("action", action), ("next", path)],
                    )
                    .await;
                    settle(outcome, nudge, slot);
                });
            },
            "{label}"
        }
    }
}

/// The panel rendered with one of every row, for the parity gate. A machine
/// with no bluez has neither a speaker level nor a device action to post from,
/// and the capture's page was the Pi's, which had both - so the gate reads the
/// panel itself rather than a page whose rows belong to the host it runs on.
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
    use crate::dx::read::audio::BtControl;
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
        levels: vec![
            BtControl {
                name: "hoco".to_string(),
                level: Some(80),
            },
            BtControl {
                name: "btr5".to_string(),
                level: None,
            },
        ],
    })
}

/// The panel without a host or a router: the drafts its card reads are made
/// here, the two providers its controls settle into are mounted empty, and the
/// path it would post back to is the page the panel lives on.
#[cfg(all(test, feature = "server"))]
#[component]
fn Harness(read: Read<BluetoothRead>) -> Element {
    let boot = read.value.clone();
    let levels = use_signal(|| drafts(&boot));
    FlashSlot::provide(crate::format::Flash::default());
    Nudge::provide();
    rsx! {
        Card { read, levels, path: "/bluetooth".to_string() }
    }
}

/// The drafts the panel starts with: one per speaker the host reports a level
/// for, and 100 (the slider's own maximum) for one that reports none.
fn drafts(boot: &BluetoothRead) -> BTreeMap<String, Draft<i64>> {
    boot.levels
        .iter()
        .map(|control| {
            (
                control.name.clone(),
                Draft::new(control.level.unwrap_or(100)),
            )
        })
        .collect()
}

/// What a row shows: the reader's unsent number when there is one, else the
/// host's.
fn drafts_of(levels: &Signal<BTreeMap<String, Draft<i64>>>, name: &str, fallback: i64) -> i64 {
    levels
        .read()
        .get(name)
        .map(|draft| *draft.show())
        .unwrap_or(fallback)
}

/// One press that is only hidden fields: post them and stay where the reader
/// is.
fn send_fields(
    action: &'static str,
    fields: Vec<(&'static str, String)>,
    path: String,
    nudge: Nudge,
    slot: FlashSlot,
) {
    spawn(async move {
        let mut sent = fields;
        sent.push(("next", path));
        let outcome = post::act(action, &sent).await;
        settle(outcome, nudge, slot);
    });
}
