use alacritty_terminal::vte::{Params, Parser, Perform};

use crate::constants::{
    ALTERNATE_SCREEN_MODES, ANSWERED, ASKS_THE_NAME, BATCH_MODE, BELL, CARRIAGE_RETURN,
    COLUMNS_MODE, CURSOR_UP, DELETE_LINES, ERASE_BELOW, ERASE_IN_DISPLAY, ERASE_SCREEN,
    ERASE_SCROLLBACK, FULL_RESET, IDENTIFY, LOOK, OF_THE_TERMINAL, OSC_BETWEEN_PARTS, OSC_MOST,
    OSC_PARTS_KEPT, PRIVATE, REPEAT, RESET_MODE, SCROLL_UP, SET_MODE, ST_LAST_BYTE, THE_NAME,
};
use crate::happened::{Batch, Cleared, NotWhole, OscEnd};
use crate::zsh_draw::{Draw, ZshDraw};

// What Flux's own parser found at one byte, from the bytes alone.
pub(crate) enum Found {
    Osc { payload: Vec<u8>, ended: OscEnd },
    OscNotWhole(NotWhole),
    Cleared(Cleared),
    Reset,
    // A mode that may switch screens was set or reset. Whether the
    // screens switched is the library's to say, once it has had the
    // byte.
    ScreenAsked,
    Batch(Batch),
    // A sequence the library may answer, so its answer is taken at
    // this byte.
    MayAnswer,
    // A sequence that may move more rows off the main screen's top
    // than it has bytes, at this byte. It is nothing to tell: the
    // feed stops here to see that there is room for them.
    MayPush(Pushes),
    // An erase of all from the cursor down, and whether a shell draws
    // its prompt whole after it. Nothing to tell: the feed stops before
    // this byte, as the erase may have to be done elsewhere.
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
    // a character is (`csi_dispatch`'s `b`, `vte/src/ansi.rs`).
    Characters(u16),
}

// Flux's own parser, which reads the bytes before the library does.
// The library drops every OSC it has no use for, a shell's marks
// among them, and says nothing of when it clears, switches screens
// or is asked to batch, nor of how many rows it is about to move
// off the screen. This parser finds each of those and stops at its
// last byte, so the library can be fed that far and no
// further before anyone is told. It keeps what it has read of a
// sequence from one call to the next, as the library's does.
#[derive(Default)]
pub(crate) struct Finder {
    parser: Parser,
    notes: Notes,
}

impl Finder {
    // Reads `bytes` up to the last byte of the first sequence in
    // them that something was found in, else all of them. What was
    // found there is added to `found`; how many bytes were read is
    // given back.
    pub(crate) fn read(&mut self, bytes: &[u8], found: &mut Vec<Found>) -> usize {
        let read = self.parser.advance_until_terminated(&mut self.notes, bytes);
        found.append(&mut self.notes.found);
        read
    }

    pub(crate) const fn rang(&self) -> u64 {
        self.notes.rang
    }
}

// Each rule here is the library's own, read from its source
// (`vte/src/ansi.rs` and `alacritty_terminal/src/term/mod.rs`): what
// is found must be what the library then does.
#[derive(Default)]
struct Notes {
    found: Vec<Found>,
    zsh_draw: ZshDraw,
    // How many bells were rung. It is counted and not found: the parser
    // reads a run of text whole and stops at no byte in it, so a bell
    // has no moment to be told at. One that ends an OSC rings nothing.
    rang: u64,
}

impl Notes {
    fn mode(&mut self, mode: u16, set: bool) {
        if ALTERNATE_SCREEN_MODES.contains(&mode) {
            self.found.push(Found::ScreenAsked);
        } else if mode == BATCH_MODE {
            let batch = if set { Batch::Began } else { Batch::Ended };
            self.found.push(Found::Batch(batch));
        } else if mode == COLUMNS_MODE {
            self.found.push(Found::Cleared(Cleared::Screen));
        } else {
            // No other mode is anything to tell.
        }
    }

    fn modes(&mut self, params: &Params, set: bool) {
        for mode in params.iter().filter_map(|param| param.first().copied()) {
            self.mode(mode, set);
        }
    }
}

impl Perform for Notes {
    fn print(&mut self, _character: char) {
        self.zsh_draw.wrote();
    }

    fn execute(&mut self, byte: u8) {
        if byte == CARRIAGE_RETURN {
            self.zsh_draw.stayed_on_its_row();
        } else {
            self.zsh_draw.did(byte);
        }
        if byte == BELL {
            self.rang = self.rang.saturating_add(1);
        }
    }

    fn osc_dispatch(&mut self, params: &[&[u8]], bell_terminated: bool) {
        // The parser says only whether a bell ended it: an OSC cut
        // short by a cancel or by another sequence comes as one
        // ended by ST does.
        let ended = if bell_terminated {
            OscEnd::Bell
        } else {
            OscEnd::St
        };
        self.zsh_draw.stayed_on_its_row();
        self.found.push(osc(params, ended));
    }

    fn csi_dispatch(&mut self, params: &Params, intermediates: &[u8], ignore: bool, action: char) {
        // The library acts on no sequence the parser cut short.
        if ignore {
            return;
        }
        let moved = !matches!(
            action,
            CURSOR_UP | LOOK | ERASE_IN_DISPLAY | SET_MODE | RESET_MODE
        );
        if moved {
            self.zsh_draw.wrote();
        }
        match (action, intermediates) {
            (CURSOR_UP, []) => {
                self.zsh_draw.went_up(usize::from(count(params)));
                self.found.push(Found::Up);
            }
            (LOOK, []) => self.zsh_draw.set_a_look(params),
            (ERASE_IN_DISPLAY, []) => match first(params) {
                ERASE_BELOW => {
                    let draw = self.zsh_draw.erased_below();
                    self.found.push(Found::ErasedBelow(draw));
                }
                ERASE_SCREEN => {
                    self.found.push(Found::Cleared(Cleared::Screen));
                    self.found.push(Found::MayPush(Pushes::Screen));
                }
                ERASE_SCROLLBACK => self.found.push(Found::Cleared(Cleared::Scrollback)),
                // An erase of part of the screen is no clear.
                _ => {}
            },
            (SCROLL_UP | DELETE_LINES, []) => {
                self.found.push(Found::MayPush(Pushes::Rows(count(params))));
            }
            (REPEAT, []) => {
                self.found
                    .push(Found::MayPush(Pushes::Characters(count(params))));
            }
            (SET_MODE, [PRIVATE]) => {
                self.zsh_draw.stayed_on_its_row();
                self.modes(params, true);
            }
            (RESET_MODE, [PRIVATE]) => {
                self.zsh_draw.stayed_on_its_row();
                self.modes(params, false);
            }
            (ASKS_THE_NAME, [OF_THE_TERMINAL]) if first(params) == THE_NAME => {
                self.found.push(Found::AskedItsName);
            }
            _ if ANSWERED.contains(&action) => self.found.push(Found::MayAnswer),
            _ => {}
        }
    }

    fn esc_dispatch(&mut self, intermediates: &[u8], _ignore: bool, byte: u8) {
        if byte != ST_LAST_BYTE {
            self.zsh_draw.wrote();
        }
        match (byte, intermediates) {
            (FULL_RESET, []) => self.found.push(Found::Reset),
            (IDENTIFY, []) => self.found.push(Found::MayAnswer),
            _ => {}
        }
    }

    fn terminated(&self) -> bool {
        !self.found.is_empty()
    }
}

// The first number of a sequence, which is nought when none is
// written.
fn first(params: &Params) -> u16 {
    params
        .iter()
        .next()
        .and_then(|param| param.first().copied())
        .unwrap_or_default()
}

// How many times a sequence is to do what it does: its first
// number, and once where none is written or nought is (the
// library's `next_param_or(1)`, `vte/src/ansi.rs`).
fn count(params: &Params) -> u16 {
    first(params).max(1)
}

// An OSC's parts joined by the `;` the parser took out from between
// them. One that comes with as many parts as the parser keeps may
// have lost what followed them, and is refused.
fn osc(parts: &[&[u8]], ended: OscEnd) -> Found {
    if parts.len() >= OSC_PARTS_KEPT {
        return Found::OscNotWhole(NotWhole::TooManyParts);
    }
    let between = parts.len().saturating_sub(1);
    let length = parts.iter().map(|part| part.len()).sum::<usize>() + between;
    if length > OSC_MOST {
        return Found::OscNotWhole(NotWhole::TooLong);
    }
    Found::Osc {
        payload: parts.join(&OSC_BETWEEN_PARTS),
        ended,
    }
}
