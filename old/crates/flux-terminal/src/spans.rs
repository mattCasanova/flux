//! Absolute-row bookkeeping for the semantic stream (v0.3a).
//!
//! alacritty's grid addresses rows relative to the screen (line 0 = top
//! of the live screen, negative lines = history) and those numbers move
//! every time output scrolls. To remember *which rows* a prompt or a
//! command's output occupy we need a row identity that survives
//! scrolling: `abs = dropped + history_size + line`, where `dropped`
//! counts every line that has ever left the top of history. As long as
//! `dropped` is exact, `abs` is stable for a content row for the life
//! of the terminal — history growth raises `history_size` by exactly the
//! number of lines pushed, and each pushed line lowers `line` by one.
//!
//! `TerminalState` owns the two facts this module cannot see (history
//! size and grid lines) and reports them; this module only stores spans
//! and answers row queries.

use std::collections::VecDeque;
use std::path::{Path, PathBuf};
use std::time::{Duration, Instant};

use flux_types::{GitState, num};

mod ran;

use ran::Pending;
pub use ran::Rerun;
pub(crate) use ran::{Entry, Ran};

/// Absolute row index — see module docs. Signed so grid-line math
/// (`abs - dropped - history`) never underflows mid-expression.
pub(crate) type AbsRow = i64;

/// One prompt → command → output cycle as seen through OSC 133.
///
/// `A` opens a span, `B` marks where the prompt ended and the command
/// echo begins, `C` marks the first output row, `D` closes it with the
/// exit code. Header rows (prompt + echo) are `[prompt_start,
/// header_end())` — bounded by `output_start`, not `prompt_end`, so a
/// transient prompt that rewrites its rows at accept-line still
/// decorates the right ones.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(crate) struct Span {
    pub prompt_start: AbsRow,
    /// Row and column where the prompt ended (OSC 133;B).
    pub prompt_end: Option<(AbsRow, usize)>,
    /// First output row (OSC 133;C).
    pub output_start: Option<AbsRow>,
    /// Row where OSC 133;D fired — one past the last output row.
    pub end: Option<AbsRow>,
    pub exit_code: Option<i32>,
    /// When execution started (OSC 133;C arrived).
    pub started_at: Option<Instant>,
    /// Wall time from C to D.
    pub duration: Option<Duration>,
}

impl Span {
    const fn new(prompt_start: AbsRow) -> Self {
        Self {
            prompt_start,
            prompt_end: None,
            output_start: None,
            end: None,
            exit_code: None,
            started_at: None,
            duration: None,
        }
    }

    /// Still waiting at the prompt — no command has started.
    pub(crate) const fn at_prompt(&self) -> bool {
        self.output_start.is_none() && self.end.is_none()
    }

    pub(crate) const fn is_closed(&self) -> bool {
        self.end.is_some()
    }

    /// Whether the shell drew no prompt of its own: its prompt ends
    /// where it starts, at the row's first column.
    pub(crate) fn drew_no_prompt(&self) -> bool {
        self.prompt_end == Some((self.prompt_start, 0))
    }

    /// Whether Flux heads the block on the row above: the shell drew
    /// no prompt, and there is a row above.
    pub(crate) fn heads_itself(&self) -> bool {
        self.drew_no_prompt() && self.prompt_start > 0
    }

    /// The first header row: the heading's, when Flux heads it.
    pub(crate) fn header_top(&self) -> AbsRow {
        self.prompt_start - AbsRow::from(self.heads_itself())
    }

    /// One past the last header (prompt + echo) row.
    pub(crate) fn header_end(&self) -> AbsRow {
        let end = match (self.output_start, self.end) {
            (Some(c), _) => c,
            (None, Some(d)) => d,
            (None, None) => self
                .prompt_end
                .map_or(self.prompt_start + 1, |(row, _)| row + 1),
        };
        end.max(self.prompt_start)
    }

    /// The last row this span still owns — used for pruning. `end` is
    /// one past the last output row (where `D` fired, i.e. the next
    /// prompt's first row).
    fn last_row(&self) -> AbsRow {
        (self.end.unwrap_or_else(|| self.header_end()) - 1).max(self.prompt_start)
    }
}

/// Ordered list of spans, each with what it ran, plus the `dropped`
/// counter that anchors absolute rows. See module docs.
#[derive(Debug, Default)]
pub(crate) struct SpanTracker {
    /// Lines that have left the top of history since the terminal
    /// started (including lines wiped by `CSI 3 J` / RIS).
    dropped: AbsRow,
    spans: VecDeque<Entry>,
    /// The line sent to the shell whose `C` has not come (`ran.rs`).
    pending: Pending,
    /// What git said of the repository at a folder, as the app read
    /// it: a block that starts in that folder takes it.
    git: Option<(PathBuf, GitState)>,
    /// How many times the finished spans were rewritten or removed
    /// other than by the scrollback's limit: a re-anchoring, a clear,
    /// a reset, tracking lost. After one, a new block may start on a
    /// row an old one started on, so a block is told by this count
    /// and its first row together (`state::BlockId`).
    anchoring: u64,
}

impl SpanTracker {
    pub(crate) fn new() -> Self {
        Self::default()
    }

    /// Absolute row for a grid line given the current history size.
    pub(crate) fn abs(&self, history_size: usize, line: i32) -> AbsRow {
        self.dropped + num::i64_from_usize(history_size) + AbsRow::from(line)
    }

    /// Grid line for an absolute row given the current history size.
    /// Negative = in history, `>= rows` = below the screen (never for
    /// real rows, but the math is total).
    pub(crate) fn line(&self, history_size: usize, abs: AbsRow) -> i64 {
        abs - self.dropped - num::i64_from_usize(history_size)
    }

    #[cfg(test)]
    pub(crate) const fn dropped(&self) -> AbsRow {
        self.dropped
    }

    /// How many times the spans were rewritten or removed other than
    /// by the scrollback's limit (see the field).
    pub(crate) const fn anchoring(&self) -> u64 {
        self.anchoring
    }

    /// The spans are rewritten or removed: what they were told by is
    /// no longer theirs.
    const fn re_anchored(&mut self) {
        self.anchoring = self.anchoring.wrapping_add(1);
    }

    pub(crate) fn spans(&self) -> impl DoubleEndedIterator<Item = &Span> {
        self.spans.iter().map(|entry| &entry.span)
    }

    /// The span of the prompt the shell waits at, if it waits at one
    /// (last span opened by `A`, no `C` yet).
    pub(crate) fn waiting_prompt(&self) -> Option<&Span> {
        let last = &self.spans.back()?.span;
        last.at_prompt().then_some(last)
    }

    /// The live prompt's rows `(start, end)` inclusive, if the shell is
    /// waiting at a prompt ([`Self::waiting_prompt`]).
    pub(crate) fn live_prompt(&self) -> Option<(AbsRow, AbsRow)> {
        let last = self.waiting_prompt()?;
        let end = last
            .prompt_end
            .map_or(last.prompt_start, |(row, _)| row)
            .max(last.prompt_start);
        Some((last.prompt_start, end))
    }

    /// OSC 133;A at `row`. If the current span never left the prompt
    /// (zle redraws the prompt on SIGWINCH, `clear-screen`, …) the
    /// redraw replaces it instead of stacking a ghost span. A line
    /// waiting for its `C` waits on: a redraw comes between them.
    pub(crate) fn prompt_start(&mut self, row: AbsRow) {
        let span = Entry::new(Span::new(row));
        match self.spans.back_mut() {
            Some(last) if last.span.at_prompt() => *last = span,
            _ => self.spans.push_back(span),
        }
    }

    /// OSC 133;B at `(row, col)`.
    pub(crate) fn prompt_end(&mut self, row: AbsRow, col: usize) {
        if let Some(last) = self.spans.back_mut()
            && last.span.at_prompt()
        {
            last.span.prompt_end = Some((row, col));
        }
    }

    /// OSC 133;C at `row`, at `now`, with the shell last said to be in
    /// `folder`. Without an open prompt span (integration came alive
    /// mid-command) a header-less span starts here. Either way the span
    /// takes the line waiting for it, run in `folder`.
    ///
    /// A second C while the last span is ALREADY executing is an echo
    /// of the same command start from a second shell integration
    /// emitting its own OSC 133 set (iTerm2's does — dogfood 08-23,
    /// pain #26) and is ignored; minting a span from it planted
    /// phantom blocks on output rows.
    pub(crate) fn output_start(&mut self, row: AbsRow, now: Instant, folder: Option<&Path>) {
        match self.spans.back_mut() {
            Some(last) if last.span.at_prompt() => {
                last.span.output_start = Some(row);
                last.span.started_at = Some(now);
                last.ran = self.pending.take(folder, git_in(self.git.as_ref(), folder));
            }
            Some(last) if !last.span.is_closed() => self.pending.drop_at_a_second_start(),
            _ => {
                let mut span = Entry::new(Span::new(row));
                span.span.output_start = Some(row);
                span.span.started_at = Some(now);
                span.ran = self.pending.take(folder, git_in(self.git.as_ref(), folder));
                self.spans.push_back(span);
            }
        }
    }

    /// What git says of the repository at `folder`, for the blocks
    /// that start there from now: `None` when the folder is in none,
    /// or git has not said.
    pub(crate) fn git_is(&mut self, folder: &Path, git: Option<GitState>) {
        self.git = git.map(|git| (folder.to_path_buf(), git));
    }

    /// The row after the last row `span` owns: its recorded end, else
    /// the next span's first row (a stale open span must not swallow
    /// everything below it), else None (a live open span runs to the
    /// cursor — the caller bounds it).
    pub(crate) fn effective_end(&self, span: &Span) -> Option<AbsRow> {
        span.end.or_else(|| {
            self.spans
                .iter()
                .map(|s| s.span.prompt_start)
                .find(|&start| start > span.prompt_start)
        })
    }

    /// OSC 133;D at `row`, at `now`. A `D` with no open span (the
    /// first precmd of a session fires one before any prompt) is
    /// ignored. One that closes a span no `C` opened says the shell
    /// read a line and ran nothing, which tells what waits
    /// (`Pending::end_with_no_start`).
    pub(crate) fn command_end(&mut self, row: AbsRow, exit_code: Option<i32>, now: Instant) {
        if let Some(Entry { span: last, ran }) = self.spans.back_mut()
            && !last.is_closed()
        {
            last.end = Some(row.max(last.prompt_start));
            last.exit_code = exit_code;
            last.duration = last
                .started_at
                .map(|started| now.saturating_duration_since(started));
            if *ran == Ran::Nothing {
                self.pending.end_with_no_start();
            }
        }
    }

    /// `n` lines were removed from the top of history (our own
    /// slack truncation). Absolute rows stay valid; spans that fell
    /// off entirely are pruned.
    pub(crate) fn history_dropped(&mut self, n: usize) {
        self.dropped += num::i64_from_usize(n);
        self.prune();
    }

    /// `CSI 3 J` — history of `history_before` lines wiped. Screen rows
    /// keep their identity; everything that lived in history is gone.
    pub(crate) fn history_cleared(&mut self, history_before: usize) {
        self.dropped += num::i64_from_usize(history_before);
        self.prune();
    }

    /// The pane was cleared down to its live prompt (Cmd+K): every
    /// span but the one waiting at a prompt goes. Only the last span
    /// can be waiting; with none waiting, every span goes.
    pub(crate) fn keep_only_live_prompt(&mut self) {
        self.spans.retain(|entry| entry.span.at_prompt());
        self.re_anchored();
    }

    /// RIS — screen and history wiped. Nothing to decorate any more.
    pub(crate) fn reset(&mut self, history_before: usize) {
        self.dropped += num::i64_from_usize(history_before);
        self.spans.clear();
        self.re_anchored();
    }

    /// Row identity cannot survive a reflow (alacritty drops its own
    /// selection on column changes for the same reason). The next `A`
    /// re-syncs the live prompt.
    #[cfg(test)]
    pub(crate) fn columns_changed(&mut self) {
        self.spans.clear();
        self.re_anchored();
    }

    /// Install a rebuilt span list (content re-anchoring after a
    /// column reflow). `dropped` is untouched — the new spans' rows
    /// were computed against the current `dropped + history`.
    pub(crate) fn replace_spans(&mut self, spans: Vec<Entry>) {
        self.spans = spans.into();
        self.re_anchored();
    }

    /// History hit its ceiling inside one feed step, so some drops went
    /// uncounted. Everything recorded so far may be misaligned; start
    /// over from the next marker. `dropped` keeps its value — only
    /// relative consistency between rows recorded from here on matters.
    pub(crate) fn tracking_lost(&mut self) {
        self.spans.clear();
        self.re_anchored();
    }

    /// Drop closed spans whose rows have all left the retained window.
    /// Rows below `dropped` no longer exist anywhere.
    fn prune(&mut self) {
        while let Some(Entry { span: front, .. }) = self.spans.front() {
            if front.is_closed() && front.last_row() < self.dropped {
                self.spans.pop_front();
            } else {
                break;
            }
        }
    }
}

/// What `git` says, when it was said of `folder`: a block that
/// started in another folder (the shell moved before git answered)
/// takes none, never another folder's branch.
fn git_in<'a>(git: Option<&'a (PathBuf, GitState)>, folder: Option<&Path>) -> Option<&'a GitState> {
    git.filter(|(at, _)| Some(at.as_path()) == folder)
        .map(|(_, git)| git)
}

#[cfg(test)]
mod tests;
