use thiserror::Error;

use crate::constants::{PICK_BRANCH_LINE, PICK_FOLDER_LINE};

// A button of the strip at the window's foot, as the old Flux had them: a
// press types its command at an empty prompt, and opens the menu of what
// that takes.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(crate) enum Pick {
    // The folders in the shell's own. A pick goes there at once.
    Folder,
    // The repository's branches. A pick is put on the line, for an Enter to
    // run: a branch checked out changes the files.
    Branch,
}

impl Pick {
    pub(crate) const fn line(self) -> &'static str {
        match self {
            Self::Folder => PICK_FOLDER_LINE,
            Self::Branch => PICK_BRANCH_LINE,
        }
    }

    pub(crate) const fn runs(self) -> bool {
        matches!(self, Self::Folder)
    }

    // A line a button typed is a button's to type over, as an empty one is:
    // any other has a person's words.
    pub(crate) fn may_type_over(line: &str) -> bool {
        line.is_empty()
            || [Self::Folder, Self::Branch]
                .iter()
                .any(|pick| pick.line() == line)
    }

    const fn does(self) -> &'static str {
        match self {
            Self::Folder => "pick a folder",
            Self::Branch => "check out a branch",
        }
    }

    const fn has_none(self) -> &'static str {
        match self {
            Self::Folder => "no folders here",
            Self::Branch => "git has not listed the branches here",
        }
    }
}

// Why a press on a button offered nothing: said on screen, in these words.
#[derive(Clone, Copy, Debug, Error, PartialEq, Eq)]
pub(crate) enum NoPick {
    #[error("a program is running: {} at the prompt", .0.does())]
    ProgramRuns(Pick),
    #[error("the line has words: clear it to {}", .0.does())]
    LineHasWords(Pick),
    #[error("{}", .0.has_none())]
    NothingThere(Pick),
}

// What a press on a button came to, or the answer to what it asked: what is
// new to show, and why nothing is offered, where nothing is.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub(crate) struct Offered<New> {
    pub(crate) new: New,
    pub(crate) refused: Option<NoPick>,
}

impl<New> Offered<New> {
    pub(crate) fn map<Other>(self, with: impl FnOnce(New) -> Other) -> Offered<Other> {
        Offered {
            new: with(self.new),
            refused: self.refused,
        }
    }
}
