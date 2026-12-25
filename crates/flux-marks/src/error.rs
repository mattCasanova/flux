use thiserror::Error;

use crate::mark::MarkKind;

// Why a payload that says it is one of Flux's marks is not read as
// one. None holds a byte of it: a line and a folder are a person's,
// and a signature is a secret.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Error)]
pub enum MarkError {
    // Text sent to the screen that makes itself out to be a mark. A
    // hostile file can hold thousands.
    #[error("a mark's signature does not hold")]
    Forged,
    // One the pane's own shell sent, and a fault of its script or of
    // what was printed while it was sent. The kind is there where its
    // letter says one, so that a command whose end is broken can
    // still be ended.
    #[error("{} cannot be read", called(*kind))]
    Broken {
        kind: Option<MarkKind>,
        #[source]
        why: Fault,
    },
}

#[derive(Clone, Copy, Debug, PartialEq, Eq, Error)]
pub enum Fault {
    #[error("it did not arrive as it was sent: its count does not match")]
    NotAsSent,
    #[error("it is of no kind Flux has")]
    UnknownKind,
    #[error("its parts are not the ones its kind has, in their order")]
    WrongParts,
    #[error("its exit code is no number")]
    NoExitCode,
    #[error("its run time is no number of milliseconds")]
    NoRunTime,
    #[error("its line or folder is not escaped as it should be")]
    NotEscaped,
    #[error("its folder is not named from the root")]
    NotFromTheRoot,
    #[error("its folder is too long")]
    FolderTooLong,
    #[error("its names are too many")]
    TooManyNames,
    #[error("the number of what it replies to is no number")]
    NoNumber,
    #[error("the line it hands back is too long, and it does not say so")]
    LineTooLong,
}

const fn called(kind: Option<MarkKind>) -> &'static str {
    match kind {
        Some(MarkKind::PromptStart) => "the shell's mark of a prompt's start",
        Some(MarkKind::PromptEnd) => "the shell's mark of a prompt's end",
        Some(MarkKind::CommandStart) => "the shell's mark of a command's start",
        Some(MarkKind::CommandEnd) => "the shell's mark of a command's end",
        Some(MarkKind::Folder) => "the shell's mark of its folder",
        Some(MarkKind::Reply) => "the shell's mark of a reply",
        Some(MarkKind::LineGoesOn) => "the shell's mark of a line that goes on",
        Some(MarkKind::Names) => "the shell's mark of the names it knows",
        None => "a mark of the shell's, of a kind not known,",
    }
}
