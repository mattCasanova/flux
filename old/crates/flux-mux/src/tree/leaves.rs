//! The two kinds of leaf a tab's tree holds, panes and surfaces, and
//! the walks over both. A pane is a shell; a surface is a rect Flux
//! draws into itself. The old walks (`panes`, `find`, `contains`,
//! `ids`) still mean panes alone; the ones here say leaf.

use flux_terminal::PaneId;
use flux_types::Rect;

use super::PaneNode;
use crate::pane::Pane;

/// A leaf with no shell: a rect Flux draws into itself. The mux knows
/// where it is and whether it has the focus, not what it shows.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct Surface {
    /// From the counter panes take theirs from, so no pane or other
    /// surface of this process has had it.
    pub(crate) id: PaneId,
    /// Where it is drawn, as last laid out.
    pub(crate) viewport: Rect,
}

impl Surface {
    /// A surface not yet laid out.
    pub(crate) const fn new(id: PaneId) -> Self {
        Self {
            id,
            viewport: Rect::new(0.0, 0.0, 0.0, 0.0),
        }
    }

    /// Its id, unlike any pane's or other surface's.
    #[must_use]
    pub const fn id(&self) -> PaneId {
        self.id
    }

    /// The rect it is drawn into, as last laid out.
    #[must_use]
    pub const fn viewport(&self) -> Rect {
        self.viewport
    }
}

/// One leaf of a tab's tree: a pane with its shell, or a surface.
#[derive(Debug, Clone, Copy)]
pub enum Leaf<'a> {
    /// A pane: a shell.
    Shell(&'a Pane),
    /// A surface: no shell.
    Surface(&'a Surface),
}

impl Leaf<'_> {
    /// The leaf's id.
    #[must_use]
    pub const fn id(&self) -> PaneId {
        match self {
            Self::Shell(pane) => pane.id,
            Self::Surface(surface) => surface.id,
        }
    }

    /// The rect the leaf is drawn into, as last laid out.
    #[must_use]
    pub const fn viewport(&self) -> Rect {
        match self {
            Self::Shell(pane) => pane.viewport,
            Self::Surface(surface) => surface.viewport,
        }
    }
}

impl PaneNode {
    /// Every leaf in the tree, panes and surfaces, first child before
    /// second.
    #[must_use]
    pub fn leaves(&self) -> Vec<Leaf<'_>> {
        let mut out = Vec::new();
        self.collect_leaves(&mut out);
        out
    }

    fn collect_leaves<'a>(&'a self, out: &mut Vec<Leaf<'a>>) {
        match self {
            Self::Leaf(pane) => out.push(Leaf::Shell(pane)),
            Self::Surface(surface) => out.push(Leaf::Surface(surface)),
            Self::Page(_) => {}
            Self::Split { first, second, .. } => {
                first.collect_leaves(out);
                second.collect_leaves(out);
            }
        }
    }

    /// Ids of every leaf, panes and surfaces, in layout order.
    #[must_use]
    pub fn leaf_ids(&self) -> Vec<PaneId> {
        self.leaves().iter().map(Leaf::id).collect()
    }

    /// Whether a leaf of either kind with this id is in the tree.
    #[must_use]
    pub fn holds(&self, id: PaneId) -> bool {
        self.leaves().iter().any(|leaf| leaf.id() == id)
    }

    /// The leaf with this id, of either kind, if it is in the tree.
    pub(crate) fn leaf(&self, id: PaneId) -> Option<Leaf<'_>> {
        self.leaves().into_iter().find(|leaf| leaf.id() == id)
    }

    /// Give leaf `id`, of either kind, the rect `room`. False when the
    /// tree holds no such leaf.
    pub(crate) fn place(&mut self, id: PaneId, room: Rect) -> bool {
        match self {
            Self::Leaf(pane) if pane.id == id => {
                pane.viewport = room;
                true
            }
            Self::Surface(surface) if surface.id == id => {
                surface.viewport = room;
                true
            }
            Self::Leaf(_) | Self::Surface(_) | Self::Page(_) => false,
            Self::Split { first, second, .. } => first.place(id, room) || second.place(id, room),
        }
    }

    /// Remove surface `id`; its sibling takes the parent's place.
    /// Returns the surface, or None if it is not in the tree or is the
    /// whole of it.
    pub(crate) fn remove_surface(&mut self, id: PaneId) -> Option<Surface> {
        self.remove_where(&|node| match node {
            Self::Surface(surface) if surface.id == id => Some(*surface),
            Self::Leaf(_) | Self::Surface(_) | Self::Page(_) | Self::Split { .. } => None,
        })
    }
}

/// A leaf that holds nothing, put where a node is moved out, for the
/// moment before it is dropped or written over. Never seen: no
/// surface or pane has this id.
pub(super) const fn hole() -> PaneNode {
    PaneNode::Surface(Surface::new(PaneId::MAX))
}
