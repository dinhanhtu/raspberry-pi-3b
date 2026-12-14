// Bytes that are not a page: the cover of the track that is playing.
//
// Two front-ends serve it and both need the same two things - the magic-byte
// sniff, since embedded art carries no name, and the drawn placeholder for a
// track with none - so they live here rather than in either one.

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

/// What the player shows for a track with no cover: the stylesheet's own two
/// greys and its accent, so it reads as part of the page, not as a missing image.
pub const PLACEHOLDER: &str = concat!(
    r##"<svg xmlns="http://www.w3.org/2000/svg" viewBox="0 0 96 96" width="96" height="96">"##,
    r##"<rect width="96" height="96" rx="14" fill="#1b222b"/>"##,
    r##"<path d="M38 62V34l26-6v28" fill="none" stroke="#3d84f7" stroke-width="4" stroke-linecap="round"/>"##,
    r##"<circle cx="32" cy="64" r="7" fill="#3d84f7"/><circle cx="58" cy="58" r="7" fill="#3d84f7"/>"##,
    r##"</svg>"##
);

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
