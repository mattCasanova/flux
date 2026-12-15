//! Blocks as things to act on: which block a row belongs to, the
//! selected block, stepping between blocks, and their text.

use super::{AbsRow, Column, Dimensions, Line, Scroll, Span, TerminalState, num};

/// The most of a command's echo that is read back: output written
/// over an idle prompt can put thousands of rows between the prompt
/// and the command's start, and none of that is the command.
const COMMAND_ROWS: i64 = 8;
const COMMAND_CHARS: usize = 400;

impl TerminalState {
    /// The command text of the block whose header row is at viewport
    /// `row` (the row as painted by the last snapshot). Reads the echo
    /// cells — from the prompt's end column through the header's last
    /// row — so it works for any prompt without knowing its shape.
    #[must_use]
    pub fn block_command_at_row(&self, row: usize) -> Option<String> {
        if !self.blocks_enabled || self.is_alt_screen() {
            return None;
        }
        let history = self.term.grid().history_size();
        let offset = self.display_offset() + self.view_bump;
        let abs = self.tracker.abs(
            history,
            num::i32_from_usize(row) - num::i32_from_usize(offset),
        );
        let span = *self
            .tracker
            .spans()
            .find(|s| !s.at_prompt() && s.prompt_start <= abs && abs < s.header_end())?;
        self.command_of(&span)
    }

    /// The command line of the span that has just begun to run: the
    /// newest one.
    pub(super) fn running_command_text(&self) -> Option<String> {
        let span = *self.tracker.spans().last()?;
        self.command_of(&span)
    }

    /// The command text echoed in `span`'s header rows: at most
    /// [`COMMAND_ROWS`] rows and [`COMMAND_CHARS`] characters of it.
    /// Rows that have left the grid (pushed out of the scrollback, or
    /// cleared) are passed over: this runs on every command, on
    /// whatever the screen holds.
    fn command_of(&self, span: &Span) -> Option<String> {
        use alacritty_terminal::term::cell::Flags;
        let grid = self.term.grid();
        let history = grid.history_size();
        let (echo_row, echo_col) = span.prompt_end?;
        let last_row = span.header_end().min(echo_row + COMMAND_ROWS);
        let mut text = String::new();
        // A row that ran on into the next is joined to it as it was
        // typed; rows that ended are joined with a space.
        let mut ran_on = true;
        for r in echo_row..last_row {
            let line = self.tracker.line(history, r);
            if line < -(num::i64_from_usize(history)) || line >= num::i64_from_usize(self.rows) {
                continue;
            }
            let grid_row = &grid[Line(num::i32_from_i64(line))];
            let from = if r == echo_row { echo_col } else { 0 };
            let mut row_text = String::new();
            let mut wraps = false;
            for col in from..self.cols.min(grid.columns()) {
                let cell = &grid_row[Column(col)];
                wraps = cell.flags.contains(Flags::WRAPLINE);
                if cell.flags.contains(Flags::WIDE_CHAR_SPACER) || cell.c == '\0' {
                    continue;
                }
                row_text.push(cell.c);
            }
            if !ran_on {
                text.push(' ');
            }
            text.push_str(if wraps {
                &row_text
            } else {
                row_text.trim_end()
            });
            ran_on = wraps;
            if text.chars().count() >= COMMAND_CHARS {
                break;
            }
        }
        let text: String = text.trim().chars().take(COMMAND_CHARS).collect();
        (!text.is_empty()).then_some(text)
    }

    /// Select the block covering viewport `row` (header OR output) —
    /// the single-click gesture. The whole block gets the highlight
    /// tint; identity is the span's `prompt_start`, so it survives
    /// scrolling. Returns false when the row is in no block (the
    /// caller clears any existing selection then).
    pub fn select_block_at_row(&mut self, row: usize) -> bool {
        if !self.blocks_enabled || self.is_alt_screen() {
            return false;
        }
        let history = self.term.grid().history_size();
        let offset = self.display_offset() + self.view_bump;
        let abs = self.tracker.abs(
            history,
            num::i32_from_usize(row) - num::i32_from_usize(offset),
        );
        let span = self
            .tracker
            .spans()
            .find(|s| !s.at_prompt() && s.prompt_start <= abs && abs < s.end.unwrap_or(AbsRow::MAX))
            .copied();
        match span {
            Some(span) => {
                self.selected_block = Some(span.prompt_start);
                true
            }
            None => false,
        }
    }

    /// Select no block.
    pub const fn clear_block_selection(&mut self) {
        self.selected_block = None;
    }

    /// Whether a block is selected.
    #[must_use]
    pub const fn has_block_selection(&self) -> bool {
        self.selected_block.is_some()
    }

    /// Move the block selection to the previous (`-1`) / next (`+1`)
    /// block, scrolling it into view. With nothing selected, selects
    /// the newest block. Clamps at both ends.
    pub fn select_block_step(&mut self, step: i32) -> bool {
        if !self.blocks_enabled || self.is_alt_screen() {
            return false;
        }
        let starts: Vec<AbsRow> = self
            .tracker
            .spans()
            .filter(|s| !s.at_prompt())
            .map(|s| s.prompt_start)
            .collect();
        if starts.is_empty() {
            return false;
        }
        let target = match self
            .selected_block
            .and_then(|id| starts.iter().position(|&s| s == id))
        {
            None => starts.len() - 1,
            Some(idx) => {
                let next = num::i64_from_usize(idx) + i64::from(step);
                if next < 0 || next >= num::i64_from_usize(starts.len()) {
                    return false; // clamp — no wrap, edges are edges
                }
                num::usize_from_i64(next)
            }
        };
        self.selected_block = Some(starts[target]);
        self.ensure_block_visible(starts[target]);
        true
    }

    /// Scroll so the selected block's header is on screen (top-aligned
    /// when it was off-screen; no scroll when already visible).
    pub(super) fn ensure_block_visible(&mut self, prompt_start: AbsRow) {
        let history = self.term.grid().history_size();
        let offset = num::i64_from_usize(self.display_offset());
        let line = self.tracker.line(history, prompt_start);
        let top = -offset;
        let bottom = top + num::i64_from_usize(self.rows);
        if line >= top && line < bottom {
            return;
        }
        let want = (-line).clamp(0, num::i64_from_usize(history));
        self.term
            .scroll_display(Scroll::Delta(num::i32_from_i64(want - offset)));
    }

    /// Full text (command + output) of the selected block, for Cmd+C
    /// when no text selection exists.
    #[must_use]
    pub fn selected_block_text(&self) -> Option<String> {
        let id = self.selected_block?;
        let span = *self.tracker.spans().find(|s| s.prompt_start == id)?;
        let history = self.term.grid().history_size();
        let last_abs = match self.tracker.effective_end(&span) {
            Some(end) => (end - 1).max(span.prompt_start),
            None => self
                .tracker
                .abs(history, self.term.grid().cursor.point.line.0)
                .max(span.prompt_start),
        };
        let top = -(num::i64_from_usize(history));
        let out = self.rows_as_text(span.prompt_start..=last_abs, history, top);
        (!out.is_empty()).then_some(out)
    }

    /// Join a range of absolute rows into copyable text: soft-wrapped
    /// rows concatenate (no newline, no trim — the wrap is a rendering
    /// artifact), hard line ends get trimmed + newline.
    pub(super) fn rows_as_text(
        &self,
        range: std::ops::RangeInclusive<AbsRow>,
        history: usize,
        top: i64,
    ) -> String {
        let mut out = String::new();
        for abs in range {
            let line = self.tracker.line(history, abs);
            if line < top {
                continue;
            }
            // A block's rows end at the cursor, so none is under the
            // screen. One that claims to be is not read: the grid
            // has nothing there, and asking it would end the
            // program.
            if line >= num::i64_from_usize(self.rows) {
                log::error!("a block's row {abs} is below the screen; its text is left out");
                break;
            }
            let grid_row = &self.term.grid()[Line(num::i32_from_i64(line))];
            let mut row_text = String::new();
            for col in 0..self.cols {
                let ch = grid_row[Column(col)].c;
                if ch != '\0' {
                    row_text.push(ch);
                }
            }
            if self.row_wraps(line) {
                out.push_str(&row_text);
            } else {
                out.push_str(row_text.trim_end());
                out.push('\n');
            }
        }
        out.trim_end().to_string()
    }

    /// The output text of the most recent finished block, trailing    /// The output text of the most recent finished block, trailing
    /// whitespace trimmed per line — Cmd+Shift+C's "copy what just
    /// happened" without a selection. None when there is no finished
    /// block or its rows have left scrollback.
    #[must_use]
    pub fn last_block_output(&self) -> Option<String> {
        let history = self.term.grid().history_size();
        let span = *self.tracker.spans().rev().find(|s| s.is_closed())?;
        let start = span.output_start?;
        let end = (span.end? - 1).max(start);
        if end < start || span.end? <= start {
            return None;
        }
        let top = -(num::i64_from_usize(history));
        let out = self.rows_as_text(start..=end, history, top);
        (!out.is_empty()).then_some(out)
    }

    /// Scroll so the previous (`-1`) / next (`+1`) block header sits at
    /// the top of the viewport. Returns false when there is none.
    pub fn scroll_to_block(&mut self, step: i32) -> bool {
        if !self.blocks_enabled || self.is_alt_screen() {
            return false;
        }
        let history = self.term.grid().history_size();
        let offset = num::i64_from_usize(self.display_offset());
        // Absolute row currently at the top of the viewport.
        let top = self.tracker.abs(history, -num::i32_from_i64(offset));
        let target = if step < 0 {
            // Nearest header above the viewport top. Headers already in
            // view can't be brought to the top (the viewport can't
            // scroll below the tail), so they're not "previous".
            self.tracker
                .spans()
                .filter(|s| !s.at_prompt() && s.prompt_start < top)
                .map(|s| s.prompt_start)
                .max()
        } else {
            self.tracker
                .spans()
                .filter(|s| !s.at_prompt() && s.prompt_start > top)
                .map(|s| s.prompt_start)
                .min()
        };
        let Some(target) = target else { return false };
        let line = self.tracker.line(history, target);
        // offset that puts `line` at viewport row 0: row = line + offset.
        let want = (-line).clamp(0, num::i64_from_usize(history));
        self.term
            .scroll_display(Scroll::Delta(num::i32_from_i64(want - offset)));
        true
    }
}
