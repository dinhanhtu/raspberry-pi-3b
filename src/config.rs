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
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    const KEYS: [&str; 10] = [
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
    ];

    /// One test, not two: the process environment is shared by every test in
    /// the binary, so two tests that write it race against each other.
    #[test]
    fn env_defaults_and_overrides() {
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

        unsafe {
            env::set_var("PI_DATA_DIR", "/tmp/media");
            env::set_var("MPD_PORT", "6611");
            env::set_var("PI_MUSIC_DIR", "");
            env::set_var("PI_DASH_AUTH", "pi:dash");
            env::set_var("PI_DASH_PUBLIC_HOST", "pi-dash.ninosh.us");
        }
        let cfg = Config::from_env();
        assert_eq!(cfg.data_dir, PathBuf::from("/tmp/media"));
        assert_eq!(cfg.mpd_port, 6611);
        // A blank variable counts as unset, exactly like the Python server.
        assert_eq!(cfg.music_dir, PathBuf::from("/mnt/data/music"));
        assert_eq!(cfg.auth.as_deref(), Some("pi:dash"));
        assert_eq!(cfg.public_host.as_deref(), Some("pi-dash.ninosh.us"));
        for key in KEYS {
            unsafe { env::remove_var(key) };
        }
    }
}
