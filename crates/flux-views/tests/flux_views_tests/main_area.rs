use flux_color::Color;
use flux_drawlist::DrawList;
use flux_font::CellSize;
use flux_math::{Padding, Point, Rect};
use flux_mux::{Axis, Divider, NoSplit, PaneId};
use flux_testscene::{CELL, Given, given, given_tabs};
use flux_views::{Hit, MainArea, View};

use crate::helpers::AsContext as _;

// Below the title bar, beside a sidebar 230 points wide.
const BOUNDS: Rect = Rect::new(230.0, 34.0, 1014.0, 614.0);

fn split(given: &mut Given, axis: Axis) {
    MainArea::split(axis, BOUNDS, CELL, &mut given.tabs).unwrap_or_else(|error| panic!("{error}"));
}

fn drawn(given: &Given) -> Vec<(Rect, Color)> {
    let mut list = DrawList::new();
    MainArea::new(Padding::NONE).draw(BOUNDS, given.context(None), &mut list);
    assert_eq!(list.texts().count(), 0, "a pane's text is its grid's");
    list.rects().collect()
}

fn of(drawn: &[(Rect, Color)], color: Color) -> Vec<Rect> {
    drawn
        .iter()
        .filter(|(_, its)| *its == color)
        .map(|(rect, _)| *rect)
        .collect()
}

#[test]
fn one_pane_is_the_background_with_no_line_and_no_outline() {
    let given = given();
    assert_eq!(drawn(&given), [(BOUNDS, given.theme.background)]);
}

#[test]
fn with_no_tab_only_the_background_is_drawn() {
    let given = given_tabs(0, 0);
    assert_eq!(drawn(&given), [(BOUNDS, given.theme.background)]);
}

#[test]
fn a_split_across_draws_a_line_down_the_middle_of_its_gap() {
    let mut given = given();
    split(&mut given, Axis::Across);
    // The gap is from 730 to 744: its line is 6 points in.
    assert_eq!(
        of(&drawn(&given), given.theme.ui.divider),
        [Rect::new(736.0, 34.0, 1.0, 614.0)]
    );
}

#[test]
fn a_split_down_draws_a_line_across_the_middle_of_its_gap() {
    let mut given = given();
    split(&mut given, Axis::Down);
    assert_eq!(
        of(&drawn(&given), given.theme.ui.divider),
        [Rect::new(230.0, 340.0, 1014.0, 1.0)]
    );
}

// The new pane, on the right, has the focus. Its left side is on
// the gap's line; the others are on the room's edges.
#[test]
fn the_pane_in_focus_is_outlined_over_the_gaps_line_and_along_the_rooms_edges() {
    let mut given = given();
    split(&mut given, Axis::Across);
    assert_eq!(
        of(&drawn(&given), given.theme.ui.pane_accent),
        [
            Rect::new(736.0, 34.0, 508.0, 1.0),
            Rect::new(736.0, 647.0, 508.0, 1.0),
            Rect::new(736.0, 34.0, 1.0, 614.0),
            Rect::new(1243.0, 34.0, 1.0, 614.0),
        ]
    );
}

#[test]
fn the_outline_is_drawn_last_so_it_covers_the_line_it_runs_over() {
    let mut given = given();
    split(&mut given, Axis::Across);
    let drawn = drawn(&given);
    let colors: Vec<Color> = drawn.iter().map(|(_, color)| *color).collect();
    let accent = given.theme.ui.pane_accent;
    assert_eq!(
        colors,
        [
            given.theme.background,
            given.theme.ui.divider,
            accent,
            accent,
            accent,
            accent,
        ]
    );
}

// A on the left; on the right, B over C, and C has the focus: its
// top is on the line between B and C, its left on the line beside A.
#[test]
fn a_pane_inside_two_splits_is_outlined_over_both_their_lines() {
    let mut given = given();
    split(&mut given, Axis::Across);
    split(&mut given, Axis::Down);
    let drawn = drawn(&given);
    assert_eq!(
        of(&drawn, given.theme.ui.divider),
        [
            Rect::new(736.0, 34.0, 1.0, 614.0),
            Rect::new(744.0, 340.0, 500.0, 1.0),
        ]
    );
    assert_eq!(
        of(&drawn, given.theme.ui.pane_accent),
        [
            Rect::new(736.0, 340.0, 508.0, 1.0),
            Rect::new(736.0, 647.0, 508.0, 1.0),
            Rect::new(736.0, 340.0, 1.0, 308.0),
            Rect::new(1243.0, 340.0, 1.0, 308.0),
        ]
    );
}

#[test]
fn closing_the_pane_in_focus_outlines_the_one_that_takes_the_focus() {
    let mut given = given();
    split(&mut given, Axis::Across);
    split(&mut given, Axis::Down);
    assert!(!given.tabs.close_pane());
    // B has the whole right side again.
    assert_eq!(
        of(&drawn(&given), given.theme.ui.pane_accent),
        [
            Rect::new(736.0, 34.0, 508.0, 1.0),
            Rect::new(736.0, 647.0, 508.0, 1.0),
            Rect::new(736.0, 34.0, 1.0, 614.0),
            Rect::new(1243.0, 34.0, 1.0, 614.0),
        ]
    );
    assert!(!given.tabs.close_pane());
    assert_eq!(drawn(&given), [(BOUNDS, given.theme.background)]);
}

#[test]
fn it_is_the_tab_in_front_whose_panes_are_drawn() {
    let mut given = given_tabs(2, 0);
    split(&mut given, Axis::Across);
    assert_eq!(drawn(&given).len(), 6);
    given.tabs.select_tab(1);
    assert_eq!(drawn(&given), [(BOUNDS, given.theme.background)]);
}

fn hit(given: &Given, at: Point) -> Option<Hit> {
    MainArea::new(Padding::NONE).hit(BOUNDS, given.context(None), at)
}

// The panes of the tab in front, left to right and top to bottom.
fn panes(given: &Given) -> Vec<PaneId> {
    given
        .tabs
        .current_tab()
        .map_or_default(|tab| tab.places(BOUNDS).iter().map(|(id, _)| *id).collect())
}

// A from 230 to 730; the gap; on the right, B over C from 744.
#[test]
fn a_point_inside_a_pane_hits_that_pane() {
    let mut given = given();
    split(&mut given, Axis::Across);
    split(&mut given, Axis::Down);
    let panes = panes(&given);
    assert_eq!(
        hit(&given, Point::new(400.0, 300.0)),
        Some(Hit::Pane(panes[0]))
    );
    assert_eq!(
        hit(&given, Point::new(900.0, 100.0)),
        Some(Hit::Pane(panes[1]))
    );
    assert_eq!(
        hit(&given, Point::new(900.0, 500.0)),
        Some(Hit::Pane(panes[2]))
    );
    assert_eq!(
        hit(&given, Point::new(729.0, 300.0)),
        Some(Hit::Pane(panes[0])),
        "the last point of A"
    );
}

fn gap_at(given: &Given, at: Point) -> Divider {
    match hit(given, at) {
        Some(Hit::Gap(gap)) => gap,
        other => panic!("{at:?} is on {other:?}, not a gap"),
    }
}

// A, then the gap from 730 to 744, then B over C with their gap
// from 334 to 348.
#[test]
fn a_point_in_a_gap_hits_that_gap_and_no_pane() {
    let mut given = given();
    split(&mut given, Axis::Across);
    split(&mut given, Axis::Down);
    for x in [730.0, 736.0, 743.0] {
        let gap = gap_at(&given, Point::new(x, 300.0));
        assert_eq!(gap.axis(), Axis::Across, "{x}");
    }
    assert_eq!(gap_at(&given, Point::new(900.0, 340.0)).axis(), Axis::Down);
    assert_eq!(
        gap_at(&given, Point::new(736.0, 340.0)).axis(),
        Axis::Across,
        "where the two meet, the outer gap has the point"
    );
}

// How wide each pane of the tab in front is, in order.
fn widths(given: &Given) -> Vec<f32> {
    given.tabs.current_tab().map_or_default(|tab| {
        tab.places(BOUNDS)
            .iter()
            .map(|(_, place)| place.size.width)
            .collect()
    })
}

// The made-up cell is 8 by 16, so a pane's floor is 164 by 86.
// BOUNDS is 1014 by 614: across, halves of 500, 243, then 114.5;
// down, of 300, 143, then 64.5.
#[test]
fn a_split_that_would_leave_panes_under_the_floor_is_refused() {
    let mut across = given();
    split(&mut across, Axis::Across);
    split(&mut across, Axis::Across);
    assert_eq!(
        MainArea::split(Axis::Across, BOUNDS, CELL, &mut across.tabs),
        Err(NoSplit::TooSmall)
    );
    assert_eq!(widths(&across).len(), 3);
    let mut down = given();
    split(&mut down, Axis::Down);
    split(&mut down, Axis::Down);
    assert_eq!(
        MainArea::split(Axis::Down, BOUNDS, CELL, &mut down.tabs),
        Err(NoSplit::TooSmall)
    );
    assert!(
        MainArea::split(Axis::Across, BOUNDS, CELL, &mut down.tabs).is_ok(),
        "across, the same pane has the room"
    );
}

// A half is the room less the 14 points of the gap, halved, and the
// floor is 20.5 cells across and 2.5 and the box down, which is a cell and
// 30 points: with a cell 8 by 16, 164 by 86, and with one 10 by 22, 205 by
// 107. Each room here leaves
// halves of exactly the floor one way; a tenth of a point less, and
// they are under it.
#[test]
fn a_split_is_refused_exactly_where_a_half_would_be_under_the_floor_of_the_cell() {
    let larger = CellSize {
        width: 10.0,
        height: 22.0,
    };
    for (cell, wide, tall) in [(CELL, 342.0, 186.0), (larger, 424.0, 228.0)] {
        for (axis, at_the_floor, under_it) in [
            (
                Axis::Across,
                Rect::new(0.0, 0.0, wide, 600.0),
                Rect::new(0.0, 0.0, wide - 0.1, 600.0),
            ),
            (
                Axis::Down,
                Rect::new(0.0, 0.0, 1000.0, tall),
                Rect::new(0.0, 0.0, 1000.0, tall - 0.1),
            ),
        ] {
            assert_eq!(
                MainArea::split(axis, under_it, cell, &mut given().tabs),
                Err(NoSplit::TooSmall),
                "{axis:?} in {under_it:?} with {cell:?}"
            );
            assert!(
                MainArea::split(axis, at_the_floor, cell, &mut given().tabs).is_ok(),
                "{axis:?} in {at_the_floor:?} with {cell:?}"
            );
        }
    }
}

// The same room takes a split with a small cell and refuses it with
// a large one: the floor is the cell's, not a number of points.
#[test]
fn the_floor_grows_with_the_cell() {
    let room = Rect::new(0.0, 0.0, 400.0, 200.0);
    let larger = CellSize {
        width: 10.0,
        height: 22.0,
    };
    for axis in [Axis::Across, Axis::Down] {
        assert!(
            MainArea::split(axis, room, CELL, &mut given().tabs).is_ok(),
            "{axis:?}, with the small cell"
        );
        assert_eq!(
            MainArea::split(axis, room, larger, &mut given().tabs),
            Err(NoSplit::TooSmall)
        );
    }
}

#[test]
fn a_gap_taken_hold_of_is_held_until_let_go() {
    let mut given = given();
    split(&mut given, Axis::Down);
    let mut area = MainArea::new(Padding::NONE);
    assert!(!area.holds_pointer());
    assert_eq!(area.held_axis(), None);
    assert!(!area.let_go(), "nothing was held");
    area.take_hold(gap_at(&given, Point::new(600.0, 340.0)));
    assert!(area.holds_pointer());
    assert_eq!(area.held_axis(), Some(Axis::Down));
    assert!(area.let_go());
    assert!(!area.holds_pointer());
}

// Pressed 4 points into the gap and moved 100 to the right: the
// gap goes 100 to the right, and does not jump to the pointer.
#[test]
fn a_held_gap_follows_the_pointer_and_its_two_sides_share_the_room_anew() {
    let mut given = given();
    split(&mut given, Axis::Across);
    assert_eq!(widths(&given), [500.0, 500.0]);
    let mut area = MainArea::new(Padding::NONE);
    area.take_hold(gap_at(&given, Point::new(734.0, 300.0)));
    assert!(area.drag(Point::new(834.0, 300.0), BOUNDS, CELL, &mut given.tabs));
    assert_eq!(widths(&given), [600.0, 400.0]);
    assert!(
        !area.drag(Point::new(834.0, 500.0), BOUNDS, CELL, &mut given.tabs),
        "a move along the gap moves nothing"
    );
    assert_eq!(
        of(&drawn(&given), given.theme.ui.divider),
        [Rect::new(836.0, 34.0, 1.0, 614.0)],
        "the line is drawn where the gap went"
    );
}

#[test]
fn a_drag_leaves_each_pane_its_floor() {
    let mut given = given();
    split(&mut given, Axis::Across);
    let mut area = MainArea::new(Padding::NONE);
    area.take_hold(gap_at(&given, Point::new(734.0, 300.0)));
    assert!(area.drag(Point::new(-5_000.0, 300.0), BOUNDS, CELL, &mut given.tabs));
    assert_eq!(widths(&given), [164.0, 836.0]);
    assert!(area.drag(Point::new(5_000.0, 300.0), BOUNDS, CELL, &mut given.tabs));
    assert_eq!(widths(&given), [836.0, 164.0]);
    assert!(area.holds_pointer(), "held at the limit, not let go");
}

#[test]
fn a_drag_with_nothing_held_moves_nothing() {
    let mut given = given();
    split(&mut given, Axis::Across);
    let mut area = MainArea::new(Padding::NONE);
    assert!(!area.drag(Point::new(834.0, 300.0), BOUNDS, CELL, &mut given.tabs));
    assert_eq!(widths(&given), [500.0, 500.0]);
}

#[test]
fn a_held_gap_whose_pane_closes_is_let_go() {
    let mut given = given();
    split(&mut given, Axis::Across);
    let mut area = MainArea::new(Padding::NONE);
    area.take_hold(gap_at(&given, Point::new(734.0, 300.0)));
    assert!(!given.tabs.close_pane());
    assert!(!area.drag(Point::new(834.0, 300.0), BOUNDS, CELL, &mut given.tabs));
    assert!(!area.holds_pointer());
}

#[test]
fn a_held_gap_whose_tab_leaves_the_front_is_let_go() {
    let mut given = given_tabs(2, 0);
    split(&mut given, Axis::Across);
    let mut area = MainArea::new(Padding::NONE);
    area.take_hold(gap_at(&given, Point::new(734.0, 300.0)));
    given.tabs.select_tab(1);
    assert!(!area.drag(Point::new(834.0, 300.0), BOUNDS, CELL, &mut given.tabs));
    assert!(!area.holds_pointer());
    given.tabs.select_tab(0);
    assert_eq!(
        widths(&given),
        [500.0, 500.0],
        "the other tab's panes are as they were"
    );
}

#[test]
fn a_tabs_one_pane_is_hit_anywhere_in_the_main_area_and_with_no_tab_nothing_is() {
    let given = given();
    let panes = panes(&given);
    assert_eq!(
        hit(&given, Point::new(231.0, 35.0)),
        Some(Hit::Pane(panes[0]))
    );
    assert_eq!(hit(&given_tabs(0, 0), Point::new(600.0, 300.0)), None);
}
