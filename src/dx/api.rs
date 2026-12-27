// The reads a panel asks for. Each one is a `#[server]` function: the browser
// calls it over the same fullstack channel dioxus uses for everything else, the
// Pi runs it against the host layer, and the panel never learns which happened.
//
// Writes are not here: a `POST /act/<panel>/<action>` stays a form post with a
// 303 answer (CT-002), so a page that has not finished hydrating is still
// usable and a Set never navigates the reader away.
//
// Every answer is `Read<T>`: the value, or the host's own message when a tool
// was missing or timed out. A failed read is therefore a 200 with a body, and
// the panel keeps the last good value beside it rather than blanking (FR-015).
// What blocks - connecting to MPD - runs on the blocking pool, so one stalled
// tool cannot hold another panel's poll back.

use crate::dx::read::meter::MeterRead;
use crate::dx::read::{
    AudioRead, BluetoothRead, Browse, CalibRead, LibraryRead, Player, QueueRead, Read, WifiRead,
};
use crate::model::Snapshot;
use dioxus::prelude::*;

#[cfg(feature = "server")]
use crate::config::Config;
#[cfg(feature = "server")]
use crate::host::{airplay, audio, bluetooth, calib, library, meter, shape, sinks, tone, wifi};
#[cfg(feature = "server")]
use crate::mpd::{client, queue};
#[cfg(feature = "server")]
use crate::scans;

/// How much of the queue a phone is asked to draw: a window around the current
/// song, with enough behind it to scroll back.
#[cfg(feature = "server")]
const QUEUE_LIMIT: i64 = 120;
#[cfg(feature = "server")]
const QUEUE_CONTEXT: i64 = 20;

/// The query string this page was requested with.
///
/// An action answers with a `303` to the page it acted on, and the outcome
/// rides in that answer's URL. Reading the URL here rather than with a script
/// after hydration is what makes the message part of the markup the server
/// sends: a landed refusal is visible to a browser with the client absent, and
/// the page does not print it a second time once hydration lands.
#[server]
pub async fn page_query() -> Result<String, ServerFnError> {
    use dioxus::fullstack::FullstackContext;
    let uri = FullstackContext::extract::<axum::extract::OriginalUri, _>().await?;
    Ok(uri.0.query().unwrap_or_default().to_string())
}

/// Host vitals and the Pi's own clock, in one answer: uptime, load, memory, the
/// data partition, temperature and the throttle word.
#[server]
pub async fn panel_system() -> Result<Read<Snapshot>, ServerFnError> {
    let cfg = Config::from_env();
    Ok(Read::ok(crate::host::system::snapshot(&cfg).await))
}

/// The player: transport state, the current track and the volume MPD holds.
#[server]
pub async fn panel_player() -> Result<Read<Player>, ServerFnError> {
    let cfg = Config::from_env();
    Ok(
        match tokio::task::spawn_blocking(move || client::player(&cfg)).await {
            Ok(Ok(player)) => Read::ok(Player::from(player)),
            Ok(Err(err)) => Read::failed(err.0),
            Err(err) => Read::failed(format!("player task failed: {err}")),
        },
    )
}

/// The queue window around the current song.
#[server]
pub async fn panel_queue() -> Result<Read<QueueRead>, ServerFnError> {
    let cfg = Config::from_env();
    let read = tokio::task::spawn_blocking(move || {
        client::queue_with_pos(&cfg, QUEUE_LIMIT, QUEUE_CONTEXT)
    })
    .await;
    Ok(match read {
        // `queue_with_pos` answers `(entries, length, pos)`; the panel shows the
        // window and the total, so the two numbers are not interchangeable.
        Ok(Ok((entries, length, pos))) => Read::ok(QueueRead::new(entries, pos, length)),
        Ok(Err(err)) => Read::failed(err.0),
        Err(err) => Read::failed(format!("queue task failed: {err}")),
    })
}

/// The saved queues, by name.
#[server]
pub async fn panel_saved() -> Result<Read<Vec<String>>, ServerFnError> {
    let cfg = Config::from_env();
    let read = tokio::task::spawn_blocking(move || queue::saved(&cfg)).await;
    Ok(match read {
        Ok(Ok(names)) => Read::ok(names),
        Ok(Err(err)) => Read::failed(err.0),
        Err(err) => Read::failed(format!("saved queues task failed: {err}")),
    })
}

/// The songs matching a search. An empty search is no search, not an error.
#[server]
pub async fn panel_search(q: String) -> Result<Read<Browse>, ServerFnError> {
    if q.trim().is_empty() {
        return Ok(Read::ok(Browse::default()));
    }
    let cfg = Config::from_env();
    let read = tokio::task::spawn_blocking(move || queue::search(&cfg, &q)).await;
    Ok(match read {
        Ok(Ok(files)) => Read::ok(Browse::from(client::BrowseLevel {
            files,
            ..client::BrowseLevel::default()
        })),
        Ok(Err(err)) => Read::failed(err.0),
        Err(err) => Read::failed(format!("search task failed: {err}")),
    })
}

/// The wired output's levels since the chunk `since` (0 on the first ask). Not a
/// panel read: the meter asks several times a second, so it carries no host
/// tools and no message - silence is an answer of zeros.
#[server]
pub async fn meter_read(since: u64) -> Result<Read<MeterRead>, ServerFnError> {
    Ok(Read::ok(meter::since(since).into()))
}

/// The card, the level, the delay stage, every speaker's knobs, MPD's outputs,
/// and what the AirPlay router has done with the card since it started.
#[server]
pub async fn panel_audio() -> Result<Read<AudioRead>, ServerFnError> {
    let cfg = Config::from_env();
    // A player that will not list its outputs costs the panel that list, not
    // the card and sliders beside it - so the failure is an empty list, not an
    // error strip over a panel that has nothing wrong with it.
    let outputs = tokio::task::spawn_blocking(move || client::outputs(&cfg))
        .await
        .ok()
        .and_then(std::result::Result::ok)
        .unwrap_or_default();
    Ok(Read::ok(AudioRead::new(
        audio::status().await,
        shape::status(),
        airplay::status(),
        sinks::all(),
        outputs,
        audio::bt_controls().await,
        tone::snapshot(),
    )))
}

/// The adapter and its known devices.
#[server]
pub async fn panel_bluetooth() -> Result<Read<BluetoothRead>, ServerFnError> {
    Ok(Read::ok(BluetoothRead::new(bluetooth::status().await)))
}

/// The link, and what the last scan found. A scan drops the link it would be
/// reported over, so its result is posted once and read from the cache; an old
/// scan is empty rather than shown as current.
#[server]
pub async fn panel_wifi() -> Result<Read<WifiRead>, ServerFnError> {
    Ok(Read::ok(WifiRead::new(
        wifi::status().await,
        scans::WIFI.get(scans::WIFI_TTL).unwrap_or_default(),
    )))
}

/// The library: what minidlna indexed, and whether the services that serve it
/// are up.
#[server]
pub async fn panel_library() -> Result<Read<LibraryRead>, ServerFnError> {
    let cfg = Config::from_env();
    let status = library::status(&cfg).await;
    let dir = cfg.music_dir.clone();
    // A first walk of a large music directory is disk work.
    let folders = tokio::task::spawn_blocking(move || library::music_dir_entries(&dir, 60))
        .await
        .unwrap_or_default();
    Ok(Read::ok(LibraryRead::new(status, folders)))
}

/// One level of the MPD database tree.
#[server]
pub async fn panel_browse(path: String) -> Result<Read<Browse>, ServerFnError> {
    let cfg = Config::from_env();
    let folders = cfg.music_dir.clone();
    let level = tokio::task::spawn_blocking(move || {
        client::browse(&cfg, &path).map_err(|err| {
            // The reader still gets somewhere to start from, beside the reason.
            (err.0, library::music_dir_entries(&folders, 500))
        })
    })
    .await;
    Ok(match level {
        Ok(Ok(level)) => Read::ok(Browse::from(level)),
        Ok(Err((message, folders))) => Read {
            value: Browse::from_folders(folders),
            error: Some(message),
        },
        Err(err) => Read::failed(format!("browse task failed: {err}")),
    })
}

/// The measure page: the run in progress, the speakers it will measure, every
/// speaker's knobs, and the stage the chirps go through.
#[server]
pub async fn panel_calib() -> Result<Read<CalibRead>, ServerFnError> {
    let all = sinks::all();
    let listening = all
        .iter()
        .filter(|knob| knob.enabled)
        .map(|knob| knob.label.clone())
        .collect();
    Ok(Read::ok(CalibRead::new(
        shape::status(),
        listening,
        all,
        calib::state(),
        airplay::status(),
    )))
}

#[cfg(all(test, feature = "server"))]
mod tests {
    use super::*;

    /// CT-001: one registered read per panel, so a panel cannot ship without the
    /// function the Pi has to answer.
    #[test]
    fn one_read_is_registered_per_panel() {
        let paths: Vec<&str> = ServerFunction::collect().iter().map(|f| f.path()).collect();
        for name in [
            "panel_player",
            "panel_queue",
            "panel_audio",
            "panel_bluetooth",
            "panel_wifi",
            "panel_system",
            "panel_library",
            "panel_browse",
            "panel_saved",
            "panel_search",
            "panel_calib",
        ] {
            assert!(
                paths.iter().any(|path| path.contains(name)),
                "{name} is not registered; registered: {paths:?}"
            );
        }
    }
}
