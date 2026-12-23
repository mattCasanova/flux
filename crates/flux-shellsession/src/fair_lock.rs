use std::sync::{Mutex, MutexGuard, PoisonError};

use thiserror::Error;

// A lock that is handed over fairly: whoever waits for it has it as
// soon as whoever holds it lets go, however quickly the holder asks
// again. `Mutex` alone makes no such promise: a thread that lets go
// and asks again at once may take it back, over and over, while
// another waits. Here that is the reader, with bytes always
// waiting, against the thread that draws.
//
// Everyone takes `turn` first and lets it go only once they hold the
// value. So a thread that waits for the value holds the turn while
// it waits, and the holder, coming round again, stops at the turn:
// it cannot ask for the value until the waiter has it. With two
// threads, the waiter waits for one hold at most.
#[derive(Debug)]
pub(crate) struct FairLock<T> {
    turn: Mutex<()>,
    value: Mutex<T>,
}

// A thread panicked while it held the lock, and what it guarded may
// be half-changed: nobody is handed it again.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Error)]
#[error("a thread stopped while it held the shell's lock")]
pub(crate) struct Poisoned;

impl<T> FairLock<T> {
    pub(crate) const fn new(value: T) -> Self {
        Self {
            turn: Mutex::new(()),
            value: Mutex::new(value),
        }
    }

    pub(crate) fn lock(&self) -> Result<MutexGuard<'_, T>, Poisoned> {
        self.lock_and(|| ())
    }

    // `with_the_turn` is run once the turn is held and before the
    // value is asked for: where a test counts from.
    fn lock_and<N: FnOnce()>(&self, with_the_turn: N) -> Result<MutexGuard<'_, T>, Poisoned> {
        let turn = self.turn.lock().map_err(poisoned)?;
        with_the_turn();
        let value = self.value.lock().map_err(poisoned)?;
        drop(turn);
        Ok(value)
    }
}

fn poisoned<G>(_: PoisonError<G>) -> Poisoned {
    Poisoned
}

#[cfg(test)]
mod tests {
    use std::hint::black_box;
    use std::sync::Arc;
    use std::sync::atomic::{AtomicBool, AtomicU64, Ordering};
    use std::thread;

    use super::{FairLock, Poisoned};

    const TRIES: u32 = 5_000;

    // Long enough that the other thread mostly comes while the lock
    // is held, and bounded, as a step of the reader is.
    fn one_step() {
        for turn in 0..2_000_u32 {
            black_box(turn);
        }
    }

    const NOBODY_WAITS: u64 = u64::MAX;
    const GIVES_UP_AFTER: u64 = 200;

    // One thread takes the lock, does a step and lets go, round and
    // round with no pause, as the reader does under a flood. The
    // other asks for the lock while a step is under way, again and
    // again. Counted in the holder's steps and not in time: from the
    // moment the asker has the turn, the holder begins one more step
    // at most before the asker has the lock.
    //
    // On a build with no turn the holder takes the lock back for as
    // long as it likes while the asker waits: seen on a Mac, where
    // the asker was still waiting two minutes on. So that such a
    // build fails this test and does not hang it, the holder stops
    // once it has begun 200 steps past the asker's asking.
    #[test]
    fn whoever_waits_has_the_lock_after_one_step_of_the_holder_at_most() {
        let lock = Arc::new(FairLock::new(()));
        let steps = Arc::new(AtomicU64::new(0));
        let asked_at = Arc::new(AtomicU64::new(NOBODY_WAITS));
        let done = Arc::new(AtomicBool::new(false));
        let holder = thread::spawn({
            let (lock, steps) = (Arc::clone(&lock), Arc::clone(&steps));
            let (asked_at, done) = (Arc::clone(&asked_at), Arc::clone(&done));
            move || {
                while !done.load(Ordering::SeqCst) {
                    let held = lock.lock().expect("no thread panics here");
                    let begun = steps.fetch_add(1, Ordering::SeqCst) + 1;
                    let asked = asked_at.load(Ordering::SeqCst);
                    if begun > asked.saturating_add(GIVES_UP_AFTER) {
                        return;
                    }
                    one_step();
                    drop(held);
                }
            }
        });

        let mut most = 0;
        let mut found_it_held = 0_u32;
        let mut last_seen = 0;
        for _ in 0..TRIES {
            // Until the holder is in a step the asker has not seen.
            while steps.load(Ordering::SeqCst) == last_seen {
                thread::yield_now();
            }
            let mut before = 0;
            let held = lock
                .lock_and(|| {
                    before = steps.load(Ordering::SeqCst);
                    asked_at.store(before, Ordering::SeqCst);
                    found_it_held += u32::from(lock.value.try_lock().is_err());
                })
                .expect("no thread panics here");
            asked_at.store(NOBODY_WAITS, Ordering::SeqCst);
            last_seen = steps.load(Ordering::SeqCst);
            drop(held);
            most = most.max(last_seen - before);
            if most > 1 {
                break;
            }
        }
        done.store(true, Ordering::SeqCst);
        holder.join().expect("the holder ends");

        assert!(
            most <= 1,
            "the holder began {most} steps while the other thread waited with the turn"
        );
        // Else the two seldom met, and the count above says little.
        assert!(
            found_it_held >= TRIES / 10,
            "the lock was held at only {found_it_held} of {TRIES} tries"
        );
        eprintln!(
            "the lock was held at {found_it_held} of {TRIES} tries; the holder began {most} step at most while the other waited"
        );
    }

    #[test]
    fn the_value_is_handed_over_whole_between_threads() {
        let lock = Arc::new(FairLock::new(0_u32));
        let adders: Vec<_> = (0..4_u32)
            .map(|_| {
                let lock = Arc::clone(&lock);
                thread::spawn(move || {
                    for _ in 0..1_000_u32 {
                        *lock.lock().expect("no thread panics here") += 1;
                    }
                })
            })
            .collect();
        for adder in adders {
            adder.join().expect("an adder ends");
        }
        assert_eq!(*lock.lock().expect("no thread panics here"), 4_000);
    }

    #[test]
    fn a_lock_whose_holder_panicked_is_handed_to_nobody_again() {
        let lock = Arc::new(FairLock::new(0_u32));
        let panicked = thread::spawn({
            let lock = Arc::clone(&lock);
            move || {
                let _held = lock.lock().expect("the first to ask");
                panic!("a panic while the lock is held, on purpose");
            }
        })
        .join();
        assert!(panicked.is_err());
        assert_eq!(lock.lock().map(|held| *held), Err(Poisoned));
        assert_eq!(lock.lock().map(|held| *held), Err(Poisoned));
    }
}
