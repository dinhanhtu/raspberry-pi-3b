// Sound effects for everything the Pi plays: a reverb, a bass-and-treble
// "enhancer" in the BBE manner, and a stereo widener ("spatial").
//
// The reverb and the enhancer are the CAPS `PlateX2` and `SpiceX2` plugins in
// one ALSA `ladspa` PCM. libasound cannot stack two LADSPA PCMs on this Pi (the
// equaliser is one), so while either is on it replaces the equaliser: the
// sound profile and the tone trims are bypassed. The two are exclusive and the
// last choice wins: picking a profile or a trim calls `release_equaliser`,
// which turns the reverb and the enhancer off, and picking either of them
// leaves the equaliser unselected. The reverb and the enhancer coexist (one
// PCM). The widener is a `route` matrix in front of the card, a cross-feed of
// the other channel with its sign flipped, and it coexists with everything,
// the equaliser included. The enhancer's added peaks are held in range by
// scaling the same matrix.
//
// `asound.conf`, which this dashboard writes, is the one place that says which
// effects are on: its first line names them, which is how they are read back.
// The wired chain and the Bluetooth speakers' `pidash_eq:<MAC>` are both
// redefined there.
//
// A LADSPA control and a route matrix are fixed when the PCM opens and
// libasound reads its config once per process, so a change only reaches a
// player that starts afresh. The delay stage is reopened, MPD is restarted (its
// state file puts the queue and position back) and an AirPlay session opens its
// own `aplay`.

use std::path::Path;
use std::process::Command;

pub struct Opt {
    pub id: &'static str,
    pub label: &'static str,
}

pub struct Effect {
    pub key: &'static str,
    pub label: &'static str,
    pub hint: &'static str,
    pub options: &'static [Opt],
}

const fn opt(id: &'static str, label: &'static str) -> Opt {
    Opt { id, label }
}

pub const EFFECTS: [Effect; 3] = [
    Effect {
        key: "reverb",
        label: "Reverb",
        hint: "Add room to every output; playback restarts for a moment",
        options: &[
            opt("off", "Off"),
            opt("room", "Room"),
            opt("hall", "Hall"),
            opt("cathedral", "Cathedral"),
        ],
    },
    Effect {
        key: "enhance",
        label: "Enhance",
        hint: "Add bass and treble harmonics to every output; playback restarts for a moment",
        options: &[
            opt("off", "Off"),
            opt("light", "Light"),
            opt("full", "Full"),
        ],
    },
    Effect {
        key: "space",
        label: "Spatial",
        hint: "Widen the stereo image of every output; playback restarts for a moment",
        options: &[
            opt("off", "Off"),
            opt("wide", "Wide"),
            opt("wider", "Wider"),
        ],
    },
];

pub const HEADER: &str = "# pi-dash fx:";

/// The option each effect is set to, by its place in `EFFECTS` and `options`.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub struct Fx([usize; 3]);

impl Fx {
    fn index(key: &str) -> Option<usize> {
        EFFECTS.iter().position(|effect| effect.key == key)
    }

    /// The id an effect is set to ("off" for a key that does not exist).
    pub fn get(self, key: &str) -> &'static str {
        Fx::index(key).map_or("off", |at| EFFECTS[at].options[self.0[at]].id)
    }

    /// This, with `key` set to the option `id`; `None` when either is unknown.
    pub fn with(mut self, key: &str, id: &str) -> Option<Fx> {
        let at = Fx::index(key)?;
        self.0[at] = EFFECTS[at].options.iter().position(|o| o.id == id)?;
        Some(self)
    }

    /// Whether a LADSPA effect is on, which takes the equaliser's place.
    pub fn replaces_equaliser(self) -> bool {
        self.plugins().is_some()
    }

    /// The header line naming the effects that are on, or nothing.
    pub fn header(self) -> String {
        let on: String = EFFECTS
            .iter()
            .zip(self.0)
            .filter(|(_, pick)| *pick != 0)
            .map(|(effect, pick)| format!(" {}={}", effect.key, effect.options[pick].id))
            .collect();
        if on.is_empty() {
            String::new()
        } else {
            format!("{HEADER}{on}\n")
        }
    }

    pub fn parse(text: &str) -> Fx {
        let mut fx = Fx::default();
        let line = text.lines().next().and_then(|l| l.strip_prefix(HEADER));
        for pair in line.unwrap_or_default().split_whitespace() {
            if let Some(next) = pair.split_once('=').and_then(|(k, v)| fx.with(k, v)) {
                fx = next;
            }
        }
        fx
    }

    /// The `ladspa` PCM's `path` and `plugins` keys, none when no plugin is on.
    /// The enhancer comes first so the reverb's tail is not exaggerated.
    pub fn plugins(self) -> Option<String> {
        // SpiceX2: lo.f, lo.compress, lo.gain, lo.vol, hi.f, hi.gain, hi.vol.
        let enhance = match self.get("enhance") {
            "light" => Some("SpiceX2 120 0.4 0.4 0 3500 0.3 0"),
            "full" => Some("SpiceX2 150 0.5 0.6 0 3000 0.6 -3"),
            _ => None,
        };
        // PlateX2: bandwidth, tail, damping, blend, each 0 to 1.
        let reverb = match self.get("reverb") {
            "room" => Some("PlateX2 0.75 0.15 0.6 0.12"),
            "hall" => Some("PlateX2 0.6 0.45 0.4 0.22"),
            "cathedral" => Some("PlateX2 0.5 0.8 0.3 0.3"),
            _ => None,
        };
        let plugins: Vec<String> = [enhance, reverb]
            .into_iter()
            .flatten()
            .map(|spec| {
                let (label, controls) = spec.split_once(' ').expect("label and controls");
                format!("{{ label {label} input {{ controls [ {controls} ] }} }}")
            })
            .collect();
        (!plugins.is_empty()).then(|| {
            format!(
                "path \"/usr/lib/ladspa\"\n  plugins [ {} ]",
                plugins.join(" ")
            )
        })
    }

    /// The `route` matrix `[a b; b a]` in front of the card: `b` is minus the
    /// side widening and the whole is scaled down so the enhancer's added peaks
    /// stay inside full scale. A mono signal comes out at `a + b`, the side at
    /// `a - b`. `None` when it would be the identity.
    fn matrix(self) -> Option<(f32, f32)> {
        let side: f32 = match self.get("space") {
            "wide" => 0.2,
            "wider" => 0.33,
            _ => 0.0,
        };
        let headroom: f32 = match self.get("enhance") {
            "light" => 0.9,
            "full" => 0.7,
            _ => 1.0,
        };
        (side != 0.0 || headroom != 1.0).then_some((headroom, -side * headroom))
    }

    /// The matrix as the `route` PCM's `ttable` key.
    pub fn ttable(self) -> Option<String> {
        let (a, b) = self.matrix()?;
        Some(if b == 0.0 {
            format!("ttable {{ 0.0 {a:.3} 1.1 {a:.3} }}")
        } else {
            format!("ttable {{ 0.0 {a:.3} 0.1 {b:.3} 1.0 {b:.3} 1.1 {a:.3} }}")
        })
    }
}

/// The effects an `asound.conf` was written for.
pub fn current() -> Fx {
    std::fs::read_to_string(ASOUND_CONF)
        .map(|text| Fx::parse(&text))
        .unwrap_or_default()
}

const ASOUND_CONF: &str = "/etc/asound.conf";

fn write(conf: &Path, changes: &[(&str, &str)]) -> Result<(), String> {
    let text = std::fs::read_to_string(conf).map_err(|err| format!("{}: {err}", conf.display()))?;
    let fx = Fx::parse(&text);
    // Only a conf this dashboard wrote is replaced.
    let ours = crate::host::audio::pinned_card(&text)
        .filter(|&card| text == crate::host::audio::asound_conf_with(card, true, fx));
    let Some(card) = ours else {
        return Err("asound.conf was not written by the dashboard".to_string());
    };
    let mut next = fx;
    for &(key, id) in changes {
        next = next
            .with(key, id)
            .ok_or_else(|| format!("no {key} effect named {id:?}"))?;
    }
    std::fs::write(conf, crate::host::audio::asound_conf_with(card, true, next))
        .map_err(|err| format!("{}: {err}", conf.display()))
}

/// Set one effect on every output.
pub fn set(key: &str, id: &str) -> Result<(), String> {
    set_all(&[(key, id)])
}

/// Give the equaliser back to the profile and the trims: the reverb and the
/// enhancer go off (they cannot run with it), the widener stays. Nothing is
/// touched, and nothing restarts, when neither was on.
pub fn release_equaliser() -> Result<(), String> {
    if !current().replaces_equaliser() {
        return Ok(());
    }
    set_all(&[("reverb", "off"), ("enhance", "off")])
}

fn set_all(changes: &[(&str, &str)]) -> Result<(), String> {
    let key = changes
        .iter()
        .map(|(key, _)| *key)
        .collect::<Vec<_>>()
        .join(" and ");
    if !crate::host::tone::installed() {
        return Err("effects need libasound2-plugin-equal and caps on the Pi".to_string());
    }
    write(Path::new(ASOUND_CONF), changes)?;
    crate::host::shape::restart();
    // `try-restart` leaves MPD alone when it is not running.
    match Command::new("systemctl")
        .args(["try-restart", "mpd"])
        .status()
    {
        Ok(status) if status.success() => Ok(()),
        Ok(status) => Err(format!(
            "{key} is set, but restarting MPD failed ({status})"
        )),
        Err(err) => Err(format!("{key} is set, but restarting MPD failed: {err}")),
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::host::audio::asound_conf_with;

    #[test]
    fn every_combination_reads_back_from_its_own_conf() {
        for reverb in EFFECTS[0].options {
            for enhance in EFFECTS[1].options {
                for space in EFFECTS[2].options {
                    let fx = Fx::default()
                        .with("reverb", reverb.id)
                        .and_then(|fx| fx.with("enhance", enhance.id))
                        .and_then(|fx| fx.with("space", space.id))
                        .unwrap();
                    assert_eq!(Fx::parse(&asound_conf_with(1, true, fx)), fx);
                    assert_eq!(Fx::parse(&asound_conf_with(1, false, fx)), Fx::default());
                }
            }
        }
        assert_eq!(Fx::parse(""), Fx::default());
        assert!(Fx::default().with("reverb", "swamp").is_none());
        assert!(Fx::default().with("echo", "off").is_none());
    }

    #[test]
    fn the_matrix_widens_the_side_and_never_amplifies() {
        let pick = |space, enhance| {
            Fx::default()
                .with("space", space)
                .and_then(|fx| fx.with("enhance", enhance))
                .unwrap()
        };
        assert_eq!(pick("off", "off").matrix(), None);
        assert_eq!(pick("off", "off").ttable(), None);
        // Enhancer alone: only a level, no cross terms.
        assert!(!pick("off", "full").ttable().unwrap().contains("0.1 "));
        for space in ["wide", "wider"] {
            for enhance in ["off", "light", "full"] {
                let (a, b) = pick(space, enhance).matrix().unwrap();
                assert!(a <= 1.0 && b < 0.0 && a + b > 0.0, "{space} {enhance}");
                assert!((a - b) / (a + b) > 1.4, "the side must come out wider");
            }
        }
        let (_, wide) = pick("wide", "off").matrix().unwrap();
        let (_, wider) = pick("wider", "off").matrix().unwrap();
        assert!(wider < wide);
    }

    #[test]
    fn a_write_replaces_a_dashboard_conf_and_leaves_a_foreign_one() {
        let dir = std::env::temp_dir().join(format!("pidash-fx-{}", std::process::id()));
        std::fs::create_dir_all(&dir).unwrap();
        let conf = dir.join("asound.conf");
        std::fs::write(&conf, asound_conf_with(2, true, Fx::default())).unwrap();
        write(&conf, &[("reverb", "cathedral")]).unwrap();
        write(&conf, &[("space", "wide")]).unwrap();
        write(&conf, &[("reverb", "room")]).unwrap();
        let text = std::fs::read_to_string(&conf).unwrap();
        let fx = Fx::parse(&text);
        assert_eq!((fx.get("reverb"), fx.get("space")), ("room", "wide"));
        assert_eq!(crate::host::audio::pinned_card(&text), Some(2));
        assert!(write(&conf, &[("reverb", "swamp")]).is_err());

        let foreign = "pcm.!default { type hw card 2 }\nslave.pcm \"hw:2,0\"\n";
        std::fs::write(&conf, foreign).unwrap();
        assert!(write(&conf, &[("reverb", "hall")]).is_err());
        assert_eq!(std::fs::read_to_string(&conf).unwrap(), foreign);
        std::fs::remove_dir_all(dir).unwrap();
    }

    #[test]
    fn only_a_ladspa_effect_takes_the_equaliser_and_releasing_keeps_the_widener() {
        let pick = |reverb, enhance, space| {
            Fx::default()
                .with("reverb", reverb)
                .and_then(|fx| fx.with("enhance", enhance))
                .and_then(|fx| fx.with("space", space))
                .unwrap()
        };
        assert!(!pick("off", "off", "off").replaces_equaliser());
        assert!(!pick("off", "off", "wider").replaces_equaliser());
        assert!(pick("room", "off", "off").replaces_equaliser());
        assert!(pick("off", "light", "off").replaces_equaliser());
        // Reverb and enhancer share one PCM, so both can stay on together.
        assert!(pick("hall", "full", "off").replaces_equaliser());

        let dir = std::env::temp_dir().join(format!("pidash-fx-rel-{}", std::process::id()));
        std::fs::create_dir_all(&dir).unwrap();
        let conf = dir.join("asound.conf");
        std::fs::write(
            &conf,
            asound_conf_with(1, true, pick("hall", "full", "wide")),
        )
        .unwrap();
        write(&conf, &[("reverb", "off"), ("enhance", "off")]).unwrap();
        let text = std::fs::read_to_string(&conf).unwrap();
        assert_eq!(Fx::parse(&text), pick("off", "off", "wide"));
        assert_eq!(text, asound_conf_with(1, true, pick("off", "off", "wide")));
        std::fs::remove_dir_all(dir).unwrap();
    }
}
