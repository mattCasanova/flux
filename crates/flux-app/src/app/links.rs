//! Cmd+click on a link in a pane's output: a URL goes to the browser,
//! a file to the text editor, a folder is shown in Finder.
//!
//! Nothing here opens anything unasked: it runs on a Cmd+click, on
//! the thing under the pointer, and says at the window's top what it
//! is opening — a link a program marked can show one place and lead
//! to another, and it is the place it leads that is said and opened.
//!
//! A file is only ever handed to the text editor and a folder only
//! ever shown, never "opened" as the desktop would open it: that
//! would run a program or an app bundle that output merely named.

use std::path::{Path, PathBuf};

use flux_renderer::NoticeTone;

use super::App;

/// What a click can open.
#[derive(Debug, Clone, PartialEq, Eq)]
pub(crate) enum Open {
    /// In the default browser (or mail program, for `mailto:`).
    Url(String),
    /// In the text editor.
    File(PathBuf),
    /// Shown in the file manager.
    Folder(PathBuf),
}

/// Hands an [`Open`] to the desktop.
pub(crate) type Opener = std::sync::Arc<dyn Fn(&Open) -> std::io::Result<()> + Send + Sync>;

/// What a word of output names on disk, if anything: the word as it
/// stands, or less a trailing `:line` or `:line:col` (as compilers
/// and grep print), from `folder`, with `~` as home.
pub(crate) fn path_named(
    word: &str,
    folder: Option<&Path>,
    home: Option<&Path>,
) -> Option<PathBuf> {
    // What prose and compilers put round a path is not the path.
    let word = word
        .trim_start_matches(|c: char| "\"'`([{<".contains(c))
        .trim_end_matches(|c: char| "\"'`)]}>,;.:".contains(c));
    if word.is_empty() {
        return None;
    }
    // Try the whole word first: a file may have a colon in its name.
    let mut tries = vec![word];
    let mut rest = word;
    for _ in 0..2 {
        match rest.rsplit_once(':') {
            Some((head, tail)) if !head.is_empty() && tail.chars().all(|c| c.is_ascii_digit()) => {
                tries.push(head);
                rest = head;
            }
            _ => break,
        }
    }
    tries.into_iter().find_map(|name| {
        let path = if name == "~" {
            home?.to_path_buf()
        } else if let Some(rest) = name.strip_prefix("~/") {
            home?.join(rest)
        } else if Path::new(name).is_absolute() {
            PathBuf::from(name)
        } else {
            folder?.join(name)
        };
        path.exists().then_some(path)
    })
}

/// The word of `row` that covers column `col`: what stands between
/// blanks.
fn word_at(row: &[char], col: usize) -> Option<String> {
    if row.get(col).is_none_or(|c| c.is_whitespace() || *c == '\0') {
        return None;
    }
    let blank = |c: &char| c.is_whitespace() || *c == '\0';
    let start = row[..col].iter().rposition(blank).map_or(0, |at| at + 1);
    let end = row[col..]
        .iter()
        .position(blank)
        .map_or(row.len(), |at| col + at);
    Some(row[start..end].iter().collect())
}

impl App {
    /// Cmd+click at the pointer: open the link there, if there is
    /// one. True if something was found to open (whether or not the
    /// desktop then opened it): the click is then spent.
    pub(crate) fn open_link_under_pointer(&mut self) -> bool {
        let Some(cell) = self.pixel_to_cell(self.mouse.last_cursor_pos) else {
            return false;
        };
        let home = dirs::home_dir();
        let Some(pane) = self.pane_mut() else {
            return false;
        };
        let folder = pane.folder().map(Path::to_path_buf);
        let grid = pane.terminal.grid_snapshot();
        let what = match grid.link_at(cell.row, cell.col) {
            Some(link) => match flux_terminal::links::file_url_path(&link.target) {
                // A `file://` link is a path like any other.
                Some(path) if path.exists() => Some(on_disk(path)),
                Some(_) => None,
                None if flux_terminal::links::opens(&link.target) => {
                    Some(Open::Url(link.target.clone()))
                }
                None => {
                    // A link, but not one of a kind Flux opens.
                    let shown: String = link.target.chars().take(60).collect();
                    self.flash_notice(
                        format!("not opened: {shown} is not a web, mail or file link"),
                        NoticeTone::Warning,
                    );
                    return true;
                }
            },
            None => {
                let row: Vec<char> = (0..grid.cols)
                    .map(|col| grid.get(cell.row, col).character)
                    .collect();
                word_at(&row, cell.col)
                    .and_then(|word| path_named(&word, folder.as_deref(), home.as_deref()))
                    .map(on_disk)
            }
        };
        let Some(what) = what else {
            return false;
        };
        let shown = match &what {
            Open::Url(url) => url.clone(),
            Open::File(path) | Open::Folder(path) => path.display().to_string(),
        };
        let shown: String = shown.chars().take(80).collect();
        match (self.opener)(&what) {
            // Only started: say what is happening, not that it worked.
            Ok(()) => self.flash_notice(format!("opening {shown}"), NoticeTone::Info),
            Err(e) => {
                self.flash_notice(format!("could not open {shown}: {e}"), NoticeTone::Warning)
            }
        }
        true
    }
}

fn on_disk(path: PathBuf) -> Open {
    if path.is_dir() {
        Open::Folder(path)
    } else {
        Open::File(path)
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_word_names_a_path_with_or_without_its_line() {
        let dir = std::env::temp_dir().join(format!("flux-links-{}", std::process::id()));
        std::fs::create_dir_all(dir.join("src")).unwrap();
        std::fs::write(dir.join("src/main.rs"), "x").unwrap();
        std::fs::write(dir.join("odd:1"), "x").unwrap();
        let named = |word: &str| path_named(word, Some(&dir), Some(&dir));
        let main = Some(dir.join("src/main.rs"));
        assert_eq!(named("src/main.rs"), main);
        assert_eq!(named("src/main.rs:42"), main);
        assert_eq!(named("src/main.rs:42:7:"), main);
        assert_eq!(named("(src/main.rs),"), main);
        assert_eq!(named("\"src/main.rs\"."), main);
        assert_eq!(named("~/src/main.rs"), main);
        assert_eq!(named("src"), Some(dir.join("src")));
        assert_eq!(named("~"), Some(dir.clone()));
        // A name with a colon and digits of its own is tried whole.
        assert_eq!(named("odd:1"), Some(dir.join("odd:1")));
        assert_eq!(named("nope.rs:3"), None);
        assert_eq!(named("::"), None);
        assert_eq!(path_named("src/main.rs", None, None), None, "from nowhere");
        std::fs::remove_dir_all(&dir).unwrap();
    }

    #[test]
    fn the_word_under_a_column_is_what_stands_between_blanks() {
        let row: Vec<char> = "  error at src/main.rs:4:1  ".chars().collect();
        assert_eq!(word_at(&row, 11).as_deref(), Some("src/main.rs:4:1"));
        assert_eq!(word_at(&row, 2).as_deref(), Some("error"));
        assert_eq!(word_at(&row, 0), None);
        assert_eq!(word_at(&row, 99), None);
    }
}
