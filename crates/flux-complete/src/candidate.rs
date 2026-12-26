use std::fmt::{self, Debug, Formatter};

use flux_words::is_writable;

use crate::constants::{BRANCH, COMMAND, CURRENT_BRANCH, FILE, FOLDER, LINK, OTHER};
use crate::fold::fold;

// What a word may be completed to: an entry of a folder, a branch, or a name
// the shell can run.
#[derive(Clone, PartialEq, Eq)]
pub struct Candidate {
    name: String,
    // As it is compared with what is typed.
    folded: String,
    kind: Kind,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Kind {
    Folder,
    File,
    Link { is_to_a_folder: bool },
    // A socket, a device and the like.
    Other,
    Branch { is_current: bool },
    // A program, a builtin, an alias or a function: the shell says the name
    // and not which.
    Command,
}

// What a menu shows of one.
#[derive(Clone, PartialEq, Eq)]
pub struct Row {
    // With the slash it will be given, where it will be.
    pub name: String,
    // How many of its first characters are typed already.
    pub typed: usize,
    pub says: &'static str,
}

// A file's name is a person's.
impl Debug for Candidate {
    fn fmt(&self, f: &mut Formatter<'_>) -> fmt::Result {
        f.debug_struct("Candidate")
            .field("kind", &self.kind)
            .finish_non_exhaustive()
    }
}

impl Debug for Row {
    fn fmt(&self, f: &mut Formatter<'_>) -> fmt::Result {
        f.write_str("hidden")
    }
}

impl Candidate {
    // None for a name no line can hold: one that is no text, or has a
    // control character in it. A mark in place of what is no text would name
    // another file.
    #[must_use]
    pub fn of(name: &[u8], kind: Kind) -> Option<Self> {
        let name = str::from_utf8(name).ok()?;
        is_writable(name).then(|| Self {
            name: name.to_owned(),
            folded: fold(name),
            kind,
        })
    }

    #[must_use]
    pub fn name(&self) -> &str {
        &self.name
    }

    pub(crate) fn folded(&self) -> &str {
        &self.folded
    }

    #[must_use]
    pub const fn kind(&self) -> Kind {
        self.kind
    }
}

impl Kind {
    pub(crate) const fn is_a_folder(self) -> bool {
        matches!(
            self,
            Self::Folder
                | Self::Link {
                    is_to_a_folder: true
                }
        )
    }

    pub(crate) const fn says(self) -> &'static str {
        match self {
            Self::Folder => FOLDER,
            Self::File => FILE,
            Self::Link { .. } => LINK,
            Self::Other => OTHER,
            Self::Branch { is_current: false } => BRANCH,
            Self::Branch { is_current: true } => CURRENT_BRANCH,
            Self::Command => COMMAND,
        }
    }
}
