//! The desktop outside Flux: the system clipboard, and what opens a
//! file or a link in another program.

use std::sync::Arc;

use arboard::Clipboard;

use super::links::Opener;

/// Opens a file for the user outside Flux.
pub(crate) type OpenFile = Arc<dyn Fn(&std::path::Path) -> std::io::Result<()> + Send + Sync>;

/// Where copied text is put and pasted text is read from: the
/// system clipboard, or what stands in for it in a test.
pub(crate) trait Board {
    /// Put `text` there. False if it was not taken, which the board
    /// has then said in the log.
    fn set_text(&mut self, text: String) -> bool;
    /// The text there, if it holds any.
    fn text(&mut self) -> Option<String>;
}

/// Flux's way out to the desktop. Tests stand in for its parts: the
/// openers are fields, and the clipboard has
/// `Desktop::stand_in_clipboard`.
pub(crate) struct Desktop {
    /// Opens a file in the desktop's text editor.
    pub(crate) open_file: OpenFile,
    /// Hands a Cmd+clicked link to the desktop.
    pub(crate) opener: Opener,
    /// The clipboard. Everything Flux copies or pastes goes through
    /// [`Desktop::set_clipboard_text`] and [`Desktop::clipboard_text`].
    clipboard: Box<dyn Board>,
}

impl Desktop {
    /// The real desktop; the clipboard is not asked for until used.
    pub(crate) fn new() -> Self {
        Self {
            open_file: Arc::new(crate::platform::open_in_editor),
            opener: Arc::new(crate::platform::open_link),
            clipboard: Box::new(SystemBoard { handle: None }),
        }
    }

    /// Use `board` for the clipboard from now on, in place of the
    /// system's.
    #[cfg(test)]
    pub(crate) fn stand_in_clipboard(&mut self, board: Box<dyn Board>) {
        self.clipboard = board;
    }

    /// Put `text` on the system clipboard. False if the clipboard
    /// did not take it; why is in the log.
    pub(crate) fn set_clipboard_text(&mut self, text: String) -> bool {
        self.clipboard.set_text(text)
    }

    /// The text on the system clipboard, if it holds any.
    pub(crate) fn clipboard_text(&mut self) -> Option<String> {
        self.clipboard.text()
    }
}

/// The system clipboard.
struct SystemBoard {
    /// Lazily created so a clipboard init failure doesn't take down
    /// the whole app on startup.
    handle: Option<Clipboard>,
}

impl SystemBoard {
    /// The clipboard, asked for from the system the first time.
    fn handle(&mut self) -> Option<&mut Clipboard> {
        if self.handle.is_none() {
            match Clipboard::new() {
                Ok(cb) => self.handle = Some(cb),
                Err(e) => {
                    log::error!("Clipboard init failed: {e}");
                    return None;
                }
            }
        }
        self.handle.as_mut()
    }
}

impl Board for SystemBoard {
    fn set_text(&mut self, text: String) -> bool {
        // No clipboard to be had: `handle` has said so.
        let Some(cb) = self.handle() else {
            return false;
        };
        match cb.set_text(text) {
            Ok(()) => true,
            Err(e) => {
                log::warn!("Clipboard copy failed: {e}");
                false
            }
        }
    }

    fn text(&mut self) -> Option<String> {
        match self.handle()?.get_text() {
            Ok(text) => Some(text),
            Err(e) => {
                log::warn!("Clipboard read failed: {e}");
                None
            }
        }
    }
}
