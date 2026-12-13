// When a panel asks the server again, and what it keeps when the answer is bad.
//
// The rules are three and they are pure, so they are tested without a browser:
// a hidden tab does not poll (a phone in a pocket must not keep the Pi awake),
// one request is in flight at a time (a slow host tool would otherwise stack
// them), and a failed poll keeps the last good answer on screen instead of
// blanking the panel.
use crate::dx::read::Read;

/// Whether this beat asks the server.
pub fn should_poll(hidden: bool, in_flight: bool) -> bool {
    !hidden && !in_flight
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
}
