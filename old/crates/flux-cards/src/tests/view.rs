//! The view: the rows on screen, found from the top's card, against a
//! walk of every row of every card.

use flux_changes::diff::{Body, FileDiff};
use flux_changes::status::{Conflict, Letter, Stands};
use flux_git::File;
use flux_types::ColumnRow;

use super::rows::walk;
use super::{changed, column_of, diff, file, hunk, keyed_rows, part, path};
use crate::{CardKey, Column, ColumnKey, Section};

/// Numbers from a seed, the same on every run.
struct Numbers(u64);

impl Numbers {
    /// A number below `below`.
    fn below(&mut self, below: usize) -> usize {
        self.0 = self
            .0
            .wrapping_mul(6_364_136_223_846_793_005)
            .wrapping_add(1_442_695_040_888_963_407);
        usize::try_from(self.0 >> 33).unwrap() % below
    }
}

/// A row as the walk and the view must agree on it: a header by its
/// card and whether it is folded, a diff's row by its card.
#[derive(Debug, Clone, PartialEq, Eq)]
enum Seen {
    Group(String, usize),
    Header(CardKey, bool),
    Body(CardKey, ColumnRow),
    Gap,
}

/// `row` with its card's number made 0.
fn unnumbered(row: ColumnRow) -> ColumnRow {
    match row {
        ColumnRow::Hunk { text, .. } => ColumnRow::Hunk { card: 0, text },
        ColumnRow::Line {
            row,
            kind,
            old,
            new,
            text,
            no_newline,
            ..
        } => ColumnRow::Line {
            card: 0,
            row,
            kind,
            old,
            new,
            text,
            no_newline,
        },
        ColumnRow::Fold { hidden, .. } => ColumnRow::Fold { card: 0, hidden },
        ColumnRow::More { left_out, .. } => ColumnRow::More { card: 0, left_out },
        other => other,
    }
}

fn seen(key: Option<CardKey>, row: ColumnRow) -> Seen {
    match (key, row) {
        (None, ColumnRow::Group { name, count }) => Seen::Group(name, count),
        (None, ColumnRow::Gap) => Seen::Gap,
        (Some(key), ColumnRow::Header { collapsed, .. }) => Seen::Header(key, collapsed),
        (Some(key), row) => Seen::Body(key, unnumbered(row)),
        (None, row) => panic!("{row:?} names no card"),
    }
}

/// A diff made from `numbers`: one part or two, each binary or of up
/// to three hunks, and now and then lines left out.
fn made_diff(numbers: &mut Numbers) -> FileDiff {
    let mut parts = Vec::new();
    for _ in 0..=numbers.below(2) {
        if numbers.below(5) == 0 {
            parts.push(part(Body::Binary));
            continue;
        }
        let mut hunks = Vec::new();
        let mut at = 1;
        for _ in 0..numbers.below(4) {
            at += numbers.below(6);
            let (old, new) = (numbers.below(4), numbers.below(4) + 1);
            hunks.push(hunk((at, old), (at, new)));
            at += new;
        }
        parts.push(part(Body::Hunks(hunks)));
    }
    let mut made = diff(parts);
    if numbers.below(4) == 0 {
        made.left_out = 1 + numbers.below(50);
    }
    made
}

/// What a file of each kind stands as.
fn stands(kind: usize) -> Stands {
    match kind {
        0 => Stands::Changed(Letter::Modified),
        1 => Stands::Staged(Letter::Added),
        2 => Stands::Both {
            staged: Letter::Modified,
            changed: Letter::Modified,
        },
        3 => Stands::Untracked,
        _ => Stands::Conflicted(Conflict::BothAdded),
    }
}

/// The cards `files` make, in the column's order, worked out apart
/// from the code under test.
fn keys_of(files: &[File]) -> Vec<CardKey> {
    let mut keys = Vec::new();
    for section in [Section::NotStaged, Section::New, Section::Staged] {
        for file in files {
            let stands = file.entry.stands;
            let here = match section {
                Section::NotStaged => {
                    stands.changed().is_some() || matches!(stands, Stands::Conflicted(_))
                }
                Section::New => stands == Stands::Untracked,
                Section::Staged => stands.staged().is_some(),
            };
            if here {
                keys.push(CardKey {
                    section,
                    path: file.entry.path.clone(),
                });
            }
        }
    }
    keys
}

/// Every row of the column, in one walk from its top.
fn every_row(keys: &[CardKey], folded: &[bool], diffs: &[Option<FileDiff>]) -> Vec<Seen> {
    let mut rows = Vec::new();
    for (at, key) in keys.iter().enumerate() {
        if keys.iter().position(|first| first.section == key.section) == Some(at) {
            let name = crate::words::section_name(key.section).to_owned();
            rows.push(Seen::Group(
                name,
                keys.iter()
                    .filter(|other| other.section == key.section)
                    .count(),
            ));
        }
        rows.push(Seen::Header(key.clone(), folded[at]));
        if let (false, Some(diff)) = (folded[at], &diffs[at]) {
            rows.extend(
                walk(diff, 0)
                    .into_iter()
                    .map(|row| Seen::Body(key.clone(), row)),
            );
        }
        rows.push(Seen::Gap);
    }
    rows
}

/// A column made from `seed`: files of each kind, some diffs answered,
/// some cards folded. With the walk of its every row.
fn made(seed: u64) -> (Column, Vec<Seen>) {
    let mut numbers = Numbers(seed);
    let files: Vec<File> = (0..numbers.below(8))
        .map(|at| file(&format!("f{at}"), stands(numbers.below(5))))
        .collect();
    let mut column = column_of(&files);
    let keys = keys_of(&files);
    let mut diffs = vec![None; keys.len()];
    for (who, want) in (1..).zip(column.wants(10_000).ask) {
        column.asked(&want.card, who);
        if numbers.below(4) != 0 {
            let made = made_diff(&mut numbers);
            assert!(column.diff_is(who, Ok(made.clone())));
            let at = keys.iter().position(|key| *key == want.card).unwrap();
            diffs[at] = Some(made);
        }
    }
    let folded: Vec<bool> = keys.iter().map(|_| numbers.below(3) == 0).collect();
    for fold in &folded {
        if *fold {
            let _ignored = column.key(ColumnKey::Toggle, 10_000);
        }
        let _ignored = column.key(ColumnKey::Down, 10_000);
    }
    (column, every_row(&keys, &folded, &diffs))
}

#[test]
fn rows_on_screen_match_a_walk_of_every_row() {
    for seed in 0..150 {
        let (mut column, all) = made(seed);
        assert_eq!(column.view(0).content_rows, all.len(), "seed {seed}");
        assert_eq!(column.view(0).rows, [], "seed {seed}");
        for fits in [1, 2, 5, 13, 10_000] {
            for wheel in 0..=all.len() + 2 {
                let _ignored = column.key(ColumnKey::Home, fits);
                let _ignored = column.wheel(isize::try_from(wheel).unwrap(), fits);
                let top = wheel.min(all.len().saturating_sub(fits));
                assert_eq!(
                    column.view(fits).scroll_row,
                    top,
                    "seed {seed}, fits {fits}, wheel {wheel}"
                );
                let rows: Vec<Seen> = keyed_rows(&mut column, fits)
                    .into_iter()
                    .map(|(key, row)| seen(key, row))
                    .collect();
                let want: Vec<Seen> = all.iter().skip(top).take(fits).cloned().collect();
                assert_eq!(rows, want, "seed {seed}, fits {fits}, top {top}");
            }
        }
    }
}

#[test]
fn the_card_holding_row_n_is_found() {
    let mut column = column_of(&["a", "b", "c"].map(changed));
    super::answer_all(&mut column, 100, 1, |card| {
        super::small(if card.path == path("b") { 4 } else { 1 })
    });
    // a: group, header, hunk, a line, gap; b: header, hunk, 4 lines, gap.
    let owners = [0, 0, 0, 0, 0, 1, 1, 1, 1, 1, 1, 1, 2, 2, 2, 2];
    assert_eq!(column.total, owners.len());
    for (row, owner) in owners.into_iter().enumerate() {
        assert_eq!(column.card_at(row), owner, "row {row}");
    }
}

#[test]
fn an_empty_column_has_no_rows_and_no_scroll() {
    let mut column = column_of(&[]);
    for fits in [0, 1, 40] {
        let view = column.view(fits);
        assert_eq!(
            (view.rows.len(), view.content_rows, view.scroll_row),
            (0, 0, 0)
        );
    }
    let only = column_of(&[file("x", stands(3))]);
    assert_eq!(only.cards.len(), 1);
}
