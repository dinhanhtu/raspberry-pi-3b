// GET /frag/wifi — association state and the disconnect control. Networks come
// from an explicit scan, because scanning blanks the link.

use topcoat::Result;
use topcoat::context::Cx;
use topcoat::router::route;
use topcoat::view::{View, ViewExt, ViewHandle, component, view};

use super::super::respond;
use crate::host::wifi;
use crate::ui::format;
use crate::ui::{badge, meter};

/// GET /frag/wifi — the polled endpoint. It renders only the panel, never
/// the page shell around it.
#[route(GET)]
pub async fn panel_route(cx: &Cx) -> Result<ViewHandle> {
    render(cx).await?.first().await
}

/// The panel body, shared by the polled endpoint and the page.
pub async fn render(cx: &Cx) -> Result<impl View> {
    let next = super::super::respond::page(cx);
    let status = wifi::status().await;
    let ssid = status
        .ssid
        .clone()
        .unwrap_or_else(|| "not connected".to_string());
    let connected = status.state == "connected";
    let signal = status.signal.unwrap_or(0);
    let percent = format::signal_percent(signal);
    let ip = status.ip.clone().unwrap_or_else(|| "–".to_string());
    Ok(view! {
        <section class="card full" data-live=(respond::poll("/frag/wifi", &next)) data-interval="15000">
            <div class="spread">
                <h2>"Wi-Fi"</h2>
                <span class="row">
                    badge(label: status.state.as_str(), tone: if connected { "good" } else { "bad" })
                    badge(label: &status.device)
                </span>
            </div>
            <div class="hero">
                <div class="titles">
                    <div class="t">(ssid)</div>
                    <div class="a mono">(ip)</div>
                </div>
            </div>
            if connected {
                <div style="margin-top:12px">
                    meter(percent: percent, tone: if percent > 60.0 { "good" } else if percent > 30.0 { "warn" } else { "bad" })
                    <div class="times">
                        <span class="mono">(format::signal_word(signal))</span>
                        <span class="mono">(signal) "%"</span>
                    </div>
                </div>
                <form method="post" action="/act/wifi/disconnect" class="row" style="margin-top:8px">
                    <input type="hidden" name="next" value=(next.clone()) />
                    <button class="tiny danger">"Disconnect"</button>
                </form>
            }
            <form method="post" action="/act/wifi/scan" class="row" style="margin-top:10px">
                <input type="hidden" name="next" value=(next.clone()) />
                <button class="tiny" name="scan" value="1">"Scan networks"</button>
            </form>
        </section>
    })
}

/// The panel as a component, so a page can place it in its own `view!`.
#[component]
pub async fn panel(cx: &Cx) -> Result<impl View> {
    render(cx).await
}
