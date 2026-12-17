//! Surfaces: leaves with no shell, laid out, divided, focused, zoomed
//! and closed like panes. The tree with a surface in it, built by
//! hand, is in `tree`.

use flux_terminal::PaneId;
use flux_types::Rect;

use crate::{PaneNode, Surface};

mod tree;

/// The room tabs here are laid out over, at a scale of 1 (a gap of 14
/// pixels): off the origin, and 600 by 400 once a gap is taken from
/// it, so every term of a sum counts.
const ROOM: Rect = Rect::new(10.0, 20.0, 614.0, 414.0);

/// A surface with this id, not yet laid out, as a node.
const fn surface(id: PaneId) -> PaneNode {
    PaneNode::Surface(Surface {
        id,
        viewport: Rect::new(0.0, 0.0, 0.0, 0.0),
    })
}
