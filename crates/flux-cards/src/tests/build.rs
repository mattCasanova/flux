//! Cards made from a list: their sections, marks, paths, notes, and
//! what the column says.

use flux_changes::status::{Conflict, Letter, Stands};
use flux_git::{AskError, Side, Totals};
use flux_types::{ChangeMark, ColumnRow};

use super::{
    answer_all, changed, column_of, file, headers, hunk, hunks_diff, key, listed, path, small,
};
use crate::{Column, Listed, Says, Section};

#[test]
fn three_sections_in_order() {
    let mut column = column_of(&[
        file("a", Stands::Staged(Letter::Modified)),
        changed("b"),
        file("c", Stands::Untracked),
        file("d", Stands::Conflicted(Conflict::BothAdded)),
        file(
            "e",
            Stands::Both {
                staged: Letter::Modified,
                changed: Letter::Modified,
            },
        ),
    ]);
    let keys: Vec<_> = column.cards.iter().map(|card| card.key.clone()).collect();
    assert_eq!(
        keys,
        [
            key(Section::NotStaged, "b"),
            key(Section::NotStaged, "d"),
            key(Section::NotStaged, "e"),
            key(Section::New, "c"),
            key(Section::Staged, "a"),
            key(Section::Staged, "e"),
        ]
    );
    let groups: Vec<(String, usize)> = column
        .view(100)
        .rows
        .iter()
        .filter_map(|row| match row {
            ColumnRow::Group { name, count } => Some((name.clone(), *count)),
            _ => None,
        })
        .collect();
    let want = [("Not staged", 3), ("New files", 1), ("Staged", 2)];
    assert_eq!(groups, want.map(|(name, count)| (name.to_owned(), count)));
    let marks: Vec<ChangeMark> = column.cards.iter().map(|card| card.mark).collect();
    let (changed, conflicted, untracked) = (
        ChangeMark::Modified,
        ChangeMark::Conflicted,
        ChangeMark::Untracked,
    );
    assert_eq!(
        marks,
        [changed, conflicted, changed, untracked, changed, changed]
    );
}

#[test]
fn a_file_changed_on_both_sides_has_a_card_in_each() {
    let both = Stands::Both {
        staged: Letter::Added,
        changed: Letter::Modified,
    };
    let mut column = column_of(&[file("e", both)]);
    let cards: Vec<_> = column
        .cards
        .iter()
        .map(|card| (card.key.clone(), card.side, card.mark))
        .collect();
    assert_eq!(
        cards,
        [
            (
                key(Section::NotStaged, "e"),
                Side::Tree,
                ChangeMark::Modified
            ),
            (key(Section::Staged, "e"), Side::Staged, ChangeMark::Added),
        ]
    );
    let sides: Vec<Side> = column.wants(100).ask.iter().map(|want| want.side).collect();
    assert_eq!(sides, [Side::Tree, Side::Staged]);
}

#[test]
fn an_ignored_entry_is_left_out_and_logged() {
    let files = [file("junk.log", Stands::Ignored), changed("kept")];
    let (column, log) = flux_testlog::logged(|| column_of(&files));
    assert_eq!(column.cards.len(), 1);
    let errors = flux_testlog::at(&log, log::Level::Error);
    assert_eq!(errors.len(), 1, "{errors:?}");
    assert!(errors[0].contains("junk.log"), "{errors:?}");
}

#[test]
fn a_rename_shows_both_paths() {
    let mut renamed = file("new.rs", Stands::Staged(Letter::Renamed));
    renamed.entry.from = Some(path("old.rs"));
    let mut column = column_of(&[renamed]);
    assert_eq!(headers(&mut column, 10)[0].0, "old.rs → new.rs");
    assert_eq!(column.cards[0].mark, ChangeMark::Renamed);
}

#[test]
fn a_submodule_says_so_and_is_never_asked() {
    let mut module = changed("vendor/lib");
    module.entry.submodule = Some(flux_changes::status::Submodule {
        commit_changed: true,
        tracked_changes: false,
        untracked_files: false,
    });
    let mut column = column_of(&[module]);
    assert_eq!(column.wants(100).ask, []);
    assert_eq!(headers(&mut column, 10)[0].3.as_deref(), Some("submodule"));
}

#[test]
fn a_header_counts_from_git_then_from_its_diff() {
    let mut column = column_of(&[changed("a")]);
    let counts = |column: &mut Column| match &column.view(10).rows[1] {
        ColumnRow::Header { added, removed, .. } => (*added, *removed),
        other => panic!("{other:?}"),
    };
    assert_eq!(counts(&mut column), (2, 1));
    answer_all(&mut column, 10, 1, |_| small(5));
    assert_eq!(counts(&mut column), (5, 0));
}

#[test]
fn each_state_has_its_note() {
    let heading = |column: &mut Column| {
        let view = column.view(10);
        (view.title.clone(), view.note.clone())
    };
    let said = |title: &str, note: &str| (title.to_owned(), Some(note.to_owned()));
    let mut column = Column::new();
    assert_eq!(heading(&mut column), said("Changes", "reading…"));
    column.says(Says::NoFolder);
    assert_eq!(
        heading(&mut column),
        said("Changes", "This shell has not said its folder.")
    );
    let timed_out = AskError::TimedOut {
        what: "git status",
        limit: std::time::Duration::from_secs(5),
    };
    column.says(Says::Failed(timed_out.to_string()));
    assert_eq!(
        heading(&mut column),
        said(
            "Changes",
            "git status took longer than 5 seconds and was stopped"
        )
    );
    let _ignored = column.listed(listed(&[]));
    assert_eq!(heading(&mut column), said("0 files", "No changes"));
    let files = [changed("a")];
    let filters = ["lfs".to_owned()];
    let with_filters = Listed {
        totals: Totals {
            files: 1,
            added: 6,
            removed: 3,
            left_out: 0,
        },
        filters_off: &filters,
        cut: true,
        ..listed(&files)
    };
    let _ignored = column.listed(with_filters);
    let note = "filters not run: lfs · git said more than Flux reads";
    assert_eq!(heading(&mut column), said("1 file · +6 \u{2212}3", note));
    column.says(Says::Failed("a is not in a git repository".to_owned()));
    assert_eq!(
        heading(&mut column),
        said("1 file · +6 \u{2212}3", "a is not in a git repository")
    );
    assert_eq!(headers(&mut column, 10).len(), 1, "the cards stay");
    column.says(Says::Reading);
    assert_eq!(
        heading(&mut column),
        said("1 file · +6 \u{2212}3", "reading…")
    );
}

#[test]
fn the_title_counts_a_file_on_both_sides_once() {
    let both = Stands::Both {
        staged: Letter::Modified,
        changed: Letter::Modified,
    };
    let files = [file("e", both), changed("f")];
    let mut column = column_of(&files);
    assert_eq!(column.cards.len(), 3);
    assert!(column.view(10).title.starts_with("2 files"));
}

#[test]
fn digits_follow_the_widest_number_known() {
    let mut column = column_of(&[changed("a"), changed("b"), changed("c")]);
    assert_eq!(column.view(5).digits, 3);
    answer_all(&mut column, 100, 1, |card| {
        if card.path == path("a") {
            hunks_diff(vec![hunk((1, 1), (12_340, 1))])
        } else {
            small(2)
        }
    });
    // Scrolled past the card of the widest line: the width holds.
    let _ignored = column.wheel(30, 3);
    let view = column.view(3);
    assert!(view.scroll_row > 5, "{}", view.scroll_row);
    assert_eq!(view.digits, 5);
}

#[test]
fn a_diff_over_400_lines_arrives_folded_unless_touched() {
    let mut column = column_of(&[changed("a"), changed("b"), changed("c")]);
    let _ignored = column.key(crate::ColumnKey::Down, 100);
    let _ignored = column.key(crate::ColumnKey::Toggle, 100);
    let _ignored = column.key(crate::ColumnKey::Toggle, 100);
    answer_all(&mut column, 1_000, 1, |card| {
        if card.path == path("c") {
            small(400)
        } else {
            small(401)
        }
    });
    let folded: Vec<bool> = column.cards.iter().map(|card| card.folded).collect();
    assert_eq!(folded, [true, false, false]);
}

#[test]
fn a_failed_diff_says_so_and_the_next_list_asks_again() {
    let files = [changed("a")];
    let mut column = column_of(&files);
    let want = column.wants(10).ask.remove(0);
    column.asked(&want.card, 1);
    let failed = AskError::NoSuchChange("a".to_owned());
    assert!(column.diff_is(1, Err(failed.clone())));
    assert_eq!(headers(&mut column, 10)[0].3, Some(failed.to_string()));
    assert_eq!(column.wants(10).ask, []);
    let _ignored = column.listed(listed(&files));
    assert_eq!(headers(&mut column, 10)[0].3.as_deref(), Some("reading…"));
    assert_eq!(column.wants(10).ask.len(), 1);
}

#[test]
fn a_card_waiting_for_its_diff_says_reading() {
    let mut binary = changed("logo.png");
    binary.changed = flux_git::Count::Lines(flux_changes::numstat::Lines::Binary);
    let mut column = column_of(&[changed("a"), binary]);
    let notes: Vec<_> = headers(&mut column, 10)
        .into_iter()
        .map(|header| header.3)
        .collect();
    assert_eq!(
        notes,
        [Some("reading…".to_owned()), Some("binary".to_owned())]
    );
}
