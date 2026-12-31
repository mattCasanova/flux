use flux_core_parser as core;

use crate::constants::OSC_BETWEEN_PARTS;
use crate::happened::{Batch, Cleared, NotWhole, OscEnd};

// What the parser found at one byte, from the bytes alone.
pub(crate) enum Found {
    Osc { payload: Vec<u8>, ended: OscEnd },
    OscNotWhole(NotWhole),
    Cleared(Cleared),
    Reset,
    // A mode that may switch screens was set or reset. Whether the
    // screens switched is the library's to say, once the sequence
    // is done.
    ScreenAsked,
    Batch(Batch),
    // A sequence the library may answer, so its answer is taken at
    // this byte.
    MayAnswer,
    // A sequence that may move more rows off the main screen's top
    // than it has bytes, at this byte. It is nothing to tell: the
    // feed sees that there is room for them before it is done.
    MayPush(Pushes),
    // An erase of all from the cursor down, and whether a shell draws
    // its prompt whole after it. Nothing to tell: the erase may have
    // to be done elsewhere.
    ErasedBelow(Option<Draw>),
    // The cursor went up, which it may not do past a shell's prompt.
    Up,
    // The program asked the terminal's name and version, which the
    // library does not answer: the screen answers at this byte.
    AskedItsName,
}

// How many rows a sequence may move off the main screen's top by
// itself, as it is written: the one kind of thing that moves more
// rows than it has bytes. What that comes to on a screen is
// `room.rs`' to say.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(crate) enum Pushes {
    // A scroll up, or a delete of lines, by this many.
    Rows(u16),
    // An erase of the whole screen.
    Screen,
    // The last character again, this many times, each one typed as
    // a character is.
    Characters(u16),
}

// How the cursor came to where zsh is about to draw its prompt
// whole: up to the prompt's first row and to the first column, three
// looks turned off, and an erase of all below. It is a habit of zsh's
// line editor (`zrefresh`, `Src/Zle/zle_refresh.c`) and nothing it
// promises: seen in 5.9. The parser reads it.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub(crate) struct Draw {
    // Rows it went up since anything was last written.
    pub(crate) up: usize,
    // What was last written was a line's end.
    pub(crate) under_a_line: bool,
}

// What the parser stopped for, in Flux's words. An OSC's parts are
// joined by the `;` the parser took out from between them.
pub(crate) fn found(parser: &core::Parser, into: &mut Vec<Found>) {
    into.extend(parser.found().iter().map(|one| match *one {
        core::Found::Osc(ended) => {
            let parts: Vec<&[u8]> = parser.osc().parts().collect();
            Found::Osc {
                payload: parts.join(&OSC_BETWEEN_PARTS),
                ended: match ended {
                    core::OscEnd::Bell => OscEnd::Bell,
                    core::OscEnd::St => OscEnd::St,
                },
            }
        }
        core::Found::OscNotWhole(core::NotWhole::TooLong) => Found::OscNotWhole(NotWhole::TooLong),
        core::Found::OscNotWhole(core::NotWhole::TooManyParts) => {
            Found::OscNotWhole(NotWhole::TooManyParts)
        }
        core::Found::Cleared(core::Cleared::Screen) => Found::Cleared(Cleared::Screen),
        core::Found::Cleared(core::Cleared::Scrollback) => Found::Cleared(Cleared::Scrollback),
        core::Found::Reset => Found::Reset,
        core::Found::ScreenAsked => Found::ScreenAsked,
        core::Found::Batch(core::Batch::Began) => Found::Batch(Batch::Began),
        core::Found::Batch(core::Batch::Ended) => Found::Batch(Batch::Ended),
        core::Found::MayAnswer => Found::MayAnswer,
        core::Found::MayPush(core::Pushes::Rows(rows)) => Found::MayPush(Pushes::Rows(rows)),
        core::Found::MayPush(core::Pushes::Screen) => Found::MayPush(Pushes::Screen),
        core::Found::MayPush(core::Pushes::Characters(characters)) => {
            Found::MayPush(Pushes::Characters(characters))
        }
        core::Found::ErasedBelow(draw) => Found::ErasedBelow(draw.map(|draw| Draw {
            up: draw.up,
            under_a_line: draw.under_a_line,
        })),
        core::Found::Up => Found::Up,
        core::Found::AskedItsName => Found::AskedItsName,
    }));
}
