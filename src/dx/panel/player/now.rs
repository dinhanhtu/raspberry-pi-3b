// The player card: cover, titles, progress and the seek row.
//
// The card is one section in the reference (`src/app/frag/now.rs`), so its
// pieces live here and in `controls.rs` rather than in a card each: the cover
// and the buttons belong to the same box.
//
// The seek slider is the reported bug's shape: what the reader set is theirs
// until they send it, and a poll that lands mid-drag must not put the server's
// value back under their finger. `Draft` is that rule, and the poll feeds it
// through `heard`, which only moves a control nobody is editing.

use dioxus::prelude::*;

use crate::dx::api;
use crate::dx::draft::Draft;
use crate::dx::flash::{FlashSlot, settle};
use crate::dx::held::Held;
use crate::dx::nudge::Nudge;
use crate::dx::panel::queue_tools::Modes;
use crate::dx::poll;
use crate::dx::post;
use crate::dx::read::{Player, Read, Track};
use crate::dx::routes::Route;
use crate::format;

use super::controls::{Transport, Volume};

#[component]
pub fn NowPlaying() -> Element {
    let shown = poll::live(3, api::panel_player)?;
    // The first answer seeds the two drafts, so the markup the server sends
    // already carries the real numbers: a page without the client is not a
    // page with 0:00 in the slider that jumps once hydration lands.
    let boot = shown().map(|read| read.value).unwrap_or_default();
    let mut seek = use_signal(|| Draft::new(boot.elapsed));
    let mut level = use_signal(|| Draft::new(boot.volume.max(0)));

    // Every answer feeds the controls, and only the ones nobody is editing move.
    use_effect(move || {
        if let Some(read) = shown() {
            seek.with_mut(|draft| draft.heard(read.value.elapsed));
            level.with_mut(|draft| draft.heard(read.value.volume.max(0)));
        }
    });

    let path = use_route::<Route>().to_string();
    let slot = use_context::<FlashSlot>();
    let nudge = use_context::<Nudge>();
    let seek_path = path.clone();

    let send_seek = move |seconds: f64| {
        let path = seek_path.clone();
        spawn(async move {
            let outcome = post::act(
                "/act/player/seek",
                &[("seconds", format!("{seconds:.0}")), ("next", path)],
            )
            .await;
            // A refused value goes back to the server's, so the reader sees the
            // number that is actually in force.
            seek.with_mut(|draft| {
                if outcome.good() {
                    draft.submitted(seconds)
                } else {
                    draft.rejected()
                }
            });
            settle(outcome, nudge, slot);
        });
    };

    rsx! {
        match shown() {
            None => rsx! {
                section { class: "card full", p { class: "muted", "reading the host…" } }
            },
            Some(read) => rsx! {
                Card { read, seek, level, path, on_seek: send_seek }
            },
        }
    }
}

/// The artwork's URL: the file's identity and nothing that moves while it
/// plays. A poll that changes the volume, the elapsed time or the transport
/// state builds the same string, so the browser keeps the image it has instead
/// of asking for it every few seconds - and a change that touched the file
/// still changes it.
pub(super) fn cover_src(player: &Player) -> String {
    format!("/art?v={}", format::track_key(&player.track.file))
}

/// The card itself. Split from the poll so the markup reads as the page does.
#[component]
fn Card(
    read: Read<Player>,
    seek: Signal<Draft<f64>>,
    level: Signal<Draft<i64>>,
    path: String,
    on_seek: EventHandler<f64>,
) -> Element {
    let held = use_context::<Held>();
    let player = read.value;
    // A press that moves to another song (next, previous, a queue row) is drawn
    // as that song from the tap: its title, cover and length, from the start.
    let (player, jumping) = match held
        .show("queue:pos", &player.song_pos.to_string())
        .parse::<i64>()
        .ok()
        .filter(|pos| *pos != player.song_pos)
        .and_then(|pos| held.entry(pos))
    {
        Some(row) => (
            Player {
                song_pos: row.pos,
                elapsed: 0.0,
                duration: row.time as f64,
                track: Track {
                    file: row.file,
                    title: row.title,
                    artist: row.artist,
                    ..Track::default()
                },
                ..player
            },
            true,
        ),
        None => (player, false),
    };
    let playing = player.state == "play";
    let tone = if playing { "good" } else { "warn" };
    let duration = player.duration.max(0.0);
    // The slider's own value: the reader's while a drag is unsent, and the one
    // just sent until the Pi's answer replaces it. The bar and the clock follow
    // it, so a seek is drawn where the reader put it, not where the last poll was.
    let seconds = if jumping { 0.0 } else { *seek.read().show() };
    let progress = if duration > 0.0 {
        (seconds / duration * 100.0).clamp(0.0, 100.0)
    } else {
        0.0
    };
    let title = if player.track.title.is_empty() {
        "Nothing playing".to_string()
    } else {
        player.track.title.clone()
    };
    let album = match (player.track.album.as_str(), player.track.date.as_str()) {
        ("", "") => String::new(),
        (album, "") => album.to_string(),
        ("", date) => date.to_string(),
        (album, date) => format!("{album} ({date})"),
    };
    // The badge says the number the slider holds, so a drag reads out as it goes.
    let volume_label = if player.volume >= 0 {
        format!("MPD {}", *level.read().show())
    } else {
        "MPD –".to_string()
    };
    let cover = cover_src(&player);
    let max = duration.round().max(1.0);

    rsx! {
        section { class: "card full keep",
            div { class: "spread",
                h2 { "Now playing" }
                span { class: "row",
                    span { class: "badge {tone}", "{format::state_label(&player.state)}" }
                    span { class: "badge", "{volume_label}" }
                }
            }
            if let Some(text) = read.error.clone() {
                p { class: "banner err", "{text}" }
            }
            div { class: "hero",
                img { class: "cover", src: "{cover}", alt: "cover art" }
                div { class: "titles",
                    div { class: "t", "{title}" }
                    if !player.track.artist.is_empty() {
                        div { class: "a", "{player.track.artist}" }
                    }
                    if !album.is_empty() {
                        div { class: "a small", "{album}" }
                    }
                }
            }
            div { style: "margin-top:14px",
                div { class: "bar", i { style: "width:{progress:.1}%" } }
                div { class: "times",
                    span { class: "mono", "{format::duration(seconds)}" }
                    span { class: "mono", "{format::duration(duration)}" }
                }
            }
            form {
                method: "post",
                action: "/act/player/seek",
                class: "row",
                style: "margin-top:8px",
                onsubmit: move |evt: FormEvent| {
                    evt.prevent_default();
                    on_seek.call(seconds);
                },
                input {
                    r#type: "range",
                    name: "seconds",
                    min: "0",
                    max: "{max:.0}",
                    step: "1",
                    value: "{seconds:.0}",
                    oninput: move |evt| {
                        let value = evt.value().parse().unwrap_or(0.0);
                        seek.with_mut(|draft| draft.edited(value));
                    },
                    // Letting go sends it: the button is still there for a
                    // browser without the client.
                    onchange: move |evt| {
                        on_seek.call(evt.value().parse().unwrap_or(0.0));
                    },
                }
                button { class: "tiny", "Seek" }
                input { r#type: "hidden", name: "next", value: "{path}" }
            }
            Transport {
                playing,
                song_pos: player.song_pos,
                length: player.playlist_length,
                repeat: player.repeat,
                random: player.random,
                path: path.clone(),
            }
            Modes { repeat: player.repeat, random: player.random, path: path.clone() }
            Volume { volume: player.volume, level, path: path.clone() }
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    /// The image is fetched by URL, so the URL is the whole policy: a poll that
    /// moves the volume, the clock or the transport state must build the string
    /// it built last time, and a new file must build a different one.
    #[test]
    fn the_cover_url_changes_only_with_the_file() {
        let mut playing = Player {
            state: "play".into(),
            volume: 40,
            elapsed: 12.0,
            duration: 240.0,
            ..Player::default()
        };
        playing.track.file = "Rock/Track 1.flac".into();
        playing.track.title = "Track 1".into();

        let later = Player {
            state: "pause".into(),
            volume: 5,
            elapsed: 199.0,
            duration: 240.0,
            ..playing.clone()
        };
        assert_eq!(
            cover_src(&playing),
            cover_src(&later),
            "a poll that moves the volume re-requested the artwork"
        );

        let mut next = playing.clone();
        next.track.file = "Rock/Track 2.flac".into();
        assert_ne!(
            cover_src(&playing),
            cover_src(&next),
            "the next track kept the previous cover"
        );
    }
}
