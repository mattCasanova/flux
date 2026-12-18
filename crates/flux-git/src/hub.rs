//! The hub: what git has said of each folder and repository, asked
//! off the main thread.
//!
//! The page asks the hub, never git. The hub hands each question to
//! the pool as a job, keeps every answer (errors too, so a draw or a
//! burst of events cannot start a git per call), and says what came
//! in each time [`Hub::take`] is called: the pool wakes the main
//! thread when an answer is sent.
//!
//! A status run reads a repository's local branches as well, so the
//! list is as fresh as the changes and is there before it is wanted.
//!
//! At most one status run is in flight for a root and one queued; one
//! root question for a folder, ever; one diff for each `who`, a newer
//! one cancelling the older.
//!
//! Bounds, written down and not fixed here: a folder is kept by its
//! path as given (two spellings are two entries); a folder that is in
//! no repository stays so until the page asks again
//! ([`Hub::ask_folder_again`]); nothing is evicted.

use std::collections::HashMap;
use std::collections::hash_map::Entry as Slot;
use std::path::{Path, PathBuf};
use std::sync::Arc;
use std::sync::mpsc::{self, Receiver, Sender, TryRecvError};

use flux_changes::branches::Branch;
use flux_changes::diff::FileDiff;
use flux_changes::status::Entry;
use flux_work::{Cancel, Pool};

use crate::{AskError, Changes, Git, Root, Side};

/// What the hub knows of the root of a folder.
#[derive(Clone, Copy, Debug)]
pub enum RootIs<'a> {
    /// git is being asked.
    Asking,
    /// Its repository's root.
    Is(&'a Root),
    /// Why there is none: no repository, no git, or git failed.
    Not(&'a AskError),
}

/// What came in since the last [`Hub::take`].
#[derive(Debug)]
pub enum News {
    /// The root of a folder [`Hub::root_of`] asked about is known, or
    /// why it is not.
    FolderRead(PathBuf),
    /// A repository's changes and branches were read again, or failed
    /// to be: [`Hub::changes`] and [`Hub::branches`] have them.
    ChangesAre(Root),
    /// The diff `who` asked for last, by its ticket.
    DiffIs {
        /// Who asked.
        who: u64,
        /// What [`Hub::want_diff`] returned.
        ticket: Ticket,
        /// The diff, or why there is none.
        result: Result<FileDiff, AskError>,
    },
}

/// Which diff an answer is of: each [`Hub::want_diff`] gives a new one.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Ticket(u64);

/// An answer as a job sends it.
#[derive(Debug)]
enum Answer {
    Folder(PathBuf, Result<Root, AskError>),
    Changes(Root, Box<Read>),
    Diff {
        who: u64,
        ticket: Ticket,
        result: Result<FileDiff, AskError>,
    },
}

/// What one status run read.
#[derive(Debug)]
struct Read {
    changes: Result<Changes, AskError>,
    branches: Result<Vec<Branch>, AskError>,
}

/// What is known of one repository.
#[derive(Debug, Default)]
struct RootState {
    last: Option<Result<Changes, AskError>>,
    branches: Option<Result<Vec<Branch>, AskError>>,
    /// A status run is in flight.
    running: bool,
    /// Another was asked for while it ran.
    again: bool,
}

/// How the hub hands its questions to the pool.
#[derive(Debug)]
struct Asker {
    /// The git each job is given a copy of: nothing cancels this one.
    git: Git,
    pool: Arc<Pool>,
    to: Sender<Answer>,
    /// Set when the hub is dropped: cancels its root and status jobs.
    own: Cancel,
}

/// The one owner of what git has said, for the page.
#[derive(Debug)]
pub struct Hub {
    asker: Asker,
    answers: Receiver<Answer>,
    /// `None` while git is asked.
    folders: HashMap<PathBuf, Option<Result<Root, AskError>>>,
    roots: HashMap<Root, RootState>,
    /// The diff each `who` waits for, and what cancels it.
    diffs: HashMap<u64, (Ticket, Cancel)>,
    next_ticket: u64,
}

impl Hub {
    /// A hub that asks `git`, on `pool`'s workers.
    #[must_use]
    pub fn new(git: Git, pool: Arc<Pool>) -> Self {
        let (to, answers) = mpsc::channel();
        Self {
            asker: Asker {
                git,
                pool,
                to,
                own: Cancel::default(),
            },
            answers,
            folders: HashMap::new(),
            roots: HashMap::new(),
            diffs: HashMap::new(),
            next_ticket: 0,
        }
    }

    /// The root of the repository `folder` is in. Asked of git once,
    /// the first time; [`News::FolderRead`] says when it is known.
    pub fn root_of(&mut self, folder: &Path) -> RootIs<'_> {
        let known = match self.folders.entry(folder.to_path_buf()) {
            Slot::Occupied(slot) => slot.into_mut(),
            Slot::Vacant(slot) => {
                self.asker.root(folder.to_path_buf());
                slot.insert(None)
            }
        };
        root_is(known.as_ref())
    }

    /// What the hub holds of the root of `folder`, asking git nothing:
    /// `None` when it was never asked.
    #[must_use]
    pub fn root_known(&self, folder: &Path) -> Option<RootIs<'_>> {
        self.folders
            .get(folder)
            .map(|known| root_is(known.as_ref()))
    }

    /// Ask git again for the root of `folder` if what it said was an
    /// error: a repository may have been made there since. A root
    /// kept, or a question in flight, stays as it is, and nothing is
    /// asked.
    pub fn ask_folder_again(&mut self, folder: &Path) {
        if let Some(Some(Err(error))) = self.folders.get(folder) {
            log::debug!(
                "git is asked again for {}, which was: {error}",
                folder.display()
            );
            self.folders.remove(folder);
            self.root_of(folder);
        }
    }

    /// Read `root`'s changes again. While a run is in flight, one more
    /// is run after it, however many times this is called.
    pub fn refresh(&mut self, root: &Root) {
        let state = self.roots.entry(root.clone()).or_default();
        if state.running {
            state.again = true;
        } else {
            state.running = true;
            self.asker.changes(root.clone());
        }
    }

    /// The last changes read of `root`, or why they could not be:
    /// `None` until the first run has answered.
    #[must_use]
    pub fn changes(&self, root: &Root) -> Option<&Result<Changes, AskError>> {
        self.roots.get(root)?.last.as_ref()
    }

    /// The local branches last read of `root`, newest commit first, or
    /// why they could not be: `None` until the first run has answered.
    #[must_use]
    pub fn branches(&self, root: &Root) -> Option<&Result<Vec<Branch>, AskError>> {
        self.roots.get(root)?.branches.as_ref()
    }

    /// Ask for the diff of `entry` on `side`, for `who`. A diff `who`
    /// asked for before is cancelled: only the newest is answered, in
    /// a [`News::DiffIs`] that carries the ticket this returns.
    pub fn want_diff(&mut self, who: u64, root: &Root, entry: &Entry, side: Side) -> Ticket {
        self.forget(who);
        let ticket = Ticket(self.next_ticket);
        self.next_ticket += 1;
        let cancel = Cancel::default();
        let git = self.asker.git.clone().cancelled_by(cancel.clone());
        let (root, entry) = (root.clone(), entry.clone());
        let lost = Answer::Diff {
            who,
            ticket,
            result: Err(AskError::Cancelled),
        };
        self.asker
            .pool
            .run(&cancel, &self.asker.to, lost, move |_| {
                let result = git.diff(&root, &entry, side);
                Answer::Diff {
                    who,
                    ticket,
                    result,
                }
            });
        self.diffs.insert(who, (ticket, cancel));
        ticket
    }

    /// `who` wants its diff no more: the one in flight is cancelled,
    /// and its answer dropped. Status runs belong to a root, and go on.
    pub fn forget(&mut self, who: u64) {
        if let Some((_, cancel)) = self.diffs.remove(&who) {
            cancel.cancel();
        }
    }

    /// What came in since the last call, each answer applied.
    pub fn take(&mut self) -> Vec<News> {
        let mut news = Vec::new();
        loop {
            match self.answers.try_recv() {
                Ok(answer) => news.extend(self.apply(answer)),
                Err(TryRecvError::Empty) => return news,
                Err(TryRecvError::Disconnected) => {
                    log::error!("the hub's answers were cut off, though it holds a sender");
                    return news;
                }
            }
        }
    }

    /// Keep `answer`, and say what it is news of. A diff answer that is
    /// not the newest its `who` asked for is dropped.
    fn apply(&mut self, answer: Answer) -> Option<News> {
        match answer {
            Answer::Folder(folder, result) => {
                if let Err(error) = &result {
                    logged(&folder.display().to_string(), error, None);
                }
                self.folders.insert(folder.clone(), Some(result));
                Some(News::FolderRead(folder))
            }
            Answer::Changes(root, read) => {
                let Read { changes, branches } = *read;
                let state = self.roots.entry(root.clone()).or_default();
                let place = root.path().display().to_string();
                if let Err(error) = &changes {
                    let last = state.last.as_ref().and_then(|last| last.as_ref().err());
                    logged(&place, error, last);
                }
                if let Err(error) = &branches {
                    let last = state.branches.as_ref().and_then(|last| last.as_ref().err());
                    logged(&format!("{place}, its branches"), error, last);
                }
                state.last = Some(changes);
                state.branches = Some(branches);
                state.running = state.again;
                if state.again {
                    state.again = false;
                    self.asker.changes(root.clone());
                }
                Some(News::ChangesAre(root))
            }
            Answer::Diff {
                who,
                ticket,
                result,
            } => {
                if self.diffs.get(&who).map(|(newest, _)| *newest) != Some(ticket) {
                    log::debug!("a diff for {who} that is no longer wanted is dropped");
                    return None;
                }
                self.diffs.remove(&who);
                Some(News::DiffIs {
                    who,
                    ticket,
                    result,
                })
            }
        }
    }
}

impl Asker {
    /// Ask the root of `folder`.
    fn root(&self, folder: PathBuf) {
        let git = self.git.clone().cancelled_by(self.own.clone());
        let lost = Answer::Folder(folder.clone(), Err(AskError::Cancelled));
        self.pool.run(&self.own, &self.to, lost, move |_| {
            let root = git.root(&folder);
            Answer::Folder(folder, root)
        });
    }

    /// Read `root`'s changes and branches.
    fn changes(&self, root: Root) {
        let git = self.git.clone().cancelled_by(self.own.clone());
        let lost = Answer::Changes(
            root.clone(),
            Box::new(Read {
                changes: Err(AskError::Cancelled),
                branches: Err(AskError::Cancelled),
            }),
        );
        self.pool.run(&self.own, &self.to, lost, move |_| {
            let read = Read {
                changes: git.changes(&root),
                branches: git.branches(&root),
            };
            Answer::Changes(root, Box::new(read))
        });
    }
}

impl Drop for Hub {
    /// Cancel every job of the hub's: each git it runs is stopped.
    fn drop(&mut self) {
        self.asker.own.cancel();
        self.diffs.values().for_each(|(_, cancel)| cancel.cancel());
    }
}

/// What a folder's entry says of its root.
const fn root_is(known: Option<&Result<Root, AskError>>) -> RootIs<'_> {
    match known {
        None => RootIs::Asking,
        Some(Ok(root)) => RootIs::Is(root),
        Some(Err(error)) => RootIs::Not(error),
    }
}

/// Log an error git gave for `place`. One that only says what is
/// (no repository, a root elsewhere, no longer wanted) is logged at
/// debug; any other at warn, once while it repeats (`last`).
fn logged(place: &str, error: &AskError, last: Option<&AskError>) {
    let expected = match error {
        AskError::NotARepository(_) | AskError::RootElsewhere { .. } | AskError::Cancelled => true,
        AskError::NoGit(_)
        | AskError::Broken { .. }
        | AskError::TimedOut { .. }
        | AskError::Failed { .. }
        | AskError::Unread(_)
        | AskError::NoBranch
        | AskError::NoSuchChange(_)
        | AskError::OwnRepository(_)
        | AskError::OddFilter(_) => false,
    };
    if expected {
        log::debug!("git, for {place}: {error}");
    } else if last != Some(error) {
        log::warn!("git, for {place}: {error}");
    }
}
