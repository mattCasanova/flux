use flux_cells::{Cursor, CursorShape};
use flux_core_parser::CursorShape as CoreShape;
use flux_core_screenbuffer::{Modes, ScreenBuffer as Core};

use crate::said_once::SaidOnce;

// A cursor the core should never give: a place on no screen. It is
// a bug, of the core's or of this file's, and is said: once a
// screen, as the cursor is read at every frame.
#[derive(Debug)]
pub(crate) struct NoSuchCursor {
    place: SaidOnce,
}

impl NoSuchCursor {
    pub(crate) const fn new() -> Self {
        Self {
            place: SaidOnce::new(),
        }
    }
}

// Where the cursor of the screen in front is, whether its program
// shows it, and the shape the program asked for. The place is the
// cell the next character goes in. After a character in the last
// column that is still the last column: the core keeps the cursor
// there and wraps only when the next character comes.
pub(crate) fn cursor(core: &Core, no_such: &NoSuchCursor) -> Cursor {
    let place = core.cursor();
    let cursor = Cursor::at(
        within(place.column, "column", no_such),
        within(place.row, "row", no_such),
    );
    let cursor = match core.cursor_asked().shape {
        Some(shape) => cursor.asking(asked(shape)),
        None => cursor,
    };
    if core.modes().has(Modes::SHOW_CURSOR) {
        cursor
    } else {
        cursor.hidden()
    }
}

// The core keeps its cursor on the screen, so its column and its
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

// A blinking shape is its steady one: the core keeps whether it
// blinks beside the shape, and that is not read yet.
const fn asked(shape: CoreShape) -> CursorShape {
    match shape {
        CoreShape::Block => CursorShape::Block,
        CoreShape::Underline => CursorShape::Underline,
        CoreShape::Beam => CursorShape::Bar,
    }
}

#[cfg(test)]
mod tests {
    use flux_testlog::{at, logged};
    use log::Level;

    use super::{NoSuchCursor, within};

    const NO_SUCH_ROW: &str = "the cursor's row is -3, which is on no screen: such a place is \
        taken as 0, and this screen says so no more";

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

    // The cursor is read at every frame, and each screen says it
    // for itself.
    #[test]
    fn a_second_reading_of_such_a_cursor_adds_no_line_and_another_screen_says_its_own() {
        let screen = NoSuchCursor::new();
        let ((), lines) = logged(|| {
            for _ in 0_u8..3 {
                assert_eq!(within(-3_i32, "row", &screen), 0);
                assert_eq!(within(70_000_usize, "column", &screen), 0);
            }
        });
        assert_eq!(at(&lines, Level::Error), [NO_SUCH_ROW]);
        let another = NoSuchCursor::new();
        let (_, of_another) = logged(|| within(-3_i32, "row", &another));
        assert_eq!(at(&of_another, Level::Error), [NO_SUCH_ROW]);
    }
}
