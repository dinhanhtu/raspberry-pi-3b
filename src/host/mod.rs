// Host facts: everything the dashboard reports about the machine itself.
// Parsers are pure and tested against fixtures; each `status`/`action` pair is
// the only part that touches the Pi.

pub mod airplay;
pub mod audio;
pub mod avsync;
pub mod bluetooth;
pub mod boost;
pub mod btlink;
pub mod cozy;
// The run's state and the chirp files it streams. The correlator the phone's
// take needs lives in `crate::chirp`, shared with the wasm client, which is
// what runs it: the server only recomputes the median to check a posted take.
pub mod calib;
pub mod fft;
pub mod fx;
pub mod library;
pub mod meter;
pub mod pace;
pub mod power;
pub mod shape;
pub mod sinks;
pub mod sleep;
pub mod sleep_state;
pub mod spectrum;
pub mod switches;
pub mod system;
pub mod tone;
pub mod upload;
pub mod wifi;
pub mod wifi_saved;
pub mod wired;
