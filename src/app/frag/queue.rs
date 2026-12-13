// GET /frag/queue — the queue window around the current song.

use topcoat::Result;
use topcoat::context::Cx;
use topcoat::router::route;
use topcoat::view::{View, ViewExt, ViewHandle, class, component, view};

use super::super::respond;
use crate::mpd::client::{self, QueueEntry};
use crate::ui::empty;
use crate::ui::format;

const LIMIT: i64 = 120;
const CONTEXT: i64 = 20;

async fn window(cx: &Cx) -> (Vec<QueueEntry>, i64, i64, String) {
    let cfg = super::super::cfg(cx);
    match tokio::task::spawn_blocking(move || client::queue_with_pos(&cfg, LIMIT, CONTEXT)).await {
        Ok(Ok((entries, length, pos))) => (entries, length, pos, String::new()),
        Ok(Err(err)) => (Vec::new(), 0, -1, err.0),
        Err(err) => (Vec::new(), 0, -1, format!("queue task failed: {err}")),
    }
}

/// GET /frag/queue — the polled endpoint. It renders only the panel, never
/// the page shell around it.
#[route(GET)]
pub async fn panel_route(cx: &Cx) -> Result<ViewHandle> {
    render(cx).await?.first().await
}

/// The panel body, shared by the polled endpoint and the page.
pub async fn render(cx: &Cx) -> Result<impl View> {
    let next = super::super::respond::page(cx);
    let (entries, length, current, error) = window(cx).await;
    let summary = if length > 0 {
        let first = entries.first().map(|entry| entry.pos).unwrap_or(0);
        let last = entries.last().map(|entry| entry.pos + 1).unwrap_or(0);
        format!("{first}–{last} of {length}")
    } else {
        String::new()
    };
    Ok(view! {
        <section class="card full" data-live=(respond::poll("/frag/queue", &next)) data-interval="5000">
            <div class="spread">
                <h2>"Queue"</h2>
                if !summary.is_empty() {
                    <span class="muted small mono">(summary)</span>
                }
            </div>
            if !error.is_empty() {
                <p class="banner err">(error)</p>
            }
            if entries.is_empty() {
                empty(text: "The queue is empty — queue a folder from the form below.")
            } else {
                <ul class="queue">
                    for entry in &entries {
                        <li class=(class!("cur" if entry.pos == current))>
                            <form method="post" action="/act/player/play">
                                <input type="hidden" name="pos" value=(entry.pos) />
                                <input type="hidden" name="next" value=(next.clone()) />
                                <button type="submit">
                                    <span class="title">(entry.title.as_str())</span>
                                    <span class="time">
                                        if entry.artist.is_empty() {
                                            (format::duration(entry.time as f64))
                                        } else {
                                            (entry.artist.as_str()) " · " (format::duration(entry.time as f64))
                                        }
                                    </span>
                                </button>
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
