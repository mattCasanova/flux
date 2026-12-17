//! Popup / overlay state — the single source of truth for "is there
//! an overlay UI eating keystrokes right now?" One popup at a time;
//! features add variants to `PopupState` as they land.

use super::super::search::SearchBar;

/// Which overlay is up, and what each one holds while it is.
pub(crate) struct Overlays {
    /// Active overlay, if any. The completion menu and the search
    /// bar read this to decide whether to swallow a keystroke.
    pub(crate) popup: PopupState,
    /// Command palette state: the query and the picked result.
    pub(crate) palette: crate::palette::Palette,
    /// Theme picker state: the list, the query, the highlight.
    pub(crate) theme_picker: crate::theme_picker::ThemePicker,
    /// The theme, and the faults found in it, from before the picker
    /// began showing others: what Esc puts back.
    pub(crate) theme_before_pick: Option<(flux_types::ResolvedTheme, Vec<String>)>,
    /// A fault in the theme turned up while the picker was open, and
    /// has yet to be said.
    pub(crate) theme_faults_unsaid: bool,
    /// Find-in-scrollback bar state (F14).
    pub(crate) search: SearchBar,
    /// The question asked before quitting, while it stands. Modal
    /// and over everything when it is a dialog; `quit.rs` has all of
    /// it.
    pub(crate) quit_ask: Option<super::super::quit::QuitAsk>,
}

impl Overlays {
    /// True while the cheat sheet, the palette, a menu, the theme
    /// picker or the question asked before quitting is up.
    pub(crate) const fn modal_open(&self) -> bool {
        let asking = match &self.quit_ask {
            Some(ask) => ask.is_dialog(),
            None => false,
        };
        asking
            || matches!(
                self.popup,
                PopupState::Shortcuts
                    | PopupState::Palette
                    | PopupState::Menu(_)
                    | PopupState::Themes
            )
    }
}

impl Default for Overlays {
    /// Nothing open.
    fn default() -> Self {
        Self {
            popup: PopupState::Hidden,
            palette: crate::palette::Palette::default(),
            theme_picker: crate::theme_picker::ThemePicker::default(),
            theme_before_pick: None,
            theme_faults_unsaid: false,
            search: SearchBar::default(),
            quit_ask: None,
        }
    }
}

pub(crate) enum PopupState {
    /// No overlay. Keystrokes flow to the normal raw/cooked handlers.
    Hidden,
    /// Autocomplete popup is visible. Data lives in `Typing::autocomplete`.
    Autocomplete,
    /// Search bar is open (F14). Data lives in `Overlays::search`.
    Search,
    /// Shortcut cheat sheet is open. Modal; content is derived from
    /// the keymap each time it is drawn.
    Shortcuts,
    /// Command palette is open. Modal; data lives in `Overlays::palette`.
    Palette,
    /// A menu hung from a thing is open (the plus's, a block's): its
    /// rows and its anchor. Modal.
    Menu(super::menu::OpenMenu),
    /// Theme picker is open. Modal; data lives in `Overlays::theme_picker`.
    /// The highlighted theme is on show in the window behind it.
    Themes,
}
