use std::path::Path;

use flux_color::Color;
use flux_file::{Change, CreateError, NewValue, WriteError};

use crate::constants::{
    COPY_NAME, COPY_TITLE, COPY_TRIES, DEFAULT_THEME, FORMAT, NAME, NAME_CHARS, THEME_EXTENSION,
};
use crate::error::ThemeError;
use crate::parse::{parse, tidy};
use crate::slot::Slot;
use crate::themes::{built_in_named, plain_name};

// The theme a color was set in.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Edited {
    // What the settings file names it by.
    pub name: String,
    // A file made for the color, and not the theme that was in use.
    pub is_a_copy: bool,
}

// A color that was not set. No theme's file has any part of it.
#[derive(Debug, thiserror::Error)]
pub enum EditError {
    #[error("there is no themes folder to keep a theme in")]
    NoFolder,
    #[error("\"{0}\" is not a theme name: use letters, digits, - and _")]
    NotAName(String),
    #[error("theme {name} could not be changed")]
    Unwritten {
        name: String,
        source: Box<WriteError>,
    },
    // A bug, which the tests of the built-in themes catch first.
    #[error("built-in theme {name} could not be copied")]
    BuiltIn {
        name: &'static str,
        source: Box<dyn std::error::Error + Send + Sync>,
    },
    #[error("a copy of theme {name} could not be made")]
    NoCopy {
        name: String,
        source: Box<CreateError>,
    },
    #[error("no free name was found for a copy of theme {0}")]
    NoFreeName(&'static str),
}

// The old Flux's rule (Matt, 2026-12-26: "you only ever edit your own
// one"). A theme of the person's own has the color set in its file, every
// other line as they wrote it. A theme that ships is never changed, so it
// can be gone back to: a copy of it is made in the folder with the color
// set, named for it, and that name is given back for the settings file to
// take. `current` is the theme in use, none where the settings file names
// none.
pub(crate) fn set_color(
    folder: Option<&Path>,
    current: Option<&str>,
    slot: Slot,
    color: Color,
) -> Result<Edited, EditError> {
    let folder = folder.ok_or(EditError::NoFolder)?;
    let current = current.unwrap_or(DEFAULT_THEME);
    let line = slot.set_to(color);
    let Some((built_in, text)) = built_in_named(current) else {
        if !plain_name(current) {
            return Err(EditError::NotAName(tidy(current, NAME_CHARS)));
        }
        let file = folder.join(format!("{current}.{THEME_EXTENSION}"));
        flux_file::set(&file, &FORMAT, &[line]).map_err(|source| EditError::Unwritten {
            name: current.to_owned(),
            source: Box::new(source),
        })?;
        return Ok(Edited {
            name: current.to_owned(),
            is_a_copy: false,
        });
    };
    let copy = copy_of(built_in, text, line)?;
    let name = made(folder, built_in, &copy)?;
    Ok(Edited {
        name,
        is_a_copy: true,
    })
}

pub(crate) fn discard(folder: Option<&Path>, name: &str) {
    let file = folder
        .filter(|_| plain_name(name) && built_in_named(name).is_none())
        .map(|folder| folder.join(format!("{name}.{THEME_EXTENSION}")));
    let Some(file) = file else {
        log::error!("asked to remove a theme that is no file of the themes folder");
        return;
    };
    if let Err(error) = std::fs::remove_file(&file) {
        log::warn!("could not remove {}: {error}", file.display());
    }
}

// The text of a built-in theme with the color set, titled as a copy.
fn copy_of(built_in: &'static str, text: &str, line: Change) -> Result<String, EditError> {
    let title = parse(text, built_in)
        .map_err(|source| not_copied(built_in, source))?
        .title;
    let titled = Change {
        table: None,
        key: NAME,
        to: NewValue::Text(format!("{title}{COPY_TITLE}")),
    };
    flux_file::changed(text, &FORMAT, &[titled, line]).map_err(|source| EditError::BuiltIn {
        name: built_in,
        source: Box::new(source),
    })
}

fn not_copied(name: &'static str, source: ThemeError) -> EditError {
    EditError::BuiltIn {
        name,
        source: Box::new(source),
    }
}

// The copy's file, under the first of its names that is free: a name
// taken between a look and the write (another window) is passed over, as
// a file that is there is never written over.
fn made(folder: &Path, built_in: &'static str, text: &str) -> Result<String, EditError> {
    for nth in 1..=COPY_TRIES {
        let name = if nth == 1 {
            format!("{built_in}{COPY_NAME}")
        } else {
            format!("{built_in}{COPY_NAME}-{nth}")
        };
        if built_in_named(&name).is_some() {
            continue;
        }
        let file = folder.join(format!("{name}.{THEME_EXTENSION}"));
        match flux_file::create(&file, text, &FORMAT) {
            Ok(_) => return Ok(name),
            Err(CreateError::Exists) => {}
            Err(source) => {
                return Err(EditError::NoCopy {
                    name,
                    source: Box::new(source),
                });
            }
        }
    }
    Err(EditError::NoFreeName(built_in))
}
