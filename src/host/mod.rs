// Host facts: everything the dashboard reports about the machine itself.
// Parsers are pure and tested against fixtures; each `status`/`action` pair is
// the only part that touches the Pi.

pub mod airplay;
pub mod audio;
pub mod bluetooth;
// The correlator in here is the topcoat route's; the port's phone runs it in the
// client (FE-010) and posts only the pairs, so a server-only build never calls it.
#[cfg_attr(not(feature = "topcoat"), allow(dead_code))]
pub mod calib;
pub mod library;
pub mod shape;
pub mod sinks;
pub mod system;
pub mod wifi;
