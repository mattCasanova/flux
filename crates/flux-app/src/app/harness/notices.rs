//! Opening the config file, and the notices flux puts on screen: how
//! long they stay, which wins, and how they look.

use std::sync::{Arc, Mutex};

use crate::keys::Action;

use super::shared::split_app;
use super::test_app::{PROMPT, RUNNING, TestApp};

/// Replace the desktop opener with one that records what it was asked
/// to open and answers `result`.
fn fake_opener(
    t: &mut TestApp,
    result: fn() -> std::io::Result<()>,
) -> Arc<Mutex<Vec<std::path::PathBuf>>> {
    let opened = Arc::new(Mutex::new(Vec::new()));
    let log = opened.clone();
    t.app.desktop.open_file = Arc::new(move |path| {
        log.lock().unwrap().push(path.to_path_buf());
        result()
    });
    opened
}

#[test]
fn open_config_hands_the_config_file_to_the_desktop() {
    let Some(mut t) = TestApp::new() else { return };
    let opened = fake_opener(&mut t, || Ok(()));
    t.act(Action::OpenConfig);
    let opened = opened.lock().unwrap();
    assert_eq!(opened.len(), 1);
    assert_eq!(opened[0], crate::platform::config_file());
    assert!(opened[0].ends_with("config.toml"));
    drop(opened);
    assert!(t.notice_text().contains("applies when you save"));
    assert!(
        t.notice_text().starts_with("opening"),
        "started, not known to have worked"
    );
    assert_eq!(t.written(0), "", "nothing reaches the shell");
    assert_eq!(t.input(), "", "and nothing is typed");
}

#[test]
fn open_config_works_while_a_program_owns_the_keyboard() {
    let Some(mut t) = TestApp::new() else { return };
    let opened = fake_opener(&mut t, || Ok(()));
    t.feed(0, PROMPT);
    t.feed(0, RUNNING);
    t.act(Action::OpenConfig);
    assert_eq!(opened.lock().unwrap().len(), 1);
    assert_eq!(t.written(0), "");
}

#[test]
fn a_failed_open_says_so_on_screen() {
    let Some(mut t) = TestApp::new() else { return };
    fake_opener(&mut t, || Err(std::io::Error::other("no opener here")));
    t.act(Action::OpenConfig);
    let notice = t.notice_text();
    assert!(
        notice.contains("could not open the config file"),
        "{notice}"
    );
    assert!(notice.contains("no opener here"), "{notice}");
}

/// Timed notices come down by themselves: the event loop is told
/// when to wake, and waking then clears them. (A lapsed close
/// confirmation used to stay on screen until something else redrew.)
#[test]
fn timed_notices_come_down_when_their_time_is_up() {
    use std::time::{Duration, Instant};
    let Some(mut t) = TestApp::new() else { return };
    assert_eq!(t.app.run_timers(Instant::now()), None, "nothing pending");

    fake_opener(&mut t, || Ok(()));
    t.act(Action::OpenConfig);
    let shown = t.app.notices.passing_since().unwrap();
    let deadline = shown + Duration::from_secs(4);
    assert_eq!(
        t.app.run_timers(shown),
        Some(deadline),
        "wake at the deadline"
    );
    assert!(t.notice(), "still up before its time");

    // Regression (review): another event just before the deadline
    // must not lose the wake-up...
    let just_before = deadline.checked_sub(Duration::from_micros(500)).unwrap();
    assert_eq!(t.app.run_timers(just_before), Some(deadline));
    let drawn = |t: &TestApp| t.app.view.renderer.as_ref().unwrap().notice().is_some();
    assert!(drawn(&t));
    // ...and at the deadline the notice is down with nothing pending.
    assert_eq!(t.app.run_timers(deadline), None);
    assert!(!drawn(&t), "taken down by the timer alone");
    assert_eq!(t.app.notice_text(deadline), None);

    // An event that lands after the deadline, with no wake-up in
    // between, takes it down as well.
    t.act(Action::OpenConfig);
    let shown = t.app.notices.passing_since().unwrap();
    assert_eq!(t.app.run_timers(shown + Duration::from_secs(9)), None);
    assert!(!drawn(&t));
}

#[test]
fn a_lapsed_close_confirmation_comes_down_by_itself() {
    use std::time::Duration;
    let Some(mut t) = TestApp::new() else { return };
    t.feed(0, PROMPT);
    t.feed(0, RUNNING);
    t.act(Action::ClosePane);
    assert!(t.notice_text().contains("again to close"));
    let armed = t.app.notices.asked_at().unwrap();
    let deadline = armed + Duration::from_secs(3);
    assert_eq!(t.app.notices.deadline(armed), Some(deadline));
    assert!(
        t.app
            .notice_text(deadline.checked_sub(Duration::from_millis(1)).unwrap())
            .is_some()
    );

    t.app.run_timers(deadline);
    assert_eq!(t.app.view.renderer.as_ref().unwrap().notice(), None);
    assert_eq!(t.tabs(), 1, "the timer itself closes nothing");
}

#[test]
fn a_close_confirmation_outranks_a_passing_message() {
    let Some(mut t) = TestApp::new() else { return };
    fake_opener(&mut t, || Ok(()));
    t.feed(0, PROMPT);
    t.feed(0, RUNNING);
    t.act(Action::OpenConfig);
    t.act(Action::ClosePane);
    assert!(t.notice_text().contains("again to close"));
    assert!(
        t.app.notices.passing_since().is_none(),
        "the message will not pop back up"
    );
    // A message asked for while the question is up waits behind it.
    t.act(Action::OpenConfig);
    assert!(t.notice_text().contains("again to close"));
}

#[test]
fn opening_a_missing_file_is_an_error_not_a_silent_nothing() {
    let missing = std::env::temp_dir().join("flux-test-no-such-dir/config.toml");
    let err = crate::platform::open_in_editor(&missing).unwrap_err();
    assert_eq!(err.kind(), std::io::ErrorKind::NotFound);
    // The file is named as the missing thing, not the opener.
    assert!(err.to_string().contains("does not exist"), "{err}");
    assert!(err.to_string().contains("config.toml"), "{err}");
}

/// "This pane" in a close warning means a pane of the tab on screen:
/// moving to another tab takes the warning down and disarms it.
#[test]
fn a_pane_close_warning_does_not_follow_you_to_another_tab() {
    let Some(mut t) = split_app() else { return };
    t.feed(1, PROMPT);
    t.feed(1, RUNNING);
    t.act(Action::ClosePane);
    assert_eq!(
        t.notice_text(),
        "a command is still running — press again to close this pane"
    );

    t.act(Action::NewTab);
    t.feed(2, PROMPT);
    assert!(!t.notice(), "the new tab's pane is idle: no warning");

    // Back on the busy pane the count starts over.
    t.act(Action::PrevTab);
    t.act(Action::ClosePane);
    assert_eq!(t.panes(), 2, "first press warns again");
    t.act(Action::ClosePane);
    assert_eq!(t.panes(), 1);
}

/// A close question and a failure read as warnings; "zoomed" and
/// "opening" are plain facts.
#[test]
fn notices_have_the_tone_of_what_they_say() {
    use flux_renderer::NoticeTone;
    let Some(mut t) = split_app() else { return };
    let tone = |t: &TestApp| {
        t.app
            .notice(std::time::Instant::now())
            .map(|(_, tone)| tone)
    };

    t.act(Action::ZoomPane);
    assert_eq!(tone(&t), Some(NoticeTone::Info));
    t.act(Action::ZoomPane);

    fake_opener(&mut t, || Ok(()));
    t.act(Action::OpenConfig);
    assert_eq!(tone(&t), Some(NoticeTone::Info));
    fake_opener(&mut t, || Err(std::io::Error::other("no opener here")));
    t.act(Action::OpenConfig);
    assert_eq!(tone(&t), Some(NoticeTone::Warning));
    t.app.notices.drop_passing();
    t.app.refresh_notice();

    t.feed(1, PROMPT);
    t.feed(1, RUNNING);
    t.act(Action::ClosePane);
    assert_eq!(tone(&t), Some(NoticeTone::Warning));
}

/// Notices are centered over the panes, clear of the sidebar, and
/// follow the sidebar when it is hidden.
#[test]
fn notices_keep_clear_of_the_sidebar() {
    let Some(mut t) = TestApp::new() else { return };
    let area = |t: &TestApp| t.app.view.renderer.as_ref().unwrap().notice_area();
    let sidebar = t.app.sidebar_width_px();
    assert!(sidebar > 0.0);
    assert_eq!(area(&t), (sidebar, 1600.0 - sidebar));

    // A notice already up moves with the sidebar.
    t.app
        .flash_notice("hello".into(), flux_renderer::NoticeTone::Info);
    let left = |t: &TestApp| t.app.view.renderer.as_ref().unwrap().notice_left().unwrap();
    let with_sidebar = left(&t);
    assert!(with_sidebar > sidebar);

    t.act(Action::ToggleSidebar);
    assert_eq!(area(&t), (0.0, 1600.0));
    assert!(
        (left(&t) - (with_sidebar - sidebar / 2.0)).abs() < 0.5,
        "moved left by half the sidebar's width"
    );
}

/// Zooming the pane, or some other pane's shell exiting, is not
/// "leaving this pane": the warning stays armed for its second press.
#[test]
fn a_pane_close_warning_survives_what_leaves_focus_alone() {
    let Some(mut t) = split_app() else { return };
    t.feed(1, PROMPT);
    t.feed(1, RUNNING);
    t.act(Action::NewTab);
    t.feed(2, PROMPT);
    t.act(Action::PrevTab);

    t.act(Action::ClosePane);
    t.act(Action::ZoomPane);
    t.exit(2);
    assert_eq!(t.tabs(), 1, "the other tab's shell exited");
    assert!(t.notice_text().contains("press again to close this pane"));
    t.act(Action::ClosePane);
    assert_eq!(t.panes(), 1, "the second press closed it");
}
