use alacritty_terminal::Term;
use alacritty_terminal::term::TermMode;
use alacritty_terminal::vte::ansi::CursorShape as LibraryShape;
use flux_cells::{Cursor, CursorShape};

use crate::said_once::SaidOnce;

// A cursor the library should never give: a place on no screen, or
// a shape no program can ask for. Either is a bug, of the library's
// or of this file's, and is said: once a screen each, as the cursor
// is read at every frame.
#[derive(Debug)]
pub(crate) struct NoSuchCursor {
    place: SaidOnce,
    shape: SaidOnce,
}

impl NoSuchCursor {
    pub(crate) const fn new() -> Self {
        Self {
            place: SaidOnce::new(),
            shape: SaidOnce::new(),
        }
    }
}

// Where the cursor of the screen in front is, whether its program
// shows it, and the shape the program asked for. The place is the
// library's own, the cell the next character goes in. After a
// character in the last column that is still the last column: the
// library keeps the cursor there and wraps only when the next
// character comes.
pub(crate) fn cursor<T>(term: &Term<T>, no_such: &NoSuchCursor) -> Cursor {
    let point = term.grid().cursor.point;
    let cursor = Cursor::at(
        within(point.column.0, "column", no_such),
        within(point.line.0, "row", no_such),
    );
    let cursor = match asked(term.cursor_style().shape, no_such) {
        Some(shape) => cursor.asking(shape),
        None => cursor,
    };
    if term.mode().contains(TermMode::SHOW_CURSOR) {
        cursor
    } else {
        cursor.hidden()
    }
}

// The library keeps its cursor on the screen, so its column and its
// row are each a `u16`, as the screen's size is.
fn within<N: TryInto<u16> + Copy + std::fmt::Debug>(
    place: N,
    what: &str,
    no_such: &NoSuchCursor,
) -> u16 {
    place.try_into().unwrap_or_else(|_| {
        no_such.place.say(|| {
            log::error!(
                "the cursor's {what} is {place:?}, which is on no screen: such a place is \
                 taken as 0, and this screen says so no more"
            );
        });
        0
    })
}

// A blinking shape is its steady one: the library keeps whether it
// blinks beside the shape, and that is not read yet.
fn asked(shape: LibraryShape, no_such: &NoSuchCursor) -> Option<CursorShape> {
    match shape {
        LibraryShape::Block => Some(CursorShape::Block),
        LibraryShape::Underline => Some(CursorShape::Underline),
        LibraryShape::Beam => Some(CursorShape::Bar),
        // `SHAPE_NOT_ASKED`'s: the library's shape until a program
        // asks for one, and again once it takes its asking back.
        LibraryShape::HollowBlock => None,
        // The library's word for a cursor its program hid, which it
        // gives whoever draws and never keeps as a shape.
        LibraryShape::Hidden => {
            no_such.shape.say(|| {
                log::error!(
                    "the cursor's shape is the library's Hidden, which no program can ask \
                     for: it is taken as none asked for, and this screen says so no more"
                );
            });
            None
        }
    }
}

#[cfg(test)]
mod tests {
    use alacritty_terminal::vte::ansi::CursorShape as LibraryShape;
    use flux_testlog::{at, logged};
    use log::Level;

    use super::{NoSuchCursor, asked, within};

    const NO_SUCH_SHAPE: &str = "the cursor's shape is the library's Hidden, which no program \
        can ask for: it is taken as none asked for, and this screen says so no more";
    const NO_SUCH_ROW: &str = "the cursor's row is -3, which is on no screen: such a place is \
        taken as 0, and this screen says so no more";

    #[test]
    fn a_shape_no_program_can_ask_for_is_none_asked_for_and_an_error_in_the_log() {
        let screen = NoSuchCursor::new();
        let (shape, lines) = logged(|| asked(LibraryShape::Hidden, &screen));
        assert_eq!(shape, None);
        assert_eq!(at(&lines, Level::Error), [NO_SUCH_SHAPE]);
        let (not_asked, nothing_said) =
            logged(|| asked(LibraryShape::HollowBlock, &NoSuchCursor::new()));
        assert_eq!(not_asked, None);
        assert!(
            nothing_said.is_empty(),
            "the shape of none asked for: {nothing_said:?}"
        );
    }

    #[test]
    fn a_place_on_no_screen_is_taken_as_0_and_is_an_error_in_the_log() {
        let screen = NoSuchCursor::new();
        let (row, lines) = logged(|| within(-3_i32, "row", &screen));
        assert_eq!(row, 0);
        assert_eq!(at(&lines, Level::Error), [NO_SUCH_ROW]);
        let (column, nothing_said) = logged(|| within(79_usize, "column", &NoSuchCursor::new()));
        assert_eq!(column, 79);
        assert!(nothing_said.is_empty(), "{nothing_said:?}");
    }

    // The cursor is read at every frame. A place and a shape are
    // two things to say, and each screen says them for itself.
    #[test]
    fn a_second_reading_of_such_a_cursor_adds_no_line_and_another_screen_says_its_own() {
        let screen = NoSuchCursor::new();
        let ((), lines) = logged(|| {
            for _ in 0_u8..3 {
                assert_eq!(within(-3_i32, "row", &screen), 0);
                assert_eq!(within(70_000_usize, "column", &screen), 0);
                assert_eq!(asked(LibraryShape::Hidden, &screen), None);
            }
        });
        assert_eq!(at(&lines, Level::Error), [NO_SUCH_ROW, NO_SUCH_SHAPE]);
        let ((), later) = logged(|| {
            assert_eq!(within(-3_i32, "row", &screen), 0);
            assert_eq!(asked(LibraryShape::Hidden, &screen), None);
        });
        assert!(later.is_empty(), "nor a reading after that: {later:?}");
        let another = NoSuchCursor::new();
        let (_, of_another) = logged(|| asked(LibraryShape::Hidden, &another));
        assert_eq!(at(&of_another, Level::Error), [NO_SUCH_SHAPE]);
    }
}
