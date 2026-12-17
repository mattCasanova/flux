//! Where panes sit: the room a split gives each child, the divider
//! between them, and which pane lies nearest in a direction.

use flux_types::Rect;

use super::support::{mux_with_tabs, seed};
use crate::{MuxState, PaneNode, SPLIT_GUTTER, SplitAxis, split_gutter};

/// One tab split once along `axis`, the first pane given a quarter.
fn quarter_split(axis: SplitAxis) -> MuxState {
    let mut mux = mux_with_tabs(1);
    mux.split_focused(axis, seed(0, 40, 24)).unwrap();
    match &mut mux.tabs[0].root {
        PaneNode::Split { ratio, .. } => *ratio = 0.25,
        PaneNode::Leaf(_) | PaneNode::Surface(_) | PaneNode::Page(_) => {
            panic!("the tab was just split")
        }
    }
    mux
}

/// The room is off the origin and the share is not a half, so that
/// every term in the sums counts: each pane's corner and size, and
/// the divider that fills the gutter between them.
#[test]
fn a_split_shares_its_room_by_its_ratio_with_a_gutter_between() {
    let g = SPLIT_GUTTER;
    let room = Rect::new(10.0, 20.0, 200.0 + g, 100.0 + g);
    let cases = [
        (
            SplitAxis::Horizontal,
            Rect::new(10.0, 20.0, 50.0, 100.0 + g),
            Rect::new(60.0 + g, 20.0, 150.0, 100.0 + g),
            Rect::new(60.0, 20.0, g, 100.0 + g),
        ),
        (
            SplitAxis::Vertical,
            Rect::new(10.0, 20.0, 200.0 + g, 25.0),
            Rect::new(10.0, 45.0 + g, 200.0 + g, 75.0),
            Rect::new(10.0, 45.0, 200.0 + g, g),
        ),
    ];
    for (axis, first, second, divider) in cases {
        let mut mux = quarter_split(axis);
        let tab = &mut mux.tabs[0];
        tab.layout(room, 1.0);
        let panes: Vec<Rect> = tab.root.panes().iter().map(|p| p.viewport).collect();
        assert_eq!(
            (panes, tab.dividers(), tab.content()),
            (vec![first, second], vec![divider], room),
            "{axis:?}"
        );
    }
}

/// The gap between panes is 14 points: as many pixels as that is on
/// the screen the tab is laid out for, to the nearest whole one. (It
/// was 14 pixels on every screen, so half as wide on a Retina screen
/// as the padding beside it.) The panes and the divider take the
/// scaled gap, and a tab that leaves zoom keeps it.
#[test]
fn the_gutter_is_fourteen_points_at_the_screens_scale() {
    let gaps = [
        (1.0, 14.0),
        (1.25, 18.0),
        (1.5, 21.0),
        (2.0, 28.0),
        (3.0, 42.0),
    ];
    for (scale, g) in gaps {
        let gap = split_gutter(scale);
        assert!((gap - g).abs() < 1e-6, "at {scale}: {gap}, not {g}");
        let room = Rect::new(10.0, 20.0, 200.0 + g, 100.0);
        let mut mux = quarter_split(SplitAxis::Horizontal);
        let tab = &mut mux.tabs[0];
        tab.layout(room, scale);
        let placed = |tab: &crate::Tab| -> Vec<Rect> {
            let panes = tab.root.panes();
            panes.iter().map(|p| p.viewport).collect()
        };
        let panes = vec![
            Rect::new(10.0, 20.0, 50.0, 100.0),
            Rect::new(60.0 + g, 20.0, 150.0, 100.0),
        ];
        let divider = vec![Rect::new(60.0, 20.0, g, 100.0)];
        assert_eq!(
            (placed(tab), tab.dividers()),
            (panes.clone(), divider.clone()),
            "at {scale}"
        );
        assert!(tab.toggle_zoom() && tab.toggle_zoom(), "zoomed and back");
        assert_eq!(
            (placed(tab), tab.dividers()),
            (panes, divider),
            "after zoom at {scale}"
        );
    }
}

/// One tab whose panes sit at `rects` (x, y, width, height), in
/// order; the first has the focus.
fn panes_at(rects: &[[f32; 4]]) -> MuxState {
    let mut mux = mux_with_tabs(1);
    for _ in 1..rects.len() {
        mux.split_focused(SplitAxis::Horizontal, seed(0, 40, 24))
            .unwrap();
    }
    let tab = &mut mux.tabs[0];
    for (pane, [x, y, width, height]) in tab.root.panes_mut().into_iter().zip(rects) {
        pane.viewport = Rect::new(*x, *y, *width, *height);
    }
    tab.focus = tab.root.ids()[0];
    mux
}

/// Where a pane sits: x, y, width, height.
type Place = [f32; 4];
/// The panes (the first has the focus), the direction asked, and the
/// pane the focus ends on: the first again when there is nowhere to go.
type Case<'a> = (&'a [Place], (i32, i32), usize);

const HOME: Place = at(0.0, 0.0);
const RIGHT: (i32, i32) = (1, 0);
const LEFT: (i32, i32) = (-1, 0);
const UP: (i32, i32) = (0, -1);
const DOWN: (i32, i32) = (0, 1);

/// A pane 100 by 100 with its corner at (`x`, `y`).
const fn at(x: f32, y: f32) -> Place {
    [x, y, 100.0, 100.0]
}

/// Whether the focus moved, and the pane it is on after, for each case.
fn moves(cases: &[Case<'_>]) -> Vec<(bool, Option<usize>)> {
    let ends = |(rects, (dx, dy), _): &Case<'_>| {
        let mut mux = panes_at(rects);
        let tab = &mut mux.tabs[0];
        let moved = tab.focus_direction(*dx, *dy);
        (moved, tab.root.ids().iter().position(|id| *id == tab.focus))
    };
    cases.iter().map(ends).collect()
}

/// What each case says should happen, in the shape `moves` gives.
fn wanted(cases: &[Case<'_>]) -> Vec<(bool, Option<usize>)> {
    let want = |(_, _, ends_on): &Case<'_>| (*ends_on != 0, Some(*ends_on));
    cases.iter().map(want).collect()
}

/// The focus goes to the pane whose middle is nearest in the
/// direction asked, a step sideways counting double; a pane that is
/// not that way at all is never chosen.
#[test]
fn the_focus_moves_to_the_nearest_pane_in_the_direction_asked() {
    let cases: [Case<'_>; 10] = [
        // Straight ahead and further beats nearer but off to the side.
        (&[HOME, at(120.0, 100.0), at(200.0, 0.0)], RIGHT, 2),
        // Equally near: the first in the tab's order.
        (&[HOME, at(200.0, -50.0), at(300.0, 0.0)], RIGHT, 1),
        // A little to the side and near beats straight ahead and far.
        (&[HOME, at(200.0, 0.0), at(100.0, 30.0)], RIGHT, 2),
        // More to the side: twice the step sideways now costs more.
        (&[HOME, at(100.0, 60.0), at(200.0, 0.0)], RIGHT, 2),
        // Nothing lies that way.
        (&[HOME, at(200.0, 0.0)], LEFT, 0),
        (&[HOME, at(0.0, -200.0)], RIGHT, 0),
        (&[HOME, at(0.0, 200.0)], UP, 0),
        // That way, however far to the side.
        (&[HOME, at(100.0, -300.0)], RIGHT, 1),
        (&[at(200.0, 0.0), HOME], LEFT, 1),
        (&[at(0.0, 200.0), HOME], UP, 1),
    ];
    assert_eq!(moves(&cases), wanted(&cases));
}

/// It is the middles of the panes that are compared, not their
/// corners: a wide pane's middle lies right of a narrow one's that
/// starts further right, and so for tall and short.
#[test]
fn a_panes_place_is_its_middle_not_its_corner() {
    let cases: [Case<'_>; 4] = [
        (
            &[[0.0, 0.0, 400.0, 100.0], [100.0, 200.0, 20.0, 100.0]],
            LEFT,
            1,
        ),
        (&[HOME, [60.0, 200.0, 20.0, 100.0]], RIGHT, 1),
        (
            &[[0.0, 0.0, 100.0, 400.0], [200.0, 100.0, 100.0, 20.0]],
            UP,
            1,
        ),
        (&[HOME, [200.0, 60.0, 100.0, 20.0]], DOWN, 1),
    ];
    assert_eq!(moves(&cases), wanted(&cases));
}
