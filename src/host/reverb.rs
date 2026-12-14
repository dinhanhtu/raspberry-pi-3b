// A reverb for everything the Pi plays, through ALSA's `ladspa` PCM and the
// CAPS `PlateX2` plate reverb (the same `caps.so` the equaliser uses).
//
// libasound cannot stack two LADSPA stages on this Pi (the equaliser is one),
// so a reverb replaces the equaliser while it is on: `asound.conf`, which this
// dashboard writes, is the one place that says which. The wired chain and the
// Bluetooth speakers' `pidash_eq:<MAC>` are both redefined there, and the first
// line of the file names the preset, which is how it is read back.
//
// A LADSPA control is fixed when the PCM opens and libasound reads its config
// once per process, so a new preset only reaches a player that starts afresh.
// The delay stage is reopened, MPD is restarted (its state file puts the queue
// and position back) and an AirPlay session opens its own `aplay`.

use std::path::Path;
use std::process::Command;

#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub enum Preset {
    #[default]
    Off,
    Room,
    Hall,
    Cathedral,
}

impl Preset {
    pub const ALL: [Preset; 4] = [Preset::Off, Preset::Room, Preset::Hall, Preset::Cathedral];

    pub fn id(self) -> &'static str {
        match self {
            Preset::Off => "off",
            Preset::Room => "room",
            Preset::Hall => "hall",
            Preset::Cathedral => "cathedral",
        }
    }

    pub fn label(self) -> &'static str {
        match self {
            Preset::Off => "Off",
            Preset::Room => "Room",
            Preset::Hall => "Hall",
            Preset::Cathedral => "Cathedral",
        }
    }

    pub fn from_id(id: &str) -> Option<Preset> {
        Preset::ALL.into_iter().find(|preset| preset.id() == id)
    }

    /// `PlateX2`'s controls, each 0 to 1: bandwidth, tail, damping, blend.
    fn controls(self) -> Option<[f32; 4]> {
        match self {
            Preset::Off => None,
            Preset::Room => Some([0.75, 0.15, 0.6, 0.12]),
            Preset::Hall => Some([0.6, 0.45, 0.4, 0.22]),
            Preset::Cathedral => Some([0.5, 0.8, 0.3, 0.3]),
        }
    }
}

pub const HEADER: &str = "# pi-dash reverb: ";

/// The `ladspa` PCM's `path` and `plugins` keys for a preset (none for Off).
pub fn plugin(preset: Preset) -> Option<String> {
    let [bandwidth, tail, damping, blend] = preset.controls()?;
    Some(format!(
        "path \"/usr/lib/ladspa\"\n  plugins [ {{ label PlateX2 input {{ controls [ {bandwidth} {tail} {damping} {blend} ] }} }} ]"
    ))
}

/// The preset an `asound.conf` was written for.
pub fn parse(text: &str) -> Preset {
    text.lines()
        .next()
        .and_then(|line| line.strip_prefix(HEADER))
        .and_then(|id| Preset::from_id(id.trim()))
        .unwrap_or_default()
}

/// The effect needs the equaliser's plugins, and a pinned-card `asound.conf`
/// the dashboard wrote.
pub fn installed() -> bool {
    crate::host::tone::installed()
}

pub fn current() -> Preset {
    std::fs::read_to_string(ASOUND_CONF)
        .map(|text| parse(&text))
        .unwrap_or_default()
}

const ASOUND_CONF: &str = "/etc/asound.conf";

fn write(conf: &Path, preset: Preset) -> Result<(), String> {
    let text = std::fs::read_to_string(conf).map_err(|err| format!("{}: {err}", conf.display()))?;
    let card = crate::host::audio::pinned_card(&text);
    // Only a conf this dashboard wrote is replaced.
    let ours =
        card.filter(|&card| text == crate::host::audio::asound_conf_with(card, true, parse(&text)));
    let Some(card) = ours else {
        return Err("asound.conf was not written by the dashboard".to_string());
    };
    std::fs::write(
        conf,
        crate::host::audio::asound_conf_with(card, true, preset),
    )
    .map_err(|err| format!("{}: {err}", conf.display()))
}

/// Switch every output to a preset.
pub fn set(preset: Preset) -> Result<(), String> {
    if !installed() {
        return Err("reverb needs libasound2-plugin-equal and caps on the Pi".to_string());
    }
    write(Path::new(ASOUND_CONF), preset)?;
    crate::host::shape::restart();
    // `try-restart` leaves MPD alone when it is not running.
    match Command::new("systemctl")
        .args(["try-restart", "mpd"])
        .status()
    {
        Ok(status) if status.success() => Ok(()),
        Ok(status) => Err(format!(
            "reverb is set, but restarting MPD failed ({status})"
        )),
        Err(err) => Err(format!("reverb is set, but restarting MPD failed: {err}")),
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::host::audio::asound_conf_with;

    #[test]
    fn every_preset_reads_back_from_its_own_conf() {
        for preset in Preset::ALL {
            assert_eq!(parse(&asound_conf_with(1, true, preset)), preset);
        }
        assert_eq!(
            parse(&asound_conf_with(1, false, Preset::Hall)),
            Preset::Off
        );
        assert_eq!(parse(""), Preset::Off);
    }

    #[test]
    fn controls_stay_inside_the_plugins_range() {
        for preset in Preset::ALL {
            for control in preset.controls().into_iter().flatten() {
                assert!((0.0..=1.0).contains(&control));
            }
        }
    }

    #[test]
    fn a_write_replaces_a_dashboard_conf_and_leaves_a_foreign_one() {
        let dir = std::env::temp_dir().join(format!("pidash-reverb-{}", std::process::id()));
        std::fs::create_dir_all(&dir).unwrap();
        let conf = dir.join("asound.conf");
        std::fs::write(&conf, asound_conf_with(2, true, Preset::Off)).unwrap();
        write(&conf, Preset::Cathedral).unwrap();
        write(&conf, Preset::Room).unwrap();
        let text = std::fs::read_to_string(&conf).unwrap();
        assert_eq!(parse(&text), Preset::Room);
        assert_eq!(crate::host::audio::pinned_card(&text), Some(2));

        let foreign = "pcm.!default { type hw card 2 }\nslave.pcm \"hw:2,0\"\n";
        std::fs::write(&conf, foreign).unwrap();
        assert!(write(&conf, Preset::Hall).is_err());
        assert_eq!(std::fs::read_to_string(&conf).unwrap(), foreign);
        std::fs::remove_dir_all(dir).unwrap();
    }
}
