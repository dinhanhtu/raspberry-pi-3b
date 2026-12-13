// The client's copy of a control's value: what the reader has typed but not
// sent, beside what the server last said.
//
// A page that polls the server must not put the server's value back under the
// reader's finger mid-gesture, and a submit must leave the field showing what
// was sent rather than the value from before it. Both rules live here so every
// panel gets them the same way.

/// One control. `sent` is the server's last word; `typed` is the reader's, from
/// the first edit until the value is either sent or settled back.
#[derive(Clone, Debug, PartialEq)]
pub struct Draft<T> {
    sent: T,
    typed: Option<T>,
}

impl<T> Draft<T> {
    pub fn new(sent: T) -> Draft<T> {
        Draft { sent, typed: None }
    }

    /// What the control shows: the reader's value while it is unsent, the
    /// server's otherwise.
    pub fn show(&self) -> &T {
        self.typed.as_ref().unwrap_or(&self.sent)
    }

    /// The reader edited the value. It stays in front of every poll until it is
    /// sent or given back.
    pub fn edited(&mut self, value: T) {
        self.typed = Some(value);
    }

    /// Whether a value is waiting to be sent.
    pub fn pending(&self) -> bool {
        self.typed.is_some()
    }

    /// The server answered. A short answer never overwrites an unsent edit: the
    /// reader is still choosing, and the value under their finger is theirs.
    pub fn heard(&mut self, sent: T) {
        if self.typed.is_none() {
            self.sent = sent;
        }
    }

    /// The value went out; the answer can take over immediately and the field
    /// stops being dirty even if the round trip is slow.
    pub fn submitted(&mut self, sent: T) {
        self.sent = sent;
        self.typed = None;
    }

    /// The reader's value was refused (an error came back): give the control
    /// back to the server rather than leaving a rejected value in front of it.
    pub fn rejected(&mut self) {
        self.typed = None;
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_poll_never_overwrites_an_unsent_value() {
        let mut slider = Draft::new(40);
        slider.edited(55);
        slider.heard(40);
        assert_eq!(*slider.show(), 55, "the poll took the value back");
        assert!(slider.pending());
    }

    #[test]
    fn a_poll_moves_the_value_when_nothing_is_unsent() {
        let mut slider = Draft::new(40);
        slider.heard(300);
        assert_eq!(*slider.show(), 300);
        assert!(!slider.pending());
    }

    #[test]
    fn submitting_shows_the_sent_value_and_clears_the_draft() {
        let mut slider = Draft::new(40);
        slider.edited(55);
        slider.submitted(55);
        assert_eq!(*slider.show(), 55);
        assert!(!slider.pending());
        // The next poll can move it again: nothing is being edited.
        slider.heard(60);
        assert_eq!(*slider.show(), 60);
    }

    #[test]
    fn a_refused_value_gives_the_control_back_to_the_server() {
        let mut slider = Draft::new(40);
        slider.edited(55);
        slider.rejected();
        assert_eq!(*slider.show(), 40);
        slider.heard(41);
        assert_eq!(*slider.show(), 41);
    }
}
