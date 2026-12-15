//! Carrying blocks through a width change: fingerprint each block by
//! its logical lines before the reflow, find it again after.

use super::{Dimensions, Span, TerminalState, num};

/// What a block looks like independent of row numbers — captured
/// before a column reflow, re-located after. Reflow preserves LOGICAL
/// lines (text between hard newlines) exactly; only the wrapping
/// changes, so header text + logical-line counts identify a block on
/// both sides of the resize.
pub(super) struct SpanFingerprint {
    /// Trimmed text of the header's first logical line.
    header_text: String,
    /// Logical lines in the header region (multi-line prompts).
    header_lines: usize,
    /// Logical lines in the whole block (closed spans only).
    total_lines: Option<usize>,
    /// Char offset of the command echo within the first logical line.
    echo_offset: Option<usize>,
    exit_code: Option<i32>,
    started_at: Option<std::time::Instant>,
    duration: Option<std::time::Duration>,
    /// This block held the block-selection highlight.
    selected: bool,
}

impl TerminalState {
    /// True when grid `line` continues onto the next row (soft wrap).
    pub(super) fn row_wraps(&self, line: i64) -> bool {
        let last_col = self.cols.saturating_sub(1);
        let Some(cell) = self
            .grid_row(line)
            .and_then(|row| row.into_iter().nth(last_col))
        else {
            log::error!(
                "the grid has no cell at line {line}, column {last_col}; the row is taken not to wrap"
            );
            return false;
        };
        cell.flags
            .contains(alacritty_terminal::term::cell::Flags::WRAPLINE)
    }

    /// Text of the logical line starting at grid `line` (joined across
    /// soft wraps, trailing blanks trimmed).
    pub(super) fn logical_line_text(&self, line: i64) -> String {
        let bottom = num::i64_from_usize(self.rows);
        let mut text = String::new();
        let mut l = line;
        loop {
            let Some(row) = self.grid_row(l) else {
                log::error!("the grid has no line {l}; its text is left out of the line");
                break;
            };
            text.extend(
                row.into_iter()
                    .take(self.cols)
                    .map(|cell| cell.c)
                    .filter(|ch| *ch != '\0'),
            );
            if l + 1 >= bottom || !self.row_wraps(l) {
                break;
            }
            l += 1;
        }
        text.trim_end().to_string()
    }

    /// Grid line one past the end of the logical line starting at `line`.
    pub(super) fn logical_line_end(&self, line: i64) -> i64 {
        let bottom = num::i64_from_usize(self.rows);
        let mut l = line;
        while l + 1 < bottom && self.row_wraps(l) {
            l += 1;
        }
        l + 1
    }

    /// Count logical-line starts in grid lines `[from, to)`.
    pub(super) fn count_logical_lines(&self, from: i64, to: i64) -> usize {
        let mut count = 0;
        let mut l = from;
        while l < to {
            count += 1;
            l = self.logical_line_end(l);
        }
        count
    }

    /// Grid line after skipping `n` logical lines from `line`.
    pub(super) fn advance_logical_lines(&self, line: i64, n: usize) -> i64 {
        let bottom = num::i64_from_usize(self.rows);
        let mut l = line;
        for _ in 0..n {
            if l >= bottom {
                break;
            }
            l = self.logical_line_end(l);
        }
        l.min(bottom)
    }

    pub(super) fn capture_span_fingerprints(&self) -> Vec<SpanFingerprint> {
        let history = self.term.grid().history_size();
        let top = -(num::i64_from_usize(history));
        let bottom = num::i64_from_usize(self.rows);
        let mut out = Vec::new();
        let mut below_screen = 0usize;
        for span in self.tracker.spans() {
            if span.at_prompt() {
                continue; // zle re-marks the live prompt on SIGWINCH
            }
            let start = self.tracker.line(history, span.prompt_start);
            if start < top {
                continue; // header already pruned from scrollback
            }
            // No block starts under the screen. One that claims to
            // has no row to read, and is not carried over. (Counted
            // and said once: this runs for every block.)
            if start >= bottom {
                below_screen += 1;
                continue;
            }
            let header_text = self.logical_line_text(start);
            if header_text.is_empty() {
                continue;
            }
            let header_end = self.tracker.line(history, span.header_end());
            let total_lines = span.end.map(|end| {
                let end_line = self
                    .tracker
                    .line(history, end)
                    .min(num::i64_from_usize(self.rows));
                self.count_logical_lines(start, end_line).max(1)
            });
            let echo_offset = span.prompt_end.map(|(row, col)| {
                num::usize_from_i64((row - span.prompt_start).max(0)) * self.cols + col
            });
            out.push(SpanFingerprint {
                header_text,
                header_lines: self.count_logical_lines(start, header_end).max(1),
                total_lines,
                echo_offset,
                exit_code: span.exit_code,
                started_at: span.started_at,
                duration: span.duration,
                selected: self.selected_block == Some(span.prompt_start),
            });
        }
        if below_screen > 0 {
            log::error!(
                "{below_screen} blocks start below the screen's {bottom} rows (scrollback {history}); they are not carried through the change of width"
            );
        }
        out
    }

    /// Walk the reflowed buffer top-to-bottom re-locating each
    /// fingerprinted header in order, and rebuild the span list at the
    /// new rows. Unfound blocks (pruned) are dropped; the block
    /// selection follows its block.
    pub(super) fn reanchor_spans(&mut self, fingerprints: Vec<SpanFingerprint>) {
        let history = self.term.grid().history_size();
        let top = -(num::i64_from_usize(history));
        let bottom = num::i64_from_usize(self.rows);
        let mut new_spans: Vec<Span> = Vec::new();
        let mut selected = None;
        let mut search_from = top;
        for fp in fingerprints {
            let mut found = None;
            let mut l = search_from;
            while l < bottom {
                if self.logical_line_text(l) == fp.header_text {
                    found = Some(l);
                    break;
                }
                l = self.logical_line_end(l);
            }
            let Some(start) = found else { continue };
            let after_header = self.advance_logical_lines(start, fp.header_lines);
            let end_line = fp.total_lines.map(|n| self.advance_logical_lines(start, n));
            let prompt_start = self.tracker.abs(history, num::i32_from_i64(start));
            let prompt_end = fp.echo_offset.map(|offset| {
                let row = (start + num::i64_from_usize(offset / self.cols)).min(bottom - 1);
                (
                    self.tracker.abs(history, num::i32_from_i64(row)),
                    offset % self.cols,
                )
            });
            let span = Span {
                prompt_start,
                prompt_end,
                output_start: Some(self.tracker.abs(history, num::i32_from_i64(after_header))),
                end: end_line.map(|e| self.tracker.abs(history, num::i32_from_i64(e))),
                exit_code: fp.exit_code,
                started_at: fp.started_at,
                duration: fp.duration,
            };
            if fp.selected {
                selected = Some(prompt_start);
            }
            search_from = end_line.unwrap_or(after_header);
            new_spans.push(span);
        }
        self.tracker.replace_spans(new_spans);
        self.selected_block = selected;
    }
}
