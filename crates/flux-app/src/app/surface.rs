//! Surfaces in the app: what each one shows. A surface is a leaf of a
//! tab's tree that is not a shell. The mux knows where each is and
//! whether it has the focus (`Tab::focused_leaf`); this file knows
//! what each shows, and keeps no copy of the focus. The one kind so
//! far is the changes column, which opens at the tab's right edge.
//!
//! With a surface in focus no key, paste or wheel reaches a shell:
//! the helpers in `terminals.rs` read the focused pane, which is none
//! then. They must never read the shell in front instead.

mod keys;

use std::collections::{HashMap, HashSet};

use flux_renderer::{ChangesHit, ChangesLook, ChangesView, NoticeTone};
use flux_terminal::PaneId;
use flux_types::{Color, ResolvedTheme};
use winit::dpi::PhysicalPosition;

use super::App;
use crate::mux::Leaf;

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
    Changes(ChangesView),
}

impl Surfaces {
    /// How many surfaces it keeps what they show for.
    #[cfg(test)]
    pub(in crate::app) fn count(&self) -> usize {
        self.shows.len()
    }

    /// Keep what the surfaces in `held` show, and drop the rest: their
    /// surfaces are in no tab. Says once of each surface in `held`
    /// that the app did not open.
    fn sweep(&mut self, held: &[PaneId]) {
        self.shows.retain(|id, _| {
            let kept = held.contains(id);
            if !kept {
                log::debug!("surface {id} is in no tab: what it showed is dropped");
            }
            kept
        });
        self.said_unknown.retain(|id| held.contains(id));
        for id in held {
            if !self.shows.contains_key(id) {
                self.unknown(*id);
            }
        }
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
                self.surfaces.shows.insert(id, Shows::Changes(reading()));
                self.focus_left_shell(from);
                self.ask_git_for_a_person();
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
        self.after_tab_switch();
    }

    /// Draw what each surface on screen in the tab in front shows,
    /// where its leaf is. The renderer sends nothing again for a
    /// surface whose view, place and look have not changed.
    pub(super) fn draw_surfaces(&mut self) {
        let Some(tab) = self.term.mux.focused_tab() else {
            return;
        };
        let look = changes_look(&self.prefs.theme);
        let Some(renderer) = &mut self.view.renderer else {
            return;
        };
        for leaf in tab.visible_leaves() {
            let Leaf::Surface(surface) = leaf else {
                continue;
            };
            let id = surface.id();
            match self.surfaces.shows.get(&id) {
                Some(Shows::Changes(view)) => {
                    renderer.set_surface_changes(id, Some(view), surface.viewport(), look);
                }
                None => self.surfaces.unknown(id),
            }
        }
    }

    /// Drop what each surface no tab holds any more showed. Every road
    /// a surface goes by (closed, its tab closed, its last shell gone)
    /// ends here, after each batch of events.
    pub(super) fn sweep_surfaces(&mut self) {
        let held: Vec<PaneId> = self
            .term
            .mux
            .tabs
            .iter()
            .flat_map(crate::mux::Tab::surfaces)
            .map(crate::mux::Surface::id)
            .collect();
        self.surfaces.sweep(&held);
    }

    /// A press at `pos` on a surface of the tab in front: the surface
    /// takes the focus, and the press is its own, whole: no selection,
    /// no run of clicks, no link, nothing sent to a program, and its
    /// release is swallowed. True when the press was on a surface.
    pub(super) fn press_on_surface(&mut self, pos: PhysicalPosition<f64>) -> bool {
        let Some(id) = self.surface_at(pos) else {
            return false;
        };
        self.focus_leaf(id);
        self.mouse.swallow_release = true;
        self.mouse.end_the_run();
        true
    }

    /// Whether the pointer is over a surface: the wheel there is the
    /// surface's, and no shell hears of it. Nothing in a surface
    /// scrolls yet.
    pub(super) fn wheel_on_surface(&self) -> bool {
        self.surface_at(self.mouse.last_cursor_pos).is_some()
    }

    /// The surface of the tab in front under `pos`, if a surface is
    /// there.
    fn surface_at(&self, pos: PhysicalPosition<f64>) -> Option<PaneId> {
        let id = self.term.leaf_at_pixel(pos)?;
        let tab = self.term.mux.focused_tab()?;
        let surface = tab.surfaces().into_iter().any(|surface| surface.id() == id);
        surface.then_some(id)
    }
}

/// What the changes column shows until it is read: its title, and
/// that it is reading.
fn reading() -> ChangesView {
    ChangesView {
        title: "Changes".into(),
        note: Some("reading…".into()),
        rows: Vec::new(),
        content_rows: 0,
        scroll_row: 0,
        digits: 3,
    }
}

/// The colors of a column's diff from `theme`: green and red from its
/// palette, their bands faint, changed in yellow and a hunk in cyan.
/// The pointer is over nothing of it.
const fn changes_look(theme: &ResolvedTheme) -> ChangesLook {
    let (added, removed) = (theme.ansi[2], theme.ansi[1]);
    ChangesLook {
        added,
        added_band: faint(added),
        removed,
        removed_band: faint(removed),
        changed: theme.ansi[3],
        hunk: theme.ansi[6],
        hover: ChangesHit::Outside,
    }
}

/// `color` at the strength of a line's band.
const fn faint(color: Color) -> Color {
    Color::new(color.r, color.g, color.b, BAND_ALPHA)
}
