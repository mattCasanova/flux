//! The sidebar: its rows, the hover card, the sweep on a working tab,
//! and what the pointer is over.

mod card;
mod edge;
mod facts;

pub(super) use facts::{tab_label, tab_name};

use flux_renderer::TabStatus;
use flux_types::num;

use crate::keys::Action;
use card::tab_card;
use facts::{TabFacts, folder_name, session_title, tab_subtitle};

use super::App;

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

/// The sidebar: whether and how it is shown, and what was last
/// drawn of it. (Its width is the config's.)
pub(crate) struct Sidebar {
    /// Sidebar shown? (Cmd+B toggles; `[sidebar] visible` seeds.)
    pub(crate) visible: bool,
    /// The sidebar is a rail of icons (when shown at all).
    pub(crate) as_rail: bool,
    /// How far the rail is open over the panes just now.
    pub(crate) rail: crate::rail::Reveal,
    /// The rail was moving at the last look: one more draw is owed
    /// when it stops, to land exactly open or closed.
    pub(crate) rail_was_moving: bool,
    /// The bar that slides along a working tab's entry.
    pub(crate) sweep: Sweep,
    /// Last sidebar state pushed to the renderer — skip identical
    /// rebuilds during output floods.
    pub(crate) last_drawn: Option<SidebarState>,
    /// When the event loop must wake by itself to refresh the sidebar
    /// (a program's name settling, or it going quiet).
    pub(crate) wakeup: Option<std::time::Instant>,
    /// Sidebar entry under the pointer — it shows a close button.
    pub(crate) hover: Option<usize>,
    /// The card on show beside the hovered entry, and where: what
    /// was last handed to the renderer.
    pub(crate) last_card: Option<(flux_renderer::SidebarCard, u32, u32)>,
}

impl Sidebar {
    /// Shown, and as a rail, as the config says; nothing drawn yet.
    /// `now` is when Flux starts: the rail is closed as of then, and
    /// the sliding bars are counted from it.
    pub(crate) const fn new(
        config: &crate::config::SidebarConfig,
        now: std::time::Instant,
    ) -> Self {
        Self {
            visible: config.visible,
            as_rail: config.rail,
            rail: crate::rail::Reveal::closed(now),
            rail_was_moving: false,
            sweep: Sweep {
                sliding: false,
                from: now,
            },
            last_drawn: None,
            wakeup: None,
            hover: None,
            last_card: None,
        }
    }

    /// What was last drawn of the sidebar and its card no longer
    /// stands (new colors, a new font, a new size): draw both afresh
    /// at the next update.
    pub(in crate::app) fn forget(&mut self) {
        self.last_drawn = None;
        self.last_card = None;
    }

    /// How far the rail is open at `now`, from 0 to 1. A full panel
    /// is always 1.
    pub(crate) fn rail_open(&self, now: std::time::Instant) -> f32 {
        if self.as_rail { self.rail.at(now) } else { 1.0 }
    }
}

/// The sliding bar on working tabs' entries: whether one is on
/// show, and the fixed moment its place is counted from (set once,
/// when Flux starts; every sliding bar keeps the same time).
pub(crate) struct Sweep {
    /// An entry is drawn with a sliding bar: frames are owed while
    /// one is.
    pub(crate) sliding: bool,
    /// When the sliding is counted from. Never changed.
    pub(crate) from: std::time::Instant,
}

impl Sweep {
    /// How far a sliding bar is through its crossing at `now`, from 0
    /// to 1. The remainder is taken on whole nanoseconds: as a float
    /// of seconds it would grow coarse after days of running.
    fn phase(&self, now: std::time::Instant) -> f32 {
        let crossing = super::SWEEP_CROSSING.as_nanos();
        let into = now.saturating_duration_since(self.from).as_nanos() % crossing;
        num::f32_from_u128(into) / num::f32_from_u128(crossing)
    }
}

impl App {
    /// Rebuild the sidebar entries (title, branch · folder, running
    /// dot) and push them to the renderer — skipped when nothing
    /// changed, so output floods don't churn the GPU buffers.
    pub(in crate::app) fn update_sidebar(&mut self) {
        self.update_sidebar_at(self.now());
    }

    /// [`Self::update_sidebar`] as of `now`: where a rail on its way
    /// open or closed has got to by then.
    pub(crate) fn update_sidebar_at(&mut self, now: std::time::Instant) {
        let height = self.view.screen.height;
        if !self.sidebar.visible {
            self.draw_sidebar_hidden(height);
            return;
        }
        let width = self.sidebar_drawn_px(now);
        let labels = self.sidebar.rail_open(now);
        let floating = self.sidebar.as_rail && labels > 0.0;
        let SidebarRows {
            entries,
            card,
            sliding,
        } = self.sidebar_rows(now);
        self.sidebar.sweep.sliding = sliding;
        let focused = self.term.mux.current_tab;
        // Height is part of the state: the panel spans the window, so a
        // resize must rebuild even when the entries didn't change.
        let hovered = self.sidebar.hover.filter(|index| *index < entries.len());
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
        if self.sidebar.last_drawn.as_ref() == Some(&state) {
            return;
        }
        self.sidebar.last_drawn = Some(state);
        let top = self.view.titlebar_height_px();
        if let Some(renderer) = &mut self.view.renderer {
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
    fn draw_sidebar_hidden(&mut self, height: u32) {
        self.show_sidebar_card(None);
        // Nothing slides in a sidebar that is not shown.
        self.sidebar.sweep.sliding = false;
        let state = (Vec::new(), 0, None, 0, height, 0, false);
        if self.sidebar.last_drawn.as_ref() != Some(&state) {
            self.sidebar.last_drawn = Some(state);
            if let Some(renderer) = &mut self.view.renderer {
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
        let slide = self.sidebar.sweep.phase(now);
        for (index, tab) in self.term.mux.tabs.iter().enumerate() {
            let facts = TabFacts::of(tab, now);
            if self.sidebar.hover == Some(index) && tab.page().is_none() {
                rows.card = Some(tab_card(tab, &facts, now));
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
                .and_then(|go| self.prefs.keymap.chord_for(*go))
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
            None if self.prefs.config.sidebar.animate => Some(flux_renderer::Sweep::Sliding(slide)),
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
        let renderer = self.view.renderer.as_ref()?;
        let top = self.view.titlebar_height_px()
            + renderer.sidebar_top_pad()
            + num::f32_from_usize(index) * renderer.sidebar_entry_height();
        Some((card, num::u32_from_f32(width), num::u32_from_f32(top)))
    }

    /// Draw the next frame of the sliding bars and nothing else: the
    /// entries as last drawn, with their bars moved on.
    pub(crate) fn advance_sweep(&mut self, now: std::time::Instant) {
        let slide = self.sidebar.sweep.phase(now);
        let Some((entries, focused, hovered, width, _, labels, floating)) =
            &mut self.sidebar.last_drawn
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
        let top = self.view.titlebar_height_px();
        if let Some(renderer) = &mut self.view.renderer {
            renderer.set_sidebar(
                &entries,
                focused,
                hovered,
                flux_renderer::SidebarLook { top, ..look },
            );
        }
        self.view.request_redraw();
    }

    /// Put the card on screen, or take it down: nothing is redrawn
    /// when it is as it was.
    fn show_sidebar_card(&mut self, card: Option<(flux_renderer::SidebarCard, u32, u32)>) {
        // (Taking down is not skipped: after `Sidebar::forget` there is
        // no telling whether one is up. The renderer makes it cheap.)
        if card.is_some() && self.sidebar.last_card == card {
            return;
        }
        if let Some(renderer) = &mut self.view.renderer {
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
        self.sidebar.last_card = card;
    }

    /// The sidebar entry under the pointer right now, if the pointer
    /// is over the window at all.
    pub(in crate::app) fn tab_under_pointer(&self) -> Option<usize> {
        if !self.mouse.in_window {
            return None;
        }
        let pointer = self.mouse.last_cursor_pos;
        self.tab_at_pixel(pointer.x, pointer.y)
    }

    /// Track which sidebar entry the pointer is over; redraws the panel
    /// when that changes (the hovered entry shows a close button).
    pub(in crate::app) fn set_sidebar_hover(&mut self, hovered: Option<usize>) {
        if self.sidebar.hover != hovered {
            self.sidebar.hover = hovered;
            self.update_sidebar();
            self.view.request_redraw();
        }
    }

    /// The tab whose close button is at this pixel, if any. Only the
    /// hovered entry shows one, so only it can be hit.
    pub(in crate::app) fn tab_close_at_pixel(&self, x: f64, y: f64) -> Option<usize> {
        let index = self.sidebar.hover?;
        if self.tab_at_pixel(x, y) != Some(index) {
            return None;
        }
        let now = self.now();
        // A rail shows the button only once it is fully open; until
        // then the entry's key is drawn there, and a click is on the
        // entry.
        if !flux_renderer::sidebar_shows_close(self.sidebar.rail_open(now)) {
            return None;
        }
        let button = self.view.renderer.as_ref()?.sidebar_close_rect(
            index,
            self.sidebar_drawn_px(now),
            self.view.titlebar_height_px(),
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
    pub(in crate::app) fn on_sidebar(&self, x: f64, y: f64) -> bool {
        let width = f64::from(self.sidebar_reach_px(self.now()));
        x >= 0.0 && x < width && y >= f64::from(self.view.titlebar_height_px())
    }

    /// [`Self::on_sidebar`] for where the pointer is, if it is over
    /// the window at all.
    pub(in crate::app) fn pointer_on_sidebar(&self) -> bool {
        let at = self.mouse.last_cursor_pos;
        self.mouse.in_window && self.on_sidebar(at.x, at.y)
    }

    /// Which sidebar entry a click lands on, if inside the panel.
    pub(in crate::app) fn tab_at_pixel(&self, x: f64, y: f64) -> Option<usize> {
        if !self.on_sidebar(x, y) {
            return None;
        }
        let renderer = self.view.renderer.as_ref()?;
        let entry_h = f64::from(renderer.sidebar_entry_height());
        let top_pad = f64::from(renderer.sidebar_top_pad());
        let y = y - f64::from(self.view.titlebar_height_px()) - top_pad;
        if y < 0.0 {
            return None;
        }
        let idx = num::usize_from_f64(y / entry_h);
        // Entries that do not fit the window are not drawn; they must
        // not be clickable either (same test as the draw loop's).
        let window_h = f64::from(self.view.screen.height);
        let entry_bottom = f64::from(self.view.titlebar_height_px())
            + top_pad
            + num::f64_from_usize(idx + 1) * entry_h;
        (idx < self.term.mux.tabs.len() && entry_bottom <= window_h).then_some(idx)
    }

    /// Show/hide the sidebar (`toggle_sidebar`). Pane widths change; blocks
    /// survive via reflow re-anchoring.
    pub(in crate::app) fn toggle_sidebar(&mut self) {
        self.end_sidebar_drag();
        self.sidebar.visible = !self.sidebar.visible;
        // A rail comes back closed, and opens only if the pointer is
        // on it.
        self.sidebar.rail = crate::rail::Reveal::closed(self.now());
        self.aim_rail();
        self.sidebar.forget();
        self.apply_window_layout();
        self.update_display();
        self.update_input_display();
        self.view.request_redraw();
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
