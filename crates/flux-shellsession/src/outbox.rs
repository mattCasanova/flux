use std::io::{self, Write};
use std::sync::Arc;
use std::sync::atomic::{AtomicBool, Ordering};
use std::sync::mpsc::{Receiver, Sender, channel};
use std::thread;

use crate::constants::WRITER_THREAD;
use crate::waiting::{Room, Waiting};

// What is on its way to the program: what is typed, and what the
// screen answers it (where the cursor is, a mode's state). Whoever
// sends never waits: a write to a PTY waits while the program is
// not reading, so a thread of its own does the writing. Were the
// reader to write its answers itself, a program that asks and does
// not read would stop the reader, and with it the program.
//
// Both kinds go through the one queue, so all of it is written in
// the order it was sent, and each send in one piece: a program
// sent part of an answer would read the rest of it as typed.
//
// What waits has a bound, and each kind its own (`Waiting`), so
// neither crowds out the other. With one bound for both, a paste
// the program has not read yet would have the answer it then asks
// for refused, and a program that waits for that answer would wait
// for ever; and a program that floods questions would have every
// key refused. So what waits is at most the two bounds and one
// send of each kind. A send past its kind's bound is refused,
// whole, and dropped. Nothing tries it again: a second place for
// sends to wait would need a bound of its own. Every answer from
// one step of the reader is one send, so those are taken or
// refused together.
//
// What this leaves as it was. Order is kept, so a key typed behind
// what waits for a program that reads nothing waits its turn,
// Ctrl+C among them, and once the bound of what is typed is
// reached it is dropped with the rest. And a write waits for as
// long as the PTY is open and unread: a job that keeps it open
// after its shell has gone keeps this thread in its write.
#[derive(Clone, Debug)]
pub(crate) struct Outbox {
    queue: Sender<Queued>,
    counts: Arc<Counts>,
}

// The most of each kind that may wait, in bytes.
#[derive(Clone, Copy, Debug)]
pub(crate) struct Most {
    pub(crate) typed: usize,
    pub(crate) answers: usize,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
enum Kind {
    Typed,
    Answer,
}

// A send keeps its kind to the writing thread, which takes what it
// writes off that kind's count.
#[derive(Debug)]
struct Queued {
    kind: Kind,
    bytes: Vec<u8>,
}

#[derive(Debug)]
struct Counts {
    typed: Waiting,
    answers: Waiting,
    // The writing has ended: nothing sent will be written.
    ended: AtomicBool,
    said_ended: AtomicBool,
}

impl Counts {
    const fn new(most: Most) -> Self {
        Self {
            typed: Waiting::new(most.typed),
            answers: Waiting::new(most.answers),
            ended: AtomicBool::new(false),
            said_ended: AtomicBool::new(false),
        }
    }

    const fn of(&self, kind: Kind) -> &Waiting {
        match kind {
            Kind::Typed => &self.typed,
            Kind::Answer => &self.answers,
        }
    }

    fn end(&self) {
        self.ended.store(true, Ordering::SeqCst);
    }

    fn ended(&self) -> bool {
        self.ended.load(Ordering::SeqCst)
    }

    // Whether a send refused because the writing has ended is to be
    // said: only the first is.
    fn refused_at_the_end(&self) -> bool {
        !self.said_ended.swap(true, Ordering::SeqCst)
    }
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
struct Ended;

// What became of a send, for whoever has something to say of it on
// screen: a paste refused is told to the person, where a key
// refused is the log's alone. Taken is queued, whole, to be written
// in its turn, and no more than that: a program may never read it.
// Refused is dropped, whole: too much of its kind waits, or the
// writing has ended. A send of no bytes is taken, as none of it is
// dropped.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Sent {
    Taken,
    Refused,
}

impl Outbox {
    // The thread ends when every `Outbox` of this queue is dropped,
    // or at the first write the PTY refuses, and what then waits is
    // dropped. Nobody joins it: it may be in a write that never
    // ends.
    pub(crate) fn start<W>(pty: W, most: Most) -> io::Result<Self>
    where
        W: Write + Send + 'static,
    {
        let (queue, sends) = channel();
        let counts = Arc::new(Counts::new(most));
        thread::Builder::new()
            .name(WRITER_THREAD.to_owned())
            .spawn({
                let counts = Arc::clone(&counts);
                move || write(pty, &sends, &counts)
            })?;
        Ok(Self { queue, counts })
    }

    pub(crate) fn typed(&self, bytes: Vec<u8>) -> Sent {
        self.send(Kind::Typed, bytes)
    }

    // An answer refused is told to nobody: the program that asked
    // is the one not reading, and the log has it.
    pub(crate) fn answer(&self, bytes: Vec<u8>) {
        let _said_in_the_log = self.send(Kind::Answer, bytes);
    }

    fn send(&self, kind: Kind, bytes: Vec<u8>) -> Sent {
        // Nothing to write, and it would wait uncounted.
        if bytes.is_empty() {
            return Sent::Taken;
        }
        let Ok(room) = self.offer(kind, bytes) else {
            if self.counts.refused_at_the_end() {
                log::debug!("a shell's PTY takes no more: what is sent to it is dropped");
            }
            return Sent::Refused;
        };
        say(kind, room);
        if room.taken() {
            Sent::Taken
        } else {
            Sent::Refused
        }
    }

    // The queue itself has no bound and never makes its sender
    // wait: the bound is the count's.
    fn offer(&self, kind: Kind, bytes: Vec<u8>) -> Result<Room, Ended> {
        if self.counts.ended() {
            return Err(Ended);
        }
        let room = self.counts.of(kind).take(bytes.len());
        if room.taken() {
            // The writing ended between the two.
            self.queue
                .send(Queued { kind, bytes })
                .map_err(|_unsent| Ended)?;
        }
        Ok(room)
    }
}

// No line here holds a byte of what was sent or says how many: it
// is what the person typed, or what answers it.
fn say(kind: Kind, room: Room) {
    match (kind, room) {
        (_, Room::Taken | Room::Refused) => {}
        (Kind::Typed, Room::RefusedFirst) => log::warn!(
            "a shell's program is not reading what is typed, and too much waits to be written to it: what is typed now is dropped"
        ),
        (Kind::Typed, Room::TakenAgain) => log::debug!(
            "less of what was typed waits to be written to a shell's program: what is typed is taken again"
        ),
        (Kind::Answer, Room::RefusedFirst) => log::warn!(
            "a shell's program asks and does not read its answers, and too many wait to be written to it: its answers are dropped now"
        ),
        (Kind::Answer, Room::TakenAgain) => log::debug!(
            "fewer answers wait to be written to a shell's program: its answers are taken again"
        ),
    }
}

// However the writing thread ends, a panic among the ways, the
// writing is marked ended. Else what waited would stay counted
// with nobody to write it, and every send after would be refused
// as too much waiting, for ever and in the wrong words.
struct MarksTheEnd<'a>(&'a Counts);

impl Drop for MarksTheEnd<'_> {
    fn drop(&mut self) {
        self.0.end();
    }
}

fn write<W: Write>(mut pty: W, sends: &Receiver<Queued>, counts: &Counts) {
    let _marks_the_end = MarksTheEnd(counts);
    while let Ok(Queued { kind, bytes }) = sends.recv() {
        let Err(stopped) = write_whole(&mut pty, &bytes, counts.of(kind)) else {
            continue;
        };
        // Marked before the line is logged, to keep short the time
        // in which a send is counted, queued and never written. It
        // is not closed: that would take a lock that whoever sends
        // waits on. Such a send is dropped with the queue, unsaid,
        // for a program that has gone, and the send after it is
        // told that the PTY takes no more.
        counts.end();
        match stopped {
            // The usual end: the program has gone.
            Stopped::Refused(error) => {
                log::debug!("a shell's PTY took no write, and takes no more: {error}");
            }
            Stopped::TookNothing => {
                log::debug!("a shell's PTY took none of a write, and takes no more");
            }
            Stopped::TookTooMuch => {
                log::error!(
                    "a shell's PTY says it wrote more than it was given, and is written to no more"
                );
            }
        }
        return;
    }
}

enum Stopped {
    Refused(io::Error),
    TookNothing,
    TookTooMuch,
}

// One send, to its last byte, in as many writes as the PTY takes
// it in. What each write took stops waiting then, so a large send
// counts for less as it goes, and the count is never held across a
// write, only changed after one.
//
// A write refused part way has already given the program the first
// part of that send, and nothing takes it back; it is the PTY's
// end, so nothing is written after it either. The rest of the send
// waits no longer.
fn write_whole<W: Write>(pty: &mut W, bytes: &[u8], waiting: &Waiting) -> Result<(), Stopped> {
    let mut left = bytes;
    let wrote = loop {
        if left.is_empty() {
            break Ok(());
        }
        match pty.write(left) {
            Ok(0) => break Err(Stopped::TookNothing),
            Ok(count) => {
                let Some(rest) = left.get(count..) else {
                    break Err(Stopped::TookTooMuch);
                };
                waiting.written(count);
                left = rest;
            }
            Err(error) if error.kind() == io::ErrorKind::Interrupted => {}
            Err(error) => break Err(Stopped::Refused(error)),
        }
    };
    waiting.written(left.len());
    wrote
}

#[cfg(test)]
mod tests {
    use std::io::{self, Write};
    use std::panic::{AssertUnwindSafe, catch_unwind};
    use std::sync::Arc;
    use std::sync::mpsc::{Receiver, RecvTimeoutError, Sender, TryRecvError, channel};
    use std::thread;
    use std::time::Duration;

    use flux_testlog::logged;
    use log::Level;

    use super::{Counts, Ended, Kind, Most, Outbox, Queued, Sent, write};
    use crate::constants::{MOST_ANSWER_BYTES, MOST_TYPED_BYTES};
    use crate::waiting::Room;

    // Far longer than anything here takes: only what never comes
    // waits this long, and then the test fails and does not hang.
    const DEADLINE: Duration = Duration::from_secs(20);
    const TYPED_REFUSED: &str = "a shell's program is not reading what is typed, and too much waits to be written to it: what is typed now is dropped";
    const TYPED_AGAIN: &str = "less of what was typed waits to be written to a shell's program: what is typed is taken again";
    const ANSWERS_REFUSED: &str = "a shell's program asks and does not read its answers, and too many wait to be written to it: its answers are dropped now";
    const ANSWERS_AGAIN: &str =
        "fewer answers wait to be written to a shell's program: its answers are taken again";
    const ENDED: &str = "a shell's PTY takes no more: what is sent to it is dropped";
    const NO_WRITE: &str = "a shell's PTY took no write, and takes no more: the program has gone";

    const fn each(most: usize) -> Most {
        Most {
            typed: most,
            answers: most,
        }
    }

    fn gone<E: ToString>(error: &E) -> io::Error {
        io::Error::other(error.to_string())
    }

    // A PTY whose program reads only when the test says: each write
    // says it has begun, waits to be let go, and then hands over
    // what it took, which is no more than `takes` bytes. A write
    // never let go is refused at the deadline: a send that waited
    // for it would else hang its test.
    struct Held {
        began: Sender<()>,
        go: Receiver<()>,
        wrote: Sender<Vec<u8>>,
        takes: usize,
    }

    impl Write for Held {
        fn write(&mut self, buf: &[u8]) -> io::Result<usize> {
            self.began.send(()).map_err(|error| gone(&error))?;
            self.go
                .recv_timeout(DEADLINE)
                .map_err(|error| gone(&error))?;
            let took = buf.get(..self.takes).unwrap_or(buf);
            self.wrote
                .send(took.to_vec())
                .map_err(|error| gone(&error))?;
            Ok(took.len())
        }

        fn flush(&mut self) -> io::Result<()> {
            Ok(())
        }
    }

    struct Program {
        began: Receiver<()>,
        go: Sender<()>,
        wrote: Receiver<Vec<u8>>,
    }

    impl Program {
        // From here the writer is in a write, with what the write
        // before it took written and no longer waiting.
        fn until_the_writer_is_in_a_write(&self) {
            self.began
                .recv_timeout(DEADLINE)
                .expect("the writer begins a write");
        }

        fn reads(&self) -> Vec<u8> {
            self.go.send(()).expect("a writer held in its write");
            self.wrote.recv_timeout(DEADLINE).expect("a write")
        }

        // This many writes, the one the writer is in first.
        fn reads_all(&self, writes: usize) -> Vec<Vec<u8>> {
            (0..writes)
                .map(|at| {
                    if at > 0 {
                        self.until_the_writer_is_in_a_write();
                    }
                    self.reads()
                })
                .collect()
        }

        fn until_the_writer_has_ended(&self) {
            assert_eq!(
                self.wrote.recv_timeout(DEADLINE),
                Err(RecvTimeoutError::Disconnected),
                "the thread ends, and lets its PTY go"
            );
        }
    }

    fn held_taking(most: Most, takes: usize) -> (Outbox, Program) {
        let (began, hears_began) = channel();
        let (go, hears_go) = channel();
        let (wrote, hears_wrote) = channel();
        let pty = Held {
            began,
            go: hears_go,
            wrote,
            takes,
        };
        let outbox = Outbox::start(pty, most).expect("a thread");
        let program = Program {
            began: hears_began,
            go,
            wrote: hears_wrote,
        };
        (outbox, program)
    }

    fn held(most: Most) -> (Outbox, Program) {
        held_taking(most, usize::MAX)
    }

    // An outbox with no thread: the test does the writing itself,
    // and so reads what the writing logs.
    fn unstarted(most: Most) -> (Outbox, Receiver<Queued>) {
        let (queue, sends) = channel();
        let counts = Arc::new(Counts::new(most));
        (Outbox { queue, counts }, sends)
    }

    // One send typed and written with this PTY, no sender left:
    // the PTY as the writing left it, what the writing logged, and
    // the counts. The writing is on a thread of its own, so that
    // one that never ended fails the test at the deadline and does
    // not hang it.
    fn written_with<W>(pty: W, typed: &[u8]) -> (W, Vec<(Level, String)>, Arc<Counts>)
    where
        W: Write + Send + 'static,
    {
        let (outbox, sends) = unstarted(each(100));
        outbox.typed(typed.to_vec());
        let counts = Arc::clone(&outbox.counts);
        drop(outbox);
        let (told, hears) = channel();
        thread::spawn({
            let counts = Arc::clone(&counts);
            move || {
                let mut pty = pty;
                let ((), lines) = logged(|| write(&mut pty, &sends, &counts));
                told.send((pty, lines)).expect("a test that waits");
            }
        });
        let (handed_back, lines) = hears.recv_timeout(DEADLINE).expect("the writing ends");
        (handed_back, lines, counts)
    }

    struct Refuses;

    impl Write for Refuses {
        fn write(&mut self, _: &[u8]) -> io::Result<usize> {
            Err(io::Error::other("the program has gone"))
        }

        fn flush(&mut self) -> io::Result<()> {
            Ok(())
        }
    }

    // Its end of the channel goes when the thread lets its PTY go.
    struct RefusesAndTells(#[expect(dead_code, reason = "held for its drop")] Sender<()>);

    impl Write for RefusesAndTells {
        fn write(&mut self, buf: &[u8]) -> io::Result<usize> {
            Refuses.write(buf)
        }

        fn flush(&mut self) -> io::Result<()> {
            Ok(())
        }
    }

    // Takes three bytes a write. Its first write is interrupted,
    // and where it is told to, it refuses every write after its
    // first three bytes.
    #[derive(Default)]
    struct Falters {
        interrupted: bool,
        refuses_the_rest: bool,
        took: Vec<u8>,
    }

    impl Write for Falters {
        fn write(&mut self, buf: &[u8]) -> io::Result<usize> {
            if !self.interrupted {
                self.interrupted = true;
                return Err(io::ErrorKind::Interrupted.into());
            }
            if self.refuses_the_rest && !self.took.is_empty() {
                return Refuses.write(buf);
            }
            let took = buf.get(..3).unwrap_or(buf);
            self.took.extend(took);
            Ok(took.len())
        }

        fn flush(&mut self) -> io::Result<()> {
            Ok(())
        }
    }

    // What a write gives back, whatever it was given.
    struct Says(usize);

    impl Write for Says {
        fn write(&mut self, _: &[u8]) -> io::Result<usize> {
            Ok(self.0)
        }

        fn flush(&mut self) -> io::Result<()> {
            Ok(())
        }
    }

    struct Panics;

    impl Write for Panics {
        #[expect(
            clippy::panic_in_result_fn,
            reason = "the panic is the test: the writing must be marked ended whatever ends it"
        )]
        fn write(&mut self, _: &[u8]) -> io::Result<usize> {
            panic!("a panic in the writing, on purpose")
        }

        fn flush(&mut self) -> io::Result<()> {
            Ok(())
        }
    }

    #[test]
    fn the_bounds_are_a_mebibyte_each() {
        assert_eq!(MOST_TYPED_BYTES, 1_048_576);
        assert_eq!(MOST_ANSWER_BYTES, 1_048_576);
    }

    #[test]
    fn sends_are_taken_until_the_bound_waits_then_refused_and_taken_again_once_the_program_reads() {
        let (outbox, program) = held(each(10));
        let typed = |bytes: &[u8]| outbox.offer(Kind::Typed, bytes.to_vec());
        assert_eq!(typed(b"aaaa"), Ok(Room::Taken));
        program.until_the_writer_is_in_a_write();
        assert_eq!(typed(b"bbbb"), Ok(Room::Taken));
        assert_eq!(typed(b"cccc"), Ok(Room::Taken), "eight wait");
        assert_eq!(typed(b"dddd"), Ok(Room::RefusedFirst));
        assert_eq!(typed(b"d"), Ok(Room::Refused), "whatever its size");

        assert_eq!(program.reads(), b"aaaa");
        program.until_the_writer_is_in_a_write();
        assert_eq!(typed(b"eeee"), Ok(Room::Taken), "eight wait");
        assert_eq!(typed(b"ffff"), Ok(Room::Refused));

        assert_eq!(
            program.reads_all(3),
            [b"bbbb", b"cccc", b"eeee"],
            "what was taken, in the order sent, each whole"
        );
    }

    // What a paste is told: taken, whole, or refused, whole, and a
    // send larger than the bound is taken while the program keeps
    // up. After the writing has ended every send is refused.
    #[test]
    fn whoever_sends_what_is_typed_is_told_whether_it_was_taken_or_refused() {
        let (outbox, program) = held(each(10));
        assert_eq!(outbox.typed(b"a".to_vec()), Sent::Taken);
        program.until_the_writer_is_in_a_write();
        assert_eq!(outbox.typed(vec![b'p'; 25]), Sent::Taken, "one waits");
        assert_eq!(outbox.typed(b"b".to_vec()), Sent::Refused, "26 wait");
        assert_eq!(outbox.typed(Vec::new()), Sent::Taken, "nothing to drop");
        assert_eq!(program.reads_all(2), [b"a".to_vec(), vec![b'p'; 25]]);

        let (ended, sends) = unstarted(each(10));
        drop(sends);
        ended.counts.end();
        assert_eq!(ended.typed(b"late".to_vec()), Sent::Refused);
    }

    #[test]
    fn one_send_larger_than_the_bound_is_taken_when_less_than_the_bound_waits() {
        let (outbox, program) = held(each(10));
        assert_eq!(outbox.offer(Kind::Typed, b"a".to_vec()), Ok(Room::Taken));
        program.until_the_writer_is_in_a_write();
        assert_eq!(outbox.offer(Kind::Typed, vec![b'p'; 25]), Ok(Room::Taken));
        assert_eq!(
            outbox.offer(Kind::Typed, b"b".to_vec()),
            Ok(Room::RefusedFirst)
        );
        assert_eq!(program.reads_all(2), [b"a".to_vec(), vec![b'p'; 25]]);
    }

    // What is typed fills its bound and is refused, and an answer
    // is still taken; the answers fill theirs, and neither has room
    // for the other's. All of it is written in the order it was
    // sent, whichever kind it is.
    #[test]
    fn what_is_typed_and_what_is_answered_each_have_a_bound_and_one_order() {
        let (outbox, program) = held(each(10));
        let ((), lines) = logged(|| {
            outbox.typed(b"tttt".to_vec());
            program.until_the_writer_is_in_a_write();
            outbox.typed(b"uuuu".to_vec());
            outbox.answer(b"AAAA".to_vec());
            outbox.typed(b"vvvv".to_vec());
            outbox.typed(b"refused".to_vec());

            outbox.answer(b"BBBB".to_vec());
            outbox.answer(b"CCCC".to_vec());
            outbox.answer(b"refused".to_vec());
            outbox.typed(b"refused".to_vec());
        });
        assert_eq!(
            lines,
            [
                (Level::Warn, TYPED_REFUSED.to_owned()),
                (Level::Warn, ANSWERS_REFUSED.to_owned()),
            ]
        );
        assert_eq!(
            program.reads_all(6),
            [b"tttt", b"uuuu", b"AAAA", b"vvvv", b"BBBB", b"CCCC"]
        );

        // Each send written came off its own kind's count.
        let counts = Arc::clone(&outbox.counts);
        drop(outbox);
        program.until_the_writer_has_ended();
        assert_eq!((counts.typed.bytes(), counts.answers.bytes()), (0, 0));
    }

    // The sends are on a thread of their own, so that a send that
    // waited for the writer fails this test at the deadline and
    // does not hang it. Some are taken and some refused: neither
    // waits.
    #[test]
    fn a_send_comes_back_at_once_a_thousand_times_while_the_writer_is_held_in_a_write() {
        const SENDS: usize = 1_000;
        const TAKEN: usize = 500;
        let (outbox, program) = held(each(TAKEN));
        outbox.typed(vec![0]);
        program.until_the_writer_is_in_a_write();

        let (told, hears) = channel();
        thread::spawn({
            let outbox = outbox.clone();
            move || {
                for _ in 0..SENDS {
                    outbox.typed(vec![1]);
                }
                told.send(()).expect("a test that waits");
            }
        });
        hears
            .recv_timeout(DEADLINE)
            .expect("every send came back with the writer held in its write");

        let written = program.reads_all(TAKEN);
        assert_eq!(written.first(), Some(&vec![0]));
        assert!(written.iter().skip(1).all(|send| send == &[1]));
        drop(outbox);
        program.until_the_writer_has_ended();
    }

    // The bound is ten, so half is five. With eight waiting a send
    // is taken and the next refused, and neither is said: that is
    // a program reading slowly, and one warning is enough for it.
    #[test]
    fn a_refusal_is_one_warning_until_less_than_half_the_bound_waits_which_is_said_at_debug() {
        let (outbox, program) = held(each(10));
        let ((), lines) = logged(|| {
            outbox.typed(b"aaaa".to_vec());
            program.until_the_writer_is_in_a_write();
            outbox.typed(b"bbbb".to_vec());
            outbox.typed(b"cccc".to_vec());
            outbox.typed(b"refused".to_vec());
            outbox.typed(b"refused".to_vec());

            assert_eq!(program.reads(), b"aaaa");
            program.until_the_writer_is_in_a_write();
            outbox.typed(b"dddd".to_vec());
            outbox.typed(b"refused".to_vec());

            assert_eq!(program.reads_all(2), [b"bbbb", b"cccc"]);
            program.until_the_writer_is_in_a_write();
            outbox.typed(b"eeee".to_vec());
            outbox.typed(b"ffff".to_vec());
            outbox.typed(b"refused".to_vec());
        });
        assert_eq!(
            lines,
            [
                (Level::Warn, TYPED_REFUSED.to_owned()),
                (Level::Debug, TYPED_AGAIN.to_owned()),
                (Level::Warn, TYPED_REFUSED.to_owned()),
            ]
        );
    }

    // Twelve bytes to a PTY that takes three a write. Each write's
    // three stop waiting as they are written, so a send is taken
    // again as soon as less than the bound waits, with most of the
    // large one still to go, and it is written after the large
    // one's last byte.
    #[test]
    fn a_send_stops_waiting_as_it_is_written_a_few_bytes_a_write_and_arrives_whole() {
        let (outbox, program) = held_taking(each(10), 3);
        let typed = |bytes: &[u8]| outbox.offer(Kind::Typed, bytes.to_vec());
        assert_eq!(typed(b"aaaaaaaaaaaa"), Ok(Room::Taken));
        program.until_the_writer_is_in_a_write();
        assert_eq!(typed(b"b"), Ok(Room::RefusedFirst), "twelve wait");

        assert_eq!(program.reads(), b"aaa");
        program.until_the_writer_is_in_a_write();
        assert_eq!(outbox.counts.typed.bytes(), 9);
        assert_eq!(typed(b"c"), Ok(Room::Taken));
        assert_eq!(typed(b"d"), Ok(Room::Refused), "ten wait");

        assert_eq!(program.reads(), b"aaa");
        program.until_the_writer_is_in_a_write();
        assert_eq!(outbox.counts.typed.bytes(), 7);

        assert_eq!(program.reads_all(3), [&b"aaa"[..], b"aaa", b"c"]);
        drop(outbox);
        program.until_the_writer_has_ended();
    }

    #[test]
    fn a_write_that_is_interrupted_is_tried_again_and_says_nothing() {
        let (pty, lines, counts) = written_with(Falters::default(), b"typed!!");
        assert_eq!(pty.took, b"typed!!");
        assert_eq!(lines, []);
        assert_eq!(counts.typed.bytes(), 0);
    }

    // The program was given the send's first three bytes, which
    // nothing takes back. The four never written wait no longer.
    #[test]
    fn a_write_refused_part_way_through_a_send_ends_the_writing_and_the_rest_waits_no_longer() {
        let refuses_the_rest = Falters {
            refuses_the_rest: true,
            ..Falters::default()
        };
        let (pty, lines, counts) = written_with(refuses_the_rest, b"typed!!");
        assert_eq!(pty.took, b"typ");
        assert_eq!(lines, [(Level::Debug, NO_WRITE.to_owned())]);
        assert_eq!(counts.typed.bytes(), 0);
        assert!(counts.ended());
    }

    #[test]
    fn a_write_that_takes_nothing_is_the_pty_taking_no_more() {
        let (_, lines, counts) = written_with(Says(0), b"typed");
        assert_eq!(
            lines,
            [(
                Level::Debug,
                "a shell's PTY took none of a write, and takes no more".to_owned()
            )]
        );
        assert_eq!(counts.typed.bytes(), 0);
        assert!(counts.ended());
    }

    #[test]
    fn a_pty_that_says_it_wrote_more_than_it_was_given_is_an_error_in_the_log_and_the_end() {
        let (_, lines, counts) = written_with(Says(6), b"typed");
        assert_eq!(
            lines,
            [(
                Level::Error,
                "a shell's PTY says it wrote more than it was given, and is written to no more"
                    .to_owned()
            )]
        );
        assert_eq!(counts.typed.bytes(), 0);
        assert!(counts.ended());
    }

    // The writing, on a thread of its own with what it logs handed
    // back: one that went on past a write the PTY refused would
    // wait for the next send, and so fails the test at the deadline
    // and does not hang it.
    fn written_to_its_end<W>(
        pty: W,
        sends: Receiver<Queued>,
        counts: Arc<Counts>,
    ) -> Vec<(Level, String)>
    where
        W: Write + Send + 'static,
    {
        let (told, hears) = channel();
        thread::spawn(move || {
            let ((), lines) = logged(|| write(pty, &sends, &counts));
            told.send(lines).expect("a test that waits");
        });
        hears.recv_timeout(DEADLINE).expect("the writing ends")
    }

    // Every line of a send there is: each kind refused and taken
    // again, a write the PTY refuses and a send after it. What is
    // sent would be seen by its letters, and its length by its
    // figures: no line has a figure at all.
    #[test]
    fn no_line_of_the_log_holds_a_byte_of_what_was_sent_or_its_length() {
        let sent = || b"TYPEDSECRET".repeat(393);
        assert_eq!(sent().len(), 4_323);
        let (outbox, sends) = unstarted(each(5_000));
        let ((), mut lines) = logged(|| {
            for (kind, waiting) in [
                (Kind::Typed, &outbox.counts.typed),
                (Kind::Answer, &outbox.counts.answers),
            ] {
                outbox.send(kind, sent());
                outbox.send(kind, sent());
                outbox.send(kind, sent());
                waiting.written(sent().len() * 2);
                outbox.send(kind, sent());
            }
        });
        lines.extend(written_to_its_end(
            Refuses,
            sends,
            Arc::clone(&outbox.counts),
        ));
        lines.extend(logged(|| outbox.typed(sent())).1);
        assert_eq!(
            lines
                .iter()
                .map(|(_, line)| line.as_str())
                .collect::<Vec<_>>(),
            [
                TYPED_REFUSED,
                TYPED_AGAIN,
                ANSWERS_REFUSED,
                ANSWERS_AGAIN,
                NO_WRITE,
                ENDED
            ]
        );
        for (level, line) in &lines {
            assert!(!line.contains("SECRET"), "{level}: {line}");
            assert!(
                !line.contains(|figure: char| figure.is_ascii_digit()),
                "{level}: {line}"
            );
        }
    }

    #[test]
    fn a_write_the_pty_refuses_ends_the_thread_and_later_sends_are_refused_quietly() {
        let (told, hears) = channel();
        let outbox = Outbox::start(RefusesAndTells(told), each(10)).expect("a thread");
        outbox.typed(b"typed".to_vec());
        assert_eq!(
            hears.recv_timeout(DEADLINE),
            Err(RecvTimeoutError::Disconnected),
            "the thread ends, and lets its PTY go"
        );

        let (offers, lines) = logged(|| {
            outbox.typed(b"typed".to_vec());
            outbox.answer(b"answered".to_vec());
            // More than the bound, were it still counted.
            [(); 20].map(|()| outbox.offer(Kind::Typed, b"typed".to_vec()))
        });
        assert_eq!(offers, [Err(Ended); 20]);
        assert_eq!(lines, [(Level::Debug, ENDED.to_owned())], "said once");
    }

    // One write is tried and no other: what waited behind it is
    // left in the queue, which goes with the thread. No sender is
    // left here, so a writing that went on would end too, having
    // tried them all.
    #[test]
    fn a_write_the_pty_refuses_is_said_once_and_what_waits_behind_it_is_not_tried() {
        let (outbox, sends) = unstarted(each(100));
        outbox.typed(b"one".to_vec());
        outbox.typed(b"two".to_vec());
        let counts = Arc::clone(&outbox.counts);
        drop(outbox);
        let ((), lines) = logged(|| write(Refuses, &sends, &counts));
        assert_eq!(lines, [(Level::Debug, NO_WRITE.to_owned())]);
        assert_eq!(
            sends.try_recv().map(|queued| queued.bytes),
            Ok(b"two".to_vec())
        );
        assert!(counts.ended());
    }

    // The bound is reached when the writing panics. Were the end
    // not marked, the sends after would be refused as too much
    // waiting, and warned of in those words. The writing is on a
    // thread of its own, so that one with no send to panic at
    // fails the test at the deadline and does not hang it.
    #[test]
    fn a_writing_that_panics_is_marked_ended_and_later_sends_are_told_so() {
        let (outbox, sends) = unstarted(each(5));
        outbox.typed(b"typed".to_vec());
        let (told, hears) = channel();
        thread::spawn({
            let counts = Arc::clone(&outbox.counts);
            move || {
                let panicked = catch_unwind(AssertUnwindSafe(|| write(Panics, &sends, &counts)));
                told.send(panicked.is_err()).expect("a test that waits");
            }
        });
        assert_eq!(hears.recv_timeout(DEADLINE), Ok(true), "the writing panics");

        let (offer, lines) = logged(|| {
            outbox.typed(b"typed".to_vec());
            outbox.offer(Kind::Typed, b"typed".to_vec())
        });
        assert_eq!(offer, Err(Ended));
        assert_eq!(lines, [(Level::Debug, ENDED.to_owned())]);
    }

    #[test]
    fn every_sender_dropped_ends_the_thread_with_all_that_was_sent_written() {
        let (outbox, program) = held(each(100));
        let readers = outbox.clone();
        outbox.typed(b"typed ".to_vec());
        readers.answer(b"answered".to_vec());
        drop(outbox);
        assert_eq!(program.reads_all(1), [b"typed "]);
        program.until_the_writer_is_in_a_write();
        assert_eq!(program.reads(), b"answered", "one sender is left");
        drop(readers);
        program.until_the_writer_has_ended();
    }

    #[test]
    fn a_send_of_no_bytes_is_not_queued() {
        let (outbox, sends) = unstarted(each(10));
        outbox.typed(Vec::new());
        outbox.answer(Vec::new());
        assert_eq!(
            sends.try_recv().map(|queued| queued.bytes),
            Err(TryRecvError::Empty)
        );
    }
}
