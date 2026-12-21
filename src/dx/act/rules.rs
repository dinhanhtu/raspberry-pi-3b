// What an action accepts, before the host layer is called.
//
// The rules are the security boundary of the form surface (FR-003): a bad field
// answers with a message and no subprocess runs. They are pure and separate
// from the handlers so both can be read on their own, and so they can be tested
// without a Pi, a mixer or a Bluetooth adapter.

use crate::host::bluetooth as host_bt;
use crate::mpd::actions;

pub mod player {
    use super::*;

    /// One of the transport verbs the player knows.
    pub fn command(value: Option<&str>) -> Option<&'static str> {
        let name = value?;
        actions::TRANSPORT
            .iter()
            .copied()
            .find(|known| *known == name)
    }

    pub fn volume(value: Option<i64>) -> Option<i64> {
        value.filter(|level| (0..=100).contains(level))
    }

    /// A seek target: finite, not negative, and inside a day.
    pub fn seek(value: Option<f64>) -> Option<f64> {
        value.filter(|seconds| seconds.is_finite() && *seconds >= 0.0 && *seconds < 86_400.0)
    }

    pub fn position(value: Option<i64>) -> Option<i64> {
        value.filter(|pos| *pos >= 0)
    }

    /// A library path as typed: trimmed, and not empty.
    pub fn library_path(value: Option<&str>) -> Option<String> {
        value
            .map(|path| path.trim().to_string())
            .filter(|path| !path.is_empty())
    }
}

pub mod audio {
    use crate::host::tone::{Profile, TRIM_MAX, TrimChange};
    use crate::host::{shape, sinks};

    pub fn profile(value: Option<&str>) -> Result<Profile, String> {
        let id = value.ok_or_else(|| "no profile chosen".to_string())?;
        Profile::from_id(id).ok_or_else(|| format!("no profile named {id:?}"))
    }

    /// The AirPlay boost step to give, which must exist.
    pub fn boost(choice: Option<&str>) -> Result<String, String> {
        let choice = choice.ok_or_else(|| "no boost chosen".to_string())?;
        crate::host::boost::STEPS
            .iter()
            .any(|step| step.id == choice)
            .then(|| choice.to_string())
            .ok_or_else(|| format!("no boost named {choice:?}"))
    }

    /// One effect and the setting to give it, both of which must exist.
    pub fn fx(effect: Option<&str>, choice: Option<&str>) -> Result<(String, String), String> {
        let effect = effect.ok_or_else(|| "no effect chosen".to_string())?;
        let choice = choice.ok_or_else(|| "no setting chosen".to_string())?;
        crate::host::fx::Fx::default()
            .with(effect, choice)
            .map(|_| (effect.to_string(), choice.to_string()))
            .ok_or_else(|| format!("no {effect} setting named {choice:?}"))
    }

    /// An output's tone: which output, and any of the three trims, in range.
    pub fn tone(output: Option<&str>, change: TrimChange) -> Result<(&str, TrimChange), String> {
        let output = output.ok_or_else(|| "no output sent".to_string())?;
        let TrimChange { bass, mid, treble } = change;
        if bass.is_none() && mid.is_none() && treble.is_none() {
            return Err("nothing to change".to_string());
        }
        for value in [bass, mid, treble].into_iter().flatten() {
            if !(-TRIM_MAX..=TRIM_MAX).contains(&value) {
                return Err(format!("tone beyond {TRIM_MAX} dB"));
            }
        }
        Ok((output, change))
    }

    pub fn volume(value: Option<i64>) -> Option<i64> {
        value.filter(|level| (0..=100).contains(level))
    }

    pub fn stage_level(value: Option<u8>) -> Result<u8, String> {
        value.ok_or_else(|| "no level sent".to_string())
    }

    pub fn stage_delay(value: Option<u32>) -> Result<u32, String> {
        let delay_ms = value.ok_or_else(|| "no delay sent".to_string())?;
        if delay_ms > shape::MAX_DELAY_MS {
            return Err(format!("delay above {} ms", shape::MAX_DELAY_MS));
        }
        Ok(delay_ms)
    }

    pub fn card(value: Option<u32>) -> Result<u32, String> {
        value.ok_or_else(|| "no card chosen".to_string())
    }

    /// A Bluetooth speaker's two knobs, either or both. Half a form is a change
    /// of one knob; no half at all is nothing to do.
    pub fn sink<'a>(
        label: Option<&'a str>,
        enabled: Option<&str>,
        delay_ms: Option<u32>,
    ) -> Result<(&'a str, Option<bool>, Option<u32>), String> {
        let label = label.ok_or_else(|| "no sink sent".to_string())?;
        let enabled = enabled.map(|value| value == "1");
        if let Some(delay_ms) = delay_ms {
            if delay_ms > sinks::MAX_DELAY_MS {
                return Err(format!("delay above {} ms", sinks::MAX_DELAY_MS));
            }
        }
        if enabled.is_none() && delay_ms.is_none() {
            return Err("nothing to change".to_string());
        }
        Ok((label, enabled, delay_ms))
    }

    /// An MPD output switch: both fields are needed to name what to open.
    pub fn output(name: Option<&str>, on: Option<&str>) -> Result<(String, bool), String> {
        match (name, on) {
            (Some(name), Some(on)) => Ok((name.to_string(), on == "1")),
            _ => Err("no output sent".to_string()),
        }
    }
}

pub mod bluetooth {
    use super::*;

    /// A speaker's control and its level. The level is the mixer's own; the host
    /// layer clamps it against what the control says it can reach.
    pub fn speaker(control: Option<&str>, level: Option<i64>) -> Result<(&str, i64), String> {
        match (control, level) {
            (Some(control), Some(level)) => Ok((control, level)),
            _ => Err("no speaker or level sent".to_string()),
        }
    }

    /// How long a scan runs. BlueZ keeps what it found, so the next page reads
    /// the devices back through `status`; nothing is carried between requests.
    pub fn scan(seconds: Option<i64>) -> i64 {
        seconds.unwrap_or(10).clamp(3, 30)
    }

    pub fn action(
        action: Option<&str>,
        mac: Option<&str>,
    ) -> Result<(&'static str, String), String> {
        let name = action
            .and_then(|name| {
                host_bt::ACTIONS
                    .iter()
                    .copied()
                    .find(|known| *known == name)
            })
            .ok_or_else(|| "unknown bluetooth action".to_string())?;
        let mac = host_bt::check_mac(mac.unwrap_or_default())?;
        Ok((name, mac))
    }
}

pub mod wifi {
    /// The network to join: a name that is not empty and fits an 802.11 SSID, and
    /// a password that may be left out for an open network.
    pub fn connect(
        ssid: Option<&str>,
        password: Option<&str>,
    ) -> Result<(String, Option<String>), String> {
        let ssid = ssid.unwrap_or_default().trim().to_string();
        if ssid.is_empty() || ssid.len() > 64 {
            return Err("bad SSID".to_string());
        }
        let password = password
            .filter(|password| !password.is_empty())
            .map(|password| password.to_string());
        Ok((ssid, password))
    }
}

pub mod calibrate {
    /// The speaker a measurement route names.
    pub fn label(value: Option<&str>) -> Result<String, String> {
        value
            .map(|label| label.trim().to_string())
            .filter(|label| !label.is_empty())
            .ok_or_else(|| "no speaker sent".to_string())
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::host::tone::TrimChange;

    #[test]
    fn only_transport_verbs_get_through() {
        assert_eq!(player::command(Some("next")), Some("next"));
        assert_eq!(player::command(Some("play")), Some("play"));
        // The interesting rejections: a shell word, an empty field, nothing.
        assert_eq!(player::command(Some("rm -rf /")), None);
        assert_eq!(player::command(Some("")), None);
        assert_eq!(player::command(None), None);
    }

    #[test]
    fn player_numbers_are_ranged() {
        assert_eq!(player::volume(Some(0)), Some(0));
        assert_eq!(player::volume(Some(100)), Some(100));
        assert_eq!(player::volume(Some(101)), None);
        assert_eq!(player::volume(Some(-1)), None);
        assert_eq!(player::volume(None), None);
        assert_eq!(player::seek(Some(0.0)), Some(0.0));
        assert_eq!(player::seek(Some(86_399.5)), Some(86_399.5));
        assert_eq!(player::seek(Some(86_400.0)), None);
        assert_eq!(player::seek(Some(-0.5)), None);
        assert_eq!(player::seek(Some(f64::NAN)), None);
        assert_eq!(player::seek(Some(f64::INFINITY)), None);
        assert_eq!(player::position(Some(0)), Some(0));
        assert_eq!(player::position(Some(-3)), None);
    }

    #[test]
    fn a_library_path_is_trimmed_and_never_empty() {
        assert_eq!(
            player::library_path(Some("  Rock/x.flac  ")).as_deref(),
            Some("Rock/x.flac")
        );
        assert_eq!(player::library_path(Some("   ")), None);
        assert_eq!(player::library_path(None), None);
    }

    #[test]
    fn the_stage_knobs_report_which_half_is_missing() {
        assert_eq!(audio::stage_level(None), Err("no level sent".into()));
        assert_eq!(audio::stage_level(Some(7)), Ok(7));
        assert_eq!(audio::stage_delay(None), Err("no delay sent".into()));
        assert_eq!(audio::stage_delay(Some(0)), Ok(0));
        assert_eq!(
            audio::stage_delay(Some(crate::host::shape::MAX_DELAY_MS + 1)),
            Err(format!(
                "delay above {} ms",
                crate::host::shape::MAX_DELAY_MS
            ))
        );
        assert_eq!(audio::card(None), Err("no card chosen".into()));
    }

    #[test]
    fn a_tone_change_names_its_output_and_stays_in_range() {
        let bass = |bass| TrimChange {
            bass,
            ..TrimChange::default()
        };
        let mid = |mid| TrimChange {
            mid,
            ..TrimChange::default()
        };
        let treble = |treble| TrimChange {
            treble,
            ..TrimChange::default()
        };
        assert_eq!(
            audio::tone(Some("card"), bass(Some(-3))),
            Ok(("card", bass(Some(-3))))
        );
        assert_eq!(
            audio::tone(Some("card"), mid(Some(2))),
            Ok(("card", mid(Some(2))))
        );
        assert_eq!(
            audio::tone(None, bass(Some(1))),
            Err("no output sent".into())
        );
        assert_eq!(
            audio::tone(Some("card"), TrimChange::default()),
            Err("nothing to change".into())
        );
        assert!(audio::tone(Some("card"), bass(Some(11))).is_err());
        assert!(audio::tone(Some("card"), mid(Some(11))).is_err());
        assert!(audio::tone(Some("card"), treble(Some(-11))).is_err());
        assert_eq!(
            audio::profile(Some("night")),
            Ok(crate::host::tone::Profile::Night)
        );
        assert!(audio::profile(Some("disco")).is_err());
        assert!(audio::profile(None).is_err());
    }

    #[test]
    fn a_sink_change_names_the_sink_and_the_half_it_sets() {
        assert_eq!(
            audio::sink(Some("HOCO"), Some("1"), None),
            Ok(("HOCO", Some(true), None))
        );
        assert_eq!(
            audio::sink(Some("HOCO"), None, Some(120)),
            Ok(("HOCO", None, Some(120)))
        );
        assert_eq!(
            audio::sink(None, Some("1"), None),
            Err("no sink sent".into())
        );
        assert_eq!(
            audio::sink(Some("HOCO"), None, None),
            Err("nothing to change".into())
        );
        assert_eq!(
            audio::sink(
                Some("HOCO"),
                None,
                Some(crate::host::sinks::MAX_DELAY_MS + 1)
            ),
            Err(format!(
                "delay above {} ms",
                crate::host::sinks::MAX_DELAY_MS
            ))
        );
    }

    #[test]
    fn an_output_needs_both_its_name_and_its_switch() {
        assert_eq!(
            audio::output(Some("fosi"), Some("0")),
            Ok(("fosi".into(), false))
        );
        assert_eq!(
            audio::output(Some("fosi"), None),
            Err("no output sent".into())
        );
        assert_eq!(audio::output(None, Some("1")), Err("no output sent".into()));
    }

    #[test]
    fn a_scan_runs_between_three_and_thirty_seconds() {
        assert_eq!(bluetooth::scan(None), 10);
        assert_eq!(bluetooth::scan(Some(0)), 3);
        assert_eq!(bluetooth::scan(Some(3600)), 30);
        assert_eq!(bluetooth::scan(Some(12)), 12);
    }

    #[test]
    fn a_bluetooth_action_needs_a_known_verb_and_a_real_address() {
        assert_eq!(
            bluetooth::action(Some("pair"), Some("00:1a:7d:da:71:13")),
            Ok(("pair", "00:1A:7D:DA:71:13".into()))
        );
        assert_eq!(
            bluetooth::action(Some("explode"), Some("00:1a:7d:da:71:13")),
            Err("unknown bluetooth action".into())
        );
        assert_eq!(
            bluetooth::action(Some("pair"), Some("naughty")),
            Err("invalid device address: \"naughty\"".into())
        );
        assert_eq!(
            bluetooth::action(Some("pair"), None),
            Err("invalid device address: \"\"".into())
        );
    }

    #[test]
    fn a_wifi_join_needs_a_usable_ssid() {
        assert_eq!(
            wifi::connect(Some("  home  "), Some("pw")),
            Ok(("home".into(), Some("pw".into())))
        );
        assert_eq!(
            wifi::connect(Some("open"), Some("")),
            Ok(("open".into(), None))
        );
        assert_eq!(wifi::connect(Some("   "), None), Err("bad SSID".into()));
        assert_eq!(wifi::connect(None, None), Err("bad SSID".into()));
        assert_eq!(
            wifi::connect(Some(&"x".repeat(65)), None),
            Err("bad SSID".into())
        );
        assert!(wifi::connect(Some(&"x".repeat(64)), None).is_ok());
    }

    #[test]
    fn a_measurement_names_its_speaker() {
        assert_eq!(calibrate::label(Some(" HOCO ")), Ok("HOCO".into()));
        assert_eq!(calibrate::label(Some("")), Err("no speaker sent".into()));
        assert_eq!(calibrate::label(None), Err("no speaker sent".into()));
    }
}
