//! Blocks by row: which block a clicked row is in, where stepping
//! and scrolling to a block leave the view, and a block's output.

use super::*;

/// Ten blocks of ten rows each (a header and nine lines of output),
/// then an idle prompt: 101 rows on a 24-row screen, so 77 rows of
/// history. Block `i` starts on absolute row `10 * i`, which is grid
/// line `10 * i - 77`.
fn ten_blocks() -> TerminalState {
    let mut state = TerminalState::new(80, 24, 1000, ResolvedTheme::default());
    for i in 0..10 {
        let lines: Vec<String> = (0..9).map(|n| format!("out{i} {n}")).collect();
        let lines: Vec<&str> = lines.iter().map(String::as_str).collect();
        cycle(&mut state, "$ ", &format!("cmd{i}"), &lines, 0);
    }
    state.feed(A);
    state.feed(b"$ ");
    state.feed(B);
    state
}

/// `ten_blocks`, scrolled `offset` rows up from the tail.
fn ten_blocks_scrolled(offset: i32) -> TerminalState {
    let mut state = ten_blocks();
    state.scroll_lines(offset);
    state
}

/// The first row of the block whose number is written on a row of
/// the screen (`$ cmd3`, `out3 7`), if the row has one.
fn block_written_on(text: &str) -> Option<AbsRow> {
    let digit = text.chars().find(char::is_ascii_digit)?;
    Some(AbsRow::from(digit.to_digit(10)?) * 10)
}

/// A click selects the block that is drawn on the clicked row: any
/// row of it, header or output, at the tail (where the idle prompt
/// is pulled off the bottom and every row sits lower) and scrolled
/// up. A block's last row is its own; the row after is the next
/// block's. A row with no block selects nothing.
#[test]
fn a_click_selects_the_block_drawn_on_the_clicked_row() {
    for offset in [0, 30, 77] {
        let mut state = ten_blocks_scrolled(offset);
        let grid = state.grid_snapshot();
        let mut blocks_seen = 0;
        for row in 0..grid.rows {
            let want = block_written_on(&TerminalState::grid_row_text(&grid, row));
            blocks_seen += usize::from(want.is_some());
            state.clear_block_selection();
            let hit = state.select_block_at_row(row);
            assert_eq!(
                (hit, state.has_block_selection(), state.selected_block),
                (want.is_some(), want.is_some(), want),
                "row {row}, scrolled {offset}"
            );
        }
        assert!(blocks_seen >= 23, "scrolled {offset}: {blocks_seen} rows");
    }
}

/// What the four ways to reach a block by row or by step say, from
/// `ten_blocks` scrolled up 50 rows (block 3's header is then on
/// row 3), and where the view is left.
type Reached = (Option<String>, bool, bool, bool, usize, bool);

fn reach(state: &mut TerminalState) -> Reached {
    (
        state.block_command_at_row(3),
        state.select_block_at_row(3),
        state.scroll_to_block(1),
        state.select_block_step(1),
        state.display_offset(),
        state.has_block_selection(),
    )
}

/// With the blocks switched off, and under a full-screen program,
/// there is no block to read, select, scroll to or step to; the
/// view stays where it was.
#[test]
fn no_block_is_reached_with_blocks_off_or_under_a_full_screen_program() {
    let mut on = ten_blocks_scrolled(50);
    // Scrolling to the next block puts block 3 on top (47 rows up);
    // the step then moves the selection from block 3 to block 4.
    assert_eq!(
        reach(&mut on),
        (Some("cmd3".to_string()), true, true, true, 47, true)
    );
    assert_eq!(on.selected_block, Some(40));

    let mut off = ten_blocks_scrolled(50);
    off.set_blocks_enabled(false);
    assert_eq!(reach(&mut off), (None, false, false, false, 50, false));

    let mut alt = ten_blocks_scrolled(50);
    alt.feed(b"\x1b[?1049h");
    assert_eq!(reach(&mut alt), (None, false, false, false, 0, false));
}

/// A block already on screen is left where it is, on the top row
/// and on the bottom row alike; one above or below the view (the
/// row just under the view is below it) is brought to the top row,
/// or as near as the tail allows.
#[test]
fn a_block_is_scrolled_to_only_when_it_is_out_of_view() {
    // (rows scrolled up, block, rows scrolled up afterwards)
    let cases = [
        (10, 7, 10), // line -7, view -10..14: in view
        (27, 5, 27), // line -27: the top row
        (4, 5, 27),  // line -27, view -4..20: above
        (0, 0, 77),  // the first block: the top of the history
        (50, 8, 0),  // line 3, view -50..-26: below; the tail
        (31, 7, 7),  // line -7, view -31..-7: the row under the view
        (30, 7, 30), // line -7, view -30..-6: the bottom row
    ];
    for (offset, block, want) in cases {
        let mut state = ten_blocks_scrolled(offset);
        state.ensure_block_visible(AbsRow::from(block) * 10);
        assert_eq!(
            state.display_offset(),
            want,
            "block {block} from {offset} rows up"
        );
    }
}

/// Scrolling to the previous or next block puts the nearest header
/// strictly above or below the top row on the top row. The idle
/// prompt is no block; at either end nothing moves.
#[test]
fn scrolling_to_a_block_puts_the_nearest_header_on_the_top_row() {
    // (rows scrolled up, step, moved, rows scrolled up afterwards)
    let cases = [
        (50, 1, true, 47),   // top row is abs 27: next header is 30
        (50, -1, true, 57),  // and the previous one is 20
        (47, 1, true, 37),   // on a header: the one after it
        (47, -1, true, 57),  // and the one before it
        (77, -1, false, 77), // nothing above the first block
        (0, 1, true, 0),     // headers on the last screen: the tail
        (0, -1, true, 7),    // abs 70 is the nearest above abs 77
    ];
    for (offset, step, moved, want) in cases {
        let mut state = ten_blocks_scrolled(offset);
        assert_eq!(
            (state.scroll_to_block(step), state.display_offset()),
            (moved, want),
            "step {step} from {offset} rows up"
        );
    }
    // With every header above the top row, there is no next one.
    let mut state = TerminalState::new(80, 4, 1000, ResolvedTheme::default());
    cycle(&mut state, "$ ", "ls", &["a", "b", "c", "d", "e"], 0);
    state.feed(A);
    state.feed(B);
    assert_eq!(
        (state.scroll_to_block(1), state.display_offset()),
        (false, 0)
    );
}

/// The last finished block's output is its rows of output and no
/// others: all of them when they are up in the history, one row
/// when there is one, and nothing (not the prompt drawn where the
/// output would be) when the command printed nothing.
#[test]
fn the_last_output_is_the_rows_the_command_printed() {
    let nine: Vec<String> = (0..9).map(|n| format!("out9 {n}")).collect();
    assert_eq!(ten_blocks().last_block_output(), Some(nine.join("\n")));

    let mut one = at_prompt(80, 1000);
    one.feed(b"echo only\r\n");
    one.feed(C);
    one.feed(b"only\r\n");
    one.feed(&d(0));
    one.feed(A);
    one.feed(b"$ ");
    one.feed(B);
    assert_eq!(one.last_block_output().as_deref(), Some("only"));

    let mut silent = at_prompt(80, 1000);
    silent.feed(b"true\r\n");
    silent.feed(C);
    silent.feed(&d(0));
    silent.feed(A);
    silent.feed(b"$ ");
    silent.feed(B);
    assert_eq!(silent.last_block_output(), None);
}
