// pi-dash: the Raspberry Pi's own dashboard, server-rendered.
//
// One process serves six pages plus the fragments the page polls. No JSON API,
// no client build step: the browser gets HTML and one small script.

mod app;
mod config;
mod exec;
mod host;
mod mpd;
mod ui;

fn main() {
    let cfg = config::Config::from_env();
    // topcoat::start reads HOST/PORT from the environment; the process is still
    // single-threaded here, so mutating it is sound.
    unsafe {
        std::env::set_var("HOST", &cfg.host);
        std::env::set_var("PORT", cfg.port.to_string());
    }
    let runtime = tokio::runtime::Runtime::new().expect("tokio runtime");
    runtime.block_on(async move {
        topcoat::start(app::router(cfg)).await.expect("server");
    });
}
