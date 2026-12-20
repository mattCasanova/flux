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

#[cfg(test)]
mod tests {
    use std::error::Error;
    use std::path::{Path, PathBuf};

    use flux_testdir::Scratch;
    use toml::{Table, Value};

    use super::{parse, read};
    use crate::format::Format;

    const FIRST: Format = Format {
        migrations: &[],
        max_bytes: 1024,
    };
    // Made up, to see the migrations run: version 2 renamed `colour`
    // to `color`, and version 3 moved `width` into `[window]`.
    const THIRD: Format = Format {
        migrations: &[rename_colour, move_width],
        max_bytes: 1024,
    };

    fn rename_colour(table: &mut Table) {
        if let Some(colour) = table.remove("colour") {
            table.insert("color".to_owned(), colour);
        }
    }

    fn move_width(table: &mut Table) {
        if let Some(width) = table.remove("width") {
            let mut window = Table::new();
            window.insert("width".to_owned(), width);
            table.insert("window".to_owned(), Value::Table(window));
        }
    }

    fn table(text: &str) -> Table {
        text.parse().unwrap_or_else(|error| panic!("{error}"))
    }

    fn parsed(text: &str, format: &Format) -> Table {
        parse(text, format).unwrap_or_else(|error| panic!("{error}"))
    }

    fn refused(text: &str, format: &Format) -> String {
        match parse(text, format) {
            Ok(table) => panic!("read as {table:?}"),
            Err(error) => error.to_string(),
        }
    }

    #[test]
    fn a_file_with_no_version_is_version_1_and_is_given_as_it_is() {
        let text = "title = \"Flux\"\n[sidebar]\nwidth = 230\n";
        assert_eq!(parsed(text, &FIRST), table(text));
    }

    #[test]
    fn the_version_line_is_taken_out_of_what_is_given() {
        assert_eq!(
            parsed("version = 1\ntitle = \"Flux\"\n", &FIRST),
            table("title = \"Flux\"\n")
        );
    }

    #[test]
    fn a_file_of_the_first_version_runs_every_migration_in_order() {
        let old = "colour = \"red\"\nwidth = 230\n";
        let now = "color = \"red\"\n[window]\nwidth = 230\n";
        assert_eq!(parsed(old, &THIRD), table(now));
        assert_eq!(parsed(&format!("version = 1\n{old}"), &THIRD), table(now));
    }

    // `colour` is left alone: in version 2 it was no longer the
    // color's name, so only the first migration would have renamed it.
    #[test]
    fn a_file_part_way_runs_only_the_migrations_after_its_version() {
        assert_eq!(
            parsed("version = 2\ncolour = \"red\"\nwidth = 230\n", &THIRD),
            table("colour = \"red\"\n[window]\nwidth = 230\n")
        );
    }

    #[test]
    fn a_file_at_the_current_version_runs_none() {
        let text = "colour = \"red\"\nwidth = 230\n";
        assert_eq!(parsed(&format!("version = 3\n{text}"), &THIRD), table(text));
    }

    #[test]
    fn a_file_from_a_newer_flux_is_not_read_at_all() {
        assert_eq!(
            refused("version = 2\ntitle = \"Flux\"\n", &FIRST),
            "version 2, from a newer Flux: this one reads up to version 1"
        );
        assert_eq!(
            refused("version = 9000000000000000000\n", &THIRD),
            "version 9000000000000000000, from a newer Flux: this one reads up to version 3"
        );
    }

    #[test]
    fn a_version_that_is_not_a_whole_number_from_1_up_is_refused_as_written() {
        for (text, written) in [
            ("version = 0\n", "0"),
            ("version = -1\n", "-1"),
            ("version = 1.5\n", "1.5"),
            ("version = \"2\"\n", "\"2\""),
            ("version = true\n", "true"),
            ("version = [1]\n", "a list"),
            ("[version]\nmajor = 1\n", "a table"),
        ] {
            assert_eq!(
                refused(text, &THIRD),
                format!("`version` is {written}: it must be a whole number from 1 up, or left out")
            );
        }
    }

    #[test]
    fn text_that_is_not_toml_says_where_and_keeps_the_reason() {
        let error = parse("title = \"Flux\"\n[window\n", &FIRST).expect_err("not TOML");
        assert_eq!(error.to_string(), "not valid TOML (line 2)");
        assert!(error.source().is_some());
    }

    fn refusal(file: &Path) -> String {
        match read(file, &FIRST) {
            Ok(_) => panic!("{} was read", file.display()),
            Err(error) => error.to_string(),
        }
    }

    #[test]
    fn a_plain_file_is_read_and_migrated() {
        let scratch = Scratch::with_files("file-plain", &[("a.toml", "colour = \"red\"\n")]);
        let read =
            read(&scratch.path().join("a.toml"), &THIRD).unwrap_or_else(|error| panic!("{error}"));
        assert_eq!(read, Some(table("color = \"red\"\n")));
    }

    #[test]
    fn with_no_file_there_is_nothing_to_read() {
        let missing = PathBuf::from("/no/such/folder/a.toml");
        assert!(matches!(read(&missing, &FIRST), Ok(None)));
    }

    #[test]
    fn a_folder_where_the_file_should_be_is_refused() {
        let scratch = Scratch::new("file-folder");
        let file = scratch.path().join("a.toml");
        std::fs::create_dir_all(&file).unwrap_or_else(|error| panic!("{error}"));
        assert_eq!(refusal(&file), "not a plain file");
    }

    // Opening a pipe waits for a writer, so a reader that opened it
    // first would hang this test, not fail it.
    #[cfg(unix)]
    #[test]
    fn a_pipe_where_the_file_should_be_is_refused_without_waiting() {
        let scratch = Scratch::new("file-pipe");
        let file = scratch.path().join("a.toml");
        let made = std::process::Command::new("mkfifo")
            .arg(&file)
            .status()
            .unwrap_or_else(|error| panic!("mkfifo: {error}"));
        assert!(made.success(), "mkfifo: {made}");
        assert_eq!(refusal(&file), "not a plain file");
    }

    #[test]
    fn a_file_past_the_formats_most_is_refused_unread() {
        let scratch = Scratch::with_files("file-big", &[("a.toml", &"#".repeat(1025))]);
        assert_eq!(
            refusal(&scratch.path().join("a.toml")),
            "1025 bytes, far too big: the most is 1024"
        );
    }

    #[test]
    fn a_file_of_just_the_most_is_read() {
        let scratch = Scratch::with_files("file-most", &[("a.toml", &"#".repeat(1024))]);
        let read =
            read(&scratch.path().join("a.toml"), &FIRST).unwrap_or_else(|error| panic!("{error}"));
        assert_eq!(read, Some(Table::new()));
    }
}
