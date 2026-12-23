use flux_math::GridSize;
use flux_paneframe::PaneFrame;

use crate::pane_shell::PaneShell;
use crate::reason::Reason;
use crate::typing::Typing;

// A pane holds a shell, or, where none could be started and the pane
// stays open all the same, the reason. It is closed as any pane is:
// nothing here needs ending but a shell, which its drop ends.
//
// Whatever turns on which of the two a pane holds is asked here, and
// each answer is the shell's own to give or the reason's: nothing
// else matches on what fills a pane.
#[derive(Debug)]
pub(crate) enum Fills {
    Shell(PaneShell),
    Reason(Reason),
}

impl Fills {
    // Told its new size, it gives the frame it then shows. A shell
    // may give none, and has then said so itself.
    pub(crate) fn tell(&mut self, size: GridSize) -> Option<PaneFrame> {
        match self {
            Self::Shell(shell) => shell.resize(size),
            Self::Reason(reason) => Some(reason.frame(size)),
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

    // A reason takes nothing typed and says nothing: there is no
    // program to type to, and what it shows stays as it is.
    pub(crate) fn type_in(&mut self, typing: Typing<'_>) -> bool {
        match self {
            Self::Shell(shell) => shell.type_in(typing),
            Self::Reason(_) => false,
        }
    }
}
