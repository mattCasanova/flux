use std::path::{Path, PathBuf};

use flux_math::{Point, Rect, Size};
use flux_mux::{Axis, DividerMove, Mux, NoSplit, Pane, PaneId, Tab, TabsFull};

const HOME: &str = "/Users/someone";

fn mux() -> Mux {
    Mux::new(Some(PathBuf::from(HOME)))
}

fn with_tabs(count: usize) -> Mux {
    let mut mux = mux();
    for _ in 1..count {
        mux.new_tab().unwrap_or_else(|error| panic!("{error}"));
    }
    mux
}

fn folder(tab: &Tab) -> Option<&Path> {
    tab.focused().and_then(|pane| pane.folder())
}

const ROOM: Rect = Rect::new(0.0, 0.0, 1000.0, 600.0);
// No floor: a split is held by the count alone.
const ANY: Size = Size::new(0.0, 0.0);

fn split(mux: &mut Mux, times: usize) {
    for _ in 0..times {
        mux.split(Axis::Across, ROOM, ANY)
            .unwrap_or_else(|error| panic!("{error}"));
    }
}

#[test]
fn a_new_pane_starts_where_the_pane_in_focus_is() {
    let mut mux = Mux::new(Some(PathBuf::from("/Users/someone/src/flux")));
    split(&mut mux, 1);
    assert_eq!(
        mux.current_tab().and_then(folder),
        Some(Path::new("/Users/someone/src/flux"))
    );
}

#[test]
fn a_new_pane_starts_where_the_pane_in_focus_has_gone_and_not_where_another_has() {
    let mut mux = mux();
    split(&mut mux, 1);
    let panes = panes_of(&mux, 0);
    assert!(mux.pane_is_in(panes[0], Path::new("/beside")));
    assert!(mux.pane_is_in(panes[1], Path::new("/in/focus")));
    assert!(!mux.pane_is_in(panes[1], Path::new("/in/focus")), "again");
    split(&mut mux, 1);
    assert_eq!(folder(&mux.tabs()[0]), Some(Path::new("/in/focus")));
    mux.new_tab().unwrap_or_else(|error| panic!("{error}"));
    assert_eq!(folder(&mux.tabs()[1]), Some(Path::new("/in/focus")));
    let beside = mux.tabs()[0].pane(panes[0]).and_then(Pane::folder);
    assert_eq!(beside, Some(Path::new("/beside")));
}

#[test]
fn a_pane_behind_goes_to_another_folder_and_an_id_no_tab_holds_changes_nothing() {
    let mut mux = with_tabs(2);
    let [behind, gone] = [0, 1].map(|tab| panes_of(&mux, tab)[0]);
    assert!(mux.pane_is_in(behind, Path::new("/behind")));
    assert_eq!(folder(&mux.tabs()[0]), Some(Path::new("/behind")));
    assert_eq!(folder(&mux.tabs()[1]), Some(Path::new(HOME)));
    assert!(!mux.close_pane_by_id(gone));
    let before = mux.clone();
    assert!(!mux.pane_is_in(gone, Path::new("/gone")));
    assert_eq!(mux, before);
}

#[test]
fn a_split_is_of_the_tab_in_front_and_no_other() {
    let mut mux = with_tabs(2);
    split(&mut mux, 1);
    assert_eq!(mux.tabs()[0].pane_count(), 1);
    assert_eq!(mux.tabs()[1].pane_count(), 2);
}

// A on the left; on the right, B over C.
#[test]
fn a_tab_lists_its_own_panes_as_they_lie_and_needs_no_room_for_it() {
    let mut mux = with_tabs(2);
    split(&mut mux, 1);
    mux.split(Axis::Down, ROOM, ANY)
        .unwrap_or_else(|error| panic!("{error}"));
    let behind = mux.tabs()[0].pane_ids();
    let in_front = mux.tabs()[1].pane_ids();
    assert_eq!(behind.len(), 1);
    assert_eq!(in_front.len(), 3);
    assert!(!in_front.contains(&behind[0]), "no pane of another tab");
    let as_they_lie: Vec<_> = mux.tabs()[1]
        .places(ROOM)
        .into_iter()
        .map(|(pane, _)| pane)
        .collect();
    assert_eq!(in_front, as_they_lie);
    assert_eq!(in_front[2], mux.tabs()[1].focus(), "the newest, in focus");
    assert!(!mux.close_pane(), "a tab is left");
    assert_eq!(
        mux.tabs()[1].pane_ids(),
        in_front[..2],
        "a closed pane is listed no more"
    );
}

#[test]
fn a_gap_of_the_tab_in_front_is_dragged_and_one_of_another_tab_is_gone() {
    let mut mux = with_tabs(2);
    split(&mut mux, 1);
    let on_the_gap = Point::new(500.0, 300.0);
    let held = mux
        .current_tab()
        .and_then(|tab| tab.divider_at(on_the_gap, ROOM))
        .unwrap_or_else(|| panic!("a gap at {on_the_gap:?}"));
    let no_floor = Size::new(0.0, 0.0);
    let to = Point::new(600.0, 300.0);
    assert_eq!(
        mux.move_divider(held, to, ROOM, no_floor),
        DividerMove::Moved
    );
    let widths: Vec<f32> = mux.tabs()[1]
        .places(ROOM)
        .iter()
        .map(|(_, place)| place.size.width)
        .collect();
    assert_eq!(widths, [593.0, 393.0], "a hundred points to the right");
    assert_eq!(
        mux.move_divider(held, to, ROOM, no_floor),
        DividerMove::Stayed
    );
    assert!(mux.select_tab(0));
    assert_eq!(
        mux.move_divider(held, on_the_gap, ROOM, no_floor),
        DividerMove::Gone,
        "the tab in front has no such gap"
    );
    assert!(!mux.close_tab(0));
    assert!(mux.close_tab(0));
    assert_eq!(
        mux.move_divider(held, on_the_gap, ROOM, no_floor),
        DividerMove::Gone,
        "no tab at all"
    );
}

#[test]
fn with_no_tab_open_there_is_nothing_to_split_or_close() {
    let mut mux = mux();
    assert!(mux.close_pane());
    let before = mux.clone();
    assert_eq!(mux.split(Axis::Across, ROOM, ANY), Err(NoSplit::NoTab));
    assert!(mux.close_pane(), "still none");
    assert_eq!(mux, before);
}

#[test]
fn the_last_tab_comes_in_front_from_any_other_and_from_itself_nothing_changes() {
    let mut mux = with_tabs(3);
    assert!(
        !mux.select_last_tab(),
        "a new tab is in front, and is the last"
    );
    assert!(mux.select_tab(0));
    assert!(mux.select_last_tab());
    assert_eq!(mux.current(), 2);
    assert!(!mux.close_tab(2));
    assert!(!mux.close_tab(1));
    assert!(mux.close_tab(0), "none is left");
    let before = mux.clone();
    assert!(!mux.select_last_tab());
    assert_eq!(mux, before);
}

#[test]
fn the_sixty_fifth_tab_is_refused_and_nothing_changes() {
    let mut mux = with_tabs(64);
    assert!(mux.select_tab(10));
    let before = mux.clone();
    assert_eq!(mux.new_tab(), Err(TabsFull));
    assert_eq!(mux, before);
}

#[test]
fn closing_the_only_tab_leaves_none() {
    let mut mux = mux();
    assert!(mux.close_tab(0));
    assert!(mux.is_empty());
    assert_eq!(mux.current_tab(), None);
}

#[test]
fn closing_a_tab_that_is_not_there_changes_nothing() {
    let mut mux = with_tabs(2);
    let before = mux.clone();
    assert!(!mux.close_tab(2));
    assert_eq!(mux, before);
}

fn panes_of(mux: &Mux, tab: usize) -> Vec<PaneId> {
    mux.tabs()[tab].pane_ids()
}

// Three panes side by side, the last in focus.
#[test]
fn a_pane_closed_by_its_id_goes_and_the_focus_stays_where_it_was() {
    let mut mux = mux();
    split(&mut mux, 2);
    let panes = panes_of(&mux, 0);
    assert_eq!(mux.tabs()[0].focus(), panes[2]);
    assert!(!mux.close_pane_by_id(panes[0]));
    assert_eq!(panes_of(&mux, 0), [panes[1], panes[2]]);
    assert_eq!(mux.tabs()[0].focus(), panes[2], "it was not that pane's");
    let widths: Vec<f32> = mux.tabs()[0]
        .places(ROOM)
        .iter()
        .map(|(_, place)| place.size.width)
        .collect();
    assert_eq!(widths.iter().sum::<f32>(), 986.0, "its room is given back");
}

#[test]
fn the_pane_in_focus_closed_by_its_id_goes_as_the_pane_in_focus_does() {
    for focused in 0..3 {
        let mut by_id = mux();
        split(&mut by_id, 2);
        let panes = panes_of(&by_id, 0);
        assert!(by_id.focus_pane(panes[focused]) || focused == 2);
        let mut by_focus = by_id.clone();
        assert!(!by_id.close_pane_by_id(panes[focused]));
        assert!(!by_focus.close_pane());
        assert_eq!(by_id, by_focus, "pane {focused}");
        let heir = if focused == 2 {
            panes[1]
        } else {
            panes[focused + 1]
        };
        assert_eq!(by_id.tabs()[0].focus(), heir, "the one after, else before");
    }
}

#[test]
fn a_pane_of_a_tab_behind_is_closed_by_its_id_and_the_tab_in_front_stays() {
    let mut mux = mux();
    split(&mut mux, 1);
    mux.new_tab().unwrap_or_else(|error| panic!("{error}"));
    let behind = panes_of(&mux, 0);
    let in_front = mux.tabs()[1].clone();
    assert!(!mux.close_pane_by_id(behind[1]));
    assert_eq!(panes_of(&mux, 0), [behind[0]]);
    assert_eq!(mux.tabs()[0].focus(), behind[0]);
    assert_eq!(mux.current(), 1);
    assert_eq!(mux.tabs()[1], in_front);
}

#[test]
fn a_tabs_only_pane_closed_by_its_id_takes_its_tab_with_it() {
    let mut mux = with_tabs(3);
    let ids: Vec<_> = mux.tabs().iter().map(Tab::id).collect();
    let first = panes_of(&mux, 0)[0];
    assert!(!mux.close_pane_by_id(first), "a tab behind");
    let left: Vec<_> = mux.tabs().iter().map(Tab::id).collect();
    assert_eq!(left, [ids[1], ids[2]]);
    assert_eq!(
        mux.current_tab().map(Tab::id),
        Some(ids[2]),
        "still in front"
    );

    let in_front = panes_of(&mux, 1)[0];
    let mut by_focus = mux.clone();
    assert!(!mux.close_pane_by_id(in_front), "the tab in front");
    assert!(!by_focus.close_pane());
    assert_eq!(mux, by_focus, "as closing the pane in focus");
    assert_eq!(mux.current_tab().map(Tab::id), Some(ids[1]));
}

#[test]
fn the_last_pane_of_the_last_tab_closed_by_its_id_leaves_no_tab() {
    let mut mux = mux();
    let only = panes_of(&mux, 0)[0];
    assert!(mux.close_pane_by_id(only));
    assert!(mux.is_empty());
    assert!(mux.close_pane_by_id(only), "still none");
}

#[test]
fn closing_by_an_id_no_tab_holds_changes_nothing() {
    let mut mux = with_tabs(2);
    split(&mut mux, 1);
    let gone = panes_of(&mux, 1)[1];
    assert!(!mux.close_pane_by_id(gone));
    let before = mux.clone();
    assert!(!mux.close_pane_by_id(gone), "an id is never used again");
    assert_eq!(mux, before);
}

#[test]
fn one_pane_is_all_there_is_only_with_one_tab_of_one_pane() {
    let mut mux = mux();
    assert!(mux.holds_one_pane());
    split(&mut mux, 1);
    assert!(!mux.holds_one_pane(), "one tab of two panes");
    assert!(!mux.close_pane());
    assert!(mux.holds_one_pane());
    mux.new_tab().unwrap_or_else(|error| panic!("{error}"));
    assert!(!mux.holds_one_pane(), "two tabs of one pane each");
    assert!(!mux.close_pane());
    assert!(mux.holds_one_pane());
    assert!(mux.close_pane());
    assert!(!mux.holds_one_pane(), "no pane at all");
}

// Two tabs: A and B side by side in the first, with A in focus, and
// a second in front.
fn two_panes_behind() -> (Mux, Vec<PaneId>) {
    let mut mux = mux();
    split(&mut mux, 1);
    let panes = panes_of(&mux, 0);
    assert!(mux.focus_pane(panes[0]));
    mux.new_tab().unwrap_or_else(|error| panic!("{error}"));
    (mux, panes)
}

#[test]
fn a_tab_and_its_pane_are_put_back_in_front_and_in_focus() {
    let (mut mux, panes) = two_panes_behind();
    let first = mux.tabs()[0].id();
    mux.put_back(first, panes[1]);
    assert_eq!(mux.current(), 0, "the tab is in front again");
    assert_eq!(
        mux.tabs()[0].focus(),
        panes[1],
        "and the pane has its focus"
    );
    let as_it_is = mux.clone();
    mux.put_back(first, panes[1]);
    assert_eq!(mux, as_it_is, "put back twice is put back once");
}

#[test]
fn a_tab_that_has_gone_is_not_put_back_and_nothing_changes() {
    let (mut mux, panes) = two_panes_behind();
    let second = mux.tabs()[1].id();
    assert!(!mux.close_tab(1));
    let before = mux.clone();
    mux.put_back(second, panes[1]);
    assert_eq!(mux, before);
}

// The tab comes in front, and its focus stays where closing the
// pane left it.
#[test]
fn a_pane_that_has_gone_leaves_its_tabs_focus_where_closing_it_put_it() {
    let (mut mux, panes) = two_panes_behind();
    let first = mux.tabs()[0].id();
    assert!(!mux.close_pane_by_id(panes[0]));
    assert_eq!(mux.tabs()[0].focus(), panes[1], "the mux's rule");
    mux.put_back(first, panes[0]);
    assert_eq!(mux.current(), 0);
    assert_eq!(mux.tabs()[0].focus(), panes[1]);
}

#[test]
fn a_pane_of_another_tab_is_given_no_focus() {
    let (mut mux, panes) = two_panes_behind();
    let second = mux.tabs()[1].id();
    let its_own = mux.tabs()[1].focus();
    mux.put_back(second, panes[0]);
    assert_eq!(mux.current(), 1);
    assert_eq!(mux.tabs()[1].focus(), its_own);
    assert_eq!(
        mux.tabs()[0].focus(),
        panes[0],
        "nor is the other tab's moved"
    );
}
