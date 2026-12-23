use std::mem;

use flux_math::GridSize;
use flux_palette::Palette;
use flux_paneframe::{Latest, Modes, PaneFrame};
use flux_screenbuffer::ScreenBuffer;

use crate::feed::feed;

// What makes one pane's shell, joined, with no thread and no lock:
// its screen today, and its marks and its blocks as their steps
// come. Whoever runs a shell wraps this, and a test holds one bare.
#[derive(Debug)]
pub struct Terminal {
    screen: ScreenBuffer,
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
    // Whether the screen may show what the last frame taken did not.
    changed: bool,
    ended: bool,
}

impl Terminal {
    #[must_use]
    pub fn new(size: GridSize, palette: Palette) -> Self {
        Self {
            screen: ScreenBuffer::new(size),
            palette,
            told: size,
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
        feed(&mut self.screen, &self.palette, bytes)
    }

    // The size its screen really has, which is not always the one
    // it was told: a screen is never under two columns or one row.
    // Whoever tells a PTY its size must tell it this one.
    #[must_use]
    pub const fn size(&self) -> GridSize {
        self.screen.size()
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
        if size == self.told {
            return;
        }
        self.told = size;
        // The rows a new size moves past the screen's bound are
        // kept as lines from step LF3 on. Until then they go, as
        // they always did.
        drop(self.screen.resize(size));
        self.changed = true;
    }

    // The shell's program has gone, and nothing more will be fed.
    // It is said here, and not beside the terminal, so that whoever
    // takes a frame learns of the end with the frame it belongs to.
    // The screen is left as it is.
    pub const fn end(&mut self) {
        self.ended = true;
    }

    // The frame is taken, not read: it is given once for each
    // change, and a take with nothing fed and no new size since the
    // last gives none. That the shell has ended is said at the take
    // after its end and at every take after that one, and what its
    // program has asked for at every take.
    pub fn latest(&mut self) -> Latest {
        let frame = mem::take(&mut self.changed).then(|| {
            PaneFrame::new(self.screen.size(), self.screen.rows()).with_cursor(self.screen.cursor())
        });
        Latest {
            frame,
            ended: self.ended,
            modes: modes(&self.screen),
        }
    }
}

// The screen says what a program asked for in a type of its own, and
// a pane's frame in another, so that neither crate names the other:
// one is turned into the other here, every field by name, so one the
// screen comes to tell stops the build here and is not left unsaid.
fn modes(screen: &ScreenBuffer) -> Modes {
    let flux_screenbuffer::Modes { app_cursor } = screen.modes();
    Modes { app_cursor }
}
