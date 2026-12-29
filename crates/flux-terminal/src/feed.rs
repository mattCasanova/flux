use flux_blocks::Scrollback;
use flux_math::PaneHeights;
use flux_palette::Palette;
use flux_paneframe::ClipboardAsk;
use flux_screenbuffer::{
    Batch, Cleared, Feed, Happened, NotWhole, OscEnd, Screen, ScreenBuffer, Title,
};

use crate::answers::Answers;
use crate::clipboard;
use crate::color_question::{self, Answer};
use crate::frame::Under;
use crate::input_box::Laid;
use crate::marks::Marks;
use crate::status::Records;
use crate::waits::tend;

// Feeds the screen what a program wrote and acts on each thing that
// happens in it, the screen then as it was at that thing's byte.
// This is the one place that can: whoever holds a terminal is given
// only what it must do itself, the bytes to write back to the
// program, in the order they came. It is handed the screen and the
// lines kept by the one that owns both (`Output::feed`), and by
// nobody else.
//
// Every kind of thing is named, so a kind the screen comes to tell
// stops the build here and is not dropped unseen.
pub(crate) fn feed(
    screen: &mut ScreenBuffer,
    kept: Kept<'_>,
    (palette, status): (&Palette, &mut Records),
    mut marked: Option<Marked<'_>>,
    bytes: &[u8],
) -> Fed {
    let Kept {
        scrollback,
        may_wait,
    } = kept;
    let mut answers = Answers::default();
    let mut copies = Vec::new();
    let mut wiped = false;
    let mut feed = screen.feed(bytes);
    while let Some(happened) = feed.step() {
        match happened {
            Happened::Osc { payload, ended } => {
                answers.colors_answered(osc(&payload, ended, palette));
                copies.extend(clipboard::asked(&payload));
                if let Some(Marked { marks, heights }) = &mut marked {
                    marks.osc(&payload, *heights, &mut feed, scrollback);
                }
                let running = || scrollback.running().map(|runs| runs.block);
                if let Some(asked) = status.hear(&payload, running) {
                    answers.status_is_listened_to(asked);
                }
            }
            Happened::OscNotWhole(why) => osc_not_whole(why),
            Happened::Cleared(what) => {
                wiped |= cleared(what, &mut feed, scrollback, marked.as_ref());
            }
            Happened::Reset => {
                reset(feed.screen(), scrollback, marked.as_ref());
                titled(Title::Set(None), scrollback, marked.as_mut());
                wiped = true;
            }
            Happened::Switched(to) => switched(to, &mut feed, scrollback, marked.as_mut()),
            Happened::Batch(batch) => batched(batch),
            Happened::Replied(reply) => answers.screen_answered(reply),
            Happened::Titled(title) => titled(title, scrollback, marked.as_mut()),
            Happened::RowsWait => {
                let may_wait = may_wait && lets_rows_wait(marked.as_ref(), scrollback);
                tend(&mut feed, scrollback, may_wait);
            }
            Happened::RowsGoNext => keep_waiting(&mut feed, scrollback),
        }
    }
    Fed {
        answers: answers.into_bytes(),
        copies,
        wiped,
    }
}

// The lines kept, and whether the rows that leave the screen may be
// left above it and not made into more of them yet (`waits.rs`): the
// word of whoever holds the screen, which knows what its pane shows.
pub(crate) struct Kept<'a> {
    pub(crate) scrollback: &'a mut Scrollback,
    pub(crate) may_wait: bool,
}

// A shell's marks say where its prompt is, and from a prompt on what
// a pane shows turns on which line each row is of. So under a prompt
// rows are made into lines as they leave the screen. They may wait
// while a command runs: all of them are that command's. And before
// the shell has sent a mark, as in a pane whose shell sends none.
pub(crate) fn lets_rows_wait(marked: Option<&Marked<'_>>, scrollback: &Scrollback) -> bool {
    marked.is_none_or(|marked| marked.marks.lets_rows_wait(scrollback))
}

// What reads a shell's marks, where it sends any, and the heights its
// pane is laid out by.
pub(crate) struct Marked<'a> {
    pub(crate) marks: &'a mut Marks,
    pub(crate) heights: PaneHeights,
}

// What a feed came to, for the one who owns the screen and the
// lines kept: what the program is answered, and whether the lines
// kept were wiped in it, which a view scrolled back among them is
// put at rest for.
pub(crate) struct Fed {
    pub(crate) answers: Vec<u8>,
    // What it asked of the clipboard, which is no answer: it is told to
    // whoever holds the terminal.
    pub(crate) copies: Vec<ClipboardAsk>,
    pub(crate) wiped: bool,
}

// What a program is to be answered for an OSC. A question about a
// color is the one kind answered: from the palette the terminal was
// made with, ended as it was asked, and at the place the OSC is
// told, so a program that asks its cursor's place, a color and then
// what the terminal is reads the three answers in that order.
//
// This is handed the program's bytes, so it is not handed the
// answers: it gives back `Answer`s, which hold none of them
// (`answers.rs`). A shell's mark is read beside this (`marks.rs`),
// and is answered nothing, and so is an ask of the clipboard
// (`clipboard.rs`), which is told to whoever holds the terminal. A
// program's word of what it is doing is read there too (`status.rs`),
// and its question whether anyone listens is answered in fixed words.
fn osc(payload: &[u8], ended: OscEnd, palette: &Palette) -> Vec<Answer> {
    color_question::answers(payload, ended, palette)
}

// By its kind alone: an OSC holds what a program wrote.
fn osc_not_whole(why: NotWhole) {
    log::debug!("an OSC is not read, as it did not come whole: {why:?}");
}

// The rows that have left the screen's top are taken out of it and
// kept as lines, every one a lift takes: before what a program does
// next takes them (`RowsGoNext`), and before its clear, which puts a
// floor under them.
fn keep_waiting(feed: &mut Feed<'_>, scrollback: &mut Scrollback) {
    scrollback.keep_lifted(&feed.lift());
}

// What a program's clear does to the lines kept, on the main
// screen. A clear told with the alternate screen in front changes
// nothing kept: that screen has nothing above it.
//
// A clear of the screen puts the floor after every line there is:
// the pane shows nothing from before the clear, however tall it is
// made, and what was above it is kept, a scroll away. An erase of
// the whole screen moved its rows off its top, and those are kept
// first, under the floor with the rest. The column mode's clear
// blanked the rows where they were and moved none: there the floor
// alone keeps the lines above from being drawn over a screen their
// program has just cleared.
//
// An erase of the scrollback empties the lines kept: the screen
// has already let go of the rows that waited above it. Where marks
// take rows off the screen, those the pane still shows are lines kept
// already, and stay: a pane with no marks would have them on its
// screen, which this erase does not touch. True where the lines kept
// were wiped.
fn cleared(
    what: Cleared,
    feed: &mut Feed<'_>,
    scrollback: &mut Scrollback,
    marked: Option<&Marked<'_>>,
) -> bool {
    if feed.screen().in_front() == Screen::Alternate {
        return false;
    }
    match what {
        Cleared::Screen => {
            keep_waiting(feed, scrollback);
            scrollback.floor_here();
            if let Some(Marked { marks, .. }) = marked {
                marks.screen_cleared(feed.screen(), scrollback);
            }
            false
        }
        Cleared::Scrollback => {
            if let Some(marked) = marked {
                let screen = feed.screen();
                let laid = Laid::of(Some(&*marked.marks), marked.heights, screen, scrollback);
                let under = Under::of(screen, laid);
                let at_rest = under.rest(&under.column(scrollback)).place();
                scrollback.wipe_above(at_rest);
            } else {
                scrollback.wipe();
            }
            true
        }
    }
}

// The screen and what waited above it are gone, and the lines kept
// go with them. Every mode is as at the start, which is the
// screen's to hold.
fn reset(screen: &ScreenBuffer, scrollback: &mut Scrollback, marked: Option<&Marked<'_>>) {
    scrollback.wipe();
    if let Some(Marked { marks, .. }) = marked {
        marks.screen_cleared(screen, scrollback);
    }
}

// Nothing is lifted while the alternate screen is in front, which
// the screen holds itself: what the marks told there have to cut is
// cut once the main one is back.
fn switched(
    to: Screen,
    feed: &mut Feed<'_>,
    scrollback: &mut Scrollback,
    marked: Option<&mut Marked<'_>>,
) {
    if let (Screen::Main, Some(Marked { marks, .. })) = (to, marked) {
        marks.main_is_back(feed, scrollback);
    }
}

// It is among the facts, and in no frame. Where the shell sends no marks
// nothing says whose it is, and it is nobody's.
fn titled(title: Title, scrollback: &mut Scrollback, marked: Option<&mut Marked<'_>>) {
    if let Some(marked) = marked {
        marked.marks.titled(title, scrollback);
    }
}

// A batch's changes are not shown as one yet, and a mark inside it is
// acted on as any is: the screen never holds a batch's bytes back.
const fn batched(_batch: Batch) {}
