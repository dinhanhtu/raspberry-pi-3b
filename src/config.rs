// Runtime configuration. Every knob is an environment variable so the systemd
// unit and the flash script stay the only places values live.

use std::env;
use std::path::PathBuf;

#[derive(Clone, Debug)]
pub struct Config {
    pub data_dir: PathBuf,
    pub music_dir: PathBuf,
    /// Where the dashboard keeps its own state (delay-stage knobs).
    pub state_dir: PathBuf,
    pub minidlna_db: PathBuf,
    pub mpd_host: String,
    pub mpd_port: u16,
    pub host: String,
    pub port: u16,
    /// `user:password` for the public hostname, when the dashboard is published.
    pub auth: Option<String>,
    /// The hostname the password applies to; other Hosts stay open on the LAN.
    pub public_host: Option<String>,
    /// Capture end of the ALSA loopback the AirPlay receiver writes into.
    pub airplay_device: String,
    /// BlueALSA A2DP devices the AirPlay router also feeds, in order; empty
    /// disables the Bluetooth fan-out. An entry may carry a `label@` prefix
    /// (`HOCO@bluealsa:DEV=…`) that only names it in the panel.
    pub bt_sinks: Vec<String>,
}

fn get(key: &str, default: &str) -> String {
    env::var(key)
        .ok()
        .filter(|value| !value.is_empty())
        .unwrap_or_else(|| default.to_string())
}

fn optional(key: &str) -> Option<String> {
    env::var(key).ok().filter(|value| !value.is_empty())
}

/// The HOCO HC35 that `scripts/pi-bt-output.sh` gives MPD. AirPlay fans out to
/// the same speaker by default.
pub const DEFAULT_BT_SINK: &str = "bluealsa:DEV=F6:40:D0:A0:46:10,PROFILE=a2dp";

/// `PI_BT_SINK` as a list. `;` and newlines separate entries — a BlueALSA
/// device (`bluealsa:DEV=<mac>,PROFILE=a2dp`) already contains commas.
fn split_sinks(value: &str) -> Vec<String> {
    value
        .split([';', '\n'])
        .map(str::trim)
        .filter(|entry| !entry.is_empty())
        .map(String::from)
        .collect()
}

fn num<T: std::str::FromStr>(key: &str, default: T) -> T {
    env::var(key)
        .ok()
        .and_then(|value| value.parse().ok())
        .unwrap_or(default)
}

impl Config {
    pub fn from_env() -> Config {
        Config {
            data_dir: PathBuf::from(get("PI_DATA_DIR", "/mnt/data")),
            music_dir: PathBuf::from(get("PI_MUSIC_DIR", "/mnt/data/music")),
            state_dir: PathBuf::from(get("PI_STATE_DIR", "/var/lib/pi-dash")),
            minidlna_db: PathBuf::from(get("MINIDLNA_DB", "/var/cache/minidlna/files.db")),
            mpd_host: get("MPD_HOST", "127.0.0.1"),
            mpd_port: num("MPD_PORT", 6600),
            host: get("PI_DASH_HOST", "0.0.0.0"),
            port: num("PI_DASH_PORT", 8080),
            auth: optional("PI_DASH_AUTH"),
            public_host: optional("PI_DASH_PUBLIC_HOST"),
            airplay_device: get("PI_AIRPLAY_DEVICE", "hw:Loopback,1,0"),
            // Unset takes the speaker `scripts/pi-bt-output.sh` writes into
            // MPD's config; set empty for a wired-only AirPlay session. Several
            // speakers are separated by `;` or a newline, not by a comma: a
            // BlueALSA device string has commas of its own.
            bt_sinks: match env::var("PI_BT_SINK") {
                Ok(value) => split_sinks(&value),
                Err(_) => vec![DEFAULT_BT_SINK.to_string()],
            },
        }
    }
}

/// The process environment is shared by every test in the binary: a test that
/// writes it holds this while it does.
#[cfg(test)]
pub(crate) static ENV_LOCK: tokio::sync::Mutex<()> = tokio::sync::Mutex::const_new(());

#[cfg(test)]
mod tests {
    use super::*;

    const KEYS: [&str; 12] = [
        "PI_DATA_DIR",
        "PI_MUSIC_DIR",
        "PI_STATE_DIR",
        "MINIDLNA_DB",
        "MPD_HOST",
        "MPD_PORT",
        "PI_DASH_HOST",
        "PI_DASH_PORT",
        "PI_DASH_AUTH",
        "PI_DASH_PUBLIC_HOST",
        "PI_AIRPLAY_DEVICE",
        "PI_BT_SINK",
    ];

    /// One test, not two: the process environment is shared by every test in
    /// the binary, so two tests that write it race against each other.
    #[test]
    fn env_defaults_and_overrides() {
        let _env = ENV_LOCK.blocking_lock();
        for key in KEYS {
            unsafe { env::remove_var(key) };
        }
        let cfg = Config::from_env();
        assert_eq!(cfg.data_dir, PathBuf::from("/mnt/data"));
        assert_eq!(cfg.music_dir, PathBuf::from("/mnt/data/music"));
        assert_eq!(cfg.state_dir, PathBuf::from("/var/lib/pi-dash"));
        assert_eq!(
            cfg.minidlna_db,
            PathBuf::from("/var/cache/minidlna/files.db")
        );
        assert_eq!(cfg.mpd_host, "127.0.0.1");
        assert_eq!(cfg.mpd_port, 6600);
        assert_eq!(cfg.host, "0.0.0.0");
        assert_eq!(cfg.port, 8080);
        assert!(cfg.auth.is_none());
        assert!(cfg.public_host.is_none());
        assert_eq!(cfg.airplay_device, "hw:Loopback,1,0");
        assert_eq!(cfg.bt_sinks, vec![DEFAULT_BT_SINK.to_string()]);

        unsafe {
            env::set_var("PI_DATA_DIR", "/tmp/media");
            env::set_var("MPD_PORT", "6611");
            env::set_var("PI_MUSIC_DIR", "");
            env::set_var("PI_DASH_AUTH", "pi:dash");
            env::set_var("PI_DASH_PUBLIC_HOST", "pi-dash.ninosh.us");
            env::set_var("PI_AIRPLAY_DEVICE", "hw:Loopback,1,0");
            env::set_var("PI_BT_SINK", "");
        }
        let cfg = Config::from_env();
        assert_eq!(cfg.data_dir, PathBuf::from("/tmp/media"));
        assert_eq!(cfg.mpd_port, 6611);
        // A blank variable counts as unset, exactly like the Python server.
        assert_eq!(cfg.music_dir, PathBuf::from("/mnt/data/music"));
        assert_eq!(cfg.auth.as_deref(), Some("pi:dash"));
        assert_eq!(cfg.public_host.as_deref(), Some("pi-dash.ninosh.us"));
        // An explicit blank turns the Bluetooth fan-out off; the fallback is
        // the speaker pi-bt-output.sh configures.
        assert!(cfg.bt_sinks.is_empty());

        // Two speakers, one of them labelled for the panel. Commas inside a
        // device string must not split it.
        let btr5 = "bluealsa:DEV=00:11:22:33:44:55,PROFILE=a2dp";
        unsafe { env::set_var("PI_BT_SINK", format!("HOCO@{DEFAULT_BT_SINK}; {btr5}\n")) };
        let cfg = Config::from_env();
        assert_eq!(cfg.bt_sinks.len(), 2);
        assert_eq!(cfg.bt_sinks[0], format!("HOCO@{DEFAULT_BT_SINK}"));
        assert_eq!(cfg.bt_sinks[1], btr5);
        for key in KEYS {
            unsafe { env::remove_var(key) };
        }
    }
}
