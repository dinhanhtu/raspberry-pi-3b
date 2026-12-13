// GET /icon-512.png — the large home-screen icon, served from the binary.

use topcoat::Result;
use topcoat::context::Cx;
use topcoat::router::{response::Response, route, segment};

use super::respond;

segment!(rename: "icon-512.png");

#[route(GET)]
async fn icon(cx: &Cx) -> Result<Response> {
    let _ = cx;
    Ok(respond::asset(
        "image/png",
        include_bytes!("../../assets/icon-512.png"),
    ))
}

#[cfg(test)]
mod tests {
    /// An icon that is not a 512×512 PNG is the quiet way an install prompt
    /// disappears, so the header is checked instead of assumed.
    #[test]
    fn icon_is_a_512_png() {
        let bytes: &[u8] = include_bytes!("../../assets/icon-512.png");
        assert_eq!(&bytes[..8], b"\x89PNG\r\n\x1a\n");
        let width = u32::from_be_bytes([bytes[16], bytes[17], bytes[18], bytes[19]]);
        let height = u32::from_be_bytes([bytes[20], bytes[21], bytes[22], bytes[23]]);
        assert_eq!((width, height), (512, 512));
    }
}
