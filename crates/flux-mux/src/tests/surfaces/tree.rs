//! A tree with a surface in it, built by hand: the surface is laid out
//! and has its gap drawn as a pane does, the walks over leaves find it
//! in layout order, and the walks over panes do not.

use flux_terminal::PaneId;
use flux_types::Rect;

use super::super::support::{mux_with_tabs, seed};
use super::{ROOM, placed, surface};
use crate::{Leaf, MuxState, PaneNode, SplitAxis, Surface};

/// The surface's id here: far from the panes'.
const SURFACE: PaneId = 50;

/// `H[H[A | B] | S]`, the root at 0.75: two shells and, right of
/// them, a surface with a quarter of the room, laid out over
/// [`ROOM`]. The two shells' ids.
fn shells_then_surface() -> (MuxState, [PaneId; 2]) {
    let mut mux = mux_with_tabs(1);
    let a = mux.tabs[0].focus;
    let b = mux
        .split_focused(SplitAxis::Horizontal, seed(0, 40, 24))
        .unwrap();
    let tab = &mut mux.tabs[0];
    let shells = std::mem::replace(&mut tab.root, surface(SURFACE));
    tab.root = PaneNode::Split {
        axis: SplitAxis::Horizontal,
        ratio: 0.75,
        first: Box::new(shells),
        second: Box::new(surface(SURFACE)),
    };
    tab.layout(ROOM, 1.0);
    (mux, [a, b])
}

/// The 600 pixels past the root's gap: 450 to the shells, 150 to the
/// surface; the shells' 450 less their own gap, 218 each.
#[test]
fn a_surface_takes_its_share_and_its_gap_as_a_pane_does() {
    let (mux, [a, b]) = shells_then_surface();
    let tab = &mux.tabs[0];
    assert_eq!(
        placed(tab),
        vec![
            (a, Rect::new(10.0, 20.0, 218.0, 414.0)),
            (b, Rect::new(242.0, 20.0, 218.0, 414.0)),
            (SURFACE, Rect::new(474.0, 20.0, 150.0, 414.0)),
        ]
    );
    assert_eq!(
        tab.dividers(),
        vec![
            Rect::new(460.0, 20.0, 14.0, 414.0),
            Rect::new(228.0, 20.0, 14.0, 414.0),
        ]
    );
}

/// The walks over leaves see the surface; the walks over panes, which
/// the app's shells are drained and resized through, do not.
#[test]
fn a_surface_is_a_leaf_and_not_a_pane() {
    let (mux, [a, b]) = shells_then_surface();
    let root = &mux.tabs[0].root;
    assert_eq!(root.leaf_ids(), vec![a, b, SURFACE]);
    assert_eq!((root.ids(), root.panes().len()), (vec![a, b], 2));
    assert_eq!(
        [SURFACE, a, 999].map(|id| (root.holds(id), root.contains(id))),
        [(true, false), (true, true), (false, false)]
    );
    assert!(root.find(SURFACE).is_none());
    let leaves = root.leaves();
    assert!(matches!(leaves[0], Leaf::Shell(pane) if pane.id == a));
    let Leaf::Surface(found) = leaves[2] else {
        panic!("the last leaf is the surface: {leaves:?}");
    };
    let want = Surface {
        id: SURFACE,
        viewport: Rect::new(474.0, 20.0, 150.0, 414.0),
    };
    assert_eq!(
        (*found, found.id(), found.viewport()),
        (want, SURFACE, want.viewport)
    );
}

/// A surface first and stacked: on top with a quarter of the 400
/// pixels past the gap, and first in layout order.
#[test]
fn a_surface_on_top_comes_first() {
    let mut mux = mux_with_tabs(1);
    let a = mux.tabs[0].focus;
    let tab = &mut mux.tabs[0];
    let shell = std::mem::replace(&mut tab.root, surface(SURFACE));
    tab.root = PaneNode::Split {
        axis: SplitAxis::Vertical,
        ratio: 0.25,
        first: Box::new(surface(SURFACE)),
        second: Box::new(shell),
    };
    tab.layout(ROOM, 1.0);
    assert_eq!(
        placed(tab),
        vec![
            (SURFACE, Rect::new(10.0, 20.0, 614.0, 100.0)),
            (a, Rect::new(10.0, 134.0, 614.0, 300.0)),
        ]
    );
    assert_eq!(tab.dividers(), vec![Rect::new(10.0, 120.0, 614.0, 14.0)]);
}

/// A pane removed beside a surface: its sibling takes its place, the
/// surface and the root's ratio stay. A surface's id removes no pane.
#[test]
fn removing_a_pane_leaves_the_surface_where_it_was() {
    let (mut mux, [a, b]) = shells_then_surface();
    let tab = &mut mux.tabs[0];
    assert!(tab.root.remove_leaf(SURFACE).is_none());
    assert_eq!(tab.root.leaf_ids(), vec![a, b, SURFACE]);
    assert_eq!(tab.root.remove_leaf(b).map(|pane| pane.id), Some(b));
    assert!(
        matches!(tab.root, PaneNode::Split { ratio, .. } if ratio.to_bits() == 0.75_f32.to_bits())
    );
    tab.layout(ROOM, 1.0);
    assert_eq!(
        placed(tab),
        vec![
            (a, Rect::new(10.0, 20.0, 450.0, 414.0)),
            (SURFACE, Rect::new(474.0, 20.0, 150.0, 414.0)),
        ]
    );
}

/// Asked to split a leaf the tree does not hold, where the way down
/// ends at a surface: nothing is split, the error names the id, and
/// the bug is logged.
#[test]
fn splitting_a_leaf_the_tree_does_not_hold_splits_no_surface() {
    let (mut mux, [a, b]) = shells_then_surface();
    let tab = &mut mux.tabs[0];
    let ask = (SplitAxis::Horizontal, 0.5);
    let (split, log) =
        flux_testlog::logged(|| crate::tree::split_leaf(&mut tab.root, 999, ask, surface(60)));
    let error = split.unwrap_err();
    assert!(error.to_string().contains("999"), "{error}");
    assert_eq!(tab.root.leaf_ids(), vec![a, b, SURFACE]);
    let errors = flux_testlog::at(&log, log::Level::Error);
    assert!(errors.len() == 1 && errors[0].contains("999"), "{log:?}");
}
