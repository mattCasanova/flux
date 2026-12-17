//! The desktop outside Flux: the system clipboard, and what opens a
//! file or a link in another program.

use std::path::PathBuf;
use std::sync::Arc;

use arboard::Clipboard;

use super::links::Opener;

/// Opens a file for the user outside Flux.
pub(crate) type OpenFile = Arc<dyn Fn(&std::path::Path) -> std::io::Result<()> + Send + Sync>;

/// A read of the clipboard failed, for a reason other than its
/// holding nothing of the kind asked for, and the board has said why
/// in the log. Nothing more is asked of it for the same press: a board
/// that would not open says so once.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(crate) struct Failed;

/// What a read of one kind gave: that kind, if the board holds it.
pub(crate) type Read<T> = Result<Option<T>, Failed>;

/// Where copied text is put and pasted text is read from: the
/// system clipboard, or what stands in for it in a test.
pub(crate) trait Board {
    /// Put `text` there. False if it was not taken, which the board
    /// has then said in the log.
    fn set_text(&mut self, text: String) -> bool;
    /// The text there, if it holds any.
    fn text(&mut self) -> Read<String>;
    /// The files there (copied in the Finder), in the board's order,
    /// if it holds any.
    fn files(&mut self) -> Read<Vec<PathBuf>>;
    /// Whether it holds a picture; not if it could not be read, which
    /// the board has said.
    fn has_picture(&mut self) -> bool;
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
    pub(crate) fn clipboard_text(&mut self) -> Read<String> {
        self.clipboard.text()
    }

    /// The files on the system clipboard, in its order, if it holds
    /// any.
    pub(crate) fn clipboard_files(&mut self) -> Read<Vec<PathBuf>> {
        self.clipboard.files()
    }

    /// Whether the system clipboard holds a picture. The real one is
    /// read whole to say so: ask only when nothing else is there.
    pub(crate) fn clipboard_has_picture(&mut self) -> bool {
        self.clipboard.has_picture()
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

    fn text(&mut self) -> Read<String> {
        // No clipboard to be had: `handle` has said so.
        let cb = self.handle().ok_or(Failed)?;
        taken("text", cb.get_text())
    }

    fn files(&mut self) -> Read<Vec<PathBuf>> {
        let cb = self.handle().ok_or(Failed)?;
        let files = taken("files", cb.get().file_list())?;
        Ok(files.map(|files| files.into_iter().map(without_line_end).collect()))
    }

    fn has_picture(&mut self) -> bool {
        // Read and decoded whole: arboard has no cheaper question.
        let Some(cb) = self.handle() else {
            return false;
        };
        picture_there(cb.get_image())
    }
}

/// Whether a read of the clipboard's picture found one: also when it
/// could not be decoded (`ConversionFailure`), which is a warning.
fn picture_there<T>(read: Result<T, arboard::Error>) -> bool {
    match read {
        Err(e @ arboard::Error::ConversionFailure) => {
            log::warn!("Clipboard read of picture failed: {e}");
            true
        }
        other => matches!(taken("picture", other), Ok(Some(_))),
    }
}

/// `path` with one `\r` taken off its end, if it has one. On Linux
/// arboard reads the copied files from a `text/uri-list`, whose lines
/// end in `\r\n` (RFC 2483), and splits it at `\n` alone: each path
/// keeps the `\r`, and no name with one can be typed. A name that
/// truly ends in `\r` and comes in a list split right loses it here.
fn without_line_end(path: PathBuf) -> PathBuf {
    match path.to_str().and_then(|text| text.strip_suffix('\r')) {
        Some(bare) => PathBuf::from(bare),
        None => path,
    }
}

/// What a read of the clipboard for `what` gave. A board with
/// nothing of that kind on it (`ContentNotAvailable`, as an empty one
/// is) is not a failure: said at debug, where another error is a
/// warning, and [`Failed`].
fn taken<T>(what: &str, read: Result<T, arboard::Error>) -> Read<T> {
    match read {
        Ok(found) => Ok(Some(found)),
        Err(arboard::Error::ContentNotAvailable) => {
            log::debug!("the clipboard holds no {what}");
            Ok(None)
        }
        Err(e) => {
            log::warn!("Clipboard read of {what} failed: {e}");
            Err(Failed)
        }
    }
}

#[cfg(test)]
mod tests {
    use std::path::PathBuf;

    use flux_testlog::logged;
    use log::Level;

    use super::{Failed, taken};

    /// A board with nothing of the kind asked for on it (an empty one
    /// is that) is said at debug, not as a failed read: Cmd+V with a
    /// picture alone asks it for text first. Another error is a
    /// warning, and a failed read, after which the press asks the
    /// board nothing more. No clipboard is touched: the reads are
    /// made up.
    #[test]
    fn a_board_with_nothing_of_a_kind_is_not_a_failed_read() {
        let empty = Err(arboard::Error::ContentNotAvailable);
        let (found, log) = logged(|| taken::<String>("text", empty));
        assert_eq!(found, Ok(None));
        assert_eq!(log, [(Level::Debug, "the clipboard holds no text".into())]);

        let broken = Err(arboard::Error::ConversionFailure);
        let (found, log) = logged(|| taken::<String>("picture", broken));
        assert_eq!(found, Err(Failed));
        let why = arboard::Error::ConversionFailure.to_string();
        let line = format!("Clipboard read of picture failed: {why}");
        assert_eq!(log, [(Level::Warn, line)]);

        let (found, log) = logged(|| taken("files", Ok(vec!["/tmp/a b"])));
        assert_eq!(found, Ok(Some(vec!["/tmp/a b"])));
        assert_eq!(log, []);
    }

    /// A picture that could not be decoded is a picture, with a
    /// warning; an empty board holds none, and neither does one that
    /// could not be read.
    #[test]
    fn a_picture_that_will_not_decode_is_still_a_picture() {
        let reads = [
            (Ok(()), true, None),
            (
                Err(arboard::Error::ConversionFailure),
                true,
                Some(Level::Warn),
            ),
            (
                Err(arboard::Error::ContentNotAvailable),
                false,
                Some(Level::Debug),
            ),
            (
                Err(arboard::Error::ClipboardOccupied),
                false,
                Some(Level::Warn),
            ),
        ];
        for (read, there, said) in reads {
            let what = format!("{read:?}");
            let (found, log) = logged(|| super::picture_there(read));
            assert_eq!(found, there, "{what}");
            let levels: Vec<Level> = log.iter().map(|(level, _)| *level).collect();
            assert_eq!(levels, Vec::from_iter(said), "{what}");
        }
    }

    /// A path from a uri-list split at `\n` alone has one `\r` taken
    /// off its end; a path with none, or with one inside it, is as it
    /// was.
    #[test]
    fn a_path_loses_the_carriage_return_a_uri_list_left_on_it() {
        for (read, wanted) in [
            ("/tmp/my photo.png\r", "/tmp/my photo.png"),
            ("/tmp/my photo.png", "/tmp/my photo.png"),
            ("/tmp/a\r\r", "/tmp/a\r"),
            ("/tmp/a\rb", "/tmp/a\rb"),
            ("\r", ""),
        ] {
            let path = super::without_line_end(PathBuf::from(read));
            assert_eq!(path, PathBuf::from(wanted), "{read:?}");
        }
    }
}
