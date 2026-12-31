use std::mem;
use std::path::Path;
use std::time::Instant;

use flux_complete::Look;
use flux_history::History;
use flux_keys::{KeyboardReport, MouseDid};
use flux_math::{RowsUp, TerminalSize};
use flux_paneframe::{BlockId, NoClear, PaneFrame, Picking, ProgramNotice, Selecting, Spot};
use flux_views::{BoxMenu, BoxShown, FootSays, RowSays};

use crate::branches::{BranchAsked, BranchRead};
use crate::changes::ChangesRead;
use crate::completion::CompletionFound;
use crate::fills::Fills;
use crate::history::ForHistory;
use crate::pane_box::PaneBox;
use crate::pane_shell::PaneShell;
use crate::pane_shell::picks::{self, NoRerun};
use crate::picking::{Offered, Pick};
use crate::program_copies::ProgramCopies;
use crate::reason::Reason;
use crate::run_time::RunTime;
use crate::scrolling::Scrolling;
use crate::shell::{MakeShell, NoShell, ShellStart};
use crate::typing::{NewInPane, ReadBy, Typed, Typing};

// What fills one pane: what it holds (a shell, or why it has none),
// the size that was last told, its cells and a cell's pixels,
// whether it was last told it is on screen, and the last frame it
// gave. It is made with a frame and never without one, so a pane
// that has content has something to show. What every pane has is a
// field here; what only a pane with a shell has is the shell's own
// (`PaneShell`).
#[derive(Debug)]
pub(crate) struct PaneContent {
    fills: Fills,
    told: TerminalSize,
    shown: bool,
    frame: PaneFrame,
}

// What came of handing a pane's content a size. Whether it was told
// and whether what the pane shows changed are two things: the same
// cells of other pixels are told, for the shell's PTY, and show
// what they did.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(crate) enum Telling {
    // It is the size the content has, and nothing was told.
    Same,
    Told { new_frame: bool },
}

impl PaneContent {
    // A pane not on screen has a shell all the same, started at the
    // size the pane would hold there, and told at once that it is
    // not shown.
    pub(crate) fn start(
        maker: &mut dyn MakeShell,
        start: ShellStart<'_>,
        on_screen: bool,
    ) -> Result<Self, NoShell> {
        let (shell, first) = PaneShell::start(start.pane, maker.make(start)?, start.size);
        let mut content = Self {
            fills: Fills::Shell(Box::new(shell)),
            told: start.size,
            shown: true,
            // A shell that gave no first frame has said so itself:
            // its pane is drawn empty until it gives one.
            frame: first.unwrap_or_else(|| PaneFrame::new(start.size.grid, Vec::new())),
        };
        let _nothing_new = content.show(on_screen);
        Ok(content)
    }

    pub(crate) fn saying(size: TerminalSize, why: &NoShell) -> Self {
        let reason = Reason::of(why);
        Self {
            frame: reason.frame(size.grid),
            fills: Fills::Reason(reason),
            told: size,
            shown: true,
        }
    }

    // What fills the pane is told `size` only when that is not the
    // size it has, in its cells, a cell's pixels or its heights, and its
    // frame is then taken again: given none, the pane keeps the
    // frame it had.
    pub(crate) fn tell(&mut self, size: TerminalSize) -> Telling {
        if self.told == size {
            return Telling::Same;
        }
        let was = mem::replace(&mut self.told, size);
        let frame = self.fills.tell(size, was);
        Telling::Told {
            new_frame: self.keep(frame),
        }
    }

    // What fills the pane is told whether it is on screen only when
    // that has changed. Shown again, what it has is taken at once:
    // it woke nobody for what its screen came to show meanwhile.
    // True when that gave a frame.
    pub(crate) fn show(&mut self, shown: bool) -> bool {
        if self.shown == shown {
            return false;
        }
        self.shown = shown;
        self.fills.show(shown);
        shown && self.take()
    }

    pub(crate) const fn shown(&self) -> bool {
        self.shown
    }

    // The frame is kept whether or not the pane is on screen. True
    // when there was one.
    pub(crate) fn take(&mut self) -> bool {
        let frame = self.fills.take();
        self.keep(frame)
    }

    // What the pane shows is new where typing changed it: typing
    // puts a view that was scrolled back at rest.
    pub(crate) fn type_in(&mut self, typing: Typing<'_>) -> Typed<bool> {
        self.fills.type_in(typing).map(|new| self.keep_new(new))
    }

    fn keep_new(&mut self, NewInPane { frame, in_the_box }: NewInPane) -> bool {
        self.keep(frame) || in_the_box
    }

    // Beside the text in its box.
    pub(crate) fn looks_beside(&mut self, history: &History, by: ReadBy<'_>) -> bool {
        match &mut self.fills {
            Fills::Shell(shell) => shell.looks_beside(history, by) && self.shown,
            Fills::Reason(_) => false,
        }
    }

    // Nor has a reason a menu.
    pub(crate) fn pick_in_the_menu(&mut self, index: usize) -> bool {
        let new = match &mut self.fills {
            Fills::Shell(shell) => shell.pick_in_the_menu(index),
            Fills::Reason(_) => NewInPane::default(),
        };
        self.keep_new(new)
    }

    pub(crate) const fn pane_box_mut(&mut self) -> Option<&mut PaneBox> {
        match &mut self.fills {
            Fills::Shell(shell) => Some(shell.pane_box_mut()),
            Fills::Reason(_) => None,
        }
    }

    pub(crate) const fn pane_box(&self) -> Option<&PaneBox> {
        self.fills.pane_box()
    }

    // Its rows are another number, it may be, and its pane laid out anew.
    pub(crate) fn edit_the_box(&mut self, edit: impl FnOnce(&mut PaneBox) -> bool) -> bool {
        let new = match &mut self.fills {
            Fills::Shell(shell) => shell.edit_the_box(edit),
            Fills::Reason(_) => NewInPane::default(),
        };
        self.keep_new(new)
    }

    // A reason is Flux's own words, and nothing in it is selected.
    pub(crate) fn select(&mut self, what: Selecting) -> bool {
        let frame = match &mut self.fills {
            Fills::Shell(shell) => shell.select(what),
            Fills::Reason(_) => None,
        };
        self.keep(frame)
    }

    // A reason has no blocks: none is picked, and none is run again.
    pub(crate) fn pick(&mut self, what: Picking) -> bool {
        let frame = match &mut self.fills {
            Fills::Shell(shell) => picks::pick(shell, what),
            Fills::Reason(_) => None,
        };
        self.keep(frame)
    }

    pub(crate) fn block_to_act_on(&self) -> Option<BlockId> {
        match &self.fills {
            Fills::Shell(shell) => picks::to_act_on(shell),
            Fills::Reason(_) => None,
        }
    }

    pub(crate) fn run_again(&mut self, block: Option<BlockId>) -> Result<(), NoRerun> {
        let Fills::Shell(shell) = &mut self.fills else {
            return Err(NoRerun::NoBlock);
        };
        let new = picks::run_again(shell, block)?;
        let _drawn = self.keep_new(new);
        Ok(())
    }

    pub(crate) fn clear(&mut self) -> Result<(), NoClear> {
        let Fills::Shell(shell) = &mut self.fills else {
            return Err(NoClear::NoShell);
        };
        let frame = picks::clear(shell)?;
        let _drawn = self.keep(frame);
        Ok(())
    }

    pub(crate) fn scroll_the_selection(&mut self, by: RowsUp, to: Spot) -> bool {
        let frame = match &mut self.fills {
            Fills::Shell(shell) => shell.scroll_the_selection(by, to),
            Fills::Reason(_) => None,
        };
        self.keep(frame)
    }

    pub(crate) const fn selects(&self) -> bool {
        match &self.fills {
            Fills::Shell(shell) => shell.selects(),
            Fills::Reason(_) => false,
        }
    }

    pub(crate) fn selected_text(&self) -> Option<String> {
        match &self.fills {
            Fills::Shell(shell) => shell.selected_text(),
            Fills::Reason(_) => None,
        }
    }

    // A reason has no box, and nothing in it to complete.
    pub(crate) fn completion_to_ask(&mut self) -> Option<(u64, Look)> {
        match &mut self.fills {
            Fills::Shell(shell) => shell.completion_to_ask(),
            Fills::Reason(_) => None,
        }
    }

    pub(crate) fn tab_that_waited(&mut self, by: ReadBy<'_>) -> bool {
        let new = match &mut self.fills {
            Fills::Shell(shell) => shell.tab_that_waited(by),
            Fills::Reason(_) => NewInPane::default(),
        };
        self.keep_new(new)
    }

    pub(crate) fn completion_is(
        &mut self,
        found: &CompletionFound,
        by: ReadBy<'_>,
    ) -> Offered<bool> {
        let offered = match &mut self.fills {
            Fills::Shell(shell) => shell.completion_is(found, by),
            Fills::Reason(_) => Offered::default(),
        };
        offered.map(|new| self.keep_new(new))
    }

    // A press on a button of the strip at the window's foot. A reason is in
    // no folder, and the strip has no button for it.
    pub(crate) fn offer(&mut self, pick: Pick, by: ReadBy<'_>) -> Offered<bool> {
        let offered = match &mut self.fills {
            Fills::Shell(shell) => shell.offer(pick, by),
            Fills::Reason(_) => Offered::default(),
        };
        offered.map(|new| self.keep_new(new))
    }

    // True when what the pane shows changed: its shell is asked
    // what it has before its program is told.
    pub(crate) fn report_keyboard(&mut self, report: KeyboardReport) -> bool {
        let frame = self.fills.report_keyboard(report);
        self.keep(frame)
    }

    // Whether what the mouse did is its program's, and whether what is
    // drawn changed.
    pub(crate) fn mouse(&mut self, did: MouseDid, at: Option<Spot>) -> (bool, bool) {
        let (is_the_programs, frame) = self.fills.mouse(did, at);
        (is_the_programs, self.keep(frame) && self.shown())
    }

    // True when the wheel moved the pane's view.
    pub(crate) fn scroll(&mut self, scrolling: Scrolling) -> bool {
        let frame = self.fills.scroll(scrolling);
        self.keep(frame)
    }

    // A frame given is the one the pane shows from now on; given
    // none, it keeps the one it had. True when there was one.
    fn keep(&mut self, frame: Option<PaneFrame>) -> bool {
        let new = frame.is_some();
        if let Some(frame) = frame {
            self.frame = frame;
        }
        new
    }

    pub(crate) fn folder(&self) -> Option<&Path> {
        self.fills.folder()
    }

    pub(crate) fn branch_may_be_another(&mut self) {
        self.fills.branch_may_be_another();
    }

    pub(crate) fn branch_to_ask(&mut self) -> Option<BranchAsked> {
        self.fills.branch_to_ask()
    }

    pub(crate) fn for_history(&mut self, asked: &mut ForHistory) {
        self.fills.for_history(asked);
    }

    pub(crate) const fn copies_mut(&mut self) -> Option<&mut ProgramCopies> {
        self.fills.copies_mut()
    }

    // True when the strip at the window's foot or a header may say another
    // count.
    pub(crate) fn changes_are(&mut self, read: ChangesRead) -> bool {
        let (on_the_strip, frame) = self.fills.changes_are(read);
        self.keep(frame) || on_the_strip
    }

    // True when a header may say it.
    pub(crate) fn branch_is(&mut self, read: BranchRead) -> bool {
        let frame = self.fills.branch_is(read);
        self.keep(frame)
    }

    pub(crate) fn says(&self) -> RowSays {
        self.fills.says()
    }

    pub(crate) fn bar_slides(&self) -> bool {
        self.fills.bar_slides()
    }

    pub(crate) fn notice_to_say(&mut self) -> Option<ProgramNotice> {
        self.fills.notice_to_say()
    }

    pub(crate) fn foot(&self) -> FootSays {
        self.fills.foot()
    }

    pub(crate) const fn has_the_whole_screen(&self) -> bool {
        self.fills.has_the_whole_screen()
    }

    pub(crate) const fn fills(&self) -> &Fills {
        &self.fills
    }

    pub(crate) const fn row_changed(&mut self) -> bool {
        self.fills.row_changed()
    }

    // A command its shell was seen to run in this change began now, and its
    // box lost the keys now where it did in this change.
    pub(crate) fn stamp(&mut self, now: Instant) {
        self.fills.stamp(now);
    }

    // None where its frame has no room for one.
    pub(crate) fn input_box(&self) -> Option<BoxShown<'_>> {
        let _room = self.frame.input_box()?;
        self.fills.pane_box().map(PaneBox::shown)
    }

    pub(crate) fn menu(&self) -> Option<BoxMenu<'_>> {
        let _room = self.frame.input_box()?;
        self.fills.pane_box()?.menu()
    }

    const fn shows_a_box(&self) -> bool {
        self.shown && self.frame.input_box().is_some()
    }

    pub(crate) fn running_since(&self) -> Option<Instant> {
        self.fills.run_time().and_then(RunTime::since)
    }

    // The time a command has run is drawn again as it goes on only while
    // it is there to be seen.
    fn shows_a_time(&self) -> bool {
        self.shown && self.frame.shows_a_running_command()
    }

    pub(crate) fn next_tick(&self) -> Option<Instant> {
        let run_time = self.fills.run_time().filter(|_| self.shows_a_time());
        let pane_box = self.fills.pane_box().filter(|_| self.shows_a_box());
        let ticks = [
            run_time.and_then(RunTime::next_tick),
            pane_box.and_then(PaneBox::next_tick),
            self.fills.copies().and_then(ProgramCopies::deadline),
            // Shown or not: a tab behind is the one whose row is read.
            self.fills.next_look(),
        ];
        ticks.into_iter().flatten().min()
    }

    // Both are asked, as each keeps its own.
    pub(crate) fn tick(&mut self, now: Instant) -> bool {
        let (shows_a_time, shows_a_box) = (self.shows_a_time(), self.shows_a_box());
        let run_time = self.fills.run_time_mut().filter(|_| shows_a_time);
        let ticked = run_time.is_some_and(|run_time| run_time.tick(now));
        let dimmed = shows_a_box && self.fills.tick_the_box(now);
        let quieted = self.fills.look_for_quiet(now);
        ticked || dimmed || quieted
    }

    pub(crate) const fn ended(&self) -> bool {
        self.fills.ended()
    }

    pub(crate) const fn frame(&self) -> &PaneFrame {
        &self.frame
    }
}
