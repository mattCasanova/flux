//! What goes with typing a command, shared by every pane's input
//! box: the history, the completion menu, the history panel, and
//! the last paint of the line.

use std::collections::HashSet;
use std::path::PathBuf;

use flux_input::{Autocomplete, CommandHistory};

/// What a line's paint was worked out from: the text, the cursor,
/// the folder, and which list of the shell's names (by address: a
/// new report is a new list).
pub(crate) type PaintedFor = (String, usize, Option<PathBuf>, usize);

/// The state behind the input boxes that is not any one pane's.
pub(crate) struct Typing {
    /// The command history. Each pane's editor has a handle on this
    /// one store, so a command run in any pane is in all of them.
    pub(crate) history: CommandHistory,
    /// The shell's own history file, read again when a walk back
    /// through history starts, for what other terminals have run
    /// since. `None` in tests.
    pub(crate) shell_history: Option<flux_shell::history::HistoryFile>,
    /// The completion menu's candidates and which is picked.
    pub(crate) autocomplete: Autocomplete,
    /// What opened the completion menu. One a button of the strip
    /// opened takes its line away on Escape; the folder's runs the
    /// `cd` a pick fills in.
    pub(in crate::app) summoned: super::keyboard::Summoned,
    /// Which of the completion menu's candidates is its first row:
    /// the menu shows only as many as fit above the cursor.
    pub(crate) menu_first: usize,
    /// The card beside the completion menu, and the entry it is
    /// about: looked up on disk when the menu moves to another.
    pub(crate) menu_detail: Option<(PathBuf, flux_renderer::MenuDetail)>,
    /// The history panel's rows, as places in the history: what a
    /// click on a row takes.
    pub(crate) history_shown: Vec<usize>,
    /// The last line painted in the input box and its paint: a line
    /// is painted when it changes, not each time the box is redrawn
    /// (a blinking cursor redraws it twice a second).
    pub(crate) painted_line: Option<(PaintedFor, Vec<flux_renderer::InputPaint>)>,
    /// Panes whose shell has not said which folder it is in, and for
    /// which the log has said so: it says it once.
    pub(crate) folder_unknown_said: HashSet<flux_terminal::PaneId>,
    /// Folders where looking for files as the command line is typed
    /// has been slow (a mount that hangs): not looked in again.
    pub(crate) slow_folders: HashSet<PathBuf>,
    /// How the focused input box was last painted, for tests to read.
    #[cfg(test)]
    pub(crate) input_paint: Vec<flux_renderer::InputPaint>,
    /// The focused input bar as last handed to the renderer, for
    /// tests to read.
    #[cfg(test)]
    pub(crate) input_bar: Option<flux_renderer::InputBar>,
}

impl Typing {
    /// Nothing typed or shown yet; commands are kept in `history`.
    pub(crate) fn new(history: CommandHistory) -> Self {
        Self {
            history,
            shell_history: None,
            autocomplete: Autocomplete::default(),
            summoned: super::keyboard::Summoned::ByTab,
            menu_first: 0,
            menu_detail: None,
            history_shown: Vec::new(),
            painted_line: None,
            folder_unknown_said: HashSet::new(),
            slow_folders: HashSet::new(),
            #[cfg(test)]
            input_paint: Vec::new(),
            #[cfg(test)]
            input_bar: None,
        }
    }

    /// The card beside the completion menu, for the entry stood on.
    /// The disk is asked once per entry, when the menu moves to it.
    pub(crate) fn detail_of_picked(&mut self) -> Option<flux_renderer::MenuDetail> {
        let (path, shown) = self.autocomplete.selected_path()?;
        if let Some((known, detail)) = &self.menu_detail
            && *known == path
        {
            return Some(detail.clone());
        }
        // The disk is asked on the thread that draws. A folder whose
        // entries were once slow to answer for is not asked again:
        // its entries get a card with their path and no more.
        let listed = self.autocomplete.listed().to_path_buf();
        let detail = if self.slow_folders.contains(&listed) {
            flux_renderer::MenuDetail {
                path: shown,
                ..Default::default()
            }
        } else {
            let watch = flux_work::Stopwatch::start();
            let detail =
                super::menu_detail::detail(&path, &shown, std::time::SystemTime::now(), true);
            let took = watch.stop();
            if took > crate::input_color::SLOW {
                log::warn!(
                    "looking at {} took {took:?}; entries of {} are no longer looked at",
                    path.display(),
                    listed.display()
                );
                self.slow_folders.insert(listed);
            }
            detail
        };
        self.menu_detail = Some((path, detail.clone()));
        Some(detail)
    }

    /// Take into the history what the shell's own history file has
    /// gained since it was last read: what other terminals have run.
    pub(crate) fn take_in_shell_history(&mut self) {
        if let Some(file) = &mut self.shell_history
            && let Some(ran) = file.read_if_changed()
        {
            let added = self.history.take_in(ran);
            log::debug!("{added} new commands from the shell's history");
        }
    }
}

/// The card for `branch`, stood on in the completion menu: its last
/// commit's age is counted to now.
pub(super) fn branch_card(branch: &flux_git::Branch) -> flux_renderer::MenuDetail {
    super::menu_detail::branch_detail(branch, std::time::SystemTime::now())
}
