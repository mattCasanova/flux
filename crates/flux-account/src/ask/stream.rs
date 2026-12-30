use std::io::{self, ErrorKind, Read};

use crate::constants::READ_AT_ONCE;

// What a program prints, read as it comes and kept up to so much.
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

    // What is there now. True when any of it was kept. It stops at the
    // first read past the most kept: whoever waits stops the program then.
    pub(super) fn drain(&mut self) -> io::Result<bool> {
        let mut buffer = [0_u8; READ_AT_ONCE];
        let mut came = false;
        while !self.ended && !self.is_over {
            match self.socket.read(&mut buffer) {
                Ok(0) => self.ended = true,
                Ok(count) => {
                    let read = buffer.iter().take(count);
                    let room = self.most.saturating_sub(self.bytes.len());
                    came |= room > 0;
                    self.is_over = read.len() > room;
                    self.bytes.extend(read.take(room));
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

    #[test]
    fn what_comes_is_kept_up_to_the_most_and_no_more_is_read_past_it() {
        let pieces = [&b"one "[..], b"two", b"three", b"never read"];
        let pieces = pieces.iter().map(|piece| Ok(piece.to_vec())).collect();
        let mut stream = Stream::new(Pieces(pieces), 9);
        assert_eq!(stream.drain().ok(), Some(true));
        assert_eq!(stream.bytes, b"one twoth");
        assert!(stream.is_over);
        assert_eq!(stream.socket.0.len(), 1);
    }

    #[test]
    fn a_read_that_was_interrupted_is_made_again_and_another_fault_is_said() {
        let interrupted = Err(ErrorKind::Interrupted.into());
        let mut stream = Stream::new(Pieces(vec![interrupted, Ok(b"after".to_vec())]), 100);
        assert_eq!(stream.drain().ok(), Some(true));
        assert_eq!(
            (stream.bytes.as_slice(), stream.is_over),
            (&b"after"[..], false)
        );
        let broken = Err(ErrorKind::BrokenPipe.into());
        let mut torn = Stream::new(Pieces(vec![broken]), 100);
        let fault = torn.drain().map_err(|error| error.kind());
        assert_eq!(fault, Err(ErrorKind::BrokenPipe));
    }
}
