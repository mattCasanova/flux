use flux_cells::Row;
use flux_drawlist::{Cell, CellGrid, CellRow, CellText, DrawList, Item};
use flux_font::{CellSize, Font, Slant, Weight};
use flux_math::{GridSize, Padding, Rect};
use flux_mux::{Axis, PaneId};
use flux_paneframe::PaneFrame;
use flux_testlog::logged;
use flux_testscene::{CELL, Given, TERMINAL_FONT, given, given_tabs};
use flux_views::{Context, MainArea, View};

use crate::helpers::AsContext as _;

// Below the title bar, beside a sidebar 230 points wide.
const BOUNDS: Rect = Rect::new(230.0, 34.0, 1014.0, 614.0);

fn frame(columns: u16, rows: u16, lines: &[&str]) -> PaneFrame {
    PaneFrame::new(
        GridSize { columns, rows },
        lines.iter().map(|line| Row::from(*line)).collect(),
    )
}

fn split(given: &mut Given, axis: Axis) {
    MainArea::split(axis, BOUNDS, CELL, &mut given.tabs).unwrap_or_else(|error| panic!("{error}"));
}

// The panes of the tab in front and where each lies, left to right
// and top to bottom.
fn places(given: &Given) -> Vec<(PaneId, Rect)> {
    given
        .tabs
        .current_tab()
        .map_or_default(|tab| tab.places(BOUNDS))
}

fn drawn_with(context: Context<'_>) -> DrawList {
    let mut list = DrawList::new();
    MainArea::new(Padding::NONE).draw(BOUNDS, context, &mut list);
    list
}

fn drawn(given: &Given) -> DrawList {
    drawn_with(given.context(None))
}

// Each grid drawn with the rect it shows inside.
fn grids(list: &DrawList) -> Vec<(&CellGrid, Option<Rect>)> {
    list.clipped()
        .filter_map(|(item, clip)| match item {
            Item::CellGrid(grid) => Some((grid, clip)),
            Item::Rect { .. } | Item::Text(_) | Item::Icon { .. } => None,
        })
        .collect()
}

// What a grid says, row by row, with a space where no cell is.
fn written(grid: &CellGrid) -> Vec<(u16, String)> {
    grid.rows
        .iter()
        .map(|row| {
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
            (row.row, line)
        })
        .collect()
}

#[test]
fn a_pane_draws_its_frame_as_one_grid_from_its_top_left_shown_only_inside_it() {
    let mut given = given();
    let (pane, place) = places(&given)[0];
    given.frames.insert(pane, frame(80, 24, &["ab", "", " c"]));
    let list = drawn(&given);
    let ink = given.theme.foreground;
    assert_eq!(
        grids(&list),
        [(
            &CellGrid {
                origin: BOUNDS.origin,
                size: TERMINAL_FONT.size,
                rows: vec![
                    CellRow {
                        row: 0,
                        cells: vec![Cell::new(0, 'a', ink), Cell::new(1, 'b', ink)],
                    },
                    CellRow {
                        row: 2,
                        cells: vec![Cell::new(1, 'c', ink)],
                    },
                ],
                fills: Vec::new(),
            },
            Some(place)
        )]
    );
    assert_eq!(place, BOUNDS, "a tab's one pane is the whole main area");
}

// A on the left; on the right, B over C.
#[test]
fn each_pane_of_the_tab_in_front_draws_its_own_frame_in_its_own_place() {
    let mut given = given();
    split(&mut given, Axis::Across);
    split(&mut given, Axis::Down);
    let places = places(&given);
    for ((pane, _), name) in places.iter().zip(["A", "B", "C"]) {
        given.frames.insert(*pane, frame(40, 10, &[name]));
    }
    let list = drawn(&given);
    let grids = grids(&list);
    assert_eq!(grids.len(), 3, "one grid a pane");
    for (((_, place), name), (grid, clip)) in places.iter().zip(["A", "B", "C"]).zip(&grids) {
        assert_eq!(grid.origin, place.origin, "{name}");
        assert_eq!(*clip, Some(*place), "{name}");
        assert_eq!(written(grid), [(0, name.to_owned())]);
    }
    assert_eq!(
        places.iter().map(|(_, place)| *place).collect::<Vec<_>>(),
        [
            Rect::new(230.0, 34.0, 500.0, 614.0),
            Rect::new(744.0, 34.0, 500.0, 300.0),
            Rect::new(744.0, 348.0, 500.0, 300.0),
        ]
    );
}

#[test]
fn only_the_panes_of_the_tab_in_front_are_drawn() {
    let mut given = given_tabs(2, 0);
    let in_front = places(&given)[0].0;
    given.tabs.select_tab(1);
    let behind = places(&given)[0].0;
    given.tabs.select_tab(0);
    given.frames.insert(in_front, frame(10, 2, &["front"]));
    given.frames.insert(behind, frame(10, 2, &["behind"]));
    let list = drawn(&given);
    let grids = grids(&list);
    assert_eq!(grids.len(), 1);
    assert_eq!(written(grids[0].0), [(0, "front".to_owned())]);
}

#[test]
fn no_cell_is_drawn_past_the_screens_own_size() {
    let mut given = given();
    let pane = places(&given)[0].0;
    given
        .frames
        .insert(pane, frame(3, 2, &["abcde", "fghij", "klmno"]));
    let list = drawn(&given);
    assert_eq!(
        written(grids(&list)[0].0),
        [(0, "abc".to_owned()), (1, "fgh".to_owned())]
    );
}

#[test]
fn a_frame_with_nothing_on_it_is_still_its_panes_one_grid_with_no_rows() {
    let mut given = given();
    let pane = places(&given)[0].0;
    given.frames.insert(pane, frame(80, 24, &["", "   ", ""]));
    let list = drawn(&given);
    let grids = grids(&list);
    assert_eq!(grids.len(), 1);
    assert_eq!(grids[0].0.rows, []);
}

#[test]
fn every_cell_has_the_weight_and_the_slant_of_the_terminals_font() {
    let mut given = given();
    let pane = places(&given)[0].0;
    given.frames.insert(pane, frame(80, 24, &["ab"]));
    let bold_italic = Font {
        size: 11.0,
        weight: Weight::Bold,
        slant: Slant::Italic,
        ..TERMINAL_FONT
    };
    let list = drawn_with(Context {
        terminal: bold_italic,
        ..given.context(None)
    });
    let grids = grids(&list);
    let grid = grids[0].0;
    assert!((grid.size - 11.0).abs() < f32::EPSILON, "{}", grid.size);
    let ink = given.theme.foreground;
    assert_eq!(
        grid.rows[0].cells,
        [
            Cell::new(0, 'a', ink).bold().italic(),
            Cell::new(1, 'b', ink).bold().italic(),
        ]
    );
}

// Under the lines: the outline of the pane in focus runs along the
// pane's own edge, and is not to be covered by its text.
#[test]
fn the_grids_are_drawn_over_the_background_and_under_the_lines() {
    let mut given = given();
    split(&mut given, Axis::Across);
    for (pane, _) in places(&given) {
        given.frames.insert(pane, frame(40, 10, &["a"]));
    }
    let list = drawn(&given);
    let kinds: Vec<&str> = list
        .items()
        .iter()
        .map(|item| match item {
            Item::Rect { .. } => "rect",
            Item::CellGrid(_) => "grid",
            Item::Text(_) | Item::Icon { .. } => "other",
        })
        .collect();
    assert_eq!(
        kinds,
        [
            "rect", "grid", "grid", "rect", "rect", "rect", "rect", "rect"
        ]
    );
}

// A view draws what it is handed. Whoever keeps the frames says so
// if a pane should have had one (`Frames`): a view, built for one
// draw, could only say it at every draw.
#[test]
fn a_pane_there_is_no_frame_for_is_left_empty_and_the_view_says_nothing() {
    let mut given = given();
    split(&mut given, Axis::Across);
    let framed = places(&given)[0];
    given.frames.insert(framed.0, frame(40, 10, &["a"]));
    let (list, lines) = logged(|| drawn(&given));
    assert_eq!(lines, []);
    let grids = grids(&list);
    assert_eq!(grids.len(), 1, "the other pane's");
    assert_eq!(grids[0].1, Some(framed.1));
    assert_eq!(
        list.rects().next(),
        Some((BOUNDS, given.theme.background)),
        "the background is drawn all the same"
    );
    assert_eq!(list.rects().count(), 6, "and the lines");
}

// A shell is never told it has no columns or no rows.
#[test]
fn a_pane_in_a_room_smaller_than_a_cell_holds_one_column_and_one_row() {
    let given = given();
    let sizes = |room: Rect| {
        given.tabs.current_tab().map_or_default(|tab| {
            MainArea::grid_sizes(tab, room, CELL)
                .into_iter()
                .map(|(_, size)| (size.columns, size.rows))
                .collect::<Vec<_>>()
        })
    };
    assert_eq!(sizes(Rect::new(230.0, 34.0, 7.0, 15.0)), [(1, 1)]);
    assert_eq!(sizes(Rect::new(230.0, 34.0, 0.0, 0.0)), [(1, 1)]);
    assert_eq!(sizes(Rect::new(230.0, 34.0, 100.0, 15.0)), [(12, 1)]);
    assert_eq!(sizes(Rect::new(230.0, 34.0, 7.0, 100.0)), [(1, 6)]);
}

// The whole pane's room, in whole cells: 1014 by 614 holds 126
// columns of 8 and 38 rows of 16, and a half 500 wide holds 62.
#[test]
fn each_pane_holds_the_whole_cells_of_its_whole_place() {
    let mut given = given();
    let sizes = |of: &Given, cell: CellSize| {
        of.tabs.current_tab().map_or_default(|tab| {
            MainArea::grid_sizes(tab, BOUNDS, cell)
                .into_iter()
                .map(|(_, size)| (size.columns, size.rows))
                .collect::<Vec<_>>()
        })
    };
    assert_eq!(sizes(&given, CELL), [(126, 38)]);
    split(&mut given, Axis::Across);
    split(&mut given, Axis::Down);
    assert_eq!(sizes(&given, CELL), [(62, 38), (62, 18), (62, 18)]);
    let larger = CellSize {
        width: 10.0,
        height: 22.0,
    };
    assert_eq!(sizes(&given, larger), [(50, 27), (50, 13), (50, 13)]);
    let ids = |of: &Given| {
        of.tabs.current_tab().map_or_default(|tab| {
            MainArea::grid_sizes(tab, BOUNDS, CELL)
                .into_iter()
                .map(|(pane, _)| pane)
                .collect::<Vec<_>>()
        })
    };
    assert_eq!(
        ids(&given),
        places(&given)
            .into_iter()
            .map(|(pane, _)| pane)
            .collect::<Vec<_>>(),
        "in the order the panes lie"
    );
}
