use std::path::PathBuf;

use flux_color::Color;
use flux_config::{Config, Sidebar};
use flux_drawlist::{Cell as Drawn, CellGrid, CellRow, CellText, DrawList, Fill, Item};
use flux_engine::{Router, WindowShape};
use flux_font::CellSize;
use flux_input::Input;
use flux_keys::Action;
use flux_math::{
    PaneHeights, PixelSize, Point, Rect, RowPart, RowsTall, Scale, Size, TerminalSize,
};
use flux_mux::PaneId;
use flux_testscene::{CELL, HOME, HalfItsSize, WithCell};
use flux_window::App as _;

use crate::drive::{
    Drive as _, LEFT_PRESS, LEFT_RELEASE, ON_THE_EDGE, WINDOW, any_moment, at_any_moment, cells,
    every_pane, flux, holds, noting, places, plain,
};
use crate::engine::{SIZE, running_on};
use crate::fakes::{Asked, Made, cell_at, pixels_at};

// A Retina screen's Menlo: not the made-up cell's number of points.
const LARGER: CellSize = CellSize {
    width: 10.0,
    height: 22.0,
};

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

// What each pane on screen holds, from where it lies: the whole
// cells of its whole place, on the made-up plain screen.
fn fits(router: &Router, window: Size, cell: CellSize) -> Vec<(PaneId, TerminalSize)> {
    places(router, window)
        .into_iter()
        .map(|(pane, place)| (pane, plain(holds(place, cell))))
        .collect()
}

// The main area of the default window is 770 by 566, which holds 96
// columns of 8 points and 35 rows of 16.
#[test]
fn at_the_start_the_one_pane_has_one_shell_told_its_folder_and_what_its_room_holds() {
    let (router, shells) = noting(WINDOW, shown(), &HalfItsSize);
    let panes = every_pane(&router);
    assert_eq!(panes.len(), 1);
    assert_eq!(
        shells.made(),
        [Made {
            pane: panes[0],
            folder: Some(PathBuf::from(HOME)),
            size: cells(96, 35),
        }]
    );
    assert_eq!(shells.told(), [], "its size came with its making");
    assert_eq!(shells.dropped(), []);
}

#[test]
fn a_new_tab_a_split_right_and_a_split_down_each_make_one_shell_for_the_new_pane() {
    let (mut router, shells) = noting(WINDOW, shown(), &HalfItsSize);
    for action in [Action::NewTab, Action::SplitRight, Action::SplitDown] {
        let before = every_pane(&router);
        let made = shells.made().len();
        router.act(action);
        let new: Vec<PaneId> = every_pane(&router)
            .into_iter()
            .filter(|pane| !before.contains(pane))
            .collect();
        assert_eq!(new.len(), 1, "{action:?} opens one pane");
        let place = places(&router, WINDOW.size)
            .into_iter()
            .find(|(pane, _)| *pane == new[0])
            .unwrap_or_else(|| panic!("the new pane of {action:?} is on screen"))
            .1;
        assert_eq!(
            shells.made().get(made..),
            Some(
                [Made {
                    pane: new[0],
                    folder: Some(PathBuf::from(HOME)),
                    size: plain(CELL.fit(place.size)),
                }]
                .as_slice()
            ),
            "{action:?} makes one shell"
        );
        assert_eq!(shells.dropped(), [], "{action:?} drops none");
    }
    assert_eq!(
        shells
            .made()
            .iter()
            .map(|made| made.size)
            .collect::<Vec<_>>(),
        [cells(96, 35), cells(96, 35), cells(47, 35), cells(47, 17)],
        "each told what its own place holds"
    );
}

#[test]
fn closing_a_pane_drops_its_shell_and_no_other() {
    let (mut router, shells) = noting(WINDOW, shown(), &HalfItsSize);
    router.act(Action::SplitRight);
    let panes = every_pane(&router);
    router.act(Action::ClosePane);
    assert_eq!(shells.dropped(), [panes[1]], "the pane in focus");
    assert_eq!(shells.alive(), [panes[0]]);
    assert_eq!(shells.made().len(), 2, "and none is made");
}

#[test]
fn closing_a_tab_drops_the_shell_of_each_of_its_panes_and_no_other() {
    let (mut router, shells) = noting(WINDOW, shown(), &HalfItsSize);
    router.act(Action::NewTab);
    router.act(Action::SplitRight);
    router.act(Action::SplitDown);
    let panes = every_pane(&router);
    assert_eq!(panes.len(), 4);
    router.act(Action::CloseTab);
    let mut dropped = shells.dropped();
    dropped.sort_by_key(|pane| panes.iter().position(|open| open == pane));
    assert_eq!(dropped, panes[1..], "the three of the tab in front");
    assert_eq!(shells.alive(), [panes[0]]);
}

#[test]
fn closing_the_last_pane_drops_the_last_shell() {
    let (mut router, shells) = noting(WINDOW, shown(), &HalfItsSize);
    let panes = every_pane(&router);
    router.act(Action::ClosePane);
    assert!(router.quitting());
    assert_eq!(shells.dropped(), panes);
    assert_eq!(shells.alive(), []);
}

// The third split across is refused: its halves would be 84 wide.
#[test]
fn what_opens_and_closes_no_pane_makes_and_drops_no_shell() {
    let (mut router, shells) = noting(WINDOW, shown(), &HalfItsSize);
    router.act(Action::NewTab);
    router.act(Action::SplitRight);
    router.act(Action::SplitRight);
    let made = shells.made();
    for action in [
        Action::SplitRight,
        Action::NextTab,
        Action::PrevTab,
        Action::FocusPaneLeft,
        Action::FocusPaneRight,
        Action::FocusPaneUp,
        Action::FocusPaneDown,
        Action::ToggleSidebar,
    ] {
        router.act(action);
        assert_eq!(shells.made(), made, "{action:?}");
        assert_eq!(shells.dropped(), [], "{action:?}");
    }
    assert_eq!(every_pane(&router).len(), 4);
}

#[test]
fn a_window_resize_tells_each_shell_on_screen_its_new_size_once() {
    let (mut router, shells) = noting(WINDOW, shown(), &HalfItsSize);
    router.act(Action::SplitRight);
    let panes = every_pane(&router);
    assert_eq!(
        shells.told(),
        [(panes[0], cells(47, 35))],
        "the split halved the first pane"
    );
    let larger = Size::new(1200.0, 700.0);
    router.resize(larger, any_moment());
    // 970 by 666: halves of 478, which hold 59 columns, and 41 rows.
    assert_eq!(
        shells.told(),
        [(panes[0], cells(59, 41)), (panes[1], cells(59, 41))]
    );
    router.resize(larger, any_moment());
    assert_eq!(shells.told(), [], "once: the same size again tells nothing");
    assert_eq!(
        fits(&router, larger, CELL),
        [(panes[0], cells(59, 41)), (panes[1], cells(59, 41))]
    );
}

// 770 by 566 holds 96 and a quarter columns and 35 and three
// eighths rows: 4 points more of each is no more cells, and a quarter
// of a row more to lay the pane out in.
#[test]
fn a_resize_that_leaves_a_pane_the_same_cells_tells_its_shell_the_part_over_alone() {
    let (mut router, shells) = noting(WINDOW, shown(), &HalfItsSize);
    let pane = every_pane(&router)[0];
    let over = || shells.told_last(pane).map(|size| size.heights.over);
    assert_eq!(over(), Some(RowPart::new(0.375)));
    router.resize(Size::new(1004.0, 600.0), any_moment());
    assert_eq!(shells.told(), [], "no program is told a part of a column");
    router.resize(Size::new(1004.0, 604.0), any_moment());
    assert_eq!(shells.told(), [(pane, cells(96, 35))]);
    assert_eq!(over(), Some(RowPart::new(0.625)));
    router.resize(Size::new(1004.0, 612.0), any_moment());
    assert_eq!(shells.told(), [(pane, cells(96, 36))], "a row more");
}

// A on the left; B on the right is cut into B over C.
#[test]
fn a_split_tells_the_pane_it_cut_its_new_size_and_the_others_nothing() {
    let (mut router, shells) = noting(WINDOW, shown(), &HalfItsSize);
    router.act(Action::SplitRight);
    let _first_split = shells.told();
    router.act(Action::SplitDown);
    let panes = every_pane(&router);
    assert_eq!(shells.told(), [(panes[1], cells(47, 17))]);
    assert_eq!(
        shells.made().last().map(|made| made.size),
        Some(cells(47, 17))
    );
    assert_eq!(shells.size_of(panes[0]), Some(cells(47, 35)));
}

// A from 230 to 608; on the right, B from 34 to 310 over C from 324
// to 600. The gap between B and C is taken 3 points in and moved 48
// down: B has three rows more, and C three fewer.
#[test]
fn a_dragged_gap_tells_the_panes_beside_it_and_no_other() {
    let (mut router, shells) = noting(WINDOW, shown(), &HalfItsSize);
    router.act(Action::SplitRight);
    router.act(Action::SplitDown);
    let panes = every_pane(&router);
    let _splits = shells.told();
    let _on = router.given(Input::PointerMoved(Point::new(800.0, 313.0)));
    let _held = router.given(LEFT_PRESS);
    assert_eq!(shells.told(), [], "a press moves nothing");
    assert!(router.given(Input::PointerMoved(Point::new(800.0, 361.0))));
    assert_eq!(
        shells.told(),
        [(panes[1], cells(47, 20)), (panes[2], cells(47, 14))]
    );
    assert!(router.given(Input::PointerMoved(Point::new(800.0, 363.0))));
    assert_eq!(
        shells.told(),
        [(panes[1], cells(47, 20)), (panes[2], cells(47, 14))],
        "two points on: the same rows, and another part of one"
    );
    let _let_go = router.given(LEFT_RELEASE);
    assert_eq!(shells.told(), []);
    assert_eq!(
        shells.size_of(panes[0]),
        Some(cells(47, 35)),
        "A, as it was"
    );
    assert_eq!(
        fits(&router, WINDOW.size, CELL),
        [
            (panes[0], cells(47, 35)),
            (panes[1], cells(47, 20)),
            (panes[2], cells(47, 14)),
        ]
    );
}

// Hidden, the main area is the window's 1000 points: 125 columns.
#[test]
fn hiding_and_showing_the_sidebar_tells_the_shells_their_new_columns() {
    let (mut router, shells) = noting(WINDOW, shown(), &HalfItsSize);
    let pane = every_pane(&router)[0];
    router.act(Action::ToggleSidebar);
    assert_eq!(shells.told(), [(pane, cells(125, 35))]);
    router.act(Action::ToggleSidebar);
    assert_eq!(shells.told(), [(pane, cells(96, 35))]);
}

// The sidebar is as wide as the pointer is far along, and the main
// area is what is left of the window's 1000 points.
#[test]
fn a_dragged_sidebar_edge_tells_the_shells_as_it_goes() {
    let (mut router, shells) = noting(WINDOW, shown(), &HalfItsSize);
    let pane = every_pane(&router)[0];
    let _on = router.given(Input::PointerMoved(ON_THE_EDGE));
    let _held = router.given(LEFT_PRESS);
    assert_eq!(shells.told(), []);
    for x in [300.0, 301.0, 400.0] {
        let _dragged = router.given(Input::PointerMoved(Point::new(x, 300.0)));
        assert_eq!(
            shells.size_of(pane),
            fits(&router, WINDOW.size, CELL)
                .first()
                .map(|(_, size)| *size),
            "at {x}"
        );
    }
    assert_eq!(
        shells.told(),
        [(pane, cells(87, 35)), (pane, cells(75, 35))],
        "300 and 301 leave the same columns"
    );
    let _let_go = router.given(LEFT_RELEASE);
    assert_eq!(shells.told(), []);
}

#[test]
fn a_pane_of_a_tab_not_in_front_is_told_nothing_until_its_tab_comes_in_front() {
    let (mut router, shells) = noting(WINDOW, shown(), &HalfItsSize);
    router.act(Action::NewTab);
    let panes = every_pane(&router);
    let larger = Size::new(1200.0, 700.0);
    router.resize(larger, any_moment());
    assert_eq!(
        shells.told(),
        [(panes[1], cells(121, 41))],
        "the one in front"
    );
    assert_eq!(shells.size_of(panes[0]), Some(cells(96, 35)), "as it was");
    router.act(Action::PrevTab);
    assert_eq!(
        shells.told(),
        [(panes[0], cells(121, 41))],
        "now it is shown"
    );
    router.act(Action::NextTab);
    assert_eq!(shells.told(), [], "the other was told already");
}

// A press on a tab's row brings it in front with no action run.
#[test]
fn a_tab_brought_in_front_by_a_press_on_its_row_has_its_shells_told() {
    let (mut router, shells) = noting(WINDOW, shown(), &HalfItsSize);
    router.act(Action::NewTab);
    let panes = every_pane(&router);
    router.resize(Size::new(1200.0, 700.0), any_moment());
    let _in_front = shells.told();
    let _on = router.given(Input::PointerMoved(Point::new(100.0, 80.0)));
    assert!(router.given(LEFT_PRESS));
    assert_eq!(shells.told(), [(panes[0], cells(121, 41))]);
}

// Of that cell, 22 points tall: a header is a row of it.
const fn larger(columns: u16, rows: u16) -> TerminalSize {
    TerminalSize {
        heights: PaneHeights {
            strip: RowsTall::ROW,
            ..PaneHeights::NONE
        },
        ..cells(columns, rows)
    }
}

// The window moved to a screen of another scale: the same room in
// points holds another number of the new cells.
#[test]
fn a_new_scale_is_a_new_cell_and_each_shell_on_screen_is_told_what_its_room_now_holds() {
    let (mut router, shells) = noting(WINDOW, shown(), &HalfItsSize);
    router.act(Action::SplitRight);
    let panes = every_pane(&router);
    let _split = shells.told();
    let on_the_new_screen = at_any_moment(&WithCell(LARGER));
    assert!(router.input(Input::Scale(Scale(2.0)), on_the_new_screen));
    // Each half is 378 by 566: 37 columns of 10, 25 rows of 22.
    assert_eq!(
        shells.told(),
        [(panes[0], larger(37, 25)), (panes[1], larger(37, 25))]
    );
    assert_eq!(
        fits(&router, WINDOW.size, LARGER),
        [(panes[0], cells(37, 25)), (panes[1], cells(37, 25))]
    );
    assert!(router.input(Input::Scale(Scale(2.0)), on_the_new_screen));
    assert_eq!(shells.told(), [], "the same cell again tells nothing");
}

#[test]
fn a_new_shell_is_told_what_its_place_holds_in_the_cell_of_the_moment() {
    let (mut router, shells) = noting(WINDOW, shown(), &WithCell(LARGER));
    assert_eq!(shells.made()[0].size, larger(77, 25), "770 by 566");
    router.run(Action::SplitRight, at_any_moment(&WithCell(LARGER)));
    assert_eq!(shells.made()[1].size, larger(37, 25));
}

// A PTY of no rows or no columns is none. Beside a sidebar of 230
// points and under the title bar's 34, a window of 232 by 40 leaves
// the pane 2 points by 6.
#[test]
fn a_shell_is_never_told_less_than_one_column_and_one_row() {
    let (mut router, shells) = noting(window(232.0, 40.0), shown(), &HalfItsSize);
    let pane = every_pane(&router)[0];
    assert_eq!(shells.made()[0].size, cells(1, 1), "smaller than a cell");
    router.resize(Size::new(1000.0, 40.0), any_moment());
    assert_eq!(shells.told(), [(pane, cells(96, 1))], "no row is one row");
    router.resize(Size::new(232.0, 600.0), any_moment());
    assert_eq!(shells.told(), [(pane, cells(1, 35))], "no column is one");
    router.resize(Size::new(0.0, 0.0), any_moment());
    assert_eq!(shells.told(), [(pane, cells(1, 1))], "no window at all");
    let list = router.drawn();
    assert_eq!(grids(&list)[0].0.rows.len(), 1, "and its one row is drawn");
}

// With the sidebar hidden the main area is the window less its
// title bar's 34 points. A half is the room less the gap's 14,
// halved, and the floor is 20.5 cells by 2.5 and the box, a cell and 19
// points: 164 by 75 with the made-up cell, 205 by 96 with the larger.
#[test]
fn a_split_is_refused_exactly_where_a_half_would_be_under_the_floor_of_the_cell() {
    for (cell, wide, tall) in [(CELL, 342.0, 198.0), (LARGER, 424.0, 240.0)] {
        let text = WithCell(cell);
        let split = |size: WindowShape, action: Action| {
            let (mut router, _shells) = noting(size, hidden(), &text);
            router.run(action, at_any_moment(&text));
            every_pane(&router).len()
        };
        assert_eq!(split(window(wide, 600.0), Action::SplitRight), 2);
        assert_eq!(split(window(wide - 1.0, 600.0), Action::SplitRight), 1);
        assert_eq!(split(window(1000.0, tall), Action::SplitDown), 2);
        assert_eq!(split(window(1000.0, tall - 1.0), Action::SplitDown), 1);
    }
    let (mut small_cell, _shells) = noting(window(400.0, 150.0), hidden(), &HalfItsSize);
    small_cell.act(Action::SplitRight);
    assert_eq!(every_pane(&small_cell).len(), 2);
    let (mut large_cell, _its_shells) = noting(window(400.0, 150.0), hidden(), &WithCell(LARGER));
    large_cell.run(Action::SplitRight, at_any_moment(&WithCell(LARGER)));
    assert_eq!(
        every_pane(&large_cell).len(),
        1,
        "the same room is too small in larger cells"
    );
}

// The gap of a split right is from 608 to 622. Dragged as far left
// as it goes, the left pane keeps 164 points: 20 columns and a half.
#[test]
fn a_dragged_gap_leaves_a_pane_the_floor_of_the_cell() {
    let (mut router, shells) = noting(WINDOW, shown(), &HalfItsSize);
    router.act(Action::SplitRight);
    let panes = every_pane(&router);
    let _on = router.given(Input::PointerMoved(Point::new(612.0, 300.0)));
    let _held = router.given(LEFT_PRESS);
    let _dragged = router.given(Input::PointerMoved(Point::new(-5_000.0, 300.0)));
    assert_eq!(
        places(&router, WINDOW.size)[0].1,
        Rect::new(230.0, 34.0, 164.0, 566.0)
    );
    assert_eq!(shells.size_of(panes[0]), Some(cells(20, 35)));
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

// What a row says, with a space where it has no cell.
fn line(row: &CellRow) -> String {
    let mut line = String::new();
    for cell in &row.cells {
        while line.chars().count() < usize::from(cell.column) {
            line.push(' ');
        }
        match &cell.text {
            CellText::Char(character) => line.push(*character),
            CellText::Cluster(cluster) => line.push_str(cluster),
        }
    }
    line
}

// The default window's pane holds 96 columns and 35 rows: the card
// writes its size on row 17 and its folder under it, and under
// those the sixteen as text from column 40, the sixteen behind
// blank cells, each mark by name from column 36, and from column 26
// eighteen colors of the cube, a blank, and the 24 grays.
#[test]
fn a_test_card_shows_the_sixteen_colors_as_text_and_behind_it_and_each_mark() {
    let router = flux();
    let theme = router.theme();
    let list = router.drawn();
    let grids = grids(&list);
    let grid = grids[0].0;
    // Past the row's own number at its left.
    let row = |number: u16| {
        grid.rows
            .iter()
            .find(|row| row.row == number)
            .map_or_default(|row| {
                let middle = row.cells.iter().filter(|cell| cell.column >= 36);
                middle.cloned().collect::<Vec<Drawn>>()
            })
    };
    let sixteen: Vec<Drawn> = "0123456789abcdef"
        .chars()
        .zip(40..)
        .zip(theme.ansi)
        .map(|((figure, column), color)| Drawn::new(column, figure, color))
        .collect();
    assert_eq!(row(19), sixteen);
    let behind: Vec<Fill> = (40..)
        .zip(theme.ansi)
        .map(|(column, color)| Fill::new(20, column..column + 1, color))
        .collect();
    assert_eq!(grid.fills[..16], behind);
    assert_eq!(row(20), [], "blank cells, each on its color");
    let ink = theme.foreground;
    let marks = row(21);
    let part = |from: usize, letters: usize| -> Vec<Drawn> {
        marks.iter().skip(from).take(letters).cloned().collect()
    };
    let named = |from: u16, name: &str, color| -> Vec<Drawn> {
        name.chars()
            .zip(from..)
            .map(|(letter, column)| Drawn::new(column, letter, color))
            .collect()
    };
    let bold: Vec<Drawn> = named(36, "bold", theme.ui.bold_text)
        .into_iter()
        .map(Drawn::bold)
        .collect();
    assert_eq!(part(0, 4), bold);
    let italic: Vec<Drawn> = named(41, "italic", ink)
        .into_iter()
        .map(Drawn::italic)
        .collect();
    assert_eq!(part(4, 6), italic);
    let dim = part(10, 3);
    assert_eq!(line_of(&dim), "dim");
    assert!(
        dim.iter()
            .all(|cell| cell.color != ink && cell.color != theme.background),
        "fainter than the text, and still there: {dim:?}"
    );
    assert_eq!(part(13, 7), named(52, "inverse", theme.background));
    assert_eq!(grid.fills[16], Fill::new(21, 52..59, ink));
}

// Under the marks, from column 26: the cube's six levels of red, of
// green and of blue, each from black, which ends one and begins the
// next, so each cell is a fill of its own; a blank; and the 24
// grays.
#[test]
fn a_test_card_shows_some_of_the_cube_and_every_gray_behind_blank_cells() {
    let router = flux();
    let theme = router.theme();
    let list = router.drawn();
    let grids = grids(&list);
    let grid = grids[0].0;
    let cube = [
        16, 52, 88, 124, 160, 196, 16, 22, 28, 34, 40, 46, 16, 17, 18, 19, 20, 21,
    ];
    let wanted: Vec<Fill> = (26..)
        .zip(cube)
        .chain((45..).zip(232..=255))
        .map(|(column, number)| Fill::new(22, column..column + 1, theme.indexed(number)))
        .collect();
    assert_eq!(wanted.len(), 42);
    assert_eq!(grid.fills[17..59], wanted);
    assert_eq!(grid.fills.len(), 60, "and the card's cursor, last");
    let written: Vec<&CellRow> = grid.rows.iter().filter(|row| row.row == 22).collect();
    assert_eq!(written.len(), 1);
    assert_eq!(line_of(&written[0].cells), "22", "its number, and blanks");
    let reds: Vec<Color> = wanted.iter().take(6).map(|fill| fill.color).collect();
    let xterm = [0, 95, 135, 175, 215, 255].map(|level| Color::from_rgb(level, 0, 0));
    assert_eq!(reds, xterm, "the cube's levels are xterm's");
}

fn line_of(cells: &[Drawn]) -> String {
    cells
        .iter()
        .map(|cell| match &cell.text {
            CellText::Char(character) => character.to_string(),
            CellText::Cluster(cluster) => cluster.to_string(),
        })
        .collect()
}

// A test card says its own size, so a pane that drew another pane's
// frame, or one of another size, is told from one that drew its own.
#[test]
fn each_pane_on_screen_draws_its_own_shells_frame_inside_its_own_place() {
    let (mut router, shells) = noting(WINDOW, shown(), &HalfItsSize);
    router.act(Action::SplitRight);
    router.act(Action::SplitDown);
    let _moved = router.given(Input::PointerMoved(Point::new(800.0, 313.0)));
    let _held = router.given(LEFT_PRESS);
    let _dragged = router.given(Input::PointerMoved(Point::new(800.0, 361.0)));
    let _let_go = router.given(LEFT_RELEASE);
    let list = router.drawn();
    let grids = grids(&list);
    let places = places(&router, WINDOW.size);
    assert_eq!(grids.len(), 3, "one grid a pane");
    let mut sizes = Vec::new();
    for ((pane, place), (grid, clip)) in places.iter().zip(&grids) {
        assert_eq!(grid.origin, place.origin, "from the pane's top left");
        assert_eq!(*clip, Some(*place), "shown only inside the pane");
        let size = CELL.fit(place.size);
        assert_eq!(shells.size_of(*pane), Some(plain(size)));
        assert_eq!(grid.rows.len(), usize::from(size.rows), "every row");
        assert_eq!(
            grid.rows.first().map(|ruler| ruler.cells.len()),
            Some(usize::from(size.columns)),
            "the ruler runs the whole width"
        );
        let says = format!("{} x {}", size.columns, size.rows);
        assert!(
            grid.rows.iter().any(|row| line(row).contains(&says)),
            "{says} is written in it"
        );
        assert!(
            grid.rows.iter().any(|row| line(row).contains(HOME)),
            "and its folder"
        );
        sizes.push((size.columns, size.rows));
    }
    assert_eq!(sizes, [(47, 35), (47, 20), (47, 14)], "each its own");
}

#[test]
fn a_tab_behind_draws_none_of_its_panes() {
    let (mut router, _shells) = noting(WINDOW, shown(), &HalfItsSize);
    router.act(Action::SplitRight);
    router.act(Action::NewTab);
    let list = router.drawn();
    let grids = grids(&list);
    assert_eq!(grids.len(), 1);
    assert_eq!(
        grids[0].1,
        Some(Rect::new(230.0, 34.0, 770.0, 566.0)),
        "the new tab's one pane"
    );
}

// The engine fits the router before it draws inside a resize, so the
// frame that goes up with the window's new size shows each shell at
// its new size.
#[test]
fn inside_a_resize_the_shells_are_told_before_the_frame_is_drawn() {
    let (router, shells) = noting(
        WindowShape {
            size: SIZE,
            ..WINDOW
        },
        shown(),
        &HalfItsSize,
    );
    let pane = every_pane(&router)[0];
    let mut running = running_on(router);
    running.window.size.set(Size::new(800.0, 500.0));
    running.engine.resized(PixelSize {
        width: 1600,
        height: 1000,
    });
    // 570 by 466: 71 columns, 29 rows.
    assert_eq!(shells.told(), [(pane, cells(71, 29))]);
    let rows_drawn: Vec<usize> = running
        .asked()
        .iter()
        .filter_map(|asked| match asked {
            Asked::Draw { list, .. } => Some(grids(list)[0].0.rows.len()),
            Asked::Resize(_)
            | Asked::EndResize
            | Asked::SetInterfaceFamily(_)
            | Asked::SetInterfaceWeight(_)
            | Asked::SetScale(_)
            | Asked::SetTerminalFace(_) => None,
        })
        .collect();
    assert_eq!(rows_drawn, [29]);
}

// The renderer is told the scale first: the cell the state then
// sizes the panes by is the new screen's.
#[test]
fn a_new_scale_reaches_the_renderer_before_the_shells_are_sized() {
    let (router, shells) = noting(
        WindowShape {
            size: SIZE,
            ..WINDOW
        },
        shown(),
        &HalfItsSize,
    );
    let pane = every_pane(&router)[0];
    let mut running = running_on(router);
    running.engine.input(Input::Scale(Scale(2.0)));
    let room = Size::new(770.0, 566.0);
    let grid = cell_at(Scale(2.0)).fit(room);
    let on_retina = TerminalSize {
        grid,
        cell_pixels: pixels_at(Scale(2.0)),
        // The same 22 points, of a cell a point taller.
        heights: PaneHeights {
            strip: RowsTall::new(22.0 / 17.0),
            ..PaneHeights::NONE
        },
    };
    assert_eq!(shells.told(), [(pane, on_retina)]);
    assert_eq!(shells.told(), [], "once");
    running.engine.input(Input::Scale(Scale(1.0)));
    assert_eq!(shells.told(), [(pane, cells(96, 35))]);
}
