// GET /manifest.webmanifest — what "Add to home screen" installs: a standalone
// window with no browser chrome, over the same layout the tab bar was built for.

use topcoat::Result;
use topcoat::context::Cx;
use topcoat::router::{response::Response, route, segment};

use super::respond;

segment!(rename: "manifest.webmanifest");

/// Inline so the icons, the theme colour and the display mode live in one
/// place; `layout::shell` carries the matching `<meta name="theme-color">`.
pub const MANIFEST: &str = r##"{
  "name": "pi-dash",
  "short_name": "pi-dash",
  "description": "Raspberry Pi 3B dashboard: player, library, browse, Bluetooth, WiFi, system",
  "start_url": "/",
  "scope": "/",
  "display": "standalone",
  "background_color": "#0b0e13",
  "theme_color": "#0b0e13",
  "icons": [
    { "src": "/icon-192.png", "sizes": "192x192", "type": "image/png", "purpose": "any" },
    { "src": "/icon-512.png", "sizes": "512x512", "type": "image/png", "purpose": "any" },
    { "src": "/icon-maskable.png", "sizes": "512x512", "type": "image/png", "purpose": "maskable" }
  ]
}
"##;

#[route(GET)]
async fn manifest(cx: &Cx) -> Result<Response> {
    let _ = cx;
    Ok(respond::text("application/manifest+json", MANIFEST))
}

#[cfg(test)]
mod tests {
    use super::*;

    /// Chrome installs a page only when the manifest names a start_url, a
    /// scope, a standalone display mode and both a 192 and a 512 icon: the
    /// fields a malformed manifest loses without saying so.
    #[test]
    fn manifest_is_installable() {
        for key in [
            "\"short_name\"",
            "\"start_url\": \"/\"",
            "\"scope\": \"/\"",
            "\"display\": \"standalone\"",
        ] {
            assert!(MANIFEST.contains(key), "manifest lost {key}");
        }
        for icon in ["/icon-192.png", "/icon-512.png"] {
            assert!(MANIFEST.contains(icon), "manifest lost {icon}");
        }
        assert!(MANIFEST.contains("\"purpose\": \"maskable\""));
    }
}
