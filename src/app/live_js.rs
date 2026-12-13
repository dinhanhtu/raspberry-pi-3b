// GET /live.js — the panel poller, served raw so nothing escapes it.

use topcoat::Result;
use topcoat::context::Cx;
use topcoat::router::{response::Response, route, segment};

use super::respond;

segment!(rename: "live.js");

/// The bytes this route serves: the layout names them in the script URL.
pub const BODY: &str = include_str!("../../assets/live.js");

#[route(GET)]
async fn live(cx: &Cx) -> Result<Response> {
    Ok(respond::embedded(
        cx,
        "text/javascript; charset=utf-8",
        BODY,
    ))
}
