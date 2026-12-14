// The glyphs the shell and the transport draw.
//
// Emoji and text symbols (`▶`, `📁`, `⏹`) come out of whatever font the phone has,
// so the same row showed colour pictures next to plain glyphs. These are drawn
// once, in the current text colour, on a 24px grid.

use dioxus::prelude::*;

/// An icon by name: the inner markup of its `<svg>`, and whether it is a
/// filled shape (transport) or an outline (navigation).
fn shape(name: &str) -> Option<(&'static str, bool)> {
    Some(match name {
        "play" => (
            r#"<path d="M8 5.5v13a1 1 0 0 0 1.5.86l10.5-6.5a1 1 0 0 0 0-1.72L9.5 4.64A1 1 0 0 0 8 5.5z"/>"#,
            true,
        ),
        "pause" => (
            r#"<rect x="6" y="5" width="4" height="14" rx="1"/><rect x="14" y="5" width="4" height="14" rx="1"/>"#,
            true,
        ),
        "stop" => (r#"<rect x="6" y="6" width="12" height="12" rx="2"/>"#, true),
        "previous" => (
            r#"<rect x="5" y="5" width="2.5" height="14" rx="1"/><path d="M19 6.2v11.6a.8.8 0 0 1-1.25.66l-8.4-5.8a.8.8 0 0 1 0-1.32l8.4-5.8A.8.8 0 0 1 19 6.2z"/>"#,
            true,
        ),
        "next" => (
            r#"<rect x="16.5" y="5" width="2.5" height="14" rx="1"/><path d="M5 6.2v11.6a.8.8 0 0 0 1.25.66l8.4-5.8a.8.8 0 0 0 0-1.32l-8.4-5.8A.8.8 0 0 0 5 6.2z"/>"#,
            true,
        ),
        "player" => (
            r#"<path d="M8 5.5v13a1 1 0 0 0 1.5.86l10.5-6.5a1 1 0 0 0 0-1.72L9.5 4.64A1 1 0 0 0 8 5.5z"/>"#,
            false,
        ),
        "library" => (
            r#"<path d="M9 18V5l12-2v13"/><circle cx="6" cy="18" r="3"/><circle cx="18" cy="16" r="3"/>"#,
            false,
        ),
        "browse" => (
            r#"<path d="M3 7a2 2 0 0 1 2-2h4l2 2h8a2 2 0 0 1 2 2v8a2 2 0 0 1-2 2H5a2 2 0 0 1-2-2z"/>"#,
            false,
        ),
        "bluetooth" => (r#"<path d="m7 7 10 10-5 5V2l5 5L7 17"/>"#, false),
        "wifi" => (
            r#"<path d="M5 12.55a11 11 0 0 1 14 0"/><path d="M1.42 9a16 16 0 0 1 21.16 0"/><path d="M8.53 16.11a6 6 0 0 1 6.95 0"/><path d="M12 20h.01"/>"#,
            false,
        ),
        "system" => (
            r#"<rect x="5" y="5" width="14" height="14" rx="2"/><rect x="9" y="9" width="6" height="6" rx="1"/><path d="M9 1v4M15 1v4M9 19v4M15 19v4M1 9h4M1 15h4M19 9h4M19 15h4"/>"#,
            false,
        ),
        _ => return None,
    })
}

/// One icon, sized by its container and coloured by the text around it. It
/// is decoration: the button or link that holds it carries the name.
#[component]
pub fn Icon(name: String) -> Element {
    let Some((inner, solid)) = shape(&name) else {
        return rsx! {};
    };
    rsx! {
        svg {
            class: if solid { "solid" } else { "" },
            view_box: "0 0 24 24",
            "aria-hidden": "true",
            dangerous_inner_html: "{inner}",
        }
    }
}
