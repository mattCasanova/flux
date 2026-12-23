use thiserror::Error;

use crate::constants::VERSION;

// A file that gives no table. Nothing in it is used: the caller's
// defaults stand in, and the file is left as it is.
#[derive(Debug, Error)]
pub enum FileError {
    #[error("could not be read")]
    Unreadable(#[source] std::io::Error),
    #[error("not a plain file")]
    NotAFile,
    #[error("{bytes} bytes, far too big: the most is {most}")]
    TooBig { bytes: u64, most: u64 },
    #[error("not valid TOML{}", line_note(*.line))]
    NotToml {
        line: Option<usize>,
        source: toml::de::Error,
    },
    // Written as it is in the file: text, a fraction, zero.
    #[error("`{VERSION}` is {0}: it must be a whole number from 1 up, or left out")]
    NotAVersion(String),
    // Written by a Flux newer than this one, in a format it cannot
    // know, so no part of it is guessed at.
    #[error("version {version}, from a newer Flux: this one reads up to version {current}")]
    Newer { version: i64, current: usize },
}

fn line_note(line: Option<usize>) -> String {
    line.map_or_else(String::new, |line| format!(" (line {line})"))
}
