use flux_cells::{Ansi, Cell as Written, CellKind, Cursor, CursorShape, Mark, Row, Underline};
use flux_color::Color;
use flux_drawlist::{CellGrid, DrawList, Fill, FillKind, Item, LineStyle};
use flux_font::CellSize;
use flux_math::{GridSize, Padding, Rect};
use flux_mux::{Axis, PaneId, Tab};
use flux_paneframe::PaneFrame;
use flux_testscene::{CELL, Given, TERMINAL_FONT, WithCell, given};
use flux_views::{Context, MainArea, TerminalStyle, View as _};

use crate::helpers::AsContext as _;

// Below the title bar, beside a sidebar 230 points wide.
const BOUNDS: Rect = Rect::new(230.0, 34.0, 1014.0, 614.0);

const SCREEN: GridSize = GridSize {
    columns: 80,
    rows: 24,
};

const SHAPES: [CursorShape; 3] = [CursorShape::Block, CursorShape::Underline, CursorShape::Bar];

// A cursor's lines in the made-up cell, 16 points tall: 0.12 of
// that is under the 2 points a line is at least, and a border is a
// point.
const FOOT: FillKind = FillKind::Foot { thickness: 2.0 };
const LEFT_EDGE: FillKind = FillKind::LeftEdge { thickness: 2.0 };
const BORDER: FillKind = FillKind::Border { thickness: 1.0 };

fn frame(lines: &[&str], cursor: Cursor) -> PaneFrame {
    PaneFrame::new(SCREEN, lines.iter().map(|line| Row::from(*line)).collect()).with_cursor(cursor)
}

fn panes(given: &Given) -> Vec<(PaneId, Rect)> {
    given
        .tabs
        .current_tab()
        .map_or_default(|tab| tab.places(BOUNDS))
}

// One pane, with the keys, showing `frame`.
fn showing(frame: PaneFrame) -> Given {
    let mut given = given();
    let (pane, _) = panes(&given)[0];
    given.frames.insert(pane, frame);
    given
}

fn drawn_with(context: Context<'_>) -> DrawList {
    let mut list = DrawList::new();
    MainArea::new(Padding::NONE).draw(BOUNDS, context, &mut list);
    list
}

// Each grid drawn with the rect it shows inside, in the panes'
// order.
fn grids(list: &DrawList) -> Vec<(CellGrid, Option<Rect>)> {
    list.clipped()
        .filter_map(|(item, clip)| match item {
            Item::CellGrid(grid) => Some((grid.clone(), clip)),
            Item::Rect { .. } | Item::Shadow { .. } | Item::Text(_) | Item::Icon { .. } => None,
        })
        .collect()
}

// The fills of the one pane's grid.
fn fills(given: &Given) -> Vec<Fill> {
    fills_with(given.context(None))
}

fn fills_with(context: Context<'_>) -> Vec<Fill> {
    let grids = grids(&drawn_with(context));
    assert_eq!(grids.len(), 1, "one pane, one grid");
    grids[0].0.fills.clone()
}

fn with_style(given: &Given, cursor: CursorShape) -> Context<'_> {
    Context {
        terminal: TerminalStyle::new(TERMINAL_FONT).with_cursor(cursor),
        ..given.context(None)
    }
}

fn block(given: &Given, column: u16, row: u16) -> Fill {
    Fill::new(row, column..column + 1, given.theme.ui.cursor)
}

// `fill`, a block's, as a cursor of `shape` where it is typed at.
fn in_shape(fill: Fill, shape: CursorShape) -> Fill {
    match shape {
        CursorShape::Block => fill,
        CursorShape::Underline => fill.of_kind(FOOT).over_text(),
        CursorShape::Bar => fill.of_kind(LEFT_EDGE).over_text(),
    }
}

#[test]
fn a_cursor_is_one_fill_of_the_grid_on_its_own_cell_in_the_theme_s_cursor_color() {
    let mut given = showing(frame(&["$ ls"], Cursor::at(2, 0)));
    given.theme.ui.cursor = Color::from_rgb(9, 99, 199);
    assert_eq!(
        fills(&given),
        [Fill::new(0, 2..3, Color::from_rgb(9, 99, 199))]
    );
    assert_eq!(fills(&given)[0].kind, FillKind::Whole);
}

// A row holds only the cells a program wrote: past the last of
// them there is no cell, and the cursor is drawn all the same.
#[test]
fn a_cursor_past_the_last_character_of_its_row_is_drawn() {
    let given = showing(frame(&["$ ls"], Cursor::at(4, 0)));
    assert_eq!(fills(&given), [block(&given, 4, 0)]);
    let far = showing(frame(&["$ ls"], Cursor::at(79, 0)));
    assert_eq!(fills(&far), [block(&far, 79, 0)]);
}

#[test]
fn a_cursor_on_a_row_nothing_is_written_on_is_drawn() {
    let empty = showing(frame(&["$ ls", ""], Cursor::at(0, 1)));
    assert_eq!(fills(&empty), [block(&empty, 0, 1)]);
    let below_the_last_row_held = showing(frame(&["$ ls"], Cursor::at(7, 23)));
    assert_eq!(
        fills(&below_the_last_row_held),
        [block(&below_the_last_row_held, 7, 23)]
    );
    let nothing_at_all = showing(frame(&[], Cursor::at(0, 0)));
    assert_eq!(fills(&nothing_at_all), [block(&nothing_at_all, 0, 0)]);
}

#[test]
fn a_cursor_its_program_hid_is_not_drawn_and_its_cell_is_as_any_other() {
    let given = showing(frame(&["$ ls"], Cursor::at(2, 0).hidden()));
    assert_eq!(fills(&given), []);
    let ink = given.theme.foreground;
    let grids = grids(&drawn_with(given.context(None)));
    assert!(
        grids[0].0.rows[0]
            .cells
            .iter()
            .all(|cell| cell.color == ink),
        "no character is drawn as under a cursor"
    );
}

#[test]
fn a_frame_with_no_cursor_draws_none() {
    let rows = vec![Row::from("no shell could be started")];
    let given = showing(PaneFrame::new(SCREEN, rows));
    assert_eq!(fills(&given), []);
}

#[test]
fn a_cursor_past_the_screen_s_own_size_is_not_drawn() {
    for off in [Cursor::at(80, 0), Cursor::at(0, 24), Cursor::at(999, 999)] {
        let given = showing(frame(&["$ ls"], off));
        assert_eq!(fills(&given), [], "{off:?}");
    }
}

// `[cursor] style`, where the program asked for nothing.
#[test]
fn the_settings_shape_is_drawn_where_the_program_asked_for_none() {
    let given = showing(frame(&["$ ls"], Cursor::at(4, 0)));
    for shape in SHAPES {
        assert_eq!(
            fills_with(with_style(&given, shape)),
            [in_shape(block(&given, 4, 0), shape)],
            "{shape:?}"
        );
    }
}

// `CSI n SP q`: vim asks for a bar while text is put in.
#[test]
fn the_shape_a_program_asked_for_is_drawn_whatever_the_settings_say() {
    for settings in SHAPES {
        for asked in SHAPES {
            let given = showing(frame(&["$ ls"], Cursor::at(4, 0).asking(asked)));
            assert_eq!(
                fills_with(with_style(&given, settings)),
                [in_shape(block(&given, 4, 0), asked)],
                "{asked:?} asked for, {settings:?} in the settings"
            );
        }
    }
}

// A block changes its character's color and is under it. A line does
// not, and is over it: on a full block, which leaves none of its
// cell clear, a line under it would not be seen.
#[test]
fn a_block_is_under_its_character_and_an_underline_a_bar_and_a_border_are_over_it() {
    let given = showing(frame(&["█"], Cursor::at(0, 0)));
    let over_text = |context: Context<'_>| fills_with(context)[0].over_text;
    for (shape, over) in [
        (CursorShape::Block, false),
        (CursorShape::Underline, true),
        (CursorShape::Bar, true),
    ] {
        assert_eq!(over_text(with_style(&given, shape)), over, "{shape:?}");
        let not_typed_at = Context {
            has_keyboard: None,
            cursor_is_on: true,
            ..with_style(&given, shape)
        };
        assert!(over_text(not_typed_at), "a border, for {shape:?}");
    }
}

// `[cursor] blink`: whoever reads the clock says which half of a turn a
// draw is in.
#[test]
fn in_the_off_half_of_a_blink_the_pane_typed_at_has_no_cursor_and_a_border_stays() {
    let given = showing(frame(&["$ ls"], Cursor::at(4, 0)));
    let off = Context {
        cursor_is_on: false,
        ..given.context(None)
    };
    assert_eq!(fills_with(off), []);
    let not_typed_at = Context {
        has_keyboard: None,
        ..off
    };
    assert_eq!(fills_with(not_typed_at)[0].kind, BORDER);
}

// How thick a line is, is the view's to say, in points: 0.12 of the
// cell's height, the old Flux's underline, and 2 points at least,
// its two pixels at a scale of 1. A bar is as thick as an
// underline, and a border a point whatever the cell.
#[test]
fn a_cursor_s_line_grows_with_the_cell_and_is_never_under_two_points() {
    for (tall, line) in [
        (16.0, 2.0),
        (17.0, 2.04),
        (30.0, 3.6),
        (50.0, 6.0),
        (4.0, 2.0),
    ] {
        let measure = WithCell(CellSize {
            width: 8.0,
            height: tall,
        });
        let kind_of = |asked: CursorShape, has_keyboard: bool| {
            let given = showing(frame(&["$ ls"], Cursor::at(4, 0).asking(asked)));
            let with_it = given.context(None);
            let context = Context {
                text: &measure,
                has_keyboard: with_it.has_keyboard.filter(|_| has_keyboard),
                ..with_it
            };
            fills_with(context)[0].kind
        };
        let thickness = |kind: FillKind| match kind {
            FillKind::Foot { thickness }
            | FillKind::LeftEdge { thickness }
            | FillKind::Border { thickness }
            | FillKind::UnderText { thickness, .. }
            | FillKind::ThroughText { thickness } => thickness,
            FillKind::Whole => panic!("a block has no line"),
        };
        let underline = kind_of(CursorShape::Underline, true);
        let bar = kind_of(CursorShape::Bar, true);
        assert!(matches!(underline, FillKind::Foot { .. }), "{underline:?}");
        assert!(matches!(bar, FillKind::LeftEdge { .. }), "{bar:?}");
        assert!(
            (thickness(underline) - line).abs() < 0.001,
            "a cell {tall} points tall: {underline:?}"
        );
        assert!((thickness(bar) - line).abs() < 0.001, "{bar:?}");
        assert_eq!(kind_of(CursorShape::Bar, false), BORDER, "{tall}");
    }
}

// Two panes side by side: the split gave the one on the right the
// focus.
fn two_panes() -> (Given, [PaneId; 2]) {
    let mut given = given();
    MainArea::split(Axis::Across, BOUNDS, CELL, &mut given.tabs)
        .unwrap_or_else(|error| panic!("{error}"));
    let panes = panes(&given);
    let (left, right) = (panes[0].0, panes[1].0);
    given
        .frames
        .insert(left, frame(&["left"], Cursor::at(1, 0)));
    given
        .frames
        .insert(right, frame(&["right"], Cursor::at(2, 0)));
    (given, [left, right])
}

fn kinds(context: Context<'_>) -> Vec<Vec<FillKind>> {
    grids(&drawn_with(context))
        .iter()
        .map(|(grid, _)| grid.fills.iter().map(|fill| fill.kind).collect())
        .collect()
}

#[test]
fn only_the_pane_typing_goes_to_draws_its_cursor_solid_and_the_other_draws_a_border() {
    let (given, [left, right]) = two_panes();
    assert_eq!(given.tabs.current_tab().map(Tab::focus), Some(right));
    assert_eq!(kinds(given.context(None)), [[BORDER], [FillKind::Whole]]);
    let the_left_has_it = Context {
        has_keyboard: Some(left),
        cursor_is_on: true,
        ..given.context(None)
    };
    assert_eq!(kinds(the_left_has_it), [[FillKind::Whole], [BORDER]]);
}

// The sidebar's search has the keys, or the window has not the
// keyboard: which of the two is not a view's to know.
#[test]
fn while_no_pane_has_the_keyboard_every_pane_draws_a_border() {
    let (given, _) = two_panes();
    let nobody = Context {
        has_keyboard: None,
        cursor_is_on: true,
        ..given.context(None)
    };
    assert_eq!(kinds(nobody), [[BORDER], [BORDER]]);
}

#[test]
fn a_border_is_drawn_for_every_shape_asked_for_and_for_every_shape_of_the_settings() {
    for settings in SHAPES {
        for asked in SHAPES {
            let given = showing(frame(&["$ ls"], Cursor::at(4, 0).asking(asked)));
            let without = Context {
                has_keyboard: None,
                cursor_is_on: true,
                ..with_style(&given, settings)
            };
            assert_eq!(
                fills_with(without),
                [block(&given, 4, 0).of_kind(BORDER).over_text()]
            );
        }
    }
}

// The colors of row 0's cells, by column.
fn inks(context: Context<'_>) -> Vec<(u16, Color)> {
    grids(&drawn_with(context))[0].0.rows[0]
        .cells
        .iter()
        .map(|cell| (cell.column, cell.color))
        .collect()
}

// The old Flux's rule: the theme's `cursor_text`, which is its
// background unless the theme says otherwise.
#[test]
fn the_character_under_a_block_is_drawn_in_the_color_that_shows_on_it() {
    let mut given = showing(frame(&["ls"], Cursor::at(1, 0)));
    given.theme.ui.cursor_text = Color::from_rgb(1, 2, 3);
    let ink = given.theme.foreground;
    assert_eq!(
        inks(given.context(None)),
        [(0, ink), (1, Color::from_rgb(1, 2, 3))]
    );
}

#[test]
fn the_character_at_an_underline_a_bar_or_a_border_keeps_its_own_color() {
    let given = showing(frame(&["ls"], Cursor::at(1, 0)));
    let ink = given.theme.foreground;
    for shape in [CursorShape::Underline, CursorShape::Bar] {
        assert_eq!(
            inks(with_style(&given, shape)),
            [(0, ink), (1, ink)],
            "{shape:?}"
        );
    }
    let without_the_keys = Context {
        has_keyboard: None,
        cursor_is_on: true,
        ..given.context(None)
    };
    assert_eq!(inks(without_the_keys), [(0, ink), (1, ink)]);
}

// A red letter on a blue bar, under the block: the bar is one fill
// from end to end, the cursor is added after it and so is drawn
// over it, and the letter is no longer red.
#[test]
fn a_block_is_over_what_is_behind_its_cell_and_its_character_is_not_in_the_cell_s_own_color() {
    let cell = |character: char| {
        Written::new(character)
            .with_foreground(Ansi::Red.color())
            .with_background(Ansi::Blue.color())
    };
    let row = Row::new(vec![cell('a'), cell('b'), cell('c')]);
    let given = showing(PaneFrame::new(SCREEN, vec![row]).with_cursor(Cursor::at(1, 0)));
    let (red, blue) = (given.theme.indexed(1), given.theme.indexed(4));
    assert_eq!(
        fills(&given),
        [Fill::new(0, 0..3, blue), block(&given, 1, 0)]
    );
    assert_eq!(
        inks(given.context(None)),
        [(0, red), (1, given.theme.ui.cursor_text), (2, red)]
    );
}

// Three cells underlined in red, each with its own kind of line,
// the middle one a gap under the block, and a letter struck
// through: a line is one fill of its cells, over the text and a
// point thick in this cell, in the text's color; under the block
// it is in the color that shows on the block, as the letter there
// is.
#[test]
fn a_program_s_lines_under_its_text_and_through_it_are_fills_over_the_text_in_its_color() {
    let asked = Ansi::Red.color();
    let row = Row::new(vec![
        Written::new('a')
            .with_foreground(asked)
            .with_underline(Underline::Single),
        Written::BLANK
            .with_foreground(asked)
            .with_underline(Underline::Curly),
        Written::new('b')
            .with_foreground(asked)
            .with_underline(Underline::Double),
        Written::new('c'),
        Written::new('d').with(Mark::Struck),
    ]);
    let given = showing(PaneFrame::new(SCREEN, vec![row]).with_cursor(Cursor::at(1, 0)));
    let (red, on_the_block) = (given.theme.indexed(1), given.theme.ui.cursor_text);
    let under = |columns: std::ops::Range<u16>, color, style| {
        Fill::new(0, columns, color)
            .of_kind(FillKind::UnderText {
                thickness: 1.0,
                style,
            })
            .over_text()
    };
    let through = Fill::new(0, 4..5, given.theme.foreground)
        .of_kind(FillKind::ThroughText { thickness: 1.0 })
        .over_text();
    assert_eq!(
        fills(&given),
        [
            under(0..1, red, LineStyle::Solid),
            under(1..2, on_the_block, LineStyle::Curly),
            under(2..3, red, LineStyle::Double),
            through,
            block(&given, 1, 0),
        ]
    );
}

#[test]
fn a_block_on_a_cell_with_no_character_draws_no_character() {
    let given = showing(frame(&["a b"], Cursor::at(1, 0)));
    let ink = given.theme.foreground;
    assert_eq!(inks(given.context(None)), [(0, ink), (2, ink)]);
    assert_eq!(fills(&given), [block(&given, 1, 0)]);
}

// The cursor is a fill of the pane's own grid, which shows only
// inside the pane: on the last column of a pane that cuts that
// column, it is cut with it.
#[test]
fn the_cursor_is_in_its_pane_s_grid_and_so_is_shown_only_inside_the_pane() {
    let (mut given, [left, _]) = two_panes();
    given
        .frames
        .insert(left, frame(&["left"], Cursor::at(79, 23)));
    let places = panes(&given);
    let grids = grids(&drawn_with(given.context(None)));
    for ((grid, clip), (_, place)) in grids.iter().zip(&places) {
        assert_eq!(*clip, Some(*place));
        assert_eq!(
            grid.fills.len(),
            1,
            "its cursor, and nothing of the other's"
        );
    }
    assert_eq!(grids[0].0.fills[0].columns, 79..80);
    assert!(
        grids[0].0.origin.x + 80.0 * CELL.width > places[0].1.right(),
        "column 79 is past the pane's right edge, where the clip cuts it"
    );
    let cursors_drawn_as_rects = drawn_with(given.context(None))
        .items()
        .iter()
        .filter(|item| matches!(item, Item::Rect { color, .. } if *color == given.theme.ui.cursor))
        .count();
    assert_eq!(cursors_drawn_as_rects, 0, "never a rect of the view's");
}

const CUT: u16 = 4;
const LAST: u16 = 79;

// `a世x`, `世` in columns 1 and 2; `本` in column 4, whose second cell
// was erased; and `語` in the last column, which has no room for one.
fn wide_row() -> Row {
    let wide = |character| Written::new(character).of_kind(CellKind::Wide);
    let mut cells = vec![Written::BLANK; usize::from(SCREEN.columns)];
    cells[0] = Written::new('a');
    cells[1] = wide('世');
    cells[2] = Written::BLANK.of_kind(CellKind::WideSpacer);
    cells[3] = Written::new('x');
    cells[usize::from(CUT)] = wide('本');
    cells[usize::from(LAST)] = wide('語');
    Row::new(cells)
}

fn on_the_wide_row(column: u16) -> Given {
    showing(PaneFrame::new(SCREEN, vec![wide_row()]).with_cursor(Cursor::at(column, 0)))
}

#[test]
fn a_cursor_on_either_cell_of_a_wide_character_is_on_both_in_every_shape() {
    for (column, columns) in [
        (0, 0..1),
        (1, 1..3),
        (2, 1..3),
        (3, 3..4),
        (CUT, 4..5),
        (5, 5..6),
        (LAST, 79..80),
    ] {
        let given = on_the_wide_row(column);
        let block = Fill::new(0, columns, given.theme.ui.cursor);
        for shape in SHAPES {
            assert_eq!(
                fills_with(with_style(&given, shape)),
                [in_shape(block.clone(), shape)],
                "{shape:?} on column {column}"
            );
        }
        let without_the_keyboard = Context {
            has_keyboard: None,
            cursor_is_on: true,
            ..given.context(None)
        };
        assert_eq!(
            fills_with(without_the_keyboard),
            [block.of_kind(BORDER).over_text()],
            "a border on column {column}"
        );
    }
}

// The blank a screen leaves in a row's last column, where a wide
// character did not fit, is nobody's second cell: not even that of a
// cut character before it.
#[test]
fn a_cursor_on_the_blank_at_a_wrapped_row_s_edge_is_one_cell() {
    let mut cells = vec![Written::new('a'); usize::from(LAST)];
    cells[usize::from(LAST) - 1] = Written::new('本').of_kind(CellKind::Wide);
    cells.push(Written::BLANK.of_kind(CellKind::EdgeSpacer));
    let row = Row::new(cells).wrapping();
    for column in [LAST - 1, LAST] {
        let cursor = Cursor::at(column, 0);
        let given = showing(PaneFrame::new(SCREEN, vec![row.clone()]).with_cursor(cursor));
        assert_eq!(fills(&given), [block(&given, column, 0)]);
    }
}

#[test]
fn a_wide_character_under_a_block_is_in_the_color_that_shows_on_it_from_either_cell() {
    for (column, under) in [(0, 0), (1, 1), (2, 1), (3, 3), (CUT, CUT), (LAST, LAST)] {
        let given = on_the_wide_row(column);
        let (ink, on_it) = (given.theme.foreground, given.theme.ui.cursor_text);
        let wanted = [0, 1, 3, CUT, LAST].map(|at| (at, if at == under { on_it } else { ink }));
        assert_eq!(inks(given.context(None)), wanted, "on column {column}");
    }
}

#[test]
fn a_wide_character_is_kept_to_its_two_cells_and_a_cut_one_to_its_one() {
    let given = on_the_wide_row(0);
    let within: Vec<_> = grids(&drawn_with(given.context(None)))[0].0.rows[0]
        .cells
        .iter()
        .map(|cell| (cell.column, cell.within))
        .collect();
    assert_eq!(
        within,
        [
            (0, None),
            (1, Some(2)),
            (3, None),
            (CUT, Some(1)),
            (LAST, Some(1))
        ]
    );
}

#[test]
fn a_background_behind_both_cells_of_a_wide_character_is_one_fill_under_its_cursor() {
    let on_blue = |cell: Written| cell.with_background(Ansi::Blue.color());
    let row = Row::new(vec![
        on_blue(Written::new('世').of_kind(CellKind::Wide)),
        on_blue(Written::BLANK.of_kind(CellKind::WideSpacer)),
    ]);
    let given = showing(PaneFrame::new(SCREEN, vec![row]).with_cursor(Cursor::at(1, 0)));
    assert_eq!(
        fills(&given),
        [
            Fill::new(0, 0..2, given.theme.indexed(4)),
            Fill::new(0, 0..2, given.theme.ui.cursor)
        ]
    );
}
