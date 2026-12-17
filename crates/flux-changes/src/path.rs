//! A path as git prints it.

/// The characters that turn the direction text runs in.
///
/// In Unicode's bidirectional algorithm: the Arabic letter mark, the
/// left-to-right and right-to-left marks, the embeddings, overrides
/// and their end, and the isolates and their end.
const TURNS: [char; 12] = [
    '\u{061c}', '\u{200e}', '\u{200f}', '\u{202a}', '\u{202b}', '\u{202c}', '\u{202d}', '\u{202e}',
    '\u{2066}', '\u{2067}', '\u{2068}', '\u{2069}',
];

/// A file's path from the repository's root, as the bytes git gave.
///
/// A file name may hold any byte but `/` and NUL, so this is not
/// text: it is handed back to git as it came, and shown through
/// [`GitPath::shown`]. It is never a path git does not print for a
/// file in the repository (empty, from `/`, or with a `..` part), so
/// one handed back cannot name a file outside the root.
#[derive(Clone, Debug, PartialEq, Eq, PartialOrd, Ord, Hash)]
pub struct GitPath(Vec<u8>);

impl GitPath {
    /// The path of these bytes.
    ///
    /// # Errors
    ///
    /// Why the bytes are no path git prints for a file in the
    /// repository: they are empty, start at `/`, or have a `..` part.
    pub fn new(bytes: &[u8]) -> Result<Self, &'static str> {
        if bytes.is_empty() {
            return Err("an empty path");
        }
        if bytes.starts_with(b"/") {
            return Err("a path from the root of the file system");
        }
        if bytes.split(|b| *b == b'/').any(|part| part == b"..") {
            return Err("a path with a `..` part");
        }
        Ok(Self(bytes.to_vec()))
    }

    /// The bytes git gave.
    #[must_use]
    pub fn as_bytes(&self) -> &[u8] {
        &self.0
    }

    /// The path for a person to read, on one line: bytes that are not
    /// UTF-8 become U+FFFD, and a control character (a newline, a
    /// tab, an escape) is written as its escape, `\n`, `\t`, `\u{1b}`.
    /// So is a character that turns the direction text runs in
    /// (U+061C, U+200E and U+200F, U+202A to U+202E, U+2066 to
    /// U+2069): shown as it is, it would have a name read as another
    /// (`a\u{202e}txt.exe` as `aexe.txt`).
    #[must_use]
    pub fn shown(&self) -> String {
        let text = String::from_utf8_lossy(&self.0);
        let mut shown = String::with_capacity(text.len());
        for c in text.chars() {
            if c.is_control() || TURNS.contains(&c) {
                shown.extend(c.escape_default());
            } else {
                shown.push(c);
            }
        }
        shown
    }
}
