use std::fmt;

use alacritty_terminal::Term;
use alacritty_terminal::term::{Config, Osc52, TermMode};
use alacritty_terminal::vte::ansi::Processor;
use flux_cells::Row;
use flux_math::GridSize;

use crate::constants::HISTORY_ROWS;
use crate::feed::Feed;
use crate::finder::{Finder, Found};
use crate::happened::Screen;
use crate::listener::{Answers, Listener, listener};
use crate::modes::Modes;
use crate::never_holds::NeverHolds;
use crate::rows::rows;
use crate::size::{Lines, held};

// The screen a program can reach: the grid it writes on, the modes
// it sets, and the alternate screen behind it. Bytes come in through
// `feed` and nowhere else. It reads no clock, file or environment
// and starts no thread: the same bytes give the same screen.
pub struct ScreenBuffer {
    term: Term<Listener>,
    processor: Processor<NeverHolds>,
    finder: Finder,
    answers: Answers,
    size: GridSize,
}

impl ScreenBuffer {
    #[must_use]
    pub fn new(size: GridSize) -> Self {
        let size = held(size);
        let config = Config {
            scrolling_history: HISTORY_ROWS,
            // An OSC is told with nothing read into it, a clipboard
            // request among them: the library is not to read one
            // as well.
            osc52: Osc52::Disabled,
            // Off, so a program that asks for the Kitty keyboard
            // protocol is not answered and takes the terminal as
            // having none. The library keeps each set of flags a
            // program pushes, and at the 4,096th push of them it
            // panics: it stays off until the step that holds a
            // program to fewer.
            kitty_keyboard: false,
            ..Config::default()
        };
        let (listener, answers) = listener();
        Self {
            term: Term::new(config, &Lines(size), listener),
            processor: Processor::new(),
            finder: Finder::default(),
            answers,
            size,
        }
    }

    // The library's own resize, for now: a narrower or a wider main
    // screen wraps its lines again, an alternate screen is cut or
    // padded, and a shorter screen keeps the cursor's row by letting
    // rows go off the top. The main screen's rows that go off the
    // top are kept, up to `HISTORY_ROWS`, and a larger screen takes
    // them back.
    pub fn resize(&mut self, size: GridSize) {
        let size = held(size);
        if size == self.size {
            return;
        }
        self.term.resize(Lines(size));
        self.size = size;
    }

    pub const fn feed<'a>(&'a mut self, bytes: &'a [u8]) -> Feed<'a> {
        Feed::new(self, bytes)
    }

    // The size the screen really has, which is not always the one
    // it was told: the library takes no less than two columns and
    // one row. Whoever tells a PTY its size must tell it this one,
    // or a program draws for a screen that is not there.
    #[must_use]
    pub const fn size(&self) -> GridSize {
        self.size
    }

    // A row for each row of the screen in front, top first.
    #[must_use]
    pub fn rows(&self) -> Vec<Row> {
        rows(self.term.grid())
    }

    #[must_use]
    pub fn in_front(&self) -> Screen {
        if self.term.mode().contains(TermMode::ALT_SCREEN) {
            Screen::Alternate
        } else {
            Screen::Main
        }
    }

    #[must_use]
    pub fn modes(&self) -> Modes {
        Modes {
            app_cursor: self.term.mode().contains(TermMode::APP_CURSOR),
        }
    }

    pub(crate) fn find(&mut self, bytes: &[u8], found: &mut Vec<Found>) -> usize {
        self.finder.read(bytes, found)
    }

    pub(crate) fn show(&mut self, bytes: &[u8]) {
        self.processor.advance(&mut self.term, bytes);
    }

    pub(crate) fn answers(&self) -> Vec<Vec<u8>> {
        self.answers.take()
    }
}

// Its size and which screen is in front, and nothing a program
// wrote.
impl fmt::Debug for ScreenBuffer {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.debug_struct("ScreenBuffer")
            .field("size", &self.size)
            .field("in_front", &self.in_front())
            .finish_non_exhaustive()
    }
}

#[cfg(test)]
mod tests {
    use flux_math::GridSize;

    use super::ScreenBuffer;
    use crate::constants::HISTORY_ROWS;

    // Ten more lines than the bound and the screen's one row hold,
    // each on a row of its own, on a screen then made tall enough
    // for all of them.
    #[test]
    fn as_many_rows_as_the_bound_are_kept_above_the_screen_and_no_more() {
        let lines = HISTORY_ROWS + 11;
        let written = (1..=lines)
            .map(|number| number.to_string())
            .collect::<Vec<_>>()
            .join("\r\n");
        let mut screen = ScreenBuffer::new(GridSize {
            columns: 10,
            rows: 1,
        });
        let mut feed = screen.feed(written.as_bytes());
        while feed.step().is_some() {}
        drop(feed);
        screen.resize(GridSize {
            columns: 10,
            rows: u16::try_from(lines).expect("a bound a screen can be taller than"),
        });
        let back = screen
            .rows()
            .iter()
            .filter(|row| !row.cells().is_empty())
            .count();
        assert_eq!(back, HISTORY_ROWS + 1, "those kept, and the screen's own");
    }
}
