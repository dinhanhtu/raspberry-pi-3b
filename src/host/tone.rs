// Sound profiles and per-output tone, through ALSA's ten-band equaliser.
//
// No sound server runs on the Pi, so the equaliser is the `equal` ALSA plugin
// (libasound2-plugin-equal, which drives the CAPS `Eq10` LADSPA plugin) sitting
// in front of each output: the wired card in `asound.conf`, and one per
// Bluetooth speaker through the `pidash_eq:<mac>` PCM that
// `deploy/alsa-pi-dash-eq.conf` defines. Every instance keeps its ten band
// gains in a small file the plugin maps, so a change here moves the sound of a
// player that is already running - nothing reopens.
//
// A profile is one curve for every output; each output then adds its own trim
// on top, which is how one Bluetooth speaker that is thin or boomy is corrected
// without touching the others. There are three trims: "bass" is the sub bass
// (31 and 63 Hz), "treble" the super treble (16 kHz), and "mid" the span between
// them (250 Hz to 4 kHz in full, 125 Hz and 8 kHz at half weight so it joins
// its neighbours without a step).

use std::collections::BTreeMap;
use std::io::Write;
use std::os::unix::fs::PermissionsExt;
use std::path::{Path, PathBuf};
use std::process::{Command, Stdio};
use std::sync::{Mutex, OnceLock};

/// Where the equaliser instances keep their band gains. The plugin runs inside
/// whichever process plays (MPD, `aplay`), so the files are world-readable.
pub const EQ_DIR: &str = "/var/lib/pi-dash/eq";

/// The key of the wired card's trims; a speaker's key is its sink label.
pub const CARD: &str = "card";

/// The largest trim, in dB either way.
pub const TRIM_MAX: i8 = 10;

/// The plugin's control names, lowest band first.
const BANDS: [&str; 10] = [
    "00. 31 Hz",
    "01. 63 Hz",
    "02. 125 Hz",
    "03. 250 Hz",
    "04. 500 Hz",
    "05. 1 kHz",
    "06. 2 kHz",
    "07. 4 kHz",
    "08. 8 kHz",
    "09. 16 kHz",
];

/// The control value that leaves a band alone, and how many dB one step is,
/// measured against the plugin (a value of 66 is about +3.5 dB, not flat).
const UNITY: f32 = 62.0;
const DB_PER_STEP: f32 = 0.72;

/// How strongly each band follows the sub-bass, mid and super-treble trims. The
/// ends move only their own bands: a band of the EQ is about an octave wide, so
/// its own neighbours already feel the skirt. The mid trim's outer bands are at
/// half so a mid cut does not leave a notch beside an untouched bass.
const BASS: [f32; 10] = [1.0, 1.0, 0.0, 0.0, 0.0, 0.0, 0.0, 0.0, 0.0, 0.0];
const MID: [f32; 10] = [0.0, 0.0, 0.5, 1.0, 1.0, 1.0, 1.0, 1.0, 0.5, 0.0];
const TREBLE: [f32; 10] = [0.0, 0.0, 0.0, 0.0, 0.0, 0.0, 0.0, 0.0, 0.0, 1.0];

#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub enum Profile {
    #[default]
    Music,
    Movie,
    Night,
}

impl Profile {
    pub const ALL: [Profile; 3] = [Profile::Music, Profile::Movie, Profile::Night];

    pub fn id(self) -> &'static str {
        match self {
            Profile::Music => "music",
            Profile::Movie => "movie",
            Profile::Night => "night",
        }
    }

    pub fn label(self) -> &'static str {
        match self {
            Profile::Music => "Music",
            Profile::Movie => "Movie",
            Profile::Night => "Night",
        }
    }

    pub fn from_id(id: &str) -> Option<Profile> {
        Profile::ALL.into_iter().find(|profile| profile.id() == id)
    }

    /// The profile's shape in dB per band, 31 Hz to 16 kHz.
    fn curve(self) -> [f32; 10] {
        match self {
            // Full range, a little warmth and air.
            Profile::Music => [3.0, 3.0, 2.0, 0.0, 0.0, 0.0, 1.0, 2.0, 3.0, 2.0],
            // Weight for explosions, presence for speech.
            Profile::Movie => [5.0, 5.0, 3.0, 1.0, 0.0, 0.0, 2.0, 3.0, 1.0, 0.0],
            // Rolled off at both ends, gentle at low volume.
            Profile::Night => [-4.0, -3.0, -1.0, 0.0, 0.0, 0.0, 0.0, -2.0, -3.0, -5.0],
        }
    }
}

/// One output's sub-bass (`bass`), `mid` and super-treble (`treble`) trim, in dB.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub struct Trim {
    pub bass: i8,
    pub mid: i8,
    pub treble: i8,
}

/// A request to move some of an output's trims; `None` leaves that one alone.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub struct TrimChange {
    pub bass: Option<i8>,
    pub mid: Option<i8>,
    pub treble: Option<i8>,
}

/// The gain of every band for a profile and a trim, in dB. The curve is shifted
/// down until its loudest band is at or below 0 dB: the plugin has no limiter,
/// so a net boost would clip loud music.
pub fn gains(profile: Profile, trim: Trim) -> [f32; 10] {
    let mut gains = profile.curve();
    for (band, gain) in gains.iter_mut().enumerate() {
        *gain += f32::from(trim.bass) * BASS[band]
            + f32::from(trim.mid) * MID[band]
            + f32::from(trim.treble) * TREBLE[band];
    }
    let peak = gains.iter().copied().fold(f32::MIN, f32::max).max(0.0);
    for gain in &mut gains {
        *gain -= peak;
    }
    gains
}

/// The plugin's 0-100 control value for a gain in dB.
fn control_value(db: f32) -> u8 {
    (UNITY + db / DB_PER_STEP).round().clamp(0.0, 100.0) as u8
}

/// `amixer -s` input that sets all ten bands.
fn script(profile: Profile, trim: Trim) -> String {
    let mut text = String::new();
    for (name, db) in BANDS.iter().zip(gains(profile, trim)) {
        text.push_str(&format!("sset '{name}' {}%\n", control_value(db)));
    }
    text
}

/// Whether the plugin is on the machine. Without it `asound.conf` must not
/// route "default" through it: a PCM that cannot open is a silent output.
pub fn installed() -> bool {
    Path::new("/usr/lib/ladspa/caps.so").exists()
        && Path::new("/usr/share/alsa/alsa.conf.d/equal.conf").exists()
}

/// One equaliser instance the dashboard drives.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Output {
    pub key: String,
    ctl: String,
    file: PathBuf,
}

impl Output {
    pub fn card() -> Output {
        Output {
            key: CARD.to_string(),
            ctl: "pidash_eq_card".to_string(),
            file: Path::new(EQ_DIR).join("card.bin"),
        }
    }

    /// A Bluetooth speaker, by the label its panel shows and its MAC.
    pub fn speaker(label: &str, mac: &str) -> Output {
        Output {
            key: label.to_string(),
            ctl: format!("pidash_eq:{mac}"),
            file: Path::new(EQ_DIR).join(format!("bt-{mac}.bin")),
        }
    }
}

/// Set an instance's bands. Opening the control creates its file, which is then
/// opened up so MPD (its own user) can map it.
fn apply(output: &Output, profile: Profile, trim: Trim) -> Result<(), String> {
    if let Some(dir) = output.file.parent() {
        let _ = std::fs::create_dir_all(dir);
    }
    let mut child = Command::new("amixer")
        .args(["-q", "-D", &output.ctl, "-s"])
        .stdin(Stdio::piped())
        .stdout(Stdio::null())
        .stderr(Stdio::piped())
        .spawn()
        .map_err(|err| format!("amixer: {err}"))?;
    if let Some(mut stdin) = child.stdin.take() {
        let _ = stdin.write_all(script(profile, trim).as_bytes());
    }
    let done = child
        .wait_with_output()
        .map_err(|err| format!("amixer: {err}"))?;
    let _ = std::fs::set_permissions(&output.file, std::fs::Permissions::from_mode(0o666));
    if done.status.success() {
        Ok(())
    } else {
        Err(format!(
            "{}: {}",
            output.ctl,
            String::from_utf8_lossy(&done.stderr).trim()
        ))
    }
}

struct Inner {
    profile: Profile,
    trims: BTreeMap<String, Trim>,
    outputs: Vec<Output>,
    file: PathBuf,
}

static INNER: OnceLock<Mutex<Inner>> = OnceLock::new();

/// `trim<TAB>key<TAB>bass<TAB>treble<TAB>mid` per output (the mid column came
/// last so a file written before it still reads). The profile is not saved: the
/// Pi starts on Music every time, and the trims are the speaker corrections
/// that outlast a reboot.
pub fn render(trims: &BTreeMap<String, Trim>) -> String {
    let mut text = String::new();
    for (key, trim) in trims {
        text.push_str(&format!(
            "trim\t{key}\t{}\t{}\t{}\n",
            trim.bass, trim.treble, trim.mid
        ));
    }
    text
}

/// Unknown or malformed lines are dropped, as the other knob files do - a
/// `profile` line left by an older file included.
pub fn parse(text: &str) -> BTreeMap<String, Trim> {
    let mut trims = BTreeMap::new();
    for line in text.lines() {
        let mut parts = line.split('\t');
        if parts.next() == Some("trim") {
            let key = parts.next().map(str::trim).unwrap_or_default();
            let bass = parts.next().and_then(|v| v.trim().parse::<i8>().ok());
            let treble = parts.next().and_then(|v| v.trim().parse::<i8>().ok());
            let mid = parts
                .next()
                .and_then(|v| v.trim().parse::<i8>().ok())
                .unwrap_or_default();
            if let (false, Some(bass), Some(treble)) = (key.is_empty(), bass, treble) {
                trims.insert(
                    key.to_string(),
                    Trim {
                        bass: bass.clamp(-TRIM_MAX, TRIM_MAX),
                        mid: mid.clamp(-TRIM_MAX, TRIM_MAX),
                        treble: treble.clamp(-TRIM_MAX, TRIM_MAX),
                    },
                );
            }
        }
    }
    trims
}

/// Load the saved trims, and put every output's bands on the Music profile with
/// them. Run before the player starts, so the first note is already shaped.
pub fn start(file: &Path, outputs: Vec<Output>) {
    let profile = Profile::default();
    let mut trims = std::fs::read_to_string(file)
        .map(|text| parse(&text))
        .unwrap_or_default();
    trims.retain(|key, _| outputs.iter().any(|output| &output.key == key));
    if installed() {
        for output in &outputs {
            let trim = trims.get(&output.key).copied().unwrap_or_default();
            if let Err(err) = apply(output, profile, trim) {
                eprintln!("tone: {err}");
            }
        }
    }
    let _ = INNER.set(Mutex::new(Inner {
        profile,
        trims,
        outputs,
        file: file.to_path_buf(),
    }));
}

/// What the panel shows.
#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct Snapshot {
    pub installed: bool,
    pub profile: Profile,
    pub trims: Vec<(String, Trim)>,
    pub fx: crate::host::fx::Fx,
}

pub fn snapshot() -> Snapshot {
    let Some(inner) = INNER.get() else {
        return Snapshot::default();
    };
    let inner = inner.lock().expect("tone lock");
    Snapshot {
        installed: installed(),
        profile: inner.profile,
        trims: inner
            .outputs
            .iter()
            .map(|output| {
                (
                    output.key.clone(),
                    inner.trims.get(&output.key).copied().unwrap_or_default(),
                )
            })
            .collect(),
        fx: crate::host::fx::current(),
    }
}

fn save(inner: &Inner) -> Result<(), String> {
    if let Some(parent) = inner.file.parent() {
        let _ = std::fs::create_dir_all(parent);
    }
    std::fs::write(&inner.file, render(&inner.trims))
        .map_err(|err| format!("{}: {err}", inner.file.display()))
}

fn ready() -> Result<&'static Mutex<Inner>, String> {
    if !installed() {
        return Err("tone needs libasound2-plugin-equal on the Pi".to_string());
    }
    INNER
        .get()
        .ok_or_else(|| "the tone controls have not started".to_string())
}

/// Switch every output to a profile. A reverb or enhancer would bypass it, so
/// choosing a profile turns them off.
pub fn set_profile(profile: Profile) -> Result<(), String> {
    {
        let mut inner = ready()?.lock().expect("tone lock");
        inner.profile = profile;
        save(&inner)?;
        for output in &inner.outputs {
            let trim = inner.trims.get(&output.key).copied().unwrap_or_default();
            apply(output, profile, trim)?;
        }
    }
    crate::host::fx::release_equaliser()
}

/// Move some of one output's trims. Like a profile, it turns off a reverb or
/// enhancer that would bypass it.
pub fn set_trim(key: &str, change: TrimChange) -> Result<(), String> {
    {
        let mut inner = ready()?.lock().expect("tone lock");
        let Some(output) = inner
            .outputs
            .iter()
            .find(|output| output.key == key)
            .cloned()
        else {
            return Err(format!("no output named {key:?}"));
        };
        let mut trim = inner.trims.get(key).copied().unwrap_or_default();
        if let Some(bass) = change.bass {
            trim.bass = bass.clamp(-TRIM_MAX, TRIM_MAX);
        }
        if let Some(mid) = change.mid {
            trim.mid = mid.clamp(-TRIM_MAX, TRIM_MAX);
        }
        if let Some(treble) = change.treble {
            trim.treble = treble.clamp(-TRIM_MAX, TRIM_MAX);
        }
        inner.trims.insert(key.to_string(), trim);
        save(&inner)?;
        apply(&output, inner.profile, trim)?;
    }
    crate::host::fx::release_equaliser()
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn no_profile_ever_boosts_a_band() {
        for profile in Profile::ALL {
            for bass in [-TRIM_MAX, 0, TRIM_MAX] {
                for treble in [-TRIM_MAX, 0, TRIM_MAX] {
                    for mid in [-TRIM_MAX, 0, TRIM_MAX] {
                        let gains = gains(profile, Trim { bass, mid, treble });
                        let peak = gains.iter().copied().fold(f32::MIN, f32::max);
                        assert!(
                            peak <= 0.0 + f32::EPSILON,
                            "{profile:?} {bass} {mid} {treble}"
                        );
                    }
                }
            }
        }
    }

    #[test]
    fn a_profile_keeps_its_shape_below_its_peak() {
        // Music peaks at +3 dB, so the 500 Hz band that it leaves alone ends
        // 3 dB under the bass it lifts.
        let gains = gains(Profile::Music, Trim::default());
        assert_eq!(gains[0], 0.0);
        assert_eq!(gains[4], -3.0);
        // Night has nothing above 0 dB, so it is not shifted at all.
        assert_eq!(super::gains(Profile::Night, Trim::default())[0], -4.0);
        assert_eq!(super::gains(Profile::Night, Trim::default())[5], 0.0);
    }

    #[test]
    fn a_trim_moves_its_own_end_of_the_spectrum() {
        let flat = gains(Profile::Night, Trim::default());
        let bassy = gains(
            Profile::Night,
            Trim {
                bass: -6,
                ..Trim::default()
            },
        );
        assert_eq!(bassy[0], flat[0] - 6.0);
        assert_eq!(bassy[1], flat[1] - 6.0);
        assert_eq!(bassy[2], flat[2], "125 Hz is bass, not sub bass");
        assert_eq!(bassy[3], flat[3]);
        let bright = gains(
            Profile::Night,
            Trim {
                treble: -4,
                ..Trim::default()
            },
        );
        assert_eq!(bright[9], flat[9] - 4.0);
        assert_eq!(bright[8], flat[8], "8 kHz is treble, not super treble");
        assert_eq!(bright[7], flat[7]);
        assert_eq!(bright[2], flat[2]);
    }

    #[test]
    fn the_mid_trim_moves_the_span_between_the_ends() {
        let flat = gains(Profile::Night, Trim::default());
        let scooped = gains(
            Profile::Night,
            Trim {
                mid: -6,
                ..Trim::default()
            },
        );
        for band in [3, 4, 5, 6, 7] {
            assert_eq!(scooped[band], flat[band] - 6.0, "band {band}");
        }
        assert_eq!(scooped[2], flat[2] - 3.0, "125 Hz follows at half");
        assert_eq!(scooped[8], flat[8] - 3.0, "8 kHz follows at half");
        for band in [0, 1, 9] {
            assert_eq!(scooped[band], flat[band], "band {band} is an end");
        }
    }

    #[test]
    fn gain_maps_to_the_plugins_scale() {
        assert_eq!(control_value(0.0), 62);
        assert_eq!(control_value(-3.0), 58);
        assert_eq!(control_value(-100.0), 0);
        assert_eq!(control_value(100.0), 100);
    }

    #[test]
    fn the_script_sets_every_band_once() {
        let text = script(Profile::Music, Trim::default());
        assert_eq!(text.lines().count(), 10);
        assert!(text.starts_with("sset '00. 31 Hz' 62%\n"));
        assert!(text.contains("sset '04. 500 Hz' 58%\n"));
    }

    #[test]
    fn the_saved_file_round_trips_and_forgives_junk() {
        let mut trims = BTreeMap::new();
        trims.insert(
            "HOCO".to_string(),
            Trim {
                bass: -3,
                mid: -2,
                treble: 4,
            },
        );
        let text = render(&trims);
        assert_eq!(parse(&text), trims);
        // An old file still carries a profile line; it is not believed.
        let trims = parse("profile\tnight\ntrim\tHOCO\tx\t1\ntrim\tFosi\t99\t-99\n\n");
        assert_eq!(
            trims.get("Fosi"),
            Some(&Trim {
                bass: TRIM_MAX,
                mid: 0,
                treble: -TRIM_MAX
            })
        );
        assert_eq!(trims.len(), 1);
    }
}
