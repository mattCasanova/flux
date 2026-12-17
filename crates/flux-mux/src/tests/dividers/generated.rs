//! Generated trees of up to four panes and two surfaces, ratios, rooms
//! wide and narrow, and drags of each divider to anywhere. After every move every ratio
//! is in its range, and no side was made smaller while the other side
//! stands over its own least: a side made smaller and left under its
//! own least leaves the other side at or under its own.

use flux_types::{Point, Rect, num};

use super::super::support::Dice;
use super::moves::{FLOOR, floor};
use super::{H, V, grown, ratios, set_ratios};
use crate::layout::RATIO_RANGE;
use crate::{DividerMove, MuxState, PaneNode, SplitAxis, Tab};

/// The rounding allowed, in pixels.
const SLACK: f32 = 0.01;

/// The gap between two panes at the scale the tests lay out at.
const GAP: f32 = 14.0;

/// A number from `low` to `high`, in hundredths.
fn between(dice: &mut Dice, low: usize, high: usize) -> f32 {
    num::f32_from_usize(low * 100 + dice.below((high - low) * 100)) / 100.0
}

/// One tab of two to four panes, split at random places along random
/// axes, and up to two surfaces, each opened beside a leaf picked at
/// random; with ratios anywhere in their range, laid out over a room
/// from 20 to 900 pixels wide and from 20 to 700 tall.
fn generated(dice: &mut Dice) -> MuxState {
    let splits: Vec<(usize, SplitAxis)> = (0..=dice.below(3))
        .map(|made| (dice.below(made + 1), if dice.below(2) == 0 { H } else { V }))
        .collect();
    let mut mux = grown(&splits);
    for _ in 0..dice.below(3) {
        let leaves = mux.tabs[0].root.leaf_ids();
        let beside = leaves[dice.below(leaves.len())];
        mux.open_surface_beside(beside, 0.5).unwrap();
    }
    let tab = &mut mux.tabs[0];
    let room = Rect::new(10.0, 20.0, between(dice, 20, 900), between(dice, 20, 700));
    tab.layout(room, 1.0);
    let to: Vec<f32> = (1..tab.root.leaves().len())
        .map(|_| between(dice, 5, 95) / 100.0)
        .collect();
    set_ratios(tab, &to);
    mux
}

/// The `n`th split under `node`, in the order of its gap in
/// [`Tab::dividers`]: its axis and its two sides.
fn nth_split<'a>(
    node: &'a PaneNode,
    n: &mut usize,
) -> Option<(SplitAxis, &'a PaneNode, &'a PaneNode)> {
    let PaneNode::Split {
        axis,
        first,
        second,
        ..
    } = node
    else {
        return None;
    };
    if *n == 0 {
        return Some((*axis, first, second));
    }
    *n -= 1;
    nth_split(first, n).or_else(|| nth_split(second, n))
}

/// How long `side` is along `axis`: from where its first leaf starts
/// to where its last ends.
fn length(side: &PaneNode, axis: SplitAxis) -> f32 {
    let leaves = side.leaves();
    let (first, last) = (leaves[0].viewport(), leaves[leaves.len() - 1].viewport());
    match axis {
        SplitAxis::Horizontal => last.x + last.width - first.x,
        SplitAxis::Vertical => last.y + last.height - first.y,
    }
}

/// What `node` needs along `axis` so that each of its leaves, pane or
/// surface, has its floor with every ratio inside it kept, worked out here apart from
/// the model's own.
fn needs(node: &PaneNode, axis: SplitAxis) -> f32 {
    match node {
        PaneNode::Leaf(_) | PaneNode::Surface(_) => floor(axis),
        PaneNode::Page(page) => panic!("a page in a generated tree: {page:?}"),
        PaneNode::Split {
            axis: own,
            ratio,
            first,
            second,
        } => {
            let (a, b) = (needs(first, axis), needs(second, axis));
            if *own == axis {
                GAP + f32::max(a / ratio, b / (1.0 - ratio))
            } else {
                a.max(b)
            }
        }
    }
}

/// Split `n` of `tab`: its axis, how long each side is along it, and
/// what each side needs.
fn sides(tab: &Tab, n: usize) -> (SplitAxis, [f32; 2], [f32; 2]) {
    let (axis, first, second) = nth_split(&tab.root, &mut { n }).expect("a split for each gap");
    let lengths = [length(first, axis), length(second, axis)];
    (axis, lengths, [needs(first, axis), needs(second, axis)])
}

/// The middle of gap `n` of `tab`.
fn middle(tab: &Tab, n: usize) -> Point {
    let gap = tab.dividers()[n];
    Point::new(gap.x + gap.width / 2.0, gap.y + gap.height / 2.0)
}

/// Anywhere in `room`, or up to 100 pixels past its edges.
fn anywhere(dice: &mut Dice, room: Rect) -> Point {
    let (wide, tall) = (
        num::usize_from_f32(room.width),
        num::usize_from_f32(room.height),
    );
    Point::new(
        room.x - 100.0 + between(dice, 0, wide + 200),
        room.y - 100.0 + between(dice, 0, tall + 200),
    )
}

/// After a move from `was`, sides now `now`, needing `need`: a side
/// made smaller and left under its need leaves the other at or under
/// its own.
fn took_only_what_it_may(was: [f32; 2], now: [f32; 2], need: [f32; 2]) -> bool {
    (0..2).all(|i| {
        let taken = now[i] < was[i] - SLACK && now[i] < need[i] - SLACK;
        !taken || now[1 - i] <= need[1 - i] + SLACK
    })
}

/// Three thousand tabs, four drags each. The run is held to floors of
/// moves made and of moves that leave a side under its need, so it
/// cannot pass by moving nothing or by staying in wide rooms.
#[test]
fn no_move_takes_from_a_side_while_the_other_stands_over_its_least() {
    let mut dice = Dice(0x9e37_79b9_7f4a_7c15);
    let (mut moved, mut under) = (0_u32, 0_u32);
    for case in 0..3_000 {
        let mut mux = generated(&mut dice);
        let tab = &mut mux.tabs[0];
        let gaps = tab.dividers().len();
        for drag in 0..4 {
            let n = dice.below(gaps);
            let (axis, was, need) = sides(tab, n);
            let Some(held) = tab.divider_at(middle(tab, n)) else {
                continue;
            };
            let to = anywhere(&mut dice, tab.content);
            moved += u32::from(tab.move_divider(held, to, FLOOR) == DividerMove::Moved);
            let (_, now, _) = sides(tab, n);
            let what = format!("case {case}, drag {drag}: gap {n} along {axis:?} to {to:?}");
            assert!(
                ratios(&tab.root).iter().all(|r| RATIO_RANGE.contains(r)),
                "{what}: {:?}",
                ratios(&tab.root)
            );
            assert!(
                took_only_what_it_may(was, now, need),
                "{what}: {was:?} to {now:?}, needing {need:?}"
            );
            under += u32::from(now[0] < need[0] - SLACK || now[1] < need[1] - SLACK);
        }
    }
    assert!(
        moved > 6_000 && under > 1_000,
        "{moved} moved, {under} under"
    );
}
