use std::mem;

use flux_blocks::Scrollback;
use flux_marks::{Fault, MarkError, MarkKind, Nonce, ShellMark, read};
use flux_math::RowsTall;
use flux_screenbuffer::{Feed, ScreenBuffer};

use crate::cuts::{Cuts, Prompt};

// The marks of a pane whose shell Flux gave a nonce to: what reads
// them, and what cuts by them. A pane with no nonce has neither.
#[derive(Debug)]
pub(crate) struct Marks {
    reader: MarkReader,
    cuts: Cuts,
    // Of the room above each prompt they tell of.
    strip_height: RowsTall,
}

impl Marks {
    pub(crate) fn new(nonce: Nonce, strip_height: RowsTall) -> Self {
        Self {
            reader: MarkReader::new(nonce),
            cuts: Cuts::default(),
            strip_height,
        }
    }

    pub(crate) const fn strip_height(&self) -> RowsTall {
        self.strip_height
    }

    // True when it is another than it was.
    pub(crate) fn set_strip_height(&mut self, height: RowsTall) -> bool {
        mem::replace(&mut self.strip_height, height) != height
    }

    // An OSC, the screen as it was at its last byte.
    pub(crate) fn osc(&mut self, payload: &[u8], feed: &mut Feed<'_>, scrollback: &mut Scrollback) {
        match self.reader.osc(payload) {
            Some(MarkRead::Whole(mark)) => {
                let cursor = feed.screen().cursor();
                log::debug!(
                    "a shell's mark at column {}, row {}: {mark:?}",
                    cursor.column(),
                    cursor.row()
                );
                self.cuts.whole(mark, feed, scrollback);
            }
            Some(MarkRead::Broken(kind)) => self.cuts.broken(kind, feed, scrollback),
            None => {}
        }
    }

    pub(crate) fn main_is_back(&mut self, feed: &mut Feed<'_>, scrollback: &mut Scrollback) {
        self.cuts.main_is_back(feed, scrollback);
    }

    pub(crate) fn screen_cleared(&self, screen: &ScreenBuffer, scrollback: &mut Scrollback) {
        self.cuts.screen_cleared(screen, scrollback);
    }

    pub(crate) const fn prompt(&self) -> Prompt {
        self.cuts.prompt()
    }

    pub(crate) fn shell_ended(&self) {
        self.reader.shell_ended();
    }
}

// It says in the log what it could not read, and acts on nothing.
#[derive(Debug)]
struct MarkReader {
    nonce: Nonce,
    // Whether the shell has sent any, broken ones among them.
    sent: bool,
    // A file can hold thousands, so one is said for all of a pane's.
    said_forged: bool,
    // A fault of the script comes back at every prompt, so each kind
    // and fault is said once. There are a few dozen at most.
    said_broken: Vec<(Option<MarkKind>, Fault)>,
}

// A mark of the pane's own shell.
#[derive(Debug)]
enum MarkRead {
    Whole(ShellMark),
    // Its kind, where its letter says one.
    Broken(Option<MarkKind>),
}

impl MarkReader {
    const fn new(nonce: Nonce) -> Self {
        Self {
            nonce,
            sent: false,
            said_forged: false,
            said_broken: Vec::new(),
        }
    }

    // None is an OSC that is no mark of this pane's shell.
    fn osc(&mut self, payload: &[u8]) -> Option<MarkRead> {
        let mark = match read(payload, &self.nonce) {
            Ok(None) => return None,
            Ok(Some(mark)) => MarkRead::Whole(mark),
            Err(MarkError::Forged) => {
                self.forged();
                return None;
            }
            Err(error @ MarkError::Broken { kind, why }) => {
                if !self.said_broken.contains(&(kind, why)) {
                    log::warn!("{error}: {why}: said once a pane");
                    self.said_broken.push((kind, why));
                }
                MarkRead::Broken(kind)
            }
        };
        self.sent = true;
        Some(mark)
    }

    fn forged(&mut self) {
        if !self.said_forged {
            log::debug!(
                "text in a pane makes itself out to be a shell's mark, and is not read as one: said once a pane"
            );
            self.said_forged = true;
        }
    }

    // An `/etc/zshenv` that sets `ZDOTDIR` keeps zsh from Flux's
    // files, and nothing else would say so.
    fn shell_ended(&self) {
        if !self.sent {
            log::debug!("a shell that was given a nonce ended and never sent a mark");
        }
    }
}
