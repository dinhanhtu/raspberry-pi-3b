// A stereo level meter for the wired output, pinned to the top or the bottom of
// every page, in three looks: LED bars, analog needles and tall columns.
//
// The Pi measures the frames its delay stage hands the card (`host::meter`) and
// pushes the readings over a socket (`feed`). Where the hop carries no sockets the
// meter asks for them a few times a second instead. The look and the edge are the
// phone's own choice, kept in its local storage, so neither is a setting the Pi
// has to carry.
//
// The motion is the page's: each reading moves a bar or a needle to its new place
// and the stylesheet glides it there.

mod ballistics;
mod draw;
mod feed;
mod screen;

use dioxus::prelude::*;

use crate::dx::{api, poll, theme, timer};
use ballistics::{AMBER_DB, Channel, RED_DB, db, fraction};
use draw::{needles, rails};
use feed::Feed;

/// How often the Pi is asked when the socket is not available.
const POLL_MS: u32 = 120;
/// How often the Pi pushes; the ballistics step by the same amount per reading.
const PUSH_MS: u32 = 50;
/// A socket that has said nothing for this long is dead, whatever it claims.
const QUIET_MS: u32 = 2_000;
/// Before the socket is tried again after it ended.
const RETRY_MS: u32 = 3_000;
const LOOK_KEY: &str = "pidash-meter";
const EDGE_KEY: &str = "pidash-meter-edge";

#[derive(Clone, Copy, PartialEq, Eq)]
enum Look {
    Bars,
    Needle,
    Tall,
}

impl Look {
    const ALL: [Look; 3] = [Look::Bars, Look::Needle, Look::Tall];

    fn key(self) -> &'static str {
        match self {
            Look::Bars => "bars",
            Look::Needle => "needle",
            Look::Tall => "tall",
        }
    }

    fn label(self) -> &'static str {
        match self {
            Look::Bars => "Bars",
            Look::Needle => "Needle",
            Look::Tall => "Tall",
        }
    }

    fn from_key(key: &str) -> Option<Look> {
        Look::ALL.into_iter().find(|look| look.key() == key)
    }

    /// The look a tap on the button moves to.
    fn next(self) -> Look {
        let at = Look::ALL.iter().position(|look| *look == self).unwrap_or(0);
        Look::ALL[(at + 1) % Look::ALL.len()]
    }
}

#[derive(Clone, Copy, PartialEq, Eq)]
enum Edge {
    Top,
    Bottom,
}

impl Edge {
    fn key(self) -> &'static str {
        match self {
            Edge::Top => "top",
            Edge::Bottom => "bottom",
        }
    }

    fn label(self) -> &'static str {
        match self {
            Edge::Top => "Top",
            Edge::Bottom => "Bottom",
        }
    }

    fn from_key(key: &str) -> Option<Edge> {
        [Edge::Top, Edge::Bottom]
            .into_iter()
            .find(|edge| edge.key() == key)
    }

    fn other(self) -> Edge {
        match self {
            Edge::Top => Edge::Bottom,
            Edge::Bottom => Edge::Top,
        }
    }
}

/// Keep a choice for the next visit. Private browsing may refuse the write; the
/// choice still holds for this page.
fn remember(key: &str, value: &str) {
    document::eval(&format!(
        "try{{localStorage.setItem('{key}','{value}')}}catch(e){{}}"
    ));
}

/// Move every channel on by one reading.
fn feed_channels(mut channels: Signal<[Channel; 2]>, rms: [u16; 2], peak: [u16; 2], dt_ms: u32) {
    channels.with_mut(|channels| {
        for (at, channel) in channels.iter_mut().enumerate() {
            channel.step(db(rms[at]), db(peak[at]), dt_ms);
        }
    });
}

#[component]
pub fn StereoMeter() -> Element {
    let mut look = use_signal(|| Look::Bars);
    let mut edge = use_signal(|| Edge::Top);
    let channels = use_signal(|| [Channel::silent(); 2]);
    let mut pushed = use_signal(|| false);
    let hidden = use_signal(|| false);
    poll::watch_visibility(hidden);
    let mut full = use_signal(|| false);
    screen::watch(full);
    let mut scheme = theme::use_theme();

    // The saved choices are read after the first paint, so the server's markup
    // and the browser's first render are the same and hydration has nothing to fix.
    use_future(move || async move {
        let mut saved = document::eval(&format!(
            "try{{dioxus.send([localStorage.getItem('{LOOK_KEY}'),localStorage.getItem('{EDGE_KEY}')])}}catch(e){{dioxus.send([null,null])}}"
        ));
        if let Ok([look_key, edge_key]) = saved.recv::<[Option<String>; 2]>().await {
            if let Some(found) = look_key.as_deref().and_then(Look::from_key) {
                look.set(found);
            }
            if let Some(found) = edge_key.as_deref().and_then(Edge::from_key) {
                edge.set(found);
            }
        }
    });

    // The socket, kept open while the page is shown and reopened when it ends.
    use_future(move || async move {
        loop {
            while hidden() {
                timer::millis(500).await;
            }
            let feed = Feed::open(move |read| {
                pushed.set(true);
                feed_channels(channels, read.rms, read.peak, PUSH_MS);
            });
            if let Some(feed) = feed {
                let (mut seen, mut quiet) = (feed.heard(), 0);
                while !feed.closed() && !hidden() && quiet < QUIET_MS {
                    timer::millis(250).await;
                    let now = feed.heard();
                    quiet = if now == seen { quiet + 250 } else { 0 };
                    seen = now;
                }
            }
            pushed.set(false);
            timer::millis(RETRY_MS).await;
        }
    });

    // The fallback: asking, for as long as nothing is being pushed.
    use_future(move || async move {
        let mut seq = 0;
        loop {
            timer::millis(POLL_MS).await;
            if hidden() || pushed() {
                continue;
            }
            // A failed ask reads as silence, so the bars sink rather than freeze.
            let (rms, peak) = match api::meter_read(seq).await {
                Ok(read) => {
                    seq = read.value.seq;
                    (read.value.rms, read.value.peak)
                }
                Err(_) => ([0; 2], [0; 2]),
            };
            feed_channels(channels, rms, peak, POLL_MS);
        }
    });

    // The scale's colour changes are the same numbers the bars are scaled by.
    let zones = format!(
        "--amber: {:.1}%; --red: {:.1}%",
        100.0 * fraction(AMBER_DB),
        100.0 * fraction(RED_DB)
    );
    let shown = channels();
    rsx! {
        // The wrapper keeps the bar's room in the page; the bar itself is fixed.
        div {
            class: "meter-pin",
            "data-edge": "{edge().key()}",
            "data-look": "{look().key()}",
            "data-full": "{full()}",
            style: "{zones}",
            div { class: "meter",
                div { class: "meter-body",
                    match look() {
                        Look::Bars => rails(false, shown),
                        Look::Tall => rails(true, shown),
                        Look::Needle => needles(shown),
                    }
                }
                div { class: "meter-tools",
                    button {
                        r#type: "button",
                        class: "meter-tool",
                        title: "Meter style",
                        onclick: move |_| {
                            let next = look().next();
                            look.set(next);
                            remember(LOOK_KEY, next.key());
                        },
                        "{look().label()}"
                    }
                    button {
                        r#type: "button",
                        class: "meter-tool",
                        title: "Move the meter to the other edge",
                        onclick: move |_| {
                            let next = edge().other();
                            edge.set(next);
                            remember(EDGE_KEY, next.key());
                        },
                        "{edge().label()}"
                    }
                    button {
                        r#type: "button",
                        class: "meter-tool",
                        title: "Show the meter on the whole screen",
                        onclick: move |_| {
                            let next = !full();
                            full.set(next);
                            screen::set(next);
                        },
                        if full() {
                            "Exit"
                        } else {
                            "Full"
                        }
                    }
                    button {
                        r#type: "button",
                        class: "meter-tool",
                        title: "Colour scheme: follow the system, light or dark",
                        onclick: move |_| {
                            let next = scheme().next();
                            scheme.set(next);
                            theme::apply(next);
                        },
                        "Theme: {scheme().label()}"
                    }
                }
            }
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_saved_look_is_read_back_and_a_stale_one_is_ignored() {
        for look in Look::ALL {
            assert!(Look::from_key(look.key()) == Some(look));
        }
        assert!(Look::from_key("lcd").is_none());
    }

    #[test]
    fn the_style_button_visits_every_look_and_comes_back() {
        let mut look = Look::Bars;
        let mut seen = Vec::new();
        for _ in Look::ALL {
            look = look.next();
            seen.push(look.key());
        }
        assert_eq!(seen, ["needle", "tall", "bars"]);
    }

    #[test]
    fn a_saved_edge_is_read_back_and_a_stale_one_is_ignored() {
        for edge in [Edge::Top, Edge::Bottom] {
            assert!(Edge::from_key(edge.key()) == Some(edge));
            assert!(edge.other() != edge);
        }
        assert!(Edge::from_key("left").is_none());
    }
}
