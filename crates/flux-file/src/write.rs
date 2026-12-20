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

// One `key = value` under one `[table]`. The names are the caller's
// constants; the whole is its own, so it can go to another thread.
#[derive(Clone, Debug, PartialEq)]
pub struct Change {
    pub table: &'static str,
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
        write!(f, "[{}] {} = ", self.table, self.key)?;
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
    if about.permissions().readonly() {
        return Err(WriteError::ReadOnly);
    }
    let text = std::fs::read_to_string(&real).map_err(unread)?;
    let new = changed(&text, format, changes)?;
    replace(&real, about.permissions(), &new).map_err(WriteError::Unwritten)
}

const fn unread(error: std::io::Error) -> WriteError {
    WriteError::Unread(FileError::Unreadable(error))
}

// The file's text with the changes in it.
fn changed(text: &str, format: &Format, changes: &[Change]) -> Result<String, WriteError> {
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
    if !document.contains_key(change.table) {
        add_table(document, change.table)?;
    }
    let table = document
        .get_mut(change.table)
        .and_then(|item| item.as_table_like_mut())
        .ok_or_else(|| WriteError::NotATable(change.table.to_owned()))?;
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
                table: change.table.to_owned(),
                key: change.key.to_owned(),
            });
        }
    }
    Ok(())
}

fn replace(real: &Path, permissions: Permissions, text: &str) -> std::io::Result<()> {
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

#[cfg(test)]
mod tests {
    use std::path::Path;

    use flux_testdir::Scratch;
    use toml::Table as Parsed;

    use super::{Change, NewValue, changed, set};
    use crate::error::FileError;
    use crate::format::Format;
    use crate::write_error::WriteError;

    const FORMAT: Format = Format {
        migrations: &[],
        max_bytes: 1024,
    };
    // Made up: a format one version on from the first.
    const SECOND: Format = Format {
        migrations: &[|_| {}],
        max_bytes: 1024,
    };
    const WIDTH: Change = Change {
        table: "sidebar",
        key: "width",
        to: NewValue::Whole(300),
    };

    #[test]
    fn a_change_reads_as_the_line_it_writes() {
        assert_eq!(WIDTH.to_string(), "[sidebar] width = 300");
        let name = Change {
            table: "theme",
            key: "name",
            to: NewValue::Text("nord".to_owned()),
        };
        assert_eq!(name.to_string(), "[theme] name = \"nord\"");
    }

    fn after(text: &str, changes: &[Change]) -> String {
        changed(text, &FORMAT, changes).unwrap_or_else(|error| panic!("{error}"))
    }

    fn refused(text: &str, format: &Format, changes: &[Change]) -> WriteError {
        match changed(text, format, changes) {
            Ok(new) => panic!("written as {new:?}"),
            Err(error) => error,
        }
    }

    fn text_of(file: &Path) -> String {
        std::fs::read_to_string(file).unwrap_or_else(|error| panic!("{error}"))
    }

    fn files_in(folder: &Path) -> Vec<String> {
        let mut names: Vec<String> = std::fs::read_dir(folder)
            .unwrap_or_else(|error| panic!("{error}"))
            .map(|entry| {
                entry
                    .unwrap_or_else(|error| panic!("{error}"))
                    .file_name()
                    .to_string_lossy()
                    .into_owned()
            })
            .collect();
        names.sort();
        names
    }

    #[test]
    fn one_value_changes_and_every_other_line_is_as_the_person_wrote_it() {
        let before = "# mine\n[font]\nsize = 14.0 # big\n\n[sidebar]\n# how wide\nwidth = 200\nvisible = true\n\n[theme]\nname = \"nord\"\n";
        assert_eq!(
            after(before, &[WIDTH]),
            before.replacen("width = 200", "width = 300", 1)
        );
    }

    #[test]
    fn a_comment_after_the_value_stays_on_its_line() {
        assert_eq!(
            after("[sidebar]\nwidth = 200 # narrow\n", &[WIDTH]),
            "[sidebar]\nwidth = 300 # narrow\n"
        );
    }

    #[test]
    fn a_key_not_yet_there_goes_at_the_end_of_its_table() {
        let before = "[sidebar]\n# shown\nvisible = true\n\n[theme]\nname = \"nord\"\n";
        assert_eq!(
            after(before, &[WIDTH]),
            "[sidebar]\n# shown\nvisible = true\nwidth = 300\n\n[theme]\nname = \"nord\"\n"
        );
    }

    // Those comments belong to the table above them: a line
    // uncommented there later must still be one of its keys.
    #[test]
    fn a_table_not_yet_there_goes_below_the_files_last_comments() {
        let before = "[font]\nsize = 14.0\n\n[keys]\n# Every action:\n# new_tab = \"cmd+t\"\n";
        let new = after(before, &[WIDTH]);
        assert_eq!(
            new,
            "[font]\nsize = 14.0\n\n[keys]\n# Every action:\n# new_tab = \"cmd+t\"\n\n[sidebar]\nwidth = 300\n"
        );
        let uncommented: Parsed = new
            .replace("# new_tab", "new_tab")
            .parse()
            .unwrap_or_else(|error| panic!("{error}"));
        assert_eq!(
            uncommented["keys"]["new_tab"].as_str(),
            Some("cmd+t"),
            "still under [keys]"
        );
        assert_eq!(uncommented["sidebar"]["width"].as_integer(), Some(300));
    }

    #[test]
    fn a_file_with_nothing_in_it_gets_the_table_and_the_value() {
        assert_eq!(after("", &[WIDTH]), "[sidebar]\nwidth = 300\n");
    }

    #[test]
    fn windows_line_endings_and_a_byte_order_mark_are_kept() {
        let before = "\u{feff}[font]\r\nsize = 14.0\r\n\r\n[sidebar]\r\nwidth = 200\r\n";
        assert_eq!(
            after(before, &[WIDTH]),
            "\u{feff}[font]\r\nsize = 14.0\r\n\r\n[sidebar]\r\nwidth = 300\r\n"
        );
    }

    #[test]
    fn each_kind_of_value_is_written_as_toml_has_it() {
        let changes = [
            Change {
                table: "a",
                key: "flag",
                to: NewValue::Flag(true),
            },
            Change {
                table: "a",
                key: "whole",
                to: NewValue::Whole(-3),
            },
            Change {
                table: "a",
                key: "number",
                to: NewValue::Number(1.5),
            },
            Change {
                table: "a",
                key: "text",
                to: NewValue::Text("say \"hi\"".to_owned()),
            },
        ];
        assert_eq!(
            after("", &changes),
            "[a]\nflag = true\nwhole = -3\nnumber = 1.5\ntext = 'say \"hi\"'\n"
        );
    }

    #[test]
    fn a_value_may_change_its_kind() {
        assert_eq!(
            after("[sidebar]\nwidth = 200.5\n", &[WIDTH]),
            "[sidebar]\nwidth = 300\n"
        );
    }

    #[test]
    fn the_version_line_stays_where_it_was() {
        assert_eq!(
            after("version = 1\n[sidebar]\nwidth = 200\n", &[WIDTH]),
            "version = 1\n[sidebar]\nwidth = 300\n"
        );
    }

    #[test]
    fn a_table_written_on_one_line_is_changed_where_it_stands() {
        assert_eq!(
            after("sidebar = { width = 200, visible = true }\n", &[WIDTH]),
            "sidebar = { width = 300, visible = true }\n"
        );
    }

    #[test]
    fn a_section_that_is_not_a_table_is_refused() {
        let error = refused("sidebar = 3\n", &FORMAT, &[WIDTH]);
        assert!(
            matches!(&error, WriteError::NotATable(table) if table == "sidebar"),
            "{error:?}"
        );
    }

    #[test]
    fn a_key_that_holds_a_table_is_not_replaced() {
        let error = refused("[sidebar.width]\nmost = 3\n", &FORMAT, &[WIDTH]);
        assert!(
            matches!(
                &error,
                WriteError::NotAValue { table, key } if table == "sidebar" && key == "width"
            ),
            "{error:?}"
        );
    }

    #[test]
    fn text_read_would_refuse_is_refused_for_the_same_reason() {
        let not_toml = refused("[sidebar\n", &FORMAT, &[WIDTH]);
        assert!(
            matches!(
                not_toml,
                WriteError::Unread(FileError::NotToml { line: Some(1), .. })
            ),
            "{not_toml:?}"
        );
        let newer = refused("version = 2\n", &FORMAT, &[WIDTH]);
        assert!(
            matches!(
                newer,
                WriteError::Unread(FileError::Newer {
                    version: 2,
                    current: 1
                })
            ),
            "{newer:?}"
        );
    }

    // Its keys may be an older format's: `width` written there could
    // be moved or renamed by the migration that reads the file next.
    #[test]
    fn a_file_in_an_older_format_is_not_changed() {
        let older = refused("[sidebar]\nwidth = 200\n", &SECOND, &[WIDTH]);
        assert!(
            matches!(
                older,
                WriteError::Older {
                    version: 1,
                    current: 2
                }
            ),
            "{older:?}"
        );
        let current = changed("version = 2\n[sidebar]\nwidth = 200\n", &SECOND, &[WIDTH]);
        assert_eq!(
            current.unwrap_or_else(|error| panic!("{error}")),
            "version = 2\n[sidebar]\nwidth = 300\n"
        );
    }

    #[test]
    fn the_change_is_in_the_file_and_nothing_is_left_beside_it() {
        let scratch = Scratch::with_files(
            "write-one",
            &[("config.toml", "[sidebar]\nwidth = 200 # mine\n")],
        );
        let file = scratch.path().join("config.toml");
        set(&file, &FORMAT, &[WIDTH]).unwrap_or_else(|error| panic!("{error}"));
        assert_eq!(text_of(&file), "[sidebar]\nwidth = 300 # mine\n");
        assert_eq!(files_in(scratch.path()), ["config.toml"]);
    }

    #[test]
    fn with_no_file_none_is_made() {
        let scratch = Scratch::new("write-none");
        let error = set(&scratch.path().join("config.toml"), &FORMAT, &[WIDTH]);
        assert!(matches!(error, Err(WriteError::NoFile)), "{error:?}");
        assert_eq!(files_in(scratch.path()), Vec::<String>::new());
    }

    #[test]
    fn a_file_that_is_refused_is_left_exactly_as_it_was() {
        let scratch = Scratch::with_files(
            "write-refused",
            &[
                ("broken.toml", "[sidebar\n"),
                ("flat.toml", "sidebar = 3\n"),
            ],
        );
        for (name, text) in [
            ("broken.toml", "[sidebar\n"),
            ("flat.toml", "sidebar = 3\n"),
        ] {
            let file = scratch.path().join(name);
            assert!(set(&file, &FORMAT, &[WIDTH]).is_err(), "{name}");
            assert_eq!(text_of(&file), text, "{name}");
        }
        assert_eq!(files_in(scratch.path()), ["broken.toml", "flat.toml"]);
    }

    #[test]
    fn a_folder_and_a_file_past_the_formats_size_are_not_written() {
        let scratch = Scratch::with_files("write-odd", &[("big.toml", &"# x\n".repeat(300))]);
        let folder = set(scratch.path(), &FORMAT, &[WIDTH]);
        assert!(
            matches!(folder, Err(WriteError::Unread(FileError::NotAFile))),
            "{folder:?}"
        );
        let big = set(&scratch.path().join("big.toml"), &FORMAT, &[WIDTH]);
        assert!(
            matches!(
                big,
                Err(WriteError::Unread(FileError::TooBig {
                    bytes: 1200,
                    most: 1024
                }))
            ),
            "{big:?}"
        );
    }

    // A settings file linked in from a dotfiles folder stays a link:
    // the file it points at is the one changed, with its permissions.
    #[cfg(unix)]
    #[test]
    fn a_link_stays_a_link_and_the_real_file_keeps_its_permissions() {
        use std::os::unix::fs::PermissionsExt as _;

        let scratch =
            Scratch::with_files("write-link", &[("real.toml", "[sidebar]\nwidth = 200\n")]);
        let real = scratch.path().join("real.toml");
        let link = scratch.path().join("config.toml");
        std::fs::set_permissions(&real, std::fs::Permissions::from_mode(0o600))
            .unwrap_or_else(|error| panic!("{error}"));
        std::os::unix::fs::symlink(&real, &link).unwrap_or_else(|error| panic!("{error}"));

        set(&link, &FORMAT, &[WIDTH]).unwrap_or_else(|error| panic!("{error}"));

        let about_link = std::fs::symlink_metadata(&link).unwrap_or_else(|error| panic!("{error}"));
        assert!(about_link.file_type().is_symlink(), "still a link");
        assert_eq!(text_of(&real), "[sidebar]\nwidth = 300\n");
        let mode = std::fs::metadata(&real)
            .unwrap_or_else(|error| panic!("{error}"))
            .permissions()
            .mode();
        assert_eq!(mode & 0o777, 0o600);
        assert_eq!(files_in(scratch.path()), ["config.toml", "real.toml"]);
    }

    #[cfg(unix)]
    #[test]
    fn a_read_only_file_is_refused_and_left_as_it_was() {
        use std::os::unix::fs::PermissionsExt as _;

        let scratch = Scratch::with_files(
            "write-locked",
            &[("config.toml", "[sidebar]\nwidth = 200\n")],
        );
        let file = scratch.path().join("config.toml");
        std::fs::set_permissions(&file, std::fs::Permissions::from_mode(0o444))
            .unwrap_or_else(|error| panic!("{error}"));
        let error = set(&file, &FORMAT, &[WIDTH]);
        assert!(matches!(error, Err(WriteError::ReadOnly)), "{error:?}");
        assert_eq!(text_of(&file), "[sidebar]\nwidth = 200\n");
        assert_eq!(files_in(scratch.path()), ["config.toml"]);
    }
}
