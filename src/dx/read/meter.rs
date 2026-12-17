// The wired output's levels, as the meter reads them.
//
// Sample units, 0..=32768 (full scale): the dB conversion belongs to the page,
// so the wire carries what the stage measured and nothing derived.

/// Loudest sample and RMS per channel (left, right) over the chunks since the
/// asker's last answer, and the counter to ask from next.
#[derive(Debug, Clone, Default, PartialEq, serde::Serialize, serde::Deserialize)]
pub struct MeterRead {
    pub seq: u64,
    pub peak: [u16; 2],
    pub rms: [u16; 2],
}

#[cfg(feature = "server")]
impl From<crate::host::meter::Reading> for MeterRead {
    fn from(reading: crate::host::meter::Reading) -> MeterRead {
        MeterRead {
            seq: reading.seq,
            peak: reading.peak,
            rms: reading.rms,
        }
    }
}
