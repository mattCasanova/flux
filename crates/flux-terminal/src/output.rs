use flux_blocks::{Scrollback, View};
use flux_math::GridSize;
use flux_palette::Palette;
use flux_paneframe::{Modes, PaneFrame};
use flux_screenbuffer::{Screen, ScreenBuffer};

use crate::feed::feed;
use crate::frame::{frame, room};
use crate::lost::Lost;

// All that is kept of what a program wrote: its screen, and the
// lines kept of what has left the screen's top. A row is in one of
// the two and never in both, and none is in neither.
//
// That is held here and nowhere else. The fields are this file's
// own, and the screen is changed in two ways only, `feed` and
// `resize`, each of which ends with the whole lines above the
// screen kept and the rows the screen lost counted. So whoever
// holds one cannot feed its screen and leave rows waiting, nor
// forget to look for a loss: there is no way to write it. The
// rest is reading.
#[derive(Debug)]
pub(crate) struct Output {
    screen: ScreenBuffer,
    scrollback: Scrollback,
    lost: Lost,
}

impl Output {
    pub(crate) fn new(size: GridSize, scrollback_lines: usize) -> Self {
        Self {
            screen: ScreenBuffer::new(size),
            scrollback: Scrollback::new(scrollback_lines),
            lost: Lost::default(),
        }
    }

    // What the program is answered is given back. Inside the feed
    // the rows that wait are kept each time the screen says they
    // must be (`feed.rs`), and what the feed left above the screen
    // is kept here, after it.
    pub(crate) fn feed(&mut self, palette: &Palette, bytes: &[u8]) -> Vec<u8> {
        let answers = feed(&mut self.screen, &mut self.scrollback, palette, bytes);
        self.settle();
        answers
    }

    // What the new size moved past the screen's bound comes first,
    // as it is the oldest; then the whole lines it left above the
    // screen.
    pub(crate) fn resize(&mut self, size: GridSize) {
        let past = self.screen.resize(size);
        self.scrollback.keep(&past);
        self.settle();
    }

    // The size the screen really took.
    pub(crate) const fn size(&self) -> GridSize {
        self.screen.size()
    }

    // The screen says what a program asked for in a type of its
    // own, and a pane's frame in another, so that neither crate
    // names the other: one is turned into the other here, every
    // field by name, so one the screen comes to tell stops the
    // build here and is not left unsaid.
    pub(crate) fn modes(&self) -> Modes {
        let flux_screenbuffer::Modes { app_cursor } = self.screen.modes();
        Modes { app_cursor }
    }

    // What a pane shows (`frame.rs` is the rule). Where the screen
    // is full, or the alternate one is in front, no line kept is
    // read; else only as many rows as there is room for are asked
    // for, of the rows that wait above the screen first and then
    // of the lines kept.
    pub(crate) fn frame(&self) -> PaneFrame {
        let size = self.screen.size();
        let rows = self.screen.rows();
        let cursor = self.screen.cursor();
        let room = match self.screen.in_front() {
            Screen::Main => usize::from(room(size, &rows, cursor)),
            Screen::Alternate => 0,
        };
        if room == 0 {
            return frame(size, rows, cursor, Vec::new());
        }
        let mut waiting = self.screen.above(room);
        let mut above = self.scrollback.in_view(View {
            width: size.columns,
            rows: room.saturating_sub(waiting.len()),
            up: 0,
        });
        above.append(&mut waiting);
        frame(size, rows, cursor, above)
    }

    // The whole lines above the screen become lines kept. The
    // screen should by now have lost no row past its bound, as it
    // said each time rows waited and they were kept then: one lost
    // all the same is said (`lost.rs`).
    fn settle(&mut self) {
        let rows = self.screen.lift();
        self.scrollback.keep(&rows);
        self.lost.look(self.screen.lost());
    }
}
