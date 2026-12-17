//! Surfaces: leaves with no shell, laid out, divided, focused, zoomed
//! and closed like panes. The tree with a surface in it, built by
//! hand, is in `tree`; opening one in `open`; the focus, and the shell
//! in front while a surface has it, in `focus`; zoom in `zoom`; closing
//! a surface, and a shell going beside one, in `close`; splitting with
//! a surface in focus in `split`; the gaps beside a surface in
//! `dividers`; the saved layout in `saved`; what walks the shells in
//! `shells`.

use flux_terminal::PaneId;
use flux_types::Rect;

use super::dividers::grown;
use crate::{Leaf, MuxState, PaneNode, Surface, Tab};

mod close;
mod dividers;
mod focus;
mod generated;
mod open;
mod saved;
mod shells;
mod split;
mod tree;
mod zoom;

// The room tabs here are laid out over, at a scale of 1 (a gap of 14
// pixels): off the origin, and 600 by 400 once a gap is taken from it,
// so every term of a sum counts. The one the divider tests use.
use super::dividers::ROOM;

const H: crate::SplitAxis = crate::SplitAxis::Horizontal;
const V: crate::SplitAxis = crate::SplitAxis::Vertical;

/// One tab of shells grown by `splits` (each pair splits the shell at
/// that place in layout order), laid out over [`ROOM`], the last new
/// shell focused; and its shells' ids, in layout order.
fn shells(splits: &super::dividers::Splits) -> (MuxState, Vec<PaneId>) {
    let mux = grown(splits);
    let ids = mux.tabs[0].root.ids();
    (mux, ids)
}

/// Each leaf's id and rect, in layout order.
fn placed(tab: &Tab) -> Vec<(PaneId, Rect)> {
    let leaves = tab.root.leaves();
    leaves.iter().map(|l| (l.id(), l.viewport())).collect()
}

/// The rect of leaf `id` of `tab`.
fn rect_of(tab: &Tab, id: PaneId) -> Rect {
    let Some(leaf) = tab.root.leaf(id) else {
        panic!("leaf {id} is not in the tab");
    };
    leaf.viewport()
}

/// The id of the shell in front of `tab`, if any.
fn in_front(tab: &Tab) -> Option<PaneId> {
    tab.shell_in_front().map(|pane| pane.id)
}

/// Run `work`, failing if it logs an error; what it returned.
fn no_error<T>(work: impl FnOnce() -> T) -> T {
    let (out, log) = flux_testlog::logged(work);
    let errors = flux_testlog::at(&log, log::Level::Error);
    assert!(errors.is_empty(), "{errors:?}");
    out
}

/// Run `work`, failing unless it logs exactly one error and that one
/// holds `words`; what it returned.
fn one_error<T>(words: &str, work: impl FnOnce() -> T) -> T {
    let (out, log) = flux_testlog::logged(work);
    let errors = flux_testlog::at(&log, log::Level::Error);
    assert!(errors.len() == 1 && errors[0].contains(words), "{log:?}");
    out
}

/// Whether the focus is on surface `id`, as `focused_leaf` says it.
fn surface_focused(tab: &Tab, id: PaneId) -> bool {
    matches!(tab.focused_leaf(), Some(Leaf::Surface(s)) if s.id() == id)
}

/// A surface with this id, not yet laid out, as a node.
const fn surface(id: PaneId) -> PaneNode {
    PaneNode::Surface(Surface {
        id,
        viewport: Rect::new(0.0, 0.0, 0.0, 0.0),
    })
}
