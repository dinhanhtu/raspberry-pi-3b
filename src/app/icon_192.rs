// GET /icon-192.png — the home-screen icon, served from the binary.

use topcoat::Result;
use topcoat::context::Cx;
use topcoat::router::{response::Response, route, segment};

use super::respond;

segment!(rename: "icon-192.png");

#[route(GET)]
async fn icon(cx: &Cx) -> Result<Response> {
    let _ = cx;
    Ok(respond::asset(
        "image/png",
        include_bytes!("../../assets/icon-192.png"),
    ))
}
