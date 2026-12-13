// The shell: sidebar rail from 860px, bottom tab bar below it. Every page is
// wrapped by this layout, so the nav exists once.

use topcoat::Result;
use topcoat::context::Cx;
use topcoat::router::{Slot, layout};
use topcoat::view::{View, view};

const NAV: [(&str, &str, &str); 6] = [
    ("/", "Player", "▶"),
    ("/library", "Library", "♫"),
    ("/browse", "Browse", "📁"),
    ("/bluetooth", "Bluetooth", "🔗"),
    ("/wifi", "WiFi", "📶"),
    ("/system", "System", "⚙"),
];

fn is_current(path: &str, href: &str) -> bool {
    if href == "/" {
        path == "/"
    } else {
        path == href || path.starts_with(&format!("{href}/"))
    }
}

#[layout("/")]
pub async fn shell(cx: &Cx, slot: Slot<'_>) -> Result<impl View> {
    let path = topcoat::router::request::uri(cx).path().to_string();
    Ok(view! {
        <!DOCTYPE html>
        <html lang="en">
            <head>
                <meta charset="utf-8" />
                <meta name="viewport" content="width=device-width, initial-scale=1, viewport-fit=cover" />
                <meta name="theme-color" content="#0b0e13" />
                <meta name="color-scheme" content="dark light" />
                <title>"pi-dash"</title>
                <link rel="stylesheet" href="/style.css" />
                <link rel="icon" href="/art?placeholder=1" />
            </head>
            <body>
                <div class="shell">
                    <aside class="sidebar">
                        <div class="brand">"pi-dash"<small>"raspberry pi 3b"</small></div>
                        for (href, label, icon) in NAV {
                            <a href=(href) aria-current=(if is_current(&path, href) { "page" } else { "false" })>
                                <span class="icon">(icon)</span>
                                <span>(label)</span>
                            </a>
                        }
                    </aside>
                    <main>
                        (slot)
                    </main>
                    <nav class="tabbar" aria-label="Sections">
                        for (href, label, icon) in NAV {
                            <a href=(href) aria-current=(if is_current(&path, href) { "page" } else { "false" })>
                                <span class="icon">(icon)</span>
                                <span>(label)</span>
                            </a>
                        }
                    </nav>
                </div>
                <script src="/live.js" defer="defer"></script>
            </body>
        </html>
    })
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn nav_highlight_matches_section_paths() {
        assert!(is_current("/", "/"));
        assert!(!is_current("/library", "/"));
        assert!(is_current("/library", "/library"));
        assert!(is_current("/browse/Rock", "/browse"));
        assert!(!is_current("/browsex", "/browse"));
    }
}
