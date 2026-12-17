//! "Re-run block": the line a block ran, back in the input box, to
//! run again with Enter. Nothing is sent to the shell here. The line
//! is the one submitted for the block, kept by the terminal
//! (`TerminalState::block_to_rerun`); the grid's echo of a command
//! is never read for it.

use std::ffi::OsStr;
use std::path::{Component, Path};

use flux_renderer::NoticeTone;
use flux_terminal::state::{Rerun, TerminalState};

use super::App;

impl App {
    /// The action: the line of the block picked out, or with none
    /// picked, of the newest block that ran and ended. Its scope
    /// keeps its key away while a program has the keys; from the
    /// menu or the palette then, it fills nothing and says why.
    pub(super) fn rerun_block(&mut self) {
        if self.term.pty_owns_keyboard() {
            return self.say_why_the_box_is_not_filled();
        }
        let Some(rerun) = self.term.terminal().map(TerminalState::block_to_rerun) else {
            log::error!("re-run block came with no pane to take a block from");
            return;
        };
        self.put_back(rerun);
    }

    /// Why Re-run block fills nothing while what is typed goes to
    /// the program: a command is running; the pane has no block to
    /// run again (a plain shell); or it has blocks and no input box
    /// to fill (a shell that marks its own prompts, a full-screen
    /// program outside a block).
    pub(super) fn say_why_the_box_is_not_filled(&mut self) {
        let Some(terminal) = self.term.terminal() else {
            log::error!("re-run block came with no pane to take a block from");
            return;
        };
        let running = terminal.is_executing();
        let rerun = terminal.block_to_rerun();
        self.say_why_not_filled(running, &rerun);
    }

    /// Why a block's line, `rerun`, fills no box while a program has
    /// the keys, `running` saying whether a command runs: for the
    /// block picked out, or the block a menu is of.
    pub(super) fn say_why_not_filled(&mut self, running: bool, rerun: &Rerun) {
        let why = if running {
            "a command is running"
        } else if *rerun == Rerun::NoBlock {
            "no block to run again"
        } else {
            "this pane has no input box"
        };
        self.flash_notice(why.to_string(), NoticeTone::Info);
    }

    /// What a block to run again holds, acted on: its line into the
    /// box, or a notice saying why there is none.
    pub(super) fn put_back(&mut self, rerun: Rerun) {
        let why = match rerun {
            Rerun::Line { line, folder } => return self.fill_box(&line, folder.as_deref()),
            Rerun::NoBlock => "no block to run again",
            Rerun::NotKept => "Flux kept no line for that command",
            Rerun::TooLong => "that command is too long to keep",
        };
        self.flash_notice(why.to_string(), NoticeTone::Info);
    }

    /// `line` in place of what the box holds, as one edit that one
    /// undo takes back: a walk through the history, or a search of
    /// it, is left first, so the undo finds the draft. The view goes
    /// to the prompt; a block picked out stays picked.
    fn fill_box(&mut self, line: &str, folder: Option<&Path>) {
        self.edit_input(true, |editor| {
            editor.cancel_history_recall();
            let len = editor.buffer().len();
            editor.replace_range(0, len, line);
        });
        self.snap_to_bottom();
        let here = self.term.terminal().and_then(TerminalState::cwd);
        if let Some(there) = elsewhere(folder, here) {
            self.flash_notice(format!("ran in {there}"), NoticeTone::Info);
        }
    }
}

/// The folder a line ran in, as a notice shows it, when it is not
/// the folder the shell is in now. Both must be known; a trailing
/// slash makes no difference. Of a path of more than two names only
/// the last two are shown, fit for one line as every path in a
/// notice is ([`super::notice::short_path`]: no control character,
/// a long one cut in the middle).
fn elsewhere(then: Option<&Path>, now: Option<&Path>) -> Option<String> {
    let (Some(then), Some(now)) = (then, now) else {
        return None;
    };
    if then == now {
        return None;
    }
    let names: Vec<&OsStr> = then
        .components()
        .filter_map(|part| match part {
            Component::Normal(name) => Some(name),
            Component::Prefix(_)
            | Component::RootDir
            | Component::CurDir
            | Component::ParentDir => None,
        })
        .collect();
    let shown = match names.as_slice() {
        [_, .., before, last] => format!("…/{}/{}", before.display(), last.display()),
        _ => then.display().to_string(),
    };
    Some(super::notice::short_path(Path::new(&shown)))
}
