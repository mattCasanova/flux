use std::path::{Path, PathBuf};

use flux_math::{Point, Rect, Size};
use flux_mux::{Axis, DividerMove, Mux, NoSplit, Tab, TabsFull};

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
