use std::collections::HashSet;

use crate::constants::{DAY, HOUR, MINUTE, MONTH, WEEK, YEAR};
use crate::entry::Entry;

// Which of them hold every word of what is looked for, in any order and any
// case, oldest first. One run many times is there once, where it ran last.
#[must_use]
pub fn holding(those: &[(usize, Entry)], looked_for: &str) -> Vec<usize> {
    let looked_for = looked_for.to_lowercase();
    let words: Vec<&str> = looked_for.split_whitespace().collect();
    let mut seen = HashSet::new();
    let newest_first = those.iter().enumerate().rev();
    let mut found: Vec<usize> = newest_first
        .filter(|(_, (_, entry))| {
            let command = entry.command().to_lowercase();
            words.iter().all(|word| command.contains(word)) && seen.insert(entry.command())
        })
        .map(|(nth, _)| nth)
        .collect();
    found.reverse();
    found
}

// How long ago that was, as a person says it. Both in seconds since 1970.
#[must_use]
pub fn ago(then: u64, now: u64) -> String {
    let since = now.saturating_sub(then);
    let (count, unit) = match since {
        ..MINUTE => return "just now".to_owned(),
        MINUTE..HOUR => (since / MINUTE, "minute"),
        HOUR..DAY => (since / HOUR, "hour"),
        DAY..WEEK => (since / DAY, "day"),
        WEEK..MONTH => (since / WEEK, "week"),
        MONTH..YEAR => (since / MONTH, "month"),
        YEAR.. => (since / YEAR, "year"),
    };
    let ending = if count == 1 { "" } else { "s" };
    format!("{count} {unit}{ending} ago")
}
