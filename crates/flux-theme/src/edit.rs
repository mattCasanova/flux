//! Changing one value in a TOML file and leaving the rest of what
//! the person wrote as it is.
//!
//! Themes and the config both write this way. The functions live
//! here so the theme crate does not reach back into the app. They
//! move with the config when that leaves the app.

use std::path::Path;

use anyhow::Result;

/// Set `key` in `table` to `value`.
///
/// A value already there is changed in place, so a comment after it
/// stays on its line. A key that holds a table of its own is not a
/// value to replace: that is an error, and the table is left alone.
///
/// # Errors
///
/// `key` already holds a table. The table is left alone.
pub fn set_in_place(
    table: &mut dyn toml_edit::TableLike,
    key: &str,
    value: toml_edit::Value,
) -> Result<()> {
    match table.get_mut(key) {
        Some(toml_edit::Item::Value(old)) => {
            let decor = old.decor().clone();
            *old = value;
            *old.decor_mut() = decor;
        }
        Some(toml_edit::Item::None) | None => {
            table.insert(key, toml_edit::Item::Value(value));
        }
        Some(_) => anyhow::bail!("`{key}` is a table, not a value"),
    }
    Ok(())
}

/// Change the TOML file at `path` with `edit`.
///
/// Every line, comment and blank line `edit` does not touch stays,
/// along with the file's line endings, byte-order mark, permissions,
/// and its being a symlink if it is one (the file the link points at
/// is the one written).
///
/// Written beside the real file and moved into place, so a failure
/// part-way leaves the old file whole. A file the user has made
/// read-only is not written: that is an error.
///
/// # Errors
///
/// The path cannot be read, is not a plain file, is read-only, does
/// not parse, `edit` returns an error, or the new text cannot be
/// written.
pub fn edit_toml_file(
    path: &Path,
    edit: impl FnOnce(&mut toml_edit::DocumentMut) -> Result<()>,
) -> Result<()> {
    use anyhow::Context;
    use std::io::Write;

    // The real file: one kept in a dotfiles folder and linked into
    // place must stay a link, with the change in the real file.
    let real =
        std::fs::canonicalize(path).with_context(|| format!("finding {}", path.display()))?;
    let about = std::fs::metadata(&real).with_context(|| format!("reading {}", real.display()))?;
    anyhow::ensure!(about.is_file(), "{} is not a plain file", real.display());
    anyhow::ensure!(
        !about.permissions().readonly(),
        "{} is read-only",
        real.display()
    );
    let text =
        std::fs::read_to_string(&real).with_context(|| format!("reading {}", real.display()))?;
    // toml_edit writes Unix line endings and no byte-order mark;
    // both are put back as they were found.
    let (bom, body) = match text.strip_prefix('\u{feff}') {
        Some(body) => ("\u{feff}", body),
        None => ("", text.as_str()),
    };
    let crlf = body.contains("\r\n");

    let mut document: toml_edit::DocumentMut = body
        .parse()
        .with_context(|| format!("{} does not parse", real.display()))?;
    edit(&mut document)?;
    let mut out = document.to_string();
    if crlf {
        out = out.replace("\r\n", "\n").replace('\n', "\r\n");
    }
    let out = format!("{bom}{out}");

    // Named for this process, so two Flux windows cannot write over
    // each other's half-made file.
    let partial = real.with_extension(format!("toml.partial-{}", std::process::id()));
    let written = (|| -> std::io::Result<()> {
        // The same permissions as the file it replaces, from before
        // a byte is in it: a private config must not sit for a
        // moment in a file anyone can read.
        let mut file = std::fs::File::create(&partial)?;
        file.set_permissions(about.permissions())?;
        file.write_all(out.as_bytes())?;
        // On disk before it takes the config's name: a power cut
        // must not leave an empty config.
        file.sync_all()?;
        std::fs::rename(&partial, &real)
    })();
    if written.is_err()
        && let Err(e) = std::fs::remove_file(&partial)
        && e.kind() != std::io::ErrorKind::NotFound
    {
        log::warn!("could not remove {}: {e}", partial.display());
    }
    written.with_context(|| format!("writing {}", real.display()))
}
