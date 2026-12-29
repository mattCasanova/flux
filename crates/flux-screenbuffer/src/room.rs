use flux_math::GridSize;

use crate::constants::{HISTORY_ROWS, LINE_ROWS_HELD};
use crate::finder::Pushes;

// The most rows a sequence the parser found can move off the main
// screen's top, on a screen of this size. A scroll and a delete of
// lines are held to the screen's rows by the library
// (`scroll_up_relative` and `delete_lines`, `term/mod.rs`). An erase
// moves the screen's rows, down to the last with anything on it
// (`clear_viewport`, `grid/mod.rs`). A character typed again leaves
// a row for the next at each wrap, and wraps once at most; the
// fewest characters a row holds is half its columns, of wide ones,
// and never none, as the library has two columns at least.
pub(crate) fn most(pushes: Pushes, size: GridSize) -> usize {
    match pushes {
        Pushes::Rows(rows) => usize::from(rows.min(size.rows)),
        Pushes::Screen => usize::from(size.rows),
        Pushes::Characters(characters) => {
            usize::from(characters).div_ceil(usize::from(size.columns / 2).max(1))
        }
    }
}

// What the feed is about to show the library: bytes of which each
// moves one row off the screen's top at most (a line feed does, and
// a character that wraps), or the one last byte of a sequence that
// may move this many.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(crate) enum Piece {
    Bytes(usize),
    Pusher(usize),
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(crate) enum Next {
    // Show this many bytes of the piece.
    Show(usize),
    // Show a pusher's byte with the library's bound out of its way.
    ShowUnbounded,
    // Show this many bytes with the bound out of the way, and put
    // it back at once: whoever was told that rows wait did not
    // lift, and the rows this leaves past the bound go, counted.
    ShowAndLose(usize),
    // Say first that rows wait.
    Ask,
}

// How many rows a screen keeps above it, and from how many waiting
// there it says that rows wait. A screen that nobody leaves rows
// above keeps `HISTORY_ROWS` and says so from `LINE_ROWS_HELD`: a
// lift then takes some of them. One that rows are left above from
// one feed to the next keeps as many more as may be left there, and
// says so only once more than that wait: until then whoever is told
// would let none go.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(crate) struct Limits {
    pub(crate) bound: usize,
    pub(crate) said_from: usize,
}

impl Limits {
    // `left` rows may be left waiting from one feed to the next.
    pub(crate) const fn leaving(left: usize) -> Self {
        Self {
            bound: left + HISTORY_ROWS,
            said_from: left + LINE_ROWS_HELD,
        }
    }
}

// What to do with a piece while `waiting` rows wait above the main
// screen, so that no row is pushed past the library's bound before
// whoever lifts was told. `asked` is that rows were said to wait
// and none was lifted since: whoever is told does not lift, and
// the rows go past the bound as they always did, but with the bound
// out of the way while they do, so that the screen can say how many
// went (`ScreenBuffer::lost`).
//
// A piece that cannot push more rows than there is room for is
// shown. Else, with as many rows waiting as it is said from, whoever
// is told takes some of them, so rows are said to wait. With fewer,
// none may be taken: of bytes, as many are shown as there is room
// for rows, which is more than half of `HISTORY_ROWS`; and a pusher
// of more rows than that is shown with the bound out of its way.
pub(crate) const fn next(piece: Piece, waiting: usize, asked: bool, limits: Limits) -> Next {
    let room = limits.bound.saturating_sub(waiting);
    let (bytes, most) = match piece {
        Piece::Bytes(bytes) => (bytes, bytes),
        Piece::Pusher(rows) => (1, rows),
    };
    if most <= room {
        Next::Show(bytes)
    } else if asked {
        Next::ShowAndLose(bytes)
    } else if waiting >= limits.said_from {
        Next::Ask
    } else {
        match piece {
            Piece::Bytes(_) => Next::Show(room),
            Piece::Pusher(_) => Next::ShowUnbounded,
        }
    }
}

#[cfg(test)]
mod tests {
    use flux_math::GridSize;

    use super::{Limits, Next, Piece, most, next};
    use crate::constants::ROWS_HELD;
    use crate::finder::Pushes;

    // A screen nobody leaves rows above, and two that rows are left
    // above: the fewest, and the most.
    const LIMITS: [Limits; 3] = [
        Limits::leaving(0),
        Limits::leaving(1),
        Limits::leaving(ROWS_HELD),
    ];

    #[test]
    fn a_piece_is_shown_whole_while_there_is_room_for_every_row_it_could_push() {
        for limits in LIMITS {
            for waiting in [0, 1, limits.said_from, limits.bound - 1] {
                let room = limits.bound - waiting;
                assert_eq!(
                    next(Piece::Bytes(room), waiting, false, limits),
                    Next::Show(room)
                );
                assert_eq!(
                    next(Piece::Pusher(room), waiting, false, limits),
                    Next::Show(1)
                );
            }
            assert_eq!(
                next(Piece::Bytes(0), limits.bound, false, limits),
                Next::Show(0)
            );
        }
    }

    #[test]
    fn one_row_more_than_there_is_room_for_is_asked_about_where_a_lift_would_take_rows() {
        for limits in LIMITS {
            for waiting in [limits.said_from, limits.bound - 1, limits.bound] {
                let room = limits.bound - waiting;
                assert_eq!(
                    next(Piece::Bytes(room + 1), waiting, false, limits),
                    Next::Ask
                );
                assert_eq!(
                    next(Piece::Pusher(room + 1), waiting, false, limits),
                    Next::Ask
                );
            }
        }
    }

    // Too few rows wait for whoever is told to be sure of taking any,
    // so to ask would be to ask for ever.
    #[test]
    fn with_few_rows_waiting_bytes_are_cut_to_the_room_and_a_pusher_has_the_bound_out_of_its_way() {
        for limits in LIMITS {
            for waiting in [0, 1, limits.said_from - 1] {
                let room = limits.bound - waiting;
                assert_eq!(
                    next(Piece::Bytes(room + 1), waiting, false, limits),
                    Next::Show(room)
                );
                assert!(room > 0);
                assert_eq!(
                    next(Piece::Pusher(room + 1), waiting, false, limits),
                    Next::ShowUnbounded
                );
            }
        }
    }

    #[test]
    fn whoever_was_asked_and_did_not_lift_is_shown_the_piece_whole_and_loses_what_does_not_fit() {
        for limits in LIMITS {
            for waiting in [0, limits.said_from, limits.bound, limits.bound + 9] {
                assert_eq!(
                    next(Piece::Bytes(70_000), waiting, true, limits),
                    Next::ShowAndLose(70_000)
                );
                assert_eq!(
                    next(Piece::Pusher(70_000), waiting, true, limits),
                    Next::ShowAndLose(1)
                );
            }
            assert_eq!(
                next(Piece::Bytes(9), limits.bound - 9, true, limits),
                Next::Show(9)
            );
        }
    }

    #[test]
    fn a_sequence_pushes_no_more_rows_than_the_screen_lets_it() {
        let size = GridSize {
            columns: 5,
            rows: 3,
        };
        assert_eq!(most(Pushes::Rows(2), size), 2);
        assert_eq!(most(Pushes::Rows(999), size), 3);
        assert_eq!(most(Pushes::Screen, size), 3);
        assert_eq!(most(Pushes::Characters(4), size), 2);
        assert_eq!(most(Pushes::Characters(5), size), 3);
        let narrow = GridSize {
            columns: 2,
            rows: 3,
        };
        assert_eq!(most(Pushes::Characters(7), narrow), 7);
    }
}
