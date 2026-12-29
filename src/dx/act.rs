// The action surface of the port: every form post lands on
// `POST /act/<panel>/<action>` and is answered with a 303 carrying the outcome
// (CT-002), so a page that has not hydrated yet - and any bookmark - still
// works.
//
// These are plain axum routes merged in front of the SSR fallback, so an action
// never builds a component. Each body is the topcoat route's rule word for
// word: the host layer under `crate::host` is shared, and the measurement
// routes keep their JSON answer because that answer is data the page draws, not
// a place to go.

use axum::Router;
use axum::extract::Request;
use axum::http::{HeaderValue, StatusCode, header};
use axum::middleware::Next;
use axum::response::Response;
use axum::routing::post;
use dioxus::server::FullstackState;

use super::post::{FETCH_HEADER, LOCATION_HEADER};

pub mod audio;
pub mod bluetooth;
pub mod calibrate;
pub mod forms;
pub mod library;
pub mod measurement;
pub mod player;
pub mod queue;
pub mod reply;
pub mod rules;
pub mod sleep;
pub mod system;
pub mod wifi;

/// Every action URL the dashboard answers, one route each so an unknown one is
/// still the framework's 404.
pub fn routes() -> Router<FullstackState> {
    Router::new()
        .route("/act/player/command", post(player::command))
        .route("/act/player/volume", post(player::volume))
        .route("/act/player/seek", post(player::seek))
        .route("/act/player/play", post(player::play))
        .route("/act/player/add", post(player::add))
        .route("/act/player/load", post(player::load))
        .route("/act/queue/clear", post(queue::clear))
        .route("/act/queue/remove", post(queue::remove))
        .route("/act/queue/mode", post(queue::mode))
        .route("/act/queue/save", post(queue::save))
        .route("/act/queue/restore", post(queue::restore))
        .route("/act/queue/forget", post(queue::forget))
        .route("/act/audio/volume", post(audio::volume))
        .route("/act/audio/mute", post(audio::mute))
        .route("/act/audio/level", post(audio::level))
        .route("/act/audio/delay", post(audio::delay))
        .route("/act/audio/sink", post(audio::sink))
        .route("/act/audio/output", post(audio::output))
        .route("/act/audio/card", post(audio::card))
        .route("/act/audio/profile", post(audio::profile))
        .route("/act/audio/trim", post(audio::trim))
        .route("/act/audio/fx", post(audio::fx))
        .route("/act/audio/boost", post(audio::boost))
        .route("/act/bluetooth/volume", post(bluetooth::volume))
        .route("/act/bluetooth/power", post(bluetooth::power))
        .route("/act/bluetooth/scan", post(bluetooth::scan))
        .route("/act/bluetooth/action", post(bluetooth::action))
        .route("/act/calibrate/begin", post(calibrate::begin))
        .route("/act/calibrate/solo", post(calibrate::solo))
        .route("/act/calibrate/play", post(calibrate::play))
        .route("/act/calibrate/chirps/start", post(calibrate::chirps_start))
        .route("/act/calibrate/chirps/stop", post(calibrate::chirps_stop))
        .route("/act/calibrate/measure", post(calibrate::measure))
        .route("/act/calibrate/apply", post(calibrate::apply))
        .route("/act/calibrate/cancel", post(calibrate::cancel))
        .route("/act/library/rescan", post(library::rescan))
        .route("/act/system/reboot", post(system::reboot))
        .route("/act/sleep/start", post(sleep::start))
        .route("/act/sleep/cancel", post(sleep::cancel))
        .route("/act/switch/set", post(sleep::set))
        .route("/act/switch/add", post(sleep::add))
        .route("/act/switch/remove", post(sleep::remove))
        .route("/act/switch/scan", post(sleep::scan))
        .route("/act/wifi/scan", post(wifi::scan))
        .route("/act/wifi/connect", post(wifi::connect))
        .route("/act/wifi/disconnect", post(wifi::disconnect))
        .route("/act/wifi/forget", post(wifi::forget))
        .layer(axum::middleware::from_fn(outcome_only))
}

/// A post from the client asks for the outcome without the page behind it: the
/// 303 becomes a 204 that names the same place in `x-location`. A form post
/// from a page that has not hydrated sends no such header and still gets its
/// redirect.
async fn outcome_only(request: Request, next: Next) -> Response {
    let wanted = request.headers().contains_key(FETCH_HEADER);
    let mut response = next.run(request).await;
    if wanted
        && response.status() == StatusCode::SEE_OTHER
        && let Some(location) = response.headers_mut().remove(header::LOCATION)
        && let Ok(location) = HeaderValue::from_bytes(location.as_bytes())
    {
        *response.status_mut() = StatusCode::NO_CONTENT;
        response.headers_mut().insert(LOCATION_HEADER, location);
    }
    response
}

#[cfg(test)]
mod tests {
    use super::*;
    use axum::body::Body;
    use tower::ServiceExt;

    async fn post_to(headers: &[(&str, &str)]) -> Response {
        let app: Router = Router::new()
            .route(
                "/act",
                post(|| async { reply::redirect("/?err=no%20speaker") }),
            )
            .layer(axum::middleware::from_fn(outcome_only));
        let mut request = axum::http::Request::post("/act");
        for (name, value) in headers {
            request = request.header(*name, *value);
        }
        app.oneshot(request.body(Body::empty()).unwrap())
            .await
            .unwrap()
    }

    #[tokio::test]
    async fn a_client_post_gets_the_outcome_without_the_redirect() {
        let response = post_to(&[(FETCH_HEADER, "1")]).await;
        assert_eq!(response.status(), StatusCode::NO_CONTENT);
        assert!(response.headers().get(header::LOCATION).is_none());
        assert_eq!(
            response.headers().get(LOCATION_HEADER).unwrap(),
            "/?err=no%20speaker"
        );
    }

    #[tokio::test]
    async fn a_plain_form_post_still_redirects() {
        let response = post_to(&[]).await;
        assert_eq!(response.status(), StatusCode::SEE_OTHER);
        assert_eq!(
            response.headers().get(header::LOCATION).unwrap(),
            "/?err=no%20speaker"
        );
    }
}
