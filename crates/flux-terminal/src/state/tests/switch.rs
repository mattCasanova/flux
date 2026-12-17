//! The switch to and from the alternate screen, acted on at the last
//! byte of the request: the blocks read with every byte before it on
//! the main screen, and found again before any byte after it. Each
//! test names the wrong build it fails on.

use super::*;

pub(super) const ENTER: &[u8] = b"\x1b[?1049h";
pub(super) const LEAVE: &[u8] = b"\x1b[?1049l";
const SYNC_START: &[u8] = b"\x1b[?2026h";
const SYNC_END: &[u8] = b"\x1b[?2026l";

/// Each block's first row, exit code, and whether it waits at its
/// prompt, oldest first.
pub(super) fn blocks(state: &TerminalState) -> Vec<(String, Option<i32>, bool)> {
    state
        .tracker()
        .spans()
        .map(|span| {
            let row = state.debug_row_text_abs(span.prompt_start);
            (row, span.exit_code, span.at_prompt())
        })
        .collect()
}

/// `make` ran (exit 1), its output a line that the narrower screen
/// below wraps, so the blocks after it move down a row; and `vim`
/// was submitted, its echo shown.
pub(super) fn before_vim() -> TerminalState {
    let mut state = TerminalState::new(80, 10, 100, ResolvedTheme::default());
    let built = format!("built {}", "x".repeat(60));
    cycle(&mut state, "$ ", "make", &[&built], 1);
    state.feed(A);
    state.feed(b"$ ");
    state.feed(B);
    state.feed(b"vim\r\n");
    state
}

/// `make` with its own exit code, `vim` ended with 7, and the shell
/// waiting at its next prompt.
fn after_vim() -> Vec<(String, Option<i32>, bool)> {
    vec![
        ("$ make".into(), Some(1), false),
        ("$ vim".into(), Some(7), false),
        ("$".into(), None, true),
    ]
}

/// `vim` starts (`starts`, as read), draws, the width changes under
/// it, and it leaves (`leaves`, as read).
fn vim_with(starts: &[&[u8]], leaves: &[&[u8]]) -> TerminalState {
    let mut state = before_vim();
    for read in starts {
        state.feed(read);
    }
    state.feed(b"vim draws here");
    state.resize(50, 10);
    for read in leaves {
        state.feed(read);
    }
    state
}

/// The shell's marks in the same read as the request, either way:
/// its start with the request for the screen, its end and next
/// prompt with the request to give it back. `make` keeps its own
/// code and place, `vim` its block and code, and the next prompt is
/// marked. Wrong build: the blocks read before the whole read and
/// found again after it (`vim`'s block lost on the way in; on the
/// way out, its end and the next prompt thrown away).
#[test]
fn marks_in_the_same_read_as_a_switch_of_screens_are_kept() {
    let end = [d(7).as_slice(), A, b"$ ", B].concat();
    let apart: &[&[u8]] = &[C, ENTER];
    let together = [C, ENTER].concat();
    let leave_apart: &[&[u8]] = &[LEAVE, &end];
    let leave_together = [LEAVE, &end].concat();
    for (starts, leaves) in [
        (apart, leave_apart),
        (&[together.as_slice()][..], leave_apart),
        (apart, &[leave_together.as_slice()][..]),
        (&[together.as_slice()][..], &[leave_together.as_slice()][..]),
    ] {
        let state = vim_with(starts, leaves);
        assert_eq!(blocks(&state), after_vim(), "{starts:?} {leaves:?}");
    }
}

/// Inside a synchronized update the screen would move only when the
/// update ends: the update is ended at the request, the blocks read
/// and kept as the screen moves, and the update begun again. Wrong
/// build: the switch left to the update's end, and what was read
/// dropped as the screen did not move at that byte (the blocks are
/// lost when `vim` leaves).
#[test]
fn a_switch_to_the_program_held_by_a_synchronized_update_is_kept() {
    let draw = [SYNC_START, ENTER, b"vim\x1b[Hdraws", SYNC_END].concat();
    let end = [d(7).as_slice(), A, b"$ ", B].concat();
    for starts in [&[C, draw.as_slice()][..], &[&[C, draw.as_slice()].concat()]] {
        let state = vim_with(starts, &[LEAVE, &end]);
        assert_eq!(blocks(&state), after_vim(), "{starts:?}");
    }
}

/// The way back inside a synchronized update: the update is ended at
/// the request and the blocks found again there, before the marks
/// that follow it, in the same read or a later one. Wrong build: the
/// switch left to the update's end, and the wish to find them again
/// dropped as the screen did not move at that byte (they stay on the
/// rows they had before the change of width).
#[test]
fn a_switch_back_held_by_a_synchronized_update_finds_the_blocks() {
    let back = [SYNC_START, LEAVE, SYNC_END].concat();
    let end = [d(7).as_slice(), A, b"$ ", B].concat();
    for leaves in [
        &[back.as_slice(), end.as_slice()][..],
        &[&[back.as_slice(), &end].concat()],
    ] {
        let state = vim_with(&[C, ENTER], leaves);
        assert_eq!(blocks(&state), after_vim(), "{leaves:?}");
    }
}

/// A narrower screen under the program pushes `make`'s header out of
/// the scrollback: when the program leaves, the history is cut back
/// to its size before the blocks are found again, so `make` is lost
/// whole and no block's first row is gone. Wrong build: the blocks
/// found again before the history is cut back (`make` placed, then
/// its header cut away under it).
#[test]
fn a_header_pushed_out_under_a_program_loses_its_block_whole() {
    let mut state = TerminalState::new(80, 6, 2, ResolvedTheme::default());
    let wide = "x".repeat(70);
    cycle(&mut state, "$ ", "make", &[&wide, &wide], 1);
    cycle(&mut state, "$ ", "pwd", &["/p"], 2);
    state.feed(A);
    state.feed(b"$ ");
    state.feed(B);
    state.feed(b"vim\r\n");
    state.feed(&[C, ENTER].concat());
    state.resize(30, 6);
    state.feed(&[LEAVE, &d(7), A, b"$ ", B].concat());
    let history = state.term.grid().history_size();
    let top = -num::i64_from_usize(history);
    let firsts: Vec<i64> = state
        .tracker()
        .spans()
        .map(|span| state.tracker.line(history, span.prompt_start))
        .collect();
    assert!(
        firsts.iter().all(|row| *row >= top),
        "{firsts:?} under {top}"
    );
    let want = [
        ("$ pwd".to_string(), Some(2), false),
        ("$ vim".to_string(), Some(7), false),
        ("$".to_string(), None, true),
    ];
    assert_eq!(blocks(&state), want);
}

/// The way back inside a synchronized update, and a request for the
/// screen again right after the update, in the same read: the blocks
/// are found again at the first before they are read for the second,
/// and found again after it. Wrong build: a switch held to the
/// update's end and acted on only at the next marks or the step's
/// end (the second reads the blocks on the rows they had before the
/// first change of width).
#[test]
fn a_held_switch_back_is_acted_on_before_the_next_request() {
    let mut state = vim_with(&[C, ENTER], &[]);
    state.feed(&[SYNC_START, LEAVE, SYNC_END, ENTER].concat());
    state.resize(80, 10);
    state.feed(&[LEAVE, &d(7), A, b"$ ", B].concat());
    assert_eq!(blocks(&state), after_vim());
}
