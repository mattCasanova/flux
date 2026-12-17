//! Which divider a point is on, and moving one.
//!
//! A divider is the gap between the two sides of a split. It is named
//! by the two leaves it lies between: the last leaf of the split's
//! first side and the first leaf of its second, in layout order. A
//! leaf is a pane or a surface, and both kinds take their ids from one
//! counter, so no two leaves of a tab share one. In layout order the
//! leaves of a tab are a row, and each split is the one boundary
//! between those two, so the pair names one split and no other. A
//! split elsewhere in the tree leaves the name standing.
//!
//! A held divider is gone once the pair no longer bounds a split: the
//! leaf on either side of it closes, the leaf before it is split, the
//! tab zooms, or another tab or group comes forward. In the first two
//! a divider still lies under the pointer; the drag ends all the same,
//! and a new press takes it. That is chosen: a leaf closed or split by
//! key while the mouse holds a divider is rare, and ending is never
//! wrong, where a name that followed the change could come to name
//! another split.
//!
//! A move leaves each side of the split its least: a leaf's floor, or
//! for a side split again, what its leaves' floors add up to with its
//! ratios kept. A surface has the floor a pane has: it has no cells of
//! its own to ask for more. A side already under its least is not
//! made smaller. That holds while the room along the axis can hold
//! both sides' leasts.
//!
//! Where it cannot (three panes side by side in a narrow window), the
//! divider ranges between the place that gives the first side its
//! least and the place that gives the second side its least, and no
//! side goes under a quarter of the room, or under its own least if
//! that is smaller. Where the room just holds both, that range is the
//! one place the first rule allows: the two rules meet there, so
//! neither rounding nor a pixel of window changes what a drag may do.
//! The cost is less play than a flat quarter would give: two panes
//! with 80 pixels for floors of 50 move between 30 and 50. And a side
//! at its least may be made smaller there, but only as far as gives
//! the other side its least, never further. The ratio's range holds
//! after either rule.

use flux_terminal::PaneId;
use flux_types::{Point, Rect};

use crate::layout::RATIO_RANGE;
use crate::tab::{Page, Tab};
use crate::tree::{PaneNode, SplitAxis, gap_between, split_rect};

/// A divider taken hold of: the split it belongs to, and where on it
/// the pointer was at the press.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct Divider {
    /// The last leaf of the split's first side.
    before: PaneId,
    /// The first leaf of its second side.
    after: PaneId,
    /// Which way the split divides, at the press.
    axis: SplitAxis,
    /// How far past the first side's far edge the pointer was at the
    /// press, along the axis: from 0 up to the gap's width.
    offset: f32,
}

impl Divider {
    /// Which way its split divides: the app draws the pointer by it.
    #[must_use]
    pub const fn axis(&self) -> SplitAxis {
        self.axis
    }
}

/// The least room a move leaves one leaf, pane or surface, in pixels.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct PaneFloor {
    /// Across, for a split side by side.
    pub width: f32,
    /// Down, for a split stacked.
    pub height: f32,
}

impl PaneFloor {
    const fn along(self, axis: SplitAxis) -> f32 {
        match axis {
            SplitAxis::Horizontal => self.width,
            SplitAxis::Vertical => self.height,
        }
    }
}

/// What a move of a held divider did.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum DividerMove {
    /// The ratio changed and the tab is laid out again.
    Moved,
    /// It is where it was: the pointer did not move along its axis,
    /// or it is at a limit.
    Stayed,
    /// There is no such divider now: the two leaves no longer bound a
    /// split, or the tab is zoomed.
    Gone,
}

impl Tab {
    /// The divider at `at`, in the coordinates of the last layout.
    /// None off every gap, and while zoomed.
    #[must_use]
    pub fn divider_at(&self, at: Point) -> Option<Divider> {
        if self.is_zoomed() {
            return None;
        }
        divider_in(&self.root, self.content, self.gutter, at)
    }

    /// Move `held` to follow a pointer now at `to`, leaving each leaf
    /// at least `floor` where the room allows. Only the held split's
    /// ratio changes; the splits inside either side keep theirs.
    pub fn move_divider(&mut self, held: Divider, to: Point, floor: PaneFloor) -> DividerMove {
        if self.is_zoomed() {
            return DividerMove::Gone;
        }
        let pull = Pull {
            held,
            to,
            floor,
            gutter: self.gutter,
        };
        let moved = pull_in(&mut self.root, self.content, &pull);
        if moved == DividerMove::Moved {
            self.lay_out();
        }
        moved
    }
}

/// The divider whose gap holds `at`, in `node` laid out over `room`.
fn divider_in(node: &PaneNode, room: Rect, gutter: f32, at: Point) -> Option<Divider> {
    match node {
        PaneNode::Leaf(_) | PaneNode::Surface(_) | PaneNode::Page(_) => None,
        PaneNode::Split {
            axis,
            ratio,
            first,
            second,
        } => {
            let (a, b) = split_rect(room, *axis, *ratio, gutter);
            if holds(gap_between(a, b, *axis), at) {
                let offset = along(at, *axis) - (start(a, *axis) + extent(a, *axis));
                return named(first, second, *axis, offset);
            }
            divider_in(first, a, gutter, at).or_else(|| divider_in(second, b, gutter, at))
        }
    }
}

/// The divider between `first` and `second`. None, and an error
/// logged, if either side has a page where its leaf should be.
fn named(first: &PaneNode, second: &PaneNode, axis: SplitAxis, offset: f32) -> Option<Divider> {
    match (last_leaf(first), first_leaf(second)) {
        (Ok(before), Ok(after)) => Some(Divider {
            before,
            after,
            axis,
            offset,
        }),
        (Err(page), _) | (_, Err(page)) => {
            log::error!(
                "a {axis:?} split has the {page:?} page beside its gap, where a pane should be; the gap offers no divider"
            );
            None
        }
    }
}

/// The last leaf of `node` in layout order, or the page in its place.
fn last_leaf(node: &PaneNode) -> Result<PaneId, Page> {
    match node {
        PaneNode::Leaf(pane) => Ok(pane.id),
        PaneNode::Surface(surface) => Ok(surface.id),
        PaneNode::Page(page) => Err(*page),
        PaneNode::Split { second, .. } => last_leaf(second),
    }
}

/// The first leaf of `node` in layout order, or the page in its place.
fn first_leaf(node: &PaneNode) -> Result<PaneId, Page> {
    match node {
        PaneNode::Leaf(pane) => Ok(pane.id),
        PaneNode::Surface(surface) => Ok(surface.id),
        PaneNode::Page(page) => Err(*page),
        PaneNode::Split { first, .. } => first_leaf(first),
    }
}

/// A move asked of the held split: which, to where, and the least
/// each leaf keeps, in a tree whose gaps are `gutter` wide.
struct Pull {
    held: Divider,
    to: Point,
    floor: PaneFloor,
    gutter: f32,
}

/// Find the split `pull` holds in `node`, laid out over `room`, and
/// move it.
fn pull_in(node: &mut PaneNode, room: Rect, pull: &Pull) -> DividerMove {
    let PaneNode::Split {
        axis,
        ratio,
        first,
        second,
    } = node
    else {
        return DividerMove::Gone;
    };
    let pair = (last_leaf(first), first_leaf(second));
    if pair == (Ok(pull.held.before), Ok(pull.held.after)) {
        let axis = *axis;
        let span = extent(room, axis) - pull.gutter;
        let want = along(pull.to, axis) - start(room, axis) - pull.held.offset;
        let least = shared_out(
            (
                least(first, axis, pull.floor, pull.gutter),
                least(second, axis, pull.floor, pull.gutter),
            ),
            span,
        );
        let new = ratio_for(want, span, *ratio, least);
        if same(new, *ratio) {
            return DividerMove::Stayed;
        }
        *ratio = new;
        return DividerMove::Moved;
    }
    let (a, b) = split_rect(room, *axis, *ratio, pull.gutter);
    let found = pull_in(first, a, pull);
    if found == DividerMove::Gone {
        pull_in(second, b, pull)
    } else {
        found
    }
}

/// Each side's least (`least`) where `span` holds both. Where it
/// cannot, each side's least is what the other side's least leaves
/// it, but no less than a quarter of `span` (or its own least, if
/// that is smaller).
fn shared_out(least: (f32, f32), span: f32) -> (f32, f32) {
    if least.0 + least.1 <= span {
        return least;
    }
    let quarter = span / 4.0;
    (
        (span - least.1).max(least.0.min(quarter)),
        (span - least.0).max(least.1.min(quarter)),
    )
}

/// The ratio that gives the first side `want` pixels of `span`, held
/// to each side's least (`least`) and to [`RATIO_RANGE`]. A side
/// already under its least is never made smaller.
fn ratio_for(want: f32, span: f32, now: f32, least: (f32, f32)) -> f32 {
    if span <= 0.0 {
        return now;
    }
    let at = now * span;
    let low = least.0.min(at);
    let high = (span - least.1).max(at);
    // `max` then `min`, not `clamp`: `clamp` panics on a bound that
    // is not a number.
    let extent = want.max(low).min(high);
    (extent / span)
        .max(*RATIO_RANGE.start())
        .min(*RATIO_RANGE.end())
}

/// Two ratios no drawing could tell apart.
fn same(a: f32, b: f32) -> bool {
    (a - b).abs() < f32::EPSILON
}

/// The least extent of `node` along `axis` that leaves each of its
/// leaves `floor`, with every ratio inside it kept as it is.
fn least(node: &PaneNode, axis: SplitAxis, floor: PaneFloor, gutter: f32) -> f32 {
    match node {
        PaneNode::Leaf(_) | PaneNode::Surface(_) => floor.along(axis),
        PaneNode::Page(page) => {
            log::error!(
                "the {page:?} page is inside a split, where only panes should be; it is taken to need no room"
            );
            0.0
        }
        PaneNode::Split {
            axis: own,
            ratio,
            first,
            second,
        } => {
            let (a, b) = (
                least(first, axis, floor, gutter),
                least(second, axis, floor, gutter),
            );
            if *own == axis {
                gutter + (a / *ratio).max(b / (1.0 - *ratio))
            } else {
                a.max(b)
            }
        }
    }
}

/// Whether `r` holds `p`: its first pixel is in it, and the first
/// pixel past it is not.
fn holds(r: Rect, p: Point) -> bool {
    p.x >= r.x && p.x < r.x + r.width && p.y >= r.y && p.y < r.y + r.height
}

/// Where `p` is along `axis`.
const fn along(p: Point, axis: SplitAxis) -> f32 {
    match axis {
        SplitAxis::Horizontal => p.x,
        SplitAxis::Vertical => p.y,
    }
}

/// Where `r` starts along `axis`.
const fn start(r: Rect, axis: SplitAxis) -> f32 {
    match axis {
        SplitAxis::Horizontal => r.x,
        SplitAxis::Vertical => r.y,
    }
}

/// How long `r` is along `axis`.
const fn extent(r: Rect, axis: SplitAxis) -> f32 {
    match axis {
        SplitAxis::Horizontal => r.width,
        SplitAxis::Vertical => r.height,
    }
}
