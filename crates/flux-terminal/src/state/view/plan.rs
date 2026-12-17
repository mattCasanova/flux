//! Where a pane's rows sit. The view is one strip: the history it may
//! not pull in (older than `view_floor`), an empty band, then the
//! rows from the floor down to the last row of content. At the tail
//! the strip's foot sits on the input box; each row scrolled moves
//! the whole strip down a row, so nothing jumps, and with nothing
//! above the band there is nothing to scroll.
//!
//! The band is there when the rows from the floor do not fill the
//! view: a short session, or a cleared screen. Otherwise the history
//! fills the view and the strip is the plain buffer.

use alacritty_terminal::index::Line;
use flux_types::Gap;

use super::{CellData, CellFlags, Dimensions, Scroll, TerminalGrid, TerminalState, num};

/// What the snapshot does to the viewport.
#[derive(Debug, Clone, Copy)]
pub(in crate::state) struct ViewPlan {
    /// The live prompt's rows to hide, as grid lines (inclusive).
    pub(super) hidden: Option<(i64, i64)>,
    /// Rows of history pulled into view at the tail, over the blank
    /// rows under the last of the content.
    pub(super) pull: usize,
    /// The blank rows left when there is not that much history to
    /// pull: the band's height.
    band: usize,
}

impl ViewPlan {
    /// A full-screen program's view: as it is.
    const PLAIN: Self = Self {
        hidden: None,
        pull: 0,
        band: 0,
    };

    /// The band, with the view scrolled `offset` rows: the rows of
    /// history scrolled into view come before it.
    pub(super) const fn gap(self, offset: usize) -> Gap {
        if self.band == 0 {
            Gap::NONE
        } else {
            Gap {
                at: offset,
                rows: self.band,
            }
        }
    }

    /// The rows of `history` the view can be scrolled through: those
    /// the tail does not pull in already.
    pub(super) const fn reach(self, history: usize) -> usize {
        history.saturating_sub(self.pull)
    }
}

impl TerminalState {
    /// Decide what the snapshot shows. With the semantic stream on,
    /// the live prompt's rows are hidden. Blank rows under the last of
    /// the content are filled with recent history, never older than
    /// `view_floor`, so a cleared screen stays cleared; what is not
    /// filled is the band.
    pub(in crate::state) fn plan_view(&self) -> ViewPlan {
        if self.is_alt_screen() {
            return ViewPlan::PLAIN;
        }
        let history = self.term.grid().history_size();
        let rows = num::i64_from_usize(self.rows);
        let hidden = self
            .hidden_prompt()
            .filter(|_| self.blocks_enabled)
            .map(|(start, end)| {
                (
                    self.tracker.line(history, start),
                    self.tracker.line(history, end),
                )
            });
        let under = (rows - 1 - self.anchor_line(hidden)).clamp(0, rows);
        let screen_top = self.tracker.abs(history, 0);
        let floor = if self.blocks_enabled {
            self.view_floor
        } else {
            screen_top
        };
        let room = (screen_top - floor).clamp(0, num::i64_from_usize(history));
        let pull = under.min(room);
        ViewPlan {
            hidden,
            pull: num::usize_from_i64(pull),
            band: num::usize_from_i64(under - pull),
        }
    }

    /// The screen line that sits on the input box at the tail: the
    /// last line with content, or the cursor's when it is lower, or
    /// the line over the hidden prompt. A line under the cursor can
    /// hold content: an inline program (Claude Code's menus) parks its
    /// cursor on the row it has selected, and its rows under that
    /// must show. -1 when nothing on the screen is content.
    fn anchor_line(&self, hidden: Option<(i64, i64)>) -> i64 {
        let rows = num::i64_from_usize(self.rows);
        let least = match hidden {
            Some((start, _)) if (0..rows).contains(&start) => start - 1,
            _ => i64::from(self.term.grid().cursor.point.line.0),
        };
        let is_hidden =
            |line: i64| hidden.is_some_and(|(start, end)| (start..=end).contains(&line));
        let content = (0..rows)
            .rev()
            .find(|&line| !is_hidden(line) && self.line_has_content(line));
        match content {
            Some(line) => line.max(least),
            None => least,
        }
    }

    /// Whether screen line `line` shows anything: a character, or a
    /// background of its own (an inline program's tinted rows).
    fn line_has_content(&self, line: i64) -> bool {
        let row = &self.term.grid()[Line(num::i32_from_i64(line))];
        row.into_iter().take(self.cols).any(|cell| {
            !matches!(cell.c, ' ' | '\0') || self.cell_colors(cell).1 != self.theme.background
        })
    }

    /// Scroll back down if the view is further up than it can be,
    /// which new output or a clear can make it; the plan, for the
    /// snapshot to go on with.
    pub(in crate::state) fn keep_in_reach(&mut self) -> ViewPlan {
        let plan = self.plan_view();
        let reach = plan.reach(self.term.grid().history_size());
        let over = self.display_offset().saturating_sub(reach);
        if over > 0 {
            self.term
                .scroll_display(Scroll::Delta(-num::i32_from_usize(over)));
        }
        plan
    }

    /// Blank the live prompt's rows still in the view, scrolled
    /// `offset` rows, and the shell's cursor with them.
    pub(in crate::state) fn blank_hidden_prompt(
        &self,
        grid: &mut TerminalGrid,
        hidden: (i64, i64),
        offset: usize,
    ) {
        let blank = CellData {
            character: ' ',
            fg: self.theme.foreground,
            bg: self.theme.background,
            flags: CellFlags::empty(),
        };
        let (start_line, end_line) = hidden;
        let first_row = start_line + num::i64_from_usize(offset);
        let last_row = end_line + num::i64_from_usize(offset);
        let shown = first_row.max(0)..=last_row.min(num::i64_from_usize(self.rows) - 1);
        for row in shown.clone() {
            for col in 0..self.cols {
                grid.set(num::usize_from_i64(row), col, blank);
            }
        }
        if grid
            .cursor
            .is_some_and(|(_, row)| shown.contains(&num::i64_from_usize(row)))
        {
            grid.cursor = None;
        }
    }
}
