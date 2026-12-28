// The Pi's side of the port: build the server around the same components the
// browser hydrates, then serve it.
//
// dioxus's SSR handler renders the tree for the request's path, mounts every
// `#[server]` function and injects the hydration data; our own routes are merged
// in front, so files and the auth gate are answered without rendering anything.

use dioxus::server::{DioxusRouterExt, ServeConfig};

use crate::boot;
use crate::config::Config;
use crate::dx::{App, assets, plumbing};
use crate::host;

pub fn serve() {
    let cfg = Config::from_env();

    // The framework reads the document it wraps the tree in from a directory on
    // disk at startup. The binary embeds that document instead, so it writes it
    // out and points the framework at it - before any thread exists, since the
    // variable is read once here.
    let public = assets::install_index();
    unsafe {
        std::env::set_var("DIOXUS_PUBLIC_PATH", &public);
    }
    let serve_config = ServeConfig::new();

    boot::prepare(&cfg);

    let runtime = tokio::runtime::Runtime::new().expect("tokio runtime");
    runtime.block_on(async move {
        boot::cycle_pipe_output(&cfg).await;
        // Off the serving path: each attempt can take up to 25 s.
        let sinks = cfg.bt_sinks.clone();
        tokio::spawn(async move { host::btlink::connect_sinks(&sinks).await });
        let app = plumbing::routes().serve_dioxus_application(serve_config, App);
        let app = plumbing::guard(app, &cfg);
        let listener = tokio::net::TcpListener::bind((cfg.host.as_str(), cfg.port))
            .await
            .unwrap_or_else(|err| panic!("bind {}:{}: {err}", cfg.host, cfg.port));
        eprintln!("pi-dash (dioxus) on http://{}:{}", cfg.host, cfg.port);
        axum::serve(listener, app).await.expect("server");
    });
}
