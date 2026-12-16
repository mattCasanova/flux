//! `loosened.md`, the record of what was loosened.
//!
//! Its record is the lines that start `- `. What was there at the
//! base stays as it was, in the order it was; a change adds its
//! lines at the end. The prose above the record may be reworded.

use std::collections::BTreeSet;

/// The fewest words a reason may have.
const FEWEST_WORDS: usize = 3;

/// What the record says, compared with the record at the base.
pub(super) struct Record {
    /// The loosenings named by lines this change added.
    pub(super) named: BTreeSet<String>,
    /// What is wrong with the record itself.
    pub(super) faults: Vec<String>,
}

fn lines(text: &str) -> Vec<&str> {
    let trimmed = text.lines().map(str::trim);
    trimmed.filter(|line| line.starts_with("- ")).collect()
}

/// Read the record now against the record at the base. A new line
/// is `- <the loosening>: <why>`, with a why of at least three
/// words.
pub(super) fn read(before: &str, after: &str) -> Record {
    let (old, now) = (lines(before), lines(after));
    let mut faults = Vec::new();
    let moved = old
        .iter()
        .enumerate()
        .find(|(at, was)| now.get(*at) != Some(*was));
    if let Some((at, was)) = moved {
        faults.push(format!(
            "record line {} was at the base, and is not there now as it was:\n    {was}\n\
             A line of the record is never edited, moved or removed; new lines go at the end.",
            at + 1
        ));
    }
    let mut named = BTreeSet::new();
    for line in now.iter().skip(old.len()) {
        let parts = line
            .strip_prefix("- ")
            .and_then(|line| line.split_once(": "));
        match parts {
            None => faults.push(format!(
                "a new line is not `- <the loosening>: <why>`:\n    {line}"
            )),
            Some((_, why)) if why.split_whitespace().count() < FEWEST_WORDS => {
                faults.push(format!(
                    "a new line says why in fewer than three words:\n    {line}"
                ));
            }
            Some((loosening, _)) => {
                named.insert(loosening.trim().to_string());
            }
        }
    }
    Record { named, faults }
}

#[cfg(test)]
mod tests {
    use super::*;

    const OLD: &str = "# Loosened\n\nProse.\n\n- gate scripts/gate.sh changed: an old reason here\n- limit MOST_LINES 500 -> 600: another old reason\n";

    #[test]
    fn only_a_new_line_with_a_reason_names_a_loosening() {
        let after =
            format!("{OLD}- lint clippy::unwrap_used warn -> allow: because of the thing\n");
        let record = read(OLD, &after);
        assert_eq!(
            record.named.into_iter().collect::<Vec<_>>(),
            ["lint clippy::unwrap_used warn -> allow"]
        );
        assert_eq!(record.faults, [""; 0]);
        let same = read(OLD, OLD);
        assert!(same.named.is_empty() && same.faults.is_empty());
        // The prose may be reworded.
        let reworded = OLD.replace("Prose.", "Other words.\nAnd more.");
        assert!(read(OLD, &reworded).faults.is_empty());
    }

    #[test]
    fn a_reason_of_fewer_than_three_words_is_none() {
        for thin in ["", " ", "x", "because reasons", "  two words  "] {
            let after = format!("{OLD}- expect tests a.rs [x] on fn a(){{: {thin}\n");
            let record = read(OLD, &after);
            assert!(record.named.is_empty(), "{thin}");
            assert_eq!(record.faults.len(), 1, "{thin}");
        }
        let no_reason = format!("{OLD}- just some words\n");
        assert!(read(OLD, &no_reason).faults[0].contains("is not `- <the loosening>: <why>`"));
    }

    #[test]
    fn an_old_line_may_not_be_edited_moved_or_removed() {
        let fault = |after: &str| read(OLD, after).faults.join("\n");
        let edited = OLD.replace("an old reason here", "a better reason here");
        assert!(
            fault(&edited).contains("record line 1 was at the base"),
            "{}",
            fault(&edited)
        );
        let removed = OLD.replace("- limit MOST_LINES 500 -> 600: another old reason\n", "");
        assert!(fault(&removed).contains("record line 2 was at the base"));
        let swapped = "- limit MOST_LINES 500 -> 600: another old reason\n- gate scripts/gate.sh changed: an old reason here\n";
        assert!(fault(swapped).contains("record line 1 was at the base"));
        let put_first = format!("- gate deny.toml changed: a new line put first\n{OLD}");
        assert!(fault(&put_first).contains("record line 1 was at the base"));
        assert!(fault("").contains("record line 1 was at the base"));
    }
}
