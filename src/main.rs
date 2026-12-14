// pi-dash: the Raspberry Pi's own dashboard.
//
// One Dioxus app, two targets. `web` builds the wasm client the browser
// hydrates; `server` builds the Pi binary that serves that bundle and runs the
// host layer (MPD, ALSA, Bluetooth, WiFi, minidlna). Both link the same
// `#[server]` functions and components.

#[cfg(feature = "server")]
mod auth;
#[cfg(feature = "server")]
mod boot;
mod chirp;
#[cfg(feature = "server")]
mod config;
#[cfg(feature = "dioxus")]
mod dx;
#[cfg(feature = "server")]
mod exec;
mod format;
mod hash;
#[cfg(feature = "server")]
mod host;
mod manifest;
#[cfg(feature = "server")]
mod media;
mod model;
#[cfg(feature = "server")]
mod mpd;
#[cfg(feature = "server")]
mod reply;
#[cfg(feature = "server")]
mod scans;

/// One binary, two targets. `web` hydrates the embedded bundle in the browser,
/// `server` serves it from the Pi.
#[cfg(feature = "dioxus")]
fn main() {
    dx::main();
}
