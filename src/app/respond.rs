// Response bodies that are not views: redirects after a form post, the album
// art bytes, and the fragment/pages' flash carrying redirect.

use topcoat::router::{Body, response::Response};

use crate::ui::format::encode_component;

pub fn redirect(location: &str) -> Response {
    Response::builder()
        .status(303)
        .header("location", location)
        .body(Body::empty())
        .expect("response")
}

pub fn bytes(content_type: &str, data: Vec<u8>) -> Response {
    Response::builder()
        .status(200)
        .header("content-type", content_type)
        .header("cache-control", "no-store")
        .body(Body::from(data))
        .expect("response")
}

/// Bytes the binary carries (the home-screen icons): the embedded copy is
/// borrowed, not rebuilt per request, and revalidated like the stylesheet.
pub fn asset(content_type: &str, data: &'static [u8]) -> Response {
    Response::builder()
        .status(200)
        .header("content-type", content_type)
        .header("cache-control", "no-cache")
        .body(Body::from(data))
        .expect("response")
}

/// The challenge for the public hostname: a browser re-asks with credentials
/// instead of showing a bare 401 page.
pub fn unauthorized() -> Response {
    Response::builder()
        .status(401)
        .header(
            "www-authenticate",
            "Basic realm=\"pi-dash\", charset=\"UTF-8\"",
        )
        .header("content-type", "text/plain; charset=utf-8")
        .header("cache-control", "no-store")
        .body(Body::from("authentication required\n"))
        .expect("response")
}

pub fn text(content_type: &str, body: &'static str) -> Response {
    Response::builder()
        .status(200)
        // The bundle has no content hash, so let the browser revalidate; a 304
        // costs one round trip on a LAN and a stale stylesheet costs a session.
        .header("content-type", content_type)
        .header("cache-control", "no-cache")
        .body(Body::from(body))
        .expect("response")
}

/// Where a form post sends the browser next. Only a rooted, single-slash path
/// is followed; anything else (an absolute URL, a protocol-relative host) falls
/// back, so a crafted form cannot use this endpoint as an open redirect.
pub fn target(next: &Option<String>, fallback: &str) -> String {
    match next.as_deref() {
        Some(value) if value.starts_with('/') && !value.starts_with("//") => value.to_string(),
        _ => fallback.to_string(),
    }
}

/// Run a blocking host call (MPD socket, `nmcli`, `amixer`) off the async
/// workers, turning both the join error and the call error into a flash line.
pub async fn blocking<T, E, F>(work: F) -> Result<T, String>
where
    F: FnOnce() -> Result<T, E> + Send + 'static,
    T: Send + 'static,
    E: std::fmt::Display + Send + 'static,
{
    match tokio::task::spawn_blocking(work).await {
        Ok(Ok(value)) => Ok(value),
        Ok(Err(err)) => Err(err.to_string()),
        Err(err) => Err(format!("worker failed: {err}")),
    }
}

/// Send the browser back to `next` carrying the outcome of the action.
pub fn flash_redirect(next: &str, outcome: Result<(), String>) -> Response {
    let next = if next.starts_with('/') && !next.starts_with("//") {
        next
    } else {
        "/"
    };
    let (key, message) = match outcome {
        Ok(()) => ("ok", String::new()),
        Err(message) => ("err", message),
    };
    if message.is_empty() {
        return redirect(next);
    }
    let separator = if next.contains('?') { '&' } else { '?' };
    redirect(&format!(
        "{next}{separator}{key}={}",
        encode_component(&message)
    ))
}

#[cfg(test)]
mod tests {
    use super::*;

    fn header(response: &Response, name: &str) -> String {
        response
            .headers()
            .get(name)
            .map(|v| v.to_str().unwrap_or("").to_string())
            .unwrap_or_default()
    }

    #[test]
    fn redirects_are_303_with_the_target() {
        let response = redirect("/library");
        assert_eq!(response.status(), 303);
        assert_eq!(header(&response, "location"), "/library");
    }

    #[test]
    fn flash_messages_are_encoded_onto_the_target() {
        let response = flash_redirect("/act", Err("no control".into()));
        assert_eq!(header(&response, "location"), "/act?err=no%20control");
        let response = flash_redirect("/browse?path=Rock", Ok(()));
        assert_eq!(header(&response, "location"), "/browse?path=Rock");
        let response = flash_redirect("/browse?path=Rock", Err("boom".into()));
        assert_eq!(header(&response, "location"), "/browse?path=Rock&err=boom");
    }

    #[test]
    fn absolute_targets_cannot_escape_the_host() {
        assert_eq!(
            header(&flash_redirect("https://evil.example", Ok(())), "location"),
            "/"
        );
        assert_eq!(
            header(&flash_redirect("//evil.example", Ok(())), "location"),
            "/"
        );
    }

    #[test]
    fn targets_stay_on_this_host() {
        assert_eq!(target(&Some("/library".into()), "/"), "/library");
        assert_eq!(
            target(&Some("/browse?path=Rock".into()), "/"),
            "/browse?path=Rock"
        );
        assert_eq!(target(&Some("https://evil.example".into()), "/"), "/");
        assert_eq!(target(&Some("//evil.example".into()), "/"), "/");
        assert_eq!(target(&None, "/player"), "/player");
    }

    #[test]
    fn bytes_are_not_cached() {
        let response = bytes("image/png", vec![1, 2, 3]);
        assert_eq!(response.status(), 200);
        assert_eq!(header(&response, "cache-control"), "no-store");
    }
}
