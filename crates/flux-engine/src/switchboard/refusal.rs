use std::fmt;
use std::time::Instant;

use flux_notices::Notice;

use super::State;

// A thing asked for and not done is said on screen, in the words of
// whatever refused it, and in the log, where `what` says what was
// not done.
pub(super) fn refuse(state: &mut State, what: &str, why: &dyn fmt::Display, now: Instant) {
    log::warn!("{what}: {why}");
    show(state, why, now);
}

// On screen and no more: for what is in the log already.
pub(super) fn show(state: &mut State, why: &dyn fmt::Display, now: Instant) {
    state.notices.say(Notice::warning(why.to_string()), now);
}
