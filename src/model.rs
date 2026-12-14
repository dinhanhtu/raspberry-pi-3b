// The shapes the pages read, shared by both targets.
//
// The Pi fills them from /proc and sysfs (`crate::host::system`); the browser
// receives them from a `#[server]` function and renders them. Serde is what lets
// one struct be both, so a field added here reaches the panel without a second
// definition to drift.

/// A panel's first paint, from the Pi's own clock and vitals: the browser's
/// clock is the phone's, and the page says what the Pi thinks the time is.
#[derive(Debug, Clone, Default, PartialEq, serde::Serialize, serde::Deserialize)]
pub struct Snapshot {
    pub status: SystemStatus,
    pub clock: String,
    pub day: String,
}

#[derive(Debug, Clone, Copy, Default, PartialEq, serde::Serialize, serde::Deserialize)]
pub struct Memory {
    pub total: u64,
    pub available: u64,
    pub used: u64,
}

#[derive(Debug, Clone, Copy, Default, PartialEq, serde::Serialize, serde::Deserialize)]
pub struct Disk {
    pub total: u64,
    pub used: u64,
    pub free: u64,
}

#[derive(Debug, Clone, Copy, Default, PartialEq, serde::Serialize, serde::Deserialize)]
pub struct Throttled {
    pub undervoltage_now: bool,
    pub freq_capped_now: bool,
    pub throttled_now: bool,
    pub undervoltage_ever: bool,
    pub throttled_ever: bool,
}

#[derive(Debug, Clone, Default, PartialEq, serde::Serialize, serde::Deserialize)]
pub struct SystemStatus {
    pub hostname: String,
    pub ip: String,
    pub uptime: f64,
    pub kernel: String,
    pub model: String,
    pub cpu_temp: Option<f64>,
    pub load: [f64; 3],
    pub memory: Memory,
    pub disk: Disk,
    pub throttled: Option<Throttled>,
}

/// One answer from the measuring run (`/act/calibrate/*`), for both front-ends.
///
/// The route writes it as JSON and the page's JS reads it, so the shape is the
/// contract between them: a field a route has nothing to say about is left out,
/// which is how the page tells "not measured yet" from "zero".
#[derive(Debug, Default, PartialEq, serde::Serialize, serde::Deserialize)]
pub struct Reply {
    pub ok: bool,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub err: Option<String>,
    /// The wired output's delay, after `apply`.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub stage_ms: Option<u32>,
    /// The speakers this run measures, and the ones still to do.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub listening: Option<Vec<String>>,
    /// Whether the player was playing, which is what `apply` resumes.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub playing: Option<bool>,
    /// How long the chirp takes to play, so the page knows how long to record.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub burst_ms: Option<u32>,
    /// How much of that is the speaker waking before the chirp, so the page can
    /// say why the silence is long.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub wake_ms: Option<u32>,
    /// When a repeating stream's first chirp arrives, and how far apart the
    /// chirps are after it.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub first_chirp_ms: Option<u32>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub period_ms: Option<u32>,
    /// When the first pair of copies arrived, and the gap between them.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub arrivals_ms: Option<[f32; 2]>,
    /// The gap itself, the median over every chirp in the recording.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub delta_ms: Option<f32>,
    /// How many chirps that median is over, or in one pass of the chirp file.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub chirps: Option<u32>,
    /// How long one pass of the chirp file plays for.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub file_ms: Option<u32>,
    /// The knobs as written by `apply`.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub sinks: Option<Vec<Knob>>,
    /// How far apart the speakers really are; above the ceiling nothing can
    /// line them up and the page has to say so.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub spread_ms: Option<f32>,
}

impl Reply {
    /// A refusal: the run could not go on, and the page shows the reason next to
    /// the button that caused it. The client reads replies; only the server
    /// builds this one.
    #[cfg(feature = "server")]
    pub fn failure(err: impl Into<String>) -> Reply {
        Reply {
            ok: false,
            err: Some(err.into()),
            ..Reply::default()
        }
    }
}

/// One speaker's delay as `apply` wrote it.
#[derive(Debug, Clone, PartialEq, serde::Serialize, serde::Deserialize)]
pub struct Knob {
    pub label: String,
    pub delay_ms: u32,
}
