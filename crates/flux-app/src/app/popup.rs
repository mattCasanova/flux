//! Popup / overlay state — the single source of truth for "is there
//! an overlay UI eating keystrokes right now?" One popup at a time;
//! features add variants to this enum as they land.

pub(crate) enum PopupState {
    /// No overlay. Keystrokes flow to the normal raw/cooked handlers.
    Hidden,
    /// Autocomplete popup is visible. Data lives in `App.autocomplete`.
    Autocomplete,
    /// Search bar is open (F14). Data lives in `App.search`.
    Search,
    /// Shortcut cheat sheet is open. Modal; content is derived from
    /// the keymap each time it is drawn.
    Shortcuts,
    /// Command palette is open. Modal; data lives in `App.palette`.
    Palette,
    /// Theme picker is open. Modal; data lives in `App.theme_picker`.
    /// The highlighted theme is on show in the window behind it.
    Themes,
}
