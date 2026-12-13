// GET /frag/library — index size, service health, scan age and the top-level
// folders for browsing.

use topcoat::Result;
use topcoat::context::Cx;
use topcoat::router::route;
use topcoat::view::{View, ViewExt, ViewHandle, component, view};

use super::super::respond;
use crate::host::library;
use crate::ui::format;
use crate::ui::{badge, empty, stat};

/// GET /frag/library — the polled endpoint. It renders only the panel, never
/// the page shell around it.
#[route(GET)]
pub async fn panel_route(cx: &Cx) -> Result<ViewHandle> {
    render(cx).await?.first().await
}

/// The panel body, shared by the polled endpoint and the page.
pub async fn render(cx: &Cx) -> Result<impl View> {
    let next = super::super::respond::page(cx);
    let cfg = super::super::cfg(cx);
    let status = library::status(&cfg).await;
    let stats = status.stats.clone();
    let folders = library::music_dir_entries(&cfg.music_dir, 60);
    let scanned = format::ago(status.scanned_at);
    let tracks = stats.tracks.to_string();
    let size = format::bytes(stats.bytes);
    let artists = stats
        .artists
        .map(|value| value.to_string())
        .unwrap_or_else(|| "–".to_string());
    let albums = stats
        .albums
        .map(|value| value.to_string())
        .unwrap_or_else(|| "–".to_string());
    Ok(view! {
        <section class="card full" data-live=(respond::poll("/frag/library", &next)) data-interval="15000">
            <div class="spread">
                <h2>"Library"</h2>
                <span class="row">
                    badge(label: stats.source, tone: if stats.source == "minidlna db" { "good" } else { "warn" })
                    <span class="muted small">(scanned)</span>
                </span>
            </div>
            <div class="grid">
                stat(key: "Tracks", value: &tracks)
                stat(key: "Size", value: &size)
                stat(key: "Artists", value: &artists)
                stat(key: "Albums", value: &albums)
            </div>
            <div class="row" style="margin-top:12px">
                for (label, state) in [("minidlna", &status.services.minidlna), ("mpd", &status.services.mpd), ("upmpdcli", &status.services.upmpdcli), ("smbd", &status.services.smbd)] {
                    <span class="row tight">
                        <span class="muted small">(label)</span>
                        badge(label: state.as_str(), tone: if state == "active" { "good" } else { "bad" })
                    </span>
                }
            </div>
            <form method="post" action="/act/library/rescan" class="row" style="margin-top:10px">
                <input type="hidden" name="next" value=(next.clone()) />
                <button class="tiny">"Rescan minidlna"</button>
            </form>
            <h2 style="margin-top:18px">"Folders"</h2>
            if folders.is_empty() {
                empty(text: "No folders in the music directory.")
            } else {
                <div class="chips">
                    for (name, count) in &folders {
                        <a class="chip" href=(format!("/browse?path={}", format::encode_component(name)))>
                            <span>(name)</span>
                            <span class="muted small mono">(count)</span>
                        </a>
                    }
                </div>
            }
            <p class="muted small" style="margin-bottom:0">(status.music_dir)</p>
            <a class="link small" href="/browse">"Open the browser"</a>
        </section>
    })
}

/// The panel as a component, so a page can place it in its own `view!`.
#[component]
pub async fn panel(cx: &Cx) -> Result<impl View> {
    render(cx).await
}
