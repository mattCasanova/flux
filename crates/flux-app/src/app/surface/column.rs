//! The changes column wired to the app: what git said reaches each
//! column, the diffs of the cards on screen are asked, and what a key,
//! a press or the wheel made the column ask for is done.
//!
//! Diffs are asked in one place, [`App::ask_for_diffs`], after each
//! batch of events: never from a draw, never on a clock.

use std::path::{Path, PathBuf};

use flux_changes::diff::FileDiff;
use flux_git::{AskError, Hub, Root, RootIs};
use flux_renderer::{ChangesHit, NoticeTone};
use flux_terminal::PaneId;
use flux_types::num;
use winit::dpi::PhysicalPosition;
use winit::event::MouseScrollDelta;
use winit::keyboard::{Key, ModifiersState};

use super::{Shown, Shows};
use crate::app::App;
use crate::app::links::Open;
use crate::cards::{COLUMN_KEYS, Column, ColumnKey, Did, Listed, Says};
use crate::keys::Chord;
use crate::mux::Leaf;

impl Shown {
    /// Read again what the hub holds for the shell in `folder`. The
    /// list is made again when the repository is another, or is one of
    /// `fresh`, whose changes have just come. Gives back the asks no
    /// card waits on any more, for the hub to forget.
    fn read_again(&mut self, hub: &Hub, folder: Option<&Path>, fresh: &[Root]) -> Vec<u64> {
        let Some(folder) = folder else {
            self.column.says(Says::NoFolder);
            return Vec::new();
        };
        let root = match hub.root_known(folder) {
            None | Some(RootIs::Asking) => {
                self.column.says(Says::Reading);
                return Vec::new();
            }
            Some(RootIs::Not(error)) => {
                self.column.says(Says::Failed(error.to_string()));
                return Vec::new();
            }
            Some(RootIs::Is(root)) => root,
        };
        let mut forget = Vec::new();
        let another = self.root.as_ref() != Some(root);
        if another {
            forget = self.column.whos();
            self.column = Column::new();
            self.root = Some(root.clone());
        } else if !fresh.contains(root) {
            return forget;
        }
        match hub.changes(root) {
            Some(Ok(changes)) => forget.extend(self.column.listed(Listed {
                files: &changes.files,
                totals: changes.totals,
                filters_off: &changes.filters_off,
                cut: changes.cut,
            })),
            Some(Err(error)) => self.column.says(Says::Failed(error.to_string())),
            None => self.column.says(Says::Reading),
        }
        forget
    }
}

impl App {
    /// git said something: each column, in every tab, reads again what
    /// the hub holds for the shell in front of its tab. `fresh` are the
    /// repositories whose changes have just come.
    pub(in crate::app) fn columns_read_again(&mut self, fresh: &[Root]) {
        let mut forget = Vec::new();
        for tab in &self.term.mux.tabs {
            let folder = tab.shell_in_front().and_then(crate::mux::Pane::folder);
            for surface in tab.surfaces() {
                if let Some(Shows::Changes(shown)) = self.surfaces.shows.get_mut(&surface.id()) {
                    forget.extend(shown.read_again(&self.git.hub, folder, fresh));
                }
            }
        }
        for who in forget {
            self.git.hub.forget(who);
        }
    }

    /// The diff asked under `who` came: the column that waits on it
    /// takes it. None waiting is a bug: the hub drops the answers of
    /// asks forgotten.
    pub(in crate::app) fn diff_came(&mut self, who: u64, result: Result<FileDiff, AskError>) {
        let waiting = self.surfaces.shows.values_mut().find_map(|shows| {
            let Shows::Changes(shown) = shows;
            shown.column.whos().contains(&who).then_some(shown)
        });
        let taken = waiting.is_some_and(|shown| shown.column.diff_is(who, result));
        if !taken {
            log::error!("git: a diff came for ask {who}, and no column waits on it");
        }
    }

    /// Ask git for the diffs the columns on screen want, and forget
    /// the asks they let go of. Drawn again when anything was asked.
    pub(super) fn ask_for_diffs(&mut self) {
        let Some(tab) = self.term.mux.focused_tab() else {
            return;
        };
        let Some(renderer) = self.view.renderer.as_ref() else {
            return;
        };
        let mut asked = false;
        for leaf in tab.visible_leaves() {
            let Leaf::Surface(surface) = leaf else {
                continue;
            };
            let Some(Shows::Changes(shown)) = self.surfaces.shows.get_mut(&surface.id()) else {
                continue;
            };
            let wants = shown
                .column
                .wants(renderer.changes_rows_that_fit(surface.viewport()));
            for who in wants.forget {
                self.git.hub.forget(who);
            }
            let Some(root) = &shown.root else {
                if !wants.ask.is_empty() {
                    log::error!("changes column: it wants diffs, and knows no repository");
                }
                continue;
            };
            for want in wants.ask {
                let who = self.git.new_who();
                self.git.hub.want_diff(who, root, &want.entry, want.side);
                shown.column.asked(&want.card, who);
                asked = true;
            }
        }
        if asked {
            self.draw_surfaces();
            self.view.request_redraw();
        }
    }

    /// What the column of the tab in front shows now, for a test.
    #[cfg(test)]
    pub(in crate::app) fn column_shows(&mut self) -> Option<flux_renderer::ChangesView> {
        let id = self.term.mux.focused_tab()?.surfaces().first()?.id();
        let fits = self.column_fits(id);
        let Some(Shows::Changes(shown)) = self.surfaces.shows.get_mut(&id) else {
            return None;
        };
        Some(shown.column.view(fits).clone())
    }

    /// How many rows of column `id` fit where it is laid out: 0 when
    /// it is not on screen.
    fn column_fits(&self, id: PaneId) -> usize {
        let Some(tab) = self.term.mux.focused_tab() else {
            return 0;
        };
        let Some(renderer) = self.view.renderer.as_ref() else {
            return 0;
        };
        let surfaces = tab.surfaces();
        let Some(surface) = surfaces.iter().find(|surface| surface.id() == id) else {
            return 0;
        };
        renderer.changes_rows_that_fit(surface.viewport())
    }

    /// Hand column `id` what `act` does to it, with the rows that fit,
    /// and do what it asks.
    fn act_on_column(&mut self, id: PaneId, act: impl FnOnce(&mut Column, usize) -> Did) {
        let fits = self.column_fits(id);
        let Some(Shows::Changes(shown)) = self.surfaces.shows.get_mut(&id) else {
            log::error!(
                "surface {id} has the focus or the pointer, and the app keeps no column for it"
            );
            return;
        };
        let did = act(&mut shown.column, fits);
        self.column_did(id, did);
    }

    /// A key that no action took, with column `id` in focus: one of
    /// the column's own, or nothing.
    pub(in crate::app) fn key_on_column(&mut self, id: PaneId, key: &Key) {
        if let Some(key) = column_key(key, self.modifiers) {
            self.act_on_column(id, |column, fits| column.key(key, fits));
        }
    }

    /// Column `id` acts on `key`: a scroll action's, with the column
    /// in focus.
    pub(in crate::app) fn key_column(&mut self, id: PaneId, key: ColumnKey) {
        self.act_on_column(id, |column, fits| column.key(key, fits));
    }

    /// A left press at `pos` on column `id`: on a card, a chevron or
    /// a button, the column acts on it.
    pub(super) fn press_on_column(&mut self, id: PaneId, pos: PhysicalPosition<f64>) {
        let hit = self.column_hit(id, pos);
        self.act_on_column(id, |column, _| column.press(hit));
    }

    /// The wheel over column `id`: whole lines scroll it.
    pub(in crate::app) fn wheel_on_column(&mut self, id: PaneId, delta: MouseScrollDelta) {
        let Some(lines) = self.wheel_lines(delta) else {
            return;
        };
        // Up the wheel is up the column: rows above come down.
        let Ok(rows) = isize::try_from(-lines) else {
            log::error!("the wheel moved {lines} lines, more than the column counts");
            return;
        };
        self.act_on_column(id, |column, fits| column.wheel(rows, fits));
    }

    /// The pointer moved or left: each column of the tab in front marks
    /// what is under it, and is drawn again when that changed.
    pub(in crate::app) fn column_hover_moved(&mut self) {
        let Some(tab) = self.term.mux.focused_tab() else {
            return;
        };
        let ids: Vec<PaneId> = tab
            .surfaces()
            .into_iter()
            .map(crate::mux::Surface::id)
            .collect();
        let pos = self.mouse.last_cursor_pos;
        let mut changed = false;
        for id in ids {
            let hit = if self.mouse.in_window && !self.overlays.modal_open() {
                self.column_hit(id, pos)
            } else {
                ChangesHit::Outside
            };
            if let Some(Shows::Changes(shown)) = self.surfaces.shows.get_mut(&id)
                && shown.hover != hit
            {
                shown.hover = hit;
                changed = true;
            }
        }
        if changed {
            self.draw_surfaces();
            self.view.request_redraw();
        }
    }

    /// What of column `id`, as last drawn, is at `pos`.
    fn column_hit(&self, id: PaneId, pos: PhysicalPosition<f64>) -> ChangesHit {
        let Some(renderer) = self.view.renderer.as_ref() else {
            return ChangesHit::Outside;
        };
        renderer.changes_hit(id, num::f32_from_f64(pos.x), num::f32_from_f64(pos.y))
    }

    /// Do what column `id` asked.
    fn column_did(&mut self, id: PaneId, did: Did) {
        match did {
            Did::Nothing => {}
            Did::Redraw => {
                self.draw_surfaces();
                self.view.request_redraw();
            }
            Did::Open(path) => {
                if let Some(full) = self.in_column_root(id, &path) {
                    self.open_from_column(full);
                }
            }
            Did::CopyPath(path) => {
                if let Some(full) = self.in_column_root(id, &path) {
                    let shown = full.display().to_string();
                    self.desktop.set_clipboard_text(shown.clone());
                    self.flash_notice(format!("copied {shown}"), NoticeTone::Info);
                }
            }
            Did::Refresh => self.ask_git_for_a_person(),
            Did::Back => self.back_to_the_shell(),
        }
    }

    /// `path`, from the root of column `id`'s repository, in full.
    /// A card with no repository is a bug.
    fn in_column_root(&self, id: PaneId, path: &Path) -> Option<PathBuf> {
        let root = match self.surfaces.shows.get(&id) {
            Some(Shows::Changes(shown)) => shown.root.as_ref(),
            None => None,
        };
        let Some(root) = root else {
            log::error!(
                "column {id} asked for {}, and knows no repository",
                path.display()
            );
            return None;
        };
        Some(root.path().join(path))
    }

    /// Open `full`, a file a card is of, as a Cmd+click on its path
    /// would. A file gone from the disk (deleted) is not opened.
    fn open_from_column(&mut self, full: PathBuf) {
        if full.is_file() {
            self.open_and_say(&Open::File(full));
        } else {
            self.flash_notice(
                format!("{} is not on disk", full.display()),
                NoticeTone::Warning,
            );
        }
    }

    /// Give the focus back to the shell in front; the column stays.
    fn back_to_the_shell(&mut self) {
        let shell = self
            .term
            .mux
            .focused_tab()
            .and_then(crate::mux::Tab::shell_in_front)
            .map(|pane| pane.id);
        match shell {
            Some(id) => self.focus_leaf(id),
            None => log::error!("the column gives the focus back, and its tab has no shell"),
        }
    }
}

/// The column's own key for `key` held with `mods`, if it is one.
fn column_key(key: &Key, mods: ModifiersState) -> Option<ColumnKey> {
    let pressed = Chord::from_event(key, mods)?;
    COLUMN_KEYS
        .iter()
        .find_map(|(name, column_key, _)| match Chord::parse(name) {
            Ok(chord) => (chord == pressed).then_some(*column_key),
            Err(e) => {
                log::error!("the column's key {name:?} is not a key: {e}");
                None
            }
        })
}
