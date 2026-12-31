use std::collections::HashSet;
use std::path::{Path, PathBuf};

use flux_math::{Rect, Size};
use flux_mux::{Axis, BadLayout, Layout, Mux, NodeLayout, PaneId, Tab, TabLayout};

const HOME: &str = "/Users/someone";
const WORK: &str = "/Users/someone/work";
const ROOM: Rect = Rect::new(0.0, 0.0, 1000.0, 600.0);
// No floor: a split is held by the count alone.
const ANY: Size = Size::new(0.0, 0.0);

fn pane(folder: &str) -> NodeLayout {
    NodeLayout::Pane {
        folder: Some(PathBuf::from(folder)),
    }
}

fn split(axis: Axis, ratio: f32, first: NodeLayout, second: NodeLayout) -> NodeLayout {
    NodeLayout::Split {
        axis,
        ratio,
        first: Box::new(first),
        second: Box::new(second),
    }
}

fn tab(focus: usize, root: NodeLayout) -> TabLayout {
    TabLayout { focus, root }
}

fn one_tab(focus: usize, root: NodeLayout) -> Layout {
    Layout {
        current: 0,
        tabs: vec![tab(focus, root)],
    }
}

// So many panes, each split from the one before it: the deepest tree
// that number makes.
fn chain(panes: usize) -> NodeLayout {
    (1..panes).fold(pane(HOME), |rest, _| {
        split(Axis::Across, 0.5, pane(HOME), rest)
    })
}

// Three tabs: one pane; a pane beside two, the lower of them with the
// focus; and one pane, in front.
fn three_tabs() -> Layout {
    Layout {
        current: 2,
        tabs: vec![
            tab(0, pane(HOME)),
            tab(
                2,
                split(
                    Axis::Across,
                    0.25,
                    pane(HOME),
                    split(Axis::Down, 0.75, pane(WORK), pane("/tmp")),
                ),
            ),
            tab(0, NodeLayout::Pane { folder: None }),
        ],
    }
}

fn restored(pictured: &Layout) -> Mux {
    Mux::restored(pictured).unwrap_or_else(|error| panic!("{error}"))
}

#[test]
fn a_new_mux_is_pictured_as_one_tab_of_one_pane_in_its_folder() {
    let mux = Mux::new(Some(PathBuf::from(HOME)));
    assert_eq!(mux.layout(), Some(one_tab(0, pane(HOME))));
    let nowhere = Mux::new(None);
    let no_folder = NodeLayout::Pane { folder: None };
    assert_eq!(nowhere.layout(), Some(one_tab(0, no_folder)));
}

#[test]
fn splits_folders_the_focus_and_the_tab_in_front_are_pictured_as_they_stand() {
    let mut mux = Mux::new(Some(PathBuf::from(HOME)));
    let right = mux
        .split(Axis::Across, ROOM, ANY)
        .unwrap_or_else(|error| panic!("{error}"));
    assert!(mux.pane_is_in(right, Path::new(WORK)));
    let below = mux
        .split(Axis::Down, ROOM, ANY)
        .unwrap_or_else(|error| panic!("{error}"));
    assert!(mux.pane_is_in(below, Path::new("/tmp")));
    mux.new_tab().unwrap_or_else(|error| panic!("{error}"));
    assert!(mux.select_tab(0));
    assert!(mux.focus_pane(right));
    let split_tab = tab(
        1,
        split(
            Axis::Across,
            0.5,
            pane(HOME),
            split(Axis::Down, 0.5, pane(WORK), pane("/tmp")),
        ),
    );
    let pictured = Layout {
        current: 0,
        // A new tab starts where the pane in focus was.
        tabs: vec![split_tab, tab(0, pane("/tmp"))],
    };
    assert_eq!(mux.layout(), Some(pictured));
}

#[test]
fn tabs_built_from_a_picture_are_pictured_as_it_was() {
    let pictured = three_tabs();
    let mux = restored(&pictured);
    assert_eq!(mux.layout(), Some(pictured));
    assert_eq!(mux.current(), 2);
}

#[test]
fn a_restored_tab_shares_its_room_and_has_its_focus_as_the_picture_said() {
    let mux = restored(&three_tabs());
    let split_tab = &mux.tabs()[1];
    let places = split_tab.places(ROOM);
    let folders: Vec<Option<&Path>> = places
        .iter()
        .map(|(id, _)| split_tab.pane(*id).and_then(|pane| pane.folder()))
        .collect();
    assert_eq!(
        folders,
        [
            Some(Path::new(HOME)),
            Some(Path::new(WORK)),
            Some(Path::new("/tmp"))
        ]
    );
    assert_eq!(split_tab.focus(), places[2].0, "the third, left to right");
    let (left, upper, lower) = (places[0].1, places[1].1, places[2].1);
    assert!(left.size.width < upper.size.width / 2.0, "a quarter");
    assert!(
        upper.size.height > 2.0 * lower.size.height,
        "three quarters"
    );
    assert_eq!(mux.tabs()[2].focused().and_then(|pane| pane.folder()), None);
}

#[test]
fn every_restored_pane_and_tab_has_an_id_of_its_own_and_so_has_each_opened_after() {
    let mut mux = restored(&three_tabs());
    let new_pane = mux
        .split(Axis::Across, ROOM, ANY)
        .unwrap_or_else(|error| panic!("{error}"));
    let new_tab = mux.new_tab().unwrap_or_else(|error| panic!("{error}"));
    let panes: Vec<PaneId> = mux.tabs().iter().flat_map(Tab::pane_ids).collect();
    let own: HashSet<PaneId> = panes.iter().copied().collect();
    assert_eq!((panes.len(), own.len()), (7, 7));
    assert!(panes.contains(&new_pane));
    let tabs: HashSet<_> = mux.tabs().iter().map(Tab::id).collect();
    assert_eq!(tabs.len(), 4);
    assert!(tabs.contains(&new_tab));
}

#[test]
fn with_its_last_tab_closed_a_mux_has_no_picture() {
    let mut mux = Mux::new(None);
    assert!(mux.close_tab(0), "none is left");
    assert_eq!(mux.layout(), None);
}

#[test]
fn a_tab_may_have_as_many_panes_as_a_split_allows_and_no_more() {
    assert_eq!(one_tab(0, chain(32)).check(), Ok(()));
    assert_eq!(restored(&one_tab(31, chain(32))).tabs()[0].pane_count(), 32);
    let too_many = Layout {
        current: 0,
        tabs: vec![tab(0, pane(HOME)), tab(0, chain(33))],
    };
    assert_eq!(too_many.check(), Err(BadLayout::TooManyPanes { tab: 1 }));
    // Wide and not deep: the count is what is held, not the depth.
    let wide = split(Axis::Down, 0.5, chain(17), chain(16));
    assert_eq!(
        one_tab(0, wide).check(),
        Err(BadLayout::TooManyPanes { tab: 0 })
    );
}

#[test]
fn a_picture_that_names_what_it_has_not_is_refused_and_says_what() {
    let no_tabs = Layout {
        current: 0,
        tabs: Vec::new(),
    };
    let many = Layout {
        current: 0,
        tabs: vec![tab(0, pane(HOME)); 65],
    };
    let no_such_tab = Layout {
        current: 3,
        ..three_tabs()
    };
    let no_such_pane = Layout {
        current: 0,
        tabs: vec![tab(0, pane(HOME)), tab(2, chain(2))],
    };
    for (pictured, refused) in [
        (no_tabs, BadLayout::NoTabs),
        (many, BadLayout::TooManyTabs { tabs: 65 }),
        (
            no_such_tab,
            BadLayout::NoSuchTab {
                current: 3,
                tabs: 3,
            },
        ),
        (
            no_such_pane,
            BadLayout::NoSuchPane {
                tab: 1,
                focus: 2,
                panes: 2,
            },
        ),
    ] {
        assert_eq!(pictured.check(), Err(refused));
        assert_eq!(Mux::restored(&pictured).err(), Some(refused));
    }
    let full = Layout {
        current: 63,
        tabs: vec![tab(0, pane(HOME)); 64],
    };
    assert_eq!(restored(&full).tabs().len(), 64);
}

#[test]
fn a_share_no_drag_could_leave_is_refused_wherever_in_the_tab_it_is() {
    for ratio in [0.0, 0.04, 0.96, 1.0, -0.5, 7.0, f32::INFINITY] {
        let deep = split(
            Axis::Across,
            0.5,
            pane(HOME),
            split(Axis::Down, ratio, pane(HOME), pane(HOME)),
        );
        assert_eq!(
            one_tab(0, deep).check(),
            Err(BadLayout::BadShare { tab: 0, ratio }),
            "{ratio}"
        );
    }
    let not_a_number = split(Axis::Across, f32::NAN, pane(HOME), pane(HOME));
    assert!(matches!(
        one_tab(0, not_a_number).check(),
        Err(BadLayout::BadShare { tab: 0, ratio }) if ratio.is_nan()
    ));
    for ratio in [0.05, 0.5, 0.95] {
        let held = split(Axis::Across, ratio, pane(HOME), pane(HOME));
        assert_eq!(one_tab(0, held).check(), Ok(()), "{ratio}");
    }
}

#[test]
fn a_picture_less_one_tab_has_in_front_what_a_closed_tab_would_leave_there() {
    let tabs_of = |kept: [usize; 2]| -> Vec<_> {
        let all = three_tabs().tabs;
        kept.iter()
            .filter_map(|&tab| all.get(tab).cloned())
            .collect()
    };
    let with_front = |current| Layout {
        current,
        ..three_tabs()
    };
    for (current, left_out, tabs, in_front) in [
        (2, 2, tabs_of([0, 1]), 1),
        (2, 0, tabs_of([1, 2]), 1),
        (0, 0, tabs_of([1, 2]), 0),
        (1, 1, tabs_of([0, 2]), 1),
        (0, 2, tabs_of([0, 1]), 0),
    ] {
        assert_eq!(tabs.len(), 2);
        let less = with_front(current).without_tab(left_out);
        let wanted = Layout {
            current: in_front,
            tabs,
        };
        assert_eq!(less, Some(wanted), "{left_out} of them, {current} in front");
    }
    assert_eq!(one_tab(0, pane(HOME)).without_tab(0), None);
}

#[test]
fn a_picture_asked_to_leave_out_a_tab_it_has_not_is_left_as_it_is_and_the_log_says_so() {
    let (less, said) = flux_testlog::logged(|| three_tabs().without_tab(3));
    assert_eq!(less, Some(three_tabs()));
    assert_eq!(
        flux_testlog::at(&said, log::Level::Error),
        ["a picture of 3 tabs is asked to leave out tab 3: it is left as it is"]
    );
}
