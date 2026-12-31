use std::sync::Arc;

use flux_config::{Change, WriteError};
use flux_font::Families;
use flux_lookup::Found;
use flux_mux::PaneId;
use flux_theme::ThemeListed;

use crate::branches::BranchRead;
use crate::changes::ChangesRead;
use crate::completion::CompletionFound;
use crate::kept_tabs::TabsNews;
use crate::live::SettingsRead;
use crate::paths::{DetailFound, PathsFound};
use crate::theme_files::Colored;

// What a thread other than the one that draws has to tell the
// engine. It never touches the state: it puts one of these in the
// engine's `Inbox`, and the engine hands it on when the loop wakes.
// Never print one whole, in the log or anywhere: news will come to
// hold what the person typed. The log gets its `kind`.
#[derive(Debug)]
pub enum News {
    // What the thread that writes the settings file wrote. The engine's
    // own: it tells nothing to the router.
    Saved(Vec<Change>),
    NotSaved(NotSaved),
    // A pane's shell has something new to take: its screen changed,
    // or its facts, or it ended. Which pane, and nothing of what is
    // new: that is taken from the shell itself, on the thread that
    // draws. A shell sends no second one until the first is answered
    // by a take.
    Shell(PaneId),
    // The branch a prompt was drawn on, looked up as it was asked.
    Branch(BranchRead),
    // How much is changed in a folder's repository, as git said when asked.
    Changes(ChangesRead),
    // Commands run before, read from the files they are kept in.
    History(Found),
    // What a word in a pane's box may be completed to, looked up for a Tab.
    Completion(CompletionFound),
    // What of a line being typed is on the disk.
    Paths(PathsFound),
    // What is at the path of the row a menu stands on.
    Detail(DetailFound),
    Settings(SettingsRead),
    // Every theme there is to pick from, each loaded.
    Themes(Arc<[ThemeListed]>),
    // The fonts installed, as the renderer found them.
    Fonts(Arc<Families>),
    // What became of a color set on the settings page.
    Colored(Colored),
    // What went wrong with the tabs kept for the next start.
    Tabs(TabsNews),
}

impl News {
    pub(crate) const fn kind(&self) -> &'static str {
        match self {
            Self::Saved(_) => "a setting saved",
            Self::NotSaved(_) => "a setting not saved",
            Self::Shell(_) => "a shell with something new",
            Self::Branch(_) => "a branch read",
            Self::Changes(_) => "what is changed in a repository",
            Self::History(_) => "history read",
            Self::Completion(_) => "what a Tab asked for",
            Self::Paths(_) => "what is on the disk of a line typed",
            Self::Detail(_) => "what a menu's row is on the disk",
            Self::Settings(_) => "the settings file, changed",
            Self::Themes(_) => "the themes there are",
            Self::Fonts(_) => "the fonts installed",
            Self::Colored(_) => "a color set in a theme, or not",
            Self::Tabs(_) => "the tabs for the next start, not kept",
        }
    }
}

// Said as the settings file would hold them: `[sidebar] width = 300`.
#[derive(Debug, thiserror::Error)]
#[error("{} is not saved", listed(changes))]
pub struct NotSaved {
    pub changes: Vec<Change>,
    #[source]
    pub cause: WriteError,
}

fn listed(changes: &[Change]) -> String {
    let each: Vec<String> = changes.iter().map(ToString::to_string).collect();
    each.join(", ")
}
