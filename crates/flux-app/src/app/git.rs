//! Git, asked from the app. The app asks the hub, never git: the hub
//! runs each question on the pool and keeps the answers, and they come
//! back through [`App::take_git_news`] when the pool wakes the loop.
//! The UI thread never waits on git.
//!
//! The shell's repository is asked at these moments and no others:
//! a command ends in a pane, or its program says it is done or failed;
//! a pane's folder changes; the tab in front changes, or the folder of
//! its shell; the changes column takes the focus; the window gains the
//! focus; a person asks (the column opens). Never from a draw, never
//! on a clock.

use std::collections::BTreeSet;
use std::path::{Path, PathBuf};
use std::sync::Arc;

use flux_git::{Branch, Changes, Git, Hub, News, Root, RootIs};
use flux_terminal::PaneId;
use flux_work::Pool;

use super::App;

/// What the app keeps to ask git: the hub, and what was in front when
/// git was last asked for it.
pub(crate) struct GitWork {
    /// Its drop cancels every job it gave the pool, then lets go of the
    /// pool, whose drop joins the workers: it holds the last handle.
    pub(in crate::app) hub: Hub,
    /// A test's handle on the pool, to wait until git has answered.
    #[cfg(test)]
    pool: Arc<Pool>,
    /// The tab in front, its shell's folder, and whether a surface had
    /// the focus, when git was last asked for them.
    front: Option<Front>,
    /// The number the next ask of a diff goes by.
    next_who: u64,
}

/// What git was last asked for in front.
#[derive(Clone, Debug, PartialEq, Eq)]
struct Front {
    tab: u64,
    folder: Option<PathBuf>,
    on_surface: bool,
}

impl GitWork {
    /// Ask `git` on `pool`'s workers.
    pub(crate) fn new(git: Git, pool: Arc<Pool>) -> Self {
        Self {
            #[cfg(test)]
            pool: Arc::clone(&pool),
            hub: Hub::new(git, pool),
            front: None,
            next_who: 0,
        }
    }

    /// A number no ask of a diff has gone by.
    pub(in crate::app) const fn new_who(&mut self) -> u64 {
        let who = self.next_who;
        self.next_who += 1;
        who
    }

    /// Wait up to `limit` until no question is queued or running.
    #[cfg(test)]
    pub(crate) fn wait_idle(&self, limit: std::time::Duration) -> bool {
        self.pool.wait_idle(limit)
    }

    /// What git has said, for a test to read.
    #[cfg(test)]
    pub(crate) const fn hub(&self) -> &Hub {
        &self.hub
    }
}

impl App {
    /// After a batch of output: ask for the repositories of the panes
    /// whose command `ended` and of those that `moved` to another
    /// folder, each repository once.
    pub(super) fn ask_git_after_output(&mut self, ended: &[PaneId], moved: &[PaneId]) {
        if ended.is_empty() && moved.is_empty() {
            return;
        }
        let mut folders = Vec::new();
        for tab in &self.term.mux.tabs {
            for pane in tab.root.panes() {
                if !ended.contains(&pane.id) && !moved.contains(&pane.id) {
                    continue;
                }
                match pane.folder() {
                    Some(folder) => folders.push(folder.to_path_buf()),
                    None => log::debug!("git: pane {} has said no folder; not asked", pane.id),
                }
            }
        }
        self.ask_folders(folders);
    }

    /// After the focus or the tab in front moved: ask for the
    /// repository in front if the tab or its shell's folder is not the
    /// one last asked for, or a surface has just taken the focus.
    pub(super) fn ask_git_if_front_moved(&mut self) {
        let now = self.front_now();
        let was = std::mem::replace(&mut self.git.front, now.clone());
        let moved = match (&was, &now) {
            (Some(was), Some(now)) => {
                was.tab != now.tab
                    || was.folder != now.folder
                    || (now.on_surface && !was.on_surface)
            }
            (None, Some(_)) => true,
            (_, None) => false,
        };
        if moved {
            self.ask_git_for_front();
        }
    }

    /// Ask for the repository of the shell in front: the window gained
    /// the focus, or the tab in front changed.
    pub(super) fn ask_git_for_front(&mut self) {
        self.git.front = self.front_now();
        match self
            .git
            .front
            .as_ref()
            .and_then(|front| front.folder.clone())
        {
            Some(folder) => self.ask_folders(vec![folder]),
            None => log::debug!("git: no shell in front has said its folder; nothing asked"),
        }
    }

    /// A person asked: the changes column opened. The folder in front
    /// is asked again if git said it is in no repository, as one may
    /// have been made there since, then its repository is asked.
    pub(super) fn ask_git_for_a_person(&mut self) {
        let folder = self.front_now().and_then(|front| front.folder);
        if let Some(folder) = &folder {
            self.git.hub.ask_folder_again(folder);
        }
        self.ask_git_for_front();
    }

    /// What git last said of the repository of the shell in front.
    /// `None` until its root and its changes are known, and while git
    /// fails to read them: the hub has said why. Asks git nothing.
    pub(super) fn repo_in_front(&self) -> Option<&Changes> {
        let folder = self.term.mux.focused_tab()?.shell_in_front()?.folder()?;
        self.repo_at(folder)
    }

    /// Hand the focused shell's terminal what git last said of the
    /// folder the shell last said it is in, for the block its next
    /// command starts there. Asks git nothing: what git has not yet
    /// said, the block does not show.
    pub(super) fn hand_git_to_the_shell(&mut self) {
        let Some(folder) = self
            .term
            .terminal()
            .and_then(flux_terminal::state::TerminalState::cwd)
            .map(Path::to_path_buf)
        else {
            return;
        };
        let git = self.repo_at(&folder).map(super::footer::git_state);
        if let Some(pane) = self.term.pane_mut() {
            pane.terminal.git_is(&folder, git);
        }
    }

    /// The local branches git last listed of the repository of the
    /// shell in front, newest commit first. `None` as for
    /// [`Self::repo_in_front`]. Asks git nothing.
    pub(super) fn branches_in_front(&self) -> Option<&[Branch]> {
        let folder = self.term.mux.focused_tab()?.shell_in_front()?.folder()?;
        // An error is the hub's to say, once.
        let Some(Ok(branches)) = self.git.hub.branches(self.root_at(folder)?) else {
            return None;
        };
        Some(branches)
    }

    /// What git last said of the repository `folder` is in. `None`
    /// until its root and its changes are known, and while git fails
    /// to read them: the hub has said why. Asks git nothing.
    fn repo_at(&self, folder: &Path) -> Option<&Changes> {
        // An error is the hub's to say, once; this is read at each draw.
        let Some(Ok(changes)) = self.git.hub.changes(self.root_at(folder)?) else {
            return None;
        };
        Some(changes)
    }

    /// The root of the repository `folder` is in, once git has said it.
    fn root_at(&self, folder: &Path) -> Option<&Root> {
        match self.git.hub.root_known(folder)? {
            RootIs::Is(root) => Some(root),
            RootIs::Asking | RootIs::Not(_) => None,
        }
    }

    /// Take what git has said since the last look. A folder whose root
    /// came has its repository asked; a diff goes to the column that
    /// asked it; the strip and the columns show what came. True when
    /// anything came.
    pub(super) fn take_git_news(&mut self) -> bool {
        let news = self.git.hub.take();
        if news.is_empty() {
            return false;
        }
        let mut fresh = Vec::new();
        for item in news {
            match item {
                News::FolderRead(folder) => self.folder_read(&folder),
                News::ChangesAre(root) => {
                    log::debug!("git: the changes of {} came", root.path().display());
                    fresh.push(root);
                }
                News::DiffIs { who, result, .. } => self.diff_came(who, result),
            }
        }
        self.columns_read_again(&fresh);
        self.draw_footer();
        self.draw_surfaces();
        self.view.request_redraw();
        true
    }

    /// The root of `folder` came: its repository is asked.
    fn folder_read(&mut self, folder: &Path) {
        log::debug!("git: the root of {} came", folder.display());
        let root = match self.git.hub.root_known(folder) {
            Some(RootIs::Is(root)) => root.clone(),
            Some(RootIs::Not(error)) => {
                log::debug!("git: {} is not asked: {error}", folder.display());
                return;
            }
            Some(RootIs::Asking) | None => {
                log::error!(
                    "git: the root of {} came, and the hub does not hold it",
                    folder.display()
                );
                return;
            }
        };
        self.refresh_root(&root);
    }

    /// What is in front now: the tab, its shell's folder, and whether
    /// a surface has the focus. `None` with no tab, or on the settings
    /// page.
    fn front_now(&self) -> Option<Front> {
        let tab = self.term.mux.focused_tab()?;
        let shell = tab.shell_in_front()?;
        Some(Front {
            tab: tab.id,
            folder: shell.folder().map(Path::to_path_buf),
            on_surface: self.surface_in_focus().is_some(),
        })
    }

    /// Ask for the repository of each of `folders`: a folder not yet
    /// known is asked its root (the news then asks its repository); a
    /// root known is read again, once however many folders name it.
    fn ask_folders(&mut self, folders: Vec<PathBuf>) {
        let folders: BTreeSet<PathBuf> = folders.into_iter().collect();
        let mut roots: Vec<Root> = Vec::new();
        for folder in &folders {
            match self.git.hub.root_of(folder) {
                RootIs::Is(root) => {
                    if !roots.contains(root) {
                        roots.push(root.clone());
                    }
                }
                RootIs::Asking => {
                    log::debug!("git: the root of {} is asked", folder.display());
                }
                RootIs::Not(error) => {
                    log::debug!("git: {} is not asked: {error}", folder.display());
                }
            }
        }
        for root in &roots {
            self.refresh_root(root);
        }
    }

    /// Read `root`'s changes again.
    fn refresh_root(&mut self, root: &Root) {
        log::debug!("git: the changes of {} are asked", root.path().display());
        self.git.hub.refresh(root);
    }
}
