//! Tab orchestration — create, close, switch (Sprint 2).
//!
//! Tabs live in the sidebar; each holds a tree of panes. The chords
//! that reach these functions are in `crate::keys` (press Cmd+/ for
//! the live list).

use anyhow::Context as _;
use flux_terminal::state::TerminalState;
use flux_types::num;

use crate::mux::{GroupsFull, NewPane, TabsFull};
use flux_renderer::NoticeTone;
use flux_terminal::SpawnSpec;

use super::App;
use crate::mux::SplitAxis;

use super::notice::short_path;
use super::quit::is_busy;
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
        let scrollback = self.prefs.config.scrollback.lines;
        let theme = self.prefs.theme.clone();
        let blocks = self.prefs.config.blocks.enabled;
        let wake = self.term.wake.clone();
        let history = self.typing.history.clone();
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
        self.pane_maker(self.term.grid_dims_for_new_pane())(spec)
    }

    /// The folder the shell in front of the front shell tab last
    /// reported (see `Tab::shell_in_front`). With a page in front, that
    /// of the shell the page was opened from.
    fn reported_folder(&self) -> Option<std::path::PathBuf> {
        self.term
            .mux
            .front_shell_tab()
            .and_then(|index| {
                let tab = self.term.mux.tabs.get(index);
                if tab.is_none() {
                    log::error!(
                        "the shell in front is tab {index}, and there are {} tabs",
                        self.term.mux.tabs.len()
                    );
                }
                tab
            })
            .and_then(|tab| tab.shell_in_front())
            .and_then(|pane| pane.folder())
            .map(std::path::Path::to_path_buf)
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
    /// started, that is said on screen too. A full mux is not tried
    /// again in the default folder: it would refuse there as well.
    pub(super) fn open_beside_focus(
        &mut self,
        what: &str,
        mut open: impl FnMut(&mut crate::mux::MuxState, NewPane) -> anyhow::Result<()>,
    ) {
        // Text being typed into the settings page is kept before
        // another tab takes its place.
        self.leaving_settings();
        let reported = self.reported_folder();
        let usable = reported.clone().filter(|folder| folder.is_dir());

        let new = self.new_pane(SpawnSpec {
            cwd: usable.clone(),
            ..SpawnSpec::default()
        });
        let mut result = open(&mut self.term.mux, new);
        let mut started_there = usable.is_some();
        // A full mux started nothing, and would not in any folder.
        if let (Err(e), Some(folder)) = (&result, &usable)
            && !e.is::<TabsFull>()
            && !e.is::<GroupsFull>()
        {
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
            result = open(&mut self.term.mux, new);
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
        self.close_tab_at(self.term.mux.current_tab);
    }

    /// Close tab `index` — the one on screen or any other (the
    /// sidebar's close button). Same two-step confirmation when a
    /// command is running in it.
    pub(super) fn close_tab_at(&mut self, index: usize) {
        let Some(tab) = self.term.mux.tabs.get(index) else {
            return;
        };
        if tab.page() == Some(crate::mux::Page::Settings) {
            // The page's state goes with its tab; text being typed
            // into it is kept first, as on any way out of the page.
            self.forget_settings();
        }
        let Some(tab) = self.term.mux.tabs.get(index) else {
            return;
        };
        // Keyed by the tab's id, not its position: positions shift when
        // another tab closes, and a confirmation armed for one tab must
        // never be spent on its neighbour.
        let target = ("tab", tab.id);
        let busy = tab.root.panes().into_iter().any(is_busy);
        let label = tab_name(tab);
        if busy && !self.take_close_confirmation(target) {
            let what = format!("\"{label}\"");
            self.arm_close_confirmation(target, &what);
            return;
        }
        // Closing anything spends whatever confirmation was armed.
        self.notices.drop_question();
        self.refresh_notice();

        // Closing the last shell is quitting: it asks when Quit would.
        if self.closing_asks_as_quit(index) {
            return self.request_quit();
        }

        let was_on_screen = index == self.term.mux.current_tab;
        if self.term.mux.close_tab(index) {
            return self.last_shell_gone();
        }
        if was_on_screen {
            self.after_tab_switch();
        } else {
            // The tab on screen did not change: leave its panes, its
            // search bar and its layout alone.
            self.update_sidebar();
            self.view.request_redraw();
            let now = self.now();
            self.term.session_changed(now);
        }
        // The list shifted under a pointer that did not move. Hover
        // whatever is there now, so its close button is live for the
        // next click (closing several tabs in a row, as in a browser).
        self.hover_under_pointer();
    }

    /// A shell exited: drop its pane; if that empties its tab, close
    /// the tab (and the app when it was the last one).
    pub(super) fn close_tab_with_pane(&mut self, pane_id: u64) {
        if let Some(renderer) = &mut self.view.renderer {
            renderer.remove_pane(pane_id);
        }
        self.forget_drawn_column(pane_id);
        match self.term.mux.remove_pane_anywhere(pane_id) {
            Some(tab_index) => {
                let was_current = tab_index == self.term.mux.current_tab;
                if self.term.mux.close_tab(tab_index) {
                    self.last_shell_gone();
                } else if was_current {
                    self.after_tab_switch();
                } else {
                    self.update_sidebar();
                    let now = self.now();
                    self.term.session_changed(now);
                }
            }
            None => self.after_tab_switch(),
        }
    }

    // ---- splits ----

    /// Split the shell in front: the focused pane, or the shell under
    /// a surface with the focus. The new shell goes right (Horizontal)
    /// or below (Vertical) and takes focus.
    pub(super) fn split_focused(&mut self, axis: SplitAxis) {
        let target = self.term.shell_in_front().map(|pane| pane.id);
        self.open_beside_focus("split", |mux, new| {
            let target = target.context("no shell is in front to split")?;
            mux.split_pane(target, axis, new).map(|_| ())
        });
    }

    /// Close the focused pane; closing a tab's last pane closes the tab.
    /// Same two-press confirmation as tabs when a command is running.
    pub(super) fn close_focused_pane(&mut self) {
        // A surface closes alone, whatever runs in the shells: it asks
        // nothing.
        if let Some(id) = self.surface_in_focus() {
            return self.close_surface(id);
        }
        // A tab's only pane IS the tab: close it as one, with one
        // confirmation. Asking for the pane and then for the tab made
        // each press cancel the other's confirmation, so a lone pane
        // with a running command could never be closed this way.
        let lone_pane = self
            .term
            .mux
            .focused_tab()
            .is_some_and(|tab| tab.root.panes().len() == 1);
        if lone_pane {
            self.close_current_tab();
            return;
        }
        let focused = self.term.mux.focused_pane().map(|p| p.id);
        let busy = self.term.mux.focused_pane().is_some_and(is_busy);
        if let Some(id) = focused
            && busy
            && !self.take_close_confirmation(("pane", id))
        {
            self.arm_close_confirmation(("pane", id), "this pane");
            return;
        }
        if self.term.mux.close_focused_pane() {
            self.close_current_tab();
            return;
        }
        if let Some(id) = focused {
            if let Some(renderer) = &mut self.view.renderer {
                renderer.remove_pane(id);
            }
            self.forget_drawn_column(id);
        }
        self.after_tab_switch();
    }

    /// Show the focused pane alone over the whole tab, or bring the
    /// others back. The hidden panes keep running. Does nothing in a
    /// tab with one pane.
    pub(super) fn toggle_pane_zoom(&mut self) {
        let toggled = self
            .term
            .mux
            .focused_tab_mut()
            .is_some_and(flux_mux::Tab::toggle_zoom);
        if toggled {
            self.after_tab_switch();
        }
    }

    /// Focus the pane in direction (dx, dy) from the focused one.
    ///
    /// Returns false when the tab has a single leaf: there is nowhere
    /// to go, so the key is not ours and falls through (at the prompt
    /// the arrow moves the cursor, as it did before panes took the
    /// leader+arrows chords). With splits the key is always consumed,
    /// even at an edge — an arrow that sometimes moves focus and
    /// sometimes the cursor would be worse.
    pub(super) fn focus_pane_direction(&mut self, dx: i32, dy: i32) -> bool {
        let Some(tab) = self.term.mux.focused_tab_mut() else {
            return false;
        };
        if tab.root.leaves().len() < 2 {
            return false;
        }
        // Toward an edge focus stays put, but the key still ends zoom:
        // either change needs the new layout drawn.
        let was_zoomed = tab.is_zoomed();
        let from = tab.focused_pane().map(|pane| pane.id);
        if tab.focus_direction(dx, dy) || was_zoomed {
            self.focus_left_shell(from);
            self.after_tab_switch();
        }
        true
    }

    /// Give leaf `id` of the current tab, pane or surface, the focus
    /// (mouse click), by the mux's one road: it ends a zoom on another
    /// leaf and notes the shell under a surface. Nothing when `id` has
    /// the focus already or is not in the tab.
    pub(super) fn focus_leaf(&mut self, id: u64) {
        let focused = self.term.mux.focused_tab().map(|tab| tab.focus);
        let from = self.term.mux.focused_pane().map(|pane| pane.id);
        if focused != Some(id) && self.term.mux.focus_leaf(id) {
            self.focus_left_shell(from);
            self.after_tab_switch();
        }
    }

    pub(super) fn select_tab(&mut self, index: usize) {
        self.leaving_settings();
        if self.term.mux.select_tab(index) {
            self.after_tab_switch();
        }
    }

    pub(super) fn cycle_tab(&mut self, step: i32) {
        self.leaving_settings();
        if self.term.mux.cycle_tab(step) {
            self.after_tab_switch();
        }
    }

    /// Arm a close confirmation for `target` and show a notice that
    /// names `what` a second press closes.
    fn arm_close_confirmation(&mut self, target: (&'static str, u64), what: &str) {
        let now = self.now();
        self.notices.ask(
            target,
            format!("a command is still running — press again to close {what}"),
            now,
        );
        self.refresh_notice();
        self.view.request_redraw();
    }

    /// True (and disarms) if `target` was armed within the window.
    fn take_close_confirmation(&mut self, target: (&'static str, u64)) -> bool {
        let now = self.now();
        let armed = self.notices.answer(target, now);
        self.refresh_notice();
        armed
    }

    /// Everything that must happen when the focused tab changes (or
    /// the tab count does): re-fit the pane to the window, re-sync
    /// raw-mode chrome, window title, tab bar, and both displays.
    pub(super) fn after_tab_switch(&mut self) {
        // The search bar is per-pane state; don't carry it across.
        if matches!(self.overlays.popup, super::PopupState::Search) {
            self.close_search();
        }
        // Nor the completion menu, to a surface that types nothing.
        if matches!(self.overlays.popup, super::PopupState::Autocomplete)
            && self.surface_in_focus().is_some()
        {
            self.dismiss_popup();
        }
        // "This pane" in a close warning means the focused pane. This
        // runs for more than tab switches (zoom, another pane's shell
        // exiting), so drop the warning only when focus has left that
        // pane. A warning that names a tab still makes sense from
        // another tab, so that one stays.
        let focused = self.term.mux.focused_pane().map(|pane| pane.id);
        if let Some(("pane", armed)) = self.notices.asked_about()
            && focused != Some(armed)
        {
            self.notices.drop_question();
        }
        // Arriving on the settings page by any road — its key, a
        // click on its tab, the tab keys, a neighbor closing.
        if self.term.settings_shown() {
            self.arrive_on_settings();
        }
        // Panes of the previous tab (or a closed pane) must not linger.
        if let Some(renderer) = &mut self.view.renderer {
            renderer.clear_panes();
        }
        self.forget_drawn_columns();
        self.apply_window_layout();
        self.sync_raw_mode();
        self.apply_focused_title();
        self.update_sidebar();
        // The rows may have moved under a pointer that did not.
        self.hover_under_pointer();
        self.update_display();
        self.update_input_display();
        self.view.request_redraw();
        // The tabs may have changed: keep the saved layout current.
        let now = self.now();
        self.term.session_changed(now);
        self.ask_git_if_front_moved();
    }

    /// Window title follows the focused tab.
    pub(super) fn apply_focused_title(&self) {
        let title = self.window_title();
        if let Some(window) = &self.view.window {
            window.set_title(&title);
        }
    }

    /// The window's title: the focused tab's label, or the config's
    /// title with no tab. The tab's group has no say in it.
    pub(super) fn window_title(&self) -> String {
        self.term
            .mux
            .focused_tab()
            .map_or_else(|| self.prefs.config.window.title.clone(), tab_label)
    }
}
