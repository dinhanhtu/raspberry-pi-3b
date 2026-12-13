// The Basic-auth gate for the public hostname.
//
// The dashboard is a root control surface with no other authentication, so a
// tunnel that publishes it must not publish it open. The gate wraps every
// request but only acts on the one Host it was configured for: a request on the
// LAN or over Tailscale carries its numeric Host and stays as open as before,
// while the tunnel's hostname needs credentials. Registering the gate is
// conditional (see `app::router`), so an unconfigured Pi is unchanged.

use topcoat::context::Cx;
use topcoat::router::{Body, Layer, LayerFuture, Next, Path, request};

use super::respond;

/// What the browser fetches to decide whether the page can be installed. It
/// does that without the HTTP credentials it already holds (the manifest fetch
/// omits them), so a gate in front of these makes installation fail with a
/// manifest parse error. None of them carries data: the pages, the fragments
/// and every action stay behind the password.
const UNGATED: [&str; 6] = [
    "/manifest.webmanifest",
    "/icon-192.png",
    "/icon-512.png",
    "/icon-maskable.png",
    "/style.css",
    "/live.js",
];

pub struct Gate {
    /// `user:password`, as `PI_DASH_AUTH` carries it.
    credentials: String,
    /// The tunnel hostname the password is required on.
    host: String,
}

impl Gate {
    pub fn new(credentials: String, host: String) -> Gate {
        Gate { credentials, host }
    }
}

impl Layer for Gate {
    fn path(&self) -> Option<&Path> {
        None
    }

    fn handle<'a>(&'a self, cx: &'a Cx, body: Body, next: Next<'a>) -> LayerFuture<'a> {
        Box::pin(async move {
            if guarded(cx, &self.host) && !ungated(cx) && !authorized(cx, &self.credentials) {
                return Ok(respond::unauthorized());
            }
            next.run(cx, body).await
        })
    }
}

/// Whether this request arrived on the published hostname.
fn guarded(cx: &Cx, host: &str) -> bool {
    request::headers(cx)
        .get("host")
        .and_then(|value| value.to_str().ok())
        .is_some_and(|seen| same_host(seen, host))
}

fn ungated(cx: &Cx) -> bool {
    is_ungated(request::uri(cx).path())
}

/// Exact match: a path that merely starts with one of these is still gated.
fn is_ungated(path: &str) -> bool {
    UNGATED.contains(&path)
}

/// `Host` may carry a port; the name itself is case-insensitive. (IPv6
/// literals would need bracket handling and are not a published hostname.)
fn same_host(seen: &str, want: &str) -> bool {
    let name = seen.split(':').next().unwrap_or(seen).trim();
    name.eq_ignore_ascii_case(want)
}

fn authorized(cx: &Cx, credentials: &str) -> bool {
    let Some(header) = request::headers(cx)
        .get("authorization")
        .and_then(|value| value.to_str().ok())
    else {
        return false;
    };
    let Some(given) = basic_credentials(header) else {
        return false;
    };
    constant_time_eq(given.as_bytes(), credentials.as_bytes())
}

/// `Basic base64(user:password)` → `user:password`.
fn basic_credentials(header: &str) -> Option<String> {
    let (scheme, encoded) = header.split_once(' ')?;
    if !scheme.eq_ignore_ascii_case("basic") {
        return None;
    }
    // UTF-8 rejects most non-credential decodes, so a garbled header stops here.
    String::from_utf8(base64_decode(encoded.trim())?).ok()
}

/// Base64, standard alphabet, padding optional — the only form a browser sends
/// in an `Authorization` header. Hand-rolled: the decoder is a dozen lines and
/// the crate would be the only reason to add a dependency.
fn base64_decode(text: &str) -> Option<Vec<u8>> {
    fn value(byte: u8) -> Option<u32> {
        Some(match byte {
            b'A'..=b'Z' => byte - b'A',
            b'a'..=b'z' => byte - b'a' + 26,
            b'0'..=b'9' => byte - b'0' + 52,
            b'+' => 62,
            b'/' => 63,
            _ => return None,
        } as u32)
    }

    let trimmed: Vec<u8> = text
        .bytes()
        .filter(|byte| !matches!(byte, b'\n' | b'\r' | b' '))
        .collect();
    let mut end = trimmed.len();
    while end > 0 && trimmed[end - 1] == b'=' && trimmed.len() - end < 2 {
        end -= 1;
    }
    let data = &trimmed[..end];
    if data.len() % 4 == 1 {
        return None;
    }

    let mut out = Vec::with_capacity(data.len() / 4 * 3 + 2);
    for chunk in data.chunks(4) {
        let mut acc = 0u32;
        for (index, byte) in chunk.iter().enumerate() {
            acc |= value(*byte)? << (18 - 6 * index);
        }
        let packed = acc.to_be_bytes();
        out.extend_from_slice(&packed[1..chunk.len()]);
    }
    Some(out)
}

/// Compare without an early exit, so a wrong password cannot be found one byte
/// at a time. The lengths differ openly; they are not the secret.
fn constant_time_eq(given: &[u8], want: &[u8]) -> bool {
    if given.len() != want.len() {
        return false;
    }
    let mut difference = 0u8;
    for (left, right) in given.iter().zip(want) {
        difference |= left ^ right;
    }
    difference == 0
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn base64_decodes_every_padding_length() {
        assert_eq!(
            base64_decode("dXNlcjpwYXNz").as_deref(),
            Some(&b"user:pass"[..])
        );
        assert_eq!(base64_decode("dWFi").as_deref(), Some(&b"uab"[..]));
        assert_eq!(base64_decode("dWE=").as_deref(), Some(&b"ua"[..]));
        assert_eq!(base64_decode("dQ==").as_deref(), Some(&b"u"[..]));
        // A browser never pads when it does not have to.
        assert_eq!(base64_decode("dQ").as_deref(), Some(&b"u"[..]));
    }

    #[test]
    fn base64_rejects_garbage() {
        assert_eq!(base64_decode("!!!!"), None);
        assert_eq!(base64_decode("d"), None);
        assert_eq!(base64_decode("dXNlcjpwYXNz="), Some(b"user:pass".to_vec()));
    }

    #[test]
    fn basic_header_parsing() {
        assert_eq!(
            basic_credentials("Basic dXNlcjpwYXNz").as_deref(),
            Some("user:pass")
        );
        assert_eq!(
            basic_credentials("basic dXNlcjpwYXNz").as_deref(),
            Some("user:pass")
        );
        assert_eq!(basic_credentials("Bearer dXNlcjpwYXNz"), None);
        assert_eq!(basic_credentials("Basic"), None);
        assert_eq!(basic_credentials("Basic ////"), None);
    }

    #[test]
    fn host_matching_ignores_case_and_port() {
        assert!(same_host("pi-dash.ninosh.us", "pi-dash.ninosh.us"));
        assert!(same_host("PI-DASH.ninosh.us:443", "pi-dash.ninosh.us"));
        assert!(!same_host("192.168.0.104:8080", "pi-dash.ninosh.us"));
        assert!(!same_host("100.89.17.83:8080", "pi-dash.ninosh.us"));
    }

    #[test]
    fn only_the_install_plumbing_is_ungated() {
        assert!(is_ungated("/manifest.webmanifest"));
        assert!(is_ungated("/style.css"));
        for path in [
            "/",
            "/system",
            "/library",
            "/frag/now",
            "/act/player/volume",
            "/style.css/../system",
        ] {
            assert!(!is_ungated(path), "{path} must stay gated");
        }
    }

    #[test]
    fn credential_compare_is_exact() {
        assert!(constant_time_eq(b"user:pass", b"user:pass"));
        assert!(!constant_time_eq(b"user:past", b"user:pass"));
        assert!(!constant_time_eq(b"user:pass", b"user:pas"));
    }
}
