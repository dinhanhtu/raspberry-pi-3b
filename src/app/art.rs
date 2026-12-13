// GET /art - the current track's embedded cover, or a drawn placeholder.
//
// Bytes, not a view: album art inside the page HTML would be base64 in every
// poll reply and would defeat the browser cache. The sniff and the placeholder
// are shared with the dioxus front-end in `crate::media`.

use topcoat::Result;
use topcoat::context::Cx;
use topcoat::router::{response::Response, route};

use super::respond;

#[route(GET)]
async fn art(cx: &Cx) -> Result<Response> {
    if topcoat::router::request::uri(cx)
        .query()
        .is_some_and(|query| query.contains("placeholder"))
    {
        return Ok(placeholder());
    }
    let cfg = super::cfg(cx);
    let file = tokio::task::spawn_blocking(move || {
        crate::mpd::client::player(&cfg).map(|player| player.track.file)
    })
    .await
    .ok()
    .and_then(|result| result.ok())
    .unwrap_or_default();
    if file.is_empty() {
        return Ok(placeholder());
    }
    let mpd = super::cfg(cx);
    let art = tokio::task::spawn_blocking(move || crate::mpd::actions::albumart(&mpd, &file))
        .await
        .ok()
        .and_then(|result| result.ok())
        .flatten();
    Ok(match art {
        Some(data) if !data.is_empty() => {
            let content_type = crate::media::sniff(&data);
            respond::bytes(content_type, data)
        }
        _ => placeholder(),
    })
}

fn placeholder() -> Response {
    respond::bytes(
        "image/svg+xml",
        crate::media::PLACEHOLDER.as_bytes().to_vec(),
    )
}
