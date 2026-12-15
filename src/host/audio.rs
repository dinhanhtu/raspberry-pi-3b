// ALSA card inventory and hardware mixer via amixer.
//
// MPD runs a software mixer, so MPD volume and the card's hardware volume are
// independent knobs; both are exposed. Many USB DACs expose no playback control
// at all, which is why every mixer field is an Option.

use std::path::Path;
use std::time::Duration;

use crate::exec;

const PREFERRED: [&str; 6] = [
    "Master",
    "PCM",
    "Speaker",
    "Headphone",
    "Digital",
    "Playback",
];

#[derive(Debug, Clone, Default, PartialEq)]
pub struct Card {
    pub index: u32,
    pub name: String,
    pub usb: bool,
}

impl Card {
    /// The ALSA loopback: AirPlay's way in, never somewhere to play.
    pub fn is_loopback(&self) -> bool {
        self.name.eq_ignore_ascii_case("loopback")
    }
}

#[derive(Debug, Clone, Default)]
pub struct AudioStatus {
    pub cards: Vec<Card>,
    pub default_card: Option<u32>,
    pub control: Option<String>,
    pub level: Option<i64>,
    pub muted: Option<bool>,
}

/// Every registered ALSA card under `root` (normally /proc/asound), flagged
/// with whether it is a USB device.
pub fn cards(root: &Path) -> Vec<Card> {
    let Ok(entries) = std::fs::read_dir(root) else {
        return Vec::new();
    };
    let mut found = Vec::new();
    for entry in entries.flatten() {
        let dir = entry.file_name().to_string_lossy().into_owned();
        let Some(index) = dir
            .strip_prefix("card")
            .and_then(|rest| rest.parse::<u32>().ok())
        else {
            continue;
        };
        let name = std::fs::read_to_string(entry.path().join("id"))
            .map(|v| v.trim().to_string())
            .ok()
            .filter(|v| !v.is_empty())
            .unwrap_or_else(|| format!("card{index}"));
        found.push(Card {
            index,
            name,
            usb: entry.path().join("usbid").exists(),
        });
    }
    found.sort_by_key(|card| card.index);
    found
}

/// Card that ALSA "default" resolves to, as pinned by alsa-pick-output.sh.
pub fn default_card(cards: &[Card], asound_conf: Option<&str>) -> Option<u32> {
    if let Some(pinned) = asound_conf.and_then(pinned_card) {
        return Some(pinned);
    }
    cards
        .iter()
        .find(|card| card.usb)
        .or_else(|| cards.first())
        .map(|card| card.index)
}

/// Extract N from the first `slave.pcm "hw:N"` line.
pub fn pinned_card(conf: &str) -> Option<u32> {
    for line in conf.lines() {
        let line = line.trim();
        if !line.starts_with("slave.pcm") {
            continue;
        }
        let (_, value) = line.split_once(char::is_whitespace).unwrap_or((line, ""));
        let value = value.trim().trim_matches('"');
        if let Some(index) = value.strip_prefix("hw:") {
            if let Some(index) = index.split(',').next().and_then(|v| v.trim().parse().ok()) {
                return Some(index);
            }
        }
    }
    None
}

/// Names from `amixer scontrols` output.
pub fn parse_scontrols(text: &str) -> Vec<String> {
    let mut names = Vec::new();
    for line in text.lines() {
        let line = line.trim();
        let Some(rest) = line.strip_prefix("Simple mixer control '") else {
            continue;
        };
        if let Some((name, _)) = rest.split_once('\'') {
            names.push(name.to_string());
        }
    }
    names
}

pub fn pick_control(names: &[String]) -> Option<String> {
    for wanted in PREFERRED {
        if let Some(found) = names.iter().find(|name| name.as_str() == wanted) {
            return Some(found.clone());
        }
    }
    names.first().cloned()
}

/// Highest `[NN%]` in an `amixer sget` reply, plus whether it says `[off]`.
pub fn parse_sget(text: &str) -> (Option<i64>, bool) {
    let mut level: Option<i64> = None;
    let bytes = text.as_bytes();
    let mut i = 0;
    while i < bytes.len() {
        if bytes[i] == b'[' {
            let mut j = i + 1;
            while j < bytes.len() && bytes[j].is_ascii_digit() {
                j += 1;
            }
            if j > i + 1 && bytes[j.min(bytes.len() - 1)..].starts_with(b"%]") {
                if let Ok(value) = text[i + 1..j].parse::<i64>() {
                    level = Some(level.map_or(value, |old| old.max(value)));
                }
            }
        }
        i += 1;
    }
    (level, text.contains("[off]"))
}

async fn controls(card: u32) -> Vec<String> {
    let out = exec::run(
        &["amixer", "-c", &card.to_string(), "scontrols"],
        Duration::from_secs(3),
    )
    .await;
    if !out.ok() {
        return Vec::new();
    }
    parse_scontrols(&out.text)
}

async fn level(card: u32, control: &str) -> (Option<i64>, Option<bool>) {
    let out = exec::run(
        &["amixer", "-c", &card.to_string(), "sget", control],
        Duration::from_secs(3),
    )
    .await;
    if !out.ok() {
        return (None, None);
    }
    let (level, muted) = parse_sget(&out.text);
    (level, Some(muted))
}

pub async fn status_with(asound_root: &Path, asound_conf: &Path) -> AudioStatus {
    let cards = cards(asound_root);
    let conf = std::fs::read_to_string(asound_conf).ok();
    let default = default_card(&cards, conf.as_deref());
    let mut status = AudioStatus {
        cards,
        default_card: default,
        ..Default::default()
    };
    let Some(card) = default else { return status };
    let Some(control) = pick_control(&controls(card).await) else {
        return status;
    };
    let (level, muted) = level(card, &control).await;
    status.control = Some(control);
    status.level = level;
    status.muted = muted;
    status
}

pub async fn status() -> AudioStatus {
    status_with(Path::new("/proc/asound"), Path::new("/etc/asound.conf")).await
}

async fn sset(level: &str) -> Result<AudioStatus, String> {
    let current = status().await;
    let (Some(card), Some(control)) = (current.default_card, current.control.as_deref()) else {
        return Err("no ALSA playback control on the active card".into());
    };
    let out = exec::run(
        &["amixer", "-c", &card.to_string(), "sset", control, level],
        Duration::from_secs(3),
    )
    .await;
    if !out.ok() {
        return Err(match out.text.trim() {
            "" => "amixer failed".to_string(),
            text => text.to_string(),
        });
    }
    let after = status().await;
    save_from(&after);
    Ok(after)
}

/// The asound.conf that pins `card` as ALSA "default" — the same two blocks
/// /opt/alsa-pick-output.sh writes, so the boot picker and the dashboard's
/// switch cannot produce different files. The effects in force stay.
pub fn asound_conf(card: u32) -> String {
    asound_conf_with(
        card,
        crate::host::tone::installed(),
        crate::host::fx::current(),
    )
}

/// With the equaliser, "default" is a plug over the equaliser's PCM, whose
/// slave is a plug over the card: the card stays the one `slave.pcm "hw:N,0"`
/// line `pinned_card` reads. Without the plugin installed the plain pin is
/// written, because a PCM that cannot open is a silent output.
///
/// A reverb or enhancer replaces the equaliser on the wired card and, by
/// redefining `pidash_eq` (see `deploy/alsa-pi-dash-eq.conf`, which this file is
/// read after), on every Bluetooth speaker: two LADSPA stages cannot be
/// stacked. The widener is a `route` in front of the sink and keeps the
/// equaliser. The first line names the effects that are on. `fx` means nothing
/// without the equaliser.
pub fn asound_conf_with(card: u32, eq: bool, fx: crate::host::fx::Fx) -> String {
    let dir = crate::host::tone::EQ_DIR;
    if !eq {
        return format!(
            "pcm.!default {{ type plug\n  slave.pcm \"hw:{card},0\" }}\nctl.!default {{ type hw\n  card {card} }}\n"
        );
    }
    let plugins = fx.plugins();
    let ttable = fx.ttable();
    // The wired sink, behind the stage; the widener or the level matrix sits
    // between the two plugs (a `route` cannot sit directly behind a stage).
    let card_pcm = match &ttable {
        Some(ttable) => format!(
            "type plug\n  slave.pcm {{ type route\n    slave.pcm \"hw:{card},0\"\n    {ttable} }}"
        ),
        None => format!("type plug\n  slave.pcm \"hw:{card},0\""),
    };
    let wired = match &plugins {
        Some(plugins) => format!("type ladspa\n  slave.pcm \"pidash_card\"\n  {plugins}"),
        None => format!("type equal\n  controls \"{dir}/card.bin\"\n  slave.pcm \"pidash_card\""),
    };
    // A speaker's `pidash_eq:<MAC>` is defined in the conf.d file with the
    // equaliser; it is redefined here only when an effect changes its chain.
    let bluetooth = if plugins.is_none() && ttable.is_none() {
        String::new()
    } else {
        let stage = match &plugins {
            Some(plugins) => format!("type ladspa\n    {}", plugins.replace("\n  ", "\n    ")),
            None => format!(
                "type equal\n    controls {{ @func concat strings [ \"{dir}/bt-\" $MAC \".bin\" ] }}"
            ),
        };
        let rate = crate::host::shape::RATE;
        let speaker = "{ @func concat strings [ \"bluealsa:DEV=\" $MAC \",PROFILE=a2dp\" ] }";
        let sink = match &ttable {
            Some(ttable) => {
                format!(
                    "{{ type plug\n      slave.pcm {{ type route\n        slave.pcm {speaker}\n        {ttable} }}\n      slave.rate {rate} }}"
                )
            }
            None => speaker.to_string(),
        };
        format!(
            "pcm.!pidash_eq {{\n  @args [ MAC ]\n  @args.MAC {{ type string }}\n  type plug\n  slave.pcm {{\n    {stage}\n    slave.pcm {sink}\n  }}\n}}\n"
        )
    };
    format!(
        "{header}pcm.!default {{ type plug\n  slave.pcm \"pidash_eq_card\" }}\n\
         pcm.pidash_eq_card {{ {wired} }}\n\
         ctl.pidash_eq_card {{ type equal\n  controls \"{dir}/card.bin\" }}\n\
         pcm.pidash_card {{ {card_pcm} }}\n\
         ctl.!default {{ type hw\n  card {card} }}\n{bluetooth}",
        header = fx.header()
    )
}

/// Bring the conf this dashboard wrote earlier up to the shape the installed
/// plugins call for (the equaliser added, or gone). Only the exact other shape
/// is rewritten: a hand-written config is left alone.
pub fn refresh_conf(conf: &Path) {
    let eq = crate::host::tone::installed();
    let Ok(text) = std::fs::read_to_string(conf) else {
        return;
    };
    let Some(card) = pinned_card(&text) else {
        return;
    };
    let fx = crate::host::fx::Fx::parse(&text);
    let current = asound_conf_with(card, eq, fx);
    // Effects wrote a speaker chain without a fixed rate until now, and ALSA
    // cannot open that one: heal exactly that shape.
    let without_rate = current.replace(
        &format!("\n      slave.rate {}", crate::host::shape::RATE),
        "",
    );
    if text == asound_conf_with(card, !eq, fx) || text == without_rate {
        let _ = std::fs::write(conf, current);
    }
}

/// The card to pin when the configured one is gone: a USB DAC, else the
/// lowest-index card that is not the ALSA loopback (the Pi's own jack is card
/// 0, and it is always there).
pub fn fallback_card(cards: &[Card]) -> Option<u32> {
    cards
        .iter()
        .find(|card| card.usb)
        .or_else(|| cards.iter().find(|card| !card.is_loopback()))
        .map(|card| card.index)
}

/// Re-pin ALSA "default" when the card it names is no longer on the bus, and
/// report the card it moved to (`None` when the pin is fine or nothing else is
/// available). A USB DAC can vanish mid-session — brown-out, cable, switch-off
/// — and every player then fails at once with "cannot get card index".
///
/// Only the dashboard's own `asound.conf` (one `slave.pcm "hw:N,0"`) or a
/// missing one is rewritten: a hand-written config is left alone.
pub fn repair_default(root: &Path, conf: &Path) -> Option<u32> {
    let cards = cards(root);
    let text = std::fs::read_to_string(conf).unwrap_or_default();
    let pinned = pinned_card(&text);
    match pinned {
        // The card is there and plays: nothing to do. The loopback is not a
        // place to play (card numbers shuffle between boots, and a pin that
        // was the jack can land on it), so a pin on it is as broken as a gap.
        Some(index)
            if cards
                .iter()
                .any(|card| card.index == index && !card.is_loopback()) =>
        {
            return None;
        }
        // Ours, and broken.
        Some(_) => {}
        // No config at all: ours to write. Anything else is someone's own
        // routing, not a stale pin.
        None if text.trim().is_empty() => {}
        None => return None,
    }
    let target = fallback_card(&cards)?;
    if Some(target) == pinned {
        return None;
    }
    std::fs::write(conf, asound_conf(target)).ok()?;
    Some(target)
}

/// Where each card's mixer is remembered between boots.
pub const CARD_STATE: &str = "/var/lib/pi-dash/card.conf";

/// One card's mixer, keyed by the card's ALSA id rather than its index: a DAC
/// plugged in ahead of the jack renumbers everything, and the jack must still
/// find its own setting.
#[derive(Debug, Clone, PartialEq)]
pub struct Mixer {
    pub id: String,
    pub control: String,
    pub level: i64,
    pub muted: bool,
}

impl Mixer {
    fn line(&self) -> String {
        format!(
            "{}\t{}\t{}\t{}",
            self.id,
            self.control,
            self.level,
            u8::from(self.muted)
        )
    }
}

/// `id \t control \t level \t muted` per line; a malformed line is skipped.
pub fn parse_state(text: &str) -> Vec<Mixer> {
    let mut mixers: Vec<Mixer> = Vec::new();
    for line in text.lines() {
        let mut fields = line.split('\t');
        let (Some(id), Some(control), Some(level), Some(muted)) =
            (fields.next(), fields.next(), fields.next(), fields.next())
        else {
            continue;
        };
        let (Ok(level), Ok(muted)) = (level.trim().parse::<i64>(), muted.trim().parse::<u8>())
        else {
            continue;
        };
        if id.trim().is_empty() || control.trim().is_empty() {
            continue;
        }
        let mixer = Mixer {
            id: id.trim().to_string(),
            control: control.trim().to_string(),
            level,
            muted: muted != 0,
        };
        match mixers
            .iter_mut()
            .find(|known| known.id == mixer.id && known.control == mixer.control)
        {
            Some(known) => *known = mixer,
            None => mixers.push(mixer),
        }
    }
    mixers
}

pub fn render_state(mixers: &[Mixer]) -> String {
    mixers.iter().map(|mixer| mixer.line() + "\n").collect()
}

/// The setting the wired output should carry: whatever this card was left at,
/// or — its first sight — full and unmuted. A fresh Pi jack boots about 32 dB
/// down, which is silence next to a Bluetooth speaker, and a DAC's own mixer
/// can be anywhere on the dial.
pub fn wanted(saved: &[Mixer], card: &Card, control: &str) -> Mixer {
    saved
        .iter()
        .find(|mixer| mixer.id == card.name && mixer.control == control)
        .cloned()
        .unwrap_or_else(|| Mixer {
            id: card.name.clone(),
            control: control.to_string(),
            level: 100,
            muted: false,
        })
}

fn scontrols_sync(card: u32) -> Vec<String> {
    let Ok(out) = std::process::Command::new("amixer")
        .args(["-c", &card.to_string(), "scontrols"])
        .output()
    else {
        return Vec::new();
    };
    parse_scontrols(&String::from_utf8_lossy(&out.stdout))
}

/// Best effort: an `amixer` that cannot run leaves the card as it was.
fn apply_mixer(card: u32, mixer: &Mixer) {
    let index = card.to_string();
    let run = |args: &[&str]| {
        std::process::Command::new("amixer")
            .args(["-c", index.as_str()])
            .args(args)
            .output()
            .is_ok_and(|out| out.status.success())
    };
    let level = format!("{}%", mixer.level.clamp(0, 100));
    run(&["sset", mixer.control.as_str(), level.as_str()]);
    run(&[
        "sset",
        mixer.control.as_str(),
        if mixer.muted { "mute" } else { "unmute" },
    ]);
}

/// Put the wired output at its remembered setting (full the first time) and
/// save where it stands. Called at boot, after a re-pin and after a card
/// switch: each of those hands the stage a card whose mixer nobody has set,
/// and the stage level is the volume the reader controls.
pub fn open_up(state: &Path, root: &Path, conf: &Path) {
    let cards = cards(root);
    let text = std::fs::read_to_string(conf).unwrap_or_default();
    let Some(index) = default_card(&cards, Some(&text)) else {
        return;
    };
    let Some(card) = cards.iter().find(|card| card.index == index) else {
        return;
    };
    let Some(control) = pick_control(&scontrols_sync(index)) else {
        return;
    };
    let saved = std::fs::read_to_string(state)
        .map(|text| parse_state(&text))
        .unwrap_or_default();
    let mixer = wanted(&saved, card, &control);
    apply_mixer(index, &mixer);
    remember(state, &mixer);
}

/// Save one mixer as this card's setting, replacing its older line.
fn remember(state: &Path, mixer: &Mixer) {
    let mut saved = std::fs::read_to_string(state)
        .map(|text| parse_state(&text))
        .unwrap_or_default();
    match saved
        .iter_mut()
        .find(|known| known.id == mixer.id && known.control == mixer.control)
    {
        Some(known) => *known = mixer.clone(),
        None => saved.push(mixer.clone()),
    }
    if let Some(parent) = state.parent() {
        std::fs::create_dir_all(parent).ok();
    }
    std::fs::write(state, render_state(&saved)).ok();
}

/// The live machine's paths, for the boot, re-pin and card-switch callers.
pub fn open_up_default() {
    open_up(
        Path::new(CARD_STATE),
        Path::new("/proc/asound"),
        Path::new("/etc/asound.conf"),
    );
}

/// After a panel set: the level just applied is what this card keeps.
fn save_from(status: &AudioStatus) {
    let (Some(index), Some(control), Some(level), Some(muted)) = (
        status.default_card,
        status.control.as_deref(),
        status.level,
        status.muted,
    ) else {
        return;
    };
    let cards = cards(Path::new("/proc/asound"));
    let Some(card) = cards.iter().find(|card| card.index == index) else {
        return;
    };
    remember(
        Path::new(CARD_STATE),
        &Mixer {
            id: card.name.clone(),
            control: control.to_string(),
            level,
            muted,
        },
    );
}

/// Point ALSA "default" at `card`. The player no longer holds the card itself —
/// its output goes through the delay stage — so only that stage has to reopen
/// its device; MPD keeps playing, and the other outputs are not disturbed.
/// The card must exist: a stale index from an open phone tab must not write a
/// config no player can open.
pub async fn set_output_card(card: u32) -> Result<AudioStatus, String> {
    let current = status().await;
    if !current.cards.iter().any(|known| known.index == card) {
        return Err(format!("card {card} is not present"));
    }
    std::fs::write("/etc/asound.conf", asound_conf(card)).map_err(|err| err.to_string())?;
    open_up_default();
    crate::host::shape::restart();
    Ok(status().await)
}

pub async fn set_level(level: i64) -> Result<AudioStatus, String> {
    sset(&format!("{}%", level.clamp(0, 100))).await
}

pub async fn set_muted(muted: bool) -> Result<AudioStatus, String> {
    sset(if muted { "mute" } else { "unmute" }).await
}

/// One Bluetooth link's own volume, as bluealsa exposes it. The control is
/// created when the A2DP transport opens and removed when it closes, so this
/// list is exactly "the speakers playing right now".
pub struct BtControl {
    pub name: String,
    pub level: Option<i64>,
}

pub async fn bt_controls() -> Vec<BtControl> {
    let out = exec::run(
        &["amixer", "-D", "bluealsa", "scontrols"],
        Duration::from_secs(3),
    )
    .await;
    if !out.ok() {
        return Vec::new();
    }
    let mut controls = Vec::new();
    for name in parse_scontrols(&out.text) {
        let get = exec::run(
            &["amixer", "-D", "bluealsa", "sget", &name],
            Duration::from_secs(3),
        )
        .await;
        let level = if get.ok() {
            parse_sget(&get.text).0
        } else {
            None
        };
        controls.push(BtControl { name, level });
    }
    controls
}

/// Set one speaker's level over AVRCP. The name is matched against the
/// controls that exist now, so a stale phone tab cannot pass any argument it
/// likes to amixer.
pub async fn set_bt_level(name: &str, level: i64) -> Result<(), String> {
    if !bt_controls()
        .await
        .iter()
        .any(|control| control.name == name)
    {
        return Err(format!("no Bluetooth output named {name}"));
    }
    let value = format!("{}%", level.clamp(0, 100));
    let out = exec::run(
        &["amixer", "-D", "bluealsa", "sset", name, &value],
        Duration::from_secs(3),
    )
    .await;
    if !out.ok() {
        return Err(match out.text.trim() {
            "" => "amixer failed".to_string(),
            text => text.to_string(),
        });
    }
    Ok(())
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::host::fx::Fx;

    #[test]
    fn an_effect_conf_pins_the_card_and_only_a_ladspa_effect_replaces_the_equaliser() {
        let on = |reverb, enhance, space| {
            Fx::default()
                .with("reverb", reverb)
                .and_then(|fx| fx.with("enhance", enhance))
                .and_then(|fx| fx.with("space", space))
                .unwrap()
        };
        let hall = asound_conf_with(1, true, on("hall", "off", "off"));
        assert_eq!(pinned_card(&hall), Some(1));
        assert!(hall.starts_with("# pi-dash fx: reverb=hall\n"));
        assert!(hall.contains("label PlateX2") && !hall.contains("SpiceX2"));
        assert!(hall.contains("pcm.pidash_eq_card { type ladspa"));
        assert!(hall.contains("pcm.!pidash_eq {") && !hall.contains("type route"));

        // Both plugins in one list; the equaliser is gone.
        let both = asound_conf_with(1, true, on("room", "full", "off"));
        assert!(both.contains("label SpiceX2") && both.contains("label PlateX2"));
        assert!(
            both.contains("type route"),
            "the enhancer needs its headroom"
        );

        // Spatial alone keeps the equaliser, on the wired card and each speaker.
        let wide = asound_conf_with(1, true, on("off", "off", "wide"));
        assert_eq!(pinned_card(&wide), Some(1));
        assert!(wide.contains("pcm.pidash_eq_card { type equal"));
        assert!(wide.contains("pcm.!pidash_eq {") && wide.contains("type equal"));
        assert_eq!(wide.matches("type route").count(), 2);
        assert!(wide.contains("slave.pcm \"hw:1,0\""));
        // A route in front of BlueALSA needs its rate fixed, or ALSA aborts
        // opening the speaker and the router plays wired-only.
        assert!(wide.contains("slave.rate 44100"));

        // Off is the plain equalised form, with no header and no override.
        let off = asound_conf_with(1, true, Fx::default());
        assert!(!off.contains("PlateX2") && !off.contains("pidash_eq {") && !off.contains("route"));
        // Without the plugins there are no effects either.
        assert_eq!(
            asound_conf_with(1, false, on("hall", "full", "wider")),
            asound_conf_with(1, false, Fx::default())
        );
    }

    #[test]
    fn parses_pinned_card() {
        assert_eq!(
            pinned_card("pcm.!default {\n    type hw\n    slave.pcm \"hw:1\"\n}\n"),
            Some(1)
        );
        assert_eq!(pinned_card("slave.pcm hw:2\n"), Some(2));
        assert_eq!(pinned_card("pcm.!default { type hw }"), None);
    }

    #[test]
    fn writes_a_conf_its_own_parser_reads_back() {
        assert_eq!(pinned_card(&asound_conf(2)), Some(2));
        assert_eq!(pinned_card(&asound_conf(0)), Some(0));
        assert!(asound_conf(2).contains("ctl.!default"));
    }

    #[test]
    fn the_equalised_conf_still_pins_one_card_and_the_plain_one_has_no_equaliser() {
        let eq = asound_conf_with(1, true, Fx::default());
        assert_eq!(pinned_card(&eq), Some(1));
        assert!(eq.contains("type equal"));
        assert!(eq.contains("pcm.!default { type plug\n  slave.pcm \"pidash_eq_card\" }"));
        assert!(eq.contains("ctl.!default { type hw\n  card 1 }"));
        let plain = asound_conf_with(1, false, Fx::default());
        assert_eq!(pinned_card(&plain), Some(1));
        assert!(!plain.contains("equal"));
    }

    #[test]
    fn preferences_beat_inventory_order() {
        let names = vec!["Mic".to_string(), "PCM".to_string(), "Master".to_string()];
        assert_eq!(pick_control(&names).as_deref(), Some("Master"));
        let names = vec!["Mic".to_string(), "Playback".to_string()];
        assert_eq!(pick_control(&names).as_deref(), Some("Playback"));
        let names = vec!["Mic".to_string()];
        assert_eq!(pick_control(&names).as_deref(), Some("Mic"));
        assert_eq!(pick_control(&[]), None);
    }

    #[test]
    fn scontrols_names_only() {
        let text = "Simple mixer control 'Master',0\nSimple mixer control 'Capture',1\nnoise\n";
        assert_eq!(parse_scontrols(text), vec!["Master", "Capture"]);
    }

    #[test]
    fn sget_takes_the_loudest_channel_and_sees_mute() {
        let text = "Simple mixer control 'PCM',0\n  Front Left: Playback 47 [74%] [-9.00dB] [on]\n  Front Right: Playback 41 [64%] [-13.00dB] [on]\n";
        assert_eq!(parse_sget(text), (Some(74), false));
        let muted = "  Mono: Playback 0 [0%] [-60.00dB] [off]\n";
        assert_eq!(parse_sget(muted), (Some(0), true));
        assert_eq!(parse_sget("nothing"), (None, false));
    }

    #[test]
    fn card_inventory_flags_usb() {
        let root = std::env::temp_dir().join(format!("pidash-cards-{}", std::process::id()));
        let usb = root.join("card1");
        std::fs::create_dir_all(&usb).unwrap();
        std::fs::write(usb.join("id"), "DAC\n").unwrap();
        std::fs::write(usb.join("usbid"), "1234:5678\n").unwrap();
        let onboard = root.join("card0");
        std::fs::create_dir_all(&onboard).unwrap();
        let found = cards(&root);
        std::fs::remove_dir_all(&root).ok();
        assert_eq!(found.len(), 2);
        assert_eq!(found[0].index, 0);
        assert_eq!(found[0].name, "card0");
        assert!(!found[0].usb);
        assert_eq!(found[1].name, "DAC");
        assert!(found[1].usb);
    }

    #[test]
    fn default_card_prefers_pin_then_usb_then_first() {
        let cards = vec![
            Card {
                index: 0,
                name: "bcm2835".into(),
                usb: false,
            },
            Card {
                index: 1,
                name: "DAC".into(),
                usb: true,
            },
        ];
        assert_eq!(default_card(&cards, None), Some(1));
        assert_eq!(default_card(&cards, Some("slave.pcm \"hw:0\"")), Some(0));
        assert_eq!(default_card(&cards[..1], None), Some(0));
        assert_eq!(default_card(&[], None), None);
    }

    /// A card directory as /proc/asound shows it: `id`, and `usbid` only for
    /// USB devices.
    fn card_dir(root: &Path, index: u32, name: &str, usb: bool) {
        let dir = root.join(format!("card{index}"));
        std::fs::create_dir_all(&dir).expect("card dir");
        std::fs::write(dir.join("id"), format!("{name}\n")).expect("card id");
        if usb {
            std::fs::write(dir.join("usbid"), "").expect("usbid");
        }
    }

    fn scratch(name: &str) -> std::path::PathBuf {
        let root = std::env::temp_dir().join(format!("pi-dash-{name}"));
        let _ = std::fs::remove_dir_all(&root);
        std::fs::create_dir_all(&root).expect("scratch dir");
        root
    }

    #[test]
    fn a_usb_dac_wins_and_the_loopback_never_does() {
        let root = scratch("fallback-card");
        card_dir(&root, 0, "Headphones", false);
        card_dir(&root, 2, "BTR5", true);
        card_dir(&root, 3, "Loopback", false);
        assert_eq!(fallback_card(&cards(&root)), Some(2));
        // No DAC on the bus: the Pi's own jack, not the loopback card.
        std::fs::remove_dir_all(root.join("card2")).expect("unplug");
        assert_eq!(fallback_card(&cards(&root)), Some(0));
        // Nothing but a loopback: no card to fall back to.
        std::fs::remove_dir_all(root.join("card0")).expect("unplug");
        assert_eq!(fallback_card(&cards(&root)), None);
        let _ = std::fs::remove_dir_all(&root);
    }

    #[test]
    fn mixer_state_survives_a_round_trip_and_skips_rubbish() {
        let saved = vec![
            Mixer {
                id: "Headphones".into(),
                control: "PCM".into(),
                level: 100,
                muted: false,
            },
            Mixer {
                id: "BTR5".into(),
                control: "PCM".into(),
                level: 40,
                muted: true,
            },
        ];
        assert_eq!(parse_state(&render_state(&saved)), saved);
        // A line from an older version, or half-written, is not a setting.
        let text = "Headphones\tPCM\t35\t0\nnot-a-line\n\tPCM\t10\t0\nCard\tPCM\tten\t0\n";
        assert_eq!(
            parse_state(text),
            vec![Mixer {
                id: "Headphones".into(),
                control: "PCM".into(),
                level: 35,
                muted: false,
            }]
        );
        // The last line for a card wins: the file is rewritten in place.
        assert_eq!(parse_state("A\tPCM\t10\t0\nA\tPCM\t90\t1\n")[0].level, 90);
    }

    #[test]
    fn a_fresh_card_comes_up_full_and_a_known_one_keeps_its_own_level() {
        let jack = Card {
            index: 1,
            name: "Headphones".into(),
            usb: false,
        };
        // Never seen: the stage level is the volume, so the card sits at full.
        let fresh = wanted(&[], &jack, "PCM");
        assert_eq!((fresh.level, fresh.muted), (100, false));
        assert_eq!(fresh.id, "Headphones");
        // Seen before, at another index: its own setting is restored.
        let saved = parse_state("Headphones\tPCM\t42\t1\n");
        let known = wanted(&saved, &jack, "PCM");
        assert_eq!((known.level, known.muted), (42, true));
        // Another card's setting is not borrowed.
        let other = parse_state("BTR5\tPCM\t42\t1\n");
        assert_eq!(wanted(&other, &jack, "PCM").level, 100);
        // Nor is another control's on the same card.
        let wrong_control = parse_state("Headphones\tMaster\t20\t0\n");
        assert_eq!(wanted(&wrong_control, &jack, "PCM").level, 100);
    }

    #[test]
    fn a_pinned_card_that_is_gone_is_repaired_to_the_jack() {
        let root = scratch("repair-default");
        card_dir(&root, 0, "Headphones", false);
        card_dir(&root, 2, "BTR5", true);
        card_dir(&root, 3, "Loopback", false);
        let conf = root.join("asound.conf");
        std::fs::write(&conf, asound_conf(2)).expect("conf");
        // The DAC is still there: the pin is right, nothing changes.
        assert_eq!(repair_default(&root, &conf), None);

        // It drops off the bus: the jack takes over, and the file follows.
        std::fs::remove_dir_all(root.join("card2")).expect("unplug");
        assert_eq!(repair_default(&root, &conf), Some(0));
        let text = std::fs::read_to_string(&conf).expect("conf");
        assert_eq!(pinned_card(&text), Some(0));
        // Second call is a no-op, not a rewrite loop.
        assert_eq!(repair_default(&root, &conf), None);
        let _ = std::fs::remove_dir_all(&root);
    }

    #[test]
    fn a_pin_that_lands_on_the_loopback_moves_to_the_jack() {
        let root = scratch("pin-on-loopback");
        card_dir(&root, 0, "Loopback", false);
        card_dir(&root, 1, "Headphones", false);
        let conf = root.join("asound.conf");
        // Card numbers shuffled: the index that was the jack is now the loopback.
        std::fs::write(&conf, asound_conf(0)).expect("conf");
        assert_eq!(repair_default(&root, &conf), Some(1));
        assert_eq!(
            pinned_card(&std::fs::read_to_string(&conf).expect("conf")),
            Some(1)
        );
        let _ = std::fs::remove_dir_all(&root);
    }

    #[test]
    fn a_foreign_or_absent_asound_conf_is_handled() {
        let root = scratch("foreign-default");
        card_dir(&root, 0, "Headphones", false);
        let conf = root.join("asound.conf");
        // Someone's own routing is not a stale pin: leave it.
        let own = "pcm.!default { type plug\n  slave.pcm \"hw:0,0\" }\n";
        std::fs::write(&conf, own).expect("conf");
        assert_eq!(repair_default(&root, &conf), None);
        assert_eq!(std::fs::read_to_string(&conf).expect("conf"), own);

        // No config at all is ours to write.
        std::fs::remove_file(&conf).expect("drop conf");
        assert_eq!(repair_default(&root, &conf), Some(0));
        assert_eq!(
            pinned_card(&std::fs::read_to_string(&conf).expect("conf")),
            Some(0)
        );
        let _ = std::fs::remove_dir_all(&root);
    }
}
