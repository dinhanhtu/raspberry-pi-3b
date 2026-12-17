// The shapes a panel reads, and the envelope every read is wrapped in.
//
// These are the wire shapes, not the host layer's own structs: the wasm client
// is built without the host modules (no rusqlite, no libc, no subprocess), so it
// cannot see `crate::host` or `crate::mpd` at all. The Pi fills one of these from
// its host struct in the `From` impl below, and a field added to the host struct
// breaks that impl's literal until the wire shape says it too - which is the
// drift guard, and the reason the mapping spells every field out.
//
// The envelope is one for all nine reads (CT-001): the value, and - when a tool
// was missing, refused or timed out - the host's own message, which the panel
// shows in its error strip. A failed read is still an answer, so the client keeps
// the last good value of the same type beside it instead of blanking (FR-015).

pub mod audio;
pub mod bluetooth;
pub mod calib;
pub mod library;
pub mod meter;
pub mod wifi;

use crate::dx::read::audio::{Airplay, Audio, Output, Sink, StageStatus};
use crate::dx::read::bluetooth::BluetoothStatus;
use crate::dx::read::calib::Run;
use crate::dx::read::library::{Folder, LibraryStatus};
use crate::dx::read::wifi::{Network, WifiStatus};

/// What a panel asked for, in the wire envelope.
#[derive(Debug, Clone, Default, PartialEq, serde::Serialize, serde::Deserialize)]
pub struct Read<T> {
    pub value: T,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub error: Option<String>,
}

#[cfg(any(feature = "server", test))]
impl<T> Read<T> {
    pub fn ok(value: T) -> Read<T> {
        Read { value, error: None }
    }
}

#[cfg(any(feature = "server", test))]
impl<T: Default> Read<T> {
    /// The host's own message, rendered as it arrived: "amixer: not found" tells
    /// a reader more than "could not read the audio".
    pub fn failed(err: impl Into<String>) -> Read<T> {
        Read {
            value: T::default(),
            error: Some(err.into()),
        }
    }
}

/// One track: what the player page and the queue show above a row.
#[derive(Debug, Clone, Default, PartialEq, serde::Serialize, serde::Deserialize)]
pub struct Track {
    pub file: String,
    pub title: String,
    pub artist: String,
    pub album: String,
    pub track: String,
    pub date: String,
}

/// The transport state, the current track and the volume MPD holds.
#[derive(Debug, Clone, Default, PartialEq, serde::Serialize, serde::Deserialize)]
pub struct Player {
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

/// One row of MPD's queue.
#[derive(Debug, Clone, Default, PartialEq, serde::Serialize, serde::Deserialize)]
pub struct QueueEntry {
    pub file: String,
    pub title: String,
    pub artist: String,
    pub time: i64,
    pub pos: i64,
}

/// The queue window around the current song, so a playlist of four thousand
/// entries is not sent to a phone to draw twenty.
#[derive(Debug, Clone, Default, PartialEq, serde::Serialize, serde::Deserialize)]
pub struct QueueRead {
    pub entries: Vec<QueueEntry>,
    pub pos: i64,
    pub length: i64,
}

/// One directory under the level being browsed.
#[derive(Debug, Clone, Default, PartialEq, serde::Serialize, serde::Deserialize)]
pub struct BrowseDir {
    pub path: String,
    pub name: String,
}

/// One playable file under the level being browsed.
#[derive(Debug, Clone, Default, PartialEq, serde::Serialize, serde::Deserialize)]
pub struct BrowseFile {
    pub path: String,
    pub name: String,
    pub title: String,
    pub artist: String,
    pub time: i64,
}

/// One level of the MPD database tree, and the level above it.
#[derive(Debug, Clone, Default, PartialEq, serde::Serialize, serde::Deserialize)]
pub struct Browse {
    pub path: String,
    pub parent: Option<String>,
    pub directories: Vec<BrowseDir>,
    pub files: Vec<BrowseFile>,
}

/// The panels that read several sources at once. Each one is built on the Pi
/// from the host structs it names, in `new`.
#[derive(Debug, Clone, Default, PartialEq, serde::Serialize, serde::Deserialize)]
pub struct AudioRead {
    pub status: Audio,
    pub stage: StageStatus,
    pub airplay: Airplay,
    pub sinks: Vec<Sink>,
    /// MPD's own outputs. Empty when the player will not answer: the card a
    /// reader came to change is still usable without the list under it.
    pub outputs: Vec<Output>,
    /// The longest delay a control may ask for, so the sliders' max is the
    /// host's rule rather than a number the client made up.
    pub max_delay_ms: u32,
    /// The volume of every Bluetooth speaker whose link is open: the level
    /// sits beside that speaker's delay, so the Bluetooth page only manages
    /// connections.
    pub levels: Vec<audio::BtControl>,
    /// The sound profile and every output's bass and treble.
    pub tone: audio::ToneRead,
}

#[derive(Debug, Clone, Default, PartialEq, serde::Serialize, serde::Deserialize)]
pub struct BluetoothRead {
    pub status: BluetoothStatus,
}

#[derive(Debug, Clone, Default, PartialEq, serde::Serialize, serde::Deserialize)]
pub struct WifiRead {
    pub status: WifiStatus,
    pub scanned: Vec<Network>,
}

#[derive(Debug, Clone, Default, PartialEq, serde::Serialize, serde::Deserialize)]
pub struct CalibRead {
    pub stage: StageStatus,
    pub listening: Vec<String>,
    pub sinks: Vec<Sink>,
    pub run: Option<Run>,
    pub airplay: Airplay,
    /// The wired output's ceiling: the widest gap the phone may pair copies at.
    pub max_delay_ms: u32,
}

#[derive(Debug, Clone, Default, PartialEq, serde::Serialize, serde::Deserialize)]
pub struct LibraryRead {
    pub status: LibraryStatus,
    pub folders: Vec<Folder>,
}

#[cfg(feature = "server")]
mod from_host {
    use super::*;
    use crate::mpd::client;

    impl From<client::Track> for Track {
        fn from(track: client::Track) -> Track {
            Track {
                file: track.file,
                title: track.title,
                artist: track.artist,
                album: track.album,
                track: track.track,
                date: track.date,
            }
        }
    }

    impl From<client::PlayerState> for Player {
        fn from(player: client::PlayerState) -> Player {
            Player {
                state: player.state,
                volume: player.volume,
                repeat: player.repeat,
                random: player.random,
                single: player.single,
                consume: player.consume,
                elapsed: player.elapsed,
                duration: player.duration,
                bitrate: player.bitrate,
                audio: player.audio,
                playlist_length: player.playlist_length,
                song_pos: player.song_pos,
                error: player.error,
                track: player.track.into(),
            }
        }
    }

    impl From<client::QueueEntry> for QueueEntry {
        fn from(entry: client::QueueEntry) -> QueueEntry {
            QueueEntry {
                file: entry.file,
                title: entry.title,
                artist: entry.artist,
                time: entry.time,
                pos: entry.pos,
            }
        }
    }

    impl QueueRead {
        pub fn new(entries: Vec<client::QueueEntry>, pos: i64, length: i64) -> QueueRead {
            QueueRead {
                entries: entries.into_iter().map(QueueEntry::from).collect(),
                pos,
                length,
            }
        }
    }

    impl Browse {
        /// MPD will not list its root, so the level a reader lands on is the
        /// music directory's own folders - the topcoat page's fallback.
        pub fn from_folders(folders: Vec<(String, u64)>) -> Browse {
            Browse {
                directories: folders
                    .into_iter()
                    .map(|(name, _)| BrowseDir {
                        path: name.clone(),
                        name,
                    })
                    .collect(),
                ..Browse::default()
            }
        }
    }

    impl From<client::BrowseLevel> for Browse {
        fn from(level: client::BrowseLevel) -> Browse {
            Browse {
                path: level.path,
                parent: level.parent,
                directories: level
                    .directories
                    .into_iter()
                    .map(|dir| BrowseDir {
                        path: dir.path,
                        name: dir.name,
                    })
                    .collect(),
                files: level
                    .files
                    .into_iter()
                    .map(|file| BrowseFile {
                        path: file.path,
                        name: file.name,
                        title: file.title,
                        artist: file.artist,
                        time: file.time,
                    })
                    .collect(),
            }
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_failed_read_carries_the_message_and_no_value() {
        let read: Read<u32> = Read::failed("amixer: not found");
        assert_eq!(read.value, 0);
        assert_eq!(read.error.as_deref(), Some("amixer: not found"));
    }

    #[test]
    fn a_good_read_has_no_error_to_render() {
        assert_eq!(Read::ok(7u32).error, None);
        assert_eq!(Read::ok(7u32).value, 7);
    }
}
