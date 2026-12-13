// Shared view pieces. Pages and fragments are assembled from these so a card
// looks the same on every page and there is one place to change a tone.

// The display formatting is framework-free and both front-ends use it, so it
// lives at the crate root and is re-exported here for the existing callers.
pub(crate) use crate::format;

use topcoat::Result;
use topcoat::context::Cx;
use topcoat::view::{Child, View, class, component, view};

#[component]
pub async fn card(cx: &Cx, title: &str, #[default] child: Child<'_>) -> Result<impl View> {
    let _ = cx;
    Ok(view! {
        <section class="card">
            <h2>(title)</h2>
            (child)
        </section>
    })
}

#[component]
pub async fn badge(cx: &Cx, label: &str, #[default("")] tone: &str) -> Result<impl View> {
    let _ = cx;
    Ok(view! {
        <span class=(class!("badge", tone))>(label)</span>
    })
}

/// Success/error line after a redirect. Renders nothing when both are absent.
#[component]
pub async fn banner(
    cx: &Cx,
    #[default] ok: Option<&str>,
    #[default] err: Option<&str>,
) -> Result<impl View> {
    let _ = cx;
    let ok = ok.unwrap_or_default();
    let err = err.unwrap_or_default();
    Ok(view! {
        if !ok.is_empty() {
            <p class="banner ok">(ok)</p>
        }
        if !err.is_empty() {
            <p class="banner err">(err)</p>
        }
    })
}

#[component]
pub async fn meter(cx: &Cx, percent: f64, #[default("")] tone: &str) -> Result<impl View> {
    let _ = cx;
    let width = percent.clamp(0.0, 100.0);
    Ok(view! {
        <div class=(class!("bar", tone))>
            <i style=(format!("width:{width:.1}%"))></i>
        </div>
    })
}

#[component]
pub async fn stat(cx: &Cx, key: &str, value: &str, #[default("")] hint: &str) -> Result<impl View> {
    let _ = cx;
    Ok(view! {
        <div class="stat">
            <div class="k">(key)</div>
            <div class="v">(value)</div>
            if !hint.is_empty() {
                <div class="h">(hint)</div>
            }
        </div>
    })
}

#[component]
pub async fn empty(cx: &Cx, text: &str) -> Result<impl View> {
    let _ = cx;
    Ok(view! { <p class="empty">(text)</p> })
}

/// Service state as a badge: green only for a running unit.
#[component]
pub async fn service(cx: &Cx, name: &str, state: &str) -> Result<impl View> {
    let _ = cx;
    let tone = if state == "active" { "good" } else { "bad" };
    Ok(view! {
        <span class="row">
            <span class="muted small">(name)</span>
            badge(label: state, tone: tone)
        </span>
    })
}
