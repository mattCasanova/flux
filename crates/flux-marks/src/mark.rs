use std::fmt::{self, Debug, Formatter};
use std::time::Duration;

#[derive(Clone, Debug, PartialEq, Eq)]
pub enum ShellMark {
    PromptStart,
    PromptEnd,
    CommandStart(CommandLine),
    CommandEnd {
        exit_code: i32,
        // None from a shell that has no clock to time it by.
        ran_for: Option<Duration>,
    },
    // The folder the shell is in, from the root.
    Folder(ShellBytes),
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum MarkKind {
    PromptStart,
    PromptEnd,
    CommandStart,
    CommandEnd,
    Folder,
}

// The line a command was started by, as the shell read it.
#[derive(Clone, Debug, PartialEq, Eq)]
pub enum CommandLine {
    Said(ShellBytes),
    TooLong,
    // Bash cannot tell what it ran where the person keeps the line
    // out of its history.
    NotSaid,
}

// What a person typed, or a folder of theirs: bytes and not text, as
// neither need be UTF-8. A log is shown only how many there are.
#[derive(Clone, PartialEq, Eq)]
pub struct ShellBytes(Vec<u8>);

impl ShellBytes {
    pub(crate) const fn new(bytes: Vec<u8>) -> Self {
        Self(bytes)
    }

    #[must_use]
    pub fn as_bytes(&self) -> &[u8] {
        &self.0
    }

    #[must_use]
    pub fn into_bytes(self) -> Vec<u8> {
        self.0
    }
}

impl Debug for ShellBytes {
    fn fmt(&self, f: &mut Formatter<'_>) -> fmt::Result {
        write!(f, "hidden, {} bytes", self.0.len())
    }
}
