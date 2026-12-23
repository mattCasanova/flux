use std::fmt;
use std::sync::Arc;
use std::sync::atomic::{AtomicBool, Ordering};

use crate::App;

// How another thread wakes the loop, the old Flux's `Wake` with one
// change: there every wake was an event of its own, so a program
// that wrote fast woke the loop once for each read. Here wakes are
// merged: however many are sent before the loop takes one, the loop
// is woken once.
#[derive(Clone)]
pub struct Waker {
    shared: Arc<Shared>,
}

struct Shared {
    waiting: AtomicBool,
    send: Box<dyn Fn() + Send + Sync>,
}

impl Waker {
    pub(crate) fn new<S>(send: S) -> Self
    where
        S: Fn() + Send + Sync + 'static,
    {
        Self {
            shared: Arc::new(Shared {
                waiting: AtomicBool::new(false),
                send: Box::new(send),
            }),
        }
    }

    // A wake the loop never takes (it has closed) leaves one waiting
    // for good, so every later one stops here and nothing is sent, or
    // said, twice.
    pub fn wake(&self) {
        if !self.shared.waiting.swap(true, Ordering::SeqCst) {
            (self.shared.send)();
        }
    }

    // None is waiting from before the app is called, not from after:
    // a wake sent while the app is at work may be for something the
    // app has already looked past, so it must wake the loop again.
    pub(crate) fn hand_to<A: App>(&self, app: &mut A) {
        self.taken();
        app.woken();
    }

    // The loop's, for each wake that reaches it, with an app to hand
    // it to or without: one left waiting would stop every later one.
    pub(crate) fn taken(&self) {
        self.shared.waiting.store(false, Ordering::SeqCst);
    }
}

impl fmt::Debug for Waker {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.debug_struct("Waker")
            .field("waiting", &self.shared.waiting)
            .finish_non_exhaustive()
    }
}

#[cfg(test)]
mod tests {
    use std::sync::Arc;
    use std::sync::atomic::{AtomicUsize, Ordering};
    use std::time::Instant;

    use flux_input::Input;
    use flux_keys::Action;
    use flux_math::PixelSize;

    use super::Waker;
    use crate::App;

    // A waker that counts what it sends to the loop, in place of
    // winit's proxy, which only a running loop gives.
    fn counted() -> (Waker, Arc<AtomicUsize>) {
        let sent = Arc::new(AtomicUsize::new(0));
        let count = Arc::clone(&sent);
        let waker = Waker::new(move || {
            count.fetch_add(1, Ordering::SeqCst);
        });
        (waker, sent)
    }

    // Counts how often it was woken, and each time does what a
    // thread with more to say might do meanwhile.
    struct Woken<M> {
        times: usize,
        meanwhile: M,
    }

    impl<M: FnMut()> App for Woken<M> {
        fn resized(&mut self, _size: PixelSize) {}

        fn input(&mut self, _input: Input) {}

        fn pick(&mut self, _action: Action) {}

        fn woken(&mut self) {
            self.times += 1;
            (self.meanwhile)();
        }

        fn draw(&mut self) {}

        fn before_sleep(&mut self) -> Option<Instant> {
            None
        }

        fn quitting(&self) -> bool {
            false
        }
    }

    const fn nothing() {}

    #[test]
    fn however_many_wakes_are_sent_before_the_loop_takes_one_it_is_woken_once() {
        let (waker, sent) = counted();
        let another = waker.clone();
        waker.wake();
        waker.wake();
        another.wake();
        assert_eq!(sent.load(Ordering::SeqCst), 1);
    }

    #[test]
    fn a_wake_sent_once_the_loop_has_taken_the_last_wakes_it_again() {
        let (waker, sent) = counted();
        let mut app = Woken {
            times: 0,
            meanwhile: nothing,
        };
        waker.wake();
        waker.hand_to(&mut app);
        assert_eq!(app.times, 1);
        waker.wake();
        waker.wake();
        assert_eq!(sent.load(Ordering::SeqCst), 2);
    }

    // On a build that waits until the app is done, this wake finds
    // one still waiting, sends nothing, and what it was for is never
    // looked at.
    #[test]
    fn a_wake_sent_while_the_app_handles_the_last_is_not_lost() {
        let (waker, sent) = counted();
        let from_another_thread = waker.clone();
        let mut app = Woken {
            times: 0,
            meanwhile: move || from_another_thread.wake(),
        };
        waker.wake();
        waker.hand_to(&mut app);
        assert_eq!(sent.load(Ordering::SeqCst), 2);
        waker.hand_to(&mut app);
        assert_eq!(app.times, 2);
        assert_eq!(sent.load(Ordering::SeqCst), 3, "and so on, one for one");
    }

    #[test]
    fn a_wake_taken_with_no_app_to_hand_it_to_lets_the_next_one_through() {
        let (waker, sent) = counted();
        waker.wake();
        waker.taken();
        waker.wake();
        assert_eq!(sent.load(Ordering::SeqCst), 2);
    }

    #[test]
    fn wakes_from_many_threads_at_once_wake_the_loop_once() {
        let (waker, sent) = counted();
        std::thread::scope(|threads| {
            for _ in 0..8_u8 {
                let waker = waker.clone();
                threads.spawn(move || waker.wake());
            }
        });
        assert_eq!(sent.load(Ordering::SeqCst), 1);
    }

    #[test]
    fn a_waker_says_whether_a_wake_is_waiting_and_nothing_of_how_it_sends() {
        let (waker, _sent) = counted();
        assert_eq!(format!("{waker:?}"), "Waker { waiting: false, .. }");
        waker.wake();
        assert_eq!(format!("{waker:?}"), "Waker { waiting: true, .. }");
    }
}
