// Host facts: everything the dashboard reports about the machine itself.
// Parsers are pure and tested against fixtures; each `status`/`action` pair is
// the only part that touches the Pi.

pub mod airplay;
pub mod audio;
pub mod bluetooth;
pub mod calib;
pub mod library;
pub mod shape;
pub mod sinks;
pub mod system;
pub mod wifi;
