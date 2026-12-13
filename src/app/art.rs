// GET /art — the current track's embedded cover, or a drawn placeholder.
//
// Bytes, not a view: album art inside the page HTML would be base64 in every
// poll reply and would defeat the browser cache.

use topcoat::Result;
use topcoat::context::Cx;
use topcoat::router::{response::Response, route};

use super::respond;

const PLACEHOLDER: &str = concat!(
    r##"<svg xmlns="http://www.w3.org/2000/svg" viewBox="0 0 96 96" width="96" height="96">"##,
    r##"<rect width="96" height="96" rx="14" fill="#1b222b"/>"##,
    r##"<path d="M38 62V34l26-6v28" fill="none" stroke="#3d84f7" stroke-width="4" stroke-linecap="round"/>"##,
    r##"<circle cx="32" cy="64" r="7" fill="#3d84f7"/><circle cx="58" cy="58" r="7" fill="#3d84f7"/>"##,
    r##"</svg>"##
);

/// Embedded art carries no extension; the first bytes name the type.
pub fn sniff(data: &[u8]) -> &'static str {
    if data.starts_with(&[0xFF, 0xD8, 0xFF]) {
        "image/jpeg"
    } else if data.starts_with(&[0x89, b'P', b'N', b'G']) {
        "image/png"
    } else if data.starts_with(b"RIFF") && data.get(8..12) == Some(b"WEBP") {
        "image/webp"
    } else if data.starts_with(b"GIF8") {
        "image/gif"
    } else {
        "application/octet-stream"
    }
}

pub fn placeholder() -> Response {
    respond::bytes("image/svg+xml", PLACEHOLDER.as_bytes().to_vec())
}

#[route(GET)]
async fn art(cx: &Cx) -> Result<Response> {
    if topcoat::router::request::uri(cx)
        .query()
        .is_some_and(|query| query.contains("placeholder"))
    {
        return Ok(placeholder());
    }
    let cfg = super::cfg(cx);
    let file = tokio::task::spawn_blocking(move || {
        crate::mpd::client::player(&cfg).map(|player| player.track.file)
    })
    .await
    .ok()
    .and_then(|result| result.ok())
    .unwrap_or_default();
    if file.is_empty() {
        return Ok(placeholder());
    }
    let mpd = super::cfg(cx);
    let art = tokio::task::spawn_blocking(move || crate::mpd::actions::albumart(&mpd, &file))
        .await
        .ok()
        .and_then(|result| result.ok())
        .flatten();
    Ok(match art {
        Some(data) if !data.is_empty() => {
            let content_type = sniff(&data);
            respond::bytes(content_type, data)
        }
        _ => placeholder(),
    })
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn sniffing_reads_magic_bytes() {
        assert_eq!(sniff(&[0xFF, 0xD8, 0xFF, 0xE0]), "image/jpeg");
        assert_eq!(sniff(&[0x89, b'P', b'N', b'G', 0x0D]), "image/png");
        assert_eq!(sniff(b"RIFF\0\0\0\0WEBPVP8 "), "image/webp");
        assert_eq!(sniff(b"GIF89a"), "image/gif");
        assert_eq!(sniff(b"xyz"), "application/octet-stream");
        assert_eq!(sniff(b""), "application/octet-stream");
    }
}
