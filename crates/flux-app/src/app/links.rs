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
    let blank = |c: &char| c.is_whitespace() || *c == '\0';
    let (before, from) = row.split_at_checked(col)?;
    if from.first().is_none_or(blank) {
        return None;
    }
    let start = before.iter().rposition(blank).map_or(0, |at| at + 1);
    let rest = from.iter().position(blank).unwrap_or(from.len());
    Some(
        before
            .iter()
            .skip(start)
            .chain(from.iter().take(rest))
            .collect(),
    )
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
        let Some(pane) = self.term.pane_mut() else {
            return false;
        };
        let folder = pane.folder().map(Path::to_path_buf);
        let grid = pane.terminal.grid_snapshot();
        // The pinned header covers the top rows: what is under it is
        // not on show, and is not clicked.
        if grid
            .sticky_header
            .as_ref()
            .is_some_and(|sticky| cell.row < sticky.rows())
        {
            return false;
        }
        let what = if let Some(link) = grid.link_at(cell.row, cell.col) {
            match link_target(link, &grid) {
                Ok(what) => what,
                Err(why) => {
                    self.flash_notice(why, NoticeTone::Warning);
                    return true;
                }
            }
        } else {
            let row: Vec<char> = (0..grid.cols)
                .map(|col| grid.get(cell.row, col).character)
                .collect();
            // Asking the disk about a word, on a click and not
            // before: one look, here on the UI thread. A folder on
            // a mount that hangs would hold the window for it.
            let named = word_at(&row, cell.col)
                .and_then(|word| path_named(&word, folder.as_deref(), home.as_deref()))
                .map(on_disk);
            let Some(what) = named else {
                return false;
            };
            what
        };
        self.open_and_say(&what);
        true
    }

    /// Hand `what` to the desktop, and say at the window's top what
    /// is being opened.
    pub(in crate::app) fn open_and_say(&mut self, what: &Open) {
        // Where it leads, host first: a long address must not push
        // the part that matters out of the notice.
        let shown = match what {
            Open::Url(url) => match flux_terminal::links::host(url) {
                Some(host) => format!("{} — {}", tidy(host, 60), tidy(url, 60)),
                None => tidy(url, 80),
            },
            Open::File(path) | Open::Folder(path) => tidy(&path.display().to_string(), 80),
        };
        match (self.desktop.opener)(what) {
            // Only started: say what is happening, not that it worked.
            Ok(()) => self.flash_notice(format!("opening {shown}"), NoticeTone::Info),
            Err(e) => {
                self.flash_notice(format!("could not open {shown}: {e}"), NoticeTone::Warning);
            }
        }
    }
}

/// `text` fit to show in a notice: nothing that draws nothing or
/// reorders its neighbors, and no longer than `most` characters.
fn tidy(text: &str, most: usize) -> String {
    let mut shown: String = text
        .chars()
        .filter(|c| !c.is_control() && !flux_terminal::links::unseen(*c))
        .take(most)
        .collect();
    if text.chars().count() > most {
        shown.push('…');
    }
    shown
}

fn on_disk(path: PathBuf) -> Open {
    if path.is_dir() {
        Open::Folder(path)
    } else {
        Open::File(path)
    }
}

/// What a link a program marked opens, or why it is not opened: a
/// `file:` link that names nothing here, a kind of link Flux does
/// not open, or one that reads as one place and leads to another.
fn link_target(
    link: &flux_types::GridLink,
    grid: &flux_types::TerminalGrid,
) -> Result<Open, String> {
    let target = link.target.as_str();
    let is_file = target
        .get(..5)
        .is_some_and(|scheme| scheme.eq_ignore_ascii_case("file:"));
    if is_file {
        // A `file:` link is a path on this machine or it
        // is nothing: it is never handed over as a URL,
        // which would open it as if double-clicked.
        return match flux_terminal::links::file_url_path(target) {
            Some(path) if path.exists() => Ok(on_disk(path)),
            _ => Err(format!(
                "not opened: {} is not a file here",
                tidy(target, 60)
            )),
        };
    }
    if !flux_terminal::links::opens(target) {
        return Err(format!(
            "not opened: {} is not a web, mail or file link",
            tidy(target, 60)
        ));
    }
    let says = url_shown(link, grid);
    let says_host = says.as_deref().and_then(flux_terminal::links::host);
    let leads_host = flux_terminal::links::host(target);
    if let (Some(says), Some(leads)) = (says_host, leads_host)
        && !says.eq_ignore_ascii_case(leads)
    {
        // It reads as one place and leads to another.
        return Err(format!(
            "not opened: it says {} but leads to {}",
            tidy(says, 40),
            tidy(leads, 40)
        ));
    }
    Ok(Open::Url(target.to_string()))
}

/// The URL a link's own cells spell out, for a link whose words are
/// a URL too.
fn url_shown(link: &flux_types::GridLink, grid: &flux_types::TerminalGrid) -> Option<String> {
    let shown: String = link
        .cells
        .iter()
        .map(|&(row, col)| grid.get(row, col).character)
        .collect();
    flux_terminal::links::urls(&shown.chars().collect::<Vec<_>>())
        .first()
        .map(|&(start, end)| {
            shown
                .chars()
                .skip(start)
                .take(end - start)
                .collect::<String>()
        })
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
