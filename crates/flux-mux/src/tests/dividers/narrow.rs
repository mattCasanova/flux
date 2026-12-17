//! A room too narrow for both sides' leasts: the divider ranges
//! between the place that gives the first side its least and the
//! place that gives the second side its least, and no side goes under
//! a quarter of the room (or its own least, if that is smaller).

use super::moves::{assert_near, extents, floor};
use super::{H, Splits, V, drag, grown, ratios, room_along};
use crate::{DividerMove, MuxState, SplitAxis};

/// A tab grown by `splits`, laid out so that `span` pixels along
/// `axis` lie past the root's gap.
fn narrowed(splits: &Splits, axis: SplitAxis, span: f32) -> MuxState {
    let mut mux = grown(splits);
    mux.tabs[0].layout(room_along(axis, span + 14.0), 1.0);
    mux
}

/// The root's divider of `splits`, narrowed to `span`, dragged far
/// back and then far forward along `axis`: each pane's extent along
/// `axis` after each. Every ratio inside a side is kept.
fn to_each_end(splits: &Splits, axis: SplitAxis, span: f32) -> [Vec<f32>; 2] {
    let mut mux = narrowed(splits, axis, span);
    let tab = &mut mux.tabs[0];
    let inner = ratios(&tab.root)[1..].to_vec();
    [-9_000.0, 9_000.0].map(|by| {
        drag(tab, 0, axis, by);
        assert_eq!(ratios(&tab.root)[1..], inner);
        extents(tab, axis)
    })
}

/// Two panes, each under its floor (three panes in a narrow window
/// come to this): the divider moves both ways, as far as leaves the
/// other pane its floor. With 80 pixels for floors of 50, the first
/// pane ranges from 30 to 50.
#[test]
fn two_panes_under_their_floors_move_until_either_has_its_floor() {
    for axis in [H, V] {
        let f = floor(axis);
        let [back, forth] = to_each_end(&[(0, axis)], axis, 2.0 * f - 20.0);
        assert_near(&back, &[f - 20.0, f]);
        assert_near(&forth, &[f, f - 20.0]);
    }
}

/// A room that just holds both floors keeps them: each side at its
/// floor, the divider moves neither way.
#[test]
fn a_room_that_just_holds_both_floors_keeps_them() {
    for axis in [H, V] {
        let mut mux = narrowed(&[(0, axis)], axis, 2.0 * floor(axis));
        let tab = &mut mux.tabs[0];
        for by in [-9_000.0, 9_000.0] {
            assert_eq!(
                drag(tab, 0, axis, by),
                DividerMove::Stayed,
                "{by} along {axis:?}"
            );
        }
    }
}

/// A side split again, that the room cannot hold beside the other
/// side; the panes inside keep their shares. On the root's axis (the
/// second side needs 14 + 2f, the room holds 3f), the first pane goes
/// back to a quarter of the room, which is more than the second side's
/// least leaves it, and forward to its floor. Across it (the second
/// side needs f, the room holds 2f - 20), as two panes do.
#[test]
fn a_side_split_again_stops_at_a_quarter_or_a_least() {
    for axis in [H, V] {
        let f = floor(axis);
        let span = 3.0 * f;
        let quarter = span / 4.0;
        let [back, forth] = to_each_end(&[(0, axis), (1, axis)], axis, span);
        let inner = (span - quarter - 14.0) / 2.0;
        assert_near(&back, &[quarter, inner, inner]);
        assert_near(&forth, &[f, f - 7.0, f - 7.0]);
        let other = if axis == H { V } else { H };
        let [back, forth] = to_each_end(&[(0, axis), (1, other)], axis, 2.0 * f - 20.0);
        assert_near(&back, &[f - 20.0, f, f]);
        assert_near(&forth, &[f, f - 20.0, f - 20.0]);
    }
}

/// A side whose own least is under a quarter of the room keeps that
/// least: a quarter is the most a side is held to, not what it gets.
/// The second side, three panes along the axis at halves, needs
/// 4f + 42; the first, f; a quarter of the room is 1.2f. Back, the
/// first pane stops at f. Forward from there it does not move: the
/// second side, under its least, gives only what leaves the first side
/// its least, and the first has it.
#[test]
fn a_least_under_a_quarter_stands() {
    for axis in [H, V] {
        let f = floor(axis);
        let splits = [(0, axis), (1, axis), (2, axis)];
        let [back, forth] = to_each_end(&splits, axis, 4.8 * f);
        assert_near(&back[..1], &[f]);
        assert_near(&forth[..1], &[f]);
    }
}
