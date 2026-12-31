use std::path::Path;
use std::time::Instant;

use flux_keys::{KeyboardReport, MouseDid};
use flux_math::TerminalSize;
use flux_paneframe::{BlockId, BlockOffers, BlockPart, BlockText, PaneFrame, ProgramNotice, Spot};
use flux_views::{Bar, FootSays, RowSays};

use crate::branches::{BranchAsked, BranchRead};
use crate::changes::ChangesRead;
use crate::history::ForHistory;
use crate::pane_box::PaneBox;
use crate::pane_shell::{PaneShell, blocks};
use crate::program_copies::ProgramCopies;
use crate::reason::Reason;
use crate::run_time::RunTime;
use crate::scrolling::Scrolling;
use crate::typing::{NewInPane, Typed, Typing};

// A pane holds a shell, or, where none could be started and the pane
// stays open all the same, the reason. It is closed as any pane is:
// nothing here needs ending but a shell, which its drop ends.
//
// Whatever turns on which of the two a pane holds is asked here, and
// each answer is the shell's own to give or the reason's: nothing
// else matches on what fills a pane.
#[derive(Debug)]
pub(crate) enum Fills {
    Shell(Box<PaneShell>),
    Reason(Reason),
}

impl Fills {
    // Told its new size, and the one it had, it gives the frame it
    // then shows, where that is a new one. A shell may give none,
    // and has then said so itself where it owed one. A reason is
    // laid out by its cells alone: with the cells it had, of other
    // pixels, it is as it was.
    pub(crate) fn tell(&mut self, size: TerminalSize, was: TerminalSize) -> Option<PaneFrame> {
        match self {
            Self::Shell(shell) => shell.resize(size, was),
            Self::Reason(reason) => (size.grid != was.grid).then(|| reason.frame(size.grid)),
        }
    }

    pub(crate) fn show(&mut self, shown: bool) {
        match self {
            Self::Shell(shell) => shell.show(shown),
            Self::Reason(_) => {}
        }
    }

    // The frame, where there is something new to show. A reason is
    // as it was.
    pub(crate) fn take(&mut self) -> Option<PaneFrame> {
        match self {
            Self::Shell(shell) => shell.take(),
            Self::Reason(_) => None,
        }
    }

    // Where the pane's shell says it is, if it says so.
    pub(crate) fn folder(&self) -> Option<&Path> {
        match self {
            Self::Shell(shell) => shell.told().folder(),
            Self::Reason(_) => None,
        }
    }

    pub(crate) fn branch_may_be_another(&mut self) {
        if let Self::Shell(shell) = self {
            shell.told_mut().branch_may_be_another();
        }
    }

    // A reason has no prompt.
    pub(crate) fn branch_to_ask(&mut self) -> Option<BranchAsked> {
        match self {
            Self::Shell(shell) => shell.told_mut().branch_to_ask(),
            Self::Reason(_) => None,
        }
    }

    // A reason runs nothing.
    pub(crate) fn for_history(&mut self, asked: &mut ForHistory) {
        match self {
            Self::Shell(shell) => shell.for_history(asked),
            Self::Reason(_) => {}
        }
    }

    // Whether the strip says another count for it, and the frame where a
    // header does. A reason is in no folder.
    pub(crate) fn changes_are(&mut self, read: ChangesRead) -> (bool, Option<PaneFrame>) {
        match self {
            Self::Shell(shell) => shell.changes_are(read.told),
            Self::Reason(_) => (false, None),
        }
    }

    pub(crate) fn branch_is(&mut self, read: BranchRead) -> Option<PaneFrame> {
        match self {
            Self::Shell(shell) => shell.branch_is(read),
            Self::Reason(_) => None,
        }
    }

    // What the pane has its tab's row say. A reason has nothing for it.
    pub(crate) fn says(&self) -> RowSays {
        match self {
            Self::Shell(shell) => shell.told().says(),
            Self::Reason(_) => RowSays::default(),
        }
    }

    // A reason has no program.
    pub(crate) fn notice_to_say(&mut self) -> Option<ProgramNotice> {
        match self {
            Self::Shell(shell) => shell.told_mut().notice_to_say(),
            Self::Reason(_) => None,
        }
    }

    // Whether its bar on its tab's row is one that slides.
    pub(crate) fn bar_slides(&self) -> bool {
        match self {
            Self::Shell(shell) => shell.told().bar().is_some_and(Bar::slides),
            Self::Reason(_) => false,
        }
    }

    pub(crate) const fn has_the_whole_screen(&self) -> bool {
        match self {
            Self::Shell(shell) => shell.has_the_whole_screen(),
            Self::Reason(_) => false,
        }
    }

    // A reason has no blocks.
    pub(crate) fn block_offers(&self, prompt: BlockId) -> Option<BlockOffers> {
        match self {
            Self::Shell(shell) => blocks::offers(shell, prompt),
            Self::Reason(_) => None,
        }
    }

    pub(crate) fn block_text(&self, prompt: BlockId, part: BlockPart) -> Option<BlockText> {
        match self {
            Self::Shell(shell) => blocks::text(shell, prompt, part),
            Self::Reason(_) => None,
        }
    }

    // What the strip at the window's foot says of the pane.
    pub(crate) fn foot(&self) -> FootSays {
        match self {
            Self::Shell(shell) => shell.told().foot(),
            Self::Reason(_) => FootSays::default(),
        }
    }

    pub(crate) const fn row_changed(&mut self) -> bool {
        match self {
            Self::Shell(shell) => shell.told_mut().row_changed(),
            Self::Reason(_) => false,
        }
    }

    // A reason runs no command.
    pub(crate) const fn run_time(&self) -> Option<&RunTime> {
        match self {
            Self::Shell(shell) => Some(&shell.told().run_time),
            Self::Reason(_) => None,
        }
    }

    pub(crate) const fn run_time_mut(&mut self) -> Option<&mut RunTime> {
        match self {
            Self::Shell(shell) => Some(&mut shell.told_mut().run_time),
            Self::Reason(_) => None,
        }
    }

    // A reason has no program to ask anything of the clipboard.
    pub(crate) const fn copies(&self) -> Option<&ProgramCopies> {
        match self {
            Self::Shell(shell) => Some(shell.copies()),
            Self::Reason(_) => None,
        }
    }

    pub(crate) const fn copies_mut(&mut self) -> Option<&mut ProgramCopies> {
        match self {
            Self::Shell(shell) => Some(shell.copies_mut()),
            Self::Reason(_) => None,
        }
    }

    // A reason has nothing to type a line for.
    pub(crate) const fn pane_box(&self) -> Option<&PaneBox> {
        match self {
            Self::Shell(shell) => Some(shell.pane_box()),
            Self::Reason(_) => None,
        }
    }

    pub(crate) fn stamp(&mut self, now: Instant) {
        match self {
            Self::Shell(shell) => shell.stamp(now),
            Self::Reason(_) => {}
        }
    }

    pub(crate) fn look_for_quiet(&mut self, now: Instant) -> bool {
        match self {
            Self::Shell(shell) => shell.look_for_quiet(now),
            Self::Reason(_) => false,
        }
    }

    pub(crate) fn next_look(&self) -> Option<Instant> {
        match self {
            Self::Shell(shell) => shell.told().quiet.next_look(),
            Self::Reason(_) => None,
        }
    }

    pub(crate) fn tick_the_box(&mut self, now: Instant) -> bool {
        match self {
            Self::Shell(shell) => shell.tick_the_box(now),
            Self::Reason(_) => false,
        }
    }

    // Whether the pane's shell has ended, for whoever closes such a
    // pane. A reason has no shell to end: its pane stays.
    pub(crate) const fn ended(&self) -> bool {
        match self {
            Self::Shell(shell) => shell.ended(),
            Self::Reason(_) => false,
        }
    }

    // The frame the pane then shows, where typing changed it. A
    // reason takes nothing typed and says nothing: there is no
    // program to type to, and what it shows stays as it is.
    pub(crate) fn type_in(&mut self, typing: Typing<'_>) -> Typed<NewInPane> {
        match self {
            Self::Shell(shell) => shell.type_in(typing),
            Self::Reason(_) => Typed::nothing(),
        }
    }

    // The keyboard gained or lost, for a program that asked to be
    // told. A reason has no program to tell.
    pub(crate) fn report_keyboard(&mut self, report: KeyboardReport) -> Option<PaneFrame> {
        match self {
            Self::Shell(shell) => shell.report_keyboard(report),
            Self::Reason(_) => None,
        }
    }

    // A reason has no program.
    pub(crate) fn mouse(&mut self, did: MouseDid, at: Option<Spot>) -> (bool, Option<PaneFrame>) {
        match self {
            Self::Shell(shell) => shell.mouse(did, at),
            Self::Reason(_) => (false, None),
        }
    }

    // The frame the pane then shows, where the wheel moved its
    // view. A reason is all in view, and has nothing to scroll to.
    pub(crate) fn scroll(&mut self, scrolling: Scrolling) -> Option<PaneFrame> {
        match self {
            Self::Shell(shell) => shell.scroll(scrolling),
            Self::Reason(_) => None,
        }
    }
}
