// What has to happen before either front-end starts serving.
//
// The order matters and is not the server's business: the card output must be
// re-pinned before anything opens it, the delay stage must be running before MPD
// reopens its pipe output, and every Bluetooth sink's saved delay must be
// loaded before the first page reads it. Both front-ends call this, so a ported
// panel sees the host exactly as the topcoat one did.

use crate::config::Config;
use crate::exec;
use crate::host;

pub fn prepare(cfg: &Config) {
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
    // The conf written before the equaliser was installed (or after it was
    // removed) is brought to the shape the machine can open.
    host::audio::refresh_conf(std::path::Path::new("/etc/asound.conf"));
    // The profile and each output's trim are put on their equalisers before
    // the stage or MPD play: the wired card, and every sink that names a speaker.
    let mut tone_outputs = vec![host::tone::Output::card()];
    tone_outputs.extend(cfg.bt_sinks.iter().filter_map(|entry| {
        host::airplay::mac(entry)
            .map(|mac| host::tone::Output::speaker(&host::airplay::label(entry), &mac))
    }));
    host::tone::start(&cfg.state_dir.join("tone.conf"), tone_outputs);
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
    host::boost::start(&cfg.state_dir.join("boost.conf"));
    // AirPlay plays to both speakers through the loopback the receiver writes
    // into; nothing else in the process knows about it.
    host::airplay::start(host::airplay::Route {
        capture: cfg.airplay_device.clone(),
        bt: cfg.bt_sinks.clone(),
        mpd_host: cfg.mpd_host.clone(),
        mpd_port: cfg.mpd_port,
    });
}

/// A restart of this process leaves MPD's pipe output writing into a FIFO
/// nobody reads. Cycling just that output is enough to re-open it and leaves
/// every other output alone. Runs inside the server's runtime, before serving.
pub async fn cycle_pipe_output(cfg: &Config) {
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
}
