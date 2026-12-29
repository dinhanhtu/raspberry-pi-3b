// Typed views over the MPD protocol: transport state, the queue window and one
// level of the database tree.

use serde::Serialize;

use super::{Conn, MpdError};
use crate::config::Config;

#[derive(Debug, Clone, Default, Serialize)]
pub struct Track {
    pub file: String,
    pub title: String,
    pub artist: String,
    pub album: String,
    pub track: String,
    pub date: String,
}

#[derive(Debug, Clone, Default, Serialize)]
pub struct PlayerState {
    pub state: String,
    pub volume: i64,
    pub repeat: bool,
    pub random: bool,
    pub single: bool,
    pub consume: bool,
    pub elapsed: f64,
    pub duration: f64,
    pub bitrate: i64,
    pub audio: String,
    pub playlist_length: i64,
    pub song_pos: i64,
    pub error: String,
    pub track: Track,
}

#[derive(Debug, Clone, Default, Serialize)]
pub struct QueueEntry {
    pub file: String,
    pub title: String,
    pub artist: String,
    pub time: i64,
    pub pos: i64,
}

#[derive(Debug, Clone, Default, Serialize)]
pub struct BrowseDir {
    pub path: String,
    pub name: String,
}

#[derive(Debug, Clone, Default, Serialize)]
pub struct BrowseFile {
    pub path: String,
    pub name: String,
    pub title: String,
    pub artist: String,
    pub time: i64,
}

/// One entry of MPD's `outputs` reply: the speakers it can play to, and
/// whether each is currently enabled.
#[derive(Debug, Clone, Default, Serialize)]
pub struct MpdOutput {
    pub id: i64,
    pub name: String,
    pub enabled: bool,
}

#[derive(Debug, Clone, Default, Serialize)]
pub struct BrowseLevel {
    pub path: String,
    pub parent: Option<String>,
    pub directories: Vec<BrowseDir>,
    pub files: Vec<BrowseFile>,
}

pub fn connect(cfg: &Config) -> Result<Conn, MpdError> {
    Conn::new(&cfg.mpd_host, cfg.mpd_port)
}

fn lookup(pairs: &[(String, String)], key: &str) -> String {
    pairs
        .iter()
        .find(|(k, _)| k == key)
        .map(|(_, v)| v.clone())
        .unwrap_or_default()
}

pub(super) fn num<T: std::str::FromStr>(pairs: &[(String, String)], key: &str, default: T) -> T {
    lookup(pairs, key).parse().unwrap_or(default)
}

pub fn basename(path: &str) -> &str {
    path.rsplit('/').next().unwrap_or(path)
}

/// Every output MPD knows about, in config order: the card's pipe, plus one
/// per Bluetooth speaker `scripts/pi-bt-output.sh` wrote.
pub fn outputs(cfg: &Config) -> Result<Vec<MpdOutput>, MpdError> {
    let mut conn = connect(cfg)?;
    let outputs = outputs_from(&conn.command("outputs", &[])?);
    Ok(with_wired_switch(outputs, crate::host::wired::muted()))
}

/// The wired output is always on in MPD (the meter listens to it), so its
/// switch is the stage's mute, not MPD's flag.
pub fn with_wired_switch(mut outputs: Vec<MpdOutput>, muted: bool) -> Vec<MpdOutput> {
    for output in &mut outputs {
        if output.name == crate::host::shape::OUTPUT {
            output.enabled = output.enabled && !muted;
        }
    }
    outputs
}

/// `outputs` repeats `outputid` before each entry's own keys, so it is the head
/// the accumulator resets on.
pub fn outputs_from(pairs: &[(String, String)]) -> Vec<MpdOutput> {
    let mut outputs: Vec<MpdOutput> = Vec::new();
    for (key, value) in pairs {
        match key.as_str() {
            "outputid" => outputs.push(MpdOutput {
                id: value.parse().unwrap_or(-1),
                name: String::new(),
                enabled: false,
            }),
            "outputname" => {
                if let Some(current) = outputs.last_mut() {
                    current.name = value.clone();
                }
            }
            "outputenabled" => {
                if let Some(current) = outputs.last_mut() {
                    current.enabled = value.trim() == "1";
                }
            }
            _ => {}
        }
    }
    outputs
}

pub fn player(cfg: &Config) -> Result<PlayerState, MpdError> {
    let mut conn = connect(cfg)?;
    let status = conn.command("status", &[])?;
    let song = conn.command("currentsong", &[])?;
    Ok(player_from(&status, &song))
}

pub fn player_from(status: &[(String, String)], song: &[(String, String)]) -> PlayerState {
    let file = lookup(song, "file");
    let title = match lookup(song, "Title") {
        t if !t.is_empty() => t,
        _ => basename(&file).to_string(),
    };
    PlayerState {
        state: match lookup(status, "state") {
            s if !s.is_empty() => s,
            _ => "stop".into(),
        },
        volume: num(status, "volume", -1),
        repeat: lookup(status, "repeat") == "1",
        random: lookup(status, "random") == "1",
        single: lookup(status, "single") == "1",
        consume: lookup(status, "consume") == "1",
        elapsed: num(status, "elapsed", 0.0),
        duration: num(status, "duration", 0.0),
        bitrate: num(status, "bitrate", 0),
        audio: lookup(status, "audio"),
        playlist_length: num(status, "playlistlength", 0),
        song_pos: num(status, "song", -1),
        error: lookup(status, "error"),
        track: Track {
            file,
            title,
            artist: lookup(song, "Artist"),
            album: lookup(song, "Album"),
            track: lookup(song, "Track"),
            date: lookup(song, "Date"),
        },
    }
}

/// Window of the queue to fetch: `limit` entries centred on the current song.
/// "Queue whole library" makes this thousands of rows, and the UI renders one
/// screenful, so the window is asked of MPD instead of fetched and sliced.
pub fn window(length: i64, pos: i64, limit: i64, context: i64) -> (i64, i64) {
    if length <= 0 {
        return (0, 0);
    }
    let start = (pos - context).max(0).min((length - limit).max(0));
    let end = (start + limit).min(length);
    (start, end)
}

/// Queue window plus the total length and the current position, so the caller
/// can label "480-680 of 1200" without a second status round trip.
pub fn queue_with_pos(
    cfg: &Config,
    limit: i64,
    context: i64,
) -> Result<(Vec<QueueEntry>, i64, i64), MpdError> {
    let mut conn = connect(cfg)?;
    let status = conn.command("status", &[])?;
    let length: i64 = num(&status, "playlistlength", 0);
    if length <= 0 {
        return Ok((Vec::new(), 0, -1));
    }
    let pos: i64 = num(&status, "song", 0);
    let (start, end) = window(length, pos, limit, context.max(0));
    if end <= start {
        return Ok((Vec::new(), length, pos));
    }
    let pairs = conn.command("playlistinfo", &[&format!("{start}:{end}")])?;
    Ok((queue_from(&pairs), length, pos))
}

pub fn queue_from(pairs: &[(String, String)]) -> Vec<QueueEntry> {
    let mut songs: Vec<QueueEntry> = Vec::new();
    for (key, value) in pairs {
        match key.as_str() {
            "file" => songs.push(QueueEntry {
                file: value.clone(),
                title: basename(value).to_string(),
                artist: String::new(),
                time: 0,
                pos: -1,
            }),
            "Title" => {
                if let Some(cur) = songs.last_mut() {
                    cur.title = value.clone();
                }
            }
            "Artist" => {
                if let Some(cur) = songs.last_mut() {
                    cur.artist = value.clone();
                }
            }
            "Time" => {
                if let Some(cur) = songs.last_mut() {
                    cur.time = value.parse().unwrap_or(0);
                }
            }
            "Pos" => {
                if let Some(cur) = songs.last_mut() {
                    cur.pos = value.parse().unwrap_or(-1);
                }
            }
            _ => {}
        }
    }
    songs
}

/// Normalise a database path. MPD would reject a `..` itself; rejecting it here
/// keeps it out of the log and the error legible.
pub fn clean_path(path: &str) -> Result<String, MpdError> {
    let trimmed = path.trim_matches('/');
    if trimmed.split('/').any(|part| part == "..") {
        return Err(MpdError(format!("invalid path: {trimmed:?}")));
    }
    Ok(trimmed.to_string())
}

pub fn browse(cfg: &Config, path: &str) -> Result<BrowseLevel, MpdError> {
    let path = clean_path(path)?;
    let mut conn = connect(cfg)?;
    let pairs = if path.is_empty() {
        conn.command("lsinfo", &[])?
    } else {
        conn.command("lsinfo", &[&path])?
    };
    let mut level = browse_from(&pairs);
    level.path = path.clone();
    level.parent = if path.is_empty() {
        None
    } else {
        Some(
            path.rsplit_once('/')
                .map(|(parent, _)| parent.to_string())
                .unwrap_or_default(),
        )
    };
    level.directories.sort_by_key(|d| d.name.to_lowercase());
    Ok(level)
}

/// `lsinfo` interleaves directories, files and playlists, each followed by its
/// own metadata, so the accumulator resets on every entry head.
pub fn browse_from(pairs: &[(String, String)]) -> BrowseLevel {
    let mut level = BrowseLevel::default();
    let mut current: Option<BrowseFile> = None;
    for (key, value) in pairs {
        match key.as_str() {
            "directory" => {
                current = None;
                level.directories.push(BrowseDir {
                    path: value.clone(),
                    name: basename(value).to_string(),
                });
            }
            "playlist" => current = None,
            "file" => {
                current = Some(BrowseFile {
                    path: value.clone(),
                    name: basename(value).to_string(),
                    title: String::new(),
                    artist: String::new(),
                    time: 0,
                });
                level.files.push(current.clone().unwrap_or_default());
            }
            "Title" => {
                if let (Some(cur), Some(last)) = (current.as_mut(), level.files.last_mut()) {
                    cur.title = value.clone();
                    last.title = value.clone();
                }
            }
            "Artist" => {
                if let (Some(cur), Some(last)) = (current.as_mut(), level.files.last_mut()) {
                    cur.artist = value.clone();
                    last.artist = value.clone();
                }
            }
            "Time" => {
                if let (Some(cur), Some(last)) = (current.as_mut(), level.files.last_mut()) {
                    cur.time = value.parse().unwrap_or(0);
                    last.time = cur.time;
                }
            }
            _ => {}
        }
    }
    level
}

#[cfg(test)]
mod tests {
    use super::*;

    fn pairs(raw: &[(&str, &str)]) -> Vec<(String, String)> {
        raw.iter()
            .map(|(k, v)| (k.to_string(), v.to_string()))
            .collect()
    }

    #[test]
    fn player_defaults_and_basename_title() {
        let status = pairs(&[
            ("state", "play"),
            ("volume", "37"),
            ("elapsed", "12.5"),
            ("playlistlength", "9"),
        ]);
        let song = pairs(&[("file", "Rock/Old/track01.flac"), ("Artist", "Someone")]);
        let state = player_from(&status, &song);
        assert_eq!(state.state, "play");
        assert_eq!(state.volume, 37);
        assert_eq!(state.elapsed, 12.5);
        assert_eq!(state.track.title, "track01.flac");
        assert_eq!(state.track.artist, "Someone");
        assert_eq!(state.song_pos, -1);
    }

    #[test]
    fn outputs_keep_their_order_and_switch_state() {
        let outputs = outputs_from(&pairs(&[
            ("outputid", "0"),
            ("outputname", "Pipe (card)"),
            ("outputenabled", "1"),
            ("outputid", "2"),
            ("outputname", "HOCO HC35"),
            ("outputenabled", "0"),
        ]));
        assert_eq!(outputs.len(), 2);
        assert_eq!(outputs[0].name, "Pipe (card)");
        assert!(outputs[0].enabled);
        assert_eq!(outputs[1].id, 2);
        assert_eq!(outputs[1].name, "HOCO HC35");
        assert!(!outputs[1].enabled);
    }

    #[test]
    fn the_wired_switch_follows_the_mute_not_mpd() {
        let on = |name: &str| MpdOutput {
            id: 1,
            name: name.into(),
            enabled: true,
        };
        let outputs = with_wired_switch(vec![on("USB DAC"), on("HOCO HC35")], true);
        assert!(!outputs[0].enabled);
        assert!(outputs[1].enabled);
        let outputs = with_wired_switch(vec![on("USB DAC")], false);
        assert!(outputs[0].enabled);
    }

    #[test]
    fn a_reply_without_outputs_is_empty() {
        assert!(outputs_from(&[]).is_empty());
        // A bare key is not an entry head, so it must not invent one.
        assert!(outputs_from(&pairs(&[("outputname", "stray")])).is_empty());
    }

    #[test]
    fn volume_minus_one_survives() {
        let state = player_from(&pairs(&[("volume", "-1")]), &[]);
        assert_eq!(state.volume, -1);
    }

    #[test]
    fn queue_window_math() {
        assert_eq!(window(0, 0, 200, 20), (0, 0));
        assert_eq!(window(50, 10, 200, 20), (0, 50));
        assert_eq!(window(1000, 500, 200, 20), (480, 680));
        assert_eq!(window(1000, 999, 200, 20), (800, 1000));
        assert_eq!(window(1000, -1, 200, 20), (0, 200));
    }

    #[test]
    fn queue_keeps_absolute_positions() {
        let entries = queue_from(&pairs(&[
            ("file", "a.flac"),
            ("Pos", "480"),
            ("Time", "200"),
            ("file", "b.flac"),
            ("Title", "Bee"),
            ("Pos", "481"),
        ]));
        assert_eq!(entries.len(), 2);
        assert_eq!(entries[0].pos, 480);
        assert_eq!(entries[0].time, 200);
        assert_eq!(entries[1].title, "Bee");
    }

    #[test]
    fn browse_resets_the_accumulator_per_entry() {
        let level = browse_from(&pairs(&[
            ("directory", "Rock"),
            ("Last-Modified", "2020-01-01"),
            ("directory", "Jazz"),
            ("file", "x.mp3"),
            ("Title", "Ex"),
            ("file", "y.mp3"),
            ("Artist", "Why"),
        ]));
        assert_eq!(
            level
                .directories
                .iter()
                .map(|d| d.name.as_str())
                .collect::<Vec<_>>(),
            vec!["Rock", "Jazz"]
        );
        assert_eq!(level.files.len(), 2);
        assert_eq!(level.files[0].title, "Ex");
        assert_eq!(level.files[0].artist, "");
        assert_eq!(level.files[1].artist, "Why");
    }

    #[test]
    fn path_cleaning_rejects_escapes() {
        assert_eq!(clean_path("/Rock/Old/").unwrap(), "Rock/Old");
        // A folder name may end in a space; MPD matches it exactly.
        assert_eq!(clean_path("Uploads/Sua ").unwrap(), "Uploads/Sua ");
        assert_eq!(clean_path("/").unwrap(), "");
        assert!(clean_path("Rock/../etc").is_err());
    }
}
