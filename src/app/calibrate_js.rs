// GET /calibrate.js — the measurement run, served raw so nothing escapes it.

use topcoat::Result;
use topcoat::context::Cx;
use topcoat::router::{response::Response, route, segment};

use super::respond;

segment!(rename: "calibrate.js");

#[route(GET)]
async fn calibrate(cx: &Cx) -> Result<Response> {
    let _ = cx;
    Ok(respond::text(
        "text/javascript; charset=utf-8",
        include_str!("../../assets/calibrate.js"),
    ))
}

#[cfg(test)]
mod tests {
    #[test]
    fn the_script_posts_to_the_routes_the_page_has() {
        let script = include_str!("../../assets/calibrate.js");
        for route in [
            "/act/calibrate/begin",
            "/act/calibrate/solo",
            "/act/calibrate/play",
            "/act/calibrate/measure",
            "/act/calibrate/apply",
        ] {
            assert!(script.contains(route), "{route}");
        }
        // The rate is the one the correlator resamples to, not a guess.
        assert!(script.contains("const RATE = 4000;"));
    }
}
