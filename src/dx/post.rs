// The write half: a form's fields, posted exactly as the browser would have
// posted them, so a control never takes the page down.
//
// The answer is a `303` to the page the action names, and the outcome rides in
// that answer's URL - the same `?ok=`/`?err=` a page load reads through
// `format::flash`. Following the redirect and reading it is the whole contract:
// the panel never needs to know what the action did, only whether the Pi said
// yes, and the reader stays on the page either way.
//
// A form that has not hydrated still posts itself: every form carries `method`,
// `action` and `next`, so the route's native answer is a page. Nothing here is
// a fallback for that - it is the hydrated path, which is the one a phone takes.

use crate::format::{self, Flash};
use crate::model::Reply;

/// Sent by the client's own posts. It asks for the outcome alone: following the
/// 303 would make the Pi render the whole page it names (seconds on a Pi 3B)
/// only so the client can read the query string off that page's URL.
pub const FETCH_HEADER: &str = "x-pi-fetch";

/// Where the 303 would have gone, for a post that sent `FETCH_HEADER`.
pub const LOCATION_HEADER: &str = "x-location";

/// What an action said back.
#[derive(Clone, Debug, Default, PartialEq)]
pub struct Outcome {
    pub ok: Option<String>,
    pub err: Option<String>,
}

impl Outcome {
    /// The URL a followed redirect landed on, read the way the page it names
    /// reads its own query string. Only a browser follows the redirect, so the
    /// Pi's build does not carry it.
    #[cfg(any(feature = "web", test))]
    pub fn landed(url: &str) -> Outcome {
        let query = url.split_once('?').map_or("", |(_, query)| query);
        let query = query.split('#').next().unwrap_or("");
        let flash: Flash = format::flash(Some(query));
        Outcome {
            ok: flash.ok,
            err: flash.err,
        }
    }

    /// The action never reached an answer: no route, no network, or a body the
    /// browser refused to send.
    pub fn failed(reason: impl Into<String>) -> Outcome {
        Outcome {
            ok: None,
            err: Some(reason.into()),
        }
    }

    /// Whether the Pi accepted it.
    pub fn good(&self) -> bool {
        self.err.is_none()
    }

    /// The same outcome as the banner a page load shows.
    pub fn flash(&self) -> Flash {
        Flash {
            ok: self.ok.clone(),
            err: self.err.clone(),
        }
    }
}

/// A form's fields, encoded the way the browser encodes a form post.
fn body(fields: &[(&str, String)]) -> String {
    let mut body = String::new();
    for (name, value) in fields {
        if !body.is_empty() {
            body.push('&');
        }
        body.push_str(&format::encode_component(name));
        body.push('=');
        body.push_str(&format::encode_component(value));
    }
    body
}

/// Post one form to an action route and follow its redirect.
#[cfg(feature = "web")]
pub async fn act(action: &str, fields: &[(&str, String)]) -> Outcome {
    use gloo_net::http::Request;

    let request = match Request::post(action)
        .header("content-type", "application/x-www-form-urlencoded")
        .header(FETCH_HEADER, "1")
        .body(body(fields))
    {
        Ok(request) => request,
        Err(err) => return Outcome::failed(err.to_string()),
    };
    match request.send().await {
        // The route answers 204 and names the page the 303 would have gone to,
        // carrying the reason it named it with.
        Ok(response) if response.ok() => match response.headers().get(LOCATION_HEADER) {
            Some(landed) => Outcome::landed(&landed),
            None => Outcome::landed(&response.url()),
        },
        Ok(response) => Outcome::failed(format!("the Pi answered {}", response.status())),
        Err(err) => Outcome::failed(err.to_string()),
    }
}

/// A measurement route's answer. These routes answer data, not a redirect: a
/// refused take is the normal case, so it comes back as a `Reply` to read, and
/// only a route that did not answer at all is an `Err`.
pub async fn reply(path: &str, fields: &[(&str, String)]) -> Result<Reply, String> {
    exchange(path, "application/x-www-form-urlencoded", body(fields)).await
}

/// The same, for the route that takes JSON: the phone's pairs.
pub async fn reply_json<T: serde::Serialize>(path: &str, sent: &T) -> Result<Reply, String> {
    #[cfg(feature = "web")]
    {
        let json = serde_json::to_string(sent).map_err(|err| err.to_string())?;
        exchange(path, "application/json", json).await
    }
    #[cfg(not(feature = "web"))]
    {
        let _ = (path, sent);
        Err("actions run in the browser".to_string())
    }
}

#[cfg(feature = "web")]
async fn exchange(path: &str, content_type: &str, sent: String) -> Result<Reply, String> {
    use gloo_net::http::Request;

    let response = Request::post(path)
        .header("content-type", content_type)
        .body(sent)
        .map_err(|err| err.to_string())?
        .send()
        .await
        .map_err(|err| err.to_string())?;
    if !response.ok() {
        return Err(format!("{path}: the Pi answered {}", response.status()));
    }
    let text = response.text().await.map_err(|err| err.to_string())?;
    serde_json::from_str(&text).map_err(|err| format!("{path}: {err}"))
}

#[cfg(not(feature = "web"))]
async fn exchange(_path: &str, _content_type: &str, _sent: String) -> Result<Reply, String> {
    Err("actions run in the browser".to_string())
}

/// The server build has no browser to post from: an event only happens after
/// hydration, so this arm is compiled for the Pi and never run there.
#[cfg(not(feature = "web"))]
pub async fn act(_action: &str, fields: &[(&str, String)]) -> Outcome {
    let _ = body(fields);
    Outcome::failed("actions run in the browser")
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn the_fields_are_encoded_as_a_form_body() {
        assert_eq!(
            body(&[
                ("seconds", "12".to_string()),
                ("next", "/".to_string()),
                ("path", "Rock & Roll/Old".to_string()),
            ]),
            "seconds=12&next=%2F&path=Rock%20%26%20Roll%2FOld"
        );
    }

    #[test]
    fn an_accepted_action_carries_its_message_and_a_refusal_its_reason() {
        let good = Outcome::landed("http://pi:8080/?ok=Queued%203%20tracks");
        assert!(good.good());
        assert_eq!(good.ok.as_deref(), Some("Queued 3 tracks"));
        assert_eq!(good.err, None);

        let refused = Outcome::landed("http://pi:8080/?err=mpd%3A%20not%20running");
        assert!(!refused.good());
        assert_eq!(refused.err.as_deref(), Some("mpd: not running"));
    }

    #[test]
    fn a_landing_without_a_query_is_an_acceptance_with_nothing_to_say() {
        let quiet = Outcome::landed("http://pi:8080/");
        assert!(quiet.good());
        assert_eq!(quiet.flash().ok, None);
        assert_eq!(quiet.flash().err, None);
    }

    #[test]
    fn a_fragment_is_not_part_of_the_query() {
        let landed = Outcome::landed("http://pi:8080/system?ok=Saved#top");
        assert_eq!(landed.ok.as_deref(), Some("Saved"));
    }
}
