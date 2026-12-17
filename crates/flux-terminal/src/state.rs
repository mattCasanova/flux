//! Wraps `alacritty_terminal::Term` with a clean interface.
//!
//! Feeds PTY bytes through the vte parser into Term, then converts
//! the grid to a `TerminalGrid` for the renderer.

use std::sync::mpsc;

use alacritty_terminal::event::{Event, EventListener};
use alacritty_terminal::grid::{Dimensions, Row, Scroll};
use alacritty_terminal::index::{Boundary, Column, Direction, Line, Point, Side};
use alacritty_terminal::term::Config as TermConfig;
use alacritty_terminal::term::Term;
use alacritty_terminal::term::cell::Cell;
use alacritty_terminal::term::search::{Match, RegexSearch};
use alacritty_terminal::vte;
use flux_types::num;
use flux_types::{CellData, CellFlags, ResolvedTheme, TerminalGrid};

use crate::blocks::BlockCapture;
use crate::spans::{AbsRow, Span, SpanTracker};

mod block_nav;
mod clear;
mod feed;
mod marks;
mod program;
mod reflow;
mod rerun;
mod search;
mod text;
mod view;
mod viewport;

pub use crate::spans::Rerun;
pub use program::KeyboardAsked;
use search::SearchState;
pub use text::ScreenText;
pub use viewport::SelectMode;

/// Extra history rows allocated above the configured scrollback.
///
/// Lines pushed into history are only observable while history is below its
/// ceiling (alacritty drops silently at the cap), so we keep the cap
/// this far above the configured size and truncate back down after
/// every feed step — the truncated count is exact. Must exceed the lines
/// one `FEED_STEP` can push (one per LF, so ≥ `FEED_STEP`), with headroom
/// for a row-shrinking resize (≤ screen rows). Memory: transient, up to
/// this many extra rows above the configured scrollback.
pub const HISTORY_SLACK: usize = 1024;

/// Events that `alacritty_terminal` sends back (bell, title change, etc.)
#[derive(Debug)]
pub enum TermEvent {
    /// Write these bytes back to the PTY (terminal query responses).
    PtyWrite(String),
    /// Terminal bell.
    Bell,
    /// Window title changed.
    Title(String),
    /// A program asked something of the system clipboard (OSC 52).
    Clipboard(crate::clipboard::ClipboardAsk),
}

/// Event listener that captures `alacritty_terminal` events via channel.
struct EventProxy {
    tx: mpsc::Sender<TermEvent>,
}

impl EventProxy {
    /// Queue `event` for the pane to act on.
    fn pass_on(&self, event: TermEvent) {
        // The receiver is a field of the `TerminalState` that owns
        // the terminal this listens to: it is there for as long as
        // events can come. A closed queue is a bug, not a shutdown.
        if let Err(mpsc::SendError(lost)) = self.tx.send(event) {
            log::error!(
                "the terminal's own event queue is closed; {} is lost",
                lost.name()
            );
        }
    }
}

impl TermEvent {
    /// Which event this is, without what it carries: text a program
    /// writes to the terminal may be private, and is kept out of the
    /// log.
    const fn name(&self) -> &'static str {
        match self {
            Self::PtyWrite(_) => "an answer to the program",
            Self::Bell => "a bell",
            Self::Title(_) => "a title",
            Self::Clipboard(_) => "a request of the clipboard",
        }
    }
}

impl EventListener for EventProxy {
    /// Every event the terminal library can send is named here, so
    /// that a new one is a compile error and not a request dropped
    /// unseen.
    fn send_event(&self, event: Event) {
        let ignored = match event {
            Event::PtyWrite(text) => return self.pass_on(TermEvent::PtyWrite(text)),
            Event::Title(title) => return self.pass_on(TermEvent::Title(title)),
            // The program took its title back: none is set now.
            Event::ResetTitle => return self.pass_on(TermEvent::Title(String::new())),
            Event::Bell => return self.pass_on(TermEvent::Bell),
            // OSC 52. Never sent: it is switched off in the library
            // (`TerminalState::new`) and heard by Flux's own parser
            // (`clipboard.rs`), which can say why a request is bad.
            Event::ClipboardStore(..) => "the library's word of a clipboard write",
            Event::ClipboardLoad(..) => "the library's word of a clipboard read",
            // OSC 4, 10, 11 and the like with `?`, and CSI 14 t. Not
            // answered yet: the program goes without, and uses its
            // own idea of the colors or the size.
            Event::ColorRequest(..) => "a program asking what a color is",
            Event::TextAreaSizeRequest(_) => "a program asking the window's size in pixels",
            // Hints to redraw. Flux draws after every batch of
            // output, and keeps the cursor's blink and the pointer's
            // shape itself.
            Event::MouseCursorDirty => "a hint that the pointer's shape may have changed",
            Event::CursorBlinkingChange => "a hint that the cursor's blinking changed",
            Event::Wakeup => "a hint that there is new content",
            // Sent by the library's own PTY loop, which Flux does
            // not run: its PTY (pty.rs) reports a shell's end itself.
            Event::Exit => "the library's word that the terminal should close",
            Event::ChildExit(_) => "the library's word that the shell ended",
        };
        // Named by kind alone: the event may carry clipboard text.
        log::debug!("ignored: {ignored}");
    }
}

/// Terminal dimensions for `alacritty_terminal`.
struct TermDimensions {
    cols: usize,
    rows: usize,
}

impl Dimensions for TermDimensions {
    fn total_lines(&self) -> usize {
        self.rows
    }

    fn screen_lines(&self) -> usize {
        self.rows
    }

    fn columns(&self) -> usize {
        self.cols
    }

    fn last_column(&self) -> Column {
        Column(self.cols.saturating_sub(1))
    }

    fn topmost_line(&self) -> Line {
        Line(0)
    }

    fn bottommost_line(&self) -> Line {
        Line(num::i32_from_usize(self.rows) - 1)
    }
}

/// Wraps `alacritty_terminal` with a clean API.
pub struct TerminalState {
    term: Term<EventProxy>,
    parser: vte::ansi::Processor,
    /// Side-channel OSC interceptor. See `blocks.rs` for the full
    /// rationale — in short, alacritty's ansi layer drops OSC 7 and
    /// OSC 133 before they reach `Term`, so we run a second parser
    /// over the same byte stream to catch them.
    block_capture: BlockCapture,
    /// Stock vte parser driving `block_capture`. Independent state
    /// machine from `parser` — both see the exact same `&[u8]` but
    /// neither affects the other.
    block_parser: vte::Parser,
    /// Absolute-row bookkeeping for prompt/command spans (v0.3a).
    tracker: SpanTracker,
    /// Configured scrollback; the grid is allocated `HISTORY_SLACK`
    /// above this and truncated back after every feed step.
    scrollback_cap: usize,
    /// Primary-grid history size after the last settle — the value to
    /// trust while the alt screen is active (its grid has no history).
    last_history: usize,
    /// Extra display offset the last snapshot applied (hidden prompt
    /// pulled off the bottom, blank top rows filled from history).
    /// Mouse mapping adds it.
    view_bump: usize,
    /// Oldest absolute row the snapshot may pull into view to fill
    /// blank rows. Advances on screen clears so a cleared screen stays
    /// cleared (except for the block that cleared it — see
    /// `CLEAR_KEEP_OUTPUT_ROWS`), history wipes, resets, and the
    /// pane's own clear, which sets it at the live prompt.
    view_floor: AbsRow,
    /// What each block looked like when a full-screen program took
    /// the screen, kept while it has it. A width change then reflows
    /// the main screen out of sight; when the program leaves, the
    /// blocks are found again by these. `None` on the main screen.
    blocks_before_alt: Option<reflow::BlocksRead>,
    /// The width changed while a full-screen program had the screen.
    width_changed_under_alt: bool,
    /// A switch of screens a synchronized update holds back.
    held_switch: Option<feed::HeldSwitch>,
    /// Master switch for the semantic stream (prompt hiding + span
    /// decoration). Off = classic stream.
    blocks_enabled: bool,
    /// Active search (F14): compiled regex + the focused match.
    search: Option<SearchState>,
    /// A command is between its OSC 133 C and D markers. Tracked from
    /// the marker stream itself (not sampled), on any screen.
    command_open: bool,
    /// Exit codes of commands that finished since the last
    /// `take_finished_commands`, oldest first.
    finished_commands: Vec<Option<i32>>,
    /// The command now running, or the last one that ran.
    last_command: Option<LastCommand>,
    /// Selected block (click / block-step keys), identified by its span's
    /// `prompt_start` so it survives scrolling. Highlighted whole.
    selected_block: Option<AbsRow>,
    /// Resolved color palette for named/indexed ANSI colors.
    theme: ResolvedTheme,
    event_rx: mpsc::Receiver<TermEvent>,
    /// For the one thing Flux itself says to a program: yes, it
    /// listens for status reports.
    reply_tx: mpsc::Sender<TermEvent>,
    /// How deep the program's keyboard-mode stack is, on the main
    /// screen and on the alternate one. Flux keeps count because the
    /// terminal library does not bound it safely: past its own limit
    /// it removes from the wrong stack, and panics.
    keyboard_depth: [u16; 2],
    /// The main screen's keyboard as the running command found it,
    /// to be put back when the command is over. `None` when no
    /// command's start is waiting for its end.
    keyboard_at_start: Option<marks::KeyboardAtStart>,
    /// How many more times the status question is answered in this
    /// batch of bytes: a flood of questions gets one answer.
    status_answers_left: u8,
    cols: usize,
    rows: usize,
}

/// A length of time as the block header says it: `340ms`, `2.4s`,
/// `3m07s`.
#[must_use]
pub fn human_duration(d: std::time::Duration) -> String {
    view::format_duration(d)
}

/// A command the shell ran, as its marks (OSC 133) told of it.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct LastCommand {
    /// The command line as it was echoed; empty if none could be
    /// read.
    pub text: String,
    /// When it started.
    pub started: std::time::Instant,
    /// Its exit code (if the shell gave one) and how long it took;
    /// `None` while it runs.
    pub finished: Option<(Option<i32>, std::time::Duration)>,
}

impl TerminalState {
    /// Create a new terminal state with the given dimensions,
    /// scrollback capacity in lines, and resolved color theme.
    #[must_use]
    pub fn new(cols: usize, rows: usize, scrollback_lines: usize, theme: ResolvedTheme) -> Self {
        let (tx, rx) = mpsc::channel();
        let reply_tx = tx.clone();
        let event_proxy = EventProxy { tx };

        let config = TermConfig {
            // Programs may ask for the Kitty keyboard protocol (and
            // are told, when they ask, that Flux has it).
            kitty_keyboard: true,
            // The library is not to read a clipboard request: Flux's
            // own parser does, once, and with a limit on its size.
            osc52: alacritty_terminal::term::Osc52::Disabled,
            scrolling_history: scrollback_lines + HISTORY_SLACK,
            ..TermConfig::default()
        };
        let dims = TermDimensions { cols, rows };
        let term = Term::new(config, &dims, event_proxy);
        let parser = vte::ansi::Processor::new();

        Self {
            term,
            parser,
            theme,
            block_capture: BlockCapture::new(),
            block_parser: vte::Parser::new(),
            tracker: SpanTracker::new(),
            scrollback_cap: scrollback_lines,
            last_history: 0,
            view_bump: 0,
            view_floor: 0,
            blocks_before_alt: None,
            width_changed_under_alt: false,
            held_switch: None,
            blocks_enabled: true,
            search: None,
            selected_block: None,
            command_open: false,
            finished_commands: Vec::new(),
            last_command: None,
            event_rx: rx,
            reply_tx,
            keyboard_depth: [0; 2],
            keyboard_at_start: None,
            status_answers_left: 1,
            cols,
            rows,
        }
    }

    /// Use `theme` from now on. Colors are looked up when the screen
    /// is read, so text already on it, scrollback included, takes
    /// the new colors too.
    pub const fn set_theme(&mut self, theme: ResolvedTheme) {
        self.theme = theme;
    }

    /// Enable or disable the semantic stream (live-prompt hiding and
    /// span decoration). Row tracking keeps running either way so
    /// flipping it on later has history to work with.
    pub const fn set_blocks_enabled(&mut self, enabled: bool) {
        self.blocks_enabled = enabled;
    }

    /// Whether the semantic stream is on.
    #[must_use]
    pub const fn blocks_enabled(&self) -> bool {
        self.blocks_enabled
    }

    /// The column the next character written goes in, on the
    /// cursor's row: the cursor's own, or one past the last column
    /// when a character has just filled the row. alacritty then
    /// leaves the cursor on the last column with that cell written
    /// (`input_needs_wrap`), and what comes next goes to the next row.
    fn insertion_column(&self) -> usize {
        let cursor = &self.term.grid().cursor;
        cursor.point.column.0 + usize::from(cursor.input_needs_wrap)
    }

    /// The grid's row at `line` (0 is the top of the screen, lines
    /// below 0 are scrollback), or `None` where the grid now up has
    /// no such row. Every row read by number goes through here:
    /// asking the grid itself for a row it does not have ends the
    /// program.
    fn grid_row(&self, line: i64) -> Option<&Row<Cell>> {
        let grid = self.term.grid();
        let top = -num::i64_from_usize(grid.history_size());
        let bottom = num::i64_from_usize(grid.screen_lines());
        (top..bottom)
            .contains(&line)
            .then(|| &grid[Line(num::i32_from_i64(line))])
    }

    /// Primary-grid history size — live when the primary grid is
    /// active, the last settled value while an alt-screen program owns
    /// the display (the alt grid reports 0).
    fn tracked_history(&self) -> usize {
        if self.is_alt_screen() {
            self.last_history
        } else {
            self.term.grid().history_size()
        }
    }

    /// Absolute row of the top screen line right now.
    fn screen_top(&self) -> AbsRow {
        self.tracker.abs(self.term.grid().history_size(), 0)
    }

    /// Width of the screen in cells.
    #[must_use]
    pub const fn cols(&self) -> usize {
        self.cols
    }

    /// Height of the screen in cells, scrollback not counted.
    #[must_use]
    pub const fn rows(&self) -> usize {
        self.rows
    }

    /// Drain any events from `alacritty_terminal` (`PtyWrite`, Bell, Title).
    #[must_use]
    pub fn drain_events(&self) -> Vec<TermEvent> {
        let mut events = Vec::new();
        while let Ok(event) = self.event_rx.try_recv() {
            events.push(event);
        }
        events
    }

    /// Resize the terminal grid. A column change reflows history, which
    /// no row identity survives (alacritty drops its selection for the
    /// same reason) — spans are cleared and the live prompt re-marks on
    /// zle's redraw. A row-only change moves lines between screen and
    /// history without creating or destroying content rows, so absolute
    /// rows stay valid (regression-tested below).
    ///
    /// False, and nothing changed, for a size with no columns or no
    /// rows: a terminal has at least one cell.
    pub fn resize(&mut self, cols: usize, rows: usize) -> bool {
        // The layout never asks for less; were it to, the sums below
        // divide by the width.
        if cols == 0 || rows == 0 {
            log::error!("a terminal cannot be {cols} by {rows}; its size is left as it was");
            return false;
        }
        let cols_changed = cols != self.cols;
        // Under a full-screen program the grid in front is its own,
        // not the one the blocks are on: they are found again when
        // it leaves (`find_blocks_after_alt`).
        let under_alt = self.is_alt_screen();
        if cols_changed && under_alt {
            self.width_changed_under_alt = true;
        }
        // The rows first, on their own, as alacritty does inside one
        // change: they move no logical line, and the count a change
        // of width keeps is a count of the width's change alone.
        if cols_changed && rows != self.rows {
            self.resize_grid(self.cols, rows);
        }
        // A width change reflows the scrollback and scrambles row
        // identity — capture each block's content fingerprint first,
        // re-anchor afterwards (pain #27: blocks survive splits).
        let blocks = (cols_changed && !under_alt).then(|| self.capture_span_fingerprints());
        let found_by = if cols > self.cols {
            reflow::FoundBy::Top
        } else {
            reflow::FoundBy::Bottom
        };
        self.resize_grid(cols, rows);
        if cols_changed {
            self.view_floor = self.screen_top();
            if let Some(blocks) = blocks {
                self.reanchor_spans(blocks, found_by);
            }
        }
        true
    }

    /// Give alacritty's grid the size, then keep its history counted.
    fn resize_grid(&mut self, cols: usize, rows: usize) {
        self.cols = cols;
        self.rows = rows;
        self.term.resize(TermDimensions { cols, rows });
        // Shrinking rows pushes lines into history — count them.
        self.settle_history();
    }
}

impl std::fmt::Debug for TerminalState {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.debug_struct("TerminalState").finish_non_exhaustive()
    }
}

#[cfg(test)]
mod tests;
