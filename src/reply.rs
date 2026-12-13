// Where a form post sends the browser, and how a host failure becomes a query
// string.
//
// Both front-ends answer the same `POST /act/<panel>/<action>` URLs, so the
// rules live here once: an action answers with a 303 to the page that posted it
// and the outcome in `?ok=`/`?err=`, which keeps a refresh from re-running it
// (CT-002). The response itself is the front-end's business.

use std::fmt::Display;

use crate::format::encode_component;

/// Run a blocking host call (MPD socket, `nmcli`, `amixer`) off the async
/// workers, turning both the join error and the call error into a flash line.
pub async fn blocking<T, E, F>(work: F) -> Result<T, String>
where
    F: FnOnce() -> Result<T, E> + Send + 'static,
    T: Send + 'static,
    E: Display + Send + 'static,
{
    match tokio::task::spawn_blocking(work).await {
        Ok(Ok(value)) => Ok(value),
        Ok(Err(err)) => Err(err.to_string()),
        Err(err) => Err(format!("worker failed: {err}")),
    }
}

/// Where a form post sends the browser next. Only a rooted, single-slash path
/// is followed; anything else (an absolute URL, a protocol-relative host) falls
/// back, so a crafted form cannot use these endpoints as an open redirect.
pub fn target(next: Option<&str>, fallback: &str) -> String {
    match next {
        Some(value) if value.starts_with('/') && !value.starts_with("//") => value.to_string(),
        _ => fallback.to_string(),
    }
}

/// The 303 destination: `next` with the outcome appended, or `next` unchanged
/// when there is nothing to say.
pub fn location(next: &str, fallback: &str, outcome: Result<(), String>) -> String {
    let next = if next.starts_with('/') && !next.starts_with("//") {
        next.to_string()
    } else {
        fallback.to_string()
    };
    let (key, message) = match outcome {
        Ok(()) => return next,
        Err(message) => ("err", message),
    };
    let separator = if next.contains('?') { '&' } else { '?' };
    format!("{next}{separator}{key}={}", encode_component(&message))
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn targets_stay_on_this_host() {
        assert_eq!(target(Some("/library"), "/"), "/library");
        assert_eq!(target(Some("/browse?path=Rock"), "/"), "/browse?path=Rock");
        assert_eq!(target(Some("https://evil.example"), "/"), "/");
        assert_eq!(target(Some("//evil.example"), "/"), "/");
        assert_eq!(target(None, "/player"), "/player");
    }

    #[test]
    fn a_silent_success_is_a_plain_target() {
        assert_eq!(location("/system", "/", Ok(())), "/system");
        assert_eq!(
            location("/browse?path=Rock", "/", Ok(())),
            "/browse?path=Rock"
        );
    }

    #[test]
    fn a_failure_is_encoded_onto_the_target() {
        assert_eq!(
            location("/act", "/", Err("no control".into())),
            "/act?err=no%20control"
        );
        assert_eq!(
            location("/browse?path=Rock", "/", Err("boom".into())),
            "/browse?path=Rock&err=boom"
        );
        // A message with a query's own punctuation must not become a parameter.
        assert_eq!(
            location("/wifi", "/", Err("ssid & pass?".into())),
            "/wifi?err=ssid%20%26%20pass%3F"
        );
    }

    #[test]
    fn absolute_targets_cannot_escape_the_host() {
        assert_eq!(location("https://evil.example", "/", Ok(())), "/");
        assert_eq!(location("//evil.example", "/", Ok(())), "/");
        assert_eq!(location("", "/player", Err("x".into())), "/player?err=x");
    }
}
