// Mutating MPD commands. Every one returns the refreshed player state so the
// caller can redirect straight to a page that already has fresh numbers.

use super::client::{MpdOutput, PlayerState, clean_path, player};
use super::{Conn, MpdError};
use crate::config::Config;

/// Transport verbs the UI is allowed to send; anything else is a bug on the
/// page, not a command for MPD.
pub const TRANSPORT: [&str; 5] = ["play", "pause", "stop", "next", "previous"];

/// Turn one output on or off: a speaker the panel switched off keeps its
/// pairing but takes no audio, so the other outputs are not slowed by it.
///
/// The name is matched against what MPD reports right now, so a stale page can
/// only reach an output that still exists.
pub fn set_output(cfg: &Config, name: &str, enabled: bool) -> Result<Vec<MpdOutput>, MpdError> {
    let outputs = super::client::outputs(cfg)?;
    let Some(output) = outputs.iter().find(|output| output.name == name) else {
        return Err(MpdError(format!("no output named {name:?}")));
    };
    let mut conn = super::client::connect(cfg)?;
    let wired = output.name == crate::host::shape::OUTPUT;
    if wired {
        crate::host::wired::set_muted(!enabled);
    }
    // MPD keeps the wired output on either way, so a speaker played alone
    // still reaches the meter; also undoes an older "off" it had saved.
    let verb = if enabled || wired {
        "enableoutput"
    } else {
        "disableoutput"
    };
    conn.command(verb, &[&output.id.to_string()])?;
    super::client::outputs(cfg)
}

pub fn simple(cfg: &Config, command: &str) -> Result<PlayerState, MpdError> {
    if !TRANSPORT.contains(&command) {
        return Err(MpdError(format!("unknown transport command: {command:?}")));
    }
    let mut conn = super::client::connect(cfg)?;
    conn.command(command, &[])?;
    player(cfg)
}

pub fn set_volume(cfg: &Config, level: i64) -> Result<i64, MpdError> {
    let level = level.clamp(0, 100);
    let mut conn = super::client::connect(cfg)?;
    conn.command("setvol", &[&level.to_string()])?;
    Ok(level)
}

pub fn seek(cfg: &Config, seconds: f64) -> Result<(), MpdError> {
    let seconds = if seconds.is_finite() {
        seconds.max(0.0)
    } else {
        0.0
    };
    let mut conn = super::client::connect(cfg)?;
    conn.command("seekcur", &[&format!("{seconds:.2}")])?;
    Ok(())
}

pub fn play_pos(cfg: &Config, pos: i64) -> Result<(), MpdError> {
    let mut conn = super::client::connect(cfg)?;
    conn.command("play", &[&pos.max(0).to_string()])?;
    Ok(())
}

/// Append one database file (or a whole directory) to the queue. With `replace`
/// the queue is emptied first and the new songs start playing: "Play now" that
/// only queued would leave the player stopped.
pub fn add(cfg: &Config, path: &str, replace: bool) -> Result<(), MpdError> {
    let clean = clean_path(path)?;
    let target = if clean.is_empty() {
        "/"
    } else {
        clean.as_str()
    };
    let mut conn = super::client::connect(cfg)?;
    if replace {
        conn.command("clear", &[])?;
    }
    conn.command("add", &[target])?;
    if replace {
        conn.command("play", &["0"])
            .map_err(|_| MpdError(format!("there are no songs under {target:?} to play")))?;
    }
    Ok(())
}

/// "Queue whole library": replace the queue with the full database and start.
pub fn load_library(cfg: &Config) -> Result<(), MpdError> {
    let mut conn = super::client::connect(cfg)?;
    conn.command("clear", &[])?;
    conn.command("add", &["/"])?;
    conn.command("play", &["0"])?;
    Ok(())
}

/// Cover art for the current file. `None` means "no art", which is normal and
/// not an error: most of this library predates embedded covers.
pub fn albumart(cfg: &Config, file: &str) -> Result<Option<Vec<u8>>, MpdError> {
    if file.trim().is_empty() {
        return Ok(None);
    }
    let mut conn: Conn = super::client::connect(cfg)?;
    match conn.albumart(file, 0) {
        Ok(art) => Ok(art),
        // MPD answers "no song on the playlist" / "no art" as ACKs; both are
        // simply an empty tile on the page.
        Err(_) => Ok(None),
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::mpd::stub::StubMpd;

    fn cfg_for(stub: &StubMpd) -> Config {
        let (host, port) = stub.addr();
        Config {
            data_dir: "/mnt/data".into(),
            music_dir: "/mnt/data/music".into(),
            state_dir: "/nonexistent".into(),
            minidlna_db: "/nonexistent".into(),
            mpd_host: host,
            mpd_port: port,
            host: "127.0.0.1".into(),
            port: 0,
            auth: None,
            public_host: None,
            airplay_device: "hw:Loopback,1,0".into(),
            bt_sinks: Vec::new(),
        }
    }

    #[tokio::test]
    async fn transport_rejects_unknown_verbs() {
        let stub = StubMpd::start(vec![]);
        let err = simple(&cfg_for(&stub), "rm -rf").unwrap_err();
        assert!(err.0.contains("unknown transport"));
    }

    #[tokio::test]
    async fn switching_the_wired_output_off_only_mutes_it() {
        let outputs = b"outputid: 0\noutputname: USB DAC\noutputenabled: 0\n\
outputid: 1\noutputname: HOCO HC35\noutputenabled: 1\nOK\n";
        // `disableoutput` is not scripted: sending it would fail the call.
        let stub = StubMpd::start(vec![
            ("outputs", outputs.to_vec()),
            ("enableoutput", b"OK\n".to_vec()),
        ]);
        let listed = set_output(&cfg_for(&stub), "USB DAC", false).unwrap();
        let muted = crate::host::wired::muted();
        crate::host::wired::set_muted(false);
        assert!(muted);
        assert!(!listed[0].enabled && listed[1].enabled);
    }

    #[tokio::test]
    async fn volume_is_clamped() {
        let stub = StubMpd::start(vec![("setvol", b"OK\n".to_vec())]);
        let level = set_volume(&cfg_for(&stub), 250).unwrap();
        assert_eq!(level, 100);
    }

    #[tokio::test]
    async fn add_replaces_only_when_asked() {
        let stub = StubMpd::start(vec![("clear", b"OK\n".to_vec()), ("add", b"OK\n".to_vec())]);
        add(&cfg_for(&stub), "Rock/", false).unwrap();
        // `play` is not scripted, so a plain add that started playing would fail.
    }

    #[tokio::test]
    async fn a_replacing_add_starts_the_new_queue() {
        let stub = StubMpd::start(vec![
            ("clear", b"OK\n".to_vec()),
            ("add", b"OK\n".to_vec()),
            ("play", b"OK\n".to_vec()),
        ]);
        add(&cfg_for(&stub), "/Rock/", true).unwrap();
    }

    #[tokio::test]
    async fn replacing_with_an_empty_folder_says_so() {
        let stub = StubMpd::start(vec![
            ("clear", b"OK\n".to_vec()),
            ("add", b"OK\n".to_vec()),
            ("play", b"ACK [2@0] {play} Bad song index\n".to_vec()),
        ]);
        let err = add(&cfg_for(&stub), "Empty", true).unwrap_err();
        assert!(err.0.contains("no songs under"), "{}", err.0);
    }

    #[tokio::test]
    async fn missing_art_is_not_an_error() {
        let stub = StubMpd::start(vec![(
            "albumart",
            b"ACK [50@0] {albumart} No file exists\n".to_vec(),
        )]);
        assert!(albumart(&cfg_for(&stub), "x.flac").unwrap().is_none());
        assert!(albumart(&cfg_for(&stub), "").unwrap().is_none());
    }
}
