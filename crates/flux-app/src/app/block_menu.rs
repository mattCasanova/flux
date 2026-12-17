//! A block's menu, the app's side: opened from the block's dots or by
//! a right press on the block (`mouse/blocks.rs`), it copies a part of
//! THAT block, or puts its line back in the box. The block is held as
//! a `BlockRef` (its pane, and its terminal's `BlockId`), never by the
//! selection: each pick asks again whether it is there, and a block
//! that is gone does nothing but say so. What the menu offers is
//! `crate::palette::block_menu`; the menu itself is the general one
//! (`overlays/menu.rs`).

use flux_renderer::NoticeTone;
use flux_terminal::PaneId;
use flux_terminal::state::{BlockPart, BlockRef, TerminalState};
use flux_types::num;

use super::{App, MenuAnchor, OpenMenu, PopupState};
use crate::palette::{BlockCommand, block_menu};

/// What a pick of a block that has gone says.
const GONE: &str = "that block is gone";

/// What a copy of a block that lost its first rows says.
const PARTIAL: &str = "the start of this block is no longer kept";

impl App {
    /// The terminal of pane `id`, if that pane is on screen in the tab
    /// in front.
    pub(in crate::app) fn shown_terminal(&self, id: PaneId) -> Option<&TerminalState> {
        let tab = self.term.mux.focused_tab()?;
        let pane = tab.visible_panes().into_iter().find(|pane| pane.id == id)?;
        Some(&pane.terminal)
    }

    /// Whether `block` is there: its pane on screen in the tab in
    /// front, the block live in its terminal.
    pub(in crate::app) fn block_is_live(&self, block: BlockRef) -> bool {
        self.shown_terminal(block.pane)
            .is_some_and(|terminal| terminal.is_live(block.block))
    }

    /// The foot of `block`'s dots as painted this frame, in whole
    /// pixels: where its menu hangs from. None when they are not
    /// painted.
    pub(in crate::app) fn foot_of_dots(&self, block: BlockRef) -> Option<(u32, u32)> {
        let dots = self.shown_terminal(block.pane)?.dots()?;
        if dots.block != block.block {
            return None;
        }
        let cell = flux_types::CellPos {
            row: dots.row,
            col: dots.col,
        };
        let rect = self.cell_rect_in(block.pane, cell, dots.on_bar)?;
        Some((
            num::u32_from_f32(rect.x),
            num::u32_from_f32(rect.y + rect.height),
        ))
    }

    /// Open the menu of `block`, hung from `anchor`, its rows made now:
    /// what the block offers, and the git branch of its folder, read
    /// once. A block that offers nothing was never offered a menu (the
    /// pointer finds only blocks that offer something): logged, and
    /// none opens.
    pub(in crate::app) fn open_block_menu(&mut self, block: BlockRef, anchor: MenuAnchor) {
        let offers = self
            .shown_terminal(block.pane)
            .and_then(|terminal| terminal.block_offers(block.block));
        let Some(offers) = offers else {
            log::error!(
                "a menu was asked of {block:?}, which is gone or offers nothing: none opens"
            );
            return;
        };
        let branch = offers
            .folder
            .as_deref()
            .and_then(super::sidebar::git_branch);
        let Some(menu) = block_menu(block, &offers, branch) else {
            log::error!("{block:?} offers {offers:?} and its menu has no rows: none opens");
            return;
        };
        self.open_menu(menu, anchor);
    }

    /// An open block's menu, once the panes are read: hung again from
    /// where its block is now, or closed when the block has gone.
    pub(super) fn hold_block_menu(&mut self) {
        if matches!(
            &self.overlays.popup,
            PopupState::Menu(OpenMenu {
                anchor: MenuAnchor::Dots(_) | MenuAnchor::Point { .. },
                ..
            })
        ) {
            self.refresh_overlay();
        }
    }

    /// Panes `resized` took a new size: an open block's menu on one of
    /// them closes, as its rows may have moved.
    pub(super) fn close_block_menu_on(&mut self, resized: &[PaneId]) {
        let PopupState::Menu(OpenMenu {
            anchor: MenuAnchor::Dots(block) | MenuAnchor::Point { block, .. },
            ..
        }) = &self.overlays.popup
        else {
            return;
        };
        if resized.contains(&block.pane) {
            self.close_overlay();
        }
    }

    /// Do `command` to `block`. The one place a block's row is acted
    /// on, beside `run_action`. A block that has gone since the menu
    /// opened is left alone, and a notice says so.
    pub(in crate::app) fn run_block_command(&mut self, command: BlockCommand, block: BlockRef) {
        if !self.block_is_live(block) {
            return self.flash_notice(GONE.into(), NoticeTone::Info);
        }
        match command {
            BlockCommand::Copy => self.copy_block_part(block, BlockPart::Both),
            BlockCommand::CopyCommand => self.copy_block_part(block, BlockPart::Command),
            BlockCommand::CopyOutput => self.copy_block_part(block, BlockPart::Output),
            BlockCommand::CopyFolder => self.copy_block_folder(block),
            BlockCommand::CopyBranch(name) => {
                self.desktop.set_clipboard_text(name);
            }
            BlockCommand::RunAgain => self.run_block_again(block),
        }
    }

    /// Copy `part` of `block`. A copy that lost the block's first rows
    /// to the scrollback says so; a whole one says nothing, as every
    /// copy does. A part wiped since the menu opened (by `CSI 2 J`, the
    /// block still there) has nothing to copy, and a notice says so.
    fn copy_block_part(&mut self, block: BlockRef, part: BlockPart) {
        let text = self
            .shown_terminal(block.pane)
            .and_then(|terminal| terminal.block_text(block.block, part));
        let Some(text) = text else {
            return self.flash_notice("nothing to copy".into(), NoticeTone::Info);
        };
        if self.desktop.set_clipboard_text(text.text) && text.partial {
            self.flash_notice(PARTIAL.into(), NoticeTone::Info);
        }
    }

    /// Copy the folder `block`'s line started in, as text. A live block
    /// keeps what it offered, so one with no folder now is a bug,
    /// logged; a name that is not text is not copied, and a notice
    /// says so.
    fn copy_block_folder(&mut self, block: BlockRef) {
        let folder = self
            .shown_terminal(block.pane)
            .and_then(|terminal| terminal.block_offers(block.block))
            .and_then(|offers| offers.folder);
        let Some(folder) = folder else {
            log::error!("{block:?} offered a folder and has none now: nothing is copied");
            return;
        };
        let Some(text) = folder.to_str() else {
            log::warn!(
                "the folder {} is not text: it is not copied",
                folder.display()
            );
            return self.flash_notice("that folder's name is not text".into(), NoticeTone::Info);
        };
        self.desktop.set_clipboard_text(text.to_string());
    }

    /// Put `block`'s line back in the box of its pane, as "Re-run
    /// block" puts back the block picked out; while a program has the
    /// keys, say why not, as it does.
    fn run_block_again(&mut self, block: BlockRef) {
        if self.term.mux.focused_pane().map(|pane| pane.id) != Some(block.pane) {
            self.focus_pane(block.pane);
        }
        let Some(terminal) = self.shown_terminal(block.pane) else {
            return self.flash_notice(GONE.into(), NoticeTone::Info);
        };
        let running = terminal.is_executing();
        let Some(rerun) = terminal.block_rerun(block.block) else {
            return self.flash_notice(GONE.into(), NoticeTone::Info);
        };
        if self.term.pty_owns_keyboard() {
            return self.say_why_not_filled(running, &rerun);
        }
        self.put_back(rerun);
    }
}
