//! Feeding the shell's output in: the screen's parser and the
//! marks' parser over the same bytes, a step at a time, with the
//! history kept countable between steps.
//!
//! A switch to or from the alternate screen is acted on at the last
//! byte of the request (`CSI ? 1049 h` or `l`): the blocks are read
//! while the main screen is still in front, with every byte before
//! the request on it and none after; and they are found again as the
//! main screen comes back, before a later byte (a command's end, the
//! next prompt) reaches it. Inside a synchronized update (mode 2026)
//! alacritty holds the bytes, and the screen does not move at that
//! byte: the blocks read there, or the wish to find them again, are
//! held, and acted on once the update is seen to be over (before the
//! next marks or request, or at the end of the step). That is no
//! more precise than the update lets it be: the blocks are read
//! before the update's own bytes reach the main screen.

use std::time::Instant;

use alacritty_terminal::grid::Dimensions;
use alacritty_terminal::vte::ansi::Timeout;

use super::reflow::{BlocksRead, FoundBy};
use super::{HISTORY_SLACK, TermEvent, TerminalState};

/// Bytes fed between history checks. Bounds the lines one step can push
/// (one per LF in real output) so it stays under `HISTORY_SLACK`.
const FEED_STEP: usize = 512;

/// End (exclusive) of the side-parser run starting at `start`. A run
/// ends right *after* a byte that can terminate an OSC (`BEL`, `\\`,
/// `0x9c`) or right *before* a byte that introduces an escape sequence
/// (`ESC`, 8-bit DCS/CSI/OSC), so every control sequence sits at the
/// head of its run and every OSC completes exactly at a run end.
pub(super) fn run_end(bytes: &[u8], start: usize) -> usize {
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

impl TerminalState {
    /// Feed raw PTY output bytes into the terminal parser. `now` is
    /// when they were read: a command that starts or ends in them is
    /// timed by it.
    ///
    /// Two parsers run over the same bytes:
    /// - `self.parser` drives alacritty's grid, cursor, and scrollback.
    /// - `self.block_parser` drives `BlockCapture`, a stock `vte::Parser`
    ///   that only exists to intercept OSC 7 / OSC 133 (and the two
    ///   history-wiping controls, and a request to switch screens).
    ///   See `blocks.rs` for why alacritty's own layer can't see them.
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
    pub fn process_bytes(&mut self, bytes: &[u8], now: Instant) {
        self.status_answers_left = 1;
        for step in bytes.chunks(FEED_STEP) {
            self.feed_step(step, now);
            self.settle_history();
            self.act_on_a_held_switch();
        }
        self.pass_on_clipboard_asks();
    }

    /// The program asked to switch screens, and `through` ends with
    /// the request's last byte; `unfed` is what the main parser has
    /// not yet had before it. The main parser is fed up to that byte,
    /// the blocks are read while the main screen is in front, and the
    /// byte is fed alone; then what alacritty did decides.
    fn switch_screens(&mut self, unfed: &[u8], through: &[u8]) {
        self.parser.advance(&mut self.term, unfed);
        let Some((last, before)) = through.split_last() else {
            log::error!(
                "a request to switch screens came with no byte; the blocks are left as they are"
            );
            return;
        };
        self.parser.advance(&mut self.term, before);
        // An update that held an earlier switch may have ended here.
        self.act_on_a_held_switch();
        let was_alt = self.is_alt_screen();
        let blocks = (!was_alt).then(|| self.capture_span_fingerprints());
        self.parser
            .advance(&mut self.term, std::slice::from_ref(last));
        if self.in_synchronized_update() {
            self.held_switch = Some(HeldSwitch { was_alt, blocks });
        } else {
            self.screens_switched(was_alt, blocks);
        }
    }

    /// Acted on as the screen is seen after a request to switch:
    /// left (keep what the blocks looked like), back (find them
    /// again, the history settled first, as after a resize), or as
    /// it was (the blocks read go).
    fn screens_switched(&mut self, was_alt: bool, blocks: Option<BlocksRead>) {
        match (was_alt, self.is_alt_screen()) {
            (false, true) => self.blocks_before_alt = blocks,
            (true, false) => {
                self.settle_history();
                self.find_blocks_after_alt();
            }
            (false, false) | (true, true) => {}
        }
    }

    /// A switch held by a synchronized update, acted on once the
    /// update is over.
    fn act_on_a_held_switch(&mut self) {
        if self.in_synchronized_update() {
            return;
        }
        if let Some(HeldSwitch { was_alt, blocks }) = self.held_switch.take() {
            self.screens_switched(was_alt, blocks);
        }
    }

    /// alacritty is holding the bytes of a synchronized update
    /// (mode 2026): they reach the screen when it ends.
    fn in_synchronized_update(&self) -> bool {
        self.parser.sync_timeout().pending_timeout()
    }

    /// Queue what programs asked of the clipboard in these bytes
    /// (OSC 52) for the pane to act on, in the order they asked.
    fn pass_on_clipboard_asks(&mut self) {
        for ask in self.block_capture.take_clipboard_asks() {
            // The receiver is this struct's own field, so it is there
            // for as long as this is.
            if self.reply_tx.send(TermEvent::Clipboard(ask)).is_err() {
                log::error!(
                    "the terminal's own event queue is closed; a program's request of the clipboard is lost"
                );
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
            self.reanchor_spans(blocks, FoundBy::Cursor);
        } else {
            // Every request for the screen is seen at its last byte,
            // with the main screen in front, so this should not be:
            // nothing says what the blocks looked like. Their rows are
            // wrong now; marks on wrong rows are worse than none.
            log::error!(
                "the width changed under a full-screen program whose start was not seen: earlier blocks are no longer marked"
            );
            self.reanchor_spans(BlocksRead::none(), FoundBy::Cursor);
        }
    }

    fn feed_step(&mut self, bytes: &[u8], now: Instant) {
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
            let read = self
                .block_parser
                .advance_until_terminated(&mut self.block_capture, run);
            if self.block_capture.take_screen_switch() {
                // The run up to the request's last byte; the rest of
                // it is read as a run of its own.
                let Some(through) = run.get(..read) else {
                    log::error!(
                        "the marks' parser read {read} bytes of a run of {}; the marks in the rest of the output are not read",
                        run.len()
                    );
                    break;
                };
                self.switch_screens(unfed, through);
                i += read;
                main_start = i;
                continue;
            }
            if self.block_capture.has_events() {
                // "Before" state = the main parser caught up to the run
                // start; the run itself holds at most one control
                // sequence and it sits at the run's head, so nothing in
                // the run precedes it. A synchronized update that held a
                // switch of screens may have ended in `unfed`: the switch
                // is acted on before these marks.
                self.parser.advance(&mut self.term, unfed);
                self.act_on_a_held_switch();
                let history_before = self.tracked_history();
                self.parser.advance(&mut self.term, run);
                main_start = end;
                let events = self.block_capture.take_events();
                self.apply_stream_events(&events, history_before, now);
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

    /// Keep history observable: truncate anything above the configured
    /// cap (counting exactly what went), and notice if the ceiling was
    /// hit — meaning some drops went uncounted.
    pub(super) fn settle_history(&mut self) {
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
}

/// A switch of screens alacritty held in a synchronized update: the
/// screen as it was before the request, and the blocks read then.
pub(super) struct HeldSwitch {
    was_alt: bool,
    blocks: Option<BlocksRead>,
}
