use std::io::{self, Read};
use std::time::{Duration, Instant};

use flux_pty::PtyReader;

use crate::constants::{BATCH_LIMIT, STEP_BYTES};
use crate::shared::Shared;

// What the reader reads: a PTY, which can also be read with a limit
// to the wait, giving None where nothing came in that long.
pub(crate) trait Waits: Read {
    fn read_within(&mut self, buf: &mut [u8], limit: Duration) -> io::Result<Option<usize>>;
}

impl Waits for PtyReader {
    fn read_within(&mut self, buf: &mut [u8], limit: Duration) -> io::Result<Option<usize>> {
        Self::read_within(self, buf, limit)
    }
}

// The reader's thread, from its start to its end: read the PTY,
// feed the terminal one step of what was read, hand on what the
// screen answers, and round again. It writes nothing itself.
//
// It reads a clock only while the program has a batch open: no
// frame of the batch is given until its end, and a program may
// never end it. So the reader waits for more of it no longer than
// `BATCH_LIMIT` from the batch's begin, and then has it shown as far
// as it has come. Nobody else can: the terminal reads no clock, and
// with nothing written nothing else wakes.
//
// It ends at the end of what the program writes (the program has
// gone) or at a read that fails, and at nothing else: as the old
// Flux's did. Once the session is dropped it reads on to that end
// and feeds nothing. Were it to stop reading there, what the
// program had still to print would wait in the PTY, and on a Mac a
// program cannot finish ending while its PTY holds what nobody
// reads: with a write to it waiting too, it would never end.
pub(crate) fn read<R, A>(pty: R, shared: &Shared, answer: A)
where
    R: Waits,
    A: Fn(Vec<u8>),
{
    read_by(pty, shared, answer, Instant::now);
}

// The same by a clock handed in, so that a test waits no time.
fn read_by<R, A, C>(mut pty: R, shared: &Shared, answer: A, clock: C)
where
    R: Waits,
    A: Fn(Vec<u8>),
    C: Fn() -> Instant,
{
    let _says_the_end = SaysTheEnd(shared);
    let mut step = vec![0; STEP_BYTES];
    let mut held: Option<Held> = None;
    loop {
        let read = match held.map(|held| held.left(clock())) {
            None => pty.read(&mut step).map(Some),
            // A program that writes without a stop always has more to
            // read, so the time is looked at before the PTY is.
            Some(left) if left.is_zero() => Ok(None),
            Some(left) => pty.read_within(&mut step, left),
        };
        let count = match read {
            Ok(Some(0)) => break,
            Ok(Some(count)) => count,
            Ok(None) => {
                held = None;
                if let Err(poisoned) = shared.show_batch() {
                    log::error!("a shell's PTY is read no more: {poisoned}");
                    break;
                }
                continue;
            }
            Err(error) => {
                log::error!("a shell's PTY could not be read, and is read no more: {error}");
                break;
            }
        };
        if shared.stopped() {
            held = None;
            continue;
        }
        let Some(bytes) = step.get(..count) else {
            log::error!(
                "a shell's PTY says it read {count} bytes into room for {STEP_BYTES}, and is read no more"
            );
            break;
        };
        match shared.feed(bytes) {
            Ok(fed) => {
                held = fed.batch.map(|batch| match held {
                    Some(held) if held.batch == batch => held,
                    _ => Held {
                        batch,
                        since: clock(),
                    },
                });
                if !fed.answers.is_empty() {
                    answer(fed.answers);
                }
            }
            Err(poisoned) => {
                log::error!("a shell's PTY is read no more: {poisoned}");
                break;
            }
        }
    }
}

// The batch the program has open, and when the reader first saw it
// so: within a read of when it began.
#[derive(Clone, Copy)]
struct Held {
    batch: u64,
    since: Instant,
}

impl Held {
    fn left(self, now: Instant) -> Duration {
        BATCH_LIMIT.saturating_sub(now.saturating_duration_since(self.since))
    }
}

// However the reader's thread ends, a panic among the ways, the
// shell is said to have ended: a pane whose reader is gone would
// else stand as it was, with nothing to say why.
struct SaysTheEnd<'a>(&'a Shared);

impl Drop for SaysTheEnd<'_> {
    fn drop(&mut self) {
        if !self.0.stopped() {
            self.0.end();
        }
    }
}

#[cfg(test)]
mod tests {
    use std::cell::{Cell, RefCell};
    use std::io::{self, Read};
    use std::panic::{AssertUnwindSafe, catch_unwind};
    use std::sync::Arc;
    use std::sync::atomic::{AtomicUsize, Ordering};
    use std::time::{Duration, Instant};

    use flux_color::Color;
    use flux_marks::Nonce;
    use flux_math::GridSize;
    use flux_palette::Palette;
    use flux_terminal::{Terminal, TerminalSetup};
    use flux_testlog::{logged, logged_by};
    use log::Level;

    use super::{Waits, read, read_by};
    use crate::constants::{BATCH_LIMIT, STEP_BYTES};
    use crate::shared::Shared;

    const SIZE: GridSize = GridSize {
        columns: 40,
        rows: 3,
    };
    const PRINTED: &[u8] = b"PRINTEDSECRET";
    // White on black: the one test here that asks a color asks what
    // is behind the text.
    const PALETTE: Palette = Palette::new(Color::WHITE, Color::BLACK);

    fn shared() -> (Shared, Arc<AtomicUsize>) {
        let wakes = Arc::new(AtomicUsize::new(0));
        let counted = Arc::clone(&wakes);
        let shared = Shared::new(
            Terminal::new(SIZE, TerminalSetup::new(PALETTE)),
            Box::new(move || {
                counted.fetch_add(1, Ordering::SeqCst);
            }),
        );
        (shared, wakes)
    }

    // A pane that nobody sees, whose shell signs its marks.
    fn hidden() -> (Shared, Arc<AtomicUsize>) {
        let wakes = Arc::new(AtomicUsize::new(0));
        let counted = Arc::clone(&wakes);
        let setup = TerminalSetup::new(PALETTE).with_nonce(nonce());
        let shared = Shared::new(
            Terminal::new(SIZE, setup),
            Box::new(move || {
                counted.fetch_add(1, Ordering::SeqCst);
            }),
        );
        shared.show(false);
        (shared, wakes)
    }

    fn nonce() -> Nonce {
        Nonce::new([0x5e; 16])
    }

    fn mark(before: &str, after: &str) -> Vec<u8> {
        let so_far = format!("133;{before};flux={};{after}", nonce().as_text());
        format!("\x1b]{so_far}{}\x07", so_far.len()).into_bytes()
    }

    fn rows(shared: &Shared) -> Vec<String> {
        let frame = shared.take().frame.expect("a frame");
        frame.rows().iter().map(|row| format!("{row:?}")).collect()
    }

    // A reader that has all it will ever give: there is nothing to
    // wait for, so a read with a limit is a read.
    struct AllThere<R>(R);

    impl<R: Read> Read for AllThere<R> {
        fn read(&mut self, buf: &mut [u8]) -> io::Result<usize> {
            self.0.read(buf)
        }
    }

    impl<R: Read> Waits for AllThere<R> {
        fn read_within(&mut self, buf: &mut [u8], _: Duration) -> io::Result<Option<usize>> {
            self.0.read(buf).map(Some)
        }
    }

    // A byte a read, as a PTY may give them.
    struct OneAtATime<'a>(&'a [u8]);

    impl Read for OneAtATime<'_> {
        fn read(&mut self, buf: &mut [u8]) -> io::Result<usize> {
            let Some((first, rest)) = self.0.split_first() else {
                return Ok(0);
            };
            buf[0] = *first;
            self.0 = rest;
            Ok(1)
        }
    }

    #[test]
    fn what_is_read_is_fed_to_the_terminal_in_order_up_to_the_end() {
        let (shared, _wakes) = shared();
        read(AllThere(&b"one\r\ntwo"[..]), &shared, |_| {});
        let expected: Vec<String> = ["one", "two", ""]
            .map(|text| format!("{:?}", flux_cells::Row::from(text)))
            .to_vec();
        assert_eq!(rows(&shared), expected);
    }

    #[test]
    fn the_end_of_what_the_program_writes_says_the_shell_has_ended() {
        let (shared, _wakes) = shared();
        assert!(!shared.take().ended);
        read(AllThere(&b"bye"[..]), &shared, |_| {});
        assert!(shared.take().ended);
        assert!(shared.take().ended, "from then on");
    }

    // The end is said under the lock, so the take that learns of it
    // has every byte read before it.
    #[test]
    fn the_take_that_says_the_end_has_all_that_was_read_before_it() {
        let (shared, _wakes) = shared();
        read(AllThere(OneAtATime(b"last words")), &shared, |_| {});
        let latest = shared.take();
        assert!(latest.ended);
        let fed = format!("{:?}", latest.frame.expect("a frame").rows());
        let whole = format!("{:?}", [flux_cells::Row::from("last words")]);
        assert!(fed.starts_with(whole.trim_end_matches(']')), "{fed}");
    }

    #[test]
    fn what_was_read_is_taken_once_and_nothing_new_is_taken_after() {
        let (shared, _wakes) = shared();
        read(AllThere(&b"one"[..]), &shared, |_| {});
        assert!(shared.take().frame.is_some());
        assert!(shared.take().frame.is_none());
    }

    #[test]
    fn many_reads_are_one_wake_until_a_frame_is_taken() {
        let (shared, wakes) = shared();
        let text = b"a line of text, read a byte at a time\r\n";
        read(AllThere(OneAtATime(text)), &shared, |_| {});
        assert_eq!(
            wakes.load(Ordering::SeqCst),
            1,
            "the end's wake is merged in too"
        );
        let _taken = shared.take();
        read(AllThere(OneAtATime(text)), &shared, |_| {});
        assert_eq!(wakes.load(Ordering::SeqCst), 2);
    }

    #[test]
    fn a_pane_not_shown_is_woken_once_for_new_facts_and_for_no_output_nor_an_empty_take() {
        let (shared, wakes) = hidden();
        let fed = |bytes: &[u8]| {
            shared.feed(bytes).expect("the lock is whole");
            wakes.load(Ordering::SeqCst)
        };
        assert_eq!(fed(b"output\r\n"), 0);
        for (count, change) in [
            (1, mark("F", "folder=/a;")),
            (2, mark("A", "")),
            (3, mark("C", "")),
            (4, mark("D;0", "")),
        ] {
            assert_eq!(fed(&change), count);
            assert_eq!(fed(b"output\r\n"), count, "merged until it is taken");
            assert!(shared.take().frame.is_some());
            assert_eq!(fed(b"output\r\n"), count);
            let _frame = shared.take();
            assert!(shared.take().frame.is_none(), "nothing is new");
            assert_eq!(fed(b"output\r\n"), count);
        }
        assert_eq!(fed(&mark("F", "folder=/a;")), 4, "the folder it was in");
    }

    // A program that turns a character of its title as it works sets one many
    // times a second.
    #[test]
    fn a_pane_not_shown_is_woken_once_for_any_number_of_titles_until_it_is_taken() {
        let (shared, wakes) = hidden();
        let fed = |bytes: &[u8]| {
            shared.feed(bytes).expect("the lock is whole");
            wakes.load(Ordering::SeqCst)
        };
        let before = fed(&mark("C", ""));
        let _taken = shared.take();
        for number in 0..1_000_u16 {
            let title = format!("\x1b]0;{number}\x07");
            assert_eq!(fed(title.as_bytes()), before + 1);
        }
        let title = shared.take().facts.running.and_then(|runs| runs.title);
        assert_eq!(title, Some(b"999".to_vec().into()), "the last of them");
        assert_eq!(fed(b"\x1b]0;999\x07"), before + 1, "the same one again");
        assert_eq!(fed(b"\x1b]0;1000\x07"), before + 2);
    }

    #[test]
    fn a_shell_that_ends_having_written_nothing_wakes_once() {
        let (shared, wakes) = shared();
        read(AllThere(&b""[..]), &shared, |_| {});
        assert_eq!(wakes.load(Ordering::SeqCst), 1);
    }

    // What a program is told a color is leaves as the screen's own
    // answers do: all that one step answers is one send, in the
    // order asked, so it waits to be written under the one bound
    // for answers.
    #[test]
    fn a_colors_answer_is_handed_on_with_the_screens_own_in_one_send() {
        let (shared, _wakes) = shared();
        let answers = RefCell::new(Vec::new());
        read(
            AllThere(&b"\x1b[6n\x1b]11;?\x07\x1b[5n"[..]),
            &shared,
            |answer| {
                answers.borrow_mut().push(answer);
            },
        );
        assert_eq!(
            answers.into_inner(),
            [b"\x1b[1;1R\x1b]11;rgb:0000/0000/0000\x07\x1b[0n".to_vec()]
        );
    }

    // The cursor's place is asked twice, a byte a read: each answer
    // is handed on when its question's last byte is fed.
    #[test]
    fn what_the_screen_answers_is_handed_on_in_order_and_an_empty_answer_is_not() {
        let (shared, _wakes) = shared();
        let answers = RefCell::new(Vec::new());
        read(
            AllThere(OneAtATime(b"ab\x1b[6ncd\x1b[6n")),
            &shared,
            |answer| {
                answers.borrow_mut().push(answer);
            },
        );
        assert_eq!(
            answers.into_inner(),
            [b"\x1b[1;3R".to_vec(), b"\x1b[1;5R".to_vec()]
        );
    }

    // What a program that prints without end gives, up to the read
    // at which it is gone. At one of the reads the session is
    // dropped.
    struct Flood<'a> {
        reads: &'a Cell<usize>,
        most_room: &'a Cell<usize>,
        dropped_at: usize,
        gone_at: usize,
        shared: &'a Shared,
    }

    impl Read for Flood<'_> {
        fn read(&mut self, buf: &mut [u8]) -> io::Result<usize> {
            self.reads.set(self.reads.get() + 1);
            self.most_room.set(self.most_room.get().max(buf.len()));
            if self.reads.get() == self.dropped_at {
                self.shared.stop();
            }
            if self.reads.get() == self.gone_at {
                return Ok(0);
            }
            buf.fill(if self.shared.stopped() { b'y' } else { b'x' });
            Ok(buf.len())
        }
    }

    // Each read is fed under one hold of the lock, so a read is a
    // step, and no read is handed more room than a step may be.
    #[test]
    fn no_read_asks_for_more_than_one_step_of_bytes() {
        let (shared, _wakes) = shared();
        let (reads, most_room) = (Cell::new(0), Cell::new(0));
        let flood = Flood {
            reads: &reads,
            most_room: &most_room,
            dropped_at: 3,
            gone_at: 4,
            shared: &shared,
        };
        read(AllThere(flood), &shared, |_| {});
        assert_eq!(most_room.get(), STEP_BYTES);
        assert_eq!(STEP_BYTES, 65_536);
    }

    // The pane is closed while its program still prints. The reader
    // reads on until the program is gone, so that it can go, and of
    // what it reads from the drop on it feeds nothing and wakes
    // nobody, the end included: nobody is left to hear.
    #[test]
    fn once_the_session_is_dropped_the_reader_reads_on_to_the_end_and_feeds_nothing() {
        let (shared, wakes) = shared();
        let (reads, most_room) = (Cell::new(0), Cell::new(0));
        let flood = Flood {
            reads: &reads,
            most_room: &most_room,
            dropped_at: 3,
            gone_at: 40,
            shared: &shared,
        };
        read(AllThere(flood), &shared, |_| {});
        assert_eq!(reads.get(), 40, "read to the end");
        assert_eq!(wakes.load(Ordering::SeqCst), 1, "for the reads before");
        let latest = shared.take();
        assert!(!latest.ended);
        let fed = format!("{:?}", latest.frame.expect("a frame").rows());
        assert!(fed.contains("'x'"), "{fed}");
        assert!(!fed.contains("'y'"), "{fed}");
    }

    // The panic is whoever takes the screen's answer: the reader
    // has let the lock go by then.
    #[test]
    fn a_reader_that_panics_still_says_the_shell_has_ended_and_wakes() {
        let (shared, wakes) = shared();
        let panicked = catch_unwind(AssertUnwindSafe(|| {
            read(AllThere(&b"\x1b[6n"[..]), &shared, |_| {
                panic!("a panic in the reader, on purpose")
            });
        }));
        assert!(panicked.is_err());
        assert!(shared.take().ended);
        assert_eq!(wakes.load(Ordering::SeqCst), 1);
    }

    struct Fails;

    impl Read for Fails {
        fn read(&mut self, _: &mut [u8]) -> io::Result<usize> {
            Err(io::Error::other("the PTY is gone"))
        }
    }

    #[test]
    fn a_read_that_fails_ends_the_shell_and_is_an_error_in_the_log() {
        let (shared, wakes) = shared();
        let ((), lines) = logged(|| read(AllThere(Fails), &shared, |_| {}));
        assert_eq!(
            lines,
            [(
                Level::Error,
                "a shell's PTY could not be read, and is read no more: the PTY is gone".to_owned()
            )]
        );
        assert!(shared.take().ended);
        assert_eq!(wakes.load(Ordering::SeqCst), 1);
    }

    // The terminal library says a title at trace, under its own
    // name: the screen's tests hold it to that, and the log writes
    // nothing of the library's below a warning.
    #[test]
    fn no_line_the_session_logs_of_a_read_holds_a_byte_it_read() {
        let (shared, _wakes) = shared();
        let mut written = PRINTED.to_vec();
        written.extend(b"\x1b]0;PRINTEDSECRET\x07\x1b[6n");
        let ((), lines) = logged_by(|| read(AllThere(OneAtATime(&written)), &shared, |_| {}));
        for line in lines {
            assert!(
                !line.text.contains("SECRET") || line.target.starts_with("alacritty_terminal"),
                "{line:?}"
            );
        }
    }

    const BEGIN: &[u8] = b"\x1b[?2026h";
    const END: &[u8] = b"\x1b[?2026l";

    // Inside a batch nobody is woken for the screen and no frame is
    // given: its end is one wake, and the frame has all of it.
    #[test]
    fn a_batch_is_one_wake_and_one_frame_at_its_end() {
        let (shared, wakes) = shared();
        assert!(shared.take().frame.is_some(), "the first frame");
        for bytes in [BEGIN, b"half"] {
            shared.feed(bytes).expect("the lock is whole");
        }
        assert_eq!(wakes.load(Ordering::SeqCst), 0);
        assert!(shared.take().frame.is_none());
        for bytes in [&b" and half"[..], END] {
            shared.feed(bytes).expect("the lock is whole");
        }
        assert_eq!(wakes.load(Ordering::SeqCst), 1);
        let whole = format!("{:?}", flux_cells::Row::from("half and half"));
        assert_eq!(rows(&shared).first(), Some(&whole));
    }

    // Where one batch follows another in a read there is a wake too,
    // for the frame of the one that ended.
    #[test]
    fn a_batch_that_ends_with_another_behind_it_is_a_wake_for_its_frame() {
        let (shared, wakes) = shared();
        assert!(shared.take().frame.is_some(), "the first frame");
        shared
            .feed(&[BEGIN, b"one"].concat())
            .expect("the lock is whole");
        assert_eq!(wakes.load(Ordering::SeqCst), 0);
        let next = [END, BEGIN, b" two"].concat();
        shared.feed(&next).expect("the lock is whole");
        assert_eq!(wakes.load(Ordering::SeqCst), 1);
        let one = format!("{:?}", flux_cells::Row::from("one"));
        assert_eq!(rows(&shared).first(), Some(&one));
        shared.feed(b" three").expect("the lock is whole");
        assert_eq!(wakes.load(Ordering::SeqCst), 1, "the second is open");
    }

    // A program that begins a batch, writes some of it and then, as
    // told here, either stops or writes on without an end. Its first
    // read has the begin. After the reader has let the batch go it
    // reads with no limit again: that read says whether a frame was
    // there to take, and is the end.
    struct NeverEnds<'a> {
        shared: &'a Shared,
        writes_on: bool,
        begun: bool,
        limits: &'a RefCell<Vec<Duration>>,
        shown: &'a Cell<bool>,
    }

    impl Read for NeverEnds<'_> {
        fn read(&mut self, buf: &mut [u8]) -> io::Result<usize> {
            if self.begun {
                self.shown.set(self.shared.take().frame.is_some());
                return Ok(0);
            }
            self.begun = true;
            let begin = [BEGIN, b"half"].concat();
            buf[..begin.len()].copy_from_slice(&begin);
            Ok(begin.len())
        }
    }

    impl Waits for NeverEnds<'_> {
        fn read_within(&mut self, buf: &mut [u8], limit: Duration) -> io::Result<Option<usize>> {
            self.limits.borrow_mut().push(limit);
            if !self.writes_on {
                return Ok(None);
            }
            buf[0] = b'x';
            Ok(Some(1))
        }
    }

    // What the reader waited with, and whether a frame was there once
    // it had let the batch go, by a clock that says `tick` more at
    // each look.
    fn never_ended(writes_on: bool, tick: Duration) -> (Vec<Duration>, bool) {
        let (shared, _wakes) = shared();
        assert!(shared.take().frame.is_some(), "the first frame");
        let (limits, shown) = (RefCell::new(Vec::new()), Cell::new(false));
        let program = NeverEnds {
            shared: &shared,
            writes_on,
            begun: false,
            limits: &limits,
            shown: &shown,
        };
        let (start, looks) = (Instant::now(), Cell::new(0_u32));
        read_by(
            program,
            &shared,
            |_| {},
            || {
                let now = start + tick * looks.get();
                looks.set(looks.get() + 1);
                now
            },
        );
        (limits.into_inner(), shown.get())
    }

    #[test]
    fn a_batch_its_program_stops_in_is_shown_once_the_limit_has_passed() {
        let (limits, shown) = never_ended(false, Duration::ZERO);
        assert_eq!(limits, [BATCH_LIMIT]);
        assert!(shown);
    }

    // The time is counted from the batch's begin and not from the
    // last read: a program that never stops writing never leaves the
    // reader waiting, and its batch is let go all the same.
    #[test]
    fn a_batch_its_program_writes_on_in_is_shown_once_the_limit_has_passed() {
        let (limits, shown) = never_ended(true, BATCH_LIMIT / 3 * 2);
        assert_eq!(limits, [BATCH_LIMIT / 3]);
        assert!(shown);
    }
}
