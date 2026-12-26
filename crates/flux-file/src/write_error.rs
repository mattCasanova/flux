use std::error::Error;

use crate::constants::TOP;
use crate::error::FileError;

// A change that was not written. The file is as it was: whole, with
// no part of the change in it.
#[derive(Debug, thiserror::Error)]
pub enum WriteError {
    // Nothing is there to change. Flux makes no file of its own
    // accord.
    #[error("there is no file to change")]
    NoFile,
    // The file as it stands is not one Flux reads, so it is not one
    // Flux changes.
    #[error("the file as it stands cannot be used")]
    Unread(#[source] FileError),
    // The person made it so, and it stays so.
    #[error("the file is read-only")]
    ReadOnly,
    // In an older format. Its keys may not be this format's, and a
    // line written under today's name could mean something else to
    // the migration that reads the file next.
    #[error("the file is version {version}, and only one at version {current} is changed")]
    Older { version: usize, current: usize },
    // The same text that read as TOML could not be taken apart to be
    // changed.
    #[error("the file could not be taken apart to change it")]
    NotEditable(#[source] Box<dyn Error + Send + Sync>),
    #[error("`{0}` in the file is not a table")]
    NotATable(String),
    // The key holds a table of its own, which is no value to replace.
    #[error("`{key}` {} is a table, not a value", place(.table.as_deref()))]
    NotAValue { table: Option<String>, key: String },
    #[error("the file could not be written")]
    Unwritten(#[source] std::io::Error),
}

fn place(table: Option<&str>) -> String {
    table.map_or_else(|| TOP.to_owned(), |table| format!("under [{table}]"))
}
