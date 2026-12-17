//! The person's side of the generated runs: what the box submits,
//! the keys it sends at a prompt, and what is typed or pasted to a
//! running command, each with what `Pane` tells the terminal of it.

use alacritty_terminal::grid::Dimensions;

use super::{Input, LINES, NOTHING, ROWS, Run, SCROLLBACK, TYPED};

/// The byte Ctrl+C sends.
const CTRL_C: u8 = 0x03;

impl Run {
    /// Whether the person sends more now: mostly once the shell has
    /// read what came before, at times before.
    fn may_send(&mut self) -> bool {
        self.input.is_empty() || (self.input.len() < 4 && self.dice.below(5) == 0)
    }

    /// The box submits `line`, as `Pane::submit` does: one line, or
    /// several in one paste the shell takes whole, is kept; several
    /// sent raw are not.
    fn submit(&mut self, line: &str) {
        let several = line.contains('\n');
        let whole = !several || self.state.is_bracketed_paste();
        if several && whole {
            self.input.push_back(Input::Paste(line.into()));
        } else {
            for (index, part) in line.split('\n').enumerate() {
                if index > 0 {
                    self.input.push_back(Input::Enter);
                }
                self.input.push_back(Input::Text(part.into()));
            }
        }
        self.input.push_back(Input::Enter);
        self.counts.behind_interrupt += usize::from(self.input.contains(&Input::Interrupt));
        if whole {
            self.state.submitted(line);
        } else {
            self.state.submitted_in_parts();
        }
    }

    pub(super) fn submit_a_command(&mut self) {
        if !self.may_send() {
            return;
        }
        let line = if self.dice.below(8) == 0 {
            format!("echo{}", " y".repeat(10 + self.dice.below(40)))
        } else {
            self.dice.pick(&LINES).to_string()
        };
        self.submit(&line);
        self.counts.submits += 1;
    }

    pub(super) fn submit_several(&mut self) {
        if !self.may_send() {
            return;
        }
        let line = format!("{}\n{}", self.dice.pick(&LINES), self.dice.pick(&LINES));
        if self.state.is_bracketed_paste() {
            self.counts.several_whole += 1;
        } else {
            self.counts.several_raw += 1;
        }
        self.submit(&line);
    }

    pub(super) fn submit_nothing(&mut self) {
        if !self.may_send() {
            return;
        }
        let text = self.dice.pick(&NOTHING);
        self.submit(text);
        self.counts.blanks += 1;
    }

    /// A `!` line, which the shell drops (`!nosuch`) or expands and
    /// may put back on its own line (`!!`): see
    /// [`Run::history_expansion`].
    pub(super) fn submit_dropped(&mut self) {
        if !self.may_send() {
            return;
        }
        let line = self.dice.pick(&["!nosuch", "!!"]);
        self.submit(line);
        self.counts.dropped += 1;
    }

    /// A control key from the box at a prompt (`Pane::send`), behind
    /// whatever the shell has not read: Ctrl+C, Ctrl+P or Ctrl+L.
    pub(super) fn box_key(&mut self) {
        self.counts.keys_behind += usize::from(!self.input.is_empty());
        match self.dice.below(3) {
            0 => {
                self.state.keys_sent(&[CTRL_C]);
                self.input.clear();
                self.input.push_back(Input::Interrupt);
            }
            1 => {
                self.state.keys_sent(b"\x10");
                self.input.push_back(Input::Recall);
            }
            _ => {
                self.state.keys_sent(b"\x0c");
                self.input.push_back(Input::ClearScreen);
            }
        }
        self.counts.box_keys += 1;
    }

    /// Keys typed to a running command (`Pane::send`).
    fn type_to_program(&mut self, input: Input) {
        let past_enter = self.input.contains(&Input::Enter);
        self.counts.past_enter += usize::from(past_enter && input != Input::Enter);
        match &input {
            Input::Text(text) => self.state.keys_sent(text.as_bytes()),
            Input::Enter => self.state.keys_sent(b"\r"),
            other => panic!("{other:?} is not typed to a program"),
        }
        self.program_gets(input);
    }

    /// What was sent to a running command reaches it: a full-screen
    /// program reads it at once; otherwise it waits to be read.
    fn program_gets(&mut self, input: Input) {
        if self.full_screen() {
            self.counts.eaten += 1;
        } else {
            self.input.push_back(input);
        }
    }

    /// Keys typed while a command runs, at times with an Enter, at
    /// times more keys after it.
    pub(super) fn type_ahead(&mut self) {
        let text = self.dice.pick(&TYPED).to_string();
        self.type_to_program(Input::Text(text));
        if self.dice.below(3) == 0 {
            self.type_to_program(Input::Enter);
            if self.dice.below(2) == 0 {
                let more = self.dice.pick(&TYPED).to_string();
                self.type_to_program(Input::Text(more));
            }
        }
        self.counts.typed_ahead += 1;
    }

    /// A paste to a running command (`Pane::paste`), raw: the shell
    /// turned bracketed pastes off to run it.
    pub(super) fn paste_to_program(&mut self) {
        self.state.paste_sent();
        let text = self.dice.pick(&TYPED).to_string();
        self.program_gets(Input::Text(text));
        self.counts.pastes += 1;
    }

    /// Ctrl+C to a running command (`Pane::send`): the signal ends it
    /// and throws away what was typed and not read. A full-screen
    /// program reads it as a key.
    pub(super) fn interrupt_program(&mut self) {
        if self.running.is_none() {
            return;
        }
        self.state.keys_sent(&[CTRL_C]);
        if self.full_screen() {
            self.counts.eaten += 1;
            return;
        }
        self.input.clear();
        self.feed(b"^C\r\n");
        self.end(130);
        self.counts.interrupted += 1;
    }

    /// A new width. At a prompt with nothing on its line the shell
    /// mostly draws the prompt again; when it does not, the next
    /// command starts with no prompt.
    pub(super) fn change_width(&mut self) {
        let cols = 20 + self.dice.below(80);
        let full = self.state.term.grid().history_size() >= SCROLLBACK;
        self.counts.cut += usize::from(full && cols < self.state.cols);
        self.state.resize(cols, ROWS);
        if self.dice.below(4) != 0 {
            self.redraw();
        }
        self.counts.widths += 1;
    }
}
