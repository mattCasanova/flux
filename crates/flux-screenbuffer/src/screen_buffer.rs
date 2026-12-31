use std::fmt;

use alacritty_terminal::Term;
use alacritty_terminal::grid::Dimensions as _;
use alacritty_terminal::term::TermMode;
use flux_cells::{Cursor, Lifted, Row};
use flux_core_parser::{Parser, Step, Unapplied};
use flux_math::{GridSize, PixelSize};

use crate::bound::Bound;
use crate::cursor::{NoSuchCursor, cursor};
use crate::feed::Feed;
use crate::found::{Found, found};
use crate::happened::{Cleared, Screen};
use crate::held::{Counted, Waiting};
use crate::lift::{above, lift, past_the_bound};
use crate::listener::{Answers, Listener, TitleNow, Titles, listener};
use crate::modes::Modes;
use crate::on_screen::{DownTo, lift_on_screen};
use crate::prompt::{InLine, Prompt};
use crate::room::Limits;
use crate::rows::rows_from;
use crate::settings::settings;
use crate::sink::ToLibrary;
use crate::size::{Lines, held};
use crate::style::Unasked;

// The screen a program can reach: the grid it writes on, the modes
// it sets, and the alternate screen behind it. Bytes come in through
// `feed` and nowhere else. It reads no clock, file or environment
// and starts no thread: the same bytes give the same screen.
pub struct ScreenBuffer {
    term: Term<Listener>,
    parser: Parser,
    answers: Answers,
    titles: Titles,
    size: GridSize,
    unasked: Unasked,
    no_such_cursor: NoSuchCursor,
    bound: Bound,
    lost: usize,
    // While a shell is at a prompt, or draws one.
    prompt: Option<Prompt>,
    // The lines among the rows that wait above it (`held.rs`).
    counted: Counted,
}

impl ScreenBuffer {
    #[must_use]
    pub fn new(size: GridSize) -> Self {
        Self::made(size, false)
    }

    // A screen above which rows are left waiting from one feed to the
    // next, by one who makes nothing of them until it must and lets
    // the oldest go unread (`Feed::waiting`, `Feed::let_go`). It keeps
    // more of them than another, as many more as may be left there
    // (`held.rs`), and says that rows wait only past that many.
    #[must_use]
    pub fn with_rows_waiting(size: GridSize) -> Self {
        Self::made(size, true)
    }

    fn made(size: GridSize, rows_wait: bool) -> Self {
        let size = held(size);
        let (listener, answers, titles) = listener();
        let counted = Counted::new(rows_wait);
        let bound = Bound::new(settings(), counted.limits(size).bound);
        Self {
            term: Term::new(bound.at_the_start(), &Lines(size), listener),
            parser: Parser::new(),
            answers,
            titles,
            size,
            unasked: Unasked::new(),
            no_such_cursor: NoSuchCursor::new(),
            bound,
            lost: 0,
            prompt: None,
            counted,
        }
    }

    // The whole screen's pixels as its PTY is told them, 0 by 0 where
    // not known: what a program that asks the terminal (`CSI 14 t`)
    // is answered, so it reads one size whichever way it asks.
    pub const fn pixels_are(&mut self, screen: PixelSize) {
        self.answers.pixels_are(screen);
    }

    // The library's own resize: a narrower or a wider main screen
    // wraps its lines again, an alternate screen is cut or padded,
    // and a shorter screen keeps the cursor's row by letting rows go
    // off the top. The main screen's rows that go off the top wait
    // above it, and a larger screen takes them back.
    //
    // It gives the rows the new size moved past the library's
    // bound, oldest first, taken out of the screen as a lift takes
    // them: the bound is out of the library's way while it works.
    // They are rows at the width of the moment they went, and where
    // they end is where the bound fell, so the last may say its
    // line goes on: the rest of that line waits above the screen,
    // and comes with a later lift or a later new size. Whoever
    // drops what this gives has the screen it always had, as the
    // library dropped those rows itself.
    //
    // New rows and new columns are told one after the other, the
    // rows first, as the library itself does them (`Grid::resize`,
    // `grid/resize.rs`), and the rows past the bound are taken out
    // between the two: they are where the wrapping would start
    // from, so with them still there the lines above the screen
    // would be cut at other places than they always were.
    //
    // Behind the alternate screen the main one is out of reach, so
    // its rows past the bound can be neither given nor counted:
    // this gives none, and the bound stays out of the way until the
    // main screen is back (`settle`), with nothing lost meanwhile.
    #[must_use = "these rows are in no store but this one: dropped, they are gone as they always were"]
    pub fn resize(&mut self, size: GridSize) -> Vec<Row> {
        let size = held(size);
        if size == self.size {
            return Vec::new();
        }
        // What a byte fed before left past the bound, and nobody
        // lifted.
        let mut past = self.past_the_bound();
        self.counted.forget();
        let prompt_up = self.prompt_lines_up();
        let cursor = prompt_up.map(|_| InLine::of_the_cursor(self.term.grid()));
        self.unbind();
        if size.rows != self.size.rows && size.columns != self.size.columns {
            self.size.rows = size.rows;
            self.term.resize(Lines(self.size));
            past.extend(self.past_the_bound());
        }
        self.term.resize(Lines(size));
        self.size = size;
        // A wider screen may leave fewer rows waiting: those past
        // its bound are given with the rest.
        self.bound.stands_at(self.limits().bound);
        if let Some(cursor) = cursor {
            cursor.is_kept(&mut self.term, size, &past);
        }
        past.extend(self.past_the_bound());
        self.settle();
        if let Some(prompt) = &mut self.prompt {
            prompt.is_lines_up(self.term.grid(), prompt_up);
        }
        past
    }

    // The rows that have left the main screen's top, taken out of
    // the screen and given, oldest first: to lift is to move, and
    // the screen holds none of them after.
    //
    // Every line given is whole but, it may be, the last: its last
    // row then says that it wraps, and the rest of it comes with a
    // later lift or a later new size. So whoever joins rows into
    // lines always holds one line not yet ended. A line is given
    // open in two cases. In a feed, one of `LINE_ROWS_HELD` rows or
    // more above the screen is given that many rows at a time,
    // counted from its first, so bytes split anywhere give the same
    // rows. And a new size gives whatever it moved past the bound
    // (`resize`), at the width of that moment, so the pieces of one
    // line may be of two widths. Short of those, the rows of a line
    // that goes on onto the screen stay, and the library wraps that
    // line again, with the screen, at a new width.
    //
    // Nothing is lifted while the alternate screen is in front: it
    // keeps no row, and the main screen's wait until it is back.
    // Inside a feed this is `Feed::lift`.
    #[must_use = "to lift is to move: a result dropped is rows in no store"]
    pub fn lift(&mut self) -> Vec<Lifted> {
        if self.in_front() == Screen::Alternate {
            return Vec::new();
        }
        let waiting = self.term.grid().history_size();
        let most = self
            .prompt
            .as_ref()
            .map_or(waiting, |prompt| prompt.may_go(waiting));
        let rows = lift(&mut self.term, &self.bound, &self.unasked, most);
        self.oldest_went(rows.len());
        self.settle();
        rows
    }

    pub(crate) fn limits(&self) -> Limits {
        self.counted.limits(self.size)
    }

    // `Feed::waiting`.
    pub(crate) fn count_waiting(&mut self) -> Option<Waiting> {
        let drawn = self.prompt.is_some();
        (self.in_front() == Screen::Main)
            .then(|| self.counted.waiting(self.term.grid(), self.size, drawn))
    }

    // `Feed::let_go`.
    pub(crate) fn let_go(&mut self, lines: usize) -> usize {
        if self.in_front() == Screen::Alternate {
            return 0;
        }
        let prompt = self.prompt.as_mut();
        let gone = self
            .counted
            .let_go(&mut self.term, &self.bound, lines, prompt);
        self.settle();
        gone
    }

    // For a pane's own clear, at its shell's prompt: every row that
    // waits and then the screen's rows above the one the prompt starts
    // on, as `Feed::lift_above_cursor` gives them. The prompt's row
    // becomes the first, with all that is under it. A shell goes back
    // to its prompt by counting rows up from its cursor, so it finds
    // it there. None with the alternate screen in front, and where no
    // prompt starts on the screen.
    #[must_use = "to lift is to move: a result dropped is rows in no store"]
    pub fn lift_above_prompt(&mut self) -> Option<Vec<Row>> {
        let row = self.prompt_row()?;
        self.lift_on_screen(DownTo::Prompt(row))
    }

    // The rows that wait and then the screen's own, down to a place
    // on it. Down to the cursor or the last row written it is a
    // feed's alone (`Feed::lift_above_cursor`, `Feed::lift_all`), as
    // it is for a mark, and outside a feed the screen may be past the
    // mark's byte.
    pub(crate) fn lift_on_screen(&mut self, down_to: DownTo) -> Option<Vec<Row>> {
        if self.in_front() == Screen::Alternate {
            return None;
        }
        let rows = lift_on_screen(&mut self.term, &self.bound, &self.unasked, down_to);
        self.oldest_went(rows.len());
        self.settle();
        Some(rows)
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
        self.rows_from(0)
    }

    #[must_use]
    pub fn rows_from(&self, first: usize) -> Vec<Row> {
        rows_from(self.term.grid(), &self.unasked, first)
    }

    // The newest rows that wait above the main screen, so many at most,
    // oldest first, and not lifted. None with the alternate one in front.
    #[must_use]
    pub fn above(&self, most: usize) -> Vec<Row> {
        if self.in_front() == Screen::Alternate {
            return Vec::new();
        }
        above(self.term.grid(), &self.unasked, most)
    }

    // How many rows have gone past the bound on what waits above the main
    // screen, since it was made, with nobody having lifted them. They are
    // kept nowhere. For whoever lifts each time it is told
    // (`Happened::RowsWait`) one that is not none is a fault to say.
    #[must_use]
    pub const fn lost(&self) -> usize {
        self.lost
    }

    // The cursor of the screen in front: each screen has its own
    // place, and the one behind keeps its place until it is back.
    #[must_use]
    pub fn cursor(&self) -> Cursor {
        cursor(&self.term, &self.no_such_cursor)
    }

    // Those that wait too, so a line's number by it is the same at any size.
    #[must_use]
    pub fn lines_above_cursor(&self) -> Option<usize> {
        (self.in_front() == Screen::Main).then(|| Prompt::lines_above_cursor(self.term.grid()))
    }

    #[must_use]
    pub fn lines_above_prompt(&self) -> Option<usize> {
        self.prompt_in_front()?.lines_above(self.term.grid())
    }

    // The row of the screen its shell's prompt starts on.
    #[must_use]
    pub fn prompt_row(&self) -> Option<usize> {
        self.prompt_in_front()?.row(self.term.grid())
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
        Modes::of(*self.term.mode(), self.in_front())
    }

    // How many times a program has rung the bell here: a number that only
    // grows, the same however the bytes were split. A reset leaves it.
    #[must_use]
    pub const fn rang(&self) -> u64 {
        self.parser.rang()
    }

    // The parser reads `bytes` as far as the last byte of the first
    // sequence in them that something is found in, else all of them,
    // and the library's screen has all it read but what that sequence
    // does: that waits for `apply`. What was found is added to
    // `found`.
    //
    // The title is given back where these bytes set one, or put one back.
    // The library sends it at each new bound too (`bound.rs`), and what it
    // sent before these is no doing of theirs.
    pub(crate) fn read(
        &mut self,
        bytes: &[u8],
        into: &mut Vec<Found>,
    ) -> (Result<Step, Unapplied>, Option<TitleNow>) {
        let (step, title) = self.fed(|parser, library| parser.next(bytes, library));
        if step.is_ok_and(|step| step.stopped) {
            found(&self.parser, into);
        }
        (step, title)
    }

    // The sequence the parser stopped at, done.
    pub(crate) fn apply(&mut self) -> Option<TitleNow> {
        self.fed(|parser, library| parser.apply(library)).1
    }

    fn fed<T>(
        &mut self,
        read: impl FnOnce(&mut Parser, &mut ToLibrary<'_>) -> T,
    ) -> (T, Option<TitleNow>) {
        let before = self.waiting();
        self.titles.forget();
        let mut library = ToLibrary(&mut self.term, &self.answers);
        let given = read(&mut self.parser, &mut library);
        if let (Some(before), Some(after)) = (before, self.waiting()) {
            self.oldest_went(before.saturating_sub(after));
        } else {
            // Behind the alternate screen the main one's rows are out
            // of sight, whatever is done to them.
            self.counted.forget();
        }
        (given, self.titles.read(&mut self.term))
    }

    // Before the sequence that was found in is done.
    pub(crate) fn about_to(&mut self, found: &[Found]) {
        let draw = found.iter().find_map(|one| match one {
            Found::ErasedBelow(draw) => Some(*draw),
            _ => None,
        });
        if let (Some(draw), Screen::Main, Some(prompt)) = (draw, self.in_front(), &mut self.prompt)
        {
            prompt.is_erased_below(&mut self.term, self.size, draw);
        }
    }

    pub(crate) fn has_done(&mut self, found: &[Found]) {
        let (Screen::Main, Some(prompt)) = (self.in_front(), &mut self.prompt) else {
            return;
        };
        for one in found {
            match one {
                Found::Cleared(Cleared::Screen) | Found::Reset => {
                    prompt.starts_on_a_clear_screen(self.term.grid());
                }
                Found::Up => prompt.holds_the_cursor(self.term.grid_mut()),
                _ => {}
            }
        }
    }

    // By the library's own switch, as mode 1049 does it.
    pub(crate) fn main_to_front(&mut self) -> bool {
        let was_behind = self.in_front() == Screen::Alternate;
        if was_behind {
            self.term.swap_alt();
        }
        was_behind
    }

    pub(crate) fn prompt_starts(&mut self) {
        let mut prompt = Prompt::default();
        if self.in_front() == Screen::Main {
            prompt.starts_here(self.term.grid_mut());
        }
        self.prompt = Some(prompt);
        self.counted.forget();
    }

    pub(crate) const fn prompt_is_left(&mut self) {
        self.prompt = None;
        self.counted.forget();
    }

    fn prompt_lines_up(&self) -> Option<usize> {
        self.prompt_in_front()?.lines_up(self.term.grid())
    }

    fn prompt_in_front(&self) -> Option<&Prompt> {
        self.prompt
            .as_ref()
            .filter(|_| self.in_front() == Screen::Main)
    }

    // The oldest rows that waited are gone, by another way than
    // `let_go`: those left are not the ones counted.
    fn oldest_went(&mut self, count: usize) {
        if count > 0 {
            self.counted.forget();
        }
        if let Some(prompt) = &mut self.prompt {
            prompt.oldest_went(count);
        }
    }

    pub(crate) fn answers(&self) -> Vec<Vec<u8>> {
        self.answers.take()
    }

    // How many rows wait above the main screen. None while the
    // alternate screen is in front: no byte fed moves a row there.
    pub(crate) fn waiting(&self) -> Option<usize> {
        (self.in_front() == Screen::Main).then(|| self.term.grid().history_size())
    }

    // Whether rows wait that go at the next byte fed, unless they
    // are lifted first: those a sequence moved past the bound with
    // it out of the way, or a new size did behind the alternate
    // screen.
    pub(crate) fn is_past_its_bound(&self) -> bool {
        self.in_front() == Screen::Main && self.bound.rows_past(&self.term) > 0
    }

    // Takes the library's bound on the rows above the main screen
    // out of its way, for the one call that follows.
    pub(crate) fn unbind(&mut self) {
        self.bound.move_out_of_the_way(&mut self.term);
    }

    // Puts the bound back. Not while the alternate screen is in
    // front: what a new size moved past the bound behind it waits
    // there until the main screen is back, as it cannot be lifted,
    // or so much as counted, before.
    //
    // The rows still past it go then, and are counted (`lost`):
    // whoever was to lift them was told and did not.
    pub(crate) fn settle(&mut self) {
        if self.in_front() == Screen::Main {
            let went = self.bound.put_back(&mut self.term);
            self.lost += went;
            self.oldest_went(went);
        }
    }

    fn past_the_bound(&mut self) -> Vec<Row> {
        if self.in_front() == Screen::Alternate {
            return Vec::new();
        }
        past_the_bound(&mut self.term, &self.bound, &self.unasked)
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
    use std::iter;

    use alacritty_terminal::index::{Column, Line};
    use alacritty_terminal::vte::ansi::{Color, NamedColor};
    use flux_cells::{CellColor, Row};
    use flux_math::GridSize;
    use flux_testlog::{at, logged};
    use log::Level;

    use super::ScreenBuffer;
    use crate::constants::{HISTORY_ROWS, TITLE_MOST};
    use crate::happened::{Happened, Screen};

    const UNASKED: &str = "a cell's color is the library's DimRed, which no program can ask for: \
                           such cells are in the default color, and this screen says so no more";

    // No sequence leaves such a cell, so only cells colored by hand
    // have one: the first two of the screen's first row.
    fn with_colors_no_program_can_ask_for() -> ScreenBuffer {
        let mut screen = ScreenBuffer::new(GridSize {
            columns: 10,
            rows: 2,
        });
        let mut feed = screen.feed(b"abc");
        while feed.step().is_some() {}
        drop(feed);
        let row = &mut screen.term.grid_mut()[Line(0)];
        row[Column(0)].fg = Color::Named(NamedColor::DimRed);
        row[Column(1)].bg = Color::Named(NamedColor::DimRed);
        screen
    }

    #[test]
    fn a_color_no_program_can_ask_for_is_the_default_and_an_error_in_the_log() {
        let screen = with_colors_no_program_can_ask_for();
        let (rows, lines) = logged(|| screen.rows());
        let cells = rows.first().map_or_default(Row::cells);
        let colors: Vec<(CellColor, CellColor)> = cells
            .iter()
            .map(|cell| (cell.foreground(), cell.background()))
            .collect();
        assert_eq!(colors, [(CellColor::Default, CellColor::Default); 3]);
        assert_eq!(at(&lines, Level::Error), [UNASKED]);
    }

    // The rows are read at every frame.
    #[test]
    fn a_second_such_cell_and_a_second_reading_of_the_rows_add_no_line() {
        let screen = with_colors_no_program_can_ask_for();
        let ((), lines) = logged(|| {
            for _ in 0_u8..3 {
                let _rows = screen.rows();
            }
        });
        assert_eq!(at(&lines, Level::Error), [UNASKED]);
        let ((), later) = logged(|| drop(screen.rows()));
        assert!(later.is_empty(), "nor a reading after that: {later:?}");
    }

    #[test]
    fn each_screen_says_it_for_itself() {
        let (first, second) = (
            with_colors_no_program_can_ask_for(),
            with_colors_no_program_can_ask_for(),
        );
        let ((), lines) = logged(|| {
            drop(first.rows());
            drop(second.rows());
        });
        assert_eq!(at(&lines, Level::Error), [UNASKED, UNASKED]);
    }

    // The library says its own title again at any new bound.
    #[test]
    fn a_title_too_long_is_kept_by_the_library_as_it_was_cut_and_so_are_those_set_aside() {
        let mut screen = ScreenBuffer::new(GridSize {
            columns: 10,
            rows: 1,
        });
        let cut = "x".repeat(TITLE_MOST);
        let long = format!("\x1b]2;{cut}{cut}\x07");
        let aside = [&long, "\x1b[22t"].concat();
        for bytes in [&*aside, &long, "\x1b]2;y\x07", "\x1b[23t"] {
            let _told = told(&mut screen, bytes.as_bytes());
        }
        screen.unbind();
        let kept = screen.titles.read(&mut screen.term).expect("it is said");
        assert!(!kept.was_cut, "the library has no more to cut");
        assert_eq!(kept.title, Some(cut));
    }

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
        drop(screen.resize(GridSize {
            columns: 10,
            rows: u16::try_from(lines).expect("a bound a screen can be taller than"),
        }));
        let back = screen
            .rows()
            .iter()
            .filter(|row| !row.cells().is_empty())
            .count();
        assert_eq!(back, HISTORY_ROWS + 1, "those kept, and the screen's own");
    }

    // One line that fills a screen of 80 columns and 60 rows, which
    // is 2,400 rows at two columns: the screen, and what the new
    // size gave.
    fn full_and_then_two_columns_wide(before: &[u8]) -> (ScreenBuffer, Vec<Row>) {
        let mut screen = ScreenBuffer::new(GridSize {
            columns: 80,
            rows: 60,
        });
        told(&mut screen, "x".repeat(80 * 60).as_bytes());
        told(&mut screen, before);
        let past = screen.resize(GridSize {
            columns: 2,
            rows: 60,
        });
        (screen, past)
    }

    fn told(screen: &mut ScreenBuffer, bytes: &[u8]) -> Vec<Happened> {
        let mut feed = screen.feed(bytes);
        iter::from_fn(|| feed.step()).collect()
    }

    // The bound is out of the library's way for a new size, and back
    // in its place after: the new size gives every row past it, and
    // as many are left above the screen as the bound says.
    #[test]
    fn a_new_size_gives_the_rows_past_the_bound_and_leaves_as_many_as_the_bound_says() {
        let (screen, past) = full_and_then_two_columns_wide(b"");
        assert_eq!(past.len(), 2_400 - 60 - HISTORY_ROWS);
        assert_eq!(screen.waiting(), Some(HISTORY_ROWS));
        assert!(!screen.is_past_its_bound());
    }

    // Behind the alternate screen they cannot be given, so they
    // stay through what is fed it and through its new sizes, and go
    // at the first byte fed once the main screen is back and nobody
    // has lifted.
    #[test]
    fn those_left_behind_the_alternate_screen_stay_until_the_main_one_is_back() {
        let (mut screen, past) = full_and_then_two_columns_wide(b"\x1b[?1049h");
        assert_eq!(past, []);
        assert_eq!(screen.waiting(), None);
        assert!(!screen.is_past_its_bound());
        assert_eq!(told(&mut screen, b"vim"), []);
        let shorter = screen.resize(GridSize {
            columns: 2,
            rows: 59,
        });
        assert_eq!(shorter, []);
        assert_eq!(
            told(&mut screen, b"\x1b[?1049l"),
            [Happened::Switched(Screen::Main), Happened::RowsWait]
        );
        assert!(screen.waiting() > Some(HISTORY_ROWS));
        assert_eq!(told(&mut screen, b"y"), [Happened::RowsWait]);
        assert_eq!(screen.waiting(), Some(HISTORY_ROWS));
    }
}
