//! The pane's own clear (Cmd+K): what goes, what stays, how it is
//! not a program's `CSI 3 J`, and when it is refused.

use log::Level;

use super::*;
use flux_testlog::{at, logged};

/// Two finished blocks on a screen 24 high: the first long enough to
/// push rows into the history, the second with a word in its output
/// that is nowhere else. No prompt after them.
fn two_blocks() -> TerminalState {
    let mut state = TerminalState::new(80, 24, 1000, ResolvedTheme::default());
    let filler = (0..30)
        .map(|i| format!("filler {i}"))
        .collect::<Vec<_>>()
        .join("\r\n");
    cycle(&mut state, "$ ", "first", &[&filler], 0);
    cycle(&mut state, "$ ", "second", &["oldword here", "more"], 1);
    state
}

/// As [`two_blocks`], and the shell at its next prompt.
fn two_blocks_and_a_prompt() -> TerminalState {
    let mut state = two_blocks();
    for bytes in [A, b"$ ", B] {
        state.feed(bytes);
    }
    state
}

/// Pick out the newest block and search for the old word: what a
/// refused clear must leave as it found it.
fn pick_and_search(state: &mut TerminalState) {
    assert!(state.select_block_step(-1));
    assert!(state.search_set("oldword"));
}

/// The text of every row of a fresh snapshot.
fn shown(state: &mut TerminalState) -> Vec<String> {
    let grid = state.grid_snapshot();
    (0..grid.rows)
        .map(|row| TerminalState::grid_row_text(&grid, row))
        .collect()
}

#[test]
fn a_clear_leaves_the_live_prompt_and_nothing_before_it() {
    let mut state = two_blocks_and_a_prompt();
    let prompt = state.tracker().live_prompt();
    let (start, _) = prompt.unwrap();
    pick_and_search(&mut state);
    state.start_selection(SelectMode::Line, 0, 2, false);
    state.scroll_lines(3);
    assert!(state.term.grid().history_size() > 0 && state.display_offset() > 0);

    assert!(state.clear_to_prompt());

    assert_eq!(state.debug_spans().len(), 1, "{:?}", state.debug_spans());
    assert_eq!(state.tracker().live_prompt(), prompt);
    assert_eq!(state.view_floor, start);
    assert_eq!(
        state.debug_row_text_abs(start),
        "$",
        "the shell's prompt is kept"
    );
    let history = (state.term.grid().history_size(), state.display_offset());
    assert_eq!(history, (0, 0), "no history, and the view at the tail");
    let picked = (state.has_block_selection(), state.search_active());
    assert_eq!((picked, state.has_selection()), ((false, false), false));
    nothing_of_the_old_blocks_is_found(&mut state);
}

/// Neither the block keys, the last output, a search nor the view
/// find anything of the blocks that were cleared.
fn nothing_of_the_old_blocks_is_found(state: &mut TerminalState) {
    assert!(!state.select_block_step(-1), "no block to step to");
    assert_eq!(state.selected_block_text(), None);
    assert_eq!(state.last_block_output(), None);
    assert!(state.search_set("oldword"));
    assert_eq!(state.search_status(), Some((None, 0)));
    state.search_clear();
    let rows = shown(state);
    assert!(rows.iter().all(String::is_empty), "{rows:?}");
}

/// A program's own wipe of the history (`CSI 3 J`, the end of macOS
/// `clear`) is not the pane's clear: the blocks with rows on the
/// screen, and those rows, are still there after it.
#[test]
fn a_programs_history_wipe_keeps_the_blocks_on_the_screen() {
    let mut state = two_blocks_and_a_prompt();
    state.feed(b"\x1b[3J");
    assert_eq!(state.term.grid().history_size(), 0);
    assert_eq!(
        state.debug_spans().len(),
        3,
        "both blocks are on the screen"
    );
    assert_eq!(state.view_floor, state.screen_top());
    assert!(state.select_block_step(-1));
    let output = state.last_block_output();
    assert_eq!(output.as_deref(), Some("oldword here\nmore"));
    let rows = shown(&mut state);
    assert!(rows.iter().any(|row| row == "oldword here"), "{rows:?}");
}

/// After a clear the shell runs a command at the prompt that was
/// kept: it is a block as any other, on the rows it was printed on,
/// shown alone above the next prompt.
#[test]
fn a_command_run_after_a_clear_makes_a_block_as_usual() {
    let mut state = two_blocks_and_a_prompt();
    assert!(state.clear_to_prompt());
    for bytes in [b"ls\r\n", C, b"a\r\n", &d(0), A, b"$ ", B] {
        state.feed(bytes);
    }
    let spans = state.debug_spans();
    assert_eq!(spans.len(), 2, "{spans:?}");
    assert_eq!(state.debug_row_text_abs(spans[0].prompt_start), "$ ls");
    assert_eq!(state.last_block_output().as_deref(), Some("a"));
    assert!(state.select_block_step(-1));
    assert_eq!(state.selected_block_text().as_deref(), Some("$ ls\na"));
    let rows = shown(&mut state);
    let (_, anchor) = state.grid_snapshot().cursor.unwrap();
    // The header row ends with how long the command took.
    assert!(rows[anchor - 1].starts_with("$ ls "), "{rows:?}");
    assert_eq!(rows[anchor], "a");
    assert!(rows[..anchor - 1].iter().all(String::is_empty), "{rows:?}");
}

/// What a clear changes, to see that a refused one changed none of
/// it.
#[derive(Debug, PartialEq)]
struct Seen {
    spans: Vec<Span>,
    history: usize,
    floor: AbsRow,
    offset: usize,
    picked: bool,
    found: Option<(Option<usize>, usize)>,
    rows: Vec<String>,
}

impl Seen {
    fn of(state: &mut TerminalState) -> Self {
        Self {
            spans: state.debug_spans(),
            history: state.tracked_history(),
            floor: state.view_floor,
            offset: state.display_offset(),
            picked: state.has_block_selection(),
            found: state.search_status(),
            rows: shown(state),
        }
    }
}

/// Ask for a clear that is to be refused for `why`: it says so in the
/// log, once, and changes nothing.
fn refused(state: &mut TerminalState, why: &str) {
    let before = Seen::of(state);
    let (cleared, log) = logged(|| state.clear_to_prompt());
    assert!(!cleared, "cleared, where it was to be refused: {why}");
    assert_eq!(
        at(&log, Level::Info),
        [format!("the pane is not cleared: {why}")]
    );
    assert_eq!(Seen::of(state), before);
}

/// A full-screen program came up at the prompt: its screen is not
/// the shell's, and the blocks under it are all there when it goes.
#[test]
fn under_a_full_screen_program_the_pane_is_not_cleared() {
    let mut state = two_blocks_and_a_prompt();
    pick_and_search(&mut state);
    state.feed(b"\x1b[?1049hthe program's own screen");
    refused(&mut state, "a full-screen program has the screen");
    state.feed(b"\x1b[?1049l");
    assert_eq!(state.debug_spans().len(), 3);
}

/// A command between its start and end marks; then a shell it
/// started, at a prompt of its own: the command is still running.
#[test]
fn while_a_command_runs_the_pane_is_not_cleared() {
    let mut state = two_blocks_and_a_prompt();
    pick_and_search(&mut state);
    for bytes in [b"zsh\r\n", C] {
        state.feed(bytes);
    }
    refused(&mut state, "a command is running");
    for bytes in [A, b"inner$ ", B] {
        state.feed(bytes);
    }
    assert!(state.tracker().live_prompt().is_some());
    refused(&mut state, "a command is running");
}

/// No prompt is marked: the shell has not said it is waiting, so
/// there is no prompt to keep.
#[test]
fn with_no_prompt_marked_the_pane_is_not_cleared() {
    let mut unmarked = TerminalState::new(80, 24, 1000, ResolvedTheme::default());
    unmarked.feed(b"a banner\r\n$ ");
    refused(&mut unmarked, "the shell is not at a prompt it marked");
    let mut ended = two_blocks();
    pick_and_search(&mut ended);
    refused(&mut ended, "the shell is not at a prompt it marked");
}
