// The audio panel's wire shapes: the card, the level, the delay stage, the
// AirPlay router and every speaker's knobs.
//
// Four host sources answer one panel, so the panel's shape is assembled in one
// place (`AudioRead::new`) rather than read field by field in the component.

use super::AudioRead;

/// One MPD output: the card's pipe and one per speaker. MPD opens every enabled
/// output as soon as playback starts, so a speaker that connects later is
/// already in the mix on the next track - and one that is connected but
/// unwanted is kept quiet here, not by unplugging it.
#[derive(Debug, Clone, Default, PartialEq, serde::Serialize, serde::Deserialize)]
pub struct Output {
    pub name: String,
    pub enabled: bool,
}

/// One ALSA card the panel can pin as the output.
#[derive(Debug, Clone, Default, PartialEq, serde::Serialize, serde::Deserialize)]
pub struct Card {
    pub index: u32,
    pub name: String,
    pub usb: bool,
}

/// The card output and the wired level: what `amixer` says, plus which card is
/// pinned as ALSA "default".
#[derive(Debug, Clone, Default, PartialEq, serde::Serialize, serde::Deserialize)]
pub struct Audio {
    pub cards: Vec<Card>,
    pub default_card: Option<u32>,
    pub control: Option<String>,
    pub level: Option<i64>,
    pub muted: Option<bool>,
}

/// The two live knobs of the delay stage.
#[derive(Debug, Clone, Default, PartialEq, serde::Serialize, serde::Deserialize)]
pub struct Stage {
    pub level: u8,
    pub delay_ms: u32,
}

/// Whether the stage's own player is running, and why not when it is not.
#[derive(Debug, Clone, Default, PartialEq, serde::Serialize, serde::Deserialize)]
pub struct StageStatus {
    pub stage: Stage,
    pub ready: bool,
    pub error: Option<String>,
}

/// One Bluetooth sink as the router sees it.
#[derive(Debug, Clone, Default, PartialEq, serde::Serialize, serde::Deserialize)]
pub struct Link {
    pub label: String,
    pub live: bool,
}

/// What the AirPlay router has done with the card since it started.
#[derive(Debug, Clone, Default, PartialEq, serde::Serialize, serde::Deserialize)]
pub struct Airplay {
    pub running: bool,
    pub streaming: bool,
    /// A chirp run owns the outputs, so a receiver waits behind it.
    pub measuring: bool,
    pub wired: bool,
    pub bt: Vec<Link>,
    pub frames: u64,
    pub error: Option<String>,
    /// The gain added on top of the sender's volume, as a segmented choice.
    pub boost: EffectRead,
}

/// One speaker's knobs, keyed by the label the panel shows.
#[derive(Debug, Clone, Default, PartialEq, serde::Serialize, serde::Deserialize)]
pub struct Sink {
    pub label: String,
    pub enabled: bool,
    pub delay_ms: u32,
}

/// One Bluetooth link's own volume, as bluealsa exposes it. Present only while
/// the A2DP transport is open, so this list is "the speakers playing now".
#[derive(Debug, Clone, Default, PartialEq, serde::Serialize, serde::Deserialize)]
pub struct BtControl {
    pub name: String,
    pub level: Option<i64>,
}

/// One choice of a segmented control: a sound profile or an effect setting.
#[derive(Debug, Clone, Default, PartialEq, serde::Serialize, serde::Deserialize)]
pub struct ChoiceRead {
    pub id: String,
    pub label: String,
}

/// One effect: its choices and the one in force.
#[derive(Debug, Clone, Default, PartialEq, serde::Serialize, serde::Deserialize)]
pub struct EffectRead {
    pub key: String,
    pub label: String,
    pub hint: String,
    pub current: String,
    pub options: Vec<ChoiceRead>,
}

/// One output's bass, mid and treble, keyed by `card` or the speaker's label.
#[derive(Debug, Clone, Default, PartialEq, serde::Serialize, serde::Deserialize)]
pub struct TrimRead {
    pub key: String,
    pub bass: i8,
    pub mid: i8,
    pub treble: i8,
}

/// The sound profile and the tone of each output. `installed` is false on a Pi
/// without the equaliser plugin, and the panel then offers none of it.
#[derive(Debug, Clone, Default, PartialEq, serde::Serialize, serde::Deserialize)]
pub struct ToneRead {
    pub installed: bool,
    pub profile: String,
    pub profiles: Vec<ChoiceRead>,
    pub trims: Vec<TrimRead>,
    pub effects: Vec<EffectRead>,
    /// The largest trim in dB either way: the host's rule, not the client's.
    pub max_trim: i8,
}

impl AudioRead {
    #[cfg(feature = "server")]
    pub fn new(
        status: crate::host::audio::AudioStatus,
        stage: crate::host::shape::Status,
        airplay: crate::host::airplay::Status,
        sinks: Vec<crate::host::sinks::SinkShape>,
        outputs: Vec<crate::mpd::client::MpdOutput>,
        levels: Vec<crate::host::audio::BtControl>,
        tone: crate::host::tone::Snapshot,
    ) -> AudioRead {
        AudioRead {
            status: Audio::from(status),
            stage: StageStatus::new(stage),
            airplay: Airplay::from(airplay),
            sinks: sinks.into_iter().map(Sink::from).collect(),
            outputs: outputs.into_iter().map(Output::from).collect(),
            // One rule for both sliders, read from the host rather than
            // restated in the client: the stage and a speaker are clamped by
            // the same constant, and a client that guessed would offer a
            // number the action refuses.
            max_delay_ms: crate::host::shape::MAX_DELAY_MS,
            levels: levels.into_iter().map(BtControl::from).collect(),
            tone: ToneRead::from(tone),
        }
    }
}

#[cfg(feature = "server")]
mod from_host {
    use super::*;

    impl From<crate::host::audio::Card> for Card {
        fn from(card: crate::host::audio::Card) -> Card {
            Card {
                index: card.index,
                name: card.name,
                usb: card.usb,
            }
        }
    }

    impl From<crate::host::audio::AudioStatus> for Audio {
        fn from(status: crate::host::audio::AudioStatus) -> Audio {
            Audio {
                cards: status.cards.into_iter().map(Card::from).collect(),
                default_card: status.default_card,
                control: status.control,
                level: status.level,
                muted: status.muted,
            }
        }
    }

    impl From<crate::host::tone::Snapshot> for ToneRead {
        fn from(tone: crate::host::tone::Snapshot) -> ToneRead {
            use crate::host::tone::{Profile, TRIM_MAX};
            ToneRead {
                installed: tone.installed,
                // No profile is in force while a reverb or enhancer bypasses
                // the equaliser; choosing one is what turns them off.
                profile: if tone.fx.replaces_equaliser() {
                    String::new()
                } else {
                    tone.profile.id().to_string()
                },
                profiles: Profile::ALL
                    .into_iter()
                    .map(|profile| ChoiceRead {
                        id: profile.id().to_string(),
                        label: profile.label().to_string(),
                    })
                    .collect(),
                effects: crate::host::fx::EFFECTS
                    .iter()
                    .map(|effect| EffectRead {
                        key: effect.key.to_string(),
                        label: effect.label.to_string(),
                        hint: effect.hint.to_string(),
                        current: tone.fx.get(effect.key).to_string(),
                        options: effect
                            .options
                            .iter()
                            .map(|opt| ChoiceRead {
                                id: opt.id.to_string(),
                                label: opt.label.to_string(),
                            })
                            .collect(),
                    })
                    .collect(),
                trims: tone
                    .trims
                    .into_iter()
                    .map(|(key, trim)| TrimRead {
                        key,
                        bass: trim.bass,
                        mid: trim.mid,
                        treble: trim.treble,
                    })
                    .collect(),
                max_trim: TRIM_MAX,
            }
        }
    }

    impl From<crate::host::audio::BtControl> for BtControl {
        fn from(control: crate::host::audio::BtControl) -> BtControl {
            BtControl {
                name: control.name,
                level: control.level,
            }
        }
    }

    impl From<crate::host::shape::Shape> for Stage {
        fn from(shape: crate::host::shape::Shape) -> Stage {
            Stage {
                level: shape.level,
                delay_ms: shape.delay_ms,
            }
        }
    }

    impl StageStatus {
        pub fn new(status: crate::host::shape::Status) -> StageStatus {
            StageStatus {
                stage: Stage::from(status.shape),
                ready: status.ready,
                error: status.error,
            }
        }
    }

    impl From<crate::host::airplay::Status> for Airplay {
        fn from(status: crate::host::airplay::Status) -> Airplay {
            Airplay {
                running: status.running,
                streaming: status.streaming,
                measuring: status.measuring,
                wired: status.wired,
                bt: status
                    .bt
                    .into_iter()
                    .map(|link| Link {
                        label: link.label,
                        live: link.live,
                    })
                    .collect(),
                frames: status.frames,
                error: status.error,
                boost: EffectRead {
                    key: "boost".to_string(),
                    label: "Boost".to_string(),
                    hint: "Gain on top of the iPad's volume; a limiter keeps loud passages from clipping".to_string(),
                    current: crate::host::boost::current().id.to_string(),
                    options: crate::host::boost::STEPS
                        .iter()
                        .map(|step| ChoiceRead {
                            id: step.id.to_string(),
                            label: step.label.to_string(),
                        })
                        .collect(),
                },
            }
        }
    }

    impl From<crate::mpd::client::MpdOutput> for Output {
        fn from(output: crate::mpd::client::MpdOutput) -> Output {
            Output {
                name: output.name,
                enabled: output.enabled,
            }
        }
    }

    impl From<crate::host::sinks::SinkShape> for Sink {
        fn from(sink: crate::host::sinks::SinkShape) -> Sink {
            Sink {
                label: sink.label,
                enabled: sink.enabled,
                delay_ms: sink.delay_ms,
            }
        }
    }
}
