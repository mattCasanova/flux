//! The sidebar: its rows, the hover card, the sweep on a working tab,
//! and what the pointer is over.

mod card;
mod edge;
mod facts;
mod groups;
mod named_row;
mod pointer;

pub(super) use card::folder_in_full;
pub(super) use facts::{git_branch, tab_label, tab_name};

use flux_renderer::{SidebarRow, TabStatus};
use flux_types::{CardStrip, SidebarStrip, num};

use crate::keys::Action;
use card::tab_card;
use facts::{TabFacts, tab_second_line};
use groups::{Plan, RowOf, Shown};

use super::App;

/// Everything the sidebar's picture depends on: its rows, the
/// focused row, the hovered row, panel width and window height (both
/// px).
pub(crate) type SidebarState = (
    flux_renderer::SidebarList,
    usize,
    Option<usize>,
    u32,
    u32,
    // How far the words are shown, in thousandths, and whether the
    // panel lies over the panes.
    u32,
    bool,
    // Whether the plus is lit: the pointer is on it, or its menu is
    // open.
    bool,
);

/// What of the sidebar the pointer is over, and is offered: one thing
/// at a time.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
enum Hover {
    /// A row: a tab's shows its close button, and its card.
    Row(usize),
    /// The plus over the rows: it is lit.
    Plus,
}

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
    /// The panel on the scene, as last prepared. `None` when the
    /// sidebar is off the screen.
    pub(crate) shown: Option<SidebarStrip>,
    /// What each row stands for, top to bottom, as the rows were last
    /// brought up to date: how a row that is pressed becomes a tab or
    /// a group.
    row_of: Vec<RowOf>,
    /// When the event loop must wake by itself to refresh the sidebar
    /// (a program's name settling, or it going quiet).
    pub(crate) wakeup: Option<std::time::Instant>,
    /// What the pointer is over and is offered: a row or the plus.
    hover: Option<Hover>,
    /// The card on show beside the hovered entry, and where: what
    /// was last handed to the renderer.
    pub(crate) last_card: Option<(flux_renderer::SidebarCard, u32, u32)>,
    /// A name being typed in a row, if one is (`naming.rs`).
    pub(in crate::app) naming: Option<super::naming::Naming>,
}

impl Sidebar {
    /// Shown, and as a rail, as the config says; nothing drawn yet.
    /// `now` is when Flux starts: the rail is closed as of then, and
    /// the sliding bars are counted from it.
    pub(crate) const fn new(config: flux_config::SidebarConfig, now: std::time::Instant) -> Self {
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
            shown: None,
            row_of: Vec::new(),
            wakeup: None,
            hover: None,
            last_card: None,
            naming: None,
        }
    }

    /// What was last drawn of the sidebar and its card no longer
    /// stands (new colors, a new font, a new size): draw both afresh
    /// at the next update.
    pub(in crate::app) fn forget(&mut self) {
        self.last_drawn = None;
        self.row_of.clear();
        self.last_card = None;
    }

    /// The row under the pointer, if it is on a row.
    pub(super) const fn hovered_row(&self) -> Option<usize> {
        match self.hover {
            Some(Hover::Row(row)) => Some(row),
            Some(Hover::Plus) | None => None,
        }
    }

    /// For tests: the pointer is offered nothing, no row and not the
    /// plus.
    #[cfg(test)]
    pub(super) const fn offers_nothing(&self) -> bool {
        self.hover.is_none()
    }

    /// A name is being typed in a row: the field has the keys.
    pub(in crate::app) const fn is_naming(&self) -> bool {
        self.naming.is_some()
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
        self.drop_naming_of_what_is_gone();
        let height = self.view.screen.height;
        if !self.sidebar.visible {
            self.draw_sidebar_hidden(height);
            return;
        }
        let width = self.sidebar_drawn_px(now);
        let labels = self.sidebar.rail_open(now);
        let floating = self.sidebar.as_rail && labels > 0.0;
        let plan = groups::plan(&self.term.mux, self.names_a_group());
        let SidebarRows {
            list,
            card,
            sliding,
        } = self.sidebar_rows(&plan, now);
        let focused = self.focused_row(&plan);
        // Even when nothing is drawn: two tabs whose rows look alike
        // can trade places, or one go as another like it comes.
        let row_of = plan.rows.iter().map(Shown::row_of).collect();
        self.sidebar.sweep.sliding = sliding;
        // Height is part of the state: the panel spans the window, so a
        // resize must rebuild even when the entries didn't change.
        let hovered = self
            .sidebar
            .hovered_row()
            .filter(|row| *row < list.rows.len());
        let (width_px, shown) = drawn_panel(width, labels);
        let plus_lit = self.plus_lit();
        let field_row = list.name_field.as_ref().map(|field| field.row);
        let state = (
            list, focused, hovered, width_px, height, shown, floating, plus_lit,
        );
        if self.sidebar.last_drawn.as_ref() != Some(&state) {
            let top = self.view.titlebar_height_px();
            let look = flux_renderer::SidebarLook {
                width,
                top,
                labels,
                floating,
                plus_lit,
            };
            self.sidebar.shown = Some(SidebarStrip {
                list: state.0.clone(),
                focused,
                hovered,
                look,
            });
            self.sidebar.last_drawn = Some(state);
            self.draw_footer();
        }
        self.sidebar.row_of = row_of;
        // Placed by the rows as drawn, so after them.
        let placed = self.place_card(card, hovered, width);
        self.show_sidebar_card(placed);
        self.drop_naming_out_of_sight(field_row);
    }

    /// The sidebar is collapsed: take it and its card off the screen.
    /// (The titlebar hosts the persistent toggle.)
    fn draw_sidebar_hidden(&mut self, height: u32) {
        self.show_sidebar_card(None);
        // Nothing slides in a sidebar that is not shown.
        self.sidebar.sweep.sliding = false;
        let none = flux_renderer::SidebarList::of_tabs(Vec::new());
        let state = (none, 0, None, 0, height, 0, false, false);
        self.sidebar.row_of.clear();
        if self.sidebar.last_drawn.as_ref() != Some(&state) {
            self.sidebar.last_drawn = Some(state);
            self.sidebar.shown = None;
            self.draw_footer();
        }
    }

    /// The plus is lit: the pointer is on it, or its menu is open.
    const fn plus_lit(&self) -> bool {
        matches!(self.sidebar.hover, Some(Hover::Plus))
            || matches!(
                &self.overlays.popup,
                super::PopupState::Menu(super::OpenMenu {
                    anchor: super::MenuAnchor::Plus,
                    ..
                })
            )
    }

    /// What each row stands for, top to bottom, as the tabs and groups
    /// are now. Taken from memory alone: no shell or folder is asked
    /// anything.
    fn rows_now(&self) -> Vec<RowOf> {
        let plan = groups::plan(&self.term.mux, self.names_a_group());
        plan.rows.iter().map(Shown::row_of).collect()
    }

    /// The rows of `plan` as they are drawn, and the card for the
    /// hovered row when it is a shell's.
    fn sidebar_rows(&self, plan: &Plan<'_>, now: std::time::Instant) -> SidebarRows {
        let mut rows = SidebarRows {
            list: flux_renderer::SidebarList {
                rows: Vec::with_capacity(plan.rows.len()),
                open_box: plan.open_box.clone(),
                name_field: self.name_field(plan),
            },
            card: None,
            sliding: false,
        };
        // Where a sliding bar has got to in its crossing.
        let slide = self.sidebar.sweep.phase(now);
        for (row, shown) in plan.rows.iter().enumerate() {
            let drawn = match shown {
                Shown::Tab { tab, digit, .. } => {
                    let facts = TabFacts::of(tab, now);
                    if self.sidebar.hovered_row() == Some(row) && tab.page().is_none() {
                        rows.card = Some(tab_card(tab, &facts, now));
                    }
                    let sweep = self.tab_sweep(tab, facts.status, slide);
                    if matches!(sweep, Some(flux_renderer::Sweep::Sliding(_))) {
                        rows.sliding = true;
                    }
                    SidebarRow::Tab(self.sidebar_entry(tab, *digit, &facts, sweep))
                }
                Shown::Group(at) => SidebarRow::Group(self.group_row(at, now)),
            };
            rows.list.rows.push(drawn);
        }
        rows
    }

    /// The row of the tab on screen in `plan`. With no tab there is no
    /// row to mark, and no row at all.
    fn focused_row(&self, plan: &Plan<'_>) -> usize {
        let current = self.term.mux.current_tab;
        let row = plan
            .rows
            .iter()
            .position(|shown| matches!(shown, Shown::Tab { index, .. } if *index == current));
        row.unwrap_or_else(|| {
            if !self.term.mux.tabs.is_empty() {
                log::error!(
                    "tab {current} is on screen and has no row in the sidebar: no row is marked"
                );
            }
            plan.rows.len()
        })
    }

    /// The chord of digit key `digit` (from 0), short, for a row's far
    /// end ("⌘1"). Empty for a row no digit goes to, which is usual:
    /// past the ninth, a tab while there are groups, or a digit
    /// unbound.
    fn digit_hint(&self, digit: Option<usize>) -> String {
        let action = digit.and_then(|n| Action::GROUPS.get(n));
        action
            .and_then(|action| self.prefs.keymap.chord_for(*action))
            .map(super::super::keys::Chord::to_symbols)
            .unwrap_or_default()
    }

    /// The sidebar's entry for `tab`, which digit key `digit` goes to,
    /// if one does.
    fn sidebar_entry(
        &self,
        tab: &crate::mux::Tab,
        digit: Option<usize>,
        facts: &TabFacts,
        sweep: Option<flux_renderer::Sweep>,
    ) -> flux_renderer::SidebarEntry {
        flux_renderer::SidebarEntry {
            title: tab_label(tab),
            subtitle: tab_second_line(tab, facts),
            status: facts.status,
            icon: match tab.page() {
                Some(crate::mux::Page::Settings) => flux_renderer::Icon::Settings,
                None => flux_renderer::Icon::SquareTerminal,
            },
            hint: self.digit_hint(digit),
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
        let (card, row) = card.zip(hovered)?;
        let row = self.view.renderer.as_ref()?.sidebar_row_rect(row)?;
        Some((card, num::u32_from_f32(width), num::u32_from_f32(row.y)))
    }

    /// Draw the next frame of the sliding bars and nothing else: the
    /// entries as last drawn, with their bars moved on.
    pub(crate) fn advance_sweep(&mut self, now: std::time::Instant) {
        let slide = self.sidebar.sweep.phase(now);
        let Some((list, focused, hovered, width, _, labels, floating, plus_lit)) =
            &mut self.sidebar.last_drawn
        else {
            return;
        };
        for row in &mut list.rows {
            match row {
                SidebarRow::Tab(entry) => {
                    if let Some(flux_renderer::Sweep::Sliding(at)) = &mut entry.sweep {
                        *at = slide;
                    }
                }
                // A group's row has no bar.
                SidebarRow::Group(_) => {}
            }
        }
        let look = flux_renderer::SidebarLook {
            width: num::f32_from_u32(*width),
            top: 0.0,
            labels: num::f32_from_u32(*labels) / 1000.0,
            floating: *floating,
            plus_lit: *plus_lit,
        };
        let (list, focused, hovered) = (list.clone(), *focused, *hovered);
        let top = self.view.titlebar_height_px();
        self.sidebar.shown = Some(SidebarStrip {
            list,
            focused,
            hovered,
            look: flux_renderer::SidebarLook { top, ..look },
        });
        self.draw_footer();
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
        self.card_drawn = card.as_ref().map(|(card, left, top)| CardStrip {
            card: card.clone(),
            left: num::f32_from_u32(*left),
            top: num::f32_from_u32(*top),
        });
        self.sidebar.last_card = card;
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

/// The panel `width` pixels wide with its words shown `labels` of the
/// way, as the sidebar's state keeps it: whole pixels, thousandths.
fn drawn_panel(width: f32, labels: f32) -> (u32, u32) {
    (
        num::u32_from_f32(width),
        num::u32_from_f32((labels * 1000.0).round()),
    )
}

/// The sidebar as it is to be drawn: its rows and box, the card for
/// the hovered tab, and whether any row has a sliding bar (frames are
/// then owed).
struct SidebarRows {
    list: flux_renderer::SidebarList,
    card: Option<flux_renderer::SidebarCard>,
    sliding: bool,
}
