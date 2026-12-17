//! The text of a block, read by one reader: what Cmd+C copies of the
//! block picked out, what Cmd+Shift+C copies of the newest, what a
//! block's menu offers and copies, and the command a header shows.
//!
//! A cell is read as a copy has it: the second half of a wide
//! character (or the cell one left empty at a row's end) adds
//! nothing, told by its flag; a mark that combines stays with its
//! letter. A row that runs on into the next is one line with it;
//! blanks at a line's end and blank lines at the end are dropped (the
//! grid does not tell a typed space from an empty cell).

use std::ops::RangeInclusive;
use std::path::PathBuf;

use alacritty_terminal::term::cell::Flags;

use super::block_ref::BlockId;
use super::{AbsRow, Cell, Dimensions, Rerun, Row, Span, TerminalState, num};
use crate::spans::{Entry, Ran};

/// The most of a command's echo that is read back: output written
/// over an idle prompt can put thousands of rows between the prompt
/// and the command's start, and none of that is the command.
const COMMAND_ROWS: i64 = 8;
const COMMAND_CHARS: usize = 400;

/// Which of a block's text to copy.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum BlockPart {
    /// The command: the line the block kept, else as its header
    /// shows it.
    Command,
    /// What the command wrote, to the cursor's row while it runs.
    Output,
    /// The command, a line break, the output.
    Both,
}

/// Text copied from a block.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct BlockText {
    /// What was read.
    pub text: String,
    /// The block's first rows read have left the scrollback: this is
    /// what is left of it.
    pub partial: bool,
}

/// What a block has to copy or run, as it is now.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Offers {
    /// It has a command: a line kept, or one its header shows.
    pub command: bool,
    /// It has output with something in it.
    pub output: bool,
    /// The folder the shell said it was in when the block's line
    /// started, if the block kept its line and that folder.
    pub folder: Option<PathBuf>,
    /// It kept its line: it can be run again.
    pub rerun: bool,
}

impl Offers {
    /// Whether there is anything at all. A block with a folder or a
    /// line to run kept that line, and so has a command.
    const fn any(&self) -> bool {
        self.command || self.output
    }
}

/// Add `cell` to `out` as a copy has it: nothing for either kind of
/// wide spacer or for an empty cell, else its character and the marks
/// joined to it.
fn push_copied(cell: &Cell, out: &mut String) {
    let spacer = cell.flags.contains(Flags::WIDE_CHAR_SPACER)
        || cell.flags.contains(Flags::LEADING_WIDE_CHAR_SPACER);
    if spacer || cell.c == '\0' {
        return;
    }
    out.push(cell.c);
    if let Some(more) = cell.zerowidth() {
        out.extend(more);
    }
}

impl TerminalState {
    /// The text of `part` of block `id`. None when the block is not
    /// live ([`Self::is_live`]) or that part has nothing in it.
    #[must_use]
    pub fn block_text(&self, id: BlockId, part: BlockPart) -> Option<BlockText> {
        let entry = self.live_entry(id)?;
        match part {
            BlockPart::Command => self.command_text(entry),
            BlockPart::Output => self.output_text(&entry.span),
            BlockPart::Both => match (self.command_text(entry), self.output_text(&entry.span)) {
                (Some(command), Some(output)) => Some(BlockText {
                    text: format!("{}\n{}", command.text, output.text),
                    partial: command.partial || output.partial,
                }),
                (Some(one), None) | (None, Some(one)) => Some(one),
                (None, None) => None,
            },
        }
    }

    /// What block `id` has to copy or run. None when it is not live,
    /// or has nothing at all.
    #[must_use]
    pub fn block_offers(&self, id: BlockId) -> Option<Offers> {
        let entry = self.live_entry(id)?;
        let (folder, rerun) = match &entry.ran {
            Ran::Kept { folder, .. } => (folder.clone(), true),
            Ran::Nothing | Ran::NotKept | Ran::TooLong => (None, false),
        };
        let offers = Offers {
            command: self.command_text(entry).is_some(),
            output: self.output_text(&entry.span).is_some(),
            folder,
            rerun,
        };
        offers.any().then_some(offers)
    }

    /// What "Re-run block" finds for block `id`: its own line, or why
    /// there is none. None when it is not live.
    #[must_use]
    pub fn block_rerun(&self, id: BlockId) -> Option<Rerun> {
        self.live_entry(id).map(|entry| entry.ran.rerun())
    }

    /// Whether the block of `entry` has anything to copy or run, asked
    /// as the pointer moves: no more of its output is read than up to
    /// the first thing in it.
    pub(super) fn offers_anything(&self, entry: &Entry) -> bool {
        matches!(entry.ran, Ran::Kept { .. })
            || self.command_of(&entry.span).is_some()
            || self.output_rows(&entry.span).is_some_and(|rows| {
                let history = self.term.grid().history_size();
                let top = -num::i64_from_usize(history);
                self.rows_read(rows, history, top)
                    .any(|(row, _)| !self.copied_cells(row, 0).trim().is_empty())
            })
    }

    /// The command of the block of `entry`: the line it kept, whole and
    /// as it was sent, else as its header shows it.
    fn command_text(&self, entry: &Entry) -> Option<BlockText> {
        if let Ran::Kept { line, .. } = &entry.ran {
            return Some(BlockText {
                text: line.clone(),
                partial: false,
            });
        }
        let text = self.command_of(&entry.span)?;
        let partial = entry
            .span
            .prompt_end
            .is_some_and(|(row, _)| self.row_gone(row));
        Some(BlockText { text, partial })
    }

    /// The output of `span`, read by [`Self::rows_as_text`].
    fn output_text(&self, span: &Span) -> Option<BlockText> {
        let rows = self.output_rows(span)?;
        let first = *rows.start();
        let history = self.term.grid().history_size();
        let top = -num::i64_from_usize(history);
        let text = self.rows_as_text(rows, history, top);
        (!text.is_empty()).then(|| BlockText {
            text,
            partial: self.row_gone(first),
        })
    }

    /// The rows of `span`'s output: from its first to the row before
    /// its end, or to the cursor's row while it runs. None when it has
    /// none.
    fn output_rows(&self, span: &Span) -> Option<RangeInclusive<AbsRow>> {
        let first = span.output_start?;
        let last = match self.tracker.effective_end(span) {
            Some(end) => end - 1,
            None => self.cursor_row(),
        };
        (first <= last).then_some(first..=last)
    }

    /// The scrollback's row the cursor is on.
    fn cursor_row(&self) -> AbsRow {
        let grid = self.term.grid();
        self.tracker
            .abs(grid.history_size(), grid.cursor.point.line.0)
    }

    /// Whether scrollback row `abs` has left the top of the history.
    fn row_gone(&self, abs: AbsRow) -> bool {
        let history = self.term.grid().history_size();
        self.tracker.line(history, abs) < -num::i64_from_usize(history)
    }

    /// The grid's rows for the scrollback rows of `range`, each with
    /// its grid line (against `history` lines of history): those above
    /// grid line `top` are passed over. A block's rows end at the
    /// cursor, so none is under the screen; one that claims to be ends
    /// the walk, logged: the grid has nothing there.
    fn rows_read(
        &self,
        range: RangeInclusive<AbsRow>,
        history: usize,
        top: i64,
    ) -> impl Iterator<Item = (&Row<Cell>, i64)> {
        range
            .map(move |abs| (abs, self.tracker.line(history, abs)))
            .filter(move |&(_, line)| line >= top)
            .map_while(|(abs, line)| {
                let row = self.grid_row(line);
                if row.is_none() {
                    log::error!("a block's row {abs} is below the screen; its text is left out");
                }
                row.map(|row| (row, line))
            })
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
    pub(super) fn command_of(&self, span: &Span) -> Option<String> {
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
            let Some(grid_row) = self.grid_row(line) else {
                continue;
            };
            let from = if r == echo_row { echo_col } else { 0 };
            let mut row_text = String::new();
            let mut wraps = false;
            for cell in grid_row.into_iter().take(self.cols).skip(from) {
                wraps = cell.flags.contains(Flags::WRAPLINE);
                push_copied(cell, &mut row_text);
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

    /// The text of the cells of `row` from column `from`, as a copy
    /// has it: for the header that sticks to the top.
    pub(super) fn copied_cells(&self, row: &Row<Cell>, from: usize) -> String {
        let mut text = String::new();
        for cell in row.into_iter().take(self.cols).skip(from) {
            push_copied(cell, &mut text);
        }
        text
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
            None => self.cursor_row().max(span.prompt_start),
        };
        let top = -(num::i64_from_usize(history));
        let out = self.rows_as_text(span.prompt_start..=last_abs, history, top);
        (!out.is_empty()).then_some(out)
    }

    /// Join a range of absolute rows into copyable text: soft-wrapped
    /// rows concatenate (no newline, no trim — the wrap is a rendering
    /// artifact), hard line ends get trimmed + newline. Rows above
    /// grid line `top` are left out.
    pub(super) fn rows_as_text(
        &self,
        range: RangeInclusive<AbsRow>,
        history: usize,
        top: i64,
    ) -> String {
        let mut out = String::new();
        for (grid_row, line) in self.rows_read(range, history, top) {
            let row_text = self.copied_cells(grid_row, 0);
            if self.row_wraps(line) {
                out.push_str(&row_text);
            } else {
                out.push_str(row_text.trim_end());
                out.push('\n');
            }
        }
        out.trim_end().to_string()
    }

    /// The output text of the most recent finished block, trailing
    /// whitespace trimmed per line — Cmd+Shift+C's "copy what just
    /// happened" without a selection. None when there is no finished
    /// block or its rows have left scrollback.
    #[must_use]
    pub fn last_block_output(&self) -> Option<String> {
        let span = *self.tracker.spans().rev().find(|s| s.is_closed())?;
        self.output_text(&span).map(|output| output.text)
    }
}
