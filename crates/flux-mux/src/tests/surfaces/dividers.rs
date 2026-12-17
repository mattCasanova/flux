//! Dividers beside surfaces: the gap at a surface's edge is a divider
//! as a pane's is, a move there changes its split alone and leaves a
//! surface the floor a pane has, and closing the surface ends a hold
//! on its gap but not on another.

use flux_terminal::PaneId;
use flux_types::{Point, Rect};

use super::super::dividers::ratios;
use super::{H, ROOM, rect_of, shells};
use crate::{Divider, DividerMove, MuxState, PaneFloor, Tab};

/// The floor the moves here are made with.
const FLOOR: PaneFloor = PaneFloor {
    width: 50.0,
    height: 30.0,
};

/// The place (`x`, `y`), on the gaps' rows.
const fn p(x: f32, y: f32) -> Point {
    Point::new(x, y)
}

/// The divider at `at`, which must be on a gap.
fn hold(tab: &Tab, at: Point) -> Divider {
    tab.divider_at(at)
        .unwrap_or_else(|| panic!("no divider at {at:?}"))
}

/// Whether leaf `id` of `tab` is `want` pixels wide, to a hundredth.
fn wide(tab: &Tab, id: PaneId, want: f32) -> bool {
    (rect_of(tab, id).width - want).abs() < 0.01
}

/// Move `held` in `tab` to `x` on the gaps' row: whether it moved.
fn moved(tab: &mut Tab, held: Divider, x: f32) -> bool {
    tab.move_divider(held, p(x, 100.0), FLOOR) == DividerMove::Moved
}

/// `H[H[A | B] | S]` over [`ROOM`]: A and B 218 wide, the column S
/// 150 from x 474, the root's gap from x 460 to 474. The ids of A, B
/// and S.
fn with_column() -> (MuxState, [PaneId; 3]) {
    let (mut mux, ids) = shells(&[(0, H)]);
    let column = mux.open_surface_at_edge(0.25).unwrap();
    let want = Rect::new(474.0, 20.0, 150.0, 414.0);
    assert_eq!(rect_of(&mux.tabs[0], column), want);
    (mux, [ids[0], ids[1], column])
}

/// The gap before a column is a divider. Moved, it changes the root's
/// ratio and not the one inside the left side, to the pixel: pressed
/// 7 pixels into the gap and let go at x 397, the left side is 380
/// wide. Dragged past either edge, the column keeps its floor of 50,
/// and each pane on the left keeps its own.
#[test]
fn the_gap_before_a_surface_moves_its_split_alone_and_keeps_floors() {
    let (mut mux, [a, b, column]) = with_column();
    let tab = &mut mux.tabs[0];
    let held = hold(tab, p(467.0, 100.0));
    assert_eq!(held.axis(), H);
    let inner = ratios(&tab.root)[1].to_bits();
    assert!(moved(tab, held, 397.0));
    let now = ratios(&tab.root);
    assert_eq!((now[0], now[1].to_bits()), (380.0 / 600.0, inner));
    assert!((rect_of(tab, column).x - 404.0).abs() < 0.01 && wide(tab, column, 220.0));
    assert!(moved(tab, held, 9_000.0) && wide(tab, column, 50.0));
    assert!(moved(tab, held, -9_000.0) && wide(tab, a, 50.0) && wide(tab, b, 50.0));
}

/// The gap after a surface is a divider too: a viewer beside A in
/// `H[A | B]` ends the root's first side, and the root's gap, from
/// x 310 to 324, moves the root's ratio alone.
#[test]
fn the_gap_after_a_surface_is_a_divider() {
    let (mut mux, ids) = shells(&[(0, H)]);
    mux.open_surface_beside(ids[0], 0.3).unwrap();
    let tab = &mut mux.tabs[0];
    let inner = ratios(&tab.root)[1].to_bits();
    let held = hold(tab, p(317.0, 100.0));
    assert!(moved(tab, held, 347.0));
    let now = ratios(&tab.root);
    assert_eq!((now[0], now[1].to_bits()), (330.0 / 600.0, inner));
    assert_eq!(tab.content, ROOM);
}

/// Move `held` in `tab` to x 397: it is gone, and no ratio changed.
fn gone(tab: &mut Tab, held: Divider) {
    let before = ratios(&tab.root);
    let moved = tab.move_divider(held, p(397.0, 100.0), FLOOR);
    assert_eq!((moved, ratios(&tab.root)), (DividerMove::Gone, before));
}

/// Open a surface in `H[A | B]`: a column at the edge, or a viewer
/// beside `a`.
type Open = fn(&mut MuxState, PaneId) -> PaneId;

/// Held on a surface's gap, the surface closes: the hold is gone and
/// moves nothing, and stays gone when a new surface opens in the same
/// place (the hold names the closed one by its id). For the column,
/// first in the root's second side (its gap from x 460), and for a
/// viewer beside A, last in the root's first side (the root's gap from
/// x 310). Held on the gap between A and B, the column closes and the
/// root it split goes, but A and B still bound that gap: it moves.
#[test]
fn closing_a_surface_ends_a_hold_on_its_own_gap_only() {
    let opens: [(Open, f32); 2] = [
        (|mux, _| mux.open_surface_at_edge(0.25).unwrap(), 467.0),
        (|mux, a| mux.open_surface_beside(a, 0.3).unwrap(), 317.0),
    ];
    for (open, x) in opens {
        let (mut mux, ids) = shells(&[(0, H)]);
        let surface = open(&mut mux, ids[0]);
        let held = hold(&mux.tabs[0], p(x, 100.0));
        assert!(mux.close_surface(surface));
        gone(&mut mux.tabs[0], held);
        open(&mut mux, ids[0]);
        gone(&mut mux.tabs[0], held);
    }

    let (mut mux, [_, _, column]) = with_column();
    let held = hold(&mux.tabs[0], p(235.0, 100.0));
    assert!(mux.close_surface(column));
    let tab = &mut mux.tabs[0];
    assert!(moved(tab, held, 300.0));
}

/// While a surface is zoomed there is no divider: no press takes one,
/// on any gap, and one held from before is gone and moves nothing. Out
/// of zoom it moves again.
#[test]
fn a_zoomed_surface_leaves_no_divider() {
    let (mut mux, [_, _, column]) = with_column();
    let held = hold(&mux.tabs[0], p(467.0, 100.0));
    assert!(mux.focus_leaf(column) && mux.tabs[0].toggle_zoom());
    let tab = &mut mux.tabs[0];
    let pressed = [467.0, 235.0].map(|x| tab.divider_at(p(x, 100.0)));
    assert_eq!(pressed, [None, None]);
    gone(tab, held);
    assert!(tab.toggle_zoom() && moved(tab, held, 397.0));
}
