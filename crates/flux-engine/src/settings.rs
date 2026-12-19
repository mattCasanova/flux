use std::path::Path;

use flux_config::{Config, Loaded};
use flux_keys::Keymap;
use flux_theme::{DEFAULT_THEME, Theme, ThemeError, Themes};

// What the person set, read once at start. No setting stops Flux: one
// that cannot be used is said in the log, and its default stands in.
pub(crate) fn read_config(folder: Option<&Path>) -> Config {
    let Some(folder) = folder else {
        log::warn!("no home folder (HOME is not set): no settings file is read");
        return Config::default();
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
    use flux_keys::{Action, Chord, Keymap};
    use flux_theme::{DEFAULT_THEME, Theme, Themes};

    use super::{keymap, theme};

    fn built_in(name: &str) -> Theme {
        Themes::built_in()
            .load(name)
            .unwrap_or_else(|error| panic!("{error}"))
            .theme
    }

    fn picked(name: Option<&str>) -> Theme {
        theme(&Themes::built_in(), name).unwrap_or_else(|error| panic!("{error}"))
    }

    #[test]
    fn the_theme_the_settings_name_is_the_one_used() {
        assert_eq!(picked(Some("nord")), built_in("nord"));
    }

    #[test]
    fn with_no_theme_named_flux_uses_the_default() {
        assert_eq!(picked(None), built_in(DEFAULT_THEME));
    }

    #[test]
    fn a_theme_that_cannot_be_loaded_gives_way_to_the_default() {
        assert_eq!(picked(Some("no-such-theme")), built_in(DEFAULT_THEME));
        assert_eq!(picked(Some("../escape")), built_in(DEFAULT_THEME));
    }

    #[test]
    fn keys_set_in_the_settings_rebind_their_actions() {
        let keys = [("toggle_sidebar".to_owned(), "ctrl+alt+s".to_owned())];
        let chord = Chord::parse("ctrl+alt+s").unwrap_or_else(|error| panic!("{error}"));
        assert_eq!(keymap(&keys).chord_for(Action::ToggleSidebar), Some(chord));
        assert_eq!(keymap(&[]), Keymap::defaults());
    }
}
