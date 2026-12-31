use std::sync::Arc;
use std::sync::atomic::{AtomicBool, Ordering};
use std::sync::mpsc::{Receiver, Sender};
use std::thread::JoinHandle;

use flux_mux::Layout;

use crate::constants::SAVER_THREAD;
use crate::error::{NotSaved, NotStarted};
use crate::session::Session;

// The session, as something to hand layouts to. A thread of its own
// writes them, so whoever asks (the thread that draws) never waits on
// the disk: a save waits until the bytes are on it. Of those that pile
// up while one is written only the last is written.
#[derive(Debug)]
pub struct Saver {
    // Before `worker`, so it is dropped first: the closed channel tells
    // the worker to finish, and `worker` then waits for it. So the last
    // layout handed over is on disk before a dropped Saver is gone, and
    // only then is the claim given up.
    jobs: Sender<Job>,
    // The last save failed, and nobody has asked since.
    unsaved: Arc<AtomicBool>,
    #[expect(dead_code, reason = "held for its drop, which waits for the thread")]
    worker: Worker,
}

#[derive(Debug)]
enum Job {
    // None: no tab is left, and there is nothing to come back to.
    Keep(Option<Layout>),
    Survived,
}

impl Saver {
    // `report` is told how each save went, on the saving thread: it is
    // where a caller sends word back to its own. Where the thread cannot
    // start the session is handed back, for whoever took a layout from
    // it to put that back.
    pub fn start<R>(session: Session, report: R) -> Result<Self, NotStarted>
    where
        R: Fn(Result<(), NotSaved>) + Send + 'static,
    {
        let (jobs, waiting) = std::sync::mpsc::channel();
        let unsaved = Arc::new(AtomicBool::new(false));
        let (session, failed) = (Arc::new(session), Arc::clone(&unsaved));
        let its_own = Arc::clone(&session);
        let started = std::thread::Builder::new()
            .name(SAVER_THREAD.to_owned())
            .spawn(move || work(&its_own, &waiting, &failed, &report));
        match started {
            // The thread alone holds the session from here on.
            Ok(worker) => Ok(Self {
                jobs,
                unsaved,
                worker: Worker(Some(worker)),
            }),
            // What the thread was to run was dropped with it, so the
            // session is held here alone. None would be a thread that
            // runs after all, which then holds the claim until it ends.
            Err(cause) => Err(NotStarted {
                session: Arc::into_inner(session),
                cause,
            }),
        }
    }

    // True, once, where the last save failed: what was handed over is
    // not on disk, and is to be handed over again.
    #[must_use]
    pub fn unsaved(&self) -> bool {
        self.unsaved.swap(false, Ordering::Relaxed)
    }

    // Each is false where the thread that saves has ended, which the log
    // says: nothing will come of it.
    #[must_use]
    pub fn save(&self, layout: Layout) -> bool {
        self.send(Job::Keep(Some(layout)))
    }

    #[must_use]
    pub fn forget(&self) -> bool {
        self.send(Job::Keep(None))
    }

    // A frame was drawn with the layout that was taken.
    #[must_use]
    pub fn survived(&self) -> bool {
        self.send(Job::Survived)
    }

    fn send(&self, job: Job) -> bool {
        let sent = self.jobs.send(job).is_ok();
        if !sent {
            log::error!("the thread that saves the session has ended: the tabs are not kept");
        }
        sent
    }
}

#[derive(Debug)]
struct Worker(Option<JoinHandle<()>>);

impl Drop for Worker {
    fn drop(&mut self) {
        if let Some(worker) = self.0.take()
            && worker.join().is_err()
        {
            log::error!("the thread that saves the session ended badly: the tabs may not be kept");
        }
    }
}

fn work<R>(session: &Session, waiting: &Receiver<Job>, failed: &AtomicBool, report: &R)
where
    R: Fn(Result<(), NotSaved>),
{
    while let Ok(first) = waiting.recv() {
        let mut survived = false;
        let mut keep = None;
        for job in std::iter::once(first).chain(waiting.try_iter()) {
            match job {
                Job::Survived => survived = true,
                Job::Keep(layout) => keep = Some(layout),
            }
        }
        if survived {
            session.survived();
        }
        match keep {
            Some(Some(layout)) => {
                let saved = session.save(&layout);
                // Of the last save alone: one that works after one that
                // failed leaves nothing to hand over again.
                failed.store(saved.is_err(), Ordering::Relaxed);
                report(saved);
            }
            Some(None) => {
                session.forget();
                failed.store(false, Ordering::Relaxed);
            }
            None => {}
        }
    }
}
