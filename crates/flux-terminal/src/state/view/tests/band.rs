//! The empty band among the rows: at the tail it is over them all, so
//! the last of the output sits on the input box; scrolled, it moves
//! down with them, so a notch moves everything one row and nothing
//! jumps.

use super::heading::{NO_PROMPT, row_text, run};
use super::*;
use flux_types::{Gap, StickyHeader};

/// The rows as they are seen, top to bottom: the band's blank.
fn seen(grid: &TerminalGrid) -> Vec<String> {
    (0..grid.rows)
        .map(|row| {
            grid.gap
                .grid_row(row)
                .map_or_else(String::new, |at| row_text(grid, at))
        })
        .collect()
}

/// Three blocks of output, then `clear` run at a prompt Flux heads,
/// as macOS sends it, and the next prompt up: on 8 rows.
fn cleared() -> TerminalState {
    cleared_after("x\r\ny\r\nz")
}

/// [`cleared`], each block's output `out`.
fn cleared_after(out: &str) -> TerminalState {
    let mut state = TerminalState::new(30, 8, 100, ResolvedTheme::default());
    for i in 0..3 {
        run(&mut state, "/tmp", &format!("echo {i}"), out, 0);
    }
    state.feed(NO_PROMPT);
    state.submitted("clear");
    state.feed(b"clear\r\n\x1b]133;C\x1b\\\x1b[3J\x1b[H\x1b[2J\x1b]133;D;0\x1b\\");
    state.feed(NO_PROMPT);
    state
}

/// After a clear the kept `clear` block sits on the input box under
/// the band, its heading with it; one notch up moves all of it down a
/// row. At the top comes the last row of the block before, under its
/// header's command, pinned. Wrong build: the band dropped once
/// scrolled, and the block leapt to the top.
#[test]
fn a_notch_moves_the_view_down_one_row_band_and_all() {
    let mut state = cleared();
    let tail = state.grid_snapshot();
    let tail_seen = seen(&tail);
    state.scroll_lines(1);
    let up = seen(&state.grid_snapshot());
    assert_eq!(
        (tail_seen[7].as_str(), tail.headings.len()),
        ("clear", 1),
        "the kept block, headed, on the box: {tail_seen:?}"
    );
    assert_eq!(up[0], "echo 2", "{up:?}");
    assert_eq!(up[1..], tail_seen[..7], "the rest one row down");
}

/// With nothing above the band (all the history is in view already)
/// there is nothing to scroll to: a notch leaves the view as it was.
/// Here a program wiped the screen without pushing it into the
/// history, which kept the rows it had pushed already. Wrong build:
/// the notch was taken, and the rows leapt to the top.
#[test]
fn with_nothing_above_the_band_a_notch_moves_nothing() {
    let mut state = TerminalState::new(30, 8, 100, ResolvedTheme::default());
    for i in 0..10 {
        state.feed(format!("l{i}\r\n").as_bytes());
    }
    state.feed(b"\x1b[H\x1b[J");
    state.feed(NO_PROMPT);
    let tail = state.grid_snapshot();
    state.scroll_lines(1);
    let up = state.grid_snapshot();
    assert_eq!(
        (seen(&tail).last().cloned(), tail.history_size),
        (Some("l2".to_string()), 0),
        "the history on the box, none left to scroll"
    );
    assert_eq!(
        (state.display_offset(), seen(&up), up.sticky_header),
        (0, seen(&tail), None)
    );
}

/// A pinned header goes on the view's top rows, over the band: with
/// one row over it, the band pushes the heading out as the next
/// block's header would, and the command alone is pinned; with two,
/// both are. Here a command cleared the screen as it ran (a `watch`),
/// so the band is inside its own output. Wrong build: both pinned at
/// once, the command's row drawn under the band.
#[test]
fn the_band_pushes_a_pinned_header_out_as_a_header_does() {
    let mut state = TerminalState::new(30, 8, 100, ResolvedTheme::default());
    let output: Vec<String> = (0..10).map(|i| i.to_string()).collect();
    let output = format!("{}\r\n\x1b[H\x1b[2Ja", output.join("\r\n"));
    run(&mut state, "/tmp", "watch", &output, 0);
    state.feed(NO_PROMPT);
    let mut pinned = Vec::new();
    for _ in 0..2 {
        state.scroll_lines(1);
        let grid = state.grid_snapshot();
        let rows = grid.sticky_header.as_ref().map(StickyHeader::rows);
        pinned.push((grid.gap.at, rows, row_text(&grid, 0)));
    }
    let row = |at, rows, text: &str| (at, Some(rows), text.to_string());
    assert_eq!(pinned, [row(1, 1, "watch"), row(2, 2, "")]);
}

/// What zle does when the window's size changes: it draws its prompt's
/// last line again, the marks with it.
const PROMPT_AGAIN: &[u8] = b"\r\x1b]133;A\x1b\\\x1b]133;B\x1b\\";

/// A change of width moves every row, and nothing was cleared: the
/// view stays one with its history, at the tail and scrolled, with no
/// band. A line before the first prompt (a login's) keeps the floor
/// off every block's header. Wrong build: the floor put at the
/// screen's top, a band of the prompt's two rows over the output, and
/// scrolled, in the middle of it.
#[test]
fn a_change_of_width_leaves_no_band() {
    let mut state = TerminalState::new(30, 8, 100, ResolvedTheme::default());
    state.feed(b"Last login: today\r\n");
    for i in 0..3 {
        let out = format!("a line of output number {i}\r\nand more of it");
        run(&mut state, "/tmp", &format!("echo {i}"), &out, 0);
    }
    state.feed(NO_PROMPT);
    assert!(state.resize(20, 8));
    state.feed(PROMPT_AGAIN);
    let tail = state.grid_snapshot().gap;
    state.scroll_lines(3);
    let up = state.grid_snapshot().gap;
    assert_eq!((tail, up), (Gap::NONE, Gap::NONE));
}

/// After a clear, a change of width keeps the cleared screen cleared
/// and the kept `clear` block on the input box, its heading with it:
/// the floor goes back onto the block, which the old output, wrapped
/// onto more rows, has moved down. Wrong builds: the floor at the
/// screen's top, the block left above it, out of view; the floor left
/// on its old row, now in the old output.
#[test]
fn a_clears_floor_follows_its_block_through_a_change_of_width() {
    let mut state = cleared_after("twenty-five chars of text\r\nz");
    assert!(state.resize(20, 8));
    state.feed(PROMPT_AGAIN);
    let tail = state.grid_snapshot();
    let tail_seen = seen(&tail);
    let shown: Vec<&str> = tail_seen
        .iter()
        .map(String::as_str)
        .filter(|row| !row.is_empty())
        .collect();
    assert_eq!(
        (shown, tail.headings.len()),
        (vec!["clear"], 1),
        "{tail_seen:?}"
    );
}

/// A running program that printed lines and moved the cursor up over
/// them (a progress display) has its last line on the box: what is
/// under the cursor shows. Wrong build: only a line with text and a
/// background of its own counted, so the cursor's line went on the box
/// and the lines under it were hidden.
#[test]
fn output_under_the_cursor_stays_on_the_box() {
    let mut state = TerminalState::new(20, 8, 100, ResolvedTheme::default());
    state.feed(NO_PROMPT);
    state.submitted("run");
    state.feed(b"run\r\n\x1b]133;C\x1b\\a\r\nb\r\nc\r\nd\x1b[2A");
    let grid = state.grid_snapshot();
    let foot = crate::state::tests::foot_row(&grid).map(|row| row_text(&grid, row));
    assert_eq!(foot.as_deref(), Some("d"));
}
