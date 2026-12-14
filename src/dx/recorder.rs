// The microphone, in the bundle.
//
// The Pi cannot hear its own speakers, so the phone is the microphone and the
// clock: it records from before the chirps until after the copies have arrived,
// decodes the take and thins it to the correlator's rate. This module is that
// half - one take in, samples out - and replaces `assets/calibrate.js`'s
// capture and decode; the measurement page that drives it is `panel::calibrate`.
//
// The browser objects live in `capture` and `decode` and exist only in the
// client. What a take is, and the arithmetic that shapes it, is in `signal` and
// is the same on both targets, so it is tested on the host.

// The browser half reaches `signal` and every `Fault`; the Pi's build compiles
// them for the host tests and the server-rendered first paint, and reaches none.
#![cfg_attr(not(feature = "web"), allow(dead_code))]

use std::fmt;

#[cfg(feature = "web")]
pub mod capture;
#[cfg(feature = "web")]
mod decode;
/// A picked recording, decoded the way a take is.
#[cfg(feature = "web")]
pub use decode::file;
pub mod signal;

/// One recording, mono and thinned to [`signal::RATE`], the rate `calib::pairs`
/// takes as it is.
#[derive(Clone, Debug, PartialEq)]
pub struct Take {
    pub samples: Vec<i16>,
    pub rate: u32,
}

/// Why a take could not be had, in the words the page shows. Each cause is its
/// own variant so a page can tell a missing microphone from a refused one.
#[derive(Clone, Debug, PartialEq)]
pub enum Fault {
    /// The browser offers no `mediaDevices`: plain http on a LAN address, or a
    /// frame the page is not allowed to record from.
    InsecureOrigin,
    /// There is a microphone API but no `MediaRecorder` to read it with.
    NoRecorder,
    /// The prompt was refused, no device exists, or another app holds it; the
    /// payload is the browser's own error name.
    Denied(String),
    /// The recorder started and then failed, or would not start.
    Recorder(String),
    /// The browser could not read what it had recorded.
    Decode(String),
}

/// The path that still works when the microphone does not: the chirp file is
/// served by the Pi and any recorder app can record it.
const FILE_PATH: &str = "record a chirp with a recorder app and pick the file below";

impl fmt::Display for Fault {
    fn fmt(&self, out: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            Fault::InsecureOrigin => write!(
                out,
                "no microphone on this address: the browser only offers one over https or on localhost - {FILE_PATH}"
            ),
            Fault::NoRecorder => write!(
                out,
                "this browser has a microphone but no MediaRecorder to record it with - {FILE_PATH}"
            ),
            Fault::Denied(name) => write!(
                out,
                "the microphone is not available to this page ({name}) - allow the microphone for this site, or {FILE_PATH}"
            ),
            Fault::Recorder(why) => write!(out, "the recorder failed: {why}"),
            Fault::Decode(why) => write!(out, "the recording was not readable: {why}"),
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn each_fault_names_its_own_cause_and_the_ones_that_have_a_way_out_say_it() {
        let insecure = Fault::InsecureOrigin.to_string();
        assert!(insecure.contains("https"), "{insecure}");
        assert!(insecure.contains("pick the file"), "{insecure}");

        let missing = Fault::NoRecorder.to_string();
        assert!(missing.contains("MediaRecorder"), "{missing}");

        let denied = Fault::Denied("NotAllowedError".into()).to_string();
        assert!(denied.contains("NotAllowedError"), "{denied}");
        assert!(denied.contains("pick the file"), "{denied}");

        assert!(Fault::Recorder("boom".into()).to_string().contains("boom"));
        assert!(
            Fault::Decode("bad data".into())
                .to_string()
                .contains("bad data")
        );
    }

    #[test]
    fn the_four_causes_read_differently() {
        let all = [
            Fault::InsecureOrigin.to_string(),
            Fault::NoRecorder.to_string(),
            Fault::Denied("x".into()).to_string(),
            Fault::Recorder("x".into()).to_string(),
            Fault::Decode("x".into()).to_string(),
        ];
        for (index, message) in all.iter().enumerate() {
            assert!(!all[index + 1..].contains(message));
        }
    }
}
