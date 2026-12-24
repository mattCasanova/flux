use std::collections::VecDeque;
use std::sync::{Condvar, Mutex, PoisonError};

// What a thread is yet to look up, in the order it is to. Whoever asks says
// which of those that wait a new one takes the place of, so that what waits
// is bounded however long the thread is held up; and the thread may take some
// of them before their turn.
//
// The lock is held to put a question in or take one out, and never while one
// is looked up. A panic with it held leaves all unanswered from then on, and
// nothing else.
#[derive(Debug)]
pub struct Questions<Asked> {
    waiting: Mutex<Waiting<Asked>>,
    asked: Condvar,
}

#[derive(Debug)]
struct Waiting<Asked> {
    questions: VecDeque<Asked>,
    // Nobody is left to ask.
    closed: bool,
}

impl<Asked> Default for Questions<Asked> {
    fn default() -> Self {
        Self {
            waiting: Mutex::new(Waiting {
                questions: VecDeque::new(),
                closed: false,
            }),
            asked: Condvar::new(),
        }
    }
}

impl<Asked> Questions<Asked> {
    // `change` is handed all that wait, the next to be taken first.
    pub fn change<C>(&self, change: C)
    where
        C: FnOnce(&mut VecDeque<Asked>),
    {
        if let Some(mut waiting) = whole(self.waiting.lock()) {
            change(&mut waiting.questions);
            drop(waiting);
            self.asked.notify_one();
        }
    }

    // Waits for one. None once closed, and with nothing left to do.
    pub fn next(&self) -> Option<Asked> {
        let waiting = whole(self.waiting.lock())?;
        let is_idle = |left: &mut Waiting<Asked>| left.questions.is_empty() && !left.closed;
        let mut ready = whole(self.asked.wait_while(waiting, is_idle))?;
        ready.questions.pop_front()
    }

    // No more will be asked. Of what waits, only what is still to be done
    // with nobody left to be told of it is.
    pub fn close<K>(&self, is_still_to_be_done: K)
    where
        K: FnMut(&Asked) -> bool,
    {
        if let Some(mut waiting) = whole(self.waiting.lock()) {
            waiting.questions.retain(is_still_to_be_done);
            waiting.closed = true;
            drop(waiting);
            // There may be several threads that wait.
            self.asked.notify_all();
        }
    }
}

pub(crate) fn whole<Guard>(locked: Result<Guard, PoisonError<Guard>>) -> Option<Guard> {
    if locked.is_err() {
        log::error!("a panic left what is to be looked up half-changed: none of it is any more");
    }
    locked.ok()
}
