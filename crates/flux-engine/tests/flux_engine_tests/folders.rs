// A pane is in the folder its shell last said.

use std::path::Path;
use std::rc::Rc;

use flux_config::Config;
use flux_engine::Router;
use flux_input::Input;
use flux_keys::Action;
use flux_math::Size;
use flux_mux::{PaneId, Tab};
use flux_testlog::{at, logged};
use flux_testscene::{HOME, HalfItsSize};
use log::Level;

use crate::drive::{
    Drive as _, IN_THE_MAIN_AREA, PLACEHOLDER, WINDOW, any_moment, every_pane, noting, said, told,
};
use crate::fakes::ShellsRecord;

fn flux() -> (Router, Rc<ShellsRecord>) {
    noting(WINDOW, Config::default().sidebar, &HalfItsSize)
}

// What each tab's row says, top to bottom.
fn titles(router: &Router) -> Vec<String> {
    let mut said = said(router);
    assert_eq!(said.remove(0), PLACEHOLDER);
    said
}

// Where the shell made last was started.
fn started_in(shells: &ShellsRecord) -> Option<String> {
    let folder = shells.made().pop()?.folder?;
    folder.to_str().map(str::to_owned)
}

fn folder_of(router: &Router, pane: PaneId) -> Option<&Path> {
    let mut tabs = router.tabs().tabs().iter();
    tabs.find_map(|tab| tab.pane(pane))?.folder()
}

#[test]
fn a_new_tab_and_a_split_start_in_the_folder_the_shell_in_front_went_to() {
    let (mut router, shells) = flux();
    let first = every_pane(&router)[0];
    shells.go(first, "/Users/someone/src/flux");
    assert_eq!(titles(&router), ["~"], "nothing is taken unasked");
    assert!(told(&mut router, first), "its row says another name");
    assert_eq!(titles(&router), ["flux"]);

    router.act(Action::SplitRight);
    assert_eq!(
        started_in(&shells).as_deref(),
        Some("/Users/someone/src/flux")
    );
    router.act(Action::NewTab);
    assert_eq!(
        started_in(&shells).as_deref(),
        Some("/Users/someone/src/flux")
    );
    assert_eq!(titles(&router), ["flux", "flux"]);

    let in_front = every_pane(&router)[2];
    shells.go(in_front, HOME);
    assert!(told(&mut router, in_front));
    assert_eq!(titles(&router), ["flux", "~"], "home again");
}

#[test]
fn a_pane_beside_the_one_in_focus_changes_the_row_once_it_has_the_focus() {
    let (mut router, shells) = flux();
    router.act(Action::SplitRight);
    let beside = every_pane(&router)[0];
    shells.go(beside, "/beside");
    let _drawn = told(&mut router, beside);
    assert_eq!(titles(&router), ["~"]);
    router.act(Action::SplitDown);
    assert_eq!(started_in(&shells).as_deref(), Some(HOME));

    router.act(Action::FocusPaneLeft);
    assert_eq!(titles(&router), ["beside"]);
    router.act(Action::SplitDown);
    assert_eq!(started_in(&shells).as_deref(), Some("/beside"));
}

#[test]
fn the_row_of_a_tab_behind_says_the_folder_its_shell_went_to() {
    let (mut router, shells) = flux();
    let behind = every_pane(&router)[0];
    router.act(Action::NewTab);
    shells.go(behind, "/behind");
    assert!(told(&mut router, behind), "its row is on screen");
    assert_eq!(titles(&router), ["behind", "~"]);
    router.act(Action::NewTab);
    assert_eq!(started_in(&shells).as_deref(), Some(HOME), "not in front");

    router.act(Action::NextTab);
    router.act(Action::SplitRight);
    assert_eq!(started_in(&shells).as_deref(), Some("/behind"));
}

#[test]
fn the_same_folder_said_again_changes_nothing_drawn() {
    let (mut router, shells) = flux();
    router.act(Action::NewTab);
    let behind = every_pane(&router)[0];
    shells.go(behind, "/behind");
    assert!(told(&mut router, behind));
    assert!(!told(&mut router, behind));
}

// With the news of it still on its way.
#[test]
fn a_folder_is_followed_whichever_take_finds_it() {
    let (mut router, shells) = flux();
    let first = every_pane(&router)[0];
    shells.go(first, "/by/a/new/size");
    router.resize(Size::new(900.0, 500.0), any_moment());
    assert_eq!(titles(&router), ["size"]);

    shells.go(first, "/by/the/wheel");
    let _drawn = router.given(Input::PointerMoved(IN_THE_MAIN_AREA));
    let wheel = flux_input::Wheel::Lines { x: 0.0, y: 1.0 };
    assert!(router.given(Input::Wheel(wheel)));
    assert_eq!(titles(&router), ["wheel"]);

    router.act(Action::NewTab);
    shells.go(first, "/by/being/shown");
    router.act(Action::PrevTab);
    assert_eq!(titles(&router), ["shown", "wheel"]);
}

#[test]
fn a_folder_not_named_from_the_root_is_not_taken_and_is_said_once() {
    for wrong in ["src", ""] {
        let (mut router, shells) = flux();
        let pane = every_pane(&router)[0];
        shells.go(pane, "/Users/someone/src");
        assert!(told(&mut router, pane));
        shells.go(pane, wrong);
        let ((), lines) = logged(|| {
            let _drawn = told(&mut router, pane);
            let _again = told(&mut router, pane);
        });
        assert_eq!(
            at(&lines, Level::Error),
            [format!(
                "the shell of {pane:?} says it is in a folder that is not named from the root: the pane keeps the one it had"
            )]
        );
        assert_eq!(
            folder_of(&router, pane),
            Some(Path::new("/Users/someone/src"))
        );
        router.act(Action::NewTab);
        assert_eq!(started_in(&shells).as_deref(), Some("/Users/someone/src"));
    }
}

#[test]
fn no_line_of_the_log_names_a_folder_a_shell_said() {
    let (mut router, shells) = flux();
    let pane = every_pane(&router)[0];
    shells.go(pane, "/SECRET");
    let ((), lines) = logged(|| {
        let _drawn = told(&mut router, pane);
        router.act(Action::SplitRight);
        router.act(Action::NewTab);
        shells.fail("no PTY is left");
        router.act(Action::NewTab);
    });
    assert_eq!(router.tabs().current_tab().map(Tab::pane_count), Some(1));
    assert!(lines.len() > 3, "{lines:?}");
    assert!(!format!("{lines:?}").contains("SECRET"), "{lines:?}");
}
