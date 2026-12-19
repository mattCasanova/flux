//! The footer strip along the foot of the tab in front: where it is,
//! the room it takes from the panes, what it shows, and a press on it.
//!
//! It shows the shell in front's folder and, once git has read its
//! repository, the branch and how much changed. It reads what the hub
//! holds and asks git nothing.

use flux_changes::status::Head;
use flux_git::Changes;
use flux_renderer::{Chip, ChipKind, FooterLook, FooterView};
use flux_types::Place;
use flux_types::{FooterStrip, GitState, Rect, ResolvedTheme, Scene, num};

use super::App;
use super::sidebar::folder_in_full;
use crate::keys::Action;
use flux_cards::changes_chip;
use flux_config::FluxConfig;

mod pick;

/// The fewest rows of cells the panes keep: below that the window has
/// no strip.
const LEAST_PANE_ROWS: f32 = 2.0;

/// The fewest columns of cells the strip spans, as wide as the panes
/// beside the sidebar: in a window dragged narrower, there is none.
const LEAST_COLUMNS: f32 = 2.0;

impl App {
    /// Where the strip is: from the sidebar's edge to the window's
    /// right, a row of the UI tall, at the window's foot. A rail lies
    /// over it, as over the panes. `None` when there is no strip: it
    /// is turned off, no tab or the settings page is in front, there
    /// is no renderer, the panes would keep under two rows of cells,
    /// or the window beside the sidebar is under two columns wide.
    pub(super) fn footer_rect(&self) -> Option<Rect> {
        if !self.prefs.config.footer.show
            || self.term.mux.focused_tab().is_none()
            || self.term.settings_shown()
        {
            return None;
        }
        let renderer = self.view.renderer.as_ref()?;
        let height = renderer.footer_height();
        let screen = self.view.screen;
        let window_h = num::f32_from_u32(screen.height);
        let pad_y = super::layout::padding_y(&self.prefs.config, screen.scale);
        let left = window_h - pad_y * 2.0 - self.view.titlebar_height_px() - height;
        if left < renderer.cell_metrics().height * LEAST_PANE_ROWS {
            return None;
        }
        let x = self.sidebar_width_px();
        let width = num::f32_from_u32(screen.width) - x;
        if width < renderer.cell_metrics().width * LEAST_COLUMNS {
            return None;
        }
        Some(Rect::new(x, window_h - height, width, height))
    }

    /// A saved config turned the strip on or off: the panes take its
    /// room back, or give it.
    pub(super) fn show_footer_change(&mut self, old: &FluxConfig) {
        if self.prefs.config.footer != old.footer {
            self.apply_window_layout();
            self.update_display();
            self.update_input_display();
        }
    }

    /// What the strip shows: the folder of the shell in front, `~` for
    /// home; once git has read its repository, its branch (or the
    /// commit a detached head is on) and, when a file is changed, the
    /// count. Each is marked while the pointer is over it, for a press
    /// acts on each. No chip while the
    /// shell in front has not said its folder.
    pub(super) fn footer_view(&self) -> FooterView {
        let folder = self
            .term
            .mux
            .focused_tab()
            .and_then(crate::mux::Tab::shell_in_front)
            .and_then(crate::mux::Pane::folder);
        let Some(folder) = folder else {
            return FooterView::default();
        };
        let hover = self.footer_hover;
        let marked = |kind| hover == Some(kind);
        let mut chips = vec![chip(
            ChipKind::Folder,
            folder_in_full(folder),
            marked(ChipKind::Folder),
        )];
        if let Some(git) = self.repo_in_front().map(git_state) {
            if let Some(branch) = git.branch {
                chips.push(chip(ChipKind::Branch, branch, marked(ChipKind::Branch)));
            }
            if let Some(count) = git.changes {
                chips.push(chip(ChipKind::Changes, count, marked(ChipKind::Changes)));
            }
        }
        FooterView { chips }
    }

    /// Hand the scene to the renderer: the strip as it is now, the
    /// sidebar last prepared, the settings page last prepared, the
    /// palette last prepared, the changes columns last prepared,
    /// the notice last prepared, the dialog last prepared, and the
    /// title bar last prepared, the find bar last prepared, and the
    /// history panel last prepared, the sidebar card last prepared,
    /// the input bars last prepared, the completion menu last
    /// prepared, the panes last prepared, and the frames last
    /// prepared. A region drawn as it was sends nothing. No strip,
    /// no sidebar, no page, or no palette, takes that region down.
    pub(super) fn draw_footer(&mut self) {
        let footer = self.footer_rect().map(|at| FooterStrip {
            view: self.footer_view(),
            at,
            look: footer_look(&self.prefs.theme),
        });
        let sidebar = self.sidebar.shown.clone();
        let page = self.settings_drawn.clone();
        let overlay = self.overlay_drawn.clone();
        let changes = self.changes_drawn.clone();
        let notice = self.notice_drawn.clone();
        let dialog = self.dialog_drawn.clone();
        let titlebar = self.view.titlebar_drawn;
        let find = self.find_drawn.clone();
        let history = self.history_drawn.clone();
        let card = self.card_drawn.clone();
        let bars = self.bars_drawn.clone();
        let completion = self.completion_drawn.clone();
        let panes = self.panes_drawn.clone();
        let frames = self.frames_drawn.clone();
        let Some(renderer) = self.view.renderer.as_mut() else {
            return;
        };
        renderer.draw(&Scene {
            footer,
            sidebar,
            page,
            overlay,
            changes,
            notice,
            dialog,
            titlebar,
            find,
            history,
            card,
            bars,
            completion,
            panes,
            frames,
        });
    }

    /// A left press at `pos`. On the strip it is the strip's, whole: no
    /// pane hears it, its release is swallowed, and no press after it
    /// makes a double-click with it. On the folder it offers the
    /// folders to `cd` to; on the branch, the branches to check out;
    /// on the count it opens or closes the changes column, as the
    /// chord does. True when it was on the strip.
    pub(super) fn press_on_footer(&mut self, pos: Place) -> bool {
        let (x, y) = (num::f32_from_f64(pos.x), num::f32_from_f64(pos.y));
        if !self.footer_rect().is_some_and(|rect| inside(rect, x, y)) {
            return false;
        }
        self.mouse.swallow_release = true;
        self.mouse.end_the_run();
        match self.chip_at(x, y) {
            Some(ChipKind::Folder) => self.pick_folder_from_footer(),
            Some(ChipKind::Branch) => self.pick_branch_from_footer(),
            Some(ChipKind::Changes) => match show_changes_action() {
                Some(action) => {
                    self.run_action(action);
                }
                None => {
                    log::error!("no action shows the changes: a press on the count does nothing");
                }
            },
            // The strip between the chips acts on nothing.
            None => {}
        }
        true
    }

    /// The pointer moved or left: the chip under it is marked while
    /// the pointer is over it, and a frame is asked for when
    /// that changed.
    pub(super) fn footer_hover_moved(&mut self) {
        let pos = self.mouse.last_cursor_pos;
        let free =
            self.mouse.in_window && !self.overlays.modal_open() && !self.on_sidebar(pos.x, pos.y);
        let over = free
            .then(|| self.chip_at(num::f32_from_f64(pos.x), num::f32_from_f64(pos.y)))
            .flatten();
        if over != self.footer_hover {
            self.footer_hover = over;
            self.draw_footer();
            self.view.request_redraw();
        }
    }

    /// The chip of the strip, as last drawn, under (`x`, `y`).
    fn chip_at(&self, x: f32, y: f32) -> Option<ChipKind> {
        self.footer_rect()?;
        self.view.renderer.as_ref()?.footer_hit(x, y)
    }
}

/// Show changes, run by the road its chord takes (`run_action`), so
/// its gates hold for a press as for a key.
fn show_changes_action() -> Option<Action> {
    Action::ALL
        .iter()
        .copied()
        .find(|action| action.shows_changes())
}

/// The chips' colors from `theme`'s palette: the folder blue, the
/// branch in the text's color, the count magenta, and lines added
/// and removed green and red, as the changes column has them.
pub(in crate::app) const fn footer_look(theme: &ResolvedTheme) -> FooterLook {
    FooterLook {
        folder: theme.ansi[4],
        branch: theme.foreground,
        count: theme.ansi[5],
        added: theme.ansi[2],
        removed: theme.ansi[1],
    }
}

/// A chip of the strip.
const fn chip(kind: ChipKind, text: String, hovered: bool) -> Chip {
    Chip {
        kind,
        text,
        hovered,
    }
}

/// The name a head goes by: its branch's, born or not, or the commit
/// it is on.
/// What the bottom row and a block's heading show of `changes`: the
/// branch, or the commit a detached head is on, and how much is
/// changed, when anything is.
pub(super) fn git_state(changes: &Changes) -> GitState {
    GitState {
        branch: changes.head.as_ref().map(|head| head_name(head).to_owned()),
        changes: changes_chip(&changes.totals),
    }
}

fn head_name(head: &Head) -> &str {
    match head {
        Head::Branch(name) | Head::Unborn(name) | Head::Detached(name) => name,
    }
}

/// Whether (`x`, `y`) is in `rect`.
fn inside(rect: Rect, x: f32, y: f32) -> bool {
    x >= rect.x && x < rect.x + rect.width && y >= rect.y && y < rect.y + rect.height
}
