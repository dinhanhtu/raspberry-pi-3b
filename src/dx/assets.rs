// The bytes the pages name, and the document the server renders around them.
//
// A URL carries a hash of the file's bytes (`?v=`), so a browser, a proxy or a
// service worker cannot answer with a copy from an earlier deploy. The client
// bundle keeps its own rule: it is named by the stamp over the whole bundle
// (`src/dx/bundle.rs`), because the module and its wasm must be the same deploy.

use crate::hash;

/// The stylesheet, embedded so the layout can name it with its hash. The client
/// re-renders the same `<link>`, so it carries the bytes too: a hashed URL the
/// two targets disagree about would fetch the sheet twice.
pub const STYLE: &str = include_str!("../../assets/style.css");

/// A file's URL: its path with a hash of its bytes in the query.
pub fn url(path: &str, body: &str) -> String {
    format!("{path}?v={}", hash::version(body))
}

pub fn style_url() -> String {
    url("/style.css", STYLE)
}

// The icons and the installable manifest are only ever served, never linked
// from a component, so they stay out of the wasm build.
#[cfg(feature = "server")]
pub use served::*;

#[cfg(feature = "server")]
mod served {
    use crate::manifest::MANIFEST;

    pub const ICON_192: &[u8] = include_bytes!("../../assets/icon-192.png");
    pub const ICON_512: &[u8] = include_bytes!("../../assets/icon-512.png");
    pub const ICON_MASKABLE: &[u8] = include_bytes!("../../assets/icon-maskable.png");

    pub fn manifest() -> &'static str {
        MANIFEST
    }

    /// Write the document the server embeds where dioxus reads it, and answer
    /// with that directory. A temporary one is writable for whatever user the
    /// service runs as and keeps the deploy to a single file.
    pub fn install_index() -> std::path::PathBuf {
        let dir = std::env::temp_dir().join("pi-dash-public");
        std::fs::create_dir_all(&dir).unwrap_or_else(|err| panic!("{}: {err}", dir.display()));
        let index = dir.join("index.html");
        std::fs::write(&index, index_html())
            .unwrap_or_else(|err| panic!("{}: {err}", index.display()));
        dir
    }

    /// The document the server wraps the rendered tree in.
    ///
    /// dioxus splits this into head, post-main and after-body, which is where
    /// the hydrate call goes: the bundle is a module that must be told where its
    /// bytes are, and naming them under the same stamp as the module keeps a
    /// cached script from meeting a newer wasm.
    pub fn index_html() -> String {
        format!(
            r#"<!DOCTYPE html>
<html lang="en">
<head>
<meta charset="utf-8" />
<title>pi-dash</title>
<script>{theme}</script>
<script>{fold}</script>
</head>
<body>
<div id="main"></div>
{script}
</body>
</html>"#,
            script = crate::dx::bundle::script(),
            theme = THEME_SYNC,
            fold = crate::dx::fold::FOLD
        )
    }

    /// Follow the em-pi app's theme choice. Inside its frame this page shares
    /// the app's origin, so the key it stores (`auto`, `light` or `dark`) is
    /// readable here; opened on the Pi's own address the key is absent and the
    /// system theme stands. It runs in the head so the first paint is right.
    const THEME_SYNC: &str = r#"(function(){var k="em-pi-theme",r=document.documentElement;function s(){try{var v=localStorage.getItem(k);if(v==="light"||v==="dark")r.dataset.theme=v;else delete r.dataset.theme}catch(e){}}s();addEventListener("storage",function(e){if(e.key===k)s()})})();"#;
}

#[cfg(all(test, feature = "server"))]
mod tests {
    use super::served::*;
    use super::style_url;

    #[test]
    fn the_document_names_the_bundle_and_a_hashed_stylesheet() {
        let html = index_html();
        assert!(html.starts_with("<!DOCTYPE html>"));
        assert!(
            html.contains("id=\"main\""),
            "dioxus needs its root element"
        );
        assert!(html.contains("type=\"module\""), "the client must start");
        assert!(!style_url().is_empty());
    }

    #[test]
    fn the_manifest_is_the_installable_one() {
        assert!(manifest().contains("\"display\": \"standalone\""));
    }
}
