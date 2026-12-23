use std::sync::atomic::{AtomicBool, AtomicUsize, Ordering};

// How much of one kind of send is on its way to a shell's program
// and not yet written, in bytes, and whether its being refused has
// been said. It says what is to be done and said; it queues, writes
// and logs nothing.
//
// A send is taken, whole, while less than `most` waits, and
// refused, whole, once that much or more does. So what waits is
// never more than `most` and one send, no send is ever cut, and
// one larger than `most` is still taken whenever the program is
// keeping up. A send's bytes wait until they are written, and stop
// waiting as they are: a large send half written counts for half.
//
// Whoever sends never waits here, so there is no lock: whether
// there is room and the taking of it are one step of one number,
// and two senders at once cannot both take the last of the room.
//
// Only the bytes are counted. What each send costs besides, its
// own allocation and its place in the queue, is not: many tiny
// sends cost several times their bytes. That is bounded too, as
// their number is, and it is not counted.
#[derive(Debug)]
pub(crate) struct Waiting {
    most: usize,
    bytes: AtomicUsize,
    // A refusal was said, and no send has been taken since with
    // less than half of `most` waiting.
    refusing: AtomicBool,
}

// What became of a send. Two of the four are to be said, once each
// for an episode of refusals: its first refusal, and the first
// send taken once less than half of the most waits. Between half
// and the most, sends are taken and refused with nothing said: a
// program that reads slowly sits at the most, where each send
// written lets one more in and the next is refused, and were that
// an episode each time it would be a warning for each send.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(crate) enum Room {
    Taken,
    TakenAgain,
    Refused,
    RefusedFirst,
}

impl Room {
    pub(crate) const fn taken(self) -> bool {
        matches!(self, Self::Taken | Self::TakenAgain)
    }
}

impl Waiting {
    pub(crate) const fn new(most: usize) -> Self {
        Self {
            most,
            bytes: AtomicUsize::new(0),
            refusing: AtomicBool::new(false),
        }
    }

    // A send of this many bytes asks to wait. If it is taken, they
    // wait from here on, until `written`.
    #[must_use]
    pub(crate) fn take(&self, count: usize) -> Room {
        let took = self
            .bytes
            .try_update(Ordering::SeqCst, Ordering::SeqCst, |waiting| {
                if waiting < self.most {
                    waiting.checked_add(count)
                } else {
                    None
                }
            });
        match took {
            Ok(before) if before < self.most.div_ceil(2) => {
                if self.refusing.swap(false, Ordering::SeqCst) {
                    Room::TakenAgain
                } else {
                    Room::Taken
                }
            }
            Ok(_) => Room::Taken,
            Err(_) => {
                if self.refusing.swap(true, Ordering::SeqCst) {
                    Room::Refused
                } else {
                    Room::RefusedFirst
                }
            }
        }
    }

    // This many bytes wait no longer: they were written, or never
    // will be.
    pub(crate) fn written(&self, count: usize) {
        self.bytes.fetch_sub(count, Ordering::SeqCst);
    }

    #[cfg(test)]
    pub(crate) fn bytes(&self) -> usize {
        self.bytes.load(Ordering::SeqCst)
    }
}

#[cfg(test)]
mod tests {
    use std::sync::{Arc, Barrier};
    use std::thread;

    use super::{Room, Waiting};

    #[test]
    fn a_send_is_taken_while_less_than_the_most_waits_whatever_its_own_size() {
        let waiting = Waiting::new(10);
        assert_eq!(waiting.take(9), Room::Taken);
        assert_eq!(waiting.take(500), Room::Taken, "one byte short of the most");
        assert_eq!(waiting.take(1), Room::RefusedFirst, "the most and more");
        waiting.written(500);
        assert_eq!(waiting.take(1), Room::Taken);
        assert_eq!(waiting.take(1), Room::Refused, "ten wait");
        assert_eq!(waiting.bytes(), 10);
    }

    // Each takes one byte at a time until it is refused, all at
    // once, and nothing is written: were the room looked at in one
    // step and taken in another, two could take its last byte. A
    // sender tries no more often than there is room in all, so
    // that with no bound at all they end, with too much taken.
    #[test]
    fn senders_at_once_take_the_room_there_is_and_not_a_byte_more() {
        const MOST: usize = 100_000;
        const SENDERS: usize = 8;
        let waiting = Arc::new(Waiting::new(MOST));
        let together = Arc::new(Barrier::new(SENDERS));
        let senders: Vec<_> = (0..SENDERS)
            .map(|_| {
                let (waiting, together) = (Arc::clone(&waiting), Arc::clone(&together));
                thread::spawn(move || {
                    together.wait();
                    for _ in 0..MOST {
                        if !waiting.take(1).taken() {
                            break;
                        }
                    }
                })
            })
            .collect();
        for sender in senders {
            sender.join().expect("a sender ends");
        }
        assert_eq!(waiting.bytes(), MOST);
    }

    // The most is ten, so half is five. A send taken with five or
    // more waiting ends no episode, and a refusal after it is not
    // said again.
    #[test]
    fn a_refusal_is_said_once_until_a_send_is_taken_with_less_than_half_the_most_waiting() {
        let waiting = Waiting::new(10);
        assert_eq!(waiting.take(10), Room::Taken, "none was refused yet");
        assert_eq!(waiting.take(1), Room::RefusedFirst);
        assert_eq!(waiting.take(1), Room::Refused);

        waiting.written(5);
        assert_eq!(waiting.take(5), Room::Taken, "five wait: half, not less");
        assert_eq!(waiting.take(1), Room::Refused, "the same episode");

        waiting.written(6);
        assert_eq!(waiting.take(6), Room::TakenAgain, "four wait");
        assert_eq!(waiting.take(1), Room::RefusedFirst, "a new episode");

        waiting.written(10);
        assert_eq!(waiting.take(1), Room::TakenAgain, "none wait");
        assert_eq!(waiting.take(1), Room::Taken, "said once");
    }

    // Half of one is less than one: with nothing waiting the
    // episode ends, as it must be able to at any most.
    #[test]
    fn an_episode_ends_at_a_most_of_one_byte_too() {
        let waiting = Waiting::new(1);
        assert_eq!(waiting.take(1), Room::Taken);
        assert_eq!(waiting.take(1), Room::RefusedFirst);
        waiting.written(1);
        assert_eq!(waiting.take(1), Room::TakenAgain);
    }
}
