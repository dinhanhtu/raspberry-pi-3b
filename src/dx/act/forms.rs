// The bodies the actions read. One struct per shape a route takes, so a field
// added to a form is added here and nowhere else.
//
// Everything is optional defaulted: a form posts the fields it has, and a
// missing one is a validation message, not a framework rejection.

use serde::Deserialize;

#[derive(Debug, Default, Deserialize)]
pub struct NextForm {
    #[serde(default)]
    pub next: Option<String>,
}

#[derive(Debug, Deserialize)]
pub struct CommandForm {
    #[serde(default)]
    pub command: Option<String>,
    #[serde(default)]
    pub next: Option<String>,
}

#[derive(Debug, Deserialize)]
pub struct LevelForm {
    #[serde(default)]
    pub level: Option<i64>,
    #[serde(default)]
    pub next: Option<String>,
}

#[derive(Debug, Deserialize)]
pub struct SeekForm {
    #[serde(default)]
    pub seconds: Option<f64>,
    #[serde(default)]
    pub next: Option<String>,
}

#[derive(Debug, Deserialize)]
pub struct PosForm {
    #[serde(default)]
    pub pos: Option<i64>,
    #[serde(default)]
    pub next: Option<String>,
}

#[derive(Debug, Deserialize)]
pub struct AddForm {
    #[serde(default)]
    pub path: Option<String>,
    #[serde(default)]
    pub replace: Option<String>,
    #[serde(default)]
    pub next: Option<String>,
}

#[derive(Debug, Deserialize)]
pub struct MuteForm {
    #[serde(default)]
    pub muted: Option<String>,
    #[serde(default)]
    pub next: Option<String>,
}

/// The wired stage's two knobs share a shape but stay two routes, so a slider
/// that posts the half it owns leaves the other alone.
#[derive(Debug, Deserialize)]
pub struct StageForm {
    #[serde(default)]
    pub level: Option<u8>,
    #[serde(default)]
    pub delay_ms: Option<u32>,
    #[serde(default)]
    pub next: Option<String>,
}

#[derive(Debug, Deserialize)]
pub struct SinkForm {
    #[serde(default)]
    pub label: Option<String>,
    #[serde(default)]
    pub enabled: Option<String>,
    #[serde(default)]
    pub delay_ms: Option<u32>,
    #[serde(default)]
    pub next: Option<String>,
}

#[derive(Debug, Deserialize)]
pub struct OutputForm {
    #[serde(default)]
    pub name: Option<String>,
    #[serde(default)]
    pub on: Option<String>,
    #[serde(default)]
    pub next: Option<String>,
}

#[derive(Debug, Deserialize)]
pub struct ProfileForm {
    #[serde(default)]
    pub profile: Option<String>,
    #[serde(default)]
    pub next: Option<String>,
}

#[derive(Debug, Deserialize)]
pub struct BoostForm {
    #[serde(default)]
    pub choice: Option<String>,
    #[serde(default)]
    pub next: Option<String>,
}

#[derive(Debug, Deserialize)]
pub struct FxForm {
    #[serde(default)]
    pub effect: Option<String>,
    #[serde(default)]
    pub choice: Option<String>,
    #[serde(default)]
    pub next: Option<String>,
}

/// One output's bass, mid and/or treble: `output` is `card` or a speaker's label.
#[derive(Debug, Deserialize)]
pub struct ToneForm {
    #[serde(default)]
    pub output: Option<String>,
    #[serde(default)]
    pub bass: Option<i8>,
    #[serde(default)]
    pub mid: Option<i8>,
    #[serde(default)]
    pub treble: Option<i8>,
    #[serde(default)]
    pub next: Option<String>,
}

#[derive(Debug, Deserialize)]
pub struct CardForm {
    #[serde(default)]
    pub card: Option<u32>,
    #[serde(default)]
    pub next: Option<String>,
}

#[derive(Debug, Deserialize)]
pub struct PowerForm {
    #[serde(default)]
    pub on: Option<String>,
    #[serde(default)]
    pub next: Option<String>,
}

#[derive(Debug, Deserialize)]
pub struct ScanForm {
    #[serde(default)]
    pub seconds: Option<i64>,
    #[serde(default)]
    pub next: Option<String>,
}

#[derive(Debug, Deserialize)]
pub struct SpeakerForm {
    #[serde(default)]
    pub control: Option<String>,
    #[serde(default)]
    pub level: Option<i64>,
    #[serde(default)]
    pub next: Option<String>,
}

#[derive(Debug, Deserialize)]
pub struct BtActionForm {
    #[serde(default)]
    pub action: Option<String>,
    #[serde(default)]
    pub mac: Option<String>,
    #[serde(default)]
    pub next: Option<String>,
}

#[derive(Debug, Deserialize)]
pub struct ConnectForm {
    #[serde(default)]
    pub ssid: Option<String>,
    #[serde(default)]
    pub password: Option<String>,
    #[serde(default)]
    pub next: Option<String>,
}

/// One speaker named by a measurement route.
#[derive(Debug, Deserialize)]
pub struct LabelForm {
    #[serde(default)]
    pub label: Option<String>,
}
