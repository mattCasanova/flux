//! The steps a generated run takes besides a change of size: blocks
//! of every kind of output, full-screen programs, and programs that
//! move the cursor before the size changes under them.

use super::*;

impl Run {
    pub(super) fn finished(&mut self) {
        let tag = self.start(None);
        self.lines_of_output(3);
        self.token(tag);
        self.end(tag);
        self.count("finished");
    }

    /// The cursor back under the running command's output, after a
    /// program moved it up, and the command's end.
    fn back_down_and_end(&mut self, tag: usize) {
        self.feed(format!("\x1b[{}B\r\n", self.state.rows).as_bytes());
        self.end(tag);
    }

    /// A full-screen program: started after a newline or on its
    /// command's line, its start mark apart from the switch or in its
    /// read, the size changed under it once or twice, its end
    /// and the next prompt apart from the switch back or in its read,
    /// now and then a DECRC after it.
    pub(super) fn full_screen(&mut self) {
        self.prompt();
        self.tag += 1;
        let tag = self.tag;
        let line = format!("c{tag}");
        self.state.submitted(&line);
        // Started from the line editor, the cursor is left just after
        // the command, on its line; its output starts on the next.
        let on_its_line = self.dice.below(4) == 0;
        if on_its_line {
            self.feed(line.as_bytes());
            self.count("program started on its command's line");
        } else {
            self.feed(format!("{line}\r\n").as_bytes());
        }
        self.ran.push(line);
        self.running = Some(tag);
        let before = self.read();
        if self.dice.below(2) == 0 {
            self.feed(&[C, ENTER].concat());
            self.count("program started in one read");
        } else {
            self.feed(C);
            self.feed(ENTER);
        }
        self.feed(b"drawn by the program");
        let mut change = Change::Rows;
        for _ in 0..=self.dice.below(2) {
            let (to, rows) = (self.dice.pick(&WIDTHS), self.dice.pick(&HEIGHTS));
            if to != self.state.cols {
                change = Change::Program;
            }
            let (resized, log) = logged(|| self.state.resize(to, rows));
            assert!(resized);
            self.tally.errors(&log);
        }
        let newline = if on_its_line { "\r\n" } else { "" };
        let token = format!("{newline}t{tag}!\r\n");
        // Output read with the leave can push a block placed by it out
        // of the history, which the checks cannot tell from a block
        // lost unnamed: the newline after a command's line is read
        // apart.
        if !on_its_line && self.dice.below(2) == 0 {
            let leave = [
                LEAVE,
                token.as_bytes(),
                &d(i32::try_from(tag).unwrap()),
                &self.prompt_bytes(),
            ]
            .concat();
            let log = self.feed(&leave);
            (self.running, self.at_prompt) = (None, true);
            self.check(&before, change, &log);
            self.count("program left in one read");
            return;
        }
        let log = self.feed(LEAVE);
        self.check(&before, change, &log);
        if self.dice.below(2) == 0 {
            self.feed(b"\x1b8");
            self.feed(token.as_bytes());
            self.change(None);
            self.count("DECRC after a program");
        } else {
            self.feed(token.as_bytes());
        }
        self.end(tag);
    }

    /// A running command's last line fills one row or two to the edge,
    /// the cursor waiting to wrap, and the width changes.
    pub(super) fn waiting_to_wrap(&mut self) {
        let tag = self.start(None);
        let token = format!("t{tag}!");
        let fill = (self.state.cols * self.dice.pick(&[1, 2])).saturating_sub(token.len());
        self.feed(format!("{token}{}", "y".repeat(fill)).as_bytes());
        self.change(None);
        self.count("waiting to wrap");
        self.feed(b"\r\n");
        self.end(tag);
    }

    /// Output with no final newline, then zsh's mark: `%`, blanks to
    /// the edge, a carriage return. The next prompt may start inside
    /// the line they make.
    pub(super) fn no_newline(&mut self) {
        let tag = self.start(None);
        let body = self.body();
        self.feed(&[format!("t{tag}!").as_bytes(), &body].concat());
        let mark = format!("%{}\r", " ".repeat(self.state.cols - 1));
        self.feed(mark.as_bytes());
        self.end(tag);
        self.count("no final newline");
    }

    /// A running command moves the cursor up, by CUP or by rows, past
    /// its own start or not, or past the text on a row, and at times
    /// erases; the width changes with the cursor there.
    pub(super) fn moved_up(&mut self) {
        let tag = self.start(None);
        self.lines_of_output(2);
        self.token(tag);
        let (rows, cols) = (self.state.rows, self.state.cols);
        let row = self.dice.below(rows) + 1;
        match self.dice.below(3) {
            0 => {
                let col = self.dice.below(cols) + 1;
                self.feed(format!("\x1b[{row};{col}H").as_bytes());
                self.count("CUP");
            }
            1 => {
                self.feed(format!("\x1b[{row}A").as_bytes());
                self.count("cursor up");
            }
            _ => {
                let line = num::i64_from_usize(row - 1);
                let text = self.state.logical_line_text(line).chars().count();
                if text + 2 < cols && !self.state.row_wraps(line) {
                    self.count("cursor past the text");
                }
                self.feed(format!("\x1b[{row};{}H", (text + 3).min(cols)).as_bytes());
            }
        }
        if self.dice.below(3) == 0 {
            let erase = self
                .dice
                .pick(&["\x1b[K", "\x1b[1K", "\x1b[2K", "\x1b[J", "\x1b[1J"]);
            self.feed(erase.as_bytes());
            self.count("erase");
        }
        self.change(None);
        self.back_down_and_end(tag);
    }

    /// Two wrapped lines of a running command's output, the cursor
    /// moved to the left columns of the first's second row, text
    /// after it, and a wider screen (Grok's G700, with history when
    /// there is one).
    pub(super) fn over_a_wrapped_line(&mut self) {
        let tag = self.start(None);
        self.token(tag);
        let cols = self.state.cols;
        let lines = format!(
            "{}\r\n{}",
            "w".repeat(cols + cols / 2),
            "v".repeat(cols + 3)
        );
        self.feed(lines.as_bytes());
        let row = self.state.term.grid().cursor.point.line.0 - 2;
        if row >= 0 {
            let col = self.dice.below(3) + 1;
            self.feed(format!("\x1b[{};{col}H", row + 1).as_bytes());
            if self.state.term.grid().history_size() > 0 && cols < WIDTHS[WIDTHS.len() - 1] {
                self.count("over a wrapped line, wider, with history");
            }
        }
        self.change(Some(true));
        self.back_down_and_end(tag);
    }

    /// Two blocks that ran the same line, then a command that moves
    /// the cursor up above both, and a change of width.
    pub(super) fn same_header_below(&mut self) {
        for _ in 0..2 {
            let tag = self.start(Some("again"));
            self.lines_of_output(1);
            self.token(tag);
            self.end(tag);
        }
        let history = self.state.term.grid().history_size();
        let first = self
            .state
            .tracker
            .entries()
            .find(|entry| entry.span.exit_code == i32::try_from(self.tag - 1).ok());
        let first = first.map(|entry| self.state.tracker.line(history, entry.span.prompt_start));
        let tag = self.start(None);
        self.token(tag);
        if let Some(row) = first.filter(|row| *row >= 1) {
            self.feed(format!("\x1b[{row};1H").as_bytes());
            self.count("two of one header under the cursor");
        }
        self.change(None);
        self.back_down_and_end(tag);
    }

    /// A running command prints what a prompt or a program might: the
    /// prompt's first line, tabs, an 8-bit CSI; the width changes.
    pub(super) fn odd_output(&mut self) {
        let tag = self.start(None);
        match self.dice.below(3) {
            0 if self.two_lines => {
                self.feed(b"/p (main)\r\n");
                self.count("the prompt's first line printed");
            }
            1 => {
                self.feed(b"a\tb\tc\r\n");
                self.count("tab");
            }
            _ => {
                self.feed(b"\x9b?1049h 8-bit\r\n");
                self.count("8-bit CSI");
            }
        }
        self.token(tag);
        self.change(None);
        self.end(tag);
    }
}
