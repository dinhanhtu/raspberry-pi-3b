// The measure page's wire shapes: the run in progress, the speakers it will
// measure, every speaker's knobs, and the stage the chirps go through.
//
// The run is a copy of the Pi's own session, so a page that reloads mid-run finds
// the knobs it has to put back instead of starting a second run over the first.

use super::CalibRead;
use super::audio::{Sink, Stage};

#[cfg(feature = "server")]
use super::audio::{Airplay, StageStatus};

/// One speaker's take, as the phone heard it.
#[derive(Debug, Clone, Default, PartialEq, serde::Serialize, serde::Deserialize)]
pub struct Measured {
    pub label: String,
    pub delta_ms: f32,
}

/// The run: the stage and knobs it started from, whether the player was playing,
/// and what has been measured so far.
#[derive(Debug, Clone, Default, PartialEq, serde::Serialize, serde::Deserialize)]
pub struct Run {
    pub stage: Stage,
    pub playing: bool,
    pub knobs: Vec<Sink>,
    pub heard: Vec<Measured>,
}

impl CalibRead {
    #[cfg(feature = "server")]
    pub fn new(
        stage: crate::host::shape::Status,
        listening: Vec<String>,
        sinks: Vec<crate::host::sinks::SinkShape>,
        run: Option<crate::host::calib::Session>,
        airplay: crate::host::airplay::Status,
    ) -> CalibRead {
        CalibRead {
            stage: StageStatus::new(stage),
            listening,
            sinks: sinks.into_iter().map(Sink::from).collect(),
            run: run.map(Run::from),
            airplay: Airplay::from(airplay),
            max_delay_ms: crate::host::shape::MAX_DELAY_MS,
        }
    }
}

#[cfg(feature = "server")]
mod from_host {
    use super::*;

    impl From<crate::host::calib::Session> for Run {
        fn from(run: crate::host::calib::Session) -> Run {
            Run {
                stage: Stage::from(run.stage),
                playing: run.playing,
                knobs: run.knobs.into_iter().map(Sink::from).collect(),
                heard: run
                    .heard
                    .into_iter()
                    .map(|(label, delta_ms)| Measured { label, delta_ms })
                    .collect(),
            }
        }
    }
}
