//! The terminals: the tabs and panes, what wakes the loop when one
//! of them has output, and the saved session.

use std::sync::Arc;
use std::time::Instant;

use flux_input::InputEditor;
use flux_terminal::state::TerminalState;
use winit::dpi::PhysicalPosition;

use super::session::Session;
use crate::mux::{MuxState, Page, Pane};

/// The tabs and panes with their shells, and what is kept of them
/// between runs.
pub(crate) struct Terminals {
    /// Wakes the event loop from another thread — each pane's PTY
    /// reader calls a clone of it when output arrives.
    pub(crate) wake: Arc<dyn Fn() + Send + Sync>,
    /// The shell `main` chose at launch, until the window opens:
    /// `App::initialize` takes it to make the local domain. Chosen
    /// once, so a `SHELL` that could not be used is warned of once.
    pub(crate) shell: Option<Box<dyn flux_shell::Shell>>,
    /// Tabs and panes (#40); every keystroke, PTY read, and render
    /// goes through the focused pane.
    pub(crate) mux: MuxState,
    /// This Flux's claim on the saved session, if it holds one. See
    /// `session.rs`.
    pub(crate) session: Option<Session>,
    /// When the saved layout is next to be written, if it is out of
    /// date.
    pub(crate) session_save_due: Option<Instant>,
    /// True from a restore until the first frame drawn with it.
    pub(crate) restore_unconfirmed: bool,
    /// Whether the focused pane was on the alt screen the last time
    /// `sync_raw_mode` looked — only there to notice the change. To
    /// ask "is a full-screen program in front?", call `raw_mode()`.
    pub(crate) was_raw_mode: bool,
}

impl Terminals {
    /// No tabs yet and no session claimed.
    pub(crate) fn new(wake: Arc<dyn Fn() + Send + Sync>) -> Self {
        Self {
            wake,
            shell: None,
            mux: MuxState::new(),
            session: None,
            session_save_due: None,
            restore_unconfirmed: false,
            was_raw_mode: false,
        }
    }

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

    /// The settings page is what the window is showing: its tab is
    /// the one in front.
    pub(crate) fn settings_shown(&self) -> bool {
        self.mux
            .focused_tab()
            .is_some_and(|tab| tab.page() == Some(Page::Settings))
    }

    /// True when any pane's chrome inputs (alt-screen state, editor
    /// line count) differ from the last layout — relayout needed.
    pub(crate) fn chrome_dirty(&self) -> bool {
        self.mux.focused_tab().is_some_and(|tab| {
            tab.visible_panes()
                .iter()
                .any(|pane| pane.chrome != (pane.boxless(), pane.input.line_count()))
        })
    }

    /// Which leaf of the current tab, pane or surface, a pixel lands
    /// in, if any.
    pub(crate) fn leaf_at_pixel(&self, pos: PhysicalPosition<f64>) -> Option<u64> {
        let tab = self.mux.focused_tab()?;
        tab.visible_leaves().into_iter().find_map(|leaf| {
            let r = leaf.viewport();
            let inside = pos.x >= f64::from(r.x)
                && pos.x < f64::from(r.x + r.width)
                && pos.y >= f64::from(r.y)
                && pos.y < f64::from(r.y + r.height);
            inside.then_some(leaf.id())
        })
    }

    /// Grid dimensions a new pane should get: those of the shell in
    /// front, until the layout gives it its own; 80x24 with no tab yet.
    pub(crate) fn grid_dims_for_new_pane(&self) -> (usize, usize) {
        self.shell_in_front().map_or((80, 24), |pane| {
            (pane.terminal.cols(), pane.terminal.rows())
        })
    }

    /// The shell the tab in front's work goes to: its focused pane, or,
    /// while a surface has the focus, the shell under it (see
    /// `Tab::shell_in_front`). For names, folders and sizes only: keys,
    /// paste and the wheel go to the focused pane, never to this.
    pub(crate) fn shell_in_front(&self) -> Option<&Pane> {
        self.mux
            .focused_tab()
            .and_then(crate::mux::Tab::shell_in_front)
    }

    /// True when keystrokes belong to the PTY rather than the Flux
    /// editor: alt-screen programs (vim, Claude Code), any command
    /// still executing per OSC 133 phase (sudo password prompts, REPLs,
    /// and interactive programs that never touch the alt screen), and
    /// always in a pane whose shell is a plain one. At the prompt of a
    /// shell Flux has integration for, the Flux editor owns the
    /// keyboard. Decided by the pane: see `Pane::program_has_keys`.
    pub(crate) fn pty_owns_keyboard(&self) -> bool {
        self.mux.focused_pane().is_some_and(Pane::program_has_keys)
    }

    /// The focused pane's input box is searching the history.
    pub(crate) fn searching_history(&self) -> bool {
        self.input_ref().is_some_and(|e| e.search_query().is_some())
    }
}
