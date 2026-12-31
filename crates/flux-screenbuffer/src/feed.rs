use std::collections::VecDeque;
use std::fmt;

use flux_cells::{Lifted, Row};

use crate::found::Found;
use crate::happened::{Cleared, Happened};
use crate::held::Waiting;
use crate::listener::TitleNow;
use crate::on_screen::DownTo;
use crate::room::{Next, Piece, most, next};
use crate::screen_buffer::ScreenBuffer;
use crate::tell::{Said, tell};

// Bytes on their way to a screen, a step at a time. Each step feeds
// the screen up to the last byte of the next thing that happens in
// them, and no further, and gives that thing: until the step after,
// the screen read through `screen` is the screen as it was at that
// byte. It is the only way in, and it holds the screen for as long
// as it lives, so nobody is told of a thing with the screen behind
// it or ahead of it. The things one sequence holds (a clear and a
// switch in one set of modes) are told one after another with the
// screen at that sequence's last byte.
//
// Two things a step gives are no byte's doing: that rows above the
// screen go unless something is done now. Each is told between two
// bytes, with the screen fed as far as the byte before.
// `Happened::RowsWait` is that more wait than may, and the next
// bytes could push the oldest past the library's bound (`room.rs`):
// they are lifted, or the oldest let go (`let_go`).
// `Happened::RowsGoNext` is that the byte that comes next takes them
// all: the last of an erase of what is above the screen, of a reset,
// or of what may bring the alternate screen in front, behind which
// nothing is lifted. So what a lift takes there does not turn on how
// long before that byte the rows were lifted last.
//
// Whoever is told can read the screen at a thing, and can lift the
// rows that have left its top (`lift`) or, at a mark, those still on
// it (`lift_above_cursor`, `lift_all`), and no more: it cannot stop
// there, as nothing gives the bytes not yet fed and a feed let go
// feeds them. It is a stepper, and not a function called back, so
// that the one who is told is the one who lifts, between two steps,
// with the screen in its hands.
//
// The rows that leave the main screen's top wait in the library,
// which keeps so many of them and no more (`Limits`). So the feed
// shows the library no more bytes at once than there is room for the
// rows they could push, and where there is not room it first says
// that rows wait: whoever lifts each time it is told loses no row to
// the bound, whatever the bytes. `room.rs` is the rule.
#[must_use = "the bytes reach the screen as the feed is stepped"]
pub struct Feed<'a> {
    screen: &'a mut ScreenBuffer,
    // Not yet read by the parser.
    rest: &'a [u8],
    // The parser stopped at the last byte it read, and what that
    // byte's sequence does is not yet done: all before it is. What
    // was found is told once it is done.
    stopped: bool,
    found: Vec<Found>,
    told: VecDeque<Happened>,
    // The title the library has read and nobody is told of yet.
    title: Option<TitleNow>,
    // Rows were said to wait, and none has been lifted since.
    asked: bool,
    // It was said before the byte that comes next, which takes them.
    forewarned: bool,
}

impl<'a> Feed<'a> {
    pub(crate) const fn new(screen: &'a mut ScreenBuffer, bytes: &'a [u8]) -> Self {
        Self {
            screen,
            rest: bytes,
            stopped: false,
            found: Vec::new(),
            told: VecDeque::new(),
            title: None,
            asked: false,
            forewarned: false,
        }
    }

    // The next thing that happened, the screen now fed as far as
    // its last byte. `None` once every byte is fed and everything
    // told.
    pub fn step(&mut self) -> Option<Happened> {
        loop {
            if let Some(next) = self.told.pop_front() {
                return Some(next);
            }
            if self.unfed() == 0 {
                return None;
            }
            self.advance();
        }
    }

    #[must_use]
    pub const fn screen(&self) -> &ScreenBuffer {
        self.screen
    }

    // `ScreenBuffer::lift`, between two steps: what it gives is
    // said there. Every row given is older than the thing told last
    // and newer than every row given before.
    #[must_use = "to lift is to move: a result dropped is rows in no store"]
    pub fn lift(&mut self) -> Vec<Lifted> {
        self.asked = false;
        self.screen.lift()
    }

    // What waits above the main screen, counted, for whoever leaves
    // rows there from one feed to the next (`held.rs`). None with the
    // alternate screen in front.
    pub fn waiting(&mut self) -> Option<Waiting> {
        self.screen.count_waiting()
    }

    // The oldest lines that wait above the main screen go, `lines` of
    // them at most, and are given to nobody: no row of them is read.
    // How many went is given back. It is fewer where fewer wait, and
    // where a lift would leave the rest (`lift`). What is left begins
    // a line.
    pub fn let_go(&mut self, lines: usize) -> usize {
        let went = self.screen.let_go(lines);
        if went > 0 {
            self.asked = false;
        }
        went
    }

    // For a mark that what is written next begins a thing of its
    // own (a command's output): every row that waits above the
    // screen, and then the screen's rows above the cursor's, taken
    // out of the screen and given, oldest first. The cursor's row
    // becomes the first, with what is on it and under it, and the
    // cursor keeps its column.
    //
    // The mark is a line's end: the last row given does not say
    // that it wraps, though its line went on onto the cursor's row,
    // which now begins a line. A line an earlier lift gave open
    // ends here too, and where no row of it is left to give, nothing
    // given says so: whoever holds that line ends it.
    //
    // What a program has set is as it was: its modes, scroll
    // region, colors, tab stops and cursor's shape, and a wrap still
    // owed. A saved cursor (`ESC 7`) stays on its row, and is held
    // at the first where its row was taken.
    //
    // None says the alternate screen is in front: nothing is taken
    // of it, nor of the main one behind it.
    #[must_use = "to lift is to move: a result dropped is rows in no store"]
    pub fn lift_above_cursor(&mut self) -> Option<Vec<Row>> {
        self.lift_on_screen(DownTo::Cursor)
    }

    // For a mark that what was written has ended (a command's end):
    // as `lift_above_cursor`, but down to the lower of the cursor's
    // row and the last row with anything on it. A cursor at the
    // first column of an empty row is where the next thing goes,
    // and that row is not given. The screen is then empty, with the
    // cursor at its top left.
    #[must_use = "to lift is to move: a result dropped is rows in no store"]
    pub fn lift_all(&mut self) -> Option<Vec<Row>> {
        self.lift_on_screen(DownTo::LastWritten)
    }

    fn lift_on_screen(&mut self, down_to: DownTo) -> Option<Vec<Row>> {
        let rows = self.screen.lift_on_screen(down_to)?;
        self.asked = false;
        Some(rows)
    }

    // The main screen is in front again, as if the program that opened
    // the alternate one had closed it: for a mark that says that program
    // is gone. True where it was not in front, and no `Switched` is told:
    // whoever asked knows.
    pub fn main_to_front(&mut self) -> bool {
        self.screen.main_to_front()
    }

    // A shell's prompt starts where the cursor is. From here on each
    // time the shell draws it again, for a new size or for itself, it
    // is drawn where it was, and a new size keeps it on the screen
    // where it fits. Until `prompt_is_left`.
    pub fn prompt_starts(&mut self) {
        self.screen.prompt_starts();
    }

    // What is written now is no prompt.
    pub const fn prompt_is_left(&mut self) {
        self.screen.prompt_is_left();
    }

    fn unfed(&self) -> usize {
        self.rest.len() + usize::from(self.stopped)
    }

    fn advance(&mut self) {
        // Rows a new size left past the bound, or a sequence did:
        // they go at the next byte fed, so they are said first.
        if self.screen.is_past_its_bound() && !self.asked {
            self.ask();
            return;
        }
        self.screen.settle();
        if self.stopped {
            self.at_the_stop();
        } else {
            self.read();
        }
    }

    // The parser is handed no more bytes than there is room for the
    // rows they could push: it stops by itself at the next thing
    // found. Nothing fed to the alternate screen moves a row off the
    // main one.
    fn read(&mut self) {
        let unread = self.rest.len();
        let next = self.screen.waiting().map_or(Next::Show(unread), |waiting| {
            next(
                Piece::Bytes(unread),
                waiting,
                self.asked,
                self.screen.limits(),
            )
        });
        match next {
            Next::Ask => self.ask(),
            Next::Show(bytes) => self.show(bytes),
            Next::ShowUnbounded => {
                self.screen.unbind();
                self.show(1);
            }
            Next::ShowAndLose(bytes) => {
                self.screen.unbind();
                self.show(bytes);
            }
        }
    }

    fn show(&mut self, bytes: usize) {
        let (shown, _) = self.rest.split_at(bytes.min(self.rest.len()));
        let (step, title) = self.screen.read(shown, &mut self.found);
        if let Some(title) = title {
            self.title = Some(title);
        }
        if let Ok(step) = step {
            self.rest = left(self.rest, step.read);
            self.stopped = step.stopped;
        } else {
            log::error!(
                "the parser was handed bytes with a stop not yet done: it is done now, and what it found is told to nobody"
            );
            drop(self.screen.apply());
        }
        self.after_bytes();
    }

    // The sequence the parser stopped at is what was found, and is
    // done only once what must come before it has: a word that it
    // takes the rows above the screen, and room for the rows it may
    // push, which may be more than it has bytes.
    fn at_the_stop(&mut self) {
        if self.takes_what_waits() && !self.forewarned {
            self.forewarned = true;
            self.told.push_back(Happened::RowsGoNext);
            return;
        }
        let piece = self.pushed().map_or(Piece::Bytes(1), Piece::Pusher);
        let next = self.screen.waiting().map_or(Next::Show(1), |waiting| {
            next(piece, waiting, self.asked, self.screen.limits())
        });
        match next {
            Next::Ask => self.ask(),
            Next::Show(_) => self.apply(),
            Next::ShowUnbounded | Next::ShowAndLose(_) => {
                self.screen.unbind();
                self.apply();
            }
        }
    }

    // Whether the sequence done next takes the rows above the main
    // screen, where any wait: it erases them, or may put the screen
    // they are above behind the other.
    fn takes_what_waits(&self) -> bool {
        self.found.iter().any(takes_the_rows_above)
            && self.screen.waiting().is_some_and(|rows| rows > 0)
    }

    fn pushed(&self) -> Option<usize> {
        self.found.iter().find_map(|one| match one {
            Found::MayPush(pushes) => Some(most(*pushes, self.screen.size())),
            _ => None,
        })
    }

    fn apply(&mut self) {
        // The screens switch as the sequence is done and at no
        // other byte.
        let before = self.screen.in_front();
        self.screen.about_to(&self.found);
        if let Some(title) = self.screen.apply() {
            self.title = Some(title);
        }
        self.stopped = false;
        self.forewarned = false;
        self.screen.has_done(&self.found);
        let answers = self.screen.answers();
        let after = self.screen.in_front();
        let said = Said {
            answers,
            title: self.title.take(),
        };
        tell(&mut self.told, said, &mut self.found, before, after);
        self.after_bytes();
    }

    fn after_bytes(&mut self) {
        // Whoever was told that rows wait and has not lifted: what
        // these bytes left past the bound goes now, as it always
        // did, and the screen counts it.
        if self.asked {
            self.screen.settle();
        }
        // Only a byte shown with the bound out of its way leaves
        // rows past it. They are said now, after what that byte is
        // told as: it may be the last byte there is.
        if self.screen.is_past_its_bound() {
            self.ask();
        }
    }

    fn ask(&mut self) {
        self.told.push_back(Happened::RowsWait);
        self.asked = true;
    }
}

const fn takes_the_rows_above(found: &Found) -> bool {
    matches!(
        found,
        Found::Cleared(Cleared::Scrollback) | Found::Reset | Found::ScreenAsked
    )
}

// The bytes the parser has not read. It reads at least one byte of
// any it is handed and never more than it was handed.
fn left(bytes: &[u8], read: usize) -> &[u8] {
    match bytes.split_at_checked(read) {
        Some((shown, rest)) if !shown.is_empty() => rest,
        _ => {
            log::error!(
                "the parser read {read} of {} bytes: the rest of them are fed to nothing, and the screen is without them",
                bytes.len()
            );
            &[]
        }
    }
}

// A feed let go of early still feeds every byte, so the screen never
// loses one. What happened in those bytes is told to nobody, which
// is a bug in whoever let go.
impl Drop for Feed<'_> {
    fn drop(&mut self) {
        let unfed = self.unfed();
        if unfed == 0 && self.told.is_empty() {
            return;
        }
        let mut untold: usize = 0;
        while self.step().is_some() {
            untold += 1;
        }
        log::error!(
            "a feed was let go with {unfed} bytes not yet fed: they are fed now, and the {untold} things not yet told are told to nobody"
        );
    }
}

// Without the bytes, which are what a program wrote.
impl fmt::Debug for Feed<'_> {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.debug_struct("Feed")
            .field("unfed", &self.unfed())
            .field("untold", &self.told.len())
            .finish_non_exhaustive()
    }
}

#[cfg(test)]
mod tests {
    use flux_testlog::logged;
    use log::Level;

    use super::left;

    #[test]
    fn what_is_left_is_what_the_parser_did_not_read() {
        assert_eq!(left(b"abcd", 3), b"d");
        assert_eq!(left(b"abcd", 4), b"");
    }

    #[test]
    fn a_count_no_parser_gives_leaves_nothing_and_is_an_error_in_the_log() {
        for read in [0, 5] {
            let (left, lines) = logged(|| left(b"abcd", read));
            assert_eq!(left, b"", "{read}");
            assert_eq!(
                lines,
                [(
                    Level::Error,
                    format!(
                        "the parser read {read} of 4 bytes: the rest of them are fed to nothing, and the screen is without them"
                    )
                )]
            );
        }
    }
}
