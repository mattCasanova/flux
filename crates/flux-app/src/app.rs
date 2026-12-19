//! Application state and event handling.
//!
//! `App` is made of a handful of parts (the window and what is drawn
//! in it, the terminals, the config, the sidebar…), each a struct in
//! a sibling file with the methods that touch it alone. What needs
//! several parts at once is a method of `App`: each sibling file
//! adds its own `impl App` block for one slice of behavior. Fields
//! are `pub(crate)` so those methods can borrow two parts at once.

mod access;
mod block_menu;
mod clipboard;
mod cursor;
mod desktop;
mod display;
mod effect;
mod event_loop;
mod file_drop;
mod footer;
mod git;
mod groups;
#[cfg(test)]
mod harness;
pub(crate) mod host;
mod initialize;
mod input;
mod keyboard;
mod layout;
pub(crate) mod links;
mod menu_detail;
mod menu_link;
mod mouse;
mod naming;
mod notice;
mod os_input;
mod overlays;
mod preferences;
mod quit;
mod reload;
mod rerun;
mod scroll;
mod search;
mod session;
mod settings;
mod sidebar;
mod surface;
mod tabs;
mod terminal_events;
mod terminals;
mod timers;
mod typing;
mod view;

pub(crate) use host::Host;

use std::sync::Arc;

use flux_types::Modifiers;

use flux_input::CommandHistory;

use flux_config::FluxConfig;

pub(crate) use desktop::Desktop;
pub(crate) use git::GitWork;
pub(crate) use input::{KeyInput, Screen};
pub(crate) use menu_link::MenuBarLink;
pub(crate) use overlays::{MenuAnchor, OpenMenu, Overlays, PopupState};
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
    /// The window as a text area to an accessibility client.
    /// Before `view`: the adapter holds the window's view, and lets
    /// go of it before the window goes.
    pub(crate) access: access::Access,
    /// What the notice near the top of the window says: a question
    /// being asked, a passing message, and those waiting their turn.
    pub(crate) notices: crate::notices::Notices,
    /// What git has said of the shells' repositories, and the work
    /// that asks it. Before the window and the panes: its drop cancels
    /// every git it runs, then joins the pool's workers.
    pub(crate) git: GitWork,
    /// The chip of the strip the pointer is over, when a press acts
    /// on it (the folder or the count): it is marked so.
    pub(crate) footer_hover: Option<flux_renderer::ChipKind>,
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
    /// The settings page last handed to the renderer. None when
    /// the page is not on show.
    pub(crate) settings_drawn: Option<flux_types::PageStrip>,
    /// The palette, sheet, or menu last handed to the renderer.
    /// None when none of them is open.
    pub(crate) overlay_drawn: Option<flux_types::OverlayStrip>,
    /// The changes columns last handed to the renderer.
    pub(crate) changes_drawn: Vec<flux_types::ChangesStrip>,
    /// The notice last handed to the renderer. None when none is up.
    pub(crate) notice_drawn: Option<flux_types::NoticeStrip>,
    /// The dialog last handed to the renderer. None when none is up.
    pub(crate) dialog_drawn: Option<flux_types::DialogStrip>,
    /// The find bar last handed to the renderer. None when it is closed.
    pub(crate) find_drawn: Option<flux_types::FindStrip>,
    /// The history panel last handed to the renderer. None when it
    /// is down.
    pub(crate) history_drawn: Option<flux_types::HistoryPanel>,
    /// The sidebar card last handed to the renderer. None when it
    /// is down.
    pub(crate) card_drawn: Option<flux_types::CardStrip>,
    /// The input bars last handed to the renderer. None before the
    /// first layout. An empty list is the bars taken down.
    pub(crate) bars_drawn: Option<Vec<flux_types::InputBar>>,
    /// The completion menu last handed to the renderer. None when
    /// it is down.
    pub(crate) completion_drawn: Option<flux_types::MenuStrip>,
    /// The panes last handed to the renderer. Empty before the first
    /// grid is read. A pane left off this list stays up.
    pub(crate) panes_drawn: Vec<flux_types::PaneStrip>,
    /// The pane frames last handed to the renderer. None before the
    /// first layout, so a draw does not take them down. Some with
    /// no gutters is them taken down.
    pub(crate) frames_drawn: Option<flux_types::FrameStrip>,
    /// What each surface (a leaf that is not a shell, such as the
    /// changes column) shows. Where each is, and which has the focus,
    /// is the mux's.
    pub(crate) surfaces: surface::Surfaces,
    /// The sidebar: shown or not, panel or rail, and what was last
    /// drawn of it.
    pub(crate) sidebar: Sidebar,
    /// Current keyboard modifier state, tracked via `ModifiersChanged` events.
    /// Needed for clipboard shortcuts (Cmd+V / Ctrl+Shift+V) since winit's
    /// `KeyEvent` doesn't carry modifier state directly.
    pub(crate) modifiers: Modifiers,
    /// The key that closed a name field, still held: its repeats do
    /// nothing until it is let go (`naming/keys.rs`).
    spent_key: Option<flux_types::Key>,
    /// The pointer: where it is, what the held button is dragging,
    /// and the run of clicks. The selection itself lives in
    /// `TerminalState` (content-anchored, survives scrolling); see
    /// mouse.rs.
    pub(crate) mouse: mouse::MouseState,
    /// How far ahead of the system's clock [`App::now`] runs. Zero,
    /// always, in a running Flux; tests move it forward, so a rail
    /// can be seen open, or a command under way, without waiting.
    pub(crate) clock_ahead: std::time::Duration,
    /// Set when Flux is to end: it was quit, or its last shell is
    /// gone. The event loop ends after the event in hand. Set in one
    /// place, `App::end_app` in `quit.rs`.
    pub(crate) quitting: bool,
    /// The moment the system's clock is taken to stand at, for a
    /// test: two of its steps are then no time apart, however long
    /// the machine took between them; `clock_ahead` still moves it.
    /// A running Flux has no such field: its clock runs.
    #[cfg(test)]
    pub(crate) clock_stopped: Option<std::time::Instant>,
}

impl App {
    /// The time, for whatever is timed against another moment: an
    /// `Instant`. Everything that stamps such a moment or asks how
    /// long ago one was is handed what this returns, so a test that
    /// moves `clock_ahead` moves all of them together, and one that
    /// stops the clock holds them all still.
    ///
    /// `Instant::now` is read in two other places: [`App::new`],
    /// which has no `App` to ask yet, and
    /// [`flux_work::Stopwatch`], which times real work. The
    /// date and time of day (`SystemTime::now`) is another thing, and
    /// is read where one is written down or shown: a command's time
    /// in the history (`history.rs` in `flux-input`), the ages in
    /// the history panel (`app/display/history.rs`) and on a file's
    /// card (`app/typing.rs`, for `app/menu_detail.rs`), and the
    /// crash log (`logging.rs`).
    pub(crate) fn now(&self) -> std::time::Instant {
        #[cfg(test)]
        if let Some(stopped) = self.clock_stopped {
            return stopped + self.clock_ahead;
        }
        std::time::Instant::now() + self.clock_ahead
    }

    /// A Flux with no window and no panes yet. `wake` wakes the
    /// event loop from another thread; every pane's editor gets a
    /// handle on `history`; `git` asks the shells' repositories.
    pub(crate) fn new(
        config: FluxConfig,
        wake: Arc<dyn Fn() + Send + Sync>,
        history: CommandHistory,
        git: GitWork,
    ) -> Self {
        let prefs = Preferences::new(config);
        // The moment Flux starts, read here because there is no
        // `App` to ask yet. It is what `now` would say: the clock is
        // not ahead at the start.
        let started = std::time::Instant::now();
        let view = View::new(&prefs.config, started);
        let sidebar = Sidebar::new(prefs.config.sidebar, started);
        let access = access::Access::new(prefs.config.accessibility.enabled);
        Self {
            prefs,
            menu: MenuBarLink::default(),
            access,
            notices: crate::notices::Notices::default(),
            git,
            footer_hover: None,
            view,
            term: Terminals::new(wake),
            typing: Typing::new(history),
            desktop: Desktop::new(),
            overlays: Overlays::default(),
            settings: None,
            settings_drawn: None,
            overlay_drawn: None,
            changes_drawn: Vec::new(),
            notice_drawn: None,
            dialog_drawn: None,
            find_drawn: None,
            history_drawn: None,
            card_drawn: None,
            bars_drawn: None,
            completion_drawn: None,
            panes_drawn: Vec::new(),
            frames_drawn: None,
            surfaces: surface::Surfaces::default(),
            sidebar,
            modifiers: Modifiers::empty(),
            spent_key: None,
            mouse: mouse::MouseState::default(),
            clock_ahead: std::time::Duration::ZERO,
            quitting: false,
            #[cfg(test)]
            clock_stopped: None,
        }
    }
}
