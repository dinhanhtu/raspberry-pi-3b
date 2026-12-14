// The two byte routes a page asks for besides HTML: the cover of the track that
// is playing, and the chirp file the measure page plays.
//
// Both are routes on the router the pages sit behind, so neither ever reaches
// the render path, and both sit behind the same auth gate: a cover and a chirp
// file are the page's own bytes, not a login asset, so the public host asks for
// credentials before either.

use axum::Router;
use axum::http::{StatusCode, Uri, header};
use axum::response::Response;

use super::plumbing::reply;
use crate::config::Config;
use crate::host::calib;
use crate::media;
use dioxus::server::FullstackState;

pub fn routes() -> Router<FullstackState> {
    Router::new()
        .route("/art", axum::routing::get(art))
        .route("/act/calibrate/chirps.wav", axum::routing::get(chirps))
}

/// The cover, read from the file MPD is playing. A `?placeholder` query asks for
/// the drawn one outright, which is what the player page uses before the first
/// read comes back and after a track with no cover.
async fn art(uri: Uri) -> Response {
    if uri
        .query()
        .is_some_and(|query| query.contains("placeholder"))
    {
        return placeholder();
    }
    let cfg = Config::from_env();
    let playing = cfg.clone();
    let file = tokio::task::spawn_blocking(move || {
        crate::mpd::client::player(&playing).map(|player| player.track.file)
    })
    .await
    .ok()
    .and_then(|result| result.ok())
    .unwrap_or_default();
    if file.is_empty() {
        return placeholder();
    }
    let art = tokio::task::spawn_blocking(move || crate::mpd::actions::albumart(&cfg, &file))
        .await
        .ok()
        .and_then(|result| result.ok())
        .flatten();
    match art {
        // No name is carried, so no reader may hold these bytes: the next track
        // is the same URL.
        Some(data) if !data.is_empty() => reply(media::sniff(&data), "no-store", data),
        _ => placeholder(),
    }
}

fn placeholder() -> Response {
    reply("image/svg+xml", "no-store", media::PLACEHOLDER)
}

/// The five-chirp file the measure page streams, with no speaker wake on the
/// front, downloadable so the count and the sound can be checked without a
/// phone. The bytes are the same on every build that has not changed them, but
/// they carry no stamp here, so no reader may hold them forever.
async fn chirps() -> Response {
    let body = calib::chirp_wav(0);
    Response::builder()
        .status(StatusCode::OK)
        .header(header::CONTENT_TYPE, "audio/wav")
        .header(header::CONTENT_LENGTH, body.len())
        .header(header::CACHE_CONTROL, "no-cache")
        .body(body.into())
        .expect("a wav response")
}

#[cfg(test)]
mod tests {
    use super::*;
    use axum::body::to_bytes;
    use axum::http::Uri;

    /// The measure page links the file, so the handler has to answer the bytes
    /// itself rather than a page that links it.
    #[tokio::test]
    async fn the_chirp_file_is_served_as_wav_bytes() {
        let response = chirps().await;
        assert_eq!(response.status(), StatusCode::OK);
        assert_eq!(
            response.headers()[header::CONTENT_TYPE],
            "audio/wav",
            "the browser plays it by its type"
        );
        let body = to_bytes(response.into_body(), usize::MAX)
            .await
            .expect("body");
        assert!(body.starts_with(b"RIFF"), "a wav file starts with RIFF");
    }

    /// A track with no cover is the common case on this Pi's library, and the
    /// placeholder is a request of its own so the page can show it first.
    #[tokio::test]
    async fn the_placeholder_answers_without_asking_mpd() {
        let uri: Uri = "/art?placeholder".parse().expect("uri");
        let response = art(uri).await;
        assert_eq!(response.status(), StatusCode::OK);
        assert_eq!(response.headers()[header::CONTENT_TYPE], "image/svg+xml");
    }
}
