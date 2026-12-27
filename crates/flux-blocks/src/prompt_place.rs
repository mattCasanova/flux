use crate::block::BlockId;
use crate::command::HiddenBytes;
use crate::strip::{Changed, DrawnPrompt};

// Where a prompt was drawn (`DrawnPrompt`).
#[derive(Clone, Debug)]
pub(crate) struct PromptPlace {
    folder: Option<HiddenBytes>,
    branch: Branch,
    // No guess is made of it: what is changed is another after most
    // commands, where a branch is the same after most.
    changes: Option<Changed>,
}

// A guess is shown as what was told is, and nothing is made of it: it goes
// as the next prompt starts, which guesses by what was told alone. So
// where no answer ever comes a block has no branch, and not a wrong one.
#[derive(Clone, Debug)]
enum Branch {
    Guess(Option<HiddenBytes>),
    Told(Option<HiddenBytes>),
}

impl Branch {
    const fn shown(&self) -> Option<&HiddenBytes> {
        match self {
            Self::Guess(branch) | Self::Told(branch) => branch.as_ref(),
        }
    }
}

impl PromptPlace {
    pub(crate) fn of(&self, block: BlockId) -> DrawnPrompt {
        DrawnPrompt {
            block,
            folder: self.folder.clone(),
            branch: self.branch.shown().cloned(),
            changes: self.changes,
        }
    }

    // That of a prompt started after this one.
    pub(crate) fn next(&self, folder: Option<HiddenBytes>) -> Self {
        let guess = match &self.branch {
            Branch::Told(branch) if self.folder == folder => branch.clone(),
            Branch::Told(_) | Branch::Guess(_) => None,
        };
        Self {
            folder,
            branch: Branch::Guess(guess),
            changes: None,
        }
    }

    // The first there is: nothing was told of one before.
    pub(crate) const fn first(folder: Option<HiddenBytes>) -> Self {
        Self {
            folder,
            branch: Branch::Guess(None),
            changes: None,
        }
    }

    pub(crate) fn is_in(&self, folder: Option<&HiddenBytes>) -> bool {
        self.folder.as_ref() == folder
    }

    pub(crate) fn guess_no_more(&mut self) {
        if let Branch::Guess(guess) = &mut self.branch {
            *guess = None;
        }
    }

    // True where another was shown.
    pub(crate) fn is_told(&mut self, branch: Option<HiddenBytes>) -> bool {
        let is_another = self.branch.shown() != branch.as_ref();
        self.branch = Branch::Told(branch);
        is_another
    }

    // True where another was shown.
    pub(crate) fn changes_are(&mut self, changes: Option<Changed>) -> bool {
        let is_another = self.changes != changes;
        self.changes = changes;
        is_another
    }
}
