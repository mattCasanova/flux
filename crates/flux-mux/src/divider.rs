use flux_math::{Point, Rect, Size};

use crate::constants::{GAP, RATIO_RANGE};
use crate::pane::PaneId;
use crate::tree::{Axis, Node, between, halves};

// A gap taken hold of, the old Flux's. It is named by the pane just
// before the gap and the pane just after it, so it is the same gap
// while panes elsewhere open and close, and no gap at all once those
// two no longer have a split between them. It keeps how far into the
// gap the press was, so the gap does not jump to the pointer.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Divider {
    before: PaneId,
    after: PaneId,
    axis: Axis,
    offset: f32,
}

impl Divider {
    #[must_use]
    pub const fn axis(&self) -> Axis {
        self.axis
    }
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum DividerMove {
    Moved,
    // Where it was: at a limit, or moved across its axis alone.
    Stayed,
    // The gap held is no longer there: the drag is over.
    Gone,
}

// A split's own gap before any inside its sides: a side's room never
// holds its parent's gap, so no point is in two.
pub(crate) fn divider_at(node: &Node, room: Rect, at: Point) -> Option<Divider> {
    let Node::Split {
        axis,
        ratio,
        first,
        second,
    } = node
    else {
        return None;
    };
    let (before, after) = halves(room, *axis, *ratio);
    if between(before, after, *axis).contains(at) {
        return Some(Divider {
            before: first.last_pane(),
            after: second.first_pane(),
            axis: *axis,
            offset: axis.along(at) - (axis.start(before) + axis.extent(before.size)),
        });
    }
    divider_at(first, before, at).or_else(|| divider_at(second, after, at))
}

#[derive(Clone, Copy, Debug)]
pub(crate) struct Pull {
    pub(crate) held: Divider,
    pub(crate) to: Point,
    // The least room a pane may be left.
    pub(crate) floor: Size,
}

// The split `pull.held` names gets the ratio that puts its gap under
// the pointer, and no other split changes.
pub(crate) fn pull_in(node: &mut Node, room: Rect, pull: &Pull) -> DividerMove {
    let Node::Split {
        axis,
        ratio,
        first,
        second,
    } = node
    else {
        return DividerMove::Gone;
    };
    if (first.last_pane(), second.first_pane()) == (pull.held.before, pull.held.after) {
        let span = axis.extent(room.size) - GAP;
        let want = axis.along(pull.to) - axis.start(room) - pull.held.offset;
        let leasts = shared_out(
            (
                least(first, *axis, pull.floor),
                least(second, *axis, pull.floor),
            ),
            span,
        );
        let new = ratio_for(want, span, *ratio, leasts);
        if same(new, *ratio) {
            return DividerMove::Stayed;
        }
        *ratio = new;
        return DividerMove::Moved;
    }
    let (before, after) = halves(room, *axis, *ratio);
    match pull_in(first, before, pull) {
        DividerMove::Gone => pull_in(second, after, pull),
        found @ (DividerMove::Moved | DividerMove::Stayed) => found,
    }
}

// Each side's least where `span` holds both. Where it cannot, a
// side's least is what the other's least leaves it, but no less than
// a quarter of `span` (or its own least, if that is smaller): so in a
// room too small the gap still moves, between the place that gives
// the first side its least and the place that gives the second its.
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

// The ratio that gives the first side `want` of `span`, held to each
// side's least and to `RATIO_RANGE`. A side already under its least
// is never made smaller.
fn ratio_for(want: f32, span: f32, now: f32, least: (f32, f32)) -> f32 {
    if span <= 0.0 {
        return now;
    }
    let at = now * span;
    let low = least.0.min(at);
    let high = (span - least.1).max(at);
    // `max` then `min`, not `clamp`: `clamp` panics on a bound that
    // is not a number.
    let first = want.max(low).min(high);
    (first / span).max(RATIO_RANGE.0).min(RATIO_RANGE.1)
}

// Two ratios no drawing could tell apart.
fn same(a: f32, b: f32) -> bool {
    (a - b).abs() < f32::EPSILON
}

// The least `node` can be along `axis` and leave each of its panes
// `floor`, with every ratio inside it kept as it is.
fn least(node: &Node, axis: Axis, floor: Size) -> f32 {
    match node {
        Node::Pane(_) => axis.extent(floor),
        Node::Split {
            axis: own,
            ratio,
            first,
            second,
        } => {
            let (a, b) = (least(first, axis, floor), least(second, axis, floor));
            if *own == axis {
                GAP + (a / *ratio).max(b / (1.0 - *ratio))
            } else {
                a.max(b)
            }
        }
    }
}

#[cfg(test)]
mod tests {
    use flux_math::{Point, Rect, Size};

    use super::{Divider, DividerMove, Pull, divider_at, pull_in};
    use crate::constants::RATIO_RANGE;
    use crate::pane::PaneId;
    use crate::tree::{Axis, Node};

    const ACROSS: Axis = Axis::Across;
    const DOWN: Axis = Axis::Down;
    // The old Flux's: off the origin, and 600 by 400 once a gap is
    // taken from it, so every term of a sum counts.
    const ROOM: Rect = Rect::new(10.0, 20.0, 614.0, 414.0);
    const NO_FLOOR: Size = Size::new(0.0, 0.0);
    // Not square, so the wrong one for an axis shows.
    const FLOOR: Size = Size::new(50.0, 30.0);
    const SLACK: f32 = 0.01;

    // How a tree is grown: each pair splits the pane at that place in
    // order, along that axis.
    type Splits = [(usize, Axis)];
    // A | (B over C).
    const SIDE_AND_STACK: &Splits = &[(0, ACROSS), (1, DOWN)];
    // A | (B | C): two gaps on one axis.
    const THREE_ACROSS: &Splits = &[(0, ACROSS), (1, ACROSS)];
    // (A over B) | C.
    const STACK_AND_SIDE: &Splits = &[(0, ACROSS), (0, DOWN)];

    fn grown(splits: &Splits) -> Node {
        let mut tree = Node::Pane(PaneId(0));
        for (new, &(at, axis)) in (1_u64..).zip(splits) {
            let target = tree.ids()[at];
            tree.split(target, axis, PaneId(new));
        }
        tree
    }

    // Each split before its first side, its first side before its
    // second.
    fn ratios(node: &Node) -> Vec<f32> {
        match node {
            Node::Pane(_) => Vec::new(),
            Node::Split {
                ratio,
                first,
                second,
                ..
            } => {
                let mut found = vec![*ratio];
                found.extend(ratios(first));
                found.extend(ratios(second));
                found
            }
        }
    }

    // "Unchanged" is the very number.
    fn ratio_bits(node: &Node) -> Vec<u32> {
        ratios(node).iter().map(|ratio| ratio.to_bits()).collect()
    }

    // In the order `ratios` reads them.
    fn set_ratios(node: &mut Node, to: &[f32]) {
        fn walk(node: &mut Node, to: &mut std::slice::Iter<'_, f32>) {
            if let Node::Split {
                ratio,
                first,
                second,
                ..
            } = node
            {
                *ratio = *to.next().expect("a ratio for each split");
                walk(first, to);
                walk(second, to);
            }
        }
        walk(node, &mut to.iter());
    }

    // How long each pane is along `axis` in `room`, in order.
    fn extents(tree: &Node, room: Rect, axis: Axis) -> Vec<f32> {
        tree.places(room)
            .iter()
            .map(|(_, place)| axis.extent(place.size))
            .collect()
    }

    const fn shifted(at: Point, axis: Axis, by: f32) -> Point {
        match axis {
            Axis::Across => Point::new(at.x + by, at.y),
            Axis::Down => Point::new(at.x, at.y + by),
        }
    }

    // `ROOM`, but with `span` along `axis` once its gap is taken.
    const fn narrowed(axis: Axis, span: f32) -> Rect {
        match axis {
            Axis::Across => Rect::new(10.0, 20.0, span + 14.0, 414.0),
            Axis::Down => Rect::new(10.0, 20.0, 614.0, span + 14.0),
        }
    }

    // Three points into gap `i` from its corner: inside the gap and
    // off the line down its middle, so a gap that jumped to the
    // pointer would show.
    fn off_the_line(tree: &Node, room: Rect, i: usize) -> Point {
        let gap = tree.gaps(room)[i].rect;
        Point::new(gap.origin.x + 3.0, gap.origin.y + 3.0)
    }

    fn hold(tree: &Node, room: Rect, at: Point) -> Divider {
        divider_at(tree, room, at).unwrap_or_else(|| panic!("no gap at {at:?}"))
    }

    fn to(tree: &mut Node, room: Rect, held: Divider, to: Point, floor: Size) -> DividerMove {
        pull_in(tree, room, &Pull { held, to, floor })
    }

    // Take gap `i` three points in, and move it `by` along `axis`.
    fn drag(tree: &mut Node, room: Rect, i: usize, axis: Axis, by: f32) -> DividerMove {
        let press = off_the_line(tree, room, i);
        let held = hold(tree, room, press);
        to(tree, room, held, shifted(press, axis, by), FLOOR)
    }

    #[track_caller]
    fn assert_near(got: &[f32], want: &[f32]) {
        let near =
            got.len() == want.len() && got.iter().zip(want).all(|(g, w)| (g - w).abs() < SLACK);
        assert!(near, "{got:?}, not {want:?}");
    }

    // Which split a press at `at` takes, by the place of the one
    // ratio a move of five points changes, with the axis it says.
    fn taken(splits: &Splits, at: Point) -> Option<(usize, Axis)> {
        let mut tree = grown(splits);
        let held = divider_at(&tree, ROOM, at)?;
        let before = ratio_bits(&tree);
        let moved = to(
            &mut tree,
            ROOM,
            held,
            Point::new(at.x + 5.0, at.y + 5.0),
            NO_FLOOR,
        );
        assert_eq!(moved, DividerMove::Moved, "at {at:?}");
        let after = ratio_bits(&tree);
        let changed: Vec<usize> = (0..before.len())
            .filter(|&i| before[i] != after[i])
            .collect();
        assert_eq!(changed.len(), 1, "one ratio moves, not {changed:?}");
        Some((changed[0], held.axis()))
    }

    // In A | (B over C) the outer gap runs from x 310 to 324 down the
    // whole room, and the stacked gap from y 220 to 234 across the
    // right side. A gap's first point is on it and the first point
    // past it is not.
    #[test]
    fn a_point_on_a_gap_takes_that_gaps_split() {
        let p = Point::new;
        let cases = [
            (p(317.0, 100.0), Some((0, ACROSS))),
            (p(474.0, 227.0), Some((1, DOWN))),
            (p(300.0, 100.0), None),
            (p(474.0, 100.0), None),
            (p(474.0, 300.0), None),
            (p(309.0, 100.0), None),
            (p(310.0, 100.0), Some((0, ACROSS))),
            (p(323.0, 227.0), Some((0, ACROSS))),
            (p(324.0, 100.0), None),
            (p(317.0, 19.0), None),
            (p(317.0, 20.0), Some((0, ACROSS))),
            (p(317.0, 433.0), Some((0, ACROSS))),
            (p(317.0, 434.0), None),
            (p(474.0, 219.0), None),
            (p(474.0, 220.0), Some((1, DOWN))),
            (p(474.0, 233.0), Some((1, DOWN))),
            (p(474.0, 234.0), None),
            (p(324.0, 227.0), Some((1, DOWN))),
            (p(623.0, 227.0), Some((1, DOWN))),
            (p(624.0, 227.0), None),
        ];
        for (at, want) in cases {
            assert_eq!(taken(SIDE_AND_STACK, at), want, "at {at:?}");
        }
        // The inner gap, in the right side, runs from x 467 to 481.
        assert_eq!(taken(THREE_ACROSS, p(317.0, 100.0)), Some((0, ACROSS)));
        assert_eq!(taken(THREE_ACROSS, p(474.0, 100.0)), Some((1, ACROSS)));
        assert_eq!(taken(THREE_ACROSS, p(466.0, 100.0)), None);
        assert_eq!(taken(THREE_ACROSS, p(481.0, 100.0)), None);
    }

    #[test]
    fn no_two_gaps_share_a_point() {
        let two_by_two: &Splits = &[(0, ACROSS), (1, DOWN), (0, DOWN)];
        for splits in [two_by_two, SIDE_AND_STACK, STACK_AND_SIDE] {
            let gaps = grown(splits).gaps(ROOM);
            assert_eq!(gaps.len(), splits.len());
            for (i, a) in gaps.iter().enumerate() {
                for b in &gaps[i + 1..] {
                    let (a, b) = (a.rect, b.rect);
                    let apart = a.right() <= b.origin.x
                        || b.right() <= a.origin.x
                        || a.bottom() <= b.origin.y
                        || b.bottom() <= a.origin.y;
                    assert!(apart, "{a:?} and {b:?} overlap in {splits:?}");
                }
            }
        }
    }

    // Thirty points along the axis: the first pane is thirty longer
    // and the second thirty shorter. A move across the axis alone
    // does nothing, and a later move goes from the press, not from
    // the last move.
    #[test]
    fn a_move_follows_the_pointer_point_for_point() {
        for (axis, other, span) in [(ACROSS, DOWN, 600.0), (DOWN, ACROSS, 400.0)] {
            let mut tree = grown(&[(0, axis)]);
            let half = span / 2.0;
            let press = off_the_line(&tree, ROOM, 0);
            let held = hold(&tree, ROOM, press);
            let moved = shifted(press, axis, 30.0);
            assert_eq!(to(&mut tree, ROOM, held, moved, FLOOR), DividerMove::Moved);
            assert_near(&extents(&tree, ROOM, axis), &[half + 30.0, half - 30.0]);
            let across = shifted(moved, other, 150.0);
            assert_eq!(
                to(&mut tree, ROOM, held, across, FLOOR),
                DividerMove::Stayed
            );
            let back = shifted(press, axis, -50.0);
            assert_eq!(to(&mut tree, ROOM, held, back, FLOOR), DividerMove::Moved);
            assert_near(&extents(&tree, ROOM, axis), &[half - 50.0, half + 50.0]);
        }
    }

    // The ratio is the very number it was, though the share was
    // multiplied out and divided back.
    #[test]
    fn a_move_to_where_it_began_changes_nothing() {
        for axis in [ACROSS, DOWN] {
            let mut tree = grown(&[(0, axis)]);
            set_ratios(&mut tree, &[0.3]);
            let before = ratio_bits(&tree);
            let press = off_the_line(&tree, ROOM, 0);
            let held = hold(&tree, ROOM, press);
            assert_eq!(to(&mut tree, ROOM, held, press, FLOOR), DividerMove::Stayed);
            assert_eq!(ratio_bits(&tree), before);
        }
    }

    // Dragged far past either end, the smaller side is held at its
    // floor, and a move further on does nothing. Back inside, it
    // follows the pointer again from the press.
    #[test]
    fn a_move_stops_at_each_sides_floor() {
        for (axis, span) in [(ACROSS, 600.0), (DOWN, 400.0)] {
            let mut tree = grown(&[(0, axis)]);
            let least = axis.extent(FLOOR);
            let press = off_the_line(&tree, ROOM, 0);
            let held = hold(&tree, ROOM, press);
            let far =
                |split: &mut Node, by: f32| to(split, ROOM, held, shifted(press, axis, by), FLOOR);
            assert_eq!(far(&mut tree, -9_000.0), DividerMove::Moved);
            assert_eq!(far(&mut tree, -9_500.0), DividerMove::Stayed);
            assert_near(&extents(&tree, ROOM, axis), &[least, span - least]);
            assert_eq!(far(&mut tree, 9_000.0), DividerMove::Moved);
            assert_eq!(far(&mut tree, 9_500.0), DividerMove::Stayed);
            assert_near(&extents(&tree, ROOM, axis), &[span - least, least]);
            assert_eq!(far(&mut tree, 40.0), DividerMove::Moved);
            assert_near(
                &extents(&tree, ROOM, axis),
                &[span / 2.0 + 40.0, span / 2.0 - 40.0],
            );
        }
    }

    // The outer gap of `splits`, whose inner split has the ratio
    // `inner`, dragged `by` across: each pane's width after, and
    // whether the inner ratio is the very number it was.
    fn outer_dragged(splits: &Splits, inner: f32, by: f32) -> (Vec<f32>, bool) {
        let mut tree = grown(splits);
        set_ratios(&mut tree, &[0.5, inner]);
        let before = ratio_bits(&tree)[1];
        assert_eq!(drag(&mut tree, ROOM, 0, ACROSS, by), DividerMove::Moved);
        (extents(&tree, ROOM, ACROSS), ratio_bits(&tree)[1] == before)
    }

    // A side split again keeps the ratio inside it, so it stops where
    // its smallest pane reaches the floor: along the same axis that
    // is the pane with the smaller share, scaled up by it, and
    // across, one pane's floor.
    #[test]
    fn a_split_inside_a_side_sets_that_sides_floor() {
        let pair_first: &Splits = &[(0, ACROSS), (0, ACROSS)];
        // The side is 14 + 50 / 0.25 = 214 wide: 50 and 150 inside it.
        let cases: [(&Splits, f32, f32, [f32; 3]); 6] = [
            (THREE_ACROSS, 0.25, 9_000.0, [386.0, 50.0, 150.0]),
            (THREE_ACROSS, 0.75, 9_000.0, [386.0, 150.0, 50.0]),
            (pair_first, 0.25, -9_000.0, [50.0, 150.0, 386.0]),
            (pair_first, 0.75, -9_000.0, [150.0, 50.0, 386.0]),
            (SIDE_AND_STACK, 0.25, 9_000.0, [550.0, 50.0, 50.0]),
            (STACK_AND_SIDE, 0.25, -9_000.0, [50.0, 50.0, 550.0]),
        ];
        for (splits, inner, by, want) in cases {
            let (widths, kept) = outer_dragged(splits, inner, by);
            assert_near(&widths, &want);
            assert!(kept, "{splits:?} at {inner}: the inner ratio moved");
        }
    }

    // Where the floor is under a twentieth of the room, the ratio's
    // range stops the gap.
    #[test]
    fn a_ratio_never_leaves_its_range() {
        let thin = Size::new(10.0, 10.0);
        let mut tree = grown(&[(0, ACROSS)]);
        let press = off_the_line(&tree, ROOM, 0);
        let held = hold(&tree, ROOM, press);
        for (by, end) in [(-9_000.0, RATIO_RANGE.0), (9_000.0, RATIO_RANGE.1)] {
            let moved = to(&mut tree, ROOM, held, shifted(press, ACROSS, by), thin);
            assert_eq!(moved, DividerMove::Moved);
            assert_eq!(ratio_bits(&tree), [end.to_bits()]);
        }
    }

    // Two panes, each under its floor: the gap moves both ways, as
    // far as leaves the other pane its floor. With 80 points for
    // floors of 50, the first pane ranges from 30 to 50.
    #[test]
    fn two_panes_under_their_floors_move_until_either_has_its_floor() {
        for axis in [ACROSS, DOWN] {
            let floor = axis.extent(FLOOR);
            let room = narrowed(axis, 2.0 * floor - 20.0);
            let mut tree = grown(&[(0, axis)]);
            let _back = drag(&mut tree, room, 0, axis, -9_000.0);
            assert_near(&extents(&tree, room, axis), &[floor - 20.0, floor]);
            let _forth = drag(&mut tree, room, 0, axis, 9_000.0);
            assert_near(&extents(&tree, room, axis), &[floor, floor - 20.0]);
        }
    }

    #[test]
    fn a_room_that_just_holds_both_floors_keeps_them() {
        for axis in [ACROSS, DOWN] {
            let room = narrowed(axis, 2.0 * axis.extent(FLOOR));
            let mut tree = grown(&[(0, axis)]);
            for by in [-9_000.0, 9_000.0] {
                assert_eq!(
                    drag(&mut tree, room, 0, axis, by),
                    DividerMove::Stayed,
                    "{by} along {axis:?}"
                );
            }
        }
    }

    // A side split again that the room cannot hold beside the other:
    // the first pane goes back to a quarter of the room, which is
    // more than the second side's least leaves it, and forward to
    // its floor. The panes inside keep their shares.
    #[test]
    fn in_a_room_too_small_a_side_stops_at_a_quarter_or_its_least() {
        for axis in [ACROSS, DOWN] {
            let floor = axis.extent(FLOOR);
            let span = 3.0 * floor;
            let quarter = span / 4.0;
            let room = narrowed(axis, span);
            let mut tree = grown(&[(0, axis), (1, axis)]);
            let _back = drag(&mut tree, room, 0, axis, -9_000.0);
            let inner = (span - quarter - 14.0) / 2.0;
            assert_near(&extents(&tree, room, axis), &[quarter, inner, inner]);
            let _forth = drag(&mut tree, room, 0, axis, 9_000.0);
            assert_near(
                &extents(&tree, room, axis),
                &[floor, floor - 7.0, floor - 7.0],
            );
            assert_eq!(ratio_bits(&tree)[1], 0.5_f32.to_bits());
        }
    }

    // In a fresh (X over Y) | Z: hold the gap at `at`, do `change`,
    // then move the gap thirty points right. What the move did, and
    // whether the ratios are the ones from before the move.
    fn held_through(at: Point, change: impl FnOnce(&mut Node)) -> (DividerMove, bool) {
        let mut tree = grown(STACK_AND_SIDE);
        let held = hold(&tree, ROOM, at);
        change(&mut tree);
        let before = ratio_bits(&tree);
        let moved = to(&mut tree, ROOM, held, Point::new(343.0, 100.0), NO_FLOOR);
        (moved, ratio_bits(&tree) == before)
    }

    // It is gone, and every ratio kept, once the two panes it is
    // named by no longer have a split between them. A split elsewhere
    // leaves it standing.
    #[test]
    fn a_held_gap_whose_split_is_gone_moves_nothing() {
        let (stacked, outer) = (Point::new(160.0, 223.0), Point::new(313.0, 100.0));
        let (x, y, z) = (PaneId(0), PaneId(2), PaneId(1));
        assert_eq!(grown(STACK_AND_SIDE).ids(), [x, y, z]);
        let gone = (DividerMove::Gone, true);
        assert_eq!(held_through(stacked, |tree| tree.remove(y)), gone);
        assert_eq!(
            held_through(outer, |tree| tree.split(z, DOWN, PaneId(9))),
            (DividerMove::Moved, false),
            "Z split: the gap is still between Y and what Z became"
        );
        assert_eq!(
            held_through(outer, |tree| tree.remove(y)),
            gone,
            "the outer split is between X and Z now"
        );
        assert_eq!(
            held_through(outer, |tree| tree.split(y, DOWN, PaneId(9))),
            gone,
            "a new pane is before the gap"
        );
    }

    #[test]
    fn one_pane_has_no_gap_to_take_or_to_move() {
        let mut tree = grown(&[(0, ACROSS)]);
        let held = hold(&tree, ROOM, Point::new(317.0, 100.0));
        tree.remove(PaneId(1));
        assert_eq!(divider_at(&tree, ROOM, Point::new(317.0, 100.0)), None);
        let moved = to(&mut tree, ROOM, held, Point::new(400.0, 100.0), NO_FLOOR);
        assert_eq!(moved, DividerMove::Gone);
    }
}
