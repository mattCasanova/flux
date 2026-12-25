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
    // What became of a thing Flux sent it: each has one, in order.
    Reply(Reply),
    // The line it was given is not whole, and it reads the rest at a prompt
    // of its own.
    LineGoesOn,
    // Every name it can run, with a blank between two: said as they change.
    Names(ShellBytes),
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum MarkKind {
    PromptStart,
    PromptEnd,
    CommandStart,
    CommandEnd,
    Folder,
    Reply,
    LineGoesOn,
    Names,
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

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Reply {
    // The number it was sent with. None only where it was cut short of that.
    pub to: Option<u32>,
    // The submit the shell took last, this one or one before. None is that
    // it has taken none.
    pub last: Option<u32>,
    pub said: Replied,
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub enum Replied {
    // To an ask: what lay on the shell's line, which is empty since.
    Line(ShellBytes),
    // It lies on the shell's line still.
    LineTooLong,
    // To a submit: the shell has the line, and reads it next.
    Taken,
    // To either: it did not come whole, and nothing was done.
    Cut,
    // The shell reads something else than a command, and nothing was done.
    NotAtAPrompt,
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
