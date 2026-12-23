use std::collections::VecDeque;
use std::fmt;

use crate::finder::Found;
use crate::happened::Happened;
use crate::screen_buffer::ScreenBuffer;
use crate::tell::tell;

// Bytes on their way to a screen, a step at a time. Each step feeds
// the screen up to the last byte of the next thing that happens in
// them, and no further, and gives that thing: until the step after,
// the screen read through `screen` is the screen as it was at that
// byte. It is the only way in, and it holds the screen for as long
// as it lives, so nobody is told of a thing with the screen behind
// it or ahead of it. The things one sequence holds (a clear and a
// switch in one set of modes) are told one after another with the
// screen at that sequence's last byte.
//
// Whoever is told can read the screen at a thing and no more: it
// cannot stop there, as nothing gives the bytes not yet fed and a
// feed let go feeds them, and it cannot change the screen, which
// `screen` only lends to read. It is a stepper, and not a function
// called back, so that both can be added without a new shape: the
// step that lifts rows off the screen adds the way to stop and the
// verb that changes the screen.
#[must_use = "the bytes reach the screen as the feed is stepped"]
pub struct Feed<'a> {
    screen: &'a mut ScreenBuffer,
    rest: &'a [u8],
    found: Vec<Found>,
    told: VecDeque<Happened>,
}

impl<'a> Feed<'a> {
    pub(crate) const fn new(screen: &'a mut ScreenBuffer, bytes: &'a [u8]) -> Self {
        Self {
            screen,
            rest: bytes,
            found: Vec::new(),
            told: VecDeque::new(),
        }
    }

    // The next thing that happened, the screen now fed as far as
    // its last byte. `None` once every byte is fed and everything
    // told.
    pub fn step(&mut self) -> Option<Happened> {
        loop {
            if let Some(next) = self.told.pop_front() {
                return Some(next);
            }
            if self.rest.is_empty() {
                return None;
            }
            self.advance();
        }
    }

    #[must_use]
    pub const fn screen(&self) -> &ScreenBuffer {
        self.screen
    }

    fn advance(&mut self) {
        let before = self.screen.in_front();
        let read = self.screen.find(self.rest, &mut self.found);
        let (shown, rest) = cut(self.rest, read);
        self.rest = rest;
        self.screen.show(shown);
        let answers = self.screen.answers();
        let after = self.screen.in_front();
        tell(&mut self.told, answers, &mut self.found, before, after);
    }
}

// The bytes read, and those left. The parser reads at least one byte
// of any it is handed and never more than it was handed.
fn cut(bytes: &[u8], read: usize) -> (&[u8], &[u8]) {
    match bytes.split_at_checked(read) {
        Some((shown, rest)) if !shown.is_empty() => (shown, rest),
        _ => {
            log::error!(
                "Flux's parser read {read} of {} bytes: all of them are shown, and the screen and what is told of it may no longer agree",
                bytes.len()
            );
            (bytes, &[])
        }
    }
}

// A feed let go of early still feeds every byte, so the screen never
// loses one. What happened in those bytes is told to nobody, which
// is a bug in whoever let go.
impl Drop for Feed<'_> {
    fn drop(&mut self) {
        if self.rest.is_empty() && self.told.is_empty() {
            return;
        }
        let unfed = self.rest.len();
        let mut untold: usize = 0;
        while self.step().is_some() {
            untold += 1;
        }
        log::error!(
            "a feed was let go with {unfed} bytes not yet fed: they are fed now, and the {untold} things not yet told are told to nobody"
        );
    }
}

// Without the bytes, which are what a program wrote.
impl fmt::Debug for Feed<'_> {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.debug_struct("Feed")
            .field("unfed", &self.rest.len())
            .field("untold", &self.told.len())
            .finish_non_exhaustive()
    }
}

#[cfg(test)]
mod tests {
    use flux_testlog::logged;
    use log::Level;

    use super::cut;

    #[test]
    fn bytes_are_cut_where_the_parser_stopped() {
        assert_eq!(cut(b"abcd", 3), (&b"abc"[..], &b"d"[..]));
        assert_eq!(cut(b"abcd", 4), (&b"abcd"[..], &b""[..]));
    }

    #[test]
    fn a_count_no_parser_gives_shows_every_byte_and_is_an_error_in_the_log() {
        for read in [0, 5] {
            let (cut, lines) = logged(|| cut(b"abcd", read));
            assert_eq!(cut, (&b"abcd"[..], &b""[..]), "{read}");
            assert_eq!(
                lines,
                [(
                    Level::Error,
                    format!(
                        "Flux's parser read {read} of 4 bytes: all of them are shown, and the screen and what is told of it may no longer agree"
                    )
                )]
            );
        }
    }
}
