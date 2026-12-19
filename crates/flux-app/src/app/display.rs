//! Display refresh — pushing the current terminal + input state to the
//! renderer and requesting a redraw from winit. This is the narrow
//! "tell the GPU what to show" surface; the rendering code itself lives
//! entirely in `flux-renderer`.

mod edge;
mod history;
mod input_bar;

use edge::pane_edge;
pub(super) use input_bar::bar_cursor;

use super::{App, PopupState};

/// How `pane` is drawn, in a tab whose focused leaf is `focus` and
/// whose shell in front is `front`. Two questions: the focused pane
/// alone shows the shell's cursor, and only while a program has the
/// keys, so no shell shows one while a surface has the focus; the
/// shell in front, which a surface with the focus stands over, gives
/// the window's padding its color.
pub(in crate::app) fn pane_view(
    pane: &crate::mux::Pane,
    focus: u64,
    front: Option<u64>,
    headings: flux_renderer::HeadingLook,
    edge: f32,
) -> flux_renderer::PaneView {
    flux_renderer::PaneView {
        origin: [pane.viewport.x, pane.viewport.y + pane.grid_inset],
        main_screen: !pane.terminal.is_alt_screen(),
        show_cursor: pane.id == focus && pane.program_has_keys(),
        drives_clear_color: Some(pane.id) == front,
        headings,
        edge,
    }
}

/// The colors of the blocks' headings from `theme`: the folder, branch
/// and changes as the bottom row has them, the time cyan, a failed
/// code red, the line over each block the bright blue, half seen (red
/// over a block that failed), and the hovered block's dots the text's.
pub(in crate::app) const fn heading_look(
    theme: &flux_types::ResolvedTheme,
) -> flux_renderer::HeadingLook {
    flux_renderer::HeadingLook {
        chips: super::footer::footer_look(theme),
        time: theme.ansi[6],
        failed: theme.ansi[1],
        line: {
            let blue = theme.ansi[12];
            flux_types::Color::new(blue.r, blue.g, blue.b, 0.5)
        },
        dots: theme.foreground,
    }
}

/// `grid`'s headings as shown, the pinned one's too: each folder from
/// the home folder as `~`.
fn show_headings(grid: &mut flux_types::TerminalGrid) {
    let pinned = grid
        .sticky_header
        .iter_mut()
        .filter_map(|sticky| sticky.heading.as_mut());
    for heading in grid.headings.iter_mut().chain(pinned) {
        if let Some(folder) = heading.folder.take() {
            let full = super::sidebar::folder_in_full(std::path::Path::new(&folder));
            heading.folder = Some(full);
        }
    }
}

impl App {
    /// Render every pane of the current tab, the dots on the block
    /// under the pointer, the tab's surfaces, and the footer strip. The shell in front
    /// decides the window's padding color; the focused pane shows the
    /// shell cursor when the PTY owns the keyboard (alt screen OR a
    /// running command — sudo, ssh, REPLs); at the prompt the input bar
    /// owns cursor display.
    pub(super) fn update_display(&mut self) {
        // Which block is hovered, before the grids that paint its dots
        // are read; asked again once they are, since the rows may have
        // moved under the pointer (a scroll moves the bottom anchor).
        self.show_block_hover();
        self.read_panes();
        if self.block_under_pointer() != self.block_hover_shown() {
            self.show_block_hover();
            self.read_panes();
        }
        self.hold_block_menu();
        self.draw_footer();
    }

    /// Hand the renderer a snapshot of each pane on screen.
    ///
    /// The scene paints whatever this last stored. A draw before
    /// this runs repeats the previous grid.
    pub(super) fn read_panes(&mut self) {
        let Some(tab) = self.term.mux.focused_tab_mut() else {
            return;
        };
        let focus = tab.focus;
        let front = tab.shell_in_front().map(|pane| pane.id);
        let look = heading_look(&self.prefs.theme);
        let (room, gutters) = (tab.content(), tab.dividers());
        let window = flux_types::num::f32_from_u32(self.view.screen.width);
        let mut frames: Vec<flux_types::PaneStrip> = Vec::new();
        for pane in tab.visible_panes_mut() {
            let edge = pane_edge(pane.viewport, room, &gutters, window);
            let view = pane_view(pane, focus, front, look, edge);
            let mut grid = pane.terminal.grid_snapshot();
            show_headings(&mut grid);
            frames.push(flux_types::PaneStrip {
                id: pane.id,
                grid,
                view,
            });
        }
        let Some(renderer) = &mut self.view.renderer else {
            return;
        };
        for pane in &frames {
            renderer.set_pane_grid(pane.id, &pane.grid, pane.view);
        }
        self.panes_drawn = frames;
        self.draw_surfaces();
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
        let style = super::cursor::style(&self.prefs.config.cursor);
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
            let style = super::cursor::style(&self.prefs.config.cursor);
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
    /// Where it stands is [`menu_place`]'s to say: its own pane
    /// first. A menu with no room for one row anywhere is closed:
    /// one that is up and not drawn would take keys unseen.
    fn menu_shown(&mut self, room: MenuRoom) -> Option<MenuShown> {
        let place = self.view.renderer.as_ref().and_then(|renderer| {
            // How many rows fit above and below, inside `band`.
            let fits = |band: (f32, f32)| {
                (
                    renderer.autocomplete_fit(room.row_y - band.0),
                    renderer.autocomplete_fit(band.1 - room.under),
                )
            };
            menu_place(fits(room.pane), fits(room.clear), fits(room.window))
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
            let (_, side, fit) = at;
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
        let band = match place {
            Some((MenuWhere::Pane, ..)) => room.pane,
            Some((MenuWhere::Clear, ..)) => room.clear,
            Some((MenuWhere::Window, ..)) | None => room.window,
        };
        Some(MenuShown {
            side,
            band,
            count,
            candidates,
            selected: selected.saturating_sub(first),
            detail: self.detail_of_picked(),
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
                        flux_input::CandidateKind::Branch { current: false } => {
                            flux_renderer::PopupKind::Branch
                        }
                        flux_input::CandidateKind::Branch { current: true } => {
                            flux_renderer::PopupKind::CurrentBranch
                        }
                    };
                    // An entry is shown with the slash it will be
                    // given, if it will be given one.
                    let name = if c.takes_slash() {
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

/// Where a completion menu may stand: the lines it must leave clear,
/// and the three bands (each a top and a bottom, in pixels) it may
/// stand in, from the closest to the widest.
#[derive(Debug, Clone, Copy, Default, PartialEq)]
pub(super) struct MenuRoom {
    /// The top of the cursor's row: a menu above ends over it.
    pub(super) row_y: f32,
    /// The bottom of the last line being typed: a menu below starts
    /// under it.
    pub(super) under: f32,
    /// Its own pane.
    pub(super) pane: (f32, f32),
    /// Its pane, and under it as far as the input bar of the next
    /// pane down (the window's bottom if there is none): here it
    /// lies over no line that is being typed in another pane.
    pub(super) clear: (f32, f32),
    /// All the panes: over other panes and their lines.
    pub(super) window: (f32, f32),
}

/// Which of a [`MenuRoom`]'s bands the menu stands in.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
enum MenuWhere {
    Pane,
    Clear,
    Window,
}

/// Where the menu stands, on which side of the line being typed and
/// with how many rows, from the rows that fit above and below in
/// its pane, clear of other panes' lines, and in the whole window.
/// `None` when not one row fits anywhere.
fn menu_place(
    pane: (usize, usize),
    clear: (usize, usize),
    window: (usize, usize),
) -> Option<(MenuWhere, flux_renderer::MenuSide, usize)> {
    let at = |place: MenuWhere, (above, below): (usize, usize)| {
        menu_side(above, below).map(|(side, rows)| (place, side, rows))
    };
    let rows = |found: Option<(MenuWhere, flux_renderer::MenuSide, usize)>| match found {
        Some((_, _, rows)) => rows,
        None => 0,
    };
    let in_pane = at(MenuWhere::Pane, pane);
    let in_clear = at(MenuWhere::Clear, clear);
    // The pane, where it has a list's worth of rows. With one row or
    // none there, wherever more fit without lying over a line being
    // typed in another pane; failing that the one row; and only
    // then over the other panes and their lines.
    if rows(in_pane) < 2 && rows(in_clear) > rows(in_pane) {
        return in_clear;
    }
    in_pane.or_else(|| at(MenuWhere::Window, window))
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
/// and whether it says how far down the list the choice is. It says
/// so when not every entry is drawn: in a line under the rows, as
/// tall as a row, which takes the place of one where there is no
/// room for both. A menu with room for a single row keeps it for an
/// entry, and the renderer writes the count in that row.
fn menu_rows(entries: usize, fit: usize) -> (usize, bool) {
    let rows = entries.min(MENU_ROWS_MOST).min(fit);
    if rows == entries {
        (rows, false)
    } else if fit > rows || rows <= 1 {
        (rows, true)
    } else {
        (rows - 1, true)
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
    /// The band it stands in: its card stays inside.
    band: (f32, f32),
    /// The place of the entry stood on and how many there are, when
    /// not all are drawn.
    count: Option<(usize, usize)>,
    candidates: Vec<(String, flux_renderer::PopupKind)>,
    selected: usize,
    detail: Option<flux_renderer::MenuDetail>,
}

#[cfg(test)]
mod tests;
