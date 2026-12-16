//! Splits: laying panes out side by side, moving focus between
//! them, and closing one.

use flux_types::Rect;

use super::support::{mux_with_tabs, seed};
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
