// Clippy counts only what is under `#[cfg(test)]` as test code:
// without it, it refuses these tests and the panics they use.
#![cfg(test)]

use std::time::{Duration, Instant};

use flux_notices::{Notice, Notices, SHOWN_FOR, Tone};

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
