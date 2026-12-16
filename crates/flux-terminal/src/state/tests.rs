//! Tests for `TerminalState` as a whole: bytes in, what the pane
//! shows and reports out.

use super::view::format_duration;
use super::*;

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
fn scrollback_holds_history_and_offset_tracks_scrolling() {
    let mut state = TerminalState::new(80, 24, 1000, ResolvedTheme::default());
    // Push well past one screen of output.
    for i in 0..100 {
        state.process_bytes(format!("line {i}\r\n").as_bytes());
    }
    assert_eq!(state.display_offset(), 0, "tailing by default");

    state.scroll_lines(10);
    assert_eq!(state.display_offset(), 10);

    // Overshoot clamps rather than panics.
    state.scroll_lines(100_000);
    let clamped = state.display_offset();
    assert!(clamped >= 10, "offset should clamp at history top");

    // New output while scrolled up must NOT move the viewport:
    // alacritty grows the offset to keep the same lines on screen.
    state.process_bytes(b"new tail line\r\n");
    assert_eq!(state.display_offset(), clamped + 1);

    state.scroll_to_bottom();
    assert_eq!(state.display_offset(), 0);

    // The snapshot carries the offset for downstream consumers.
    let grid = state.grid_snapshot();
    assert_eq!(grid.display_offset, 0);
}

/// Regression test for the "scrolled view renders black" bug:
/// `display_iter` points are grid coords where history rows are
/// NEGATIVE lines; the snapshot must convert to viewport rows.
#[test]
fn scrolled_snapshot_shows_history_content() {
    let mut state = TerminalState::new(80, 24, 1000, ResolvedTheme::default());
    for i in 0..30 {
        state.process_bytes(format!("line {i}\r\n").as_bytes());
    }

    // Tailing: 31 logical rows, viewport shows rows 7.. => top = "line 7".
    let grid = state.grid_snapshot();
    let top: String = (0..7).map(|c| grid.get(0, c).character).collect();
    assert_eq!(top.trim_end(), "line 7");

    // Scroll 7 up: top of the viewport must show "line 0" — before
    // the coordinate fix this row came back blank.
    state.scroll_lines(7);
    let grid = state.grid_snapshot();
    let top: String = (0..7).map(|c| grid.get(0, c).character).collect();
    assert_eq!(top.trim_end(), "line 0");
    // The live cursor is below the scrolled viewport — hidden.
    assert_eq!(grid.cursor, None);
}

#[test]
fn finished_commands_are_counted_from_the_markers_in_order() {
    let mut state = TerminalState::new(80, 24, 100, ResolvedTheme::default());
    assert!(state.take_finished_commands().is_empty());

    // Three commands in ONE batch: fail, succeed, and one still
    // running at the end. Sampling `is_executing` before and after
    // would see "not executing → executing" and miss both ends.
    let mut batch = Vec::new();
    for code in [2, 0] {
        batch.extend_from_slice(A);
        batch.extend_from_slice(B);
        batch.extend_from_slice(C);
        batch.extend_from_slice(b"out\r\n");
        batch.extend_from_slice(&d(code));
    }
    batch.extend_from_slice(A);
    batch.extend_from_slice(B);
    batch.extend_from_slice(C);
    state.process_bytes(&batch);
    assert_eq!(state.take_finished_commands(), [Some(2), Some(0)]);
    assert!(state.take_finished_commands().is_empty(), "handed out once");
    assert!(state.is_executing());

    state.process_bytes(&d(130));
    assert_eq!(state.take_finished_commands(), [Some(130)]);
}

/// Two integrations loaded at once (Flux's and iTerm2's) send
/// every marker twice: still one command, with the first D's code.
#[test]
fn doubled_markers_count_one_finished_command() {
    let mut state = TerminalState::new(80, 24, 100, ResolvedTheme::default());
    for marker in [A, A, B, B, C, C] {
        state.process_bytes(marker);
    }
    state.process_bytes(&d(3));
    state.process_bytes(&d(0));
    assert_eq!(state.take_finished_commands(), [Some(3)]);
}

/// A reset or a screen clear in the middle of a command does not
/// lose its end.
#[test]
fn a_reset_mid_command_keeps_its_end_countable() {
    let mut state = TerminalState::new(80, 24, 100, ResolvedTheme::default());
    state.process_bytes(A);
    state.process_bytes(B);
    state.process_bytes(C);
    state.process_bytes(b"\x1b[2J\x1bc");
    state.process_bytes(&d(1));
    assert_eq!(state.take_finished_commands(), [Some(1)]);
}

/// An empty prompt redrawn sends D with no C: not a command.
#[test]
fn a_command_end_without_a_start_is_not_a_finished_command() {
    let mut state = TerminalState::new(80, 24, 100, ResolvedTheme::default());
    state.process_bytes(A);
    state.process_bytes(B);
    state.process_bytes(&d(0));
    state.process_bytes(A);
    state.process_bytes(&d(1));
    assert!(state.take_finished_commands().is_empty());
}

/// A full-screen program ending still counts: the markers are
/// tracked on any screen.
#[test]
fn a_command_that_ends_on_the_alt_screen_is_counted() {
    let mut state = TerminalState::new(80, 24, 100, ResolvedTheme::default());
    state.process_bytes(A);
    state.process_bytes(B);
    state.process_bytes(C);
    state.process_bytes(b"\x1b[?1049h");
    state.process_bytes(&d(0));
    assert_eq!(state.take_finished_commands(), [Some(0)]);
}

#[test]
fn executing_phase_gates_on_osc_133() {
    let mut state = TerminalState::new(80, 24, 100, ResolvedTheme::default());
    assert!(!state.is_executing(), "no integration yet");
    state.process_bytes(b"\x1b]133;A\x07");
    assert!(!state.is_executing(), "at prompt");
    state.process_bytes(b"\x1b]133;C\x07");
    assert!(state.is_executing(), "command running");
    state.process_bytes(b"\x1b]133;D;0\x07");
    assert!(!state.is_executing(), "command finished");
}

/// The dogfood finding that forced content-anchored selection: a
/// drag that autoscrolls must yield MORE text than one screen, and
/// the selection must survive scrolling instead of being cleared.
#[test]
fn selection_survives_scrolling_and_spans_scrollback() {
    let mut state = TerminalState::new(80, 24, 1000, ResolvedTheme::default());
    for i in 0..60 {
        state.process_bytes(format!("line {i}\r\n").as_bytes());
    }

    // The dogfood gesture: scroll up into history to the top of
    // the output first...
    state.scroll_lines(20);
    // ...anchor at the top visible row...
    state.start_selection(SelectMode::Char, 0, 0, false);
    // ...drag to the bottom edge...
    state.update_selection(79, 23, true);
    // ...and drag-autoscroll back toward the tail, re-pinning the
    // head to the bottom edge each step. The anchor stays glued to
    // its content up in history, so the selection grows.
    state.scroll_lines(-10);
    state.update_selection(79, 23, true);

    let text = state.selection_text().expect("selection has text");
    let lines: Vec<&str> = text.lines().collect();
    assert!(
        lines.len() > 24,
        "selection spans more than one screen: got {} lines",
        lines.len()
    );

    // Still selected after further scrolling — content-anchored.
    state.scroll_lines(5);
    assert!(state.selection_text().is_some());

    // And the snapshot carries SELECTION flags for visible cells.
    let grid = state.grid_snapshot();
    let any_selected = (0..grid.rows)
        .any(|r| (0..grid.cols).any(|c| grid.get(r, c).flags.contains(CellFlags::SELECTION)));
    assert!(any_selected, "highlight flags present in the viewport");
}

#[test]
fn empty_click_selection_yields_no_text() {
    let mut state = TerminalState::new(80, 24, 100, ResolvedTheme::default());
    state.process_bytes(b"hello\r\n");
    state.start_selection(SelectMode::Char, 2, 0, false);
    // No drag — degenerate selection copies nothing.
    assert_eq!(state.selection_text(), None);
}

#[test]
fn word_selection_snaps_to_boundaries() {
    let mut state = TerminalState::new(80, 24, 100, ResolvedTheme::default());
    state.process_bytes(b"alpha bravo charlie\r\n");
    // Double-click semantics: land mid-"bravo".
    state.start_selection(SelectMode::Word, 8, 0, false);
    assert_eq!(state.selection_text().as_deref(), Some("bravo"));
}

#[test]
fn zero_scrollback_keeps_offset_pinned() {
    let mut state = TerminalState::new(80, 24, 0, ResolvedTheme::default());
    for i in 0..50 {
        state.process_bytes(format!("line {i}\r\n").as_bytes());
    }
    state.scroll_lines(10);
    assert_eq!(state.display_offset(), 0, "no history to scroll into");
}

// ---- semantic stream (v0.3a) ----

const A: &[u8] = b"\x1b]133;A\x1b\\";
const B: &[u8] = b"\x1b]133;B\x1b\\";
const C: &[u8] = b"\x1b]133;C\x1b\\";

fn d(code: i32) -> Vec<u8> {
    format!("\x1b]133;D;{code}\x1b\\").into_bytes()
}

/// One full cycle: prompt on `prompt` (may hold a newline for a
/// two-line prompt), echo `cmd`, `output` lines, exit `code`.
fn cycle(state: &mut TerminalState, prompt: &str, cmd: &str, output: &[&str], code: i32) {
    state.process_bytes(A);
    state.process_bytes(prompt.as_bytes());
    state.process_bytes(B);
    state.process_bytes(cmd.as_bytes());
    state.process_bytes(b"\r\n");
    state.process_bytes(C);
    for line in output {
        state.process_bytes(format!("{line}\r\n").as_bytes());
    }
    state.process_bytes(&d(code));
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

#[test]
fn row_resize_keeps_span_rows_column_resize_drops_them() {
    let mut state = TerminalState::new(80, 24, 1000, ResolvedTheme::default());
    for i in 0..40 {
        state.process_bytes(format!("filler {i}\r\n").as_bytes());
    }
    cycle(&mut state, "P> ", "cmd", &["out"], 0);
    let span = state.tracker().spans().next().copied().unwrap();

    // Grow rows: lines are pulled from history onto the screen.
    state.resize(80, 30);
    let history = state.term.grid().history_size();
    let line = state.tracker().line(history, span.prompt_start);
    assert_eq!(
        state.row_text(num::i32_from_i64(line)),
        "P> cmd",
        "after growing rows"
    );
    assert_eq!(state.row_text(num::i32_from_i64(line) + 1), "out");

    // Shrink rows: lines are pushed into history.
    state.resize(80, 12);
    let history = state.term.grid().history_size();
    let line = state.tracker().line(history, span.prompt_start);
    assert_eq!(
        state.row_text(num::i32_from_i64(line)),
        "P> cmd",
        "after shrinking rows"
    );

    // Column change reflows: blocks survive via content
    // re-anchoring (pain #27) — the closed span is re-located.
    state.resize(60, 12);
    let survivors: Vec<Span> = state.tracker().spans().copied().collect();
    assert_eq!(
        survivors.len(),
        1,
        "block survived the reflow: {survivors:?}"
    );
    let span = survivors[0];
    assert!(span.is_closed());
    assert!(
        state
            .debug_row_text_abs(span.prompt_start)
            .starts_with("P> cmd")
    );
    assert_eq!(state.debug_row_text_abs(span.output_start.unwrap()), "out");
    cycle(&mut state, "P> ", "again", &["y"], 0);
    assert_eq!(state.tracker().spans().count(), 2);
}

/// The pain-#27 scenario: a split halves the width; blocks
/// (including one whose output line re-wraps and the selection
/// highlight) must survive.
#[test]
fn blocks_survive_column_reflow_with_rewrapping_and_selection() {
    let mut state = TerminalState::new(80, 24, 1000, ResolvedTheme::default());
    let long = "x".repeat(70); // one row at 80 cols, two rows at 40
    cycle(&mut state, "~ >", "echo long", &[&long], 0);
    cycle(&mut state, "~ >", "true", &[], 1);
    state.process_bytes(A);
    state.process_bytes(b"~ >");
    state.process_bytes(B);
    // Select the first block, then split (width 80 → 40).
    assert!(state.select_block_step(-1));
    assert!(state.select_block_step(-1));
    let before = state.selected_block_text().unwrap();
    assert!(before.starts_with("~ >echo long"), "{before:?}");

    state.resize(40, 24);

    let spans: Vec<Span> = state.tracker().spans().copied().collect();
    let closed: Vec<&Span> = spans.iter().filter(|s| s.is_closed()).collect();
    assert_eq!(closed.len(), 2, "both blocks survived: {spans:?}");
    // First block: header re-anchored, output now wraps two rows,
    // extent still ends before the second block.
    let first = closed[0];
    assert!(
        state
            .debug_row_text_abs(first.prompt_start)
            .starts_with("~ >echo long")
    );
    // Block selection followed the block across the reflow.
    let text = state.selected_block_text().expect("selection survived");
    assert!(text.starts_with("~ >echo long"), "{text:?}");
    assert!(
        text.contains(&long),
        "full wrapped output present: {text:?}"
    );
    assert!(!text.contains("true"), "does not bleed into the next block");
    // Second block: exit code + duration preserved.
    let second = closed[1];
    assert_eq!(second.exit_code, Some(1));
    assert!(second.duration.is_some());
    assert!(
        state
            .debug_row_text_abs(second.prompt_start)
            .starts_with("~ >true")
    );

    // New commands keep working after the reflow.
    cycle(&mut state, "~ >", "after", &["z"], 0);
    assert_eq!(state.tracker().spans().filter(|s| s.is_closed()).count(), 3);
}

/// Two identical commands re-anchor to their own rows (sequential
/// matching), not both to the first occurrence.
#[test]
fn duplicate_commands_reanchor_in_order() {
    let mut state = TerminalState::new(80, 24, 1000, ResolvedTheme::default());
    cycle(&mut state, "~ >", "ls", &["one"], 0);
    cycle(&mut state, "~ >", "ls", &["two"], 0);
    state.process_bytes(A);
    state.process_bytes(b"~ >");
    state.process_bytes(B);
    state.resize(60, 24);
    let closed: Vec<Span> = state
        .tracker()
        .spans()
        .filter(|s| s.is_closed())
        .copied()
        .collect();
    assert_eq!(closed.len(), 2);
    assert_ne!(closed[0].prompt_start, closed[1].prompt_start);
    assert_eq!(
        state.debug_row_text_abs(closed[0].output_start.unwrap()),
        "one"
    );
    assert_eq!(
        state.debug_row_text_abs(closed[1].output_start.unwrap()),
        "two"
    );
}

#[test]
fn live_prompt_is_pulled_off_the_bottom_when_screen_is_full() {
    let mut state = TerminalState::new(80, 24, 1000, ResolvedTheme::default());
    for i in 0..40 {
        state.process_bytes(format!("line {i}\r\n").as_bytes());
    }
    // Prompt lands on the bottom row (23).
    state.process_bytes(A);
    state.process_bytes(b"~ \xe2\x9d\xaf ");
    state.process_bytes(B);
    assert_eq!(
        state.tracker().live_prompt(),
        Some((
            {
                let h = state.term.grid().history_size();
                state.tracker().abs(h, 23)
            },
            {
                let h = state.term.grid().history_size();
                state.tracker().abs(h, 23)
            }
        ))
    );

    let grid = state.grid_snapshot();
    assert_eq!(grid.display_offset, 0, "user offset untouched");
    assert_eq!(
        TerminalState::grid_row_text(&grid, 23),
        "line 39",
        "last output line sits on the bottom row"
    );
    assert_eq!(
        grid.cursor, None,
        "prompt is below the viewport → default anchor"
    );
    // The offset was restored after the snapshot.
    assert_eq!(state.display_offset(), 0);
    // Mouse mapping folds the bump in: viewport row 23 → the row
    // holding "line 39".
    state.start_selection(SelectMode::Line, 0, 23, false);
    assert_eq!(state.selection_text().as_deref(), Some("line 39\n"));
}

/// Dogfood 2026-08-15: macOS `clear` sends only `\e[H\e[2J`, which
/// pushes the screen into history instead of wiping it. The new
/// prompt on row 0 must NOT pull that history back into view.
#[test]
fn clear_without_history_wipe_shows_a_blank_screen() {
    let mut state = TerminalState::new(80, 24, 1000, ResolvedTheme::default());
    for i in 0..40 {
        state.process_bytes(format!("line {i}\r\n").as_bytes());
    }
    state.process_bytes(b"\x1b[H\x1b[2J");
    assert!(
        state.term.grid().history_size() >= 40,
        "screen went into history"
    );
    state.process_bytes(A);
    state.process_bytes(b"~ >");
    state.process_bytes(B);
    let grid = state.grid_snapshot();
    for row in 0..24 {
        assert_eq!(
            TerminalState::grid_row_text(&grid, row),
            "",
            "row {row} must be blank after clear"
        );
    }
    assert_eq!(grid.cursor, None);
    assert_eq!(state.display_offset(), 0);

    // A short block after the clear anchors on its own last row and
    // still shows nothing from before the clear.
    state.process_bytes(b"ls\r\n");
    state.process_bytes(C);
    state.process_bytes(b"a\r\nb\r\n");
    state.process_bytes(&d(0));
    state.process_bytes(A);
    state.process_bytes(b"~ >");
    state.process_bytes(B);
    let grid = state.grid_snapshot();
    assert!(TerminalState::grid_row_text(&grid, 0).starts_with("~ >ls"));
    assert_eq!(TerminalState::grid_row_text(&grid, 2), "b");
    assert_eq!(
        TerminalState::grid_row_text(&grid, 3),
        "",
        "live prompt hidden"
    );
    assert_eq!(grid.cursor, Some((0, 2)), "anchor on the last output row");
    for row in 4..24 {
        assert_eq!(TerminalState::grid_row_text(&grid, row), "");
    }
}

/// Warp keeps the block that ran `clear`; so do we. Older content
/// stays reachable by scrolling, with no blank screen in between.
#[test]
fn clear_keeps_its_own_block_and_scrolls_into_history_seamlessly() {
    let mut state = after_forty_lines_and_a_clear();
    the_clear_block_alone_is_in_view(&mut state);
    scrolling_up_slides_old_lines_in_from_the_top(&mut state);
    the_next_command_stacks_under_the_clear_block(&mut state);
}

/// Forty lines of output, then a `clear` run at a prompt, and the
/// next prompt up.
fn after_forty_lines_and_a_clear() -> TerminalState {
    let mut state = TerminalState::new(80, 24, 1000, ResolvedTheme::default());
    for i in 0..40 {
        state.process_bytes(format!("line {i}\r\n").as_bytes());
    }
    // `clear` cycle: header, then the clear itself as output.
    state.process_bytes(A);
    state.process_bytes(b"~ >");
    state.process_bytes(B);
    state.process_bytes(b"clear\r\n");
    state.process_bytes(C);
    // The exact bytes macOS `clear` emits: wipe history, home,
    // clear screen (which scrolls the visible rows INTO history).
    state.process_bytes(b"\x1b[3J\x1b[H\x1b[2J");
    state.process_bytes(&d(0));
    state.process_bytes(A);
    state.process_bytes(b"~ >");
    state.process_bytes(B);
    state
}

fn the_clear_block_alone_is_in_view(state: &mut TerminalState) {
    let grid = state.grid_snapshot();
    assert!(
        TerminalState::grid_row_text(&grid, 0).starts_with("~ >clear"),
        "the clear block is pulled back into view"
    );
    assert_eq!(grid.cursor, Some((0, 0)), "…and anchors at the bottom");
    for row in 1..24 {
        assert_eq!(TerminalState::grid_row_text(&grid, row), "", "row {row}");
    }
}

/// Scroll up: scrolled mode is a plain window — old content enters
/// at the TOP edge and slides DOWN one row per notch (no bottom
/// anchor; anchored scrolling read as "a cover being lifted"). The
/// clear block rides down with it.
fn scrolling_up_slides_old_lines_in_from_the_top(state: &mut TerminalState) {
    state.scroll_lines(1);
    let grid = state.grid_snapshot();
    assert_eq!(TerminalState::grid_row_text(&grid, 0), "line 39");
    assert!(TerminalState::grid_row_text(&grid, 1).starts_with("~ >clear"));
    assert_eq!(grid.cursor, None, "no anchor while scrolled");
    state.scroll_lines(1);
    let grid = state.grid_snapshot();
    assert_eq!(TerminalState::grid_row_text(&grid, 0), "line 38");
    assert_eq!(TerminalState::grid_row_text(&grid, 1), "line 39");
    assert!(TerminalState::grid_row_text(&grid, 2).starts_with("~ >clear"));
    assert_eq!(grid.cursor, None);
    state.scroll_to_bottom();
}

fn the_next_command_stacks_under_the_clear_block(state: &mut TerminalState) {
    state.process_bytes(b"ls\r\n");
    state.process_bytes(C);
    state.process_bytes(b"a\r\n");
    state.process_bytes(&d(0));
    state.process_bytes(A);
    state.process_bytes(b"~ >");
    state.process_bytes(B);
    let grid = state.grid_snapshot();
    assert!(TerminalState::grid_row_text(&grid, 0).starts_with("~ >clear"));
    assert!(TerminalState::grid_row_text(&grid, 1).starts_with("~ >ls"));
    assert_eq!(TerminalState::grid_row_text(&grid, 2), "a");
    assert_eq!(grid.cursor, Some((0, 2)));
}

/// A command that clears after real output (watch loops) starts the
/// view fresh at the clear instead of dragging the previous run in.
#[test]
fn chatty_command_that_clears_starts_a_fresh_view() {
    let mut state = TerminalState::new(80, 24, 1000, ResolvedTheme::default());
    state.process_bytes(A);
    state.process_bytes(b"~ >");
    state.process_bytes(B);
    state.process_bytes(b"loop\r\n");
    state.process_bytes(C);
    for i in 0..10 {
        state.process_bytes(format!("run1 {i}\r\n").as_bytes());
    }
    state.process_bytes(b"\x1b[3J\x1b[H\x1b[2J");
    state.process_bytes(b"run2 0\r\nrun2 1\r\n");
    state.process_bytes(&d(0));
    state.process_bytes(A);
    state.process_bytes(b"~ >");
    state.process_bytes(B);
    let grid = state.grid_snapshot();
    assert_eq!(TerminalState::grid_row_text(&grid, 0), "run2 0");
    assert_eq!(TerminalState::grid_row_text(&grid, 1), "run2 1");
    assert_eq!(grid.cursor, Some((0, 1)));
    assert_eq!(TerminalState::grid_row_text(&grid, 2), "");
}

// ---- block navigation ----

#[test]
fn block_command_at_row_reads_the_echo_and_scroll_to_block_steps() {
    let mut state = TerminalState::new(80, 24, 1000, ResolvedTheme::default());
    cycle(&mut state, "~ >", "echo one", &["one"], 0);
    for i in 0..30 {
        state.process_bytes(format!("filler {i}\r\n").as_bytes());
    }
    // Wait — filler here is inside no span; give it a real cycle.
    cycle(&mut state, "~ >", "ls -la /tmp", &["a", "b"], 0);
    state.process_bytes(A);
    state.process_bytes(b"~ >");
    state.process_bytes(B);

    // At the tail: the `ls -la /tmp` header is visible; find its row.
    let grid = state.grid_snapshot();
    let header_row = (0..grid.rows)
        .find(|&r| TerminalState::grid_row_text(&grid, r).starts_with("~ >ls -la /tmp"))
        .expect("ls header visible");
    assert_eq!(
        state.block_command_at_row(header_row).as_deref(),
        Some("ls -la /tmp")
    );
    assert_eq!(
        state.block_command_at_row(header_row + 1),
        None,
        "output row"
    );

    // Previous block: the `ls` header is on the live screen (can't
    // be scrolled to the top), so the first hop is `echo one`.
    assert!(state.scroll_to_block(-1), "there is a previous block");
    let grid = state.grid_snapshot();
    assert!(TerminalState::grid_row_text(&grid, 0).starts_with("~ >echo one"));
    assert!(!state.scroll_to_block(-1), "no block above the first");
    // Next: the `ls` header lives on the live screen, so the closest
    // the viewport can get is the tail (offset 0) with it visible.
    assert!(state.scroll_to_block(1));
    assert_eq!(state.display_offset(), 0);
    let grid = state.grid_snapshot();
    assert!(
        (0..grid.rows)
            .any(|r| TerminalState::grid_row_text(&grid, r).starts_with("~ >ls -la /tmp"))
    );
}

// ---- doubled shell integration (iTerm2 alongside Flux) ----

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

// ---- block copy gestures ----

#[test]
fn click_selects_a_block_by_any_of_its_rows_and_copy_gets_it_all() {
    let mut state = TerminalState::new(80, 24, 1000, ResolvedTheme::default());
    cycle(&mut state, "~ >", "ls", &["a", "b"], 0);
    cycle(&mut state, "~ >", "true", &[], 0);
    state.process_bytes(A);
    state.process_bytes(b"~ >");
    state.process_bytes(B);
    let grid = state.grid_snapshot();
    let header_row = (0..grid.rows)
        .find(|&r| TerminalState::grid_row_text(&grid, r).starts_with("~ >ls"))
        .expect("ls header visible");

    // Output rows select the same block as the header row.
    assert!(state.select_block_at_row(header_row + 1));
    let text = state.selected_block_text().expect("block selected");
    assert!(text.starts_with("~ >ls"), "{text:?}");
    assert!(
        text.contains("\na\n") && text.trim_end().ends_with('b'),
        "{text:?}"
    );

    // The highlight tints every row of the block, not just headers.
    let grid = state.grid_snapshot();
    let theme = ResolvedTheme::default();
    let plain_output_bg = grid.get(header_row + 3, 0).bg; // `true` block's rows
    assert_ne!(
        grid.get(header_row + 1, 0).bg,
        theme.background,
        "selected output row is tinted"
    );
    let _ = plain_output_bg;

    // A row in no block reports false (caller clears).
    assert!(!state.select_block_at_row(23));
    state.clear_block_selection();
    assert!(!state.has_block_selection());
}

#[test]
fn block_selection_steps_with_clamping_and_scrolls_into_view() {
    let mut state = TerminalState::new(80, 24, 1000, ResolvedTheme::default());
    let filler: Vec<String> = (0..30).map(|i| format!("x {i}")).collect();
    let refs: Vec<&str> = filler.iter().map(String::as_str).collect();
    cycle(&mut state, "~ >", "old", &refs, 0);
    cycle(&mut state, "~ >", "new", &["y"], 0);
    state.process_bytes(A);
    state.process_bytes(b"~ >");
    state.process_bytes(B);

    // Nothing selected + step selects the NEWEST block.
    assert!(state.select_block_step(-1));
    let text = state.selected_block_text().unwrap();
    assert!(text.starts_with("~ >new"), "{text:?}");
    // Up again: the older block, scrolled into view.
    assert!(state.select_block_step(-1));
    let text = state.selected_block_text().unwrap();
    assert!(text.starts_with("~ >old"), "{text:?}");
    assert!(state.display_offset() > 0, "scrolled up to show it");
    // Clamped at the oldest.
    assert!(!state.select_block_step(-1));
    // Back down to the newest, then clamp.
    assert!(state.select_block_step(1));
    assert!(!state.select_block_step(1));
}

#[test]
fn last_block_output_returns_exactly_the_output() {
    let mut state = TerminalState::new(80, 24, 1000, ResolvedTheme::default());
    cycle(&mut state, "~ >", "printf hi", &["hi there", "line 2"], 0);
    state.process_bytes(A);
    state.process_bytes(b"~ >");
    state.process_bytes(B);
    assert_eq!(
        state.last_block_output().as_deref(),
        Some("hi there\nline 2")
    );
    // A finished block with no output yields None, falling back to
    // the previous block is NOT wanted (copy what just happened).
    cycle(&mut state, "~ >", "true", &[], 0);
    assert_eq!(state.last_block_output(), None);
}

// ---- sticky header + duration (v0.3b) ----

#[test]
fn sticky_header_appears_only_when_the_block_header_scrolls_off() {
    let mut state = TerminalState::new(80, 24, 1000, ResolvedTheme::default());
    let output: Vec<String> = (0..40).map(|i| format!("out {i}")).collect();
    let refs: Vec<&str> = output.iter().map(String::as_str).collect();
    cycle(&mut state, "~ >", "make world", &refs, 0);
    state.process_bytes(A);
    state.process_bytes(b"~ >");
    state.process_bytes(B);

    // Tail: the header is off-screen above; its output fills the view.
    let grid = state.grid_snapshot();
    let sticky = grid.sticky_header.expect("output spans the top");
    assert_eq!(sticky.command, "make world");
    assert!(!sticky.failed);
    assert!(!sticky.running);

    // Scroll up until the real header row is at the top: no sticky.
    assert!(state.scroll_to_block(-1));
    let grid = state.grid_snapshot();
    assert!(TerminalState::grid_row_text(&grid, 0).starts_with("~ >make world"));
    assert!(grid.sticky_header.is_none(), "own header visible");
    state.scroll_to_bottom();
}

#[test]
fn sticky_header_marks_failed_and_running_blocks() {
    let mut state = TerminalState::new(80, 24, 1000, ResolvedTheme::default());
    let output: Vec<String> = (0..30).map(|i| format!("err {i}")).collect();
    let refs: Vec<&str> = output.iter().map(String::as_str).collect();
    cycle(&mut state, "~ >", "bad cmd", &refs, 2);
    state.process_bytes(A);
    state.process_bytes(b"~ >");
    state.process_bytes(B);
    let grid = state.grid_snapshot();
    let sticky = grid.sticky_header.expect("failed block spans top");
    assert!(sticky.failed);

    // A still-running command that overflowed the screen.
    let mut state = TerminalState::new(80, 24, 1000, ResolvedTheme::default());
    state.process_bytes(A);
    state.process_bytes(b"~ >");
    state.process_bytes(B);
    state.process_bytes(b"tail -f log\r\n");
    state.process_bytes(C);
    for i in 0..40 {
        state.process_bytes(format!("line {i}\r\n").as_bytes());
    }
    let grid = state.grid_snapshot();
    let sticky = grid.sticky_header.expect("running block spans top");
    assert!(sticky.running);
    assert_eq!(sticky.command, "tail -f log");
}

#[test]
fn closed_blocks_carry_a_duration_and_header_shows_it() {
    let mut state = TerminalState::new(40, 24, 1000, ResolvedTheme::default());
    cycle(&mut state, "P> ", "true", &[], 0);
    let span = state.tracker().spans().next().copied().unwrap();
    assert!(span.duration.is_some(), "C..D wall time recorded");
    // Success label: dim duration right-aligned on the header row.
    let grid = state.grid_snapshot();
    let tail: String = (30..40).map(|c| grid.get(0, c).character).collect();
    assert!(
        tail.trim_end().ends_with("ms") || tail.trim_end().ends_with('s'),
        "duration label present: {tail:?}"
    );
    let theme = ResolvedTheme::default();
    let label_col = (30..40).find(|&c| grid.get(0, c).character != ' ').unwrap();
    assert_eq!(grid.get(0, label_col).fg, theme.ansi(8), "dim, not red");
}

#[test]
fn format_duration_ranges() {
    use std::time::Duration;
    assert_eq!(format_duration(Duration::from_millis(7)), "7ms");
    assert_eq!(format_duration(Duration::from_millis(1_240)), "1.2s");
    assert_eq!(format_duration(Duration::from_secs(83)), "1m23s");
}

// ---- search (F14) ----

#[test]
fn search_focuses_newest_match_first_and_cycles() {
    let mut state = TerminalState::new(80, 24, 1000, ResolvedTheme::default());
    for i in 0..60 {
        let word = if i % 20 == 5 { "needle" } else { "hay" };
        state.process_bytes(format!("line {i} {word}\r\n").as_bytes());
    }
    // Matches at lines 5, 25, 45. Live screen shows 37..60.
    the_newest_match_is_focused_first(&mut state);
    the_match_before_is_scrolled_to_and_only_its_word_is_flagged(&mut state);
    stepping_past_either_end_wraps(&mut state);
    clearing_the_search_takes_every_flag_off(&mut state);
}

fn the_newest_match_is_focused_first(state: &mut TerminalState) {
    assert!(state.search_set("NEEDLE"), "case-insensitive literal");
    let (pos, total) = state.search_status().unwrap();
    assert_eq!(total, 3);
    assert_eq!(pos, Some(3), "newest match focused first");
    assert_eq!(state.display_offset(), 0, "already visible — no scroll");
}

fn the_match_before_is_scrolled_to_and_only_its_word_is_flagged(state: &mut TerminalState) {
    state.search_prev();
    let (pos, _) = state.search_status().unwrap();
    assert_eq!(pos, Some(2));
    assert!(
        state.display_offset() > 0,
        "scrolled to bring line 25 into view"
    );
    let grid = state.grid_snapshot();
    let focused_rows: Vec<usize> = (0..grid.rows)
        .filter(|&r| (0..grid.cols).any(|c| grid.get(r, c).flags.contains(CellFlags::SEARCH_FOCUS)))
        .collect();
    assert_eq!(focused_rows.len(), 1, "one focused row visible");
    let r = focused_rows[0];
    assert!(TerminalState::grid_row_text(&grid, r).ends_with("needle"));
    // The focused cells are exactly the word.
    let flagged: String = (0..grid.cols)
        .filter(|&c| grid.get(r, c).flags.contains(CellFlags::SEARCH_FOCUS))
        .map(|c| grid.get(r, c).character)
        .collect();
    assert_eq!(flagged, "needle");
}

fn stepping_past_either_end_wraps(state: &mut TerminalState) {
    state.search_prev();
    assert_eq!(state.search_status().unwrap().0, Some(1));
    state.search_prev();
    assert_eq!(state.search_status().unwrap().0, Some(3), "wraps to newest");
    state.search_next();
    assert_eq!(state.search_status().unwrap().0, Some(1), "wraps to oldest");
}

fn clearing_the_search_takes_every_flag_off(state: &mut TerminalState) {
    state.search_clear();
    assert!(!state.search_active());
    let grid = state.grid_snapshot();
    assert!(
            !(0..grid.rows)
                .any(|r| (0..grid.cols)
                    .any(|c| grid.get(r, c).flags.contains(CellFlags::SEARCH_MATCH))),
            "no flags after clear"
        );
}

#[test]
fn search_with_no_match_and_regex_metachars() {
    let mut state = TerminalState::new(80, 24, 1000, ResolvedTheme::default());
    state.process_bytes(b"price is $5.00 (approx)\r\n");
    assert!(
        state.search_set("$5.00 (approx)"),
        "metacharacters matched literally"
    );
    assert_eq!(state.search_status().unwrap(), (Some(1), 1));
    assert!(state.search_set("zzz"));
    assert_eq!(state.search_status().unwrap(), (None, 0));
    assert!(!state.search_set(""), "empty query clears");
    assert!(!state.search_active());
}

#[test]
fn hidden_cursor_is_reported() {
    let mut state = TerminalState::new(80, 24, 100, ResolvedTheme::default());
    state.process_bytes(b"x");
    assert!(!state.grid_snapshot().cursor_hidden);
    state.process_bytes(b"\x1b[?25l");
    assert!(state.grid_snapshot().cursor_hidden);
    state.process_bytes(b"\x1b[?25h");
    assert!(!state.grid_snapshot().cursor_hidden);
}

#[test]
fn live_prompt_in_short_session_anchors_above_it() {
    let mut state = TerminalState::new(80, 24, 1000, ResolvedTheme::default());
    state.process_bytes(b"one\r\ntwo\r\n");
    state.process_bytes(A);
    state.process_bytes(b"~ >");
    state.process_bytes(B);
    let grid = state.grid_snapshot();
    assert_eq!(TerminalState::grid_row_text(&grid, 1), "two");
    assert_eq!(
        TerminalState::grid_row_text(&grid, 2),
        "",
        "prompt row blanked"
    );
    assert_eq!(grid.cursor, Some((0, 1)), "anchor on the last output row");
}

#[test]
fn first_prompt_of_a_session_hides_entirely() {
    let mut state = TerminalState::new(80, 24, 1000, ResolvedTheme::default());
    state.process_bytes(A);
    state.process_bytes(b"~ >");
    state.process_bytes(B);
    let grid = state.grid_snapshot();
    assert_eq!(TerminalState::grid_row_text(&grid, 0), "");
    assert_eq!(grid.cursor, None);
}

#[test]
fn prompt_reappears_as_header_once_command_runs() {
    let mut state = TerminalState::new(80, 24, 1000, ResolvedTheme::default());
    state.process_bytes(A);
    state.process_bytes(b"~ >");
    state.process_bytes(B);
    state.process_bytes(b"sleep 1\r\n");
    state.process_bytes(C);
    let grid = state.grid_snapshot();
    assert_eq!(TerminalState::grid_row_text(&grid, 0), "~ >sleep 1");
    let theme = ResolvedTheme::default();
    assert_eq!(grid.get(0, 0).bg, theme.block_header, "header tinted");
    assert!(grid.get(0, 3).flags.contains(CellFlags::BOLD), "echo bold");
    assert!(
        !grid.get(0, 0).flags.contains(CellFlags::BOLD),
        "prompt not bold"
    );
    assert_eq!(
        grid.cursor,
        Some((0, 1)),
        "real cursor row anchors while running"
    );
}

#[test]
fn failed_command_gets_red_header_and_exit_label() {
    let mut state = TerminalState::new(40, 24, 1000, ResolvedTheme::default());
    cycle(&mut state, "P> ", "false", &[], 1);
    cycle(&mut state, "P> ", "true", &["ok"], 0);
    let theme = ResolvedTheme::default();
    let grid = state.grid_snapshot();
    // Row 0: failed header with `✘ 1 · <duration>` at the right edge.
    assert_eq!(grid.get(0, 0).bg, theme.block_failed);
    let row0 = TerminalState::grid_row_text(&grid, 0);
    assert!(row0.contains("✘ 1 ·"), "exit + duration: {row0:?}");
    assert!(row0.ends_with("ms") || row0.ends_with('s'));
    let label_col = (20..40).find(|&c| grid.get(0, c).character == '✘').unwrap();
    assert_eq!(grid.get(0, label_col).fg, theme.ansi(1));
    // Row 1: successful header with a dim duration.
    assert_eq!(grid.get(1, 0).bg, theme.block_header);
    let row1 = TerminalState::grid_row_text(&grid, 1);
    assert!(row1.ends_with("ms") || row1.ends_with('s'), "{row1:?}");
    // Row 2: output, untinted.
    assert_eq!(TerminalState::grid_row_text(&grid, 2), "ok");
    assert_eq!(grid.get(2, 0).bg, theme.background);
}

#[test]
fn exit_label_yields_to_a_right_prompt() {
    let mut state = TerminalState::new(20, 24, 1000, ResolvedTheme::default());
    // Prompt fills the row to the right edge (RPROMPT-style).
    cycle(&mut state, "P>             14:02", "", &[], 2);
    let grid = state.grid_snapshot();
    let tail: String = (15..20).map(|c| grid.get(0, c).character).collect();
    assert_eq!(tail, "14:02", "no room → no label");
    assert_eq!(grid.get(0, 0).bg, ResolvedTheme::default().block_failed);
}

#[test]
fn blocks_disabled_leaves_the_stream_plain() {
    let mut state = TerminalState::new(80, 24, 1000, ResolvedTheme::default());
    state.set_blocks_enabled(false);
    cycle(&mut state, "P> ", "false", &[], 1);
    state.process_bytes(A);
    state.process_bytes(b"P> ");
    state.process_bytes(B);
    let grid = state.grid_snapshot();
    let theme = ResolvedTheme::default();
    assert_eq!(grid.get(0, 0).bg, theme.background);
    assert_eq!(
        TerminalState::grid_row_text(&grid, 1),
        "P>",
        "live prompt visible"
    );
    assert_eq!(grid.cursor, Some((3, 1)));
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
fn scrolled_up_view_still_hides_live_prompt_and_keeps_offset() {
    let mut state = TerminalState::new(80, 24, 1000, ResolvedTheme::default());
    for i in 0..60 {
        state.process_bytes(format!("line {i}\r\n").as_bytes());
    }
    state.process_bytes(A);
    state.process_bytes(b"P> ");
    state.process_bytes(B);
    state.scroll_lines(10);
    let grid = state.grid_snapshot();
    assert_eq!(grid.display_offset, 10);
    // Bump 1 on top of the user's 10: 61 content rows, viewport is
    // rows 26..=49 → the bottom row shows "line 49".
    assert_eq!(TerminalState::grid_row_text(&grid, 23), "line 49");
    assert_eq!(state.display_offset(), 10, "user offset restored");
}

/// Bold text is drawn in the bright variant of its color, as iTerm
/// and Terminal.app draw it — where the color has one, and unless the
/// theme says not to.
#[test]
fn bold_text_takes_the_bright_color_when_the_theme_asks() {
    let theme = ResolvedTheme::default();
    assert!(theme.bold_is_bright, "on unless turned off");
    // One letter each: plain cyan, bold cyan, bold cyan by number,
    // bold bright cyan, bold in a color above 15, bold RGB, bold in
    // the default foreground.
    let bytes: &[u8] = b"\x1b[36ma\x1b[0m\x1b[1;36mb\x1b[0m\x1b[1;38;5;6mc\x1b[0m\
\x1b[1;96md\x1b[0m\x1b[1;38;5;200me\x1b[0m\x1b[1;38;2;1;2;3mf\x1b[0m\x1b[1mg\x1b[0m";
    let colors = |theme: ResolvedTheme| {
        let mut state = TerminalState::new(80, 24, 1000, theme);
        state.process_bytes(bytes);
        let grid = state.grid_snapshot();
        (0..7).map(|col| grid.get(0, col).fg).collect::<Vec<_>>()
    };
    let (cyan, bright_cyan) = (theme.ansi(6), theme.ansi(14));
    assert_ne!(cyan, bright_cyan);

    let on = colors(theme.clone());
    assert_eq!(on[0], cyan, "plain text keeps its color");
    assert_eq!(on[1], bright_cyan, "bold cyan is bright cyan");
    assert_eq!(on[2], bright_cyan, "also when asked for by number");
    assert_eq!(on[3], bright_cyan, "bright stays bright");
    assert_eq!(
        on[6], theme.foreground,
        "the default color has no bright one"
    );

    let off = colors(ResolvedTheme {
        bold_is_bright: false,
        ..theme
    });
    assert_eq!(off[1], cyan, "off: bold text keeps the color it was given");
    assert_eq!(off[2], cyan);
    // What has no bright variant is the same either way.
    assert_eq!((on[4], on[5]), (off[4], off[5]));
    assert_eq!(off[5], Color::from_rgb(1, 2, 3));
}

/// `ls -G` on macOS sends bold and the color as two sequences, and
/// ends with a reset of the colors alone. The folder's name is
/// bright all the same.
#[test]
fn bold_and_color_sent_apart_are_bright_together() {
    let theme = ResolvedTheme::default();
    let mut state = TerminalState::new(80, 24, 1000, theme.clone());
    state.process_bytes(b"\x1b[1m\x1b[36mfolder\x1b[39;49m\x1b[0m plain");
    let grid = state.grid_snapshot();
    assert_eq!(grid.get(0, 0).fg, theme.ansi(14), "bright cyan");
    assert_eq!(grid.get(0, 5).fg, theme.ansi(14));
    assert_eq!(
        grid.get(0, 7).fg,
        theme.foreground,
        "and plain text after it"
    );
}

fn at_prompt(cols: usize, scrollback: usize) -> TerminalState {
    let mut state = TerminalState::new(cols, 24, scrollback, ResolvedTheme::default());
    state.process_bytes(A);
    state.process_bytes(b"$ ");
    state.process_bytes(B);
    state
}

/// The last command is kept as it starts: its text as echoed, then
/// its exit code and time when it ends. It is the newest command,
/// not the first.
#[test]
fn the_last_command_is_kept_with_how_it_went() {
    let mut state = at_prompt(80, 1000);
    assert!(state.last_command().is_none());
    state.process_bytes(b"cargo build\r\n");
    state.process_bytes(C);
    let running = state.last_command().unwrap().clone();
    assert_eq!(running.text, "cargo build");
    assert_eq!(running.finished, None);

    // A second start mark is the same command.
    state.process_bytes(C);
    assert_eq!(state.last_command().unwrap().started, running.started);

    state.process_bytes(b"error\r\n\x1b]133;D;101\x1b\\");
    let (code, _) = state.last_command().unwrap().finished.unwrap();
    assert_eq!(code, Some(101));

    state.process_bytes(A);
    state.process_bytes(b"$ ");
    state.process_bytes(B);
    state.process_bytes(b"ls -la\r\n");
    state.process_bytes(C);
    assert_eq!(state.last_command().unwrap().text, "ls -la");
    // A new prompt with no end mark: the command is over all the same.
    state.process_bytes(A);
    assert!(state.last_command().unwrap().finished.is_some());
}

/// A command that wraps is read as typed; one continued on a second
/// line is joined with a single space; wide characters are not
/// doubled.
#[test]
fn a_long_or_many_line_command_is_read_as_typed() {
    let mut state = at_prompt(20, 1000);
    state.process_bytes(b"echo aaaaaaaaaaaaaaaaaaaaaaaaa\r\n");
    state.process_bytes(C);
    assert_eq!(
        state.last_command().unwrap().text,
        "echo aaaaaaaaaaaaaaaaaaaaaaaaa"
    );
    state.process_bytes(b"\x1b]133;D;0\x1b\\");

    let mut state = at_prompt(80, 1000);
    state.process_bytes("echo 日本 \\\r\n> b\r\n".as_bytes());
    state.process_bytes(C);
    assert_eq!(state.last_command().unwrap().text, "echo 日本 \\ > b");
}

/// Output written over an idle prompt can push the prompt's rows out
/// of the scrollback, or clear them, before the next command starts.
/// Reading the command then must not panic, and must not take the
/// output for the command.
#[test]
fn a_prompt_buried_or_cleared_before_its_command_is_survived() {
    let mut state = at_prompt(80, 100);
    for i in 0..3000 {
        state.process_bytes(format!("background line {i}\r\n").as_bytes());
    }
    state.process_bytes(b"ls\r\n");
    state.process_bytes(C);
    let text = &state.last_command().unwrap().text;
    assert!(text.chars().count() <= 400, "{} chars", text.len());

    let mut state = at_prompt(80, 100);
    for i in 0..60 {
        state.process_bytes(format!("background line {i}\r\n").as_bytes());
    }
    state.process_bytes(b"\x1b[3J");
    state.process_bytes(b"ls\r\n");
    state.process_bytes(C);
    assert!(state.last_command().unwrap().text.chars().count() <= 400);

    // Still on screen, but a long way down: only the first rows of
    // the echo are the command.
    let mut state = at_prompt(80, 10_000);
    for i in 0..500 {
        state.process_bytes(format!("background line {i}\r\n").as_bytes());
    }
    state.process_bytes(C);
    assert!(state.last_command().unwrap().text.chars().count() <= 400);
}

/// A command started while a full-screen program has the screen is
/// still a new command, with no text to show.
#[test]
fn a_command_begun_on_the_alt_screen_is_a_new_command() {
    let mut state = at_prompt(80, 1000);
    state.process_bytes(b"first\r\n");
    state.process_bytes(C);
    state.process_bytes(b"\x1b]133;D;0\x1b\\");
    state.process_bytes(b"\x1b[?1049h");
    state.process_bytes(C);
    let last = state.last_command().unwrap();
    assert_eq!(last.finished, None);
    assert_eq!(last.text, "");
}

/// The status sequences a real Claude Code turn sent on 2026-12-15
/// (v2.1.x, captured from a pty with the question answered), in
/// order, through the whole terminal: the question is answered once,
/// each report is the pane's status, and a new prompt forgets them.
#[test]
fn a_real_agents_status_reports_are_followed() {
    let mut state = at_prompt(80, 1000);
    state.process_bytes(b"claude\r\n");
    state.process_bytes(C);
    the_status_question_is_answered_once_in_its_place(&mut state);
    each_report_becomes_the_status(&mut state);
    a_blocked_report_carries_its_kind_and_words(&mut state);
    a_report_cut_in_two_is_one_and_a_new_prompt_forgets_all(&mut state);
}

/// What the program here last said it is doing.
fn said(state: &TerminalState) -> Option<crate::status::State> {
    state.program_status().map(|said| said.state)
}

fn the_status_question_is_answered_once_in_its_place(state: &mut TerminalState) {
    use crate::status::ANSWER;
    assert!(state.drain_events().is_empty());
    state.process_bytes(b"\x1b[>0q\x1b[?u\x1b]7501;?\x07\x1b[c");
    // Answered once, and before the answer to "what terminal are
    // you" that was asked after it: a program may take the other
    // order for a no.
    let written: Vec<String> = state
        .drain_events()
        .into_iter()
        .filter_map(|event| match event {
            TermEvent::PtyWrite(text) => Some(text),
            _ => None,
        })
        .collect();
    assert_eq!(written.iter().filter(|text| *text == ANSWER).count(), 1);
    assert_eq!(written.last().map(|text| text.ends_with('c')), Some(true));
    // (The keyboard question asked first is answered first.)
    assert_eq!(written.first().map(String::as_str), Some("\x1b[?0u"));
    assert_eq!(
        written.iter().position(|text| text == ANSWER),
        Some(written.len() - 2),
        "just ahead of the last answer"
    );
    assert_eq!(state.program_status(), None);
    assert!(!state.take_program_status_changed());
}

fn each_report_becomes_the_status(state: &mut TerminalState) {
    use crate::status::State;
    state.process_bytes(b"\x1b]7501;state=idle:app=claude-code\x07");
    assert_eq!(said(state), Some(State::Idle));
    assert!(state.take_program_status_changed());
    assert!(!state.take_program_status_changed());
    state.process_bytes(b"\x1b]7501;state=working:app=claude-code\x07");
    assert_eq!(said(state), Some(State::Working));
    state.process_bytes(b"\x1b]0;Greeting reply\x07");
    state.process_bytes(b"\x1b]7501;state=done:app=claude-code\x07");
    assert_eq!(said(state), Some(State::Done));
    assert_eq!(
        state.program_status().unwrap().app.as_deref(),
        Some("claude-code")
    );
}

/// What Grok's CLI sent at startup the same day: stopped on its
/// "Trust this folder?" question.
fn a_blocked_report_carries_its_kind_and_words(state: &mut TerminalState) {
    use crate::status::State;
    state.process_bytes(
        b"\x1b]7501;state=blocked:kind=permission:app=grok:msg=VHJ1c3QgdGhpcyBmb2xkZXI/\x07",
    );
    let grok = state.program_status().unwrap();
    assert_eq!(grok.state, State::Blocked);
    assert_eq!(grok.kind, Some(crate::status::Kind::Permission));
    assert_eq!(grok.msg.as_deref(), Some("Trust this folder?"));
}

fn a_report_cut_in_two_is_one_and_a_new_prompt_forgets_all(state: &mut TerminalState) {
    // A report cut in two by a read is still one report.
    state.process_bytes(b"\x1b]7501;state=wor");
    state.process_bytes(b"king\x1b\\");
    assert_eq!(said(state), Some(crate::status::State::Working));

    state.process_bytes(b"\x1b]133;D;0\x1b\\");
    state.process_bytes(A);
    assert_eq!(said(state), None, "the shell is back: nothing stands");
    assert!(state.take_program_status_changed());
}

fn answers(state: &TerminalState) -> usize {
    state
        .drain_events()
        .into_iter()
        .filter(|event| matches!(event, TermEvent::PtyWrite(text) if text == crate::status::ANSWER))
        .count()
}

/// The status question is answered for a running command, not at an
/// idle prompt (the answer would land on the command line), and a
/// flood of questions in one read gets one answer. A shell that
/// marks nothing is always answered.
#[test]
fn the_status_question_is_answered_only_where_it_is_safe() {
    let mut state = at_prompt(80, 1000);
    state.process_bytes(b"\x1b]7501;?\x07");
    assert_eq!(answers(&state), 0, "at the prompt");
    state.process_bytes(b"cat x\r\n");
    state.process_bytes(C);
    state.process_bytes(&b"\x1b]7501;?\x07".repeat(500));
    assert_eq!(answers(&state), 1, "one for a flood");
    state.process_bytes(b"\x1b]7501;?\x07");
    assert_eq!(answers(&state), 1, "and again when asked again");

    let mut plain = TerminalState::new(80, 24, 1000, ResolvedTheme::default());
    plain.process_bytes(b"\x1b]7501;?\x07");
    assert_eq!(answers(&plain), 1, "no shell marks: answered");
}

/// What a program said stands only for its own command: a report
/// made at the prompt is gone when a command starts, one made by a
/// command is gone when it ends, and a reset forgets all.
#[test]
fn a_programs_word_stands_only_for_its_own_command() {
    let said = |state: &TerminalState| state.program_status().map(|said| said.state);
    let mut state = at_prompt(80, 1000);
    state.process_bytes(b"\x1b]7501;state=blocked\x07");
    assert!(said(&state).is_some());
    state.process_bytes(b"vim\r\n");
    state.process_bytes(C);
    assert_eq!(said(&state), None, "said at the prompt, not by vim");

    state.process_bytes(b"\x1b]7501;state=working\x07");
    state.process_bytes(b"\x1b]133;D;0\x1b\\");
    assert_eq!(said(&state), None, "its command has ended");

    state.process_bytes(b"\x1b]7501;state=working\x07");
    state.process_bytes(b"\x1b[!p");
    assert!(said(&state).is_some(), "a soft reset keeps it");
    state.process_bytes(b"\x1bc");
    assert_eq!(said(&state), None, "a full reset does not");

    state.process_bytes(b"\x1b]7501;state=working\x07");
    state.forget_program_status();
    assert_eq!(said(&state), None);
    assert!(state.take_program_status_changed());
}

/// The shell's integration tells Flux what it can run; each report
/// replaces the last, and a shell that says nothing is known as such.
#[test]
fn the_shells_names_are_kept_as_last_reported() {
    let mut state = at_prompt(80, 1000);
    assert!(state.shell_names().is_none());
    state.process_bytes(b"\x1b]7770;names;git gs  ls\x1b\\");
    let names = state.shell_names().unwrap();
    assert_eq!(names.len(), 3);
    assert!(names.contains("gs") && names.contains("ls"));
    state.process_bytes(b"\x1b]7770;names;git\x07");
    assert_eq!(state.shell_names().unwrap().len(), 1);
    // Not Flux's message: nothing changes.
    state.process_bytes(b"\x1b]7770;other;x y\x07\x1b]7770;names\x07");
    assert_eq!(state.shell_names().unwrap().len(), 1);
    assert!(state.take_shell_names_changed());
    assert!(!state.take_shell_names_changed());
    // An empty list is not a shell's word: every command would look
    // missing.
    state.process_bytes(b"\x1b]7770;names;\x07\x1b]7770;names;   \x07");
    assert_eq!(state.shell_names().unwrap().len(), 1);
    assert!(!state.take_shell_names_changed());
    // An over-long name is passed over.
    let long = format!("\x1b]7770;names;ok {}\x07", "x".repeat(200));
    state.process_bytes(long.as_bytes());
    assert_eq!(state.shell_names().unwrap().len(), 1);
    assert!(state.shell_names().unwrap().contains("ok"));
}

/// Reversed text (SGR 7) swaps the text's color and the background's:
/// with the default colors, with colors of its own, and on a blank —
/// the status line of `less` is mostly blanks. SGR 27 puts it back.
#[test]
fn reversed_text_swaps_its_colors() {
    let theme = ResolvedTheme::default();
    let mut state = TerminalState::new(80, 24, 1000, theme.clone());
    state.process_bytes(b"\x1b[7ma \x1b[27mb\x1b[31;44;7mc\x1b[0md");
    let grid = state.grid_snapshot();
    let colors = |col| (grid.get(0, col).fg, grid.get(0, col).bg);
    assert_eq!(colors(0), (theme.background, theme.foreground), "reversed");
    assert_eq!(colors(1), (theme.background, theme.foreground), "a blank");
    assert_eq!(colors(2), (theme.foreground, theme.background), "put back");
    assert_eq!(
        colors(3),
        (theme.ansi(4), theme.ansi(1)),
        "red on blue, reversed"
    );
    assert_eq!(colors(4), (theme.foreground, theme.background));
}

/// A program may ask for the newer keyboard protocol; the terminal
/// keeps its stack of modes short, and takes the modes off when the
/// command ends — a program that died without tidying up must not
/// leave Ctrl+C arriving as a sequence that interrupts nothing.
#[test]
fn the_keyboard_mode_is_bounded_and_ends_with_its_command() {
    let mut state = at_prompt(80, 1000);
    state.process_bytes(b"claude\r\n");
    state.process_bytes(C);
    assert!(!state.keyboard_asked().tell_apart);
    state.process_bytes(b"\x1b[>5u");
    assert!(state.keyboard_asked().tell_apart);
    state.process_bytes(b"\x1b[<u");
    assert!(!state.keyboard_asked().tell_apart, "popped by the program");

    // Thousands of pushes (a hostile file, `cat` to the screen) are
    // survived, and one pop per push kept still unwinds them.
    state.process_bytes(&b"\x1b[>1u".repeat(5000));
    assert!(state.keyboard_asked().tell_apart);
    state.process_bytes(&b"\x1b[<u".repeat(40));
    assert!(
        !state.keyboard_asked().tell_apart,
        "the stack was kept short"
    );

    // Left on by a program that is gone: off at the command's end.
    state.process_bytes(b"\x1b[>1u");
    state.process_bytes(b"\x1b]133;D;137\x1b\\");
    assert!(!state.keyboard_asked().tell_apart);
    state.process_bytes(b"\x1b[>1u");
    state.process_bytes(A);
    assert!(!state.keyboard_asked().tell_apart, "and at a new prompt");

    // A full-screen program's mode is its screen's own: the main
    // screen's is untouched by it.
    state.process_bytes(b"\x1b[?1049h\x1b[>1u");
    assert!(state.keyboard_asked().tell_apart);
    state.process_bytes(b"\x1b[?1049l");
    assert!(!state.keyboard_asked().tell_apart);
    state.process_bytes(b"\x1b[>1u\x1bc");
    assert!(!state.keyboard_asked().tell_apart, "a reset clears it");
}

/// Links on the screen: a URL that wraps is one link over both rows;
/// one a program marked (OSC 8) keeps its own target, over a wrap
/// too, and a URL written on those cells does not make a second; one
/// with a wide character in it is whole; and one whose line runs off
/// the bottom of the screen is not offered at all.
#[test]
fn links_are_found_across_wraps_marks_and_wide_characters() {
    let mut state = TerminalState::new(20, 4, 100, ResolvedTheme::default());
    state.process_bytes(b"go https://example.com/abcdef now\r\n");
    let grid = state.grid_snapshot();
    assert_eq!(grid.links.len(), 1);
    let link = &grid.links[0];
    assert_eq!(link.target, "https://example.com/abcdef");
    assert_eq!(link.cells.first(), Some(&(0, 3)));
    assert_eq!(
        link.cells.last(),
        Some(&(1, 8)),
        "it runs on to the next row"
    );
    assert_eq!(
        grid.link_at(1, 2).map(|l| l.target.as_str()),
        Some(link.target.as_str())
    );
    assert!(grid.link_at(1, 9).is_none());

    let mut state = TerminalState::new(20, 4, 100, ResolvedTheme::default());
    state.process_bytes(
        "\x1b]8;;https://real.example/\x1b\\see https://shown.example/long\x1b]8;;\x1b\\\r\n"
            .as_bytes(),
    );
    let grid = state.grid_snapshot();
    assert_eq!(grid.links.len(), 1, "{:?}", grid.links);
    assert_eq!(grid.links[0].target, "https://real.example/");
    assert_eq!(grid.links[0].cells.len(), 30, "all of it, over the wrap");

    let mut state = TerminalState::new(40, 4, 100, ResolvedTheme::default());
    state.process_bytes("https://例.com/x y\r\n".as_bytes());
    let grid = state.grid_snapshot();
    assert_eq!(grid.links[0].target, "https://例.com/x");

    // Four rows; the URL starts on the last and wraps on below it.
    let mut state = TerminalState::new(20, 4, 100, ResolvedTheme::default());
    state.process_bytes(b"a\r\nb\r\nc\r\nhttps://example.com/secret-token-and-more");
    state.scroll_lines(1);
    let grid = state.grid_snapshot();
    assert!(
        grid.links.is_empty(),
        "half a URL is not a link: {:?}",
        grid.links
    );
    state.scroll_lines(-1);
    assert_eq!(state.grid_snapshot().links.len(), 1, "all of it on show");
}

/// A block's text is read from the grid a row at a time. A row
/// number past the bottom of the screen names no row of the grid:
/// it is left out, not asked for (asking ends the program).
#[test]
fn a_row_below_the_screen_is_not_read() {
    let mut state = TerminalState::new(20, 4, 100, ResolvedTheme::default());
    state.process_bytes(b"one\r\ntwo\r\n");
    let history = state.term.grid().history_size();
    let first = state.tracker.abs(history, 0);
    // The screen is four rows; ask for forty.
    let text = state.rows_as_text(first..=first + 40, history, 0);
    assert_eq!(text, "one\ntwo", "the screen's rows and no more");
}

/// Blocks are numbered against the main screen's scrollback. While a
/// full-screen program is up the grid in front is its own, with
/// none: a change of width there, or a read of a block's text, must
/// not ask that grid for the blocks' rows. And the blocks are still
/// there, on the right rows, when the program leaves.
#[test]
fn blocks_outlive_a_width_change_under_a_full_screen_program() {
    let block = |state: &mut TerminalState, command: &str, lines: usize| {
        state.process_bytes(
            format!("\x1b]133;A\x07$ \x1b]133;B\x07{command}\r\n\x1b]133;C\x07").as_bytes(),
        );
        for i in 0..lines {
            state.process_bytes(format!("{command} line {i}\r\n").as_bytes());
        }
        state.process_bytes(b"\x1b]133;D;0\x07");
    };
    let headers = |state: &TerminalState| {
        let history = state.term.grid().history_size();
        state
            .tracker
            .spans()
            .map(|span| {
                let line = state.tracker.line(history, span.prompt_start);
                state.logical_line_text(line)
            })
            .collect::<Vec<_>>()
    };
    let mut state = TerminalState::new(80, 24, 1000, ResolvedTheme::default());
    for (i, lines) in [3, 40, 2, 60, 5, 1].into_iter().enumerate() {
        block(&mut state, &format!("cmd{i}"), lines);
    }
    state.process_bytes(b"\x1b]133;A\x07$ \x1b]133;B\x07vim\r\n\x1b]133;C\x07");
    let before = headers(&state);
    assert_eq!(before.len(), 7);
    assert!(before.first().is_some_and(|text| text.contains("cmd0")));
    assert!(state.select_block_step(-1));

    // Among other modes, as programs send it.
    state.process_bytes(b"\x1b[?1049;2004h");
    assert!(state.is_alt_screen());
    drop(state.selected_block_text());
    drop(state.last_block_output());
    state.resize(60, 24);
    drop(state.grid_snapshot());
    drop(state.selected_block_text());
    state.resize(47, 20);
    drop(state.grid_snapshot());

    state.process_bytes(b"\x1b[?1049l");
    assert_eq!(headers(&state), before, "each block, on its own header");
    drop(state.grid_snapshot());
    state.resize(100, 30);
    assert_eq!(headers(&state), before);

    // A program that takes the screen and gives it back with no
    // change of width leaves the blocks as they were.
    state.process_bytes(b"\x1b[?1049h");
    state.resize(100, 28);
    state.process_bytes(b"\x1b[?1049l");
    assert_eq!(headers(&state), before);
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

/// A terminal with no columns or no rows is not a size: it is
/// refused, and the terminal stays as it was.
#[test]
fn a_size_of_nothing_is_refused() {
    let mut state = TerminalState::new(20, 4, 100, ResolvedTheme::default());
    state.process_bytes(b"one\r\n");
    state.resize(0, 4);
    state.resize(20, 0);
    state.resize(0, 0);
    assert_eq!((state.cols(), state.rows()), (20, 4));
    state.resize(10, 3);
    assert_eq!((state.cols(), state.rows()), (10, 3));
}
