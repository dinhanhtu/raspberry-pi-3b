// GET /manifest.webmanifest — what "Add to home screen" installs: a standalone
// window with no browser chrome, over the same layout the tab bar was built for.

use topcoat::Result;
use topcoat::context::Cx;
use topcoat::router::{response::Response, route, segment};

use super::respond;

segment!(rename: "manifest.webmanifest");

pub use crate::manifest::MANIFEST;

#[route(GET)]
async fn manifest(cx: &Cx) -> Result<Response> {
    let _ = cx;
    Ok(respond::text("application/manifest+json", MANIFEST))
}
