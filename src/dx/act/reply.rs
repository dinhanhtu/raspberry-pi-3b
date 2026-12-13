// What an action answers with: a 303 back to the page that posted it, or the
// measuring run's JSON.
//
// The rule behind the destination is `crate::reply`'s, shared with the topcoat
// front-end so the two cannot disagree about what a `next` field may point at.

use axum::Json;
use axum::body::Body;
use axum::http::{StatusCode, header};
use axum::response::{IntoResponse, Response};
use serde::Serialize;

pub use crate::reply::{blocking, target};

/// Send the browser back to `next` carrying the outcome of the action.
pub fn flash(next: &str, fallback: &str, outcome: Result<(), String>) -> Response {
    redirect(&crate::reply::location(next, fallback, outcome))
}

pub fn redirect(location: &str) -> Response {
    Response::builder()
        .status(StatusCode::SEE_OTHER)
        .header(header::LOCATION, location)
        // The answer is per-post: a cache that keeps it would replay the move.
        .header(header::CACHE_CONTROL, "no-store")
        .body(Body::empty())
        .expect("a redirect")
}

/// A measuring route's answer: JSON, never cached, always 200 - a failed take is
/// the normal case and the page shows the reason in the body.
pub fn json<T: Serialize>(body: T) -> Response {
    let mut response = Json(body).into_response();
    response.headers_mut().insert(
        header::CACHE_CONTROL,
        header::HeaderValue::from_static("no-store"),
    );
    response
}

#[cfg(test)]
mod tests {
    use super::*;

    fn location_of(response: &Response) -> String {
        response
            .headers()
            .get(header::LOCATION)
            .map(|value| value.to_str().unwrap_or("").to_string())
            .unwrap_or_default()
    }

    fn header_of(response: &Response, name: header::HeaderName) -> String {
        response
            .headers()
            .get(name)
            .map(|value| value.to_str().unwrap_or("").to_string())
            .unwrap_or_default()
    }

    #[test]
    fn a_form_answers_303_with_the_page_it_came_from() {
        let response = flash("/system", "/", Ok(()));
        assert_eq!(response.status(), StatusCode::SEE_OTHER);
        assert_eq!(location_of(&response), "/system");
        assert_eq!(header_of(&response, header::CACHE_CONTROL), "no-store");
    }

    #[test]
    fn a_refusal_rides_on_the_same_answer() {
        let response = flash("/bluetooth", "/bluetooth", Err("no speaker".into()));
        assert_eq!(response.status(), StatusCode::SEE_OTHER);
        assert_eq!(location_of(&response), "/bluetooth?err=no%20speaker");
        // A target that is not one of our pages falls back, not off the host.
        let response = flash("//evil.example", "/wifi", Ok(()));
        assert_eq!(location_of(&response), "/wifi");
    }

    #[test]
    fn a_measurement_answers_json_that_is_never_cached() {
        let response = json(crate::model::Reply::failure("no chirp"));
        assert_eq!(response.status(), StatusCode::OK);
        assert_eq!(
            header_of(&response, header::CONTENT_TYPE),
            "application/json"
        );
        assert_eq!(header_of(&response, header::CACHE_CONTROL), "no-store");
    }
}
