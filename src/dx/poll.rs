// When a panel asks the server again, and what it keeps when the answer is bad.
//
// The rules are pure, so they are tested without a browser: a hidden tab does
// not poll (a phone in a pocket must not keep the Pi answering a panel nobody
// reads), one request is in flight at a time (a slow host tool would otherwise
// stack them), a failed poll keeps the last good answer on screen instead of
// blanking the panel, and an action moves every panel's next beat to now.
//
// `live` is the whole loop in one custom hook, so a panel says which read it
// wants and which interval suits it and owns nothing else.

use std::future::Future;

use dioxus::prelude::*;
use serde::Serialize;
use serde::de::DeserializeOwned;

use crate::dx::nudge::Nudge;
use crate::dx::read::Read;
use crate::dx::timer;

/// How often the poll looks at the nudge, in milliseconds. Short enough that a
/// pressed button is answered as part of the press, long enough that a phone in
/// a pocket is not paying for a timer every frame.
const STEP_MS: u32 = 250;

/// Whether this beat asks the server.
pub fn should_poll(hidden: bool, in_flight: bool) -> bool {
    !hidden && !in_flight
}

/// Whether a panel's wait is over: its own interval has come, or an action
/// moved the nudge since this panel last answered.
pub fn due(waited_ms: u32, interval_ms: u32, nudge: u32, seen: u32) -> bool {
    waited_ms >= interval_ms || nudge != seen
}

/// Wait out a panel's beat, in slices, so an action does not wait for it.
/// Returns the nudge value this beat answered.
pub async fn beat(interval: u64, nudge: Nudge, seen: u32) -> u32 {
    let interval_ms = (interval * 1000) as u32;
    let mut waited = 0;
    loop {
        let now = nudge.read();
        if due(waited, interval_ms, now, seen) {
            return now;
        }
        timer::millis(STEP_MS).await;
        waited += STEP_MS;
    }
}

/// The rule for a panel's read: a value replaces the last one, a read carrying
/// the host's message is not a value, so the last good one stays on screen with
/// the message beside it - which is why the envelope has both fields (FR-015) -
/// and a call that failed outright leaves both as they were.
pub fn keep_read<T: Default>(
    last: Option<Read<T>>,
    answer: Result<Read<T>, ()>,
) -> Option<Read<T>> {
    match answer {
        Ok(read) if read.error.is_none() => Some(read),
        Ok(read) => Some(match last {
            Some(mut last) => {
                last.error = read.error;
                last
            }
            None => read,
        }),
        Err(()) => last,
    }
}

/// Read the tab's visibility into `hidden`, for as long as the panel lives.
pub fn watch_visibility(mut hidden: Signal<bool>) {
    use_future(move || async move {
        let mut watch = document::eval(
            "document.addEventListener('visibilitychange', () => dioxus.send(document.hidden)); \
             dioxus.send(document.hidden);",
        );
        while let Ok(value) = watch.recv::<bool>().await {
            hidden.set(value);
        }
    });
}

/// A panel's answer, kept current.
///
/// The server settles the first one before the page renders, so the markup the
/// browser hydrates is the markup the Pi sent rather than a placeholder; the
/// loop after it only keeps that value fresh. A panel therefore shows an answer
/// from the first byte, and a poll that arrives later never blanks it.
///
/// The error is `RenderError` rather than `dioxus::Result`'s default
/// `CapturedError`, because `?` must pass the suspense of the first read
/// through to the component that called this.
pub fn live<T, F, Fut>(
    interval: u64,
    read: F,
) -> std::result::Result<Memo<Option<Read<T>>>, RenderError>
where
    T: Default + Clone + PartialEq + Serialize + DeserializeOwned + 'static,
    F: Fn() -> Fut + Copy + 'static,
    Fut: Future<Output = std::result::Result<Read<T>, ServerFnError>> + 'static,
{
    let nudge = use_context::<Nudge>();
    let boot = use_server_future(read)?;
    let mut latest = use_signal(|| None::<Read<T>>);
    let mut in_flight = use_signal(|| false);
    let hidden = use_signal(|| false);
    watch_visibility(hidden);

    use_future(move || async move {
        let mut seen = nudge.read();
        loop {
            seen = beat(interval, nudge, seen).await;
            if should_poll(hidden.cloned(), in_flight.cloned()) {
                in_flight.set(true);
                let answer = read().await.map_err(|_| ());
                latest.set(keep_read(latest.cloned(), answer));
                in_flight.set(false);
            }
        }
    });

    // A poll answer wins over the settled one, and the settled one stands in
    // until a poll has answered: the first paint is never empty on the Pi.
    Ok(use_memo(move || {
        latest().or_else(|| boot().and_then(std::result::Result::ok))
    }))
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_hidden_tab_does_not_poll() {
        assert!(should_poll(false, false));
        assert!(!should_poll(true, false), "a pocketed phone must not poll");
        assert!(!should_poll(true, true));
    }

    #[test]
    fn a_request_in_flight_holds_the_next_beat_back() {
        assert!(!should_poll(false, true));
    }

    #[test]
    fn an_action_moves_the_beat_to_now() {
        // Nothing waited yet, so the interval is far from over - but the
        // counter moved past the value this panel answered.
        assert!(due(0, 3000, 8, 7));
        assert!(!due(0, 3000, 7, 7));
        assert!(
            due(3000, 3000, 7, 7),
            "the interval alone still ends a wait"
        );
        assert!(due(3000, 3000, 9, 7));
    }

    #[test]
    fn a_failed_poll_keeps_the_last_answer() {
        let last = Some(Read::ok(40u32));
        assert_eq!(
            keep_read(last.clone(), Err(())).map(|read| read.value),
            Some(40)
        );
        assert_eq!(keep_read(None::<Read<u32>>, Err(())), None);
        assert_eq!(
            keep_read(last, Ok(Read::ok(41))).map(|read| read.value),
            Some(41)
        );
    }

    #[test]
    fn a_host_error_keeps_the_last_value_and_carries_the_message() {
        let last = Some(Read::ok(40u32));
        let arrived = keep_read(last, Ok(Read::failed("amixer: not found")));
        let shown = arrived.expect("the last good value must stay on screen");
        assert_eq!(shown.value, 40);
        assert_eq!(shown.error.as_deref(), Some("amixer: not found"));
    }

    #[test]
    fn the_first_ever_read_has_nothing_to_fall_back_on() {
        let arrived = keep_read(None, Ok(Read::<u32>::failed("mpd: refused")));
        assert_eq!(arrived.expect("a message is still an answer").value, 0);
    }

    #[test]
    fn a_good_poll_clears_the_message_left_by_a_bad_one() {
        // The panel is showing a stale value with the host's message beside it;
        // a poll that finally answers must drop the message, not keep it.
        let stale = Some(Read {
            value: 40u32,
            error: Some("amixer: not found".into()),
        });
        let fresh =
            keep_read(stale, Ok(Read::ok(41))).expect("the recovered value stays on screen");
        assert_eq!(fresh.value, 41);
        assert_eq!(fresh.error, None, "the stale marker did not clear");
    }
}
