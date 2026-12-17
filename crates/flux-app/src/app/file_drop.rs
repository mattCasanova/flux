//! A file dragged onto the window: its path goes where typing would,
//! as a paste does. The paths of files copied in the Finder come
//! here too, from Cmd+V (`App::handle_paste`), so both are typed
//! alike.
//!
//! A path is written as a shell reads it back
//! (`flux_input::autocomplete::path_as_typed`): at the prompt, in the
//! quote open at the cursor (left for the user's own mark to close,
//! if one after the cursor does); for a program or a plain shell,
//! with no quote open. A space follows it, but in a quote left open.
//!
//! Known and left:
//! - The drop goes to the focused pane. winit gives it no place, so
//!   the split under the pointer cannot be known.
//! - Several files in one drag are several drops, and several undo
//!   steps.
//! - A drop into a comment or a here-doc is written as for a
//!   command's word. After a backslash inside quotes, that backslash
//!   stays at the front of the path.
//! - A quote open in a program's own line editor cannot be seen.
//! - The clipboard's files are read on every Cmd+V, on this thread
//!   (cheap, and not timed). On X11 a read of the clipboard can wait
//!   on an owner that has died. Cmd+V now makes up to three reads,
//!   though none after one has failed.
//! - A Cmd+V with a picture alone decodes the picture at each press.
//! - A `'` inside a `#` comment on an earlier line of the box is read
//!   as an open quote, where bash reads it as part of the comment.
//! - During a search of the history that matched nothing, whether
//!   any name can be typed is judged on the line shown, the words
//!   searched for; the names are then typed after the draft that
//!   comes back. The two differ only if one holds a backtick or `$'`.
//! - A drag that is not a file on disk (a screenshot's thumbnail,
//!   most pictures dragged out of a browser) never arrives: winit
//!   takes only paths.

use std::path::{Path, PathBuf};

use flux_input::autocomplete::{Refusal, path_as_typed};
use flux_renderer::NoticeTone;

use super::{App, PopupState};

/// The line around the cursor that paths are typed into: what is
/// before it, and what is after.
type Around = (String, String);

/// `paths` typed one after another at the cursor of `around`: the
/// text, and each path that cannot be typed, with why.
fn typed_at<'a>(around: &Around, paths: &'a [PathBuf]) -> (String, Vec<(&'a Path, Refusal)>) {
    let (mut before, after) = (around.0.clone(), &around.1);
    let mut text = String::new();
    let mut refused = Vec::new();
    for path in paths {
        match path_as_typed(&before, after, path) {
            Ok(typed) => {
                before.push_str(&typed);
                text.push_str(&typed);
            }
            Err(why) => refused.push((path.as_path(), why)),
        }
    }
    (text, refused)
}

impl App {
    /// A file was dropped on the window: the window comes forward, as
    /// for a click, and the path is pasted.
    pub(super) fn on_file_dropped(&mut self, path: PathBuf) {
        self.bring_window_forward();
        self.paste_paths(&[path]);
    }

    /// Paste `paths`, each typed as a word and a space, where typing
    /// would go, in `route_key`'s order: nowhere while an overlay, the
    /// settings page or the find bar has the keys; at the prompt, into
    /// the command a search of the history stands on, and with the
    /// completion menu put away; else to the program, as a paste. A
    /// path that cannot be typed is left out, and said.
    pub(super) fn paste_paths(&mut self, paths: &[PathBuf]) {
        if self.paths_refused() {
            return;
        }
        let Some(around) = self.around_cursor() else {
            return;
        };
        // When every name is refused, nothing ends and nothing is put
        // away.
        let (mut text, mut refused) = typed_at(&around, paths);
        if !text.is_empty() {
            self.make_way_for_paths();
            let Some(around) = self.around_cursor() else {
                return;
            };
            (text, refused) = typed_at(&around, paths);
        }
        for (path, why) in refused {
            self.refuse_path(path, why);
        }
        if !text.is_empty() {
            self.paste_text(&text);
        }
    }

    /// Before paths are typed at the prompt, as before a paste action:
    /// a search of the history ends with the command stood on in the
    /// box (or the draft, if nothing matched), and the completion menu
    /// is put away, whose Enter would write its pick over the path.
    fn make_way_for_paths(&mut self) {
        if !self.term.pty_owns_keyboard()
            && self.term.searching_history()
            && let Some(editor) = self.term.input_mut()
        {
            editor.search_keep();
        }
        if matches!(self.overlays.popup, PopupState::Autocomplete) {
            self.dismiss_popup();
        }
    }

    /// Whether pasted paths have nowhere to go now; why is logged.
    /// Under an overlay or the quit dialog that is all: a notice under
    /// its scrim would be lost, or seen late. A name being typed, the
    /// settings page, the find bar and a surface with the focus take
    /// the keys and cover no notice: they say it there too.
    fn paths_refused(&mut self) -> bool {
        if self.overlays.modal_open() {
            log::info!(
                "files dropped or pasted under an overlay are refused: nothing behind one may change"
            );
            return true;
        }
        if self.sidebar.is_naming() {
            log::info!(
                "files dropped or pasted while a name is typed are refused: it has the keys"
            );
            self.flash_notice("finish the name first".to_owned(), NoticeTone::Warning);
            return true;
        }
        let in_front = if self.term.settings_shown() {
            "the settings page"
        } else if matches!(self.overlays.popup, PopupState::Search) {
            "the find bar"
        } else if self.surface_in_focus().is_some() {
            "the changes column"
        } else {
            return false;
        };
        log::info!("files dropped or pasted with {in_front} open are refused: it has the keys");
        self.flash_notice(format!("close {in_front} first"), NoticeTone::Warning);
        true
    }

    /// The line that pasted paths are typed into. At the prompt, the
    /// box's, before its cursor and after, so a quote the user opened
    /// is written in. For a program or a plain shell, an empty one:
    /// its own line cannot be seen from here, and a path is spelled
    /// for a shell with no quote open, as other terminals send it.
    /// This is the one place that chooses that spelling.
    ///
    /// `None`, and logged, with no pane in focus.
    fn around_cursor(&self) -> Option<Around> {
        if self.term.pty_owns_keyboard() {
            return Some(Around::default());
        }
        let Some(editor) = self.term.input_ref() else {
            log::error!("files were dropped or pasted with no pane in focus to take them");
            return None;
        };
        let (line, cursor) = (editor.buffer(), editor.cursor());
        if let (Some(before), Some(after)) = (line.get(..cursor), line.get(cursor..)) {
            return Some((before.to_string(), after.to_string()));
        }
        // The box puts the paste at its end then.
        log::error!(
            "the input box's cursor is at byte {cursor} of a {}-byte line, which is not the start of a character; paths are typed after the whole line",
            line.len()
        );
        Some((line.to_string(), String::new()))
    }

    /// `path` cannot be typed, for the reason `why`. Nothing of it is
    /// pasted. The log writes the name escaped, so it stays on one
    /// line.
    fn refuse_path(&mut self, path: &Path, why: Refusal) {
        let (reason, notice) = match why {
            Refusal::Name => (
                "its name is not text, or holds a control character",
                "that file's name cannot be typed",
            ),
            Refusal::Line => (
                "the line holds a backtick or `$'`, after which only a plain name is typed",
                "that file's name cannot be typed here",
            ),
        };
        let name = path.display().to_string();
        log::info!("\"{}\" is not pasted: {reason}", name.escape_debug());
        self.flash_notice(notice.to_string(), NoticeTone::Warning);
    }
}
