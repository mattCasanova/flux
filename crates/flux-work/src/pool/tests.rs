//! The pool, with jobs that wait on a channel the test holds: no test
//! sleeps, and each wait has a bound a loaded machine meets.

use std::num::NonZeroUsize;
use std::sync::Arc;
use std::sync::mpsc::{self, Receiver, Sender, TryRecvError};
use std::time::Duration;

use super::{Pool, Wake, said};
use crate::{Cancel, Stopwatch};

/// How long a test waits for what must come: room for a busy machine.
const ROOM: Duration = Duration::from_secs(30);

/// A pool of `threads` workers, and the wakes it calls, one message
/// each.
fn pool(threads: usize) -> (Pool, Receiver<()>) {
    let (signal, wakes) = mpsc::channel();
    let wake: Wake = Arc::new(move || signal.send(()).unwrap());
    let pool = Pool::new(NonZeroUsize::new(threads).unwrap(), wake).unwrap();
    (pool, wakes)
}

/// A job held until the test lets it go: it says it has started,
/// waits for `go`, then answers `answer` (or 0 if never let go).
struct Held {
    started: Receiver<()>,
    go: Sender<()>,
}

fn held(answer: u32) -> (Held, impl FnOnce(&Cancel) -> u32 + Send + 'static) {
    let (started_tx, started) = mpsc::channel();
    let (go, go_rx) = mpsc::channel::<()>();
    let job = move |_: &Cancel| {
        started_tx.send(()).unwrap();
        match go_rx.recv_timeout(ROOM) {
            Ok(()) => answer,
            Err(_) => 0,
        }
    };
    (Held { started, go }, job)
}

impl Held {
    fn wait_started(&self) {
        self.started.recv_timeout(ROOM).unwrap();
    }

    fn release(&self) {
        self.go.send(()).unwrap();
    }
}

fn count(wakes: &Receiver<()>) -> usize {
    wakes.try_iter().count()
}

#[test]
fn each_answer_comes_back_once_and_wakes_once() {
    let (pool, wakes) = pool(2);
    let (to, answers) = mpsc::channel();
    for answer in 1..=3_u32 {
        pool.run(&Cancel::default(), &to, 0, move |_| answer);
    }
    assert!(pool.wait_idle(ROOM));
    let mut got: Vec<u32> = answers.try_iter().collect();
    got.sort_unstable();
    assert_eq!((got, count(&wakes)), (vec![1, 2, 3], 3));
}

/// Both workers held, a third job queued and cancelled: once let go,
/// it answers `lost` and never runs.
#[test]
fn a_job_cancelled_before_it_starts_never_runs() {
    let (pool, wakes) = pool(2);
    let (to, answers) = mpsc::channel();
    let (first, job) = held(1);
    pool.run(&Cancel::default(), &to, 0, job);
    let (second, job) = held(2);
    pool.run(&Cancel::default(), &to, 0, job);
    first.wait_started();
    second.wait_started();
    let cancel = Cancel::default();
    let (ran, did_run) = mpsc::channel();
    pool.run(&cancel, &to, 99, move |_| {
        ran.send(()).unwrap();
        3
    });
    cancel.cancel();
    first.release();
    second.release();
    assert!(pool.wait_idle(ROOM));
    let mut got: Vec<u32> = answers.try_iter().collect();
    got.sort_unstable();
    assert_eq!((got, count(&wakes)), (vec![1, 2, 99], 3));
    assert_eq!(
        did_run.try_recv(),
        Err(TryRecvError::Disconnected),
        "it ran"
    );
}

/// A job whose `Cancel` is set while it runs still answers, with what
/// it has: here, that it saw the cancel.
#[test]
fn a_job_cancelled_while_it_runs_still_answers() {
    let (pool, wakes) = pool(1);
    let (to, answers) = mpsc::channel();
    let cancel = Cancel::default();
    let (hold, wait) = held(0);
    pool.run(&cancel, &to, "lost", move |cancel| {
        wait(cancel);
        if cancel.is_cancelled() {
            "saw the cancel"
        } else {
            "ran on"
        }
    });
    hold.wait_started();
    cancel.cancel();
    hold.release();
    assert!(pool.wait_idle(ROOM));
    let got: Vec<&str> = answers.try_iter().collect();
    assert_eq!((got, count(&wakes)), (vec!["saw the cancel"], 1));
}

/// One worker: a job that panics is answered `lost`, and the worker
/// goes on to the next job. (The pool logs the panic at error on the
/// worker's thread, where the test's log reader cannot see it.)
#[test]
fn a_job_that_panics_is_answered_and_its_worker_lives() {
    let (pool, wakes) = pool(1);
    let (to, answers) = mpsc::channel();
    pool.run(&Cancel::default(), &to, "lost", |_| panic!("a test job"));
    pool.run(&Cancel::default(), &to, "lost", |_| "second");
    assert!(pool.wait_idle(ROOM));
    let got: Vec<&str> = answers.try_iter().collect();
    assert_eq!((got, count(&wakes)), (vec!["lost", "second"], 2));
}

/// One worker: dropping the pool sets the running job's `Cancel`,
/// waits for it to return, and drops the job queued behind it unrun.
#[test]
fn dropping_the_pool_cancels_the_running_job_and_drops_the_queued() {
    let (pool, _wakes) = pool(1);
    let (to, answers) = mpsc::channel();
    let (started_tx, started) = mpsc::channel();
    pool.run(&Cancel::default(), &to, "lost", move |cancel| {
        started_tx.send(()).unwrap();
        let watch = Stopwatch::start();
        while !cancel.is_cancelled() && !watch.past(ROOM) {
            std::thread::yield_now();
        }
        if cancel.is_cancelled() {
            "cancelled"
        } else {
            "never cancelled"
        }
    });
    let (ran, did_run) = mpsc::channel();
    pool.run(&Cancel::default(), &to, "lost", move |_| {
        ran.send(()).unwrap();
        "queued"
    });
    started.recv_timeout(ROOM).unwrap();
    drop(pool);
    let got: Vec<&str> = answers.try_iter().collect();
    assert_eq!(got, ["cancelled"]);
    assert_eq!(
        did_run.try_recv(),
        Err(TryRecvError::Disconnected),
        "it ran"
    );
}

#[test]
fn wait_idle_is_false_while_a_job_runs() {
    let (pool, _wakes) = pool(1);
    let (to, _answers) = mpsc::channel();
    let (hold, job) = held(1);
    pool.run(&Cancel::default(), &to, 0, job);
    hold.wait_started();
    assert!(!pool.wait_idle(Duration::from_millis(10)));
    hold.release();
    assert!(pool.wait_idle(ROOM));
}

/// Two jobs held at once are on two workers, each named.
#[test]
fn the_workers_are_named() {
    let (pool, _wakes) = pool(2);
    let (to, names) = mpsc::channel();
    let mut holds = Vec::new();
    for _ in 0..2 {
        let (hold, wait) = held(0);
        pool.run(&Cancel::default(), &to, String::new(), move |cancel| {
            let name = std::thread::current().name().unwrap().to_owned();
            wait(cancel);
            name
        });
        holds.push(hold);
    }
    for hold in &holds {
        hold.wait_started();
    }
    for hold in &holds {
        hold.release();
    }
    assert!(pool.wait_idle(ROOM));
    let mut got: Vec<String> = names.try_iter().collect();
    got.sort();
    assert_eq!(got, ["flux-work-0", "flux-work-1"]);
    assert_eq!(
        format!("{pool:?}"),
        "Pool { workers: 2, closing: false, .. }"
    );
}

/// What a panic said is read whether it said it in a literal or in a
/// string it made; anything else is said not to be text.
#[test]
fn what_a_panic_said_is_read() {
    let panics: [Box<dyn FnOnce() + std::panic::UnwindSafe>; 3] = [
        Box::new(|| panic!("in a literal")),
        Box::new(|| panic!("in a string {}", 2)),
        Box::new(|| std::panic::panic_any(3)),
    ];
    let read: Vec<String> = panics
        .into_iter()
        .map(|run| said(&*std::panic::catch_unwind(run).unwrap_err()).to_owned())
        .collect();
    assert_eq!(
        read,
        [
            "in a literal",
            "in a string 2",
            "(a value that is not text)"
        ]
    );
}
