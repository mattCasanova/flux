use flux_cells::Row;
use flux_color::Color;
use flux_drawlist::{CellGrid, DrawList, Item};
use flux_math::{GridSize, Padding, Point, Rect};
use flux_mux::{Axis, PaneId};
use flux_paneframe::PaneFrame;
use flux_testscene::{CELL, Given, given};
use flux_views::{Hit, MainArea, Root, Sidebar, SidebarForm, View};

use crate::helpers::AsContext as _;

// Below the title bar, beside a sidebar 230 points wide.
const BOUNDS: Rect = Rect::new(230.0, 34.0, 1014.0, 614.0);
// Not the same each way, so one read for the other is told.
const PADDING: Padding = Padding::new(12.0, 7.0);
// BOUNDS less 12 points at each side and 7 at the top and the foot.
const ROOM: Rect = Rect::new(242.0, 41.0, 990.0, 600.0);
const AREA: MainArea = MainArea::new(PADDING);

fn split(given: &mut Given, axis: Axis) {
    MainArea::split(axis, ROOM, CELL, &mut given.tabs).unwrap_or_else(|error| panic!("{error}"));
}

fn panes(given: &Given) -> Vec<PaneId> {
    given
        .tabs
        .current_tab()
        .map_or_default(|tab| tab.places(ROOM).iter().map(|(id, _)| *id).collect())
}

fn fill(given: &mut Given, name: &str) {
    for pane in panes(given) {
        let size = GridSize {
            columns: 40,
            rows: 10,
        };
        given
            .frames
            .insert(pane, PaneFrame::new(size, vec![Row::from(name)]));
    }
}

fn drawn(given: &Given) -> DrawList {
    let mut list = DrawList::new();
    AREA.draw(BOUNDS, given.context(None), &mut list);
    list
}

// Each grid drawn with the rect it shows inside.
fn grids(list: &DrawList) -> Vec<(&CellGrid, Option<Rect>)> {
    list.clipped()
        .filter_map(|(item, clip)| match item {
            Item::CellGrid(grid) => Some((grid, clip)),
            Item::Rect { .. } | Item::Shadow { .. } | Item::Text(_) | Item::Icon { .. } => None,
        })
        .collect()
}

fn of(list: &DrawList, color: Color) -> Vec<Rect> {
    list.rects()
        .filter(|(_, its)| *its == color)
        .map(|(rect, _)| rect)
        .collect()
}

fn hit(given: &Given, at: Point) -> Option<Hit> {
    AREA.hit(BOUNDS, given.context(None), at)
}

#[test]
fn a_tab_s_one_pane_starts_at_the_main_area_s_corner_plus_the_padding() {
    let mut given = given();
    fill(&mut given, "a");
    let list = drawn(&given);
    let grids = grids(&list);
    assert_eq!(grids.len(), 1);
    assert_eq!(grids[0].0.origin, Point::new(242.0, 41.0));
    assert_eq!(grids[0].1, Some(ROOM), "shown only inside the padding");
    assert_eq!(
        list.rects().next(),
        Some((BOUNDS, given.theme.background)),
        "the padding is the background's"
    );
}

// The old Flux's: the padding is round the panes together. A is
// 488 wide, then the gap's 14, then B over C, each 293 high.
#[test]
fn the_panes_share_the_room_inside_the_padding_and_are_a_gap_apart_and_no_more() {
    let mut given = given();
    split(&mut given, Axis::Across);
    split(&mut given, Axis::Down);
    fill(&mut given, "a");
    let list = drawn(&given);
    let places: Vec<Option<Rect>> = grids(&list).iter().map(|(_, clip)| *clip).collect();
    assert_eq!(
        places,
        [
            Some(Rect::new(242.0, 41.0, 488.0, 600.0)),
            Some(Rect::new(744.0, 41.0, 488.0, 293.0)),
            Some(Rect::new(744.0, 348.0, 488.0, 293.0)),
        ]
    );
    for (grid, clip) in grids(&list) {
        assert_eq!(Some(grid.origin), clip.map(|place| place.origin));
    }
}

// A gap's line, and the outline's sides at the room's edge, go on
// through the padding to the main area's own edge: from 34 to 648
// down and out to 1244 across, where the room ends at 641 and 1232.
#[test]
fn the_lines_and_the_outline_reach_through_the_padding_to_the_main_area_s_edge() {
    let mut given = given();
    split(&mut given, Axis::Across);
    split(&mut given, Axis::Down);
    let list = drawn(&given);
    assert_eq!(
        of(&list, given.theme.ui.divider),
        [
            Rect::new(736.0, 34.0, 1.0, 614.0),
            Rect::new(744.0, 340.0, 500.0, 1.0),
        ]
    );
    assert_eq!(
        of(&list, given.theme.ui.pane_accent),
        [
            Rect::new(736.0, 340.0, 508.0, 1.0),
            Rect::new(736.0, 647.0, 508.0, 1.0),
            Rect::new(736.0, 340.0, 1.0, 308.0),
            Rect::new(1243.0, 340.0, 1.0, 308.0),
        ]
    );
}

#[test]
fn a_point_in_the_padding_hits_no_pane_and_no_gap() {
    let mut given = given();
    split(&mut given, Axis::Across);
    let panes = panes(&given);
    for at in [
        Point::new(241.0, 300.0),
        Point::new(1232.0, 300.0),
        Point::new(500.0, 40.0),
        Point::new(500.0, 641.0),
        Point::new(736.0, 38.0),
        Point::new(736.0, 644.0),
    ] {
        assert_eq!(hit(&given, at), None, "{at:?}");
    }
    assert_eq!(
        hit(&given, Point::new(242.0, 41.0)),
        Some(Hit::Pane(panes[0])),
        "the room's first point"
    );
    assert_eq!(
        hit(&given, Point::new(1231.0, 640.0)),
        Some(Hit::Pane(panes[1])),
        "and its last"
    );
    assert!(
        matches!(hit(&given, Point::new(736.0, 41.0)), Some(Hit::Gap(_))),
        "the gap starts where the room does"
    );
}

const WINDOW: Rect = Rect::new(0.0, 0.0, 1000.0, 600.0);
const SHOWN: Sidebar = Sidebar::new(SidebarForm::Full, 230.0);
const HIDDEN: Sidebar = Sidebar::new(SidebarForm::Hidden { as_rail: false }, 230.0);

fn panes_room(sidebar: &Sidebar, padding: Padding, window: Rect) -> Rect {
    Root {
        sidebar,
        main_area: &MainArea::new(padding),
        window_buttons_width: 78.0,
        foot_is: flux_views::FootIs::Off,
        zoom: 1.0,
    }
    .panes_room(window)
}

// The main area is 770 by 566 from (230, 34) beside the sidebar, and
// 1000 by 566 from (0, 34) with it hidden.
#[test]
fn the_panes_room_is_the_main_area_less_the_padding_at_each_of_its_sides() {
    assert_eq!(
        panes_room(&SHOWN, Padding::NONE, WINDOW),
        Rect::new(230.0, 34.0, 770.0, 566.0)
    );
    assert_eq!(
        panes_room(&SHOWN, PADDING, WINDOW),
        Rect::new(242.0, 41.0, 746.0, 552.0)
    );
    assert_eq!(
        panes_room(&HIDDEN, Padding::new(0.0, 20.0), WINDOW),
        Rect::new(0.0, 54.0, 1000.0, 526.0)
    );
    assert_eq!(
        panes_room(&HIDDEN, Padding::new(400.0, 400.0), WINDOW),
        Rect::new(400.0, 434.0, 200.0, 0.0),
        "more padding than main area leaves no room, and none less than none"
    );
}

// What a shell is told and where its grid is drawn come from the one
// room: 770 by 566 holds 96 columns of 8 points and 35 rows of 16,
// and 746 by 552 holds 93 and 34, the last of each whole.
#[test]
fn each_pane_holds_the_whole_cells_of_the_room_inside_the_padding_and_is_drawn_there() {
    for (padding, columns, rows) in [(Padding::NONE, 96, 35), (PADDING, 93, 34)] {
        let mut given = given();
        fill(&mut given, "a");
        let area = MainArea::new(padding);
        let window = Root {
            sidebar: &SHOWN,
            main_area: &area,
            window_buttons_width: 78.0,
            foot_is: flux_views::FootIs::Off,
            zoom: 1.0,
        };
        let room = window.panes_room(WINDOW);
        let sizes = given
            .tabs
            .current_tab()
            .map_or_default(|tab| MainArea::pane_sizes(tab, room, CELL));
        let told: Vec<GridSize> = sizes.iter().map(|size| size.grid).collect();
        assert_eq!(told, [GridSize { columns, rows }], "{padding:?}");
        let mut list = DrawList::new();
        window.draw(WINDOW, given.context(None), &mut list);
        let grids = grids(&list);
        assert_eq!(grids.len(), 1, "{padding:?}");
        let (grid, clip) = grids[0];
        assert_eq!(grid.origin, room.origin, "{padding:?}");
        assert_eq!(clip, Some(room), "{padding:?}");
        assert_eq!(
            grid.origin,
            Point::new(230.0 + padding.across, 34.0 + padding.down),
            "{padding:?}"
        );
        let end = Point::new(
            grid.origin.x + f32::from(columns) * CELL.width,
            grid.origin.y + f32::from(rows) * CELL.height,
        );
        assert!(
            end.x <= room.right() && end.y <= room.bottom(),
            "{padding:?}: the last column and row end at {end:?}, inside {room:?}"
        );
    }
}
