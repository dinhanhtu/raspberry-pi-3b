// GET /style.css — the stylesheet, served from the binary.

use topcoat::Result;
use topcoat::context::Cx;
use topcoat::router::{response::Response, route, segment};

use super::respond;

segment!(rename: "style.css");

/// The bytes this route serves: the layout names them in the link URL.
pub const BODY: &str = include_str!("../../assets/style.css");

#[route(GET)]
async fn style(cx: &Cx) -> Result<Response> {
    Ok(respond::embedded(cx, "text/css; charset=utf-8", BODY))
}

#[cfg(test)]
mod tests {
    #[test]
    fn stylesheet_is_embedded() {
        let css = include_str!("../../assets/style.css");
        assert!(css.contains("--surface"));
        assert!(css.contains("@media (min-width: 860px)"));
    }
}
