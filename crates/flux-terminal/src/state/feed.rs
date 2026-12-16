//! Feeding the shell's output in: the screen's parser and the
//! marks' parser over the same bytes, a step at a time, with the
//! history kept countable between steps.

use std::time::Instant;

use alacritty_terminal::grid::Dimensions;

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
    pub fn process_bytes(&mut self, bytes: &[u8], now: Instant) {
        self.status_answers_left = 1;
        for step in bytes.chunks(FEED_STEP) {
            let was_alt = self.is_alt_screen();
            // The blocks are read from the main screen while it is
            // still the one in front: after the switch it is out of
            // reach.
            let before =
                (!was_alt && asks_for_alt_screen(step)).then(|| self.capture_span_fingerprints());
            self.feed_step(step, now);
            self.settle_history();
            match (was_alt, self.is_alt_screen()) {
                (false, true) => self.blocks_before_alt = before,
                (true, false) => self.find_blocks_after_alt(),
                _ => {}
            }
        }
        self.pass_on_clipboard_asks();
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

/// Do these bytes ask for the alternate screen (`CSI ? 1049 h`, and
/// the older 1047 and 47, alone or among other modes)? A quick look
/// before the bytes are fed, so that the blocks can be read while
/// the main screen is still in front. A request cut in two by the
/// end of `bytes` is not seen.
pub(super) fn asks_for_alt_screen(bytes: &[u8]) -> bool {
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
