// The Dioxus front-end (feature 003). Both halves live here: the components the
// wasm build hydrates and the `#[server]` functions the Pi answers with. The
// host layer under `crate::host` is shared with the topcoat front-end, unchanged.
//
// Build:
//   client  cargo build --target wasm32-unknown-unknown --no-default-features --features web
//   server  cargo build --no-default-features --features server
//
// The binary serves the embedded bundle itself, so no `dx` step exists: see
// `assets` in this module for the hashed URLs.

use dioxus::prelude::*;

// The client bundle, as `build.rs` embedded it. Absent in a host-only build,
// which is why every reader of it goes through `bundle`.
#[cfg(feature = "server")]
pub mod table {
    include!(concat!(env!("OUT_DIR"), "/dx_bundle.rs"));
}
// Mounted by BE-003's routes; until then only its own tests read it, and a
// binary crate counts an unread `pub` as dead.
#[cfg(feature = "server")]
#[allow(dead_code)]
pub mod bundle;

/// Skeleton for the port's first compile: prove both targets link a component
/// and one server function before any panel moves.
#[server]
async fn version() -> Result<String, ServerFnError> {
    Ok(format!("pi-dash {}", env!("CARGO_PKG_VERSION")))
}

/// The root component. Panels mount here in the phases that follow.
#[component]
pub fn App() -> Element {
    let mut seen = use_signal(String::new);
    rsx! {
        main { class: "app",
            h1 { "pi-dash" }
            button {
                r#type: "button",
                onclick: move |_| async move {
                    if let Ok(reply) = version().await {
                        seen.set(reply);
                    }
                },
                "ping"
            }
            p { id: "dx-seen", "{seen}" }
        }
    }
}

/// Entry point for both targets; `launch` hydrates in the wasm build and serves
/// in the Pi build.
pub fn main() {
    dioxus::launch(App);
}