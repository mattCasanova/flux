use crate::constants::BASH_TIME;
use crate::entry::Entry;
use crate::lines::{Begins, whole};

// What bash's file holds, oldest first: a command a line. Where bash was
// told to keep times (`HISTTIMEFORMAT`), a line of `#` and seconds since
// 1970 is before each.
//
// The old Flux's rule, kept: a command bash wrote on several lines
// (`shopt -s lithist`) is read as one a line. Nothing in the file says
// where it ends, and two commands read as one would be run as one.
#[must_use]
pub fn of_bash(bytes: &[u8], begins: Begins) -> Vec<Entry> {
    let mut entries = Vec::new();
    let mut at = None;
    for line in whole(bytes, begins, |_| false) {
        match time(line) {
            Some(when) => at = Some(when),
            None => entries.extend(Entry::of(line.to_vec(), at.take())),
        }
    }
    entries
}

// A comment a person ran has more than digits after its `#`.
fn time(line: &[u8]) -> Option<u64> {
    let digits = line.strip_prefix(BASH_TIME)?;
    str::from_utf8(digits).ok()?.parse().ok()
}
