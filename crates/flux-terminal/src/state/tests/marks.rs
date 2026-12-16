//! The shell's marks become rows: where each lands, and what
//! scrolling, clears, resets and a second integration do to them.

use super::*;
use crate::state::feed::{asks_for_alt_screen, run_end};

/// R3 smoke test — prove that `process_bytes` feeds BOTH parsers
/// (main alacritty + side `BlockCapture`) without panicking, and
/// that constructing a `TerminalState` works with the side parser
/// wired in. No assertion on `BlockCapture` state — the side
/// parser is a no-op in R3; F4 adds a test that verifies OSC 7
/// actually updates `cwd`.
#[test]
fn block_capture_runs_alongside_main_parser() {
    let mut state = TerminalState::new(80, 24, 1000, ResolvedTheme::default());
    state.process_bytes(b"hello world\n");
    state.process_bytes(b"\x1b[31mred\x1b[0m\n");
    // Feed an OSC 7 sequence — the side parser should accept it
    // without panicking even though nothing reads the state yet.
    state.process_bytes(b"\x1b]7;file://localhost/tmp\x07");
}

#[test]
fn run_end_splits_at_osc_terminators_and_escape_heads() {
    let bytes = b"ab\x1b]133;A\x1b\\cd\x07e";
    // "ab" ends before ESC.
    assert_eq!(run_end(bytes, 0), 2);
    // ESC ] 1 3 3 ; A — ends before the ST's ESC.
    assert_eq!(run_end(bytes, 2), 9);
    // ESC \\ — head ESC belongs to the run, backslash terminates.
    assert_eq!(run_end(bytes, 9), 11);
    // "cd" BEL — BEL is inclusive.
    assert_eq!(run_end(bytes, 11), 14);
    assert_eq!(run_end(bytes, 14), 15);
}

#[test]
fn markers_record_the_row_and_column_they_fired_on() {
    let mut state = TerminalState::new(80, 24, 1000, ResolvedTheme::default());
    state.process_bytes(b"banner\r\n"); // row 0
    cycle(&mut state, "~/src ❯ ", "ls", &["a", "b", "c"], 0);
    let spans: Vec<Span> = state.tracker().spans().copied().collect();
    assert_eq!(spans.len(), 1);
    let span = spans[0];
    assert_eq!(span.prompt_start, 1, "A fired on row 1");
    assert_eq!(span.prompt_end, Some((1, 8)), "B after the 8-cell prompt");
    assert_eq!(span.output_start, Some(2), "C on the row after the echo");
    assert_eq!(span.end, Some(5), "D after three output rows");
    assert_eq!(span.exit_code, Some(0));
    assert_eq!(state.row_text(1), "~/src ❯ ls");
    assert_eq!(state.row_text(2), "a");
}

#[test]
fn two_line_prompt_records_both_rows() {
    let mut state = TerminalState::new(80, 24, 1000, ResolvedTheme::default());
    state.process_bytes(A);
    state.process_bytes(b"~/src on main\r\n\xe2\x9d\xaf ");
    state.process_bytes(B);
    assert_eq!(state.tracker().live_prompt(), Some((0, 1)));
    let span = state.tracker().spans().next().copied().unwrap();
    assert_eq!(span.prompt_end, Some((1, 2)));
}

#[test]
fn marker_rows_survive_scrolling_and_history_drops() {
    // Tiny cap so truncation actually happens; the slack above it
    // keeps drops countable.
    let mut state = TerminalState::new(80, 24, 40, ResolvedTheme::default());
    cycle(&mut state, "P1> ", "first", &["out1"], 0);
    let span = state.tracker().spans().next().copied().unwrap();
    assert_eq!(span.prompt_start, 0);

    // Push 30 more lines: the prompt row is now in history.
    for i in 0..30 {
        state.process_bytes(format!("filler {i}\r\n").as_bytes());
    }
    let history = state.term.grid().history_size();
    let line = state.tracker().line(history, span.prompt_start);
    assert!(line < 0, "prompt row scrolled into history: {line}");
    assert_eq!(state.row_text(num::i32_from_i64(line)), "P1> first");

    // Push far past the cap in one call: history is truncated back
    // to 40 in steps and the drops are counted exactly.
    for i in 0..500 {
        state.process_bytes(format!("more {i}\r\n").as_bytes());
    }
    assert!(state.term.grid().history_size() <= 40 + HISTORY_SLACK);
    assert!(state.tracker().dropped() > 0, "drops were counted");
    // The old span's rows are gone from the retained window.
    assert!(
        state
            .tracker()
            .spans()
            .all(|s| s.prompt_start >= state.tracker().dropped() || !s.is_closed()),
        "closed spans below the retained window are pruned"
    );
    // A fresh cycle at the tail still maps to real content.
    cycle(&mut state, "P2> ", "second", &["out2"], 3);
    let last = state.tracker().spans().last().copied().unwrap();
    let history = state.term.grid().history_size();
    let line = state.tracker().line(history, last.prompt_start);
    assert_eq!(state.row_text(num::i32_from_i64(line)), "P2> second");
    assert_eq!(state.row_text(num::i32_from_i64(line) + 1), "out2");
}

#[test]
fn history_cleared_keeps_screen_row_identity() {
    let mut state = TerminalState::new(80, 24, 1000, ResolvedTheme::default());
    cycle(&mut state, "P> ", "old", &["gone"], 0);
    for i in 0..30 {
        state.process_bytes(format!("filler {i}\r\n").as_bytes());
    }
    // Live prompt at the bottom of the screen.
    state.process_bytes(A);
    state.process_bytes(b"P> ");
    state.process_bytes(B);
    let (start, _) = state.tracker().live_prompt().unwrap();
    let history_before = state.term.grid().history_size();
    assert!(history_before > 0);
    let line_before = state.tracker().line(history_before, start);

    // macOS `clear` tail: wipe history only.
    state.process_bytes(b"\x1b[3J");
    assert_eq!(state.term.grid().history_size(), 0);
    let line_after = state.tracker().line(0, start);
    assert_eq!(line_after, line_before, "screen row keeps its identity");
    assert_eq!(state.row_text(num::i32_from_i64(line_after)), "P>");
    assert_eq!(state.tracker().spans().count(), 1, "history span pruned");
}

#[test]
fn full_reset_drops_all_spans() {
    let mut state = TerminalState::new(80, 24, 1000, ResolvedTheme::default());
    cycle(&mut state, "P> ", "cmd", &["x"], 0);
    state.process_bytes(A);
    state.process_bytes(b"\x1bc");
    assert_eq!(state.tracker().spans().count(), 0);
}

/// Reproduces Matt's real .zshrc: iTerm2's shell integration emits
/// its own OSC 133 set interleaved with ours, at slightly different
/// cursor positions. Doubled markers must yield ONE span per
/// command — the second C used to mint a phantom block on the
/// first output row (pain #26).
#[test]
fn doubled_integration_markers_yield_one_span_per_command() {
    let mut state = TerminalState::new(80, 24, 1000, ResolvedTheme::default());
    for (cmd, output) in [("ls", vec!["deploy-scripts", "flux"]), ("cd flux/", vec![])] {
        // Doubled prompt marks: outer (iTerm) wraps inner (Flux).
        state.process_bytes(A);
        state.process_bytes(A);
        state.process_bytes(b"~ >");
        state.process_bytes(B);
        state.process_bytes(B);
        state.process_bytes(cmd.as_bytes());
        state.process_bytes(b"\r\n");
        // Doubled command-start: ours, then iTerm's a moment later
        // (after output may have started).
        state.process_bytes(C);
        if let Some(first) = output.first() {
            state.process_bytes(format!("{first}\r\n").as_bytes());
        }
        state.process_bytes(C);
        for line in output.iter().skip(1) {
            state.process_bytes(format!("{line}\r\n").as_bytes());
        }
        // Doubled command-end.
        state.process_bytes(&d(0));
        state.process_bytes(&d(0));
    }
    state.process_bytes(A);
    state.process_bytes(b"~ >");
    state.process_bytes(B);

    let spans: Vec<Span> = state.tracker().spans().copied().collect();
    let closed: Vec<&Span> = spans.iter().filter(|s| s.is_closed()).collect();
    assert_eq!(closed.len(), 2, "one span per command: {spans:?}");
    // Every closed span's header is exactly one row (prompt+echo),
    // and starts on a row whose text is a prompt, not output.
    for span in &closed {
        assert_eq!(
            span.header_end(),
            span.prompt_start + 1,
            "single-row header: {span:?}"
        );
        let text = state.debug_row_text_abs(span.prompt_start);
        assert!(text.starts_with("~ >"), "header on a prompt row: {text:?}");
    }
    // No phantom span sits on the first output row.
    let grid = state.grid_snapshot();
    let out_row = (0..grid.rows)
        .find(|&r| TerminalState::grid_row_text(&grid, r) == "deploy-scripts")
        .expect("output visible");
    // The output row carries no duration label at its right edge.
    let tail: String = (70..80).map(|c| grid.get(out_row, c).character).collect();
    assert_eq!(tail.trim(), "", "no phantom label on output: {tail:?}");
}

#[test]
fn alt_screen_ignores_markers_and_hiding() {
    let mut state = TerminalState::new(80, 24, 1000, ResolvedTheme::default());
    state.process_bytes(A);
    state.process_bytes(b"P> ");
    state.process_bytes(B);
    state.process_bytes(b"vim\r\n");
    state.process_bytes(C);
    state.process_bytes(b"\x1b[?1049h"); // enter alt screen
    state.process_bytes(A); // a stray marker inside the program
    assert!(state.is_alt_screen());
    assert_eq!(
        state.tracker().spans().count(),
        1,
        "no new span from alt screen"
    );
    let grid = state.grid_snapshot();
    assert!(grid.cursor.is_some(), "alt screen keeps the real cursor");
    state.process_bytes(b"\x1b[?1049l");
    assert!(!state.is_alt_screen());
    state.process_bytes(&d(0));
    assert!(state.tracker().spans().next().unwrap().is_closed());
}

#[test]
fn a_request_for_the_alternate_screen_is_seen_in_the_bytes() {
    assert!(asks_for_alt_screen(b"\x1b[?1049h"));
    assert!(asks_for_alt_screen(b"text\x1b[?25l\x1b[?2004;1049h more"));
    assert!(asks_for_alt_screen(b"\x1b[?47h"));
    assert!(asks_for_alt_screen(b"\x1b[?1047h"));
    assert!(!asks_for_alt_screen(b"\x1b[?1049l"), "that gives it back");
    assert!(!asks_for_alt_screen(b"\x1b[?2004h\x1b[?25h"));
    assert!(!asks_for_alt_screen(b"\x1b[1049h"), "not a private mode");
    assert!(!asks_for_alt_screen(b"\x1b[?10490h"));
    assert!(!asks_for_alt_screen(b"\x1b[?1049"), "cut short");
    assert!(!asks_for_alt_screen(b""));
    assert!(!asks_for_alt_screen(b"\x1b[?"));
}
