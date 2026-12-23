use std::time::Duration;

use alacritty_terminal::vte::ansi::Timeout;

// The library's parser holds back the bytes of a batch (mode 2026)
// for as long as its timer says one is pending, and its own timer
// reads the clock. This one is never pending, so every byte reaches
// the screen as it is fed and no clock is read: whether a batch is
// held is for whoever is told of its begin and its end.
#[derive(Clone, Copy, Debug, Default)]
pub(crate) struct NeverHolds;

impl Timeout for NeverHolds {
    fn set_timeout(&mut self, _duration: Duration) {}

    fn clear_timeout(&mut self) {}

    fn pending_timeout(&self) -> bool {
        false
    }
}
