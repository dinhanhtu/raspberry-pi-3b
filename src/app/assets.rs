// The URLs the pages fetch their own script and stylesheet from.
//
// A page that names a bare path can be handed bytes the browser, a proxy or a
// service worker kept from an earlier deploy: the panel kept running old code
// after a release until the reader cleared the cache by hand. Naming the
// contents in the URL makes that impossible - the stale copy answers to a name
// the new build never asks for.

/// The path a page should fetch an embedded file from: the file's own path with
/// a hash of its bytes in the query.
pub fn url(path: &str, body: &str) -> String {
    format!("{path}?v={}", version(body))
}

/// Eight hex digits of FNV-1a over the bytes: enough to notice an edit, cheap
/// enough to run on every render.
pub fn version(body: &str) -> String {
    let mut hash: u64 = 0xcbf2_9ce4_8422_2325;
    for byte in body.as_bytes() {
        hash ^= u64::from(*byte);
        hash = hash.wrapping_mul(0x0100_0000_01b3);
    }
    let hex = format!("{hash:016x}");
    hex[8..].to_string()
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn an_edited_file_is_fetched_from_a_new_url() {
        assert_ne!(url("/live.js", "one"), url("/live.js", "two"));
        assert_eq!(url("/live.js", "one"), url("/live.js", "one"));
        assert_eq!(
            url("/live.js", "one"),
            format!("/live.js?v={}", version("one"))
        );
    }

    #[test]
    fn the_version_is_short_and_hex() {
        let version = version("const RATE = 4000;");
        assert_eq!(version.len(), 8);
        assert!(version.chars().all(|c| c.is_ascii_hexdigit()));
    }
}
