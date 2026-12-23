use std::mem;

use flux_math::GridSize;
use flux_paneframe::{Latest, PaneFrame};
use flux_screenbuffer::ScreenBuffer;

use crate::feed::feed;

// What makes one pane's shell, joined, with no thread and no lock:
// its screen today, and its marks and its blocks as their steps
// come. Whoever runs a shell wraps this, and a test holds one bare.
#[derive(Debug)]
pub struct Terminal {
    screen: ScreenBuffer,
    // Whether the screen may show what the last frame taken did not.
    changed: bool,
}

impl Terminal {
    #[must_use]
    pub fn new(size: GridSize) -> Self {
        Self {
            screen: ScreenBuffer::new(size),
            changed: true,
        }
    }

    // What a program wrote. What the screen answers it is given
    // back, in the order it was answered: whoever feeds a terminal
    // writes that to the program, and nothing else is asked of it.
    #[must_use = "what the screen answers is to be written to the program"]
    pub fn feed(&mut self, bytes: &[u8]) -> Vec<u8> {
        if bytes.is_empty() {
            return Vec::new();
        }
        self.changed = true;
        feed(&mut self.screen, bytes)
    }

    // The size its screen really has, which is not always the one
    // it was told: a screen is never under two columns or one row.
    // Whoever tells a PTY its size must tell it this one.
    #[must_use]
    pub const fn size(&self) -> GridSize {
        self.screen.size()
    }

    // The take after a new size always gives a frame, whether or
    // not the screen could take that size.
    pub fn resize(&mut self, size: GridSize) {
        self.screen.resize(size);
        self.changed = true;
    }

    // The frame is taken, not read: it is given once for each
    // change, and a take with nothing fed and no new size since the
    // last gives none.
    pub fn latest(&mut self) -> Latest {
        let frame = mem::take(&mut self.changed)
            .then(|| PaneFrame::new(self.screen.size(), self.screen.rows()));
        Latest { frame }
    }
}
