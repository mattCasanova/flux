use std::fmt;

// One thing that happened at one byte of what a program wrote, as
// the feed tells it: the screen is then as it was at that byte.
#[derive(Clone, PartialEq, Eq)]
pub enum Happened {
    // An OSC, with nothing read into it: which OSC it is, and what
    // it means, is its reader's to say. The payload is what the
    // parser gives of it, which is not always the bytes as sent: a
    // control character inside it is left out (a line feed or a tab
    // in a title; a delete is kept), and one cut short by a cancel,
    // a substitute or an escape that begins something else is told
    // as if it were whole, ended by ST.
    Osc { payload: Vec<u8>, ended: OscEnd },
    // An OSC came that is not handed on, as it could not be handed
    // on whole.
    OscNotWhole(NotWhole),
    Cleared(Cleared),
    // The program reset the terminal: the screen and what scrolled
    // off it are gone, every mode is as at the start, and there is no
    // title, nor any kept.
    Reset,
    // Which screen is in front from this byte on.
    Switched(Screen),
    Batch(Batch),
    // What the screen answers the program, to be written to it.
    // An answer is one of the things told, in its place among them,
    // and not kept in a list of its own: a program's question about
    // a color will be answered from its OSC by whoever is told, and
    // that answer must leave in order with the screen's own. A
    // program asks a color and then what the terminal is, and reads
    // which answer comes back first.
    Replied(Vec<u8>),
    // The program's title is another, or is said again: told after the OSC
    // that set it, as the library read that one.
    Titled(Title),
    // More rows that have left the main screen's top wait above it
    // than may, and what is fed next may move more off the screen
    // than the library has room to keep. Lifted now (`Feed::lift`),
    // none is lost; nor is any that matters where the oldest are let
    // go (`Feed::let_go`), by whoever knows that nobody will ask for
    // them.
    // It is told for no byte of the program's: the screen is as it
    // was at the last byte fed, and every row that waits is older
    // than whatever is told next. Whoever does neither loses the
    // oldest rows past the library's bound, as a screen nobody
    // lifts from always has.
    RowsWait,
    // Rows wait above the main screen, and the byte fed next takes
    // every one: it erases them, or it may put the alternate screen
    // in front of theirs. Told as `RowsWait` is. Lifted now, none is
    // lost.
    RowsGoNext,
}

// None is no title: an empty one is none. It is anyone's text, no longer
// than `TITLE_MOST`.
#[derive(Clone, PartialEq, Eq)]
pub enum Title {
    Set(Option<String>),
    // One that was kept aside (`CSI 22 t`) and is the title again
    // (`CSI 23 t`), which may be from before the program that asks.
    PutBack(Option<String>),
}

// How an OSC was ended. An answer made from its payload ends as the
// question did.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum OscEnd {
    Bell,
    St,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum NotWhole {
    TooLong,
    TooManyParts,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Cleared {
    Screen,
    Scrollback,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Screen {
    Main,
    Alternate,
}

// A program's changes to the screen that are to be shown as one.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Batch {
    Began,
    Ended,
}

// Written by hand, to leave out what a program wrote: a mark holds
// the command a person typed, and no line of the log may.
impl fmt::Debug for Happened {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            Self::Osc { payload, ended } => {
                write!(f, "Osc({} bytes, ended by {ended:?})", payload.len())
            }
            Self::OscNotWhole(why) => write!(f, "OscNotWhole({why:?})"),
            Self::Cleared(what) => write!(f, "Cleared({what:?})"),
            Self::Reset => f.write_str("Reset"),
            Self::Switched(to) => write!(f, "Switched({to:?})"),
            Self::Batch(batch) => write!(f, "Batch({batch:?})"),
            Self::Replied(bytes) => write!(f, "Replied({} bytes)", bytes.len()),
            Self::Titled(title) => write!(f, "Titled({title:?})"),
            Self::RowsWait => f.write_str("RowsWait"),
            Self::RowsGoNext => f.write_str("RowsGoNext"),
        }
    }
}

impl fmt::Debug for Title {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        let (how, title) = match self {
            Self::Set(title) => ("Set", title),
            Self::PutBack(title) => ("PutBack", title),
        };
        let bytes = title.as_ref().map_or(0, String::len);
        write!(f, "{how}({bytes} bytes)")
    }
}
