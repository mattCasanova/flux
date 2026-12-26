use std::fmt::{self, Debug, Formatter};
use std::path::{Path, PathBuf};
use std::time::SystemTime;

use flux_history::History;
use flux_input::{Composed, Composing, KeyInput, Modifiers};
use flux_keys::Keyboard;
use flux_paneframe::PaneFrame;

use crate::live::PaneRules;

// What is typed to a pane, as one message: it is handed down, a
// method a layer, to whatever fills the pane, which alone knows
// what becomes of each kind and whether what is drawn changed. A
// new kind is a variant here, and the compiler asks whoever matches
// on it for its arm.
//
// Each kind holds a type whose `Debug` leaves out what was typed
// (`flux-input`'s, and `Pasted`), so this one's does too.
//
// A key comes with what was held and with the keyboard it was typed
// on: what it sends a program turns on all three, and only what
// fills the pane knows what the program asked besides. The commands run
// before are lent with it, for a pane's box to walk through, and the home
// folder, for a word there to be completed. Text an
// input method made comes with neither: it is text, whatever was
// held. What is pasted comes as it was copied, text or files: what
// it is sent as turns on who takes it.
#[derive(Clone, Copy, Debug)]
pub(crate) enum Typing<'a> {
    Key {
        key: &'a KeyInput,
        held: Modifiers,
        keyboard: Keyboard,
        history: &'a History,
        // By the calendar, for when each of them ran.
        date: SystemTime,
        by: ReadBy<'a>,
    },
    Composed(&'a Composed),
    Composing(&'a Composing),
    Paste(Pasted<'a>),
}

// What a line in a pane's box is read by, besides the line: the home
// folder, for a word there to be completed and colored, and what the
// settings say of both.
#[derive(Clone, Copy, Debug)]
pub(crate) struct ReadBy<'a> {
    pub(crate) home: Option<&'a Path>,
    pub(crate) rules: PaneRules,
}

// Which way through the edits of a line.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(crate) enum Undoing {
    Undo,
    Redo,
}

// What was pasted, as it came off the clipboard: text, or files.
// Files travel as files, and are written as text only by whoever
// takes them: how a path is typed turns on the taker, and some take
// none.
//
// It is what a person copied, so it is printed no more than what
// they typed is, and less: not its length, as a password is copied
// more often than typed.
#[derive(Clone, Copy)]
pub(crate) enum Pasted<'a> {
    Text(&'a str),
    Files(&'a [PathBuf]),
}

impl Debug for Pasted<'_> {
    fn fmt(&self, f: &mut Formatter<'_>) -> fmt::Result {
        f.write_str(match self {
            Self::Text(_) => "Text(hidden)",
            Self::Files(_) => "Files(hidden)",
        })
    }
}

// What came of something typed, on its way back up from whoever
// took it. `new` is what is then shown, where typing changed it: a
// pane's frame, and further up only that there is one. `outcome`
// is what became of what was typed. Of a key nobody reads it: a
// key refused is the log's alone. Of a paste, whoever pasted says
// it on screen.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(crate) struct Typed<New> {
    pub(crate) new: New,
    pub(crate) outcome: Outcome,
}

// What a pane then shows, where typing changed it: another frame, or another
// line in its box.
#[derive(Clone, Debug, Default, PartialEq)]
pub(crate) struct NewInPane {
    pub(crate) frame: Option<PaneFrame>,
    pub(crate) in_the_box: bool,
}

// One answer, the worst of what happened: files with a name left
// out whose other paths a shell then refused were refused.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub(crate) enum Outcome {
    // There was nothing to send, or nobody to take it.
    #[default]
    Nothing,
    // All of it was taken: by a field of Flux's own, or by a shell,
    // to be written to its program.
    Taken,
    // The pane's shell took none of it: its program is not reading.
    Refused,
    // More than there is room for where it was to go: none of it went in.
    TooLong,
    // Files, handed to what takes none.
    FilesNotTaken,
    // Files, some with names that cannot be typed. Those were left
    // out, and the rest, if there were any, were taken.
    NamesLeftOut,
}

impl<New: Default> Typed<New> {
    pub(crate) fn nothing() -> Self {
        Self {
            new: New::default(),
            outcome: Outcome::Nothing,
        }
    }
}

impl<New> Typed<New> {
    pub(crate) fn map<Other>(self, new: impl FnOnce(New) -> Other) -> Typed<Other> {
        Typed {
            new: new(self.new),
            outcome: self.outcome,
        }
    }
}

// What was sent took the box's line or its caret with it.
pub(crate) fn with_the_box(typed: Typed<NewInPane>) -> Typed<NewInPane> {
    typed.map(|new| NewInPane {
        in_the_box: true,
        ..new
    })
}

// Typed in a pane's box, and no more than that.
pub(crate) const fn in_the_box(edited: bool) -> Typed<NewInPane> {
    Typed {
        new: NewInPane {
            frame: None,
            in_the_box: edited,
        },
        outcome: if edited {
            Outcome::Taken
        } else {
            Outcome::Nothing
        },
    }
}
