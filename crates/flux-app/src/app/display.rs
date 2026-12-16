//! Display refresh — pushing the current terminal + input state to the
//! renderer and requesting a redraw from winit. This is the narrow
//! "tell the GPU what to show" surface; the rendering code itself lives
//! entirely in `flux-renderer`.

mod history;
mod input_bar;

pub(super) use input_bar::bar_cursor;

use super::{App, PopupState};

impl App {
    /// Render every pane of the current tab. The focused pane decides
    /// the window's padding color and shows the shell cursor when the
    /// PTY owns the keyboard (alt screen OR a running command — sudo,
    /// ssh, REPLs); at the prompt the input bar owns cursor display.
    pub(super) fn update_display(&mut self) {
        let Some(tab) = self.term.mux.focused_tab_mut() else {
            return;
        };
        let focus = tab.focus;
        let mut frames: Vec<(u64, flux_types::TerminalGrid, flux_renderer::PaneView)> = Vec::new();
        for pane in tab.visible_panes_mut() {
            let alt = pane.terminal.is_alt_screen();
            let is_focus = pane.id == focus;
            let show_cursor = is_focus && (alt || pane.terminal.is_executing());
            let grid = pane.terminal.grid_snapshot();
            frames.push((
                pane.id,
                grid,
                flux_renderer::PaneView {
                    origin: [pane.viewport.x, pane.viewport.y],
                    bottom_anchor: !alt,
                    show_cursor,
                    drives_clear_color: is_focus,
                },
            ));
        }
        let Some(renderer) = &mut self.view.renderer else {
            return;
        };
        for (id, grid, view) in &frames {
            renderer.set_pane_grid(*id, grid, *view);
        }
    }

    /// Take the cursor's shape and blinking from the config: for
    /// launch, and whenever either is changed.
    pub(crate) fn apply_cursor_look(&mut self) {
        self.view.cursor_on = true;
        self.view.cursor_turns_at = self
            .prefs
            .config
            .cursor
            .blink
            .then(|| self.now() + super::CURSOR_BLINK);
        self.show_cursor_phase();
    }

    /// Draw the cursor as it now is: shown or, in a blink's off half,
    /// not.
    pub(crate) fn show_cursor_phase(&mut self) {
        let style = self.prefs.config.cursor.look();
        let on = self.view.cursor_on;
        if let Some(renderer) = &mut self.view.renderer {
            renderer.set_cursor(style, on);
        }
        self.update_display();
        self.update_input_display();
        self.view.request_redraw();
    }

    /// A key was pressed: a blinking cursor shows at once and starts
    /// its count again, so it is never hidden while you type.
    pub(crate) fn wake_cursor(&mut self) {
        if self.view.cursor_turns_at.is_none() {
            return;
        }
        self.view.cursor_turns_at = Some(self.now() + super::CURSOR_BLINK);
        if !self.view.cursor_on {
            self.view.cursor_on = true;
            let style = self.prefs.config.cursor.look();
            if let Some(renderer) = &mut self.view.renderer {
                renderer.set_cursor(style, true);
            }
            // The key's own handling redraws what it changes; this
            // covers a key that changes nothing on screen.
            self.update_display();
            self.update_input_display();
            self.view.request_redraw();
        }
    }

    /// The completion menu as it is to be drawn, if it is up: the
    /// side of the line being typed it stands on, the candidates
    /// that fit there, the one stood on among them, and its card.
    ///
    /// It stands inside its own pane if a row fits there. If none
    /// does, it may stand over the panes around it, anywhere in the
    /// window. A menu with no room for one row there either is
    /// closed: one that is up and not drawn would take keys unseen.
    fn menu_shown(&mut self, room: MenuRoom) -> Option<MenuShown> {
        let place = self.view.renderer.as_ref().and_then(|renderer| {
            let side = |(above, below): (f32, f32)| {
                menu_side(
                    renderer.autocomplete_fit(above),
                    renderer.autocomplete_fit(below),
                )
            };
            side(room.pane).or_else(|| side(room.window))
        });
        let selected = self.typing.autocomplete.selected_index();
        let on_offer = self.autocomplete_popup_data();
        if on_offer.is_some() && place.is_none() {
            log::info!(
                "the completion menu has no room for a row above or below the line being typed ({room:?} px); it is closed"
            );
            self.typing.autocomplete.dismiss();
            self.overlays.popup = PopupState::Hidden;
        }
        let was_first = self.typing.menu_first;
        let rows = on_offer.zip(place).map(|(all, at)| {
            let (side, fit) = at;
            let (rows, counted) = menu_rows(all.len(), fit);
            let first = menu_first(was_first, selected, rows, all.len());
            let count = counted.then_some((selected + 1, all.len()));
            let shown: Vec<_> = all.into_iter().skip(first).take(rows).collect();
            (side, first, shown, count)
        });
        self.typing.menu_first = rows.as_ref().map_or(0, |(_, first, _, _)| *first);
        let Some((side, first, candidates, count)) = rows else {
            // The menu is down: what was known of an entry is
            // looked up afresh next time.
            self.typing.menu_detail = None;
            return None;
        };
        Some(MenuShown {
            side,
            count,
            candidates,
            selected: selected.saturating_sub(first),
            detail: self.typing.detail_of_picked(),
        })
    }

    /// Candidate list for the popup, if it should be visible.
    fn autocomplete_popup_data(&self) -> Option<Vec<(String, flux_renderer::PopupKind)>> {
        if !(matches!(self.overlays.popup, PopupState::Autocomplete)
            && self.typing.autocomplete.active())
        {
            return None;
        }
        Some(
            self.typing
                .autocomplete
                .visible_candidates()
                .iter()
                .map(|c| {
                    let kind = match c.kind {
                        flux_input::CandidateKind::Directory => flux_renderer::PopupKind::Directory,
                        flux_input::CandidateKind::File => flux_renderer::PopupKind::File,
                        flux_input::CandidateKind::Symlink => flux_renderer::PopupKind::Symlink,
                        flux_input::CandidateKind::Other => flux_renderer::PopupKind::Other,
                    };
                    // A folder, or a link to one, is shown with the
                    // slash it will be given.
                    let name = if c.is_folder() {
                        format!("{}/", c.name)
                    } else {
                        c.name.clone()
                    };
                    (name, kind)
                })
                .collect(),
        )
    }

    pub(super) fn handle_redraw(&mut self) {
        // Drag-autoscroll advances frame-paced: while a selection drag
        // rests past the output edge, each redraw scrolls another step
        // and requests the next frame.
        self.step_drag_autoscroll();

        let Some(renderer) = &mut self.view.renderer else {
            return;
        };
        match renderer.render() {
            Ok(()) => self.term.confirm_restore(),
            Err(e) => log::error!("Render error: {e}"),
        }
    }
}

/// The height a completion menu may fill, in pixels, above the
/// cursor's row and below the last line being typed.
#[derive(Debug, Clone, Copy, Default, PartialEq)]
pub(super) struct MenuRoom {
    /// Inside the pane: from its top, and to its bottom.
    pub(super) pane: (f32, f32),
    /// Inside the window, over other panes: from the top of the
    /// panes, and to the bottom of the window.
    pub(super) window: (f32, f32),
}

/// With this many rows above the cursor's row the menu stands there
/// whatever room there is below.
const MENU_ROWS_ENOUGH: usize = 4;

/// Which side of the cursor's row the completion menu stands on and
/// how many rows it has there, from how many fit `above` and `below`.
/// `None` when not one fits on either side.
///
/// Above, where it has always stood, unless fewer than
/// [`MENU_ROWS_ENOUGH`] fit there and more fit below. The side does
/// not depend on how many candidates there are, so the menu does not
/// jump across the line as typing narrows it.
fn menu_side(above: usize, below: usize) -> Option<(flux_renderer::MenuSide, usize)> {
    use flux_renderer::MenuSide;
    if above.max(below) == 0 {
        return None;
    }
    Some(if above >= MENU_ROWS_ENOUGH || above >= below {
        (MenuSide::Above, above)
    } else {
        (MenuSide::Below, below)
    })
}

/// The most rows the completion menu has, whatever room there is. A
/// longer list scrolls.
const MENU_ROWS_MOST: usize = 12;

/// How many rows the menu draws of `entries` where `fit` rows fit,
/// and whether a line under them says how far down the list the
/// choice is. The line is there when not every entry is drawn; it
/// is as tall as a row, and takes the place of one where there is
/// no room for both. A menu with room for a single row keeps it for
/// an entry.
fn menu_rows(entries: usize, fit: usize) -> (usize, bool) {
    let rows = entries.min(MENU_ROWS_MOST).min(fit);
    if rows == entries {
        (rows, false)
    } else if fit > rows {
        (rows, true)
    } else if rows > 1 {
        (rows - 1, true)
    } else {
        (rows, false)
    }
}

/// Which entry is on the menu's first row: `was`, moved no further
/// than it takes to have the entry stood on among the `rows` drawn,
/// and never past the end of the `entries`. So Down past the last
/// row brings one entry in, Up at the first row brings one back, and
/// in between the list stays where it is.
fn menu_first(was: usize, stood_on: usize, rows: usize, entries: usize) -> usize {
    was.max((stood_on + 1).saturating_sub(rows))
        .min(stood_on)
        .min(entries.saturating_sub(rows))
}

/// The completion menu as drawn: where it stands, the candidates
/// that fit, which of them is stood on, and the card beside it.
struct MenuShown {
    side: flux_renderer::MenuSide,
    /// The place of the entry stood on and how many there are, when
    /// not all are drawn.
    count: Option<(usize, usize)>,
    candidates: Vec<(String, flux_renderer::PopupKind)>,
    selected: usize,
    detail: Option<flux_renderer::MenuDetail>,
}

#[cfg(test)]
mod tests;
