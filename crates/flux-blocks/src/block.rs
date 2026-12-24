use std::collections::VecDeque;
use std::iter;

use crate::command::{Command, CommandLine, End, HiddenBytes, Run};
use crate::line::Line;
use crate::scrollback::Scrollback;

// A block's name for as long as its store lives: counted, and never
// used again, so a new block never answers to the name of one gone.
#[derive(Clone, Copy, Debug, PartialEq, Eq, PartialOrd, Ord, Hash)]
pub struct BlockId(u64);

// One command and the lines it printed, or lines that are no
// command's: a shell's prompt, a job's notice, all that is written in
// a pane whose shell sends no marks.
#[derive(Clone, Copy, Debug)]
pub struct Block<'a> {
    kept: &'a Kept,
    // The number of the line after its last.
    end: usize,
    scrollback: &'a Scrollback,
}

impl<'a> Block<'a> {
    #[must_use]
    pub const fn id(&self) -> BlockId {
        self.kept.id
    }

    // None where its lines are no command's.
    #[must_use]
    pub const fn command(&self) -> Option<&'a Command> {
        self.kept.command.as_ref()
    }

    // Those still kept, oldest first.
    pub fn lines(&self) -> impl ExactSizeIterator<Item = &'a Line> + use<'a> {
        let gone = self.scrollback.gone;
        let first = self.kept.first.saturating_sub(gone);
        let end = self.end.saturating_sub(gone);
        self.scrollback.lines.range(first..end)
    }

    // Whether its first lines went, past the budget or wiped.
    #[must_use]
    pub const fn lost_lines(&self) -> bool {
        self.kept.first < self.scrollback.gone
    }
}

#[derive(Debug)]
struct Kept {
    id: BlockId,
    command: Option<Command>,
    // The number of its first line. Its last is the one before the
    // next block's first, so a line's block is said once.
    first: usize,
}

impl Kept {
    fn is_running(&self) -> bool {
        self.command
            .as_ref()
            .is_some_and(|command| command.run() == Run::Running)
    }
}

// Which lines of a store are whose: each block by the number of its
// first line, oldest first. The lines themselves stay in one list, so
// whatever goes through all of them (a view, a place) knows no block.
#[derive(Debug, Default)]
pub(crate) struct Blocks {
    kept: VecDeque<Kept>,
    made: u64,
}

impl Blocks {
    // Lines from `line` on have a block to be in: the last, unless
    // its command has ended.
    pub(crate) fn take_lines_from(&mut self, line: usize) {
        let has_ended = |last: &Kept| last.command.is_some() && !last.is_running();
        if self.kept.back().is_none_or(has_ended) {
            self.begin(None, line);
        }
    }

    pub(crate) fn start(&mut self, line: CommandLine, folder: Option<HiddenBytes>, first: usize) {
        self.end(End::NotKnown);
        self.begin(Some(Command::started(line, folder)), first);
    }

    // The command that runs has ended, where one does.
    pub(crate) fn end(&mut self, end: End) {
        if let Some(last) = self.kept.back_mut().filter(|last| last.is_running())
            && let Some(command) = &mut last.command
        {
            command.end(end);
        }
    }

    pub(crate) fn is_running(&self) -> bool {
        self.kept.back().is_some_and(Kept::is_running)
    }

    // Every line before `gone` has gone, of those before `end`. A
    // block goes with its last line, but for one that runs. One that
    // never had a line goes with the line after it, so that a command
    // that printed nothing is kept as long as what is around it.
    pub(crate) fn lines_went(&mut self, gone: usize, end: usize) {
        while let Some(oldest) = self.kept.front() {
            let after = self.kept.get(1).map_or(end, |next| next.first);
            if after > gone || oldest.first >= gone || oldest.is_running() {
                return;
            }
            self.kept.pop_front();
        }
    }

    pub(crate) fn only_one_that_runs(&mut self) {
        self.kept.retain(Kept::is_running);
    }

    pub(crate) fn iter<'a>(
        &'a self,
        scrollback: &'a Scrollback,
        end: usize,
    ) -> impl Iterator<Item = Block<'a>> {
        let ends = self.kept.iter().skip(1).map(|next| next.first);
        self.kept
            .iter()
            .zip(ends.chain(iter::once(end)))
            .map(move |(kept, end)| Block {
                kept,
                end,
                scrollback,
            })
    }

    pub(crate) fn len(&self) -> usize {
        self.kept.len()
    }

    fn begin(&mut self, command: Option<Command>, first: usize) {
        self.made += 1;
        self.kept.push_back(Kept {
            id: BlockId(self.made),
            command,
            first,
        });
    }
}
