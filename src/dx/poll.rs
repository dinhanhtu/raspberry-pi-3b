// When a panel asks the server again, and what it keeps when the answer is bad.
//
// The rules are three and they are pure, so they are tested without a browser:
// a hidden tab does not poll (a phone in a pocket must not keep the Pi awake),
// one request is in flight at a time (a slow host tool would otherwise stack
// them), and a failed poll keeps the last good answer on screen instead of
// blanking the panel.

/// Whether this beat asks the server.
pub fn should_poll(hidden: bool, in_flight: bool) -> bool {
    !hidden && !in_flight
}

/// The value to show after an answer: a good one replaces it, a failed one
/// leaves the panel saying what it last knew.
pub fn keep<T>(last: Option<T>, answer: Result<T, ()>) -> Option<T> {
    match answer {
        Ok(value) => Some(value),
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
        assert_eq!(keep(Some(40u32), Err(())), Some(40));
        assert_eq!(keep(None::<u32>, Err(())), None);
        assert_eq!(keep(Some(40u32), Ok(41)), Some(41));
    }
}
