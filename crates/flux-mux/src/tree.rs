//! The pane tree of one tab: leaves are shells, inner nodes are
//! splits. Laying it out, finding panes in it, splitting and removing
//! leaves.

use anyhow::Result;

use flux_input::InputEditor;
use flux_terminal::state::TerminalState;
use flux_terminal::{PaneId, Pty};
use flux_types::Rect;

use crate::pane::Pane;
use crate::tab::Page;

/// Which way a split divides its space.
#[derive(Debug, Clone, Copy, PartialEq, Eq, serde::Serialize, serde::Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum SplitAxis {
    /// Panes side by side (left | right).
    Horizontal,
    /// Panes stacked (top / bottom).
    Vertical,
}

/// The pane tree: leaves are shells, inner nodes split their space
/// between two children at `ratio` (first child's share, 0..1).
#[derive(Debug)]
pub enum PaneNode {
    /// One pane.
    Leaf(Box<Pane>),
    /// No panes at all: the tab shows one of Flux's own pages.
    Page(Page),
    /// Two sub-trees sharing this node's space.
    Split {
        /// Side by side or stacked.
        axis: SplitAxis,
        /// The first child's share of the space, between 0 and 1.
        ratio: f32,
        /// The left or top child.
        first: Box<Self>,
        /// The right or bottom child.
        second: Box<Self>,
    },
}

/// Gap between split panes, in points. A divider line is drawn down
/// its middle, and so is the border of the pane in focus: half the
/// gap is the room between that line and each pane's text.
pub const SPLIT_GUTTER: f32 = 14.0;

/// The gap between split panes in pixels, on a screen with `scale`
/// pixels to a point (2 on a Retina screen).
///
/// It is [`SPLIT_GUTTER`] points, to the nearest whole pixel, so it
/// grows with the screen's scale as the window's padding does. The
/// model has no window: whoever lays a tab out says the scale.
#[must_use]
pub fn split_gutter(scale: f32) -> f32 {
    (SPLIT_GUTTER * scale).round()
}

impl PaneNode {
    /// Assign a viewport to every leaf by walking the tree over
    /// `available`. Split children are separated by `gutter` pixels.
    pub fn layout(&mut self, available: Rect, gutter: f32) {
        match self {
            Self::Leaf(pane) => pane.viewport = available,
            Self::Page(_) => {}
            Self::Split {
                axis,
                ratio,
                first,
                second,
            } => {
                let (a, b) = split_rect(available, *axis, *ratio, gutter);
                first.layout(a, gutter);
                second.layout(b, gutter);
            }
        }
    }

    /// Divider line rectangles between split children (for drawing),
    /// in the same coordinates, and with the same `gutter`, as the
    /// last `layout`.
    pub fn dividers(&self, available: Rect, gutter: f32, out: &mut Vec<Rect>) {
        if let Self::Split {
            axis,
            ratio,
            first,
            second,
        } = self
        {
            let (a, b) = split_rect(available, *axis, *ratio, gutter);
            out.push(gap_between(a, b, *axis));
            first.dividers(a, gutter, out);
            second.dividers(b, gutter, out);
        }
    }

    /// Every pane in the tree, first child before second.
    #[must_use]
    pub fn panes(&self) -> Vec<&Pane> {
        let mut out = Vec::new();
        self.collect(&mut out);
        out
    }

    /// Every pane in the tree, mutable, first child before second.
    pub fn panes_mut(&mut self) -> Vec<&mut Pane> {
        let mut out = Vec::new();
        self.collect_mut(&mut out);
        out
    }

    fn collect<'a>(&'a self, out: &mut Vec<&'a Pane>) {
        match self {
            Self::Leaf(pane) => out.push(&**pane),
            Self::Page(_) => {}
            Self::Split { first, second, .. } => {
                first.collect(out);
                second.collect(out);
            }
        }
    }

    fn collect_mut<'a>(&'a mut self, out: &mut Vec<&'a mut Pane>) {
        match self {
            Self::Leaf(pane) => out.push(&mut **pane),
            Self::Page(_) => {}
            Self::Split { first, second, .. } => {
                first.collect_mut(out);
                second.collect_mut(out);
            }
        }
    }

    /// The pane with this id, if it is in the tree.
    #[must_use]
    pub fn find(&self, id: PaneId) -> Option<&Pane> {
        self.panes().into_iter().find(|p| p.id == id)
    }

    /// The pane with this id, mutable, if it is in the tree.
    pub fn find_mut(&mut self, id: PaneId) -> Option<&mut Pane> {
        self.panes_mut().into_iter().find(|p| p.id == id)
    }

    /// The pane that takes the focus when `leaving` is removed: the
    /// one after it in layout order, or the one before the last.
    ///
    /// `None` when `leaving` is not in the tree, or is alone in it.
    /// Both are bugs in the caller and are logged here: there is no
    /// pane to name, and the caller must not move the focus.
    pub(crate) fn neighbor_of(&self, leaving: PaneId) -> Option<PaneId> {
        let ids = self.ids();
        let Some(at) = ids.iter().position(|&id| id == leaving) else {
            log::error!(
                "pane {leaving} was expected in a tab that holds {ids:?}; no neighbor is named for it"
            );
            return None;
        };
        let neighbor = ids
            .get(at + 1)
            .or_else(|| at.checked_sub(1).and_then(|before| ids.get(before)))
            .copied();
        if neighbor.is_none() {
            log::error!("pane {leaving} is alone in its tab; it has no neighbor to take the focus");
        }
        neighbor
    }

    /// Whether a pane with this id is in the tree.
    #[must_use]
    pub fn contains(&self, id: PaneId) -> bool {
        self.find(id).is_some()
    }

    /// Remove leaf `id`; its sibling takes the parent's place. Returns
    /// the removed pane, or None if `id` is the root leaf (a tab can't
    /// be emptied this way) or not present.
    pub fn remove_leaf(&mut self, id: PaneId) -> Option<Pane> {
        match self {
            Self::Leaf(_) | Self::Page(_) => None,
            Self::Split { first, second, .. } => {
                let (removed, keep) = if let Some(pane) = first.take_if_leaf(id) {
                    (pane, second)
                } else if let Some(pane) = second.take_if_leaf(id) {
                    (pane, first)
                } else {
                    return first.remove_leaf(id).or_else(|| second.remove_leaf(id));
                };
                let keep = std::mem::replace(keep, Box::new(Self::Leaf(Box::new(dummy_pane()))));
                *self = *keep;
                Some(*removed)
            }
        }
    }

    /// If this node is the leaf holding pane `id`, take the pane out,
    /// leaving a placeholder for the caller to drop.
    fn take_if_leaf(&mut self, id: PaneId) -> Option<Box<Pane>> {
        match self {
            Self::Leaf(pane) if pane.id == id => {
                Some(std::mem::replace(pane, Box::new(dummy_pane())))
            }
            Self::Leaf(_) | Self::Split { .. } | Self::Page(_) => None,
        }
    }

    /// Ids of all panes, in layout order (left→right, top→bottom
    /// within splits).
    #[must_use]
    pub fn ids(&self) -> Vec<PaneId> {
        self.panes().iter().map(|p| p.id).collect()
    }
}

/// The gap between `a` and `b`, the two halves of a split along
/// `axis`: the strip from the far edge of `a` to the near edge of `b`.
pub(crate) fn gap_between(a: Rect, b: Rect, axis: SplitAxis) -> Rect {
    match axis {
        SplitAxis::Horizontal => Rect::new(a.x + a.width, a.y, b.x - (a.x + a.width), a.height),
        SplitAxis::Vertical => Rect::new(a.x, a.y + a.height, a.width, b.y - (a.y + a.height)),
    }
}

/// Split `r` along `axis` at `ratio`, leaving `g` pixels between.
pub(crate) fn split_rect(r: Rect, axis: SplitAxis, ratio: f32, g: f32) -> (Rect, Rect) {
    match axis {
        SplitAxis::Horizontal => {
            let w = ((r.width - g) * ratio).max(0.0);
            (
                Rect::new(r.x, r.y, w, r.height),
                Rect::new(r.x + w + g, r.y, (r.width - w - g).max(0.0), r.height),
            )
        }
        SplitAxis::Vertical => {
            let h = ((r.height - g) * ratio).max(0.0);
            (
                Rect::new(r.x, r.y, r.width, h),
                Rect::new(r.x, r.y + h + g, r.width, (r.height - h - g).max(0.0)),
            )
        }
    }
}

/// A placeholder leaf used only mid-mutation; never observable.
fn dummy_pane() -> Pane {
    struct NoPty;
    impl Pty for NoPty {
        fn write(&mut self, _: &[u8]) -> Result<()> {
            Ok(())
        }
        fn read_events(&self) -> Vec<flux_terminal::pty::PtyEvent> {
            Vec::new()
        }
        fn resize(&mut self, _: u16, _: u16) -> Result<()> {
            Ok(())
        }
    }
    Pane::new(
        PaneId::MAX,
        0,
        Box::new(NoPty),
        TerminalState::new(1, 1, 0, flux_types::ResolvedTheme::default()),
        InputEditor::new(),
    )
}

/// Split the leaf `target` inside `node`, directing the new pane down
/// the child that actually holds the target (so the move-only pane is
/// never lost). The target becomes the first child (left or top) of
/// the new split, `new_pane` the second.
///
/// An error, with the tree left as it was, if the way to the target
/// ends anywhere but at its leaf: at another pane (the target is not
/// in the tree) or at a page (a page has no panes to split). The new
/// pane is dropped then, and its shell with it.
pub(crate) fn split_at(
    node: &mut PaneNode,
    target: PaneId,
    axis: SplitAxis,
    new_pane: Pane,
) -> Result<()> {
    match node {
        PaneNode::Leaf(pane) if pane.id == target => {
            let old = std::mem::replace(node, PaneNode::Leaf(Box::new(dummy_pane())));
            *node = PaneNode::Split {
                axis,
                ratio: 0.5,
                first: Box::new(old),
                second: Box::new(PaneNode::Leaf(Box::new(new_pane))),
            };
            Ok(())
        }
        // Every caller takes the target from the tree it then hands
        // over, so this is a bug if it is ever reached.
        PaneNode::Leaf(pane) => {
            let found = pane.id;
            log::error!(
                "pane {target} was to be split, but the way to it ends at pane {found}; nothing is split"
            );
            anyhow::bail!("asked to split pane {target}, which is not in the tab")
        }
        PaneNode::Split { first, second, .. } => {
            if first.contains(target) {
                split_at(first, target, axis, new_pane)
            } else {
                split_at(second, target, axis, new_pane)
            }
        }
        // `split_focused` refuses a page tab before a shell is made
        // for it, so this is a bug if it is ever reached.
        PaneNode::Page(page) => {
            anyhow::bail!("asked to split the {page:?} page, which has no panes")
        }
    }
}
