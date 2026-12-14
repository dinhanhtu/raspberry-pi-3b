// pi-dash: the Raspberry Pi's own dashboard.
//
// Two front-ends share one host layer. `topcoat` is the server-rendered pages
// the Pi serves today; `dioxus` is the port, which builds a wasm client for the
// browser and the same components on the server. The features decide which one
// a build carries, and the host layer follows both.

#[cfg(feature = "topcoat")]
mod app;
#[cfg(any(feature = "topcoat", feature = "server"))]
mod auth;
#[cfg(any(feature = "topcoat", feature = "server"))]
mod boot;
mod chirp;
#[cfg(any(feature = "topcoat", feature = "server"))]
mod config;
#[cfg(feature = "dioxus")]
mod dx;
#[cfg(any(feature = "topcoat", feature = "server"))]
mod exec;
mod format;
mod hash;
#[cfg(any(feature = "topcoat", feature = "server"))]
mod host;
mod manifest;
#[cfg(any(feature = "topcoat", feature = "server"))]
mod media;
mod model;
#[cfg(any(feature = "topcoat", feature = "server"))]
mod mpd;
#[cfg(any(feature = "topcoat", feature = "server"))]
mod reply;
#[cfg(any(feature = "topcoat", feature = "server"))]
mod scans;
#[cfg(feature = "topcoat")]
mod ui;

#[cfg(feature = "topcoat")]
fn main() {
    let cfg = config::Config::from_env();
    boot::prepare(&cfg);

    // topcoat::start reads HOST/PORT from the environment; the process is still
    // single-threaded here, so mutating it is sound.
    unsafe {
        std::env::set_var("HOST", &cfg.host);
        std::env::set_var("PORT", cfg.port.to_string());
    }
    let runtime = tokio::runtime::Runtime::new().expect("tokio runtime");
    runtime.block_on(async move {
        boot::cycle_pipe_output(&cfg).await;
        topcoat::start(app::router(cfg)).await.expect("server");
    });
}

/// The port's entry point: one binary, two targets. `web` hydrates the embedded
/// bundle in the browser, `server` serves it from the Pi.
#[cfg(all(feature = "dioxus", not(feature = "topcoat")))]
fn main() {
    dx::main();
}
