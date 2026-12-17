//! A left press: what it lands on (a tab, a menu row, a line of
//! history, the pane) and what one, two or three clicks select.

use std::time::{Duration, Instant};

use winit::dpi::PhysicalPosition;

use flux_terminal::state::{Rerun, SelectMode};
use flux_types::num;

use super::super::{App, PopupState};

/// How long after one press another may come and still be one run of
/// clicks. The click guard lasts as long.
pub(in crate::app) const MULTI_CLICK_WINDOW: Duration = Duration::from_millis(500);

/// How far apart, in pixels, two presses may land and still be one
/// run of clicks. The click guard's slack is never less.
pub(super) const MULTI_CLICK_DIST_PX: f64 = 5.0;

/// What a press landed on, for counting a run of clicks: a press on
/// another thing begins a run of its own, however near and soon. So
/// a double-click on a sidebar row, on a block's header and on a
/// pane's text never run into one another, as a rail closes or the
/// view scrolls between the presses.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(in crate::app) enum Pressed {
    /// A tab's row of the sidebar, by the tab's id.
    TabRow(u64),
    /// A group's row of the sidebar, by the group's place.
    GroupRow(usize),
    /// The pane in front, by its id (`None`: there is none), and the
    /// block's header pressed in it (`header_at_row`), if one was.
    Pane(Option<u64>, Option<i64>),
}

impl super::MouseState {
    /// Note a press at `pos`, at `now`, on `what`, and which it is of
    /// a run: the second of a double-click, the third of a triple. A
    /// press is one of a run when it lands on the same spot, on the
    /// same thing, within the double-click window.
    pub(in crate::app) fn count_click(
        &mut self,
        pos: PhysicalPosition<f64>,
        now: Instant,
        what: Pressed,
    ) {
        let is_repeat = self.last_click.is_some_and(|(at, was, pressed)| {
            now.duration_since(at) < MULTI_CLICK_WINDOW
                && (was.x - pos.x).abs() < MULTI_CLICK_DIST_PX
                && (was.y - pos.y).abs() < MULTI_CLICK_DIST_PX
                && pressed == what
        });
        self.click_count = if is_repeat {
            // 4th click wraps back to a fresh single click.
            if self.click_count >= 3 {
                1
            } else {
                self.click_count + 1
            }
        } else {
            1
        };
        self.last_click = Some((now, pos, what));
    }

    /// The press last counted is a click of its own: no press after
    /// it makes a run with it.
    pub(in crate::app) const fn end_the_run(&mut self) {
        self.last_click = None;
    }

    /// The press last counted is the second of a double-click.
    pub(in crate::app) const fn second_click(&self) -> bool {
        self.click_count == 2
    }
}

impl App {
    /// A press on the sidebar or its toggle, or on the footer strip:
    /// switch or close a tab, bring a group forward, show or hide the
    /// panel, open or close the changes column. Checked first,
    /// in every mode (the panel sits outside the grid, so nothing
    /// below cares). True when the press was taken. Chrome clicks are
    /// whole clicks: their release must not land on the pane as a
    /// click of its own.
    pub(super) fn press_on_chrome(&mut self, pos: PhysicalPosition<f64>) -> bool {
        if self.view.sidebar_toggle_at_pixel(pos.x, pos.y) {
            self.mouse.swallow_release = true;
            self.toggle_sidebar();
            return true;
        }
        // All of the panel, its blank too: the press is not a click on
        // the pane an open rail covers.
        if self.on_sidebar(pos.x, pos.y) {
            self.mouse.swallow_release = true;
            self.press_on_sidebar(pos);
            return true;
        }
        // The footer strip, under the sidebar: a rail over it takes
        // the press.
        self.press_on_footer(pos)
    }

    /// A press over the panes that is not a click in one: on a row
    /// of the completion menu or the history panel, on a block's dots,
    /// Cmd+click on a link, or the second press of a double-click whose
    /// first took such a row. True when the press was taken. Otherwise the pane
    /// under the pointer has the focus on return, and the press
    /// goes on as a click in it.
    pub(super) fn press_before_the_pane(&mut self, pos: PhysicalPosition<f64>) -> bool {
        // The second press of a double-click whose first took a
        // row: the row is gone from under the pointer, and the
        // pane now there was not what was clicked.
        let now = self.now();
        if self.mouse.took_row.take().is_some_and(|(at, was)| {
            now.duration_since(at) < MULTI_CLICK_WINDOW
                && (was.x - pos.x).abs() < MULTI_CLICK_DIST_PX
                && (was.y - pos.y).abs() < MULTI_CLICK_DIST_PX
        }) {
            self.mouse.swallow_release = true;
            return true;
        }
        // Under the sidebar's check: an open rail lies over these.
        if self.click_on_menu_or_history(num::f32_from_f64(pos.x), num::f32_from_f64(pos.y)) {
            self.mouse.swallow_release = true;
            self.mouse.took_row = Some((now, pos));
            return true;
        }
        // A press on a surface focuses it, and is its own, whole.
        if self.press_on_surface(pos) {
            return true;
        }
        // Clicking another pane focuses it; the click continues as a
        // click in that pane.
        if let Some(id) = self.term.leaf_at_pixel(pos) {
            self.focus_leaf(id);
        }
        // A block's dots, whatever keys are held: its menu, and no
        // click on the header (`blocks.rs`).
        if self.press_on_dots(pos) {
            return true;
        }
        // Cmd+click opens the link under the pointer. It is
        // Flux's own, like Shift+drag: a program that asked for
        // the mouse does not see it.
        if self.modifiers.super_key() && self.open_link_under_pointer() {
            self.mouse.swallow_release = true;
            return true;
        }
        false
    }

    /// Whether (`x`, `y`) is on the completion menu, the card beside
    /// it, or the history panel: a press there is theirs, and nothing
    /// under them hears of it.
    pub(super) fn on_menu_or_history(&self, x: f32, y: f32) -> bool {
        self.on_completion_menu(x, y) || self.on_history_panel(x, y)
    }

    /// Whether (`x`, `y`) is on the completion menu: a row of it, the
    /// rest of it, or the card beside it.
    fn on_completion_menu(&self, x: f32, y: f32) -> bool {
        let Some(renderer) = &self.view.renderer else {
            return false;
        };
        matches!(self.overlays.popup, PopupState::Autocomplete)
            && (renderer.autocomplete_row_at(x, y).is_some()
                || renderer
                    .autocomplete_rect()
                    .is_some_and(|r| inside(r, x, y))
                || renderer
                    .autocomplete_detail_rect()
                    .is_some_and(|r| inside(r, x, y)))
    }

    /// Whether (`x`, `y`) is on the history panel.
    fn on_history_panel(&self, x: f32, y: f32) -> bool {
        self.view.renderer.as_ref().is_some_and(|renderer| {
            renderer
                .history_panel_rect()
                .is_some_and(|r| inside(r, x, y))
        })
    }

    /// A press on the completion menu or the history panel: on a
    /// row, it takes that row (the name is filled in; the command is
    /// put in the input box to edit or run). Anywhere else on either
    /// it does nothing, and is not a click on the pane underneath.
    /// False if the press was on neither.
    fn click_on_menu_or_history(&mut self, x: f32, y: f32) -> bool {
        if self.on_completion_menu(x, y) {
            let row = self
                .view
                .renderer
                .as_ref()
                .and_then(|renderer| renderer.autocomplete_row_at(x, y));
            if let Some(row) = row {
                let index = self.typing.menu_first + row;
                if self.typing.autocomplete.select(index) {
                    self.commit_autocomplete_selection();
                } else {
                    log::error!("the completion menu drew row {index}, which it does not have");
                }
            }
            return true;
        }
        if !self.on_history_panel(x, y) {
            return false;
        }
        let rows = self
            .view
            .renderer
            .as_ref()
            .and_then(flux_renderer::Renderer::history_rows);
        let row = rows.and_then(|(top, row_h, count)| {
            let row = ((y - top) / row_h).floor();
            (y >= top && num::usize_from_f32(row) < count).then_some(num::usize_from_f32(row))
        });
        if let Some(row) = row {
            let taken = self
                .typing
                .history_shown
                .get(row)
                .copied()
                .is_some_and(|place| {
                    self.term
                        .input_mut()
                        .is_some_and(|editor| editor.take_from_history(place))
                });
            if !taken {
                log::error!("the history panel drew row {row}, which has no command to take");
            }
            self.update_input_display();
            self.view.request_redraw();
        }
        true
    }

    pub(super) fn handle_mouse_pressed(&mut self) {
        let pos = self.mouse.last_cursor_pos;

        let now = self.now();
        let cell = self.pixel_to_cell(pos);
        let header = cell.and_then(|cell| self.term.terminal()?.header_at_row(cell.row));
        let pane = self.term.mux.focused_pane().map(|pane| pane.id);
        self.mouse
            .count_click(pos, now, Pressed::Pane(pane, header));
        self.begin_drag(super::Drag::Selecting);

        let Some(cell) = cell else {
            // Click outside the output area (input bar, blank anchor
            // space) clears any existing selection.
            self.clear_selection();
            return;
        };
        let right_side = self.pointer_in_right_half(pos);

        if self.press_on_header(cell.row) {
            return;
        }

        let base_mode = match self.mouse.click_count {
            2 => SelectMode::Word,
            3 => SelectMode::Line,
            _ => SelectMode::Char,
        };
        let mode = if self.modifiers.alt_key() {
            SelectMode::Block
        } else {
            base_mode
        };

        let shift = self.modifiers.shift_key();
        if let Some(pane) = self.term.pane_mut() {
            let term = &mut pane.terminal;
            if shift && term.has_selection() {
                term.update_selection(cell.col, cell.row, right_side);
            } else {
                term.start_selection(mode, cell.col, cell.row, right_side);
            }
        }
        self.update_display();
        self.view.request_redraw();
    }

    /// The second press of a run on the header of a block that ran a
    /// command does what "Re-run block" does for it: its line into
    /// the input box, or a notice why not. A third press on that
    /// header makes the run a triple-click, which selects the line:
    /// it takes the fill back first, while the box still holds it.
    /// On a header whose block ran nothing, elsewhere, and while a
    /// program has the keys, a press keeps its plain meaning and
    /// shows no notice. True when the press was taken.
    fn press_on_header(&mut self, row: usize) -> bool {
        let filled = self.mouse.filled_from.take();
        let header = self.term.terminal().and_then(|t| t.header_at_row(row));
        match self.mouse.click_count {
            2 if !self.term.pty_owns_keyboard() => {
                let Some(rerun) = self
                    .term
                    .terminal()
                    .and_then(|t| t.block_to_rerun_at_row(row))
                else {
                    return false;
                };
                if let (Some(header), Rerun::Line { line, .. }) = (header, &rerun) {
                    self.mouse.filled_from = Some((header, line.clone()));
                }
                self.put_back(rerun);
                true
            }
            3 => {
                if let Some((at, line)) = filled
                    && header == Some(at)
                {
                    self.take_back_fill(&line);
                }
                false
            }
            _ => false,
        }
    }

    /// Undo the box's last edit, the fill of `line` by a double-click,
    /// if the box still holds that line: an edit made since is the
    /// user's, and stays.
    fn take_back_fill(&mut self, line: &str) {
        if self
            .term
            .input_ref()
            .is_none_or(|editor| editor.buffer() != line)
        {
            return;
        }
        self.edit_input(true, |editor| {
            if !editor.undo() {
                log::error!(
                    "the box holds the line a double-click put there, with no edit to undo; it is left in"
                );
            }
        });
    }

    /// A plain single click (no drag): select the block under the
    /// pointer — the whole block highlights, Warp-style — or clear the
    /// highlight when the click landed on no block. Anything that
    /// selected text is a selection, not a click.
    pub(super) fn maybe_select_block(&mut self) {
        if self.term.raw_mode() || self.mouse.click_count != 1 {
            return;
        }
        let selected_text = self
            .term
            .terminal()
            .is_some_and(|t| t.selection_text().is_some());
        if selected_text {
            return;
        }
        let cell = self.pixel_to_cell(self.mouse.last_cursor_pos);
        let changed = match (cell, self.term.pane_mut()) {
            (Some(cell), Some(pane)) => {
                if pane.terminal.select_block_at_row(cell.row) {
                    true
                } else {
                    let had = pane.terminal.has_block_selection();
                    pane.terminal.clear_block_selection();
                    had
                }
            }
            (None, Some(pane)) => {
                let had = pane.terminal.has_block_selection();
                pane.terminal.clear_block_selection();
                had
            }
            _ => false,
        };
        if changed {
            self.update_display();
            self.view.request_redraw();
        }
    }
}

/// Whether `rect` holds (`x`, `y`): its first pixel is in it, and the
/// first pixel past it is not.
fn inside(rect: flux_types::Rect, x: f32, y: f32) -> bool {
    x >= rect.x && x < rect.x + rect.width && y >= rect.y && y < rect.y + rect.height
}
