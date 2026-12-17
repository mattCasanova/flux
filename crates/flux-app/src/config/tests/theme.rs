//! The `[theme]` table: older color keys, named themes, and faults.

use super::*;

/// A config from before themes had names, read with `colors` as the
/// lines of its `[theme]` table.
fn with_colors(colors: &str) -> Result<FluxConfig> {
    let before = r#"
            [font]
            family = "Menlo"
            size = 14.0
            weight = "normal"
            style = "normal"
            line_height = 1.2
            [window]
            title = "t"
            width = 100
            height = 100
            padding_horizontal = 0
            padding_vertical = 0
            [theme]
"#;
    FluxConfig::from_str_for_test(&format!("{before}{colors}"))
}

#[test]
fn pre_theme_config_still_parses_and_resolves_defaults() {
    let config = with_colors(
        r##"
            background = "#24283b"
            foreground = "#c0caf5"
            "##,
    )
    .expect("old-style config must parse");
    // A section the file has not got is as the shipped config has it.
    assert_eq!(config.terminal, shipped().terminal);
    assert_eq!(config.accessibility, shipped().accessibility);
    assert!(config.terminal.osc52_write);
    let theme = config.theme.resolve();
    // Untouched palette slots keep Tokyo Night Storm.
    assert_eq!(
        theme.ansi(1),
        flux_types::Color::from_hex("#f7768e").unwrap()
    );
    assert_eq!(theme.cursor, theme.foreground);
}

#[test]
fn palette_overrides_apply_and_bad_hex_keeps_default() {
    let config = with_colors(
        r##"
            background = "#000000"
            foreground = "#ffffff"
            red = "#ff0000"
            green = "not-a-color"
            "##,
    )
    .unwrap();
    let theme = config.theme.resolve();
    assert_eq!(
        theme.ansi(1),
        flux_types::Color::from_hex("#ff0000").unwrap()
    );
    // Invalid hex warned and kept the built-in green.
    assert_eq!(
        theme.ansi(2),
        flux_types::Color::from_hex("#73daca").unwrap()
    );
    assert_eq!(
        theme.background,
        flux_types::Color::from_hex("#000000").unwrap()
    );
}

#[test]
fn theme_ui_overrides_single_slots_and_derives_the_rest() {
    let toml_str = r##"
            version = 1
            [font]
            family = "Menlo"
            size = 14.0
            weight = "regular"
            style = "regular"
            line_height = 1.2
            [window]
            title = "Flux"
            width = 800
            height = 600
            padding_horizontal = 10.0
            padding_vertical = 10.0
            [theme]
            background = "#101010"
            foreground = "#eeeeee"
            blue = "#3366ff"
            [theme.ui]
            selection = "#ff000080"
            notice_bg = "#222222"
            bogus_key = "#123456"
        "##;
    let config: FluxConfig = toml::from_str(toml_str).expect("parses");
    let theme = config.theme.resolve();
    // Derived: accent follows the overridden blue.
    assert_eq!(
        theme.ui.accent,
        flux_types::Color::from_hex("#3366ff").unwrap()
    );
    // Overridden slot, with alpha from the 8-digit hex.
    let sel = theme.ui.selection;
    assert!((sel.r - 1.0).abs() < 0.01 && sel.g < 0.01);
    assert!((sel.a - 0.5).abs() < 0.01);
    assert_eq!(
        theme.ui.notice_bg,
        flux_types::Color::from_hex("#222222").unwrap()
    );
    // Untouched slot keeps its derived/default value.
    assert_eq!(
        theme.ui.input_text,
        flux_types::Color::from_hex("#eeeeee").unwrap()
    );
}

fn theme_of(toml: &str) -> ThemeConfig {
    #[derive(Deserialize)]
    struct Only {
        theme: ThemeConfig,
    }
    toml::from_str::<Only>(toml).unwrap().theme
}

/// The config Flux writes on a first run names the default theme,
/// and gets the look Flux has always had, with nothing to report.
#[test]
fn the_shipped_config_names_the_default_theme() {
    let config = FluxConfig::from_str_for_test(DEFAULT_CONFIG_TOML).unwrap();
    assert_eq!(
        config.theme.name.as_deref(),
        Some(crate::theme::DEFAULT_THEME)
    );
    assert!(!config.theme.sets_colors());
    let (theme, problems) = config.theme.resolve_with(&crate::theme::Themes::built_in());
    assert_eq!(problems, Vec::<String>::new());
    let default = flux_types::ResolvedTheme::default();
    assert_eq!(theme.background, default.background);
    assert_eq!(theme.ansi, default.ansi);
}

/// A config from before themes had files: no `name`, colors set
/// key by key. It looks exactly as it did.
#[test]
fn colors_in_an_older_config_still_apply() {
    let old = theme_of(
        r##"
            [theme]
            background = "#101010"
            foreground = "#fafafa"
            red = "#ff0000"
            [theme.ui]
            accent = "#00ff00"
            "##,
    );
    assert!(old.sets_colors());
    let (theme, problems) = old.resolve_with(&crate::theme::Themes::built_in());
    assert_eq!(problems, Vec::<String>::new());
    assert_eq!(theme, old.resolve(), "the old rule, untouched");
    assert_eq!(
        theme.background,
        flux_types::Color::from_hex("#101010").unwrap()
    );
    assert_eq!(
        theme.ui.accent,
        flux_types::Color::from_hex("#00ff00").unwrap()
    );
}

/// Once a theme is named, colors come from it alone: color keys
/// left in the config cannot bend it.
#[test]
fn a_named_theme_is_not_bent_by_colors_left_in_the_config() {
    let both = theme_of(
        r##"
            [theme]
            name = "catppuccin-latte"
            background = "#101010"
            red = "#ff0000"
            "##,
    );
    let (theme, problems) = both.resolve_with(&crate::theme::Themes::built_in());
    assert_eq!(problems, Vec::<String>::new());
    let latte = crate::theme::Themes::built_in()
        .load("catppuccin-latte")
        .unwrap()
        .theme;
    assert_eq!(theme, latte);
}

/// A theme that cannot be loaded is said, by name, with the ones
/// there are; Flux starts in the default theme.
#[test]
fn a_theme_that_is_not_there_is_reported_and_the_default_used() {
    let typo = theme_of("[theme]\nname = \"tokio-night\"\n");
    let (theme, problems) = typo.resolve_with(&crate::theme::Themes::built_in());
    assert_eq!(theme, flux_types::ResolvedTheme::default());
    assert_eq!(problems.len(), 1);
    assert!(
        problems[0].starts_with("no theme called \"tokio-night\" (there are: tokyo-night-storm, "),
        "{}",
        problems[0]
    );
}

/// The user's own theme file with a built-in theme's name is not
/// used: the built-in theme is. The screen says so at start-up and at
/// each reload while the file is there, and not once it is renamed.
#[test]
fn a_users_file_a_built_in_name_hides_is_said_at_each_start_and_reload() {
    let dir = std::env::temp_dir().join(format!("flux-hidden-theme-{}", std::process::id()));
    drop(std::fs::remove_dir_all(&dir));
    std::fs::create_dir_all(&dir).unwrap();
    std::fs::write(
        dir.join("miami.toml"),
        "background = \"#fafafa\"\nforeground = \"#111111\"\n",
    )
    .unwrap();
    let themes = crate::theme::Themes::with_dir(dir.clone());
    let config = theme_of("[theme]\nname = \"miami\"\n");
    let built_in = crate::theme::Themes::built_in()
        .load("miami")
        .unwrap()
        .theme;
    let said = "your miami.toml is not used: a built-in theme has its name. Rename it to use it";
    for start_or_reload in ["start", "reload"] {
        let (theme, problems) = config.resolve_with(&themes);
        assert_eq!(theme, built_in, "{start_or_reload}");
        assert_eq!(problems, [said], "{start_or_reload}");
    }

    std::fs::rename(dir.join("miami.toml"), dir.join("miami-own.toml")).unwrap();
    let (theme, problems) = config.resolve_with(&themes);
    assert_eq!(theme, built_in);
    assert_eq!(problems, Vec::<String>::new(), "renamed: nothing is hidden");
    let own = theme_of("[theme]\nname = \"miami-own\"\n");
    let (theme, problems) = own.resolve_with(&themes);
    assert_eq!(problems, Vec::<String>::new());
    assert_eq!(
        theme.background,
        flux_types::Color::from_hex("#fafafa").unwrap()
    );
    std::fs::remove_dir_all(&dir).unwrap();
}
