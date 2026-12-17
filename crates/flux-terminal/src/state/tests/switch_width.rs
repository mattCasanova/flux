//! The blocks found again after a full-screen program under which the
//! width changed: started with the cursor on the command's own line,
//! changed more than once, or switched inside a synchronized update.

use alacritty_terminal::vte::ansi::Timeout;
use log::Level;

use super::switch::{ENTER, LEAVE, before_vim, blocks};
use super::*;
use flux_testlog::{at, logged};

/// `make` (exit 1) and `pwd` (exit 2) ended, and the next prompt,
/// `prompt`, drawn.
fn two_blocks_then(state: &mut TerminalState, prompt: &[u8]) {
    cycle(state, "$ ", "make", &["out 1"], 1);
    cycle(state, "$ ", "pwd", &["out 2"], 2);
    state.feed(A);
    state.feed(prompt);
    state.feed(B);
}

/// `make` and `pwd` on an 8-column screen, then a prompt that fills
/// the row, and `vim` typed on the row it wraps onto and started
/// there, with no newline: the cursor is just after the command, as a
/// program run from the line editor finds it.
fn vim_on_its_own_line() -> TerminalState {
    let mut state = TerminalState::new(8, 8, 100, ResolvedTheme::default());
    two_blocks_then(&mut state, b"~/src/x>");
    state.feed(b"vim");
    state.feed(C);
    state
}

/// `vim` ends with 7 and the shell waits at its next prompt.
fn vim_ends(state: &mut TerminalState) {
    state.feed(&[LEAVE, &d(7), b"\r\n", A, b"$ ", B].concat());
}

/// The blocks as they should read at 20 columns after `vim`.
fn after_vim() -> Vec<(String, Option<i32>, bool)> {
    vec![
        ("$ make".into(), Some(1), false),
        ("$ pwd".into(), Some(2), false),
        ("~/src/x>vim".into(), Some(7), false),
        ("$".into(), None, true),
    ]
}

/// Grok's G2: a wider screen under the program joins the prompt's two
/// rows. alacritty pulls the cursor up with its row, so its line is
/// where the read saw it: each block keeps its place and code, and no
/// count is said to be wrong. (This passed before the count from the
/// top after a program; it is kept as the case Grok named.)
#[test]
fn a_program_started_on_its_commands_line_finds_the_blocks_again() {
    let mut state = vim_on_its_own_line();
    state.feed(ENTER);
    state.feed(b"vim draws here");
    state.resize(20, 8);
    let ((), log) = logged(|| vim_ends(&mut state));
    assert_eq!(blocks(&state), after_vim());
    assert_eq!(at(&log, Level::Error), Vec::<&str>::new());
}

/// `make` and `pwd` ended, and a running `cat` printed a line of
/// three rows at 20 columns and more lines under it, then moved the
/// cursor onto that line's second row, the screen's top, text after
/// it, and went full-screen.
fn cat_up_a_line() -> TerminalState {
    let mut state = TerminalState::new(20, 6, 100, ResolvedTheme::default());
    two_blocks_then(&mut state, b"$ ");
    state.feed(b"cat\r\n");
    state.feed(C);
    let ys = "y".repeat(50);
    state.feed(format!("first\r\n{ys}\r\nz1\r\nz2\r\nz3\r\nz4\x1b[1;11H").as_bytes());
    state.feed(ENTER);
    state
}

/// The cursor on the screen's top row inside a wrapped line as the
/// program starts: a wider screen under it cannot move the cursor's
/// row up into the scrollback, and leaves the cursor a row of its own
/// (the line split). When the program leaves, the blocks are counted
/// from the top as the read saw the cursor's line, as after a wider
/// main screen: each keeps its place and code, and no count is said
/// to be wrong. Wrong build: counted from where the reflow left the
/// cursor (every block a line low, each lost as a mismatch).
#[test]
fn a_line_split_at_the_cursor_under_a_program_moves_no_block() {
    let mut state = cat_up_a_line();
    state.resize(80, 6);
    let ((), log) = logged(|| state.feed(&[LEAVE, b"\x1b[99B\r\n", &d(7), A, b"$ ", B].concat()));
    let want = [
        ("$ make".to_string(), Some(1), false),
        ("$ pwd".to_string(), Some(2), false),
        ("$ cat".to_string(), Some(7), false),
        ("$".to_string(), None, true),
    ];
    assert_eq!(blocks(&state), want);
    assert_eq!(at(&log, Level::Error), Vec::<&str>::new());
}

/// Grok's G4: a program that starts in the same request as its
/// synchronized update (`CSI ? 2026 ; 1049 h`), the width changed
/// under it, and its leave inside an update, with or without lines
/// printed after it in that update. Each switch is acted on at its own
/// byte, so the read made as the program started is the one used, and
/// the blocks are found again before the lines after the leave are
/// drawn. Then the update still holds what follows until it ends.
/// Each block keeps its place and code, and nothing is logged at
/// error. Wrong build: the switch held until the update ends (the
/// second hold drops the first's read: every block is lost).
#[test]
fn switches_inside_synchronized_updates_keep_the_blocks() {
    for after in [&b""[..], b"saved\r\n"] {
        let mut state = before_vim();
        state.feed(C);
        state.feed(b"\x1b[?2026;1049h\x1b[Hvim draws");
        state.resize(50, 10);
        let ((), log) = logged(|| state.feed(&[LEAVE, after].concat()));
        assert!(
            state.parser.sync_timeout().pending_timeout(),
            "the update holds the rest"
        );
        state.feed(&[&b"\x1b[?2026l"[..], &d(7), A, b"$ ", B].concat());
        let want = [
            ("$ make".to_string(), Some(1), false),
            ("$ vim".to_string(), Some(7), false),
            ("$".to_string(), None, true),
        ];
        assert_eq!(blocks(&state), want, "{after:?}");
        assert_eq!(at(&log, Level::Error), Vec::<&str>::new(), "{after:?}");
    }
}

/// Grok's G3: two and three changes of width under a program, the
/// cursor left on a wrapped command's line holding wide characters,
/// where a first change can leave a stray mark on the main screen,
/// which cannot be read or cleared under the program. Stray marks are
/// left only on the cursor's row or under it, so no line above it is
/// joined: every block keeps its code, and nothing is logged at
/// error. (This passed before any change of this round.)
#[test]
fn changes_under_a_program_join_no_line_above_the_cursor() {
    for changes in [&[(20, 8), (5, 8)][..], &[(3, 8), (20, 8), (4, 8)]] {
        let mut state = TerminalState::new(8, 8, 100, ResolvedTheme::default());
        cycle(&mut state, "$ ", "make", &["built"], 1);
        cycle(&mut state, "$ ", "w", &["漢x漢x漢x漢x漢"], 3);
        state.feed(A);
        state.feed(b"~/src/x>");
        state.feed(B);
        state.feed("vim 漢x漢x漢abc".as_bytes());
        state.feed(C);
        state.feed(ENTER);
        for &(cols, rows) in changes {
            state.resize(cols, rows);
        }
        let ((), log) = logged(|| vim_ends(&mut state));
        let codes: Vec<Option<i32>> = blocks(&state).iter().map(|(_, code, _)| *code).collect();
        assert_eq!(codes, [Some(1), Some(3), Some(7), None], "{changes:?}");
        assert_eq!(at(&log, Level::Error), Vec::<&str>::new(), "{changes:?}");
    }
}

/// A narrower screen under a program, with history enough that
/// alacritty throws lines away at the top of the main screen while it
/// is out of sight, which nothing here can count: the blocks are
/// counted from the main screen's own cursor, at the start of a blank
/// line after `vim`'s echo, and each keeps its place and code. Wrong
/// build: counted from the top after a narrower screen too (each
/// count off by the lines thrown away: every block lost).
#[test]
fn a_narrower_screen_under_a_program_counts_from_the_cursor() {
    let mut state = TerminalState::new(120, 10, 200, ResolvedTheme::default());
    let wide = "x".repeat(119);
    let lines: Vec<&str> = std::iter::repeat_n(wide.as_str(), 210).collect();
    cycle(&mut state, "$ ", "cat", &lines, 0);
    two_blocks_then(&mut state, b"$ ");
    state.feed(b"vim\r\n");
    state.feed(&[C, ENTER].concat());
    assert!(state.resize(5, 10));
    let ((), log) = logged(|| vim_ends(&mut state));
    let codes: Vec<Option<i32>> = blocks(&state).iter().map(|(_, code, _)| *code).collect();
    assert!(
        codes.ends_with(&[Some(1), Some(2), Some(7), None]),
        "{codes:?}"
    );
    assert_eq!(at(&log, Level::Error), Vec::<&str>::new());
}

/// A screen cleared at an idle prompt, then a program under which the
/// width changes, wider or narrower: when it leaves, the view starts
/// at the main screen's top, as after a change of width on the main
/// screen, and pulls no row from before the clear back into view.
/// Wrong build: the floor set under the program from the program's
/// screen, which keeps no history, so at the top of the history (the
/// rows the clear hid pulled back over the blank rows).
#[test]
fn a_cleared_screen_stays_cleared_after_a_width_changed_under_a_program() {
    for cols in [30, 14] {
        let mut state = TerminalState::new(20, 6, 100, ResolvedTheme::default());
        let lines: Vec<String> = (0..20).map(|n| format!("old {n}")).collect();
        let lines: Vec<&str> = lines.iter().map(String::as_str).collect();
        cycle(&mut state, "$ ", "seq", &lines, 0);
        state.feed(&[A, b"$ ", B, b"\x1b[H\x1b[2J", A, b"$ ", B].concat());
        state.feed(&[b"vim\r\n", C, ENTER].concat());
        assert!(state.resize(cols, 6));
        state.feed(&[LEAVE, &d(0), A, b"$ ", B].concat());
        let grid = state.grid_snapshot();
        let shown: Vec<String> = (0..grid.rows)
            .map(|row| TerminalState::grid_row_text(&grid, row))
            .filter(|text| text.starts_with("old"))
            .collect();
        assert_eq!(
            (state.view_floor, state.view_bump, shown),
            (state.screen_top(), 0, Vec::<String>::new()),
            "{cols} columns"
        );
    }
}
