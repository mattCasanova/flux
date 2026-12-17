//! Tests for `TerminalState` as a whole: bytes in, what the pane
//! shows and reports out. Each area has a file; the marks, the
//! command cycle and the helpers that read rows back are here.

use super::*;

mod block_ids;
mod block_nav;
mod block_text;
mod blocks;
mod cells;
mod clear_to_prompt;
mod clears;
mod clipboard;
mod commands;
mod dice;
mod feed;
mod hover;
mod keyboard;
mod marks;
mod modes;
mod program;
mod prompt;
mod prompt_redraw;
mod reflow;
mod reflow_count;
mod reflow_cursor;
mod reflow_generated;
mod reflow_history;
mod rerun;
mod rerun_generated;
mod rerun_keys;
mod rerun_width;
mod resize;
mod resize_steps;
mod screen_text;
mod scroll;
mod search;
mod search_more;
mod switch;
mod switch_width;
mod view_colors;
mod view_decorate;
mod view_plan;
mod viewport;
mod whole;

const A: &[u8] = b"\x1b]133;A\x1b\\";
const B: &[u8] = b"\x1b]133;B\x1b\\";
const C: &[u8] = b"\x1b]133;C\x1b\\";

fn d(code: i32) -> Vec<u8> {
    format!("\x1b]133;D;{code}\x1b\\").into_bytes()
}

/// One full cycle: prompt on `prompt` (may hold a newline for a
/// two-line prompt), echo `cmd`, `output` lines, exit `code`.
fn cycle(state: &mut TerminalState, prompt: &str, cmd: &str, output: &[&str], code: i32) {
    state.feed(A);
    state.feed(prompt.as_bytes());
    state.feed(B);
    state.feed(cmd.as_bytes());
    state.feed(b"\r\n");
    state.feed(C);
    for line in output {
        state.feed(format!("{line}\r\n").as_bytes());
    }
    state.feed(&d(code));
}

/// The (row, col) of every cell of `grid` that wears `flag`.
fn flagged(grid: &TerminalGrid, flag: CellFlags) -> Vec<(usize, usize)> {
    (0..grid.rows)
        .flat_map(|row| (0..grid.cols).map(move |col| (row, col)))
        .filter(|&(row, col)| grid.get(row, col).flags.contains(flag))
        .collect()
}

/// The row of `grid` that sits on the input box at the tail, where
/// the band is over all the rows; `None` when the band fills the view.
pub(in crate::state) fn foot_row(grid: &TerminalGrid) -> Option<usize> {
    assert_eq!(
        grid.gap.at, 0,
        "the band is over all the rows only at the tail"
    );
    (grid.rows - 1).checked_sub(grid.gap.rows)
}

fn at_prompt(cols: usize, scrollback: usize) -> TerminalState {
    let mut state = TerminalState::new(cols, 24, scrollback, ResolvedTheme::default());
    state.feed(A);
    state.feed(b"$ ");
    state.feed(B);
    state
}

impl TerminalState {
    /// Feed `bytes` as read just now: most tests do not care when.
    pub(crate) fn feed(&mut self, bytes: &[u8]) {
        self.process_bytes(bytes, std::time::Instant::now());
    }

    #[cfg(test)]
    pub(crate) const fn tracker(&self) -> &SpanTracker {
        &self.tracker
    }

    #[cfg(test)]
    pub(crate) fn tracker_live_prompt(&self) -> Option<(AbsRow, AbsRow)> {
        self.tracker.live_prompt()
    }

    #[cfg(test)]
    pub(crate) fn debug_spans(&self) -> Vec<Span> {
        self.tracker.spans().copied().collect()
    }

    /// Text of one grid line (grid coordinates: 0 = top of screen,
    /// negative = history), trailing blanks trimmed.
    #[cfg(test)]
    pub(crate) fn row_text(&self, line: i32) -> String {
        let row = &self.term.grid()[Line(line)];
        (0..self.cols)
            .map(|c| row[Column(c)].c)
            .collect::<String>()
            .trim_end()
            .to_string()
    }

    /// `row_text` addressed by absolute row.
    #[cfg(test)]
    pub(crate) fn debug_row_text_abs(&self, abs: AbsRow) -> String {
        let history = self.term.grid().history_size();
        self.row_text(num::i32_from_i64(self.tracker.line(history, abs)))
    }

    /// Text of a viewport row of a snapshot, trailing blanks trimmed.
    #[cfg(test)]
    fn grid_row_text(grid: &TerminalGrid, row: usize) -> String {
        (0..grid.cols)
            .map(|c| grid.get(row, c).character)
            .collect::<String>()
            .trim_end()
            .to_string()
    }
}
