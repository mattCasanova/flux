//! Tab orchestration — create, close, switch (Sprint 2).
//!
//! Tabs live in the sidebar; each holds a tree of panes. The chords
//! that reach these functions are in `crate::keys` (press Cmd+/ for
//! the live list).

use flux_terminal::state::TerminalState;

use crate::mux::{Activity, Attention, NewPane};
use flux_renderer::{NoticeTone, TabStatus};
use flux_terminal::SpawnSpec;

use super::App;
use crate::mux::SplitAxis;

/// How long a "press again to close" confirmation stays armed.
const CONFIRM_WINDOW: std::time::Duration = std::time::Duration::from_secs(3);
/// Whether something shown at `at` for `window` is still current at
/// `now`. One rule for the notice text, the wake-up and the second
/// press: gone at the deadline itself.
fn live(at: std::time::Instant, window: std::time::Duration, now: std::time::Instant) -> bool {
    now.saturating_duration_since(at) < window
}

/// How long a passing message (see `flash_notice`) stays current.
pub(super) const FLASH_WINDOW: std::time::Duration = std::time::Duration::from_secs(4);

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
                cols: cols as u16,
                rows: rows as u16,
                wake: Box::new(move || wake()),
                terminal,
                input: flux_input::InputEditor::with_history(history.clone()),
            }
        }
    }

    /// What a new pane beside the focused one starts with: that
    /// pane's grid size, until the layout gives it its own.
    fn new_pane(&mut self, spec: SpawnSpec) -> NewPane {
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
        let reported = self
            .mux
            .focused_pane()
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
            log::warn!("new {what} would not start in {folder:?}: {e:#}");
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
        // The entry after the last tab is the settings page's.
        if self.settings.is_some() && index == self.mux.tabs.len() {
            return self.close_settings();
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
        self.close_confirm = None;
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
            .map(|p| p.terminal.is_executing())
            .unwrap_or(false);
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
            .is_some_and(|tab| tab.toggle_zoom());
        if toggled {
            self.after_tab_switch();
        }
    }

    /// The one-line notice that belongs on screen now: a close
    /// confirmation while it is armed, else "zoomed" for as long as
    /// the tab hides panes (a pane that fills the tab must never be
    /// mistaken for the only one), else nothing.
    pub(crate) fn notice_text(&self, now: std::time::Instant) -> Option<String> {
        self.notice(now).map(|(text, _)| text)
    }

    /// [`Self::notice_text`] with how it should read: a question or a
    /// failure as a warning, a plain fact as information.
    pub(crate) fn notice(&self, now: std::time::Instant) -> Option<(String, NoticeTone)> {
        if let Some((_, at)) = self.close_confirm
            && live(at, CONFIRM_WINDOW, now)
        {
            return Some((self.close_notice.clone(), NoticeTone::Warning));
        }
        if let Some((text, tone, at)) = &self.flash
            && live(*at, FLASH_WINDOW, now)
        {
            return Some((text.clone(), *tone));
        }
        let hidden = self.mux.focused_tab().map_or(0, |tab| tab.hidden_panes());
        (hidden > 0).then(|| {
            let panes = if hidden == 1 { "pane" } else { "panes" };
            (
                format!("zoomed — {hidden} {panes} hidden"),
                NoticeTone::Info,
            )
        })
    }

    /// Say on screen what was wrong with the theme, if anything: the
    /// first fault and a count of the rest, all of which are in the
    /// log. Shown after any notice already up, not over it: at launch
    /// the session may have had something to say first.
    pub(crate) fn report_theme_problems(&mut self) {
        let Some(first) = self.theme_problems.first() else {
            return;
        };
        for problem in &self.theme_problems {
            log::warn!("{problem}");
        }
        let more = match self.theme_problems.len() - 1 {
            0 => String::new(),
            n => format!(" (+{n} more in the log)"),
        };
        // One line: cut the fault, never the count.
        let room = 96usize.saturating_sub(more.chars().count());
        let clean: Vec<char> = first
            .chars()
            .map(|c| if c.is_control() { ' ' } else { c })
            .collect();
        let fault: String = if clean.len() > room {
            clean[..room - 1].iter().chain(&['…']).collect()
        } else {
            clean.into_iter().collect()
        };
        self.flash_in_turn(format!("{fault}{more}"), NoticeTone::Warning, true);
    }

    /// Show `text` as a notice once no other passing message is up:
    /// at once if none is, else when the one showing has had its
    /// time. For messages that must not be lost to a later one.
    pub(crate) fn flash_after(&mut self, text: String, tone: NoticeTone) {
        self.flash_in_turn(text, tone, false);
    }

    /// [`Self::flash_after`], saying whether the message is about a
    /// fault in the theme.
    fn flash_in_turn(&mut self, text: String, tone: NoticeTone, theme_fault: bool) {
        let now = std::time::Instant::now();
        let showing = self
            .flash
            .as_ref()
            .is_some_and(|(_, _, at)| live(*at, FLASH_WINDOW, now));
        let asking = self
            .close_confirm
            .is_some_and(|(_, at)| live(at, CONFIRM_WINDOW, now));
        if showing || asking {
            self.flash_waiting.push_back((text, tone, theme_fault));
        } else {
            self.flash_notice(text, tone);
        }
    }

    /// The passing message has had its time: show the next one
    /// waiting, if any. True if one was shown.
    pub(crate) fn next_waiting_flash(&mut self, now: std::time::Instant) -> bool {
        let showing = self
            .flash
            .as_ref()
            .is_some_and(|(_, _, at)| live(*at, FLASH_WINDOW, now));
        // A close question outranks any message: one started now
        // would spend its time hidden behind it.
        let asking = self
            .close_confirm
            .is_some_and(|(_, at)| live(at, CONFIRM_WINDOW, now));
        if showing || asking {
            return false;
        }
        let Some((text, tone, _)) = self.flash_waiting.pop_front() else {
            return false;
        };
        self.flash = Some((text, tone, now));
        true
    }

    /// Show `text` as a notice for a few seconds.
    pub(super) fn flash_notice(&mut self, text: String, tone: NoticeTone) {
        self.flash = Some((text, tone, std::time::Instant::now()));
        self.refresh_notice();
        self.request_redraw();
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

    /// The next moment a timed notice (a close confirmation, a
    /// passing message) lapses and [`Self::notice_text`] changes.
    /// `None` when nothing is on a clock. A notice is gone AT its
    /// deadline (see `live`), so waking then is soon enough.
    pub(crate) fn notice_deadline(&self, now: std::time::Instant) -> Option<std::time::Instant> {
        let confirm = self.close_confirm.map(|(_, at)| at + CONFIRM_WINDOW);
        let flash = self.flash.as_ref().map(|(_, _, at)| *at + FLASH_WINDOW);
        [confirm, flash]
            .into_iter()
            .flatten()
            .filter(|at| *at > now)
            .min()
    }

    /// Bring the notice on screen in line with [`Self::notice_text`]
    /// at `now`, if it is not already. Returns true if it changed.
    pub(crate) fn sync_notice(&mut self, now: std::time::Instant) -> bool {
        let wanted = self.notice_text(now);
        // Nothing to draw with yet: nothing can be out of step.
        let Some(renderer) = self.renderer.as_ref() else {
            return false;
        };
        if renderer.notice() == wanted.as_deref() {
            return false;
        }
        self.refresh_notice_at(now);
        true
    }

    /// Draw (or take down) the notice. Call after anything that
    /// changes what [`Self::notice_text`] returns, and after anything
    /// that moves or re-rasterizes it: a resize, a font change.
    pub(super) fn refresh_notice(&mut self) {
        self.refresh_notice_at(std::time::Instant::now());
    }

    fn refresh_notice_at(&mut self, now: std::time::Instant) {
        let notice = self.notice(now);
        let Some(renderer) = &mut self.renderer else {
            return;
        };
        match notice {
            Some((text, tone)) => renderer.set_notice(&text, tone),
            None => renderer.hide_notice(),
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
        // The entry after the last tab is the settings page's.
        if self.settings.is_some() && index == self.mux.tabs.len() {
            return self.open_settings();
        }
        self.hide_settings();
        if self.mux.select_tab(index) {
            self.after_tab_switch();
        }
    }

    pub(super) fn cycle_tab(&mut self, step: i32) {
        self.hide_settings();
        if self.mux.cycle_tab(step) {
            self.after_tab_switch();
        }
    }

    /// Arm a close confirmation for `target` and show a notice that
    /// names `what` a second press closes.
    fn arm_close_confirmation(&mut self, target: (&'static str, u64), what: &str) {
        self.close_confirm = Some((target, std::time::Instant::now()));
        // A question outranks a passing message; don't let the
        // message pop back up once the question lapses.
        self.flash = None;
        self.close_notice = format!("a command is still running — press again to close {what}");
        self.refresh_notice();
        self.request_redraw();
    }

    /// True (and disarms) if `target` was armed within the window.
    fn take_close_confirmation(&mut self, target: (&'static str, u64)) -> bool {
        let armed = matches!(
            self.close_confirm,
            Some((t, at)) if t == target && live(at, CONFIRM_WINDOW, std::time::Instant::now())
        );
        self.close_confirm = None;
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
        if let Some((("pane", armed), _)) = self.close_confirm
            && focused != Some(armed)
        {
            self.close_confirm = None;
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

    /// Rebuild the sidebar entries (title, branch · folder, running
    /// dot) and push them to the renderer — skipped when nothing
    /// changed, so output floods don't churn the GPU buffers.
    pub(super) fn update_sidebar(&mut self) {
        let height = self.screen.height;
        if !self.sidebar_visible {
            // Collapsed: the titlebar hosts the persistent toggle.
            let state = (Vec::new(), 0, None, 0, height);
            if self.last_sidebar.as_ref() != Some(&state) {
                self.last_sidebar = Some(state);
                if let Some(renderer) = &mut self.renderer {
                    renderer.hide_sidebar();
                }
            }
            return;
        }
        let width = self.sidebar_width_px();
        let now = std::time::Instant::now();
        let mut entries: Vec<flux_renderer::SidebarEntry> = Vec::new();
        for tab in &self.mux.tabs {
            let cwd = tab
                .focused_pane()
                .and_then(|p| p.terminal.cwd().map(|c| c.to_path_buf()));
            let branch = cwd.as_deref().and_then(git_branch);
            let activities: Vec<Activity> =
                tab.root.panes().iter().map(|p| p.activity(now)).collect();
            // What is in front in the focused pane, when not the shell.
            let program = tab
                .focused_pane()
                .filter(|p| p.terminal.is_executing())
                .and_then(|p| p.pty.foreground_process_name());
            entries.push(flux_renderer::SidebarEntry {
                title: tab_label(tab),
                subtitle: tab_subtitle(program.as_deref(), branch.as_deref()),
                status: tab_status(&activities, tab.attention),
            });
        }
        // The settings page, while open, is listed after the tabs and
        // is the focused entry while it is on show.
        if self.settings.is_some() {
            entries.push(flux_renderer::SidebarEntry {
                title: "Settings".into(),
                subtitle: String::new(),
                status: flux_renderer::TabStatus::Idle,
            });
        }
        let focused = if self.settings_shown() {
            self.mux.tabs.len()
        } else {
            self.mux.current_tab
        };
        // Height is part of the state: the panel spans the window, so a
        // resize must rebuild even when the entries didn't change.
        let hovered = self.sidebar_hover.filter(|index| *index < entries.len());
        let state = (entries.clone(), focused, hovered, width as u32, height);
        if self.last_sidebar.as_ref() == Some(&state) {
            return;
        }
        self.last_sidebar = Some(state);
        let top = self.titlebar_height_px();
        if let Some(renderer) = &mut self.renderer {
            renderer.set_sidebar(&entries, focused, hovered, width, top);
        }
    }

    /// True when a click lands on the titlebar's panel-toggle button.
    pub(super) fn sidebar_toggle_at_pixel(&self, x: f64, y: f64) -> bool {
        let Some(renderer) = self.renderer.as_ref() else {
            return false;
        };
        let (ix, iy, iw, ih) = renderer.titlebar_toggle_rect();
        iw > 0.0 && x >= ix as f64 && x < (ix + iw) as f64 && y >= iy as f64 && y < (iy + ih) as f64
    }

    /// The sidebar entry under the pointer right now, if the pointer
    /// is over the window at all.
    pub(super) fn tab_under_pointer(&self) -> Option<usize> {
        if !self.mouse.in_window {
            return None;
        }
        let pointer = self.mouse.last_cursor_pos;
        self.tab_at_pixel(pointer.x, pointer.y)
    }

    /// Track which sidebar entry the pointer is over; redraws the panel
    /// when that changes (the hovered entry shows a close button).
    pub(super) fn set_sidebar_hover(&mut self, hovered: Option<usize>) {
        if self.sidebar_hover != hovered {
            self.sidebar_hover = hovered;
            self.update_sidebar();
            self.request_redraw();
        }
    }

    /// The tab whose close button is at this pixel, if any. Only the
    /// hovered entry shows one, so only it can be hit.
    pub(super) fn tab_close_at_pixel(&self, x: f64, y: f64) -> Option<usize> {
        let index = self.sidebar_hover?;
        if self.tab_at_pixel(x, y) != Some(index) {
            return None;
        }
        let button = self.renderer.as_ref()?.sidebar_close_rect(
            index,
            self.sidebar_width_px(),
            self.titlebar_height_px(),
        );
        let (x, y) = (x as f32, y as f32);
        let inside = x >= button.x
            && x < button.x + button.width
            && y >= button.y
            && y < button.y + button.height;
        inside.then_some(index)
    }

    /// Which sidebar entry a click lands on, if inside the panel.
    pub(super) fn tab_at_pixel(&self, x: f64, y: f64) -> Option<usize> {
        let width = self.sidebar_width_px() as f64;
        if width <= 0.0 || x < 0.0 || x >= width {
            return None;
        }
        let renderer = self.renderer.as_ref()?;
        let entry_h = renderer.sidebar_entry_height() as f64;
        let top_pad = f64::from(renderer.sidebar_top_pad());
        let y = y - self.titlebar_height_px() as f64 - top_pad;
        if y < 0.0 {
            return None;
        }
        let idx = (y / entry_h) as usize;
        // Entries that do not fit the window are not drawn; they must
        // not be clickable either (same test as the draw loop's).
        let window_h = f64::from(self.screen.height);
        let entry_bottom = self.titlebar_height_px() as f64 + top_pad + (idx + 1) as f64 * entry_h;
        let entries = self.mux.tabs.len() + usize::from(self.settings.is_some());
        (idx < entries && entry_bottom <= window_h).then_some(idx)
    }

    /// Show/hide the sidebar (`toggle_sidebar`). Pane widths change; blocks
    /// survive via reflow re-anchoring.
    pub(super) fn toggle_sidebar(&mut self) {
        self.sidebar_visible = !self.sidebar_visible;
        self.last_sidebar = None;
        self.apply_window_layout();
        self.update_display();
        self.update_input_display();
        self.request_redraw();
    }

    /// Window title follows the focused tab.
    pub(super) fn apply_focused_title(&mut self) {
        let title = self
            .mux
            .focused_tab()
            .map(tab_label)
            .unwrap_or_else(|| self.config.window.title.clone());
        if let Some(window) = &self.window {
            window.set_title(&title);
        }
    }

    /// Grid dimensions a new pane should get — same math as
    /// `apply_window_layout`, evaluated for the current window.
    fn grid_dims_for_new_pane(&self) -> (usize, usize) {
        self.mux
            .focused_pane()
            .map(|pane| (pane.terminal.cols(), pane.terminal.rows()))
            .unwrap_or((80, 24))
    }
}

/// The sidebar dot for a tab, from what each of its panes is doing.
///
/// A failure or a bell outranks "running": a program that rings for
/// you is almost always still running, and a tab with a dev server in
/// one pane and a failed test run in the other must not just stay
/// green. A plain "finished" does not — if something is running, that
/// is the more useful thing to know.
///
/// Running splits in two: filled while any pane is working, hollow
/// when every running pane has gone quiet waiting for keys.
fn tab_status(activities: &[Activity], attention: Option<Attention>) -> TabStatus {
    let working = activities.contains(&Activity::Working);
    let waiting = activities.contains(&Activity::Waiting);
    match (attention, working, waiting) {
        (Some(Attention::Failed), _, _) => TabStatus::Failed,
        (Some(Attention::Bell), _, _) => TabStatus::Bell,
        (_, true, _) => TabStatus::Running,
        (_, false, true) => TabStatus::Waiting,
        (Some(Attention::Finished), false, false) => TabStatus::Finished,
        (None, false, false) => TabStatus::Idle,
    }
}

/// The dim second line: the foreground program, then the branch.
fn tab_subtitle(program: Option<&str>, branch: Option<&str>) -> String {
    match (program, branch) {
        (Some(program), Some(branch)) => format!("{program} · {branch}"),
        (Some(only), None) | (None, Some(only)) => only.to_string(),
        (None, None) => String::new(),
    }
}

/// Current git branch for `cwd` (walking up; worktree `.git` files
/// followed). None outside a repository.
fn git_branch(cwd: &std::path::Path) -> Option<String> {
    let mut dir = Some(cwd);
    while let Some(d) = dir {
        let dot_git = d.join(".git");
        let head_path = if dot_git.is_file() {
            // Worktree: `.git` is a file "gitdir: <path>".
            let content = std::fs::read_to_string(&dot_git).ok()?;
            let gitdir = content.trim().strip_prefix("gitdir: ")?.to_string();
            let base = std::path::Path::new(&gitdir);
            let abs = if base.is_absolute() {
                base.to_path_buf()
            } else {
                d.join(base)
            };
            abs.join("HEAD")
        } else {
            dot_git.join("HEAD")
        };
        if let Ok(content) = std::fs::read_to_string(&head_path) {
            let content = content.trim();
            return Some(match content.strip_prefix("ref: refs/heads/") {
                Some(branch) => branch.to_string(),
                None => content.chars().take(7).collect(), // detached
            });
        }
        dir = d.parent();
    }
    None
}

/// Label for a tab: just the current folder's name — it's always the
/// user on their own machine, so `user@host` titles are noise
/// (dogfood 08-23). Home shows as `~`; the shell-set OSC title is
/// only a fallback when no cwd is known yet.
fn tab_label(tab: &crate::mux::Tab) -> String {
    let name = tab_name(tab);
    if tab.is_zoomed() {
        format!("{name} (zoomed)")
    } else {
        name
    }
}

fn tab_name(tab: &crate::mux::Tab) -> String {
    if let Some(cwd) = tab.focused_pane().and_then(|p| p.terminal.cwd()) {
        if dirs::home_dir().is_some_and(|home| home == cwd) {
            return "~".to_string();
        }
        if let Some(name) = cwd.file_name() {
            return name.to_string_lossy().into_owned();
        }
        return "/".to_string();
    }
    match tab.title() {
        Some(title) if !title.is_empty() => title.to_string(),
        _ => "shell".to_string(),
    }
}

/// A path fit for one line of a notice: control characters dropped,
/// and a long one cut in the middle, keeping both ends.
pub(super) fn short_path(path: &std::path::Path) -> String {
    const KEEP: usize = 24;
    let clean: Vec<char> = path
        .display()
        .to_string()
        .chars()
        .filter(|c| !c.is_control())
        .collect();
    if clean.len() <= KEEP * 2 + 1 {
        return clean.into_iter().collect();
    }
    let head: String = clean[..KEEP].iter().collect();
    let tail: String = clean[clean.len() - KEEP..].iter().collect();
    format!("{head}…{tail}")
}

#[cfg(test)]
mod tests {
    use super::*;
    use Activity::{AtPrompt, Waiting, Working};

    #[test]
    fn failure_and_bell_show_through_a_running_command() {
        for activities in [&[Working][..], &[Waiting], &[AtPrompt], &[]] {
            assert_eq!(
                tab_status(activities, Some(Attention::Failed)),
                TabStatus::Failed
            );
            assert_eq!(
                tab_status(activities, Some(Attention::Bell)),
                TabStatus::Bell
            );
        }
    }

    #[test]
    fn running_outranks_a_plain_finish_and_idle_is_idle() {
        assert_eq!(
            tab_status(&[Working], Some(Attention::Finished)),
            TabStatus::Running
        );
        assert_eq!(tab_status(&[Working], None), TabStatus::Running);
        assert_eq!(
            tab_status(&[AtPrompt], Some(Attention::Finished)),
            TabStatus::Finished
        );
        assert_eq!(tab_status(&[AtPrompt], None), TabStatus::Idle);
        assert_eq!(tab_status(&[], None), TabStatus::Idle);
    }

    /// Hollow only when everything that runs is waiting: one pane
    /// still working keeps the dot filled.
    #[test]
    fn a_tab_waits_only_when_every_running_pane_waits() {
        assert_eq!(tab_status(&[Waiting], None), TabStatus::Waiting);
        assert_eq!(tab_status(&[Waiting, AtPrompt], None), TabStatus::Waiting);
        assert_eq!(tab_status(&[Waiting, Working], None), TabStatus::Running);
        assert_eq!(
            tab_status(&[Waiting], Some(Attention::Finished)),
            TabStatus::Waiting
        );
    }

    #[test]
    fn subtitle_names_the_program_then_the_branch() {
        assert_eq!(tab_subtitle(Some("claude"), Some("main")), "claude · main");
        assert_eq!(tab_subtitle(Some("vim"), None), "vim");
        assert_eq!(tab_subtitle(None, Some("main")), "main");
        assert_eq!(tab_subtitle(None, None), "");
    }
}
