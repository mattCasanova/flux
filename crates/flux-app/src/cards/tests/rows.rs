//! One diff as rows: folds, hunks, lines, the row of lines left out,
//! the notes, and the text made fit to show.

use flux_changes::diff::{Body, FileChange, FileDiff, Kind, Mode, Part};
use flux_changes::status::Letter;
use flux_renderer::{ChangeMark, ColumnRow, LineKind};

use super::{diff, hunk, hunks_diff, line, part};
use crate::cards::rows::{DiffRows, mark, shown};

/// Every row of `rows`, asked one by one.
fn every_row(rows: &DiffRows, card: usize) -> Vec<ColumnRow> {
    (0..rows.rows())
        .map(|at| rows.row(at, card).expect("a row below the count"))
        .collect()
}

/// The rows of `diff` made in one walk from its top, written apart
/// from the code under test.
pub(super) fn walk(diff: &FileDiff, card: usize) -> Vec<ColumnRow> {
    let mut rows = Vec::new();
    for part in &diff.parts {
        let Body::Hunks(hunks) = &part.body else {
            continue;
        };
        let mut last_seen = 0;
        for hunk in hunks {
            let (start, count) = (hunk.new.start, hunk.new.count);
            let first = if count == 0 { start + 1 } else { start };
            if first > last_seen + 1 {
                let hidden = first - last_seen - 1;
                rows.push(ColumnRow::Fold { card, hidden });
            }
            let (old, new) = (hunk.old, hunk.new);
            let text = format!(
                "@@ -{},{} +{},{} @@",
                old.start, old.count, new.start, new.count
            );
            rows.push(ColumnRow::Hunk { card, text });
            for line in &hunk.lines {
                let kind = match line.kind {
                    Kind::Context => LineKind::Context,
                    Kind::Added => LineKind::Added,
                    Kind::Removed => LineKind::Removed,
                };
                rows.push(ColumnRow::Line {
                    card,
                    row: rows.len(),
                    kind,
                    old: line.old,
                    new: line.new,
                    text: if line.cut {
                        format!("{} …", shown(&line.text))
                    } else {
                        shown(&line.text)
                    },
                    no_newline: line.no_newline,
                });
            }
            last_seen = if count == 0 { start } else { start + count - 1 };
        }
    }
    if diff.left_out > 0 {
        let left_out = diff.left_out;
        rows.push(ColumnRow::More { card, left_out });
    }
    rows
}

fn folds(rows: &DiffRows) -> Vec<usize> {
    every_row(rows, 0)
        .into_iter()
        .filter_map(|row| match row {
            ColumnRow::Fold { hidden, .. } => Some(hidden),
            _ => None,
        })
        .collect()
}

#[test]
fn folds_count_the_lines_between_hunks() {
    // Lines 1-9 come before the first; 15-19 between the first two;
    // 23-30 before a hunk that only removes, after line 30.
    let rows = DiffRows::new(hunks_diff(vec![
        hunk((10, 5), (10, 5)),
        hunk((20, 3), (20, 3)),
        hunk((30, 2), (30, 0)),
    ]));
    assert_eq!(folds(&rows), [9, 5, 8]);
    assert!(matches!(
        rows.row(rows.rows() - 1, 0),
        Some(ColumnRow::Line { .. })
    ));
    let from_the_top = DiffRows::new(hunks_diff(vec![hunk((1, 2), (1, 3))]));
    assert_eq!(folds(&from_the_top), Vec::<usize>::new());
}

#[test]
fn every_row_is_found_by_its_index() {
    let mut whole = diff(vec![
        part(Body::Hunks(vec![
            hunk((3, 2), (3, 3)),
            hunk((10, 1), (11, 1)),
            hunk((40, 3), (41, 0)),
        ])),
        part(Body::Binary),
        part(Body::Hunks(vec![hunk((0, 0), (1, 2))])),
    ]);
    whole.left_out = 7;
    let rows = DiffRows::new(whole.clone());
    assert_eq!(every_row(&rows, 4), walk(&whole, 4));
    assert_eq!(rows.rows(), walk(&whole, 4).len());
    assert_eq!(rows.row(rows.rows(), 4), None);
    assert_eq!(rows.kept_lines(), 3 + 1 + 3 + 2);
}

#[test]
fn a_hunk_row_names_its_spans_and_its_function() {
    let mut named = hunk((1, 4), (1, 5));
    named.function = "fn main()".to_owned();
    let rows = DiffRows::new(hunks_diff(vec![named, hunk((20, 1), (21, 1))]));
    let texts: Vec<String> = every_row(&rows, 0)
        .into_iter()
        .filter_map(|row| match row {
            ColumnRow::Hunk { text, .. } => Some(text),
            _ => None,
        })
        .collect();
    assert_eq!(texts, ["@@ -1,4 +1,5 @@ fn main()", "@@ -20,1 +21,1 @@"]);
}

#[test]
fn a_long_diff_ends_in_a_more_row() {
    let mut long = hunks_diff(vec![hunk((1, 3), (1, 3))]);
    long.left_out = 120;
    let rows = DiffRows::new(long);
    assert_eq!(rows.rows(), 1 + 3 + 1);
    assert_eq!(
        rows.row(4, 2),
        Some(ColumnRow::More {
            card: 2,
            left_out: 120
        })
    );
    assert_eq!(rows.note(), None);
}

fn note_of(parts: Vec<Part>) -> Option<String> {
    DiffRows::new(diff(parts)).note()
}

#[test]
fn binary_mode_and_empty_parts_say_so() {
    assert_eq!(note_of(vec![]).as_deref(), Some("no change now"));
    assert_eq!(note_of(vec![part(Body::Binary)]).as_deref(), Some("binary"));
    let mut mode = part(Body::Nothing);
    mode.mode = Some((Mode(0o100_644), Mode(0o100_755)));
    assert_eq!(note_of(vec![mode]).as_deref(), Some("mode 100644 → 100755"));
    let mut empty = part(Body::Nothing);
    empty.file = FileChange::Added(Mode(0o100_644));
    assert_eq!(note_of(vec![empty]).as_deref(), Some("no lines"));
    // A link made a file: the link's line removed, the file binary.
    let link = part(Body::Hunks(vec![hunk((1, 1), (0, 0))]));
    let to_file = DiffRows::new(diff(vec![link, part(Body::Binary)]));
    assert_eq!(to_file.note().as_deref(), Some("binary"));
    assert_eq!(to_file.rows(), 2);
    assert_eq!(DiffRows::new(diff(vec![])).rows(), 0);
    let mut cut = hunks_diff(vec![hunk((1, 1), (1, 1))]);
    cut.cut = true;
    assert_eq!(DiffRows::new(cut.clone()).note().as_deref(), Some("cut"));
    cut.left_out = 5;
    assert_eq!(DiffRows::new(cut).note(), None);
}

#[test]
fn no_newline_marks_the_last_line() {
    let mut end = hunk((1, 2), (1, 2));
    end.lines[1].no_newline = true;
    let marks: Vec<bool> = every_row(&DiffRows::new(hunks_diff(vec![end])), 0)
        .into_iter()
        .filter_map(|row| match row {
            ColumnRow::Line { no_newline, .. } => Some(no_newline),
            _ => None,
        })
        .collect();
    assert_eq!(marks, [false, true]);
}

#[test]
fn tabs_become_spaces_after_a_wide_character() {
    assert_eq!(shown("a中\tb"), "a中     b");
    assert_eq!(shown("\tx"), "        x");
    assert_eq!(shown("abcdefgh\ti"), "abcdefgh        i");
    let mut tabbed = hunk((1, 1), (1, 1));
    tabbed.lines[0] = line(Kind::Context, Some(1), Some(1), "中\t1");
    let rows = DiffRows::new(hunks_diff(vec![tabbed]));
    assert!(matches!(
        rows.row(1, 0),
        Some(ColumnRow::Line { text, .. }) if text == "中      1"
    ));
}

#[test]
fn control_characters_show_as_replacement() {
    assert_eq!(shown("a\u{1b}[0m\u{7f}b"), "a\u{fffd}[0m\u{fffd}b");
    assert_eq!(shown("\u{1}\tz"), "\u{fffd}       z");
    let mut function = hunk((1, 1), (1, 1));
    function.function = "fn\u{7}x".to_owned();
    let rows = DiffRows::new(hunks_diff(vec![function]));
    assert!(matches!(
        rows.row(0, 0),
        Some(ColumnRow::Hunk { text, .. }) if text == "@@ -1,1 +1,1 @@ fn\u{fffd}x"
    ));
}

#[test]
fn a_diff_knows_its_widest_line_number() {
    let narrow = DiffRows::new(hunks_diff(vec![hunk((1, 2), (1, 2))]));
    assert_eq!(narrow.digits(), 3);
    // The old file's numbers are the widest here.
    let old = DiffRows::new(hunks_diff(vec![hunk((99_998, 3), (100, 1))]));
    assert_eq!(old.digits(), 6);
    let new = DiffRows::new(hunks_diff(vec![hunk((1, 1), (12_345, 1))]));
    assert_eq!(new.digits(), 5);
}

#[test]
fn each_letter_has_its_mark() {
    let pairs = [
        (Letter::Modified, ChangeMark::Modified),
        (Letter::TypeChanged, ChangeMark::TypeChanged),
        (Letter::Added, ChangeMark::Added),
        (Letter::Deleted, ChangeMark::Deleted),
        (Letter::Renamed, ChangeMark::Renamed),
        (Letter::Copied, ChangeMark::Copied),
    ];
    for (letter, want) in pairs {
        assert_eq!(mark(letter), want, "{letter:?}");
    }
}

#[test]
fn a_diff_gives_its_counts() {
    let rows = DiffRows::new(hunks_diff(vec![
        hunk((1, 3), (1, 6)),
        hunk((9, 2), (12, 0)),
    ]));
    assert_eq!(rows.counts(), (3, 2));
}

#[test]
fn a_line_cut_short_says_so() {
    let mut long = hunk((1, 2), (1, 2));
    long.lines[0].cut = true;
    long.lines[1].text = "a\tb".to_owned();
    let texts: Vec<String> = every_row(&DiffRows::new(hunks_diff(vec![long])), 0)
        .into_iter()
        .filter_map(|row| match row {
            ColumnRow::Line { text, .. } => Some(text),
            _ => None,
        })
        .collect();
    assert_eq!(texts, ["same …", "a       b"]);
}

#[test]
fn a_hunk_at_the_last_line_number_does_not_wrap() {
    let rows = DiffRows::new(hunks_diff(vec![
        hunk((1, 1), (usize::MAX, 1)),
        hunk((2, 1), (usize::MAX, 0)),
    ]));
    assert_eq!(folds(&rows), [usize::MAX - 1]);
    assert_eq!(rows.rows(), 1 + 2 + 2);
}
