//! The user's themes folder: loading from it and saving colors into it.

use super::*;

/// Fill `dir` afresh with theme files: two that load, one named
/// as a built-in theme is, and some that must not be offered.
fn write_user_themes(dir: &Path) {
    drop(std::fs::remove_dir_all(dir));
    std::fs::create_dir_all(dir).unwrap();
    let paper = "background = \"#fafafa\"\nforeground = \"#111111\"\n";
    std::fs::write(dir.join("paper.toml"), paper).unwrap();
    std::fs::write(dir.join("tokyo-night.toml"), paper).unwrap();
    std::fs::write(dir.join("notes.txt"), "not a theme").unwrap();
    // Names `load` would refuse are not offered.
    std::fs::write(dir.join("my theme.toml"), paper).unwrap();
    std::fs::write(dir.join("dot.ted.toml"), paper).unwrap();
    std::fs::write(dir.join("Catppuccin-Mocha.toml"), paper).unwrap();
    std::fs::create_dir(dir.join("folder.toml")).unwrap();
    std::fs::write(
        dir.join("huge.toml"),
        "#".repeat(flux_types::num::usize_from_u64(MAX_FILE_BYTES) + 1),
    )
    .unwrap();
    std::fs::write(
        dir.join("broken.toml"),
        "background = \"black\"\nforeground = \"#000000\"\n",
    )
    .unwrap();
}

#[test]
fn user_themes_load_by_file_name_and_cannot_replace_a_built_in_one() {
    let dir = std::env::temp_dir().join(format!("flux-themes-{}", std::process::id()));
    write_user_themes(&dir);
    let themes = Themes::with_dir(dir.clone());

    let mut names: Vec<String> = BUILT_IN.iter().map(|(name, _)| name.to_string()).collect();
    names.extend(["broken", "huge", "paper"].map(String::from));
    assert_eq!(themes.names(), names);
    assert_eq!(
        themes.load("Tokyo-Night").unwrap().theme.background,
        Color::from_hex("#1a1b26").unwrap(),
        "a built-in name in any letter case is the built-in theme"
    );
    assert_eq!(
        themes.load("paper").unwrap().theme.background,
        Color::from_hex("#fafafa").unwrap()
    );
    assert_eq!(
        themes.load("tokyo-night").unwrap().theme.background,
        Color::from_hex("#1a1b26").unwrap(),
        "the built-in one, not the file of the same name"
    );

    // Each message leads with the cause and fits on a line. A name
    // that is no theme is told every one there is: the built-in ones
    // in their order, then the user's by name.
    let missing = format!(
        "no theme called \"missing\" (there are: {})",
        names.join(", ")
    );
    for (name, message) in [
        ("missing", missing.as_str()),
        (
            "../paper",
            "\"../paper\" is not a theme name: use letters, digits, - and _",
        ),
        ("", "\"\" is not a theme name: use letters, digits, - and _"),
        (
            "broken",
            "theme broken: `background`: \"black\" is not a color; \
                 write \"#rrggbb\" or \"#rrggbbaa\"",
        ),
        (
            "huge",
            "theme huge: huge.toml is 262145 bytes, far too big for a theme",
        ),
    ] {
        assert_eq!(format!("{:#}", themes.load(name).unwrap_err()), message);
    }
    std::fs::remove_dir_all(&dir).unwrap();
}

/// A theme file with a background no built-in theme has.
const PAPER: &str = "background = \"#fafafa\"\nforeground = \"#111111\"\n";

/// A scratch themes folder holding `files`, each a theme on `PAPER`,
/// and the warning that names its `miami.toml`.
fn hiding(tag: &str, files: &[&str]) -> (PathBuf, String) {
    let dir = scratch(tag);
    for file in files {
        std::fs::write(dir.join(file), PAPER).unwrap();
    }
    let said = format!(
        "{} is not used: the built-in theme miami has its name. \
         Rename the file (miami-own.toml, say) and name that in [theme] to use it",
        dir.join("miami.toml").display()
    );
    (dir, said)
}

/// What `work` returns, and the warnings it logged.
fn warned<T>(work: impl FnOnce() -> T) -> (T, Vec<String>) {
    let (out, log) = flux_testlog::logged(work);
    let warnings = flux_testlog::at(&log, log::Level::Warn);
    (out, warnings.into_iter().map(String::from).collect())
}

/// Whether `loaded` is the built-in theme and not a `PAPER` file.
fn built_in_one(loaded: &Loaded) -> bool {
    !same(loaded.theme.background, Color::from_hex("#fafafa").unwrap())
}

/// A file of the user's with a built-in theme's name is not listed
/// and not loaded, and the log says so: once in a run, however often
/// the folder is listed, and not again when the name is loaded.
#[test]
fn a_users_file_a_built_in_name_hides_is_named_once_in_the_log() {
    let (dir, said) = hiding("listed", &["miami.toml", "mine.toml"]);
    let themes = Themes::with_dir(dir.clone());

    let (names, warnings) = warned(|| themes.names());
    let mut want: Vec<String> = BUILT_IN.iter().map(|(name, _)| name.to_string()).collect();
    want.push("mine".into());
    assert_eq!(names, want, "mine is listed; miami once, the built-in one");
    assert_eq!(warnings, [said]);
    let (miami, warnings) = warned(|| themes.load("miami").unwrap());
    assert!(built_in_one(&miami));
    assert_eq!(warnings, Vec::<String>::new(), "said already");
    assert!(!built_in_one(&themes.load("mine").unwrap()));

    let (again, warnings) = warned(|| themes.names());
    assert_eq!(again, want);
    assert_eq!(warnings, Vec::<String>::new());
    std::fs::remove_dir_all(&dir).unwrap();
}

/// `hidden_file` finds a file of the user's that a built-in name
/// hides, whatever the name's letter case, as often as asked: the
/// config's theme says it at each start and reload. It logs nothing
/// itself, and neither does loading the name; the folder's listing
/// then does not log it either, as it has been said. A file with no
/// built-in name, or no file, hides nothing.
#[test]
fn a_file_a_built_in_name_hides_is_found_without_a_word_in_the_log() {
    let (dir, _) = hiding("loaded", &["miami.toml", "mine.toml"]);
    let themes = Themes::with_dir(dir.clone());
    let (miami, warnings) = warned(|| themes.load("miami").unwrap());
    assert!(built_in_one(&miami));
    assert_eq!(warnings, Vec::<String>::new(), "loading says nothing");
    let (hidden, warnings) = warned(|| themes.hidden_file("miami"));
    assert_eq!(hidden.as_deref(), Some("miami.toml"));
    assert_eq!(warnings, Vec::<String>::new(), "the caller says it");
    assert_eq!(themes.hidden_file("Miami").as_deref(), Some("miami.toml"));
    assert_eq!(themes.hidden_file("mine"), None, "no built-in has its name");
    let (names, warnings) = warned(|| themes.names());
    assert_eq!(names.len(), BUILT_IN.len() + 1, "miami.toml is not listed");
    assert_eq!(warnings, Vec::<String>::new(), "said already");
    std::fs::remove_dir_all(&dir).unwrap();

    let (dir, _) = hiding("unhidden", &["mine.toml"]);
    for themes in [Themes::with_dir(dir.clone()), Themes::built_in()] {
        assert_eq!(themes.hidden_file("miami"), None, "no file is hidden");
    }
    std::fs::remove_dir_all(&dir).unwrap();
}

// ---- setting a color ----

fn scratch(name: &str) -> PathBuf {
    let dir = std::env::temp_dir().join(format!("flux-theme-{name}-{}", std::process::id()));
    drop(std::fs::remove_dir_all(&dir));
    std::fs::create_dir_all(&dir).unwrap();
    dir
}

#[test]
fn slots_cover_the_base_colors_and_every_chrome_color() {
    let slots = Slot::all();
    assert_eq!(slots.len(), 3 + 16 + UiColors::NAMES.len());
    assert_eq!(slots[0], Slot::Base("background"));
    assert_eq!(Slot::Ui("tab_focused_bg").label(), "Tab focused bg");
    let theme = Themes::built_in().load("catppuccin-mocha").unwrap().theme;
    // Every slot can be read, and reads the theme's own color.
    for slot in slots {
        assert!(slot.color_in(&theme).is_some(), "{}", slot.key());
    }
    assert_eq!(
        Slot::Base("red").color_in(&theme).unwrap().to_hex(),
        "#f38ba8"
    );
    assert_eq!(
        Slot::Ui("cursor_text").color_in(&theme).unwrap().to_hex(),
        "#1e1e2e"
    );
}

/// A built-in theme is not changed: the color goes into a copy
/// with a name of its own, which loads as the built-in theme with
/// that one color different.
#[test]
fn a_color_set_on_a_built_in_theme_goes_into_a_copy() {
    let dir = scratch("copy");
    let themes = Themes::with_dir(dir.clone());
    let shipped = themes.load("catppuccin-mocha").unwrap();
    let pink = Color::from_hex("#ff00aa").unwrap();
    let name = themes
        .set_color(
            Some("catppuccin-mocha"),
            &shipped.theme,
            Slot::Base("red"),
            pink,
        )
        .unwrap();
    assert_eq!(name, "catppuccin-mocha-custom");
    let copy = themes.load(&name).unwrap();
    assert_eq!(copy.title, "Catppuccin Mocha (custom)");
    assert!(copy.problems.is_empty(), "{:?}", copy.problems);
    assert_eq!(copy.theme.ansi[1], pink);
    assert_eq!(copy.theme.background, shipped.theme.background);
    assert_eq!(copy.theme.ansi[2], shipped.theme.ansi[2]);
    // The built-in one is as it was.
    assert_eq!(themes.load("catppuccin-mocha").unwrap(), shipped);

    // A second copy of the same theme does not land on the first.
    let again = themes
        .set_color(
            Some("catppuccin-mocha"),
            &shipped.theme,
            Slot::Base("green"),
            pink,
        )
        .unwrap();
    assert_eq!(again, "catppuccin-mocha-custom-2");
    assert_eq!(
        themes.load(&name).unwrap().theme.ansi[1],
        pink,
        "the first is untouched"
    );
    std::fs::remove_dir_all(dir).unwrap();
}

/// The user's own theme is changed in its file: the one value,
/// with every comment and every other line as it was. A chrome
/// color the file did not set gets a `[ui]` table.
#[test]
fn a_color_set_on_the_users_theme_changes_its_file_in_place() {
    let dir = scratch("own");
    let text =
        "# my theme\nname = \"Mine\"\nbackground = \"#101010\" # dark\nforeground = \"#eeeeee\"\n";
    std::fs::write(dir.join("mine.toml"), text).unwrap();
    let themes = Themes::with_dir(dir.clone());
    let before = themes.load("mine").unwrap().theme;
    let blue = Color::from_hex("#0000ff").unwrap();
    let name = themes
        .set_color(Some("mine"), &before, Slot::Base("background"), blue)
        .unwrap();
    assert_eq!(name, "mine");
    assert_eq!(
        std::fs::read_to_string(dir.join("mine.toml")).unwrap(),
        text.replace("#101010", "#0000ff")
    );
    themes
        .set_color(Some("mine"), &before, Slot::Ui("accent"), blue)
        .unwrap();
    let after = std::fs::read_to_string(dir.join("mine.toml")).unwrap();
    assert!(
        after.starts_with(&text.replace("#101010", "#0000ff")),
        "{after}"
    );
    assert!(after.contains("[ui]\naccent = \"#0000ff\""), "{after}");
    assert_eq!(themes.load("mine").unwrap().theme.ui.accent, blue);
    std::fs::remove_dir_all(dir).unwrap();
}

/// With no theme named, the colors in force are written out as a
/// theme called `custom`, with the one color changed and every
/// other color — the chrome's and the block header's too — exactly
/// as it was on screen.
#[test]
fn a_color_set_with_no_theme_named_writes_every_color_out() {
    let dir = scratch("legacy");
    let themes = Themes::with_dir(dir.clone());
    // As a config with its own colors resolves: chrome worked
    // out the old way, a block header and a chrome color set.
    let mut in_force = ResolvedTheme {
        block_header: Color::from_hex("#ff0000").unwrap(),
        ..ResolvedTheme::default()
    };
    in_force.ui.accent = Color::from_hex("#112233").unwrap();
    let white = Color::from_hex("#ffffff").unwrap();
    let name = themes
        .set_color(None, &in_force, Slot::Base("cursor"), white)
        .unwrap();
    assert_eq!(name, "custom");
    let written = themes.load("custom").unwrap();
    assert!(written.problems.is_empty(), "{:?}", written.problems);
    assert_eq!(written.theme.cursor, white);
    for slot in Slot::all() {
        if slot != Slot::Base("cursor") {
            assert_eq!(
                slot.color_in(&written.theme).unwrap().to_hex(),
                slot.color_in(&in_force).unwrap().to_hex(),
                "{}",
                slot.key()
            );
        }
    }
    assert_eq!(written.theme.block_header.to_hex(), "#ff0000");
    std::fs::remove_dir_all(dir).unwrap();
}

/// The user's theme file is handled with the config's care: a
/// linked file stays a link and the real file takes the change,
/// a read-only file is refused, and a key that holds a table is
/// not replaced.
#[cfg(unix)]
#[test]
fn a_users_theme_file_is_changed_with_care() {
    use std::os::unix::fs::PermissionsExt;
    let dir = scratch("care");
    let real = scratch("care-dotfiles").join("mine.toml");
    let text = "background = \"#101010\"\r\nforeground = \"#eeeeee\"\r\n";
    std::fs::write(&real, text).unwrap();
    std::os::unix::fs::symlink(&real, dir.join("mine.toml")).unwrap();
    let themes = Themes::with_dir(dir.clone());
    let theme = themes.load("mine").unwrap().theme;
    let blue = Color::from_hex("#0000ff").unwrap();
    themes
        .set_color(Some("mine"), &theme, Slot::Base("foreground"), blue)
        .unwrap();
    assert!(
        std::fs::symlink_metadata(dir.join("mine.toml"))
            .unwrap()
            .file_type()
            .is_symlink(),
        "still a link"
    );
    assert_eq!(
        std::fs::read_to_string(&real).unwrap(),
        text.replace("#eeeeee", "#0000ff"),
        "the real file changed, line endings kept"
    );

    std::fs::write(
        &real,
        "background = \"#101010\"\nforeground = \"#eeeeee\"\n[red]\nx = 1\n",
    )
    .unwrap();
    let error = themes
        .set_color(Some("mine"), &theme, Slot::Base("red"), blue)
        .unwrap_err();
    assert!(format!("{error:#}").contains("is a table"), "{error:#}");

    std::fs::write(&real, text).unwrap();
    std::fs::set_permissions(&real, std::fs::Permissions::from_mode(0o444)).unwrap();
    let error = themes
        .set_color(Some("mine"), &theme, Slot::Base("background"), blue)
        .unwrap_err();
    assert!(format!("{error:#}").contains("read-only"), "{error:#}");
    assert_eq!(std::fs::read_to_string(&real).unwrap(), text);
    std::fs::set_permissions(&real, std::fs::Permissions::from_mode(0o644)).unwrap();
    std::fs::remove_dir_all(dir).unwrap();
    std::fs::remove_dir_all(real.parent().unwrap()).unwrap();
}

#[test]
fn a_color_cannot_be_saved_without_a_themes_folder() {
    let theme = ResolvedTheme::default();
    let error = Themes::built_in()
        .set_color(Some("tokyo-night"), &theme, Slot::Base("red"), theme.cursor)
        .unwrap_err();
    assert!(
        format!("{error:#}").contains("no themes folder"),
        "{error:#}"
    );
}
