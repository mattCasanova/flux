use std::path::Path;

use flux_config::{Config, CreateError, Loaded, SettingsFile, WriteError, Written};
use flux_keys::Keymap;
use flux_paths::NoFolder;
use flux_theme::{DEFAULT_THEME, Theme, ThemeError, Themes};

use crate::saved::Settings;

// What the person set, read once at start. No setting stops Flux: one
// that cannot be used is said in the log, and its default stands in.
pub(crate) fn read_config(folder: Result<&Path, &NoFolder>) -> Config {
    let folder = match folder {
        Ok(folder) => folder,
        Err(error) => {
            log::warn!("{error}: no settings file is read");
            return Config::default();
        }
    };
    let file = flux_config::file_in(folder);
    log::info!("settings: {}", file.display());
    match flux_config::read(&file) {
        Ok(Some(loaded)) => {
            say(&loaded);
            loaded.config
        }
        Ok(None) => first_start(&file),
        Err(error) => {
            log::warn!(
                "settings file: {}; Flux runs on its defaults",
                flux_log::chain(&error)
            );
            Config::default()
        }
    }
}

// The old Flux's: with no settings file, its default one is written,
// for the person to change and for Flux to save in.
fn first_start(file: &Path) -> Config {
    match flux_config::create_default(file) {
        Ok(loaded) => {
            log::info!("no settings file was there: made one with Flux's defaults");
            say(&loaded);
            loaded.config
        }
        // Another Flux, starting at the same moment, made it between
        // the look and the write: it is the settings file now.
        Err(CreateError::Exists) => made_meanwhile(file),
        Err(error) => {
            log::warn!(
                "no settings file is there, and none could be made: {}; Flux runs on its defaults",
                flux_log::chain(&error)
            );
            Config::default()
        }
    }
}

fn made_meanwhile(file: &Path) -> Config {
    match flux_config::read(file) {
        Ok(Some(loaded)) => {
            say(&loaded);
            loaded.config
        }
        Ok(None) => {
            log::warn!("a settings file was there and is gone again: Flux runs on its defaults");
            Config::default()
        }
        Err(error) => {
            log::warn!(
                "settings file: {}; Flux runs on its defaults",
                flux_log::chain(&error)
            );
            Config::default()
        }
    }
}

// The settings file, to save in. None, said in the log, where there
// is none to save in: what the person changes in the window then
// holds until Flux closes.
pub(crate) fn file_to_save_in(folder: Option<&Path>) -> Option<Box<dyn Settings>> {
    let Some(folder) = folder else {
        log::info!("no settings folder: nothing changed in the window is saved");
        return None;
    };
    match SettingsFile::open(flux_config::file_in(folder), |written| {
        say_written(&written);
    }) {
        Ok(settings) => Some(Box::new(settings)),
        Err(error) => {
            log::error!(
                "nothing changed in the window is saved, the thread that writes the settings file did not start: {error}"
            );
            None
        }
    }
}

// On the thread that writes the file.
fn say_written(written: &Written) {
    say_saved(&written.changes_listed(), &written.file, &written.result);
}

// Flux makes no settings file of its own accord, so one that is not
// there is no error.
fn say_saved(changes: &str, file: &Path, result: &Result<(), WriteError>) {
    let file = file.display();
    match result {
        Ok(()) => log::info!("saved {changes} in {file}"),
        Err(WriteError::NoFile) => {
            log::info!("{changes} is not saved, there is no {file}: it holds until Flux closes");
        }
        Err(error) => log::error!(
            "{changes} is not saved in {file}: {}. It holds until Flux closes",
            flux_log::chain(error)
        ),
    }
}

fn say(loaded: &Loaded) {
    for problem in &loaded.problems {
        log::warn!("settings: {problem}");
    }
    if !loaded.later.is_empty() {
        log::info!(
            "settings Flux does not use yet: {}",
            loaded.later.join(", ")
        );
    }
}

pub(crate) fn themes(folder: Option<&Path>) -> Themes {
    folder.map_or_else(Themes::built_in, |folder| {
        Themes::with_folder(flux_config::themes_in(folder))
    })
}

// A theme that cannot be used is said, and the default stands in. Only
// a built-in default that does not load, a bug, stops Flux.
pub(crate) fn theme(themes: &Themes, name: Option<&str>) -> Result<Theme, ThemeError> {
    let name = name.unwrap_or(DEFAULT_THEME);
    match themes.load(name) {
        Ok(loaded) => {
            for problem in &loaded.problems {
                log::warn!("theme {name}: {problem}");
            }
            if let Some(file) = themes.hidden_file(name) {
                log::warn!(
                    "your {file} is not used: a built-in theme has its name. Rename it to use it"
                );
            }
            log::info!("theme: {}", loaded.title);
            Ok(loaded.theme)
        }
        Err(error) => {
            log::warn!("{}; using {DEFAULT_THEME}", flux_log::chain(&error));
            Ok(Themes::built_in().load(DEFAULT_THEME)?.theme)
        }
    }
}

// A line naming an action Flux will have is no mistake, so it goes to
// the log quietly.
pub(crate) fn keymap(keys: &[(String, String)]) -> Keymap {
    let (keymap, problems) = Keymap::defaults().with_overrides(keys);
    for problem in &problems {
        if problem.is_mistake() {
            log::warn!("settings: {problem}");
        } else {
            log::info!("settings: {problem}");
        }
    }
    keymap
}

#[cfg(test)]
mod tests {
    use std::path::Path;

    use flux_config::{Config, FileError, WriteError};
    use flux_keys::{Action, Chord, Keymap};
    use flux_paths::NoFolder;
    use flux_testdir::Scratch;
    use flux_testlog::{at, logged};
    use flux_theme::{DEFAULT_THEME, Theme, Themes};
    use log::Level;

    use super::{file_to_save_in, keymap, read_config, say_saved, theme};

    const PAPER: &str = "background = \"#fafafa\"\nforeground = \"#111111\"\n";

    fn built_in(name: &str) -> Theme {
        Themes::built_in()
            .load(name)
            .unwrap_or_else(|error| panic!("{error}"))
            .theme
    }

    fn picked(themes: &Themes, name: Option<&str>) -> (Theme, Vec<(Level, String)>) {
        logged(|| theme(themes, name).unwrap_or_else(|error| panic!("{error}")))
    }

    #[test]
    fn with_no_settings_folder_no_settings_are_read_and_the_log_says_why() {
        let none = NoFolder {
            holds: "settings",
            variable: "XDG_CONFIG_HOME",
        };
        let (config, lines) = logged(|| read_config(Err(&none)));
        assert_eq!(config, Config::default());
        assert_eq!(
            at(&lines, Level::Warn),
            [
                "no settings folder: neither XDG_CONFIG_HOME nor HOME names one: \
              no settings file is read"
            ]
        );
    }

    #[test]
    fn with_no_settings_file_the_default_one_is_made_and_the_log_says_so() {
        let scratch = Scratch::with_files("settings-none", &[]);
        let folder = scratch.path().join("flux");
        let (config, lines) = logged(|| read_config(Ok(&folder)));
        assert_eq!(config.window, Config::default().window);
        assert_eq!(config.sidebar, Config::default().sidebar);
        assert_eq!(config.theme.as_deref(), Some(DEFAULT_THEME));
        let said = at(&lines, Level::Info);
        assert_eq!(
            said[..2],
            [
                format!("settings: {}", folder.join("config.toml").display()).as_str(),
                "no settings file was there: made one with Flux's defaults",
            ]
        );
        assert_eq!(at(&lines, Level::Warn), Vec::<&str>::new());

        let made = std::fs::read_to_string(folder.join("config.toml"))
            .unwrap_or_else(|error| panic!("{error}"));
        assert!(made.starts_with("# Flux Terminal Configuration"), "{made}");
        let (again, second) = logged(|| read_config(Ok(&folder)));
        assert_eq!(again, config, "the file made reads as it was given");
        assert!(
            !at(&second, Level::Info)
                .contains(&"no settings file was there: made one with Flux's defaults")
        );
    }

    #[cfg(unix)]
    #[test]
    fn a_settings_file_that_cannot_be_made_is_a_warning_and_the_defaults_stand_in() {
        use std::os::unix::fs::PermissionsExt as _;

        let scratch = Scratch::new("settings-locked");
        let folder = scratch.path();
        let lock = |mode| {
            std::fs::set_permissions(folder, std::fs::Permissions::from_mode(mode))
                .unwrap_or_else(|error| panic!("{error}"));
        };
        lock(0o555);
        let (config, lines) = logged(|| read_config(Ok(folder)));
        lock(0o755);
        assert_eq!(config, Config::default());
        let warned = at(&lines, Level::Warn);
        assert_eq!(warned.len(), 1, "{warned:?}");
        assert!(
            warned[0].starts_with(
                "no settings file is there, and none could be made: the file could not be written: "
            ),
            "{warned:?}"
        );
        assert!(
            warned[0].ends_with("; Flux runs on its defaults"),
            "{warned:?}"
        );
        assert!(!folder.join("config.toml").exists());
    }

    #[test]
    fn a_settings_file_from_a_newer_flux_is_a_warning_and_the_defaults_stand_in() {
        let newer = "version = 2\n[sidebar]\nwidth = 269\n";
        let scratch = Scratch::with_files("settings-newer", &[("config.toml", newer)]);
        let (config, lines) = logged(|| read_config(Ok(scratch.path())));
        assert_eq!(config, Config::default(), "no part of it is used");
        assert_eq!(
            at(&lines, Level::Warn),
            [
                "settings file: version 2, from a newer Flux: this one reads up to version 1; \
              Flux runs on its defaults"
            ]
        );
        let left = std::fs::read_to_string(scratch.path().join("config.toml"));
        assert_eq!(left.ok().as_deref(), Some(newer), "the file is untouched");
    }

    #[test]
    fn a_settings_file_that_is_not_toml_is_a_warning_and_the_defaults_stand_in() {
        let scratch = Scratch::with_files("settings-broken", &[("config.toml", "[window\n")]);
        let folder = scratch.path();
        let (config, lines) = logged(|| read_config(Ok(folder)));
        assert_eq!(config, Config::default());
        let warned = at(&lines, Level::Warn);
        assert_eq!(warned.len(), 1, "{warned:?}");
        assert!(
            warned[0].starts_with("settings file: not valid TOML (line 1): "),
            "{}",
            warned[0]
        );
        assert!(warned[0].ends_with("; Flux runs on its defaults"));
    }

    #[test]
    fn each_setting_that_cannot_be_used_is_a_warning_and_what_waits_is_listed() {
        let scratch = Scratch::with_files(
            "settings-mixed",
            &[(
                "config.toml",
                "[window]\nwidht = 900\n[font]\nsize = 14.0\n[sidebar]\nwidth = 269\n",
            )],
        );
        let folder = scratch.path();
        let (config, lines) = logged(|| read_config(Ok(folder)));
        assert_eq!(config.sidebar.width, 269.0);
        assert_eq!(
            at(&lines, Level::Warn),
            ["settings: [window] \"widht\" is not a setting Flux has"]
        );
        assert_eq!(
            at(&lines, Level::Info).last().copied(),
            Some("settings Flux does not use yet: [font] size")
        );
    }

    #[test]
    fn the_theme_the_settings_name_is_the_one_used_and_the_log_names_it() {
        let (picked, lines) = picked(&Themes::built_in(), Some("nord"));
        assert_eq!(picked, built_in("nord"));
        assert_eq!(at(&lines, Level::Info), ["theme: Nord"]);
        assert_eq!(at(&lines, Level::Warn), Vec::<&str>::new());
    }

    #[test]
    fn with_no_theme_named_flux_uses_the_default() {
        let (picked, _) = picked(&Themes::built_in(), None);
        assert_eq!(picked, built_in(DEFAULT_THEME));
    }

    #[test]
    fn a_theme_that_cannot_be_loaded_is_a_warning_and_gives_way_to_the_default() {
        let themes = Themes::built_in();
        let (missing, lines) = picked(&themes, Some("no-such-theme"));
        assert_eq!(missing, built_in(DEFAULT_THEME));
        let warned = at(&lines, Level::Warn);
        assert_eq!(warned.len(), 1, "{warned:?}");
        assert!(warned[0].starts_with("no theme called \"no-such-theme\" (there are: "));
        assert!(warned[0].ends_with("); using tokyo-night-storm"));

        let (escape, escape_lines) = picked(&themes, Some("../escape"));
        assert_eq!(escape, built_in(DEFAULT_THEME));
        assert_eq!(
            at(&escape_lines, Level::Warn),
            [
                "\"../escape\" is not a theme name: use letters, digits, - and _; using tokyo-night-storm"
            ]
        );
    }

    #[test]
    fn a_persons_file_a_built_in_name_hides_is_said_at_start() {
        let scratch = Scratch::with_files("settings-hidden", &[("miami.toml", PAPER)]);
        let folder = scratch.path();
        let (miami, lines) = picked(&Themes::with_folder(folder.to_path_buf()), Some("miami"));
        assert_eq!(miami, built_in("miami"));
        assert_eq!(
            at(&lines, Level::Warn),
            ["your miami.toml is not used: a built-in theme has its name. Rename it to use it"]
        );
    }

    #[test]
    fn a_persons_theme_with_a_mistake_still_loads_and_the_mistake_is_said() {
        let half = format!("{PAPER}colour = \"#123456\"\n");
        let scratch = Scratch::with_files("settings-half", &[("half.toml", &half)]);
        let folder = scratch.path();
        let (picked, lines) = picked(&Themes::with_folder(folder.to_path_buf()), Some("half"));
        assert_eq!(picked.background, flux_color::Color::hex(0xfa_fa_fa));
        assert_eq!(
            at(&lines, Level::Warn),
            ["theme half: `colour` is not a key a theme has"]
        );
        assert_eq!(at(&lines, Level::Info), ["theme: half"]);
    }

    #[test]
    fn keys_set_in_the_settings_rebind_their_actions() {
        let keys = [("toggle_sidebar".to_owned(), "ctrl+alt+s".to_owned())];
        let chord = Chord::parse("ctrl+alt+s").unwrap_or_else(|error| panic!("{error}"));
        assert_eq!(keymap(&keys).chord_for(Action::ToggleSidebar), Some(chord));
        assert_eq!(keymap(&[]), Keymap::defaults());
    }

    #[test]
    fn a_key_line_that_is_wrong_is_a_warning_and_one_that_waits_is_not() {
        let keys = [
            ("new_group".to_owned(), "cmd+g".to_owned()),
            ("nope".to_owned(), "cmd+n".to_owned()),
        ];
        let (_, lines) = logged(|| keymap(&keys));
        assert_eq!(
            at(&lines, Level::Warn),
            ["settings: [keys] unknown action \"nope\"; ignoring"]
        );
        assert_eq!(
            at(&lines, Level::Info),
            ["settings: [keys] new_group: Flux has no such action yet; kept for when it does"]
        );
    }

    const WIDTH: &str = "[sidebar] width = 300";

    fn said_of(result: &Result<(), WriteError>) -> Vec<(Level, String)> {
        let ((), said) = logged(|| say_saved(WIDTH, Path::new("/etc/flux/config.toml"), result));
        said
    }

    #[test]
    fn a_setting_saved_is_said_with_its_file() {
        let said = said_of(&Ok(()));
        assert_eq!(
            at(&said, Level::Info),
            ["saved [sidebar] width = 300 in /etc/flux/config.toml"]
        );
    }

    #[test]
    fn a_setting_with_no_file_to_go_in_is_said_and_is_no_error() {
        let said = said_of(&Err(WriteError::NoFile));
        assert_eq!(
            at(&said, Level::Info),
            [
                "[sidebar] width = 300 is not saved, there is no /etc/flux/config.toml: it holds until Flux closes"
            ]
        );
        assert_eq!(at(&said, Level::Error), Vec::<&str>::new());
    }

    #[test]
    fn a_setting_that_could_not_be_saved_is_an_error_with_each_cause() {
        let said = said_of(&Err(WriteError::Unread(FileError::NotAFile)));
        assert_eq!(
            at(&said, Level::Error),
            [
                "[sidebar] width = 300 is not saved in /etc/flux/config.toml: the file as it stands cannot be used: not a plain file. It holds until Flux closes"
            ]
        );
    }

    #[test]
    fn with_no_settings_folder_there_is_no_file_to_save_in_and_the_log_says_so() {
        let (settings, said) = logged(|| file_to_save_in(None));
        assert!(settings.is_none());
        assert_eq!(
            at(&said, Level::Info),
            ["no settings folder: nothing changed in the window is saved"]
        );
    }

    #[test]
    fn a_settings_folder_gives_a_file_to_save_in_whether_or_not_the_file_is_there() {
        let scratch = Scratch::new("settings-to-save-in");
        assert!(file_to_save_in(Some(scratch.path())).is_some());
        assert!(
            !scratch.path().join("config.toml").exists(),
            "reading at start makes the file; this does not"
        );
    }
}
