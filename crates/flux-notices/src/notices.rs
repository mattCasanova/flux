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

#[cfg(test)]
mod tests {
    use std::time::{Duration, Instant};

    use super::{Notice, Notices, Tone};
    use crate::constants::SHOWN_FOR;

    fn saved() -> Notice {
        Notice::info("saved".to_owned())
    }

    #[test]
    fn a_notice_is_a_warning_or_information() {
        assert_eq!(Notice::warning("no".to_owned()).tone, Tone::Warning);
        assert_eq!(saved().tone, Tone::Info);
        assert_eq!(saved().text, "saved");
    }

    #[test]
    fn a_notice_shows_for_its_time_and_no_longer() {
        let mut notices = Notices::new();
        let t0 = Instant::now();
        assert_eq!(notices.current(t0), None);
        assert_eq!(notices.deadline(t0), None);
        notices.say(saved(), t0);
        assert_eq!(notices.current(t0), Some(&saved()));
        assert_eq!(notices.deadline(t0), Some(t0 + SHOWN_FOR));
        let almost = t0 + SHOWN_FOR.saturating_sub(Duration::from_millis(1));
        assert_eq!(notices.current(almost), Some(&saved()));
        assert_eq!(notices.deadline(almost), Some(t0 + SHOWN_FOR));
        assert_eq!(
            notices.current(t0 + SHOWN_FOR),
            None,
            "gone at the deadline"
        );
        assert_eq!(
            notices.deadline(t0 + SHOWN_FOR),
            None,
            "and none to wake for"
        );
    }

    #[test]
    fn a_later_notice_takes_the_place_of_the_one_showing_and_starts_its_own_time() {
        let mut notices = Notices::new();
        let t0 = Instant::now();
        let t1 = t0 + Duration::from_secs(1);
        notices.say(Notice::info("one".to_owned()), t0);
        notices.say(Notice::warning("two".to_owned()), t1);
        assert_eq!(
            notices.current(t0 + Duration::from_secs(2)),
            Some(&Notice::warning("two".to_owned()))
        );
        assert_eq!(notices.deadline(t1), Some(t1 + SHOWN_FOR));
        assert_eq!(
            notices.current(t0 + SHOWN_FOR),
            Some(&Notice::warning("two".to_owned())),
            "past the first one's time, within its own"
        );
    }

    #[test]
    fn a_notice_comes_down_once_when_its_time_is_up() {
        let mut notices = Notices::new();
        let t0 = Instant::now();
        assert!(!notices.expire(t0), "none is up");
        notices.say(saved(), t0);
        assert!(!notices.expire(t0 + Duration::from_secs(3)), "not yet");
        assert_eq!(notices.current(t0 + Duration::from_secs(3)), Some(&saved()));
        assert!(notices.expire(t0 + SHOWN_FOR));
        assert!(!notices.expire(t0 + SHOWN_FOR), "it came down once");
        assert_eq!(notices, Notices::new());
    }

    #[test]
    fn a_moment_before_a_notice_was_said_is_no_reason_to_take_it_down() {
        let mut notices = Notices::new();
        let t0 = Instant::now();
        let later = t0 + Duration::from_secs(10);
        notices.say(saved(), later);
        assert_eq!(notices.current(t0), Some(&saved()));
        assert!(!notices.expire(t0));
        assert_eq!(notices.deadline(t0), Some(later + SHOWN_FOR));
    }
}
