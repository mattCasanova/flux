//! What the blocks add to a whole snapshot: how a duration is said,
//! the tint of the selected block, and the header pinned to the top.

use std::time::Duration;

use flux_types::Color;
use log::Level;

use super::*;
use crate::state::view::format_duration;
use flux_testlog::{at, logged};

#[test]
fn a_duration_is_said_in_the_unit_that_fits_it() {
    let cases = [
        (0, "0ms"),
        (999, "999ms"),
        (1_000, "1.0s"),
        (1_240, "1.2s"),
        (1_249, "1.2s"),
        (1_250, "1.3s"),
        (59_900, "59.9s"),
        (59_949, "59.9s"),
        // To the nearest tenth this is a minute, and is said as one.
        (59_950, "1m00s"),
        (59_999, "1m00s"),
        (60_000, "1m00s"),
        (60_999, "1m00s"),
        (83_000, "1m23s"),
        (119_999, "1m59s"),
        (3_725_000, "62m05s"),
    ];
    for (millis, text) in cases {
        assert_eq!(format_duration(Duration::from_millis(millis)), text);
    }
}

/// A theme whose colors blend to numbers a float holds exactly.
fn theme_that_blends_exactly() -> ResolvedTheme {
    let plain = ResolvedTheme::default();
    ResolvedTheme {
        background: Color::new(0.5, 1.0, 0.25, 1.0),
        block_header: Color::new(0.25, 0.5, 1.0, 1.0),
        ui: flux_types::UiColors {
            block_selected: Color::new(1.0, 0.5, 0.25, 0.25),
            ..plain.ui
        },
        ..plain
    }
}

/// The background of the last cell of each row of `grid`.
fn row_backgrounds(grid: &TerminalGrid) -> Vec<Color> {
    (0..grid.rows)
        .map(|row| grid.get(row, grid.cols - 1).bg)
        .collect()
}

/// Every row of the selected block, header and output, is tinted
/// with the selection's color at its strength, over whatever the row
/// had; the rows of other blocks are not. Scrolled, the tint moves
/// with the rows.
#[test]
fn the_rows_of_the_selected_block_are_tinted_and_no_others() {
    let theme = theme_that_blends_exactly();
    let (plain, header) = (theme.background, theme.block_header);
    // A quarter of the selection's color over three quarters of the row's.
    let over_plain = Color::new(0.625, 0.875, 0.25, 1.0);
    let over_header = Color::new(0.4375, 0.5, 0.8125, 1.0);
    let mut state = TerminalState::new(20, 8, 100, theme);
    for i in 0..10 {
        state.feed(format!("j{i}\r\n").as_bytes());
    }
    cycle(&mut state, "$ ", "one", &["a", "b"], 0);
    cycle(&mut state, "$ ", "two", &["c"], 0);
    state.feed(A);
    state.feed(b"$ ");
    state.feed(B);
    // The view: j7 j8 j9, `one` and its two rows, `two` and its row.
    let grid = state.grid_snapshot();
    assert_eq!(TerminalState::grid_row_text(&grid, 4), "a");
    assert!(state.select_block_at_row(4));
    let (at_tail, log) = logged(|| row_backgrounds(&state.grid_snapshot()));
    assert_eq!(
        at_tail,
        [
            plain,
            plain,
            plain,
            over_header,
            over_plain,
            over_plain,
            header,
            plain
        ]
    );
    assert_eq!(at(&log, Level::Error), Vec::<&str>::new());
    state.scroll_lines(3);
    assert_eq!(
        row_backgrounds(&state.grid_snapshot()),
        [
            plain,
            plain,
            plain,
            plain,
            plain,
            plain,
            over_header,
            over_plain
        ]
    );
}

/// A selected block that is still running is tinted down to the
/// bottom of the view; once its header has scrolled off, the whole
/// view is its rows.
#[test]
fn a_selected_block_still_running_is_tinted_to_the_bottom_of_the_view() {
    let theme = theme_that_blends_exactly();
    let (plain, over_plain) = (theme.background, Color::new(0.625, 0.875, 0.25, 1.0));
    let over_header = Color::new(0.4375, 0.5, 0.8125, 1.0);
    let mut state = TerminalState::new(20, 8, 100, theme);
    for i in 0..10 {
        state.feed(format!("j{i}\r\n").as_bytes());
    }
    state.feed(A);
    state.feed(b"$ ");
    state.feed(B);
    state.feed(b"run\r\n");
    state.feed(C);
    state.feed(b"x\r\n");
    // The view: j5 .. j9, the header, `x`, the cursor's blank row.
    assert!(state.select_block_at_row(6));
    assert_eq!(
        row_backgrounds(&state.grid_snapshot()),
        [
            plain,
            plain,
            plain,
            plain,
            plain,
            over_header,
            over_plain,
            over_plain
        ]
    );
    for i in 0..20 {
        state.feed(format!("y{i}\r\n").as_bytes());
    }
    let (rows, log) = logged(|| row_backgrounds(&state.grid_snapshot()));
    assert_eq!(rows, [over_plain; 8]);
    assert_eq!(at(&log, Level::Error), Vec::<&str>::new());
}
