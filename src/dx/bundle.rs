// The Dioxus client bundle, embedded in the Pi's binary.
//
// `build.rs` writes the table; this module is how a page names it and how a
// request finds it. The whole bundle sits under one stamp from its bytes, so
// the URLs a page emits cannot be answered with an earlier deploy's copy by a
// browser, a proxy or a service worker.
//
// Paths inside the bundle keep the shape wasm-bindgen wrote, because the glue
// imports its snippets relative to itself:
//
//   /dx/<stamp>/pi-dash.js            the module a page loads
//   /dx/<stamp>/pi-dash_bg.wasm       what that module instantiates
//   /dx/<stamp>/snippets/<ns>/<f>.js  modules the glue imports

use super::table::{FILES, STAMP};

/// The directory every embedded file answers under.
pub fn prefix() -> String {
    format!("/dx/{STAMP}/")
}

/// The URL of one embedded file, if the bundle has it.
pub fn url(name: &str) -> Option<String> {
    FILES
        .iter()
        .any(|(known, _)| *known == name)
        .then(|| format!("{}{name}", prefix()))
}

/// The name behind a request path: the `{*path}` capture of `/dx/<stamp>/<name>`
/// still carries the stamp, and only the stamp of this build is served.
pub fn name_of(request_path: &str) -> Option<&str> {
    request_path.strip_prefix(STAMP)?.strip_prefix('/')
}

/// A file's bytes and the type to answer with.
pub fn get(name: &str) -> Option<(&'static [u8], &'static str)> {
    FILES
        .iter()
        .find(|(known, _)| *known == name)
        .map(|(_, body)| (*body, content_type(name)))
}

/// The gzipped copy of a file, which `scripts/build-wasm.sh` leaves beside the
/// two big ones as `<name>.gz`.
pub fn get_gzip(name: &str) -> Option<&'static [u8]> {
    let zipped = format!("{name}.gz");
    FILES
        .iter()
        .find(|(known, _)| *known == zipped)
        .map(|(_, body)| *body)
}

/// What the browser is told each file is. A wasm module served as octet-stream
/// still instantiates through `fetch`, but the streaming path needs the type.
pub fn content_type(name: &str) -> &'static str {
    match name.rsplit('.').next() {
        Some("js") | Some("mjs") => "text/javascript; charset=utf-8",
        Some("wasm") => "application/wasm",
        Some("css") => "text/css; charset=utf-8",
        Some("json") => "application/json",
        Some("map") => "application/json",
        _ => "application/octet-stream",
    }
}

/// The `<script>` a page carries to start the client. The bundle is a module
/// that wants to know where its bytes are: naming them here keeps the loader
/// inside the same stamp as the module.
pub fn script() -> String {
    let js = url("pi-dash.js").expect(
        "the client bundle is not in this build: run scripts/build-wasm.sh, or build with `--features server`",
    );
    let wasm = url("pi-dash_bg.wasm").expect("the client bundle has no wasm module");
    format!(
        "<script type=\"module\">import init from \"{js}\";init(\"{wasm}\").catch(\
         (error) => document.body.setAttribute(\"data-client-error\", String(error)));</script>"
    )
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn every_embedded_file_is_reachable_under_the_stamp() {
        for (name, body) in FILES {
            let url = url(name).unwrap_or_else(|| panic!("{name} has no url"));
            assert!(url.starts_with(&prefix()), "{url} is outside the stamp");
            let (served, _) = get(name).expect("served");
            assert_eq!(served.len(), body.len());
        }
    }

    #[test]
    fn the_big_files_have_a_smaller_gzip_copy() {
        if FILES.is_empty() {
            return;
        }
        for name in ["pi-dash_bg.wasm", "pi-dash.js"] {
            let zipped = get_gzip(name).unwrap_or_else(|| panic!("{name} has no .gz"));
            let (raw, _) = get(name).expect("raw");
            assert!(zipped.len() < raw.len());
            assert_eq!(zipped[..2], [0x1f, 0x8b], "{name}.gz is not gzip");
        }
        assert!(get_gzip("snippets/none.js").is_none());
    }

    #[test]
    fn a_path_outside_the_table_is_not_served() {
        assert!(get("../../etc/passwd").is_none());
        assert!(get("pi-dash.js.bak").is_none());
        assert!(url("nothing-here").is_none());
    }

    #[test]
    fn the_browser_is_told_what_each_file_is() {
        assert_eq!(content_type("pi-dash.js"), "text/javascript; charset=utf-8");
        assert_eq!(content_type("pi-dash_bg.wasm"), "application/wasm");
        assert_eq!(
            content_type("snippets/x/inline0.js"),
            "text/javascript; charset=utf-8"
        );
        assert_eq!(content_type("mystery"), "application/octet-stream");
    }

    #[test]
    fn only_this_builds_stamp_names_a_file() {
        assert_eq!(name_of(&format!("{STAMP}/pi-dash.js")), Some("pi-dash.js"));
        assert_eq!(
            name_of(&format!("{STAMP}/snippets/x/j.js")),
            Some("snippets/x/j.js")
        );
        assert_eq!(name_of("an-older-stamp/pi-dash.js"), None);
        assert_eq!(name_of("pi-dash.js"), None);
    }

    #[test]
    fn the_stamp_is_in_every_url() {
        if FILES.is_empty() {
            return;
        }
        let script = script();
        assert!(
            script.contains(&format!("/dx/{STAMP}/pi-dash.js")),
            "{script}"
        );
        assert!(
            script.contains(&format!("/dx/{STAMP}/pi-dash_bg.wasm")),
            "{script}"
        );
    }
}
