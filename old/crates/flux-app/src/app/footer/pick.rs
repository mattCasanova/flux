//! A press on the strip's folder or branch: the command typed at the
//! prompt, and the completion menu of what it takes opened. The
//! folder offers the folders in the shell's own, and a pick `cd`s
//! there; the branch offers the repository's branches, and a pick
//! puts `git checkout <branch>` on the line, for Enter to run.

use flux_renderer::NoticeTone;

use super::super::App;
use super::super::keyboard::Summoned;

/// What a press on one of the strip's buttons types and offers.
struct Pick {
    /// What is typed at the prompt before the menu opens.
    line: &'static str,
    /// What the press does, for the notices that say why it did not.
    does: &'static str,
    /// The notice when nothing is on offer.
    none: &'static str,
    /// A pick runs the line.
    runs: bool,
}

const FOLDER: Pick = Pick {
    line: "cd ",
    does: "pick a folder",
    none: "no folders here",
    runs: true,
};

const BRANCH: Pick = Pick {
    line: "git checkout ",
    does: "check out a branch",
    none: "git has not listed the branches here",
    runs: false,
};

impl App {
    /// Offer the folders under the shell in front's own, as Tab after
    /// `cd ` does; a pick runs the `cd`, Escape takes it away.
    pub(in crate::app) fn pick_folder_from_footer(&mut self) {
        self.pick_from_footer(&FOLDER);
    }

    /// Offer the branches of the shell in front's repository, as Tab
    /// after `git checkout ` does; a pick fills the line, for Enter
    /// to run, and Escape takes it away.
    pub(in crate::app) fn pick_branch_from_footer(&mut self) {
        self.pick_from_footer(&BRANCH);
    }

    /// Type `pick`'s line at the prompt of the shell in front and open
    /// the menu of what it takes. The shell in front has the focus
    /// first. Nothing is offered while a program has the keys, or
    /// when the line has words of its own: they are not the strip's
    /// to replace.
    fn pick_from_footer(&mut self, pick: &Pick) {
        let shell = self
            .term
            .mux
            .focused_tab()
            .and_then(crate::mux::Tab::shell_in_front)
            .map(|pane| pane.id);
        let Some(shell) = shell else {
            log::error!("the strip shows a folder, and its tab has no shell");
            return;
        };
        if self.term.mux.focused_pane().map(|pane| pane.id) != Some(shell) {
            self.focus_leaf(shell);
        }
        if self.term.pty_owns_keyboard() {
            let words = format!("a program is running: {} at the prompt", pick.does);
            return self.flash_notice(words, NoticeTone::Info);
        }
        let Some((line, _)) = self.typed_line() else {
            log::error!("the shell in front, at its prompt, has no input box");
            return;
        };
        if !line.is_empty() {
            let words = format!("the line has words: clear it to {}", pick.does);
            return self.flash_notice(words, NoticeTone::Info);
        }
        if let Some(editor) = self.term.input_mut() {
            editor.replace_range(0, 0, pick.line);
        }
        self.summon_menu(Summoned::ByButton { runs: pick.runs });
        if !self.typing.autocomplete.active() {
            self.typing.summoned = Summoned::ByTab;
            if let Some(editor) = self.term.input_mut() {
                editor.clear();
            }
            self.update_input_display();
            self.flash_notice(pick.none.to_owned(), NoticeTone::Info);
        }
    }
}
