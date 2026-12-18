//! The words the changes column and the footer give their counts and
//! states.

use flux_git::Totals;

use super::Section;

/// What the column says before any answer comes.
pub(super) const READING: &str = "reading…";

/// What the column says when the shell in front gave no folder.
pub(super) const NO_FOLDER: &str = "This shell has not said its folder.";

/// The column's title with no list to count.
pub(super) const UNCOUNTED_TITLE: &str = "Changes";

/// Lines added and removed, as the column and the footer show them:
/// `+6 −3`, with a true minus sign.
pub(crate) fn plus_minus(added: usize, removed: usize) -> String {
    format!("+{added} \u{2212}{removed}")
}

/// The footer's count of a repository's changes, `3 · +6 −3`; none
/// when no file is changed.
#[must_use]
pub fn changes_chip(totals: &Totals) -> Option<String> {
    (totals.files > 0).then(|| {
        format!(
            "{} · {}",
            totals.files,
            plus_minus(totals.added, totals.removed)
        )
    })
}

/// The column's title for a list: `4 files · +6 −3`, `1 file · +2 −0`,
/// or `0 files`. A file changed on both sides counts once.
pub(super) fn title(totals: &Totals) -> String {
    let files = match totals.files {
        1 => "1 file".to_owned(),
        many => format!("{many} files"),
    };
    if totals.files == 0 {
        return files;
    }
    format!("{files} · {}", plus_minus(totals.added, totals.removed))
}

/// What the column says of a list: that there is nothing in it, which
/// filter drivers Flux did not run, and that git said more than Flux
/// reads; joined by ` · `. None when there is nothing to say.
pub(super) fn list_note(empty: bool, filters_off: &[String], cut: bool) -> Option<String> {
    let mut words = Vec::new();
    if empty {
        words.push("No changes".to_owned());
    }
    if !filters_off.is_empty() {
        words.push(format!("filters not run: {}", filters_off.join(", ")));
    }
    if cut {
        words.push("git said more than Flux reads".to_owned());
    }
    (!words.is_empty()).then(|| words.join(" · "))
}

/// A section's name, over its first card.
pub(super) const fn section_name(section: Section) -> &'static str {
    match section {
        Section::NotStaged => "Not staged",
        Section::New => "New files",
        Section::Staged => "Staged",
    }
}
