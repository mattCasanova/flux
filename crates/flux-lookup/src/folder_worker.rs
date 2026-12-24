use std::fmt::{self, Debug, Formatter};
use std::path::PathBuf;
use std::sync::{Arc, Mutex};
use std::thread;
use std::time::Instant;

use crate::constants::{FOLDERS_THREAD, IS_LATE, MOST_THREADS};
use crate::fault::Said;
use crate::listing::{Listing, Unlisted, list};
use crate::questions::{Questions, whole};

// Says what a folder holds, on a thread of its own, as a disk may take any
// time, and not the history's, which a dead one would hold up with it. It is
// never waited for: a folder of a network that has gone may hold a thread for
// ever. A question that finds each thread held up so is given another, up to
// a few.
pub struct FolderWorker {
    questions: Arc<Questions<ToList>>,
    tell: Arc<dyn Fn(Listed) + Send + Sync>,
    asked: u64,
    threads: Vec<AtWork>,
    said: Said,
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Listed {
    // The question's, which a question asked since has a greater one than.
    pub number: u64,
    pub listing: Result<Listing, Unlisted>,
}

struct ToList {
    number: u64,
    folder: PathBuf,
    asked: Instant,
}

// When the question a thread is at was asked, and none while it is at none.
type AtWork = Arc<Mutex<Option<Instant>>>;

impl Debug for FolderWorker {
    fn fmt(&self, f: &mut Formatter<'_>) -> fmt::Result {
        f.debug_struct("FolderWorker")
            .field("asked", &self.asked)
            .field("threads", &self.threads.len())
            .finish_non_exhaustive()
    }
}

impl FolderWorker {
    // `tell` is called on whichever thread has the answer. With no thread to
    // be had nothing is ever told, which the log says.
    #[must_use]
    pub fn start<T>(tell: T) -> Self
    where
        T: Fn(Listed) + Send + Sync + 'static,
    {
        let mut worker = Self {
            questions: Arc::new(Questions::default()),
            tell: Arc::new(tell),
            asked: 0,
            threads: Vec::new(),
            said: Said::default(),
        };
        worker.start_a_thread();
        worker
    }

    // It never waits, and returns the number its answer will have. One that
    // has not had its turn by then is dropped, and never answered: only the
    // last word typed is of use. `now` is the moment it is asked.
    pub fn ask(&mut self, folder: PathBuf, now: Instant) -> u64 {
        self.asked += 1;
        let number = self.asked;
        if self.threads.is_empty() {
            self.start_a_thread();
        } else if self.threads.iter().all(|at| is_held_up(at, now)) {
            self.finds_all_held_up();
        } else {
            // One will come to it.
        }
        self.questions.change(|waiting| {
            waiting.clear();
            waiting.push_back(ToList {
                number,
                folder,
                asked: now,
            });
        });
        number
    }

    fn finds_all_held_up(&mut self) {
        if self.threads.len() < MOST_THREADS {
            self.said
                .once(&"a folder does not answer, and others are listed on another thread");
            self.start_a_thread();
        } else {
            self.said
                .once(&"too many folders do not answer: none is listed until one does");
        }
    }

    fn start_a_thread(&mut self) {
        let questions = Arc::clone(&self.questions);
        let tell = Arc::clone(&self.tell);
        let at_work = AtWork::default();
        let of_the_thread = Arc::clone(&at_work);
        let started = thread::Builder::new()
            .name(FOLDERS_THREAD.to_owned())
            .spawn(move || work(&questions, &of_the_thread, &*tell));
        match started {
            Ok(_never_joined) => self.threads.push(at_work),
            Err(error) => log::error!("no thread could be started to list folders: {error}"),
        }
    }
}

impl Drop for FolderWorker {
    fn drop(&mut self) {
        // Nobody is left to be told.
        self.questions.close(|_| false);
    }
}

fn is_held_up(at_work: &AtWork, now: Instant) -> bool {
    let since = whole(at_work.lock()).and_then(|asked| *asked);
    since.is_some_and(|asked| now.saturating_duration_since(asked) >= IS_LATE)
}

fn work(questions: &Questions<ToList>, at_work: &AtWork, tell: &dyn Fn(Listed)) {
    let is_at = |asked: Option<Instant>| {
        if let Some(mut at) = whole(at_work.lock()) {
            *at = asked;
        }
    };
    while let Some(ToList {
        number,
        folder,
        asked,
    }) = questions.next()
    {
        is_at(Some(asked));
        let listing = list(&folder);
        tell(Listed { number, listing });
        is_at(None);
    }
}
