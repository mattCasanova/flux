//! Blocks by row: which block a clicked row is in, where stepping
//! to a block leaves the view, and a block's output.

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
        state.submitted(&format!("cmd{i}"));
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

/// What the three ways to reach a block by row or by step say, from
/// `ten_blocks` scrolled up 50 rows (block 3's header is then on
/// row 3), and where the view is left.
type Reached = (Option<Rerun>, bool, bool, usize, bool);

fn reach(state: &mut TerminalState) -> Reached {
    (
        state.block_to_rerun_at_row(3),
        state.select_block_at_row(3),
        state.select_block_step(1),
        state.display_offset(),
        state.has_block_selection(),
    )
}

/// With the blocks switched off, and under a full-screen program,
/// there is no block to read, select or step to; the view stays
/// where it was.
#[test]
fn no_block_is_reached_with_blocks_off_or_under_a_full_screen_program() {
    let mut on = ten_blocks_scrolled(50);
    // The step moves the selection from block 3 to block 4, which
    // is in view already.
    let cmd3 = Rerun::Line {
        line: "cmd3".to_string(),
        folder: None,
    };
    assert_eq!(reach(&mut on), (Some(cmd3), true, true, 50, true));
    assert_eq!(on.selected_block, Some(40));

    let mut off = ten_blocks_scrolled(50);
    off.set_blocks_enabled(false);
    assert_eq!(reach(&mut off), (None, false, false, 50, false));

    let mut alt = ten_blocks_scrolled(50);
    alt.feed(b"\x1b[?1049h");
    assert_eq!(reach(&mut alt), (None, false, false, 0, false));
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
        (0, 0, 76),  // the first block: the top of the history, the tail showing its last row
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

/// Each row of a header, a two-line prompt's included, names the
/// block by the row it starts on, and an output row names none.
/// Another block's header names that block. So two presses can be
/// told to be on one header. Wrong builds: a header told by the row
/// pressed (its two rows differ); an output row taken as its block's
/// header.
#[test]
fn each_row_of_a_header_names_its_block() {
    let mut state = TerminalState::new(80, 24, 100, ResolvedTheme::default());
    cycle(&mut state, "/proj\r\n$ ", "make", &["built"], 0);
    cycle(&mut state, "$ ", "ls", &["a"], 0);
    state.feed(A);
    state.feed(b"$ ");
    state.feed(B);
    let grid = state.grid_snapshot();
    let found: Vec<(String, Option<AbsRow>)> = (0..grid.rows)
        .map(|row| {
            // The row's text, less a duration drawn at its end.
            let text = TerminalState::grid_row_text(&grid, row);
            let text = text.split("  ").next().unwrap().to_string();
            (text, state.header_at_row(row))
        })
        .filter(|(text, _)| !text.is_empty())
        .collect();
    let want = [
        ("/proj", Some(0)),
        ("$ make", Some(0)),
        ("built", None),
        ("$ ls", Some(3)),
        ("a", None),
    ];
    let want: Vec<(String, Option<AbsRow>)> =
        want.into_iter().map(|(t, r)| (t.into(), r)).collect();
    assert_eq!(found, want);
}
