use std::path::{Path, PathBuf};

use flux_font::{Font, Measure};
use flux_input::Modifiers;
use flux_keys::{Action, Chord, KeySpec, Keymap};
use flux_math::Point;
use flux_mux::Mux;
use flux_theme::{DEFAULT_THEME, Theme, Themes};
use flux_views::Context;

// Made up, so a test knows every width without a font: each
// character is as wide as half the font's size.
#[derive(Clone, Copy, Debug)]
pub(crate) struct HalfItsSize;

impl Measure for HalfItsSize {
    fn width(&self, content: &str, font: Font) -> f32 {
        let count = u16::try_from(content.chars().count()).unwrap_or(u16::MAX);
        f32::from(count) * font.size / 2.0
    }
}

// What a `Context` borrows, with the default theme, one key set
// the same on every platform, and tabs in a folder under home.
pub(crate) struct Given {
    pub(crate) theme: Theme,
    pub(crate) keymap: Keymap,
    pub(crate) tabs: Mux,
    pub(crate) home: Option<PathBuf>,
}

const HOME: &str = "/Users/someone";

pub(crate) const SIDEBAR_CHORD: Chord = Chord::new(
    Modifiers {
        shift: false,
        control: true,
        alt: false,
        super_key: false,
    },
    KeySpec::Char('b'),
);

impl Given {
    pub(crate) fn context(&self, pointer: Option<Point>) -> Context<'_> {
        Context {
            theme: &self.theme,
            pointer,
            keymap: &self.keymap,
            text: &HalfItsSize,
            tabs: &self.tabs,
            home: self.home.as_deref(),
            notice: None,
        }
    }
}

pub(crate) fn given() -> Given {
    given_tabs(1, 0)
}

// `count` tabs, each called `flux`, with the one at `current` in
// front. The mux never has none of itself, so none is its one
// tab closed.
pub(crate) fn given_tabs(count: usize, current: usize) -> Given {
    let mut tabs = Mux::new(Some(Path::new(HOME).join("flux")));
    for _ in 1..count {
        tabs.new_tab().unwrap_or_else(|error| panic!("{error}"));
    }
    if count == 0 {
        assert!(tabs.close_tab(0), "the last tab closed");
    } else {
        tabs.select_tab(current);
    }
    Given {
        tabs,
        home: Some(PathBuf::from(HOME)),
        theme: Themes::built_in()
            .load(DEFAULT_THEME)
            .unwrap_or_else(|error| panic!("{error}"))
            .theme,
        keymap: Keymap::new(&[(Action::ToggleSidebar, SIDEBAR_CHORD)]),
    }
}
