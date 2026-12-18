//! Blocks whose shell drew no prompt are headed by Flux: the blank row
//! over the command says the folder it ran in, how long it took and
//! how it failed. A block whose shell drew a prompt has no heading.

use super::*;
use crate::state::tests::foot_row;

/// What the shell sends for a prompt it does not draw: a blank row,
/// then the marks with nothing between.
pub(super) const NO_PROMPT: &[u8] = b"\r\n\x1b]133;A\x1b\\\x1b]133;B\x1b\\";

/// A shell in `folder` that runs `line`, prints `out`, and ends with
/// `code`, at a prompt it does not draw.
pub(super) fn run(state: &mut TerminalState, folder: &str, line: &str, out: &str, code: i32) {
    state.feed(format!("\x1b]7;file://localhost{folder}\x1b\\").as_bytes());
    state.feed(NO_PROMPT);
    run_at_the_prompt(state, line, out, code);
}

/// A shell waiting at its prompt that runs `line`, prints `out`, and
/// ends with `code`.
fn run_at_the_prompt(state: &mut TerminalState, line: &str, out: &str, code: i32) {
    state.submitted(line);
    state.feed(format!("{line}\r\n\x1b]133;C\x1b\\{out}\r\n").as_bytes());
    state.feed(format!("\x1b]133;D;{code}\x1b\\").as_bytes());
}

#[test]
fn a_block_with_no_prompt_is_headed_on_the_row_over_its_command() {
    let mut state = TerminalState::new(40, 12, 100, ResolvedTheme::default());
    run(&mut state, "/tmp/one", "ls", "a.txt", 0);
    run(&mut state, "/tmp/two", "false", "", 1);
    state.feed(NO_PROMPT);
    let grid = state.grid_snapshot();
    let headings: Vec<(usize, Option<&str>, Option<i32>, bool)> = grid
        .headings
        .iter()
        .map(|heading| {
            let shown = (heading.row, heading.folder.as_deref(), heading.failed);
            (shown.0, shown.1, shown.2, heading.time.is_some())
        })
        .collect();
    assert_eq!(
        headings,
        [
            (0, Some("/tmp/one"), None, true),
            (3, Some("/tmp/two"), Some(1), true)
        ],
        "the live prompt has none"
    );
    let background = ResolvedTheme::default().background;
    for heading in &grid.headings {
        // Not tinted: the heading and the command have the output's
        // background, and the line over the heading marks the block.
        for row in [heading.row, heading.row + 1] {
            let tinted = (0..grid.cols).any(|col| grid.get(row, col).bg != background);
            assert!(!tinted, "row {row} is tinted");
        }
        let row: String = (0..grid.cols)
            .map(|col| grid.get(heading.row, col).character)
            .collect();
        assert_eq!(
            row.trim(),
            "",
            "row {} is blank under its heading",
            heading.row
        );
    }
}

#[test]
fn a_block_whose_shell_drew_a_prompt_has_no_heading() {
    let mut state = TerminalState::new(40, 12, 100, ResolvedTheme::default());
    state.feed(b"\x1b]133;A\x1b\\$ \x1b]133;B\x1b\\");
    state.submitted("ls");
    state.feed(b"ls\r\n\x1b]133;C\x1b\\a.txt\r\n\x1b]133;D;0\x1b\\");
    assert_eq!(state.grid_snapshot().headings, []);
}

/// Two blocks Flux heads, of eight rows of output each, on a screen of
/// six rows. A block's header sticks once its heading is scrolled off,
/// the heading over the command, and the next block's heading pushes
/// it out a row at a time as it comes up under it.
#[test]
fn a_headed_block_sticks_with_its_heading_until_the_next_pushes_it_out() {
    let mut state = TerminalState::new(40, 6, 100, ResolvedTheme::default());
    let out = |name: &str| {
        (0..8)
            .map(|i| format!("{name}{i}"))
            .collect::<Vec<_>>()
            .join("\r\n")
    };
    run(&mut state, "/tmp/one", "seq", &out("a"), 0);
    run(&mut state, "/tmp/two", "false", &out("b"), 1);
    state.feed(NO_PROMPT);
    // Rows: one's heading 0, its command 1, its output 2-9; two's
    // heading 10, command 11, output 12-19; the prompt's heading 20.
    // Sixteen are history: scrolled by `n`, the top row is 16 - n.
    // (scrolled by, (command, folder, failed, lift) stuck)
    let cases = [
        (16, None),
        (15, Some(("seq", Some("/tmp/one"), None, 0))),
        (8, Some(("seq", Some("/tmp/one"), None, 0))),
        (7, Some(("seq", Some("/tmp/one"), None, 1))),
        (6, None),
        (5, Some(("false", Some("/tmp/two"), Some(1), 0))),
        (0, Some(("false", Some("/tmp/two"), Some(1), 0))),
    ];
    for (scrolled, wanted) in cases {
        let stuck = state.sticky_header(scrolled);
        let shown = stuck.as_ref().map(|sticky| {
            let heading = sticky.heading.as_ref().expect("stuck with its heading");
            assert!(heading.time.is_some(), "{scrolled}: with its time");
            let folder = heading.folder.as_deref();
            (sticky.command.as_str(), folder, heading.failed, sticky.lift)
        });
        assert_eq!(shown, wanted, "scrolled by {scrolled}");
    }
}

/// The dots of a hovered block Flux heads stand at the end of its
/// heading's row, its top, as the menu's handle; the cell there is
/// blank.
#[test]
fn a_headed_blocks_dots_are_on_its_heading_row() {
    let mut state = TerminalState::new(40, 12, 100, ResolvedTheme::default());
    run(&mut state, "/tmp/one", "ls", "a.txt", 0);
    state.feed(NO_PROMPT);
    let block = state
        .block_at_row(1)
        .expect("the command's row is the block's");
    state.set_hovered_block(Some(block));
    let grid = state.grid_snapshot();
    assert_eq!(grid.dots, Some(0), "on the heading's row");
    assert_eq!(state.dots().map(|dots| (dots.row, dots.col)), Some((0, 39)));
    assert_eq!(grid.get(0, 39).character, ' ');
}

/// The pointer on a block's heading finds that block, as it does on
/// the command under the heading. The dots are painted on the
/// heading, so they stay while the pointer is there. The next
/// block's heading is its own, not the one above. Wrong build: the
/// heading found as no block, so the dots go as the pointer reaches
/// the command's heading.
#[test]
fn the_pointer_on_a_heading_finds_the_block_whose_dots_are_there() {
    let mut state = TerminalState::new(40, 12, 100, ResolvedTheme::default());
    run(&mut state, "/tmp/one", "ls", "a.txt", 0);
    run(&mut state, "/tmp/two", "false", "no", 1);
    state.feed(NO_PROMPT);
    let grid = state.grid_snapshot();
    let heading_of = |folder: &str| {
        grid.headings
            .iter()
            .find(|heading| heading.folder.as_deref() == Some(folder))
            .unwrap_or_else(|| panic!("{folder} has no heading"))
            .row
    };
    let ls_heading = heading_of("/tmp/one");
    let false_heading = heading_of("/tmp/two");
    let ls = state
        .block_at_row(ls_heading + 2)
        .expect("the output under ls");
    let other = state
        .block_at_row(false_heading + 1)
        .expect("the command false");
    assert_eq!(row_text(&grid, ls_heading + 1), "ls");
    assert_eq!(row_text(&grid, false_heading + 1), "false");
    assert_eq!(
        (
            state.block_at_row(ls_heading),
            state.block_at_row(ls_heading + 1),
            state.block_at_row(false_heading),
            state.block_at_row(false_heading + 1),
        ),
        (Some(ls), Some(ls), Some(other), Some(other))
    );
}

/// Output that ended with no newline stays that command's last row.
/// The next block, which Flux heads on the blank row under it, does
/// not take the output. Wrong build: the row with the output taken
/// as the next block's heading.
#[test]
fn output_with_no_newline_is_not_the_next_blocks_row() {
    let mut state = TerminalState::new(40, 12, 100, ResolvedTheme::default());
    state.feed(NO_PROMPT);
    state.submitted("printf foo");
    state.feed(b"printf foo\r\n\x1b]133;C\x1b\\foo\x1b]133;D;0\x1b\\");
    run(&mut state, "/tmp/two", "ls", "a.txt", 0);
    state.feed(NO_PROMPT);
    let grid = state.grid_snapshot();
    let row_of = |text: &str| {
        (0..grid.rows)
            .find(|&row| row_text(&grid, row) == text)
            .unwrap_or_else(|| panic!("{text} is not on show"))
    };
    let foo = row_of("foo");
    let ls = state.block_at_row(row_of("ls")).expect("ls");
    assert_ne!(state.block_at_row(foo), Some(ls));
}

/// At a prompt Flux heads, the blank row of its heading is hidden with
/// it: the bottom of what shows is the last row of output, which runs
/// down to the input bar. Wrong build: the blank row anchored at the
/// bottom, a row of space over the bar.
#[test]
fn the_waiting_prompts_blank_row_is_hidden_with_it() {
    let mut state = TerminalState::new(40, 12, 100, ResolvedTheme::default());
    run(&mut state, "/tmp/one", "ls", "a.txt", 0);
    state.feed(NO_PROMPT);
    let grid = state.grid_snapshot();
    let last = row_text(&grid, 2);
    assert_eq!((foot_row(&grid), last.as_str()), (Some(2), "a.txt"));
}

/// Output that ended with no newline is on the row over the waiting
/// prompt: that row shows. Wrong build: the row hidden as the
/// prompt's blank one, the output with it.
#[test]
fn output_on_the_row_over_the_waiting_prompt_shows() {
    let mut state = TerminalState::new(40, 12, 100, ResolvedTheme::default());
    state.feed(NO_PROMPT);
    state.submitted("printf foo");
    state.feed(b"printf foo\r\n\x1b]133;C\x1b\\foo\x1b]133;D;0\x1b\\");
    state.feed(NO_PROMPT);
    let grid = state.grid_snapshot();
    let last = row_text(&grid, 2);
    assert_eq!((foot_row(&grid), last.as_str()), (Some(2), "foo"));
}

/// Pinned to the top, a headed block's command row is its own cells,
/// in the colors the shell gave them and bold, as the block shows it;
/// its heading is on the row over it, and its rows are the grid's.
/// Wrong build: the command drawn apart in one color.
#[test]
fn a_pinned_command_keeps_its_colors() {
    let mut state = TerminalState::new(40, 8, 100, ResolvedTheme::default());
    state.feed(NO_PROMPT);
    state.submitted("ls");
    let out = (0..20).map(|i| format!("line {i}")).collect::<Vec<_>>();
    let out = out.join("\r\n");
    state.feed(format!("\x1b[32ml\x1b[33ms\x1b[0m\r\n\x1b]133;C\x1b\\{out}\r\n").as_bytes());
    state.feed(b"\x1b]133;D;0\x1b\\");
    state.feed(NO_PROMPT);
    state.scroll_lines(1000);
    let inline = state.grid_snapshot();
    let cells = |grid: &TerminalGrid, row: usize| [*grid.get(row, 0), *grid.get(row, 1)];
    let command = cells(&inline, 1);
    assert_eq!(row_text(&inline, 1), "ls", "the command, in view");
    state.scroll_to_bottom();
    let pinned = state.grid_snapshot();
    let heading_rows: Vec<usize> = pinned.headings.iter().map(|heading| heading.row).collect();
    assert!(pinned.sticky_header.is_some(), "the header is pinned");
    assert_eq!((cells(&pinned, 1), heading_rows), (command, vec![0]));
    assert!(command[0].flags.contains(CellFlags::BOLD));
    assert_ne!(command[0].fg, command[1].fg, "two colors");
}

/// A prompt the shell drew nothing for on the screen's first row has
/// no row over it: Flux does not head it, and its header sticks as
/// the command alone. Wrong build: headed on a row that is not there.
#[test]
fn a_prompt_on_the_first_row_is_not_headed() {
    let mut state = TerminalState::new(40, 6, 100, ResolvedTheme::default());
    state.feed(b"\x1b]133;A\x1b\\\x1b]133;B\x1b\\");
    state.submitted("seq");
    let out = (0..10).map(|i| i.to_string()).collect::<Vec<_>>();
    let out = out.join("\r\n");
    state.feed(format!("seq\r\n\x1b]133;C\x1b\\{out}\r\n\x1b]133;D;0\x1b\\").as_bytes());
    state.feed(NO_PROMPT);
    let stuck = state.sticky_header(1).expect("the command sticks");
    assert_eq!((stuck.command.as_str(), stuck.heading), ("seq", None));
}

/// Under rows of history, each heading is on the row over its
/// command. Wrong build: its row counted from the history's top, off
/// the screen.
#[test]
fn headings_under_history_are_over_their_commands() {
    let mut state = TerminalState::new(40, 6, 100, ResolvedTheme::default());
    for (folder, line) in [("/tmp/a", "one"), ("/tmp/b", "two"), ("/tmp/c", "three")] {
        run(&mut state, folder, line, "out", 0);
    }
    state.feed(NO_PROMPT);
    let grid = state.grid_snapshot();
    assert!(grid.history_size > 0, "history above");
    let under: Vec<String> = grid
        .headings
        .iter()
        .map(|heading| row_text(&grid, heading.row + 1))
        .collect();
    assert_eq!(under, ["two", "three"]);
}

/// Pinned over the view's top rows, a header takes the place of the
/// headings there and leaves those under it. Wrong build: the next
/// block's heading lower in the view lost.
#[test]
fn a_pinned_header_leaves_the_headings_under_it() {
    let mut state = TerminalState::new(40, 6, 100, ResolvedTheme::default());
    let out = (0..8).map(|i| format!("a{i}")).collect::<Vec<_>>();
    run(&mut state, "/tmp/one", "seq", &out.join("\r\n"), 0);
    run(&mut state, "/tmp/two", "false", "b0", 1);
    state.feed(NO_PROMPT);
    state.scroll_lines(2);
    let grid = state.grid_snapshot();
    let shown: Vec<(usize, Option<&str>)> = grid
        .headings
        .iter()
        .map(|heading| (heading.row, heading.folder.as_deref()))
        .collect();
    assert!(grid.sticky_header.is_some(), "the first block is pinned");
    assert_eq!(shown, [(0, Some("/tmp/one")), (5, Some("/tmp/two"))]);
}

/// The text of row `row` of `grid`, trailing blanks trimmed.
pub(super) fn row_text(grid: &TerminalGrid, row: usize) -> String {
    let text: String = (0..grid.cols)
        .map(|col| grid.get(row, col).character)
        .collect();
    text.trim_end().to_string()
}

/// A block takes what git said of the folder it starts in, and keeps
/// it: its heading shows the branch and the changes as they were
/// then. One started in another folder (the shell moved before git
/// answered) shows none, not that folder's branch. Wrong build: no
/// git in any heading; or another folder's branch on a block.
#[test]
fn a_heading_shows_what_git_said_of_its_folder_when_it_started() {
    let mut state = TerminalState::new(40, 12, 100, ResolvedTheme::default());
    let said = |branch: &str| flux_types::GitState {
        branch: Some(branch.to_string()),
        changes: Some("3 · +6 −3".to_string()),
    };
    state.git_is(std::path::Path::new("/repo"), Some(said("main")));
    run(&mut state, "/repo", "make", "built", 0);
    run(&mut state, "/elsewhere", "ls", "a.txt", 0);
    state.git_is(std::path::Path::new("/repo"), Some(said("next")));
    state.feed(NO_PROMPT);
    let grid = state.grid_snapshot();
    let shown: Vec<(Option<&str>, Option<&str>)> = grid
        .headings
        .iter()
        .map(|heading| (heading.branch.as_deref(), heading.changes.as_deref()))
        .collect();
    assert_eq!(shown, [(Some("main"), Some("3 · +6 −3")), (None, None)]);
}

/// A block run, the shell waiting at the next prompt, the window
/// dragged through widths with `redraw` sent after each (what the
/// shell draws again, if it does), and a second block run.
fn dragged_at_the_prompt(redraw: &[u8]) -> TerminalState {
    let mut state = TerminalState::new(40, 12, 100, ResolvedTheme::default());
    run(&mut state, "/tmp/one", "ls", "a.txt", 0);
    state.feed(NO_PROMPT);
    for cols in [20, 5, 60, 80] {
        assert!(state.resize(cols, 12));
        state.feed(redraw);
    }
    run_at_the_prompt(&mut state, "printf x", "x", 0);
    state
}

/// The two blocks of [`dragged_at_the_prompt`], each headed.
fn both_headed(state: &TerminalState) {
    crate::real_shell::assert_headed(state, &[("ls", &["a.txt"]), ("printf x", &["x"])]);
}

/// A shell may not draw its prompt again after a change of width
/// (bash 5 can miss the signal that comes as it shows the prompt):
/// the block it runs next is headed all the same. Wrong build: the
/// prompt was not put back with the blocks, and the block that came
/// with no prompt open started on its output row, with no heading.
#[test]
fn a_prompt_not_drawn_again_after_a_drag_still_heads_its_block() {
    both_headed(&dragged_at_the_prompt(b""));
}

/// A shell that draws its prompt again marks it again, and that mark
/// takes the place of the one Flux opened: one block, not two.
#[test]
fn a_prompt_drawn_again_after_a_drag_heads_one_block() {
    let mut redraw = b"\r\x1b[K\r".to_vec();
    redraw.extend_from_slice(NO_PROMPT.strip_prefix(b"\r\n").unwrap());
    both_headed(&dragged_at_the_prompt(&redraw));
}

/// A prompt marked over the line the shell waits on (bash's second
/// line of input, under `PS2`) is drawn again with no mark, so no
/// prompt is opened on that line, and the loss is said. Wrong build:
/// a prompt opened on the second line, headed as its first.
#[test]
fn a_prompt_marked_over_the_line_it_waits_on_is_said_lost() {
    let mut state = TerminalState::new(40, 12, 100, ResolvedTheme::default());
    state.feed(NO_PROMPT);
    state.feed(b"for i in 1; do\r\n> ");
    let (resized, log) = flux_testlog::logged(|| state.resize(20, 12));
    assert!(resized);
    let lost = flux_testlog::at(&log, log::Level::Debug);
    assert!(
        lost.iter()
            .any(|line| line.contains("lost the waiting prompt")),
        "the loss said: {log:?}"
    );
    let spans = state.debug_spans();
    assert!(spans.iter().all(|span| !span.at_prompt()), "{spans:?}");
}
