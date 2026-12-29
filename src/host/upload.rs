// Where an uploaded song lands, and the half-written file on the way there.
// The name and folder come from a phone, so both are checked before they touch
// a path: nothing leaves the music folder and nothing but audio is stored.

use std::io;
use std::os::unix::fs::{MetadataExt, chown};
use std::path::{Component, Path, PathBuf};

use tokio::fs::{self, File};
use tokio::io::AsyncWriteExt;

use super::library::AUDIO_EXT;

/// Why a file was not taken; `Refused` is the sender's doing, `Io` the Pi's.
#[derive(Debug)]
pub enum Failure {
    Refused(&'static str),
    Exists,
    Io(io::Error),
}

impl From<io::Error> for Failure {
    fn from(err: io::Error) -> Self {
        Failure::Io(err)
    }
}

/// One path part: no separators, no dot-files, no control characters.
fn plain(part: &str) -> bool {
    !part.is_empty()
        && !part.starts_with('.')
        && !part.contains(['/', '\\'])
        && !part.chars().any(char::is_control)
}

/// The file's path under `music`, and the folder it needs. `dir` is relative
/// ("" is the top); it is created when missing.
pub fn destination(music: &Path, dir: &str, name: &str) -> Result<PathBuf, Failure> {
    if !plain(name) {
        return Err(Failure::Refused("That file name is not allowed."));
    }
    let lower = name.to_lowercase();
    if !AUDIO_EXT.iter().any(|ext| lower.ends_with(ext)) {
        return Err(Failure::Refused("Only music files can be uploaded."));
    }
    let mut path = music.to_path_buf();
    for part in dir.split('/').filter(|part| !part.is_empty()) {
        if !plain(part)
            || Path::new(part)
                .components()
                .any(|c| !matches!(c, Component::Normal(_)))
        {
            return Err(Failure::Refused("That folder name is not allowed."));
        }
        path.push(part);
    }
    Ok(path.join(name))
}

/// A file being written next to its final name. It is renamed into place only
/// by `finish`; dropped before that (the phone went away), it deletes itself.
#[derive(Debug)]
pub struct Partial {
    file: File,
    part: PathBuf,
    dest: PathBuf,
    done: bool,
}

/// Creates the missing folders from `music` down to `folder`, each owned like
/// `music`: the service runs as root, and root-owned files in a user's library
/// could not be renamed or deleted over Samba.
async fn make_folders(music: &Path, folder: &Path) -> io::Result<()> {
    let owner = fs::metadata(music).await?;
    let mut path = music.to_path_buf();
    for part in folder.strip_prefix(music).unwrap_or(folder).components() {
        path.push(part);
        if !fs::try_exists(&path).await? {
            fs::create_dir(&path).await?;
            let _ = chown(&path, Some(owner.uid()), Some(owner.gid()));
        }
    }
    Ok(())
}

impl Partial {
    pub async fn create(music: &Path, dest: PathBuf) -> Result<Partial, Failure> {
        let folder = dest.parent().unwrap_or(Path::new("."));
        make_folders(music, folder).await?;
        if fs::try_exists(&dest).await? {
            return Err(Failure::Exists);
        }
        let name = dest.file_name().unwrap_or_default().to_string_lossy();
        // A dot name: mpd and minidlna skip it while it grows.
        let part = folder.join(format!(".{name}.part"));
        let file = File::create(&part).await?;
        let owner = fs::metadata(music).await?;
        let _ = chown(&part, Some(owner.uid()), Some(owner.gid()));
        Ok(Partial {
            file,
            part,
            dest,
            done: false,
        })
    }

    pub async fn write(&mut self, bytes: &[u8]) -> io::Result<()> {
        self.file.write_all(bytes).await
    }

    pub async fn finish(mut self) -> io::Result<()> {
        self.file.sync_all().await?;
        fs::rename(&self.part, &self.dest).await?;
        self.done = true;
        Ok(())
    }
}

impl Drop for Partial {
    fn drop(&mut self) {
        if !self.done {
            let _ = std::fs::remove_file(&self.part);
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn refused(result: Result<PathBuf, Failure>) -> bool {
        matches!(result, Err(Failure::Refused(_)))
    }

    #[test]
    fn a_name_or_folder_cannot_climb_out_of_the_music_folder() {
        let music = Path::new("/m");
        for dir in ["..", "a/../..", "../x", ".hidden", "a\\b"] {
            assert!(refused(destination(music, dir, "a.mp3")), "{dir}");
        }
        for name in ["../a.mp3", "a/b.mp3", ".a.mp3", "", "a\n.mp3"] {
            assert!(refused(destination(music, "", name)), "{name:?}");
        }
    }

    #[test]
    fn only_music_is_stored_whatever_the_case() {
        let music = Path::new("/m");
        assert!(refused(destination(music, "", "notes.txt")));
        assert!(refused(destination(music, "", "mp3")));
        let ok = destination(music, "Rock//Old/", "Song.FLAC").expect("allowed");
        assert_eq!(ok, Path::new("/m/Rock/Old/Song.FLAC"));
    }

    fn scratch(tag: &str) -> PathBuf {
        let dir = std::env::temp_dir().join(format!("pi-upload-{tag}-{}", std::process::id()));
        let _ = std::fs::remove_dir_all(&dir);
        std::fs::create_dir_all(&dir).expect("scratch");
        dir
    }

    #[tokio::test]
    async fn a_file_appears_whole_or_not_at_all() {
        let dir = scratch("whole");
        let dest = dir.join("A/one.mp3");
        let mut kept = Partial::create(&dir, dest.clone()).await.expect("created");
        kept.write(b"abc").await.expect("written");
        assert!(!dest.exists(), "visible before it is finished");
        kept.finish().await.expect("finished");
        assert_eq!(std::fs::read(&dest).expect("stored"), b"abc");

        let gone = dir.join("A/two.mp3");
        let mut lost = Partial::create(&dir, gone.clone()).await.expect("created");
        lost.write(b"ab").await.expect("written");
        drop(lost);
        let left: Vec<_> = std::fs::read_dir(dir.join("A")).expect("dir").collect();
        assert_eq!(left.len(), 1, "an abandoned upload left {left:?}");
        assert!(matches!(
            Partial::create(&dir, dest).await,
            Err(Failure::Exists)
        ));
        let _ = std::fs::remove_dir_all(&dir);
    }
}
