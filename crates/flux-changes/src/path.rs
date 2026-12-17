//! A path as git prints it.

use std::ffi::OsStr;
use std::os::unix::ffi::OsStrExt;

/// A file's path from the repository's root, as the bytes git gave.
///
/// A file name may hold any byte but `/` and NUL, so this is not
/// text: it is handed back to git as it came, and shown through
/// [`GitPath::shown`].
#[derive(Clone, Debug, PartialEq, Eq, PartialOrd, Ord, Hash)]
pub struct GitPath(Vec<u8>);

impl GitPath {
    /// The path of these bytes.
    #[must_use]
    pub fn new(bytes: &[u8]) -> Self {
        Self(bytes.to_vec())
    }

    /// The bytes git gave.
    #[must_use]
    pub fn as_bytes(&self) -> &[u8] {
        &self.0
    }

    /// The path as an argument for git.
    #[must_use]
    pub fn as_os_str(&self) -> &OsStr {
        OsStr::from_bytes(&self.0)
    }

    /// The path for a person to read, on one line: bytes that are not
    /// UTF-8 become U+FFFD, and a control character (a newline, a
    /// tab, an escape) is written as its escape, `\n`, `\t`, `\u{1b}`.
    #[must_use]
    pub fn shown(&self) -> String {
        let text = String::from_utf8_lossy(&self.0);
        let mut shown = String::with_capacity(text.len());
        for c in text.chars() {
            if c.is_control() {
                shown.extend(c.escape_default());
            } else {
                shown.push(c);
            }
        }
        shown
    }
}
