// GET /wifi — association state plus the networks from the last scan.

use topcoat::Result;
use topcoat::context::Cx;
use topcoat::router::page;
use topcoat::view::{View, view};

use super::frag;
use crate::scans;
use crate::ui::format;
use crate::ui::{badge, banner, empty};

#[page("/wifi")]
pub async fn wifi_page(cx: &Cx) -> Result<impl View> {
    let flash = super::flash(cx);
    let networks = scans::WIFI.get(scans::WIFI_TTL).unwrap_or_default();
    Ok(view! {
        banner(ok: flash.ok.as_deref(), err: flash.err.as_deref())
        frag::wifi::panel()
        <section class="card full">
            <div class="spread">
                <h2>"Networks"</h2>
                <span class="muted small">(if networks.is_empty() { "scan to list".to_string() } else { format!("{} seen", networks.len()) })</span>
            </div>
            if networks.is_empty() {
                empty(text: "No scan yet — press Scan networks above. Scanning briefly drops this link.")
            } else {
                <ul class="list">
                    for network in &networks {
                        <li>
                            <div class="spread">
                                <div>
                                    <div class="t">(network.ssid.as_str())</div>
                                    <div class="muted small">
                                        (format::signal_word(network.signal)) " · " (network.signal) " dBm · "
                                        (if network.security.is_empty() { "open".to_string() } else { network.security.clone() })
                                    </div>
                                </div>
                                <span class="row tight">
                                    if network.active {
                                        badge(label: "connected", tone: "good")
                                    } else if network.saved {
                                        badge(label: "saved")
                                    }
                                </span>
                            </div>
                            <form method="post" action="/act/wifi/connect" class="row" style="margin-top:6px">
                                <input type="hidden" name="ssid" value=(network.ssid.clone()) />
                                <input type="hidden" name="next" value="/wifi" />
                                if network.security.is_empty() {
                                    <button class="tiny">"Connect"</button>
                                } else {
                                    <input type="password" name="password" placeholder="password" autocomplete="off" />
                                    <button class="tiny">"Connect"</button>
                                }
                            </form>
                        </li>
                    }
                </ul>
            }
        </section>
    })
}
