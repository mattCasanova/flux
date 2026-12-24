use std::mem;

use flux_blocks::Block;
use flux_math::{GridSize, RowsTall, RowsUp};
use flux_palette::Palette;
use flux_paneframe::Latest;

use crate::cuts::Prompt;
use crate::marks::Marks;
use crate::output::Output;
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
    strip_height: RowsTall,
    // Whether the screen may show what the last frame taken did not.
    changed: bool,
    ended: bool,
}

impl Terminal {
    #[must_use]
    pub fn new(size: GridSize, setup: TerminalSetup) -> Self {
        Self::with_strips(size, RowsTall::NONE, setup)
    }

    // With room above each prompt, so many rows tall, as
    // `resize_with_strips` tells it after.
    #[must_use]
    pub fn with_strips(size: GridSize, strip_height: RowsTall, setup: TerminalSetup) -> Self {
        let TerminalSetup {
            palette,
            scrollback_lines,
            nonce,
        } = setup;
        Self {
            output: Output::new(size, scrollback_lines, nonce.map(Marks::new), strip_height),
            palette,
            told: size,
            strip_height,
            changed: true,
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
        self.changed = true;
        self.output.feed(&self.palette, bytes)
    }

    // The size its screen really has, which is not always the one
    // it was told: a screen is never under two columns or one row.
    // Whoever tells a PTY its size must tell it this one.
    #[must_use]
    pub const fn size(&self) -> GridSize {
        self.output.size()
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
        self.resize_with_strips(size, self.strip_height);
    }

    // The same, and how tall the room above each prompt is with it, in
    // rows: a cell of another size makes the same points another height.
    // Its program is told nothing of that, as its screen is the size it
    // was; and a pane whose shell sends no marks has none of it, so its
    // height alone is nothing new there.
    pub fn resize_with_strips(&mut self, size: GridSize, strip_height: RowsTall) {
        let strips_differ = strip_height != self.strip_height;
        if size == self.told && !strips_differ {
            return;
        }
        self.changed |= size != self.told || self.output.has_marks();
        self.told = size;
        self.strip_height = strip_height;
        self.output.resize(size, strip_height);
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

    // What has left the screen, a block for each prompt and each command
    // its shell's marks have told of and one for what else lies between
    // two, oldest first: all in one with no marks. One may have begun on
    // the screen, and none has a line the screen still holds.
    pub fn blocks(&self) -> impl Iterator<Item = Block<'_>> {
        self.output.blocks()
    }

    // Closed for ever where the shell sends no marks.
    #[must_use]
    pub fn prompt(&self) -> Prompt {
        self.output.prompt()
    }

    // The shell's program has gone, and nothing more will be fed.
    // It is said here, and not beside the terminal, so that whoever
    // takes a frame learns of the end with the frame it belongs to.
    // The screen is left as it is.
    pub fn end(&mut self) {
        self.ended = true;
        self.output.shell_ended();
    }

    // The frame is taken, not read: it is given once for each
    // change, and a take with nothing fed and no new size since the
    // last gives none. That the shell has ended is said at the take
    // after its end and at every take after that one, and what its
    // program has asked for at every take.
    //
    // A frame is made only here, and only where something changed:
    // a row is kept only inside a feed or a new size, so that is
    // never a change by itself, and no frame is made for one.
    pub fn latest(&mut self) -> Latest {
        let frame = mem::take(&mut self.changed).then(|| self.output.frame());
        Latest {
            frame,
            ended: self.ended,
            modes: self.output.modes(),
            running: self.output.running(),
        }
    }
}
