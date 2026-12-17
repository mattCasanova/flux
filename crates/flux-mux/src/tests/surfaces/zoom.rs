//! Zoom with surfaces: a surface zoomed is shown alone over the whole
//! tab and every pane is hidden; a pane zoomed hides the surfaces too.
//! The two counts of what zoom hides, one by each word.

use flux_terminal::PaneId;
use flux_types::Rect;

use super::{H, ROOM, placed, rect_of, shells, surface_focused};
use crate::{MuxState, Tab};

/// Two shells side by side, a column at the edge, and a viewer beside
/// the first shell: leaves A, viewer, B, column, in layout order.
fn two_and_two() -> (MuxState, [PaneId; 4]) {
    let (mut mux, ids) = shells(&[(0, H)]);
    let column = mux.open_surface_at_edge(0.25).unwrap();
    let viewer = mux.open_surface_beside(ids[0], 0.4).unwrap();
    let leaves = [ids[0], viewer, ids[1], column];
    assert_eq!(mux.tabs[0].root.leaf_ids(), leaves);
    (mux, leaves)
}

/// What `tab` shows and hides: the visible panes, the visible leaves
/// and their rects, and the two counts of what zoom hides.
fn seen(tab: &Tab) -> (Vec<PaneId>, Vec<(PaneId, Rect)>, usize, usize) {
    let panes = tab.visible_panes().iter().map(|pane| pane.id).collect();
    let leaves = tab.visible_leaves();
    let leaves = leaves.iter().map(|l| (l.id(), l.viewport())).collect();
    (panes, leaves, tab.hidden_panes(), tab.hidden_leaves())
}

/// A surface zoomed has the whole room, and nothing else is on
/// screen: no pane (to draw or to change), no divider. Both shells
/// are hidden, and three leaves. A new room while zoomed goes to the
/// surface alone; out of zoom every leaf is where it was, to the
/// pixel. For the column and for the viewer.
#[test]
fn a_zoomed_surface_is_shown_alone_and_every_pane_is_hidden() {
    let (mut mux, [a, viewer, b, column]) = two_and_two();
    let before = placed(&mux.tabs[0]);
    let bigger = Rect::new(0.0, 0.0, 1000.0, 700.0);
    for zoomed in [column, viewer] {
        assert!(mux.focus_leaf(zoomed));
        let tab = &mut mux.tabs[0];
        assert!(tab.toggle_zoom() && tab.is_zoomed());
        assert_eq!(seen(tab), (vec![], vec![(zoomed, ROOM)], 2, 3));
        assert!(tab.visible_panes_mut().is_empty() && tab.dividers().is_empty());
        tab.layout(bigger, 1.0);
        assert_eq!(rect_of(tab, zoomed), bigger);
        assert_eq!(
            (rect_of(tab, a), rect_of(tab, b)),
            (before[0].1, before[2].1)
        );
        tab.layout(ROOM, 1.0);
        assert!(tab.toggle_zoom() && !tab.is_zoomed());
        assert_eq!(placed(tab), before, "zoomed on {zoomed}");
    }
}

/// A pane zoomed hides the surfaces as it hides the other pane: one
/// pane hidden, three leaves, and the hidden surfaces keep their rects
/// while it lasts. Out of zoom, nothing is hidden. For a pane on either
/// side of the root.
#[test]
fn a_zoomed_pane_hides_the_surfaces_too() {
    let (mut mux, [a, viewer, b, column]) = two_and_two();
    let before = placed(&mux.tabs[0]);
    for zoomed in [a, b] {
        assert!(mux.focus_leaf(zoomed));
        let tab = &mut mux.tabs[0];
        assert!(tab.toggle_zoom());
        assert_eq!(seen(tab), (vec![zoomed], vec![(zoomed, ROOM)], 1, 3));
        let kept = [viewer, column].map(|id| rect_of(tab, id));
        assert_eq!(kept, [before[1].1, before[3].1], "zoomed on {zoomed}");
        assert!(tab.toggle_zoom());
    }
    let tab = &mux.tabs[0];
    assert_eq!(seen(tab), (vec![a, b], before, 0, 0));
    assert_eq!(tab.root.leaf_ids(), vec![a, viewer, b, column]);
}

/// Zoomed on a surface: the focus given to it again keeps the zoom; a
/// move by place ends it and goes left to the nearest leaf.
#[test]
fn a_zoomed_surface_keeps_its_zoom_until_the_focus_leaves_it() {
    let (mut mux, [_, _, b, column]) = two_and_two();
    assert!(mux.focus_leaf(column));
    assert!(mux.tabs[0].toggle_zoom());
    assert!(mux.focus_leaf(column));
    let tab = &mut mux.tabs[0];
    assert!(tab.is_zoomed() && surface_focused(tab, column));
    assert!(tab.focus_direction(-1, 0));
    assert_eq!((tab.is_zoomed(), tab.focus), (false, b));
}
