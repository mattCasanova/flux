use std::io::{self, ErrorKind, Read};

use crate::constants::READ_AT_ONCE;

// One of git's two outputs, read as it comes and kept up to so much.
pub(super) struct Stream<R> {
    socket: R,
    pub(super) bytes: Vec<u8>,
    most: usize,
    // More came than is kept.
    pub(super) is_over: bool,
    ended: bool,
}

impl<R: Read> Stream<R> {
    pub(super) const fn new(socket: R, most: usize) -> Self {
        Self {
            socket,
            bytes: Vec::new(),
            most,
            is_over: false,
            ended: false,
        }
    }

    // What is there now. True when any of it was kept.
    //
    // What comes past the most kept is read and dropped, so git is not held
    // up writing it: a read a call, and none of it said to have come, so
    // whoever waits gets back to its count of the time however much there
    // is.
    pub(super) fn drain(&mut self) -> io::Result<bool> {
        let mut buffer = [0_u8; READ_AT_ONCE];
        let mut came = false;
        while !self.ended {
            match self.socket.read(&mut buffer) {
                Ok(0) => self.ended = true,
                Ok(count) => {
                    let read = buffer.iter().take(count);
                    let room = self.most.saturating_sub(self.bytes.len());
                    came |= room > 0;
                    self.bytes.extend(read.clone().take(room));
                    self.is_over |= read.len() > room;
                    if self.is_over {
                        return Ok(came);
                    }
                }
                Err(error) if error.kind() == ErrorKind::WouldBlock => return Ok(came),
                Err(error) if error.kind() == ErrorKind::Interrupted => {}
                Err(error) => return Err(error),
            }
        }
        Ok(came)
    }
}

#[cfg(test)]
mod tests {
    use std::io::{self, ErrorKind, Read};

    use super::Stream;

    // Gives what it holds a piece a read, then says it would block.
    struct Pieces(Vec<io::Result<Vec<u8>>>);

    impl Read for Pieces {
        fn read(&mut self, buf: &mut [u8]) -> io::Result<usize> {
            if self.0.is_empty() {
                return Err(ErrorKind::WouldBlock.into());
            }
            let piece = self.0.remove(0)?;
            for (to, from) in buf.iter_mut().zip(&piece) {
                *to = *from;
            }
            Ok(piece.len())
        }
    }

    fn of(pieces: &[&[u8]], most: usize) -> Stream<Pieces> {
        let pieces = pieces.iter().map(|piece| Ok(piece.to_vec())).collect();
        Stream::new(Pieces(pieces), most)
    }

    #[test]
    fn what_comes_is_kept_until_nothing_more_is_there() {
        let mut stream = of(&[b"one ", b"two"], 100);
        assert_eq!(stream.drain().ok(), Some(true));
        assert_eq!(
            (stream.bytes.as_slice(), stream.is_over),
            (&b"one two"[..], false)
        );
        assert_eq!(stream.drain().ok(), Some(false));
    }

    #[test]
    fn what_comes_past_the_most_kept_is_dropped_a_read_a_call() {
        let mut stream = of(&[b"12345", b"678", b"dropped", b"and this"], 6);
        assert_eq!(stream.drain().ok(), Some(true));
        assert_eq!(stream.bytes, b"123456");
        assert!(stream.is_over);
        assert_eq!(stream.socket.0.len(), 2);
        assert_eq!(stream.drain().ok(), Some(false));
        assert_eq!(stream.socket.0.len(), 1);
        assert_eq!(stream.bytes, b"123456");
    }

    #[test]
    fn a_read_that_was_interrupted_is_made_again_and_another_fault_is_said() {
        let interrupted = Err(ErrorKind::Interrupted.into());
        let mut stream = Stream::new(Pieces(vec![interrupted, Ok(b"after".to_vec())]), 100);
        assert_eq!(stream.drain().ok(), Some(true));
        assert_eq!(stream.bytes, b"after");
        let broken = Err(ErrorKind::BrokenPipe.into());
        let mut torn = Stream::new(Pieces(vec![broken]), 100);
        let fault = torn.drain().map_err(|error| error.kind());
        assert_eq!(fault, Err(ErrorKind::BrokenPipe));
    }
}
