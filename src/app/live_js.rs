// GET /live.js — the panel poller, served raw so nothing escapes it.

use topcoat::Result;
use topcoat::context::Cx;
use topcoat::router::{response::Response, route, segment};

use super::respond;

segment!(rename: "live.js");

#[route(GET)]
async fn live(cx: &Cx) -> Result<Response> {
    let _ = cx;
    Ok(respond::text(
        "text/javascript; charset=utf-8",
        include_str!("../../assets/live.js"),
    ))
}
