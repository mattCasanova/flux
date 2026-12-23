use std::io::{self, Write};
use std::sync::mpsc::{Receiver, Sender, channel};
use std::thread;

use crate::constants::WRITER_THREAD;

// What is on its way to the program: what the screen answers it
// (where the cursor is, a mode's state) and what is typed. Whoever
// sends never waits: a write to a PTY waits while the program is
// not reading, so a thread of its own does the writing. Were the
// reader to write its answers itself, a program that asks and does
// not read would stop the reader, and with it the program.
//
// Everything goes through the one queue, so it is written in the
// order it was sent.
#[derive(Clone, Debug)]
pub(crate) struct Outbox {
    queue: Sender<Vec<u8>>,
}

impl Outbox {
    // The thread ends when every `Outbox` of this queue is dropped,
    // or at the first write the PTY refuses. Nobody joins it.
    pub(crate) fn start<W>(pty: W) -> io::Result<Self>
    where
        W: Write + Send + 'static,
    {
        let (queue, waiting) = channel();
        thread::Builder::new()
            .name(WRITER_THREAD.to_owned())
            .spawn(move || write(pty, &waiting))?;
        Ok(Self { queue })
    }

    pub(crate) fn send(&self, bytes: Vec<u8>) {
        if let Err(unsent) = self.queue.send(bytes) {
            // By their count alone: they are what was typed.
            log::debug!(
                "{} bytes are not written: the shell's PTY takes no more",
                unsent.0.len()
            );
        }
    }
}

fn write<W: Write>(mut pty: W, waiting: &Receiver<Vec<u8>>) {
    while let Ok(bytes) = waiting.recv() {
        if let Err(error) = pty.write_all(&bytes) {
            // The usual end: the program has gone.
            log::debug!("a shell's PTY took no write, and takes no more: {error}");
            return;
        }
    }
}

#[cfg(test)]
mod tests {
    use std::io::{self, Write};
    use std::sync::mpsc::{Sender, channel};

    use flux_testlog::logged;

    use super::{Outbox, write};

    const TYPED: &[u8] = b"TYPEDSECRET";

    struct Refuses;

    impl Write for Refuses {
        fn write(&mut self, _: &[u8]) -> io::Result<usize> {
            Err(io::Error::other("the program has gone"))
        }

        fn flush(&mut self) -> io::Result<()> {
            Ok(())
        }
    }

    struct Tells(Sender<Vec<u8>>);

    impl Write for Tells {
        fn write(&mut self, buf: &[u8]) -> io::Result<usize> {
            self.0
                .send(buf.to_vec())
                .map_err(|unsent| io::Error::other(unsent.to_string()))?;
            Ok(buf.len())
        }

        fn flush(&mut self) -> io::Result<()> {
            Ok(())
        }
    }

    #[test]
    fn what_is_sent_is_written_in_the_order_it_was_sent() {
        let (queue, waiting) = channel();
        for bytes in [&b"one "[..], b"two ", b"three"] {
            queue.send(bytes.to_vec()).expect("a queue");
        }
        drop(queue);
        let mut written = Vec::new();
        write(&mut written, &waiting);
        assert_eq!(written, b"one two three");
    }

    #[test]
    fn what_is_sent_is_written_by_the_thread_and_not_by_whoever_sends() {
        let (written, arriving) = channel();
        let outbox = Outbox::start(Tells(written)).expect("a thread");
        outbox.send(b"typed".to_vec());
        assert_eq!(arriving.recv().expect("a write"), b"typed");
        drop(outbox);
        assert!(arriving.recv().is_err(), "the thread ends with its queue");
    }

    #[test]
    fn a_write_the_pty_refuses_ends_the_writing_and_is_said_without_the_bytes() {
        let (queue, waiting) = channel();
        queue.send(TYPED.to_vec()).expect("a queue");
        queue.send(TYPED.to_vec()).expect("a queue");
        let ((), lines) = logged(|| write(Refuses, &waiting));
        assert_eq!(lines.len(), 1, "{lines:?}");
        assert_eq!(
            lines[0].1,
            "a shell's PTY took no write, and takes no more: the program has gone"
        );
    }

    #[test]
    fn bytes_sent_once_the_writing_has_ended_are_said_by_their_count_alone() {
        let (queue, waiting) = channel();
        drop(waiting);
        let outbox = Outbox { queue };
        let ((), lines) = logged(|| outbox.send(TYPED.to_vec()));
        assert_eq!(lines.len(), 1, "{lines:?}");
        assert_eq!(
            lines[0].1,
            "11 bytes are not written: the shell's PTY takes no more"
        );
    }
}
