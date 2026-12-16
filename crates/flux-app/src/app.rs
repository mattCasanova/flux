//! Application state and event handling.
//!
//! `App` owns the window, renderer, PTY, and terminal state; the rest
//! of this module is an impl-spread across sibling files — each file
//! adds its own `impl App` block for a focused slice of behavior.
//! Fields are `pub(crate)` so siblings can read and mutate them
//! directly without ceremony.

mod clipboard;
mod display;
#[cfg(test)]
mod harness;
mod initialize;
mod input;
mod keyboard;
mod layout;
pub(crate) mod links;
mod menu_detail;
mod mouse;
mod overlays;
mod popup;
mod reload;
mod scroll;
mod search;
mod session;
mod settings;
mod tabs;
mod terminal_events;

use flux_types::num;
use std::sync::Arc;

use arboard::Clipboard;
use winit::application::ApplicationHandler;
use winit::event::WindowEvent;
use winit::event_loop::ActiveEventLoop;
use winit::keyboard::ModifiersState;
use winit::window::{Window, WindowId};

use flux_input::{Autocomplete, CommandHistory, InputEditor};
use flux_terminal::state::TerminalState;

use crate::config::FluxConfig;
use crate::keys::Keymap;
use crate::mux::{MuxState, Pane};

pub(crate) use input::{KeyInput, Screen};
pub(crate) use popup::PopupState;

/// Minimum rows reserved for the input bar: top rule + one input line
/// + bottom rule.
pub(crate) const MIN_INPUT_BAR_ROWS: usize = 3;

/// Height of the custom titlebar strip in logical pixels (macOS
/// unified chrome; zero elsewhere — native decorations remain).
pub(crate) const TITLEBAR_LOGICAL_H: f32 = if cfg!(target_os = "macos") { 34.0 } else { 0.0 };

/// Everything the sidebar's picture depends on: entries, focused
/// tab, hovered entry, panel width and window height (both px).
pub(crate) type SidebarState = (
    Vec<flux_renderer::SidebarEntry>,
    usize,
    Option<usize>,
    u32,
    u32,
    // How far the words are shown, in thousandths, and whether the
    // panel lies over the panes.
    u32,
    bool,
);

/// What a line's paint was worked out from: the text, the cursor,
/// the folder, and which list of the shell's names (by address: a
/// new report is a new list).
pub(crate) type PaintedFor = (String, usize, Option<std::path::PathBuf>, usize);

/// How long a working tab's bar takes to cross its entry, and how
/// often it is redrawn on the way: thirty times a second is smooth
/// for something this small, at half the frames of sixty.
pub(crate) const SWEEP_CROSSING: std::time::Duration = std::time::Duration::from_millis(1400);
pub(crate) const SWEEP_FRAME: std::time::Duration = std::time::Duration::from_millis(33);

/// How long a blinking cursor shows, and how long it hides.
pub(crate) const CURSOR_BLINK: std::time::Duration = std::time::Duration::from_millis(530);

/// Opens a file for the user outside Flux.
pub(crate) type OpenFile = Arc<dyn Fn(&std::path::Path) -> std::io::Result<()> + Send + Sync>;

impl App {
    /// Load themes from `themes` from now on, and work the colors out
    /// again. For before the window exists: nothing is redrawn.
    pub(crate) fn use_themes(&mut self, themes: crate::theme::Themes) {
        self.themes = themes;
        let (theme, problems) = self.config.theme.resolve_with(&self.themes);
        self.theme = theme;
        self.theme_problems = problems;
    }

    /// Do whatever has come due by `now` — a sidebar refresh, a
    /// notice whose time is up, a save of the session — and return
    /// when to wake next, if anything is still pending.
    pub(crate) fn run_timers(&mut self, now: std::time::Instant) -> Option<std::time::Instant> {
        if self.sidebar_wakeup.is_some_and(|at| now >= at) {
            self.sidebar_wakeup = None;
            self.update_sidebar();
            self.request_redraw();
        }
        // The rail on its way open or closed: draw where it has got
        // to. So too a working tab's sliding bar.
        let rail_moving = self.rail.moving(now);
        if rail_moving || self.rail_was_moving {
            self.rail_was_moving = rail_moving;
            self.update_sidebar_at(now);
            self.request_redraw();
        } else if self.sweeping && !self.window_hidden {
            // Only the bar has moved: the entries are as they were,
            // and nothing is asked of the disk or the system to draw
            // the next frame of it.
            self.advance_sweep(now);
        }
        self.poll_config(now);
        self.next_waiting_flash(now);
        // Compared, not scheduled: a wake-up that arrives a moment
        // early or is overtaken by another event cannot leave a
        // lapsed notice on screen.
        if self.sync_notice(now) {
            self.request_redraw();
        }
        if self.session_save_due.is_some_and(|at| now >= at) {
            self.save_session();
        }
        if self.cursor_turns_at.is_some_and(|at| now >= at) {
            self.cursor_turns_at = Some(now + CURSOR_BLINK);
            // Nothing is redrawn for a cursor that is not on screen:
            // behind an overlay, or with the settings page in front.
            // It waits shown, to be there when it is uncovered.
            let covered = self.overlay_open() || self.settings_shown();
            let on = covered || !self.cursor_on;
            if on != self.cursor_on {
                self.cursor_on = on;
                self.show_cursor_phase();
            }
        }
        self.sidebar_wakeup = self
            .mux
            .tabs
            .iter()
            .flat_map(|tab| tab.root.panes())
            .filter_map(|pane| pane.next_sidebar_change(now))
            .min();
        [
            rail_moving.then(|| now + crate::rail::FRAME),
            // A window nobody can see owes no frames.
            (self.sweeping && !self.window_hidden).then(|| now + SWEEP_FRAME),
            self.sidebar_wakeup,
            self.notice_deadline(now),
            self.session_save_due,
            self.cursor_turns_at,
            self.watch.as_ref().map(|watch| watch.due),
        ]
        .into_iter()
        .flatten()
        .min()
    }
}

/// Application state — owns the window, renderer, PTY, and terminal state.
#[expect(
    clippy::struct_excessive_bools,
    reason = "split into smaller parts in the App refactor (code-quality-gates plan)"
)]
pub(crate) struct App {
    pub(crate) config: FluxConfig,
    /// Where themes are loaded from.
    pub(crate) themes: crate::theme::Themes,
    /// The colors in use. Worked out from the config once, and again
    /// when the theme changes; never per pane.
    pub(crate) theme: flux_types::ResolvedTheme,
    /// What was wrong with the theme asked for, for the screen.
    pub(crate) theme_problems: Vec<String>,
    /// The config and theme files being followed for changes, once
    /// `watch_config` has been called.
    pub(crate) watch: Option<crate::watch::ConfigWatch>,
    /// Chord → action bindings: platform defaults + `[keys]`.
    pub(crate) keymap: Keymap,
    /// Wakes the event loop from another thread — each pane's PTY
    /// reader calls a clone of it when output arrives.
    pub(crate) wake: Arc<dyn Fn() + Send + Sync>,
    /// Actions picked in the menu bar, waiting to be run. None where
    /// there is no menu bar (Linux, tests).
    pub(crate) menu_actions: Option<std::sync::mpsc::Receiver<crate::keys::Action>>,
    /// The menu bar itself, kept for as long as it should show.
    #[cfg(target_os = "macos")]
    pub(crate) menu_bar: Option<crate::menu::mac::MenuBar>,
    /// Where the settings page is (section, row, typing), for as
    /// long as its tab is open. The tab itself is one of the mux's.
    pub(crate) settings: Option<crate::settings::SettingsState>,
    /// The last action a key ran and the last one the menu bar ran,
    /// and when. A chord that is also a menu item's key must run its
    /// action once, whichever of the two the system delivers — or
    /// both.
    pub(crate) last_key_action: Option<(crate::keys::Action, std::time::Instant)>,
    /// See [`Self::last_key_action`].
    pub(crate) last_menu_action: Option<(crate::keys::Action, std::time::Instant)>,
    /// Opens a file in the desktop's text editor. A field so tests
    /// can stand in for the desktop.
    pub(crate) open_file: OpenFile,
    /// Hands a Cmd+clicked link to the desktop.
    pub(crate) opener: links::Opener,
    /// What the notice near the top of the window says: a question
    /// being asked, a passing message, and those waiting their turn.
    pub(crate) notices: crate::notices::Notices,
    /// The window, once created. Only for what truly needs one:
    /// asking for a redraw and setting the title. Size and scale live
    /// in `screen`.
    pub(crate) window: Option<Arc<Window>>,
    /// Size and scale of the drawing surface.
    pub(crate) screen: Screen,
    pub(crate) renderer: Option<flux_renderer::Renderer>,
    /// Tabs and panes (#40); every keystroke, PTY read, and render
    /// goes through the focused pane.
    pub(crate) mux: MuxState,
    /// This Flux's claim on the saved session, if it holds one. See
    /// `session.rs`.
    pub(crate) session: Option<session::Session>,
    /// When the saved layout is next to be written, if it is out of
    /// date.
    pub(crate) session_save_due: Option<std::time::Instant>,
    /// True from a restore until the first frame drawn with it.
    pub(crate) restore_unconfirmed: bool,
    /// The command history. Each pane's editor has a handle on this
    /// one store, so a command run in any pane is in all of them.
    pub(crate) base_history: CommandHistory,
    /// The shell's own history file, read again when a walk back
    /// through history starts, for what other terminals have run
    /// since. `None` in tests.
    pub(crate) shell_history: Option<flux_shell::history::HistoryFile>,
    /// Whether the focused pane was on the alt screen the last time
    /// `sync_raw_mode` looked — only there to notice the change. To
    /// ask "is a full-screen program in front?", call `raw_mode()`.
    pub(crate) was_raw_mode: bool,
    /// Whether the input bars as last drawn show a cursor. Compared
    /// with what belongs there when shell output arrives: a command
    /// starting or finishing changes it with no key pressed.
    pub(crate) bar_cursor_drawn: bool,
    /// Current keyboard modifier state, tracked via `ModifiersChanged` events.
    /// Needed for clipboard shortcuts (Cmd+V / Ctrl+Shift+V) since winit's
    /// `KeyEvent` doesn't carry modifier state directly.
    pub(crate) modifiers: ModifiersState,
    /// System clipboard handle. Lazily created so a clipboard init failure
    /// doesn't take down the whole app on startup.
    pub(crate) clipboard: Option<Clipboard>,
    /// Active overlay, if any. R6 introduces the field with only the
    /// `Hidden` variant; F7 / F14 add autocomplete and search intercepts
    /// that read this to decide whether to swallow a keystroke.
    pub(crate) popup: PopupState,
    pub(crate) autocomplete: Autocomplete,
    /// Text size as changed at runtime (`font_bigger` & co.), in
    /// points. Starts at `[font] size`; not written back to the config.
    pub(crate) font_size: f32,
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
    pub(crate) search: search::SearchBar,
    /// Sidebar shown? (Cmd+B toggles; `[sidebar] visible` seeds.)
    pub(crate) sidebar_visible: bool,
    /// The sidebar is a rail of icons (when shown at all), and how
    /// far the rail is open over the panes just now.
    pub(crate) sidebar_rail: bool,
    pub(crate) rail: crate::rail::Reveal,
    /// The rail was moving at the last look: one more draw is owed
    /// when it stops, to land exactly open or closed.
    pub(crate) rail_was_moving: bool,
    /// Tests run the clock forward by this much, so a rail can be
    /// seen open without waiting for it.
    #[cfg(test)]
    pub(crate) clock_ahead: std::time::Duration,
    /// A sidebar entry is drawn with a sliding bar: frames are owed
    /// while it is. And when the sliding is counted from.
    pub(crate) sweeping: bool,
    pub(crate) sweep_from: std::time::Instant,
    /// The window is wholly covered or off screen (the system says
    /// so): nothing in it is animated.
    pub(crate) window_hidden: bool,
    /// A blinking cursor: whether it shows just now, and when it
    /// next turns over. `None` when the cursor does not blink.
    pub(crate) cursor_on: bool,
    pub(crate) cursor_turns_at: Option<std::time::Instant>,
    /// The last line painted in the input box and its paint: a line
    /// is painted when it changes, not each time the box is redrawn
    /// (a blinking cursor redraws it twice a second).
    pub(crate) painted_line: Option<(PaintedFor, Vec<flux_renderer::InputPaint>)>,
    /// Folders where looking for files as the command line is typed
    /// has been slow (a mount that hangs): not looked in again.
    pub(crate) slow_folders: std::collections::HashSet<std::path::PathBuf>,
    /// The card beside the completion menu, and the entry it is
    /// about: looked up on disk when the menu moves to another.
    pub(crate) menu_detail: Option<(std::path::PathBuf, flux_renderer::MenuDetail)>,
    /// The history panel's rows, as places in the history: what a
    /// click on a row takes.
    pub(crate) history_shown: Vec<usize>,
    /// Which of the completion menu's candidates is its first row:
    /// the menu shows only as many as fit above the cursor.
    pub(crate) menu_first: usize,
    /// How the focused input box was last painted, for tests to read.
    #[cfg(test)]
    pub(crate) input_paint: Vec<flux_renderer::InputPaint>,
    /// Last sidebar state pushed to the renderer — skip identical
    /// rebuilds during output floods.
    pub(crate) last_sidebar: Option<SidebarState>,
    /// When the event loop must wake by itself to refresh the sidebar
    /// (a program's name settling, or it going quiet).
    pub(crate) sidebar_wakeup: Option<std::time::Instant>,
    /// Sidebar entry under the pointer — it shows a close button.
    pub(crate) sidebar_hover: Option<usize>,
    /// The card on show beside the hovered entry, and where: what
    /// was last handed to the renderer.
    pub(crate) last_card: Option<(flux_renderer::SidebarCard, u32, u32)>,
    /// Fractional scroll remainder from trackpad pixel deltas — whole
    /// lines are consumed per wheel event, the rest accumulates here.
    pub(crate) scroll_accum: f32,
    /// Set when the last tab's shell exits (PTY EOF) — the event loop
    /// shuts the app down on the next wake. A shell exiting in one of
    /// several tabs just closes that tab.
    pub(crate) shell_exited: bool,
    /// Click/drag tracking for mouse selection (F12). The selection
    /// itself lives in `TerminalState` (content-anchored, survives
    /// scrolling) — see mouse.rs.
    pub(crate) mouse: mouse::MouseState,
}

impl App {
    /// The focused pane's terminal, if any pane exists yet.
    pub(crate) fn terminal(&self) -> Option<&TerminalState> {
        self.mux.focused_pane().map(|pane| &pane.terminal)
    }

    /// True when a full-screen program (vim, less, fzf) owns the
    /// focused pane: keystrokes go straight to the PTY and the pane's
    /// input bar is gone. Asked of the pane each time, so it cannot
    /// lag behind a focus change.
    pub(crate) fn raw_mode(&self) -> bool {
        self.terminal().is_some_and(TerminalState::is_alt_screen)
    }

    /// The focused pane (PTY + terminal + editor together — one
    /// borrow, so callers can use all sides without fighting the
    /// borrow checker).
    pub(crate) fn pane_mut(&mut self) -> Option<&mut Pane> {
        self.mux.focused_pane_mut()
    }

    /// The focused pane's input editor.
    pub(crate) fn input_mut(&mut self) -> Option<&mut InputEditor> {
        self.mux.focused_pane_mut().map(|pane| &mut pane.input)
    }

    /// Immutable view of the focused pane's editor.
    pub(crate) fn input_ref(&self) -> Option<&InputEditor> {
        self.mux.focused_pane().map(|pane| &pane.input)
    }

    /// The display's scale changed (the window moved to another
    /// monitor); `size` is the window's size in the new pixels.
    pub(crate) fn on_scale_changed(&mut self, scale: f32, size: (u32, u32)) {
        self.screen.width = size.0;
        self.screen.height = size.1;
        self.handle_scale_change(scale);
    }

    // ---- mouse entry points ----
    //
    // What `window_event` calls for each mouse event. An open overlay
    // is modal for the mouse too: nothing behind it may be clicked,
    // dragged or scrolled.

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

    pub(crate) fn on_mouse_wheel(&mut self, delta: winit::event::MouseScrollDelta) {
        if self.overlay_open() {
            self.handle_overlay_wheel(delta);
        } else if self.sidebar_rail && self.pointer_on_sidebar() {
            // A rail lies over the panes: it does not scroll, and
            // what it covers must not. (Over the full panel, which
            // covers nothing, the wheel scrolls the pane as before.)
        } else if self.settings_shown() && self.handle_settings_wheel(delta) {
            // The page scrolled.
        } else {
            self.handle_mouse_wheel(delta);
        }
    }

    pub(crate) fn on_cursor_moved(&mut self, position: winit::dpi::PhysicalPosition<f64>) {
        if self.mouse.sidebar_drag.is_some() {
            // The edge of the sidebar is held: the move is its, and
            // nothing under the pointer hears of it.
            self.mouse.last_cursor_pos = position;
            self.mouse.in_window = true;
            if self.drag_sidebar_edge(position.x) {
                return;
            }
        }
        self.route_cursor_moved(position);
        self.show_pointer_shape();
    }

    fn route_cursor_moved(&mut self, position: winit::dpi::PhysicalPosition<f64>) {
        if self.overlay_open() {
            // Keep tracking the pointer: the first click after the
            // overlay closes must land where the pointer is.
            self.mouse.last_cursor_pos = position;
            self.mouse.in_window = true;
            self.handle_overlay_pointer();
        } else if self.settings_shown() {
            // Over the page, nothing under it is hovered; beside it,
            // the sidebar still is.
            self.mouse.last_cursor_pos = position;
            self.mouse.in_window = true;
            let over_page = self.handle_settings_pointer();
            let tab = (!over_page).then(|| self.tab_under_pointer()).flatten();
            self.set_sidebar_hover(tab);
            self.aim_rail();
        } else {
            self.handle_mouse_moved(position);
        }
    }

    pub(crate) fn on_cursor_left(&mut self) {
        self.mouse.in_window = false;
        self.show_pointer_shape();
        self.set_sidebar_hover(None);
        self.aim_rail();
        if self.overlay_open() {
            self.handle_overlay_pointer();
        }
    }

    pub(crate) fn on_mouse_button(
        &mut self,
        state: winit::event::ElementState,
        button: winit::event::MouseButton,
    ) {
        // The release of a held sidebar edge, whatever has opened
        // over the window since it was taken hold of.
        if state == winit::event::ElementState::Released
            && self.mouse.sidebar_drag.is_some()
            && self.sidebar_edge_button(state, button)
        {
            return;
        }
        if self.overlay_open() {
            match state {
                winit::event::ElementState::Pressed => self.handle_overlay_mouse_press(button),
                // The release of a press the overlay took and stayed
                // open for. (When the press closed it, the release
                // comes by the path below and is swallowed there.)
                winit::event::ElementState::Released => self.mouse.swallow_release = false,
            }
            return;
        }
        // The sidebar's edge, beside the panes or the settings page.
        if self.sidebar_edge_button(state, button) {
            return;
        }
        if self.settings_shown()
            && state == winit::event::ElementState::Pressed
            && self.handle_settings_press(button)
        {
            return;
        }
        // The release of the press that closed an overlay (or hit the
        // sidebar) is not a click on what was under it.
        let swallowed = std::mem::take(&mut self.mouse.swallow_release);
        if swallowed && state == winit::event::ElementState::Released {
            return;
        }
        self.handle_mouse_input(state, button);
    }

    #[expect(
        clippy::too_many_lines,
        reason = "one line for each field of `App`; goes when `App` is split into parts"
    )]
    pub(crate) fn new(
        config: FluxConfig,
        wake: Arc<dyn Fn() + Send + Sync>,
        history: CommandHistory,
    ) -> Self {
        let keymap = Keymap::defaults().with_overrides(&config.keys);
        let themes = crate::theme::Themes::built_in();
        let (theme, theme_problems) = config.theme.resolve_with(&themes);
        Self {
            themes,
            theme,
            theme_problems,
            watch: None,
            font_size: config.font.size,
            sidebar_visible: config.sidebar.visible,
            sidebar_rail: config.sidebar.rail,
            rail: crate::rail::Reveal::closed(std::time::Instant::now()),
            rail_was_moving: false,
            #[cfg(test)]
            clock_ahead: std::time::Duration::ZERO,
            sweeping: false,
            window_hidden: false,
            sweep_from: std::time::Instant::now(),
            cursor_on: true,
            cursor_turns_at: config
                .cursor
                .blink
                .then(|| std::time::Instant::now() + CURSOR_BLINK),
            painted_line: None,
            slow_folders: std::collections::HashSet::new(),
            menu_detail: None,
            history_shown: Vec::new(),
            menu_first: 0,
            #[cfg(test)]
            input_paint: Vec::new(),
            last_sidebar: None,
            sidebar_hover: None,
            last_card: None,
            sidebar_wakeup: None,
            keymap,
            config,
            wake,
            open_file: Arc::new(crate::platform::open_in_editor),
            opener: Arc::new(crate::platform::open_link),
            notices: crate::notices::Notices::default(),
            window: None,
            screen: Screen::default(),
            renderer: None,
            mux: MuxState::new(),
            base_history: history,
            shell_history: None,
            was_raw_mode: false,
            bar_cursor_drawn: false,
            modifiers: ModifiersState::empty(),
            clipboard: None,
            popup: PopupState::Hidden,
            autocomplete: Autocomplete::default(),
            palette: crate::palette::Palette::default(),
            theme_picker: crate::theme_picker::ThemePicker::default(),
            theme_before_pick: None,
            theme_faults_unsaid: false,
            search: search::SearchBar::default(),
            session: None,
            session_save_due: None,
            restore_unconfirmed: false,
            scroll_accum: 0.0,
            shell_exited: false,
            mouse: mouse::MouseState::default(),
            menu_actions: None,
            #[cfg(target_os = "macos")]
            menu_bar: None,
            settings: None,
            last_key_action: None,
            last_menu_action: None,
        }
    }
}

impl ApplicationHandler for App {
    fn resumed(&mut self, event_loop: &ActiveEventLoop) {
        if self.window.is_some() {
            return;
        }

        if let Err(e) = self.initialize(event_loop) {
            log::error!("Failed to initialize: {e}");
            event_loop.exit();
        }
    }

    fn window_event(
        &mut self,
        event_loop: &ActiveEventLoop,
        _window_id: WindowId,
        event: WindowEvent,
    ) {
        match event {
            WindowEvent::CloseRequested => {
                event_loop.exit();
            }

            WindowEvent::Resized(size) => {
                self.handle_resize(size.width, size.height);
            }

            WindowEvent::ScaleFactorChanged { scale_factor, .. } => {
                // The window already has its size for the new scale
                // (the `Resized` that says so comes right after). Lay
                // out with both new values, not the new scale against
                // the old size — that resized every shell twice.
                let Some(window) = &self.window else {
                    log::error!("scale change with no window; ignoring");
                    return;
                };
                let size = window.inner_size();
                self.on_scale_changed(num::f32_from_f64(scale_factor), (size.width, size.height));
            }

            WindowEvent::Occluded(hidden) => {
                self.window_hidden = hidden;
                if !hidden {
                    // Back in view: draw where things have got to.
                    self.update_sidebar();
                    self.request_redraw();
                }
            }
            WindowEvent::RedrawRequested => {
                self.handle_redraw();
            }

            WindowEvent::KeyboardInput {
                event,
                is_synthetic: false,
                ..
            } => {
                // Only presses do anything; releases are dropped here.
                if event.state == winit::event::ElementState::Pressed {
                    self.handle_keyboard(&KeyInput::from_event(&event));
                }
            }

            WindowEvent::ModifiersChanged(new) => {
                self.modifiers = new.state();
            }

            WindowEvent::MouseWheel { delta, .. } => self.on_mouse_wheel(delta),

            WindowEvent::CursorMoved { position, .. } => self.on_cursor_moved(position),

            WindowEvent::CursorLeft { .. } => self.on_cursor_left(),

            // The button's release may go to whatever took the
            // keyboard: a held sidebar edge is let go here.
            WindowEvent::Focused(false) => self.end_sidebar_drag(),

            WindowEvent::MouseInput { state, button, .. } => self.on_mouse_button(state, button),

            _ => {}
        }
    }

    /// Runs after every batch of events, just before the loop sleeps.
    ///
    /// Two things about a running pane change with no event to say so:
    /// the program the shell just started becomes the foreground (and
    /// can be named), and a program that stays silent turns from
    /// working to waiting. The loop sleeps until the next such moment
    /// and redraws the sidebar when it comes. With nothing running it
    /// just waits.
    fn about_to_wait(&mut self, event_loop: &ActiveEventLoop) {
        let next = self.run_timers(self.now());
        event_loop.set_control_flow(match next {
            Some(at) => winit::event_loop::ControlFlow::WaitUntil(at),
            None => winit::event_loop::ControlFlow::Wait,
        });
    }

    /// The loop is ending: the window was closed, the app was quit,
    /// or the last tab went. Save what there is to come back to.
    fn exiting(&mut self, _event_loop: &ActiveEventLoop) {
        self.close_session();
    }

    fn user_event(&mut self, event_loop: &ActiveEventLoop, _event: ()) {
        // A wake-up is either shell output or a pick in the menu bar.
        self.run_menu_picks();
        // PTY output arrived — process and redraw
        self.process_pty_output();
        if self.shell_exited {
            log::info!("Shell exited — closing window");
            event_loop.exit();
            return;
        }
        self.request_redraw();
    }
}
