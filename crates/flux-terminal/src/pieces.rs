use crate::constants::{BYTES_FED_WHOLE, ROWS_A_PIECE};

// The pieces a read is fed in, each tended after (`waits.rs`), so that
// no more than a thousand rows leave the screen between two tendings.
//
// The library keeps a thousand rows it has let go of, to give to the
// next that leave the screen, and frees them all the moment it has
// more (`MAX_CACHE_SIZE`, `grid/storage.rs`). A flood whose rows are
// left above the screen lets go of as many at each tending as left
// since the last. Under a thousand, those are the rows given out
// next. Over it, every row is allocated as it leaves and freed as it
// is let go, and a flood of short lines costs four times as much.
//
// A Mac's PTY gives 1024 bytes a read, so only blank lines come to
// that there, and a read so short is fed whole and not looked at:
// nothing is added to what every read on a Mac costs. Linux's gives
// several times as much.
//
// What may leave is counted and not known: a row for each line feed,
// and one for each row's worth of bytes, as a character is a byte at
// least for each column it takes. The few other ways a row leaves (a
// scroll, an index) are not counted. It is a matter of speed alone:
// fed in any pieces, a terminal comes to the same.
pub(crate) fn pieces(read: &[u8], columns: u16) -> Pieces<'_> {
    Pieces {
        rest: read,
        columns: usize::from(columns).max(1),
        line_feeds: None,
    }
}

pub(crate) struct Pieces<'a> {
    rest: &'a [u8],
    columns: usize,
    // How many line feeds `rest` holds, once they have been counted.
    // Counted anew for each piece, a read of 64 KB of short lines
    // was read over thirty times.
    line_feeds: Option<usize>,
}

impl<'a> Iterator for Pieces<'a> {
    type Item = &'a [u8];

    fn next(&mut self) -> Option<&'a [u8]> {
        if self.rest.is_empty() {
            return None;
        }
        let length = self.length();
        let (piece, rest) = self.rest.split_at_checked(length).unwrap_or_else(|| {
            log::error!(
                "a piece of {length} bytes was cut of the {} left: they are fed as one",
                self.rest.len()
            );
            (self.rest, &[])
        });
        self.rest = rest;
        Some(piece)
    }
}

impl Pieces<'_> {
    // How much of `rest` is fed next: all of it, where no more rows
    // may leave than a piece's twice over, which is nearly every
    // read. Else as far as the line feed that is a piece's last, and
    // no further than as many rows' worth of bytes. Its line feeds
    // are counted only where its length alone does not settle it,
    // and once: those of each piece cut are taken from the count.
    fn length(&mut self) -> usize {
        let rest = self.rest;
        if rest.len() <= BYTES_FED_WHOLE {
            return rest.len();
        }
        let wraps = rest.len() / self.columns;
        if wraps <= ROWS_A_PIECE * 2 {
            let ends = *self.line_feeds.get_or_insert_with(|| line_feeds(rest));
            if wraps + ends <= ROWS_A_PIECE * 2 {
                return rest.len();
            }
        }
        let most = rest.len().min(ROWS_A_PIECE.saturating_mul(self.columns));
        let mut passed = 0_usize;
        let length = rest
            .iter()
            .take(most)
            .position(|byte| {
                passed += usize::from(*byte == b'\n');
                passed == ROWS_A_PIECE
            })
            .map_or(most, |at| at + 1);
        self.line_feeds = self.line_feeds.map(|ends| ends.saturating_sub(passed));
        length
    }
}

// Counted some bytes at a time into one byte, too few to pass what
// it holds, so the compiler counts sixteen at a step. Counted a byte
// at a time, it was a twentieth more work for all that is read.
fn line_feeds(bytes: &[u8]) -> usize {
    bytes
        .chunks(COUNTED_AT_ONCE)
        .map(|some| {
            let ends = some.iter().fold(0_u8, |ends, byte| {
                ends.wrapping_add(u8::from(*byte == b'\n'))
            });
            usize::from(ends)
        })
        .sum()
}

// Under 256, and a whole number of the compiler's steps.
const COUNTED_AT_ONCE: usize = 240;

#[cfg(test)]
mod tests {
    use super::{line_feeds, pieces};
    use crate::constants::{BYTES_FED_WHOLE, ROWS_A_PIECE};

    const COLUMNS: u16 = 10;

    // The cut with every line feed counted anew for each piece.
    fn counted_each_time(mut rest: &[u8], columns: usize) -> Vec<&[u8]> {
        let mut cut = Vec::new();
        while !rest.is_empty() {
            let wraps = rest.len() / columns;
            let whole =
                rest.len() <= BYTES_FED_WHOLE || wraps + line_feeds(rest) <= ROWS_A_PIECE * 2;
            let most = rest.len().min(ROWS_A_PIECE * columns);
            let length = if whole {
                rest.len()
            } else {
                rest.iter()
                    .take(most)
                    .enumerate()
                    .filter(|(_, byte)| **byte == b'\n')
                    .nth(ROWS_A_PIECE - 1)
                    .map_or(most, |(at, _)| at + 1)
            };
            let (piece, left) = rest.split_at(length);
            cut.push(piece);
            rest = left;
        }
        cut
    }

    #[test]
    fn line_feeds_counted_once_cut_a_read_where_those_counted_each_time_do() {
        let mut seed = 7_u32;
        let mut next = || {
            seed = seed.wrapping_mul(1_664_525).wrapping_add(1_013_904_223);
            usize::try_from(seed >> 16_u32).unwrap()
        };
        for columns in [1_u16, 3, 10, 80, 300] {
            for _ in 0..6_u8 {
                let mut read = Vec::new();
                for _ in 0..next() % 12 {
                    let line = vec![b'a'; next() % 7 * (next() % 90)];
                    let lines = next() % 400;
                    for _ in 0..lines {
                        read.extend_from_slice(&line);
                        read.push(b'\n');
                    }
                    read.extend(vec![b'b'; next() % 3 * (next() % 9_000)]);
                }
                assert_eq!(
                    pieces(&read, columns).collect::<Vec<_>>(),
                    counted_each_time(&read, usize::from(columns)),
                    "{} bytes at {columns} columns",
                    read.len()
                );
            }
        }
    }

    #[test]
    fn a_read_that_may_move_a_thousand_rows_is_one_piece_and_a_row_more_is_cut() {
        let ends = vec![b'\n'; ROWS_A_PIECE];
        let wraps = vec![b'a'; ROWS_A_PIECE * usize::from(COLUMNS) - ROWS_A_PIECE];
        let read = [ends, wraps].concat();
        let longer = [b"\n", read.as_slice()].concat();

        assert_eq!(
            pieces(&read, COLUMNS).collect::<Vec<_>>(),
            [read.as_slice()]
        );
        assert_eq!(pieces(&longer, COLUMNS).count(), 2);
        assert_eq!(pieces(&[], COLUMNS).count(), 0, "and no read is none");
    }

    #[test]
    fn a_read_as_short_as_a_macs_is_one_piece_whatever_is_in_it() {
        let read = vec![b'\n'; BYTES_FED_WHOLE];
        let longer = vec![b'\n'; BYTES_FED_WHOLE + 1];

        assert_eq!(pieces(&read, COLUMNS).count(), 1);
        assert_eq!(
            pieces(&longer, COLUMNS)
                .map(<[u8]>::len)
                .collect::<Vec<_>>(),
            [ROWS_A_PIECE, BYTES_FED_WHOLE + 1 - ROWS_A_PIECE],
            "a piece, and then what is left is as short"
        );
    }

    #[test]
    fn a_read_of_more_lines_is_cut_after_a_line_feed_into_pieces_of_as_many_as_one_may_have() {
        let read = b"1\r\n".repeat(ROWS_A_PIECE * 4);

        let cut: Vec<_> = pieces(&read, COLUMNS).collect();

        assert_eq!(cut.concat(), read, "every byte, in its order");
        assert_eq!(
            cut.iter()
                .map(|piece| line_feeds(piece))
                .collect::<Vec<_>>(),
            [ROWS_A_PIECE; 4]
        );
        assert!(cut.iter().all(|piece| piece.ends_with(b"\n")));
    }

    #[test]
    fn a_line_with_no_end_is_cut_at_as_many_rows_of_it() {
        let a_piece = ROWS_A_PIECE * usize::from(COLUMNS);
        let read = vec![b'a'; a_piece * 4];

        let cut: Vec<_> = pieces(&read, COLUMNS).collect();

        assert_eq!(cut.concat(), read, "every byte, in its order");
        assert_eq!(
            cut.iter().map(|piece| piece.len()).collect::<Vec<_>>(),
            [a_piece, a_piece, a_piece * 2],
            "and what is left once a thousand rows of it are is one piece"
        );
    }
}
