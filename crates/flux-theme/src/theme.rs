use flux_types::Color;

use crate::constants::{BLOCK_FAILED_SHARE, BLOCK_HEADER_SHARE, BUILT_IN, RED};
use crate::error::ThemeError;
use crate::parse::{Loaded, parse, tidy};
use crate::shade::blend;
use crate::ui::{UiColors, from_palette};

#[derive(Clone, Debug, PartialEq)]
pub struct Theme {
    pub background: Color,
    pub foreground: Color,
    pub cursor: Color,
    // The sixteen colors programs ask for by number.
    pub ansi: [Color; 16],
    // Behind a finished command's prompt line, and a failed one's.
    pub block_header: Color,
    pub block_failed: Color,
    pub ui: UiColors,
}

impl Theme {
    pub(crate) fn from_palette(
        ansi: [Color; 16],
        foreground: Color,
        background: Color,
        cursor: Color,
    ) -> Self {
        let block_header = blend(background, foreground, BLOCK_HEADER_SHARE);
        Self {
            background,
            foreground,
            cursor,
            ansi,
            block_header,
            block_failed: blend(block_header, ansi[RED], BLOCK_FAILED_SHARE),
            ui: from_palette(&ansi, foreground, background, cursor),
        }
    }

    // The failed header is worked out from whichever header is in force.
    pub(crate) fn set_block_header(&mut self, color: Color) {
        self.block_header = color;
        self.block_failed = blend(color, self.ansi[RED], BLOCK_FAILED_SHARE);
    }
}

// Letter case is not told apart: on a disk that does not tell it apart
// either, a file `Tokyo-Night.toml` would otherwise stand in for the
// built-in theme.
pub fn built_in(name: &str) -> Result<Loaded, ThemeError> {
    let (built_in, text) = BUILT_IN
        .iter()
        .find(|(built_in, _)| built_in.eq_ignore_ascii_case(name))
        .ok_or_else(|| ThemeError::Unknown(tidy(name, crate::constants::TITLE_CHARS)))?;
    parse(text, built_in).map_err(|source| ThemeError::BuiltIn {
        name: built_in,
        source: Box::new(source),
    })
}

pub fn built_in_names() -> impl Iterator<Item = &'static str> {
    BUILT_IN.iter().map(|(name, _)| *name)
}

#[cfg(test)]
mod tests {
    use flux_types::Color;
    use toml::Table;

    use super::{Theme, built_in, built_in_names};
    use crate::constants::{
        ANSI_KEYS, BACKGROUND, BLOCK_HEADER, BUILT_IN, CURSOR, DEFAULT_THEME, FOLLOWS, FOREGROUND,
        UI,
    };
    use crate::parse::{Loaded, parse};
    use crate::shade::contrast;
    use crate::ui::UiColors;

    fn load(name: &str) -> Loaded {
        built_in(name).unwrap_or_else(|error| panic!("{name}: {error}"))
    }

    // The colors Flux drew before themes came from files.
    #[test]
    fn the_default_theme_is_the_look_flux_already_had() {
        let theme: Theme = load(DEFAULT_THEME).theme;
        assert_eq!(theme.background, Color::hex(0x24_28_3b));
        assert_eq!(theme.ui.tab_bg, Color::hex(0x1a_1c_2b));
        assert_eq!(theme.ui.tab_text, Color::hex(0x8c_99_bf));
        assert_eq!(theme.ui.tab_focused_bg, Color::hex(0x29_2e_47));
        assert_eq!(theme.ui.tab_focused_text, Color::hex(0x7a_a2_f7));
    }

    #[test]
    fn every_built_in_theme_loads_with_no_problem_and_a_title_of_its_own() {
        for name in built_in_names() {
            let loaded = load(name);
            assert_eq!(loaded.problems, [], "{name}");
            assert_ne!(loaded.title, name, "{name} has a title to show");
        }
        assert_eq!(built_in_names().count(), 35);
        assert!(built_in_names().any(|name| name == DEFAULT_THEME));
    }

    #[test]
    fn no_two_built_in_themes_share_a_name_or_a_file() {
        for (first, (name, text)) in BUILT_IN.iter().enumerate() {
            for (other, other_text) in BUILT_IN.iter().skip(first + 1) {
                assert!(!name.eq_ignore_ascii_case(other), "{name} and {other}");
                assert!(text != other_text, "{name} and {other} are one file");
            }
        }
    }

    #[test]
    fn each_built_in_name_is_its_title_made_plain() {
        for (name, text) in BUILT_IN {
            let title = parse(text, "")
                .unwrap_or_else(|error| panic!("{name}: {error}"))
                .title;
            assert_eq!(plain(&title), name, "the file named {name} is {title:?}");
        }
    }

    fn plain(title: &str) -> String {
        title
            .to_lowercase()
            .chars()
            .map(|letter| match letter {
                ' ' => '-',
                'à' | 'á' | 'â' | 'ã' | 'ä' | 'å' => 'a',
                'ç' => 'c',
                'è' | 'é' | 'ê' | 'ë' => 'e',
                'ì' | 'í' | 'î' | 'ï' => 'i',
                'ñ' => 'n',
                'ò' | 'ó' | 'ô' | 'õ' | 'ö' => 'o',
                'ù' | 'ú' | 'û' | 'ü' => 'u',
                'ý' | 'ÿ' => 'y',
                other => other,
            })
            .collect()
    }

    #[test]
    fn a_title_is_made_plain_as_a_file_name() {
        assert_eq!(plain("Rosé Pine"), "rose-pine");
        assert_eq!(plain("Catppuccin Frappé"), "catppuccin-frappe");
        assert_eq!(plain("Tokyo Night Storm"), "tokyo-night-storm");
    }

    // A key left out is worked out when the theme loads; the message
    // gives that value, so the fix is one line to paste.
    #[test]
    fn built_in_themes_set_every_color() {
        for (name, text) in BUILT_IN {
            let table: Table = text
                .parse()
                .unwrap_or_else(|error| panic!("{name}: {error}"));
            for key in [BACKGROUND, FOREGROUND, CURSOR, BLOCK_HEADER]
                .into_iter()
                .chain(ANSI_KEYS)
            {
                assert!(table.contains_key(key), "{name} does not set `{key}`");
            }
            let ui = table
                .get(UI)
                .and_then(toml::Value::as_table)
                .unwrap_or_else(|| panic!("{name} has no [ui]"));
            let drawn = load(name).theme.ui;
            for key in UiColors::NAMES {
                let worked_out = drawn.get(key).map_or_else(String::new, Color::to_hex);
                assert!(
                    ui.contains_key(*key),
                    "{name} does not set [ui] `{key}`: its palette works out `{key} = \"{worked_out}\"`"
                );
            }
        }
    }

    #[test]
    fn built_in_themes_have_chrome_that_can_be_read() {
        for name in built_in_names() {
            let theme = load(name).theme;
            let ui = &theme.ui;
            let own = contrast(theme.foreground, theme.background);
            let body = (own * 0.85).min(4.5);
            assert!(own >= 4.0, "{name}: its own text is only {own:.2}");
            for (text, surface, least, what) in [
                (ui.tab_text, ui.tab_bg, 3.0, "sidebar text"),
                (ui.tab_focused_text, ui.tab_focused_bg, 3.0, "focused tab"),
                (ui.input_dim, theme.background, 3.0, "dim input text"),
                (ui.input_text, theme.background, body, "input text"),
                (ui.popup_file, ui.popup_bg, body, "menu text"),
                (ui.notice_text, ui.notice_bg, 4.0, "notice"),
            ] {
                let seen = contrast(text, surface);
                assert!(seen >= least, "{name}: {what} is only {seen:.2}");
            }
        }
    }

    #[test]
    fn a_built_in_theme_is_found_whatever_its_letter_case() {
        assert_eq!(load("Tokyo-Night").theme, load("tokyo-night").theme);
    }

    #[test]
    fn an_unknown_theme_names_the_ones_there_are() {
        let said = built_in("tokio-night").map(|_| ()).unwrap_err().to_string();
        assert!(
            said.starts_with("no theme called \"tokio-night\" (there are: tokyo-night-storm, ")
        );
    }

    #[test]
    fn every_color_that_follows_another_is_a_color_flux_has() {
        for (slot, leader) in FOLLOWS {
            assert!(UiColors::NAMES.contains(&slot), "{slot}");
            assert!(UiColors::NAMES.contains(&leader), "{leader}");
        }
    }
}
