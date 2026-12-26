use flux_changes::{End, Stats, Status, Totals, counts, status, totals};

use crate::{HASH, ordinary, renamed};

fn listed(text: &str) -> Status {
    status(text.as_bytes(), End::Whole).unwrap_or_else(|unread| panic!("{unread}"))
}

fn counted(text: &str) -> Stats {
    counts(text.as_bytes(), End::Whole).unwrap_or_else(|unread| panic!("{unread}"))
}

fn sums(files: usize, added: usize, removed: usize) -> Totals {
    Totals {
        files,
        added,
        removed,
        is_short: false,
    }
}

#[test]
fn nothing_changed_is_all_zero() {
    assert_eq!(
        totals(&listed(""), &counted(""), &counted("")),
        sums(0, 0, 0)
    );
}

#[test]
fn a_file_counts_once_and_its_lines_on_each_side() {
    let status = [
        ordinary("MM", "N...", "both"),
        ordinary("A.", "N...", "staged"),
        ordinary(".D", "N...", "gone"),
        "? new\0".to_owned(),
    ]
    .concat();
    let staged = "2\t1\tboth\x0010\t0\tstaged\0";
    let tree = "3\t4\tboth\x000\t7\tgone\0";
    assert_eq!(
        totals(&listed(&status), &counted(staged), &counted(tree)),
        sums(4, 15, 12)
    );
}

#[test]
fn a_binary_file_and_one_not_tracked_are_files_with_no_lines() {
    let status = [ordinary(".M", "N...", "image.png"), "? notes\0".to_owned()].concat();
    let tree = "-\t-\timage.png\0";
    assert_eq!(
        totals(&listed(&status), &counted(""), &counted(tree)),
        sums(2, 0, 0)
    );
}

#[test]
fn a_rename_is_counted_where_git_paired_it_as_the_list_does() {
    let status = renamed("R.", "to", "from");
    assert_eq!(
        totals(
            &listed(&status),
            &counted("5\t2\t\0from\0to\0"),
            &counted("")
        ),
        sums(1, 5, 2)
    );
    // Counted as a new file, or from another path: the number is not of
    // what is listed.
    for staged in ["20\t0\tto\0", "5\t2\t\0other\0to\0"] {
        assert_eq!(
            totals(&listed(&status), &counted(staged), &counted("")),
            sums(1, 0, 0),
            "{staged:?}"
        );
    }
}

#[test]
fn a_count_for_a_side_with_no_change_listed_is_not_added() {
    let status = ordinary("M.", "N...", "staged");
    let stray = "9\t9\tstaged\0";
    assert_eq!(
        totals(
            &listed(&status),
            &counted("1\t1\tstaged\0"),
            &counted(stray)
        ),
        sums(1, 1, 1)
    );
}

#[test]
fn a_file_in_conflict_has_no_lines_though_git_gives_it_two_rows() {
    let status = [
        format!("u UU N... 100644 100644 100644 100644 {HASH} {HASH} {HASH} torn\0"),
        ordinary(".M", "N...", "whole"),
    ]
    .concat();
    let tree = "0\t0\ttorn\x004\t2\ttorn\x001\t1\twhole\0";
    let ((), logged) = flux_testlog::logged(|| {
        assert_eq!(
            totals(&listed(&status), &counted(""), &counted(tree)),
            sums(2, 1, 1)
        );
    });
    assert_eq!(logged, []);
}

#[test]
fn a_path_counted_twice_keeps_its_first_count_and_is_logged() {
    let status = ordinary(".M", "N...", "twice");
    let tree = "1\t2\ttwice\x0050\t60\ttwice\0";
    let ((), logged) = flux_testlog::logged(|| {
        assert_eq!(
            totals(&listed(&status), &counted(""), &counted(tree)),
            sums(1, 1, 2)
        );
    });
    assert_eq!(
        logged,
        [(
            log::Level::Warn,
            "git counted the lines of one file twice: the first count is kept".to_owned()
        )]
    );
}

#[test]
fn what_was_cut_anywhere_makes_the_sums_short() {
    let whole = ordinary(".M", "N...", "a");
    let cut_status = status(whole.as_bytes(), End::Cut).unwrap_or_else(|unread| panic!("{unread}"));
    let cut_counts = counts(b"1\t1\ta\0", End::Cut).unwrap_or_else(|unread| panic!("{unread}"));
    let short = Totals {
        is_short: true,
        ..sums(1, 1, 1)
    };
    let nothing = counted("");
    assert_eq!(totals(&cut_status, &nothing, &counted("1\t1\ta\0")), short);
    assert_eq!(totals(&listed(&whole), &nothing, &cut_counts), short);
    assert_eq!(
        totals(&listed(&whole), &cut_counts, &counted("1\t1\ta\0")),
        short
    );
}

#[test]
fn sums_too_large_to_hold_stop_at_the_most() {
    let status = ordinary("MM", "N...", "huge");
    let most = format!("{}\t0\thuge\0", usize::MAX);
    assert_eq!(
        totals(&listed(&status), &counted(&most), &counted(&most)).added,
        usize::MAX
    );
}
