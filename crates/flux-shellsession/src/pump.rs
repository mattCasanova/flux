use std::io::{self, Read};
use std::ops::ControlFlow;
use std::sync::{Arc, Condvar, Mutex, MutexGuard};
use std::time::Duration;
use std::{hint, thread};

use crate::constants::{LOOKS_FOR_MORE, MOST_PUMPED, PUMP_THREAD, STEP_BYTES};
use crate::reader::Waits;

// A PTY read by a thread that does nothing else, and what it read
// kept here for the reader to take.
//
// A Mac hands over what a program writes a kilobyte at a time, and
// the program waits for each to be taken before it writes the next.
// While whoever took one works on it for more than two millionths
// of a second, the program is made to wait in a way that costs as much again
// to end. The reader feeds the terminal a kilobyte in about
// that long, so it did that to the program over and over: 25 MB
// of long lines took 124 ms, where the PTY alone hands them over in
// 45. Taken here by a thread that only takes, the program never
// waits on the terminal: 71 ms, and short lines 98 ms to 75.
//
// No more than `MOST_PUMPED` waits: past that the PTY is read no
// further until the reader has taken some, and the program waits as
// it did. Once the reader is gone the PTY is still read to its end
// and nothing is kept, as a Mac's program cannot finish ending
// while its PTY holds what nobody reads.
pub(crate) struct Pumped {
    between: Arc<Between>,
}

#[derive(Default)]
struct Between {
    waiting: Mutex<Waiting>,
    more: Condvar,
    room: Condvar,
}

#[derive(Default)]
struct Waiting {
    bytes: Vec<u8>,
    // How much of `bytes` the reader has taken: they are dropped
    // some takes later (`give`), and not moved down at each.
    taken: usize,
    ended: bool,
    failed: Option<io::Error>,
    reader_gone: bool,
}

impl Waiting {
    const fn left(&self) -> usize {
        self.bytes.len() - self.taken
    }

    // As much of what waits as `buf` has room for, and how much.
    fn give(&mut self, buf: &mut [u8]) -> usize {
        let count = self.left().min(buf.len());
        if let (Some(to), Some(bytes)) = (
            buf.get_mut(..count),
            self.bytes.get(self.taken..self.taken + count),
        ) {
            to.copy_from_slice(bytes);
        }
        self.taken += count;
        // What was taken is dropped once all of it is, or once it is
        // as much as may wait: a reader that never catches up would
        // else leave every byte of a flood here behind it.
        if self.left() == 0 || self.taken >= MOST_PUMPED {
            self.bytes.drain(..self.taken);
            self.taken = 0;
        }
        count
    }
}

impl Pumped {
    pub(crate) fn start<R>(pty: R) -> io::Result<Self>
    where
        R: Read + Send + 'static,
    {
        let between = Arc::new(Between::default());
        let theirs = Arc::clone(&between);
        thread::Builder::new()
            .name(PUMP_THREAD.to_owned())
            .spawn(move || pump(pty, &theirs))?;
        Ok(Self { between })
    }

    // None only where there is a limit and it passed. A wait that
    // wakes with nothing there starts again with the whole limit:
    // whoever asks counts its own time.
    fn taken(&self, buf: &mut [u8], limit: Option<Duration>) -> io::Result<Option<usize>> {
        let mut looked = 0_u32;
        loop {
            // A program that writes without a stop has more here
            // within microseconds, and to wait for it and be woken
            // costs the pump a call to the system at every read.
            let may_wait = looked >= LOOKS_FOR_MORE;
            looked += 1;
            let now = self.between.waiting.lock().map_err(poisoned);
            let next = self.next(now?, buf, limit, may_wait)?;
            if let ControlFlow::Break(taken) = next {
                return Ok(taken);
            }
            hint::spin_loop();
        }
    }

    fn next(
        &self,
        mut waiting: MutexGuard<'_, Waiting>,
        buf: &mut [u8],
        limit: Option<Duration>,
        may_wait: bool,
    ) -> io::Result<ControlFlow<Option<usize>>> {
        if waiting.left() > 0 {
            let count = waiting.give(buf);
            drop(waiting);
            self.between.room.notify_one();
            return Ok(ControlFlow::Break(Some(count)));
        }
        if waiting.ended {
            return waiting
                .failed
                .take()
                .map_or(Ok(ControlFlow::Break(Some(0))), Err);
        }
        if !may_wait {
            return Ok(ControlFlow::Continue(()));
        }
        let Some(limit) = limit else {
            drop(self.between.more.wait(waiting).map_err(poisoned)?);
            return Ok(ControlFlow::Continue(()));
        };
        let (after, waited) = self
            .between
            .more
            .wait_timeout(waiting, limit)
            .map_err(poisoned)?;
        Ok(if waited.timed_out() && after.left() == 0 && !after.ended {
            ControlFlow::Break(None)
        } else {
            ControlFlow::Continue(())
        })
    }
}

impl Read for Pumped {
    fn read(&mut self, buf: &mut [u8]) -> io::Result<usize> {
        self.taken(buf, None)?
            .ok_or_else(|| io::Error::other("a take with no limit gave up waiting"))
    }
}

impl Waits for Pumped {
    fn read_within(&mut self, buf: &mut [u8], limit: Duration) -> io::Result<Option<usize>> {
        self.taken(buf, Some(limit))
    }
}

impl Drop for Pumped {
    fn drop(&mut self) {
        if let Ok(mut waiting) = self.between.waiting.lock() {
            waiting.reader_gone = true;
        }
        self.between.room.notify_one();
    }
}

fn poisoned<T>(_: T) -> io::Error {
    io::Error::other("what the pump read is behind a poisoned lock")
}

// The pump's thread, from its start to the end of what the program
// writes or a read that fails.
fn pump<R: Read>(mut pty: R, between: &Between) {
    let mut step = vec![0; STEP_BYTES];
    loop {
        let read = pty.read(&mut step);
        let Ok(waiting) = between.waiting.lock() else {
            log::error!("a shell's PTY is read no more: its pump's lock is poisoned");
            return;
        };
        let Some(mut waiting) = with_room(waiting, between) else {
            log::error!("a shell's PTY is read no more: its pump's lock is poisoned");
            return;
        };
        match read {
            Ok(0) => waiting.ended = true,
            Ok(_) if waiting.reader_gone => {}
            Ok(count) => {
                if let Some(bytes) = step.get(..count) {
                    waiting.bytes.extend_from_slice(bytes);
                } else {
                    waiting.failed = Some(io::Error::other(format!(
                        "a read said {count} bytes into room for {STEP_BYTES}"
                    )));
                    waiting.ended = true;
                }
            }
            Err(error) if error.kind() == io::ErrorKind::Interrupted => {}
            Err(error) => {
                waiting.failed = Some(error);
                waiting.ended = true;
            }
        }
        let ended = waiting.ended;
        drop(waiting);
        between.more.notify_one();
        if ended {
            return;
        }
    }
}

// The lock again once there is room for what was read, or the
// reader is gone and room no longer matters. None where the lock is
// poisoned.
fn with_room<'a>(
    mut waiting: MutexGuard<'a, Waiting>,
    between: &Between,
) -> Option<MutexGuard<'a, Waiting>> {
    while waiting.left() >= MOST_PUMPED && !waiting.reader_gone {
        waiting = between.room.wait(waiting).ok()?;
    }
    Some(waiting)
}

#[cfg(test)]
mod tests {
    use std::io::{self, Read};
    use std::sync::Arc;
    use std::sync::atomic::{AtomicUsize, Ordering};
    use std::sync::mpsc::{Receiver, channel};
    use std::thread;
    use std::time::{Duration, Instant};

    use super::Pumped;
    use crate::constants::{MOST_PUMPED, STEP_BYTES};
    use crate::reader::Waits as _;

    // Reads what is sent to it, a send a read, and fails or ends as
    // it is told to.
    struct Sent(Receiver<io::Result<Vec<u8>>>);

    impl Read for Sent {
        fn read(&mut self, buf: &mut [u8]) -> io::Result<usize> {
            match self.0.recv() {
                Ok(Ok(bytes)) => {
                    buf[..bytes.len()].copy_from_slice(&bytes);
                    Ok(bytes.len())
                }
                Ok(Err(error)) => Err(error),
                Err(_) => Ok(0),
            }
        }
    }

    // So many bytes, as fast as they are read, and how many have been.
    struct Flood {
        left: usize,
        read: Arc<AtomicUsize>,
    }

    impl Read for Flood {
        fn read(&mut self, buf: &mut [u8]) -> io::Result<usize> {
            let count = self.left.min(buf.len()).min(1_024);
            self.left -= count;
            self.read.fetch_add(count, Ordering::SeqCst);
            Ok(count)
        }
    }

    fn all_of(pumped: &mut Pumped) -> Vec<u8> {
        let (mut all, mut step) = (Vec::new(), vec![0; STEP_BYTES]);
        loop {
            match pumped.read(&mut step).expect("no read failed") {
                0 => return all,
                count => all.extend_from_slice(&step[..count]),
            }
            assert!(
                all.len() <= MOST_PUMPED,
                "more was taken than was ever read"
            );
        }
    }

    // A reader slower than the pump, which never takes all that
    // waits: what it has taken is not kept behind it.
    #[test]
    fn what_a_slow_reader_has_taken_is_not_kept() {
        let whole = 32 * MOST_PUMPED;
        let read = Arc::new(AtomicUsize::new(0));
        let mut pumped = Pumped::start(Flood {
            left: whole,
            read: Arc::clone(&read),
        })
        .expect("a thread");
        let mut step = vec![0; 4_096];
        let (mut taken, mut most_kept) = (0, 0);
        while taken < whole {
            let count = pumped.read(&mut step).expect("no failure");
            assert!(count > 0, "the end came after {taken} bytes of {whole}");
            taken += count;
            let kept = pumped.between.waiting.lock().expect("no panic").bytes.len();
            most_kept = most_kept.max(kept);
        }
        assert!(
            most_kept <= 2 * MOST_PUMPED + STEP_BYTES,
            "{most_kept} bytes were kept"
        );
    }

    #[test]
    fn what_is_read_comes_in_its_order_and_then_the_end() {
        let (tell, told) = channel();
        let mut pumped = Pumped::start(Sent(told)).expect("a thread");
        let mut written = Vec::new();
        for nth in 0_u8..200 {
            let bytes = vec![nth; usize::from(nth) * 7 + 1];
            written.extend_from_slice(&bytes);
            tell.send(Ok(bytes)).expect("the pump reads");
        }
        drop(tell);
        assert_eq!(all_of(&mut pumped), written);
        assert_eq!(pumped.read(&mut [0; 8]).expect("the end again"), 0);
    }

    #[test]
    fn a_read_that_fails_is_said_after_what_was_read_before_it() {
        let (tell, told) = channel();
        let mut pumped = Pumped::start(Sent(told)).expect("a thread");
        tell.send(Ok(b"before".to_vec())).expect("the pump reads");
        tell.send(Err(io::Error::other("the PTY is gone")))
            .expect("the pump reads");
        let mut step = [0; 64];
        let mut before = Vec::new();
        let failed = loop {
            match pumped.read(&mut step) {
                Ok(0) => panic!("the end was said, and no failure"),
                Ok(count) => before.extend_from_slice(&step[..count]),
                Err(error) => break error,
            }
            assert!(before.len() <= 6, "more was taken than was read");
        };
        assert_eq!(before, b"before");
        assert_eq!(failed.to_string(), "the PTY is gone");
    }

    #[test]
    fn a_take_with_a_limit_gives_up_where_nothing_comes_and_takes_what_does() {
        let (tell, told) = channel();
        let mut pumped = Pumped::start(Sent(told)).expect("a thread");
        let mut step = [0; 64];
        let short = Duration::from_millis(20);
        assert_eq!(
            pumped.read_within(&mut step, short).expect("no failure"),
            None
        );
        tell.send(Ok(b"late".to_vec())).expect("the pump reads");
        let long = Duration::from_secs(30);
        assert_eq!(
            pumped.read_within(&mut step, long).expect("no failure"),
            Some(4)
        );
        assert_eq!(&step[..4], b"late");
    }

    #[test]
    fn no_more_waits_than_may_and_a_reader_gone_leaves_the_rest_read() {
        let whole = 8 * MOST_PUMPED;
        let read = Arc::new(AtomicUsize::new(0));
        let mut pumped = Pumped::start(Flood {
            left: whole,
            read: Arc::clone(&read),
        })
        .expect("a thread");
        thread::sleep(Duration::from_millis(100));
        let held = read.load(Ordering::SeqCst);
        assert!(held <= MOST_PUMPED + STEP_BYTES, "{held} bytes were read");
        let mut step = vec![0; STEP_BYTES];
        assert_eq!(pumped.read(&mut step).expect("no failure"), STEP_BYTES);
        drop(pumped);
        let began = Instant::now();
        while read.load(Ordering::SeqCst) < whole {
            assert!(
                began.elapsed() < Duration::from_secs(30),
                "the rest was never read"
            );
            thread::sleep(Duration::from_millis(5));
        }
    }
}
