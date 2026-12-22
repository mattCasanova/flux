use std::io::ErrorKind;
use std::path::Path;

use toml::{Table, Value};

use crate::constants::{FIRST_VERSION, VERSION};
use crate::error::FileError;
use crate::format::Format;

// The file's table, brought to the format's current version, with its
// `version` line taken out: what reads the table next need not know
// what version the file was. None when there is no file.
pub fn read(file: &Path, format: &Format) -> Result<Option<Table>, FileError> {
    let about = match std::fs::metadata(file) {
        Ok(about) => about,
        Err(error) if error.kind() == ErrorKind::NotFound => return Ok(None),
        Err(error) => return Err(FileError::Unreadable(error)),
    };
    // Asked before the file is opened: this runs before the window
    // opens, and opening a pipe waits until something writes into it.
    if !about.is_file() {
        return Err(FileError::NotAFile);
    }
    if about.len() > format.max_bytes {
        return Err(FileError::TooBig {
            bytes: about.len(),
            most: format.max_bytes,
        });
    }
    let text = std::fs::read_to_string(file).map_err(FileError::Unreadable)?;
    parse(&text, format).map(Some)
}

// As `read`, of text already in hand: a file compiled in.
pub fn parse(text: &str, format: &Format) -> Result<Table, FileError> {
    let (mut table, done) = as_written(text, format)?;
    for migrate in format.migrations.iter().skip(done) {
        migrate(&mut table);
    }
    Ok(table)
}

// The table as the file has it, less its `version` line, and how many
// of the format's migrations its version already has behind it.
pub(crate) fn as_written(text: &str, format: &Format) -> Result<(Table, usize), FileError> {
    let mut table: Table = text
        .parse()
        .map_err(|source: toml::de::Error| FileError::NotToml {
            line: source.span().map(|span| line_of(text, span.start)),
            source,
        })?;
    let version = version_of(table.remove(VERSION))?;
    let done = usize::try_from(version - FIRST_VERSION).unwrap_or(usize::MAX);
    if done > format.migrations.len() {
        return Err(FileError::Newer {
            version,
            current: format.current(),
        });
    }
    Ok((table, done))
}

// The version tells Flux how to read all the rest, so one that cannot
// be told is not guessed at.
fn version_of(value: Option<Value>) -> Result<i64, FileError> {
    match value {
        None => Ok(FIRST_VERSION),
        Some(Value::Integer(version)) if version >= FIRST_VERSION => Ok(version),
        Some(other) => Err(FileError::NotAVersion(written(&other))),
    }
}

// As it stands in the file, for the message.
fn written(value: &Value) -> String {
    match value {
        Value::String(text) => format!("{text:?}"),
        Value::Integer(whole) => whole.to_string(),
        Value::Float(number) => number.to_string(),
        Value::Boolean(flag) => flag.to_string(),
        Value::Datetime(when) => when.to_string(),
        Value::Array(_) => "a list".to_owned(),
        Value::Table(_) => "a table".to_owned(),
    }
}

fn line_of(text: &str, at: usize) -> usize {
    text.bytes().take(at).filter(|byte| *byte == b'\n').count() + 1
}
