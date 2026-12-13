// GET /frag/bluetooth — adapter state, power/scan controls and every device
// with the actions that make sense for its current state.

use topcoat::Result;
use topcoat::context::Cx;
use topcoat::router::route;
use topcoat::view::{View, ViewExt, ViewHandle, component, view};

use super::super::respond;
use crate::host::audio;
use crate::host::bluetooth;
use crate::ui::{badge, empty};

/// GET /frag/bluetooth — the polled endpoint. It renders only the panel, never
/// the page shell around it.
#[route(GET)]
pub async fn panel_route(cx: &Cx) -> Result<ViewHandle> {
    render(cx).await?.first().await
}

/// The panel body, shared by the polled endpoint and the page.
pub async fn render(cx: &Cx) -> Result<impl View> {
    let next = super::super::respond::page(cx);
    let status = bluetooth::status().await;
    let levels = audio::bt_controls().await;
    let controller = status.controller;
    let adapter = if controller.name.is_empty() {
        "no adapter".to_string()
    } else {
        controller.name.clone()
    };
    let power_target = if controller.powered { "0" } else { "1" };
    let power_label = if controller.powered {
        "Power off"
    } else {
        "Power on"
    };
    Ok(view! {
        <section class="card full" data-live=(respond::poll("/frag/bluetooth", &next)) data-interval="10000">
            <div class="spread">
                <h2>"Bluetooth"</h2>
                <span class="row">
                    badge(label: &adapter, tone: if controller.available { "good" } else { "bad" })
                    badge(label: if controller.powered { "powered" } else { "off" }, tone: if controller.powered { "good" } else { "warn" })
                    if controller.discovering {
                        badge(label: "discovering", tone: "warn")
                    }
                    if controller.discoverable {
                        badge(label: "discoverable", tone: "warn")
                    }
                </span>
            </div>
            if !controller.available {
                <p class="banner err">"No Bluetooth controller answered — check the bluez package and `rfkill list`."</p>
            }
            <div class="row">
                <form method="post" action="/act/bluetooth/power">
                    <input type="hidden" name="on" value=(power_target) />
                    <input type="hidden" name="next" value=(next.clone()) />
                    <button class="tiny">(power_label)</button>
                </form>
                <form method="post" action="/act/bluetooth/scan" class="row">
                    <select name="seconds" aria-label="Scan duration">
                        <option value="5">"5 s"</option>
                        <option value="10">"10 s"</option>
                        <option value="15">"15 s"</option>
                    </select>
                    <input type="hidden" name="next" value=(next.clone()) />
                    <button class="tiny">"Scan"</button>
                </form>
            </div>
            if levels.is_empty() {
                <p class="muted small" style="margin-top:12px">
                    "Each connected speaker has its own level here while its link is open — play to it once and the slider appears."
                </p>
            } else {
                <div class="stack" style="margin-top:12px">
                    for control in &levels {
                        <form method="post" action="/act/bluetooth/volume" class="row">
                            <input type="hidden" name="control" value=(control.name.clone()) />
                            <input type="hidden" name="next" value=(next.clone()) />
                            <span class="small">(control.name.as_str())</span>
                            <input type="range" name="level" min="0" max="100" step="5"
                                   value=(control.level.unwrap_or(100)) aria-label="Speaker level" />
                            <button class="tiny">"Set"</button>
                        </form>
                    }
                </div>
            }
            if status.devices.is_empty() {
                empty(text: "No devices known. Power on the adapter and scan.")
            } else {
                <ul class="list" style="margin-top:12px">
                    for device in &status.devices {
                        <li>
                            <div class="spread">
                                <div>
                                    <div class="t">(if device.name.is_empty() { device.mac.clone() } else { device.name.clone() })</div>
                                    <div class="muted small mono">(device.mac.as_str())</div>
                                </div>
                                <span class="row tight">
                                    badge(label: if device.connected { "connected" } else if device.paired { "paired" } else { "seen" },
                                          tone: if device.connected { "good" } else { "" })
                                    if device.trusted {
                                        badge(label: "trusted")
                                    }
                                </span>
                            </div>
                            <form method="post" action="/act/bluetooth/action" class="row" style="margin-top:6px">
                                <input type="hidden" name="mac" value=(device.mac.clone()) />
                                <input type="hidden" name="next" value=(next.clone()) />
                                if device.connected {
                                    <button class="tiny" name="action" value="disconnect">"Disconnect"</button>
                                } else {
                                    <button class="tiny" name="action" value="connect">"Connect"</button>
                                }
                                if !device.paired {
                                    <button class="tiny" name="action" value="pair">"Pair"</button>
                                }
                                if device.trusted {
                                    <button class="tiny" name="action" value="untrust">"Untrust"</button>
                                } else {
                                    <button class="tiny" name="action" value="trust">"Trust"</button>
                                }
                                <button class="tiny danger" name="action" value="remove">"Remove"</button>
                            </form>
                        </li>
                    }
                </ul>
            }
        </section>
    })
}

/// The panel as a component, so a page can place it in its own `view!`.
#[component]
pub async fn panel(cx: &Cx) -> Result<impl View> {
    render(cx).await
}
