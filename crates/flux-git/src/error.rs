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
    #[error("it says nothing git writes there")]
    NotGits,
}
