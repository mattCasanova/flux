use flux_blocks::{HiddenBytes, Scrollback};
use flux_marks::{Fault, MarkError, MarkKind, Nonce, ShellMark, read};
use flux_math::{PaneHeights, RowsTall};
use flux_paneframe::Reply;
use flux_screenbuffer::{Feed, ScreenBuffer, Title};

use crate::cuts::{Cuts, Prompt};
use crate::input_box::{BoxHasRoom, needs_all_of};

// The marks of a pane whose shell Flux gave a nonce to: what reads
// them, and what cuts by them. A pane with no nonce has neither.
#[derive(Debug)]
pub(crate) struct Marks {
    reader: MarkReader,
    cuts: Cuts,
}

impl Marks {
    pub(crate) fn new(nonce: Nonce) -> Self {
        Self {
            reader: MarkReader::new(nonce),
            cuts: Cuts::default(),
        }
    }

    // An OSC, the screen as it was at its last byte.
    pub(crate) fn osc(
        &mut self,
        payload: &[u8],
        heights: PaneHeights,
        feed: &mut Feed<'_>,
        scrollback: &mut Scrollback,
    ) {
        let read = self.reader.osc(payload);
        if read.is_some() {
            // A mark is a place among the lines, and those that wait
            // above the screen come before it: they are made first,
            // so that it is the same place however long they waited.
            scrollback.keep_lifted(&feed.lift());
        }
        match read {
            Some(MarkRead::Whole(mark)) => {
                let cursor = feed.screen().cursor();
                log::debug!(
                    "a shell's mark at column {}, row {}: {mark:?}",
                    cursor.column(),
                    cursor.row()
                );
                self.cuts.whole(mark, heights, feed, scrollback);
            }
            Some(MarkRead::Broken(kind)) => self.cuts.broken(kind, feed, scrollback),
            None => {}
        }
    }

    // `feed::lets_rows_wait`.
    pub(crate) fn lets_rows_wait(&self, scrollback: &Scrollback) -> bool {
        !self.reader.sent || scrollback.running().is_some()
    }

    pub(crate) fn titled(&mut self, title: Title, scrollback: &mut Scrollback) {
        self.cuts.titled(title, scrollback);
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

    pub(crate) const fn prompts_opened(&self) -> usize {
        self.cuts.prompts_opened()
    }

    pub(crate) const fn box_has_room(&self) -> BoxHasRoom {
        self.cuts.box_has_room()
    }

    pub(crate) const fn box_stays(&self) -> RowsTall {
        self.cuts.box_stays()
    }

    pub(crate) const fn box_falls(&mut self) {
        self.cuts.box_falls();
    }

    // Only a command that runs may need the box's room: what is on the
    // screen before is the shell's, and it may be more than a line's.
    pub(crate) fn screen_is(&mut self, screen: &ScreenBuffer, heights: PaneHeights, runs: bool) {
        if runs && self.box_has_room() == BoxHasRoom::Yes && needs_all_of(heights, screen) {
            self.cuts.box_loses_its_room();
        }
    }

    pub(crate) const fn folder(&self) -> Option<&HiddenBytes> {
        self.cuts.folder()
    }

    pub(crate) const fn has_news(&self) -> bool {
        self.cuts.has_news()
    }

    pub(crate) fn take_replies(&mut self) -> Vec<Reply> {
        self.cuts.take_replies()
    }

    pub(crate) fn take_started(&mut self) -> Vec<HiddenBytes> {
        self.cuts.take_started()
    }

    pub(crate) const fn take_names(&mut self) -> Option<HiddenBytes> {
        self.cuts.take_names()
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
