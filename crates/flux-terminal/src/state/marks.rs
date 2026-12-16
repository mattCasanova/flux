//! Acting on what the marks' parser heard: the shell's marks
//! (OSC 133) become rows and commands, clears move the view's floor,
//! and the keyboard-mode stack is kept in bounds.

use std::time::Instant;

use alacritty_terminal::grid::Dimensions;

use super::{LastCommand, TermEvent, TerminalState};
use crate::blocks::{ShellPhase, StreamEvent};
use crate::spans::AbsRow;

/// After a screen clear issued by a command that had printed at most
/// this many rows of output, the command's block stays in view (Warp
/// keeps the `clear` block). More output than this and the clear
/// starts a fresh view — a `cargo watch -c` loop should not drag its
/// previous run back in.
const CLEAR_KEEP_OUTPUT_ROWS: AbsRow = 2;

/// The deepest a program's keyboard-mode stack may get.
const KEYBOARD_DEPTH_MOST: u16 = 32;

impl TerminalState {
    /// How deep the keyboard-mode stack is on the screen now up.
    fn keyboard_depth_mut(&mut self) -> &mut u16 {
        let alt_screen = self.is_alt_screen();
        let [main, alt] = &mut self.keyboard_depth;
        if alt_screen { alt } else { main }
    }

    /// Record marker rows / apply history wipes for events the side
    /// parser just fired, with the main parser caught up to them.
    /// `now` is when their bytes were read.
    pub(super) fn apply_stream_events(
        &mut self,
        events: &[StreamEvent],
        history_before: usize,
        now: Instant,
    ) {
        for &event in events {
            match event {
                StreamEvent::StatusAsked => self.answer_status_question(),
                StreamEvent::KeyboardPushed => self.keyboard_pushed(),
                StreamEvent::KeyboardPopped(count) => {
                    let depth = self.keyboard_depth_mut();
                    *depth = depth.saturating_sub(count);
                }
                StreamEvent::ScreenCleared => self.screen_cleared(),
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
                marker => self.apply_shell_mark(marker, now),
            }
        }
    }

    /// A program asked whether Flux hears what it is doing: say yes.
    ///
    /// Answered here, in its place among the program's other
    /// questions (a program may ask this and then what kind of
    /// terminal this is, and take the second answer coming first for
    /// a no).
    fn answer_status_question(&mut self) {
        // Only a running command is answered where the shell marks
        // its commands: an answer written at an idle prompt would
        // land on the command line.
        let at_prompt = self.block_capture.integration_active()
            && self.block_capture.shell_phase() != ShellPhase::Executing;
        if !at_prompt && self.status_answers_left > 0 {
            self.status_answers_left -= 1;
            let answer = TermEvent::PtyWrite(crate::status::ANSWER.to_string());
            // The receiver is this struct's own field, so it is there
            // for as long as this is.
            if self.reply_tx.send(answer).is_err() {
                log::error!(
                    "the terminal's own event queue is closed; the program's status question goes unanswered"
                );
            }
        }
    }

    /// A program put a keyboard mode on the stack of the screen now up.
    fn keyboard_pushed(&mut self) {
        let depth = self.keyboard_depth_mut();
        *depth += 1;
        // No program needs more than a few; one that pushes without
        // end has its newest taken back.
        if *depth > KEYBOARD_DEPTH_MOST {
            use alacritty_terminal::vte::ansi::Handler;
            *depth -= 1;
            self.term.pop_keyboard_modes(1);
        }
    }

    /// The main screen was cleared: the view starts again from here.
    fn screen_cleared(&mut self) {
        if self.is_alt_screen() {
            return;
        }
        let screen_top = self.screen_top();
        // Keep the clearing command's block in view when it is a
        // `clear`-like command (header + a couple of rows at most);
        // otherwise the view restarts here.
        let keep_from = self.tracker.spans().last().and_then(|span| {
            let executing = span.output_start.is_some() && !span.is_closed();
            let output_rows = screen_top - span.header_end();
            (executing && output_rows <= CLEAR_KEEP_OUTPUT_ROWS).then_some(span.prompt_start)
        });
        self.view_floor = keep_from.unwrap_or(screen_top);
    }

    /// One of the shell's marks (OSC 133) went by: a prompt began or
    /// ended, a command's output began, a command ended. `now` is
    /// when: a command's start and its length are taken from it.
    fn apply_shell_mark(&mut self, mark: StreamEvent, now: Instant) {
        self.drop_keyboard_modes_left_on(mark);
        let began = self.note_command_start_or_end(mark, now);
        // Row markers only mean something on the primary grid.
        if self.is_alt_screen() {
            return;
        }
        self.mark_row(mark, began, now);
    }

    /// The command is over (or a new prompt is up with no word that
    /// it ended): whatever keyboard mode its program left on is taken
    /// off. A program that died without tidying up would otherwise
    /// leave Ctrl+C arriving as an escape sequence that interrupts
    /// nothing.
    fn drop_keyboard_modes_left_on(&mut self, mark: StreamEvent) {
        if matches!(mark, StreamEvent::PromptStart | StreamEvent::CommandEnd(_))
            && !self.is_alt_screen()
            && self.keyboard_depth[0] > 0
        {
            use alacritty_terminal::vte::ansi::Handler;
            self.term.pop_keyboard_modes(u16::MAX);
            self.keyboard_depth[0] = 0;
        }
    }

    /// Keep count of commands as their marks go by, whatever screen
    /// is up. True if `mark` is the start of a new command.
    ///
    /// Every finished command is counted, in order, as its end marker
    /// goes by — a caller sampling `is_executing` between batches
    /// would miss a command that started and ended inside one, or one
    /// whose end is followed at once by the next command's start. A D
    /// with no C before it (an empty prompt redrawn) is not a command.
    fn note_command_start_or_end(&mut self, mark: StreamEvent, now: Instant) -> bool {
        match mark {
            StreamEvent::PromptStart => {
                // A prompt with no end mark before it (Ctrl-C at the
                // prompt, a shell that sends none): the command is
                // over.
                self.finish_last_command(None, now);
                false
            }
            StreamEvent::OutputStart => {
                self.command_open = true;
                // A command begins: remembered here; its text is read
                // when the prompt's rows can be (see `mark_row`). A
                // second start mark for a command already running is
                // not a new command.
                let began = self
                    .last_command
                    .as_ref()
                    .is_none_or(|last| last.finished.is_some());
                if began {
                    self.last_command = Some(LastCommand {
                        text: String::new(),
                        started: now,
                        finished: None,
                    });
                }
                began
            }
            StreamEvent::CommandEnd(code) => {
                if std::mem::take(&mut self.command_open) {
                    self.finished_commands.push(code);
                }
                self.finish_last_command(code, now);
                false
            }
            StreamEvent::PromptEnd
            | StreamEvent::ScreenCleared
            | StreamEvent::HistoryCleared
            | StreamEvent::Reset
            | StreamEvent::KeyboardPushed
            | StreamEvent::KeyboardPopped(_)
            | StreamEvent::StatusAsked => false,
        }
    }

    /// The last command, if it is still running, ended at `now` with
    /// `code`.
    fn finish_last_command(&mut self, code: Option<i32>, now: Instant) {
        if let Some(last) = &mut self.last_command
            && last.finished.is_none()
        {
            last.finished = Some((code, now.saturating_duration_since(last.started)));
        }
    }

    /// Record the row the cursor is on as the place of `mark`. `began`
    /// says the mark started a new command, whose text is then read.
    /// `now` times the block the mark opens or closes.
    fn mark_row(&mut self, mark: StreamEvent, began: bool, now: Instant) {
        let cursor = self.term.grid().cursor.point;
        let row = self
            .tracker
            .abs(self.term.grid().history_size(), cursor.line.0);
        match mark {
            StreamEvent::PromptStart => self.tracker.prompt_start(row),
            StreamEvent::PromptEnd => self.tracker.prompt_end(row, cursor.column.0),
            StreamEvent::OutputStart => {
                self.tracker.output_start(row, now);
                // Read now: once a full-screen program has the screen
                // the echo cannot be read back.
                if began {
                    let text = self.running_command_text().unwrap_or_default();
                    if let Some(last) = &mut self.last_command {
                        last.text = text;
                    }
                }
            }
            StreamEvent::CommandEnd(code) => self.tracker.command_end(row, code, now),
            StreamEvent::ScreenCleared
            | StreamEvent::HistoryCleared
            | StreamEvent::Reset
            | StreamEvent::StatusAsked
            | StreamEvent::KeyboardPushed
            | StreamEvent::KeyboardPopped(_) => log::error!(
                "{mark:?} was dealt with above and marks no row; no row is recorded for it"
            ),
        }
    }
}
