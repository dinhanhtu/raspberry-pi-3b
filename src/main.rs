// pi-dash: the Raspberry Pi's own dashboard, server-rendered.
//
// One process serves six pages plus the fragments the page polls. No JSON API,
// no client build step: the browser gets HTML and one small script.

// The two front-ends are features, not files: the topcoat app is what the Pi
// serves until the port lands, and the host layer under `host` is shared by
// both, so it follows either feature and is absent from the wasm client.
#[cfg(feature = "topcoat")]
mod app;
#[cfg(feature = "dioxus")]
mod dx;
#[cfg(any(feature = "topcoat", feature = "server"))]
mod config;
#[cfg(any(feature = "topcoat", feature = "server"))]
mod exec;
#[cfg(any(feature = "topcoat", feature = "server"))]
mod hash;
#[cfg(any(feature = "topcoat", feature = "server"))]
mod host;
#[cfg(any(feature = "topcoat", feature = "server"))]
mod mpd;
#[cfg(feature = "topcoat")]
mod ui;

#[cfg(feature = "topcoat")]
fn main() {
    let cfg = config::Config::from_env();
    // A USB DAC that was the card output can be gone at boot (unplugged, or a
    // brown-out dropped it off the bus). Re-pin "default" to a card that
    // exists before anything opens it, so a missing DAC cannot silence the
    // player until someone presses a button in the UI.
    if let Some(card) = host::audio::repair_default(
        std::path::Path::new("/proc/asound"),
        std::path::Path::new("/etc/asound.conf"),
    ) {
        eprintln!("card output: the pinned card is gone, using card {card}");
    }
    // The wired output's own mixer is not the volume the reader sets — the
    // stage level is — so it stays at its remembered setting, or full the
    // first time. The Pi's jack otherwise comes up about 32 dB down, which
    // sounds like a dead output beside a Bluetooth speaker.
    host::audio::open_up_default();
    // The card output plays through this stage; start it before the server so
    // the FIFO is open before MPD reopens its pipe output.
    let stage = host::shape::start(&cfg.state_dir.join("shape.conf"));
    if stage != host::shape::Shape::default() {
        eprintln!(
            "delay stage: level {}%, delay {} ms",
            stage.level, stage.delay_ms
        );
    }
    // Each Bluetooth sink keeps its own delay and on/off; load them before the
    // router reads them, so the first session already honours the panel.
    let labels: Vec<String> = cfg
        .bt_sinks
        .iter()
        .map(|entry| host::airplay::label(entry))
        .collect();
    host::sinks::start(labels, &cfg.state_dir.join("sinks.conf"));
    // AirPlay plays to both speakers through the loopback the receiver writes
    // into; nothing else in the process knows about it.
    host::airplay::start(host::airplay::Route {
        capture: cfg.airplay_device.clone(),
        bt: cfg.bt_sinks.clone(),
        mpd_host: cfg.mpd_host.clone(),
        mpd_port: cfg.mpd_port,
    });

    // topcoat::start reads HOST/PORT from the environment; the process is still
    // single-threaded here, so mutating it is sound.
    unsafe {
        std::env::set_var("HOST", &cfg.host);
        std::env::set_var("PORT", cfg.port.to_string());
    }
    let runtime = tokio::runtime::Runtime::new().expect("tokio runtime");
    runtime.block_on(async move {
        // A restart of this process leaves MPD's pipe output writing into a
        // FIFO nobody reads. Cycling just that output is enough to re-open it
        // and leaves every other output alone.
        let port = cfg.mpd_port.to_string();
        for verb in ["disable", "enable"] {
            let _ = exec::run(
                &[
                    "mpc",
                    "-h",
                    &cfg.mpd_host,
                    "-p",
                    &port,
                    verb,
                    host::shape::OUTPUT,
                ],
                std::time::Duration::from_secs(3),
            )
            .await;
        }
        topcoat::start(app::router(cfg)).await.expect("server");
    });
}

/// The port's entry point: one binary, two targets. `web` hydrates the embedded
/// bundle in the browser, `server` serves it from the Pi.
#[cfg(all(feature = "dioxus", not(feature = "topcoat")))]
fn main() {
    dx::main();
}
