use std::fmt;
use std::sync::Arc;
use std::time::Duration;

// What a block ran, where, and what came of it.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Command {
    line: CommandLine,
    folder: Option<HiddenBytes>,
    run: Run,
}

impl Command {
    pub(crate) const fn started(line: CommandLine, folder: Option<HiddenBytes>) -> Self {
        Self {
            line,
            folder,
            run: Run::Running,
        }
    }

    pub(crate) const fn end(&mut self, end: End) {
        self.run = Run::Ended(end);
    }

    #[must_use]
    pub const fn line(&self) -> &CommandLine {
        &self.line
    }

    // The folder it was started in, where the shell has said one.
    #[must_use]
    pub const fn folder(&self) -> Option<&HiddenBytes> {
        self.folder.as_ref()
    }

    #[must_use]
    pub const fn run(&self) -> Run {
        self.run
    }
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub enum CommandLine {
    Said(HiddenBytes),
    TooLong,
    NotKnown,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Run {
    Running,
    Ended(End),
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum End {
    Known {
        exit_code: i32,
        // None from a shell that has no clock to time it by.
        ran_for: Option<Duration>,
    },
    // It has ended, and what its shell said of that was missed or
    // could not be read.
    NotKnown,
}

impl End {
    // One whose end was missed is not said to have.
    #[must_use]
    pub const fn has_failed(self) -> bool {
        match self {
            Self::Known { exit_code, .. } => exit_code != 0,
            Self::NotKnown => false,
        }
    }
}

// What a person typed, or a folder of theirs: bytes and not text, as
// neither need be UTF-8. A log is shown only how many there are.
// Shared, as every command run in a folder holds the folder.
#[derive(Clone, PartialEq, Eq)]
pub struct HiddenBytes(Arc<[u8]>);

impl HiddenBytes {
    #[must_use]
    pub fn as_bytes(&self) -> &[u8] {
        &self.0
    }
}

impl From<Vec<u8>> for HiddenBytes {
    fn from(bytes: Vec<u8>) -> Self {
        Self(bytes.into())
    }
}

impl fmt::Debug for HiddenBytes {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        write!(f, "hidden, {} bytes", self.0.len())
    }
}
