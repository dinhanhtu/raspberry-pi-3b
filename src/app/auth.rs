// The Basic-auth gate for the public hostname, as a topcoat layer.
//
// The policy itself is `crate::auth`, shared with the Dioxus server: this file
// only reads the request and answers 401. Registering the gate is conditional
// (see `app::router`), so an unconfigured Pi is unchanged.

use topcoat::context::Cx;
use topcoat::router::{Body, Layer, LayerFuture, Next, Path, request};

use super::respond;
use crate::auth;

pub struct Gate {
    /// `user:password`, as `PI_DASH_AUTH` carries it.
    credentials: String,
    /// The tunnel hostname the password is required on.
    host: String,
}

impl Gate {
    pub fn new(credentials: String, host: String) -> Gate {
        Gate { credentials, host }
    }
}

impl Layer for Gate {
    fn path(&self) -> Option<&Path> {
        None
    }

    fn handle<'a>(&'a self, cx: &'a Cx, body: Body, next: Next<'a>) -> LayerFuture<'a> {
        Box::pin(async move {
            let advertised = |header: &str| header_value(cx, header);
            let allowed = auth::admits(
                advertised("host").as_deref(),
                request::uri(cx).path(),
                advertised("authorization").as_deref(),
                &self.credentials,
                &self.host,
            );
            if !allowed {
                return Ok(respond::unauthorized());
            }
            next.run(cx, body).await
        })
    }
}

fn header_value(cx: &Cx, name: &str) -> Option<String> {
    request::headers(cx)
        .get(name)
        .and_then(|value| value.to_str().ok())
        .map(str::to_string)
}
