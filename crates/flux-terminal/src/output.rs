use flux_blocks::{Block, BranchTold, ChangesTold, Column, HiddenBytes, Scrollback};
use flux_math::{GridSize, PaneHeights, PixelSize, RowsUp};
use flux_palette::Palette;
use flux_paneframe::{ClipboardAsk, Facts, Modes, NoClear, PaneFrame, Picking, Reply, Selecting};
use flux_screenbuffer::{Screen, ScreenBuffer};

use crate::batch::Batches;
use crate::cleared;
use crate::clipboard::Copies;
use crate::cuts::{Prompt, follow_the_prompt};
use crate::feed::{Fed, Kept, Marked, feed, lets_rows_wait};
use crate::input_box::Laid;
use crate::lost::Lost;
use crate::marks::Marks;
use crate::modes;
use crate::pieces::pieces;
use crate::program::Program;
use crate::view::{Of, View};
use crate::waits::tend;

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
// Which of all that a pane shows is its view's to say (`view.rs`),
// which is lent the screen and the lines for each thing asked of it.
// Each change to the screen ends with the view looked at too: one
// whose place is no longer above the rest is at rest.
#[derive(Debug)]
pub(crate) struct Output {
    screen: ScreenBuffer,
    scrollback: Scrollback,
    lost: Lost,
    view: View,
    // None where the pane's shell sends no marks.
    marks: Option<Marks>,
    // What programs asked of the clipboard since the last take.
    copies: Copies,
    program: Program,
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
            screen: ScreenBuffer::with_rows_waiting(size),
            scrollback: Scrollback::new(scrollback_lines),
            lost: Lost::default(),
            view: View::default(),
            marks,
            copies: Copies::default(),
            program: Program::default(),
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
        let said = self.program.said(running.as_ref().map(|runs| runs.block));
        Facts {
            folder: self.marks.as_ref().and_then(Marks::folder).cloned(),
            prompt: self.scrollback.newest_prompt(),
            box_is_open: self.laid().is_open(),
            prompts_opened: self.marks.as_ref().map_or(0, Marks::prompts_opened),
            says: said.says,
            progress: said.progress,
            doing: said.doing,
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

    // What the program is answered is given back, for the whole
    // read in its order. A read that may move many rows off the
    // screen is fed in pieces (`pieces.rs`).
    pub(crate) fn feed(&mut self, told: (&Palette, &mut Batches), bytes: &[u8]) -> Vec<u8> {
        let (palette, batches) = told;
        let mut answers = Vec::new();
        for piece in pieces(bytes, self.size().columns) {
            answers.append(&mut self.feed_piece((palette, batches), piece));
        }
        answers
    }

    // Inside the feed the rows that wait are kept each time the
    // screen says they must be (`feed.rs`), and what the feed left
    // above the screen is kept here, after it.
    fn feed_piece(&mut self, told: (&Palette, &mut Batches), bytes: &[u8]) -> Vec<u8> {
        let (palette, batches) = told;
        let heights = self.heights();
        let marked = self.marks.as_mut().map(|marks| Marked { marks, heights });
        let Fed {
            answers,
            copies,
            wiped,
        } = feed(
            &mut self.screen,
            Kept {
                scrollback: &mut self.scrollback,
                may_wait: self.view.holds_no_place(),
            },
            (palette, &mut self.program, batches),
            marked,
            bytes,
        );
        if wiped {
            self.view.rest();
        }
        for ask in copies {
            self.copies.asked(ask);
        }
        self.tend();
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

    // The size the screen really took.
    pub(crate) const fn size(&self) -> GridSize {
        self.screen.size()
    }

    pub(crate) const fn pixels_are(&mut self, screen: PixelSize) {
        self.screen.pixels_are(screen);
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
        self.view = View::default();
        self.settle();
        Ok(())
    }

    // What a feed left above the screen waits there, where that shows
    // nowhere: the view holds no place among the lines, and the
    // shell's marks say no prompt is drawn under them (`waits.rs`).
    // Else, and wherever to wait saves nothing, they are made into
    // lines now.
    fn tend(&mut self) {
        let heights = self.heights();
        let marked = self.marks.as_mut().map(|marks| Marked { marks, heights });
        let may_wait =
            self.view.holds_no_place() && lets_rows_wait(marked.as_ref(), &self.scrollback);
        tend(&mut self.screen.feed(&[]), &mut self.scrollback, may_wait);
    }

    // The whole lines above the screen become lines kept: the one
    // place that makes them, but for a mark's cut and the screen's
    // word that its rows must go, which are a feed's (`feed.rs`).
    // Nothing is lifted behind the alternate screen, and made again
    // at once it finds nothing to make.
    fn make_lines(&mut self) {
        let rows = self.screen.lift();
        self.scrollback.keep_lifted(&rows);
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
        let of = Of {
            laid: self.laid(),
            screen: &self.screen,
            scrollback: &self.scrollback,
        };
        self.view.hold(&of);
    }

    fn seen(&self) -> Of<'_> {
        Of {
            laid: self.laid(),
            screen: &self.screen,
            scrollback: &self.scrollback,
        }
    }

    // The view goes `by` rows (`View::scroll`). True when it moved.
    pub(crate) fn scroll(&mut self, by: RowsUp) -> bool {
        self.make_lines();
        let of = Of {
            laid: self.laid(),
            screen: &self.screen,
            scrollback: &self.scrollback,
        };
        self.view.scroll(&of, by)
    }

    // The view is put back at rest, whichever screen is in front.
    // True when that changes what the pane shows.
    pub(crate) fn rest(&mut self) -> bool {
        self.view.rest() && self.screen.in_front() == Screen::Main
    }

    pub(crate) fn frame(&self) -> PaneFrame {
        self.view.frame(&self.seen())
    }

    // True where the pane shows another block picked, or its view
    // moved to show the one picked.
    pub(crate) fn pick(&mut self, what: Picking) -> bool {
        self.make_lines();
        let of = Of {
            laid: self.laid(),
            screen: &self.screen,
            scrollback: &self.scrollback,
        };
        self.view.pick(&of, what)
    }

    // True where the pane shows another selection.
    pub(crate) fn select(&mut self, what: Selecting) -> bool {
        self.make_lines();
        let of = Of {
            laid: self.laid(),
            screen: &self.screen,
            scrollback: &self.scrollback,
        };
        self.view.select(&of, what)
    }

    // It makes no lines, and needs none made: there is a selection
    // only once `select` has made them, and each change to the screen
    // since has ended with them made.
    pub(crate) fn selected_text(&self) -> Option<String> {
        self.view.selected_text(&self.seen())
    }

    pub(crate) fn of_a_block<R>(&self, ask: impl FnOnce(&Column<'_>) -> Option<R>) -> Option<R> {
        self.seen().of_a_block(ask)
    }
}
