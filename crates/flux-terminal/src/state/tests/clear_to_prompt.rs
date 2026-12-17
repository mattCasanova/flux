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

/// A program's own wipe of the history (`CSI 3 J`, the start of
/// macOS `clear`) is not the pane's clear, and is held back: the
/// history, its blocks, the view's floor and the screen are as they
/// were. Wrong build: the history wiped, as Cmd+K wipes it.
#[test]
fn a_programs_history_wipe_is_held_back() {
    let mut state = two_blocks_and_a_prompt();
    let before = (
        state.term.grid().history_size(),
        state.debug_spans().len(),
        state.view_floor,
        shown(&mut state),
    );
    assert!(before.0 > 0, "some of the blocks are in the history");
    state.feed(b"\x1b[3J");
    let after = (
        state.term.grid().history_size(),
        state.debug_spans().len(),
        state.view_floor,
        shown(&mut state),
    );
    assert_eq!(after, before);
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

/// A screen 6 high that a block has filled, and the shell at a prompt
/// `lines` rows tall: `line 1` and on, then `$ ` on the screen's last
/// row. A prompt of 6 starts on the screen's first row, one of 7 a
/// row above it.
fn a_prompt_of(lines: usize) -> TerminalState {
    let mut state = TerminalState::new(80, 6, 1000, ResolvedTheme::default());
    let output = ["a", "b", "c", "d", "e", "f"];
    cycle(&mut state, "$ ", "first", &output, 0);
    state.feed(A);
    for i in 1..lines {
        state.feed(format!("line {i}\r\n").as_bytes());
    }
    for bytes in [b"$ ", B] {
        state.feed(bytes);
    }
    state
}

/// Run `ls` at the prompt, which prints `a`, and come back to a
/// prompt: the text of the block that makes.
fn ls_block_text(state: &mut TerminalState) -> Option<String> {
    for bytes in [b"ls\r\n", C, b"a\r\n", &d(0), A, b"$ ", B] {
        state.feed(bytes);
    }
    assert!(state.select_block_step(-1));
    state.selected_block_text()
}

/// A prompt that starts on the screen's first row is all there: it
/// is kept whole, and the block run at it has the whole of it.
#[test]
fn a_prompt_as_tall_as_the_screen_is_kept_whole() {
    let mut state = a_prompt_of(6);
    let (start, _) = state.tracker().live_prompt().unwrap();
    assert_eq!(state.row_text(0), "line 1");

    assert!(state.clear_to_prompt());

    assert_eq!(state.view_floor, start);
    assert_eq!(state.debug_row_text_abs(start), "line 1");
    let text = ls_block_text(&mut state);
    let header = "line 1\nline 2\nline 3\nline 4\nline 5\n$ ls";
    assert_eq!(text.as_deref(), Some(&*format!("{header}\na")));
}

/// A prompt taller than the screen starts in the history, which the
/// clear would take, and the prompt's first row with it: refused, and
/// the block run at that prompt has the whole of it.
#[test]
fn a_prompt_taller_than_the_screen_is_not_cleared() {
    let mut state = a_prompt_of(7);
    assert_eq!(state.row_text(-1), "line 1");
    refused(&mut state, "the prompt is not all on the screen");
    let text = ls_block_text(&mut state);
    let header = "line 1\nline 2\nline 3\nline 4\nline 5\nline 6\n$ ls";
    assert_eq!(text.as_deref(), Some(&*format!("{header}\na")));
}

/// Output written while the shell waits (a job in the background)
/// pushed the whole prompt up into the history: refused, and the
/// screen left as it is.
#[test]
fn a_prompt_pushed_off_the_screen_is_not_cleared() {
    let mut state = two_blocks_and_a_prompt();
    for i in 0..30 {
        state.feed(format!("late {i}\r\n").as_bytes());
    }
    refused(&mut state, "the prompt is not all on the screen");
}

/// The tracker has the live prompt end one row past the foot of the
/// screen, which no bytes from a shell make: an error, and nothing
/// is cleared, the rows above the prompt least of all.
#[test]
fn a_prompt_marked_below_the_screen_is_an_error() {
    let mut state = two_blocks_and_a_prompt();
    let below = state.screen_top() + 24;
    state.tracker.prompt_end(below, 0);
    let before = Seen::of(&mut state);
    let (cleared, log) = logged(|| state.clear_to_prompt());
    assert!(!cleared);
    assert_eq!(
        at(&log, Level::Error),
        ["the live prompt is marked to end on line 24, below the screen's 24 lines"]
    );
    assert_eq!(
        at(&log, Level::Info),
        ["the pane is not cleared: the prompt is marked below the screen"]
    );
    assert_eq!(Seen::of(&mut state), before);
}

/// A block, then the shell at a two-row prompt on lines 2 and 3, and
/// below it what the shell drew and left (a list of choices), with
/// the cursor back at the end of the prompt.
fn a_prompt_with_rows_below() -> TerminalState {
    let mut state = TerminalState::new(80, 24, 1000, ResolvedTheme::default());
    cycle(&mut state, "$ ", "first", &["said"], 0);
    let below = b"\x1b7\r\n\r\nchoice one\r\nchoice two\x1b8";
    for bytes in [A, b"~/src\r\n$ ", B, below] {
        state.feed(bytes);
    }
    state
}

/// The rows of the grid from `top` to `bottom`, as text.
fn lines(state: &TerminalState, top: i32, bottom: i32) -> Vec<String> {
    (top..=bottom).map(|line| state.row_text(line)).collect()
}

/// What was drawn below the prompt goes with what was above it; the
/// prompt's own rows and the shell's cursor are as they were.
#[test]
fn rows_drawn_below_the_prompt_are_cleared_too() {
    let mut state = a_prompt_with_rows_below();
    assert!(shown(&mut state).contains(&"choice one".to_string()));
    let prompt = lines(&state, 2, 3);
    assert_eq!(prompt, ["~/src", "$"]);
    let cursor = state.term.grid().cursor.point;

    assert!(state.clear_to_prompt());

    assert_eq!(lines(&state, 2, 3), prompt);
    assert_eq!(state.term.grid().cursor.point, cursor);
    assert!(lines(&state, 4, 23).iter().all(String::is_empty));
    let rows = shown(&mut state);
    assert!(rows.iter().all(String::is_empty), "{rows:?}");
}

/// The shell's cursor is below the prompt's last row: its line editor
/// wrote there (zsh asks whether to correct a word before it runs the
/// command), and does not write it again. Those rows stay, down to
/// the cursor's; what is below the cursor goes.
#[test]
fn the_shells_rows_down_to_its_cursor_stay() {
    let mut state = TerminalState::new(80, 24, 1000, ResolvedTheme::default());
    cycle(&mut state, "$ ", "first", &["said"], 0);
    let asked = b"gti\r\nzsh: correct gti to git [nyae]? ";
    for bytes in [A, b"$ ", B, asked, b"\x1b7\r\nleft below\x1b8"] {
        state.feed(bytes);
    }

    assert!(state.clear_to_prompt());

    let kept = ["", "", "$ gti", "zsh: correct gti to git [nyae]?", ""];
    assert_eq!(lines(&state, 0, 4), kept);
    let rows = shown(&mut state);
    let question = rows.iter().filter(|row| !row.is_empty());
    assert!(question.eq(["zsh: correct gti to git [nyae]?"]), "{rows:?}");
}

/// `clear` as macOS sends it (a wipe of the history, home, a wipe of
/// the screen), here in two reads that cut the first between its
/// bytes, leaves the screen empty but for the prompt, and everything
/// before it a scroll up, its first line too. The pane's clear
/// (Cmd+K) after it wipes all of that. Wrong build: what was more
/// than a screen up gone at `clear`.
#[test]
fn clear_keeps_the_scrollback_and_the_panes_clear_wipes_it() {
    let mut state = TerminalState::new(80, 24, 1000, ResolvedTheme::default());
    let lines: Vec<String> = (0..60).map(|i| format!("line {i}")).collect();
    cycle(&mut state, "$ ", "ls", &[&lines.join("\r\n")], 0);
    for bytes in [A, b"$ ", B, b"clear\r\n", C, b"\x1b[3", b"J\x1b[H\x1b[2J"] {
        state.feed(bytes);
    }
    for bytes in [&d(0), A, b"$ ", B] {
        state.feed(bytes);
    }
    let at_the_tail = shown(&mut state);
    assert!(at_the_tail[0].starts_with("$ clear"), "{at_the_tail:?}");
    assert!(
        at_the_tail[1..].iter().all(String::is_empty),
        "{at_the_tail:?}"
    );
    state.scroll_lines(1000);
    let top = shown(&mut state);
    assert!(top[0].starts_with("$ ls"), "{top:?}");
    assert_eq!(top[1], "line 0");
    state.scroll_to_bottom();
    assert!(state.clear_to_prompt());
    state.scroll_lines(1000);
    assert!(shown(&mut state).iter().all(String::is_empty));
}

/// A wipe of the history cut between two reads, text right after it,
/// is held back whole: the text shows, all of it. Wrong build: its
/// first letter taken by the screen to end the sequence.
#[test]
fn a_history_wipe_cut_between_reads_is_held_back_whole() {
    let mut state = TerminalState::new(80, 24, 1000, ResolvedTheme::default());
    state.feed(b"\x1b[3");
    state.feed(b"Jhello");
    assert_eq!(shown(&mut state)[0], "hello");
}
