use flux_blocks::{Block, BlockId, BlockOffers, BlockPart, BlockText, BranchTold, ChangesTold};
use flux_math::{GridSize, PaneHeights, PixelSize, RowPart, RowsUp};
use flux_palette::Palette;
use flux_paneframe::{Facts, Latest, NoClear, PaneFrame, Picking, Selecting};

use crate::batch::{self, Batches};
use crate::cuts::Prompt;
use crate::marks::Marks;
use crate::output::Output;
use crate::picked;
use crate::setup::TerminalSetup;

// What makes one pane's shell, joined, with no thread and no lock:
// its screen, the blocks of lines kept of what has left it, and what
// reads its marks and cuts the blocks by them (`output.rs`).
// Whoever runs a shell wraps this, and a test holds one bare.
#[derive(Debug)]
pub struct Terminal {
    // The screen and the lines kept of what has left it. The
    // terminal cannot reach the screen past this: it feeds, tells a
    // size and reads, and each change ends with the rows above the
    // screen kept (`output.rs`).
    output: Output,
    // The colors a program that asks what a color is is answered
    // with: those its cells are drawn in. It is handed them when it
    // is made, and nothing changes them after: no theme changes
    // while Flux runs. The step that changes one adds the way to
    // tell a terminal, here.
    palette: Palette,
    // The size it was last told, or was made at: not always the
    // one its screen took, so a new size is told from an old one
    // by this and never by the screen's.
    told: GridSize,
    // Whether the screen may show what the last frame taken did not,
    // by other than what its program wrote: a new size, a scroll, a
    // selection.
    changed: bool,
    // Whether its program has written since the last frame taken. A
    // frame of that waits for the end of a batch that is open.
    fed: bool,
    // Whether its program has a batch open (`batch.rs`).
    batches: Batches,
    // The screen as the last batch to end left it, where another was
    // begun behind it in the same feed: the frame the next take is
    // given, if that batch is open still.
    whole: Option<PaneFrame>,
    // As the last take gave them.
    facts_taken: Facts,
    ended: bool,
}

impl Terminal {
    #[must_use]
    pub fn new(size: GridSize, setup: TerminalSetup) -> Self {
        Self::in_pane(size, PaneHeights::NONE, setup)
    }

    // In a pane of these heights, as `resize_in_pane` tells it after.
    #[must_use]
    pub fn in_pane(size: GridSize, heights: PaneHeights, setup: TerminalSetup) -> Self {
        let TerminalSetup {
            palette,
            scrollback_lines,
            nonce,
        } = setup;
        Self {
            output: Output::new(size, scrollback_lines, nonce.map(Marks::new), heights),
            palette,
            told: size,
            changed: true,
            fed: false,
            batches: Batches::default(),
            whole: None,
            facts_taken: Facts::NONE,
            ended: false,
        }
    }

    // What a program wrote. What it is answered is given back, in
    // the order it asked: what the screen answers, and among that
    // what a question about a color is answered. Whoever feeds a
    // terminal writes that to the program, and nothing else is
    // asked of it.
    #[must_use = "what a program is answered is to be written to it"]
    pub fn feed(&mut self, bytes: &[u8]) -> Vec<u8> {
        if bytes.is_empty() {
            return Vec::new();
        }
        self.fed = true;
        let Some((ends, begins)) = self.cut(bytes) else {
            return self.output.feed((&self.palette, &mut self.batches), bytes);
        };
        let mut answers = self.output.feed((&self.palette, &mut self.batches), ends);
        if self.batches.open().is_none() {
            self.whole = Some(self.output.frame());
        }
        answers.append(&mut self.output.feed((&self.palette, &mut self.batches), begins));
        answers
    }

    // What is to be fed, in two: as far as the end of the batch that
    // is open, and the rest, which begins another. None where a frame
    // made between the two would be of no use: no batch is open, or
    // one made so waits to be taken. So no more frames are made here
    // than are taken.
    fn cut<'a>(&self, bytes: &'a [u8]) -> Option<(&'a [u8], &'a [u8])> {
        if self.batches.open().is_none() || self.whole.is_some() {
            return None;
        }
        bytes.split_at_checked(batch::cut(bytes)?)
    }

    // Whether a take now would be given no frame of what was fed: a
    // batch is open, and no frame of one that ended before it waits.
    #[must_use]
    pub const fn holds_frames(&self) -> bool {
        self.batches.open().is_some() && self.whole.is_none()
    }

    // The batch its program has open (mode 2026), by its number among
    // all it has begun: what is fed inside one is read as ever and no
    // frame of it is given until its end. None where none is open.
    //
    // A terminal reads no clock, and a program may begin a batch and
    // never end it. So whoever feeds a terminal asks this after each
    // feed, and says when one has been open too long (`show_batch`).
    #[must_use]
    pub const fn batch(&self) -> Option<u64> {
        self.batches.open()
    }

    // The open batch is held no longer: the take after gives a frame
    // of what it has changed so far. The next to begin is held.
    pub const fn show_batch(&mut self) {
        self.batches.let_go();
    }

    // The size its screen really has, which is not always the one
    // it was told: a screen is never under two columns or one row.
    // Whoever tells a PTY its size must tell it this one.
    #[must_use]
    pub const fn size(&self) -> GridSize {
        self.output.size()
    }

    // The whole screen's size in pixels as its program's PTY is told
    // it, 0 by 0 where that is not known: what a program is answered
    // that asks the terminal and not the system (`CSI 14 t`). Whoever
    // tells a PTY its size tells this too, in the PTY's own numbers,
    // so a program reads one size whichever way it asks. It is no
    // new size: nothing the pane shows changes, and the take after
    // gives no frame for it.
    pub const fn pixels_are(&mut self, screen: PixelSize) {
        self.output.pixels_are(screen);
    }

    // The take after a new size always gives a frame, whether or
    // not the screen could take that size. A new size is one other
    // than the size last told. Told that one again, nothing is new:
    // the screen is left alone and the next take gives no frame for
    // it. Whoever holds a terminal may be telling a size for what
    // is not the screen's (a cell of the same cells is now other
    // pixels, which only a PTY is told), and such a telling must
    // copy no row. It is held here, where the frames are promised,
    // so everyone who holds a terminal lives by one rule.
    pub fn resize(&mut self, size: GridSize) {
        self.resize_in_pane(
            size,
            PaneHeights {
                over: RowPart::NONE,
                ..self.output.told()
            },
        );
    }

    // The same, and its pane's heights: `resize` takes the pane to have
    // no part of a row over. Its program is told nothing of a height, as
    // its screen is the size it was. One that changes nothing the pane
    // shows now is no frame: a strip's where the shell sends no marks,
    // and any with the alternate screen in front.
    pub fn resize_in_pane(&mut self, size: GridSize, heights: PaneHeights) {
        if size == self.told && heights == self.output.told() {
            return;
        }
        self.changed |= size != self.told || self.output.is_laid_out_anew_by(heights);
        self.told = size;
        self.output.resize(size, heights);
    }

    // The pane's view goes some rows through what its program
    // wrote: up, toward older lines, where `by` is more than none.
    // At rest a view follows what the program writes. Scrolled up
    // it stays on the lines it shows while more is written, until
    // it is scrolled back down to its rest, or put there (`rest`).
    // The take after a scroll that moved the view gives a frame;
    // one that moved nothing (up from the oldest row, down from
    // rest, or any on the alternate screen, which has nothing to
    // scroll through) is no change.
    pub fn scroll(&mut self, by: RowsUp) {
        self.changed |= self.output.scroll(by);
    }

    // The view is put back at rest: what is typed is to be seen.
    pub fn rest(&mut self) {
        self.changed |= self.output.rest();
    }

    // What a person selects of what it shows. The take after gives a frame
    // where that is another.
    pub fn select(&mut self, what: Selecting) {
        self.changed |= self.output.select(what);
    }

    // The text selected, a line for each line however it is wrapped. None
    // where nothing is.
    #[must_use]
    pub fn selected_text(&self) -> Option<String> {
        self.output.selected_text()
    }

    // What the block of one of its prompts has to copy, as it is now. None
    // where the prompt has gone, and behind the alternate screen.
    #[must_use]
    pub fn block_offers(&self, prompt: BlockId) -> Option<BlockOffers> {
        self.output.of_a_block(|column| column.block_offers(prompt))
    }

    // A part of that block's text, read now: what is on the screen still
    // is in it. None as above.
    #[must_use]
    pub fn block_text(&self, prompt: BlockId, part: BlockPart) -> Option<BlockText> {
        self.output
            .of_a_block(|column| column.block_text(prompt, part))
    }

    // The block a person picks out of those it shows, or steps to. The take
    // after gives a frame where that is another, or the view moved to it.
    pub fn pick(&mut self, what: Picking) {
        self.changed |= self.output.pick(what);
    }

    // The pane's own clear, down to its shell's prompt, which is sent
    // nothing: the lines kept and the blocks go, and the rows above the
    // prompt. The take after gives a frame. Why not, where nothing is
    // cleared.
    pub fn clear(&mut self) -> Result<(), NoClear> {
        self.output.clear()?;
        self.changed = true;
        Ok(())
    }

    // The newest block whose command has ended, by its prompt's name. None
    // where there is none, and behind the alternate screen.
    #[must_use]
    pub fn last_ended_block(&self) -> Option<BlockId> {
        self.output.of_a_block(picked::last_ended)
    }

    // What has left the screen, a block for each prompt and each command
    // its shell's marks have told of and one for what else lies between
    // two, oldest first: all in one with no marks. One may have begun on
    // the screen, and none has a line the screen still holds.
    pub fn blocks(&mut self) -> impl Iterator<Item = Block<'_>> {
        self.output.blocks()
    }

    // Closed for ever where the shell sends no marks.
    #[must_use]
    pub fn prompt(&self) -> Prompt {
        self.output.prompt()
    }

    // The branch one of its prompts was drawn on: whoever took the prompt
    // looks it up and tells it here, as nothing in a terminal asks the
    // disk. The take after gives a frame where it is another than the
    // prompt had, whether or not its header is in view. A prompt that has
    // gone takes none, nor one drawn again in another folder.
    pub fn branch_is(&mut self, told: BranchTold) {
        self.changed |= self.output.branch_is(told);
    }

    // What git said is changed where one of its prompts was drawn, told as
    // its branch is. A prompt whose command has begun takes none: its
    // header says what was changed as that began.
    pub fn changes_are(&mut self, told: ChangesTold) {
        self.changed |= self.output.changes_are(told);
    }

    // Whether the next take gives other facts than the last did, a reply or a
    // command started.
    // Whoever feeds a pane that nobody sees asks this, to say so.
    #[must_use]
    pub fn has_new_facts(&self) -> bool {
        self.output.has_news() || self.output.facts() != self.facts_taken
    }

    // The shell's program has gone, and nothing more will be fed.
    // It is said here, and not beside the terminal, so that whoever
    // takes a frame learns of the end with the frame it belongs to.
    // The screen is left as it is.
    pub fn end(&mut self) {
        self.ended = true;
        // A batch it left open is never ended now.
        self.batches.let_go();
        self.output.shell_ended();
    }

    // The frame is taken, not read: it is given once for each
    // change, and a take with nothing fed and no new size since the
    // last gives none. That the shell has ended is said at the take
    // after its end and at every take after that one, and what its
    // program has asked for and the facts of it at every take. Each
    // reply is given once, whether or not it is to anything sent: whoever
    // sends has the numbers.
    //
    // A frame is made only here, and only where something changed:
    // a row is kept only inside a feed or a new size, so that is
    // never a change by itself, and no frame is made for one.
    //
    // What a program wrote inside a batch that is still open is no
    // frame yet: the frame is of the batch before it, if one was
    // made (`feed`). A new size, a scroll or a selection is one at once,
    // batch or no batch: a person is not kept waiting on a program,
    // and that frame shows the batch as far as it has come.
    pub fn latest(&mut self) -> Latest {
        let shows = self.changed || (self.fed && self.batches.open().is_none());
        let frame = if shows {
            self.changed = false;
            self.fed = false;
            self.whole = None;
            Some(self.output.frame())
        } else {
            // More was fed behind it, and is still held.
            self.whole.take()
        };
        let facts = self.output.facts();
        self.facts_taken.clone_from(&facts);
        Latest {
            frame,
            ended: self.ended,
            modes: self.output.modes(),
            facts,
            replies: self.output.take_replies(),
            started: self.output.take_started(),
            names: self.output.take_names(),
            copies: self.output.take_copies(),
        }
    }
}
