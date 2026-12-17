//! Tests of the changes column's model. All pure: diffs and lists are
//! made here, and no git, file, clock or clipboard is touched.

mod build;
mod lists;
mod moves;
mod presses;
mod rows;
mod view;
mod words;

use flux_changes::diff::{Body, FileChange, FileDiff, Hunk, Kind, Line, Part, Span};
use flux_changes::numstat::Lines;
use flux_changes::path::GitPath;
use flux_changes::status::{Entry, Letter, Stands};
use flux_git::{Count, File, Totals};
use flux_renderer::ColumnRow;

use super::{CardKey, Column, Listed, Section};

/// A line of `kind` with its numbers, and `text`.
fn line(kind: Kind, old: Option<usize>, new: Option<usize>, text: &str) -> Line {
    Line {
        kind,
        old,
        new,
        text: text.to_owned(),
        lossy: false,
        crlf: false,
        no_newline: false,
        cut: false,
    }
}

/// A hunk at `old` and `new` (start, count) whose lines are numbered
/// from there: the context lines first, then the removed, then the
/// added, as many as the counts leave.
fn hunk(old: (usize, usize), new: (usize, usize)) -> Hunk {
    let context = old.1.min(new.1);
    let mut lines = Vec::new();
    for at in 0..context {
        lines.push(line(
            Kind::Context,
            Some(old.0 + at),
            Some(new.0 + at),
            "same",
        ));
    }
    for at in context..old.1 {
        lines.push(line(Kind::Removed, Some(old.0 + at), None, "gone"));
    }
    for at in context..new.1 {
        lines.push(line(Kind::Added, None, Some(new.0 + at), "new"));
    }
    Hunk {
        old: Span {
            start: old.0,
            count: old.1,
        },
        new: Span {
            start: new.0,
            count: new.1,
        },
        function: String::new(),
        lines,
        cut: false,
    }
}

/// A part with `body`, changed in place.
const fn part(body: Body) -> Part {
    Part {
        file: FileChange::Changed,
        mode: None,
        similarity: None,
        body,
    }
}

/// A diff of `parts`, its counts from their lines.
fn diff(parts: Vec<Part>) -> FileDiff {
    let lines = || {
        parts
            .iter()
            .filter_map(|part| match &part.body {
                Body::Hunks(hunks) => Some(hunks),
                Body::Nothing | Body::Binary => None,
            })
            .flatten()
            .flat_map(|hunk| &hunk.lines)
    };
    let added = lines().filter(|l| l.kind == Kind::Added).count();
    let removed = lines().filter(|l| l.kind == Kind::Removed).count();
    FileDiff {
        parts,
        added,
        removed,
        left_out: 0,
        cut: false,
    }
}

/// A diff of one part of `hunks`.
fn hunks_diff(hunks: Vec<Hunk>) -> FileDiff {
    diff(vec![part(Body::Hunks(hunks))])
}

/// The path of `name`.
fn path(name: &str) -> GitPath {
    GitPath::new(name.as_bytes()).unwrap()
}

/// File `name` as git lists it, standing as `stands`: each side with a
/// change counts two lines added and one removed.
fn file(name: &str, stands: Stands) -> File {
    let count = |letter: Option<Letter>| match letter {
        Some(_) => Count::Lines(Lines::Text {
            added: 2,
            removed: 1,
        }),
        None => Count::Uncounted,
    };
    File {
        entry: Entry {
            path: path(name),
            from: None,
            stands,
            submodule: None,
        },
        staged: count(stands.staged()),
        changed: count(stands.changed()),
    }
}

/// File `name`, changed in the tree and not staged.
fn changed(name: &str) -> File {
    file(name, Stands::Changed(Letter::Modified))
}

/// `files` as a list, with sums to match.
fn listed(files: &[File]) -> Listed<'_> {
    Listed {
        files,
        totals: Totals {
            files: files.len(),
            added: 0,
            removed: 0,
            left_out: 0,
        },
        filters_off: &[],
        cut: false,
    }
}

/// A column given the list `files`.
fn column_of(files: &[File]) -> Column {
    let mut column = Column::new();
    let gone = column.listed(listed(files));
    assert_eq!(gone, Vec::<u64>::new());
    column
}

/// The key of the card for `name` in `section`.
fn key(section: Section, name: &str) -> CardKey {
    CardKey {
        section,
        path: path(name),
    }
}

/// Answer every diff the column wants with `fits` rows on screen,
/// numbering the asks from `next`, until it wants none; the diff for
/// each card is `diff_for` its key. Gives back the next number.
fn answer_all(
    column: &mut Column,
    fits: usize,
    next: u64,
    diff_for: impl Fn(&CardKey) -> FileDiff,
) -> u64 {
    let mut who = next;
    loop {
        let wants = column.wants(fits);
        assert_eq!(wants.forget, Vec::<u64>::new());
        if wants.ask.is_empty() {
            return who;
        }
        for want in wants.ask {
            column.asked(&want.card, who);
            assert!(column.diff_is(who, Ok(diff_for(&want.card))));
            who += 1;
        }
    }
}

/// A diff of one hunk of `lines` changed lines, numbered from 1.
fn small(lines: usize) -> FileDiff {
    hunks_diff(vec![hunk((1, 0), (1, lines))])
}

/// The rows of the view with `fits` rows, each with the key of its
/// card in place of the number the view gives it.
fn keyed_rows(column: &mut Column, fits: usize) -> Vec<(Option<CardKey>, ColumnRow)> {
    let rows = column.view(fits).rows.clone();
    rows.into_iter()
        .map(|row| {
            let number = card_of(&row);
            (number.map(|number| column.drawn[number].clone()), row)
        })
        .collect()
}

/// The card number a row gives, if any.
const fn card_of(row: &ColumnRow) -> Option<usize> {
    match row {
        ColumnRow::Header { card, .. }
        | ColumnRow::Hunk { card, .. }
        | ColumnRow::Line { card, .. }
        | ColumnRow::Fold { card, .. }
        | ColumnRow::More { card, .. } => Some(*card),
        ColumnRow::Gap | ColumnRow::Group { .. } => None,
    }
}

/// The header rows of the view with `fits` rows, as (path, selected,
/// collapsed, note).
fn headers(column: &mut Column, fits: usize) -> Vec<(String, bool, bool, Option<String>)> {
    column
        .view(fits)
        .rows
        .iter()
        .filter_map(|row| match row {
            ColumnRow::Header {
                path,
                selected,
                collapsed,
                note,
                ..
            } => Some((path.clone(), *selected, *collapsed, note.clone())),
            _ => None,
        })
        .collect()
}
