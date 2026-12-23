use std::error::Error;
use std::path::PathBuf;

use flux_config::{Config, FileError, Loaded, create_default, read};
use flux_math::Size;
use flux_testdir::Scratch;
use log::Level;

// The file a person with no settings file is given, as the crate
// compiles it in.
const DEFAULT_FILE: &str = include_str!("../../default-config.toml");

// What `read` makes of a settings file holding `text`.
fn parse(text: &str) -> Result<Loaded, FileError> {
    let scratch = Scratch::with_files(&folder_of_this_test(), &[("config.toml", text)]);
    read(&scratch.path().join("config.toml")).map(there)
}

fn there(loaded: Option<Loaded>) -> Loaded {
    loaded.unwrap_or_else(|| panic!("no file was read"))
}

// The test runner names each test's thread for the test, so tests
// running at once each have a folder of their own.
fn folder_of_this_test() -> String {
    let thread = std::thread::current();
    let name = thread
        .name()
        .unwrap_or_else(|| panic!("a test's thread has no name"));
    format!("config-parsed-{}", name.replace("::", "-"))
}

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
fn the_defaults_are_the_old_flux_s_and_making_them_says_nothing() {
    let (defaults, lines) = flux_testlog::logged(Config::default);
    assert_eq!(lines, []);
    assert_eq!(defaults.window.title, "Flux — 1.21 gigawatts");
    assert_eq!(defaults.window.size, Size::new(1200.0, 800.0));
    assert!(defaults.sidebar.shown);
    assert_eq!(defaults.sidebar.width, 230.0);
    assert_eq!(defaults.theme, None);
    assert_eq!(defaults.keys, []);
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
