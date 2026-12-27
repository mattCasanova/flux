use flux_config::{Config, Sidebar};
use flux_drawlist::{CellGrid, DrawList, Item};
use flux_engine::{Router, WindowShape};
use flux_input::Input;
use flux_keys::Action;
use flux_math::{GridSize, Padding, Point, Rect, Size};
use flux_mux::Tab;
use flux_testscene::{CELL, HalfItsSize};

use crate::drive::{
    Drive as _, LEFT_PRESS, WINDOW, any_moment, cells, click, every_pane, noting_padded,
    outline_sides, plain,
};

// The default settings' padding.
const TEN: Padding = Padding::new(10.0, 10.0);
// Not the same each way, so one read for the other is told.
const UNEVEN: Padding = Padding::new(3.0, 11.0);

const fn grid(columns: u16, rows: u16) -> GridSize {
    GridSize { columns, rows }
}

fn shown() -> Sidebar {
    Config::default().sidebar
}

fn hidden() -> Sidebar {
    Sidebar {
        shown: false,
        ..shown()
    }
}

fn window(width: f32, height: f32) -> WindowShape {
    WindowShape {
        size: Size::new(width, height),
        ..WINDOW
    }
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

// Beside the sidebar's 230 points and under the title bar's 34, the
// window's 1000 by 600 leaves a main area of 770 by 566, and one of
// 800 by 500 leaves 570 by 466. The made-up cell is 8 by 16.
#[test]
fn a_shell_is_told_the_whole_cells_of_the_room_inside_the_padding() {
    for (padding, at_start, resized) in [
        (Padding::NONE, grid(96, 35), grid(71, 29)),
        (TEN, grid(93, 34), grid(68, 27)),
        (UNEVEN, grid(95, 34), grid(70, 27)),
    ] {
        let (mut router, shells) = noting_padded(WINDOW, shown(), padding, &HalfItsSize);
        let pane = every_pane(&router)[0];
        assert_eq!(shells.made()[0].size, plain(at_start), "{padding:?}");
        let inside = Size::new(770.0 - 2.0 * padding.across, 566.0 - 2.0 * padding.down);
        assert_eq!(at_start, CELL.fit(inside), "{padding:?}: the room's own");
        router.resize(Size::new(800.0, 500.0), any_moment());
        assert_eq!(shells.told(), [(pane, plain(resized))], "{padding:?}");
    }
}

// The test card draws by the size it is told: its ruler is as many
// cells as the room inside the padding holds, and its last row is
// the room's last whole one.
#[test]
fn a_pane_s_grid_is_drawn_from_the_room_s_corner_and_ends_inside_the_room() {
    let (router, _shells) = noting_padded(WINDOW, shown(), TEN, &HalfItsSize);
    let list = router.drawn();
    let grids = grids(&list);
    assert_eq!(grids.len(), 1);
    let (grid, clip) = grids[0];
    assert_eq!(grid.origin, Point::new(240.0, 44.0));
    assert_eq!(clip, Some(Rect::new(240.0, 44.0, 750.0, 546.0)));
    assert_eq!(grid.rows.len(), 34, "every row");
    assert_eq!(
        grid.rows.first().map(|ruler| ruler.cells.len()),
        Some(93),
        "the ruler runs the whole width"
    );
    let last_column = grid.origin.x + 93.0 * CELL.width;
    let last_row = grid.origin.y + 34.0 * CELL.height;
    assert!(last_column <= 990.0, "ends at {last_column}");
    assert!(last_row <= 590.0, "ends at {last_row}");
}

// With the sidebar hidden the main area is the window less its
// title bar's 34 points. The floor is 164 by 75 with the made-up
// cell, so a room must be 342 wide or 164 high to be cut in two:
// the padding's 10 at each side is over and above that.
#[test]
fn a_split_is_refused_where_a_half_of_the_room_inside_the_padding_would_be_under_the_floor() {
    let split = |size: WindowShape, action: Action| {
        let (mut router, _shells) = noting_padded(size, hidden(), TEN, &HalfItsSize);
        router.act(action);
        every_pane(&router).len()
    };
    assert_eq!(split(window(362.0, 600.0), Action::SplitRight), 2);
    assert_eq!(split(window(361.0, 600.0), Action::SplitRight), 1);
    assert_eq!(split(window(1000.0, 218.0), Action::SplitDown), 2);
    assert_eq!(split(window(1000.0, 217.0), Action::SplitDown), 1);
}

// The room is 750 wide from 240: two halves of 368 and the gap from
// 608 to 622. Dragged as far left as it goes, the left pane keeps
// its floor of 164 points inside the padding: 20 columns and a half.
#[test]
fn a_dragged_gap_leaves_a_pane_its_floor_inside_the_padding() {
    let (mut router, shells) = noting_padded(WINDOW, shown(), TEN, &HalfItsSize);
    router.act(Action::SplitRight);
    let panes = every_pane(&router);
    let _on = router.given(Input::PointerMoved(Point::new(612.0, 300.0)));
    let _held = router.given(LEFT_PRESS);
    let _dragged = router.given(Input::PointerMoved(Point::new(-5_000.0, 300.0)));
    assert_eq!(shells.size_of(panes[0]), Some(cells(20, 34)));
    let list = router.drawn();
    assert_eq!(
        grids(&list)[0].1,
        Some(Rect::new(240.0, 44.0, 164.0, 546.0))
    );
}

// The old Flux's: the padding is no pane's. After a split right the
// new pane, on the right, has the focus.
#[test]
fn a_press_in_the_padding_gives_no_pane_the_focus_and_one_just_inside_it_does() {
    let (mut router, _shells) = noting_padded(WINDOW, shown(), TEN, &HalfItsSize);
    router.act(Action::SplitRight);
    let panes = every_pane(&router);
    let focus = |of: &Router| of.tabs().current_tab().map(Tab::focus);
    assert_eq!(focus(&router), Some(panes[1]));
    assert!(!click(&mut router, Point::new(235.0, 300.0)));
    assert_eq!(focus(&router), Some(panes[1]), "beside the left pane");
    assert!(!click(&mut router, Point::new(400.0, 40.0)));
    assert_eq!(focus(&router), Some(panes[1]), "above it");
    assert!(click(&mut router, Point::new(240.0, 44.0)));
    assert_eq!(focus(&router), Some(panes[0]), "its first point");
}

// A on the left; on the right, B1 over B2, over C1 beside C2. From
// A, B2 is straighter ahead and C1 is nearer, and which is nearest
// turns on the room's shape (`panes.rs`): the upper in a room 800
// wide, the lower in one 1600 wide. The window is 1600 wide with the
// sidebar hidden, and 400 points of padding at each side leave the
// panes 800: the arrow goes by that room, not by the main area.
#[test]
fn an_arrow_goes_by_where_the_panes_lie_inside_the_padding() {
    let wide = Padding::new(400.0, 0.0);
    let (mut router, _shells) = noting_padded(window(1600.0, 600.0), hidden(), wide, &HalfItsSize);
    router.act(Action::SplitRight);
    router.act(Action::SplitDown);
    router.act(Action::SplitRight);
    router.act(Action::FocusPaneUp);
    router.act(Action::SplitDown);
    assert_eq!(every_pane(&router).len(), 5);
    assert!(click(&mut router, Point::new(500.0, 300.0)), "onto A");
    router.act(Action::FocusPaneRight);
    let top = outline_sides(&router)[0].origin.y;
    assert!(top < 300.0, "the outline's top is at {top}: C1's, not B2's");
}
