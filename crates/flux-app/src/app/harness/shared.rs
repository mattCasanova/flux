//! More of `TestApp` that several areas use: notices and zoom, where
//! shells start, scrollback, settings rows, the rail and the history
//! panel.

use crate::keys::Action;

use super::test_app::{PROMPT, RUNNING, TestApp, finished};

/// Fill shell `index` with enough output to scroll.
pub(super) fn fill_scrollback(t: &mut TestApp, index: usize) {
    let mut out = RUNNING.to_vec();
    for line in 0..200 {
        out.extend_from_slice(format!("line {line}\r\n").as_bytes());
    }
    out.extend_from_slice(&finished(0));
    out.extend_from_slice(PROMPT);
    t.feed(index, &out);
}

pub(super) fn offset(t: &TestApp) -> usize {
    t.app.term.terminal().unwrap().display_offset()
}

/// Two panes side by side, focus on the right one (shell 1).
pub(super) fn split_app() -> Option<TestApp> {
    let mut t = TestApp::new()?;
    t.act(Action::SplitRight);
    assert_eq!(t.panes(), 2);
    Some(t)
}

impl TestApp {
    pub(super) fn zoomed(&self) -> bool {
        self.app.term.mux.focused_tab().unwrap().is_zoomed()
    }

    pub(super) fn shown(&self) -> usize {
        self.app
            .term
            .mux
            .focused_tab()
            .unwrap()
            .visible_panes()
            .len()
    }

    pub(super) fn resize_count(&self, shell: usize) -> usize {
        self.shell(shell).resizes.lock().unwrap().len()
    }

    pub(super) fn focus_width(&self) -> f32 {
        self.app.term.mux.focused_pane().unwrap().viewport.width
    }

    /// True when a notice is drawn. Also checks that what is drawn
    /// is what the app says belongs on screen: a missed refresh
    /// leaves the two apart.
    pub(super) fn notice(&self) -> bool {
        let drawn = self.app.view.renderer.as_ref().unwrap().notice();
        assert_eq!(drawn, self.app.notice_text(self.app.now()).as_deref());
        drawn.is_some()
    }

    pub(super) fn notice_text(&self) -> String {
        assert!(self.notice());
        self.app
            .view
            .renderer
            .as_ref()
            .unwrap()
            .notice()
            .unwrap()
            .to_string()
    }
}

impl TestApp {
    /// Shell `index` reports that it is in `folder` (OSC 7).
    pub(super) fn cd(&mut self, index: usize, folder: &std::path::Path) {
        let report = format!("\x1b]7;file://localhost{}\x1b\\", folder.display());
        self.feed(index, report.as_bytes());
    }

    pub(super) fn started_in(&self, index: usize) -> Option<std::path::PathBuf> {
        self.shell(index).spec.cwd
    }
}

impl TestApp {
    /// The middle of `part` of settings row `row`.
    pub(super) fn settings_part(&self, row: usize, part: flux_renderer::RowPart) -> (f64, f64) {
        let hit = flux_renderer::PageHit::Row(row, part);
        let (x, y) = self
            .app
            .view
            .renderer
            .as_ref()
            .unwrap()
            .page_center_of(hit)
            .unwrap_or_else(|| panic!("{hit:?} is not on the page"));
        (f64::from(x), f64::from(y))
    }

    pub(super) fn settings_section(&self, index: usize) -> (f64, f64) {
        let (x, y) = self
            .app
            .view
            .renderer
            .as_ref()
            .unwrap()
            .page_center_of(flux_renderer::PageHit::Section(index))
            .expect("the section is on the page");
        (f64::from(x), f64::from(y))
    }

    /// Click `part` of settings row `row`.
    pub(super) fn click_setting(&mut self, row: usize, part: flux_renderer::RowPart) {
        let (x, y) = self.settings_part(row, part);
        self.click(x, y);
    }

    /// Click section `index` of the settings page.
    pub(super) fn click_section(&mut self, index: usize) {
        let (x, y) = self.settings_section(index);
        self.click(x, y);
    }

    /// Press Backspace `times` times.
    pub(super) fn rub_out(&mut self, times: usize) {
        for _ in 0..times {
            self.key(winit::keyboard::NamedKey::Backspace);
        }
    }

    /// Run a program in pane 0 that prints `paint` (which takes the
    /// alternate screen), and draw until the window has settled.
    pub(super) fn full_screen(&mut self, paint: &[u8]) {
        self.feed(0, RUNNING);
        self.feed(0, paint);
        for _ in 0..4 {
            self.app.update_display();
        }
    }

    /// The color of the window's bottom-right corner, outside every
    /// cell: the edge around the panes. With the footer strip shown,
    /// the corner above it.
    pub(super) fn edge_color(&mut self) -> [u8; 4] {
        let foot = match self.app.footer_rect() {
            Some(strip) => flux_types::num::u32_from_f32(strip.y.floor()),
            None => 1000,
        };
        let frame = self.app.view.renderer.as_mut().unwrap().capture().unwrap();
        frame.pixel(1596, foot - 4)
    }
}

impl TestApp {
    /// Let the rail finish opening or closing: the clock has run
    /// past its travel time, and the timers have had their look.
    pub(super) fn settle_rail(&mut self) {
        self.app.clock_ahead += crate::rail::TRAVEL * 2;
        let later = self.app.now();
        self.app.run_timers(later);
        self.app.run_timers(later);
    }
}

impl TestApp {
    /// Stop the app's clock where it is. From here it moves only
    /// when the test moves it (`clock_ahead`), so two steps are no
    /// time apart however long the machine takes between them.
    pub(super) fn stop_clock(&mut self) {
        self.app.clock_stopped = Some(std::time::Instant::now());
    }

    /// Run the clock on by as long as a double-click may take: a
    /// click guard set before is aged now.
    pub(super) fn past_a_double_click(&mut self) {
        self.app.clock_ahead += crate::app::mouse::MULTI_CLICK_WINDOW;
    }

    /// Run the clock on until a title counts as the running
    /// program's own, not the shell's word that a command has
    /// started.
    pub(super) fn command_under_way(&mut self) {
        self.app.clock_ahead += flux_mux::TITLE_SETTLE + std::time::Duration::from_millis(15);
    }

    /// Make the sidebar a rail and open it with the pointer on entry
    /// 0. Returns the rail's width, the full width, and the entry's y.
    #[expect(
        clippy::float_cmp,
        reason = "the value checked is a setting as stored or a size laid out in whole pixels; close is not what is promised"
    )]
    pub(super) fn open_rail(&mut self) -> (f64, f64, f64) {
        self.act(Action::SidebarRail);
        let rail = f64::from(self.app.sidebar_width_px());
        let full = f64::from(self.app.prefs.config.sidebar.width * self.app.view.screen.scale);
        let (_, y) = self.sidebar_entry(0);
        self.move_to(rail * 0.5, y);
        self.settle_rail();
        assert_eq!(f64::from(self.app.sidebar_drawn_px(self.app.now())), full);
        (rail, full, y)
    }
}

impl TestApp {
    /// The sidebar's entries as last drawn, top to bottom: each row is
    /// a tab's while the app shows no groups.
    pub(super) fn drawn_entries(&self) -> Vec<flux_renderer::SidebarEntry> {
        let (list, ..) = self
            .app
            .sidebar
            .last_drawn
            .clone()
            .expect("a sidebar drawn");
        list.rows
            .into_iter()
            .map(|row| match row {
                flux_renderer::SidebarRow::Tab(entry) => entry,
                flux_renderer::SidebarRow::Group(group) => panic!("a group's row: {group:?}"),
            })
            .collect()
    }

    /// The history panel's rows as drawn: where the first starts,
    /// how tall one is, and how many. `None` with no panel.
    pub(super) fn history_rows(&self) -> Option<(f32, f32, usize)> {
        self.app.view.renderer.as_ref().unwrap().history_rows()
    }

    /// How many rows the history panel shows. `None` with no panel.
    pub(super) fn history_count(&self) -> Option<usize> {
        self.history_rows().map(|(.., count)| count)
    }

    /// The whole history panel as drawn. `None` with no panel.
    pub(super) fn history_panel(&self) -> Option<flux_types::Rect> {
        self.app
            .view
            .renderer
            .as_ref()
            .unwrap()
            .history_panel_rect()
    }
}
