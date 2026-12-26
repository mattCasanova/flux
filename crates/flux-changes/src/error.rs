use thiserror::Error;

// What git printed and Flux cannot read. It holds none of it: what git
// prints here is the names of a person's files.
#[derive(Clone, Copy, Debug, Error, PartialEq, Eq)]
#[error("{what} could not be read: {why}, at record {at}")]
pub struct Unread {
    pub what: What,
    // From 1. Zero where it is of no one record.
    pub at: usize,
    pub why: Why,
}

#[derive(Clone, Copy, Debug, Error, PartialEq, Eq)]
pub enum What {
    #[error("git status")]
    Status,
    #[error("a count of lines")]
    Counts,
    #[error("git config")]
    Config,
}

#[derive(Clone, Copy, Debug, Error, PartialEq, Eq)]
pub enum Why {
    #[error("the output ends inside a record")]
    EndsInARecord,
    #[error("a number that is not decimal digits")]
    NotDigits,
    #[error("a number too large to hold")]
    TooLarge,
    #[error("an empty path")]
    EmptyPath,
    #[error("a path from the root of the file system")]
    PathFromTheRoot,
    #[error("a path with a `..` part")]
    PathLeadsOut,
    #[error("not a kind of record git writes")]
    NoSuchRecord,
    #[error("no space after the kind of record")]
    NoSpace,
    #[error("too few fields")]
    TooFewFields,
    #[error("a change letter git does not write")]
    NoSuchLetter,
    #[error("a change on neither side")]
    NoChange,
    #[error("XY is not two letters")]
    NotTwoLetters,
    #[error("a kind of conflict git does not write")]
    NoSuchConflict,
    #[error("a submodule field git does not write")]
    NoSuchSubmodule,
    #[error("a mode that is not octal digits")]
    NotAMode,
    #[error("a hash that is not hex digits")]
    NotAHash,
    #[error("a rename's score is not R or C and a number")]
    NotAScore,
    #[error("a rename with no path it came from")]
    RenameFromNowhere,
    #[error("a rename without both its paths")]
    RenameShortOfPaths,
    #[error("not two counts and a path")]
    NotCounts,
    #[error("a scope with no key after it")]
    ScopeAlone,
    #[error("a key that is not `filter.<name>.<key>`")]
    NotAFilter,
}

impl What {
    pub(crate) const fn unread(self, at: usize) -> impl Fn(Why) -> Unread {
        move |why| Unread {
            what: self,
            at,
            why,
        }
    }
}
