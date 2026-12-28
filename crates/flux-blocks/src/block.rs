mod before;
mod ran;
mod walk;

use std::collections::VecDeque;
use std::iter;

pub(crate) use before::prompt_before;
pub(crate) use ran::{AtPrompt, Ran, at_prompt};
pub(crate) use walk::{Walked, walked};

use crate::command::{Command, CommandLine, End, HiddenBytes, Run};
use crate::line::Line;
use crate::prompt_place::PromptPlace;
use crate::scrollback::Scrollback;
use crate::strip::{BranchTold, ChangesTold, DrawnPrompt, Headed};

// A block's name for as long as its store lives: counted, and never
// used again, so a new block never answers to the name of one gone.
#[derive(Clone, Copy, Debug, PartialEq, Eq, PartialOrd, Ord, Hash)]
pub struct BlockId(u64);

// Which command runs, and what was typed for it: two in a row may be the
// same line.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Runs {
    pub block: BlockId,
    pub line: CommandLine,
    // What it calls itself, where it has said.
    pub title: Option<HiddenBytes>,
}

// Which command ended, and how: two in a row may end the same way.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Ended {
    pub block: BlockId,
    pub how: End,
}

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
        self.kept.command()
    }

    // Those still kept, oldest first.
    pub fn lines(&self) -> impl ExactSizeIterator<Item = &'a Line> + use<'a> {
        let kept = &self.scrollback.lines;
        let at = |line: usize| line.saturating_sub(self.scrollback.gone).min(kept.len());
        kept.range(at(self.kept.first)..at(self.end))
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
    what: What,
    // The number of its first line, which may be on the screen still.
    // Its last is the one before the next block's first, so a line's
    // block is said once.
    first: usize,
}

#[derive(Debug)]
enum What {
    // A shell's prompt and the line typed at it.
    Prompt(PromptPlace),
    Command(Command),
    Neither,
}

impl Kept {
    // None where it is no prompt's.
    const fn place(&self) -> Option<&PromptPlace> {
        match &self.what {
            What::Prompt(place) => Some(place),
            What::Command(_) | What::Neither => None,
        }
    }

    const fn place_mut(&mut self) -> Option<&mut PromptPlace> {
        match &mut self.what {
            What::Prompt(place) => Some(place),
            What::Command(_) | What::Neither => None,
        }
    }

    const fn command(&self) -> Option<&Command> {
        match &self.what {
            What::Command(command) => Some(command),
            What::Prompt(_) | What::Neither => None,
        }
    }

    const fn is_prompt(&self) -> bool {
        self.place().is_some()
    }

    fn is_running(&self) -> bool {
        self.command()
            .is_some_and(|command| command.run() == Run::Running)
    }
}

// Whether a pane shows a strip for a prompt whose first line is so numbered.
const fn is_shown(first: usize, gone: usize, floor: usize) -> bool {
    first >= gone || floor > gone || first >= floor
}

// A prompt, and what was started at it.
#[derive(Clone, Copy, Debug)]
pub(crate) struct Prompted<'a> {
    id: BlockId,
    place: &'a PromptPlace,
    first: usize,
    next: Option<&'a Kept>,
}

impl Prompted<'_> {
    pub(crate) const fn id(self) -> BlockId {
        self.id
    }

    // The number of the line typed at it. None where nothing was written
    // at it: the line it stands above is then the next block's.
    pub(crate) fn typed_line(self) -> Option<usize> {
        let has_lines = self.next.is_none_or(|next| next.first > self.first);
        has_lines.then_some(self.first)
    }

    pub(crate) fn headed(self) -> Headed {
        Headed {
            prompt: self.place.of(self.id),
            command: self.next.and_then(Kept::command).cloned(),
        }
    }
}

// Which lines of a store are whose: each block by the number of its
// first line, oldest first. The lines themselves stay in one list, so
// a place in them knows no block, and a view asks only which prompts
// start at a line.
#[derive(Debug, Default)]
pub(crate) struct Blocks {
    kept: VecDeque<Kept>,
    made: u64,
    // The command that ended last, and the last that failed: the same one
    // until another ends well. The block of either may have gone.
    last_ended: Option<Ended>,
    last_failed: Option<BlockId>,
    // Of the command that runs, and gone with it.
    title: Option<HiddenBytes>,
}

impl Blocks {
    // Lines from `line` on have a block to be in: the last, unless
    // its command has ended.
    pub(crate) fn take_lines_from(&mut self, line: usize) {
        let has_ended = |last: &Kept| last.command().is_some() && !last.is_running();
        if self.kept.back().is_none_or(has_ended) {
            self.begin(What::Neither, line);
        }
    }

    // A prompt starts, at a line that need not be kept yet: `next` is
    // the number of the next that will be. One that nothing was written
    // at is the one that starts: a shell that says so twice, or draws it
    // on a screen just cleared, has one, with all that was told of it
    // where it is in the same folder yet.
    pub(crate) fn start_prompt(&mut self, folder: Option<HiddenBytes>, first: usize, next: usize) {
        self.end(End::NotKnown);
        let before = self.newest().and_then(Kept::place).cloned();
        let same = self.none_from(first);
        let place = match before {
            Some(before) if same.is_some() && before.is_in(folder.as_ref()) => before,
            Some(before) => before.next(folder),
            None => PromptPlace::first(folder),
        };
        let mut prompts = self.kept.iter_mut().rev().filter_map(Kept::place_mut);
        if let Some(newest) = prompts.next() {
            newest.guess_no_more();
        }
        if first > next {
            self.take_lines_from(next);
        }
        self.begin(What::Prompt(place), first);
        if let (Some(id), Some(last)) = (same, self.kept.back_mut()) {
            last.id = id;
        }
    }

    // The last prompt was drawn again from another line. Further up, what
    // was there is erased; further down, what is above it is no prompt's.
    pub(crate) fn prompt_is_at(&mut self, first: usize) {
        let Some(mut prompt) = self
            .kept
            .pop_back_if(|last| last.is_prompt() && last.first != first)
        else {
            return;
        };
        let _erased = self.none_from(first);
        if first > prompt.first {
            self.take_lines_from(prompt.first);
        }
        prompt.first = first;
        self.kept.push_back(prompt);
    }

    // What no command wrote from a line on is there no more. Gives the
    // last of the prompts among that.
    fn none_from(&mut self, line: usize) -> Option<BlockId> {
        let mut prompt = None;
        while let Some(block) = self
            .kept
            .pop_back_if(|last| last.command().is_none() && last.first >= line)
        {
            prompt = prompt.or_else(|| block.is_prompt().then_some(block.id));
        }
        prompt
    }

    // Those that head the line so numbered: their first, or what is left
    // of them where that has gone, `gone` being the oldest line's number.
    // More than one where nothing was written at the first, nor by its
    // command. What is left of one that began under the floor may be
    // over it, as a command that clears the screen writes on: that has
    // no strip, as the pane shows nothing from before the clear.
    pub(crate) fn prompts_at(
        &self,
        line: usize,
        gone: usize,
        floor: usize,
    ) -> impl Iterator<Item = Prompted<'_>> {
        let from = self
            .kept
            .partition_point(|block| block.first.max(gone) < line);
        self.kept
            .range(from..)
            .enumerate()
            .take_while(move |(_, block)| block.first.max(gone) == line)
            .filter(move |(_, block)| is_shown(block.first, gone, floor))
            .filter_map(move |(index, block)| {
                Some(Prompted {
                    id: block.id,
                    place: block.place()?,
                    first: block.first,
                    next: self.kept.get(from + index + 1),
                })
            })
    }

    pub(crate) fn is_a_prompts(&self, line: usize) -> bool {
        let after = self.kept.partition_point(|block| block.first <= line);
        let block = after.checked_sub(1).and_then(|last| self.kept.get(last));
        block.is_some_and(Kept::is_prompt)
    }

    pub(crate) fn start(&mut self, line: CommandLine, folder: Option<HiddenBytes>, first: usize) {
        self.end(End::NotKnown);
        // A job that moved the cursor up at a prompt has the command
        // begin above where its prompt did. Blocks are in the order of
        // their lines, so the prompt is there too.
        let further_down = |block: &&mut Kept| block.first > first;
        for block in self.kept.iter_mut().rev().take_while(further_down) {
            block.first = first;
        }
        self.begin(What::Command(Command::started(line, folder)), first);
    }

    // The command that runs has ended, where one does.
    pub(crate) fn end(&mut self, end: End) {
        if let Some(last) = self.kept.back_mut().filter(|last| last.is_running())
            && let What::Command(command) = &mut last.what
        {
            command.end(end);
            self.title = None;
            self.last_ended = Some(Ended {
                block: last.id,
                how: end,
            });
            if end.has_failed() {
                self.last_failed = Some(last.id);
            }
        }
    }

    pub(crate) const fn last_ended(&self) -> Option<Ended> {
        self.last_ended
    }

    pub(crate) const fn last_failed(&self) -> Option<BlockId> {
        self.last_failed
    }

    fn newest(&self) -> Option<&Kept> {
        self.kept.iter().rev().find(|block| block.is_prompt())
    }

    pub(crate) fn newest_prompt(&self) -> Option<DrawnPrompt> {
        let prompt = self.newest()?;
        prompt.place().map(|place| place.of(prompt.id))
    }

    // True where the prompt is there, in that folder, and showed another.
    pub(crate) fn branch_is(&mut self, told: BranchTold) -> bool {
        let BranchTold {
            prompt,
            folder,
            branch,
        } = told;
        let mut blocks = self.kept.iter_mut().rev();
        let block = blocks.find(|block| block.id == prompt);
        block
            .and_then(Kept::place_mut)
            .filter(|place| place.is_in(Some(&folder)))
            .is_some_and(|place| place.is_told(branch))
    }

    // True where the prompt is there, in that folder, waits still, and
    // showed another. A prompt whose command has begun keeps what git had
    // said by then: what it says after is of what the command changed.
    pub(crate) fn changes_are(&mut self, told: ChangesTold) -> bool {
        let ChangesTold {
            prompt,
            folder,
            changes,
        } = told;
        let Some(at) = self.kept.iter().rposition(|block| block.id == prompt) else {
            return false;
        };
        if self
            .kept
            .get(at + 1)
            .is_some_and(|next| next.command().is_some())
        {
            return false;
        }
        let place = self.kept.get_mut(at).and_then(Kept::place_mut);
        place
            .filter(|place| place.is_in(Some(&folder)))
            .is_some_and(|place| place.changes_are(changes))
    }

    pub(crate) fn running(&self) -> Option<Runs> {
        let last = self.kept.back().filter(|last| last.is_running())?;
        last.command().map(|command| Runs {
            block: last.id,
            line: command.line().clone(),
            title: self.title.clone(),
        })
    }

    pub(crate) fn title_is(&mut self, title: Option<HiddenBytes>) {
        if self.kept.back().is_some_and(Kept::is_running) {
            self.title = title;
        }
    }

    // Every line before `gone` has gone, of those before `end`. A
    // block goes with its last line, but for one that runs. One that
    // never had a line goes with the line after it, so that a command
    // that printed nothing is kept as long as what is around it. A
    // prompt goes with the command started at it, which it heads.
    pub(crate) fn lines_went(&mut self, gone: usize, end: usize) {
        while let Some(oldest) = self.kept.front() {
            let its_command = self
                .kept
                .get(1)
                .filter(|next| oldest.is_prompt() && next.command().is_some());
            let (last, count) = its_command.map_or((oldest, 1), |command| (command, 2));
            let after = self.kept.get(count).map_or(end, |next| next.first);
            if after > gone || last.first >= gone || last.is_running() {
                return;
            }
            self.kept.drain(..count);
        }
    }

    // Every line has gone. What is still being written has its block
    // yet: a command that runs, with its prompt, and what begins on the
    // screen.
    pub(crate) fn all_lines_went(&mut self, gone: usize) {
        let running = self.kept.pop_back_if(|last| last.is_running());
        let its_prompt = running
            .is_some()
            .then(|| self.kept.pop_back_if(|last| last.is_prompt()))
            .flatten();
        self.kept
            .retain(|block| block.command().is_none() && block.first >= gone);
        self.kept.extend(its_prompt);
        self.kept.extend(running);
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

    fn begin(&mut self, what: What, first: usize) {
        self.made += 1;
        self.kept.push_back(Kept {
            id: BlockId(self.made),
            what,
            first,
        });
    }
}
