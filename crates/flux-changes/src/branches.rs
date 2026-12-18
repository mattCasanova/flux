//! A repository's local branches, newest commit first.
//!
//! As `git for-each-ref --sort=-committerdate --format=<FORMAT>
//! refs/heads` prints them: for each, a line of four fields, each
//! ending with NUL, its ref, `*` when it is checked out, its last
//! commit's time in seconds since 1970, and that commit's subject.
//! git joins a subject of several lines with spaces, so no field
//! holds a newline.

use super::records::{self, End, Unread};

const WHAT: &str = "git for-each-ref";

/// What git is asked to print of each branch.
pub const FORMAT: &str = "%(refname)%00%(HEAD)%00%(committerdate:unix)%00%(contents:subject)%00";

/// One local branch.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Branch {
    /// Its name, with no `refs/heads/` before it.
    pub name: String,
    /// It is the branch checked out.
    pub current: bool,
    /// When its last commit was made, in seconds since 1970.
    pub committed: usize,
    /// Its last commit's subject. A subject that is not UTF-8 (a
    /// message in another encoding) is read with each bad byte
    /// replaced: it is only shown.
    pub subject: String,
}

/// Each branch git listed, in git's order. Output cut short (`end`
/// is `Cut`) gives the branches before the cut.
///
/// # Errors
///
/// A line that is not four fields, a ref that is not a local branch,
/// a name that is not UTF-8 (it could not be typed), a mark that is
/// neither `*` nor a space, or a time that is not a number.
pub fn parse(bytes: &[u8], end: End) -> Result<Vec<Branch>, Unread> {
    records::split(bytes, b'\n', end, WHAT)?
        .into_iter()
        .enumerate()
        .map(|(at, line)| branch(line).map_err(|why| Unread::new(WHAT, at + 1, line, why)))
        .collect()
}

/// The branch one line names.
fn branch(line: &[u8]) -> Result<Branch, &'static str> {
    let fields: Vec<&[u8]> = line.split(|b| *b == 0).collect();
    let [refname, head, time, subject, b""] = fields.as_slice() else {
        return Err("not four fields, each ending with NUL");
    };
    let name = refname
        .strip_prefix(b"refs/heads/")
        .filter(|name| !name.is_empty())
        .ok_or("a ref that is not a local branch")?;
    let name = std::str::from_utf8(name).map_err(|not_text| match not_text.error_len() {
        Some(_) => "a branch name that is not UTF-8",
        None => "a branch name cut inside a character",
    })?;
    let current = match *head {
        b"*" => true,
        b" " => false,
        _ => return Err("a mark that is neither `*` nor a space"),
    };
    Ok(Branch {
        name: name.to_owned(),
        current,
        committed: records::number(time)?,
        subject: String::from_utf8_lossy(subject).into_owned(),
    })
}
