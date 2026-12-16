//! Tab orchestration — create, close, switch (Sprint 2).
//!
//! Tabs live in the sidebar; each holds a tree of panes. The chords
//! that reach these functions are in `crate::keys` (press Cmd+/ for
//! the live list).

use flux_terminal::state::TerminalState;
use flux_types::num;

use crate::mux::NewPane;
use flux_renderer::NoticeTone;
use flux_terminal::SpawnSpec;

use super::App;
use crate::mux::SplitAxis;

pub(super) use super::sidebar::short_path;
use super::sidebar::{tab_label, tab_name};

impl App {
    /// A maker of panes of `size` (columns, rows): each gets a
    /// terminal carrying the config and an editor with the history.
    /// It owns what it needs, so it can be used while the mux is
    /// borrowed.
    pub(super) fn pane_maker(
        &self,
        size: (usize, usize),
    ) -> impl FnMut(SpawnSpec) -> NewPane + use<> {
        let (cols, rows) = (size.0.max(1), size.1.max(1));
        let scrollback = self.config.scrollback.lines;
        let theme = self.theme.clone();
        let blocks = self.config.blocks.enabled;
        let wake = self.wake.clone();
        let history = self.base_history.clone();
        move |spec| {
            let mut terminal = TerminalState::new(cols, rows, scrollback, theme.clone());
            terminal.set_blocks_enabled(blocks);
            let wake = wake.clone();
            NewPane {
                domain_id: 0,
                spec,
                cols: num::u16_from_usize(cols),
                rows: num::u16_from_usize(rows),
                wake: Box::new(move || wake()),
                terminal,
                input: flux_input::InputEditor::with_history(history.clone()),
            }
        }
    }

    /// What a new pane beside the focused one starts with: that
    /// pane's grid size, until the layout gives it its own.
    fn new_pane(&self, spec: SpawnSpec) -> NewPane {
        self.pane_maker(self.grid_dims_for_new_pane())(spec)
    }

    /// Open a new tab or split (`what` names it for messages; `open`
    /// adds the pane to the mux) with its shell in the focused pane's
    /// folder, as that pane's shell last reported it. With no folder
    /// reported (no shell integration, or no pane yet) the domain
    /// picks.
    ///
    /// A reported folder may be unusable: deleted, a path on another
    /// machine reported through ssh, or closed to this user. The
    /// shell then starts where the domain picks, sooner than not at
    /// all, and a notice says so once it has. If nothing can be
    /// started, that is said on screen too.
    fn open_beside_focus(
        &mut self,
        what: &str,
        mut open: impl FnMut(&mut crate::mux::MuxState, NewPane) -> anyhow::Result<()>,
    ) {
        // Text being typed into the settings page is kept before
        // another tab takes its place.
        self.leaving_settings();
        // With a page in front, the folder is that of the shell the
        // page was opened from.
        let reported = self
            .mux
            .front_shell_tab()
            .and_then(|index| {
                let tab = self.mux.tabs.get(index);
                if tab.is_none() {
                    log::error!(
                        "the shell in front is tab {index}, and there are {} tabs",
                        self.mux.tabs.len()
                    );
                }
                tab
            })
            .and_then(|tab| tab.focused_pane())
            .and_then(|pane| pane.folder())
            .map(std::path::Path::to_path_buf);
        let usable = reported.clone().filter(|folder| folder.is_dir());

        let new = self.new_pane(SpawnSpec {
            cwd: usable.clone(),
            ..SpawnSpec::default()
        });
        let mut result = open(&mut self.mux, new);
        let mut started_there = usable.is_some();
        if let (Err(e), Some(folder)) = (&result, &usable) {
            // Debug form: the path came from terminal output and may
            // hold escape bytes that have no place in a log.
            #[expect(
                clippy::unnecessary_debug_formatting,
                reason = "the path came from terminal output; the debug form escapes bytes that have no place in a log"
            )]
            {
                log::warn!("new {what} would not start in {folder:?}: {e:#}");
            }
            started_there = false;
            let new = self.new_pane(SpawnSpec::default());
            result = open(&mut self.mux, new);
        }
        match result {
            Ok(()) => {
                self.after_tab_switch();
                // A folder was known and the shell is not in it.
                if let Some(folder) = reported.filter(|_| !started_there) {
                    self.flash_notice(
                        format!(
                            "opened in the default folder — could not start in {}",
                            short_path(&folder)
                        ),
                        NoticeTone::Info,
                    );
                }
            }
            Err(e) => {
                log::error!("new {what} failed: {e:#}");
                // The full error is in the log; the notice has one line.
                let why: String = e.to_string().chars().take(60).collect();
                self.flash_notice(
                    format!("could not open a new {what}: {why}"),
                    NoticeTone::Warning,
                );
            }
        }
    }

    /// Open a new tab with a fresh shell, in the focused pane's
    /// folder, and focus it.
    pub(super) fn new_tab(&mut self) {
        self.open_beside_focus("tab", |mux, new| mux.create_tab(new).map(|_| ()));
    }

    /// Close the focused tab; the app exits when the last one goes.
    /// If any pane in the tab has a command running, the first press
    /// only warns (title flashes "press again to close"); a second
    /// press within `CONFIRM_WINDOW` closes (#58).
    pub(super) fn close_current_tab(&mut self) {
        self.close_tab_at(self.mux.current_tab);
    }

    /// Close tab `index` — the one on screen or any other (the
    /// sidebar's close button). Same two-step confirmation when a
    /// command is running in it.
    pub(super) fn close_tab_at(&mut self, index: usize) {
        let Some(tab) = self.mux.tabs.get(index) else {
            return;
        };
        if tab.page() == Some(crate::mux::Page::Settings) {
            // The page's state goes with its tab; text being typed
            // into it is kept first, as on any way out of the page.
            self.forget_settings();
        }
        let Some(tab) = self.mux.tabs.get(index) else {
            return;
        };
        // Keyed by the tab's id, not its position: positions shift when
        // another tab closes, and a confirmation armed for one tab must
        // never be spent on its neighbour.
        let target = ("tab", tab.id);
        let busy = tab.root.panes().iter().any(|p| p.terminal.is_executing());
        let label = tab_name(tab);
        if busy && !self.take_close_confirmation(target) {
            let what = format!("\"{label}\"");
            self.arm_close_confirmation(target, &what);
            return;
        }
        // Closing anything spends whatever confirmation was armed.
        self.notices.drop_question();
        self.refresh_notice();

        let was_on_screen = index == self.mux.current_tab;
        if self.mux.close_tab(index) {
            self.shell_exited = true;
            self.request_redraw();
            return;
        }
        if was_on_screen {
            self.after_tab_switch();
        } else {
            // The tab on screen did not change: leave its panes, its
            // search bar and its layout alone.
            self.update_sidebar();
            self.request_redraw();
            self.session_changed();
        }
        // The list shifted under a pointer that did not move. Hover
        // whatever is there now, so its close button is live for the
        // next click (closing several tabs in a row, as in a browser).
        self.set_sidebar_hover(self.tab_under_pointer());
    }

    /// A shell exited: drop its pane; if that empties its tab, close
    /// the tab (and the app when it was the last one).
    pub(super) fn close_tab_with_pane(&mut self, pane_id: u64) {
        if let Some(renderer) = &mut self.renderer {
            renderer.remove_pane(pane_id);
        }
        match self.mux.remove_pane_anywhere(pane_id) {
            Some(tab_index) => {
                let was_current = tab_index == self.mux.current_tab;
                if self.mux.close_tab(tab_index) {
                    self.shell_exited = true;
                    self.request_redraw();
                } else if was_current {
                    self.after_tab_switch();
                } else {
                    self.update_sidebar();
                    self.session_changed();
                }
            }
            None => self.after_tab_switch(),
        }
    }

    // ---- splits ----

    /// Split the focused pane; the new shell goes right (Horizontal)
    /// or below (Vertical) and takes focus.
    pub(super) fn split_focused(&mut self, axis: SplitAxis) {
        self.open_beside_focus("split", |mux, new| mux.split_focused(axis, new).map(|_| ()));
    }

    /// Close the focused pane; closing a tab's last pane closes the tab.
    /// Same two-press confirmation as tabs when a command is running.
    pub(super) fn close_focused_pane(&mut self) {
        // A tab's only pane IS the tab: close it as one, with one
        // confirmation. Asking for the pane and then for the tab made
        // each press cancel the other's confirmation, so a lone pane
        // with a running command could never be closed this way.
        let lone_pane = self
            .mux
            .focused_tab()
            .is_some_and(|tab| tab.root.panes().len() == 1);
        if lone_pane {
            self.close_current_tab();
            return;
        }
        let focused = self.mux.focused_pane().map(|p| p.id);
        let busy = self
            .mux
            .focused_pane()
            .is_some_and(|p| p.terminal.is_executing());
        if let Some(id) = focused
            && busy
            && !self.take_close_confirmation(("pane", id))
        {
            self.arm_close_confirmation(("pane", id), "this pane");
            return;
        }
        if self.mux.close_focused_pane() {
            self.close_current_tab();
            return;
        }
        if let (Some(renderer), Some(id)) = (&mut self.renderer, focused) {
            renderer.remove_pane(id);
        }
        self.after_tab_switch();
    }

    /// Show the focused pane alone over the whole tab, or bring the
    /// others back. The hidden panes keep running. Does nothing in a
    /// tab with one pane.
    pub(super) fn toggle_pane_zoom(&mut self) {
        let toggled = self
            .mux
            .focused_tab_mut()
            .is_some_and(flux_mux::Tab::toggle_zoom);
        if toggled {
            self.after_tab_switch();
        }
    }

    /// Open the config file in the desktop's text editor
    /// (`open_config`). Flux reads it at startup, so the notice says
    /// when an edit takes effect.
    pub(super) fn open_config_file(&mut self) {
        let path = crate::platform::config_file();
        match (self.open_file)(&path) {
            // The opener has only been started: say what is happening,
            // not that it worked.
            Ok(()) => self.flash_notice(
                "opening the config file — a theme change applies when you save".into(),
                NoticeTone::Info,
            ),
            Err(e) => {
                log::error!("could not open {}: {e}", path.display());
                self.flash_notice(
                    format!("could not open the config file: {e}"),
                    NoticeTone::Warning,
                );
            }
        }
    }

    /// Focus the pane in direction (dx, dy) from the focused one.
    ///
    /// Returns false when the tab has a single pane: there is nowhere
    /// to go, so the key is not ours and falls through (at the prompt
    /// the arrow moves the cursor, as it did before panes took the
    /// leader+arrows chords). With splits the key is always consumed,
    /// even at an edge — an arrow that sometimes moves focus and
    /// sometimes the cursor would be worse.
    pub(super) fn focus_pane_direction(&mut self, dx: i32, dy: i32) -> bool {
        let Some(tab) = self.mux.focused_tab_mut() else {
            return false;
        };
        if tab.root.panes().len() < 2 {
            return false;
        }
        // Toward an edge focus stays put, but the key still ends zoom:
        // either change needs the new layout drawn.
        let was_zoomed = tab.is_zoomed();
        if tab.focus_direction(dx, dy) || was_zoomed {
            self.after_tab_switch();
        }
        true
    }

    /// Focus pane `id` in the current tab (mouse click).
    pub(super) fn focus_pane(&mut self, id: u64) {
        if let Some(tab) = self.mux.focused_tab_mut()
            && tab.root.contains(id)
            && tab.focus != id
        {
            // Only visible panes can be clicked, so this is a no-op
            // today; it keeps "the zoomed pane is the focused one" true
            // whoever calls this next.
            tab.unzoom();
            tab.focus = id;
            self.after_tab_switch();
        }
    }

    pub(super) fn select_tab(&mut self, index: usize) {
        self.leaving_settings();
        if self.mux.select_tab(index) {
            self.after_tab_switch();
        }
    }

    pub(super) fn cycle_tab(&mut self, step: i32) {
        self.leaving_settings();
        if self.mux.cycle_tab(step) {
            self.after_tab_switch();
        }
    }

    /// Arm a close confirmation for `target` and show a notice that
    /// names `what` a second press closes.
    fn arm_close_confirmation(&mut self, target: (&'static str, u64), what: &str) {
        self.notices.ask(
            target,
            format!("a command is still running — press again to close {what}"),
            std::time::Instant::now(),
        );
        self.refresh_notice();
        self.request_redraw();
    }

    /// True (and disarms) if `target` was armed within the window.
    fn take_close_confirmation(&mut self, target: (&'static str, u64)) -> bool {
        let armed = self.notices.answer(target, std::time::Instant::now());
        self.refresh_notice();
        armed
    }

    /// Everything that must happen when the focused tab changes (or
    /// the tab count does): re-fit the pane to the window, re-sync
    /// raw-mode chrome, window title, tab bar, and both displays.
    pub(super) fn after_tab_switch(&mut self) {
        // The search bar is per-pane state; don't carry it across.
        if matches!(self.popup, super::PopupState::Search) {
            self.close_search();
        }
        // "This pane" in a close warning means the focused pane. This
        // runs for more than tab switches (zoom, another pane's shell
        // exiting), so drop the warning only when focus has left that
        // pane. A warning that names a tab still makes sense from
        // another tab, so that one stays.
        let focused = self.mux.focused_pane().map(|pane| pane.id);
        if let Some(("pane", armed)) = self.notices.asked_about()
            && focused != Some(armed)
        {
            self.notices.drop_question();
        }
        // Arriving on the settings page by any road — its key, a
        // click on its tab, the tab keys, a neighbor closing.
        if self.settings_shown() {
            self.arrive_on_settings();
        }
        // Panes of the previous tab (or a closed pane) must not linger.
        if let Some(renderer) = &mut self.renderer {
            renderer.clear_panes();
        }
        self.apply_window_layout();
        self.sync_raw_mode();
        self.apply_focused_title();
        self.update_sidebar();
        self.update_display();
        self.update_input_display();
        self.request_redraw();
        // The tabs may have changed: keep the saved layout current.
        self.session_changed();
    }

    /// Window title follows the focused tab.
    pub(super) fn apply_focused_title(&self) {
        let title = self
            .mux
            .focused_tab()
            .map_or_else(|| self.config.window.title.clone(), tab_label);
        if let Some(window) = &self.window {
            window.set_title(&title);
        }
    }

    /// Grid dimensions a new pane should get — same math as
    /// `apply_window_layout`, evaluated for the current window.
    fn grid_dims_for_new_pane(&self) -> (usize, usize) {
        self.mux.focused_pane().map_or((80, 24), |pane| {
            (pane.terminal.cols(), pane.terminal.rows())
        })
    }
}
