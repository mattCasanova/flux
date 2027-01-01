use flux_config::Config;
use flux_engine::Router;
use flux_keys::Action;
use flux_testscene::HalfItsSize;

use crate::drive::{
    Drive as _, WINDOW, cells, chord_of, every_pane, noting, outline_sides, press, said,
};

fn panes_drawn(router: &Router) -> usize {
    router.drawn().cell_grids().count()
}

fn says(router: &Router, words: &str) -> bool {
    said(router).iter().any(|text| text == words)
}

// The main area of the default window holds 96 columns and 35 rows, and
// each half of it 47 columns.
#[test]
fn the_pane_in_focus_is_drawn_alone_with_the_whole_room_and_its_shell_is_told_so() {
    let (mut router, shells) = noting(WINDOW, Config::default().sidebar, &HalfItsSize);
    router.act(Action::SplitRight);
    let panes = every_pane(&router);
    let (_the_split, _none) = (shells.told(), shells.shown());
    assert_eq!(panes_drawn(&router), 2);
    assert_eq!(outline_sides(&router).len(), 4);

    assert!(press(&mut router, chord_of(Action::ZoomPane)));
    assert_eq!(panes_drawn(&router), 1);
    assert_eq!(outline_sides(&router), [], "one pane needs no outline");
    assert!(says(&router, "~ (maximized)"), "{:?}", said(&router));
    assert_eq!(shells.told(), [(panes[1], cells(96, 35))]);
    assert_eq!(shells.shown(), [(panes[0], false)]);
    assert_eq!(every_pane(&router), panes, "the hidden pane is open");

    assert!(press(&mut router, chord_of(Action::ZoomPane)));
    assert_eq!(panes_drawn(&router), 2);
    assert!(!says(&router, "~ (maximized)"));
    assert_eq!(shells.told(), [(panes[1], cells(47, 35))]);
    assert_eq!(shells.shown(), [(panes[0], true)]);
}

// With the sidebar hidden the room is 125 columns wide, and each half of
// it, the gap taken out, 61.
#[test]
fn a_hidden_pane_is_told_no_size_until_it_is_shown_again() {
    let (mut router, shells) = noting(WINDOW, Config::default().sidebar, &HalfItsSize);
    router.act(Action::SplitRight);
    let panes = every_pane(&router);
    router.act(Action::ZoomPane);
    let _the_zoom = shells.told();
    router.act(Action::ToggleSidebar);
    assert_eq!(shells.told(), [(panes[1], cells(125, 35))]);
    assert_eq!(shells.size_of(panes[0]), Some(cells(47, 35)), "as it was");
    router.act(Action::ZoomPane);
    assert_eq!(
        shells.told(),
        [(panes[0], cells(61, 35)), (panes[1], cells(61, 35))]
    );
}

#[test]
fn a_tab_of_one_pane_is_left_as_it_is() {
    let (mut router, shells) = noting(WINDOW, Config::default().sidebar, &HalfItsSize);
    router.act(Action::ZoomPane);
    assert_eq!(panes_drawn(&router), 1);
    assert!(!says(&router, "~ (maximized)"));
    assert_eq!((shells.told(), shells.shown()), (Vec::new(), Vec::new()));
}

#[test]
fn a_split_and_a_move_of_the_focus_bring_the_hidden_panes_back() {
    let (mut router, shells) = noting(WINDOW, Config::default().sidebar, &HalfItsSize);
    router.act(Action::SplitRight);
    let panes = every_pane(&router);
    router.act(Action::ZoomPane);
    router.act(Action::FocusPaneLeft);
    assert_eq!(panes_drawn(&router), 2);
    assert!(shells.is_shown(panes[0]));
    assert_eq!(
        router.tabs().current_tab().map(flux_mux::Tab::focus),
        Some(panes[0])
    );

    router.act(Action::ZoomPane);
    assert_eq!(panes_drawn(&router), 1);
    assert!(!shells.is_shown(panes[1]));
    router.act(Action::SplitDown);
    assert_eq!(panes_drawn(&router), 3);
    assert!(
        every_pane(&router)
            .iter()
            .all(|pane| shells.is_shown(*pane))
    );
}

#[test]
fn closing_the_zoomed_pane_shows_the_ones_it_hid() {
    let (mut router, shells) = noting(WINDOW, Config::default().sidebar, &HalfItsSize);
    router.act(Action::SplitRight);
    router.act(Action::SplitRight);
    let panes = every_pane(&router);
    router.act(Action::ZoomPane);
    router.act(Action::ClosePane);
    assert_eq!(every_pane(&router), panes[..2]);
    assert_eq!(panes_drawn(&router), 2);
    assert!(panes[..2].iter().all(|pane| shells.is_shown(*pane)));
    assert!(!says(&router, "~ (maximized)"));
}
