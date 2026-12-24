use std::io::ErrorKind;

use thiserror::Error;

// Something that is there and says nothing Flux can use. It names no
// folder, as a folder is a person's, so whoever logs it may say
// it as it is; and two of a kind are equal, so they may say it once.
#[derive(Clone, Copy, Debug, Error, PartialEq, Eq)]
#[error("{what} is there and cannot be read: {why}")]
pub struct Unread {
    pub what: What,
    pub why: Why,
}

#[derive(Clone, Copy, Debug, Error, PartialEq, Eq)]
pub enum What {
    #[error("a shell's folder")]
    Folder,
    #[error("a repository's `.git`")]
    DotGit,
    #[error("a repository's `HEAD`")]
    Head,
    #[error("a worktree's `commondir`")]
    Common,
    #[error("a repository's folder of branches")]
    Branches,
    #[error("a repository's `packed-refs`")]
    Packed,
}

#[derive(Clone, Copy, Debug, Error, PartialEq, Eq)]
pub enum Why {
    #[error("{0}")]
    System(ErrorKind),
    #[error("it is no plain file")]
    NotAFile,
    #[error("it is far too big")]
    TooBig,
    #[error("the name in it is far too long")]
    NameTooLong,
    #[error("it leads out of the repository")]
    LeadsOut,
    #[error("it says nothing git writes there")]
    NotGits,
}

pub(crate) const fn of(what: What) -> impl Fn(Why) -> Unread {
    move |why| Unread { what, why }
}
