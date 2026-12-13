// GET /frag/system — vitals, the throttle warning and the clock.

use topcoat::Result;
use topcoat::context::Cx;
use topcoat::router::route;
use topcoat::view::{View, ViewExt, ViewHandle, component, view};

use super::super::respond;
use crate::host::system;
use crate::ui::format;
use crate::ui::{meter, stat};

/// GET /frag/system — the polled endpoint. It renders only the panel, never
/// the page shell around it.
#[route(GET)]
pub async fn panel_route(cx: &Cx) -> Result<ViewHandle> {
    render(cx).await?.first().await
}

/// The panel body, shared by the polled endpoint and the page.
pub async fn render(cx: &Cx) -> Result<impl View> {
    let next = super::super::respond::page(cx);
    let cfg = super::super::cfg(cx);
    let status = system::status(&cfg).await;
    let (clock, day) = system::local_clock();
    let temp = status
        .cpu_temp
        .map(|value| format!("{value:.1} °C"))
        .unwrap_or_else(|| "–".to_string());
    let load = format!(
        "{:.2} {:.2} {:.2}",
        status.load[0], status.load[1], status.load[2]
    );
    let memory = format::percent(status.memory.used, status.memory.total);
    let disk = format::percent(status.disk.used, status.disk.total);
    let uptime = format::uptime(status.uptime);
    let memory_value = format!("{memory:.0}%");
    let memory_hint = format!("{} free", format::bytes(status.memory.available as i64));
    let disk_value = format!("{disk:.0}%");
    let disk_hint = format!("{} free", format::bytes(status.disk.free as i64));
    let temperature_tone = match status.cpu_temp {
        Some(value) if value >= 80.0 => "bad",
        Some(value) if value >= 70.0 => "warn",
        _ => "",
    };
    Ok(view! {
        <section class="card full" data-live=(respond::poll("/frag/system", &next)) data-interval="3000">
            <div class="spread">
                <h2>"System"</h2>
                <span class="row">
                    <span class="mono">(clock)</span>
                    <span class="muted small">(day)</span>
                </span>
            </div>
            for warning in status.throttled.iter().filter(|t| {
                t.undervoltage_now || t.freq_capped_now || t.throttled_now || t.undervoltage_ever || t.throttled_ever
            }) {
                <p class="banner err">
                    (if warning.undervoltage_now { "Under-voltage right now — the PSU is too weak. " } else { "" })
                    (if warning.freq_capped_now { "CPU frequency is capped right now. " } else { "" })
                    (if warning.throttled_now { "CPU is throttle-capped right now. " } else { "" })
                    (if warning.undervoltage_ever { "Has brown-out history since boot. " } else { "" })
                    (if warning.throttled_ever { "Has throttled since boot." } else { "" })
                </p>
            }
            <div class="grid">
                stat(key: "Temperature", value: &temp, hint: temperature_tone)
                stat(key: "Load", value: &load)
                stat(key: "Uptime", value: &uptime)
                stat(key: "Memory", value: &memory_value, hint: &memory_hint)
                stat(key: "Disk", value: &disk_value, hint: &disk_hint)
                stat(key: "Address", value: &status.ip)
            </div>
            <div style="margin-top:12px">
                meter(percent: memory, tone: format::pressure_tone(memory))
                meter(percent: disk, tone: format::pressure_tone(disk))
            </div>
            <p class="muted small" style="margin-bottom:0">
                (status.model) " · " (status.kernel) " · " (status.hostname)
            </p>
        </section>
    })
}

/// The panel as a component, so a page can place it in its own `view!`.
#[component]
pub async fn panel(cx: &Cx) -> Result<impl View> {
    render(cx).await
}
