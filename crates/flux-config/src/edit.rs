//! Writing settings back into the config file, leaving the rest of
//! what the person wrote as it is.

use anyhow::Result;
use std::path::Path;

use flux_theme::{edit_toml_file, set_in_place};

/// Set `[theme] name` in the config file at `path`.
///
/// See [`set_values`].
///
/// # Errors
///
/// The file cannot be read or written, or `[theme]` is not a table.
pub fn set_theme_name(path: &Path, name: &str) -> Result<()> {
    set_values(path, &[("theme", "name", toml_edit::Value::from(name))])
}

/// Set each `[table] key = value` in the config file at `path`.
///
/// Every other line, comment and blank line is left as it was, along
/// with the file's line endings, its permissions, and its being a
/// symlink if it is one (the file the link points at is the one
/// written). All of them or none: one write. Written beside the real
/// file and moved into place, so a failure part-way leaves the old
/// file whole. A file the user has made read-only is not written:
/// that is an error.
///
/// # Errors
///
/// The file cannot be read or written, a named section is not a
/// table, or a key already holds a table of its own.
pub fn set_values(path: &Path, values: &[(&str, &str, toml_edit::Value)]) -> Result<()> {
    use anyhow::Context;
    edit_toml_file(path, |document| {
        for (table_name, key, new) in values {
            if !document.contains_key(table_name) {
                // A new table goes at the very end. Comments that end
                // the file belong to the table above them (the list of
                // keys under `[keys]`): they stay above the new one,
                // or a line uncommented there later would land in it.
                let mut table = toml_edit::Table::new();
                let above = document.trailing().as_str().unwrap_or("").to_string();
                if !above.trim().is_empty() {
                    table.decor_mut().set_prefix(format!("{above}\n"));
                    document.set_trailing("");
                }
                document.insert(table_name, toml_edit::Item::Table(table));
            }
            let item = document
                .entry(table_name)
                .or_insert(toml_edit::Item::Table(toml_edit::Table::new()));
            let table = item
                .as_table_like_mut()
                .with_context(|| format!("`{table_name}` in the config is not a table"))?;
            set_in_place(table, key, new.clone())
                .with_context(|| format!("[{table_name}] in the config"))?;
        }
        Ok(())
    })
}
