use std::fmt;
use std::fs::Permissions;
use std::io::{ErrorKind, Write as _};
use std::path::{Path, PathBuf};

use toml_edit::{DocumentMut, Item, Table, TableLike, Value};

use crate::constants::{BYTE_ORDER_MARK, PARTIAL};
use crate::error::FileError;
use crate::format::Format;
use crate::read::as_written;
use crate::write_error::WriteError;

// One `key = value` under one `[table]`, or at the top of the file where
// it names none. The names are the caller's constants; the whole is its
// own, so it can go to another thread.
#[derive(Clone, Debug, PartialEq)]
pub struct Change {
    pub table: Option<&'static str>,
    pub key: &'static str,
    pub to: NewValue,
}

#[derive(Clone, Debug, PartialEq)]
pub enum NewValue {
    Flag(bool),
    Whole(i64),
    Number(f64),
    Text(String),
}

// As a person would say it, for a log line.
impl fmt::Display for Change {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        if let Some(table) = self.table {
            write!(f, "[{table}] ")?;
        }
        write!(f, "{} = ", self.key)?;
        match &self.to {
            NewValue::Flag(flag) => write!(f, "{flag}"),
            NewValue::Whole(whole) => write!(f, "{whole}"),
            NewValue::Number(number) => write!(f, "{number}"),
            NewValue::Text(text) => write!(f, "{text:?}"),
        }
    }
}

// Ported from the old Flux's. Each change is set in the file, and
// every other line, comment and blank line is left as the person wrote
// it, with the file's line endings, its byte-order mark, its
// permissions, and its being a link if it is one (the file the link
// points at is the one written). All of the changes or none: the new
// text is written beside the file and moved into place, so a failure
// part-way leaves the old file whole. A file `read` would refuse is
// refused here too.
pub fn set(file: &Path, format: &Format, changes: &[Change]) -> Result<(), WriteError> {
    // The real file: one kept in a dotfiles folder and linked into
    // place must stay a link, with the change in the real file.
    let real = match std::fs::canonicalize(file) {
        Ok(real) => real,
        Err(error) if error.kind() == ErrorKind::NotFound => return Err(WriteError::NoFile),
        Err(error) => return Err(unread(error)),
    };
    let about = std::fs::metadata(&real).map_err(unread)?;
    if !about.is_file() {
        return Err(WriteError::Unread(FileError::NotAFile));
    }
    if about.len() > format.max_bytes {
        return Err(WriteError::Unread(FileError::TooBig {
            bytes: about.len(),
            most: format.max_bytes,
        }));
    }
    let text = std::fs::read_to_string(&real).map_err(unread)?;
    let new = changed(&text, format, changes)?;
    // What the file holds already is not written again: it keeps its
    // date, so nobody who watches it reads it for nothing, and a file
    // that cannot be written is no failure.
    if new == text {
        return Ok(());
    }
    if about.permissions().readonly() {
        return Err(WriteError::ReadOnly);
    }
    replace(&real, about.permissions(), &new).map_err(WriteError::Unwritten)
}

const fn unread(error: std::io::Error) -> WriteError {
    WriteError::Unread(FileError::Unreadable(error))
}

// A file's text with the changes in it: what `set` writes, and what a new
// file begun from another's text holds.
pub fn changed(text: &str, format: &Format, changes: &[Change]) -> Result<String, WriteError> {
    // toml_edit writes Unix line endings and no byte-order mark; both
    // are put back as they were found.
    let (mark, body) = text
        .strip_prefix(BYTE_ORDER_MARK)
        .map_or((false, text), |body| (true, body));
    let (_, done) = as_written(body, format).map_err(WriteError::Unread)?;
    if done < format.migrations.len() {
        return Err(WriteError::Older {
            version: done.saturating_add(1),
            current: format.current(),
        });
    }
    let mut document: DocumentMut = body
        .parse()
        .map_err(|error: toml_edit::TomlError| WriteError::NotEditable(Box::new(error)))?;
    for change in changes {
        set_one(&mut document, change)?;
    }
    let mut new = document.to_string();
    if body.contains("\r\n") {
        new = new.replace("\r\n", "\n").replace('\n', "\r\n");
    }
    if mark {
        new.insert(0, BYTE_ORDER_MARK);
    }
    Ok(new)
}

fn set_one(document: &mut DocumentMut, change: &Change) -> Result<(), WriteError> {
    let Some(name) = change.table else {
        return set_in_place(document.as_table_mut(), change);
    };
    if !document.contains_key(name) {
        add_table(document, name)?;
    }
    let table = document
        .get_mut(name)
        .and_then(|item| item.as_table_like_mut())
        .ok_or_else(|| WriteError::NotATable(name.to_owned()))?;
    set_in_place(table, change)
}

// A new table goes at the very end. Comments that end the file belong
// to the table above them (the list of keys under `[keys]`): they
// stay above the new one, or a line uncommented there later would
// land in it.
fn add_table(document: &mut DocumentMut, name: &str) -> Result<(), WriteError> {
    let Some(above) = document.trailing().as_str().map(str::to_owned) else {
        return Err(WriteError::NotEditable(
            "what ends the file could not be read back".into(),
        ));
    };
    let mut table = Table::new();
    if !above.trim().is_empty() {
        table.decor_mut().set_prefix(format!("{above}\n"));
        document.set_trailing("");
    }
    let _none = document.insert(name, Item::Table(table));
    Ok(())
}

// A value already there is changed in place, so a comment after it
// stays on its line.
fn set_in_place(table: &mut dyn TableLike, change: &Change) -> Result<(), WriteError> {
    let new = match &change.to {
        NewValue::Flag(flag) => Value::from(*flag),
        NewValue::Whole(whole) => Value::from(*whole),
        NewValue::Number(number) => Value::from(*number),
        NewValue::Text(text) => Value::from(text.as_str()),
    };
    match table.get_mut(change.key) {
        Some(Item::Value(old)) => {
            let decor = old.decor().clone();
            *old = new;
            *old.decor_mut() = decor;
        }
        Some(Item::None) | None => {
            let _none = table.insert(change.key, Item::Value(new));
        }
        Some(Item::Table(_) | Item::ArrayOfTables(_)) => {
            return Err(WriteError::NotAValue {
                table: change.table.map(str::to_owned),
                key: change.key.to_owned(),
            });
        }
    }
    Ok(())
}

pub(crate) fn replace(real: &Path, permissions: Permissions, text: &str) -> std::io::Result<()> {
    let partial = beside(real);
    let written = write_then_move(&partial, real, permissions, text);
    if written.is_err()
        && let Err(error) = std::fs::remove_file(&partial)
        && error.kind() != ErrorKind::NotFound
    {
        log::warn!("could not remove {}: {error}", partial.display());
    }
    written
}

// Named for this process, so two Flux windows cannot write over each
// other's half-made file.
fn beside(real: &Path) -> PathBuf {
    let mut name = real.as_os_str().to_owned();
    name.push(format!("{PARTIAL}{}", std::process::id()));
    PathBuf::from(name)
}

fn write_then_move(
    partial: &Path,
    real: &Path,
    permissions: Permissions,
    text: &str,
) -> std::io::Result<()> {
    // The same permissions as the file it replaces, from before a byte
    // is in it: a private file must not sit for a moment in one that
    // anyone can read.
    let mut file = std::fs::File::create(partial)?;
    file.set_permissions(permissions)?;
    file.write_all(text.as_bytes())?;
    // On disk before it takes the real name: a power cut must not
    // leave an empty file.
    file.sync_all()?;
    std::fs::rename(partial, real)
}
