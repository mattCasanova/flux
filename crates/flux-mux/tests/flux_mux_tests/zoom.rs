use std::path::{Path, PathBuf};

use flux_math::{Point, Rect, Size};
use flux_mux::{Axis, DividerMove, Mux, NoSplit, PaneId, Tab, Toward};

const HOME: &str = "/Users/someone";
const ROOM: Rect = Rect::new(0.0, 0.0, 1014.0, 614.0);
const ANY: Size = Size::new(0.0, 0.0);
// On the gap of a tab split once across `ROOM`.
const ON_THE_GAP: Point = Point::new(507.0, 300.0);

// So many panes side by side, the last in focus.
fn side_by_side(panes: usize) -> Mux {
    let mut mux = Mux::new(Some(PathBuf::from(HOME)));
    for _ in 1..panes {
        mux.split(Axis::Across, ROOM, ANY)
            .unwrap_or_else(|error| panic!("{error}"));
    }
    mux
}

fn front(mux: &Mux) -> &Tab {
    mux.current_tab()
        .unwrap_or_else(|| panic!("no tab is in front"))
}

fn shown(mux: &Mux) -> Vec<PaneId> {
    front(mux)
        .places(ROOM)
        .into_iter()
        .map(|(id, _)| id)
        .collect()
}

#[test]
fn the_pane_in_focus_takes_the_whole_room_and_the_same_again_puts_the_others_back() {
    let mut mux = side_by_side(3);
    let before = front(&mux).places(ROOM);
    let focus = front(&mux).focus();
    assert!(mux.toggle_zoom());
    assert!(front(&mux).is_zoomed());
    assert_eq!(front(&mux).places(ROOM), [(focus, ROOM)]);
    assert_eq!(front(&mux).focus_place(ROOM), Some(ROOM));
    assert_eq!(front(&mux).gaps(ROOM), []);
    let panes = front(&mux).pane_ids();
    assert_eq!(panes.len(), 3, "the hidden panes stay");
    let seen: Vec<bool> = panes.iter().map(|pane| front(&mux).shows(*pane)).collect();
    assert_eq!(seen, [false, false, true]);
    assert!(mux.toggle_zoom());
    assert!(!front(&mux).is_zoomed());
    assert!(panes.iter().all(|pane| front(&mux).shows(*pane)));
    assert_eq!(front(&mux).places(ROOM), before);
    assert_eq!(front(&mux).gaps(ROOM).len(), 2);
}

#[test]
fn a_tab_of_one_pane_has_nothing_to_zoom() {
    let mut mux = side_by_side(1);
    assert!(!mux.toggle_zoom());
    assert!(!front(&mux).is_zoomed());
    assert_eq!(shown(&mux).len(), 1);
}

#[test]
fn a_zoom_is_its_own_tabs_and_no_others() {
    let mut mux = side_by_side(2);
    assert!(mux.toggle_zoom());
    mux.new_tab().unwrap_or_else(|error| panic!("{error}"));
    assert!(!front(&mux).is_zoomed());
    assert!(!mux.toggle_zoom(), "the new tab has one pane");
    assert!(mux.select_tab(0));
    assert!(front(&mux).is_zoomed(), "it is as it was left");
}

#[test]
fn a_zoomed_tab_says_so_in_its_name() {
    let mut mux = side_by_side(2);
    let home = Some(Path::new(HOME));
    assert_eq!(front(&mux).title(home), "~");
    assert!(mux.toggle_zoom());
    assert_eq!(front(&mux).title(home), "~ (maximized)");
    assert!(mux.toggle_zoom());
    assert_eq!(front(&mux).title(home), "~");
}

#[test]
fn a_split_ends_a_zoom_and_is_judged_by_the_room_the_pane_has_among_the_others() {
    let mut mux = side_by_side(2);
    assert!(mux.toggle_zoom());
    // Zoomed, the pane has the whole room: half of that would pass a
    // floor that half of its own half does not.
    let floor = Size::new(300.0, 0.0);
    assert_eq!(mux.split(Axis::Across, ROOM, floor), Err(NoSplit::TooSmall));
    assert!(front(&mux).is_zoomed(), "a split refused costs nothing");
    let new = mux
        .split(Axis::Across, ROOM, ANY)
        .unwrap_or_else(|error| panic!("{error}"));
    assert!(!front(&mux).is_zoomed());
    assert_eq!(shown(&mux).len(), 3);
    assert_eq!(front(&mux).focus(), new);
}

#[test]
fn moving_the_focus_ends_a_zoom_and_toward_an_edge_too() {
    let mut mux = side_by_side(2);
    let panes = front(&mux).pane_ids();
    assert!(mux.toggle_zoom());
    assert!(mux.focus_toward(Toward::Left, ROOM));
    assert!(!front(&mux).is_zoomed());
    assert_eq!(front(&mux).focus(), panes[0]);

    assert!(mux.toggle_zoom());
    assert!(mux.focus_toward(Toward::Left, ROOM), "the zoom ended");
    assert!(!front(&mux).is_zoomed());
    assert_eq!(front(&mux).focus(), panes[0], "no pane lies that way");
    assert!(!mux.focus_toward(Toward::Left, ROOM), "nothing changed");
}

#[test]
fn the_focus_given_to_a_hidden_pane_ends_the_zoom() {
    let mut mux = side_by_side(2);
    let panes = front(&mux).pane_ids();
    assert!(mux.toggle_zoom());
    assert!(!mux.focus_pane(panes[1]), "it has the focus already");
    assert!(front(&mux).is_zoomed());
    assert!(mux.focus_pane(panes[0]));
    assert!(!front(&mux).is_zoomed());
    assert_eq!(shown(&mux), panes);
}

#[test]
fn closing_the_zoomed_pane_ends_the_zoom() {
    let mut mux = side_by_side(3);
    let panes = front(&mux).pane_ids();
    assert!(mux.toggle_zoom());
    assert!(!mux.close_pane());
    assert!(!front(&mux).is_zoomed());
    assert_eq!(shown(&mux), panes[..2]);
}

#[test]
fn a_hidden_pane_closing_leaves_the_zoom_until_none_is_hidden() {
    let mut mux = side_by_side(3);
    let panes = front(&mux).pane_ids();
    assert!(mux.toggle_zoom());
    assert!(!mux.close_pane_by_id(panes[0]));
    assert!(front(&mux).is_zoomed());
    assert_eq!(shown(&mux), [panes[2]]);
    assert!(!mux.close_pane_by_id(panes[1]));
    assert!(!front(&mux).is_zoomed(), "no pane is left to hide");
    assert_eq!(front(&mux).title(Some(Path::new(HOME))), "~");
    assert!(!mux.toggle_zoom());
}

#[test]
fn no_gap_is_taken_hold_of_or_moved_while_zoomed() {
    let mut mux = side_by_side(2);
    let held = front(&mux)
        .divider_at(ON_THE_GAP, ROOM)
        .unwrap_or_else(|| panic!("no gap is there"));
    let before = front(&mux).places(ROOM);
    assert!(mux.toggle_zoom());
    assert_eq!(front(&mux).divider_at(ON_THE_GAP, ROOM), None);
    let moved = mux.move_divider(held, Point::new(300.0, 300.0), ROOM, ANY);
    assert_eq!(moved, DividerMove::Gone);
    assert!(mux.toggle_zoom());
    assert_eq!(front(&mux).places(ROOM), before);
}

// The tabs kept across a quit hold no zoom: each opens with all its
// panes shown.
#[test]
fn a_zoom_is_not_in_the_picture_kept_of_the_tabs() {
    let mut mux = side_by_side(2);
    let plain = mux.layout();
    assert!(mux.toggle_zoom());
    assert_eq!(mux.layout(), plain);
}
