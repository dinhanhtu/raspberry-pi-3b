// One hash function for every asset URL in the build.
//
// A file's URL names a hash of its bytes, so a browser, a proxy or a service
// worker cannot answer with the copy it kept from an earlier deploy. The same
// function runs in `build.rs` over the embedded client bundle, which is why it
// lives in a file with no dependencies of its own.

/// Eight hex digits of FNV-1a over the bytes: enough to notice an edit, cheap
/// enough to run on every render.
pub fn version_bytes(bytes: &[u8]) -> String {
    let mut hash: u64 = 0xcbf2_9ce4_8422_2325;
    for byte in bytes {
        hash ^= u64::from(*byte);
        hash = hash.wrapping_mul(0x0100_0000_01b3);
    }
    let hex = format!("{hash:016x}");
    hex[8..].to_string()
}

/// The same hash over text, for a page that names a stylesheet or a script.
pub fn version(body: &str) -> String {
    version_bytes(body.as_bytes())
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn the_version_is_short_and_hex() {
        let version = version("const RATE = 4000;");
        assert_eq!(version.len(), 8);
        assert!(version.chars().all(|c| c.is_ascii_hexdigit()));
    }

    #[test]
    fn one_edited_byte_is_a_new_url() {
        assert_ne!(
            version_bytes(b"\0asm\x01\0\0\0"),
            version_bytes(b"\0asm\x01\0\0\x01")
        );
        assert_eq!(version_bytes(b"same"), version("same"));
    }
}
