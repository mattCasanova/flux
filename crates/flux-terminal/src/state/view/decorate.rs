//! What the blocks add to a snapshot: the header's tint, the bold
//! echo, the outcome's label, the selection's tint, and the header
//! that sticks to the top.

use alacritty_terminal::grid::Dimensions;
use flux_types::{CellFlags, TerminalGrid, num, tinted};

use super::heading::{header_top, heads_itself};
use crate::spans::{AbsRow, Span};
use crate::state::TerminalState;

/// Human duration for the block header: sub-second in ms, sub-minute
/// in tenths of a second, else m+s.
///
/// The tenths are rounded, halves up, and the unit is chosen by
/// what is then shown: 59.95 s is a minute, not "60.0s". Whole
/// seconds of a minute or more are not rounded.
pub(in crate::state) fn format_duration(d: std::time::Duration) -> String {
    let ms = d.as_millis();
    if ms < 1_000 {
        return format!("{ms}ms");
    }
    let tenths = (ms + 50) / 100;
    if tenths < 600 {
        format!("{}.{}s", tenths / 10, tenths % 10)
    } else {
        let secs = d.as_secs().max(60);
        format!("{}m{:02}s", secs / 60, secs % 60)
    }
}

/// How many cells at the right end of a block's first header row are
/// kept for its dots: a blank, then the dots in the last.
const KEPT_FOR_DOTS: usize = 2;

/// True for a block whose command ended with a code other than 0.
fn failed(span: &Span) -> bool {
    span.exit_code.is_some_and(|code| code != 0)
}

impl TerminalState {
    /// Tint completed / running spans' header rows, embolden the echo,
    /// and mark failures.
    pub(super) fn decorate_spans(&self, grid: &mut TerminalGrid, offset: usize) {
        let history = self.term.grid().history_size();
        let rows = num::i64_from_usize(self.rows);
        // Visible absolute rows: [lo, hi).
        let lo = self.tracker.abs(history, -num::i32_from_usize(offset));
        let hi = lo + rows;
        for span in self.tracker.spans() {
            if span.at_prompt() {
                continue; // the live prompt is hidden, not decorated
            }
            let header_end = span.header_end();
            if header_end <= lo || header_top(span) >= hi {
                continue;
            }
            self.decorate_header(grid, span, lo, header_end);
        }
        grid.headings = self.headings(lo);

        // Selected-block highlight: tint EVERY visible row of the
        // selected block (header + output) with the accent-derived
        // block_selected color (alpha = strength).
        if let Some(id) = self.selected_block
            && let Some(span) = self.tracker.spans().find(|s| s.prompt_start == id).copied()
        {
            // Up to `hi`, the row under the view: every row tinted
            // is one the view has.
            let last = self.tracker.effective_end(&span).unwrap_or(hi).min(hi);
            let tint = self.theme.ui.block_selected;
            for abs in header_top(&span).max(lo)..last {
                let row = num::usize_from_i64(abs - lo);
                for col in 0..self.cols {
                    let mut cell = *grid.get(row, col);
                    cell.bg = tinted(cell.bg, tint);
                    grid.set(row, col, cell);
                }
            }
        }
    }

    /// Dress one block's header rows: tinted, the command in bold,
    /// and how it ended at the right edge. A block Flux heads is not
    /// tinted: a line over its heading marks where it starts, and its
    /// heading says how it ended. `lo` is the absolute row at the top
    /// of the view.
    pub(super) fn decorate_header(
        &self,
        grid: &mut TerminalGrid,
        span: &Span,
        lo: AbsRow,
        header_end: AbsRow,
    ) {
        let hi = header_end.min(lo + num::i64_from_usize(self.rows));
        self.embolden_echo(grid, span, lo, hi);
        if !heads_itself(span) {
            self.tint_header(grid, span, lo, hi);
            self.label_outcome(grid, span, lo);
        }
    }

    /// Give the header rows in view (up to `hi`) the block's tint,
    /// where a cell has no background of its own.
    fn tint_header(&self, grid: &mut TerminalGrid, span: &Span, lo: AbsRow, hi: AbsRow) {
        let tint = if failed(span) {
            self.theme.block_failed
        } else {
            self.theme.block_header
        };
        let default_bg = self.theme.background;
        for abs in header_top(span).max(lo)..hi {
            let row = num::usize_from_i64(abs - lo);
            for col in 0..self.cols {
                let cell = grid.get(row, col);
                if cell.bg == default_bg {
                    let mut tinted = *cell;
                    tinted.bg = tint;
                    grid.set(row, col, tinted);
                }
            }
        }
    }

    /// Make the command echo bold: from the prompt's end through the
    /// last header row in view (up to `hi`).
    fn embolden_echo(&self, grid: &mut TerminalGrid, span: &Span, lo: AbsRow, hi: AbsRow) {
        let Some((echo_row, echo_col)) = span.prompt_end else {
            return;
        };
        for abs in echo_row.max(lo)..hi {
            let row = num::usize_from_i64(abs - lo);
            let from = if abs == echo_row { echo_col } else { 0 };
            for col in from..self.cols {
                let mut cell = *grid.get(row, col);
                cell.flags |= CellFlags::BOLD;
                grid.set(row, col, cell);
            }
        }
    }

    /// Write `✘ code · duration` (failed) or a dim duration
    /// (succeeded) at the right end of the first header row: a blank
    /// after it, then the cells kept for the dots ([`KEPT_FOR_DOTS`]),
    /// in the same place whether or not they are shown. Only where
    /// those cells, the label's and the one before it are all blank
    /// and none is half of a wide character (a right prompt or a long
    /// command lives there otherwise), and in a pane wide enough.
    fn label_outcome(&self, grid: &mut TerminalGrid, span: &Span, lo: AbsRow) {
        let rows = num::i64_from_usize(self.rows);
        if span.prompt_start < lo || span.prompt_start >= lo + rows {
            return;
        }
        let failed = failed(span);
        let duration = span.duration.map(format_duration);
        let label = match (failed, duration) {
            (true, Some(d)) => format!("✘ {} · {d}", span.exit_code.unwrap_or(0)),
            (true, None) => format!("✘ {}", span.exit_code.unwrap_or(0)),
            (false, Some(d)) => d,
            (false, None) => return,
        };
        let row = num::usize_from_i64(span.prompt_start - lo);
        let Some(start_col) = label
            .chars()
            .count()
            .checked_add(1 + KEPT_FOR_DOTS)
            .and_then(|width| self.cols.checked_sub(width))
        else {
            return;
        };
        let blank = (start_col.saturating_sub(1)..self.cols).all(|col| {
            let cell = grid.get(row, col);
            let half = cell.flags.contains(CellFlags::WIDE_CHAR)
                || cell.flags.contains(CellFlags::WIDE_SPACER);
            cell.character == ' ' && !half
        });
        if !blank {
            return;
        }
        let fg = if failed {
            self.theme.ansi(1)
        } else {
            self.theme.ansi(8) // dim / bright black
        };
        for (i, ch) in label.chars().enumerate() {
            let mut cell = *grid.get(row, start_col + i);
            cell.character = ch;
            cell.fg = fg;
            if failed {
                cell.flags |= CellFlags::BOLD;
            }
            grid.set(row, start_col + i, cell);
        }
    }

    /// The floating header (#28): when the viewport's top row sits
    /// inside a block's OUTPUT (its header rows scrolled off above),
    /// return that block's command so the renderer can pin it along
    /// the pane's top edge.
    pub(super) fn sticky_header(&self, offset: usize) -> Option<flux_types::StickyHeader> {
        let history = self.term.grid().history_size();
        let top = self.tracker.abs(history, -num::i32_from_usize(offset));
        let span = *self.tracker.spans().find(|s| {
            !s.at_prompt()
                && s.prompt_start < top
                && s.header_end() <= top
                && s.end.is_none_or(|end| top < end)
        })?;
        let (echo_row, echo_col) = span.prompt_end?;
        let mut command = String::new();
        for r in echo_row..span.header_end() {
            let line = self.tracker.line(history, r);
            if line < -(num::i64_from_usize(history)) {
                return None; // header rows already pruned from scrollback
            }
            // The grid has no row under the screen; asking it for
            // one would end the program.
            let Some(grid_row) = self.grid_row(line) else {
                log::error!("a block header's row {r} is below the screen; no sticky header");
                return None;
            };
            let from = if r == echo_row { echo_col } else { 0 };
            command.push_str(&self.copied_cells(grid_row, from));
        }
        let command = command.trim().to_string();
        (!command.is_empty()).then(|| flux_types::StickyHeader {
            command,
            failed: span.exit_code.is_some_and(|code| code != 0),
            running: !span.is_closed(),
            dots: self.dots_on(&span),
        })
    }
}
