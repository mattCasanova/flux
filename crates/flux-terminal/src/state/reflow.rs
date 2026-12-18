//! Carrying blocks through a change of width. Before the reflow each
//! block is fingerprinted: its header, its length in logical lines,
//! a hash of its text, and its place, counted in logical lines from
//! the cursor's. After it, each is put back at that count from the
//! cursor's line, found again by the count the change keeps, and
//! only if it reads there as it did ([`count`] says why the count
//! holds, and what becomes of a block that does not read so). No
//! block is searched for by its text: a search is fooled by text (a
//! prompt of two lines starts the same in one folder; a command can
//! print a prompt's first line), and one block found on the wrong
//! rows pushes every later one along.
//!
//! A block placed keeps its exit code, duration and selection, and
//! the view's floor when a clear left it on the block's header; one
//! not placed is lost whole, never put on other rows. It keeps its
//! line too, unless another block in the change has its whole header
//! and ran something else ([`doubtful`]). The text is hashed just
//! before the reflow and checked just after it, never kept across
//! output.
//!
//! The cost: every block's text is read twice at each change of
//! width, and every cell's marks once. On a full scrollback of 10,000
//! lines (920 blocks, a release build), the read takes 3.0 ms at 80
//! columns and 4.0 ms at 120; the whole change of width, 7.9 ms from
//! 80 to 120 columns and 9.2 ms back.

use std::collections::HashMap;

use super::{Dimensions, Span, TerminalState, num};
use crate::spans::{AbsRow, Entry, Ran};
use count::{CursorLine, Losses, Lost, Place};

mod count;
mod lines;
mod program;

pub(super) use program::WidthUnderAProgram;

/// The blocks as read before a change of width, where the cursor's
/// logical line was among the grid's then (none when it was not
/// found: no block has a place), and the blocks the read itself lost;
/// after a wider screen, whether it split the cursor's line.
pub(super) struct BlocksRead {
    pub(super) blocks: Vec<SpanFingerprint>,
    cursor: Option<CursorLine>,
    losses: Losses,
    cursor_line_split: bool,
}

impl BlocksRead {
    /// No block read.
    pub(super) fn none() -> Self {
        Self {
            blocks: Vec::new(),
            cursor: None,
            losses: Losses::default(),
            cursor_line_split: false,
        }
    }
}

/// How the cursor's logical line is found again after a change of
/// width: by the count of lines the change keeps ([`count`]).
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(super) enum FoundBy {
    /// As many lines from the grid's top as before: a wider screen,
    /// before its history is settled.
    Top,
    /// As many lines from the grid's bottom as before: a narrower.
    Bottom,
    /// The main screen's own cursor: after a full-screen program.
    Cursor,
}

/// What a block looks like independent of row numbers, and where it
/// is by count: captured before a column reflow, placed after.
/// Reflow keeps each logical line's text (but for a wide character's
/// spacer, which the read passes over); only the wrapping changes.
pub(super) struct SpanFingerprint {
    /// Trimmed text of each logical line of the header (prompt and
    /// echo); the first is never empty.
    header: Vec<String>,
    /// Logical lines in the whole block (closed spans only).
    total_lines: Option<usize>,
    /// Where the prompt ends and the command echo begins: see
    /// [`TerminalState::echo_place`].
    echo: Option<(usize, usize)>,
    exit_code: Option<i32>,
    started_at: Option<std::time::Instant>,
    duration: Option<std::time::Duration>,
    /// This block held the block-selection highlight.
    selected: bool,
    /// How far from its prompt's first row the view's floor is, when
    /// a clear left it on this block's header: it goes back there
    /// with the block.
    floor: Option<AbsRow>,
    /// What the block ran, kept where it is placed unless another
    /// block in the change has its header and ran something else.
    /// In that doubt it keeps no line (`NotKept`): a line on the
    /// wrong block is worse than none. `Nothing` is carried too: it
    /// says which block "Re-run block" passes over.
    ran: Ran,
    /// Its place by count, and the text it must read as there; none
    /// when it started inside a logical line.
    place: Option<Place>,
}

/// For each fingerprint, whether another has the same whole header
/// and ran something else: then which of them a place found is
/// cannot say which ran what.
fn doubtful(fingerprints: &[SpanFingerprint]) -> Vec<bool> {
    let mut seen: HashMap<&[String], (&Ran, bool)> = HashMap::new();
    for fp in fingerprints {
        seen.entry(&fp.header)
            .and_modify(|(ran, mixed)| *mixed |= **ran != fp.ran)
            .or_insert((&fp.ran, false));
    }
    fingerprints
        .iter()
        .map(|fp| {
            let Some((_, mixed)) = seen.get(fp.header.as_slice()) else {
                log::error!("a block's header was not counted; its line is not kept");
                return true;
            };
            *mixed
        })
        .collect()
}

impl TerminalState {
    /// Reads the blocks before a change of width on the main screen,
    /// once stray wrap marks are off the grid ([`count`]).
    pub(super) fn capture_span_fingerprints(&mut self) -> BlocksRead {
        self.clear_stray_wraps();
        let history = self.term.grid().history_size();
        let top = -(num::i64_from_usize(history));
        let lines = self.line_starts(FoundBy::Cursor, None);
        let mut out = Vec::new();
        let mut losses = Losses::default();
        let floor_held = self.floor_holds_back().then_some(self.view_floor);
        for Entry { span, ran } in self.tracker.entries() {
            if span.at_prompt() {
                continue; // zle re-marks the live prompt on SIGWINCH
            }
            let start = self.tracker.line(history, span.prompt_start);
            let header_end = self.tracker.line(history, span.header_end());
            if let Some(lost) = self.unread(start, header_end, top) {
                losses.add(lost);
                continue;
            }
            let header_lines = self.lines_of_part(start, header_end, "header");
            let total_lines = span.end.map(|end| {
                let end_line = self
                    .tracker
                    .line(history, end)
                    .min(num::i64_from_usize(self.rows));
                self.lines_of_part(start, end_line, "whole")
            });
            let place = lines
                .as_ref()
                .and_then(|lines| self.count_place(lines, start, total_lines));
            let echo = span
                .prompt_end
                .map(|(row, col)| self.echo_place(start, self.tracker.line(history, row), col));
            out.push(SpanFingerprint {
                header: self.logical_lines(start, header_lines),
                total_lines,
                echo,
                exit_code: span.exit_code,
                started_at: span.started_at,
                duration: span.duration,
                selected: self.selected_block == Some(span.prompt_start),
                floor: floor_held.and_then(|floor| floor_on(span, floor)),
                ran: ran.clone(),
                place,
            });
        }
        BlocksRead {
            blocks: out,
            cursor: lines.as_ref().map(count::LineStarts::cursor_line),
            losses,
            cursor_line_split: false,
        }
    }

    /// Why a block that starts at grid line `start`, its header ending
    /// before `header_end`, cannot be read before a change of width, if
    /// it cannot: its header pruned from the scrollback, or cut with the
    /// rows under the cursor by fewer rows (made first in this change);
    /// or its first line blank.
    fn unread(&self, start: i64, header_end: i64, top: i64) -> Option<Lost> {
        let bottom = num::i64_from_usize(self.rows);
        if !(top..bottom).contains(&start) || header_end > bottom {
            Some(Lost::PastTheGrid)
        } else if self.logical_line_text(start).is_empty() {
            Some(Lost::Erased)
        } else {
            None
        }
    }

    /// A change of width on the main screen, whose count of lines is
    /// kept as `by` says: from the top when wider, from the bottom
    /// when narrower. The rows first, on their own, as alacritty
    /// makes them inside one call (and two calls leave the terminal
    /// as one does): they move no logical line, so the count the
    /// width's change keeps is all there is to follow. Then the
    /// blocks are read, the width changed, and the history settled
    /// once, as after one call. On a wider screen the cursor's line
    /// is found from the top before that settling, which throws
    /// lines away there, and kept as a count from the bottom, which
    /// it cannot move.
    pub(super) fn change_width(&mut self, cols: usize, rows: usize, by: FoundBy) {
        if rows != self.rows {
            self.set_size(self.cols, rows);
        }
        let mut read = self.capture_span_fingerprints();
        let holds_back = self.floor_holds_back();
        self.set_size(cols, rows);
        if by == FoundBy::Top {
            self.count_from_the_top(&mut read);
        }
        self.settle_history();
        if holds_back {
            // Back on its block, if that is found again.
            self.view_floor = self.screen_top();
        }
        self.reanchor_spans(read, FoundBy::Bottom);
    }

    /// Whether the view's floor holds any history back, as a clear
    /// leaves it. A change of width moves every row, so one that does
    /// is put back on its block, or at the screen's top; one that
    /// holds nothing back is left so, and the view stays one with its
    /// history, with no band in it.
    pub(super) fn floor_holds_back(&self) -> bool {
        let history = self.term.grid().history_size();
        self.view_floor > self.tracker.abs(history, -num::i32_from_usize(history))
    }

    /// After a wider screen, before its history is settled: the
    /// cursor's line found as many lines from the top as `read` saw
    /// it, and kept as a count from the bottom, which the settling
    /// does not move; and whether the cursor has left it, splitting
    /// it ([`count`]).
    fn count_from_the_top(&self, read: &mut BlocksRead) {
        let lines = read
            .cursor
            .and_then(|before| self.line_starts(FoundBy::Top, Some(before)));
        read.cursor_line_split = lines
            .as_ref()
            .is_some_and(|lines| self.cursor_left_its_line(lines));
        if read.cursor_line_split {
            log::debug!("a wider screen split the cursor's line: no block under it is placed");
        }
        read.cursor = lines.map(|lines| lines.cursor_line());
    }

    /// Put each fingerprinted block back at its count from the
    /// cursor's line, found again as `by` says, if it reads there as
    /// it did, and rebuild the span list at the new rows. A block not
    /// placed is dropped whole; the block selection and the view's
    /// floor follow its block; what a block ran follows it unless
    /// [`doubtful`].
    pub(super) fn reanchor_spans(&mut self, read: BlocksRead, by: FoundBy) {
        let BlocksRead {
            blocks: fingerprints,
            cursor,
            mut losses,
            cursor_line_split,
        } = read;
        let doubtful = doubtful(&fingerprints);
        let history = self.term.grid().history_size();
        let mut new_spans: Vec<Entry> = Vec::new();
        let (mut selected, mut floor) = (None, None);
        let Some(mut lines) = self.line_starts(by, cursor) else {
            // Said in `line_starts`; no block can be placed.
            for _ in &fingerprints {
                losses.add(Lost::NoOffset);
            }
            losses.log();
            self.tracker.replace_spans(new_spans);
            self.selected_block = None;
            return;
        };
        if cursor_line_split {
            lines.refuse_under_the_cursor();
        }
        for (fp, doubtful) in fingerprints.into_iter().zip(doubtful) {
            let start = match self.place_of(&fp, &lines) {
                Ok(start) => start,
                Err(lost) => {
                    losses.add(lost);
                    continue;
                }
            };
            let span = self.span_placed(&fp, start, history);
            if fp.selected {
                selected = Some(span.prompt_start);
            }
            floor = floor.or_else(|| fp.floor.map(|off| span.prompt_start + off));
            let ran = if doubtful { Ran::NotKept } else { fp.ran };
            new_spans.push(Entry { span, ran });
        }
        losses.log();
        self.tracker.replace_spans(new_spans);
        self.selected_block = selected;
        if let Some(floor) = floor {
            self.view_floor = floor;
        }
    }

    /// The span of the block `fp` read, its first logical line found
    /// at grid line `start` of a grid with `history` rows of history.
    fn span_placed(&self, fp: &SpanFingerprint, start: i64, history: usize) -> Span {
        let after_header = self.advance_logical_lines(start, fp.header.len());
        let end_line = fp.total_lines.map(|n| self.advance_logical_lines(start, n));
        let prompt_end = fp.echo.map(|(lines_before, cells)| {
            let line = self.advance_logical_lines(start, lines_before);
            let (row, col) = self.place_in_line(line, cells);
            (self.tracker.abs(history, num::i32_from_i64(row)), col)
        });
        Span {
            prompt_start: self.tracker.abs(history, num::i32_from_i64(start)),
            prompt_end,
            output_start: Some(self.tracker.abs(history, num::i32_from_i64(after_header))),
            end: end_line.map(|e| self.tracker.abs(history, num::i32_from_i64(e))),
            exit_code: fp.exit_code,
            started_at: fp.started_at,
            duration: fp.duration,
        }
    }
}

/// Where on `span`'s header `floor` is, from its prompt's first row,
/// when it is there.
fn floor_on(span: &Span, floor: AbsRow) -> Option<AbsRow> {
    (span.header_top()..=span.prompt_start)
        .contains(&floor)
        .then(|| floor - span.prompt_start)
}
