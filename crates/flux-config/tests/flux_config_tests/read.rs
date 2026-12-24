use std::error::Error;
use std::path::PathBuf;

use flux_config::{
    Config, CursorStyle, FileError, Font, FontStyle, FontWeight, Loaded, OptionAsAlt,
    create_default, read,
};
use flux_math::{Padding, Size};
use flux_testdir::Scratch;
use log::Level;

// The file a person with no settings file is given, as the crate
// compiles it in.
const DEFAULT_FILE: &str = include_str!("../../default-config.toml");

// What `read` makes of a settings file holding `text`.
fn parse(text: &str) -> Result<Loaded, FileError> {
    let scratch = Scratch::for_this_test(&[("config.toml", text)]);
    read(&scratch.path().join("config.toml")).map(there)
}

fn there(loaded: Option<Loaded>) -> Loaded {
    loaded.unwrap_or_else(|| panic!("no file was read"))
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
    assert_eq!(loaded.config.font, defaults.font);
    assert_eq!(loaded.config.window, defaults.window);
    assert_eq!(loaded.config.sidebar, defaults.sidebar);
    assert_eq!(loaded.config.terminal, defaults.terminal);
    assert_eq!(
        loaded.config.theme.name.as_deref(),
        Some("tokyo-night-storm")
    );
    assert_eq!(loaded.config.keys, []);
    assert!(!loaded.later.contains(&"version".to_owned()));
    assert!(!loaded.later.contains(&"[scrollback] lines".to_owned()));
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
            confirm_quit = "never"
            [theme]
            background = "#24283b"
            red = "#f7768e"
            name = "tokyo-night-neon"
            [sidebar]
            width = 269
            rail = true
            animate = false
            [cursor]
            blink = true
        "##,
    );
    assert_eq!(said(&loaded), Vec::<String>::new());
    let config = loaded.config;
    assert_eq!(config.font.family, "SauceCodePro Nerd Font Mono");
    assert_eq!(config.font.size, 14.0);
    assert_eq!(config.window.title, "Flux — mine");
    assert_eq!(config.window.size, Size::new(1300.0, 900.0));
    assert_eq!(
        config.window.padding,
        Padding::new(4.0, 10.0),
        "the one set, and the other's default"
    );
    assert!(config.sidebar.shown, "not set, so the default");
    assert!(config.sidebar.rail);
    assert!(!config.sidebar.animate);
    assert_eq!(config.sidebar.width, 269.0);
    assert_eq!(config.theme.name.as_deref(), Some("tokyo-night-neon"));
    let mut later = loaded.later;
    later.sort();
    assert_eq!(
        later,
        [
            "[cursor] blink",
            "[theme] background",
            "[theme] red",
            "[window] confirm_quit",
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

// It goes with whichever theme is in use, so it is read with a
// theme named and with none.
#[test]
fn bold_is_bright_is_on_until_the_file_turns_it_off_and_is_no_setting_for_later() {
    let unset = loaded("[theme]\nname = \"nord\"\n");
    assert!(unset.config.theme.bold_is_bright);
    for text in [
        "[theme]\nbold_is_bright = false\n",
        "[theme]\nname = \"nord\"\nbold_is_bright = false\n",
    ] {
        let off = loaded(text);
        assert_eq!(said(&off), Vec::<String>::new());
        assert!(!off.config.theme.bold_is_bright, "{text}");
        assert_eq!(off.later, Vec::<String>::new(), "{text}");
    }
    let wrong = loaded("[theme]\nbold_is_bright = \"yes\"\n");
    assert_eq!(
        said(&wrong),
        ["[theme] bold_is_bright must be true or false"]
    );
    assert!(wrong.config.theme.bold_is_bright, "the default is kept");
}

#[test]
fn the_defaults_are_the_old_flux_s_and_making_them_says_nothing() {
    let (defaults, lines) = flux_testlog::logged(Config::default);
    assert_eq!(lines, []);
    assert_eq!(
        defaults.font,
        Font {
            family: "Menlo".to_owned(),
            size: 14.0,
            weight: FontWeight::Normal,
            style: FontStyle::Normal,
            line_height: 1.2,
        }
    );
    assert_eq!(defaults.window.title, "Flux — 1.21 gigawatts");
    assert_eq!(defaults.window.size, Size::new(1200.0, 800.0));
    assert_eq!(defaults.window.padding, Padding::new(10.0, 10.0));
    assert!(defaults.sidebar.shown);
    assert!(!defaults.sidebar.rail);
    assert!(defaults.sidebar.animate);
    assert_eq!(defaults.sidebar.width, 230.0);
    assert_eq!(defaults.theme.name, None);
    assert!(defaults.theme.bold_is_bright);
    assert_eq!(defaults.cursor.style, CursorStyle::Block);
    assert_eq!(defaults.terminal.option_as_alt, OptionAsAlt::Neither);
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
    assert_eq!(loaded.config.theme.name.as_deref(), Some("nord"));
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

// Each way on its own: a build that read one key for both, or the
// two the wrong way round, would not give these.
#[test]
fn the_padding_is_from_none_to_400_points_each_way_and_refused_outside_that() {
    for (written, kept, refused) in [
        ("0", 0.0, false),
        ("7.5", 7.5, false),
        ("400", 400.0, false),
        ("-0.5", 10.0, true),
        ("400.5", 10.0, true),
        ("nan", 10.0, true),
        ("\"wide\"", 10.0, true),
    ] {
        let across = loaded(&format!("[window]\npadding_horizontal = {written}\n"));
        assert_eq!(
            across.config.window.padding,
            Padding::new(kept, 10.0),
            "{written}"
        );
        assert_eq!(across.problems.len(), usize::from(refused), "{written}");
        let down = loaded(&format!("[window]\npadding_vertical = {written}\n"));
        assert_eq!(
            down.config.window.padding,
            Padding::new(10.0, kept),
            "{written}"
        );
        assert_eq!(down.problems.len(), usize::from(refused), "{written}");
    }
    assert_eq!(
        said(&loaded(
            "[window]\npadding_horizontal = -4\npadding_vertical = true\n"
        )),
        [
            "[window] padding_horizontal = -4 is not between 0 and 400; keeping 10",
            "[window] padding_vertical must be a number",
        ]
    );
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
fn the_terminal_s_font_is_as_the_file_sets_it() {
    let loaded = loaded(
        "[font]\nfamily = \"JetBrains Mono\"\nsize = 11.5\nweight = \"bold\"\n\
         style = \"italic\"\nline_height = 1\n",
    );
    assert_eq!(said(&loaded), Vec::<String>::new());
    assert_eq!(
        loaded.config.font,
        Font {
            family: "JetBrains Mono".to_owned(),
            size: 11.5,
            weight: FontWeight::Bold,
            style: FontStyle::Italic,
            line_height: 1.0,
        }
    );
    assert_eq!(loaded.later, Vec::<String>::new());
}

// The old Flux took `weight = "Bold"` for bold.
#[test]
fn a_weight_and_a_style_read_as_their_values_whatever_their_capitals() {
    for (weight, read_as) in [
        ("normal", FontWeight::Normal),
        ("bold", FontWeight::Bold),
        ("Bold", FontWeight::Bold),
        ("NORMAL", FontWeight::Normal),
    ] {
        let loaded = loaded(&format!("[font]\nweight = \"{weight}\"\n"));
        assert_eq!(loaded.config.font.weight, read_as, "{weight}");
        assert_eq!(loaded.problems, [], "{weight}");
    }
    for (style, read_as) in [
        ("normal", FontStyle::Normal),
        ("italic", FontStyle::Italic),
        ("Italic", FontStyle::Italic),
    ] {
        let loaded = loaded(&format!("[font]\nstyle = \"{style}\"\n"));
        assert_eq!(loaded.config.font.style, read_as, "{style}");
        assert_eq!(loaded.problems, [], "{style}");
    }
}

#[test]
fn a_word_that_is_no_weight_or_style_is_named_with_those_that_are_and_normal_is_kept() {
    let loaded = loaded("[font]\nweight = \"heavy\"\nstyle = \"bold\"\nsize = 12\n");
    assert_eq!(
        said(&loaded),
        [
            "[font] style = \"bold\" is not one of \"normal\", \"italic\"; keeping \"normal\"",
            "[font] weight = \"heavy\" is not one of \"normal\", \"bold\"; keeping \"normal\"",
        ]
    );
    assert_eq!(loaded.config.font.weight, FontWeight::Normal);
    assert_eq!(loaded.config.font.style, FontStyle::Normal);
    assert_eq!(loaded.config.font.size, 12.0, "the rest still applies");
}

#[test]
fn a_word_s_control_characters_are_shown_and_not_sent_to_the_log_as_they_are() {
    let loaded = loaded("[font]\nweight = \"bo\\u001b[2Jld\"\n");
    assert_eq!(
        said(&loaded),
        [
            "[font] weight = \"bo\\u{1b}[2Jld\" is not one of \"normal\", \"bold\"; \
             keeping \"normal\""
        ]
    );
}

#[test]
fn a_weight_that_is_not_text_is_named_and_normal_is_kept() {
    let loaded = loaded("[font]\nweight = 700\nstyle = true\n");
    assert_eq!(
        said(&loaded),
        [
            "[font] style must be text in quotes",
            "[font] weight must be text in quotes",
        ]
    );
    assert_eq!(loaded.config.font, Config::default().font);
}

#[test]
fn the_terminal_s_text_is_from_4_to_200_points_and_refused_outside_that() {
    for (size, kept, refused) in [
        ("4", 4.0, false),
        ("200.0", 200.0, false),
        ("3.9", 14.0, true),
        ("200.5", 14.0, true),
        ("0", 14.0, true),
        ("-14", 14.0, true),
        ("nan", 14.0, true),
    ] {
        let loaded = loaded(&format!("[font]\nsize = {size}\n"));
        assert_eq!(loaded.config.font.size, kept, "{size}");
        assert_eq!(loaded.problems.len(), usize::from(refused), "{size}");
    }
    assert_eq!(
        said(&loaded("[font]\nsize = 0\n")),
        ["[font] size = 0 is not between 4 and 200; keeping 14"]
    );
}

#[test]
fn the_terminal_s_lines_are_from_half_to_four_times_its_text_apart() {
    for (line_height, kept, refused) in [
        ("0.5", 0.5, false),
        ("4", 4.0, false),
        ("0.49", 1.2, true),
        ("4.1", 1.2, true),
        ("-1.2", 1.2, true),
        ("inf", 1.2, true),
    ] {
        let loaded = loaded(&format!("[font]\nline_height = {line_height}\n"));
        assert_eq!(loaded.config.font.line_height, kept, "{line_height}");
        assert_eq!(loaded.problems.len(), usize::from(refused), "{line_height}");
    }
    assert_eq!(
        said(&loaded("[font]\nline_height = 0.49\n")),
        ["[font] line_height = 0.49 is not between 0.5 and 4; keeping 1.2"]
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
