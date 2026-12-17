//! A press on the strip's folder: the completion menu of the folders
//! in the shell's own, and a pick `cd`s there.

use flux_renderer::NoticeTone;

use super::super::App;

impl App {
    /// Offer the folders under the shell in front's own, as Tab after
    /// `cd ` does; a pick runs the `cd`, Escape takes it away. The
    /// shell in front has the focus first. Nothing is offered while a
    /// program has the keys, or when the line has words of its own:
    /// they are not the strip's to replace.
    pub(in crate::app) fn pick_folder_from_footer(&mut self) {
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
            let words = "a program is running: pick a folder at the prompt";
            return self.flash_notice(words.to_owned(), NoticeTone::Info);
        }
        let Some((line, _)) = self.typed_line() else {
            log::error!("the shell in front, at its prompt, has no input box");
            return;
        };
        if !line.is_empty() {
            let words = "the line has words: clear it to pick a folder";
            return self.flash_notice(words.to_owned(), NoticeTone::Info);
        }
        if let Some(editor) = self.term.input_mut() {
            editor.replace_range(0, 0, "cd ");
        }
        self.summon_menu(true);
        if !self.typing.autocomplete.active() {
            self.typing.cd_on_pick = false;
            if let Some(editor) = self.term.input_mut() {
                editor.clear();
            }
            self.update_input_display();
            self.flash_notice("no folders here".to_owned(), NoticeTone::Info);
        }
    }
}
