use flux_blocks::{
    Beside, Block, BlockId, BranchTold, ChangesTold, Column, HiddenBytes, Scrollback, ViewTop,
};
use flux_math::{GridSize, PaneHeights, RowsUp};
use flux_palette::Palette;
use flux_paneframe::{ClipboardAsk, Facts, Modes, NoClear, PaneFrame, Picking, Reply, Selecting};
use flux_screenbuffer::{Screen, ScreenBuffer};

use crate::cleared;
use crate::clipboard::Copies;
use crate::cuts::{Prompt, follow_the_prompt};
use crate::feed::{Fed, Marked, feed};
use crate::frame::{Under, alternate_frame};
use crate::input_box::Laid;
use crate::lost::Lost;
use crate::marks::Marks;
use crate::modes;
use crate::picked;
use crate::selected::Selected;
use crate::shown::Shown;
use crate::status::Records;

// All that is kept of what a program wrote: its screen, and the
// lines kept of what has left the screen's top. A row is in one of
// the two and never in both, and none is in neither.
//
// That is held here and nowhere else. The fields are this file's
// own, and the screen is changed in three ways only, `feed`,
// `resize` and `clear`. A row that has left the screen's top waits
// above it until it is made into a line kept, which one function
// does (`make_lines`), and nothing outside this file can reach a
// line kept. Everything here that hands one out, or takes a place
// among them, makes the lines first, though each feed and each new
// size has made them already: so whoever holds an `Output` cannot
// read lines that are behind its screen, whenever the lines come to
// be made. A frame at rest hands none out. It draws the rows that
// wait from where they are (`Under::frame_at_rest`).
//
// The view is which of all that a pane shows. It is at rest, where
// it follows what the program writes, or scrolled to a place above
// that, where it stays while the program writes on: the place is
// a line's, so what is in view does not move. Each change to the
// screen ends with the view looked at too: one whose place is no
// longer above the rest is at rest.
#[derive(Debug)]
pub(crate) struct Output {
    screen: ScreenBuffer,
    scrollback: Scrollback,
    lost: Lost,
    // Where the view's top is while it is scrolled, and none at
    // rest. It is a place among the main screen's lines, and is
    // kept behind the alternate screen, which has nothing to
    // scroll through.
    scrolled: Option<ViewTop>,
    selected: Option<Selected>,
    // The block a person picked out, while it is there (`picked.rs`).
    picked: Option<BlockId>,
    // None where the pane's shell sends no marks.
    marks: Option<Marks>,
    // What programs asked of the clipboard since the last take.
    copies: Copies,
    status: Records,
    // As they were told: `heights` is what a view is laid out by.
    told: PaneHeights,
    // How many lines the settings ask for.
    scrollback_lines: usize,
}

impl Output {
    pub(crate) fn new(
        size: GridSize,
        scrollback_lines: usize,
        marks: Option<Marks>,
        told: PaneHeights,
    ) -> Self {
        let mut output = Self {
            screen: ScreenBuffer::new(size),
            scrollback: Scrollback::new(scrollback_lines),
            lost: Lost::default(),
            scrolled: None,
            selected: None,
            picked: None,
            marks,
            copies: Copies::default(),
            status: Records::default(),
            told,
            scrollback_lines,
        };
        output.keep_what_the_pane_shows();
        output
    }

    // Marks take rows off the screen that the pane still shows. They
    // are kept beside the lines the settings ask for, as many as the
    // pane has rows: else a pane asked to keep none would be empty
    // after each command.
    fn keep_what_the_pane_shows(&mut self) {
        if self.marks.is_some() {
            let shown = usize::from(self.screen.size().rows);
            self.scrollback
                .set_budget(self.scrollback_lines.saturating_add(shown));
        }
    }

    pub(crate) fn prompt(&self) -> Prompt {
        self.marks.as_ref().map_or(Prompt::Closed, Marks::prompt)
    }

    pub(crate) const fn told(&self) -> PaneHeights {
        self.told
    }

    fn laid(&self) -> Laid {
        let marks = self.marks.as_ref();
        Laid::of(marks, self.heights(), &self.screen, &self.scrollback)
    }

    // No prompt is known of without marks, and so no strip and no box.
    const fn heights(&self) -> PaneHeights {
        match self.marks {
            Some(_) => self.told,
            None => PaneHeights {
                over: self.told.over,
                ..PaneHeights::NONE
            },
        }
    }

    // Whether heights other than those it has change what the pane shows
    // now: the alternate screen is laid out by none, and only an open box
    // grows.
    pub(crate) fn is_laid_out_anew_by(&self, heights: PaneHeights) -> bool {
        let ours_differ = heights.strip != self.told.strip
            || heights.input_box != self.told.input_box
            || (heights.box_grows != self.told.box_grows && self.laid().is_open());
        self.screen.in_front() == Screen::Main
            && (heights.over != self.told.over || (self.marks.is_some() && ours_differ))
    }

    pub(crate) fn facts(&self) -> Facts {
        let running = self.scrollback.running();
        Facts {
            folder: self.marks.as_ref().and_then(Marks::folder).cloned(),
            prompt: self.scrollback.newest_prompt(),
            box_is_open: self.laid().is_open(),
            prompts_opened: self.marks.as_ref().map_or(0, Marks::prompts_opened),
            says: self.status.says(running.as_ref().map(|runs| runs.block)),
            running,
            last_ended: self.scrollback.last_ended(),
            last_failed: self.scrollback.last_failed(),
            rang: self.screen.rang(),
        }
    }

    // What a take gives once, and none has yet.
    pub(crate) fn has_news(&self) -> bool {
        !self.copies.is_empty() || self.marks.as_ref().is_some_and(Marks::has_news)
    }

    pub(crate) fn take_replies(&mut self) -> Vec<Reply> {
        self.marks.as_mut().map_or_default(Marks::take_replies)
    }

    pub(crate) fn take_started(&mut self) -> Vec<HiddenBytes> {
        self.marks.as_mut().map_or_default(Marks::take_started)
    }

    pub(crate) fn take_copies(&mut self) -> Vec<ClipboardAsk> {
        self.copies.take()
    }

    pub(crate) fn take_names(&mut self) -> Option<HiddenBytes> {
        self.marks.as_mut().and_then(Marks::take_names)
    }

    pub(crate) fn branch_is(&mut self, told: BranchTold) -> bool {
        self.scrollback.branch_is(told)
    }

    pub(crate) fn changes_are(&mut self, told: ChangesTold) -> bool {
        self.scrollback.changes_are(told)
    }

    pub(crate) fn shell_ended(&self) {
        if let Some(marks) = &self.marks {
            marks.shell_ended();
        }
    }

    pub(crate) fn blocks(&mut self) -> impl Iterator<Item = Block<'_>> {
        self.make_lines();
        self.scrollback.blocks()
    }

    // What the program is answered is given back. Inside the feed
    // the rows that wait are kept each time the screen says they
    // must be (`feed.rs`), and what the feed left above the screen
    // is kept here, after it.
    pub(crate) fn feed(&mut self, palette: &Palette, bytes: &[u8]) -> Vec<u8> {
        let heights = self.heights();
        let marked = self.marks.as_mut().map(|marks| Marked { marks, heights });
        let Fed {
            answers,
            copies,
            wiped,
        } = feed(
            &mut self.screen,
            &mut self.scrollback,
            (palette, &mut self.status),
            marked,
            bytes,
        );
        if wiped {
            self.scrolled = None;
        }
        for ask in copies {
            self.copies.asked(ask);
        }
        self.make_lines();
        self.settle();
        answers
    }

    // What the new size moved past the screen's bound comes first,
    // as it is the oldest; then the whole lines it left above the
    // screen. The pane's new heights come with it, so a view scrolled
    // is looked at once, with both.
    pub(crate) fn resize(&mut self, size: GridSize, heights: PaneHeights) {
        // A pane of another size is laid out anew, and what is typed in it
        // is not that.
        let is_the_boxs = size == self.size()
            && heights
                == PaneHeights {
                    box_grows: heights.box_grows,
                    ..self.told
                };
        if let Some(marks) = self.marks.as_mut().filter(|_| !is_the_boxs) {
            marks.box_falls();
        }
        self.told = heights;
        // Before the new size too: the library wraps the rows that
        // wait again with the screen, and brings them back down onto
        // a taller one. Those a lift may take are no longer its to
        // move.
        self.make_lines();
        let past = self.screen.resize(size);
        self.keep_what_the_pane_shows();
        self.scrollback.keep(&past);
        self.make_lines();
        self.settle();
    }

    // The view goes `by` rows, up through the lines kept where
    // that is more than none. It stops at the oldest row there is,
    // and going down it comes to rest where the rest is reached.
    // True when the view moved. On the alternate screen there is
    // nothing to scroll through, and nothing moves.
    pub(crate) fn scroll(&mut self, by: RowsUp) -> bool {
        if self.screen.in_front() == Screen::Alternate {
            return false;
        }
        self.make_lines();
        let was = self.scrolled;
        let under = Under::of(&self.screen, self.laid());
        let column = under.column(&self.scrollback);
        if let Some(to) = column.moved(was.unwrap_or_else(|| under.rest(&column)), by) {
            self.scrolled = under.scrolled_to(&column, to);
        }
        self.scrolled != was
    }

    // The view is put back at rest, whichever screen is in front.
    // True when that changes what the pane shows.
    pub(crate) fn rest(&mut self) -> bool {
        self.scrolled.take().is_some() && self.screen.in_front() == Screen::Main
    }

    // The size the screen really took.
    pub(crate) const fn size(&self) -> GridSize {
        self.screen.size()
    }

    pub(crate) fn modes(&self) -> Modes {
        modes::of(&self.screen)
    }

    // The pane's own clear, at its shell's prompt: every line kept goes,
    // and every row above the prompt, which is then the screen's first
    // with what is typed at it. The view is at rest, with nothing picked
    // or selected. Nothing is written to the shell, which goes back to
    // its prompt by counting rows up from its cursor. Why not, where
    // nothing is cleared.
    pub(crate) fn clear(&mut self) -> Result<(), NoClear> {
        let runs = self.scrollback.running().is_some();
        if let Some(why) = cleared::why_not(self.screen.in_front(), self.prompt(), runs) {
            return Err(why);
        }
        let above = self.screen.lift_above_prompt();
        let above = above.ok_or(NoClear::NoPrompt)?;
        // They are kept before all goes, so that the prompt's block
        // begins where the lines that went end. Every row that waited
        // is among them, so none is left to make into a line.
        self.scrollback.keep(&above);
        self.scrollback.wipe();
        self.scrolled = None;
        self.selected = None;
        self.picked = None;
        self.settle();
        Ok(())
    }

    // What a pane shows. The alternate screen is the frame, and has no
    // strips. On the main one it is the view, at rest or scrolled
    // (`frame.rs`).
    pub(crate) fn frame(&self) -> PaneFrame {
        let picked = self
            .picked
            .filter(|_| self.screen.in_front() == Screen::Main);
        self.shown().frame.with_picked(picked)
    }

    // True where the pane shows another block picked, or its view moved to
    // show the one picked. Behind the alternate screen there is none to pick.
    pub(crate) fn pick(&mut self, what: Picking) -> bool {
        if self.screen.in_front() == Screen::Alternate {
            return false;
        }
        self.make_lines();
        let was = (self.picked, self.scrolled);
        let under = Under::of(&self.screen, self.laid());
        let column = under.column(&self.scrollback);
        let now = picked::after(&column, self.picked, what);
        let top = now
            .shows
            .and_then(|block| picked::top_to_show(self, &column, block));
        if let Some(top) = top {
            self.scrolled = under.scrolled_to(&column, top);
        }
        // A step down past the newest is the way back to the prompt.
        if what == Picking::Beside(Beside::Below) && now.picked.is_none() {
            self.scrolled = None;
        }
        self.picked = now.picked;
        (self.picked, self.scrolled) != was
    }

    fn shown(&self) -> Shown {
        let in_front = self.screen.in_front();
        let selected = self.selected.as_ref();
        let selected = selected.filter(|selected| selected.screen() == in_front);
        let taken = selected.and_then(Selected::range);
        match (in_front, self.scrolled) {
            (Screen::Main, Some(top)) => {
                let under = Under::of(&self.screen, self.laid());
                under.scrolled_frame(&under.column(&self.scrollback), top, taken)
            }
            (Screen::Main, None) => {
                Under::frame_at_rest(&self.screen, self.laid(), &self.scrollback, taken)
            }
            (Screen::Alternate, _) => alternate_frame(&self.screen, taken),
        }
    }

    // True where the pane shows another selection.
    pub(crate) fn select(&mut self, what: Selecting) -> bool {
        self.make_lines();
        let shown = self.shown();
        let place = |spot| shown.place_at(spot);
        let was = self.selected.take();
        let range = |of: Option<&Selected>| of.and_then(Selected::range).cloned();
        let before = range(was.as_ref());
        let in_front = self.screen.in_front();
        self.selected =
            self.in_the_column(|column| Selected::by(was, what, place, in_front, column));
        range(self.selected.as_ref()) != before
    }

    // None where nothing is. It makes no lines, and needs none made:
    // there is a selection only once `select` has made them, and each
    // change to the screen since has ended with them made.
    pub(crate) fn selected_text(&self) -> Option<String> {
        let selected = self.selected.as_ref()?;
        if selected.screen() != self.screen.in_front() {
            return None;
        }
        let range = selected.range()?;
        let text = self.in_the_column(|column| column.text(range));
        Some(text).filter(|text| !text.is_empty())
    }

    // All there is to select in: of the alternate screen its rows, which are
    // lines from the first of them on.
    fn in_the_column<R>(&self, ask: impl FnOnce(&Column<'_>) -> R) -> R {
        match self.screen.in_front() {
            Screen::Main => {
                let under = Under::of(&self.screen, self.laid());
                ask(&under.column(&self.scrollback))
            }
            Screen::Alternate => {
                let rows = self.screen.rows();
                ask(&Scrollback::new(0).column(&rows, self.screen.size().columns))
            }
        }
    }

    // Asked of the blocks, which are the main screen's: behind the
    // alternate one its rows are out of reach, and none is read.
    pub(crate) fn of_a_block<R>(&self, ask: impl FnOnce(&Column<'_>) -> Option<R>) -> Option<R> {
        (self.screen.in_front() == Screen::Main)
            .then(|| self.in_the_column(ask))
            .flatten()
    }

    // One on the main screen is as it was behind the other. One on that goes
    // with it.
    fn hold_the_selection(&mut self) {
        let in_front = self.screen.in_front();
        let Some(mut selected) = self.selected.take() else {
            return;
        };
        let stays = if selected.screen() == in_front {
            self.in_the_column(|column| selected.stays(column))
        } else {
            in_front == Screen::Alternate
        };
        if stays {
            self.selected = Some(selected);
        }
    }

    // The whole lines above the screen become lines kept: the one
    // place that makes them, but for a mark's cut and the screen's
    // word that its rows must go, which are a feed's (`feed.rs`).
    // Nothing is lifted behind the alternate screen, and made again
    // at once it finds nothing to make.
    fn make_lines(&mut self) {
        let rows = self.screen.lift();
        self.scrollback.keep(&rows);
    }

    // What is looked at after each change to the screen, whether or
    // not its rows were made into lines. The screen should by now
    // have lost no row past its bound, as it said each time rows
    // waited and they were kept then: one lost all the same is said
    // (`lost.rs`).
    fn settle(&mut self) {
        self.lost.look(self.screen.lost());
        follow_the_prompt(&self.screen, &mut self.scrollback);
        let heights = self.heights();
        if let Some(marks) = &mut self.marks {
            let runs = self.scrollback.running().is_some();
            marks.screen_is(&self.screen, heights, runs);
        }
        self.hold_the_view();
        self.hold_the_selection();
        self.hold_the_pick();
    }

    // One whose block has gone, past the budget or wiped, is none. Behind
    // the alternate screen it is as it was.
    fn hold_the_pick(&mut self) {
        let Some(picked) = self.picked else {
            return;
        };
        if self.of_a_block(|column| column.top_of(picked)).is_none()
            && self.screen.in_front() == Screen::Main
        {
            self.picked = None;
        }
    }

    // A view scrolled stays where it is while its place is above
    // the rest, and is at rest once it is not: the screen was made
    // taller, or its program erased what was under the view. It is
    // not looked at behind the alternate screen: the main screen's
    // rows are out of reach there, and the view is as it was once
    // that screen is back.
    fn hold_the_view(&mut self) {
        let Some(top) = self.scrolled else {
            return;
        };
        if self.screen.in_front() == Screen::Alternate {
            return;
        }
        let under = Under::of(&self.screen, self.laid());
        self.scrolled = under.scrolled_to(&under.column(&self.scrollback), top);
    }
}
