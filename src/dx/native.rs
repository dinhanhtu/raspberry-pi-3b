// JSON reads for the native Android remote.
//
// The pages read through `#[server]` functions, whose URLs and encoding belong
// to dioxus. A phone app that is not a browser wants a plain GET that answers
// JSON, so each route here calls the same server function the panel does and
// sends its `Read<T>` envelope as it is - one source for what a card shows and
// what the app shows. Writes need nothing new: the app posts the form routes in
// `act` with the `x-pi-fetch` header and reads the outcome from `x-location`.

use axum::Json;
use axum::Router;
use axum::extract::Query;
use axum::http::{StatusCode, header};
use axum::response::{IntoResponse, Response};
use axum::routing::get;
use dioxus::prelude::ServerFnError;
use serde::{Deserialize, Serialize};

use super::api;
use super::read::Read;

pub fn routes<S: Clone + Send + Sync + 'static>() -> Router<S> {
    Router::new()
        .route("/native/player", get(|| answer(api::panel_player())))
        .route("/native/queue", get(|| answer(api::panel_queue())))
        .route("/native/saved", get(|| answer(api::panel_saved())))
        .route("/native/audio", get(|| answer(api::panel_audio())))
        .route("/native/system", get(|| answer(api::panel_system())))
        .route("/native/bluetooth", get(|| answer(api::panel_bluetooth())))
        .route("/native/wifi", get(|| answer(api::panel_wifi())))
        .route("/native/meter", get(meter))
        .route("/native/spectrum", get(spectrum))
        .route("/native/search", get(search))
        .route("/native/browse", get(browse))
}

#[derive(Deserialize)]
struct Ask {
    #[serde(default)]
    q: String,
    #[serde(default)]
    path: String,
}

#[derive(Deserialize)]
struct Since {
    #[serde(default)]
    since: u64,
}

/// The wired output's levels since the chunk the app saw last, the same answer the page's meter polls.
async fn meter(Query(ask): Query<Since>) -> Response {
    answer(api::meter_read(ask.since)).await
}

/// The wired output's spectrum right now: bands, lowest first, in sample units like the meter.
async fn spectrum() -> Response {
    crate::host::meter::flush();
    answer(async { Ok::<_, ServerFnError>(Read::ok(crate::host::spectrum::read())) }).await
}

async fn search(Query(ask): Query<Ask>) -> Response {
    answer(api::panel_search(ask.q)).await
}

async fn browse(Query(ask): Query<Ask>) -> Response {
    answer(api::panel_browse(ask.path)).await
}

/// A read that failed inside the host is still an answer (it carries its own
/// `error`); only a server function that could not run at all is a 502.
async fn answer<T: Serialize>(
    read: impl Future<Output = Result<Read<T>, ServerFnError>>,
) -> Response {
    match read.await {
        Ok(read) => {
            let mut response = Json(read).into_response();
            response.headers_mut().insert(
                header::CACHE_CONTROL,
                header::HeaderValue::from_static("no-store"),
            );
            response
        }
        Err(err) => (StatusCode::BAD_GATEWAY, err.to_string()).into_response(),
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::config::Config;
    use axum::body::{Body, to_bytes};
    use axum::http::Request;
    use tower::ServiceExt;

    async fn get_json(app: Router, uri: &str) -> (StatusCode, serde_json::Value) {
        let request = Request::get(uri).body(Body::empty()).expect("request");
        let response = app.oneshot(request).await.expect("answered");
        let status = response.status();
        let bytes = to_bytes(response.into_body(), usize::MAX)
            .await
            .expect("body");
        (
            status,
            serde_json::from_slice(&bytes).unwrap_or(serde_json::Value::Null),
        )
    }

    /// An empty search is no search: the app clears its list without an error
    /// strip, and needs no MPD to learn that.
    #[tokio::test]
    async fn an_empty_search_is_an_empty_list_without_an_error() {
        let (status, body) = get_json(routes::<()>(), "/native/search?q=%20").await;
        assert_eq!(status, StatusCode::OK);
        assert_eq!(body["value"]["files"], serde_json::json!([]));
        assert!(body["error"].is_null(), "{body}");
    }

    /// With no daemon behind it a read answers 200 and says why in `error`,
    /// beside a value of the right shape, so the app keeps its last good one.
    #[tokio::test]
    async fn a_read_with_no_mpd_carries_the_reason_and_the_shape() {
        // A port nothing listens on, not the default: a dev machine may run its own mpd.
        let port = std::net::TcpListener::bind("127.0.0.1:0")
            .and_then(|listener| listener.local_addr())
            .expect("a free port")
            .port();
        let _env = crate::config::ENV_LOCK.lock().await;
        unsafe { std::env::set_var("MPD_PORT", port.to_string()) };
        let (status, body) = get_json(routes::<()>(), "/native/queue").await;
        unsafe { std::env::remove_var("MPD_PORT") };
        assert_eq!(status, StatusCode::OK);
        assert!(body["error"].is_string(), "{body}");
        assert!(body["value"]["entries"].is_array(), "{body}");
    }

    /// The three host cards answer in the shape the app's models read, whatever
    /// the host has: a Pi-less machine still gets the keys, with the reason beside.
    #[tokio::test]
    async fn the_host_cards_keep_their_shape_without_the_host() {
        for (uri, key) in [
            ("/native/system", "status"),
            ("/native/bluetooth", "status"),
            ("/native/wifi", "scanned"),
        ] {
            let (status, body) = get_json(routes::<()>(), uri).await;
            assert_eq!(status, StatusCode::OK, "{uri}");
            assert!(
                body["value"][key].is_array() || body["value"][key].is_object(),
                "{uri}: {body}"
            );
        }
    }

    /// Silence is an answer of zeros, so the app's bars sink instead of freezing on the last reading.
    #[tokio::test]
    async fn the_meter_answers_levels_for_both_channels() {
        let (status, body) = get_json(routes::<()>(), "/native/meter?since=0").await;
        assert_eq!(status, StatusCode::OK);
        assert_eq!(
            body["value"]["peak"].as_array().map(Vec::len),
            Some(2),
            "{body}"
        );
        assert_eq!(
            body["value"]["rms"].as_array().map(Vec::len),
            Some(2),
            "{body}"
        );
        assert!(body["value"]["seq"].is_u64(), "{body}");
    }

    #[tokio::test]
    async fn the_spectrum_answers_one_value_per_band() {
        let (status, body) = get_json(routes::<()>(), "/native/spectrum").await;
        assert_eq!(status, StatusCode::OK);
        let bands = body["value"]["bands"].as_array().expect("bands");
        assert_eq!(bands.len(), crate::host::spectrum::BANDS, "{body}");
    }

    /// The tunnel's password covers these reads like the pages: a phone on the
    /// public name is asked for credentials before it is told what plays.
    #[tokio::test]
    async fn the_public_host_asks_for_the_password() {
        let cfg = Config {
            auth: Some("travis:secret".to_string()),
            public_host: Some("pi.example.sg".to_string()),
            ..Config::from_env()
        };
        let app = super::super::plumbing::guard(routes::<()>(), &cfg);
        let request = Request::get("/native/player")
            .header(header::HOST, "pi.example.sg")
            .body(Body::empty())
            .expect("request");
        let response = app.oneshot(request).await.expect("answered");
        assert_eq!(response.status(), StatusCode::UNAUTHORIZED);
    }
}
