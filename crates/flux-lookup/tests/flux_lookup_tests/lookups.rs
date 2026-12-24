use std::sync::Mutex;
use std::sync::mpsc::{Receiver, RecvTimeoutError, Sender, TryRecvError, channel};
use std::time::{Duration, Instant};

use flux_lookup::LookupWorker;
use flux_testlog::logged;
use log::Level;

use crate::helpers::DEADLINE;

// Each question holds its thread up, as a dead disk would, until the test lets
// one go.
struct HeldUp {
    worker: LookupWorker<u64>,
    is_at: Receiver<u64>,
    let_go: Sender<()>,
    start: Instant,
}

impl HeldUp {
    fn new() -> Self {
        let (at, is_at) = channel();
        let (let_go, waits) = channel();
        let waits = Mutex::new(waits);
        let worker = LookupWorker::start(move |number| {
            // Once the test has ended nobody hears, or lets it go.
            let _heard = at.send(number);
            let _let_go = waits.lock().expect("no test panics with it").recv();
        });
        Self {
            worker,
            is_at,
            let_go,
            start: Instant::now(),
        }
    }

    // So many milliseconds after the start.
    fn asks(&mut self, number: u64, after: u64) {
        let now = self.start + Duration::from_millis(after);
        self.worker.ask(number, now);
    }

    fn is_at(&self, number: u64) {
        assert_eq!(self.is_at.recv_timeout(DEADLINE), Ok(number));
    }

    fn lets_one_go(&self) {
        self.let_go.send(()).expect("a thread waits");
    }
}

#[test]
fn of_the_questions_that_wait_only_the_newest_is_looked_up() {
    let mut held = HeldUp::new();
    held.asks(1, 0);
    held.is_at(1);
    for number in 2..=4 {
        held.asks(number, 0);
    }
    held.lets_one_go();
    held.is_at(4);
    // It ends with nobody left to ask, and that waits for no answer.
    drop(held.worker);
    held.let_go.send(()).expect("the thread waits");
    assert_eq!(
        held.is_at.recv_timeout(DEADLINE),
        Err(RecvTimeoutError::Disconnected)
    );
}

#[test]
fn a_question_that_finds_every_thread_held_up_is_given_another_up_to_four() {
    let mut held = HeldUp::new();
    let ((), lines) = logged(|| {
        held.asks(1, 0);
        held.is_at(1);
        for (number, after) in [(2, 300), (3, 600), (4, 900)] {
            held.asks(number, after);
            held.is_at(number);
        }
        for (number, after) in [(5, 1200), (6, 1500), (7, 1800)] {
            held.asks(number, after);
        }
        assert_eq!(held.is_at.try_recv(), Err(TryRecvError::Empty));
        held.lets_one_go();
        held.is_at(7);
    });
    let warnings = [
        "a folder does not answer, and others are looked at on another thread (said once)",
        "too many folders do not answer: none is looked at until one does (said once)",
    ];
    assert_eq!(
        lines,
        warnings.map(|line| (Level::Warn, line.to_owned())).to_vec()
    );
}

#[test]
fn one_asked_again_is_left_to_the_thread_that_is_at_it() {
    let mut held = HeldUp::new();
    let ((), lines) = logged(|| {
        held.asks(1, 0);
        held.is_at(1);
        held.asks(1, 5_000);
        held.asks(1, 9_000);
        held.lets_one_go();
        held.asks(2, 299);
        held.is_at(2);
    });
    assert_eq!(lines, [], "it is given no other thread");
}

#[test]
fn one_asked_again_that_still_waits_is_given_a_thread_once_the_rest_are_late() {
    let mut held = HeldUp::new();
    let ((), lines) = logged(|| {
        held.asks(1, 0);
        held.is_at(1);
        held.asks(2, 100);
        held.asks(2, 299);
        assert_eq!(held.is_at.try_recv(), Err(TryRecvError::Empty));
        held.asks(2, 300);
        held.is_at(2);
    });
    assert_eq!(lines.len(), 1, "{lines:?}");
}
