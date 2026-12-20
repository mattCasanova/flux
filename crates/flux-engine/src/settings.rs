use std::path::Path;

use flux_config::{Config, Loaded};
use flux_keys::Keymap;
use flux_paths::NoFolder;
use flux_theme::{DEFAULT_THEME, Theme, ThemeError, Themes};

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
        Ok(None) => {
            log::info!("no settings file there: Flux runs on its defaults");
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
    use std::path::{Path, PathBuf};

    use flux_config::Config;
    use flux_keys::{Action, Chord, Keymap};
    use flux_paths::NoFolder;
    use flux_testlog::{at, logged};
    use flux_theme::{DEFAULT_THEME, Theme, Themes};
    use log::Level;

    use super::{keymap, read_config, theme};

    const PAPER: &str = "background = \"#fafafa\"\nforeground = \"#111111\"\n";

    // A folder of its own for each test, as the tests run at once.
    fn scratch(test: &str, files: &[(&str, &str)]) -> PathBuf {
        let folder =
            std::env::temp_dir().join(format!("flux-settings-{test}-{}", std::process::id()));
        drop(std::fs::remove_dir_all(&folder));
        std::fs::create_dir_all(&folder).unwrap_or_else(|error| panic!("{error}"));
        for (file, text) in files {
            std::fs::write(folder.join(file), text).unwrap_or_else(|error| panic!("{error}"));
        }
        folder
    }

    fn remove(folder: &Path) {
        std::fs::remove_dir_all(folder).unwrap_or_else(|error| panic!("{error}"));
    }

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
    fn with_no_settings_file_flux_runs_on_its_defaults_and_says_where_it_looked() {
        let folder = scratch("none", &[]);
        let (config, lines) = logged(|| read_config(Ok(&folder)));
        assert_eq!(config, Config::default());
        assert_eq!(
            at(&lines, Level::Info),
            [
                format!("settings: {}", folder.join("config.toml").display()),
                "no settings file there: Flux runs on its defaults".to_owned(),
            ]
        );
        assert_eq!(at(&lines, Level::Warn), Vec::<&str>::new());
        remove(&folder);
    }

    #[test]
    fn a_settings_file_that_is_not_toml_is_a_warning_and_the_defaults_stand_in() {
        let folder = scratch("broken", &[("config.toml", "[window\n")]);
        let (config, lines) = logged(|| read_config(Ok(&folder)));
        assert_eq!(config, Config::default());
        let warned = at(&lines, Level::Warn);
        assert_eq!(warned.len(), 1, "{warned:?}");
        assert!(
            warned[0].starts_with("settings file: not valid TOML (line 1): "),
            "{}",
            warned[0]
        );
        assert!(warned[0].ends_with("; Flux runs on its defaults"));
        remove(&folder);
    }

    #[test]
    fn each_setting_that_cannot_be_used_is_a_warning_and_what_waits_is_listed() {
        let folder = scratch(
            "mixed",
            &[(
                "config.toml",
                "[window]\nwidht = 900\n[font]\nsize = 14.0\n[sidebar]\nwidth = 269\n",
            )],
        );
        let (config, lines) = logged(|| read_config(Ok(&folder)));
        assert_eq!(config.sidebar.width, 269.0);
        assert_eq!(
            at(&lines, Level::Warn),
            ["settings: [window] \"widht\" is not a setting Flux has"]
        );
        assert_eq!(
            at(&lines, Level::Info).last().copied(),
            Some("settings Flux does not use yet: [font] size")
        );
        remove(&folder);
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
        let folder = scratch("hidden", &[("miami.toml", PAPER)]);
        let (miami, lines) = picked(&Themes::with_folder(folder.clone()), Some("miami"));
        assert_eq!(miami, built_in("miami"));
        assert_eq!(
            at(&lines, Level::Warn),
            ["your miami.toml is not used: a built-in theme has its name. Rename it to use it"]
        );
        remove(&folder);
    }

    #[test]
    fn a_persons_theme_with_a_mistake_still_loads_and_the_mistake_is_said() {
        let half = format!("{PAPER}colour = \"#123456\"\n");
        let folder = scratch("half", &[("half.toml", &half)]);
        let (picked, lines) = picked(&Themes::with_folder(folder.clone()), Some("half"));
        assert_eq!(picked.background, flux_types::Color::hex(0xfa_fa_fa));
        assert_eq!(
            at(&lines, Level::Warn),
            ["theme half: `colour` is not a key a theme has"]
        );
        assert_eq!(at(&lines, Level::Info), ["theme: half"]);
        remove(&folder);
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
            ("new_tab".to_owned(), "cmd+t".to_owned()),
            ("nope".to_owned(), "cmd+n".to_owned()),
        ];
        let (_, lines) = logged(|| keymap(&keys));
        assert_eq!(
            at(&lines, Level::Warn),
            ["settings: [keys] unknown action \"nope\"; ignoring"]
        );
        assert_eq!(
            at(&lines, Level::Info),
            ["settings: [keys] new_tab: Flux has no such action yet; kept for when it does"]
        );
    }
}
