//! A name a person gives a tab or a group: one rule for both, for
//! what is kept of a name typed, and for what a saved file may hold.

use anyhow::{Result, ensure};

/// The most characters a name keeps, counted as `char`s (Unicode
/// scalar values), not bytes. Public for the app's name field, which
/// stops taking text at the same number.
pub const MOST_NAME_CHARS: usize = 64;

/// `name` as it is kept, when a person gives one: its control
/// characters dropped, the blanks at its ends cut, then cut to
/// [`MOST_NAME_CHARS`] characters and the blanks at its end cut
/// again. `None` for none, an empty one or one of blanks alone: a
/// thing with no name of its own is called by its default.
///
/// Known, and left to the owner: a name made only of characters that
/// draw nothing (U+200B, U+FEFF, U+00AD, a combining mark alone) is
/// kept as it is, and shows as nothing; and the format characters
/// that turn the direction text runs in (U+202E and the like) stay.
/// Neither is a control character.
pub(crate) fn kept(name: Option<String>) -> Option<String> {
    let typed: String = name?.chars().filter(|c| !c.is_control()).collect();
    let cut: String = typed.trim().chars().take(MOST_NAME_CHARS).collect();
    let cut = cut.trim_end();
    if cut.is_empty() {
        None
    } else {
        Some(cut.to_owned())
    }
}

/// A name read from a saved file: not blank, no longer than
/// [`MOST_NAME_CHARS`] characters, and with no control character. It
/// is not cut: blanks at its ends, put there by hand, are let be.
///
/// A group's name with a control character, which an older Flux read,
/// is now refused. No released Flux wrote one: nothing in the app
/// called `name_group` before a tab could be named.
///
/// # Errors
///
/// If the name breaks one of those; the error says which.
pub(crate) fn check(name: &str) -> Result<()> {
    ensure!(!name.trim().is_empty(), "the name is blank");
    let chars = name.chars().count();
    ensure!(
        chars <= MOST_NAME_CHARS,
        "the name is {chars} characters; the most is {MOST_NAME_CHARS}"
    );
    if let Some(control) = name.chars().find(|c| c.is_control()) {
        anyhow::bail!("the name holds the control character {control:?}");
    }
    Ok(())
}
