use std::time::{Duration, Instant};

use flux_config::{FileError, WriteError};
use flux_engine::{News, NotSaved, State};
use flux_input::Input;
use flux_keys::Action;
use flux_notices::SHOWN_FOR;
use flux_testlog::logged;
use flux_testscene::HalfItsSize;

use crate::drive::{Drive as _, chord_of, flux, key_of, with_tabs};

const TOO_SMALL: &str = "the pane in focus is too small to split";

// A split down refused at `at`: the third, in a window this high.
fn refused_a_split(at: Instant) -> State {
    let mut state = flux();
    state.act(Action::SplitDown);
    state.act(Action::SplitDown);
    state.run(Action::SplitDown, at);
    state
}

fn said_at(state: &State, at: Instant) -> Vec<String> {
    state
        .draw_list(&HalfItsSize, at)
        .texts()
        .map(|text| text.content.clone())
        .collect()
}

#[test]
fn a_split_refused_is_said_on_screen_for_four_seconds() {
    let t0 = Instant::now();
    let state = refused_a_split(t0);
    let pill = state.theme().ui.notice_bg;
    let pills = |at| {
        let list = state.draw_list(&HalfItsSize, at);
        list.rects().filter(|&(_, color)| color == pill).count()
    };
    let shown = t0 + Duration::from_secs(3);
    assert!(said_at(&state, t0).contains(&TOO_SMALL.to_owned()));
    assert!(said_at(&state, shown).contains(&TOO_SMALL.to_owned()));
    assert_eq!(pills(shown), 1);
    assert!(!said_at(&state, t0 + SHOWN_FOR).contains(&TOO_SMALL.to_owned()));
    assert_eq!(pills(t0 + SHOWN_FOR), 0);
}

#[test]
fn a_tab_refused_is_said_on_screen_too() {
    let mut state = with_tabs(64);
    let t0 = Instant::now();
    state.run(Action::NewTab, t0);
    let words = "64 tabs are open, the most there may be".to_owned();
    assert!(said_at(&state, t0).contains(&words));
}

#[test]
fn a_split_refused_by_its_key_is_said_at_the_moment_of_the_key() {
    let mut state = flux();
    state.act(Action::SplitDown);
    state.act(Action::SplitDown);
    let chord = chord_of(Action::SplitDown);
    let _modifiers = state.given(Input::Modifiers(chord.modifiers));
    let t0 = Instant::now();
    assert!(
        state.input(key_of(chord), &HalfItsSize, t0),
        "the notice is new"
    );
    assert_eq!(state.next_wake(t0), Some(t0 + SHOWN_FOR));
}

#[test]
fn the_clock_takes_a_notice_down_once_and_says_when_it_will() {
    let t0 = Instant::now();
    let mut state = refused_a_split(t0);
    let shown = t0 + Duration::from_secs(3);
    assert_eq!(state.next_wake(t0), Some(t0 + SHOWN_FOR));
    assert!(!state.tick(shown), "still up: nothing new to draw");
    assert_eq!(state.next_wake(shown), Some(t0 + SHOWN_FOR));
    assert!(state.tick(t0 + SHOWN_FOR), "it came down");
    assert!(!state.tick(t0 + SHOWN_FOR), "once");
    assert_eq!(state.next_wake(t0 + SHOWN_FOR), None);
}

#[test]
fn a_second_refusal_starts_the_notices_time_again() {
    let t0 = Instant::now();
    let mut state = refused_a_split(t0);
    let again = t0 + Duration::from_secs(3);
    state.run(Action::SplitDown, again);
    assert_eq!(state.next_wake(again), Some(again + SHOWN_FOR));
    assert!(
        !state.tick(t0 + SHOWN_FOR),
        "the first one's time is not its"
    );
    assert!(said_at(&state, t0 + SHOWN_FOR).contains(&TOO_SMALL.to_owned()));
}

#[test]
fn with_nothing_said_the_clock_changes_nothing_and_there_is_nothing_to_wake_for() {
    let mut state = flux();
    let now = Instant::now();
    assert!(!state.tick(now));
    assert_eq!(state.next_wake(now), None);
    state.act(Action::SplitDown);
    assert_eq!(state.next_wake(now), None, "a split that was made");
}

// Told by the thread that writes the settings file, and said as an
// action refused is: the error's own words, cause by cause. That
// thread said it in the log, so the state does not say it there again.
#[test]
fn a_setting_not_saved_is_said_on_screen_as_a_warning_and_not_in_the_log_again() {
    let mut state = flux();
    let t0 = Instant::now();
    let not_saved = News::NotSaved(NotSaved {
        changes: "[sidebar] width = 300".to_owned(),
        cause: WriteError::Unread(FileError::NotAFile),
    });
    let (changed, lines) = logged(|| state.hear(not_saved, t0));
    assert!(changed, "the notice is new");
    let words = "[sidebar] width = 300 is not saved: \
                 the file as it stands cannot be used: not a plain file";
    assert!(said_at(&state, t0).contains(&words.to_owned()));
    let pill = state.theme().ui.notice_bg;
    let list = state.draw_list(&HalfItsSize, t0);
    assert_eq!(list.rects().filter(|&(_, color)| color == pill).count(), 1);
    assert_eq!(state.next_wake(t0), Some(t0 + SHOWN_FOR));
    assert_eq!(lines, [], "at any level");
}
