//! One block's header, dressed on a grid by hand: the tint, the bold
//! echo, and the label of how the command ended.

use std::time::Duration;

use log::Level;

use super::*;
use crate::spans::{AbsRow, Span};
use flux_testlog::{at, logged};

/// A blank screen four rows high with three rows of history above
/// it, so the row at the top of the view is absolute row 3.
const TOP: AbsRow = 3;

fn blank_screen(cols: usize) -> TerminalState {
    let mut state = TerminalState::new(cols, 4, 100, ResolvedTheme::default());
    state.feed(b"\r\n\r\n\r\n\r\n\r\n\r\n");
    assert_eq!(state.tracker.abs(state.term.grid().history_size(), 0), TOP);
    state
}

/// A block that begins on absolute row `start` with a header of
/// `header` rows, and ended with `exit` after `millis`.
fn block(start: AbsRow, header: i64, exit: Option<i32>, millis: Option<u64>) -> Span {
    Span {
        prompt_start: start,
        prompt_end: None,
        output_start: Some(start + header),
        end: exit.map(|_| start + header + 1),
        exit_code: exit,
        started_at: None,
        duration: millis.map(Duration::from_millis),
    }
}

/// The rows of `grid` as text, trailing blanks trimmed.
fn rows_of(grid: &TerminalGrid) -> Vec<String> {
    (0..grid.rows)
        .map(|row| {
            let text: String = (0..grid.cols)
                .map(|col| grid.get(row, col).character)
                .collect();
            text.trim_end().to_string()
        })
        .collect()
}

/// The (row, col) of every cell of `grid` for which `is` holds.
fn cells_where(grid: &TerminalGrid, is: impl Fn(&CellData) -> bool) -> Vec<(usize, usize)> {
    (0..grid.rows)
        .flat_map(|row| (0..grid.cols).map(move |col| (row, col)))
        .filter(|&(row, col)| is(grid.get(row, col)))
        .collect()
}

/// The rows of a blank screen `cols` wide after `before` is written
/// on the block's first row and the block's header is dressed, and
/// how many errors that logged.
fn labelled(cols: usize, before: &str, span: &Span) -> (Vec<String>, usize) {
    let mut state = blank_screen(cols);
    let row = num::usize_from_i64(span.prompt_start - TOP);
    state.feed(format!("\x1b[{};1H{before}", row + 1).as_bytes());
    let mut grid = state.snapshot_viewport();
    let ((), log) = logged(|| state.decorate_header(&mut grid, span, TOP, span.header_end()));
    (rows_of(&grid), at(&log, Level::Error).len())
}

/// The label sits at the right end of the header's first row, one
/// blank cell after it and then the two cells kept for the dots, if
/// all of that space and the cell before the label are blank and none
/// is half of a wide character (told by the flag: the second half of
/// one reads as a blank), and the row is in view; a command that went
/// well and was not timed has none. A pane too narrow for the label
/// and those three cells has none.
#[test]
fn the_label_of_how_a_block_ended_is_at_the_right_edge_where_there_is_room() {
    // (columns, the block's first row, the column of that row's text
    //  and the text, exit code, milliseconds, the row's text after)
    let cases = [
        (
            20,
            3,
            (0, "$ ls"),
            Some(3),
            Some(1_500),
            "$ ls   ✘ 3 · 1.5s",
        ),
        (20, 3, (0, "$ ls"), Some(3), None, "$ ls          ✘ 3"),
        (
            20,
            3,
            (0, "$ ls"),
            Some(0),
            Some(1_500),
            "$ ls         1.5s",
        ),
        (20, 3, (0, "$ ls"), Some(0), None, "$ ls"),
        (20, 3, (0, "$ ls"), None, None, "$ ls"),
        (20, 5, (0, ""), Some(0), Some(1_500), "             1.5s"),
        (20, 6, (0, ""), Some(0), Some(7), "              7ms"),
        (20, 3, (11, "x"), Some(0), Some(1_500), "           x 1.5s"),
        (20, 3, (12, "x"), Some(0), Some(1_500), "            x"),
        (20, 3, (14, "x"), Some(0), Some(1_500), "              x"),
        (20, 3, (17, "x"), Some(0), Some(1_500), "                 x"),
        (
            20,
            3,
            (18, "x"),
            Some(0),
            Some(1_500),
            "                  x",
        ),
        (
            20,
            3,
            (19, "x"),
            Some(0),
            Some(1_500),
            "                   x",
        ),
        (20, 3, (11, "日"), Some(0), Some(1_500), "           日"),
        (7, 3, (0, ""), Some(0), Some(1_500), "1.5s"),
        (6, 3, (0, ""), Some(0), Some(1_500), ""),
    ];
    for (cols, start, (col, text), exit, millis, after) in cases {
        let mut wanted = vec![String::new(); 4];
        wanted[num::usize_from_i64(start - TOP)] = after.to_string();
        let before = format!("{:col$}{text}", "");
        assert_eq!(
            labelled(cols, &before, &block(start, 1, exit, millis)),
            (wanted, 0),
            "{cols} {start} {before:?} {exit:?} {millis:?}"
        );
    }
}

/// A header whose first row is above the view gets no label: the row
/// at the top of the view is not its first.
#[test]
fn a_header_that_begins_above_the_view_has_no_label() {
    let state = blank_screen(20);
    let mut grid = state.snapshot_viewport();
    let span = block(TOP - 1, 3, Some(2), Some(1_500));
    let ((), log) = logged(|| state.decorate_header(&mut grid, &span, TOP, span.header_end()));
    assert_eq!(rows_of(&grid), vec![String::new(); 4]);
    assert_eq!(at(&log, Level::Error), Vec::<&str>::new());
    let failed = ResolvedTheme::default().block_failed;
    let tinted: Vec<(usize, usize)> = (0..2)
        .flat_map(|row| (0..20).map(move |col| (row, col)))
        .collect();
    assert_eq!(cells_where(&grid, |cell| cell.bg == failed), tinted);
}

/// A failed command's label is red and bold; a duration alone is dim
/// and as plain as the row it is on. Each cell of the label keeps
/// the background it had, whatever the cell beside the label has.
#[test]
fn the_failed_label_is_red_and_bold_and_a_duration_alone_is_dim() {
    let theme = ResolvedTheme::default();
    let own = CellData {
        bg: Color::from_rgb(200, 0, 0),
        flags: CellFlags::ITALIC,
        ..CellData::default()
    };
    let mut seen = Vec::new();
    // (exit code, the label's first column, its length)
    for (exit, first, length) in [(2, 7, 10), (0, 13, 4)] {
        let state = blank_screen(20);
        let mut grid = state.snapshot_viewport();
        grid.set(0, first - 1, own);
        let span = block(TOP, 1, Some(exit), Some(1_500));
        state.decorate_header(&mut grid, &span, TOP, span.header_end());
        let dress: Vec<(Color, Color, CellFlags)> = (first..first + length)
            .map(|col| grid.get(0, col))
            .map(|cell| (cell.fg, cell.bg, cell.flags))
            .collect();
        let alike = dress.windows(2).all(|pair| pair[0] == pair[1]);
        seen.push((
            dress.first().copied(),
            alike,
            *grid.get(0, first - 1) == own,
        ));
    }
    let failed = (theme.ansi(1), theme.block_failed, CellFlags::BOLD);
    let went_well = (theme.ansi(8), theme.block_header, CellFlags::empty());
    assert_eq!(
        seen,
        [(Some(failed), true, true), (Some(went_well), true, true)]
    );
}

/// The cells of a screen six wide from `first` (row, col) to the end
/// of the row before `end`, in reading order.
fn cells_from(first: (usize, usize), end: usize) -> Vec<(usize, usize)> {
    (first.0..end)
        .flat_map(|row| (0..6).map(move |col| (row, col)))
        .filter(|&place| place >= first)
        .collect()
}

/// The header's rows in view are tinted (red-tinted if it failed)
/// but for a cell with a background of its own, and bold from where
/// the prompt ended to the header's last row. Rows of the header
/// outside the view are not reached for.
#[test]
fn the_rows_of_a_header_in_view_are_tinted_and_its_echo_is_bold() {
    let theme = ResolvedTheme::default();
    // (first row, rows of header, the prompt's end, exit code, rows
    //  tinted, the first bold cell and the row after the last)
    let cases = [
        (2, 3, Some((3, 2)), 0, 0..2, Some(((0, 2), 2))),
        (2, 3, Some((3, 2)), 1, 0..2, Some(((0, 2), 2))),
        (4, 2, Some((5, 4)), 0, 1..3, Some(((2, 4), 3))),
        (5, 1, None, 0, 2..3, None),
        (4, 90, Some((4, 1)), 0, 1..4, Some(((1, 1), 4))),
        (0, 3, Some((0, 2)), 0, 0..0, None),
        (7, 2, Some((7, 2)), 0, 0..0, None),
    ];
    let own = Color::from_rgb(200, 0, 0);
    for (start, header, prompt_end, exit, tinted, bold) in cases {
        let tint = if exit == 0 {
            theme.block_header
        } else {
            theme.block_failed
        };
        let state = blank_screen(6);
        let mut grid = state.snapshot_viewport();
        let mut cell = *grid.get(1, 4);
        cell.bg = own;
        grid.set(1, 4, cell);
        let span = Span {
            prompt_end,
            ..block(start, header, Some(exit), None)
        };
        let ((), log) = logged(|| state.decorate_header(&mut grid, &span, TOP, span.header_end()));
        let seen = (
            cells_where(&grid, |cell| cell.bg == tint),
            cells_where(&grid, |cell| cell.flags.contains(CellFlags::BOLD)),
            (grid.get(1, 4).bg, at(&log, Level::Error).len()),
        );
        let mut tinted = cells_from((tinted.start, 0), tinted.end);
        tinted.retain(|&place| place != (1, 4));
        let bold = bold.map_or_else(Vec::new, |(first, end)| cells_from(first, end));
        assert_eq!(seen, (tinted, bold, (own, 0)), "{start} {header}");
    }
}
