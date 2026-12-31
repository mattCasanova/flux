use std::sync::mpsc::{Receiver, Sender};
use std::thread::JoinHandle;

use flux_mux::Layout;

use crate::constants::SAVER_THREAD;
use crate::error::NotSaved;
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
    // where a caller sends word back to its own.
    pub fn start<R>(session: Session, report: R) -> std::io::Result<Self>
    where
        R: Fn(Result<(), NotSaved>) + Send + 'static,
    {
        let (jobs, waiting) = std::sync::mpsc::channel();
        let worker = std::thread::Builder::new()
            .name(SAVER_THREAD.to_owned())
            .spawn(move || work(&session, &waiting, &report))?;
        Ok(Self {
            jobs,
            worker: Worker(Some(worker)),
        })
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

fn work<R>(session: &Session, waiting: &Receiver<Job>, report: &R)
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
            Some(Some(layout)) => report(session.save(&layout)),
            Some(None) => session.forget(),
            None => {}
        }
    }
}
