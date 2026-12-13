// GET /icon-maskable.png — the icon Android crops to its own shape. The glyph
// sits inside the 80% safe zone, so a circle or squircle mask keeps it whole.

use topcoat::Result;
use topcoat::context::Cx;
use topcoat::router::{response::Response, route, segment};

use super::respond;

segment!(rename: "icon-maskable.png");

#[route(GET)]
async fn icon(cx: &Cx) -> Result<Response> {
    let _ = cx;
    Ok(respond::asset(
        "image/png",
        include_bytes!("../../assets/icon-maskable.png"),
    ))
}
