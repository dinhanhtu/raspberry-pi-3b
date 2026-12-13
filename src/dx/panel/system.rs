// The system panel: what the Pi is doing right now.
//
// The answer is a `use_server_future`, so the server settles it before it
// renders and the browser hydrates the same markup instead of showing a
// placeholder first. The poll only keeps it current, and a failed poll leaves
// the last answer on screen (`poll::keep`) - a host tool that times out is not a
// reason for the panel to blank.
//
// The markup is the topcoat panel's: the same card, the same six stats, the same
// two meters and the same throttle sentence, so a reader's page does not change
// shape when the front-end does.

use dioxus::prelude::*;

use crate::dx::api;
use crate::dx::poll;
use crate::dx::read::Read;
use crate::dx::timer;
use crate::format;
use crate::model::{Snapshot, SystemStatus};

#[component]
pub fn System() -> Element {
    // `?` bubbles the suspense: the server settles the host's answer before it
    // renders, and the browser hydrates from the same serialized value.
    let boot = use_server_future(api::panel_system)?;
    let mut latest = use_signal(|| None::<Read<Snapshot>>);
    let mut in_flight = use_signal(|| false);
    let mut hidden = use_signal(|| false);

    let first = boot().and_then(Result::ok);
    use_effect(move || {
        if let Some(Ok(read)) = boot() {
            latest.set(Some(read));
        }
    });

    // One beat: ask only when the tab is visible and nothing is already out.
    use_future(move || async move {
        loop {
            timer::sleep(2).await;
            if poll::should_poll(hidden(), in_flight()) {
                in_flight.set(true);
                let answer = api::panel_system().await.map_err(|_| ());
                latest.set(poll::keep_read(latest(), answer));
                in_flight.set(false);
            }
        }
    });

    // A phone in a pocket must not keep the Pi answering a panel nobody reads.
    use_future(move || async move {
        let mut watch = document::eval(
            "document.addEventListener('visibilitychange', () => dioxus.send(document.hidden)); \
             dioxus.send(document.hidden);",
        );
        while let Ok(value) = watch.recv::<bool>().await {
            hidden.set(value);
        }
    });

    let shown = latest().or(first);
    rsx! {
        match shown {
            None => rsx! { section { class: "card full", p { class: "muted", "reading the host…" } } },
            Some(read) => rsx! {
                // The host's message sits above the last good value, not
                // instead of it: a tool that timed out once is not a reason to
                // take the page away.
                if let Some(text) = read.error.clone() {
                    section { class: "card full", p { class: "banner err", "{text}" } }
                }
                Vitals { snapshot: read.value }
            },
        }
    }
}

#[component]
fn Vitals(snapshot: Snapshot) -> Element {
    let status: SystemStatus = snapshot.status;
    let memory = format::percent(status.memory.used, status.memory.total);
    let disk = format::percent(status.disk.used, status.disk.total);
    let load = format!(
        "{:.2} {:.2} {:.2}",
        status.load[0], status.load[1], status.load[2]
    );
    let temperature = status
        .cpu_temp
        .map(|value| format!("{value:.1} °C"))
        .unwrap_or_else(|| "–".to_string());
    let temperature_tone = match status.cpu_temp {
        Some(value) if value >= 80.0 => "bad",
        Some(value) if value >= 70.0 => "warn",
        _ => "",
    };
    let throttle = status.throttled.filter(|word| {
        word.undervoltage_now
            || word.freq_capped_now
            || word.throttled_now
            || word.undervoltage_ever
            || word.throttled_ever
    });
    let stats: Vec<(&str, String, String)> = vec![
        ("Temperature", temperature, temperature_tone.to_string()),
        ("Load", load, String::new()),
        ("Uptime", format::uptime(status.uptime), String::new()),
        (
            "Memory",
            format!("{memory:.0}%"),
            format!("{} free", format::bytes(status.memory.available as i64)),
        ),
        (
            "Disk",
            format!("{disk:.0}%"),
            format!("{} free", format::bytes(status.disk.free as i64)),
        ),
        ("Address", status.ip.clone(), String::new()),
    ];
    rsx! {
        section { class: "card full",
            div { class: "spread",
                h2 { "System" }
                span { class: "row",
                    span { class: "mono", "{snapshot.clock}" }
                    span { class: "muted small", "{snapshot.day}" }
                }
            }
            if let Some(word) = throttle {
                p { class: "banner err",
                    if word.undervoltage_now { "Under-voltage right now — the PSU is too weak. " }
                    if word.freq_capped_now { "CPU frequency is capped right now. " }
                    if word.throttled_now { "CPU is throttle-capped right now. " }
                    if word.undervoltage_ever { "Has brown-out history since boot. " }
                    if word.throttled_ever { "Has throttled since boot." }
                }
            }
            // One keyed child per stat: keys are what lets the diff move text
            // between polls without re-using the wrong node, and the grid is
            // the stylesheet's own class.
            div { class: "grid",
                for (label, value, hint) in stats {
                    div { key: "{label}", class: "stat",
                        div { class: "k", "{label}" }
                        div { class: "v", "{value}" }
                        div { class: "h", "{hint}" }
                    }
                }
            }
            div { style: "margin-top:12px",
                Meter { percent: memory, tone: format::pressure_tone(memory) }
                Meter { percent: disk, tone: format::pressure_tone(disk) }
            }
            p { class: "muted small", style: "margin-bottom:0",
                "{status.model} · {status.kernel} · {status.hostname}"
            }
        }
    }
}

/// A pressure bar: the fill is the percent, the tone says how bad that is.
#[component]
fn Meter(percent: f64, #[props(default)] tone: String) -> Element {
    let width = percent.clamp(0.0, 100.0);
    rsx! {
        div { class: "bar {tone}", i { style: "width:{width:.1}%" } }
    }
}
