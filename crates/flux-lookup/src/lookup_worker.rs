use std::fmt::{self, Debug, Formatter};
use std::sync::{Arc, Mutex};
use std::thread;
use std::time::Instant;

use crate::constants::{IS_LATE, LOOKUPS_THREAD, MOST_THREADS};
use crate::fault::Said;
use crate::questions::{Questions, whole};

// Looks up whatever its owner has it look up on the disk, the last thing
// asked and no other, on a thread of its own, as a disk may take any time. It
// is never waited for: a folder of a network that has gone may hold a thread
// for ever. A question that finds each thread held up so is given another, up
// to a few.
pub struct LookupWorker<Asked> {
    questions: Arc<Questions<(Asked, Instant)>>,
    look_up: Arc<dyn Fn(Asked) + Send + Sync>,
    threads: Vec<AtWork<Asked>>,
    said: Said,
}

// What a thread is looking up and when that was asked, and none while it
// waits.
type AtWork<Asked> = Arc<Mutex<Option<(Asked, Instant)>>>;

impl<Asked> Debug for LookupWorker<Asked> {
    fn fmt(&self, f: &mut Formatter<'_>) -> fmt::Result {
        f.debug_struct("LookupWorker")
            .field("threads", &self.threads.len())
            .finish_non_exhaustive()
    }
}

impl<Asked: Clone + PartialEq + Send + 'static> LookupWorker<Asked> {
    // `look_up` is called on whichever thread takes the question, and tells
    // whoever is to know. With no thread to be had nothing is ever looked up,
    // which the log says.
    #[must_use]
    pub fn start<L>(look_up: L) -> Self
    where
        L: Fn(Asked) + Send + Sync + 'static,
    {
        let mut worker = Self {
            questions: Arc::new(Questions::default()),
            look_up: Arc::new(look_up),
            threads: Vec::new(),
            said: Said::default(),
        };
        worker.start_a_thread();
        worker
    }

    // It never waits. One that has not had its turn by then is dropped, and
    // never looked up. The same one again, while a thread is at it, is
    // nothing; and while it still waits, it is a look at whether any thread
    // will come to it. `now` is the moment it is asked.
    pub fn ask(&mut self, asked: Asked, now: Instant) {
        if self.threads.iter().any(|at| is_at(at, &asked)) {
            return;
        }
        if self.threads.is_empty() {
            self.start_a_thread();
        } else if self.threads.iter().all(|at| is_held_up(at, now)) {
            self.finds_all_held_up();
        } else {
            // One will come to it.
        }
        self.questions.change(|waiting| {
            waiting.clear();
            waiting.push_back((asked, now));
        });
    }

    fn finds_all_held_up(&mut self) {
        if self.threads.len() < MOST_THREADS {
            self.said
                .once(&"a folder does not answer, and others are looked at on another thread");
            self.start_a_thread();
        } else {
            self.said
                .once(&"too many folders do not answer: none is looked at until one does");
        }
    }

    fn start_a_thread(&mut self) {
        let questions = Arc::clone(&self.questions);
        let look_up = Arc::clone(&self.look_up);
        let at_work = AtWork::default();
        let of_the_thread = Arc::clone(&at_work);
        let started = thread::Builder::new()
            .name(LOOKUPS_THREAD.to_owned())
            .spawn(move || work(&questions, &of_the_thread, &*look_up));
        match started {
            Ok(_never_joined) => self.threads.push(at_work),
            Err(error) => log::error!("no thread could be started to look at folders: {error}"),
        }
    }
}

impl<Asked> Drop for LookupWorker<Asked> {
    fn drop(&mut self) {
        // Nobody is left to be told.
        self.questions.close(|_| false);
    }
}

fn is_at<Asked: PartialEq>(at_work: &AtWork<Asked>, this: &Asked) -> bool {
    whole(at_work.lock()).is_some_and(|at| at.as_ref().is_some_and(|(asked, _)| asked == this))
}

fn is_held_up<Asked>(at_work: &AtWork<Asked>, now: Instant) -> bool {
    whole(at_work.lock()).is_some_and(|at| {
        at.as_ref()
            .is_some_and(|(_, since)| now.saturating_duration_since(*since) >= IS_LATE)
    })
}

fn work<Asked: Clone>(
    questions: &Questions<(Asked, Instant)>,
    at_work: &AtWork<Asked>,
    look_up: &dyn Fn(Asked),
) {
    let is_now_at = |this: Option<(Asked, Instant)>| {
        if let Some(mut at) = whole(at_work.lock()) {
            *at = this;
        }
    };
    while let Some((asked, since)) = questions.next() {
        is_now_at(Some((asked.clone(), since)));
        look_up(asked);
        is_now_at(None);
    }
}
