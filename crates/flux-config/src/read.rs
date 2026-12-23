use std::path::Path;

use flux_file::{CreateError, FileError};
use toml::{Table, Value};

use crate::config::Config;
use crate::constants::{DEFAULT_FILE, FORMAT, KEYS, LATER, THEME, THEME_COLORS, USED};
use crate::error::Problem;

#[derive(Clone, Debug, PartialEq)]
pub struct Loaded {
    pub config: Config,
    pub problems: Vec<Problem>,
    // What the file sets that Flux does not use yet, as "[font] size".
    pub later: Vec<String>,
}

// None when there is no file. A file that cannot be read at all
// (`flux-file` says why) is an error, and every setting is then the
// default; the file is left as it is.
pub fn read(file: &Path) -> Result<Option<Loaded>, FileError> {
    Ok(flux_file::read(file, &FORMAT)?.map(|table| settings(&table)))
}

// The old Flux's: where there is no settings file, its default one is
// written, comments and all, so a person has a file to change and
// Flux one to save in. Never over a file that is there. What it
// holds is given back, as `read` would give it.
pub fn create_default(file: &Path) -> Result<Loaded, CreateError> {
    flux_file::create(file, DEFAULT_FILE, &FORMAT).map(|table| settings(&table))
}

// Read leniently and reported strictly, as a theme file is: every
// setting that can be used is, and each that cannot is named and left
// at its default, so one mistake never costs the rest of the file.
fn settings(table: &Table) -> Loaded {
    let mut problems = Vec::new();
    let mut later = Vec::new();
    check_names(table, &mut problems, &mut later);
    let config = Config::from_table(table, &mut problems);
    say_colors_unused(table, config.theme.name.as_deref());
    Loaded {
        config,
        problems,
        later,
    }
}

fn check_names(table: &Table, problems: &mut Vec<Problem>, later: &mut Vec<String>) {
    for (key, value) in table {
        if key == KEYS {
            continue;
        }
        if listed(&LATER, "", key) {
            later.push(key.clone());
            continue;
        }
        let Some(section) = section_named(key) else {
            problems.push(Problem::UnknownKey {
                section: None,
                key: key.clone(),
            });
            continue;
        };
        let Value::Table(settings) = value else {
            problems.push(Problem::NotATable(section));
            continue;
        };
        for name in settings.keys() {
            if used(section, name) {
                continue;
            }
            if listed(&LATER, section, name)
                || (section == THEME && THEME_COLORS.contains(&name.as_str()))
            {
                later.push(format!("[{section}] {name}"));
                continue;
            }
            problems.push(Problem::UnknownKey {
                section: Some(section.to_owned()),
                key: name.clone(),
            });
        }
    }
}

fn section_named(key: &str) -> Option<&'static str> {
    USED.iter()
        .map(|row| row.section)
        .chain(LATER.iter().map(|&(section, _)| section))
        .find(|section| !section.is_empty() && *section == key)
}

fn used(section: &str, key: &str) -> bool {
    USED.iter()
        .any(|row| row.section == section && row.key == key)
}

fn listed(table: &[(&str, &[&str])], section: &str, key: &str) -> bool {
    table
        .iter()
        .any(|(listed, keys)| *listed == section && keys.contains(&key))
}

// Not a mistake, but a surprise if unsaid: someone may be editing
// colors that do nothing. The old Flux said the same.
fn say_colors_unused(table: &Table, theme: Option<&str>) {
    let Some(name) = theme else {
        return;
    };
    let Some(Value::Table(settings)) = table.get(THEME) else {
        return;
    };
    if THEME_COLORS.iter().any(|key| settings.contains_key(*key)) {
        log::info!(
            "[theme] names {name:?}; the color keys in config.toml are not used. \
             Move them into a theme file to keep them."
        );
    }
}
