use std::collections::HashMap;
use std::path::{Path, PathBuf};

use flux_keys::{Action, Keymap};
use flux_mux::{Mux, PaneId};
use flux_paneframe::PaneFrame;
use flux_theme::{DEFAULT_THEME, Theme, Themes};

use crate::constants::{FOLDER, HOME, SIDEBAR_CHORD};

// What a view's `Context` borrows, with the default theme, one key
// set the same on every platform, tabs in a folder under home, and
// no frame for any pane until a test puts one in.
#[derive(Debug)]
pub struct Given {
    pub theme: Theme,
    pub keymap: Keymap,
    pub tabs: Mux,
    pub home: Option<PathBuf>,
    pub frames: HashMap<PaneId, PaneFrame>,
}

#[must_use]
pub fn given() -> Given {
    given_tabs(1, 0)
}

// `count` tabs, each called `flux`, with the one at `current` in
// front. The mux never has none of itself, so none is its one
// tab closed.
#[must_use]
#[expect(
    clippy::panic,
    reason = "a test that cannot have its tabs cannot go on, and only tests call this"
)]
pub fn given_tabs(count: usize, current: usize) -> Given {
    let mut tabs = Mux::new(Some(Path::new(HOME).join(FOLDER)));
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
        theme: default_theme(),
        keymap: Keymap::new(&[(Action::ToggleSidebar, SIDEBAR_CHORD)]),
        frames: HashMap::new(),
    }
}

#[must_use]
#[expect(
    clippy::panic,
    reason = "a test that cannot have its theme cannot go on, and only tests call this"
)]
pub fn default_theme() -> Theme {
    Themes::built_in()
        .load(DEFAULT_THEME)
        .unwrap_or_else(|error| panic!("{error}"))
        .theme
}
