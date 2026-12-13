// GET /frag/now — cover, titles, progress, transport and the MPD volume.

use topcoat::Result;
use topcoat::context::Cx;
use topcoat::router::route;
use topcoat::view::{View, ViewExt, ViewHandle, component, view};

use super::super::respond;
use crate::mpd::client::{self, PlayerState};
use crate::ui::format;
use crate::ui::{badge, meter};

async fn state(cx: &Cx) -> (PlayerState, String) {
    let cfg = super::super::cfg(cx);
    match tokio::task::spawn_blocking(move || client::player(&cfg)).await {
        Ok(Ok(player)) => (player, String::new()),
        Ok(Err(err)) => (PlayerState::default(), err.0),
        Err(err) => (PlayerState::default(), format!("player task failed: {err}")),
    }
}

/// GET /frag/now — the polled endpoint. It renders only the panel, never
/// the page shell around it.
#[route(GET)]
pub async fn panel_route(cx: &Cx) -> Result<ViewHandle> {
    render(cx).await?.first().await
}

/// The panel body, shared by the polled endpoint and the page.
pub async fn render(cx: &Cx) -> Result<impl View> {
    let next = super::super::respond::page(cx);
    let (player, error) = state(cx).await;
    let playing = player.state == "play";
    let duration = player.duration.max(0.0);
    let progress = if duration > 0.0 {
        (player.elapsed / duration * 100.0).clamp(0.0, 100.0)
    } else {
        0.0
    };
    let key = format::track_key(&player.track.file);
    let title = if player.track.title.is_empty() {
        "Nothing playing".to_string()
    } else {
        player.track.title.clone()
    };
    let artist = player.track.artist.clone();
    let album = match (player.track.album.as_str(), player.track.date.as_str()) {
        ("", "") => String::new(),
        (album, "") => album.to_string(),
        ("", date) => date.to_string(),
        (album, date) => format!("{album} ({date})"),
    };
    let state_label = format::state_label(&player.state);
    let transport = if playing { "pause" } else { "play" };
    let transport_icon = if playing { "⏸" } else { "▶" };
    let volume_label = if player.volume >= 0 {
        format!("MPD {}", player.volume)
    } else {
        "MPD –".to_string()
    };
    Ok(view! {
        <section class="card full" data-live=(respond::poll("/frag/now", &next)) data-interval="3000">
            <div class="spread">
                <h2>"Now playing"</h2>
                <span class="row">
                    badge(label: state_label, tone: if playing { "good" } else { "warn" })
                    badge(label: &volume_label)
                </span>
            </div>
            if !error.is_empty() {
                <p class="banner err">(error)</p>
            }
            <div class="hero">
                <img class="cover" src=(format!("/art?v={key}")) alt="cover art" />
                <div class="titles">
                    <div class="t">(title)</div>
                    if !artist.is_empty() {
                        <div class="a">(artist)</div>
                    }
                    if !album.is_empty() {
                        <div class="a small">(album)</div>
                    }
                </div>
            </div>
            <div style="margin-top:14px">
                meter(percent: progress)
                <div class="times">
                    <span class="mono">(format::duration(player.elapsed))</span>
                    <span class="mono">(format::duration(duration))</span>
                </div>
            </div>
            <form method="post" action="/act/player/seek" class="row" style="margin-top:8px">
                <input type="range" name="seconds" min="0" max=(duration.round().max(1.0)) value=(player.elapsed.round()) step="1" />
                <button class="tiny">"Seek"</button>
                <input type="hidden" name="next" value=(next.clone()) />
            </form>
            <form method="post" action="/act/player/command" class="transport">
                <button class="tiny" name="command" value="previous" aria-label="Previous">"⏮"</button>
                <button class="primary play" name="command" value=(transport) aria-label=(transport)>(transport_icon)</button>
                <button class="tiny" name="command" value="stop" aria-label="Stop">"⏹"</button>
                <button class="tiny" name="command" value="next" aria-label="Next">"⏭"</button>
                <input type="hidden" name="next" value=(next.clone()) />
            </form>
            <form method="post" action="/act/player/volume" class="row">
                <label for="mpd-level">"MPD volume"</label>
                <input id="mpd-level" type="range" name="level" min="0" max="100" value=(if player.volume >= 0 { player.volume } else { 0 }) />
                <button class="tiny">"Set"</button>
                <input type="hidden" name="next" value=(next.clone()) />
            </form>
        </section>
    })
}

/// The panel as a component, so a page can place it in its own `view!`.
#[component]
pub async fn panel(cx: &Cx) -> Result<impl View> {
    render(cx).await
}
