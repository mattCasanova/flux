use flux_blocks::Scrollback;
use flux_cells::{Ansi, Cell as Written, CellColor, Cursor, Mark, Row};
use flux_color::Color;
use flux_drawlist::{Cell as Drawn, CellGrid, CellRow, CellText, DrawList, Fill, Item};
use flux_font::{CellSize, Font, Slant, Weight};
use flux_math::{GridSize, Padding, Point, Rect, RowPart, RowsTall};
use flux_mux::{Axis, PaneId};
use flux_paneframe::PaneFrame;
use flux_testlog::logged;
use flux_testscene::{CELL, Given, TERMINAL_FONT, given, given_tabs};
use flux_views::{Context, MainArea, TerminalStyle, View};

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
            Item::Rect { .. } | Item::Shadow { .. } | Item::Text(_) | Item::Icon { .. } => None,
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
                        cells: vec![Drawn::new(0, 'a', ink), Drawn::new(1, 'b', ink)],
                    },
                    CellRow {
                        row: 2,
                        cells: vec![Drawn::new(1, 'c', ink)],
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
        terminal: TerminalStyle::new(bold_italic),
        ..given.context(None)
    });
    let grids = grids(&list);
    let grid = grids[0].0;
    assert!((grid.size - 11.0).abs() < f32::EPSILON, "{}", grid.size);
    let ink = given.theme.foreground;
    assert_eq!(
        grid.rows[0].cells,
        [
            Drawn::new(0, 'a', ink).bold().italic(),
            Drawn::new(1, 'b', ink).bold().italic(),
        ]
    );
}

const RED: CellColor = Ansi::Red.color();
const BLUE: CellColor = Ansi::Blue.color();
const ORANGE: CellColor = CellColor::Rgb {
    red: 255,
    green: 128,
    blue: 0,
};

// The one grid drawn for a screen of 20 columns and 4 rows holding
// these rows.
fn grid_of(given: &mut Given, rows: Vec<Vec<Written>>) -> CellGrid {
    grid_with(given, rows, true)
}

fn grid_with(given: &mut Given, rows: Vec<Vec<Written>>, bold_is_bright: bool) -> CellGrid {
    let pane = places(given)[0].0;
    let size = GridSize {
        columns: 20,
        rows: 4,
    };
    let rows = rows.into_iter().map(Row::new).collect();
    given.frames.insert(pane, PaneFrame::new(size, rows));
    let list = drawn_with(Context {
        terminal: TerminalStyle::new(TERMINAL_FONT).with_bold_is_bright(bold_is_bright),
        ..given.context(None)
    });
    let grids = grids(&list);
    assert_eq!(grids.len(), 1);
    grids[0].0.clone()
}

fn bar(length: usize, color: CellColor) -> Vec<Written> {
    vec![Written::BLANK.with_background(color); length]
}

#[test]
fn a_cell_is_drawn_in_the_color_its_program_asked_for_as_the_theme_has_it() {
    let mut given = given();
    let theme = given.theme.clone();
    let grid = grid_of(
        &mut given,
        vec![vec![
            Written::new('a').with_foreground(RED),
            Written::new('b').with_foreground(CellColor::Indexed(1)),
            Written::new('c').with_foreground(Ansi::BrightGreen.color()),
            Written::new('d').with_foreground(ORANGE),
            Written::new('e').with_foreground(CellColor::Indexed(196)),
            Written::new('f'),
        ]],
    );
    assert_eq!(
        grid.rows,
        [CellRow {
            row: 0,
            cells: vec![
                Drawn::new(0, 'a', theme.ansi[1]),
                Drawn::new(1, 'b', theme.ansi[1]),
                Drawn::new(2, 'c', theme.ansi[10]),
                Drawn::new(3, 'd', Color::from_rgb(255, 128, 0)),
                Drawn::new(4, 'e', Color::from_rgb(255, 0, 0)),
                Drawn::new(5, 'f', theme.foreground),
            ],
        }]
    );
    assert_eq!(grid.fills, [], "none has a background of its own");
}

#[test]
fn a_run_of_cells_with_one_background_is_one_fill_with_text_in_it_or_none() {
    let mut given = given();
    let theme = given.theme.clone();
    let mut row = vec![
        Written::new('a').with_background(RED),
        Written::new('b').with_background(RED),
    ];
    row.extend(bar(18, RED));
    let grid = grid_of(&mut given, vec![row]);
    assert_eq!(grid.fills, [Fill::new(0, 0..20, theme.ansi[1])]);
    assert_eq!(written(&grid), [(0, "ab".to_owned())]);
}

#[test]
fn backgrounds_side_by_side_are_one_fill_where_they_are_the_same_and_two_where_they_differ() {
    let mut given = given();
    let theme = given.theme.clone();
    let mut row = bar(2, RED);
    row.extend(bar(2, BLUE));
    row.push(Written::BLANK);
    row.extend(bar(1, BLUE));
    row.extend(bar(1, CellColor::Indexed(4)));
    row.extend(bar(1, ORANGE));
    let grid = grid_of(&mut given, vec![row]);
    assert_eq!(
        grid.fills,
        [
            Fill::new(0, 0..2, theme.ansi[1]),
            Fill::new(0, 2..4, theme.ansi[4]),
            Fill::new(0, 5..7, theme.ansi[4]),
            Fill::new(0, 7..8, Color::from_rgb(255, 128, 0)),
        ],
        "a gap parts two runs; blue by name and by number are one color"
    );
}

#[test]
fn a_blank_cell_with_a_background_adds_a_fill_and_no_character() {
    let mut given = given();
    let theme = given.theme.clone();
    let grid = grid_of(&mut given, vec![Vec::new(), bar(1, RED)]);
    assert_eq!(grid.rows, []);
    assert_eq!(grid.fills, [Fill::new(1, 0..1, theme.ansi[1])]);
}

#[test]
fn a_run_ends_with_its_row() {
    let mut given = given();
    let theme = given.theme.clone();
    let grid = grid_of(&mut given, vec![bar(20, RED), bar(3, RED), bar(1, BLUE)]);
    assert_eq!(
        grid.fills,
        [
            Fill::new(0, 0..20, theme.ansi[1]),
            Fill::new(1, 0..3, theme.ansi[1]),
            Fill::new(2, 0..1, theme.ansi[4]),
        ]
    );
}

#[test]
fn no_fill_is_drawn_past_the_screens_own_size() {
    let mut given = given();
    let theme = given.theme.clone();
    let rows = vec![bar(30, RED); 6];
    let grid = grid_of(&mut given, rows);
    let whole: Vec<Fill> = (0..4)
        .map(|row| Fill::new(row, 0..20, theme.ansi[1]))
        .collect();
    assert_eq!(grid.fills, whole);
}

// A status line in `less`: text with its colors swapped, on the
// default ones.
#[test]
fn swapped_cells_are_drawn_in_the_background_s_color_on_a_fill_of_the_text_s() {
    let mut given = given();
    let theme = given.theme.clone();
    let row = vec![
        Written::new(':').with(Mark::Inverse),
        Written::BLANK.with(Mark::Inverse),
        Written::new('x'),
    ];
    let grid = grid_of(&mut given, vec![row]);
    assert_eq!(grid.fills, [Fill::new(0, 0..2, theme.foreground)]);
    assert_eq!(
        grid.rows[0].cells,
        [
            Drawn::new(0, ':', theme.background),
            Drawn::new(2, 'x', theme.foreground),
        ]
    );
}

#[test]
fn hidden_text_draws_its_background_and_no_character() {
    let mut given = given();
    let theme = given.theme.clone();
    let row = vec![
        Written::new('p').with_background(BLUE).with(Mark::Hidden),
        Written::new('w').with(Mark::Hidden),
        Written::new('!'),
    ];
    let grid = grid_of(&mut given, vec![row]);
    assert_eq!(grid.fills, [Fill::new(0, 0..1, theme.ansi[4])]);
    assert_eq!(grid.rows[0].cells, [Drawn::new(2, '!', theme.foreground)]);
}

#[test]
fn dim_text_is_drawn_fainter_than_the_same_text_and_in_no_other_way() {
    let mut given = given();
    let theme = given.theme.clone();
    let row = vec![Written::new('a').with(Mark::Dim), Written::new('a')];
    let grid = grid_of(&mut given, vec![row]);
    let (dim, plain) = (&grid.rows[0].cells[0], &grid.rows[0].cells[1]);
    assert_eq!(plain.color, theme.foreground);
    let gap = |color: Color| {
        (color.r - theme.background.r).abs()
            + (color.g - theme.background.g).abs()
            + (color.b - theme.background.b).abs()
    };
    assert!(
        gap(dim.color) < gap(plain.color) * 0.7 && gap(dim.color) > gap(plain.color) * 0.6,
        "two thirds of the way from the background: {:?}",
        dim.color
    );
    assert_eq!((dim.weight, dim.slant), (plain.weight, plain.slant));
    assert_eq!(grid.fills, []);
}

#[test]
fn a_bold_or_an_italic_cell_is_drawn_so_whatever_the_terminals_font_is() {
    let mut given = given();
    let pane = places(&given)[0].0;
    let row = vec![
        Written::new('a'),
        Written::new('b').with(Mark::Bold),
        Written::new('c').with(Mark::Italic),
        Written::new('d').with(Mark::Bold).with(Mark::Italic),
    ];
    let size = GridSize {
        columns: 20,
        rows: 4,
    };
    given
        .frames
        .insert(pane, PaneFrame::new(size, vec![Row::new(row)]));
    let (ink, bold) = (given.theme.foreground, given.theme.ui.bold_text);
    let cells_in = |font: Font| {
        let list = drawn_with(Context {
            terminal: TerminalStyle::new(font).with_bold_is_bright(false),
            ..given.context(None)
        });
        grids(&list)[0].0.rows[0].cells.clone()
    };
    assert_eq!(
        cells_in(TERMINAL_FONT),
        [
            Drawn::new(0, 'a', ink),
            Drawn::new(1, 'b', bold).bold(),
            Drawn::new(2, 'c', ink).italic(),
            Drawn::new(3, 'd', bold).bold().italic(),
        ]
    );
    let italic = Font {
        slant: Slant::Italic,
        ..TERMINAL_FONT
    };
    assert_eq!(
        cells_in(italic),
        [
            Drawn::new(0, 'a', ink).italic(),
            Drawn::new(1, 'b', bold).bold(),
            Drawn::new(2, 'c', ink).italic(),
            Drawn::new(3, 'd', bold).bold().italic(),
        ],
        "a program's bold is upright on a screen of italics"
    );
}

#[test]
fn bold_text_takes_the_bright_one_of_its_color_only_where_the_settings_say_so() {
    let row = || {
        vec![vec![
            Written::new('a').with_foreground(RED).with(Mark::Bold),
        ]]
    };
    let mut given = given();
    let theme = given.theme.clone();
    let on = grid_with(&mut given, row(), true);
    assert_eq!(on.rows[0].cells, [Drawn::new(0, 'a', theme.ansi[9]).bold()]);
    let off = grid_with(&mut given, row(), false);
    assert_eq!(
        off.rows[0].cells,
        [Drawn::new(0, 'a', theme.ansi[1]).bold()]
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
            Item::Shadow { .. } => "shadow",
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
            MainArea::pane_sizes(tab, room, CELL)
                .into_iter()
                .map(|size| (size.grid.columns, size.grid.rows))
                .collect::<Vec<_>>()
        })
    };
    assert_eq!(sizes(Rect::new(230.0, 34.0, 7.0, 15.0)), [(1, 1)]);
    assert_eq!(sizes(Rect::new(230.0, 34.0, 0.0, 0.0)), [(1, 1)]);
    assert_eq!(sizes(Rect::new(230.0, 34.0, 100.0, 15.0)), [(12, 1)]);
    assert_eq!(sizes(Rect::new(230.0, 34.0, 7.0, 100.0)), [(1, 6)]);
}

// 614 points are 38 rows of 16 and 6 points, and a half 300 tall is 18
// and three quarters. A header is 22 points.
#[test]
fn each_pane_has_the_part_of_a_row_its_whole_place_has_over() {
    let mut given = given();
    let heights = |of: &Given, cell: CellSize| {
        of.tabs.current_tab().map_or_default(|tab| {
            MainArea::pane_sizes(tab, BOUNDS, cell)
                .into_iter()
                .map(|size| (size.heights.over.get(), size.heights.strip.get()))
                .collect::<Vec<_>>()
        })
    };
    assert_eq!(heights(&given, CELL), [(0.375, 1.375)]);
    split(&mut given, Axis::Down);
    assert_eq!(heights(&given, CELL), [(0.75, 1.375), (0.75, 1.375)]);
    let larger = CellSize {
        width: 10.0,
        height: 32.0,
    };
    assert_eq!(heights(&given, larger), [(0.375, 0.6875), (0.375, 0.6875)]);
}

#[test]
fn a_place_given_a_whole_row_it_is_short_of_has_no_part_over() {
    let given = given();
    let sizes = |room: Rect, height: f32| {
        let cell = CellSize { height, ..CELL };
        given.tabs.current_tab().map_or_default(|tab| {
            MainArea::pane_sizes(tab, room, cell)
                .into_iter()
                .map(|size| (size.grid.rows, size.heights.over.get()))
                .collect::<Vec<_>>()
        })
    };
    let short = Rect::new(230.0, 34.0, 100.0, 383.999);
    assert_eq!(sizes(short, 16.0), [(24, 0.0)], "a hair short of 24 rows");
    for tall in [15.0, 0.0] {
        assert_eq!(sizes(Rect::new(230.0, 34.0, 100.0, tall), 16.0), [(1, 0.0)]);
    }
}

// The whole pane's room, in whole cells: 1014 by 614 holds 126
// columns of 8 and 38 rows of 16, and a half 500 wide holds 62.
#[test]
fn each_pane_holds_the_whole_cells_of_its_whole_place() {
    let mut given = given();
    let sizes = |of: &Given, cell: CellSize| {
        of.tabs.current_tab().map_or_default(|tab| {
            MainArea::pane_sizes(tab, BOUNDS, cell)
                .into_iter()
                .map(|size| (size.grid.columns, size.grid.rows))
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
            MainArea::pane_sizes(tab, BOUNDS, CELL)
                .into_iter()
                .map(|size| size.pane)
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

// The made-up cell is 16 points tall: with half of the first row
// scrolled off, the grid starts 8 points above the pane.
#[test]
fn a_frame_between_two_rows_puts_its_grid_that_part_of_a_cell_above_the_pane_and_is_cut_to_it() {
    let mut given = given();
    let (pane, place) = places(&given)[0];
    let between = frame(80, 2, &["ab", "cd", "ef"]).with_scrolled_off(RowPart::new(0.5));
    given.frames.insert(pane, between);
    let list = drawn(&given);
    let all = grids(&list);
    let (grid, clip) = all[0];
    assert_eq!(
        grid.origin,
        Point::new(BOUNDS.origin.x, BOUNDS.origin.y - 8.0)
    );
    assert_eq!(clip, Some(place), "what is above the pane is cut off");
    assert_eq!(
        written(grid),
        [
            (0, "ab".to_owned()),
            (1, "cd".to_owned()),
            (2, "ef".to_owned())
        ],
        "one row more than the screen has, as a part of it is in view at the foot"
    );
}

#[test]
fn a_frame_at_a_whole_row_draws_no_row_past_its_screens_own_whatever_it_holds() {
    let mut given = given();
    let (pane, _) = places(&given)[0];
    given.frames.insert(pane, frame(80, 2, &["ab", "cd", "ef"]));
    let list = drawn(&given);
    let all = grids(&list);
    let (grid, _) = all[0];
    assert_eq!(grid.origin, BOUNDS.origin);
    assert_eq!(written(grid), [(0, "ab".to_owned()), (1, "cd".to_owned())]);
}

// The frame says the cursor's row among its own rows, and the row
// one more than the screen has is one of them between two rows.
#[test]
fn a_cursor_on_the_row_a_frame_between_two_rows_has_more_is_drawn_there() {
    let mut given = given();
    let (pane, _) = places(&given)[0];
    let between = frame(80, 2, &["ab", "cd", "ef"])
        .with_scrolled_off(RowPart::new(0.25))
        .with_cursor(Cursor::at(2, 2));
    given.frames.insert(pane, between.clone());
    let list = drawn(&given);
    let all = grids(&list);
    let (grid, _) = all[0];
    assert_eq!(grid.fills, [Fill::new(2, 2..3, given.theme.cursor)]);

    let whole = between.with_scrolled_off(RowPart::NONE);
    given.frames.insert(pane, whole);
    let at_a_row = drawn(&given);
    let (no_cursor, _) = grids(&at_a_row)[0];
    assert_eq!(
        no_cursor.fills,
        [],
        "a row past the screen's own is not drawn"
    );
}

// Strips of a row and a half, 24 points of the made-up cell's 16 a row:
// each is room between two grids, which begin where the frame has their
// first rows, and the cursor is on its row of its own grid.
#[test]
fn rows_under_a_strip_are_a_grid_of_their_own_as_far_down_as_the_frame_says() {
    let mut given = given();
    let (pane, place) = places(&given)[0];
    let tall = RowsTall::new(1.5);
    let mut kept = Scrollback::new(9);
    kept.start_prompt(0, None);
    kept.start_prompt(1, None);
    kept.start_prompt(2, None);
    let under = ["old", "> a", "> b", "c"].map(Row::from);
    let column = kept.column(&under, 80).with_strips(tall);
    let (rows, off, strips) = column
        .in_view(column.rest(RowsTall::of_rows(5)), RowsTall::of_rows(5))
        .into_parts();
    let size = GridSize {
        columns: 80,
        rows: 5,
    };
    let frame = PaneFrame::new(size, rows)
        .with_scrolled_off(off)
        .with_strips(strips, tall)
        .with_cursor(Cursor::at(1, 2));
    given.frames.insert(pane, frame.clone());
    let list = drawn(&given);
    let grids = grids(&list);
    let lie: Vec<(f32, Vec<(u16, String)>)> = grids
        .iter()
        .map(|(grid, _)| (grid.origin.y - place.origin.y, written(grid)))
        .collect();
    assert_eq!(
        lie,
        [
            (8.0, vec![(0, "> a".to_owned())]),
            (48.0, vec![(0, "> b".to_owned()), (1, "c".to_owned())]),
        ]
    );
    let room: Vec<f32> = frame
        .strips()
        .iter()
        .map(|strip| strip.top.get() * CELL.height)
        .collect();
    assert_eq!(room, [-16.0, 24.0], "the room left for each");
    assert!(grids.iter().all(|(_, clip)| *clip == Some(place)));
    assert_eq!(grids[0].0.fills, []);
    assert_eq!(grids[1].0.fills, [Fill::new(1, 1..2, given.theme.cursor)]);
}

// The old Flux's, and no color is made bright for it.
#[test]
fn a_line_typed_at_a_prompt_is_bold_in_its_own_color() {
    let mut given = given();
    let (pane, _) = places(&given)[0];
    let blue = Written::new('x').with_foreground(CellColor::Indexed(4));
    let rows = vec![Row::new(vec![blue]); 3];
    let size = GridSize {
        columns: 80,
        rows: 3,
    };
    let typed = PaneFrame::new(size, rows).with_typed(vec![0..1, 2..3]);
    given.frames.insert(pane, typed);
    let list = drawn(&given);
    let (grid, _) = grids(&list)[0];
    let cells: Vec<_> = grid.rows.iter().map(|row| &row.cells[0]).collect();
    let weights: Vec<Weight> = cells.iter().map(|cell| cell.weight).collect();
    assert_eq!(weights, [Weight::Bold, Weight::Regular, Weight::Bold]);
    assert!(cells.iter().all(|cell| cell.color == cells[1].color));
}
