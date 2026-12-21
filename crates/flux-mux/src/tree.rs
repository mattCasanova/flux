use flux_math::{Point, Rect, Size};

use crate::constants::{EVEN, GAP};
use crate::pane::PaneId;

// Which way a split cuts its room.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
pub enum Axis {
    // Side by side: the new pane on the right.
    Across,
    // One over the other: the new pane below.
    Down,
}

// A place or a length measured the way the axis cuts: across for
// panes side by side, down for one over the other.
impl Axis {
    pub(crate) const fn along(self, at: Point) -> f32 {
        match self {
            Self::Across => at.x,
            Self::Down => at.y,
        }
    }

    pub(crate) const fn start(self, room: Rect) -> f32 {
        self.along(room.origin)
    }

    pub(crate) const fn extent(self, size: Size) -> f32 {
        match self {
            Self::Across => size.width,
            Self::Down => size.height,
        }
    }
}

// The room left between the two sides of a split: where its line is
// drawn and, later, where it is taken hold of.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Gap {
    pub rect: Rect,
    pub axis: Axis,
}

// How a tab's room is shared, ported from the old Flux's: a pane, or
// two sides that each are one of these. It holds which pane is where
// and nothing of the panes themselves, so a pane moves by its id. The
// old tree held each pane whole, its shell with it, and had to make a
// false pane to stand where one was being moved.
#[derive(Clone, Debug, PartialEq)]
pub(crate) enum Node {
    Pane(PaneId),
    Split {
        axis: Axis,
        // The first side's share of the room, less the gap. Even
        // until the gap is dragged (`divider.rs`).
        ratio: f32,
        first: Box<Self>,
        second: Box<Self>,
    },
}

impl Node {
    // Left to right, top to bottom.
    pub(crate) fn ids(&self) -> Vec<PaneId> {
        let mut ids = Vec::new();
        self.collect(&mut ids);
        ids
    }

    fn collect(&self, ids: &mut Vec<PaneId>) {
        match self {
            Self::Pane(id) => ids.push(*id),
            Self::Split { first, second, .. } => {
                first.collect(ids);
                second.collect(ids);
            }
        }
    }

    pub(crate) fn holds(&self, id: PaneId) -> bool {
        match self {
            Self::Pane(own) => *own == id,
            Self::Split { first, second, .. } => first.holds(id) || second.holds(id),
        }
    }

    pub(crate) fn first_pane(&self) -> PaneId {
        match self {
            Self::Pane(id) => *id,
            Self::Split { first, .. } => first.first_pane(),
        }
    }

    pub(crate) fn last_pane(&self) -> PaneId {
        match self {
            Self::Pane(id) => *id,
            Self::Split { second, .. } => second.last_pane(),
        }
    }

    // `target` gives up half its room to `new`, which goes after it:
    // on its right, or below. A target that is not here splits
    // nothing.
    pub(crate) fn split(&mut self, target: PaneId, axis: Axis, new: PaneId) {
        match self {
            Self::Pane(own) if *own == target => {
                *self = Self::Split {
                    axis,
                    ratio: EVEN,
                    first: Box::new(Self::Pane(target)),
                    second: Box::new(Self::Pane(new)),
                };
            }
            Self::Pane(_) => {}
            Self::Split { first, second, .. } => {
                first.split(target, axis, new);
                second.split(target, axis, new);
            }
        }
    }

    // The pane goes, and the other side of its split takes the room
    // of both. A pane that is not here, or is the only one, is left.
    pub(crate) fn remove(&mut self, id: PaneId) {
        let Self::Split { first, second, .. } = self else {
            return;
        };
        let kept = if **first == Self::Pane(id) {
            second
        } else if **second == Self::Pane(id) {
            first
        } else {
            first.remove(id);
            second.remove(id);
            return;
        };
        // What stands there for a moment is the pane just taken out.
        *self = std::mem::replace(&mut **kept, Self::Pane(id));
    }

    // Where each pane is, in `room`.
    pub(crate) fn places(&self, room: Rect) -> Vec<(PaneId, Rect)> {
        let mut places = Vec::new();
        self.place(room, &mut places);
        places
    }

    fn place(&self, room: Rect, places: &mut Vec<(PaneId, Rect)>) {
        match self {
            Self::Pane(id) => places.push((*id, room)),
            Self::Split {
                axis,
                ratio,
                first,
                second,
            } => {
                let (before, after) = halves(room, *axis, *ratio);
                first.place(before, places);
                second.place(after, places);
            }
        }
    }

    // A split's own gap, then those inside its first side, then its
    // second's.
    pub(crate) fn gaps(&self, room: Rect) -> Vec<Gap> {
        let mut gaps = Vec::new();
        self.gap(room, &mut gaps);
        gaps
    }

    fn gap(&self, room: Rect, gaps: &mut Vec<Gap>) {
        if let Self::Split {
            axis,
            ratio,
            first,
            second,
        } = self
        {
            let (before, after) = halves(room, *axis, *ratio);
            gaps.push(Gap {
                rect: between(before, after, *axis),
                axis: *axis,
            });
            first.gap(before, gaps);
            second.gap(after, gaps);
        }
    }
}

// The old Flux's: when a pane goes, the focus goes to the one after
// it, else the one before. None when it is alone, or not among them.
pub(crate) fn neighbor(ids: &[PaneId], leaving: PaneId) -> Option<PaneId> {
    let at = ids.iter().position(|id| *id == leaving)?;
    ids.get(at + 1)
        .or_else(|| at.checked_sub(1).and_then(|before| ids.get(before)))
        .copied()
}

// The two sides of a split of `room`, the old Flux's: the first has
// `ratio` of what the gap leaves, and the second the rest. A room too
// small for the gap gives sides with no room at all.
pub(crate) fn halves(room: Rect, axis: Axis, ratio: f32) -> (Rect, Rect) {
    let Rect { origin, size } = room;
    match axis {
        Axis::Across => {
            let first = ((size.width - GAP) * ratio).max(0.0);
            let rest = (size.width - first - GAP).max(0.0);
            (
                Rect::new(origin.x, origin.y, first, size.height),
                Rect::new(origin.x + first + GAP, origin.y, rest, size.height),
            )
        }
        Axis::Down => {
            let first = ((size.height - GAP) * ratio).max(0.0);
            let rest = (size.height - first - GAP).max(0.0);
            (
                Rect::new(origin.x, origin.y, size.width, first),
                Rect::new(origin.x, origin.y + first + GAP, size.width, rest),
            )
        }
    }
}

pub(crate) fn between(before: Rect, after: Rect, axis: Axis) -> Rect {
    match axis {
        Axis::Across => Rect::new(
            before.right(),
            before.origin.y,
            after.origin.x - before.right(),
            before.size.height,
        ),
        Axis::Down => Rect::new(
            before.origin.x,
            before.bottom(),
            before.size.width,
            after.origin.y - before.bottom(),
        ),
    }
}

#[cfg(test)]
mod tests {
    use flux_math::Rect;

    use super::{Axis, Gap, Node, neighbor};
    use crate::pane::PaneId;

    const A: PaneId = PaneId(1);
    const B: PaneId = PaneId(2);
    const C: PaneId = PaneId(3);
    const D: PaneId = PaneId(4);
    const ROOM: Rect = Rect::new(230.0, 34.0, 1014.0, 614.0);

    fn split(axis: Axis, first: Node, second: Node) -> Node {
        Node::Split {
            axis,
            ratio: 0.5,
            first: Box::new(first),
            second: Box::new(second),
        }
    }

    // A on the left; on the right, B over C.
    fn three() -> Node {
        let mut tree = Node::Pane(A);
        tree.split(A, Axis::Across, B);
        tree.split(B, Axis::Down, C);
        tree
    }

    #[test]
    fn one_pane_has_the_whole_room_and_no_gap() {
        let tree = Node::Pane(A);
        assert_eq!(tree.places(ROOM), [(A, ROOM)]);
        assert_eq!(tree.gaps(ROOM), []);
        assert_eq!(tree.ids(), [A]);
    }

    #[test]
    fn a_split_across_puts_the_new_pane_on_the_right_with_the_gap_between() {
        let mut tree = Node::Pane(A);
        tree.split(A, Axis::Across, B);
        assert_eq!(
            tree.places(ROOM),
            [
                (A, Rect::new(230.0, 34.0, 500.0, 614.0)),
                (B, Rect::new(744.0, 34.0, 500.0, 614.0)),
            ]
        );
        assert_eq!(
            tree.gaps(ROOM),
            [Gap {
                rect: Rect::new(730.0, 34.0, 14.0, 614.0),
                axis: Axis::Across,
            }]
        );
    }

    #[test]
    fn a_split_down_puts_the_new_pane_below_with_the_gap_between() {
        let mut tree = Node::Pane(A);
        tree.split(A, Axis::Down, B);
        assert_eq!(
            tree.places(ROOM),
            [
                (A, Rect::new(230.0, 34.0, 1014.0, 300.0)),
                (B, Rect::new(230.0, 348.0, 1014.0, 300.0)),
            ]
        );
        assert_eq!(
            tree.gaps(ROOM),
            [Gap {
                rect: Rect::new(230.0, 334.0, 1014.0, 14.0),
                axis: Axis::Down,
            }]
        );
    }

    #[test]
    fn a_pane_inside_a_split_splits_only_its_own_room() {
        let tree = three();
        assert_eq!(tree.ids(), [A, B, C]);
        assert_eq!(
            tree.places(ROOM),
            [
                (A, Rect::new(230.0, 34.0, 500.0, 614.0)),
                (B, Rect::new(744.0, 34.0, 500.0, 300.0)),
                (C, Rect::new(744.0, 348.0, 500.0, 300.0)),
            ]
        );
        assert_eq!(
            tree.gaps(ROOM),
            [
                Gap {
                    rect: Rect::new(730.0, 34.0, 14.0, 614.0),
                    axis: Axis::Across,
                },
                Gap {
                    rect: Rect::new(744.0, 334.0, 500.0, 14.0),
                    axis: Axis::Down,
                },
            ]
        );
    }

    #[test]
    fn a_room_of_an_odd_width_still_gives_each_side_the_same() {
        let mut tree = Node::Pane(A);
        tree.split(A, Axis::Across, B);
        assert_eq!(
            tree.places(Rect::new(0.0, 0.0, 1001.0, 600.0)),
            [
                (A, Rect::new(0.0, 0.0, 493.5, 600.0)),
                (B, Rect::new(507.5, 0.0, 493.5, 600.0)),
            ]
        );
    }

    #[test]
    fn a_room_too_small_for_the_gap_gives_both_sides_no_room() {
        let mut tree = Node::Pane(A);
        tree.split(A, Axis::Across, B);
        assert_eq!(
            tree.places(Rect::new(0.0, 0.0, 10.0, 600.0)),
            [
                (A, Rect::new(0.0, 0.0, 0.0, 600.0)),
                (B, Rect::new(14.0, 0.0, 0.0, 600.0)),
            ]
        );
    }

    #[test]
    fn splitting_a_pane_that_is_not_there_splits_nothing() {
        let mut tree = three();
        tree.split(D, Axis::Across, PaneId(9));
        assert_eq!(tree, three());
    }

    #[test]
    fn a_pane_removed_gives_its_room_to_the_other_side_of_its_split() {
        let mut tree = three();
        tree.remove(B);
        assert_eq!(
            tree,
            split(Axis::Across, Node::Pane(A), Node::Pane(C)),
            "C takes the whole right side"
        );
        tree.remove(A);
        assert_eq!(tree, Node::Pane(C));
    }

    #[test]
    fn removing_one_side_of_the_outer_split_keeps_the_inner_split_whole() {
        let mut tree = three();
        tree.remove(A);
        assert_eq!(tree, split(Axis::Down, Node::Pane(B), Node::Pane(C)));
        assert_eq!(tree.places(ROOM).len(), 2);
    }

    #[test]
    fn the_only_pane_and_a_pane_that_is_not_there_are_not_removed() {
        let mut alone = Node::Pane(A);
        alone.remove(A);
        assert_eq!(alone, Node::Pane(A));
        let mut tree = three();
        tree.remove(D);
        assert_eq!(tree, three());
    }

    #[test]
    fn a_tree_says_which_panes_it_holds_and_which_is_first() {
        let tree = three();
        assert!(tree.holds(A) && tree.holds(C));
        assert!(!tree.holds(D));
        assert_eq!(tree.first_pane(), A);
        assert_eq!(
            split(Axis::Down, Node::Pane(C), Node::Pane(A)).first_pane(),
            C
        );
    }

    #[test]
    fn the_neighbor_is_the_pane_after_or_else_the_one_before() {
        let ids = [A, B, C];
        assert_eq!(neighbor(&ids, A), Some(B));
        assert_eq!(neighbor(&ids, B), Some(C));
        assert_eq!(
            neighbor(&ids, C),
            Some(B),
            "the last has only one before it"
        );
        assert_eq!(neighbor(&[A], A), None, "alone");
        assert_eq!(neighbor(&ids, D), None, "not among them");
    }
}
