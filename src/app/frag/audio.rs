// GET /frag/audio — cards, the active control and the ALSA hardware level.
//
// This is the DAC knob; MPD's software volume lives in the now-playing panel.

use topcoat::Result;
use topcoat::context::Cx;
use topcoat::router::route;
use topcoat::view::{View, ViewExt, ViewHandle, component, view};

use super::super::respond;
use crate::host::audio;
use crate::host::{shape, sinks};
use crate::mpd::client::{self, MpdOutput};
use crate::ui::{badge, empty, meter};

/// One Bluetooth sink as the panel draws it: its name, whether it is taking
/// frames right now, and the knobs it saves.
struct SinkRow {
    label: String,
    live: bool,
    target: String,
    toggle: String,
    delay_ms: u32,
}

/// One MPD output: the card's pipe and one per speaker. MPD opens an enabled
/// output as soon as playback starts, so a speaker that connects later is
/// already in the mix on the next track.
struct OutputRow {
    name: String,
    target: String,
    toggle: String,
}

/// GET /frag/audio — the polled endpoint. It renders only the panel, never
/// the page shell around it.
#[route(GET)]
pub async fn panel_route(cx: &Cx) -> Result<ViewHandle> {
    render(cx).await?.first().await
}
///
/// GET /frag/audio/frames — the count that moves on every poll, in its own
/// element so the panel around it stands still. The panel draws an empty span
/// and this route fills it; the panel itself is rebuilt only when what it says
/// changes. Without the split the panel's markup moved on every beat, so it was
/// rebuilt on every beat, and a slider dragged in it snapped back under the
/// finger that had just moved it.
#[route(GET "./frames")]
pub async fn frames_route(cx: &Cx) -> Result<ViewHandle> {
    let _ = cx;
    let airplay = crate::host::airplay::status();
    let body = view! {
        <span data-live="/frag/audio/frames" data-interval="5000">" " (airplay.frames) " frames so far."</span>
    };
    body.first().await
}

/// The panel body, shared by the polled endpoint and the page.
pub async fn render(cx: &Cx) -> Result<impl View> {
    let next = super::super::respond::page(cx);
    let status = audio::status().await;
    let default_name = status
        .default_card
        .and_then(|index| status.cards.iter().find(|card| card.index == index))
        .map(|card| card.name.clone())
        .unwrap_or_else(|| "none detected".to_string());
    let level = status.level.unwrap_or(-1);
    let muted = status.muted.unwrap_or(false);
    let percent = level.clamp(0, 100) as f64;
    let mute_target = if muted { "0" } else { "1" };
    let mute_label = if muted { "Unmute" } else { "Mute" };
    let stage = shape::status();
    let stage_tone = if stage.ready { "good" } else { "bad" };
    let stage_state = if stage.ready { "live" } else { "waiting" };
    let stage_error = stage.error.clone().unwrap_or_default();
    let airplay = crate::host::airplay::status();
    let airplay_state = if airplay.measuring {
        "measuring"
    } else if airplay.streaming {
        "streaming"
    } else if airplay.running {
        "idle"
    } else {
        "off"
    };
    let airplay_tone = if airplay.streaming { "good" } else { "" };
    let live: Vec<&str> = airplay
        .bt
        .iter()
        .filter(|link| link.live)
        .map(|link| link.label.as_str())
        .collect();
    let dead: Vec<&str> = airplay
        .bt
        .iter()
        .filter(|link| !link.live)
        .map(|link| link.label.as_str())
        .collect();
    let airplay_detail = if airplay.measuring {
        "The chirp run is holding the outputs while it measures. A receiver that starts from a stopped run takes them back; Apply or Start over on the measure page hands them back at once.".to_string()
    } else if !airplay.streaming {
        "The receiver plays into a loopback; when AirPlay starts the router takes the card over and MPD stops.".to_string()
    } else if airplay.wired && live.is_empty() && dead.is_empty() {
        "Playing to the wired output only — no Bluetooth sink is configured.".to_string()
    } else if airplay.wired && dead.is_empty() {
        format!(
            "Playing to the wired output (delayed and levelled here) and to {}.",
            names(&live)
        )
    } else if airplay.wired && live.is_empty() {
        format!(
            "Playing to the wired output only: {} not open.",
            names(&dead)
        )
    } else if airplay.wired {
        format!(
            "Playing to the wired output and to {}; {} not open.",
            names(&live),
            names(&dead)
        )
    } else if !live.is_empty() {
        format!(
            "Playing to {} only: the wired card is not open.",
            names(&live)
        )
    } else {
        "Streaming, but no output opened — see the error below.".to_string()
    };
    let airplay_error = airplay.error.clone().unwrap_or_default();
    let sink_rows: Vec<SinkRow> = airplay
        .bt
        .iter()
        .map(|link| {
            let knobs = sinks::get(&link.label);
            SinkRow {
                label: link.label.clone(),
                live: link.live,
                target: if knobs.enabled { "0" } else { "1" }.to_string(),
                toggle: if knobs.enabled { "Off" } else { "On" }.to_string(),
                delay_ms: knobs.delay_ms,
            }
        })
        .collect();
    let output_rows: Vec<OutputRow> = outputs(cx)
        .await
        .into_iter()
        .map(|output| OutputRow {
            name: output.name,
            target: if output.enabled { "0" } else { "1" }.to_string(),
            toggle: if output.enabled { "On" } else { "Off" }.to_string(),
        })
        .collect();
    Ok(view! {
        <section class="card" data-live=(respond::poll("/frag/audio", &next)) data-interval="5000">
            <div class="spread">
                <h2>"Card output"</h2>
                badge(label: &default_name, tone: "good")
            </div>
            <div class="row">
                for card in &status.cards {
                    if Some(card.index) == status.default_card {
                        badge(label: card.name.as_str(), tone: "good")
                    } else {
                        <form method="post" action="/act/audio/card" class="row">
                            <input type="hidden" name="card" value=(card.index) />
                            <input type="hidden" name="next" value=(next.clone()) />
                            <button class="tiny" title="Send the player's audio to this card">(card.name.clone())</button>
                        </form>
                    }
                }
            </div>
            if status.control.is_none() {
                empty(text: "No playback control on the active card — use the MPD volume above.")
            } else {
                <div style="margin-top:12px">
                    meter(percent: percent, tone: if muted { "bad" } else { "" })
                    <div class="times">
                        <span class="mono">(if muted { "muted".to_string() } else { format!("{level}%") })</span>
                        <span class="muted small">(status.control.clone().unwrap_or_default())</span>
                    </div>
                </div>
                <form method="post" action="/act/audio/volume" class="row" style="margin-top:8px">
                    <input type="range" data-pair="level" min="0" max="100" value=(level.max(0)) />
                    <input type="number" class="num" name="level" data-pair="level" min="0" max="100" step="1" value=(level.max(0)) />
                    <button class="tiny">"Set"</button>
                    <input type="hidden" name="next" value=(next.clone()) />
                </form>
                <form method="post" action="/act/audio/mute" class="row">
                    <input type="hidden" name="muted" value=(mute_target) />
                    <input type="hidden" name="next" value=(next.clone()) />
                    <button class="tiny">(mute_label)</button>
                </form>
            }
            <div class="spread" style="margin-top:16px">
                <span class="muted small">"Delay stage"</span>
                badge(label: stage_state, tone: stage_tone)
            </div>
            <p class="muted small">
                "The player's card output runs through this stage: it sets that output's own level and holds it back so the wired speakers can be lined up with a Bluetooth one (that speaker reaches you about a second late)."
            </p>
            <form method="post" action="/act/audio/level" class="row">
                <input type="range" data-pair="level" min="0" max="100" value=(stage.shape.level) />
                <input type="number" class="num" name="level" data-pair="level" min="0" max="100" step="1" value=(stage.shape.level) />
                <span class="muted small">"%"</span>
                <button class="tiny">"Set level"</button>
                <input type="hidden" name="next" value=(next.clone()) />
            </form>
            <form method="post" action="/act/audio/delay" class="row">
                <input type="range" data-pair="delay_ms" min="0" max=(shape::MAX_DELAY_MS) value=(stage.shape.delay_ms) />
                <input type="number" class="num" name="delay_ms" data-pair="delay_ms" min="0" max=(shape::MAX_DELAY_MS) step="1" value=(stage.shape.delay_ms) />
                <span class="muted small">"ms"</span>
                <button class="tiny">"Set delay"</button>
                <input type="hidden" name="next" value=(next.clone()) />
            </form>
            if !stage_error.is_empty() {
                <p class="muted small">(stage_error)</p>
            }
            <p class="muted small">
                <a href="/calibrate">"Measure these delays with the phone"</a>
            </p>
            <div class="spread" style="margin-top:16px">
                <span class="muted small">"AirPlay"</span>
                badge(label: airplay_state, tone: airplay_tone)
            </div>
            <p class="muted small">
                (airplay_detail)
                if airplay.streaming {
                    <span data-live="/frag/audio/frames" data-interval="5000"></span>
                }
            </p>
            for row in &sink_rows {
                <div class="row" style="margin-top:8px">
                    badge(label: row.label.as_str(), tone: if row.live { "good" } else { "" })
                    <form method="post" action="/act/audio/sink">
                        <input type="hidden" name="label" value=(row.label.clone()) />
                        <input type="hidden" name="enabled" value=(row.target.clone()) />
                        <input type="hidden" name="next" value=(next.clone()) />
                        <button class="tiny">(row.toggle.clone())</button>
                    </form>
                    <form method="post" action="/act/audio/sink" class="row">
                        <input type="range" data-pair="delay_ms" min="0" max=(sinks::MAX_DELAY_MS) value=(row.delay_ms) />
                        <input type="number" class="num" name="delay_ms" data-pair="delay_ms" min="0" max=(sinks::MAX_DELAY_MS) step="1" value=(row.delay_ms) />
                        <span class="muted small">"ms"</span>
                        <button class="tiny">"Set delay"</button>
                        <input type="hidden" name="label" value=(row.label.clone()) />
                        <input type="hidden" name="next" value=(next.clone()) />
                    </form>
                </div>
            }
            if !output_rows.is_empty() {
                <div class="spread" style="margin-top:16px">
                    <span class="muted small">"Player outputs"</span>
                    <span class="muted small">"every speaker the player can reach"</span>
                </div>
                for row in &output_rows {
                    <div class="row">
                        <span class="mono small">(row.name.clone())</span>
                        <form method="post" action="/act/audio/output">
                            <input type="hidden" name="name" value=(row.name.clone()) />
                            <input type="hidden" name="on" value=(row.target.clone()) />
                            <input type="hidden" name="next" value=(next.clone()) />
                            <button class="tiny">(row.toggle.clone())</button>
                        </form>
                    </div>
                }
            }
            if !airplay_error.is_empty() {
                <p class="muted small">(airplay_error)</p>
            }
        </section>
    })
}

/// MPD's outputs, off the async workers: a question about the player should not
/// stall the panel other sinks are rendered into.
async fn outputs(cx: &Cx) -> Vec<MpdOutput> {
    let cfg = super::super::cfg(cx);
    match tokio::task::spawn_blocking(move || client::outputs(&cfg)).await {
        Ok(Ok(outputs)) => outputs,
        _ => Vec::new(),
    }
}

/// `a`, `a and b`, `a, b, and c` — small lists read better than a join.
fn names(list: &[&str]) -> String {
    match list {
        [] => "nothing".to_string(),
        [one] => (*one).to_string(),
        [first, second] => format!("{first} and {second}"),
        _ => format!(
            "{}, and {}",
            list[..list.len() - 1].join(", "),
            list[list.len() - 1]
        ),
    }
}

/// The panel as a component, so a page can place it in its own `view!`.
#[component]
pub async fn panel(cx: &Cx) -> Result<impl View> {
    render(cx).await
}
