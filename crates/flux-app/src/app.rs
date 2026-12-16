//! Application state and event handling.
//!
//! `App` is made of a handful of parts (the window and what is drawn
//! in it, the terminals, the config, the sidebar…), each a struct in
//! a sibling file with the methods that touch it alone. What needs
//! several parts at once is a method of `App`: each sibling file
//! adds its own `impl App` block for one slice of behavior. Fields
//! are `pub(crate)` so those methods can borrow two parts at once.

mod clipboard;
mod desktop;
mod display;
mod event_loop;
#[cfg(test)]
mod harness;
mod initialize;
mod input;
mod keyboard;
mod layout;
pub(crate) mod links;
mod menu_detail;
mod menu_link;
mod mouse;
mod notice;
mod overlays;
mod preferences;
mod reload;
mod scroll;
mod search;
mod session;
mod settings;
mod sidebar;
mod tabs;
mod terminal_events;
mod terminals;
mod timers;
mod typing;
mod view;

use std::sync::Arc;

use winit::keyboard::ModifiersState;

use flux_input::CommandHistory;

use crate::config::FluxConfig;

pub(crate) use desktop::Desktop;
pub(crate) use input::{KeyInput, Screen};
pub(crate) use menu_link::MenuBarLink;
pub(crate) use overlays::{Overlays, PopupState};
pub(crate) use preferences::Preferences;
pub(crate) use sidebar::Sidebar;
pub(crate) use terminals::Terminals;
pub(crate) use typing::Typing;
pub(crate) use view::View;

/// Minimum rows reserved for the input bar: top rule + one input line
/// + bottom rule.
pub(crate) const MIN_INPUT_BAR_ROWS: usize = 3;

/// Height of the custom titlebar strip in logical pixels (macOS
/// unified chrome; zero elsewhere — native decorations remain).
pub(crate) const TITLEBAR_LOGICAL_H: f32 = if cfg!(target_os = "macos") { 34.0 } else { 0.0 };

/// How long a working tab's bar takes to cross its entry, and how
/// often it is redrawn on the way: thirty times a second is smooth
/// for something this small, at half the frames of sixty.
pub(crate) const SWEEP_CROSSING: std::time::Duration = std::time::Duration::from_millis(1400);
pub(crate) const SWEEP_FRAME: std::time::Duration = std::time::Duration::from_millis(33);

/// How long a blinking cursor shows, and how long it hides.
pub(crate) const CURSOR_BLINK: std::time::Duration = std::time::Duration::from_millis(530);

/// Application state: the parts of a running Flux. Each part is one
/// thing with its own file; the methods here and in the sibling
/// files are the ones that need several parts at once.
///
/// The order of the fields is the order they are dropped in: the
/// config's watcher and the menu bar go before the window, the
/// window before the renderer, the renderer before the panes and
/// their shells, and the clipboard after them all.
pub(crate) struct App {
    /// What the user has asked for: the config, the colors and the
    /// keys worked out from it, and the watch kept on its files.
    pub(crate) prefs: Preferences,
    /// The menu bar's end in the app (macOS; empty elsewhere).
    pub(crate) menu: MenuBarLink,
    /// What the notice near the top of the window says: a question
    /// being asked, a passing message, and those waiting their turn.
    pub(crate) notices: crate::notices::Notices,
    /// The window and what is drawn in it.
    pub(crate) view: View,
    /// The tabs and panes, their shells, and the saved session.
    pub(crate) term: Terminals,
    /// What every pane's input box shares: the history, the
    /// completion menu, the history panel.
    pub(crate) typing: Typing,
    /// The desktop outside Flux: the clipboard, and what opens
    /// files and links.
    pub(crate) desktop: Desktop,
    /// Whatever is open over the panes: the completion menu, the
    /// search bar, the cheat sheet, the palette, the theme picker.
    pub(crate) overlays: Overlays,
    /// Where the settings page is (section, row, typing), for as
    /// long as its tab is open. The tab itself is one of the mux's.
    pub(crate) settings: Option<crate::settings::SettingsState>,
    /// The sidebar: shown or not, panel or rail, and what was last
    /// drawn of it.
    pub(crate) sidebar: Sidebar,
    /// Current keyboard modifier state, tracked via `ModifiersChanged` events.
    /// Needed for clipboard shortcuts (Cmd+V / Ctrl+Shift+V) since winit's
    /// `KeyEvent` doesn't carry modifier state directly.
    pub(crate) modifiers: ModifiersState,
    /// The pointer: where it is, what the held button is dragging,
    /// and the run of clicks. The selection itself lives in
    /// `TerminalState` (content-anchored, survives scrolling); see
    /// mouse.rs.
    pub(crate) mouse: mouse::MouseState,
    /// Tests run the clock forward by this much, so a rail can be
    /// seen open without waiting for it.
    #[cfg(test)]
    pub(crate) clock_ahead: std::time::Duration,
}

impl App {
    /// The time, for whatever moves on screen. (The one place it is
    /// read, so that tests can run it forward.)
    #[cfg_attr(
        not(test),
        expect(
            clippy::unused_self,
            reason = "under test this reads a clock kept on `self`, so callers ask `self` in both builds"
        )
    )]
    pub(crate) fn now(&self) -> std::time::Instant {
        #[cfg(test)]
        return std::time::Instant::now() + self.clock_ahead;
        #[cfg(not(test))]
        std::time::Instant::now()
    }

    /// A Flux with no window and no panes yet. `wake` wakes the
    /// event loop from another thread; every pane's editor gets a
    /// handle on `history`.
    pub(crate) fn new(
        config: FluxConfig,
        wake: Arc<dyn Fn() + Send + Sync>,
        history: CommandHistory,
    ) -> Self {
        let prefs = Preferences::new(config);
        let view = View::new(&prefs.config);
        let sidebar = Sidebar::new(&prefs.config.sidebar);
        Self {
            prefs,
            menu: MenuBarLink::default(),
            notices: crate::notices::Notices::default(),
            view,
            term: Terminals::new(wake),
            typing: Typing::new(history),
            desktop: Desktop::new(),
            overlays: Overlays::default(),
            settings: None,
            sidebar,
            modifiers: ModifiersState::empty(),
            mouse: mouse::MouseState::default(),
            #[cfg(test)]
            clock_ahead: std::time::Duration::ZERO,
        }
    }
}
