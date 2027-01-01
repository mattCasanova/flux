use flux_config::Config;
use flux_keys::Action;
use flux_testscene::HalfItsSize;
use flux_window::App as _;

use crate::drive::{Drive as _, WINDOW, every_pane, noting, told};
use crate::engine::running;

// The made-up home is the folder every shell of a test starts in.
#[test]
fn the_window_is_called_as_the_tab_in_front_is() {
    let (mut router, shells) = noting(WINDOW, Config::default().sidebar, &HalfItsSize);
    assert_eq!(router.window_title().as_deref(), Some("~"));
    let first = every_pane(&router)[0];
    shells.go(first, "/Users/someone/src/flux");
    assert!(told(&mut router, first));
    assert_eq!(router.window_title().as_deref(), Some("flux"));
    router.act(Action::NewTab);
    let second = every_pane(&router)[1];
    shells.go(second, "/tmp");
    assert!(told(&mut router, second));
    assert_eq!(router.window_title().as_deref(), Some("tmp"));
    router.act(Action::PrevTab);
    assert_eq!(router.window_title().as_deref(), Some("flux"));
}

#[test]
fn it_is_called_by_the_pane_in_focus_and_says_when_that_pane_hides_the_others() {
    let (mut router, shells) = noting(WINDOW, Config::default().sidebar, &HalfItsSize);
    router.act(Action::SplitRight);
    let panes = every_pane(&router);
    shells.go(panes[1], "/tmp");
    assert!(told(&mut router, panes[1]));
    assert_eq!(router.window_title().as_deref(), Some("tmp"));
    router.act(Action::ZoomPane);
    assert_eq!(router.window_title().as_deref(), Some("tmp (maximized)"));
    router.act(Action::FocusPaneLeft);
    assert_eq!(router.window_title().as_deref(), Some("~"));
}

#[test]
fn the_settings_page_in_front_names_the_window() {
    let (mut router, _shells) = noting(WINDOW, Config::default().sidebar, &HalfItsSize);
    router.act(Action::OpenSettings);
    assert_eq!(router.window_title().as_deref(), Some("Settings"));
    router.act(Action::PrevTab);
    assert_eq!(router.window_title().as_deref(), Some("~"));
}

// The window opens with the settings file's title, and is told its tab's
// name before any input.
#[test]
fn the_window_is_told_its_name_at_the_start_and_then_only_when_it_changes() {
    let mut running = running();
    assert_eq!(*running.window.titles.borrow(), ["~"]);
    running.engine.pick(Action::NewTab);
    running.engine.pick(Action::ToggleSidebar);
    assert_eq!(*running.window.titles.borrow(), ["~"], "the same name");
    running.engine.pick(Action::OpenSettings);
    assert_eq!(*running.window.titles.borrow(), ["~", "Settings"]);
    running.engine.pick(Action::CloseTab);
    assert_eq!(*running.window.titles.borrow(), ["~", "Settings", "~"]);
}
