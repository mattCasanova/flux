//! Surfaces in the app: what each one shows. A surface is a leaf of a
//! tab's tree that is not a shell. The mux knows where each is and
//! whether it has the focus (`Tab::focused_leaf`); this file knows
//! what each shows, and keeps no copy of the focus. The one kind so
//! far is the changes column, which opens at the tab's right edge.
//!
//! With a surface in focus no key, paste or wheel reaches a shell:
//! the helpers in `terminals.rs` read the focused pane, which is none
//! then. They must never read the shell in front instead.

mod column;
mod keys;

use std::collections::{HashMap, HashSet};

use flux_git::Root;
use flux_renderer::{ChangesHit, ChangesLook, NoticeTone};
use flux_terminal::PaneId;
use flux_types::Place;
use flux_types::{ChangesStrip, Color, ResolvedTheme};

use super::App;
use crate::mux::Leaf;
use flux_cards::Column;

pub(super) use keys::{OnSurface, on_surface};

/// The changes column's share of the tab's room when it opens.
const COLUMN_SHARE: f32 = 0.45;

/// How strong the band behind an added or removed line is.
const BAND_ALPHA: f32 = 0.16;

/// What each surface of every tab shows, by the surface's id.
#[derive(Default)]
pub(crate) struct Surfaces {
    /// What each surface the app opened shows. An entry is dropped in
    /// one place, `App::sweep_surfaces`, once no tab holds its surface.
    shows: HashMap<PaneId, Shows>,
    /// Surfaces a tab holds and the app opened none of: a bug, said
    /// once each.
    said_unknown: HashSet<PaneId>,
}

/// What one surface shows.
enum Shows {
    /// The changes column.
    Changes(Shown),
}

/// A changes column: its cards, the repository they are of, and what
/// of it the pointer is over.
struct Shown {
    column: Column,
    /// `None` until git has found the root of the shell's folder.
    root: Option<Root>,
    hover: ChangesHit,
}

impl Shown {
    fn new() -> Self {
        Self {
            column: Column::new(),
            root: None,
            hover: ChangesHit::Outside,
        }
    }
}

impl Surfaces {
    /// How many surfaces it keeps what they show for.
    #[cfg(test)]
    pub(in crate::app) fn count(&self) -> usize {
        self.shows.len()
    }

    /// Keep what the surfaces in `held` show, and drop the rest: their
    /// surfaces are in no tab. Says once of each surface in `held`
    /// that the app did not open. Gives back the asks of git the
    /// dropped columns waited on, for the hub to forget.
    fn sweep(&mut self, held: &[PaneId]) -> Vec<u64> {
        let mut forget = Vec::new();
        self.shows.retain(|id, shows| {
            let kept = held.contains(id);
            if !kept {
                log::debug!("surface {id} is in no tab: what it showed is dropped");
                let Shows::Changes(shown) = shows;
                forget.extend(shown.column.whos());
            }
            kept
        });
        self.said_unknown.retain(|id| held.contains(id));
        for id in held {
            if !self.shows.contains_key(id) {
                self.unknown(*id);
            }
        }
        forget
    }

    /// Surface `id` is in a tab, and the app opened no such surface.
    /// It shows nothing; said once.
    fn unknown(&mut self, id: PaneId) {
        if self.said_unknown.insert(id) {
            log::error!(
                "surface {id} is in a tab, and the app opened no such surface: it shows nothing"
            );
        }
    }
}

impl App {
    /// The surface with the focus in the tab in front, if one has it.
    pub(super) fn surface_in_focus(&self) -> Option<PaneId> {
        match self.term.mux.focused_tab()?.focused_leaf()? {
            Leaf::Surface(surface) => Some(surface.id()),
            Leaf::Shell(_) => None,
        }
    }

    /// Show changes: open the changes column at the right edge of the
    /// tab in front, with the focus; give it the focus if it is open
    /// without it; close it if it has the focus.
    pub(super) fn show_changes(&mut self) {
        let from = self.term.mux.focused_pane().map(|pane| pane.id);
        let Some(id) = self.changes_column_in_front() else {
            return self.open_changes_column(from);
        };
        if self.surface_in_focus() == Some(id) {
            self.close_surface(id);
        } else if self.term.mux.focus_leaf(id) {
            self.focus_left_shell(from);
            self.after_tab_switch();
        } else {
            log::error!(
                "the changes column {id} is in the tab in front, and the mux would not give it the focus"
            );
        }
    }

    /// The changes column of the tab in front, found from the mux's
    /// surfaces. A surface there that the app keeps nothing for is a
    /// bug: it is said and closed, and never left beside a second
    /// column.
    fn changes_column_in_front(&mut self) -> Option<PaneId> {
        let tab = self.term.mux.focused_tab()?;
        let (known, unknown): (Vec<PaneId>, Vec<PaneId>) = tab
            .surfaces()
            .into_iter()
            .map(crate::mux::Surface::id)
            .partition(|id| self.surfaces.shows.contains_key(id));
        for id in unknown {
            log::error!(
                "surface {id} is in the tab in front, and the app opened no such surface: it is closed"
            );
            self.close_surface(id);
        }
        known.first().copied()
    }

    /// Open the changes column at the right edge of the tab in front,
    /// with the focus, taken from shell `from`. The settings page never
    /// asks (`on_settings`), so a refusal is a bug: logged, and said on
    /// screen.
    fn open_changes_column(&mut self, from: Option<PaneId>) {
        match self.term.mux.open_surface_at_edge(COLUMN_SHARE) {
            Ok(id) => {
                self.surfaces.shows.insert(id, Shows::Changes(Shown::new()));
                self.focus_left_shell(from);
                self.ask_git_for_a_person();
                // What the hub holds already shows at once.
                self.columns_read_again(&[]);
                self.after_tab_switch();
            }
            Err(e) => {
                log::error!("the changes column did not open: {e:#}");
                self.flash_notice(
                    format!("could not show the changes: {e}"),
                    NoticeTone::Warning,
                );
            }
        }
    }

    /// The focus has just moved from shell `from`, the focused pane
    /// before, to a surface. What that shell held of the focus is let
    /// go, by its id, as the helpers answer for the focused pane, none
    /// now: a press forwarded to its program gets its release, and
    /// find's highlights go with the bar, which `after_tab_switch`
    /// then closes. Nothing when the focus came from no shell.
    pub(super) fn focus_left_shell(&mut self, from: Option<PaneId>) {
        let Some(from) = from else {
            return;
        };
        if self.surface_in_focus().is_none() {
            return;
        }
        self.end_mouse_drag_of(from);
        if matches!(self.overlays.popup, super::PopupState::Search)
            && let Some(pane) = self
                .term
                .mux
                .focused_tab_mut()
                .and_then(|tab| tab.root.find_mut(from))
        {
            pane.terminal.search_clear();
        }
    }

    /// Close surface `id` of the tab in front: the one road for every
    /// close the app asks for. The focus goes back to the shell under
    /// it. What it showed is dropped at the next sweep.
    pub(super) fn close_surface(&mut self, id: PaneId) {
        if !self.term.mux.close_surface(id) {
            log::error!(
                "surface {id} was to close, and the tab in front holds no such surface; nothing closed"
            );
            return;
        }
        if let Some(renderer) = &mut self.view.renderer {
            renderer.remove_pane(id);
        }
        self.forget_drawn_column(id);
        self.after_tab_switch();
    }

    /// The changes columns on screen. None when there is no tab in
    /// front, or no renderer: the caller leaves what is already drawn.
    fn changes_strips(&mut self) -> Option<Vec<ChangesStrip>> {
        let tab = self.term.mux.focused_tab()?;
        let theme = &self.prefs.theme;
        let renderer = self.view.renderer.as_ref()?;
        let mut columns = Vec::new();
        for leaf in tab.visible_leaves() {
            let Leaf::Surface(surface) = leaf else {
                continue;
            };
            let id = surface.id();
            match self.surfaces.shows.get_mut(&id) {
                Some(Shows::Changes(shown)) => {
                    let rect = surface.viewport();
                    let fits = renderer.changes_rows_that_fit(rect);
                    let look = changes_look(theme, shown.hover);
                    columns.push(ChangesStrip {
                        id,
                        view: shown.column.view(fits).clone(),
                        rect,
                        look,
                    });
                }
                None => self.surfaces.unknown(id),
            }
        }
        Some(columns)
    }

    /// Drop surface `id`'s column from what the next scene draws.
    pub(super) fn forget_drawn_column(&mut self, id: u64) {
        self.changes_drawn.retain(|column| column.id != id);
    }

    /// Drop every column from what the next scene draws.
    pub(super) fn forget_drawn_columns(&mut self) {
        self.changes_drawn.clear();
    }

    /// Draw what each surface on screen in the tab in front shows,
    /// where its leaf is. The renderer sends nothing again for a
    /// surface whose view, place and look have not changed.
    pub(super) fn draw_surfaces(&mut self) {
        let Some(columns) = self.changes_strips() else {
            return;
        };
        self.changes_drawn = columns;
        let Some(renderer) = &mut self.view.renderer else {
            return;
        };
        for column in &self.changes_drawn {
            renderer.set_surface_changes(column.id, Some(&column.view), column.rect, column.look);
        }
    }

    /// Drop what each surface no tab holds any more showed, and forget
    /// the asks of git it waited on; then ask for the diffs the columns
    /// on screen want. Every road a surface goes by (closed, its tab
    /// closed, its last shell gone) ends here, after each batch of
    /// events, as does every change to what a column shows.
    pub(super) fn sweep_surfaces(&mut self) {
        let held: Vec<PaneId> = self
            .term
            .mux
            .tabs
            .iter()
            .flat_map(crate::mux::Tab::surfaces)
            .map(crate::mux::Surface::id)
            .collect();
        for who in self.surfaces.sweep(&held) {
            self.git.hub.forget(who);
        }
        self.ask_for_diffs();
    }

    /// A press at `pos` on a surface of the tab in front: the surface
    /// takes the focus, and the press is its own, whole: no selection,
    /// no run of clicks, no link, nothing sent to a program, and its
    /// release is swallowed. The column acts on what it was on. True
    /// when the press was on a surface.
    pub(super) fn press_on_surface(&mut self, pos: Place) -> bool {
        let Some(id) = self.surface_at(pos) else {
            return false;
        };
        self.focus_leaf(id);
        self.mouse.swallow_release = true;
        self.mouse.end_the_run();
        self.press_on_column(id, pos);
        true
    }

    /// The surface under the pointer: the wheel there is the
    /// surface's, and no shell hears of it.
    pub(super) fn surface_under_pointer(&self) -> Option<PaneId> {
        self.surface_at(self.mouse.last_cursor_pos)
    }

    /// The surface of the tab in front under `pos`, if a surface is
    /// there.
    fn surface_at(&self, pos: Place) -> Option<PaneId> {
        let id = self.term.leaf_at_pixel(pos)?;
        let tab = self.term.mux.focused_tab()?;
        let surface = tab.surfaces().into_iter().any(|surface| surface.id() == id);
        surface.then_some(id)
    }
}

/// The colors of a column's diff from `theme`: green and red from its
/// palette, their bands faint, changed in yellow and a hunk in cyan;
/// and what of it the pointer is over.
const fn changes_look(theme: &ResolvedTheme, hover: ChangesHit) -> ChangesLook {
    let (added, removed) = (theme.ansi[2], theme.ansi[1]);
    ChangesLook {
        added,
        added_band: faint(added),
        removed,
        removed_band: faint(removed),
        changed: theme.ansi[3],
        hunk: theme.ansi[6],
        hover,
    }
}

/// `color` at the strength of a line's band.
const fn faint(color: Color) -> Color {
    Color::new(color.r, color.g, color.b, BAND_ALPHA)
}
