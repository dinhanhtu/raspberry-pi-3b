// The library panel's wire shapes: what minidlna indexed, and whether the
// services that serve it are up. The scan time travels as the sentence the Pi
// worked out: the browser has no `SystemTime::now()` to subtract from, and the
// Pi's clock is the one the scan was stamped with.

use super::LibraryRead;

#[derive(Debug, Clone, Default, PartialEq, serde::Serialize, serde::Deserialize)]
pub struct LibraryStats {
    pub tracks: i64,
    pub bytes: i64,
    pub artists: Option<i64>,
    pub albums: Option<i64>,
    /// Which index answered: minidlna's database, or a filesystem walk.
    pub source: String,
}

#[derive(Debug, Clone, Default, PartialEq, serde::Serialize, serde::Deserialize)]
pub struct Services {
    pub minidlna: String,
    pub mpd: String,
    pub upmpdcli: String,
    pub smbd: String,
}

#[derive(Debug, Clone, Default, PartialEq, serde::Serialize, serde::Deserialize)]
pub struct LibraryStatus {
    pub stats: LibraryStats,
    pub music_dir: String,
    /// "3 h ago", or "never" when no scan has run.
    pub scanned: String,
    pub services: Services,
}

/// One folder under the music directory and the entries it holds.
#[derive(Debug, Clone, Default, PartialEq, serde::Serialize, serde::Deserialize)]
pub struct Folder {
    pub name: String,
    pub count: u64,
}

impl LibraryRead {
    #[cfg(feature = "server")]
    pub fn new(
        status: crate::host::library::LibraryStatus,
        folders: Vec<(String, u64)>,
    ) -> LibraryRead {
        LibraryRead {
            status: LibraryStatus::from(status),
            folders: folders
                .into_iter()
                .map(|(name, count)| Folder { name, count })
                .collect(),
        }
    }
}

#[cfg(feature = "server")]
mod from_host {
    use super::*;

    impl From<crate::host::library::LibraryStats> for LibraryStats {
        fn from(stats: crate::host::library::LibraryStats) -> LibraryStats {
            LibraryStats {
                tracks: stats.tracks,
                bytes: stats.bytes,
                artists: stats.artists,
                albums: stats.albums,
                source: stats.source.to_string(),
            }
        }
    }

    impl From<crate::host::library::Services> for Services {
        fn from(services: crate::host::library::Services) -> Services {
            Services {
                minidlna: services.minidlna,
                mpd: services.mpd,
                upmpdcli: services.upmpdcli,
                smbd: services.smbd,
            }
        }
    }

    impl From<crate::host::library::LibraryStatus> for LibraryStatus {
        fn from(status: crate::host::library::LibraryStatus) -> LibraryStatus {
            LibraryStatus {
                stats: LibraryStats::from(status.stats),
                music_dir: status.music_dir,
                scanned: crate::format::ago(status.scanned_at),
                services: Services::from(status.services),
            }
        }
    }
}
