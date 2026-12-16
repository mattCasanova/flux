//! Splits: laying panes out side by side, moving focus between
//! them, and closing one.

use flux_types::Rect;

use super::support::{mux_with_tabs, recording_pane, seed};
use crate::{PaneNode, SPLIT_GUTTER, SplitAxis};

#[test]
#[expect(
    clippy::float_cmp,
    reason = "the sizes are chosen so the split comes out exact; a pane off by any amount is the bug"
)]
fn split_lays_out_side_by_side_and_focuses_the_new_pane() {
    let mut mux = mux_with_tabs(1);
    let first = mux.focused_pane().unwrap().id;
    let new = mux
        .split_focused(SplitAxis::Horizontal, seed(0, 40, 24))
        .unwrap();
    assert_ne!(new, first);
    assert_eq!(mux.focused_pane().unwrap().id, new, "new pane takes focus");

    let tab = mux.focused_tab_mut().unwrap();
    tab.root
        .layout(Rect::new(0.0, 0.0, 200.0 + SPLIT_GUTTER, 100.0));
    let a = tab.root.find(first).unwrap().viewport;
    let b = tab.root.find(new).unwrap().viewport;
    assert_eq!(a.x, 0.0);
    assert_eq!(a.width, 100.0);
    assert_eq!(b.x, 100.0 + SPLIT_GUTTER, "the gutter between");
    assert_eq!(b.width, 100.0);
    assert_eq!(a.height, 100.0);
    let mut dividers = Vec::new();
    tab.root.dividers(
        Rect::new(0.0, 0.0, 200.0 + SPLIT_GUTTER, 100.0),
        &mut dividers,
    );
    assert_eq!(dividers.len(), 1);
    assert_eq!(dividers[0].x, 100.0);
    assert_eq!(dividers[0].width, SPLIT_GUTTER);
}

#[test]
#[expect(
    clippy::float_cmp,
    reason = "the sizes are chosen so the split comes out exact; a pane off by any amount is the bug"
)]
fn nested_split_and_directional_focus() {
    let mut mux = mux_with_tabs(1);
    let a = mux.focused_pane().unwrap().id;
    let b = mux
        .split_focused(SplitAxis::Horizontal, seed(0, 40, 24))
        .unwrap();
    // Split the right pane vertically: c below b.
    let c = mux
        .split_focused(SplitAxis::Vertical, seed(0, 40, 12))
        .unwrap();
    let tab = mux.focused_tab_mut().unwrap();
    tab.root.layout(Rect::new(
        0.0,
        0.0,
        200.0 + SPLIT_GUTTER,
        100.0 + SPLIT_GUTTER,
    ));
    assert_eq!(tab.root.ids(), vec![a, b, c]);
    let vb = tab.root.find(b).unwrap().viewport;
    let vc = tab.root.find(c).unwrap().viewport;
    assert_eq!(vb.y, 0.0);
    assert_eq!(vc.y, 50.0 + SPLIT_GUTTER);
    assert_eq!(vb.height, 50.0);

    // From c (bottom-right): up → b, left → a.
    assert_eq!(tab.focus, c);
    assert!(tab.focus_direction(0, -1));
    assert_eq!(tab.focus, b);
    assert!(tab.focus_direction(-1, 0));
    assert_eq!(tab.focus, a);
    assert!(!tab.focus_direction(-1, 0), "nothing left of a");
    assert!(tab.focus_direction(1, 0));
    assert!(tab.focus == b || tab.focus == c);
}

#[test]
fn close_pane_collapses_the_split_and_refocuses() {
    let mut mux = mux_with_tabs(1);
    let a = mux.focused_pane().unwrap().id;
    let b = mux
        .split_focused(SplitAxis::Horizontal, seed(0, 40, 24))
        .unwrap();
    assert_eq!(mux.focused_pane().unwrap().id, b);
    assert!(!mux.close_focused_pane(), "tab still has a pane");
    assert_eq!(mux.focused_pane().unwrap().id, a);
    assert!(matches!(mux.focused_tab().unwrap().root, PaneNode::Leaf(_)));
    assert!(mux.close_focused_pane(), "last pane → tab is empty");
}

#[test]
fn exited_pane_is_removed_from_its_tab() {
    let mut mux = mux_with_tabs(2);
    // Split tab 1 (current), then go to tab 0.
    let b = mux
        .split_focused(SplitAxis::Vertical, seed(0, 80, 12))
        .unwrap();
    mux.select_tab(0);
    assert_eq!(mux.remove_pane_anywhere(b), None, "tab 1 still has a pane");
    assert!(matches!(mux.tabs[1].root, PaneNode::Leaf(_)));
    let lone = mux.tabs[0].root.ids()[0];
    assert_eq!(
        mux.remove_pane_anywhere(lone),
        Some(0),
        "root leaf → tab empty"
    );
}

/// A split, then a second below its right pane: panes a | (b / c),
/// in that order. Focus is on c.
fn three_panes() -> (crate::MuxState, [flux_terminal::PaneId; 3]) {
    let mut mux = mux_with_tabs(1);
    let a = mux.focused_pane().unwrap().id;
    let b = mux
        .split_focused(SplitAxis::Horizontal, seed(0, 40, 24))
        .unwrap();
    let c = mux
        .split_focused(SplitAxis::Vertical, seed(0, 40, 12))
        .unwrap();
    (mux, [a, b, c])
}

#[test]
fn splitting_a_pane_the_tab_does_not_hold_splits_nothing() {
    let (mut mux, panes) = three_panes();
    let (stray, _) = recording_pane(false);
    let tab = &mut mux.tabs[0];
    let error = crate::tree::split_at(&mut tab.root, 999, SplitAxis::Vertical, stray).unwrap_err();
    assert!(error.to_string().contains("999"), "{error}");
    assert_eq!(tab.root.ids(), panes, "the tree is as it was");
}

#[test]
fn the_neighbor_is_the_pane_after_or_else_the_one_before() {
    let (mux, [a, b, c]) = three_panes();
    let root = &mux.tabs[0].root;
    assert_eq!(root.neighbor_of(a), Some(b));
    assert_eq!(root.neighbor_of(b), Some(c));
    assert_eq!(root.neighbor_of(c), Some(b), "the last pane's is before it");
    assert_eq!(root.neighbor_of(999), None, "not in the tree: no neighbor");
}

#[test]
fn closing_a_focus_the_tab_does_not_hold_closes_nothing() {
    let (mut mux, [a, b, c]) = three_panes();
    mux.tabs[0].focus = 999;
    assert!(!mux.close_focused_pane());
    let tab = &mux.tabs[0];
    assert_eq!(tab.root.ids(), vec![a, b, c], "no pane was closed");
    assert_eq!(tab.focus, a, "the focus is back on a pane that is there");
}

/// Which pane takes the focus when the focused one goes, for each
/// place in a tab of three, closed by the user and by its shell
/// ending. This pins what was already right before the two ways
/// came to share `neighbor_of`: it passes on the code before it,
/// and is here so that they keep agreeing.
#[test]
fn the_focus_goes_to_the_pane_after_or_else_the_one_before() {
    for (leaving, heir) in [(0, 1), (1, 2), (2, 1)] {
        let (mut mux, panes) = three_panes();
        mux.tabs[0].focus = panes[leaving];
        assert!(!mux.close_focused_pane());
        assert_eq!(mux.tabs[0].focus, panes[heir], "closed pane {leaving}");
        assert!(!mux.tabs[0].root.contains(panes[leaving]));

        let (mut mux, panes) = three_panes();
        mux.tabs[0].focus = panes[leaving];
        assert_eq!(mux.remove_pane_anywhere(panes[leaving]), None);
        assert_eq!(mux.tabs[0].focus, panes[heir], "pane {leaving} exited");
        assert!(!mux.tabs[0].root.contains(panes[leaving]));
    }
}

/// A split that cannot be made costs nothing: no shell is started
/// for it, and a zoomed tab stays zoomed, with the panes it had.
#[test]
fn a_refused_split_starts_no_shell_and_leaves_the_zoom() {
    use std::sync::Arc;
    use std::sync::atomic::{AtomicU16, Ordering};
    let spawned = Arc::new(AtomicU16::new(0));
    let mut mux = crate::MuxState::new();
    mux.add_domain(Box::new(super::support::FakeDomain {
        id: 0,
        spawned: spawned.clone(),
        specs: Arc::default(),
    }));
    mux.create_tab(seed(0, 80, 24)).unwrap();
    mux.split_focused(SplitAxis::Horizontal, seed(0, 40, 24))
        .unwrap();
    assert!(mux.tabs[0].toggle_zoom());
    let panes = mux.tabs[0].root.ids();
    assert_eq!(spawned.load(Ordering::SeqCst), 2);

    mux.tabs[0].focus = 999;
    let error = mux
        .split_focused(SplitAxis::Vertical, seed(0, 40, 12))
        .unwrap_err();
    assert!(error.to_string().contains("999"), "{error}");
    assert_eq!(spawned.load(Ordering::SeqCst), 2, "no shell was started");
    assert!(mux.tabs[0].is_zoomed(), "the zoom stands");
    assert_eq!(mux.tabs[0].root.ids(), panes);
}
