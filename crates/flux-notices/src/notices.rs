use std::time::{Duration, Instant};

use crate::constants::SHOWN_FOR;

// The old Flux's: how a notice reads. A warning asks for care (a
// thing refused, a failure); information states a fact.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Tone {
    Warning,
    Info,
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Notice {
    pub text: String,
    pub tone: Tone,
}

impl Notice {
    #[must_use]
    pub const fn warning(text: String) -> Self {
        Self {
            text,
            tone: Tone::Warning,
        }
    }

    #[must_use]
    pub const fn info(text: String) -> Self {
        Self {
            text,
            tone: Tone::Info,
        }
    }
}

// The one line Flux puts up for a few seconds, the old Flux's rules:
// which notice shows at a moment, and when that next changes. It
// never asks the time. Whoever asks it a thing hands it the moment,
// so each rule is tested with made-up times. It knows nothing of
// windows or drawing.
#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct Notices {
    passing: Option<(Notice, Instant)>,
}

impl Notices {
    #[must_use]
    pub const fn new() -> Self {
        Self { passing: None }
    }

    // In place of any notice showing.
    pub fn say(&mut self, notice: Notice, now: Instant) {
        self.passing = Some((notice, now));
    }

    #[must_use]
    pub fn current(&self, now: Instant) -> Option<&Notice> {
        self.passing
            .as_ref()
            .filter(|(_, since)| live(*since, SHOWN_FOR, now))
            .map(|(notice, _)| notice)
    }

    // A notice whose time is up comes down. True when one did: what
    // is on screen has changed with no input to say so.
    pub fn expire(&mut self, now: Instant) -> bool {
        let up = self
            .passing
            .as_ref()
            .is_some_and(|(_, since)| !live(*since, SHOWN_FOR, now));
        if up {
            self.passing = None;
        }
        up
    }

    // The next moment after `now` at which `current` changes by the
    // clock alone, for whoever must wake then. None when nothing is
    // on a clock. A notice is gone at its deadline, so waking then is
    // soon enough.
    #[must_use]
    pub fn deadline(&self, now: Instant) -> Option<Instant> {
        self.passing
            .as_ref()
            .map(|(_, since)| *since + SHOWN_FOR)
            .filter(|at| *at > now)
    }
}

// One rule for the words and for the wake-up: gone at the deadline
// itself. A moment before `since` counts as `since`.
fn live(since: Instant, window: Duration, now: Instant) -> bool {
    now.saturating_duration_since(since) < window
}
