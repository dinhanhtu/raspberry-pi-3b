// The system panel: what the Pi is doing right now.
//
// The answer is settled by the server before it renders and the browser
// hydrates the same markup instead of showing a placeholder first; the poll
// after it only keeps the value current, and a failed poll leaves the last
// answer on screen - a host tool that times out is not a reason for the panel
// to blank.
//
// The markup is the topcoat panel's: the same card, the same six stats, the same
// two meters and the same throttle sentence, so a reader's page does not change
// shape when the front-end does.

use dioxus::prelude::*;

use crate::dx::api;
use crate::dx::panel::audio::Audio;
use crate::dx::panel::restart::Restart;
use crate::dx::poll;
use crate::format;
use crate::model::{Snapshot, SystemStatus};

#[component]
pub fn System() -> Element {
    let shown = poll::live(3, api::panel_system)?;
    rsx! {
        match shown() {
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
        Restart {}
        // The reference's `/system` (`src/app/system.rs`) is the vitals and the
        // audio cards: the card a reader changes lives with the meter that says
        // whether the machine is coping.
        Audio {}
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
                        // The reference leaves the hint out when it has none.
                        if !hint.is_empty() {
                            div { class: "h", "{hint}" }
                        }
                    }
                }
            }
            div { style: "margin-top:12px",
                Meter { percent: memory, tone: format::pressure_tone(memory).to_string() }
                Meter { percent: disk, tone: format::pressure_tone(disk).to_string() }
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

/// The vitals as the page draws them, from a read that has every state the
/// markup branches on - a warm CPU, a throttle word with every flag set - which
/// a healthy dev host never reports.
#[cfg(all(test, feature = "server"))]
pub(crate) fn rendered_panel() -> String {
    dioxus::ssr::render_element(rsx! {
        Vitals { snapshot: one_of_every_state() }
    })
}

#[cfg(all(test, feature = "server"))]
fn one_of_every_state() -> Snapshot {
    use crate::model::{Disk, Memory, Throttled};
    Snapshot {
        status: SystemStatus {
            hostname: "pi".to_string(),
            ip: "192.168.0.104".to_string(),
            uptime: 93_784.0,
            kernel: "6.12".to_string(),
            model: "Raspberry Pi 3 Model B".to_string(),
            cpu_temp: Some(72.5),
            load: [0.5, 0.25, 0.1],
            memory: Memory {
                total: 1000,
                available: 100,
                used: 900,
            },
            disk: Disk {
                total: 1000,
                used: 500,
                free: 500,
            },
            throttled: Some(Throttled {
                undervoltage_now: true,
                freq_capped_now: true,
                throttled_now: true,
                undervoltage_ever: true,
                throttled_ever: true,
            }),
        },
        clock: "18:22".to_string(),
        day: "Sun 13 Dec 2026".to_string(),
    }
}
