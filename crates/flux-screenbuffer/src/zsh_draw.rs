use alacritty_terminal::vte::Params;

use crate::constants::{LINE_FEED, ZSH_DRAWS_AFTER};

// How zsh begins to draw its prompt whole: up to the prompt's first
// row and to the first column, three looks turned off, and an erase of
// all below. It is a habit of zsh's line editor (`zrefresh`,
// `Src/Zle/zle_refresh.c`) and nothing it promises: seen in 5.9. All
// that reads it is here.
//
// The three looks straight before the erase are what tell it. A menu
// is drawn after an erase too, with one color or none before it, and a
// program that draws under the prompt erases what it drew.
#[derive(Default)]
pub(crate) struct ZshDraw {
    so_far: Draw,
    // How many of the looks have come, one straight after another.
    looks: usize,
}

// How the cursor came to where a prompt is to be drawn.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub(crate) struct Draw {
    // Rows it went up since anything was last written.
    pub(crate) up: usize,
    // What was last written was a line's end.
    pub(crate) under_a_line: bool,
}

impl ZshDraw {
    pub(crate) fn wrote(&mut self) {
        *self = Self::default();
    }

    pub(crate) fn did(&mut self, control: u8) {
        self.wrote();
        self.so_far.under_a_line = control == LINE_FEED;
    }

    pub(crate) const fn went_up(&mut self, rows: usize) {
        self.stayed_on_its_row();
        self.so_far.up += rows;
    }

    pub(crate) const fn stayed_on_its_row(&mut self) {
        self.looks = 0;
    }

    pub(crate) fn set_a_look(&mut self, look: &Params) {
        let is = |place: usize| {
            ZSH_DRAWS_AFTER
                .get(place)
                .is_some_and(|wanted| look.iter().eq([[*wanted].as_slice()]))
        };
        self.looks = if is(self.looks) {
            self.looks + 1
        } else {
            usize::from(is(0))
        };
    }

    // At an erase of all below: the draw it begins, where it is one.
    pub(crate) fn erased_below(&mut self) -> Option<Draw> {
        let draw = (self.looks == ZSH_DRAWS_AFTER.len()).then_some(self.so_far);
        self.wrote();
        draw
    }
}
