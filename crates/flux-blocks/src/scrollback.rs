use std::collections::VecDeque;
use std::fmt;

use flux_cells::{Lifted, Row};

use crate::block::{
    AtPrompt, Block, BlockId, Blocks, Ended, Prompted, Runs, Walked, prompt_before,
};
use crate::column::Column;
use crate::command::{CommandLine, End, HiddenBytes};
use crate::join::joined;
use crate::line::{Joined, Line};
use crate::place::Place;
use crate::strip::{BranchTold, ChangesTold, DrawnPrompt};

// The lines a terminal keeps of what has left its screen's top,
// oldest first. Rows come in as a screen gives them up (`keep`) and
// are kept as lines, at no width: what is drawn of them is wrapped
// at the width of the moment (`column`).
//
// It holds `budget` lines and no more: past that the oldest go. A
// line has a number, counted from the first line ever kept, which
// is its own for as long as it is kept: a place named by it stays
// true while the oldest go (`Place`).
//
// The lines are in blocks, one for each prompt, one for each command
// and one for what else lies between two (`Block`). A block is told
// where its first line is and no line knows of it, so a view goes
// through the lines as one list.
//
// Lines before its floor are kept, and a view at rest does not
// show them: a program that erased its screen is not shown what
// was above the erase, until something scrolls there.
pub struct Scrollback {
    pub(crate) lines: VecDeque<Line>,
    blocks: Blocks,
    budget: usize,
    // How many lines have gone since it was made, past the budget
    // or wiped: the number of the oldest line kept.
    pub(crate) gone: usize,
    // The number of the first line over the floor. It is a line's
    // number, so the floor stays under its line as the oldest go.
    floor: usize,
    // That the oldest lines go has been said, since the last time
    // there was room.
    said_full: bool,
}

impl Scrollback {
    #[must_use]
    pub fn new(budget: usize) -> Self {
        Self {
            lines: VecDeque::new(),
            blocks: Blocks::default(),
            budget,
            gone: 0,
            floor: 0,
            said_full: false,
        }
    }

    // Rows a screen gave up, oldest first, each newer than every
    // row kept before. They are joined into lines (`join`): the
    // first goes on with the last line kept where that one is open.
    // Past the budget the oldest lines go, which is said once for
    // as long as it goes on and not once a line.
    pub fn keep(&mut self, rows: &[Row]) {
        self.take_in(rows);
    }

    // `keep`, of what a screen's `lift` gives: that takes rows out of
    // the screen, and this takes them in.
    pub fn keep_lifted(&mut self, rows: &[Lifted]) {
        self.take_in(rows);
    }

    fn take_in<R: Joined>(&mut self, rows: &[R]) {
        if rows.is_empty() {
            return;
        }
        let open = self
            .lines
            .back()
            .is_some_and(Line::is_open)
            .then(|| self.lines.pop_back())
            .flatten();
        if open.is_none() {
            self.blocks.take_lines_from(self.next_number());
        }
        self.lines.extend(joined(open, rows));
        self.hold_to_the_budget();
    }

    // A shell's prompt starts, in a folder where it has said one, on a
    // row that need not have left the screen: `lines_above` is how many
    // lines end above it, of the rows after the last one kept.
    pub fn start_prompt(&mut self, lines_above: usize, folder: Option<HiddenBytes>) {
        let first = self.number_of_a_start(lines_above);
        self.blocks.start_prompt(folder, first, self.next_number());
    }

    // The prompt started last starts there now: its shell has drawn it
    // again, and need not have done so from where it was.
    pub fn prompt_is_at(&mut self, lines_above: usize) {
        let first = self.number_of_a_start(lines_above);
        self.blocks.prompt_is_at(first);
    }

    // A prompt starts a line, also where the last line kept was open.
    fn number_of_a_start(&mut self, lines_above: usize) -> usize {
        match self.lines.back_mut() {
            Some(last) if last.is_open() && lines_above == 0 => last.end(),
            Some(last) if last.is_open() => return self.next_number() + lines_above - 1,
            _ => {}
        }
        self.next_number() + lines_above
    }

    // A command starts. The rows its mark took off the screen came
    // before it, and are kept in what was open. A command that still
    // runs has ended, and how is not known: its end was missed.
    pub fn start(&mut self, rows: &[Row], line: CommandLine, folder: Option<HiddenBytes>) {
        self.keep_to_the_mark(rows);
        self.blocks.start(line, folder, self.next_number());
    }

    // A command ends with the rows its mark took off the screen. With
    // none running the rows are kept all the same, and nothing ends.
    pub fn end(&mut self, rows: &[Row], end: End) {
        self.keep_to_the_mark(rows);
        self.blocks.end(end);
    }

    // The command that runs, if one does: there is no other.
    #[must_use]
    pub fn running(&self) -> Option<Runs> {
        self.blocks.running()
    }

    // What the command that runs calls itself, or nothing any more. With none
    // running it is no command's, and is not kept.
    pub fn title_is(&mut self, title: Option<HiddenBytes>) {
        self.blocks.title_is(title);
    }

    // The last command that ended, also once its block has gone.
    #[must_use]
    pub const fn last_ended(&self) -> Option<Ended> {
        self.blocks.last_ended()
    }

    // The last that ended with a code other than 0, as lastingly. It is
    // `last_ended`'s block where that one failed, and else an earlier one's.
    #[must_use]
    pub const fn last_failed(&self) -> Option<BlockId> {
        self.blocks.last_failed()
    }

    // The prompt started last, of those not gone or erased since.
    #[must_use]
    pub fn newest_prompt(&self) -> Option<DrawnPrompt> {
        self.blocks.newest_prompt()
    }

    // The branch a prompt was drawn on, told once it is known. A prompt
    // that has gone takes none, nor does one that has been drawn again in
    // another folder than was asked of. True where that changes what its
    // strip says.
    pub fn branch_is(&mut self, told: BranchTold) -> bool {
        self.blocks.branch_is(told)
    }

    // What git said is changed where a prompt was drawn, told once it is
    // known, and again as often as git is asked while the prompt waits. A
    // prompt whose command has begun takes none: its header says what was
    // changed as that began. Nor does one that has gone, or one drawn again
    // in another folder. True where that changes what its strip says.
    pub fn changes_are(&mut self, told: ChangesTold) -> bool {
        self.blocks.changes_are(told)
    }

    pub(crate) fn prompts_at(&self, line: usize) -> impl Iterator<Item = Prompted<'_>> {
        self.blocks.prompts_at(line, self.gone, self.floor)
    }

    pub(crate) fn at_prompt(&self, prompt: BlockId) -> Option<AtPrompt<'_>> {
        crate::block::at_prompt(&self.blocks, prompt)
    }

    pub(crate) fn walked(&self) -> impl DoubleEndedIterator<Item = Walked> + '_ {
        crate::block::walked(&self.blocks, self.gone, self.floor)
    }

    pub(crate) fn prompt_before(&self, line: usize) -> Option<Prompted<'_>> {
        prompt_before(&self.blocks, line, self.gone, self.floor)
    }

    pub(crate) fn is_typed(&self, line: usize) -> bool {
        self.blocks.is_a_prompts(line)
    }

    // A mark is a line's end, and a screen that has no row left to
    // give at one cannot say so.
    fn keep_to_the_mark(&mut self, rows: &[Row]) {
        self.keep(rows);
        if let Some(last) = self.lines.back_mut() {
            last.end();
        }
    }

    pub fn set_budget(&mut self, lines: usize) {
        self.budget = lines;
        self.hold_to_the_budget();
    }

    // How many lines it keeps.
    #[must_use]
    pub const fn budget(&self) -> usize {
        self.budget
    }

    // Whether lines may be left unmade above a screen, and counted
    // here as if kept (`count_waiting`). Not after a line kept open:
    // the first of them would be its end, and no line of its own. Nor
    // where no line is kept, and every block goes with its last line.
    #[must_use]
    pub fn lets_lines_wait(&self) -> bool {
        self.budget > 0 && !self.lines.back().is_some_and(Line::is_open)
    }

    // `waiting` lines wait above a screen, each newer than every line
    // kept: the rows of each are there, and no line is made of them
    // yet (`lets_lines_wait`). They are counted as if kept, so that
    // the lines that are go at the same count whenever those are
    // made. Past the budget the oldest lines kept go, and then, with
    // none left, the oldest that wait: `let_go` is asked to let so
    // many of those go, unmade, and says how many went. True where
    // the budget is held. Where it is not, whoever waits must hand
    // the rest over (`keep`).
    pub fn count_waiting<LetGo>(&mut self, waiting: usize, let_go: LetGo) -> bool
    where
        LetGo: FnOnce(usize) -> usize,
    {
        if waiting == 0 {
            return true;
        }
        self.blocks.take_lines_from(self.next_number());
        let over = (self.lines.len() + waiting).saturating_sub(self.budget);
        if over == 0 {
            return true;
        }
        let kept = over.min(self.lines.len());
        drop(self.lines.drain(..kept));
        self.gone += kept;
        let unmade = over - kept;
        let went = if unmade > 0 {
            let_go(unmade).min(unmade)
        } else {
            0
        };
        self.gone += went;
        let end = self.next_number() + waiting - went;
        self.blocks.lines_went(self.gone, end);
        self.say_full();
        went == unmade
    }

    fn hold_to_the_budget(&mut self) {
        let over = self.lines.len().saturating_sub(self.budget);
        if over == 0 {
            return;
        }
        self.oldest_go(over);
        self.say_full();
    }

    fn say_full(&mut self) {
        if !self.said_full {
            self.said_full = true;
            log::debug!(
                "the scrollback holds its {} lines: from here on the oldest go as new ones come",
                self.budget
            );
        }
    }

    fn oldest_go(&mut self, count: usize) {
        drop(self.lines.drain(..count));
        self.gone += count;
        self.blocks.lines_went(self.gone, self.next_number());
    }

    // The blocks the lines are in, oldest first.
    pub fn blocks(&self) -> impl Iterator<Item = Block<'_>> {
        self.blocks.iter(self, self.next_number())
    }

    // Every line kept, under the floor or not, oldest first.
    pub fn lines(&self) -> impl ExactSizeIterator<Item = &Line> {
        self.lines.iter()
    }

    // The floor is put after the last line kept: every line there
    // is now is kept and is under it. Lines kept after this are
    // over it.
    pub fn floor_here(&mut self) {
        self.floor = self.next_number();
    }

    // Every line goes, and the floor with them. The lines kept
    // after this are numbered on from those that went, so a place
    // in what was wiped is a place in a line that is gone. Every
    // block goes but one whose command runs, and those that begin on the
    // screen.
    pub fn wipe(&mut self) {
        self.gone = self.next_number();
        self.blocks.all_lines_went(self.gone);
        self.lines.clear();
        self.lines.shrink_to_fit();
        self.floor = self.gone;
        self.said_full = false;
    }

    // Every line above the one a place is in goes: a wipe that
    // leaves what a view with its top there shows.
    pub fn wipe_above(&mut self, place: Place) {
        if place >= self.foot_of_kept() {
            self.wipe();
            return;
        }
        self.oldest_go(place.line.saturating_sub(self.gone));
        self.said_full = false;
    }

    // The lines kept, and under them the rows that have not left
    // the screen yet, as one column `width` cells wide: what a view
    // is asked of, at rest and scrolled. `under` is those
    // rows, oldest first, the first of them the row after the last
    // row kept.
    #[must_use]
    pub fn column<'a>(&'a self, under: &'a [Row], width: u16) -> Column<'a> {
        Column::new(self, under, width)
    }

    // Where the first row under the lines kept starts: on from the
    // last line where that one is open, and a line of its own where
    // it is not.
    pub(crate) fn foot_of_kept(&self) -> Place {
        let kept = self.next_number();
        match self.lines.back() {
            Some(last) if last.is_open() => Place::new(kept.saturating_sub(1), last.cells()),
            _ => Place::new(kept, 0),
        }
    }

    // The number the next line kept will have.
    fn next_number(&self) -> usize {
        self.gone + self.lines.len()
    }

    // How many of the lines kept: a view at rest starts no further up
    // than the row after them. The rows under the lines kept are never
    // under the floor, a line's rest that goes on from a line under it
    // among them.
    pub(crate) fn under_the_floor(&self) -> usize {
        self.floor.saturating_sub(self.gone).min(self.lines.len())
    }
}

// How many lines, and none of them: a line is what a program
// printed, and no line of the log may hold that.
impl fmt::Debug for Scrollback {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.debug_struct("Scrollback")
            .field("lines", &self.lines.len())
            .field("blocks", &self.blocks.len())
            .field("budget", &self.budget)
            .field("gone", &self.gone)
            .field("floor", &self.floor)
            .finish_non_exhaustive()
    }
}
