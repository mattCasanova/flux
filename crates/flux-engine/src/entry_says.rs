use std::fmt::{self, Debug, Formatter};

use flux_history::ago;
use flux_lookup::{Entry, MOST_COUNTED, What};

use crate::constants::{
    BYTE, BYTES, DETAIL_BETWEEN, DETAIL_CHANGED, DETAIL_EMPTY, DETAIL_FILE, DETAIL_FOLDER,
    DETAIL_GONE, DETAIL_ITEM, DETAIL_ITEMS, DETAIL_LINK, DETAIL_LINK_TO, DETAIL_OTHER,
    DETAIL_UNREAD, MAY_NOT, SIZE_UNITS, STEP_OF_SIZE, WHO_MAY,
};

// What the card beside a menu says of the row chosen, in the old Flux's words:
// what it is, when it changed, and who may do what with it.
#[derive(Clone, PartialEq, Eq)]
pub(crate) struct Said {
    // Each on a line of its own.
    pub(crate) facts: Vec<String>,
    // As `ls -l` writes it.
    pub(crate) mode: Option<String>,
}

// A link leads to a file of a person's.
impl Debug for Said {
    fn fmt(&self, f: &mut Formatter<'_>) -> fmt::Result {
        f.write_str("Said(hidden)")
    }
}

// `now` in seconds since 1970, as the entry's own time is. With none, when it
// changed is left unsaid.
pub(crate) fn said(entry: &Entry, now: Option<u64>) -> Said {
    let (what, changed, mode) = match entry {
        Entry::There {
            what,
            changed,
            mode,
        } => (what, changed, mode),
        Entry::Gone => return alone(DETAIL_GONE),
        Entry::Unread => return alone(DETAIL_UNREAD),
    };
    let when = changed
        .zip(now)
        .map(|(then, now)| format!("{DETAIL_CHANGED}{}", ago(then, now)));
    Said {
        facts: [Some(is(what)), when].into_iter().flatten().collect(),
        mode: Some(who_may(*mode)),
    }
}

fn alone(says: &str) -> Said {
    Said {
        facts: vec![says.to_owned()],
        mode: None,
    }
}

fn is(what: &What) -> String {
    match what {
        What::File { bytes } => format!("{DETAIL_FILE}{DETAIL_BETWEEN}{}", size(*bytes)),
        What::Folder { items: None } => DETAIL_FOLDER.to_owned(),
        What::Folder { items: Some(count) } => {
            format!("{DETAIL_FOLDER}{DETAIL_BETWEEN}{}", items(*count))
        }
        What::Link { to: None } => DETAIL_LINK.to_owned(),
        What::Link { to: Some(to) } => format!("{DETAIL_LINK_TO}{to}"),
        What::Other => DETAIL_OTHER.to_owned(),
    }
}

fn items(count: usize) -> String {
    match count {
        0 => DETAIL_EMPTY.to_owned(),
        1 => format!("1 {DETAIL_ITEM}"),
        more if more > MOST_COUNTED => format!("{MOST_COUNTED}+ {DETAIL_ITEMS}"),
        some => format!("{some} {DETAIL_ITEMS}"),
    }
}

// As a person says it: "512 bytes", "4.2 KB", "13 MB". Under ten of a unit it
// has a tenth, and what would be said as a thousand of one is one of the next.
fn size(bytes: u64) -> String {
    if bytes < STEP_OF_SIZE {
        let unit = if bytes == 1 { BYTE } else { BYTES };
        return format!("{bytes} {unit}");
    }
    let bytes = u128::from(bytes);
    let step = u128::from(STEP_OF_SIZE);
    let [mut unit, larger @ ..] = SIZE_UNITS;
    let mut in_a_unit = step;
    for next in larger {
        // Under 999.5 of this one.
        if 2 * bytes < (2 * step - 1) * in_a_unit {
            break;
        }
        in_a_unit *= step;
        unit = next;
    }
    let tenths = (bytes * 10 + in_a_unit / 2) / in_a_unit;
    if tenths < 100 {
        format!("{}.{} {unit}", tenths / 10, tenths % 10)
    } else {
        format!("{} {unit}", (bytes + in_a_unit / 2) / in_a_unit)
    }
}

// The owner, the group and everyone else, each to read, write and run.
fn who_may(mode: u32) -> String {
    let highest = 1_u32 << (WHO_MAY.len() - 1);
    let letters = WHO_MAY.chars().enumerate();
    letters
        .map(|(bit, letter)| {
            if mode & (highest >> bit) == 0 {
                MAY_NOT
            } else {
                letter
            }
        })
        .collect()
}

#[cfg(test)]
mod tests {
    use flux_lookup::{Entry, What};

    use super::{said, size, who_may};

    const DAY: u64 = 86_400;

    fn there(what: What) -> Entry {
        Entry::There {
            what,
            changed: Some(DAY),
            mode: 0o100_644,
        }
    }

    #[test]
    fn a_size_is_said_as_a_person_would() {
        let sizes = [
            (0, "0 bytes"),
            (1, "1 byte"),
            (999, "999 bytes"),
            (1_000, "1.0 KB"),
            (4_210, "4.2 KB"),
            (9_960, "10 KB"),
            (999_400, "999 KB"),
            (999_600, "1.0 MB"),
            (13_400_000, "13 MB"),
            (2_500_000_000, "2.5 GB"),
            (u64::MAX, "18446744 TB"),
        ];
        for (bytes, says) in sizes {
            assert_eq!(size(bytes), says);
        }
    }

    #[test]
    fn who_may_do_what_is_written_as_ls_writes_it() {
        assert_eq!(who_may(0o644), "rw-r--r--");
        assert_eq!(who_may(0o755), "rwxr-xr-x");
        assert_eq!(who_may(0o100_600), "rw-------", "what it is, left out");
        assert_eq!(who_may(0o000), "---------");
        assert_eq!(who_may(0o777), "rwxrwxrwx");
    }

    #[test]
    fn each_kind_says_what_it_is_and_when_it_changed() {
        let facts = |what: What| said(&there(what), Some(7 * DAY)).facts;
        let changed = "Changed 6 days ago";
        assert_eq!(
            facts(What::File { bytes: 4_210 }),
            ["File \u{b7} 4.2 KB", changed]
        );
        let folder = |items| facts(What::Folder { items });
        assert_eq!(folder(Some(20)), ["Directory \u{b7} 20 items", changed]);
        assert_eq!(folder(Some(1)), ["Directory \u{b7} 1 item", changed]);
        assert_eq!(folder(Some(0)), ["Directory \u{b7} empty", changed]);
        assert_eq!(
            folder(Some(1_001)),
            ["Directory \u{b7} 1000+ items", changed]
        );
        assert_eq!(folder(None), ["Directory", changed]);
        let link = |to: Option<&str>| {
            facts(What::Link {
                to: to.map(str::to_owned),
            })
        };
        assert_eq!(link(Some("notes.md")), ["Link to notes.md", changed]);
        assert_eq!(link(None), ["Link", changed]);
        assert_eq!(facts(What::Other), ["Special", changed]);
    }

    #[test]
    fn with_no_time_to_count_from_when_it_changed_is_left_unsaid() {
        let file = there(What::File { bytes: 1 });
        assert_eq!(said(&file, None).facts, ["File \u{b7} 1 byte"]);
        assert_eq!(said(&file, None).mode.as_deref(), Some("rw-r--r--"));
    }

    #[test]
    fn what_is_gone_or_cannot_be_read_says_only_that() {
        let gone = said(&Entry::Gone, Some(DAY));
        assert_eq!(
            (gone.facts, gone.mode),
            (vec!["No longer there".to_owned()], None)
        );
        let unread = said(&Entry::Unread, Some(DAY));
        assert_eq!(unread.facts, ["Cannot be read"]);
    }

    #[test]
    fn where_a_link_leads_is_not_printed() {
        let link = there(What::Link {
            to: Some("secret-plans.md".to_owned()),
        });
        assert_eq!(format!("{:?}", said(&link, None)), "Said(hidden)");
    }
}
