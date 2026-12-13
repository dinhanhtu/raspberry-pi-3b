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
