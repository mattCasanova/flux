//! A pool of worker threads: a fixed few, named, that run jobs off
//! the main thread, send each answer back and wake the main thread.
//!
//! Every job submitted sends exactly one answer and wakes once: its
//! own if it ran (also when it was cancelled while it ran: it answers
//! what it has), else the `lost` answer it was given, when it was
//! cancelled before it started or it panicked. So a caller that counts
//! answers never waits for ever. Only a pool being dropped drops its
//! queued jobs unsent.
//!
//! Dropping the pool cancels every job (each job's [`Cancel`] reads
//! as set), drops the queued ones, and joins the workers: it returns
//! once each running job has returned. A job stuck outside anything
//! that reads its `Cancel` (a look at a mount that hangs) holds the
//! drop until it returns. So a job must never hold the last handle to
//! its own pool: jobs are not given the pool.

use std::any::Any;
use std::fmt;
use std::io;
use std::num::NonZeroUsize;
use std::panic::{self, AssertUnwindSafe};
use std::sync::atomic::{AtomicBool, Ordering};
use std::sync::mpsc::{self, Receiver, SendError, Sender};
use std::sync::{Arc, Condvar, Mutex, MutexGuard};
use std::thread::{self, JoinHandle};
use std::time::Duration;

use crate::Cancel;

/// What wakes the main thread when an answer has been sent.
pub type Wake = Arc<dyn Fn() + Send + Sync>;

/// A job as the queue holds it: run with the pool's closing flag.
type Job = Box<dyn FnOnce(&Arc<AtomicBool>) + Send>;

/// What the workers share with the pool.
struct Shared {
    jobs: Mutex<Receiver<Job>>,
    /// Set when the pool is dropped.
    closing: Arc<AtomicBool>,
    /// Jobs queued or running.
    busy: Mutex<usize>,
    /// Told when `busy` falls to 0.
    idle: Condvar,
}

/// A fixed few worker threads, named `flux-work-0` and on.
pub struct Pool {
    /// Dropped before `workers`, so that each worker's wait for a job
    /// ends and the joins return.
    queue: Sender<Job>,
    workers: Workers,
    shared: Arc<Shared>,
    wake: Wake,
}

/// The worker threads, joined when dropped.
struct Workers(Vec<JoinHandle<()>>);

impl Pool {
    /// A pool of `threads` workers, each of which calls `wake` after
    /// it sends an answer.
    ///
    /// # Errors
    ///
    /// A worker thread that could not be started. Those already started
    /// are joined before this returns.
    pub fn new(threads: NonZeroUsize, wake: Wake) -> io::Result<Self> {
        let (queue, jobs) = mpsc::channel();
        let shared = Arc::new(Shared {
            jobs: Mutex::new(jobs),
            closing: Arc::new(AtomicBool::new(false)),
            busy: Mutex::new(0),
            idle: Condvar::new(),
        });
        let mut pool = Self {
            queue,
            workers: Workers(Vec::new()),
            shared,
            wake,
        };
        for number in 0..threads.get() {
            let shared = Arc::clone(&pool.shared);
            let worker = thread::Builder::new()
                .name(format!("flux-work-{number}"))
                .spawn(move || work(&shared))?;
            pool.workers.0.push(worker);
        }
        Ok(pool)
    }

    /// Run `job` on a worker, with a `Cancel` that is set when `cancel`
    /// is or the pool closes, and send what it returns on `to`. Sent
    /// instead: `lost`, when `cancel` is set before the job starts, or
    /// when the job panics (logged). `wake` is called after each send.
    pub fn run<T: Send + 'static>(
        &self,
        cancel: &Cancel,
        to: &Sender<T>,
        lost: T,
        job: impl FnOnce(&Cancel) -> T + Send + 'static,
    ) {
        let cancel = cancel.clone();
        let to = to.clone();
        let wake = Arc::clone(&self.wake);
        let job: Job = Box::new(move |closing| {
            let cancel = cancel.within(closing);
            let answer = if cancel.is_cancelled() {
                lost
            } else {
                match panic::catch_unwind(AssertUnwindSafe(|| job(&cancel))) {
                    Ok(answer) => answer,
                    Err(panic) => {
                        log::error!("a job panicked: {}", said(&*panic));
                        lost
                    }
                }
            };
            if let Err(error) = to.send(answer) {
                log::debug!("an answer was sent after its receiver was dropped: {error}");
            }
            wake();
        });
        *lock(&self.shared.busy) += 1;
        if let Err(SendError(job)) = self.queue.send(job) {
            // The pool holds the queue's receiver: it cannot be gone.
            log::error!("the pool's queue is closed; the job is answered as lost");
            job(&Arc::new(AtomicBool::new(true)));
            self.shared.finished();
        }
    }

    /// Wait up to `limit` until no job is queued or running. True when
    /// none is.
    #[must_use]
    pub fn wait_idle(&self, limit: Duration) -> bool {
        let busy = lock(&self.shared.busy);
        match self
            .shared
            .idle
            .wait_timeout_while(busy, limit, |busy| *busy > 0)
        {
            Ok((_, waited)) => !waited.timed_out(),
            Err(poisoned) => {
                log::error!(
                    "the pool's count of jobs was held by a thread that panicked; it is not known to be idle"
                );
                drop(poisoned);
                self.shared.busy.clear_poison();
                false
            }
        }
    }
}

impl Shared {
    /// A job is done, or was dropped: one fewer is busy.
    fn finished(&self) {
        let mut busy = lock(&self.busy);
        if let Some(left) = busy.checked_sub(1) {
            *busy = left;
        } else {
            log::error!("the pool counted a job done that it did not count queued");
        }
        let idle = *busy == 0;
        drop(busy);
        if idle {
            self.idle.notify_all();
        }
    }
}

/// A worker: run each job as it comes, until the queue closes. Once
/// the pool is closing, a job is dropped unrun.
fn work(shared: &Shared) {
    loop {
        // The queue's lock is let go at the end of the statement,
        // before the job runs.
        let next = lock(&shared.jobs).recv();
        let job = match next {
            Ok(job) => job,
            // Closed and empty: the pool was dropped.
            Err(mpsc::RecvError) => break,
        };
        if shared.closing.load(Ordering::Acquire) {
            drop(job);
            log::debug!("a queued job was dropped unrun as the pool closed");
        } else {
            job(&shared.closing);
        }
        shared.finished();
    }
}

impl Drop for Pool {
    /// Cancel every job. The fields are dropped next, in order: the
    /// queue, so each worker's wait for a job ends, then the workers,
    /// which are joined.
    fn drop(&mut self) {
        self.shared.closing.store(true, Ordering::Release);
    }
}

impl Drop for Workers {
    fn drop(&mut self) {
        for worker in self.0.drain(..) {
            let name = worker.thread().name().map(str::to_owned);
            if let Err(panic) = worker.join() {
                log::error!("the pool's worker {name:?} panicked: {}", said(&*panic));
            }
        }
    }
}

impl fmt::Debug for Pool {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.debug_struct("Pool")
            .field("workers", &self.workers.0.len())
            .field("closing", &self.shared.closing.load(Ordering::Acquire))
            .finish_non_exhaustive()
    }
}

/// Take `mutex`. One that a thread panicked while holding is logged,
/// marked sound and taken: what it guards (a count, the queue's
/// receiver) is changed by no code that can panic half way.
fn lock<T>(mutex: &Mutex<T>) -> MutexGuard<'_, T> {
    loop {
        let poisoned = match mutex.lock() {
            Ok(guard) => return guard,
            Err(poisoned) => poisoned,
        };
        log::error!(
            "a lock of the pool's was held by a thread that panicked; it is taken as it is"
        );
        drop(poisoned);
        mutex.clear_poison();
    }
}

/// What a panic said, when it said it in words.
fn said(panic: &(dyn Any + Send)) -> &str {
    if let Some(text) = panic.downcast_ref::<&str>() {
        text
    } else if let Some(text) = panic.downcast_ref::<String>() {
        text
    } else {
        "(a value that is not text)"
    }
}

#[cfg(test)]
mod tests;
