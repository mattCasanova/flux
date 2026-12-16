//! Zoom: one pane shown alone over its tab, the others hidden but
//! alive.

use flux_terminal::PaneId;
use flux_types::Rect;

use super::support::{mux_with_tabs, seed};
use crate::{MuxState, SplitAxis, Tab};

/// One tab, two panes side by side over an 800x600 content rect;
/// returns (mux, left id, right id). Focus is on the right pane.
fn split_tab() -> (MuxState, PaneId, PaneId) {
    let mut mux = mux_with_tabs(1);
    let left = mux.focused_pane().unwrap().id;
    let right = mux
        .split_focused(SplitAxis::Horizontal, seed(0, 40, 24))
        .unwrap();
    mux.tabs[0].layout(split_tab_content(), 1.0);
    (mux, left, right)
}

fn visible_ids(tab: &Tab) -> Vec<PaneId> {
    tab.visible_panes().iter().map(|p| p.id).collect()
}

#[test]
fn zoom_gives_the_focused_pane_the_whole_tab_and_back() {
    let (mut mux, left, right) = split_tab();
    let tab = &mut mux.tabs[0];
    let left_before = tab.root.find(left).unwrap().viewport;
    let right_before = tab.root.find(right).unwrap().viewport;
    assert_eq!(tab.dividers().len(), 1);

    zooming_shows_the_focused_pane_alone(tab, (left, left_before), right);
    a_layout_while_zoomed_resizes_only_the_zoomed_pane(tab, (left, left_before), right);
    zooming_again_puts_both_panes_back(tab, left, (right, right_before));
}

/// The content rect `split_tab` lays its tab out over.
fn split_tab_content() -> Rect {
    Rect::new(0.0, 0.0, 800.0, 600.0)
}

/// `left` is the hidden pane and where it was before the zoom.
fn zooming_shows_the_focused_pane_alone(tab: &mut Tab, left: (PaneId, Rect), right: PaneId) {
    let (left, left_before) = left;
    assert!(tab.toggle_zoom());
    assert!(tab.is_zoomed());
    assert_eq!(visible_ids(tab), vec![right]);
    assert_eq!(tab.hidden_panes(), 1);
    assert_eq!(tab.root.find(right).unwrap().viewport, split_tab_content());
    assert_eq!(
        tab.root.find(left).unwrap().viewport,
        left_before,
        "the hidden pane keeps its place"
    );
    assert!(tab.dividers().is_empty(), "no divider to draw");
}

/// A layout over a new rect while zoomed resizes only the zoomed
/// pane. The tab is laid out over its first rect again after.
fn a_layout_while_zoomed_resizes_only_the_zoomed_pane(
    tab: &mut Tab,
    left: (PaneId, Rect),
    right: PaneId,
) {
    let (left, left_before) = left;
    let bigger = Rect::new(0.0, 0.0, 1000.0, 700.0);
    tab.layout(bigger, 1.0);
    assert_eq!(tab.root.find(right).unwrap().viewport, bigger);
    assert_eq!(tab.root.find(left).unwrap().viewport, left_before);
    tab.layout(split_tab_content(), 1.0);
}

/// `right` is the zoomed pane and where it was before the zoom.
fn zooming_again_puts_both_panes_back(tab: &mut Tab, left: PaneId, right: (PaneId, Rect)) {
    let (right, right_before) = right;
    assert!(tab.toggle_zoom());
    assert!(!tab.is_zoomed());
    assert_eq!(visible_ids(tab), vec![left, right]);
    assert_eq!(tab.hidden_panes(), 0);
    assert_eq!(tab.root.find(right).unwrap().viewport, right_before);
    assert_eq!(tab.dividers().len(), 1);
}

#[test]
fn a_lone_pane_cannot_be_zoomed() {
    let mut mux = mux_with_tabs(1);
    assert!(!mux.tabs[0].toggle_zoom());
    assert!(!mux.tabs[0].is_zoomed());
}

#[test]
fn focus_moves_out_of_zoom_among_the_restored_panes() {
    let (mut mux, left, right) = split_tab();
    let tab = &mut mux.tabs[0];
    tab.toggle_zoom();
    // Toward the edge: nowhere to go, but zoom still ends.
    assert!(!tab.focus_direction(1, 0));
    assert!(!tab.is_zoomed());
    assert_eq!(tab.focus, right);

    tab.toggle_zoom();
    assert!(tab.focus_direction(-1, 0));
    assert!(!tab.is_zoomed());
    assert_eq!(tab.focus, left);
}

#[test]
fn splitting_and_closing_end_zoom() {
    let (mut mux, _, _) = split_tab();
    mux.tabs[0].toggle_zoom();
    mux.split_focused(SplitAxis::Vertical, seed(0, 40, 12))
        .unwrap();
    assert!(!mux.tabs[0].is_zoomed());
    assert_eq!(mux.tabs[0].visible_panes().len(), 3);

    mux.tabs[0].toggle_zoom();
    assert!(!mux.close_focused_pane());
    assert!(!mux.tabs[0].is_zoomed());
    assert_eq!(mux.tabs[0].visible_panes().len(), 2);
}

#[test]
fn zoom_survives_a_hidden_shell_exiting_unless_it_was_the_last() {
    let (mut mux, left, right) = split_tab();
    let third = mux
        .split_focused(SplitAxis::Vertical, seed(0, 40, 12))
        .unwrap();
    mux.tabs[0].toggle_zoom();
    assert_eq!(mux.tabs[0].hidden_panes(), 2);

    assert_eq!(mux.remove_pane_anywhere(left), None);
    assert!(mux.tabs[0].is_zoomed());
    assert_eq!(mux.tabs[0].hidden_panes(), 1);
    assert_eq!(visible_ids(&mux.tabs[0]), vec![third]);

    assert_eq!(mux.remove_pane_anywhere(right), None);
    assert!(!mux.tabs[0].is_zoomed(), "nothing left to hide");
    assert_eq!(visible_ids(&mux.tabs[0]), vec![third]);
}

#[test]
fn the_zoomed_shell_exiting_brings_the_others_back() {
    let (mut mux, left, right) = split_tab();
    mux.tabs[0].toggle_zoom();
    assert_eq!(mux.remove_pane_anywhere(right), None);
    let tab = &mux.tabs[0];
    assert!(!tab.is_zoomed());
    assert_eq!(tab.focus, left);
    assert_eq!(visible_ids(tab), vec![left]);
}

/// A zoomed id the tab does not hold is a bug elsewhere; the tab
/// then counts as not zoomed, and shows every pane it has.
#[test]
fn a_zoomed_pane_the_tab_does_not_hold_is_not_a_zoom() {
    let (mut mux, left, right) = split_tab();
    let tab = &mut mux.tabs[0];
    tab.zoomed = Some(999);
    assert!(!tab.is_zoomed());
    assert_eq!(visible_ids(tab), vec![left, right]);
}

/// A focus the tab does not hold is a bug elsewhere; the saved
/// layout then names the first pane, which is one that exists.
#[test]
fn a_focus_the_tab_does_not_hold_is_saved_as_the_first_pane() {
    let (mut mux, _, _) = split_tab();
    mux.tabs[0].focus = 999;
    let layout = mux.layout().expect("a tab with shells has a layout");
    assert_eq!(layout.tabs[0].focus, 0);
}

/// Three panes, zoomed on the last: when its shell exits the zoom
/// ends there and then, not when it is next asked about.
#[test]
fn the_zoomed_shell_exiting_among_three_ends_the_zoom() {
    let (mut mux, left, right) = split_tab();
    let third = mux
        .split_focused(SplitAxis::Vertical, seed(0, 40, 12))
        .unwrap();
    assert!(mux.tabs[0].toggle_zoom());
    assert_eq!(mux.remove_pane_anywhere(third), None);
    let tab = &mux.tabs[0];
    assert_eq!((tab.zoomed, tab.focus), (None, right));
    assert_eq!(visible_ids(tab), vec![left, right]);
}

#[test]
fn a_shell_exiting_without_the_focus_leaves_the_focus_where_it_was() {
    let (mut mux, left, right) = split_tab();
    let third = mux
        .split_focused(SplitAxis::Vertical, seed(0, 40, 12))
        .unwrap();
    assert_eq!(mux.remove_pane_anywhere(left), None);
    let tab = &mux.tabs[0];
    assert_eq!((tab.focus, tab.root.ids()), (third, vec![right, third]));
}

/// The panes to draw into, for changing: the same ones as for
/// reading, all of them or the zoomed one alone.
#[test]
fn the_panes_on_screen_can_be_changed_all_or_the_zoomed_one_alone() {
    let (mut mux, left, right) = split_tab();
    let tab = &mut mux.tabs[0];
    let ids =
        |tab: &mut Tab| -> Vec<PaneId> { tab.visible_panes_mut().iter().map(|p| p.id).collect() };
    let all = ids(tab);
    assert!(tab.toggle_zoom());
    assert_eq!((all, ids(tab)), (vec![left, right], vec![right]));
}
