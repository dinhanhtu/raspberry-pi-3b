// The route tree: six pages under the shared layout, one fragment endpoint per
// polled panel, one action endpoint per form, the stylesheet, the poller and the
// cover art.
//
// Paths come from the module tree (`#[page]`/`#[route]` without a path string),
// so a new panel is a new file under `app/frag` and nothing else.

pub mod act;
pub mod art;
pub mod assets;
pub mod auth;
pub mod bluetooth;
pub mod browse;
pub mod calibrate;
pub mod calibrate_js;
pub mod frag;
pub mod icon_192;
pub mod icon_512;
pub mod icon_maskable;
pub mod index;
pub mod layout;
pub mod library;
pub mod live_js;
pub mod manifest;
pub mod respond;
pub mod scans;
pub mod style_css;
pub mod system;
pub mod wifi;

use topcoat::context::{Cx, try_context};
use topcoat::router::{Router, module_router};

use crate::config::Config;
use crate::ui::format::Flash;

pub fn router(cfg: Config) -> Router {
    // Pages carry absolute paths, so they are registered here; fragments and
    // action routes take their paths from the module tree.
    let router = module_router!()
        .page(index::player_page)
        .page(library::library_page)
        .page(browse::browse_page)
        .page(bluetooth::bluetooth_page)
        .page(wifi::wifi_page)
        .page(system::system_page)
        .page(calibrate::calibrate_page)
        .layout(layout::shell);
    // The tunnel hostname carries a password; the LAN and Tailscale addresses
    // do not, since the gate matches on Host.
    let router = match (cfg.auth.clone(), cfg.public_host.clone()) {
        (Some(auth), Some(host)) => router.layer(auth::Gate::new(auth, host)),
        _ => router,
    };
    router.with(cfg).build()
}

/// Per-request copy of the configuration. Five small paths: cheaper than
/// threading a lifetime through every view.
pub fn cfg(cx: &Cx) -> Config {
    match try_context::<Config>(cx) {
        Some(cfg) => cfg.clone(),
        None => Config::from_env(),
    }
}

/// `?ok=`/`?err=` for the page being rendered.
pub fn flash(cx: &Cx) -> Flash {
    crate::ui::format::flash(topcoat::router::request::uri(cx).query())
}
