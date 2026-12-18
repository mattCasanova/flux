//! The model shell's side of the generated runs: it reads its input
//! when it is ready, keeps its own line, runs it at Enter, and marks
//! its prompts and commands as Flux's scripts do.

use std::path::PathBuf;

use super::{Flavor, Input, Run, Running};
use crate::spans::Ran;
use crate::state::tests::{A, B, C, d};

impl Run {
    /// The folder said (OSC 7), then the prompt.
    pub(super) fn folder_and_prompt(&mut self) {
        self.feed(format!("\x1b]7;file://h{}\x1b\\", self.cwd).as_bytes());
        self.prompt();
    }

    /// The prompt: the folder on a line of its own, or not; then `$ `.
    fn prompt(&mut self) {
        self.feed(A);
        if self.shell.two_lines {
            self.feed(format!("{} (main)\r\n", self.cwd).as_bytes());
        }
        self.feed(b"$ ");
        self.feed(B);
        if self.shell.bracketed {
            self.feed(b"\x1b[?2004h");
        }
    }

    /// The prompt drawn again over itself, as zle does, when the
    /// shell waits at it with nothing on its line.
    pub(super) fn redraw(&mut self) {
        if self.running.is_some() || !self.line.is_empty() || self.state.is_executing() {
            return;
        }
        let clear: &[u8] = if self.shell.two_lines {
            b"\x1b[1A\r\x1b[J"
        } else {
            b"\r\x1b[K"
        };
        self.feed(clear);
        self.prompt();
        self.counts.redraws += 1;
    }

    /// The shell, or the command it runs, reads what was sent: a
    /// command that reads its input takes it all; one that does not
    /// leaves it for the shell; the shell reads until a command runs
    /// on.
    pub(super) fn shell_reads(&mut self) {
        while self.running.is_none() {
            let Some(input) = self.input.pop_front() else {
                return;
            };
            self.read(input);
        }
        if self.running.as_ref().is_some_and(|running| running.eats) {
            self.input.clear();
        }
    }

    fn read(&mut self, input: Input) {
        match input {
            Input::Text(text) => {
                self.line_mixed |= !self.line.is_empty();
                self.feed(text.as_bytes());
                self.line.push_str(&text);
            }
            Input::Paste(text) => {
                self.line_mixed |= !self.line.is_empty();
                self.feed(text.replace('\n', "\r\n").as_bytes());
                self.line.push_str(&text);
            }
            Input::Recall => {
                if let Some(last) = self.history.last().cloned() {
                    self.feed(format!("\r\x1b[K$ {last}").as_bytes());
                    self.line = last;
                    self.line_mixed = true;
                }
            }
            Input::ClearScreen => {
                self.feed(b"\x1b[H\x1b[2J");
                self.prompt();
                let line = self.line.clone();
                self.feed(line.as_bytes());
                self.counts.clears += 1;
            }
            Input::Interrupt => self.shell_interrupted(),
            Input::Enter => self.enter(),
        }
    }

    /// Ctrl+C at the prompt: the shell drops its line and marks it as
    /// each was seen to (the table in `spans/ran.rs`).
    fn shell_interrupted(&mut self) {
        self.feed(b"^C\r\n");
        self.line.clear();
        self.line_mixed = false;
        match self.shell.flavor {
            Flavor::Bash => {
                self.start(None);
                self.end(1);
            }
            Flavor::Zsh => self.end(130),
            Flavor::Fish => self.prompt(),
        }
    }

    /// A `!` line, as each shell was seen to take it. `!!` with a
    /// line in the history: zsh with `HIST_VERIFY` ends the prompt
    /// with no start and puts the line back on its own line, bash
    /// with `histverify` puts it back with a new prompt alone.
    /// Otherwise the line is dropped: zsh ends the prompt with no
    /// start, bash and fish give a new prompt alone.
    fn history_expansion(&mut self) {
        let zsh = self.shell.flavor == Flavor::Zsh;
        let back = self.history.last().cloned();
        let Some(back) = back.filter(|_| self.shell.flavor != Flavor::Fish) else {
            self.feed(b"event not found\r\n");
            if zsh {
                self.feed(&d(1));
                self.folder_and_prompt();
            } else {
                self.prompt();
            }
            return;
        };
        if zsh {
            self.feed(&d(0));
            self.folder_and_prompt();
        } else {
            self.prompt();
        }
        self.feed(back.as_bytes());
        self.line = back;
        self.line_mixed = true;
        self.counts.put_back += 1;
    }

    /// Enter: the shell runs its line. A blank or a comment starts
    /// a command in bash, closes the prompt in zsh, and gives a new
    /// prompt in fish; a `!` line is the shell's
    /// ([`Run::history_expansion`]).
    fn enter(&mut self) {
        let line = std::mem::take(&mut self.line);
        let mixed = std::mem::take(&mut self.line_mixed);
        if self.shell.bracketed {
            self.feed(b"\x1b[?2004l");
        }
        self.feed(b"\r\n");
        let trimmed = line.trim_start();
        if trimmed.is_empty() || trimmed.starts_with('#') {
            match self.shell.flavor {
                Flavor::Bash => {
                    self.start(None);
                    self.end(0);
                }
                Flavor::Zsh => self.end(0),
                Flavor::Fish => self.prompt(),
            }
            return;
        }
        if line.starts_with('!') {
            self.history_expansion();
            return;
        }
        self.counts.mixed += usize::from(mixed);
        let folder = PathBuf::from(&self.cwd);
        self.history.push(line.clone());
        // The first word after `cd`: a blank typed into the line
        // ends the folder's name.
        let moves_to = line
            .lines()
            .filter_map(|part| part.strip_prefix("cd "))
            .next_back()
            .and_then(|to| to.split_whitespace().next())
            .map(str::to_string);
        self.start(Some((line, folder)));
        let long = self.dice.below(3) == 0;
        let full_screen = long && self.dice.below(4) == 0;
        if full_screen {
            self.feed(b"\x1b[?1049h");
            self.counts.full_screen += 1;
        }
        let eats = full_screen || self.dice.below(2) == 0;
        self.running = Some(Running {
            eats,
            full_screen,
            moves_to,
        });
        if long {
            self.counts.long_runs += 1;
        } else {
            self.end(0);
        }
    }

    /// The shell's `C`: the block it opens keeps the line run, in the
    /// folder it ran in, or none. Its first output row says its
    /// number.
    fn start(&mut self, ran: Option<(String, PathBuf)>) {
        self.feed(C);
        self.counts.starts += 1;
        let number = self.runs.len();
        let opened = self.state.tracker.entries().last().unwrap();
        self.counts.headerless += usize::from(opened.span.prompt_end.is_none());
        let want = ran.clone().map(|(line, folder)| Ran::Kept {
            line,
            folder: Some(folder),
            git: None,
        });
        match &opened.ran {
            Ran::NotKept => self.counts.not_kept += 1,
            kept if Some(kept) == want.as_ref() => self.counts.kept += 1,
            other => panic!("the block that ran {ran:?} keeps {other:?}"),
        }
        self.runs.push(ran);
        self.feed(format!("out {number} said\r\n").as_bytes());
    }

    /// The command ends with `code`: `D`, the folder (moved, for a
    /// `cd`), a new prompt.
    pub(super) fn end(&mut self, code: i32) {
        if let Some(running) = self.running.take() {
            if running.full_screen {
                self.feed(b"\x1b[?1049l");
            }
            if let Some(to) = running.moves_to {
                self.cwd = to;
            }
        }
        self.feed(&d(code));
        if self.input.is_empty() && self.dice.below(3) == 0 {
            self.prompt_due = true;
        } else {
            self.folder_and_prompt();
        }
    }

    /// The folder and the prompt after an end, read apart from it: a
    /// line may be submitted before them (only with nothing waiting
    /// to be read, which would be the race the module head names).
    /// The shell then reads at once.
    pub(super) fn prompt_comes(&mut self) {
        self.prompt_due = false;
        if self.dice.below(2) == 0 {
            let moved = self.state.cwd().map(PathBuf::from) != Some(PathBuf::from(&self.cwd));
            self.counts.moved_before_folder += usize::from(moved);
            self.counts.before_folder += 1;
            self.submit_a_command();
        }
        self.folder_and_prompt();
        self.shell_reads();
    }

    /// A long command ends; the shell, at its prompt again, reads at
    /// once what waits for it.
    pub(super) fn command_ends(&mut self) {
        if self.running.is_some() {
            self.end(0);
            self.shell_reads();
        }
    }

    /// A running command prints, enough at times to push its first
    /// rows, and older blocks, out of the scrollback.
    pub(super) fn flood(&mut self) {
        if self.running.is_none() {
            return;
        }
        for i in 0..self.dice.below(60) {
            self.feed(format!("row {i}\r\n").as_bytes());
        }
        self.counts.floods += 1;
    }
}
