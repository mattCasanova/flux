//! Wraps `alacritty_terminal::Term` with a clean interface.
//!
//! Feeds PTY bytes through the vte parser into Term, then converts
//! the grid to a `TerminalGrid` for the renderer.

use std::sync::mpsc;

use alacritty_terminal::event::{Event, EventListener};
use alacritty_terminal::grid::{Dimensions, Row, Scroll};
use alacritty_terminal::index::{Boundary, Column, Direction, Line, Point, Side};
use alacritty_terminal::selection::{Selection, SelectionType};
use alacritty_terminal::term::Config as TermConfig;
use alacritty_terminal::term::cell::Cell;
use alacritty_terminal::term::search::{Match, RegexSearch};
use alacritty_terminal::term::{Term, TermMode};
use alacritty_terminal::vte;
use flux_types::num;
use flux_types::{CellData, CellFlags, Color, ResolvedTheme, TerminalGrid};

use crate::blocks::{BlockCapture, ShellPhase, StreamEvent};
use crate::spans::{AbsRow, Span, SpanTracker};

mod block_nav;
mod reflow;
mod search;
#[cfg(test)]
mod tests;
mod view;

use search::SearchState;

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

/// Bytes fed between history checks. Bounds the lines one step can push
/// (one per LF in real output) so it stays under `HISTORY_SLACK`.
const FEED_STEP: usize = 512;

/// How a mouse gesture groups cells.
///
/// Mapped onto alacritty's selection machinery (which anchors to
/// CONTENT in absolute scrollback coordinates, so selections survive
/// scrolling and can span far more than one screen).
#[derive(Debug, Copy, Clone, PartialEq, Eq)]
pub enum SelectMode {
    /// Cell-by-cell (click + drag).
    Char,
    /// Word-snapped (double-click).
    Word,
    /// Whole lines (triple-click).
    Line,
    /// Rectangular (Alt+drag).
    Block,
}

impl SelectMode {
    const fn to_alacritty(self) -> SelectionType {
        match self {
            Self::Char => SelectionType::Simple,
            Self::Word => SelectionType::Semantic,
            Self::Line => SelectionType::Lines,
            Self::Block => SelectionType::Block,
        }
    }
}

/// Events that `alacritty_terminal` sends back (bell, title change, etc.)
#[derive(Debug)]
pub enum TermEvent {
    /// Write these bytes back to the PTY (terminal query responses).
    PtyWrite(String),
    /// Terminal bell.
    Bell,
    /// Window title changed.
    Title(String),
}

/// Event listener that captures `alacritty_terminal` events via channel.
struct EventProxy {
    tx: mpsc::Sender<TermEvent>,
}

impl EventListener for EventProxy {
    fn send_event(&self, event: Event) {
        match event {
            Event::PtyWrite(text) => {
                drop(self.tx.send(TermEvent::PtyWrite(text)));
            }
            Event::Title(title) => {
                drop(self.tx.send(TermEvent::Title(title)));
            }
            // The program took its title back: none is set now.
            Event::ResetTitle => {
                drop(self.tx.send(TermEvent::Title(String::new())));
            }
            Event::Bell => {
                drop(self.tx.send(TermEvent::Bell));
            }
            _ => {}
        }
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

/// After a screen clear issued by a command that had printed at most
/// this many rows of output, the command's block stays in view (Warp
/// keeps the `clear` block). More output than this and the clear
/// starts a fresh view — a `cargo watch -c` loop should not drag its
/// previous run back in.
const CLEAR_KEEP_OUTPUT_ROWS: AbsRow = 2;

/// End (exclusive) of the side-parser run starting at `start`. A run
/// ends right *after* a byte that can terminate an OSC (`BEL`, `\\`,
/// `0x9c`) or right *before* a byte that introduces an escape sequence
/// (`ESC`, 8-bit DCS/CSI/OSC), so every control sequence sits at the
/// head of its run and every OSC completes exactly at a run end.
fn run_end(bytes: &[u8], start: usize) -> usize {
    let is_terminator = |b: u8| matches!(b, 0x07 | b'\\' | 0x9c);
    let is_introducer = |b: u8| matches!(b, 0x1b | 0x90 | 0x9b | 0x9d);
    // An introducer at the head belongs to this run.
    let scan = match bytes.get(start) {
        Some(&head) if is_introducer(head) => start + 1,
        _ => start,
    };
    for (at, &b) in bytes.iter().enumerate().skip(scan) {
        if is_terminator(b) {
            return at + 1;
        }
        if is_introducer(b) {
            return at;
        }
    }
    bytes.len()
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
    /// `CLEAR_KEEP_OUTPUT_ROWS`), history wipes, and resets.
    view_floor: AbsRow,
    /// What each block looked like when a full-screen program took
    /// the screen, kept while it has it. A width change then reflows
    /// the main screen out of sight; when the program leaves, the
    /// blocks are found again by these. `None` on the main screen.
    blocks_before_alt: Option<Vec<reflow::SpanFingerprint>>,
    /// The width changed while a full-screen program had the screen.
    width_changed_under_alt: bool,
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
    /// How many more times the status question is answered in this
    /// batch of bytes: a flood of questions gets one answer.
    status_answers_left: u8,
    cols: usize,
    rows: usize,
}

/// The deepest a program's keyboard-mode stack may get.
const KEYBOARD_DEPTH_MOST: u16 = 32;

/// How the program has asked for keys to be sent to it.
#[derive(Debug, Clone, Copy, Default, PartialEq, Eq)]
#[expect(
    clippy::struct_excessive_bools,
    reason = "each field is a separate keyboard-protocol flag the program sets on its own"
)]
pub struct KeyboardAsked {
    /// Arrow keys in their application form (DECCKM).
    pub app_cursor: bool,
    /// Kitty keyboard protocol: tell apart keys the old sequences
    /// cannot (Shift+Enter from Enter, Ctrl+I from Tab).
    pub tell_apart: bool,
    /// Kitty keyboard protocol: every key as an escape sequence.
    pub all_keys: bool,
    /// Kitty keyboard protocol: send the text a key types with it.
    pub with_text: bool,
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
            blocks_enabled: true,
            search: None,
            selected_block: None,
            command_open: false,
            finished_commands: Vec::new(),
            last_command: None,
            event_rx: rx,
            reply_tx,
            keyboard_depth: [0; 2],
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

    /// Feed raw PTY output bytes into the terminal parser.
    ///
    /// Two parsers run over the same bytes:
    /// - `self.parser` drives alacritty's grid, cursor, and scrollback.
    /// - `self.block_parser` drives `BlockCapture`, a stock `vte::Parser`
    ///   that only exists to intercept OSC 7 / OSC 133 (and the two
    ///   history-wiping controls). See `blocks.rs` for why alacritty's
    ///   own layer can't see them.
    ///
    /// The side parser runs *first*, in runs split at bytes that can end
    /// an OSC (`BEL`, `\\`, `0x9c`) or start an escape sequence. When a
    /// run fires an event, the main parser is caught up to that exact
    /// byte before the event is acted on, so the cursor row and history
    /// size read at that moment are the ones the marker landed on. Runs
    /// that fire nothing cost one cheap side-parser call; the main parser
    /// still sees the bytes in bulk.
    ///
    /// Bytes are also stepped in `FEED_STEP` slices with a history settle
    /// between them — see `HISTORY_SLACK`.
    pub fn process_bytes(&mut self, bytes: &[u8]) {
        self.status_answers_left = 1;
        for step in bytes.chunks(FEED_STEP) {
            let was_alt = self.is_alt_screen();
            // The blocks are read from the main screen while it is
            // still the one in front: after the switch it is out of
            // reach.
            let before =
                (!was_alt && asks_for_alt_screen(step)).then(|| self.capture_span_fingerprints());
            self.feed_step(step);
            self.settle_history();
            match (was_alt, self.is_alt_screen()) {
                (false, true) => self.blocks_before_alt = before,
                (true, false) => self.find_blocks_after_alt(),
                _ => {}
            }
        }
    }

    /// A full-screen program has given the screen back. If the width
    /// changed while it had it, the main screen was reflowed and the
    /// blocks' rows are no longer theirs: find each again by what it
    /// looked like before.
    fn find_blocks_after_alt(&mut self) {
        let before = self.blocks_before_alt.take();
        if !std::mem::take(&mut self.width_changed_under_alt) {
            return;
        }
        if let Some(blocks) = before {
            self.reanchor_spans(blocks);
        } else {
            // The program's request for the screen was not seen
            // whole (it was cut between two reads), so nothing says
            // what the blocks looked like. Their rows are wrong now;
            // marks on wrong rows are worse than none.
            log::warn!(
                "the width changed under a full-screen program whose start was not seen whole: earlier blocks are no longer marked"
            );
            self.reanchor_spans(Vec::new());
        }
    }

    /// The program here is seen to be gone: nothing it said stands.
    pub fn forget_program_status(&mut self) {
        self.block_capture.forget_status();
    }

    /// Every name the shell here can run — commands, builtins,
    /// aliases, functions — if its integration has said. `None` for
    /// a shell that tells Flux nothing (then nothing is known to be
    /// missing either).
    #[must_use]
    pub const fn shell_names(&self) -> Option<&std::sync::Arc<std::collections::HashSet<String>>> {
        self.block_capture.names()
    }

    /// True once after the shell's names change.
    pub fn take_shell_names_changed(&mut self) -> bool {
        self.block_capture.take_names_changed()
    }

    /// What the program here says it is doing (OSC 7501), if it has
    /// said anything since the shell's last prompt.
    #[must_use]
    pub fn program_status(&self) -> Option<crate::status::Summary> {
        self.block_capture.status().summary()
    }

    /// True once after the program's word on what it is doing changes.
    pub fn take_program_status_changed(&mut self) -> bool {
        self.block_capture.take_status_changed()
    }

    fn feed_step(&mut self, bytes: &[u8]) {
        let mut main_start = 0;
        let mut i = 0;
        while i < bytes.len() {
            let end = run_end(bytes, i);
            // `run_end` gives an end after `i` and within `bytes`,
            // and `main_start` is an earlier end; were either not
            // so, the rest goes to the screen with its marks unread.
            let (Some(unfed), Some(run)) = (bytes.get(main_start..i), bytes.get(i..end)) else {
                log::error!(
                    "a run of output at {i}..{end} (shown up to {main_start}) is not within its {} bytes; the marks in the rest of them are not read",
                    bytes.len()
                );
                break;
            };
            self.block_parser.advance(&mut self.block_capture, run);
            if self.block_capture.has_events() {
                // "Before" state = the main parser caught up to the run
                // start; the run itself holds at most one control
                // sequence and it sits at the run's head, so nothing in
                // the run precedes it.
                self.parser.advance(&mut self.term, unfed);
                let history_before = self.tracked_history();
                self.parser.advance(&mut self.term, run);
                main_start = end;
                let events = self.block_capture.take_events();
                self.apply_stream_events(&events, history_before);
            }
            i = end;
        }
        match bytes.get(main_start..) {
            Some(rest) => self.parser.advance(&mut self.term, rest),
            None => log::error!(
                "output was shown up to byte {main_start} of {}; nothing is left to show",
                bytes.len()
            ),
        }
    }

    /// How deep the keyboard-mode stack is on the screen now up.
    fn keyboard_depth_mut(&mut self) -> &mut u16 {
        let alt_screen = self.is_alt_screen();
        let [main, alt] = &mut self.keyboard_depth;
        if alt_screen { alt } else { main }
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

    /// Record marker rows / apply history wipes for events the side
    /// parser just fired, with the main parser caught up to them.
    fn apply_stream_events(&mut self, events: &[StreamEvent], history_before: usize) {
        for &event in events {
            match event {
                StreamEvent::StatusAsked => {
                    // Answered here, in its place among the program's
                    // other questions (a program may ask this and then
                    // what kind of terminal this is, and take the
                    // second answer coming first for a no).
                    //
                    // Only a running command is answered where the
                    // shell marks its commands: an answer written at
                    // an idle prompt would land on the command line.
                    let at_prompt = self.block_capture.integration_active()
                        && self.block_capture.shell_phase() != ShellPhase::Executing;
                    if !at_prompt && self.status_answers_left > 0 {
                        self.status_answers_left -= 1;
                        // The receiver is this struct's own field.
                        drop(
                            self.reply_tx
                                .send(TermEvent::PtyWrite(crate::status::ANSWER.to_string())),
                        );
                    }
                }
                StreamEvent::KeyboardPushed => {
                    let depth = self.keyboard_depth_mut();
                    *depth += 1;
                    // No program needs more than a few; one that
                    // pushes without end has its newest taken back.
                    if *depth > KEYBOARD_DEPTH_MOST {
                        use alacritty_terminal::vte::ansi::Handler;
                        *depth -= 1;
                        self.term.pop_keyboard_modes(1);
                    }
                }
                StreamEvent::KeyboardPopped(count) => {
                    let depth = self.keyboard_depth_mut();
                    *depth = depth.saturating_sub(count);
                }
                StreamEvent::ScreenCleared => {
                    if self.is_alt_screen() {
                        continue;
                    }
                    let screen_top = self.screen_top();
                    // Keep the clearing command's block in view when it
                    // is a `clear`-like command (header + a couple of
                    // rows at most); otherwise the view restarts here.
                    let keep_from = self.tracker.spans().last().and_then(|span| {
                        let executing = span.output_start.is_some() && !span.is_closed();
                        let output_rows = screen_top - span.header_end();
                        (executing && output_rows <= CLEAR_KEEP_OUTPUT_ROWS)
                            .then_some(span.prompt_start)
                    });
                    self.view_floor = keep_from.unwrap_or(screen_top);
                }
                StreamEvent::HistoryCleared => {
                    if !self.is_alt_screen() {
                        self.tracker.history_cleared(history_before);
                        self.view_floor = self.screen_top();
                    }
                }
                StreamEvent::Reset => {
                    // RIS also leaves the alt screen, so by now the
                    // primary grid is active (and empty).
                    self.tracker.reset(history_before);
                    self.view_floor = self.screen_top();
                    self.keyboard_depth = [0; 2];
                }
                marker => {
                    // Every finished command is counted, in order, as
                    // its end marker goes by — a caller sampling
                    // `is_executing` between batches would miss a
                    // command that started and ended inside one, or
                    // one whose end is followed at once by the next
                    // command's start. A D with no C before it (an
                    // empty prompt redrawn) is not a command.
                    // A command begins: remembered here, whatever
                    // screen is up; its text is read below, when the
                    // prompt's rows can be. A second start mark for a
                    // command already running is not a new command.
                    // The command is over (or a new prompt is up with
                    // no word that it ended): whatever keyboard mode
                    // its program left on is taken off. A program
                    // that died without tidying up would otherwise
                    // leave Ctrl+C arriving as an escape sequence
                    // that interrupts nothing.
                    if matches!(
                        marker,
                        StreamEvent::PromptStart | StreamEvent::CommandEnd(_)
                    ) && !self.is_alt_screen()
                        && self.keyboard_depth[0] > 0
                    {
                        use alacritty_terminal::vte::ansi::Handler;
                        self.term.pop_keyboard_modes(u16::MAX);
                        self.keyboard_depth[0] = 0;
                    }
                    let mut began = false;
                    match marker {
                        StreamEvent::PromptStart => {
                            // A prompt with no end mark before it
                            // (Ctrl-C at the prompt, a shell that
                            // sends none): the command is over.
                            if let Some(last) = &mut self.last_command
                                && last.finished.is_none()
                            {
                                last.finished = Some((None, last.started.elapsed()));
                            }
                        }
                        StreamEvent::OutputStart => {
                            self.command_open = true;
                            if self
                                .last_command
                                .as_ref()
                                .is_none_or(|last| last.finished.is_some())
                            {
                                began = true;
                                self.last_command = Some(LastCommand {
                                    text: String::new(),
                                    started: std::time::Instant::now(),
                                    finished: None,
                                });
                            }
                        }
                        StreamEvent::CommandEnd(code) => {
                            if std::mem::take(&mut self.command_open) {
                                self.finished_commands.push(code);
                            }
                            if let Some(last) = &mut self.last_command
                                && last.finished.is_none()
                            {
                                last.finished = Some((code, last.started.elapsed()));
                            }
                        }
                        _ => {}
                    }
                    // Row markers only mean something on the primary grid.
                    if self.is_alt_screen() {
                        continue;
                    }
                    let cursor = self.term.grid().cursor.point;
                    let row = self
                        .tracker
                        .abs(self.term.grid().history_size(), cursor.line.0);
                    match marker {
                        StreamEvent::PromptStart => self.tracker.prompt_start(row),
                        StreamEvent::PromptEnd => self.tracker.prompt_end(row, cursor.column.0),
                        StreamEvent::OutputStart => {
                            self.tracker.output_start(row);
                            // Read now: once a full-screen program has
                            // the screen the echo cannot be read back.
                            if began {
                                let text = self.running_command_text().unwrap_or_default();
                                if let Some(last) = &mut self.last_command {
                                    last.text = text;
                                }
                            }
                        }
                        StreamEvent::CommandEnd(code) => self.tracker.command_end(row, code),
                        StreamEvent::ScreenCleared
                        | StreamEvent::HistoryCleared
                        | StreamEvent::Reset
                        | StreamEvent::StatusAsked
                        | StreamEvent::KeyboardPushed
                        | StreamEvent::KeyboardPopped(_) => log::error!(
                            "{marker:?} was dealt with above and marks no row; no row is recorded for it"
                        ),
                    }
                }
            }
        }
    }

    /// Keep history observable: truncate anything above the configured
    /// cap (counting exactly what went), and notice if the ceiling was
    /// hit — meaning some drops went uncounted.
    fn settle_history(&mut self) {
        if self.is_alt_screen() {
            return;
        }
        let history = self.term.grid().history_size();
        if history >= self.scrollback_cap + HISTORY_SLACK {
            log::warn!(
                "history ceiling hit in one feed step ({history} lines); span tracking reset"
            );
            self.tracker.tracking_lost();
        }
        if history > self.scrollback_cap {
            let excess = history - self.scrollback_cap;
            let grid = self.term.grid_mut();
            grid.update_history(self.scrollback_cap);
            grid.update_history(self.scrollback_cap + HISTORY_SLACK);
            self.tracker.history_dropped(excess);
        }
        self.last_history = self.term.grid().history_size();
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

    /// Scroll the display by `lines` (positive = up into history,
    /// negative = down towards the live tail). Alacritty clamps at
    /// both ends, so overshooting is a no-op.
    pub fn scroll_lines(&mut self, lines: i32) {
        self.term.scroll_display(Scroll::Delta(lines));
    }

    /// Scroll one screen up into history.
    pub fn scroll_page_up(&mut self) {
        self.term.scroll_display(Scroll::PageUp);
    }

    /// Scroll one screen down, toward the live tail.
    pub fn scroll_page_down(&mut self) {
        self.term.scroll_display(Scroll::PageDown);
    }

    /// Scroll back down to the live tail.
    pub fn scroll_to_bottom(&mut self) {
        self.term.scroll_display(Scroll::Bottom);
    }

    /// Current history offset in lines. 0 = tailing live output;
    /// positive = the user has scrolled that many lines into history.
    /// When new output arrives while scrolled up, alacritty grows the
    /// offset internally so the viewport doesn't jump — no gate needed
    /// on our side.
    #[must_use]
    pub fn display_offset(&self) -> usize {
        self.term.grid().display_offset()
    }

    /// Convert a viewport cell to alacritty grid coordinates (absolute
    /// within the visible+history window): grid line = viewport row −
    /// (display offset + the hidden-prompt bump the last snapshot
    /// applied, so clicks land on what was actually painted).
    fn viewport_to_point(&self, col: usize, row: usize) -> Point {
        let offset = self.display_offset() + self.view_bump;
        let line = Line(num::i32_from_usize(row) - num::i32_from_usize(offset));
        Point::new(line, Column(col.min(self.cols.saturating_sub(1))))
    }

    /// Begin a selection at a viewport cell. `right_side` picks the
    /// half of the cell the pointer landed in (char-precise edges).
    pub fn start_selection(&mut self, mode: SelectMode, col: usize, row: usize, right_side: bool) {
        let point = self.viewport_to_point(col, row);
        let side = if right_side { Side::Right } else { Side::Left };
        self.term.selection = Some(Selection::new(mode.to_alacritty(), point, side));
    }

    /// Extend the active selection to a viewport cell (drag /
    /// Shift+click).
    pub fn update_selection(&mut self, col: usize, row: usize, right_side: bool) {
        let point = self.viewport_to_point(col, row);
        let side = if right_side { Side::Right } else { Side::Left };
        if let Some(selection) = &mut self.term.selection {
            selection.update(point, side);
        }
    }

    /// Drop the text selection, if there is one.
    pub const fn clear_terminal_selection(&mut self) {
        self.term.selection = None;
    }

    /// Whether there is a text selection, even an empty one (a
    /// click that never dragged).
    #[must_use]
    pub const fn has_selection(&self) -> bool {
        self.term.selection.is_some()
    }

    /// The selected text, across scrollback if the selection spans it.
    /// None when there's no selection or it's empty (a click that
    /// never dragged).
    #[must_use]
    pub fn selection_text(&self) -> Option<String> {
        self.term.selection_to_string().filter(|s| !s.is_empty())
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

    /// The shell's current working directory, if known via OSC 7.
    /// Returns `None` until the shell emits its first OSC 7 sequence.
    #[must_use]
    pub fn cwd(&self) -> Option<&std::path::Path> {
        self.block_capture.cwd()
    }

    /// Exit codes of the commands that finished since the last call,
    /// oldest first (`None` = the shell did not report one). Draining:
    /// each command is handed out once.
    pub fn take_finished_commands(&mut self) -> Vec<Option<i32>> {
        std::mem::take(&mut self.finished_commands)
    }

    /// The command now running, or the last one that ran, if the
    /// shell marks its commands (OSC 133).
    #[must_use]
    pub const fn last_command(&self) -> Option<&LastCommand> {
        self.last_command.as_ref()
    }

    /// Exit code of the last finished command, if known via OSC 133;D.
    #[must_use]
    pub const fn last_exit_code(&self) -> Option<i32> {
        self.block_capture.last_exit_code()
    }

    /// True when the program on the other end of the PTY is using the
    /// alternate screen buffer — vim, less, man, htop, tmux all set this
    /// bit. It's the single most reliable signal that the user is in a
    /// full-screen program that owns the keyboard.
    #[must_use]
    pub fn is_alt_screen(&self) -> bool {
        self.term.mode().contains(TermMode::ALT_SCREEN)
    }

    /// True when the child program has enabled bracketed paste mode — the
    /// terminal should wrap pasted text in `\x1b[200~` / `\x1b[201~` so the
    /// program can distinguish it from typed input. Most shells and vim
    /// enable this by default.
    #[must_use]
    pub fn is_bracketed_paste(&self) -> bool {
        self.term.mode().contains(TermMode::BRACKETED_PASTE)
    }

    /// True when the child program has requested xterm mouse reporting
    /// (vim with `mouse=a`, htop, …). Local mouse selection defers to
    /// the program in that case.
    #[must_use]
    pub fn wants_mouse_reporting(&self) -> bool {
        self.term.mode().intersects(TermMode::MOUSE_MODE)
    }

    /// True when wheel events over the alt screen should be translated
    /// to arrow keys (DECSET 1007 — on by default in alacritty's mode,
    /// cleared by programs that want raw wheel control).
    #[must_use]
    pub fn alternate_scroll(&self) -> bool {
        self.term.mode().contains(TermMode::ALTERNATE_SCROLL)
    }

    /// True when the program requested the SGR mouse encoding
    /// (DECSET 1006) — modern programs all do; the legacy `\x1b[M`
    /// byte encoding is the fallback.
    #[must_use]
    pub fn sgr_mouse(&self) -> bool {
        self.term.mode().contains(TermMode::SGR_MOUSE)
    }

    /// True when the program wants drag events while a button is held
    /// (DECSET 1002 button-event or 1003 any-event tracking).
    #[must_use]
    pub fn reports_mouse_drag(&self) -> bool {
        self.term
            .mode()
            .intersects(TermMode::MOUSE_DRAG | TermMode::MOUSE_MOTION)
    }

    /// True when the program requested hover motion with no button held
    /// (DECSET 1003 any-event tracking only — Claude Code enables this).
    #[must_use]
    pub fn reports_mouse_motion(&self) -> bool {
        self.term.mode().contains(TermMode::MOUSE_MOTION)
    }

    /// What the program has asked of the keyboard: see
    /// [`KeyboardAsked`].
    #[must_use]
    pub fn keyboard_asked(&self) -> KeyboardAsked {
        let mode = self.term.mode();
        KeyboardAsked {
            app_cursor: mode.contains(TermMode::APP_CURSOR),
            tell_apart: mode.contains(TermMode::DISAMBIGUATE_ESC_CODES),
            all_keys: mode.contains(TermMode::REPORT_ALL_KEYS_AS_ESC),
            with_text: mode.contains(TermMode::REPORT_ASSOCIATED_TEXT),
        }
    }

    /// True when the application cursor-keys mode is active (DECCKM) —
    /// arrow keys must then be encoded as `\x1bOA`-style sequences.
    #[must_use]
    pub fn app_cursor_keys(&self) -> bool {
        self.term.mode().contains(TermMode::APP_CURSOR)
    }

    /// True once shell integration has produced any OSC 133 marker on
    /// this terminal.
    #[must_use]
    pub const fn integration_active(&self) -> bool {
        self.block_capture.integration_active()
    }

    /// True while a command is running (between OSC 133;C and 133;D).
    /// Keyboard routing sends keys straight to the PTY during this
    /// window so interactive programs that never touch the alt screen
    /// (sudo prompts, REPLs) receive keystrokes directly.
    #[must_use]
    pub fn is_executing(&self) -> bool {
        self.block_capture.integration_active()
            && self.block_capture.shell_phase() == ShellPhase::Executing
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
        // A width change reflows the scrollback and scrambles row
        // identity — capture each block's content fingerprint first,
        // re-anchor afterwards (pain #27: blocks survive splits).
        let fingerprints = (cols_changed && !under_alt).then(|| self.capture_span_fingerprints());
        self.cols = cols;
        self.rows = rows;
        let dims = TermDimensions { cols, rows };
        self.term.resize(dims);
        // Shrinking rows pushes lines into history — count them.
        self.settle_history();
        if cols_changed {
            self.view_floor = self.screen_top();
            if let Some(fingerprints) = fingerprints {
                self.reanchor_spans(fingerprints);
            }
        }
        true
    }
}

/// Do these bytes ask for the alternate screen (`CSI ? 1049 h`, and
/// the older 1047 and 47, alone or among other modes)? A quick look
/// before the bytes are fed, so that the blocks can be read while
/// the main screen is still in front. A request cut in two by the
/// end of `bytes` is not seen.
fn asks_for_alt_screen(bytes: &[u8]) -> bool {
    let mut rest = bytes;
    while let Some(at) = rest.windows(3).position(|w| w == b"\x1b[?") {
        let Some(params) = rest.get(at + 3..) else {
            return false;
        };
        let end = params
            .iter()
            .position(|b| !(b.is_ascii_digit() || *b == b';'))
            .unwrap_or(params.len());
        let (modes, after) = params.split_at(end);
        if after.first() == Some(&b'h')
            && modes
                .split(|b| *b == b';')
                .any(|mode| matches!(mode, b"1049" | b"1047" | b"47"))
        {
            return true;
        }
        rest = after;
    }
    false
}

impl std::fmt::Debug for TerminalState {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.debug_struct("TerminalState").finish_non_exhaustive()
    }
}
