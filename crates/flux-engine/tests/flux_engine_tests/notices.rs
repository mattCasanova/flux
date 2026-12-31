use std::time::{Duration, Instant};

use crate::drive::{Drive as _, chord_of, flux, handed, key_of, with_tabs};
use flux_config::{Config, FileError, WriteError};
use flux_engine::{FaceNamed, News, NotSaved, Router, SettingsRead, TabsNews};
use flux_input::Input;
use flux_keys::Action;
use flux_notices::SHOWN_FOR;
use flux_testlog::logged;
use flux_testscene::default_theme;

use crate::live::at_the_start;

const TOO_SMALL: &str = "the pane in focus is too small to split";

// A split across refused at `at`: the third, in a window this wide.
fn refused_a_split(at: Instant) -> Router {
    let mut router = flux();
    router.act(Action::SplitRight);
    router.act(Action::SplitRight);
    router.run(Action::SplitRight, handed(at));
    router
}

fn said_at(router: &Router, at: Instant) -> Vec<String> {
    router
        .draw_list(handed(at))
        .texts()
        .map(|text| text.content.clone())
        .collect()
}

#[test]
fn a_split_refused_is_said_on_screen_for_four_seconds() {
    let t0 = Instant::now();
    let router = refused_a_split(t0);
    let pill = router.theme().ui.notice_bg;
    let pills = |at| {
        let list = router.draw_list(handed(at));
        list.rects().filter(|&(_, color)| color == pill).count()
    };
    let shown = t0 + Duration::from_secs(3);
    assert!(said_at(&router, t0).contains(&TOO_SMALL.to_owned()));
    assert!(said_at(&router, shown).contains(&TOO_SMALL.to_owned()));
    assert_eq!(pills(shown), 1);
    assert!(!said_at(&router, t0 + SHOWN_FOR).contains(&TOO_SMALL.to_owned()));
    assert_eq!(pills(t0 + SHOWN_FOR), 0);
}

#[test]
fn a_tab_refused_is_said_on_screen_too() {
    let mut router = with_tabs(64);
    let t0 = Instant::now();
    router.run(Action::NewTab, handed(t0));
    let words = "64 tabs are open, the most there may be".to_owned();
    assert!(said_at(&router, t0).contains(&words));
}

#[test]
fn a_split_refused_by_its_key_is_said_at_the_moment_of_the_key() {
    let mut router = flux();
    router.act(Action::SplitRight);
    router.act(Action::SplitRight);
    let chord = chord_of(Action::SplitRight);
    let _modifiers = router.given(Input::Modifiers(chord.modifiers));
    let t0 = Instant::now();
    assert!(router.input(key_of(chord), handed(t0)), "the notice is new");
    assert_eq!(router.next_wake(t0), Some(t0 + SHOWN_FOR));
}

#[test]
fn the_clock_takes_a_notice_down_once_and_says_when_it_will() {
    let t0 = Instant::now();
    let mut router = refused_a_split(t0);
    let shown = t0 + Duration::from_secs(3);
    assert_eq!(router.next_wake(t0), Some(t0 + SHOWN_FOR));
    assert!(!router.tick(shown), "still up: nothing new to draw");
    assert_eq!(router.next_wake(shown), Some(t0 + SHOWN_FOR));
    assert!(router.tick(t0 + SHOWN_FOR), "it came down");
    assert!(!router.tick(t0 + SHOWN_FOR), "once");
    assert_eq!(router.next_wake(t0 + SHOWN_FOR), None);
}

#[test]
fn a_second_refusal_starts_the_notices_time_again() {
    let t0 = Instant::now();
    let mut router = refused_a_split(t0);
    let again = t0 + Duration::from_secs(3);
    router.run(Action::SplitRight, handed(again));
    assert_eq!(router.next_wake(again), Some(again + SHOWN_FOR));
    assert!(
        !router.tick(t0 + SHOWN_FOR),
        "the first one's time is not its"
    );
    assert!(said_at(&router, t0 + SHOWN_FOR).contains(&TOO_SMALL.to_owned()));
}

#[test]
fn with_nothing_said_the_clock_changes_nothing_and_there_is_nothing_to_wake_for() {
    let mut router = flux();
    let now = Instant::now();
    assert!(!router.tick(now));
    assert_eq!(router.next_wake(now), None);
    router.act(Action::SplitRight);
    assert_eq!(router.next_wake(now), None, "a split that was made");
}

// Told by the thread that writes the settings file, and said as an
// action refused is: the error's own words, cause by cause. That
// thread said it in the log, so the state does not say it there again.
#[test]
fn a_setting_not_saved_is_said_on_screen_as_a_warning_and_not_in_the_log_again() {
    let mut router = flux();
    let t0 = Instant::now();
    let not_saved = News::NotSaved(NotSaved {
        changes: vec![flux_config::rows::SIDEBAR_WIDTH.set_to(300.0)],
        cause: WriteError::Unread(FileError::NotAFile),
    });
    let (changed, lines) = logged(|| router.hear(not_saved, handed(t0)));
    assert!(changed, "the notice is new");
    let words = "[sidebar] width = 300 is not saved: \
                 the file as it stands cannot be used: not a plain file";
    assert!(said_at(&router, t0).contains(&words.to_owned()));
    let pill = router.theme().ui.notice_bg;
    let list = router.draw_list(handed(t0));
    assert_eq!(list.rects().filter(|&(_, color)| color == pill).count(), 1);
    assert_eq!(router.next_wake(t0), Some(t0 + SHOWN_FOR));
    assert_eq!(lines, [], "at any level");
}

// The sidebar's key pressed, and its line of the file not written for
// `cause`. True when that is said on screen.
fn a_key_s_line_is_not_saved(router: &mut Router, cause: WriteError, at: Instant) -> bool {
    router.act(Action::ToggleSidebar);
    let changes = router.asked_to_save();
    assert_eq!(changes.len(), 1, "{changes:?}");
    router.hear(News::NotSaved(NotSaved { changes, cause }), handed(at))
}

fn read_with(problems: &[&str]) -> News {
    News::Settings(SettingsRead::Taken {
        live: at_the_start(),
        theme: Box::new(default_theme()),
        theme_named: None,
        problems: problems.iter().map(|&problem| problem.to_owned()).collect(),
        face: FaceNamed::of(&Config::default()),
    })
}

// A person who pressed the key asked to hide the sidebar, and it is
// hidden. That the file does not hold it is said once, and not at every
// press.
#[test]
fn a_key_s_line_that_is_not_saved_is_said_once_until_the_file_is_read_again() {
    let mut router = flux();
    let t0 = Instant::now();
    assert!(a_key_s_line_is_not_saved(
        &mut router,
        WriteError::ReadOnly,
        t0
    ));
    let words = "[sidebar] visible = false is not saved: the file is read-only";
    assert!(said_at(&router, t0).contains(&words.to_owned()));

    let later = t0 + SHOWN_FOR + Duration::from_secs(1);
    assert!(!a_key_s_line_is_not_saved(
        &mut router,
        WriteError::ReadOnly,
        later
    ));
    let said = said_at(&router, later);
    assert!(
        !said.iter().any(|text| text.contains("not saved")),
        "{said:?}"
    );

    let _nothing_new = router.hear(read_with(&[]), handed(later));
    assert!(
        a_key_s_line_is_not_saved(&mut router, WriteError::ReadOnly, later),
        "the file has changed since it was said"
    );
}

// Flux makes no settings file of its own accord, and a person who has
// none is missing nothing.
#[test]
fn with_no_settings_file_a_key_s_line_is_never_said_on_screen() {
    let mut router = flux();
    let t0 = Instant::now();
    for _ in 0..2_u8 {
        assert!(!a_key_s_line_is_not_saved(
            &mut router,
            WriteError::NoFile,
            t0
        ));
    }
    let said = said_at(&router, t0);
    assert!(
        !said.iter().any(|text| text.contains("not saved")),
        "{said:?}"
    );
}

// Flux reads the file again after each line it writes there: a problem
// that stands in it would be said at every press of a key.
#[test]
fn a_problem_the_read_before_found_too_is_not_said_again() {
    const SIZE: &str = "[font] size is 100000, and can be 200 at most";
    const WIDTH: &str = "[sidebar] width is 2, and must be 120 at least";
    let mut router = flux();
    let t0 = Instant::now();
    assert!(router.hear(read_with(&[SIZE]), handed(t0)));
    assert!(said_at(&router, t0).contains(&SIZE.to_owned()));

    let later = t0 + SHOWN_FOR + Duration::from_secs(1);
    assert!(!router.hear(read_with(&[SIZE]), handed(later)), "old news");
    assert!(!said_at(&router, later).contains(&SIZE.to_owned()));

    assert!(router.hear(read_with(&[SIZE, WIDTH]), handed(later)));
    assert!(
        said_at(&router, later).contains(&WIDTH.to_owned()),
        "the new"
    );

    let last = later + SHOWN_FOR + Duration::from_secs(1);
    assert!(router.hear(read_with(&[SIZE]), handed(last)));
    assert!(
        said_at(&router, last).contains(&SIZE.to_owned()),
        "one has gone: the one left standing"
    );
    assert!(!router.hear(read_with(&[]), handed(last)), "all gone");
}

// The old Flux's words. Whoever met it said why in the log, so the state
// says nothing there. A second Flux beside the first is no fault, and is
// not said as a warning.
#[test]
fn what_went_wrong_with_the_tabs_for_the_next_start_is_said_on_screen() {
    for (news, words, a_fault) in [
        (
            TabsNews::HeldByAnother,
            "another Flux is running: this window's tabs will not be kept",
            false,
        ),
        (
            TabsNews::NoFolder,
            "tabs will not be kept: the session folder cannot be used",
            true,
        ),
        (
            TabsNews::NotRestored,
            "the tabs Flux closed with could not be opened again: see the log",
            true,
        ),
        (
            TabsNews::NotSaved,
            "could not save the tabs: see the log",
            true,
        ),
    ] {
        let mut router = flux();
        let t0 = Instant::now();
        let (changed, lines) = logged(|| router.hear(News::Tabs(news), handed(t0)));
        assert!(changed, "the notice is new");
        assert!(said_at(&router, t0).contains(&words.to_owned()), "{news:?}");
        let warning = router.theme().ui.notice_bg;
        let list = router.draw_list(handed(t0));
        let warnings = list.rects().filter(|&(_, color)| color == warning).count();
        assert_eq!(warnings, usize::from(a_fault), "{news:?}");
        assert_eq!(router.next_wake(t0), Some(t0 + SHOWN_FOR));
        assert_eq!(lines, [], "at any level");
    }
}
