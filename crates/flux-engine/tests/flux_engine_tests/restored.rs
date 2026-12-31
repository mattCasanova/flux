// Flux opens with the tabs a picture holds, and gives a picture of the
// tabs it has.

use std::path::PathBuf;
use std::rc::Rc;

use flux_config::Config;
use flux_engine::{FaceNamed, Live, News, Router, SettingsRead, StateStart};
use flux_keys::{Action, Keymap};
use flux_mux::{Axis, Layout, NodeLayout, Tab, TabLayout};
use flux_testlog::{at, logged};
use flux_testscene::{HOME, HalfItsSize, default_theme};
use log::Level;

use crate::drive::{WINDOW, any_moment, at_any_moment, chord_of, press, start_with, told};
use crate::fakes::{NotingShells, ShellsRecord};
use crate::live::at_the_start;

const WORK: &str = "/work/flux";
const NOTES: &str = "/notes";

fn pane(folder: &str) -> NodeLayout {
    NodeLayout::Pane {
        folder: Some(PathBuf::from(folder)),
    }
}

fn tab(focus: usize, root: NodeLayout) -> TabLayout {
    TabLayout { focus, root }
}

// Two tabs, the second in front: a split with its focus in the second
// pane, and one pane.
fn pictured() -> Layout {
    let split = NodeLayout::Split {
        axis: Axis::Across,
        ratio: 0.25,
        first: Box::new(pane(WORK)),
        second: Box::new(pane(NOTES)),
    };
    Layout {
        current: 1,
        tabs: vec![tab(1, split), tab(0, pane(HOME))],
    }
}

fn noting_start() -> (StateStart, Rc<ShellsRecord>) {
    let (shells, record) = NotingShells::new();
    let sidebar = Config::default().sidebar;
    let start = start_with(WINDOW, Keymap::defaults(), sidebar, Box::new(shells));
    (start, record)
}

fn restored(pictured: &Layout) -> (Router, Rc<ShellsRecord>) {
    let (start, record) = noting_start();
    let router = Router::with_tabs(start, pictured, at_any_moment(&HalfItsSize));
    (router, record)
}

fn does(router: &mut Router, action: Action) {
    let _drawn = press(router, chord_of(action));
}

fn folders_started(shells: &ShellsRecord) -> Vec<Option<PathBuf>> {
    shells.made().into_iter().map(|made| made.folder).collect()
}

#[test]
fn flux_opens_with_the_tabs_a_picture_holds_and_its_picture_is_the_same() {
    let (router, _shells) = restored(&pictured());
    assert_eq!(router.tabs().tabs().len(), 2);
    assert_eq!(router.tabs().current(), 1);
    assert_eq!(router.layout(), Some(pictured()));
}

#[test]
fn a_shell_is_started_in_every_pane_at_once_in_the_folder_the_picture_holds() {
    let (mut router, shells) = restored(&pictured());
    assert_eq!(
        folders_started(&shells),
        [WORK, NOTES, HOME].map(|folder| Some(PathBuf::from(folder))),
        "the panes of a tab behind too"
    );
    does(&mut router, Action::PrevTab);
    assert_eq!(folders_started(&shells).len(), 3, "and none twice");
    assert_eq!(router.layout().map(|tabs| tabs.current), Some(0));
}

#[test]
fn the_picture_follows_a_new_tab_and_the_folder_a_shell_goes_to() {
    let (mut router, shells) = restored(&pictured());
    let front = router.tabs().current_tab().map(Tab::focus);
    let front = front.unwrap_or_else(|| panic!("a tab is in front"));
    shells.go(front, WORK);
    let _drawn = told(&mut router, front);
    does(&mut router, Action::NewTab);
    let now = router.layout().unwrap_or_else(|| panic!("there are tabs"));
    assert_eq!(now.current, 2);
    assert_eq!(
        now.tabs[1..],
        [tab(0, pane(WORK)), tab(0, pane(WORK))],
        "a new tab opens where the one in front was"
    );
}

#[test]
fn the_settings_tab_is_in_no_picture() {
    let (mut router, _shells) = restored(&pictured());
    does(&mut router, Action::OpenSettings);
    assert_eq!(router.tabs().tabs().len(), 3);
    assert_eq!(router.tabs().current(), 2, "the page is in front");
    assert_eq!(router.layout(), Some(pictured()));

    let one = Layout {
        current: 0,
        tabs: vec![tab(0, pane(HOME))],
    };
    let (mut alone, _its_shells) = restored(&one);
    does(&mut alone, Action::OpenSettings);
    does(&mut alone, Action::PrevTab);
    does(&mut alone, Action::CloseTab);
    assert_eq!(alone.tabs().tabs().len(), 1, "only the page is left");
    assert_eq!(alone.layout(), None, "nothing to come back to");
}

#[test]
fn a_picture_that_cannot_be_built_opens_one_new_tab_and_the_log_says_so() {
    let no_such_tab = Layout {
        current: 5,
        ..pictured()
    };
    let (start, shells) = noting_start();
    let (router, said) = logged(|| Router::with_tabs(start, &no_such_tab, any_moment()));
    assert_eq!(router.tabs().tabs().len(), 1);
    assert_eq!(folders_started(&shells), [Some(PathBuf::from(HOME))]);
    assert_eq!(
        at(&said, Level::Error),
        [
            "the tabs Flux closed with cannot be built again, and it opens one new tab: \
             it has tab 6 in front, and only 2 tabs"
        ]
    );
}

// `[session] restore`. The window takes it as it runs: whoever keeps the
// tabs is given none while it is off, and so forgets them.
#[test]
fn with_restore_off_no_picture_is_given_until_the_settings_file_turns_it_on() {
    let (start, _shells) = noting_start();
    let off = StateStart {
        keeps_tabs: false,
        ..start
    };
    let mut router = Router::new(off, any_moment());
    assert_eq!(router.tabs().tabs().len(), 1);
    assert_eq!(router.layout(), None);
    let turned_on = News::Settings(SettingsRead::Taken {
        live: Live {
            keeps_tabs: true,
            ..at_the_start()
        },
        theme: Box::new(default_theme()),
        theme_named: None,
        problems: Vec::new(),
        face: FaceNamed::of(&Config::default()),
    });
    assert!(router.hear(turned_on, any_moment()), "it is said on screen");
    let one = Layout {
        current: 0,
        tabs: vec![tab(0, pane(HOME))],
    };
    assert_eq!(router.layout(), Some(one));
}
