//! Dividers: which one a point is on, and which split a held one
//! still names. How one moves is in `moves`; how it moves in a room
//! too narrow for both sides' floors in `narrow`; that a split whose
//! sides stand at their leasts holds, in any room, in
//! `at_their_leasts`; and what holds after any move in `generated`.

use flux_types::{Point, Rect};
use log::Level;

use super::support::{mux_with_tabs, seed};
use crate::{Divider, DividerMove, MuxState, Page, PaneFloor, PaneNode, SplitAxis, Tab};

mod at_their_leasts;
mod generated;
mod moves;
mod narrow;

const H: SplitAxis = SplitAxis::Horizontal;
const V: SplitAxis = SplitAxis::Vertical;

/// The room every tab here is laid out over, at a scale of 1 (a gap
/// of 14 pixels): off the origin, and 600 by 400 once a gap is taken
/// from it, so every term of a sum counts.
pub(super) const ROOM: Rect = Rect::new(10.0, 20.0, 614.0, 414.0);

/// No floor: a move is held by the ratio's range alone.
const NO_FLOOR: PaneFloor = PaneFloor {
    width: 0.0,
    height: 0.0,
};

/// How a tab is grown: each pair splits the pane at that place in
/// layout order along that axis.
pub(super) type Splits = [(usize, SplitAxis)];

/// The place (`x`, `y`).
const fn p(x: f32, y: f32) -> Point {
    Point::new(x, y)
}

/// One tab grown by `splits`, then laid out over [`ROOM`].
pub(super) fn grown(splits: &Splits) -> MuxState {
    let mut mux = mux_with_tabs(1);
    for &(at, axis) in splits {
        let tab = &mut mux.tabs[0];
        tab.focus = tab.root.ids()[at];
        mux.split_focused(axis, seed(0, 40, 24)).unwrap();
    }
    mux.tabs[0].layout(ROOM, 1.0);
    mux
}

/// `H[A | V[B / C]]`.
const SIDE_AND_STACK: &Splits = &[(0, H), (1, V)];
/// `H[A | H[B | C]]`: two gaps on the same axis.
const THREE_ACROSS: &Splits = &[(0, H), (1, H)];
/// `H[V[A / B] | C]`.
const STACK_AND_SIDE: &Splits = &[(0, H), (0, V)];

/// The ratio of every split under `node`: each split before its
/// first side, its first side before its second.
pub(super) fn ratios(node: &PaneNode) -> Vec<f32> {
    match node {
        PaneNode::Leaf(_) | PaneNode::Surface(_) | PaneNode::Page(_) => Vec::new(),
        PaneNode::Split {
            ratio,
            first,
            second,
            ..
        } => {
            let mut out = vec![*ratio];
            out.extend(ratios(first));
            out.extend(ratios(second));
            out
        }
    }
}

/// The ratios of `tab` as bits: "unchanged" is the very number.
fn ratio_bits(tab: &Tab) -> Vec<u32> {
    ratios(&tab.root).iter().map(|r| r.to_bits()).collect()
}

/// Give the splits of `tab` the ratios `to`, in the order [`ratios`]
/// reads them, and lay it out again.
fn set_ratios(tab: &mut Tab, to: &[f32]) {
    fn walk(node: &mut PaneNode, to: &mut std::slice::Iter<'_, f32>) {
        if let PaneNode::Split {
            ratio,
            first,
            second,
            ..
        } = node
        {
            *ratio = *to.next().unwrap();
            walk(first, to);
            walk(second, to);
        }
    }
    walk(&mut tab.root, &mut to.iter());
    tab.lay_out();
}

/// [`ROOM`], but `extent` pixels long along `axis`.
const fn room_along(axis: SplitAxis, extent: f32) -> Rect {
    match axis {
        SplitAxis::Horizontal => Rect::new(ROOM.x, ROOM.y, extent, ROOM.height),
        SplitAxis::Vertical => Rect::new(ROOM.x, ROOM.y, ROOM.width, extent),
    }
}

/// Press divider `i` of `tab` three pixels into its gap, and move it
/// `by` pixels along `axis`, with the floor the moves are tested at.
fn drag(tab: &mut Tab, i: usize, axis: SplitAxis, by: f32) -> DividerMove {
    let press = moves::off_the_line(tab, i);
    let held = hold(tab, press);
    tab.move_divider(held, moves::shifted(press, axis, by), moves::FLOOR)
}

/// The divider a press at `at` takes in `tab`.
fn hold(tab: &Tab, at: Point) -> Divider {
    tab.divider_at(at)
        .unwrap_or_else(|| panic!("no divider at {at:?}"))
}

/// Which split a press at `at` takes in a tab grown by `splits`, by
/// the place of the one ratio a move of five pixels changes, with
/// the axis the divider says. None if the press takes none.
fn taken(splits: &Splits, at: Point) -> Option<(usize, SplitAxis)> {
    let mut mux = grown(splits);
    let tab = &mut mux.tabs[0];
    let held = tab.divider_at(at)?;
    let before = ratio_bits(tab);
    let moved = tab.move_divider(held, p(at.x + 5.0, at.y + 5.0), NO_FLOOR);
    assert_eq!(moved, DividerMove::Moved, "at {at:?}");
    let after = ratio_bits(tab);
    let changed: Vec<usize> = (0..before.len())
        .filter(|&i| before[i] != after[i])
        .collect();
    assert_eq!(changed.len(), 1, "one ratio moves, not {changed:?}");
    Some((changed[0], held.axis()))
}

/// In `H[A | V[B / C]]` the root's gap runs from x 310 to 324 over
/// the whole room, and the stacked gap from y 220 to 234 over the
/// right side. Each gap's first pixel is on it, and the first pixel
/// past it, either way and on both axes, is not; where the stacked
/// gap meets the root's, the root's has the point.
#[test]
fn a_point_on_a_gap_takes_that_gaps_split() {
    let cases = [
        (p(317.0, 100.0), Some((0, H))),
        (p(474.0, 227.0), Some((1, V))),
        (p(300.0, 100.0), None),
        (p(474.0, 100.0), None),
        (p(474.0, 300.0), None),
        // The root's gap, across.
        (p(309.0, 100.0), None),
        (p(310.0, 100.0), Some((0, H))),
        (p(323.0, 227.0), Some((0, H))),
        (p(324.0, 100.0), None),
        // The root's gap, down.
        (p(317.0, 19.0), None),
        (p(317.0, 20.0), Some((0, H))),
        (p(317.0, 433.0), Some((0, H))),
        (p(317.0, 434.0), None),
        // The stacked gap, down and across.
        (p(474.0, 219.0), None),
        (p(474.0, 220.0), Some((1, V))),
        (p(474.0, 233.0), Some((1, V))),
        (p(474.0, 234.0), None),
        (p(324.0, 227.0), Some((1, V))),
        (p(623.0, 227.0), Some((1, V))),
        (p(624.0, 227.0), None),
    ];
    for (at, want) in cases {
        assert_eq!(taken(SIDE_AND_STACK, at), want, "at {at:?}");
    }
    // Two gaps on one axis: the inner one, in the right side, runs
    // from x 467 to 481.
    assert_eq!(taken(THREE_ACROSS, p(317.0, 100.0)), Some((0, H)));
    assert_eq!(taken(THREE_ACROSS, p(474.0, 100.0)), Some((1, H)));
    assert_eq!(taken(THREE_ACROSS, p(466.0, 100.0)), None);
    assert_eq!(taken(THREE_ACROSS, p(481.0, 100.0)), None);
}

/// A child's rect never holds its parent's gap, so no two gaps share
/// a point and a press on one never has two splits to choose from.
#[test]
fn no_two_gaps_share_a_point() {
    let two_by_two: &Splits = &[(0, H), (1, V), (0, V)];
    for splits in [two_by_two, SIDE_AND_STACK, STACK_AND_SIDE] {
        let gaps = grown(splits).tabs[0].dividers();
        assert_eq!(gaps.len(), splits.len());
        for (i, a) in gaps.iter().enumerate() {
            for b in &gaps[i + 1..] {
                let apart = a.x + a.width <= b.x
                    || b.x + b.width <= a.x
                    || a.y + a.height <= b.y
                    || b.y + b.height <= a.y;
                assert!(apart, "{a:?} and {b:?} overlap in {splits:?}");
            }
        }
    }
}

/// Zoomed, a tab has no divider: none is taken, and one taken before
/// the zoom is gone and moves nothing. Out of zoom a press takes it
/// again, and the one held before names its split again.
#[test]
fn a_zoomed_tab_has_no_divider() {
    let mut mux = grown(&[(0, H)]);
    let tab = &mut mux.tabs[0];
    let held = hold(tab, p(313.0, 100.0));
    let before = ratio_bits(tab);
    assert!(tab.toggle_zoom());
    assert_eq!(tab.divider_at(p(313.0, 100.0)), None);
    let moved = tab.move_divider(held, p(343.0, 100.0), NO_FLOOR);
    assert_eq!((moved, ratio_bits(tab)), (DividerMove::Gone, before));
    assert!(tab.toggle_zoom());
    assert_eq!(tab.divider_at(p(313.0, 100.0)), Some(held));
    let moved = tab.move_divider(held, p(343.0, 100.0), NO_FLOOR);
    assert_eq!(moved, DividerMove::Moved);
}

/// What is done to a pane while a divider is held.
#[derive(Clone, Copy)]
enum Change {
    Close,
    Split,
}

/// In a fresh `H[V[X / Y] | Z]`: hold the divider at `at`, put the
/// focus on the pane at `pane` in layout order and `change` it, then
/// move the divider thirty pixels right. What the move did, and
/// whether the ratios are the ones from before the move.
fn held_through(at: Point, pane: usize, change: Change) -> (DividerMove, bool) {
    let mut mux = grown(STACK_AND_SIDE);
    let held = hold(&mux.tabs[0], at);
    let tab = &mut mux.tabs[0];
    tab.focus = tab.root.ids()[pane];
    match change {
        Change::Close => assert!(!mux.close_focused_pane()),
        Change::Split => {
            mux.split_focused(V, seed(0, 40, 24)).unwrap();
        }
    }
    let tab = &mut mux.tabs[0];
    let before = ratio_bits(tab);
    let moved = tab.move_divider(held, p(343.0, 100.0), NO_FLOOR);
    (moved, ratio_bits(tab) == before)
}

/// A held divider names its split by the two panes beside its gap.
/// It is gone, and the ratio kept, once they no longer bound a split:
/// a pane beside it closes, the pane before it is split, or its split
/// collapses. A split elsewhere leaves it standing.
#[test]
fn a_held_divider_whose_split_is_gone_moves_nothing() {
    let (stacked, root) = (p(160.0, 223.0), p(313.0, 100.0));
    let gone = (DividerMove::Gone, true);
    // Hold the stacked split; close Y.
    assert_eq!(held_through(stacked, 1, Change::Close), gone);
    // Hold the root, whose gap is between Y and Z; split Z.
    let moved = (DividerMove::Moved, false);
    assert_eq!(held_through(root, 2, Change::Split), moved);
    // Hold the root; close Y, the pane before its gap. The root is
    // still a split, between X and Z now.
    assert_eq!(held_through(root, 1, Change::Close), gone);
    // Hold the root; split Y. A new pane is before the gap.
    assert_eq!(held_through(root, 1, Change::Split), gone);
}

/// `H[A | B]` with `page` in place of side `which` (0 the first).
fn with_a_page(which: usize) -> MuxState {
    let mut mux = grown(&[(0, H)]);
    let PaneNode::Split { first, second, .. } = &mut mux.tabs[0].root else {
        panic!("the tab was just split");
    };
    let side = if which == 0 { first } else { second };
    **side = PaneNode::Page(Page::Settings);
    mux
}

/// A page is a whole tab, never one side of a split. Were one found
/// there, its gap offers no divider, and the error says so.
#[test]
fn a_split_with_a_page_for_a_side_offers_no_divider_and_says_so() {
    for which in [0, 1] {
        let mux = with_a_page(which);
        let (found, log) = flux_testlog::logged(|| mux.tabs[0].divider_at(p(317.0, 100.0)));
        assert_eq!(found, None, "page as side {which}");
        let errors = flux_testlog::at(&log, Level::Error);
        assert!(
            errors.len() == 1 && errors[0].contains("Settings page beside its gap"),
            "{log:?}"
        );
    }
}

/// A page deeper inside a side is not in the divider's name, but a
/// move asks how little room that side can have: the page is taken
/// to need none, and the error says so.
#[test]
fn a_page_inside_a_side_needs_no_room_and_says_so() {
    let mut mux = grown(SIDE_AND_STACK);
    let tab = &mut mux.tabs[0];
    let PaneNode::Split { second, .. } = &mut tab.root else {
        panic!("the tab was just split");
    };
    let PaneNode::Split { second: below, .. } = &mut **second else {
        panic!("the right side was just split");
    };
    **below = PaneNode::Page(Page::Settings);
    let held = hold(tab, p(313.0, 100.0));
    let floor = PaneFloor {
        width: 50.0,
        height: 30.0,
    };
    let (moved, log) = flux_testlog::logged(|| tab.move_divider(held, p(9_000.0, 100.0), floor));
    assert_eq!(moved, DividerMove::Moved);
    let errors = flux_testlog::at(&log, Level::Error);
    assert!(
        !errors.is_empty() && errors.iter().all(|e| e.contains("page is inside a split")),
        "{log:?}"
    );
    let width = tab.root.panes()[1].viewport.width;
    assert!(
        (width - 50.0).abs() < 0.01,
        "the pane beside the page keeps its floor: {width}"
    );
}
