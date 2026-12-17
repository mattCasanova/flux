//! A block held from outside, by a menu or the pointer: found again
//! while it is there, gone when its rows were rewritten or removed,
//! though another block start on the same row. Each test names the
//! wrong build it fails on.

use super::rerun::{prompt, ran};
use super::*;

/// The block whose first row on show begins with `first`, as the
/// pointer finds it on the last snapshot.
pub(super) fn block_on(state: &mut TerminalState, first: &str) -> BlockId {
    let grid = state.grid_snapshot();
    let row = (0..grid.rows)
        .find(|&row| TerminalState::grid_row_text(&grid, row).starts_with(first))
        .unwrap_or_else(|| panic!("no row begins with {first:?}"));
    state.block_at_row(row).expect("a block on that row")
}

/// The command `id` copies, if it is live.
fn command(state: &TerminalState, id: BlockId) -> Option<String> {
    state
        .block_text(id, BlockPart::Command)
        .map(|command| command.text)
}

/// Whether `id` is live, and the command it copies.
fn held(state: &TerminalState, id: BlockId) -> (bool, Option<String>) {
    (state.is_live(id), command(state, id))
}

/// The row the oldest block starts on now.
fn oldest_start(state: &TerminalState) -> Option<AbsRow> {
    state.debug_spans().first().map(|span| span.prompt_start)
}

/// Three blocks and a prompt on a screen of `rows`, the first block
/// on the top row with no history above it.
fn three_blocks(cols: usize, rows: usize) -> TerminalState {
    let mut state = TerminalState::new(cols, rows, 1000, ResolvedTheme::default());
    ran(&mut state, "echo one", &["one"]);
    ran(&mut state, "echo two", &["two"]);
    ran(&mut state, "echo three", &["three"]);
    prompt(&mut state);
    state
}

/// A block held is found again after output pushes it into the
/// history and the view is scrolled back to it. Wrong build: a block
/// held by the row it was shown on reads another block's command.
#[test]
fn a_block_held_is_found_again_after_scrolling() {
    let mut state = three_blocks(40, 8);
    let two = block_on(&mut state, "$ echo two");
    for i in 0..20 {
        ran(&mut state, &format!("echo {i}"), &["x"]);
    }
    state.scroll_lines(100);
    let shown = block_on(&mut state, "$ echo two");
    assert_eq!(
        (state.is_live(two), command(&state, two), shown),
        (true, Some("echo two".into()), two)
    );
}

/// A change of width re-anchors the blocks: one held before is gone
/// after, though the first block, found again, starts on its old row
/// (row 0). Wrong build: a block held by its row alone is live and
/// copies the block now there.
#[test]
fn a_block_held_across_a_width_change_is_gone() {
    let mut state = three_blocks(40, 24);
    let one = block_on(&mut state, "$ echo one");
    assert!(state.resize(30, 24));
    let again = block_on(&mut state, "$ echo one");
    assert_eq!(oldest_start(&state), Some(0), "the collision is built");
    assert_eq!(
        (held(&state, one), command(&state, again)),
        ((false, None), Some("echo one".into()))
    );
}

/// A reset (RIS) wipes the screen; the next block starts on the row
/// the first one did. Wrong build: a reset that does not count.
#[test]
fn a_block_held_across_a_reset_is_gone() {
    let mut state = three_blocks(40, 24);
    let one = block_on(&mut state, "$ echo one");
    state.feed(b"\x1bc");
    ran(&mut state, "echo four", &["four"]);
    prompt(&mut state);
    let four = block_on(&mut state, "$ echo four");
    assert_eq!(oldest_start(&state), Some(0), "the collision is built");
    assert_eq!(
        (held(&state, one), state.is_live(four)),
        ((false, None), true)
    );
}

/// More rows pushed off in one step than the history counts: the
/// blocks are dropped, and with the rows miscounted the next block
/// starts on the row of one held before. On a screen 1,100 rows high
/// with 10 of scrollback, a block on row 1,034 has the number a block
/// on the top row has after 2,200 rows go by in one step (1,024
/// counted). Wrong build: tracking lost that does not count.
#[test]
fn a_block_held_across_the_history_ceiling_is_gone() {
    let mut state = TerminalState::new(40, 1100, 10, ResolvedTheme::default());
    state.feed(&b"\r\n".repeat(1034));
    ran(&mut state, "echo low", &["low"]);
    prompt(&mut state);
    let low = block_on(&mut state, "$ echo low");
    let before = oldest_start(&state);
    state.feed(b"\x1b[1100S\x1b[1100S\x1b[H");
    ran(&mut state, "echo top", &["top"]);
    prompt(&mut state);
    let after = oldest_start(&state);
    assert_eq!(
        (before, after),
        (Some(1034), Some(1034)),
        "the collision is built"
    );
    assert_eq!(held(&state, low), (false, None));
}

/// The pane's own clear (Cmd+K) drops every block but the prompt.
/// Wrong build: a clear that does not count (with a block on the old
/// row, it would be taken for the one held).
#[test]
fn a_block_held_across_a_clear_is_gone() {
    let mut state = three_blocks(40, 24);
    let three = block_on(&mut state, "$ echo three");
    assert!(state.clear_to_prompt());
    assert_eq!(held(&state, three), (false, None));
}

/// The alternate screen in front: no block of the main screen is live
/// (its menu closes) and the pointer finds none. It ends at the same
/// width: the block held is live again. It ends at another width: the
/// blocks are found again, and the one held is gone. Wrong builds:
/// liveness that does not look at the screen in front; a re-anchoring
/// after the alternate screen that does not count.
#[test]
fn the_alternate_screen_hides_a_block_and_a_width_change_under_it_drops_it() {
    let mut state = three_blocks(40, 24);
    let two = block_on(&mut state, "$ echo two");
    state.feed(b"\x1b[?1049h");
    let under = (state.is_live(two), state.block_at_row(2));
    state.feed(b"\x1b[?1049l");
    let back = command(&state, two);
    state.feed(b"\x1b[?1049h");
    assert!(state.resize(30, 24));
    state.feed(b"\x1b[?1049l");
    let found = block_on(&mut state, "$ echo two");
    assert_eq!(
        (under, back, state.is_live(two), command(&state, found)),
        (
            (false, None),
            Some("echo two".into()),
            false,
            Some("echo two".into())
        )
    );
}

/// What leaves the blocks where they were keeps a block held: a
/// change of height alone, the history wiped (`CSI 3 J`, the block on
/// the screen), the screen wiped (`CSI 2 J`), the waiting prompt
/// drawn again in its place. Wrong build: any of them counted.
#[test]
fn what_leaves_the_blocks_in_place_keeps_a_block_held() {
    let steps: [fn(&mut TerminalState); 4] = [
        |state| assert!(state.resize(40, 30)),
        |state| state.feed(b"\x1b[3J"),
        |state| state.feed(b"\x1b[2J"),
        |state| {
            state.feed(b"\r\x1b[K");
            prompt(state);
        },
    ];
    for (i, step) in steps.into_iter().enumerate() {
        let mut state = three_blocks(40, 24);
        let two = block_on(&mut state, "$ echo two");
        step(&mut state);
        assert_eq!(command(&state, two), Some("echo two".into()), "step {i}");
    }
}

/// The scrollback's limit takes a block's first rows: it is still the
/// block held, and what is left of its output is copied, said to be
/// in part, and so is the whole of it with its line, which was kept.
/// Wrong builds: the limit counted as a rewrite; a part but for the
/// command taken as whole.
#[test]
fn a_block_that_lost_its_first_rows_is_still_held() {
    let mut state = TerminalState::new(40, 6, 10, ResolvedTheme::default());
    prompt(&mut state);
    state.submitted("seq 40");
    state.feed(b"seq 40\r\n");
    state.feed(C);
    state.feed(b"1\r\n");
    let held = block_on(&mut state, "$ seq 40");
    for i in 2..=40 {
        state.feed(format!("{i}\r\n").as_bytes());
    }
    state.feed(&d(0));
    let output = state.block_text(held, BlockPart::Output).expect("output");
    let both = state
        .block_text(held, BlockPart::Both)
        .map(|both| both.partial);
    let lines: Vec<&str> = output.text.lines().collect();
    assert_eq!(
        (
            command(&state, held),
            output.partial,
            both,
            lines.last().copied()
        ),
        (Some("seq 40".into()), true, Some(true), Some("40"))
    );
}
