// minidlna index statistics plus the service row the Library page shows.
//
// Numbers come from minidlna's own sqlite index because that is what DLNA
// clients see, and one query beats stat()-ing every file on a cheap SD card.
// When the index is absent (or still being built) a directory walk stands in,
// and the page says which source answered.

use std::path::Path;
use std::sync::Mutex;
use std::time::{Duration, Instant, SystemTime};

use rusqlite::{Connection, OpenFlags};

use crate::config::Config;
use crate::exec;

const AUDIO_EXT: [&str; 8] = [
    ".flac", ".mp3", ".m4a", ".ogg", ".opus", ".wav", ".wma", ".ape",
];
const CACHE_TTL: Duration = Duration::from_secs(30);

#[derive(Debug, Clone, Default, PartialEq)]
pub struct LibraryStats {
    pub tracks: i64,
    pub bytes: i64,
    pub artists: Option<i64>,
    pub albums: Option<i64>,
    pub source: &'static str,
}

#[derive(Debug, Clone, Default)]
pub struct Services {
    pub minidlna: String,
    pub mpd: String,
    pub upmpdcli: String,
    pub smbd: String,
}

#[derive(Debug, Clone, Default)]
pub struct LibraryStatus {
    pub stats: LibraryStats,
    pub music_dir: String,
    pub scanned_at: Option<SystemTime>,
    pub services: Services,
}

static CACHE: Mutex<Option<(Instant, LibraryStats)>> = Mutex::new(None);

fn cached() -> Option<LibraryStats> {
    let guard = CACHE.lock().ok()?;
    let (at, stats) = guard.as_ref()?;
    (at.elapsed() < CACHE_TTL).then(|| stats.clone())
}

fn store(stats: &LibraryStats) {
    if let Ok(mut guard) = CACHE.lock() {
        *guard = Some((Instant::now(), stats.clone()));
    }
}

pub fn invalidate() {
    if let Ok(mut guard) = CACHE.lock() {
        *guard = None;
    }
}

pub fn query_db(path: &Path) -> Option<LibraryStats> {
    if !path.exists() {
        return None;
    }
    let conn = Connection::open_with_flags(path, OpenFlags::SQLITE_OPEN_READ_ONLY).ok()?;
    let row = conn
        .query_row(
            "SELECT COUNT(*), COALESCE(SUM(SIZE), 0), COUNT(DISTINCT ARTIST), COUNT(DISTINCT ALBUM) \
             FROM DETAILS WHERE MIME LIKE 'audio%'",
            [],
            |row| {
                Ok(LibraryStats {
                    tracks: row.get(0)?,
                    bytes: row.get(1)?,
                    artists: Some(row.get(2)?),
                    albums: Some(row.get(3)?),
                    source: "minidlna-index",
                })
            },
        )
        .ok()?;
    Some(row)
}

/// Recursive count with no artist/album breakdown: a walk cannot know them,
/// and the page marks the difference instead of pretending.
pub fn walk_fallback(dir: &Path) -> LibraryStats {
    let mut stats = LibraryStats {
        source: "filesystem",
        ..Default::default()
    };
    let mut stack = vec![dir.to_path_buf()];
    while let Some(path) = stack.pop() {
        let Ok(entries) = std::fs::read_dir(&path) else {
            continue;
        };
        for entry in entries.flatten() {
            let Ok(kind) = entry.file_type() else {
                continue;
            };
            if kind.is_dir() {
                stack.push(entry.path());
                continue;
            }
            let name = entry.file_name().to_string_lossy().to_lowercase();
            if !AUDIO_EXT.iter().any(|ext| name.ends_with(ext)) {
                continue;
            }
            stats.tracks += 1;
            if let Ok(meta) = entry.metadata() {
                stats.bytes += meta.len() as i64;
            }
        }
    }
    stats
}

fn scanned_at(path: &Path) -> Option<SystemTime> {
    std::fs::metadata(path).ok()?.modified().ok()
}

pub async fn services() -> Services {
    let (minidlna, mpd, upmpdcli, smbd) = tokio::join!(
        exec::service_active("minidlna"),
        exec::service_active("mpd"),
        exec::service_active("upmpdcli"),
        exec::service_active("smbd"),
    );
    Services {
        minidlna,
        mpd,
        upmpdcli,
        smbd,
    }
}

pub async fn status(cfg: &Config) -> LibraryStatus {
    let stats = match cached() {
        Some(stats) => stats,
        None => {
            let db = cfg.minidlna_db.clone();
            let dir = cfg.music_dir.clone();
            // The query and the walk both block; keep them off the reactor so a
            // slow card cannot stall every other request.
            let computed = tokio::task::spawn_blocking(move || {
                query_db(&db).unwrap_or_else(|| walk_fallback(&dir))
            })
            .await
            .unwrap_or_default();
            store(&computed);
            computed
        }
    };
    LibraryStatus {
        stats,
        music_dir: cfg.music_dir.to_string_lossy().into_owned(),
        scanned_at: scanned_at(&cfg.minidlna_db),
        services: services().await,
    }
}

/// Force minidlna to rebuild its index on its next start.
pub async fn rescan(cfg: &Config) -> Result<LibraryStatus, String> {
    let out = exec::run(
        &["systemctl", "restart", "minidlna"],
        Duration::from_secs(15),
    )
    .await;
    if !out.ok() {
        return Err(match out.text.trim() {
            "" => "failed to restart minidlna".to_string(),
            text => text.to_string(),
        });
    }
    invalidate();
    Ok(status(cfg).await)
}

const FOLDER_CACHE_TTL: Duration = Duration::from_secs(60);
/// The whole listing of one directory, before any caller's limit is applied.
type FolderCache = Option<(Instant, std::path::PathBuf, Vec<(String, u64)>)>;
static FOLDERS: Mutex<FolderCache> = Mutex::new(None);

/// Audio tracks under `dir`, counted by walking it. A folder's number is a
/// track count, the same unit as the Tracks stat, so a chip that says 12 means
/// the same thing on both.
fn count_audio(dir: &Path) -> u64 {
    let mut stack = vec![dir.to_path_buf()];
    let mut tracks = 0;
    while let Some(path) = stack.pop() {
        let Ok(entries) = std::fs::read_dir(&path) else {
            continue;
        };
        for entry in entries.flatten() {
            let Ok(kind) = entry.file_type() else {
                continue;
            };
            if kind.is_dir() {
                stack.push(entry.path());
                continue;
            }
            let name = entry.file_name().to_string_lossy().to_lowercase();
            if AUDIO_EXT.iter().any(|ext| name.ends_with(ext)) {
                tracks += 1;
            }
        }
    }
    tracks
}

/// Top-level entries of the music directory with their track counts, cached:
/// the walk touches every file, and the page polls far more often than a
/// library changes.
pub fn music_dir_entries(dir: &Path, limit: usize) -> Vec<(String, u64)> {
    if let Ok(guard) = FOLDERS.lock() {
        if let Some((at, cached_dir, cached)) = guard.as_ref() {
            // The cache holds one directory's whole listing, so the library
            // card (60 chips) and the browser's fallback (500) share it without
            // either getting the other's truncation.
            if at.elapsed() < FOLDER_CACHE_TTL && cached_dir == dir {
                return cached.iter().take(limit).cloned().collect();
            }
        }
    }
    let mut out: Vec<(String, u64)> = std::fs::read_dir(dir)
        .map(|entries| {
            entries
                .flatten()
                .filter_map(|entry| {
                    let meta = entry.metadata().ok()?;
                    let name = entry.file_name().to_string_lossy().into_owned();
                    if name.starts_with('.') {
                        return None;
                    }
                    if meta.is_dir() {
                        Some((name.clone(), count_audio(&entry.path())))
                    } else {
                        Some((name, meta.len()))
                    }
                })
                .collect()
        })
        .unwrap_or_default();
    // Cached key: one lowercase allocation per folder, not per comparison.
    out.sort_by_cached_key(|a| a.0.to_lowercase());
    if let Ok(mut guard) = FOLDERS.lock() {
        *guard = Some((Instant::now(), dir.to_path_buf(), out.clone()));
    }
    out.truncate(limit);
    out
}

#[cfg(test)]
pub fn make_db_path(dir: &Path) -> std::path::PathBuf {
    dir.join("files.db")
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn missing_index_is_none() {
        assert!(query_db(Path::new("/nonexistent/files.db")).is_none());
    }

    #[test]
    fn index_query_counts_audio_rows() {
        let dir = std::env::temp_dir().join(format!("pidash-lib-{}", std::process::id()));
        std::fs::create_dir_all(&dir).unwrap();
        let db = make_db_path(&dir);
        let conn = Connection::open(&db).unwrap();
        conn.execute_batch(
            "CREATE TABLE DETAILS (MIME TEXT, SIZE INTEGER, ARTIST TEXT, ALBUM TEXT);
             INSERT INTO DETAILS VALUES ('audio/flac', 100, 'A', 'X');
             INSERT INTO DETAILS VALUES ('audio/mpeg', 50, 'A', 'Y');
             INSERT INTO DETAILS VALUES ('image/jpeg', 999, 'A', 'Y');",
        )
        .unwrap();
        drop(conn);
        let stats = query_db(&db).expect("stats");
        std::fs::remove_dir_all(&dir).ok();
        assert_eq!(stats.tracks, 2);
        assert_eq!(stats.bytes, 150);
        assert_eq!(stats.artists, Some(1));
        assert_eq!(stats.albums, Some(2));
        assert_eq!(stats.source, "minidlna-index");
    }

    #[test]
    fn folder_chips_count_tracks_under_them() {
        let dir = std::env::temp_dir().join(format!("pidash-chips-{}", std::process::id()));
        std::fs::create_dir_all(dir.join("Album/Deep")).unwrap();
        std::fs::write(dir.join("Album/one.flac"), b"1").unwrap();
        std::fs::write(dir.join("Album/Deep/two.mp3"), b"2").unwrap();
        std::fs::write(dir.join("Album/cover.jpg"), b"3").unwrap();
        std::fs::write(dir.join("loose.wav"), b"4").unwrap();
        let entries = music_dir_entries(&dir, 10);
        std::fs::remove_dir_all(&dir).ok();
        let counts: Vec<(String, u64)> = entries;
        assert_eq!(
            counts,
            vec![("Album".to_string(), 2), ("loose.wav".to_string(), 1)],
            "a folder counts its audio files recursively; a loose file keeps its size"
        );
    }
    #[test]
    fn a_short_listing_does_not_shorten_the_next_longer_one() {
        let dir = std::env::temp_dir().join(format!("pidash-limits-{}", std::process::id()));
        for name in ["a", "b", "c"] {
            std::fs::create_dir_all(dir.join(name)).unwrap();
        }
        let few = music_dir_entries(&dir, 1);
        let all = music_dir_entries(&dir, 10);
        std::fs::remove_dir_all(&dir).ok();
        assert_eq!(few.len(), 1);
        assert_eq!(
            all.len(),
            3,
            "the cached listing was cut to the first caller's limit"
        );
    }

    #[test]
    fn walk_counts_only_audio_extensions() {
        let dir = std::env::temp_dir().join(format!("pidash-walk-{}", std::process::id()));
        std::fs::create_dir_all(dir.join("sub")).unwrap();
        std::fs::write(dir.join("a.FLAC"), b"1234").unwrap();
        std::fs::write(dir.join("sub/b.mp3"), b"12").unwrap();
        std::fs::write(dir.join("cover.jpg"), b"xxxxx").unwrap();
        let stats = walk_fallback(&dir);
        std::fs::remove_dir_all(&dir).ok();
        assert_eq!(stats.tracks, 2);
        assert_eq!(stats.bytes, 6);
        assert_eq!(stats.artists, None);
        assert_eq!(stats.source, "filesystem");
    }

    #[test]
    fn cache_round_trip_and_invalidation() {
        invalidate();
        assert!(cached().is_none());
        let stats = LibraryStats {
            tracks: 7,
            bytes: 9,
            artists: None,
            albums: None,
            source: "filesystem",
        };
        store(&stats);
        assert_eq!(cached(), Some(stats));
        invalidate();
        assert!(cached().is_none());
    }
}
