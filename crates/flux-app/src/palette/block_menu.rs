//! What a block's menu offers: a row for each thing the block has to
//! copy or run, decided when the menu opens. The menu itself is the
//! general one (`menu.rs`); `app/block_menu.rs` opens it from a
//! block's dots or a right press on the block, and runs its rows.

use flux_terminal::state::{BlockRef, Offers};

use super::menu::{Menu, MenuCommand, MenuHint, MenuRow, MenuSection};

/// What a row of a block's menu does to its block. No row shows a
/// chord: the keys act on another block than the menu's.
#[derive(Debug, Clone, PartialEq, Eq)]
pub(crate) enum BlockCommand {
    /// Copy the command, a line break, the output.
    Copy,
    /// Copy the command.
    CopyCommand,
    /// Copy the output.
    CopyOutput,
    /// Copy the folder the block's line started in.
    CopyFolder,
    /// Copy this name: the branch read when the menu opened, shown on
    /// the row's right.
    CopyBranch(String),
    /// Put the block's line back in the box, as "Re-run block" does.
    RunAgain,
}

/// The menu of `block`, which offers `offers`; `branch` is the git
/// branch of its folder, read as the menu opens. Rows, top to bottom:
/// Copy, Copy command, Copy output, Copy folder, Copy git branch (the
/// name on its right), Run again, each only where the block has it.
/// None when it has nothing.
pub(crate) fn block_menu(block: BlockRef, offers: &Offers, branch: Option<String>) -> Option<Menu> {
    let row = |label: &str, hint: MenuHint, command: BlockCommand| MenuRow {
        label: label.into(),
        hint,
        command: MenuCommand::Block(command, block),
    };
    let mut rows = Vec::new();
    if offers.command || offers.output {
        rows.push(row("Copy", MenuHint::Blank, BlockCommand::Copy));
    }
    if offers.command {
        rows.push(row(
            "Copy command",
            MenuHint::Blank,
            BlockCommand::CopyCommand,
        ));
    }
    if offers.output {
        rows.push(row(
            "Copy output",
            MenuHint::Blank,
            BlockCommand::CopyOutput,
        ));
    }
    if offers.folder.is_some() {
        rows.push(row(
            "Copy folder",
            MenuHint::Blank,
            BlockCommand::CopyFolder,
        ));
        if let Some(name) = branch {
            let hint = MenuHint::Text(name.clone());
            rows.push(row("Copy git branch", hint, BlockCommand::CopyBranch(name)));
        }
    }
    if offers.rerun {
        rows.push(row("Run again", MenuHint::Blank, BlockCommand::RunAgain));
    }
    Menu::new(vec![MenuSection {
        heading: None,
        rows,
    }])
}
