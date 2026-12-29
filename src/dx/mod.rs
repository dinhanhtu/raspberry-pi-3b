// The Dioxus front-end. Both halves live here: the components the wasm build
// hydrates and the `#[server]` functions the Pi answers with. The host layer
// under `crate::host` is the Pi's, untouched by the front-end that reads it.
//
// Build:
//   client  ./scripts/build-wasm.sh
//   server  cargo build            (the `server` feature is the default)
//
// The binary serves the embedded bundle itself, so nothing else is deployed and
// no `dx` step exists.

use dioxus::prelude::*;

// Shared by both targets: the pages, the reads they call, and the two reducers
// that keep a polled control from fighting the reader.
pub mod api;
pub mod assets;
pub mod debounce;
pub mod draft;
pub mod flash;
pub mod fold;
pub mod held;
pub mod icons;
pub mod nudge;
pub mod panel;
pub mod poll;
pub mod post;
pub mod read;
pub mod recorder;
pub mod routes;
pub mod shell;
pub mod theme;
pub mod timer;

// The Pi's own half.
#[cfg(feature = "server")]
pub mod act;
#[cfg(feature = "server")]
pub mod bundle;
#[cfg(feature = "server")]
mod entry;
#[cfg(feature = "server")]
pub mod media;
#[cfg(feature = "server")]
mod meter_ws;
#[cfg(feature = "server")]
mod native;
#[cfg(feature = "server")]
mod native_home;
/// The parity gate: the router asked what a browser asks, in process.
#[cfg(all(test, feature = "server"))]
mod parity;
#[cfg(feature = "server")]
mod plumbing;
#[cfg(feature = "server")]
mod upload;
#[cfg(feature = "server")]
pub mod table {
    include!(concat!(env!("OUT_DIR"), "/dx_bundle.rs"));
}

/// The root component: the router under the shell. The same tree renders on the
/// server and hydrates in the browser, which is what keeps a page's markup and
/// its handlers in one place.
#[component]
pub fn App() -> Element {
    // A page reached through another app's proxy (em-pi serves this one under
    // `/pi`) has that prefix in its address, and the router must strip it to
    // find the route; the proxy says so in `window.__pi_dash_base`.
    #[cfg(feature = "web")]
    use_hook(|| {
        if let Some(prefix) = served_under() {
            dioxus::history::provide_history_context(std::rc::Rc::new(
                dioxus::web::WebHistory::new(Some(prefix), true),
            ));
        }
    });
    rsx! {
        Router::<routes::Route> {}
    }
}

/// The path prefix a proxy put in front of this app, if any.
#[cfg(feature = "web")]
fn served_under() -> Option<String> {
    js_sys::Reflect::get(&js_sys::global(), &"__pi_dash_base".into())
        .ok()?
        .as_string()
        .filter(|prefix| prefix.starts_with('/') && prefix.len() > 1)
}

/// Entry point for both targets; `launch` hydrates in the wasm build.
#[cfg(feature = "web")]
pub fn main() {
    dioxus::launch(App);
}

/// The server keeps this name so `main.rs` has one call for both targets.
#[cfg(all(feature = "server", not(feature = "web")))]
pub fn main() {
    entry::serve();
}
