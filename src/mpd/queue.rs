// Queue edits beyond adding: clear, remove, the play modes, saved queues and
// library search and rescan. Each opens its own connection like `actions`, so one slow
// reply never holds another request's socket.

use super::MpdError;
use super::client::{BrowseFile, browse_from, connect, num};
use crate::config::Config;

/// The flags a reader may flip; MPD has more, and the page has no use for them.
pub const MODES: [&str; 2] = ["random", "repeat"];

/// A search shorter than this matches nearly everything, so it is refused.
pub const SEARCH_MIN: usize = 2;
/// Rows a result page draws: a phone does not scroll four thousand hits.
pub const SEARCH_LIMIT: usize = 100;

/// A saved queue's name as MPD will keep it: it becomes a file, so no `/`,
/// and no control characters.
pub fn saved_name(raw: &str) -> Result<String, MpdError> {
    let name = raw.trim();
    if name.is_empty()
        || name.len() > 64
        || name.contains('/')
        || name.chars().any(char::is_control)
    {
        return Err(MpdError(
            "a saved queue needs a name of up to 64 characters, without /".into(),
        ));
    }
    Ok(name.to_string())
}

pub fn clear(cfg: &Config) -> Result<(), MpdError> {
    connect(cfg)?.command("clear", &[]).map(|_| ())
}

pub fn remove(cfg: &Config, pos: i64) -> Result<(), MpdError> {
    connect(cfg)?
        .command("delete", &[&pos.max(0).to_string()])
        .map(|_| ())
}

pub fn set_mode(cfg: &Config, mode: &str, on: bool) -> Result<(), MpdError> {
    if !MODES.contains(&mode) {
        return Err(MpdError(format!("unknown play mode: {mode:?}")));
    }
    connect(cfg)?
        .command(mode, &[if on { "1" } else { "0" }])
        .map(|_| ())
}

/// The names of the saved queues, in the order a reader looks for them.
pub fn saved(cfg: &Config) -> Result<Vec<String>, MpdError> {
    let pairs = connect(cfg)?.command("listplaylists", &[])?;
    let mut names: Vec<String> = pairs
        .into_iter()
        .filter(|(key, _)| key == "playlist")
        .map(|(_, name)| name)
        .collect();
    names.sort_by_key(|name| name.to_lowercase());
    Ok(names)
}

/// Save the queue under `name`, replacing an older queue of that name: saving
/// again is how a reader updates one.
pub fn save(cfg: &Config, name: &str) -> Result<(), MpdError> {
    let name = saved_name(name)?;
    let exists = saved(cfg)?.contains(&name);
    let mut conn = connect(cfg)?;
    if num(&conn.command("status", &[])?, "playlistlength", 0i64) == 0 {
        return Err(MpdError(
            "the queue is empty, so there is nothing to save".into(),
        ));
    }
    if exists {
        conn.command("rm", &[&name])?;
    }
    conn.command("save", &[&name]).map(|_| ())
}

/// Replace the queue with a saved one and start it. The name is checked first:
/// the queue is cleared only when there is something to put in its place.
pub fn restore(cfg: &Config, name: &str) -> Result<(), MpdError> {
    let name = saved_name(name)?;
    if !saved(cfg)?.contains(&name) {
        return Err(MpdError(format!("no saved queue named {name:?}")));
    }
    let mut conn = connect(cfg)?;
    conn.command("clear", &[])?;
    conn.command("load", &[&name])?;
    conn.command("play", &["0"])
        .map(|_| ())
        .map_err(|_| MpdError(format!("the saved queue {name:?} has no songs")))
}

pub fn forget(cfg: &Config, name: &str) -> Result<(), MpdError> {
    connect(cfg)?
        .command("rm", &[&saved_name(name)?])
        .map(|_| ())
}

/// Ask MPD to rescan the music directory, so a song copied in shows up in
/// browse and search. It runs in the background; the call only starts it.
pub fn update_database(cfg: &Config) -> Result<(), MpdError> {
    connect(cfg)?.command("update", &[]).map(|_| ())
}

/// Songs whose tags or path contain `text`, case-insensitively.
pub fn search(cfg: &Config, text: &str) -> Result<Vec<BrowseFile>, MpdError> {
    let text = text.trim();
    if text.chars().count() < SEARCH_MIN {
        return Err(MpdError(format!(
            "type at least {SEARCH_MIN} characters to search"
        )));
    }
    let pairs = connect(cfg)?.command("search", &["any", text])?;
    let mut files = browse_from(&pairs).files;
    files.truncate(SEARCH_LIMIT);
    Ok(files)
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

    #[test]
    fn a_saved_name_is_a_plain_file_name() {
        assert_eq!(saved_name("  Friday mix ").unwrap(), "Friday mix");
        for bad in ["", "   ", "a/b", "tab\there", &"x".repeat(65)] {
            assert!(saved_name(bad).is_err(), "{bad:?} was accepted");
        }
    }

    #[tokio::test]
    async fn an_unknown_mode_never_reaches_mpd() {
        let stub = StubMpd::start(vec![]);
        let err = set_mode(&cfg_for(&stub), "consume; clear", true).unwrap_err();
        assert!(err.0.contains("unknown play mode"));
    }

    #[tokio::test]
    async fn restoring_an_unknown_queue_leaves_the_queue_alone() {
        // `clear` is not scripted: reaching it would be an ACK, and the name
        // check must answer first.
        let stub = StubMpd::start(vec![(
            "listplaylists",
            b"playlist: Friday\nLast-Modified: 2026-01-01T00:00:00Z\nOK\n".to_vec(),
        )]);
        let err = restore(&cfg_for(&stub), "Saturday").unwrap_err();
        assert!(err.0.contains("no saved queue named"), "{}", err.0);
    }

    #[tokio::test]
    async fn saving_an_empty_queue_is_refused() {
        let stub = StubMpd::start(vec![
            ("listplaylists", b"OK\n".to_vec()),
            ("status", b"playlistlength: 0\nOK\n".to_vec()),
        ]);
        let err = save(&cfg_for(&stub), "Friday").unwrap_err();
        assert!(err.0.contains("queue is empty"), "{}", err.0);
    }

    #[tokio::test]
    async fn search_keeps_the_first_hundred_songs() {
        let mut body = String::new();
        for n in 0..130 {
            body.push_str(&format!("file: a/{n}.flac\nTitle: Song {n}\nTime: 60\n"));
        }
        body.push_str("OK\n");
        let stub = StubMpd::start(vec![("search", body.into_bytes())]);
        let hits = search(&cfg_for(&stub), "song").unwrap();
        assert_eq!(hits.len(), SEARCH_LIMIT);
        assert_eq!(hits[0].title, "Song 0");
        assert_eq!(hits[0].path, "a/0.flac");
    }

    #[tokio::test]
    async fn a_one_letter_search_is_refused() {
        let stub = StubMpd::start(vec![]);
        assert!(search(&cfg_for(&stub), " a ").is_err());
    }
}
