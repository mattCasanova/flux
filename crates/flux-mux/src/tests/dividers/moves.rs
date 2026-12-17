//! Moving a held divider: pixel for pixel with the pointer, held to
//! each pane's floor and to the ratio's range, and kept in the saved
//! layout.

use flux_types::{Point, Rect};

use super::{
    H, NO_FLOOR, SIDE_AND_STACK, STACK_AND_SIDE, Splits, THREE_ACROSS, V, grown, hold, p,
    ratio_bits, ratios, set_ratios,
};
use crate::layout::{LAYOUT_VERSION, RATIO_RANGE};
use crate::tests::support::{mux_with_tabs, seed};
use crate::{DividerMove, Layout, PaneFloor, SplitAxis, Tab};

/// A floor that is not square, so the wrong one for an axis shows.
pub(super) const FLOOR: PaneFloor = PaneFloor {
    width: 50.0,
    height: 30.0,
};

/// How far a side may be from a size worked out from its share.
const SLACK: f32 = 0.01;

/// The floor along `axis`.
pub(super) const fn floor(axis: SplitAxis) -> f32 {
    match axis {
        SplitAxis::Horizontal => FLOOR.width,
        SplitAxis::Vertical => FLOOR.height,
    }
}

/// [`super::ROOM`] along `axis`, less the gap.
const fn span(axis: SplitAxis) -> f32 {
    match axis {
        SplitAxis::Horizontal => 600.0,
        SplitAxis::Vertical => 400.0,
    }
}

/// `at` moved `by` pixels along `axis`.
pub(super) const fn shifted(at: Point, axis: SplitAxis, by: f32) -> Point {
    match axis {
        SplitAxis::Horizontal => p(at.x + by, at.y),
        SplitAxis::Vertical => p(at.x, at.y + by),
    }
}

/// How long each pane of `tab` is along `axis`, in layout order.
pub(super) fn extents(tab: &Tab, axis: SplitAxis) -> Vec<f32> {
    let panes = tab.root.panes();
    let long = |r: Rect| match axis {
        SplitAxis::Horizontal => r.width,
        SplitAxis::Vertical => r.height,
    };
    panes.iter().map(|pane| long(pane.viewport)).collect()
}

/// Three pixels into gap `i` of `tab` from its corner: inside the gap
/// and off the line drawn down its middle, so a divider that jumped
/// to the pointer would show.
pub(super) fn off_the_line(tab: &Tab, i: usize) -> Point {
    let gap = tab.dividers()[i];
    p(gap.x + 3.0, gap.y + 3.0)
}

#[track_caller]
pub(super) fn assert_near(got: &[f32], want: &[f32]) {
    let near = got.len() == want.len() && got.iter().zip(want).all(|(g, w)| (g - w).abs() < SLACK);
    assert!(near, "{got:?}, not {want:?}");
}

/// Thirty pixels along the axis, from three pixels into the gap: the
/// first pane is thirty larger, the second thirty smaller, and the
/// gap between them. A move across the axis alone does nothing, and
/// a later move goes from the press, not from the last move.
#[test]
fn a_move_follows_the_pointer_pixel_for_pixel() {
    for axis in [H, V] {
        let mut mux = grown(&[(0, axis)]);
        let tab = &mut mux.tabs[0];
        let half = span(axis) / 2.0;
        let press = off_the_line(tab, 0);
        let held = hold(tab, press);
        let to = shifted(press, axis, 30.0);
        assert_eq!(tab.move_divider(held, to, FLOOR), DividerMove::Moved);
        assert_near(&extents(tab, axis), &[half + 30.0, half - 30.0]);
        let gap = tab.dividers()[0];
        let first = tab.root.panes()[0].viewport;
        assert_near(
            &[gap.x, gap.y],
            &match axis {
                SplitAxis::Horizontal => [first.x + first.width, first.y],
                SplitAxis::Vertical => [first.x, first.y + first.height],
            },
        );
        let across = shifted(to, if axis == H { V } else { H }, 150.0);
        assert_eq!(tab.move_divider(held, across, FLOOR), DividerMove::Stayed);
        let back = shifted(press, axis, -50.0);
        assert_eq!(tab.move_divider(held, back, FLOOR), DividerMove::Moved);
        assert_near(&extents(tab, axis), &[half - 50.0, half + 50.0]);
    }
}

/// Taken hold of and let go where it was taken, the divider does not
/// move: the ratio is the very number it was, though the share was
/// multiplied out and divided back.
#[test]
fn a_move_to_where_it_began_changes_nothing() {
    for axis in [H, V] {
        let mut mux = grown(&[(0, axis)]);
        let tab = &mut mux.tabs[0];
        set_ratios(tab, &[0.3]);
        let before = ratio_bits(tab);
        let press = off_the_line(tab, 0);
        let held = hold(tab, press);
        assert_eq!(tab.move_divider(held, press, FLOOR), DividerMove::Stayed);
        assert_eq!(ratio_bits(tab), before);
    }
}

/// A ratio that would change by half an `f32::EPSILON` has not moved:
/// no drawing could tell the two apart. One that changes by a whole
/// one has. Over 1,024 pixels at a half, one epsilon is 1/8,192 of a
/// pixel, and every sum here comes out exact.
#[test]
fn one_epsilon_of_ratio_moves_it_and_less_does_not() {
    let mut mux = grown(&[(0, H)]);
    let tab = &mut mux.tabs[0];
    tab.layout(Rect::new(16.0, 16.0, 1038.0, 1038.0), 1.0);
    let held = hold(tab, p(531.0, 100.0));
    let half = p(531.0 + 1.0 / 16_384.0, 100.0);
    assert_eq!(tab.move_divider(held, half, NO_FLOOR), DividerMove::Stayed);
    assert_eq!(ratio_bits(tab), [0.5_f32.to_bits()]);
    let one = p(531.0 + 1.0 / 8192.0, 100.0);
    assert_eq!(tab.move_divider(held, one, NO_FLOOR), DividerMove::Moved);
    assert_eq!(ratio_bits(tab), [(0.5 + f32::EPSILON).to_bits()]);
}

/// Dragged far past either end, the smaller side is held at its
/// floor, and a move further on does nothing. Back inside, it follows
/// the pointer again from the press.
#[test]
fn a_move_stops_at_each_sides_floor() {
    for axis in [H, V] {
        let mut mux = grown(&[(0, axis)]);
        let tab = &mut mux.tabs[0];
        let (least, span) = (floor(axis), span(axis));
        let press = off_the_line(tab, 0);
        let held = hold(tab, press);
        let mut to = |by: f32| tab.move_divider(held, shifted(press, axis, by), FLOOR);
        assert_eq!(to(-9_000.0), DividerMove::Moved);
        assert_eq!(to(-9_500.0), DividerMove::Stayed);
        assert_near(&extents(tab, axis), &[least, span - least]);
        let mut to = |by: f32| tab.move_divider(held, shifted(press, axis, by), FLOOR);
        assert_eq!(to(9_000.0), DividerMove::Moved);
        assert_eq!(to(9_500.0), DividerMove::Stayed);
        assert_near(&extents(tab, axis), &[span - least, least]);
        let mut to = |by: f32| tab.move_divider(held, shifted(press, axis, by), FLOOR);
        assert_eq!(to(40.0), DividerMove::Moved);
        assert_near(&extents(tab, axis), &[span / 2.0 + 40.0, span / 2.0 - 40.0]);
    }
}

/// Drag the root of `splits` (whose inner split has the ratio
/// `inner`) `by` pixels across: the width of each pane after, and
/// whether the inner ratio is the very number it was.
fn root_dragged(splits: &Splits, inner: f32, by: f32) -> (Vec<f32>, bool) {
    let mut mux = grown(splits);
    let tab = &mut mux.tabs[0];
    set_ratios(tab, &[0.5, inner]);
    let before = ratios(&tab.root)[1].to_bits();
    let press = off_the_line(tab, 0);
    let held = hold(tab, press);
    assert_eq!(
        tab.move_divider(held, shifted(press, H, by), FLOOR),
        DividerMove::Moved
    );
    (extents(tab, H), ratios(&tab.root)[1].to_bits() == before)
}

/// A side split again keeps the ratio inside it, so it stops where
/// its smallest pane reaches the floor: along the same axis that is
/// the pane with the smaller share, scaled up by it, and across, one
/// pane's floor. On either side of the root, dragged either way.
#[test]
fn a_nested_split_sets_its_sides_floor() {
    let pair_first: &Splits = &[(0, H), (0, H)];
    // The side is 14 + 50 / 0.25 = 214 wide: 50 and 150 inside it.
    let cases: [(&Splits, f32, f32, [f32; 3]); 6] = [
        (THREE_ACROSS, 0.25, 9_000.0, [386.0, 50.0, 150.0]),
        (THREE_ACROSS, 0.75, 9_000.0, [386.0, 150.0, 50.0]),
        (pair_first, 0.25, -9_000.0, [50.0, 150.0, 386.0]),
        (pair_first, 0.75, -9_000.0, [150.0, 50.0, 386.0]),
        // Across: one pane's floor, and no wider.
        (SIDE_AND_STACK, 0.25, 9_000.0, [550.0, 50.0, 50.0]),
        (STACK_AND_SIDE, 0.25, -9_000.0, [50.0, 50.0, 550.0]),
    ];
    for (splits, inner, by, want) in cases {
        let (widths, kept) = root_dragged(splits, inner, by);
        assert_near(&widths, &want);
        assert!(kept, "{splits:?} at {inner}: the inner ratio moved");
    }
}

/// Where the floor is under 5% of the room, the ratio's range stops
/// the divider: a ratio outside it could not be saved.
#[test]
fn a_ratio_never_leaves_its_range() {
    let thin = PaneFloor {
        width: 10.0,
        height: 10.0,
    };
    let mut mux = grown(&[(0, H)]);
    let press = off_the_line(&mux.tabs[0], 0);
    let held = hold(&mux.tabs[0], press);
    for (by, end) in [
        (-9_000.0, RATIO_RANGE.start()),
        (9_000.0, RATIO_RANGE.end()),
    ] {
        let to = shifted(press, H, by);
        assert_eq!(mux.tabs[0].move_divider(held, to, thin), DividerMove::Moved);
        assert_eq!(ratio_bits(&mux.tabs[0]), [end.to_bits()]);
        assert!(!mux.layout().unwrap().to_toml().unwrap().is_empty());
    }
}

/// A split inside a side, on its parent's axis, follows the pointer
/// pixel for pixel too: its room is worked out on the way down, from
/// the parent's ratio and gap. Inside either side of the root, at an
/// outer ratio that is not a half; the outer ratio does not move.
#[test]
fn a_split_nested_on_its_parents_axis_follows_the_pointer() {
    let pair_first: &Splits = &[(0, H), (0, H)];
    // At 0.4, the sides are 240 and 360; the side split again holds
    // two panes of (240 - 14) / 2 or (360 - 14) / 2.
    let cases: [(&Splits, [f32; 3]); 2] = [
        (THREE_ACROSS, [240.0, 203.0, 143.0]),
        (pair_first, [143.0, 83.0, 360.0]),
    ];
    for (splits, want) in cases {
        let mut mux = grown(splits);
        let tab = &mut mux.tabs[0];
        set_ratios(tab, &[0.4, 0.5]);
        let outer = ratio_bits(tab)[0];
        let press = off_the_line(tab, 1);
        let held = hold(tab, press);
        let to = shifted(press, H, 30.0);
        assert_eq!(tab.move_divider(held, to, FLOOR), DividerMove::Moved);
        assert_near(&extents(tab, H), &want);
        assert_eq!(
            ratio_bits(tab)[0],
            outer,
            "{splits:?}: the outer split moved"
        );
    }
}

/// Dragging one divider writes its own split's ratio and no other.
#[test]
fn only_the_held_splits_ratio_moves() {
    for (held, axis, other) in [(0, H, 1), (1, V, 0)] {
        let mut mux = grown(SIDE_AND_STACK);
        let tab = &mut mux.tabs[0];
        set_ratios(tab, &[0.4, 0.3]);
        let before = ratio_bits(tab);
        let press = off_the_line(tab, held);
        let divider = hold(tab, press);
        let to = shifted(press, axis, 20.0);
        assert_eq!(tab.move_divider(divider, to, FLOOR), DividerMove::Moved);
        let after = ratio_bits(tab);
        assert_eq!(after[other], before[other], "split {other} moved");
        assert_ne!(after[held], before[held], "split {held} did not move");
    }
}

/// A pane already under its floor (the window was made small) is
/// never made smaller, may be made larger, and then stops where the
/// other side reaches its own floor. With no room past the gap at
/// all, the divider does not move.
#[test]
fn a_pane_under_its_floor_is_not_made_smaller() {
    let mut mux = grown(&[(0, H)]);
    let tab = &mut mux.tabs[0];
    set_ratios(tab, &[0.05]);
    let press = off_the_line(tab, 0);
    let held = hold(tab, press);
    let mut to = |by: f32| tab.move_divider(held, shifted(press, H, by), FLOOR);
    assert_eq!(to(-10.0), DividerMove::Stayed);
    assert_eq!(to(10.0), DividerMove::Moved);
    assert_near(&extents(tab, H), &[40.0, 560.0]);
    let mut to = |by: f32| tab.move_divider(held, shifted(press, H, by), FLOOR);
    assert_eq!(to(9_000.0), DividerMove::Moved);
    assert_near(&extents(tab, H), &[550.0, 50.0]);

    // No room past the gap.
    let mut mux = grown(&[(0, H)]);
    let tab = &mut mux.tabs[0];
    tab.layout(Rect::new(10.0, 20.0, 14.0, 414.0), 1.0);
    let before = ratio_bits(tab);
    let press = off_the_line(tab, 0);
    let held = hold(tab, press);
    for by in [-10.0, 10.0, 200.0] {
        let moved = tab.move_divider(held, shifted(press, H, by), FLOOR);
        assert_eq!(moved, DividerMove::Stayed, "moved {by}");
    }
    assert_eq!(ratio_bits(tab), before);
}

/// The room changes under a held divider (the window or the font
/// changes size, the sidebar opens). Nothing moves until the pointer
/// does; then the divider is under the pointer, at the place on the
/// gap it was taken by, not at the width it had at the press.
#[test]
fn a_held_divider_goes_under_the_pointer_after_the_room_changes() {
    let mut mux = grown(&[(0, H)]);
    let tab = &mut mux.tabs[0];
    let press = off_the_line(tab, 0);
    let held = hold(tab, press);
    tab.layout(Rect::new(110.0, 20.0, 814.0, 414.0), 1.0);
    assert_near(&[tab.dividers()[0].x], &[510.0]);
    assert_eq!(tab.move_divider(held, press, FLOOR), DividerMove::Moved);
    assert_near(&[tab.dividers()[0].x], &[press.x - 3.0]);
    assert_near(&extents(tab, H), &[200.0, 600.0]);
}

/// Two moved ratios go through the saved text and come back, in a
/// format that has not changed.
#[test]
fn a_moved_ratio_is_saved_and_comes_back() {
    let mut mux = grown(SIDE_AND_STACK);
    for (gap, axis, by) in [(0, H, 40.0), (1, V, -30.0)] {
        let tab = &mut mux.tabs[0];
        let press = off_the_line(tab, gap);
        let held = hold(tab, press);
        let to = shifted(press, axis, by);
        assert_eq!(tab.move_divider(held, to, FLOOR), DividerMove::Moved);
    }
    let moved = ratio_bits(&mux.tabs[0]);
    let half = 0.5_f32.to_bits();
    assert!(moved.iter().all(|r| *r != half), "{moved:?}");
    let layout = mux.layout().unwrap();
    assert_eq!(layout.version, LAYOUT_VERSION);
    let back = Layout::from_toml(&layout.to_toml().unwrap()).unwrap();
    let mut again = mux_with_tabs(0);
    again.restore(&back, |_| seed(0, 80, 24)).unwrap();
    assert_eq!(ratio_bits(&again.tabs[0]), moved);
}
