use std::fmt::Display;
use std::path::Path;

use flux_file::{CreateError, FileError};
use flux_math::Size;
use flux_math::num::f32_from_f64;
use toml::{Table, Value};

use crate::config::{Config, Sidebar, Window};
use crate::constants::{
    DEFAULT_FILE, DEFAULT_HEIGHT, DEFAULT_SIDEBAR_SHOWN, DEFAULT_SIDEBAR_WIDTH, DEFAULT_TITLE,
    DEFAULT_WIDTH, FORMAT, HEIGHT, KEYS, LATER, NAME, SIDEBAR, SIDEBAR_WIDTH, THEME, THEME_COLORS,
    TITLE, USED, VISIBLE, WIDTH, WINDOW, WINDOW_SIDE,
};
use crate::error::{Problem, Wanted};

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

#[cfg(test)]
pub(crate) fn parse(text: &str) -> Result<Loaded, FileError> {
    flux_file::parse(text, &FORMAT).map(|table| settings(&table))
}

// Read leniently and reported strictly, as a theme file is: every
// setting that can be used is, and each that cannot is named and left
// at its default, so one mistake never costs the rest of the file.
fn settings(table: &Table) -> Loaded {
    let mut problems = Vec::new();
    let mut later = Vec::new();
    check_names(table, &mut problems, &mut later);
    let theme = text_of(table, THEME, NAME, &mut problems);
    say_colors_unused(table, theme.as_deref());
    let config = Config {
        window: Window {
            title: text_of(table, WINDOW, TITLE, &mut problems)
                .unwrap_or_else(|| DEFAULT_TITLE.to_owned()),
            size: Size::new(
                f32::from(side(table, WIDTH, DEFAULT_WIDTH, &mut problems)),
                f32::from(side(table, HEIGHT, DEFAULT_HEIGHT, &mut problems)),
            ),
        },
        sidebar: Sidebar {
            shown: flag(table, SIDEBAR, VISIBLE, &mut problems).unwrap_or(DEFAULT_SIDEBAR_SHOWN),
            width: sidebar_width(table, &mut problems),
        },
        theme,
        keys: keys(table, &mut problems),
    };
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
            if listed(&USED, section, name) {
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
        .chain(LATER.iter())
        .map(|&(section, _)| section)
        .find(|section| !section.is_empty() && *section == key)
}

fn listed(table: &[(&str, &[&str])], section: &str, key: &str) -> bool {
    table
        .iter()
        .any(|(listed, keys)| *listed == section && keys.contains(&key))
}

fn setting<'a>(table: &'a Table, section: &str, key: &str) -> Option<&'a Value> {
    table.get(section)?.as_table()?.get(key)
}

const fn wrong(section: &'static str, key: &'static str, wanted: Wanted) -> Problem {
    Problem::WrongType {
        section,
        key,
        wanted,
    }
}

fn refused(
    section: &'static str,
    key: &'static str,
    value: impl Display,
    (least, most): (impl Display, impl Display),
    kept: impl Display,
) -> Problem {
    Problem::Refused {
        section,
        key,
        value: value.to_string(),
        least: least.to_string(),
        most: most.to_string(),
        kept: kept.to_string(),
    }
}

fn text_of(
    table: &Table,
    section: &'static str,
    key: &'static str,
    problems: &mut Vec<Problem>,
) -> Option<String> {
    let value = setting(table, section, key)?;
    let Value::String(text) = value else {
        problems.push(wrong(section, key, Wanted::Text));
        return None;
    };
    Some(text.clone())
}

fn flag(
    table: &Table,
    section: &'static str,
    key: &'static str,
    problems: &mut Vec<Problem>,
) -> Option<bool> {
    let value = setting(table, section, key)?;
    let Value::Boolean(flag) = value else {
        problems.push(wrong(section, key, Wanted::TrueOrFalse));
        return None;
    };
    Some(*flag)
}

fn side(table: &Table, key: &'static str, default: u16, problems: &mut Vec<Problem>) -> u16 {
    let Some(value) = setting(table, WINDOW, key) else {
        return default;
    };
    let Value::Integer(whole) = value else {
        problems.push(wrong(WINDOW, key, Wanted::WholeNumber));
        return default;
    };
    let (least, most) = WINDOW_SIDE;
    match u16::try_from(*whole) {
        Ok(side) if (least..=most).contains(&side) => side,
        Ok(_) | Err(_) => {
            problems.push(refused(WINDOW, key, whole, WINDOW_SIDE, default));
            default
        }
    }
}

// Whole or not, as in the old Flux's file (`width = 230`).
fn sidebar_width(table: &Table, problems: &mut Vec<Problem>) -> f32 {
    let Some(value) = setting(table, SIDEBAR, WIDTH) else {
        return DEFAULT_SIDEBAR_WIDTH;
    };
    let (number, written) = match value {
        // One too big for an i32 is far past the most, so refused.
        Value::Integer(whole) => (
            i32::try_from(*whole).map_or(f64::INFINITY, f64::from),
            whole.to_string(),
        ),
        Value::Float(number) => (*number, number.to_string()),
        Value::String(_)
        | Value::Boolean(_)
        | Value::Datetime(_)
        | Value::Array(_)
        | Value::Table(_) => {
            problems.push(wrong(SIDEBAR, WIDTH, Wanted::Number));
            return DEFAULT_SIDEBAR_WIDTH;
        }
    };
    let (least, most) = SIDEBAR_WIDTH;
    // NaN fails both, so it is refused too.
    if number >= f64::from(least) && number <= f64::from(most) {
        return f32_from_f64(number);
    }
    problems.push(refused(
        SIDEBAR,
        WIDTH,
        written,
        SIDEBAR_WIDTH,
        DEFAULT_SIDEBAR_WIDTH,
    ));
    DEFAULT_SIDEBAR_WIDTH
}

fn keys(table: &Table, problems: &mut Vec<Problem>) -> Vec<(String, String)> {
    let Some(value) = table.get(KEYS) else {
        return Vec::new();
    };
    let Value::Table(lines) = value else {
        problems.push(Problem::NotATable(KEYS));
        return Vec::new();
    };
    let mut keys = Vec::new();
    for (action, chord) in lines {
        let Value::String(chord) = chord else {
            problems.push(Problem::ChordNotText(action.clone()));
            continue;
        };
        keys.push((action.clone(), chord.clone()));
    }
    keys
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

#[cfg(test)]
mod tests {
    use std::error::Error;
    use std::path::PathBuf;

    use flux_math::Size;
    use flux_testdir::Scratch;
    use log::Level;

    use super::{Loaded, create_default, parse, read};
    use crate::config::Config;
    use crate::constants::DEFAULT_FILE;

    fn loaded(text: &str) -> Loaded {
        parse(text).unwrap_or_else(|error| panic!("{error}"))
    }

    fn said(loaded: &Loaded) -> Vec<String> {
        let mut said: Vec<String> = loaded.problems.iter().map(ToString::to_string).collect();
        said.sort();
        said
    }

    #[test]
    fn the_old_flux_s_default_file_reads_with_no_problem_and_its_values() {
        let loaded = loaded(DEFAULT_FILE);
        assert_eq!(said(&loaded), Vec::<String>::new());
        let defaults = Config::default();
        assert_eq!(loaded.config.window, defaults.window);
        assert_eq!(loaded.config.sidebar, defaults.sidebar);
        assert_eq!(loaded.config.theme.as_deref(), Some("tokyo-night-storm"));
        assert_eq!(loaded.config.keys, []);
        assert!(!loaded.later.contains(&"version".to_owned()));
        assert!(loaded.later.contains(&"[font] family".to_owned()));
        assert!(loaded.later.contains(&"[accessibility] enabled".to_owned()));
    }

    #[test]
    fn a_file_in_use_today_gives_what_flux_uses_and_lists_the_rest() {
        let loaded = loaded(
            r##"
            [font]
            family = "SauceCodePro Nerd Font Mono"
            size = 14.0
            [window]
            title = "Flux — mine"
            width = 1300
            height = 900
            padding_horizontal = 4
            [theme]
            background = "#24283b"
            red = "#f7768e"
            name = "tokyo-night-neon"
            [sidebar]
            width = 269
            rail = true
            [cursor]
            blink = true
        "##,
        );
        assert_eq!(said(&loaded), Vec::<String>::new());
        let config = loaded.config;
        assert_eq!(config.window.title, "Flux — mine");
        assert_eq!(config.window.size, Size::new(1300.0, 900.0));
        assert!(config.sidebar.shown, "not set, so the default");
        assert_eq!(config.sidebar.width, 269.0);
        assert_eq!(config.theme.as_deref(), Some("tokyo-night-neon"));
        let mut later = loaded.later;
        later.sort();
        assert_eq!(
            later,
            [
                "[cursor] blink",
                "[font] family",
                "[font] size",
                "[sidebar] rail",
                "[theme] background",
                "[theme] red",
                "[window] padding_horizontal",
            ]
        );
    }

    #[test]
    fn colors_left_in_the_theme_section_are_said_unused_when_a_theme_is_named() {
        let (named, lines) =
            flux_testlog::logged(|| parse("[theme]\nname = \"nord\"\nbackground = \"#000000\"\n"));
        assert!(named.is_ok_and(|named| named.problems.is_empty()));
        assert_eq!(
            flux_testlog::at(&lines, Level::Info),
            [
                "[theme] names \"nord\"; the color keys in config.toml are not used. \
                 Move them into a theme file to keep them."
            ]
        );
        for text in [
            "[theme]\nbackground = \"#000000\"\n",
            "[theme]\nname = \"nord\"\n",
        ] {
            let (_, quiet) = flux_testlog::logged(|| parse(text).map(|loaded| loaded.problems));
            assert_eq!(quiet, [], "{text}");
        }
    }

    #[test]
    fn an_empty_file_is_every_default() {
        let loaded = loaded("");
        assert_eq!(loaded.config, Config::default());
        assert_eq!(loaded.problems, []);
        assert_eq!(loaded.later, Vec::<String>::new());
    }

    #[test]
    fn each_mistake_is_named_and_the_rest_still_applies() {
        let loaded = loaded(
            r#"
            widht = 3
            [window]
            widht = 900
            width = "wide"
            height = 50
            title = 7
            [sidebar]
            visible = "yes"
            width = 5000
            [colour]
            x = 1
            [theme]
            name = "nord"
            [keys]
            toggle_sidebar = 5
            close_pane = "cmd+shift+w"
        "#,
        );
        assert_eq!(
            said(&loaded),
            [
                "\"colour\" is not a setting Flux has",
                "\"widht\" is not a setting Flux has",
                "[keys] \"toggle_sidebar\" must be a chord in quotes, like \"cmd+t\"",
                "[sidebar] visible must be true or false",
                "[sidebar] width = 5000 is not between 60 and 2000; keeping 230",
                "[window] \"widht\" is not a setting Flux has",
                "[window] height = 50 is not between 200 and 16000; keeping 800",
                "[window] title must be text in quotes",
                "[window] width must be a whole number",
            ]
        );
        let defaults = Config::default();
        assert_eq!(loaded.config.window, defaults.window);
        assert_eq!(loaded.config.sidebar, defaults.sidebar);
        assert_eq!(loaded.config.theme.as_deref(), Some("nord"));
        assert_eq!(
            loaded.config.keys,
            [("close_pane".to_owned(), "cmd+shift+w".to_owned())]
        );
    }

    #[test]
    fn a_window_side_is_kept_within_its_range_and_refused_outside_it() {
        for (width, kept, refused) in [
            ("200", 200.0, false),
            ("16000", 16000.0, false),
            ("199", 1200.0, true),
            ("16001", 1200.0, true),
            ("-5", 1200.0, true),
            ("9000000000000", 1200.0, true),
        ] {
            let loaded = loaded(&format!("[window]\nwidth = {width}\n"));
            assert_eq!(loaded.config.window.size.width, kept, "{width}");
            assert_eq!(loaded.problems.len(), usize::from(refused), "{width}");
        }
    }

    #[test]
    fn the_sidebar_width_is_kept_within_its_range_and_refused_outside_it() {
        for (width, kept, refused) in [
            ("60", 60.0, false),
            ("230.5", 230.5, false),
            ("2000", 2000.0, false),
            ("59.9", 230.0, true),
            ("2000.5", 230.0, true),
            ("nan", 230.0, true),
            ("inf", 230.0, true),
            ("9000000000000", 230.0, true),
        ] {
            let loaded = loaded(&format!("[sidebar]\nwidth = {width}\n"));
            assert_eq!(loaded.config.sidebar.width, kept, "{width}");
            assert_eq!(loaded.problems.len(), usize::from(refused), "{width}");
        }
        assert_eq!(
            said(&loaded("[sidebar]\nwidth = nan\n")),
            ["[sidebar] width = NaN is not between 60 and 2000; keeping 230"]
        );
    }

    #[test]
    fn a_section_must_be_a_table() {
        assert_eq!(
            said(&loaded("window = 3\nkeys = \"cmd+b\"\n")),
            [
                "`keys` must be a table: write it as [keys]",
                "`window` must be a table: write it as [window]",
            ]
        );
    }

    #[test]
    fn a_file_that_is_not_toml_says_where_and_keeps_the_reason() {
        let error = parse("[window]\nwidth = 1\nwidth = 2\n")
            .map(|_| ())
            .unwrap_err();
        assert_eq!(error.to_string(), "not valid TOML (line 3)");
        let cause = error.source().map_or_else(String::new, ToString::to_string);
        assert!(cause.contains("duplicate key"), "{cause}");
    }

    #[test]
    fn a_plain_file_is_read() {
        let scratch = Scratch::new("config-plain");
        let folder = scratch.path();
        let file = folder.join("config.toml");
        std::fs::write(&file, "[sidebar]\nwidth = 269\n").unwrap_or_else(|error| panic!("{error}"));
        let width = read(&file)
            .unwrap_or_else(|error| panic!("{error}"))
            .map(|loaded| loaded.config.sidebar.width);
        assert_eq!(width, Some(269.0));
    }

    #[test]
    fn a_file_from_a_newer_flux_is_not_read_and_the_error_says_so() {
        let scratch = Scratch::with_files(
            "config-newer",
            &[("config.toml", "version = 2\n[sidebar]\nwidth = 269\n")],
        );
        let refused = read(&scratch.path().join("config.toml"))
            .map(|_| ())
            .unwrap_err();
        assert_eq!(
            refused.to_string(),
            "version 2, from a newer Flux: this one reads up to version 1"
        );
    }

    #[test]
    fn the_version_line_is_neither_a_problem_nor_a_setting_that_waits() {
        let loaded = loaded("version = 1\n[sidebar]\nwidth = 269\n");
        assert_eq!(said(&loaded), Vec::<String>::new());
        assert_eq!(loaded.later, Vec::<String>::new());
        assert!((loaded.config.sidebar.width - 269.0).abs() < f32::EPSILON);
    }

    #[test]
    fn with_no_file_there_is_nothing_to_read() {
        let missing = PathBuf::from("/no/such/folder/config.toml");
        assert!(matches!(read(&missing), Ok(None)));
    }

    #[test]
    fn with_no_file_the_default_one_is_written_as_it_shipped_and_reads_as_the_defaults() {
        let scratch = Scratch::new("config-first-run");
        let file = scratch.path().join("flux").join("config.toml");
        let made = create_default(&file).unwrap_or_else(|error| panic!("{error}"));
        let on_disk = std::fs::read_to_string(&file).unwrap_or_else(|error| panic!("{error}"));
        assert_eq!(on_disk, DEFAULT_FILE);
        assert_eq!(made.problems, []);
        assert_eq!(made.config.window, Config::default().window);
        assert_eq!(made.config.sidebar, Config::default().sidebar);
        let read_back = read(&file).unwrap_or_else(|error| panic!("{error}"));
        assert_eq!(read_back, Some(made));
    }

    #[test]
    fn a_settings_file_that_is_there_is_not_written_over_by_the_default() {
        let scratch = Scratch::with_files("config-not-first-run", &[("config.toml", "# mine\n")]);
        let file = scratch.path().join("config.toml");
        let refused = create_default(&file);
        assert!(
            matches!(refused, Err(flux_file::CreateError::Exists)),
            "{refused:?}"
        );
        let on_disk = std::fs::read_to_string(&file).unwrap_or_else(|error| panic!("{error}"));
        assert_eq!(on_disk, "# mine\n");
    }
}
