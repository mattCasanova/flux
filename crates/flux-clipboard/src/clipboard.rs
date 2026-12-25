use std::fmt::{self, Debug, Formatter};
use std::path::PathBuf;

use arboard::Error;

use crate::board::{Board, held};
use crate::error::ClipboardError;
use crate::held::Held;

// The system's clipboard. It is not asked for from the
// system until it is first read or written, so a clipboard that cannot be
// opened is that read's error and not the start's, and it is asked
// for again at the next read.
#[derive(Default)]
pub struct Clipboard {
    opened: Option<arboard::Clipboard>,
}

// The library's clipboard prints nothing of itself.
impl Debug for Clipboard {
    fn fmt(&self, f: &mut Formatter<'_>) -> fmt::Result {
        f.debug_struct("Clipboard")
            .field("opened", &self.opened.is_some())
            .finish()
    }
}

impl Clipboard {
    #[must_use]
    pub const fn new() -> Self {
        Self { opened: None }
    }

    // What the clipboard holds now. It asks the system, and waits
    // for its answer: up to three reads, the last of them a picture
    // read whole. How long that is, is not this crate's to say: the
    // system asks the program that owns what was copied, which
    // answers when it will. A Mac sets it no limit, and on X11 the
    // library gives a read 4 seconds (`board.rs`, `taken`). So
    // whoever calls this waits on something outside Flux, and where
    // it is called from is the caller's to answer for
    // (`crates/flux-engine/CLAUDE.md`, "Paste").
    pub fn read(&mut self) -> Result<Held, ClipboardError> {
        held(&mut System(self.open()?))
    }

    // In place of all it holds. What is copied is in no line of the log.
    pub fn write(&mut self, text: String) -> Result<(), ClipboardError> {
        let written = self.open()?.set_text(text);
        written.map_err(|cause| ClipboardError::Refused(Box::new(cause)))
    }

    fn open(&mut self) -> Result<&mut arboard::Clipboard, ClipboardError> {
        let opened = match self.opened.take() {
            Some(opened) => opened,
            None => arboard::Clipboard::new()
                .map_err(|cause| ClipboardError::NotOpened(Box::new(cause)))?,
        };
        Ok(self.opened.insert(opened))
    }
}

struct System<'a>(&'a mut arboard::Clipboard);

impl Board for System<'_> {
    fn files(&mut self) -> Result<Vec<PathBuf>, Error> {
        self.0.get().file_list()
    }

    fn text(&mut self) -> Result<String, Error> {
        self.0.get_text()
    }

    fn picture(&mut self) -> Result<(), Error> {
        self.0.get_image().map(|_picture| ())
    }
}
