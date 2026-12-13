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

pub use crate::hash::version;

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

}
