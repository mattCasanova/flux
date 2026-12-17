//! The pointer and the blocks: which block is under it (its dots are
//! painted), a left press on the dots, and a right press on a block.
//! Each opens the block's menu (`app/block_menu.rs`).
//!
//! The hover is worked out here alone, by [`App::block_under_pointer`]:
//! at the start of each frame's reading of the panes
//! (`display.rs`), which asks for no frame of its own, and when the
//! pointer moves or leaves, where an answer that differs from what is
//! shown asks for one.

use winit::dpi::PhysicalPosition;

use flux_terminal::state::BlockRef;
use flux_types::num;

use super::super::{App, MenuAnchor, OpenMenu, PopupState};

impl App {
    /// The block whose dots are to be painted: the block of an open
    /// menu hung from its dots (they stay lit, as the plus does), else
    /// the block under the pointer. None while the pointer is out of
    /// the window, a popup or a question is up, a name is being typed,
    /// a drag is in hand, or the pointer is guarded (a press there does
    /// nothing).
    pub(in crate::app) fn block_under_pointer(&self) -> Option<BlockRef> {
        if let PopupState::Menu(OpenMenu {
            anchor: MenuAnchor::Dots(block),
            ..
        }) = &self.overlays.popup
        {
            return Some(*block);
        }
        let covered = !matches!(self.overlays.popup, PopupState::Hidden)
            || self.asking_to_quit()
            || self.sidebar.is_naming();
        let held = self.mouse.in_a_drag() || self.pointer_is_on_click_guard();
        if !self.mouse.in_window || covered || held {
            return None;
        }
        self.block_at(self.mouse.last_cursor_pos)
    }

    /// The block at `pos`: on a row of it, header or output, in a pane
    /// on screen whose program does not have the mouse and is not on
    /// the alternate screen, with blocks on. None on the sidebar, the
    /// completion menu or the history panel, and over the settings
    /// page.
    fn block_at(&self, pos: PhysicalPosition<f64>) -> Option<BlockRef> {
        let (x, y) = (num::f32_from_f64(pos.x), num::f32_from_f64(pos.y));
        let off = self.term.settings_shown()
            || self.on_sidebar(pos.x, pos.y)
            || self.on_menu_or_history(x, y);
        if off {
            return None;
        }
        let pane = self.term.pane_at_pixel(pos)?;
        let terminal = self.shown_terminal(pane)?;
        if terminal.wants_mouse_reporting() {
            return None;
        }
        let cell = self.pixel_to_cell_in(pane, pos)?;
        let block = terminal.block_at_row(cell.row)?;
        Some(BlockRef { pane, block })
    }

    /// Tell each pane on screen which of its blocks is hovered, before
    /// its grid is read. Asks for no frame: the one being made shows it.
    pub(in crate::app) fn show_block_hover(&mut self) {
        let hover = self.block_under_pointer();
        let Some(tab) = self.term.mux.focused_tab_mut() else {
            return;
        };
        for pane in tab.visible_panes_mut() {
            let here = hover.filter(|block| block.pane == pane.id);
            pane.terminal
                .set_hovered_block(here.map(|block| block.block));
        }
    }

    /// The hovered block as the panes on screen were last told.
    pub(in crate::app) fn block_hover_shown(&self) -> Option<BlockRef> {
        let tab = self.term.mux.focused_tab()?;
        tab.visible_panes().into_iter().find_map(|pane| {
            let block = pane.terminal.hovered_block()?;
            Some(BlockRef {
                pane: pane.id,
                block,
            })
        })
    }

    /// If the block under the pointer is not the one shown, read the
    /// panes again, painting the dots where they now go. True if it
    /// was not. Asks for no frame: for a popup opened or closed, the
    /// frame it asks for shows it.
    pub(in crate::app) fn correct_block_hover(&mut self) -> bool {
        let wrong = self.block_under_pointer() != self.block_hover_shown();
        if wrong {
            self.update_display();
        }
        wrong
    }

    /// The pointer moved or left: if the block under it is not the one
    /// shown, the dots are moved and a frame is asked for. Otherwise
    /// nothing.
    pub(in crate::app) fn block_hover_moved(&mut self) {
        if self.correct_block_hover() {
            self.view.request_redraw();
        }
    }

    /// The block whose dots, as last painted, are at `pos`.
    pub(in crate::app) fn dots_at_pixel(&self, pos: PhysicalPosition<f64>) -> Option<BlockRef> {
        let block = self.block_at(pos)?;
        let dots = self.shown_terminal(block.pane)?.dots()?;
        let cell = flux_types::CellPos {
            row: dots.row,
            col: dots.col,
        };
        let rect = self.cell_rect_in(block.pane, cell, dots.on_bar)?;
        let (x, y) = (num::f32_from_f64(pos.x), num::f32_from_f64(pos.y));
        let inside =
            x >= rect.x && x < rect.x + rect.width && y >= rect.y && y < rect.y + rect.height;
        (inside && dots.block == block.block).then_some(block)
    }

    /// A left press at `pos`, the focus already moved to the pane
    /// there: on a block's dots, whatever keys are held, it opens the
    /// block's menu let down from them, and is no click on the header.
    /// It ends any run of clicks, its release is swallowed (no block is
    /// picked out on the way up), and the pointer is guarded, as a
    /// press on the plus is. True when it was on the dots.
    pub(super) fn press_on_dots(&mut self, pos: PhysicalPosition<f64>) -> bool {
        let Some(block) = self.dots_at_pixel(pos) else {
            return false;
        };
        self.mouse.end_the_run();
        self.mouse.swallow_release = true;
        self.open_block_menu(block, MenuAnchor::Dots(block));
        self.guard_pointer();
        true
    }

    /// A right press. On a row of a block (`block_at`), with no drag in
    /// hand, the focus moves to that pane and the block's menu opens
    /// where the pointer is. Anywhere else it does nothing at all, the
    /// focus included, as before. It never begins a selection.
    pub(super) fn right_press(&mut self) {
        let pos = self.mouse.last_cursor_pos;
        if self.mouse.in_a_drag() {
            return;
        }
        let Some(block) = self.block_at(pos) else {
            return;
        };
        if self.term.mux.focused_pane().map(|pane| pane.id) != Some(block.pane) {
            self.focus_pane(block.pane);
        }
        let at = (
            num::u32_from_f32(num::f32_from_f64(pos.x)),
            num::u32_from_f32(num::f32_from_f64(pos.y)),
        );
        self.open_block_menu(block, MenuAnchor::Point { at, block });
    }
}
