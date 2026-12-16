//! The desktop outside Flux: the system clipboard, and what opens a
//! file or a link in another program.

use std::sync::Arc;

use arboard::Clipboard;

use super::links::Opener;

/// Opens a file for the user outside Flux.
pub(crate) type OpenFile = Arc<dyn Fn(&std::path::Path) -> std::io::Result<()> + Send + Sync>;

/// Flux's way out to the desktop. The two openers are fields so
/// tests can stand in for the desktop.
pub(crate) struct Desktop {
    /// Opens a file in the desktop's text editor.
    pub(crate) open_file: OpenFile,
    /// Hands a Cmd+clicked link to the desktop.
    pub(crate) opener: Opener,
    /// System clipboard handle. Lazily created so a clipboard init failure
    /// doesn't take down the whole app on startup.
    clipboard: Option<Clipboard>,
}

impl Desktop {
    /// The real desktop; the clipboard is not asked for until used.
    pub(crate) fn new() -> Self {
        Self {
            open_file: Arc::new(crate::platform::open_in_editor),
            opener: Arc::new(crate::platform::open_link),
            clipboard: None,
        }
    }

    /// The clipboard, asked for from the system the first time.
    fn clipboard(&mut self) -> Option<&mut Clipboard> {
        if self.clipboard.is_none() {
            match Clipboard::new() {
                Ok(cb) => self.clipboard = Some(cb),
                Err(e) => {
                    log::error!("Clipboard init failed: {e}");
                    return None;
                }
            }
        }
        self.clipboard.as_mut()
    }

    /// Put `text` on the system clipboard.
    pub(crate) fn set_clipboard_text(&mut self, text: String) {
        if let Some(cb) = self.clipboard()
            && let Err(e) = cb.set_text(text)
        {
            log::warn!("Clipboard copy failed: {e}");
        }
    }

    /// The text on the system clipboard, if it holds any.
    pub(crate) fn clipboard_text(&mut self) -> Option<String> {
        match self.clipboard()?.get_text() {
            Ok(text) => Some(text),
            Err(e) => {
                log::warn!("Clipboard read failed: {e}");
                None
            }
        }
    }
}
