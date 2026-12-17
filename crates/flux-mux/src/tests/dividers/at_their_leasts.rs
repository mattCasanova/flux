//! Three panes in a row, in rooms that hold all their floors: both
//! dividers dragged to their stops leave each side of the outer split
//! at its least, where the sum of the leasts is the room give or take
//! rounding. A drag of the outer divider the other way then holds,
//! whichever side of the line rounding falls; with the room a pixel
//! narrower, no pane goes more than that pixel under its floor.

use flux_types::Rect;

use super::moves::{extents, floor};
use super::{H, V, drag, grown, room_along};
use crate::SplitAxis;

/// The rounding allowed, in pixels.
const SLACK: f32 = 0.01;

/// The room lengths along `axis` the run goes over: 614 to 762
/// pixels in 400 steps where the floor is 50, the same in floors
/// where it is not. (At 30, 614 pixels would put a pane's floor under
/// the least ratio, which would hold the dividers first.)
fn rooms(axis: SplitAxis) -> impl Iterator<Item = f32> {
    let scale = floor(axis) / 50.0;
    (0..400_u16).map(move |i| (614.0 + 0.37 * f32::from(i)) * scale)
}

/// The two shapes along `axis`, pair second (`A | [B | C]`) and pair
/// first (`[A | B] | C`), each with the way both dividers are dragged
/// to the pair's end of the room: back for the first, forward for the
/// second. B, the pane between the dividers, ends at its floor.
fn shapes(axis: SplitAxis) -> [(Vec<(usize, SplitAxis)>, f32); 2] {
    [
        (vec![(0, axis), (1, axis)], -9_000.0),
        (vec![(0, axis), (0, axis)], 9_000.0),
    ]
}

/// For each axis, shape and room length: a tab grown to that shape
/// over that room, with both dividers dragged to their stops. If
/// `room` names a new room for the axis and length, the tab is laid
/// out over it. Then the outer divider is dragged the other way, and
/// `check` gets the axis, the panes' extents before and after that
/// drag, and what to name in a failure.
fn from_every_stop(
    room: fn(SplitAxis, f32) -> Option<Rect>,
    check: impl Fn(SplitAxis, &[f32], &[f32], &str),
) {
    for axis in [H, V] {
        for (splits, toward) in shapes(axis) {
            for length in rooms(axis) {
                let mut mux = grown(&splits);
                let tab = &mut mux.tabs[0];
                tab.layout(room_along(axis, length), 1.0);
                drag(tab, 0, axis, toward);
                drag(tab, 1, axis, toward);
                if let Some(again) = room(axis, length) {
                    tab.layout(again, 1.0);
                }
                let before = extents(tab, axis);
                drag(tab, 0, axis, -toward);
                check(
                    axis,
                    &before,
                    &extents(tab, axis),
                    &format!("{splits:?} in {length}"),
                );
            }
        }
    }
}

/// The outer divider dragged the other way, from both stops, changes
/// no pane by more than rounding: each side stands at its least.
#[test]
fn both_sides_at_their_leasts_hold_in_every_room() {
    from_every_stop(
        |_, _| None,
        |_, before, after, what| {
            let held = before
                .iter()
                .zip(after)
                .all(|(b, a)| (b - a).abs() <= SLACK);
            assert!(held, "{what}: {before:?} to {after:?}");
        },
    );
}

/// From both stops, the room is made a pixel narrower, and every pane
/// gives up its share of that pixel. The outer divider dragged the
/// other way then gives the outer pane its floor back, from the pair.
/// B, at its floor before, ends no more than one pixel under it: its
/// share of the pixel the pair gave, which is under one.
#[test]
fn a_pixel_less_room_takes_no_more_than_a_pixel() {
    from_every_stop(
        |axis, length| Some(room_along(axis, length - 1.0)),
        |axis, _, after, what| {
            let least = floor(axis) - 1.0 - SLACK;
            assert!(after[1] >= least, "{what}: B is {}", after[1]);
        },
    );
}
