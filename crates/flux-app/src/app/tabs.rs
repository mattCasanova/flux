//! Tab orchestration — create, close, switch (Sprint 2).
//!
//! Tabs live in the sidebar; each holds a tree of panes. The chords
//! that reach these functions are in `crate::keys` (press Cmd+/ for
//! the live list).

use flux_terminal::state::TerminalState;
use flux_types::num;

use crate::keys::Action;
use crate::mux::{Activity, Attention, NewPane};
use flux_renderer::{NoticeTone, TabStatus};
use flux_terminal::SpawnSpec;

use super::App;
use crate::mux::SplitAxis;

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
        if let Some(theirs) = self.notices.current(now) {
            return Some(theirs);
        }
        let hidden = self
            .mux
            .focused_tab()
            .map_or(0, flux_mux::Tab::hidden_panes);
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
            clean
                .iter()
                .take(room.saturating_sub(1))
                .chain(&['…'])
                .collect()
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
        if self.notices.say_in_turn(text, tone, theme_fault, now) {
            self.refresh_notice();
            self.request_redraw();
        }
    }

    /// The passing message has had its time: show the next one
    /// waiting, if any. True if one was shown.
    pub(crate) fn next_waiting_flash(&mut self, now: std::time::Instant) -> bool {
        self.notices.next_in_turn(now)
    }

    /// Show `text` as a notice for a few seconds.
    pub(super) fn flash_notice(&mut self, text: String, tone: NoticeTone) {
        self.notices.say(text, tone, std::time::Instant::now());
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
        self.notices.deadline(now)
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

    /// Rebuild the sidebar entries (title, branch · folder, running
    /// dot) and push them to the renderer — skipped when nothing
    /// changed, so output floods don't churn the GPU buffers.
    pub(super) fn update_sidebar(&mut self) {
        self.update_sidebar_at(self.now());
    }

    /// [`Self::update_sidebar`] as of `now`: where a rail on its way
    /// open or closed has got to by then.
    pub(crate) fn update_sidebar_at(&mut self, now: std::time::Instant) {
        let height = self.screen.height;
        if !self.sidebar_visible {
            self.hide_sidebar(height);
            return;
        }
        let width = self.sidebar_drawn_px(now);
        let labels = self.rail_open(now);
        let floating = self.sidebar_rail && labels > 0.0;
        let SidebarRows {
            entries,
            card,
            sliding,
        } = self.sidebar_rows(now);
        self.sweeping = sliding;
        let focused = self.mux.current_tab;
        // Height is part of the state: the panel spans the window, so a
        // resize must rebuild even when the entries didn't change.
        let hovered = self.sidebar_hover.filter(|index| *index < entries.len());
        let placed = self.place_card(card, hovered, width);
        self.show_sidebar_card(placed);
        let state = (
            entries.clone(),
            focused,
            hovered,
            num::u32_from_f32(width),
            height,
            num::u32_from_f32((labels * 1000.0).round()),
            floating,
        );
        if self.last_sidebar.as_ref() == Some(&state) {
            return;
        }
        self.last_sidebar = Some(state);
        let top = self.titlebar_height_px();
        if let Some(renderer) = &mut self.renderer {
            renderer.set_sidebar(
                &entries,
                focused,
                hovered,
                flux_renderer::SidebarLook {
                    width,
                    top,
                    labels,
                    floating,
                },
            );
        }
    }

    /// The sidebar is collapsed: take it and its card off the screen.
    /// (The titlebar hosts the persistent toggle.)
    fn hide_sidebar(&mut self, height: u32) {
        self.show_sidebar_card(None);
        // Nothing slides in a sidebar that is not shown.
        self.sweeping = false;
        let state = (Vec::new(), 0, None, 0, height, 0, false);
        if self.last_sidebar.as_ref() != Some(&state) {
            self.last_sidebar = Some(state);
            if let Some(renderer) = &mut self.renderer {
                renderer.hide_sidebar();
            }
        }
    }

    /// An entry for every tab, and the card for the hovered one.
    fn sidebar_rows(&self, now: std::time::Instant) -> SidebarRows {
        let mut rows = SidebarRows {
            entries: Vec::new(),
            card: None,
            sliding: false,
        };
        // Where a sliding bar has got to in its crossing.
        let slide = self.sweep_phase(now);
        for (index, tab) in self.mux.tabs.iter().enumerate() {
            let facts = TabFacts::of(tab, now);
            if self.sidebar_hover == Some(index) && tab.page().is_none() {
                rows.card = Some(tab_card(
                    tab,
                    facts.status,
                    facts.cwd.as_deref(),
                    facts.branch.as_deref(),
                    facts.program.as_deref(),
                    now,
                ));
            }
            let sweep = self.tab_sweep(tab, facts.status, slide);
            if matches!(sweep, Some(flux_renderer::Sweep::Sliding(_))) {
                rows.sliding = true;
            }
            rows.entries
                .push(self.sidebar_entry(index, tab, &facts, sweep));
        }
        rows
    }

    /// The sidebar's entry for the tab at `index`.
    fn sidebar_entry(
        &self,
        index: usize,
        tab: &crate::mux::Tab,
        facts: &TabFacts,
        sweep: Option<flux_renderer::Sweep>,
    ) -> flux_renderer::SidebarEntry {
        flux_renderer::SidebarEntry {
            title: tab_label(tab),
            subtitle: match session_title(tab) {
                // The title has the top line: the folder moves down.
                Some(_) => tab_subtitle(Some(&folder_name(tab)), facts.branch.as_deref()),
                None => tab_subtitle(facts.program.as_deref(), facts.branch.as_deref()),
            },
            status: facts.status,
            icon: match tab.page() {
                Some(crate::mux::Page::Settings) => flux_renderer::Icon::Settings,
                None => flux_renderer::Icon::SquareTerminal,
            },
            hint: Action::TABS
                .get(index)
                .and_then(|go| self.keymap.chord_for(*go))
                .map(super::super::keys::Chord::to_symbols)
                .unwrap_or_default(),
            sweep,
        }
    }

    /// The bar along a working tab's entry: how far along, if a
    /// program there says; else a piece that slides (at `slide` of
    /// its crossing), unless motion is off.
    fn tab_sweep(
        &self,
        tab: &crate::mux::Tab,
        status: TabStatus,
        slide: f32,
    ) -> Option<flux_renderer::Sweep> {
        if status != TabStatus::Running {
            return None;
        }
        let told = tab
            .root
            .panes()
            .iter()
            .filter(|pane| pane.terminal.is_executing())
            .filter_map(|pane| pane.terminal.program_status())
            .find_map(|said| said.progress);
        match told {
            Some(done) => Some(flux_renderer::Sweep::Filled(f32::from(done) / 100.0)),
            None if self.config.sidebar.animate => Some(flux_renderer::Sweep::Sliding(slide)),
            None => None,
        }
    }

    /// Where `card` goes: beside the panel as drawn (`width` wide),
    /// level with the hovered entry. Its own check: it says things
    /// the entries do not.
    fn place_card(
        &self,
        card: Option<flux_renderer::SidebarCard>,
        hovered: Option<usize>,
        width: f32,
    ) -> Option<(flux_renderer::SidebarCard, u32, u32)> {
        let (card, index) = card.zip(hovered)?;
        let renderer = self.renderer.as_ref()?;
        let top = self.titlebar_height_px()
            + renderer.sidebar_top_pad()
            + num::f32_from_usize(index) * renderer.sidebar_entry_height();
        Some((card, num::u32_from_f32(width), num::u32_from_f32(top)))
    }

    /// What was last drawn of the sidebar and its card no longer
    /// stands (new colors, a new font, a new size): draw both afresh
    /// at the next update.
    pub(super) fn forget_sidebar(&mut self) {
        self.last_sidebar = None;
        self.last_card = None;
    }

    /// How far a sliding bar is through its crossing at `now`, from 0
    /// to 1. The remainder is taken on whole nanoseconds: as a float
    /// of seconds it would grow coarse after days of running.
    fn sweep_phase(&self, now: std::time::Instant) -> f32 {
        let crossing = super::SWEEP_CROSSING.as_nanos();
        let into = now.saturating_duration_since(self.sweep_from).as_nanos() % crossing;
        num::f32_from_u128(into) / num::f32_from_u128(crossing)
    }

    /// Draw the next frame of the sliding bars and nothing else: the
    /// entries as last drawn, with their bars moved on.
    pub(crate) fn advance_sweep(&mut self, now: std::time::Instant) {
        let slide = self.sweep_phase(now);
        let Some((entries, focused, hovered, width, _, labels, floating)) = &mut self.last_sidebar
        else {
            return;
        };
        for entry in entries.iter_mut() {
            if let Some(flux_renderer::Sweep::Sliding(at)) = &mut entry.sweep {
                *at = slide;
            }
        }
        let look = flux_renderer::SidebarLook {
            width: num::f32_from_u32(*width),
            top: 0.0,
            labels: num::f32_from_u32(*labels) / 1000.0,
            floating: *floating,
        };
        let (entries, focused, hovered) = (entries.clone(), *focused, *hovered);
        let top = self.titlebar_height_px();
        if let Some(renderer) = &mut self.renderer {
            renderer.set_sidebar(
                &entries,
                focused,
                hovered,
                flux_renderer::SidebarLook { top, ..look },
            );
        }
        self.request_redraw();
    }

    /// Put the card on screen, or take it down: nothing is redrawn
    /// when it is as it was.
    fn show_sidebar_card(&mut self, card: Option<(flux_renderer::SidebarCard, u32, u32)>) {
        // (Taking down is not skipped: after `forget_sidebar` there is
        // no telling whether one is up. The renderer makes it cheap.)
        if card.is_some() && self.last_card == card {
            return;
        }
        if let Some(renderer) = &mut self.renderer {
            match &card {
                Some((card, left, top)) => {
                    renderer.set_sidebar_card(
                        Some(card),
                        num::f32_from_u32(*left),
                        num::f32_from_u32(*top),
                    );
                }
                None => renderer.set_sidebar_card(None, 0.0, 0.0),
            }
        }
        self.last_card = card;
    }

    /// True when a click lands on the titlebar's panel-toggle button.
    pub(super) fn sidebar_toggle_at_pixel(&self, x: f64, y: f64) -> bool {
        let Some(renderer) = self.renderer.as_ref() else {
            return false;
        };
        let (ix, iy, iw, ih) = renderer.titlebar_toggle_rect();
        iw > 0.0
            && x >= f64::from(ix)
            && x < f64::from(ix + iw)
            && y >= f64::from(iy)
            && y < f64::from(iy + ih)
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
        let now = self.now();
        // A rail shows the button only once it is fully open; until
        // then the entry's key is drawn there, and a click is on the
        // entry.
        if !flux_renderer::sidebar_shows_close(self.rail_open(now)) {
            return None;
        }
        let button = self.renderer.as_ref()?.sidebar_close_rect(
            index,
            self.sidebar_drawn_px(now),
            self.titlebar_height_px(),
        );
        let (x, y) = (num::f32_from_f64(x), num::f32_from_f64(y));
        let inside = x >= button.x
            && x < button.x + button.width
            && y >= button.y
            && y < button.y + button.height;
        inside.then_some(index)
    }

    /// True when this pixel is on the sidebar panel: a rail that is
    /// open, or on its way open, reaches over the panes and takes
    /// the mouse there. Whatever is on the panel — an entry or
    /// the blank below them — nothing under it gets the mouse.
    pub(super) fn on_sidebar(&self, x: f64, y: f64) -> bool {
        let width = f64::from(self.sidebar_reach_px(self.now()));
        x >= 0.0 && x < width && y >= f64::from(self.titlebar_height_px())
    }

    /// [`Self::on_sidebar`] for where the pointer is, if it is over
    /// the window at all.
    pub(super) fn pointer_on_sidebar(&self) -> bool {
        let at = self.mouse.last_cursor_pos;
        self.mouse.in_window && self.on_sidebar(at.x, at.y)
    }

    /// Which sidebar entry a click lands on, if inside the panel.
    pub(super) fn tab_at_pixel(&self, x: f64, y: f64) -> Option<usize> {
        if !self.on_sidebar(x, y) {
            return None;
        }
        let renderer = self.renderer.as_ref()?;
        let entry_h = f64::from(renderer.sidebar_entry_height());
        let top_pad = f64::from(renderer.sidebar_top_pad());
        let y = y - f64::from(self.titlebar_height_px()) - top_pad;
        if y < 0.0 {
            return None;
        }
        let idx = num::usize_from_f64(y / entry_h);
        // Entries that do not fit the window are not drawn; they must
        // not be clickable either (same test as the draw loop's).
        let window_h = f64::from(self.screen.height);
        let entry_bottom =
            f64::from(self.titlebar_height_px()) + top_pad + num::f64_from_usize(idx + 1) * entry_h;
        (idx < self.mux.tabs.len() && entry_bottom <= window_h).then_some(idx)
    }

    /// Show/hide the sidebar (`toggle_sidebar`). Pane widths change; blocks
    /// survive via reflow re-anchoring.
    pub(super) fn toggle_sidebar(&mut self) {
        self.end_sidebar_drag();
        self.sidebar_visible = !self.sidebar_visible;
        // A rail comes back closed, and opens only if the pointer is
        // on it.
        self.rail = crate::rail::Reveal::closed(self.now());
        self.aim_rail();
        self.forget_sidebar();
        self.apply_window_layout();
        self.update_display();
        self.update_input_display();
        self.request_redraw();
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
    // A program that has stopped to ask comes before everything: it
    // will not move until you answer.
    if activities.contains(&Activity::Blocked) {
        return TabStatus::NeedsYou;
    }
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

/// `folder` as a person writes it: `~` for the home folder.
fn folder_in_full(folder: &std::path::Path) -> String {
    match dirs::home_dir() {
        Some(home) if folder == home => "~".to_string(),
        Some(home) => match folder.strip_prefix(&home) {
            Ok(rest) => format!("~/{}", rest.display()),
            Err(_) => folder.display().to_string(),
        },
        None => folder.display().to_string(),
    }
}

/// The sidebar as it is to be drawn: an entry for each tab, the
/// card for the hovered one, and whether any entry has a sliding
/// bar (frames are then owed).
struct SidebarRows {
    entries: Vec<flux_renderer::SidebarEntry>,
    card: Option<flux_renderer::SidebarCard>,
    sliding: bool,
}

/// What the sidebar says of one tab, asked of the disk and the
/// system once per draw.
struct TabFacts {
    /// The focused pane's folder, and the git branch there.
    cwd: Option<std::path::PathBuf>,
    branch: Option<String>,
    /// What is in front in the focused pane, when not the shell.
    program: Option<String>,
    status: TabStatus,
}

impl TabFacts {
    fn of(tab: &crate::mux::Tab, now: std::time::Instant) -> Self {
        let cwd = tab
            .focused_pane()
            .and_then(|p| p.terminal.cwd().map(std::path::Path::to_path_buf));
        let branch = cwd.as_deref().and_then(git_branch);
        let activities: Vec<Activity> = tab.root.panes().iter().map(|p| p.activity(now)).collect();
        let program = tab
            .focused_pane()
            .filter(|p| p.terminal.is_executing())
            .and_then(|p| p.pty.foreground_process_name());
        Self {
            cwd,
            branch,
            program,
            status: tab_status(&activities, tab.attention),
        }
    }
}

/// One line of a tab's card.
fn card_line(
    icon: flux_renderer::Icon,
    text: String,
    tone: flux_renderer::CardTone,
) -> flux_renderer::CardLine {
    flux_renderer::CardLine {
        icon: Some(icon),
        text,
        tone,
        keep_end: icon == flux_renderer::Icon::Folder,
    }
}

/// The card for a tab: its state, then what Flux knows of its
/// focused pane, a line for each thing it does know.
fn tab_card(
    tab: &crate::mux::Tab,
    status: TabStatus,
    cwd: Option<&std::path::Path>,
    branch: Option<&str>,
    program: Option<&str>,
    now: std::time::Instant,
) -> flux_renderer::SidebarCard {
    use flux_renderer::{CardTone, Icon};
    // What the tab's programs say of themselves: the most pressing.
    let said = tab
        .root
        .panes()
        .iter()
        .filter(|pane| pane.terminal.is_executing())
        .filter_map(|pane| pane.terminal.program_status())
        .max_by_key(|said| said.state);
    let state = card_state(status, said.as_ref());
    let mut lines = Vec::new();
    if let Some(title) = session_title(tab) {
        lines.push(card_line(Icon::SquareTerminal, title, CardTone::Strong));
    }
    if let Some(said) = &said {
        lines.extend(program_lines(said));
    }
    if let Some(cwd) = cwd {
        lines.push(card_line(
            Icon::Folder,
            folder_in_full(cwd),
            CardTone::Plain,
        ));
    }
    if let Some(branch) = branch {
        lines.push(card_line(
            Icon::GitBranch,
            branch.to_string(),
            CardTone::Plain,
        ));
    }
    lines.extend(last_command_line(tab, now));
    // What is in front: by the process's name, or the name the
    // program gave for itself.
    let in_front = program
        .map(str::to_string)
        .or_else(|| said.as_ref().and_then(|said| said.app.clone()))
        .unwrap_or_else(|| "Shell".to_string());
    lines.push(card_line(Icon::Terminal, in_front, CardTone::Dim));
    flux_renderer::SidebarCard { state, lines }
}

/// The card's first line: the tab's state in words. None for a tab
/// at rest.
fn card_state(
    status: TabStatus,
    said: Option<&flux_terminal::status::Summary>,
) -> Option<(TabStatus, String)> {
    use flux_terminal::status::Kind;
    let words = match status {
        TabStatus::Idle => None,
        TabStatus::Running => Some("Working"),
        TabStatus::Waiting => Some("Waiting for you"),
        TabStatus::Finished => Some("Finished"),
        TabStatus::Failed => Some("Failed"),
        TabStatus::Bell => Some("Rang the bell"),
        TabStatus::NeedsYou => Some(match said.and_then(|said| said.kind) {
            Some(Kind::Permission) => "Needs you: permission",
            Some(Kind::Question) => "Needs you: a question",
            Some(Kind::Auth) => "Needs you: sign-in",
            None => "Needs you",
        }),
    };
    words.map(|words| (status, words.to_string()))
}

/// The lines a program gives of itself: what it is doing or asking,
/// and how many helpers it has at work.
fn program_lines(said: &flux_terminal::status::Summary) -> Vec<flux_renderer::CardLine> {
    use flux_renderer::{CardTone, Icon};
    use flux_terminal::status::State;
    let mut lines = Vec::new();
    if let Some(msg) = said
        .msg
        .as_ref()
        .filter(|_| matches!(said.state, State::Working | State::Blocked))
    {
        // In quotes: these are the program's words, not Flux's.
        lines.push(card_line(Icon::Info, format!("“{msg}”"), CardTone::Plain));
    }
    if said.under > 0 {
        lines.push(card_line(
            Icon::Rows2,
            format!("{} of {} helpers at work", said.busy_under, said.under),
            CardTone::Plain,
        ));
    }
    lines
}

/// The line for the focused pane's last command and how it went.
/// None when no command has run, or its text is not known.
fn last_command_line(
    tab: &crate::mux::Tab,
    now: std::time::Instant,
) -> Option<flux_renderer::CardLine> {
    let last = tab.focused_pane().and_then(|p| p.terminal.last_command())?;
    // Whole seconds while it runs: the card is not a stopwatch,
    // and is redrawn only when something else changes.
    let how_it_went = match last.finished {
        None => format!(
            "running {}s",
            now.saturating_duration_since(last.started).as_secs()
        ),
        Some((Some(0) | None, took)) => flux_terminal::state::human_duration(took),
        Some((Some(code), took)) => format!(
            "failed ({code}) · {}",
            flux_terminal::state::human_duration(took)
        ),
    };
    (!last.text.is_empty()).then(|| {
        card_line(
            flux_renderer::Icon::ChevronRight,
            format!("{} · {how_it_went}", last.text),
            flux_renderer::CardTone::Plain,
        )
    })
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
    match tab.page() {
        Some(crate::mux::Page::Settings) => return "Settings".to_string(),
        None => {}
    }
    match session_title(tab) {
        Some(title) => title,
        None => folder_name(tab),
    }
}

/// The title the running program gave its pane: Claude Code's
/// session name, an editor's file. `None` at the prompt, and for a
/// title from before this command began — that one is the shell's own
/// (`user@host:~`, which says nothing the folder does not) or one an
/// earlier program left behind.
fn session_title(tab: &crate::mux::Tab) -> Option<String> {
    let pane = tab.focused_pane()?;
    if !pane.terminal.is_executing() {
        return None;
    }
    // The label the program reports for itself comes first; then the
    // window title it set.
    let reported = pane
        .terminal
        .program_status()
        .and_then(|said| said.title)
        .map(|title| title.trim().to_string())
        .filter(|title| !title.is_empty());
    reported.or_else(|| {
        let (title, since) = pane.command_title.as_ref()?;
        let running = pane.terminal.last_command()?;
        (*since == running.started)
            .then(|| title.trim().to_string())
            .filter(|title| !title.is_empty())
    })
}

/// The name of the folder the tab is in; `~` for home.
fn folder_name(tab: &crate::mux::Tab) -> String {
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
    let head: String = clean.iter().take(KEEP).collect();
    let tail: String = clean.iter().skip(clean.len() - KEEP).collect();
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
